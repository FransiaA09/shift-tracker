/**
 * API types for Release 1, written by hand from docs/api-contract.md.
 * Temporary: replace with types generated from api/openapi.json once the backend publishes it.
 * Money in integer agorot, durations in integer minutes, instants as ISO-8601 UTC strings.
 */

/** Workplace ids are server-assigned integers; shift ids are client UUID strings. */
export type WorkplaceId = number;

export type ScheduleType = 'shift_based' | 'day_five_day';

export interface Workplace {
  readonly id: WorkplaceId;
  readonly name: string;
  readonly colour: string;
  readonly schedule_type: ScheduleType;
  readonly week_days: 5 | 6;
  readonly start_date: string;
  readonly daily_standard_minutes: number | null;
  readonly travel_enabled: boolean;
  readonly travel_monthly_agorot: number;
  readonly ni_enabled: boolean;
  readonly health_enabled: boolean;
  readonly archived: boolean;
  readonly current_rate_agorot: number | null;
  /** Computed by the server from the parameter file; never derived in the browser. */
  readonly below_minimum_wage?: boolean;
}

export type WorkplaceInput = Omit<Workplace, 'id' | 'archived' | 'current_rate_agorot' | 'below_minimum_wage'>;

export interface Rate {
  readonly effective_from: string;
  readonly hourly_rate_agorot: number;
}

export type ShiftSource = 'clock' | 'manual';

export interface Shift {
  readonly id: string;
  readonly workplace_id: WorkplaceId;
  readonly start_utc: string;
  readonly end_utc: string | null;
  readonly break_minutes: number;
  readonly source: ShiftSource;
  readonly note: string | null;
  readonly updated_at?: string;
}

export type ShiftInput = Omit<Shift, 'updated_at'>;

export interface OvertimeBucket {
  readonly rate_bp: number;
  readonly minutes: number;
}

export interface WeekTotals {
  readonly week_start: string;
  readonly worked_minutes: number;
  readonly gross_agorot: number;
}

export interface WorkplaceTotals {
  readonly workplace_id: WorkplaceId;
  readonly worked_minutes: number;
  readonly regular_minutes: number;
  readonly overtime_minutes: readonly OvertimeBucket[];
  readonly gross_agorot: number;
  readonly weeks: readonly WeekTotals[];
}

export interface MonthTotals {
  readonly month: string;
  readonly workplaces: readonly WorkplaceTotals[];
  readonly combined: { readonly worked_minutes: number; readonly gross_agorot: number; readonly weeks: readonly WeekTotals[] };
  readonly params_version: string;
  readonly unverified_params: readonly string[];
}

export interface Holiday {
  readonly date: string;
  readonly key: string;
  readonly name_he: string;
  readonly kind: string;
}

export interface Me {
  readonly username: string;
}
