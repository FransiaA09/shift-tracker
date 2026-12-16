import { describe, expect, it, vi } from 'vitest';
import { ApiError, createApi, NetworkError } from './client';

describe('api client', () => {
  it('sends JSON with same-origin credentials and parses the reply', async () => {
    const fetchMock = vi.fn((_input: string, _init?: RequestInit) => Promise.resolve(new Response(JSON.stringify({ username: 'u' }), { status: 200 })));
    const api = createApi(fetchMock);
    await expect(api.me()).resolves.toEqual({ username: 'u' });
    const [path, init] = fetchMock.mock.calls[0] ?? [];
    expect(path).toBe('/api/auth/me');
    expect(init?.credentials).toBe('same-origin');
  });

  it('PUTs a shift to its own id (idempotent upsert)', async () => {
    const fetchMock = vi.fn((_input: string, _init?: RequestInit) => Promise.resolve(new Response('{}', { status: 200 })));
    const api = createApi(fetchMock);
    await api.putShift({ id: 'abc', workplace_id: 'w', start_utc: 's', end_utc: null, break_minutes: 0, source: 'clock', note: null });
    const [path, init] = fetchMock.mock.calls[0] ?? [];
    expect(path).toBe('/api/shifts/abc');
    expect(init?.method).toBe('PUT');
    expect(JSON.parse(String(init?.body))).toMatchObject({ id: 'abc', end_utc: null });
  });

  it('maps error bodies to ApiError with the contract code', async () => {
    const api = createApi(() =>
      Promise.resolve(new Response(JSON.stringify({ error: 'open_shift_exists', open_shift_id: 'x' }), { status: 409 })),
    );
    const error = await api.openShift().catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect((error as ApiError).code).toBe('open_shift_exists');
    expect((error as ApiError).body['open_shift_id']).toBe('x');
  });

  it('keeps the status when the error body is not JSON', async () => {
    const api = createApi(() => Promise.resolve(new Response('<html>', { status: 502 })));
    const error = await api.me().catch((e: unknown) => e);
    expect((error as ApiError).status).toBe(502);
    expect((error as ApiError).code).toBe('http_502');
  });

  it('turns fetch failures into NetworkError', async () => {
    const api = createApi(() => Promise.reject(new TypeError('Failed to fetch')));
    await expect(api.me()).rejects.toBeInstanceOf(NetworkError);
  });

  it('builds query strings for shifts, totals and holidays', async () => {
    const fetchMock = vi.fn((_input: string, _init?: RequestInit) => Promise.resolve(new Response('[]', { status: 200 })));
    const api = createApi(fetchMock);
    await api.listShifts('2026-12-01', '2026-12-31');
    await api.totals('2026-12');
    await api.holidays(2026);
    expect(fetchMock.mock.calls.map((c) => c[0])).toEqual([
      '/api/shifts?from=2026-12-01&to=2026-12-31',
      '/api/totals?month=2026-12',
      '/api/holidays?year=2026',
    ]);
  });
});
