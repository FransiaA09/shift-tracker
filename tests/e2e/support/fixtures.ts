// Shared fixtures: an API helper on the page's own cookie jar (same origin, same session),
// per-test cleanup, and a same-origin guard on every page (the "no outside requests" check).
import { randomUUID } from 'node:crypto';
import { test as base, expect, type APIRequestContext, type APIResponse, type Locator, type Page } from '@playwright/test';
import { t } from './i18n';

export interface Workplace {
  id: number;
  name: string;
  ni_enabled: boolean;
  health_enabled: boolean;
  archived: boolean;
}

export interface Shift {
  id: string;
  workplace_id: number;
  start_utc: string;
  end_utc: string | null;
  break_minutes: number;
  source: string;
}

export interface DayMark {
  id: number;
  date: string;
  workplace_id: number | null;
  kind: 'vacation' | 'sick';
}

async function ok<T>(response: APIResponse, what: string): Promise<T> {
  if (!response.ok()) {
    throw new Error(`${what}: HTTP ${response.status()} ${await response.text()}`);
  }
  return (response.status() === 204 ? null : await response.json()) as T;
}

/** Thin client over the API contract (docs/api-contract.md), used for setup, checks and cleanup. */
export class Api {
  readonly createdWorkplaces: number[] = [];
  readonly createdShifts: string[] = [];
  readonly createdMarks: number[] = [];

  constructor(private readonly request: APIRequestContext) {}

  async createWorkplace(name: string, rateAgorot = 5_000): Promise<Workplace> {
    const w = await ok<Workplace>(
      await this.request.post('/api/workplaces', {
        data: {
          name,
          colour: '#1f7a8c',
          schedule_type: 'shift_based',
          week_days: 5,
          start_date: '2026-01-01',
          travel_enabled: false,
          ni_enabled: true,
          health_enabled: true,
        },
      }),
      'create workplace',
    );
    this.createdWorkplaces.push(w.id);
    await ok(await this.request.post(`/api/workplaces/${w.id}/rates`, { data: { effective_from: '2026-01-01', hourly_rate_agorot: rateAgorot } }), 'add rate');
    return w;
  }

  async workplaces(): Promise<Workplace[]> {
    return ok<Workplace[]>(await this.request.get('/api/workplaces'), 'list workplaces');
  }

  async workplaceByName(name: string): Promise<Workplace> {
    const found = (await this.workplaces()).find((w) => w.name === name);
    if (found === undefined) {
      throw new Error(`workplace ${name} not found`);
    }
    return found;
  }

  /** Records a workplace created through the UI so it is archived after the test. */
  track(workplace: Workplace): void {
    this.createdWorkplaces.push(workplace.id);
  }

  async putShift(workplaceId: number, startUtc: string, endUtc: string | null, breakMinutes = 0): Promise<Shift> {
    const id = randomUUID();
    const shift = await ok<Shift>(
      await this.request.put(`/api/shifts/${id}`, {
        data: { workplace_id: workplaceId, start_utc: startUtc, end_utc: endUtc, break_minutes: breakMinutes, source: 'manual', note: null },
      }),
      'put shift',
    );
    this.createdShifts.push(id);
    return shift;
  }

  /** Shifts of one workplace whose start falls on the given Asia/Jerusalem dates (inclusive). */
  async shiftsOf(workplaceId: number, from: string, to: string): Promise<Shift[]> {
    const all = await ok<Shift[]>(await this.request.get(`/api/shifts?from=${from}&to=${to}`), 'list shifts');
    const mine = all.filter((s) => s.workplace_id === workplaceId);
    for (const s of mine) {
      if (!this.createdShifts.includes(s.id)) {
        this.createdShifts.push(s.id);
      }
    }
    return mine;
  }

  async openShift(): Promise<Shift | null> {
    return ok<Shift | null>(await this.request.get('/api/shifts/open'), 'open shift');
  }

