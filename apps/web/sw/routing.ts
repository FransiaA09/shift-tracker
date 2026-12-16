/**
 * Pure request-routing decisions for the service worker, unit-tested without a worker runtime.
 *
 * - API calls are never cached: the server is the source of truth, and the offline
 *   shift queue (T2.3) lives in IndexedDB, not in the HTTP cache.
 * - Other origins are never touched (there should be none: CSP allows 'self' only).
 */
export type Strategy = 'bypass' | 'navigation' | 'cache-first';

export interface RequestInfo {
  readonly method: string;
  readonly url: string;
  readonly mode: string;
}

export const NAVIGATION_FALLBACK = '/index.html';
export const NAVIGATION_TIMEOUT_MS = 4000;
export const CACHE_PREFIX = 'shift-tracker-shell-';

export function chooseStrategy(request: RequestInfo, origin: string, precached: ReadonlySet<string>): Strategy {
  if (request.method !== 'GET') {
    return 'bypass';
  }
  const url = new URL(request.url);
  if (url.origin !== origin) {
    return 'bypass';
  }
  if (url.pathname === '/api' || url.pathname.startsWith('/api/')) {
    return 'bypass';
  }
  if (request.mode === 'navigate') {
    return 'navigation';
  }
  if (precached.has(url.pathname)) {
    return 'cache-first';
  }
  return 'bypass';
}

export function cacheName(version: string): string {
  return `${CACHE_PREFIX}${version}`;
}

/** Old shell caches to delete on activation; caches of other features are left alone. */
export function staleCaches(existing: readonly string[], current: string): string[] {
  return existing.filter((name) => name.startsWith(CACHE_PREFIX) && name !== current);
}
