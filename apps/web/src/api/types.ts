/**
 * API types for Release 1 and the Release 2 estimate inputs, written by hand from docs/api-contract.md.
 * api/openapi.json now exists; these are checked against it by hand until a generator is approved
 * (a codegen dev dependency needs an ADR/DEPS entry, rule 6).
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
  /** Regular minutes in a night shift before overtime; null = the law (7 h). */
  readonly night_day_standard_minutes: number | null;
  readonly travel_enabled: boolean;
  readonly travel_monthly_agorot: number;
  readonly ni_enabled: boolean;
  readonly health_enabled: boolean;
  /** Shift-work tax credit (D12); off by default. */
  readonly shift_work_credit_enabled: boolean;
  /** Credit points are claimed here (form 101); at most one workplace, the server clears the others. */
  readonly main_employer: boolean;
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

type OptionalInputKeys =
  | 'daily_standard_before_rest_minutes'
  | 'rest_window'
  | 'weekly_counts_all_hours'
  | 'night_day_standard_minutes'
  | 'pay_rules'
  | 'travel_monthly_agorot'
  | 'shift_work_credit_enabled'
  | 'main_employer';

/** POST/PUT body: these fields are optional (absent on PUT = keep; pay_rules present = replace all). */
export type WorkplaceInput = Omit<Workplace, 'id' | 'archived' | 'current_rate_agorot' | 'below_minimum_wage' | OptionalInputKeys> &
  Partial<Pick<Workplace, OptionalInputKeys>>;

export interface Rate {
  readonly effective_from: string;
  readonly hourly_rate_agorot: number;
  /** In responses (openapi `Rate`): against the minimum in force on effective_from; not sent in bodies. */
  readonly below_minimum_wage?: boolean;
}

/** One row of the travel history; 0 stops travel from that date. */
export interface TravelEntry {
  readonly effective_from: string;
  readonly monthly_amount_agorot: number;
}

/** Credit points per tax year in hundredths (225 = 2.25); null = not entered. */
export interface TaxProfile {
  readonly tax_year: number;
  readonly credit_points_hundredths: number | null;
}

export type BonusId = number;

/** A bonus belongs to the income of `month` (D4); `paid_on` lies inside that month. */
export interface Bonus {
  readonly id: BonusId;
  readonly workplace_id: WorkplaceId;
  readonly month: string;
  readonly paid_on: string | null;
  readonly amount_agorot: number;
  readonly note: string | null;
}

export type BonusInput = Omit<Bonus, 'id'>;

export type DayMarkId = number;
export type DayMarkKind = 'vacation' | 'sick';

/** A calendar mark only (T4.1, D18): no effect on pay, no balance kept. */
export interface DayMark {
  readonly id: DayMarkId;
  readonly date: string;
  /** Null: not tied to a workplace. */
  readonly workplace_id: WorkplaceId | null;
  readonly kind: DayMarkKind;
  readonly note: string | null;
}

export type DayMarkInput = Omit<DayMark, 'id'>;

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

export type BucketKind = 'overtime' | 'rest_day' | 'rest_day_overtime';

export interface OvertimeBucket {
  /** Absent in older fixtures; treat as 'overtime'. */
  readonly kind?: BucketKind;
  readonly rate_bp: number;
  readonly minutes: number;
}

/** One local date of one workplace, as computed by the server. */
export interface DayTotals {
  readonly date: string;
  readonly worked_minutes: number;
  readonly gross_agorot: number;
  readonly night_work?: boolean;
  readonly hourly_rate_agorot?: number | null;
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
  /** Wages only. */
  readonly gross_agorot: number;
  /** Bonuses of the months wholly inside the period; absent in older fixtures (= 0). */
  readonly bonus_agorot?: number;
  readonly weeks: readonly WeekTotals[];
  readonly days?: readonly DayTotals[];
}

export interface MonthTotals {
  readonly month: string;
  readonly workplaces: readonly WorkplaceTotals[];
  readonly combined: {
    readonly worked_minutes: number;
    readonly gross_agorot: number;
    readonly bonus_agorot?: number;
    readonly weeks: readonly WeekTotals[];
  };
  readonly params_version: string;
  readonly unverified_params: readonly string[];
}

/** `GET /api/totals?from&to`: same shape as a month, with `month` null. */
export type RangeTotals = Omit<MonthTotals, 'month'> & { readonly month: string | null; readonly from: string; readonly to: string };

export interface Holiday {
  readonly date: string;
  readonly key: string;
  readonly name_he: string;
  readonly kind: string;
}

export interface Me {
  readonly username: string;
}

/*
 * Net-income estimate (T3.2-T3.4), transcribed from api/openapi.json (EstimateMonth, EstimateYear and
 * their parts). Every amount is integer agorot even without the `_agorot` suffix; credit points are
 * hundredths. The browser only displays these numbers (ADR-0004).
 */

export type MissingInput = 'credit_points';

export interface DeductionFlags {
  readonly national_insurance: boolean;
  readonly health_tax: boolean;
}

