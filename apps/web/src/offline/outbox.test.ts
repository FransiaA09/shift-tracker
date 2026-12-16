import { IDBFactory } from 'fake-indexeddb';
import { describe, expect, it } from 'vitest';
import type { ShiftInput } from '../api/types';
import { createFakeServer, createTestServices } from '../test/fakeServer';
import { overlayPending } from './outbox';
import { memoryStorage, openIdbStorage } from './storage';

function shift(id: string, patch: Partial<ShiftInput> = {}): ShiftInput {
  return {
    id,
    workplace_id: 'wp-1',
    start_utc: '2026-12-16T06:00:00Z',
    end_utc: null,
    break_minutes: 0,
    source: 'clock',
    note: null,
    ...patch,
  };
}

describe('outbox', () => {
  it('start offline, stop online: one shift with the right duration, sent once', async () => {
    const server = createFakeServer();
    const { outbox } = await createTestServices(server);
    server.state.online = false;
    const started = shift('s1');
    await outbox.setOpenShift(started);
    await outbox.enqueuePut(started);
    await outbox.sync();
    expect(outbox.getSnapshot()).toMatchObject({ pending: 1, offline: true });

    server.state.online = true;
    const callsBefore = server.state.calls.length;
    await outbox.setOpenShift(null);
    await outbox.enqueuePut({ ...started, end_utc: '2026-12-16T14:30:00Z' });
    expect(outbox.getSnapshot().pending).toBe(1);
    const report = await outbox.sync();
    expect(report).toEqual({ sent: ['s1'], remaining: 0 });
    expect(server.state.shifts.size).toBe(1);
    expect(server.state.shifts.get('s1')).toMatchObject({ start_utc: '2026-12-16T06:00:00Z', end_utc: '2026-12-16T14:30:00Z' });
    expect(server.state.calls.slice(callsBefore).filter((c) => c.method === 'PUT')).toHaveLength(1);
  });

  it('replays in order and a replayed PUT is harmless', async () => {
    const server = createFakeServer();
    const { outbox } = await createTestServices(server);
    server.state.online = false;
    await outbox.enqueuePut(shift('a', { end_utc: '2026-12-16T08:00:00Z' }));
    await outbox.enqueuePut(shift('b', { start_utc: '2026-12-17T06:00:00Z', end_utc: '2026-12-17T08:00:00Z' }));
    await outbox.enqueueDelete('a');
    server.state.online = true;
    await outbox.sync();
    await outbox.enqueuePut(shift('b', { start_utc: '2026-12-17T06:00:00Z', end_utc: '2026-12-17T08:00:00Z' }));
    await outbox.sync();
    expect([...server.state.shifts.keys()]).toEqual(['b']);
    expect(server.state.deleted.has('a')).toBe(true);
  });

  it('drops a second open shift on 409, reports it and clears the local open shift', async () => {
    const server = createFakeServer();
    server.state.shifts.set('other', { ...shift('other'), updated_at: 'x' });
    const { outbox } = await createTestServices(server);
    const mine = shift('mine', { start_utc: '2026-12-16T07:00:00Z' });
    await outbox.setOpenShift(mine);
    await outbox.enqueuePut(mine);
    await outbox.sync();
    const snap = outbox.getSnapshot();
    expect(snap.pending).toBe(0);
    expect(snap.openShift).toBeNull();
    expect(snap.problems).toEqual([{ kind: 'open_shift_exists', shiftId: 'mine' }]);
    expect(server.state.shifts.has('mine')).toBe(false);
  });

  it('keeps the queue on 5xx and on 401 (and flags the sign-out)', async () => {
    const server = createFakeServer();
    const { outbox } = await createTestServices(server);
    await outbox.enqueuePut(shift('x', { end_utc: '2026-12-16T08:00:00Z' }));
    server.state.failWith = 503;
    await outbox.sync();
    expect(outbox.getSnapshot()).toMatchObject({ pending: 1, offline: true });
    server.state.failWith = null;
    server.state.authed = false;
    await outbox.sync();
    expect(outbox.getSnapshot()).toMatchObject({ pending: 1, signedOut: true });
  });

  it('adopts the server open shift only when nothing is pending', async () => {
    const server = createFakeServer();
    const { outbox } = await createTestServices(server);
    await outbox.adoptServerOpenShift({ ...shift('srv'), updated_at: 'x' });
    expect(outbox.getSnapshot().openShift?.id).toBe('srv');
    server.state.online = false;
    await outbox.enqueuePut(shift('local'));
    await outbox.adoptServerOpenShift(null);
    expect(outbox.getSnapshot().openShift?.id).toBe('srv');
  });

  it('overlays pending changes on server data', () => {
    const server = [{ ...shift('a', { end_utc: 'z' }) }, { ...shift('b', { start_utc: '2026-12-15T06:00:00Z' }) }];
    const result = overlayPending(server, [
      { kind: 'delete', id: 'a' },
      { kind: 'put', shift: shift('c', { start_utc: '2026-12-14T06:00:00Z' }) },
    ]);
    expect(result.map((s) => s.id)).toEqual(['c', 'b']);
  });
});

describe('IndexedDB storage', () => {
  it('survives closing and reopening the app (queue and open shift)', async () => {
    const factory = new IDBFactory();
    const server = createFakeServer();
    server.state.online = false;
    const first = await createTestServices(server, await openIdbStorage(factory));
    const s = shift('persist-me');
    await first.outbox.setOpenShift(s);
    await first.outbox.enqueuePut(s);

    const reopened = await createTestServices(server, await openIdbStorage(factory));
    expect(reopened.outbox.getSnapshot()).toMatchObject({ pending: 1, openShift: s });
    server.state.online = true;
    await reopened.outbox.sync();
    expect(server.state.shifts.has('persist-me')).toBe(true);
    const again = await createTestServices(server, await openIdbStorage(factory));
    expect(again.outbox.getSnapshot().pending).toBe(0);
  });

  it('does not delete an entry replaced while it was being sent', async () => {
    const storage = await openIdbStorage(new IDBFactory());
    await storage.put({ id: 'k', seq: 1, op: { kind: 'delete', id: 'k' }, queuedAt: 'a' });
    await storage.put({ id: 'k', seq: 2, op: { kind: 'delete', id: 'k' }, queuedAt: 'b' });
    await storage.remove('k', 1);
    expect((await storage.all()).map((e) => e.seq)).toEqual([2]);
    await storage.remove('k', 2);
    expect(await storage.all()).toEqual([]);
  });

  it('memory storage follows the same rule', async () => {
    const storage = memoryStorage();
    await storage.put({ id: 'k', seq: 2, op: { kind: 'delete', id: 'k' }, queuedAt: 'b' });
    await storage.remove('k', 1);
    expect(await storage.all()).toHaveLength(1);
  });
});
