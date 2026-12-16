// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { cacheName, chooseStrategy, staleCaches } from '../sw/routing';

const origin = 'https://app.example.test';
const precached = new Set(['/index.html', '/assets/index-abc.js']);
const req = (url: string, mode = 'no-cors', method = 'GET') => ({ url, mode, method });

describe('service worker routing', () => {
  it('never handles API calls, even navigations', () => {
    expect(chooseStrategy(req(`${origin}/api/shifts`), origin, precached)).toBe('bypass');
    expect(chooseStrategy(req(`${origin}/api`, 'navigate'), origin, precached)).toBe('bypass');
  });

  it('never handles other origins or non-GET requests', () => {
    expect(chooseStrategy(req('https://cdn.example.test/assets/index-abc.js'), origin, precached)).toBe('bypass');
    expect(chooseStrategy(req(`${origin}/assets/index-abc.js`, 'cors', 'POST'), origin, precached)).toBe('bypass');
  });

  it('serves navigations network-first with the cached shell as fallback', () => {
    expect(chooseStrategy(req(`${origin}/`, 'navigate'), origin, precached)).toBe('navigation');
  });

  it('serves precached assets cache-first and leaves others alone', () => {
    expect(chooseStrategy(req(`${origin}/assets/index-abc.js`), origin, precached)).toBe('cache-first');
    expect(chooseStrategy(req(`${origin}/assets/other.js`), origin, precached)).toBe('bypass');
  });

  it('deletes only older shell caches', () => {
    const current = cacheName('v2');
    expect(staleCaches([cacheName('v1'), current, 'shift-queue'], current)).toEqual([cacheName('v1')]);
  });
});
