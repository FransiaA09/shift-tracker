import type {
  Bonus,
  BonusId,
  EstimateMonth,
  EstimateYear,
  BonusInput,
  DayMark,
  DayMarkId,
  DayMarkInput,
  Holiday,
  Me,
  MonthTotals,
  RangeTotals,
  Rate,
  Shift,
  ShiftInput,
  TaxProfile,
  TravelEntry,
  Workplace,
  WorkplaceId,
  WorkplaceInput,
} from './types';

/** An HTTP error response from the API (status >= 400), with the contract's error code when present. */
export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly body: Readonly<Record<string, unknown>>;

  constructor(status: number, body: Readonly<Record<string, unknown>>) {
    const code = typeof body['error'] === 'string' ? body['error'] : `http_${status}`;
    super(code);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
    this.body = body;
  }
}

/** The request never reached the server (offline, tunnel down, DNS). */
export class NetworkError extends Error {
  constructor(cause: unknown) {
    super('network', { cause });
    this.name = 'NetworkError';
  }
}

export type ExportFormat = 'json' | 'csv';

export interface DownloadedFile {
  readonly blob: Blob;
  readonly filename: string | null;
}

/** The file name of a `Content-Disposition` header (plain `filename=` only), without any path part. */
export function filenameFrom(header: string | null): string | null {
  if (header === null) {
    return null;
  }
  const match = /filename\s*=\s*"?([^";]+)"?/i.exec(header);
  const name = match?.[1]?.trim().split(/[\\/]/).pop() ?? '';
  return name === '' ? null : name;
}

export type FetchLike = (input: string, init?: RequestInit) => Promise<Response>;

