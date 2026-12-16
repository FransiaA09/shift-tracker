/**
 * Registers the hand-written service worker (built from sw/sw.ts to /sw.js).
 * Production builds only: the dev server does not emit /sw.js.
 */
export function registerServiceWorker(nav: Navigator, isProduction: boolean): Promise<ServiceWorkerRegistration> | null {
  if (!isProduction || !('serviceWorker' in nav)) {
    return null;
  }
  return nav.serviceWorker.register('/sw.js', { scope: '/' });
}
