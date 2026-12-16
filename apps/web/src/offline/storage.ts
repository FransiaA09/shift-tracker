import type { ShiftInput } from '../api/types';

export type OutboxOp = { readonly kind: 'put'; readonly shift: ShiftInput } | { readonly kind: 'delete'; readonly id: string };

/** One pending change per shift id; a newer change to the same shift replaces the older one. */
export interface OutboxEntry {
  readonly id: string;
  readonly seq: number;
  readonly op: OutboxOp;
  readonly queuedAt: string;
}

export interface OutboxStorage {
  all(): Promise<OutboxEntry[]>;
  put(entry: OutboxEntry): Promise<void>;
  /** Deletes the entry only if it still has this seq (it was not replaced while syncing). */
  remove(id: string, seq: number): Promise<void>;
  getMeta(key: string): Promise<unknown>;
  setMeta(key: string, value: unknown): Promise<void>;
}

const DB_NAME = 'shift-tracker';
const DB_VERSION = 1;
const OUTBOX = 'outbox';
const META = 'meta';

function promisify<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => {
      resolve(request.result);
    };
    request.onerror = () => {
      reject(request.error ?? new Error('IndexedDB request failed'));
    };
  });
}

function done(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => {
      resolve();
    };
    tx.onerror = () => {
      reject(tx.error ?? new Error('IndexedDB transaction failed'));
    };
    tx.onabort = () => {
      reject(tx.error ?? new Error('IndexedDB transaction aborted'));
    };
  });
}

/** IndexedDB-backed storage: survives closing the app and a 7-day outage (with persistent storage). */
export async function openIdbStorage(factory: IDBFactory = indexedDB): Promise<OutboxStorage> {
  const open = factory.open(DB_NAME, DB_VERSION);
  open.onupgradeneeded = () => {
    const db = open.result;
    if (!db.objectStoreNames.contains(OUTBOX)) {
      db.createObjectStore(OUTBOX, { keyPath: 'id' });
    }
    if (!db.objectStoreNames.contains(META)) {
      db.createObjectStore(META);
    }
  };
  const db = await promisify(open);

  return {
    async all() {
      const tx = db.transaction(OUTBOX, 'readonly');
      const rows = (await promisify(tx.objectStore(OUTBOX).getAll())) as OutboxEntry[];
      return rows.sort((a, b) => a.seq - b.seq);
    },
    async put(entry) {
      const tx = db.transaction(OUTBOX, 'readwrite');
      tx.objectStore(OUTBOX).put(entry);
      await done(tx);
    },
    async remove(id, seq) {
      const tx = db.transaction(OUTBOX, 'readwrite');
      const store = tx.objectStore(OUTBOX);
      const request = store.get(id);
      request.onsuccess = () => {
        const current = request.result as OutboxEntry | undefined;
        if (current?.seq === seq) {
          store.delete(id);
        }
      };
      await done(tx);
    },
    async getMeta(key) {
      const tx = db.transaction(META, 'readonly');
      return promisify<unknown>(tx.objectStore(META).get(key));
    },
    async setMeta(key, value) {
      const tx = db.transaction(META, 'readwrite');
      tx.objectStore(META).put(value, key);
      await done(tx);
    },
  };
}

/** In-memory storage for tests and for browsers without IndexedDB. */
export function memoryStorage(): OutboxStorage {
  const rows = new Map<string, OutboxEntry>();
  const meta = new Map<string, unknown>();
  return {
    all: () => Promise.resolve([...rows.values()].sort((a, b) => a.seq - b.seq)),
    put: (entry) => {
      rows.set(entry.id, entry);
      return Promise.resolve();
    },
    remove: (id, seq) => {
      if (rows.get(id)?.seq === seq) {
        rows.delete(id);
      }
      return Promise.resolve();
    },
    getMeta: (key) => Promise.resolve(meta.get(key)),
    setMeta: (key, value) => {
      meta.set(key, value);
      return Promise.resolve();
    },
  };
}

/** Asks the browser not to evict our data (Chrome on Android grants this to installed apps). */
export async function requestPersistentStorage(nav: Navigator): Promise<boolean> {
  try {
    if (!('storage' in nav) || typeof nav.storage.persist !== 'function') {
      return false;
    }
    if (await nav.storage.persisted()) {
      return true;
    }
    return await nav.storage.persist();
  } catch {
    return false;
  }
}
