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
  /** Six-day week: the day before the rest day (null = law). */
  readonly daily_standard_before_rest_minutes: number | null;
  /** Weekly rest window, local time; null = the whole Saturday. */
  readonly rest_window: RestWindow | null;
  readonly weekly_counts_all_hours: boolean;
  readonly ignore_night_day_standard: boolean;
  readonly travel_enabled: boolean;
  readonly travel_monthly_agorot: number;
  readonly ni_enabled: boolean;
  readonly health_enabled: boolean;
  readonly archived: boolean;
  readonly current_rate_agorot: number | null;
  /** Computed by the server from the parameter file; never derived in the browser. */
  readonly below_minimum_wage?: boolean;
  readonly pay_rules: readonly PayRule[];
}

/** Days 0 = Sunday … 6 = Saturday; minutes 0..1439; end exclusive; may wrap past Saturday. */
export interface RestWindow {
  readonly start_day: number;
  readonly start_minute: number;
  readonly end_day: number;
  readonly end_minute: number;
}

export type PayRuleKind = 'daily_overtime' | 'weekly_overtime' | 'rest_day' | 'rest_overtime' | 'night' | 'holiday';

/** Contract override of a legal rate; kinds not listed use the law's defaults. */
export interface PayRule {
  readonly kind: PayRuleKind;
  /** Overtime kinds only: where the tier starts (daily/rest) or the weekly standard; null otherwise. */
  readonly after_minutes: number | null;
  readonly percent_bp: number;
}

type ContractTermKeys = 'daily_standard_before_rest_minutes' | 'rest_window' | 'weekly_counts_all_hours' | 'ignore_night_day_standard' | 'pay_rules';

/** POST/PUT body: contract terms are optional (absent on PUT = keep; pay_rules present = replace all). */
export type WorkplaceInput = Omit<Workplace, 'id' | 'archived' | 'current_rate_agorot' | 'below_minimum_wage' | ContractTermKeys> &
  Partial<Pick<Workplace, ContractTermKeys>>;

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
