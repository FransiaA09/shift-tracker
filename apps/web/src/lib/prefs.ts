import type { Workplace } from '../api/types';

/** Small device-local preferences in localStorage (not secrets, not shift data). */
const KEYS = {
  lastWorkplace: 'st.last_workplace',
  workplaces: 'st.workplaces_cache',
  signedIn: 'st.signed_in',
} as const;

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string | null): void {
  try {
    if (value === null) {
      localStorage.removeItem(key);
    } else {
      localStorage.setItem(key, value);
    }
  } catch {
    // Storage full or blocked: preferences are optional.
  }
}

export const prefs = {
  lastWorkplace: (): string | null => read(KEYS.lastWorkplace),
  setLastWorkplace: (id: string): void => {
    write(KEYS.lastWorkplace, id);
  },
  /** Last workplace list seen online, so the clock works offline. */
  cachedWorkplaces: (): Workplace[] => {
    const raw = read(KEYS.workplaces);
    if (raw === null) {
      return [];
    }
    try {
      const parsed: unknown = JSON.parse(raw);
      return Array.isArray(parsed) ? (parsed as Workplace[]) : [];
    } catch {
      return [];
    }
  },
  setCachedWorkplaces: (list: readonly Workplace[]): void => {
    write(KEYS.workplaces, JSON.stringify(list));
  },
  wasSignedIn: (): boolean => read(KEYS.signedIn) === '1',
  setSignedIn: (value: boolean): void => {
    write(KEYS.signedIn, value ? '1' : null);
  },
};

/** The workplace the clock and the form open on: the last used one if still active, else the first active. */
export function defaultWorkplaceId(list: readonly Workplace[]): string {
  const active = list.filter((w) => !w.archived);
  const last = prefs.lastWorkplace();
  return active.find((w) => w.id === last)?.id ?? active[0]?.id ?? '';
}
