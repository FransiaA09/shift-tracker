/**
 * In-memory fake of docs/api-contract.md for tests (mocked fetch). It mirrors the contract's
 * observable behaviour: idempotent PUT, 409 on a second open shift, soft delete, 401 without a session.
 */
import { createApi, type FetchLike } from '../api/client';
import type { Bonus, BonusInput, DayMark, EstimateMonth, EstimateYear, Holiday, MonthTotals, Rate, Shift, TaxProfile, TravelEntry, Workplace, WorkplaceId, WorkplaceInput } from '../api/types';
import { Outbox } from '../offline/outbox';
import { memoryStorage, type OutboxStorage } from '../offline/storage';
import type { Services } from '../services';

export interface Call {
  readonly method: string;
  readonly path: string;
  readonly body: unknown;
}

export interface FakeServerOptions {
  /** Test fixture: the server-side minimum rate used to set below_minimum_wage. */
  readonly minimumRateAgorot?: number;
  readonly authed?: boolean;
}

export function workplaceFixture(patch: Partial<Workplace> = {}): Workplace {
  return {
    id: 1,
    name: 'Alpha',
    colour: '#1f6fb2',
    schedule_type: 'shift_based',
    week_days: 6,
    start_date: '2025-01-01',
    daily_standard_minutes: null,
    daily_standard_before_rest_minutes: null,
    rest_window: null,
    weekly_counts_all_hours: false,
    night_day_standard_minutes: null,
    travel_enabled: false,
    travel_monthly_agorot: 0,
    ni_enabled: true,
    health_enabled: true,
    shift_work_credit_enabled: false,
    main_employer: false,
    archived: false,
    current_rate_agorot: 5000,
    below_minimum_wage: false,
    pay_rules: [],
    ...patch,
  };
}

