import type { PayRule, PayRuleKind, RestWindow, Workplace, WorkplaceInput } from '../api/types';
import { t } from '../i18n';

/**
 * Per-workplace contract pay terms (docs/api-contract.md, "Contract terms").
 * Every field is optional: empty means the law's default and is omitted. No rate is defaulted here.
 */
export interface ContractFields {
  beforeRestHours: string;
  restStartDay: string;
  restStartTime: string;
  restEndDay: string;
  restEndTime: string;
  otTier1: string;
  tierSplitHours: string;
  otTier2: string;
  restRate: string;
  restOtTier1: string;
  restOtTier2: string;
  weeklyLimitHours: string;
  weeklyCountsAllHours: boolean;
  ignoreNightDayStandard: boolean;
}

/** Kinds edited by this form; other kinds (night, holiday) are kept unchanged on save. */
const MANAGED: readonly PayRuleKind[] = ['daily_overtime', 'weekly_overtime', 'rest_day', 'rest_overtime'];

type ContractInput = Required<
  Pick<WorkplaceInput, 'daily_standard_before_rest_minutes' | 'rest_window' | 'weekly_counts_all_hours' | 'ignore_night_day_standard' | 'pay_rules'>
>;

export type ContractResult = { readonly ok: true; readonly value: ContractInput } | { readonly ok: false; readonly error: 'number' | 'incomplete' };

const bpToText = (bp: number | undefined): string => (bp === undefined ? '' : String(bp / 100));
const minutesToHours = (m: number | null | undefined): string => (m == null ? '' : String(m / 60));
const pad = (n: number): string => String(n).padStart(2, '0');
const minuteToTime = (m: number): string => `${pad(Math.floor(m / 60))}:${pad(m % 60)}`;

function tiers(rules: readonly PayRule[], kind: PayRuleKind): PayRule[] {
  return rules.filter((r) => r.kind === kind).sort((a, b) => (a.after_minutes ?? 0) - (b.after_minutes ?? 0));
}

export function contractFieldsFrom(w: Workplace | undefined): ContractFields {
  const rules = w?.pay_rules ?? [];
  const daily = tiers(rules, 'daily_overtime');
  const rest = tiers(rules, 'rest_overtime');
  const split = daily[1]?.after_minutes ?? rest[1]?.after_minutes ?? null;
  const rw = w?.rest_window ?? null;
  return {
    beforeRestHours: minutesToHours(w?.daily_standard_before_rest_minutes),
    restStartDay: rw === null ? '' : String(rw.start_day),
    restStartTime: rw === null ? '' : minuteToTime(rw.start_minute),
    restEndDay: rw === null ? '' : String(rw.end_day),
    restEndTime: rw === null ? '' : minuteToTime(rw.end_minute),
    otTier1: bpToText(daily[0]?.percent_bp),
    tierSplitHours: minutesToHours(split),
    otTier2: bpToText(daily[1]?.percent_bp),
    restRate: bpToText(rules.find((r) => r.kind === 'rest_day')?.percent_bp),
    restOtTier1: bpToText(rest[0]?.percent_bp),
    restOtTier2: bpToText(rest[1]?.percent_bp),
    weeklyLimitHours: minutesToHours(rules.find((r) => r.kind === 'weekly_overtime')?.after_minutes),
    weeklyCountsAllHours: w?.weekly_counts_all_hours ?? false,
    ignoreNightDayStandard: w?.ignore_night_day_standard ?? false,
  };
}

/** True when any contract term differs from the law (opens the section on edit). */
export function hasContractTerms(f: ContractFields): boolean {
  return Object.values(f).some((v) => v !== '' && v !== false);
}

class Invalid extends Error {
  constructor(readonly kind: 'number' | 'incomplete') {
    super(kind);
  }
}

/** Percent as typed (e.g. 175) → basis points; null when empty. */
function percent(text: string): number | null {
  if (text.trim() === '') {
    return null;
  }
  const p = Number(text.trim());
  if (!Number.isFinite(p) || p <= 0 || p > 1000) {
    throw new Invalid('number');
  }
  return Math.round(p * 100);
}