/** One workplace's inputs for the month, as handed to crates/rules. */
export interface WorkplaceMonth {
  readonly workplace_id: WorkplaceId;
  readonly hours_gross: number;
  readonly bonuses: number;
  readonly travel_amount: number;
  readonly work_days: number;
  readonly deduct: DeductionFlags;
}

export interface TravelTaxTreatment {
  readonly income_tax: boolean;
  readonly national_insurance: boolean;
  readonly health_tax: boolean;
}

export interface TravelEstimate {
  readonly amount: number;
  readonly work_days: number;
  readonly cap: number;
  readonly over_cap: boolean;
  readonly tax_treatment: TravelTaxTreatment;
}

export interface ContributionLine {
  readonly kind: 'national_insurance' | 'health_tax';
  readonly insured_income: number;
  readonly reduced_slice: number;
  readonly full_slice: number;
  readonly above_ceiling: number;
  readonly reduced_rate_bp: number;
  readonly full_rate_bp: number;
  readonly applied: boolean;
  readonly amount: number;
}

/** Further fields may appear (openapi lists only these as required). */
export interface IncomeTaxEstimate {
  readonly period: 'monthly' | 'annual';
  readonly taxable_income: number;
  readonly estimated_tax: number;
  readonly credit_points: number;
  readonly bracket_tax?: number;
  readonly surtax?: number;
  readonly tax_before_credits?: number;
  readonly credit_value?: number;
  readonly credit_used?: number;
  readonly marginal_rate_bp?: number;
  readonly unverified_params?: readonly string[];
}

export interface EmployerWithholding {
  readonly basis: 'main' | 'secondary_max_rate' | 'secondary_coordinated';
  readonly stacked_above: number;
  readonly flat_rate_bp: number | null;
  readonly credit_points: number;
  readonly tax_before_credits: number;
  readonly credit_used: number;
  readonly national_insurance: ContributionLine;
  readonly health_tax: ContributionLine;
}

export interface WorkplaceLines {
  readonly workplace_id: WorkplaceId;
  readonly hours_gross: number;
  readonly bonuses: number;
  readonly travel: TravelEstimate;
  readonly gross: number;
  readonly taxable_income: number;
  readonly national_insurance_base: number;
  readonly health_tax_base: number;
  readonly income_tax: number;
  readonly national_insurance: number;
  readonly health_tax: number;
  readonly total_deductions: number;
  readonly net: number;
  readonly withholding: EmployerWithholding | null;
}

export interface CombinedDetail {
  readonly income_tax: IncomeTaxEstimate;
  readonly national_insurance: ContributionLine;
  readonly health_tax: ContributionLine;
}

/** A month estimate (הערכה) from crates/rules; never tax advice. */
export interface MonthEstimate {
  readonly model: 'combined' | 'per_employer';
  readonly workplaces: readonly WorkplaceLines[];
  readonly gross: number;
  readonly taxable_income: number;
  readonly income_tax: number;
  readonly national_insurance: number;
  readonly health_tax: number;
  readonly total_deductions: number;
  readonly net: number;
  readonly combined: CombinedDetail | null;
  readonly unverified_params: readonly string[];
}

export interface PerEmployerSetup {
  readonly main_workplace_id: WorkplaceId;
  readonly secondary: 'max_rate' | 'coordinated';
}

/** `GET /api/estimate?month=YYYY-MM`. */
export interface EstimateMonth {
  readonly month: string;
  readonly tax_year: number;
  readonly credit_points_hundredths: number | null;
  readonly missing_inputs: readonly MissingInput[];
  readonly inputs: readonly WorkplaceMonth[];
  readonly combined_estimate: MonthEstimate | null;
  readonly per_employer_estimate: MonthEstimate | null;
  readonly per_employer_setup: PerEmployerSetup | null;
  readonly params_version: string;
  readonly unverified_params: readonly string[];
}

export interface EstimateYearMonth {
  readonly month: string;
  readonly gross: number;
  readonly taxable_income: number;
  readonly income_tax: number;
  readonly national_insurance: number;
  readonly health_tax: number;
  readonly total_deductions: number;
  readonly net: number;
}

export interface AnnualLiabilityEstimate {
  readonly months: number;
  readonly liability: IncomeTaxEstimate;
  /** Sum of the months' income tax. */
  readonly withheld: number;
  /** liability − withheld: > 0 balance due, < 0 refund. */
  readonly difference: number;
  readonly outcome: 'expected_refund' | 'balance_due' | 'even';
  readonly unverified_params: readonly string[];
}

/** `GET /api/estimate/year?year=YYYY`. */
export interface EstimateYear {
  readonly year: number;
  readonly credit_points_hundredths: number | null;
  readonly missing_inputs: readonly MissingInput[];
  readonly months: readonly EstimateYearMonth[];
  readonly annual_estimate: AnnualLiabilityEstimate | null;
  readonly params_version: string;
  readonly unverified_params: readonly string[];
}