  /** Closes a shift left open by an earlier, interrupted run (one open shift per user). */
  async closeStrayOpenShift(): Promise<void> {
    const open = await this.openShift();
    if (open !== null) {
      const end = new Date(Math.max(Date.now(), Date.parse(open.start_utc) + 60_000)).toISOString().replace(/\.\d{3}Z$/, 'Z');
      await ok(
        await this.request.put(`/api/shifts/${open.id}`, {
          data: { workplace_id: open.workplace_id, start_utc: open.start_utc, end_utc: end, break_minutes: open.break_minutes, source: open.source, note: null },
        }),
        'close stray open shift',
      );
    }
  }

  async workedMinutes(workplaceId: number, from: string, to: string): Promise<number> {
    const totals = await ok<{ workplaces: { workplace_id: number; worked_minutes: number }[] }>(
      await this.request.get(`/api/totals?from=${from}&to=${to}`),
      'totals',
    );
    return totals.workplaces.find((w) => w.workplace_id === workplaceId)?.worked_minutes ?? 0;
  }

  async creditPoints(year: number): Promise<number | null> {
    const profile = await ok<{ credit_points_hundredths: number | null }>(await this.request.get(`/api/tax-profile/${year}`), 'tax profile');
    return profile.credit_points_hundredths;
  }

  async setCreditPoints(year: number, hundredths: number): Promise<void> {
    await ok(await this.request.put(`/api/tax-profile/${year}`, { data: { credit_points_hundredths: hundredths } }), 'set credit points');
  }

  async dayMarks(month: string): Promise<DayMark[]> {
    return ok<DayMark[]>(await this.request.get(`/api/day-marks?month=${month}`), 'day marks');
  }

  async cleanup(): Promise<void> {
    for (const id of this.createdMarks) {
      await this.request.delete(`/api/day-marks/${id}`);
    }
    for (const id of this.createdShifts) {
      await this.request.delete(`/api/shifts/${id}`);
    }
    for (const id of this.createdWorkplaces) {
      await this.request.post(`/api/workplaces/${id}/archive`);
    }
  }
}

/** A name no earlier run used, so reruns against the same database never collide. */
export function uniqueName(prefix: string): string {
  return `${prefix} ${Date.now().toString(36)}${Math.floor(Math.random() * 1296).toString(36)}`;
}

/** Press and hold the clock button for `ms` with a real pointer (mouse down, wait, mouse up). */
export async function hold(page: Page, name: string | RegExp, ms: number): Promise<void> {
  const button = page.getByRole('button', { name });
  await expect(button).toBeEnabled();
  const box = await button.boundingBox();
  if (box === null) {
    throw new Error('hold button has no box');
  }
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.waitForTimeout(ms);
  await page.mouse.up();
}

export const test = base.extend<{ api: Api; sameOriginOnly: void }>({
  api: async ({ page }, use) => {
    const api = new Api(page.request);
    await use(api);
    await api.cleanup();
  },
  // Every request a page makes must stay on the app's own origin (no analytics, ads, CDNs).
  sameOriginOnly: [
    async ({ page, baseURL }, use) => {
      const origin = new URL(baseURL ?? '').origin;
      const outside: string[] = [];
      page.on('request', (request) => {
        const url = new URL(request.url());
        if ((url.protocol === 'http:' || url.protocol === 'https:') && url.origin !== origin) {
          outside.push(request.url());
        }
      });
      await use();
      expect(outside, 'requests to another origin').toEqual([]);
    },
    { auto: true },
  ],
});

/**
 * Month totals on the entry screen show `hours` for the workplace: as its own line when the month
 * has several workplaces, or as the combined figure when it is the only one.
 */
export function totalsShowHours(page: Page, name: string, hours: string): Locator {
  const region = page.getByRole('region', { name: t('entry.totals_label') });
  // Strings isolate names and figures with invisible direction marks (U+2066..U+2069).
  const iso = '[\\u2066-\\u2069]*';
  const esc = (text: string): string => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return region
    .getByText(new RegExp(`${iso}${esc(name)}${iso}: ${iso}${esc(hours)}${iso}`))
    .or(region.locator('.stat-card-hours .stat-big', { hasText: new RegExp(`^${iso}${esc(hours)}${iso}$`) }))
    .first();
}

export { expect };
