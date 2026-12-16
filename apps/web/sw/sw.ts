/// <reference lib="webworker" />
/**
 * Hand-written service worker: precaches the app shell so the installed PWA opens
 * offline. Built to /sw.js by build/pwa-shell.ts, which replaces the two tokens below.
 */
import { NAVIGATION_FALLBACK, NAVIGATION_TIMEOUT_MS, cacheName, chooseStrategy, staleCaches } from './routing';

declare const self: ServiceWorkerGlobalScope;
declare const __PRECACHE_URLS__: readonly string[];
declare const __CACHE_VERSION__: string;

const PRECACHE: readonly string[] = __PRECACHE_URLS__;
const CACHE = cacheName(__CACHE_VERSION__);
const PRECACHED = new Set(PRECACHE);

self.addEventListener('install', (event) => {
  event.waitUntil(
    (async () => {
      const cache = await caches.open(CACHE);
      await cache.addAll(PRECACHE.map((url) => new Request(url, { cache: 'reload' })));
      await self.skipWaiting();
    })(),
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    (async () => {
      const names = await caches.keys();
      await Promise.all(staleCaches(names, CACHE).map((name) => caches.delete(name)));
      await self.clients.claim();
    })(),
  );
});

async function networkWithTimeout(request: Request): Promise<Response> {
  const controller = new AbortController();
  const timer = setTimeout(() => {
    controller.abort();
  }, NAVIGATION_TIMEOUT_MS);
  try {
    return await fetch(request, { signal: controller.signal });
  } finally {
    clearTimeout(timer);
  }
}

async function handleNavigation(request: Request): Promise<Response> {
  try {
    const response = await networkWithTimeout(request);
    if (response.ok) {
      return response;
    }
  } catch {
    // Offline or slow: fall through to the cached shell.
  }
  const cached = await caches.match(NAVIGATION_FALLBACK, { cacheName: CACHE });
  return cached ?? Response.error();
}

async function handleCacheFirst(request: Request): Promise<Response> {
  const cached = await caches.match(request, { cacheName: CACHE });
  return cached ?? fetch(request);
}

self.addEventListener('fetch', (event) => {
  const { request } = event;
  const strategy = chooseStrategy(
    { method: request.method, url: request.url, mode: request.mode },
    self.location.origin,
    PRECACHED,
  );
  if (strategy === 'navigation') {
    event.respondWith(handleNavigation(request));
  } else if (strategy === 'cache-first') {
    event.respondWith(handleCacheFirst(request));
  }
  // 'bypass': the browser handles the request normally.
});