/** Hours as typed (decimal allowed, e.g. 8.6) → integer minutes; null when empty. */
function hours(text: string, max: number): number | null {
  if (text.trim() === '') {
    return null;
  }
  const h = Number(text.trim());
  if (!Number.isFinite(h) || h <= 0 || h > max) {
    throw new Invalid('number');
  }
  return Math.round(h * 60);
}

function timeToMinute(text: string): number {
  const m = /^(\d{1,2}):(\d{2})$/.exec(text.trim());
  const h = Number(m?.[1]);
  const min = Number(m?.[2]);
  if (m === null || h > 23 || min > 59) {
    throw new Invalid('number');
  }
  return h * 60 + min;
}

function restWindow(f: ContractFields): RestWindow | null {
  const parts = [f.restStartDay, f.restStartTime, f.restEndDay, f.restEndTime].map((p) => p.trim());
  if (parts.every((p) => p === '')) {
    return null;
  }
  if (parts.some((p) => p === '')) {
    throw new Invalid('incomplete');
  }
  return {
    start_day: Number(f.restStartDay),
    start_minute: timeToMinute(f.restStartTime),
    end_day: Number(f.restEndDay),
    end_minute: timeToMinute(f.restEndTime),
  };
}

/** Two-tier overtime (first from 0, second from the split); the second tier needs the first and the split. */
function tierRules(kind: PayRuleKind, first: number | null, second: number | null, split: number | null): PayRule[] {
  if (second !== null && (first === null || split === null)) {
    throw new Invalid('incomplete');
  }
  const out: PayRule[] = [];
  if (first !== null) {
    out.push({ kind, after_minutes: 0, percent_bp: first });
  }
  if (second !== null && split !== null) {
    out.push({ kind, after_minutes: split, percent_bp: second });
  }
  return out;
}

/**
 * Builds the contract part of a workplace body. `keep` = the stored rules; kinds this form
 * does not manage are carried over because a present `pay_rules` replaces all rules.
 */
export function contractInput(f: ContractFields, keep: readonly PayRule[], sixDayWeek: boolean): ContractResult {
  try {
    const split = hours(f.tierSplitHours, 24);
    const otSecond = percent(f.otTier2);
    const restSecond = percent(f.restOtTier2);
    if (split !== null && otSecond === null && restSecond === null) {
      throw new Invalid('incomplete');
    }
    const restRate = percent(f.restRate);
    const weekly = hours(f.weeklyLimitHours, 168);
    const beforeRest = hours(f.beforeRestHours, 24);
    // weekly_overtime's percent_bp is stored but unused by the server (weekly excess is paid
    // at the daily tiers); keep any stored value, otherwise 0. Not a rate default.
    const weeklyBp = keep.find((r) => r.kind === 'weekly_overtime')?.percent_bp ?? 0;
    const rules: PayRule[] = [
      ...keep.filter((r) => !MANAGED.includes(r.kind)),
      ...tierRules('daily_overtime', percent(f.otTier1), otSecond, split),
      ...(weekly === null ? [] : [{ kind: 'weekly_overtime' as const, after_minutes: weekly, percent_bp: weeklyBp }]),
      ...(restRate === null ? [] : [{ kind: 'rest_day' as const, after_minutes: null, percent_bp: restRate }]),
      ...tierRules('rest_overtime', percent(f.restOtTier1), restSecond, split),
    ];
    return {
      ok: true,
      value: {
        daily_standard_before_rest_minutes: sixDayWeek ? beforeRest : null,
        rest_window: restWindow(f),
        weekly_counts_all_hours: f.weeklyCountsAllHours,
        ignore_night_day_standard: f.ignoreNightDayStandard,
        pay_rules: rules,
      },
    };
  } catch (e) {
    if (e instanceof Invalid) {
      return { ok: false, error: e.kind };
    }
    throw e;
  }
}

function dayNames(): readonly string[] {
  return [
    t('workplaces.contract.day_sun'),
    t('workplaces.contract.day_mon'),
    t('workplaces.contract.day_tue'),
    t('workplaces.contract.day_wed'),
    t('workplaces.contract.day_thu'),
    t('workplaces.contract.day_fri'),
    t('workplaces.contract.day_sat'),
  ];
}

type TextKey = {
  [K in keyof ContractFields]: ContractFields[K] extends string ? K : never;
}[keyof ContractFields];