export function createFakeServer(options: FakeServerOptions = {}) {
  const state = {
    online: true,
    authed: options.authed ?? true,
    username: 'owner',
    password: 'correct horse',
    phrase: 'alpha beta gamma',
    workplaces: [] as Workplace[],
    rates: new Map<WorkplaceId, Rate[]>(),
    travel: new Map<WorkplaceId, TravelEntry[]>(),
    taxProfiles: new Map<number, number | null>(),
    bonuses: [] as Bonus[],
    dayMarks: [] as DayMark[],
    shifts: new Map<string, Shift>(),
    deleted: new Set<string>(),
    holidays: [] as Holiday[],
    totals: null as MonthTotals | null,
    /** Answer for `GET /api/totals?from&to` (month, from and to are filled in from the query). */
    rangeTotals: null as Omit<MonthTotals, 'month'> | null,
    /** Estimate fixtures; credit points come from taxProfiles (missing year = `missing_inputs: ["credit_points"]`). */
    estimate: null as EstimateMonth | null,
    estimateYear: null as EstimateYear | null,
    calls: [] as Call[],
    nextId: 1,
    /** Force the next responses for a path prefix to this status (e.g. 500). */
    failWith: null as number | null,
  };
  const minimum = options.minimumRateAgorot ?? 0;

  const currentRate = (id: WorkplaceId): number | null => {
    const list = state.rates.get(id) ?? [];
    const sorted = [...list].sort((a, b) => b.effective_from.localeCompare(a.effective_from));
    return sorted[0]?.hourly_rate_agorot ?? null;
  };
  /** Simplified: the latest entry is the one in force (fixtures do not use future dates). */
  const currentTravel = (id: WorkplaceId): number => {
    const list = state.travel.get(id) ?? [];
    const sorted = [...list].sort((a, b) => b.effective_from.localeCompare(a.effective_from));
    return sorted[0]?.monthly_amount_agorot ?? 0;
  };
  const view = (w: Workplace): Workplace => {
    const rate = currentRate(w.id);
    return {
      ...w,
      current_rate_agorot: rate,
      below_minimum_wage: rate !== null && rate < minimum,
      travel_monthly_agorot: currentTravel(w.id),
    };
  };
  const writeTravel = (id: WorkplaceId, entry: TravelEntry): void => {
    state.travel.set(id, [...(state.travel.get(id) ?? []).filter((e) => e.effective_from !== entry.effective_from), entry]);
  };
  /** Optional paid_on and note are absent from the JSON body when not given. */
  const bonusFrom = (body: unknown, id: number): Bonus => {
    const b = body as Omit<BonusInput, 'paid_on' | 'note'> & Partial<Pick<BonusInput, 'paid_on' | 'note'>>;
    return { ...b, paid_on: b.paid_on ?? null, note: b.note ?? null, id };
  };
  /** Like the API: main_employer true on one workplace clears it on the others. */
  const claimMain = (id: WorkplaceId): void => {
    state.workplaces = state.workplaces.map((w) => (w.id === id ? w : { ...w, main_employer: false }));
  };

  const json = (status: number, body: unknown): Response =>
    new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
  const empty = (status = 204): Response => new Response(null, { status });
  const error = (status: number, code: string, extra: Record<string, unknown> = {}): Response =>
    json(status, { error: code, message: code, ...extra });

  const fetch: FetchLike = (input, init) => {
    const method = init?.method ?? 'GET';
    const body: unknown = typeof init?.body === 'string' ? JSON.parse(init.body) : undefined;
    const url = new URL(input, 'http://localhost');
    const path = url.pathname;
    state.calls.push({ method, path: `${path}${url.search}`, body });
    if (!state.online) {
      return Promise.reject(new TypeError('Failed to fetch'));
    }
    if (state.failWith !== null) {
      return Promise.resolve(error(state.failWith, 'server_error'));
    }
    return Promise.resolve(route(method, path, url.searchParams, body));
  };

  function route(method: string, path: string, query: URLSearchParams, body: unknown): Response {
    if (method === 'POST' && path === '/api/auth/login') {
      const b = body as { username: string; password: string };
      if (b.username === state.username && b.password === state.password) {
        state.authed = true;
        return empty();
      }
      return error(401, 'invalid_credentials');
    }
    if (method === 'POST' && path === '/api/auth/recover') {
      const b = body as { username: string; recovery_phrase: string; new_password: string };
      if (b.username === state.username && b.recovery_phrase === state.phrase) {
        state.password = b.new_password;
        state.phrase = 'delta epsilon zeta';
        state.authed = true; // the real API signs the caller in (T1.3)
        return json(200, { new_recovery_phrase: state.phrase });
      }
      return error(401, 'invalid_recovery');
    }
    if (!state.authed) {
      return error(401, 'unauthorized');
    }
    if (method === 'GET' && path === '/api/auth/me') {
      return json(200, { username: state.username });
    }
    if (method === 'POST' && (path === '/api/auth/logout' || path === '/api/auth/logout-all')) {
      state.authed = false;
      return empty();
    }
    if (method === 'POST' && path === '/api/auth/change-password') {
      const b = body as { current_password: string; new_password: string };
      if (b.current_password !== state.password) {
        return error(401, 'invalid_credentials');
      }
      state.password = b.new_password;
      return empty();
    }

    if (path === '/api/workplaces') {
      if (method === 'GET') {
        return json(200, state.workplaces.map(view));
      }
      const input = body as WorkplaceInput;
      const created: Workplace = {
        daily_standard_before_rest_minutes: null,
        rest_window: null,
        weekly_counts_all_hours: false,
        night_day_standard_minutes: null,
        pay_rules: [],
        shift_work_credit_enabled: false,
        main_employer: false,
        travel_monthly_agorot: 0,
        ...input,
        id: 100 + state.nextId++,
        archived: false,
        current_rate_agorot: null,
      };
      state.workplaces.push(created);
      if (created.main_employer) {
        claimMain(created.id);
      }
      if ((input.travel_monthly_agorot ?? 0) > 0) {
        writeTravel(created.id, { effective_from: input.start_date, monthly_amount_agorot: input.travel_monthly_agorot ?? 0 });
      }
      return json(201, view(created));
    }
    const wp = /^\/api\/workplaces\/([^/]+)(\/archive|\/rates|\/travel)?(?:\/([^/]+))?$/.exec(path);
    if (wp !== null) {
      const id = Number(wp[1]);
      const index = state.workplaces.findIndex((w) => w.id === id);
      const existing = state.workplaces[index];
      if (existing === undefined) {
        return error(404, 'not_found');
      }
      if (wp[2] === '/archive') {
        state.workplaces[index] = { ...existing, archived: true };
        return empty();
      }
      if (wp[2] === '/rates' && wp[3] !== undefined) {
        const from = decodeURIComponent(wp[3]);
        const list = state.rates.get(id) ?? [];
        if (!list.some((r) => r.effective_from === from)) {
          return error(404, 'rate_not_found');
        }
        if (method === 'DELETE') {
          state.rates.set(id, list.filter((r) => r.effective_from !== from));
          return empty();
        }
        const { hourly_rate_agorot } = body as { hourly_rate_agorot: number };
        state.rates.set(id, list.map((r) => (r.effective_from === from ? { ...r, hourly_rate_agorot } : r)));
        return json(200, view(existing));
      }
      if (wp[2] === '/rates') {
        if (method === 'GET') {
          return json(200, state.rates.get(id) ?? []);
        }
        const rate = body as Rate;
        state.rates.set(id, [...(state.rates.get(id) ?? []).filter((r) => r.effective_from !== rate.effective_from), rate]);
        return json(201, view(existing));
      }
      if (wp[2] === '/travel' && wp[3] !== undefined) {
        const from = decodeURIComponent(wp[3]);
        const list = state.travel.get(id) ?? [];
        if (!list.some((e) => e.effective_from === from)) {
          return error(404, 'travel_not_found');
        }
        if (method === 'DELETE') {
          state.travel.set(id, list.filter((e) => e.effective_from !== from));
          return empty();
        }
        const { monthly_amount_agorot } = body as { monthly_amount_agorot: number };
        writeTravel(id, { effective_from: from, monthly_amount_agorot });
        return json(200, view(existing));
      }
      if (wp[2] === '/travel') {
        if (method === 'GET') {
          return json(200, [...(state.travel.get(id) ?? [])].sort((a, b) => a.effective_from.localeCompare(b.effective_from)));
        }
        writeTravel(id, body as TravelEntry);
        return json(201, view(existing));
      }
      // Absent optional fields on PUT keep their stored values (spread skips missing keys).
      const input = body as WorkplaceInput;
      const updated: Workplace = { ...existing, ...input };
      state.workplaces[index] = updated;
      if (updated.main_employer) {
        claimMain(id);
      }
      const amount = input.travel_monthly_agorot;
      if (amount !== undefined && amount !== currentTravel(id)) {
        // Simplified: the API writes from the first day of the current month.
        writeTravel(id, { effective_from: `${new Date().toISOString().slice(0, 7)}-01`, monthly_amount_agorot: amount });
      }
      return json(200, view(updated));
    }

    if (method === 'GET' && path === '/api/tax-profile') {
      const rows: TaxProfile[] = [...state.taxProfiles.entries()]
        .sort(([a], [b]) => a - b)
        .map(([tax_year, credit_points_hundredths]) => ({ tax_year, credit_points_hundredths }));
      return json(200, rows);
    }
    const tp = /^\/api\/tax-profile\/(\d+)$/.exec(path);
    if (tp !== null) {
      const year = Number(tp[1]);
      if (method === 'PUT') {
        const { credit_points_hundredths } = body as { credit_points_hundredths: number | null };
        if (credit_points_hundredths !== null && (credit_points_hundredths < 0 || credit_points_hundredths > 10_000)) {
          return error(422, 'invalid_credit_points');
        }
        state.taxProfiles.set(year, credit_points_hundredths);
      }
      return json(200, { tax_year: year, credit_points_hundredths: state.taxProfiles.get(year) ?? null });
    }
    if (path === '/api/bonuses') {
      if (method === 'GET') {
        const month = query.get('month');
        return json(200, state.bonuses.filter((b) => month === null || b.month === month));
      }
      const created = bonusFrom(body, state.nextId++);
      state.bonuses.push(created);
      return json(201, created);
    }
    const bn = /^\/api\/bonuses\/(\d+)$/.exec(path);
    if (bn !== null) {
      const id = Number(bn[1]);
      if (!state.bonuses.some((b) => b.id === id)) {
        return error(404, 'bonus_not_found');
      }
      if (method === 'DELETE') {
        state.bonuses = state.bonuses.filter((b) => b.id !== id);
        return empty();
      }
      const updated = bonusFrom(body, id);
      state.bonuses = state.bonuses.map((b) => (b.id === id ? updated : b));
      return json(200, updated);
    }

    if (path === '/api/day-marks') {
      if (method === 'GET') {
        const from = query.get('from') ?? '';
        const to = query.get('to') ?? '9999';
        return json(200, state.dayMarks.filter((m) => m.date >= from && m.date <= to));
      }
      const input = body as Omit<DayMark, 'id'>;
      const existing = state.dayMarks.find((m) => m.date === input.date && m.kind === input.kind && m.workplace_id === (input.workplace_id ?? null));
      const mark: DayMark = { id: existing?.id ?? state.nextId++, date: input.date, kind: input.kind, workplace_id: input.workplace_id ?? null, note: input.note ?? null };
      state.dayMarks = [...state.dayMarks.filter((m) => m.id !== mark.id), mark];
      return json(existing === undefined ? 201 : 200, mark);
    }
    const dm = /^\/api\/day-marks\/(\d+)$/.exec(path);
    if (dm !== null) {
      const id = Number(dm[1]);
      if (!state.dayMarks.some((m) => m.id === id)) {
        return error(404, 'day_mark_not_found');
      }
      if (method === 'DELETE') {
        state.dayMarks = state.dayMarks.filter((m) => m.id !== id);
        return empty();
      }
      const input = body as Omit<DayMark, 'id'>;
      const updated: DayMark = { id, date: input.date, kind: input.kind, workplace_id: input.workplace_id ?? null, note: input.note ?? null };
      state.dayMarks = state.dayMarks.map((m) => (m.id === id ? updated : m));
      return json(200, updated);
    }

    if (method === 'GET' && path === '/api/shifts/open') {
      return json(200, [...state.shifts.values()].find((s) => s.end_utc === null) ?? null);
    }
    if (method === 'GET' && path === '/api/shifts') {
      // Simplified: UTC date prefix comparison is close enough for fixtures in the middle of a day.
      const from = query.get('from') ?? '';
      const to = query.get('to') ?? '';
      return json(
        200,
        [...state.shifts.values()].filter((s) => s.start_utc.slice(0, 10) >= from && s.start_utc.slice(0, 10) <= to),
      );
    }
    const sh = /^\/api\/shifts\/([^/]+)$/.exec(path);
    if (sh !== null) {
      const id = decodeURIComponent(sh[1] ?? '');
      if (method === 'DELETE') {
        state.shifts.delete(id);
        state.deleted.add(id);
        return empty();
      }
      const shift = body as Shift;
      // Like the real API (serde): a workplace_id that is not an integer is an invalid body.
      if (!Number.isInteger(shift.workplace_id)) {
        return error(422, 'invalid_body');
      }
      if (shift.end_utc === null) {
        const open = [...state.shifts.values()].find((s) => s.end_utc === null && s.id !== id);
        if (open !== undefined) {
          return error(409, 'open_shift_exists', { open_shift_id: open.id });
        }
      }
      const stored: Shift = { ...shift, updated_at: '2026-12-16T00:00:00Z' };
      state.shifts.set(id, stored);
      return json(200, stored);
    }

    if (method === 'GET' && path === '/api/totals') {
      const from = query.get('from');
      const to = query.get('to');
      if (from !== null && to !== null) {
        // Range form (e.g. one week): the fixture in state.rangeTotals, otherwise empty.
        const base = state.rangeTotals ?? {
          workplaces: [],
          combined: { worked_minutes: 0, gross_agorot: 0, weeks: [] },
          params_version: '2026.2',
          unverified_params: [],
        };
        return json(200, { ...base, month: null, from, to });
      }
      if (state.totals === null) {
        return json(200, {
          month: query.get('month') ?? '',
          workplaces: [],
          combined: { worked_minutes: 0, gross_agorot: 0, weeks: [] },
          params_version: '2026.2',
          unverified_params: [],
        });
      }
      return json(200, { ...state.totals, month: query.get('month') ?? state.totals.month });
    }
    if (method === 'GET' && path === '/api/estimate') {
      // Like the API: no tax figure without credit points for the month's year; inputs still returned.
      const month = query.get('month') ?? '';
      const year = Number(month.slice(0, 4));
      const points = state.taxProfiles.get(year) ?? null;
      const base: EstimateMonth = state.estimate ?? {
        month,
        tax_year: year,
        credit_points_hundredths: null,
        missing_inputs: [],
        inputs: [],
        combined_estimate: null,
        per_employer_estimate: null,
        per_employer_setup: null,
        params_version: '2026.2',
        unverified_params: [],
      };
      if (points === null) {
        return json(200, {
          ...base,
          month,
          tax_year: year,
          credit_points_hundredths: null,
          missing_inputs: ['credit_points'],
          combined_estimate: null,
          per_employer_estimate: null,
          per_employer_setup: null,
        });
      }
      return json(200, { ...base, month, tax_year: year, credit_points_hundredths: points, missing_inputs: [] });
    }
    if (method === 'GET' && path === '/api/estimate/year') {
      const year = Number(query.get('year') ?? '');
      const points = state.taxProfiles.get(year) ?? null;
      const base: EstimateYear = state.estimateYear ?? {
        year,
        credit_points_hundredths: null,
        missing_inputs: [],
        months: [],
        annual_estimate: null,
        params_version: '2026.2',
        unverified_params: [],
      };
      if (points === null) {
        return json(200, { ...base, year, credit_points_hundredths: null, missing_inputs: ['credit_points'], months: [], annual_estimate: null });
      }
      return json(200, { ...base, year, credit_points_hundredths: points, missing_inputs: [] });
    }
    if (method === 'GET' && path === '/api/export') {
      const format = query.get('format');
      if (format !== 'json' && format !== 'csv') {
        return error(422, 'invalid_query');
      }
      return new Response(format === 'csv' ? 'table,id\n' : '{}', {
        status: 200,
        headers: {
          'content-type': format === 'csv' ? 'text/csv' : 'application/json',
          'content-disposition': `attachment; filename="export.${format}"`,
        },
      });
    }
    const pdf = /^\/api\/months\/(\d{4}-\d{2})\/pdf$/.exec(path);
    if (method === 'GET' && pdf !== null) {
      return new Response('%PDF-1.7', {
        status: 200,
        headers: { 'content-type': 'application/pdf', 'content-disposition': `attachment; filename="month-${pdf[1] ?? ''}.pdf"` },
      });
    }
    if (method === 'GET' && path === '/api/holidays') {
      const year = query.get('year') ?? '';
      return json(200, state.holidays.filter((h) => h.date.startsWith(year)));
    }
    return error(404, 'not_found');
  }

  return { state, fetch };
}

export type FakeServer = ReturnType<typeof createFakeServer>;

export async function createTestServices(
  server: FakeServer,
  storage: OutboxStorage = memoryStorage(),
  now: () => number = Date.now,
): Promise<Services> {
  const api = createApi(server.fetch);
  const outbox = await Outbox.open(storage, api, now);
  let n = 0;
  return {
    api,
    outbox,
    now,
    newId: () => {
      n += 1;
      return `00000000-0000-4000-8000-${String(n).padStart(12, '0')}`;
    },
  };
}
