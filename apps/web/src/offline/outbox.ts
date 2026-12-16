import { ApiError, NetworkError, type Api } from '../api/client';
import type { Shift, ShiftInput } from '../api/types';
import type { OutboxEntry, OutboxOp, OutboxStorage } from './storage';

export type SyncProblem =
  | { readonly kind: 'open_shift_exists'; readonly shiftId: string }
  | { readonly kind: 'rejected'; readonly shiftId: string };

export interface OutboxSnapshot {
  readonly pending: number;
  readonly syncing: boolean;
  /** Last sync attempt stopped because the server was unreachable. */
  readonly offline: boolean;
  /** The server answered 401: the queue waits until the user signs in again. */
  readonly signedOut: boolean;
  readonly problems: readonly SyncProblem[];
  /** The shift started by the clock on this device and not yet stopped, if any. */
  readonly openShift: ShiftInput | null;
}

export interface SyncReport {
  readonly sent: readonly string[];
  readonly remaining: number;
}

const OPEN_SHIFT_KEY = 'open_shift';

/**
 * The offline queue (T2.3). Every change to a shift is stored on the device first, keyed by the
 * client-generated shift id, then replayed in order with idempotent PUT / DELETE.
 * Replaying the same entry twice is safe; a newer change to a shift replaces the queued one.
 */
export class Outbox {
  private entries: OutboxEntry[] = [];
  private snapshot: OutboxSnapshot = { pending: 0, syncing: false, offline: false, signedOut: false, problems: [], openShift: null };
  private readonly listeners = new Set<() => void>();
  private running: Promise<SyncReport> | null = null;
  private lastSeq = 0;

  private constructor(
    private readonly storage: OutboxStorage,
    private readonly api: Api,
    private readonly now: () => number,
  ) {}

  static async open(storage: OutboxStorage, api: Api, now: () => number = Date.now): Promise<Outbox> {
    const outbox = new Outbox(storage, api, now);
    outbox.entries = await storage.all();
    outbox.lastSeq = outbox.entries.reduce((max, e) => Math.max(max, e.seq), 0);
    const open = (await storage.getMeta(OPEN_SHIFT_KEY)) as ShiftInput | undefined;
    outbox.update({ pending: outbox.entries.length, openShift: open ?? null });
    return outbox;
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  getSnapshot = (): OutboxSnapshot => this.snapshot;

  /** Pending operations, oldest first (for overlaying unsynced changes on server data). */
  pendingOps(): readonly OutboxOp[] {
    return this.entries.map((e) => e.op);
  }

  async enqueuePut(shift: ShiftInput): Promise<void> {
    await this.enqueue({ kind: 'put', shift });
  }

  async enqueueDelete(id: string): Promise<void> {
    await this.enqueue({ kind: 'delete', id });
  }

  async setOpenShift(shift: ShiftInput | null): Promise<void> {
    await this.storage.setMeta(OPEN_SHIFT_KEY, shift ?? undefined);
    this.update({ openShift: shift });
  }

  /** Adopts the server's open shift when nothing local is pending (another device, or after a 409). */
  async adoptServerOpenShift(shift: Shift | null): Promise<void> {
    if (this.entries.length > 0) {
      return;
    }
    if ((shift?.id ?? null) !== (this.snapshot.openShift?.id ?? null)) {
      await this.setOpenShift(shift === null ? null : toInput(shift));
    }
  }

  dismissProblems(): void {
    this.update({ problems: [] });
  }

  markSignedIn(): void {
    this.update({ signedOut: false });
  }

  /** Sends every queued change, oldest first. Concurrent calls share one run. */
  sync(): Promise<SyncReport> {
    this.running ??= this.runSync().finally(() => {
      this.running = null;
    });
    return this.running;
  }

  private async runSync(): Promise<SyncReport> {
    const sent: string[] = [];
    this.update({ syncing: true });
    let offline = false;
    let signedOut = false;
    try {
      for (const entry of [...this.entries]) {
        try {
          if (entry.op.kind === 'put') {
            await this.api.putShift(entry.op.shift);
          } else {
            await this.api.deleteShift(entry.op.id);
          }
          sent.push(entry.id);
          await this.removeEntry(entry);
        } catch (error) {
          if (error instanceof NetworkError) {
            offline = true;
            break;
          }
          if (error instanceof ApiError) {
            if (error.status === 401) {
              signedOut = true;
              break;
            }
            if (error.status === 408 || error.status === 429 || error.status >= 500) {
              offline = true;
              break;
            }
            // Any other 4xx will never succeed on replay: drop it and tell the user.
            const kind = error.status === 409 && error.code === 'open_shift_exists' ? 'open_shift_exists' : 'rejected';
            await this.removeEntry(entry);
            if (kind === 'open_shift_exists' && this.snapshot.openShift?.id === entry.id) {
              await this.setOpenShift(null);
            }
            this.update({ problems: [...this.snapshot.problems, { kind, shiftId: entry.id }] });
            continue;
          }
          throw error;
        }
      }
    } finally {
      this.update({ syncing: false, offline, signedOut });
    }
    return { sent, remaining: this.entries.length };
  }

  private async enqueue(op: OutboxOp): Promise<void> {
    const id = op.kind === 'put' ? op.shift.id : op.id;
    this.lastSeq = Math.max(this.now(), this.lastSeq + 1);
    const entry: OutboxEntry = { id, seq: this.lastSeq, op, queuedAt: new Date(this.now()).toISOString() };
    await this.storage.put(entry);
    this.entries = [...this.entries.filter((e) => e.id !== id), entry];
    this.update({ pending: this.entries.length });
  }

  private async removeEntry(entry: OutboxEntry): Promise<void> {
    await this.storage.remove(entry.id, entry.seq);
    this.entries = this.entries.filter((e) => !(e.id === entry.id && e.seq === entry.seq));
    this.update({ pending: this.entries.length });
  }

  private update(patch: Partial<OutboxSnapshot>): void {
    this.snapshot = { ...this.snapshot, ...patch };
    for (const listener of this.listeners) {
      listener();
    }
  }
}

export function toInput(shift: Shift): ShiftInput {
  return {
    id: shift.id,
    workplace_id: shift.workplace_id,
    start_utc: shift.start_utc,
    end_utc: shift.end_utc,
    break_minutes: shift.break_minutes,
    source: shift.source,
    note: shift.note,
  };
}

/** Applies queued changes on top of a server list, so unsynced edits show everywhere. */
export function overlayPending(shifts: readonly Shift[], ops: readonly OutboxOp[]): Shift[] {
  const byId = new Map<string, Shift>(shifts.map((s) => [s.id, s]));
  for (const op of ops) {
    if (op.kind === 'delete') {
      byId.delete(op.id);
    } else {
      byId.set(op.shift.id, op.shift);
    }
  }
  return [...byId.values()].sort((a, b) => a.start_utc.localeCompare(b.start_utc));
}

/** Starts background sync: at start, when the browser comes back online, and every minute. */
export function startAutoSync(outbox: Outbox, target: Window, intervalMs = 60_000): () => void {
  const run = (): void => {
    if (outbox.getSnapshot().pending > 0 && !outbox.getSnapshot().signedOut) {
      void outbox.sync();
    }
  };
  target.addEventListener('online', run);
  const timer = target.setInterval(run, intervalMs);
  run();
  return () => {
    target.removeEventListener('online', run);
    target.clearInterval(timer);
  };
}