/** Collapsible "contract pay terms" section of the workplace form. */
export function ContractTermsSection({
  idPrefix,
  fields: f,
  sixDayWeek,
  onChange,
}: {
  readonly idPrefix: string;
  readonly fields: ContractFields;
  readonly sixDayWeek: boolean;
  readonly onChange: (patch: Partial<ContractFields>) => void;
}) {
  const id = (name: string): string => `${idPrefix}-contract-${name}`;
  const numberField = (name: TextKey, label: string, step: string) => (
    <div className="field">
      <label htmlFor={id(name)}>{label}</label>
      <input
        id={id(name)}
        className="input input-narrow"
        type="number"
        inputMode="decimal"
        min="0"
        step={step}
        value={f[name]}
        onChange={(e) => {
          onChange({ [name]: e.target.value });
        }}
      />
    </div>
  );
  const daySelect = (name: 'restStartDay' | 'restEndDay', label: string) => (
    <div className="field">
      <label htmlFor={id(name)}>{label}</label>
      <select
        id={id(name)}
        className="input"
        value={f[name]}
        onChange={(e) => {
          onChange({ [name]: e.target.value });
        }}
      >
        <option value="">{t('workplaces.contract.day_unset')}</option>
        {dayNames().map((day, index) => (
          <option key={day} value={String(index)}>
            {day}
          </option>
        ))}
      </select>
    </div>
  );
  const timeField = (name: 'restStartTime' | 'restEndTime', label: string) => (
    <div className="field">
      <label htmlFor={id(name)}>{label}</label>
      <input
        id={id(name)}
        className="input"
        type="time"
        value={f[name]}
        onChange={(e) => {
          onChange({ [name]: e.target.value });
        }}
      />
    </div>
  );

  return (
    <details className="contract-terms" open={hasContractTerms(f)}>
      <summary>{t('workplaces.contract.title')}</summary>
      <p className="hint">{t('workplaces.contract.hint')}</p>
      {sixDayWeek && (
        <>
          {numberField('beforeRestHours', t('workplaces.contract.before_rest'), '0.1')}
          <p className="hint">{t('workplaces.contract.before_rest_hint')}</p>
        </>
      )}
      <fieldset className="fieldset">
        <legend>{t('workplaces.contract.rest_window')}</legend>
        <p className="hint">{t('workplaces.contract.rest_window_hint')}</p>
        <div className="field-row">
          {daySelect('restStartDay', t('workplaces.contract.rest_start_day'))}
          {timeField('restStartTime', t('workplaces.contract.rest_start_time'))}
        </div>
        <div className="field-row">
          {daySelect('restEndDay', t('workplaces.contract.rest_end_day'))}
          {timeField('restEndTime', t('workplaces.contract.rest_end_time'))}
        </div>
      </fieldset>
      <fieldset className="fieldset">
        <legend>{t('workplaces.contract.weekday_overtime')}</legend>
        {numberField('otTier1', t('workplaces.contract.ot_first'), '1')}
        {numberField('tierSplitHours', t('workplaces.contract.tier_split'), '0.1')}
        {numberField('otTier2', t('workplaces.contract.ot_second'), '1')}
      </fieldset>
      <fieldset className="fieldset">
        <legend>{t('workplaces.contract.rest')}</legend>
        {numberField('restRate', t('workplaces.contract.rest_rate'), '1')}
        {numberField('restOtTier1', t('workplaces.contract.rest_ot_first'), '1')}
        {numberField('restOtTier2', t('workplaces.contract.rest_ot_second'), '1')}
        <p className="hint">{t('workplaces.contract.rest_ot_hint')}</p>
      </fieldset>
      {numberField('weeklyLimitHours', t('workplaces.contract.weekly_limit'), '0.1')}
      <label className="choice">
        <input
          type="checkbox"
          checked={f.weeklyCountsAllHours}
          onChange={(e) => {
            onChange({ weeklyCountsAllHours: e.target.checked });
          }}
        />
        {t('workplaces.contract.weekly_counts_all_hours')}
      </label>
      <label className="choice">
        <input
          type="checkbox"
          checked={f.ignoreNightDayStandard}
          onChange={(e) => {
            onChange({ ignoreNightDayStandard: e.target.checked });
          }}
        />
        {t('workplaces.contract.ignore_night_day_standard')}
      </label>
    </details>
  );
}
