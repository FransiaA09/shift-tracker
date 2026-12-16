import { useSyncExternalStore } from 'react';
import { routeFromHash, routeParam, type RouteDef } from './routes';

function subscribe(onChange: () => void): () => void {
  window.addEventListener('hashchange', onChange);
  return () => {
    window.removeEventListener('hashchange', onChange);
  };
}

function getHash(): string {
  return window.location.hash;
}

/** Hash-based routing: works on any static host and inside the service worker shell. */
export function useHashRoute(): RouteDef {
  const hash = useSyncExternalStore(subscribe, getHash, () => '');
  return routeFromHash(hash);
}

/** The route's parameter segment (e.g. the week's Sunday), '' when absent. */
export function useHashParam(): string {
  const hash = useSyncExternalStore(subscribe, getHash, () => '');
  return routeParam(hash);
}