/** Thin typed client for docs/api-contract.md. Same origin: Vercel or Caddy forwards /api/*. */
export function createApi(fetchImpl: FetchLike) {
  async function request(method: string, path: string, body?: unknown, accept = 'application/json'): Promise<Response> {
    const init: RequestInit = {
      method,
      credentials: 'same-origin',
      // Every answer is live data (e.g. the estimate right after a credit-point change): never the HTTP cache.
      cache: 'no-store',
      headers: body === undefined ? { accept } : { accept, 'content-type': 'application/json' },
    };
    if (body !== undefined) {
      init.body = JSON.stringify(body);
    }
    let response: Response;
    try {
      response = await fetchImpl(path, init);
    } catch (error) {
      throw new NetworkError(error);
    }
    if (!response.ok) {
      let parsed: Record<string, unknown> = {};
      try {
        const json: unknown = await response.json();
        if (typeof json === 'object' && json !== null) {
          parsed = json as Record<string, unknown>;
        }
      } catch {
        // Non-JSON error body (proxy page); the status is enough.
      }
      throw new ApiError(response.status, parsed);
    }
    return response;
  }

  async function json<T>(method: string, path: string, body?: unknown): Promise<T> {
    const response = await request(method, path, body);
    return (await response.json()) as T;
  }

  async function empty(method: string, path: string, body?: unknown): Promise<void> {
    await request(method, path, body);
  }

  /** A file answer (export, PDF): the body as a blob and the server's file name when it sends one. */
  async function file(path: string, accept: string): Promise<DownloadedFile> {
    const response = await request('GET', path, undefined, accept);
    return { blob: await response.blob(), filename: filenameFrom(response.headers.get('content-disposition')) };
  }

  const enc = encodeURIComponent;

  return {
    login: (username: string, password: string) => empty('POST', '/api/auth/login', { username, password }),
    logout: () => empty('POST', '/api/auth/logout'),
    logoutAll: () => empty('POST', '/api/auth/logout-all'),
    me: () => json<Me>('GET', '/api/auth/me'),
    changePassword: (current_password: string, new_password: string) =>
      empty('POST', '/api/auth/change-password', { current_password, new_password }),
    recover: (username: string, recovery_phrase: string, new_password: string) =>
      json<{ new_recovery_phrase: string }>('POST', '/api/auth/recover', { username, recovery_phrase, new_password }),

    listWorkplaces: () => json<Workplace[]>('GET', '/api/workplaces'),
    createWorkplace: (input: WorkplaceInput) => json<Workplace>('POST', '/api/workplaces', input),
    updateWorkplace: (id: WorkplaceId, input: WorkplaceInput) => json<Workplace>('PUT', `/api/workplaces/${id}`, input),
    archiveWorkplace: (id: WorkplaceId) => empty('POST', `/api/workplaces/${id}/archive`),
    listRates: (id: WorkplaceId) => json<Rate[]>('GET', `/api/workplaces/${id}/rates`),
    addRate: (id: WorkplaceId, rate: Rate) => json<Workplace>('POST', `/api/workplaces/${id}/rates`, rate),
    updateRate: (id: WorkplaceId, effectiveFrom: string, hourly_rate_agorot: number) =>
      json<Workplace>('PATCH', `/api/workplaces/${id}/rates/${enc(effectiveFrom)}`, { hourly_rate_agorot }),
    deleteRate: (id: WorkplaceId, effectiveFrom: string) => empty('DELETE', `/api/workplaces/${id}/rates/${enc(effectiveFrom)}`),
    listTravel: (id: WorkplaceId) => json<TravelEntry[]>('GET', `/api/workplaces/${id}/travel`),
    addTravel: (id: WorkplaceId, entry: TravelEntry) => json<Workplace>('POST', `/api/workplaces/${id}/travel`, entry),
    updateTravel: (id: WorkplaceId, effectiveFrom: string, monthly_amount_agorot: number) =>
      json<Workplace>('PATCH', `/api/workplaces/${id}/travel/${enc(effectiveFrom)}`, { monthly_amount_agorot }),
    deleteTravel: (id: WorkplaceId, effectiveFrom: string) => empty('DELETE', `/api/workplaces/${id}/travel/${enc(effectiveFrom)}`),

    listTaxProfiles: () => json<TaxProfile[]>('GET', '/api/tax-profile'),
    taxProfile: (year: number) => json<TaxProfile>('GET', `/api/tax-profile/${year}`),
    putTaxProfile: (year: number, credit_points_hundredths: number | null) =>
      json<TaxProfile>('PUT', `/api/tax-profile/${year}`, { credit_points_hundredths }),

    listBonuses: (month: string) => json<Bonus[]>('GET', `/api/bonuses?month=${enc(month)}`),
    createBonus: (input: BonusInput) => json<Bonus>('POST', '/api/bonuses', input),
    updateBonus: (id: BonusId, input: BonusInput) => json<Bonus>('PUT', `/api/bonuses/${id}`, input),
    deleteBonus: (id: BonusId) => empty('DELETE', `/api/bonuses/${id}`),

    listDayMarks: (from: string, to: string) => json<DayMark[]>('GET', `/api/day-marks?from=${enc(from)}&to=${enc(to)}`),
    createDayMark: (input: DayMarkInput) => json<DayMark>('POST', '/api/day-marks', input),
    updateDayMark: (id: DayMarkId, input: DayMarkInput) => json<DayMark>('PUT', `/api/day-marks/${id}`, input),
    deleteDayMark: (id: DayMarkId) => empty('DELETE', `/api/day-marks/${id}`),

    putShift: (shift: ShiftInput) => json<Shift>('PUT', `/api/shifts/${enc(shift.id)}`, shift),
    deleteShift: (id: string) => empty('DELETE', `/api/shifts/${enc(id)}`),
    listShifts: (from: string, to: string) => json<Shift[]>('GET', `/api/shifts?from=${enc(from)}&to=${enc(to)}`),
    openShift: () => json<Shift | null>('GET', '/api/shifts/open'),

    totals: (month: string) => json<MonthTotals>('GET', `/api/totals?month=${enc(month)}`),
    /** Totals for any period, e.g. one Sunday..Saturday week (computed by the server, ADR-0004). */
    totalsRange: (from: string, to: string) => json<RangeTotals>('GET', `/api/totals?from=${enc(from)}&to=${enc(to)}`),
    /** Net-income estimate for one month (crates/rules); figures are an estimate, never tax advice. */
    estimate: (month: string) => json<EstimateMonth>('GET', `/api/estimate?month=${enc(month)}`),
    estimateYear: (year: number) => json<EstimateYear>('GET', `/api/estimate/year?year=${year}`),
    holidays: (year: number) => json<Holiday[]>('GET', `/api/holidays?year=${year}`),

    /** Full data export (T4.5), same-origin with the session cookie. */
    exportData: (format: ExportFormat) =>
      file(`/api/export?format=${format}`, format === 'csv' ? 'text/csv' : 'application/json'),
    /** The month's Hebrew PDF, built from live data (D19). */
    monthPdf: (month: string) => file(`/api/months/${enc(month)}/pdf`, 'application/pdf'),
  };
}

export type Api = ReturnType<typeof createApi>;
