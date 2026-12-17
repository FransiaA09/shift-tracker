import type { Api } from '../api/client';
import type { WorkplaceId } from '../api/types';
import { addDays, addMonths, weekStartOf } from '../lib/time';

/*
 * Data sources of the dashboard (T4.4). Every figure is a live server number from /api/totals and
 * /api/estimate (ADR-0004); this module only picks which server answer to show. There is no monthly
 * close (owner, scope change): every month, past or current, is read live.
 */

export interface WorkplaceHours {
  readonly workplaceId: WorkplaceId;
  readonly minutes: number;
}

/** One month as the dashboard shows it. Money in agorot, durations in minutes. */
export interface MonthSummary {
  readonly month: string;
  readonly taxYear: number;
  /** Income before tax. */
  readonly grossAgorot: number;
  /** What the gross covers: the estimate's gross (wages, bonuses, travel) or wages and bonuses only. */
  readonly grossKind: 'with_travel' | 'wages_bonus';
  /** Estimated net (הערכה); null when the credit points for the tax year are missing. */
  readonly netAgorot: number | null;
  readonly missingCreditPoints: boolean;
  readonly hours: readonly WorkplaceHours[];
}

export interface YearPoint {
  readonly month: string;
  readonly grossAgorot: number;
  readonly netAgorot: number;
}

export interface YearSeries {
  readonly year: number;
  readonly missingCreditPoints: boolean;
  readonly months: readonly YearPoint[];
}

/** One month: totals for the hours, the estimate for gross and net (no sums of our own beyond display). */
export async function loadMonthSummary(api: Api, month: string): Promise<MonthSummary> {
  const [totals, estimate] = await Promise.all([api.totals(month), api.estimate(month)]);
  const combined = estimate.combined_estimate;
  const missing = estimate.missing_inputs.includes('credit_points') || combined === null;
  return {
    month,
    taxYear: estimate.tax_year,
    // Without credit points the estimate has no gross line; fall back to the totals' wages + bonuses.
    grossAgorot: combined !== null ? combined.gross : totals.combined.gross_agorot + (totals.combined.bonus_agorot ?? 0),
    grossKind: combined !== null ? 'with_travel' : 'wages_bonus',
    netAgorot: missing ? null : combined.net,
    missingCreditPoints: missing,
    hours: totals.workplaces.map((w) => ({ workplaceId: w.workplace_id, minutes: w.worked_minutes })),
  };
}

/** Month-by-month gross and estimated net for a year, oldest month first. */
export async function loadYearSeries(api: Api, year: number): Promise<YearSeries> {
  const estimate = await api.estimateYear(year);
  const missing = estimate.missing_inputs.includes('credit_points');
  const months = estimate.months
    .map((m) => ({ month: m.month, grossAgorot: m.gross, netAgorot: m.net }))
    .sort((a, b) => a.month.localeCompare(b.month));
  return { year, missingCreditPoints: missing, months: missing ? [] : months };
}

/** Hours per workplace for the Sunday..Saturday week containing `date`. */
export async function loadWeekHours(api: Api, date: string): Promise<readonly WorkplaceHours[]> {
  const sunday = weekStartOf(date);
  const totals = await api.totalsRange(sunday, addDays(sunday, 6));
  return totals.workplaces.map((w) => ({ workplaceId: w.workplace_id, minutes: w.worked_minutes }));
}

/** The twelve YYYY-MM months of a year, January first (the chart's time axis). */
export function monthsOfYear(year: number): string[] {
  return Array.from({ length: 12 }, (_, i) => addMonths(`${String(year).padStart(4, '0')}-01`, i));
}
