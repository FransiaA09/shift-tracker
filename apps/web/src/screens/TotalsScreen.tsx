import { useCallback, useState } from 'react';
import type { MonthTotals, WeekTotals, Workplace, WorkplaceId } from '../api/types';
import { Screen } from '../components/Screen';
import { errorMessage } from '../errors';
import { useAsync } from '../hooks/useAsync';
import { t } from '../i18n';
import { formatAgorot, formatBasisPoints } from '../lib/money';
import { addMonths, formatDuration, formatMonthTitle, formatShortDate, jerusalemDate, monthOf } from '../lib/time';
import { useServices } from '../services';
import { BonusesSection } from './BonusesSection';
import { MonthEstimateCard, useEstimate, YearEstimateSection } from './EstimateSection';
import { useWorkplaces } from './ClockScreen';

type View = 'combined' | 'workplace' | 'week';

/** Month totals as returned by the server (crates/rules); the browser only formats them (ADR-0004). */
export function useTotals(month: string) {
  const { api } = useServices();
  const loader = useCallback(() => api.totals(month), [api, month]);
  return useAsync(loader, month);
}

export function MonthNav({ month, onChange }: { readonly month: string; readonly onChange: (month: string) => void }) {
  return (
    <div className="month-nav">
      <button
        type="button"
        className="button button-secondary"
        onClick={() => {
          onChange(addMonths(month, -1));
        }}
      >
        {t('common.previous_month')}
      </button>
      <h2 className="month-title" aria-live="polite">
        {formatMonthTitle(month)}
      </h2>
      <button
        type="button"
        className="button button-secondary"
        onClick={() => {
          onChange(addMonths(month, 1));
        }}
      >
        {t('common.next_month')}
      </button>
    </div>
  );
}

export function TotalsScreen() {
  const { now } = useServices();
  const [month, setMonth] = useState(() => monthOf(jerusalemDate(new Date(now()))));
  const [view, setView] = useState<View>('combined');
  const totals = useTotals(month);
  // Fetched on every visit to this screen: a credit-point change in settings shows on the next load.
  const estimate = useEstimate(month);
  const workplaces = useWorkplaces();
  const list = workplaces.status === 'ok' ? workplaces.data.list : [];

  const tab = (id: View, label: string) => (
    <button
      type="button"
      className="segment"
      aria-pressed={view === id}
      onClick={() => {
        setView(id);
      }}
    >
      {label}
    </button>
  );

  return (
    <Screen id="reports" title={t('screens.reports.title')}>
      <MonthNav month={month} onChange={setMonth} />
      <div className="segments" role="group" aria-label={t('totals.view_label')}>
        {tab('combined', t('totals.view_combined'))}
        {tab('workplace', t('totals.view_workplace'))}
        {tab('week', t('totals.view_week'))}
      </div>
      {totals.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {totals.status === 'error' && <p role="alert">{errorMessage(totals.error)}</p>}
      {totals.status === 'ok' && <TotalsBody totals={totals.data} workplaces={list} view={view} />}
      {totals.status === 'ok' && view === 'combined' && <MonthEstimateCard estimate={estimate} workplaces={list} />}
      {view === 'combined' && <YearEstimateSection key={month.slice(0, 4)} year={Number(month.slice(0, 4))} />}
      <BonusesSection
        month={month}
        workplaces={list}
        onChanged={() => {
          totals.reload();
          estimate.reload();
        }}
      />
    </Screen>
  );
}

/**
 * Wages plus bonuses, both as returned by the server (contract: gross + bonus = income before travel).
 * Adding two server totals is display arithmetic, not pay arithmetic (ADR-0004): no rate is applied.
 */
export function incomeBeforeTravel(grossAgorot: number, bonusAgorot: number | undefined): number {
  return grossAgorot + (bonusAgorot ?? 0);
}

/** Wage gross and bonus (and, with `withTotal`, their sum) as lines of a stats list. */
function IncomeRows({
  grossAgorot,
  bonusAgorot,
  withTotal,
}: {
  readonly grossAgorot: number;
  readonly bonusAgorot: number | undefined;
  readonly withTotal: boolean;
}) {
  return (
    <>
      <dt>{t('totals.gross_wages')}</dt>
      <dd>
        <bdi>{formatAgorot(grossAgorot)}</bdi>
      </dd>
      <dt>{t('totals.bonus')}</dt>
      <dd>
        <bdi>{formatAgorot(bonusAgorot ?? 0)}</bdi>
      </dd>
      {withTotal && (
        <>
          <dt className="stat-strong">{t('totals.income_total')}</dt>
          <dd className="stat-strong">
            <bdi>{formatAgorot(incomeBeforeTravel(grossAgorot, bonusAgorot))}</bdi>
          </dd>
        </>
      )}
    </>
  );
}

function nameOf(workplaces: readonly Workplace[], id: WorkplaceId): { name: string; colour: string } {
  const w = workplaces.find((x) => x.id === id);
  return { name: w?.name ?? t('totals.unknown_workplace'), colour: w?.colour ?? 'transparent' };
}

export function TotalsBody({ totals, workplaces, view }: { readonly totals: MonthTotals; readonly workplaces: readonly Workplace[]; readonly view: View }) {
  return (
    <div className="totals">
      {totals.unverified_params.length > 0 && (
        <p className="warning" role="note">
          {t('totals.unverified', { count: totals.unverified_params.length })}
        </p>
      )}
      {view === 'combined' && <CombinedTotals totals={totals} workplaces={workplaces} />}
      {view === 'workplace' &&
        totals.workplaces.map((w) => {
          const { name, colour } = nameOf(workplaces, w.workplace_id);
          return (
            <article key={w.workplace_id} className="card">
              <h3 className="card-title">
                <span className="chip-dot" style={{ backgroundColor: colour }} />
                {name}
              </h3>
              <dl className="stats">
                <dt>{t('totals.worked')}</dt>
                <dd>
                  <bdi>{formatDuration(w.worked_minutes)}</bdi>
                </dd>
                <dt>{t('totals.regular')}</dt>
                <dd>
                  <bdi>{formatDuration(w.regular_minutes)}</bdi>
                </dd>
                {w.overtime_minutes.map((o) => (
                  <OvertimeRow key={o.rate_bp} rateBp={o.rate_bp} minutes={o.minutes} />
                ))}
                <IncomeRows grossAgorot={w.gross_agorot} bonusAgorot={w.bonus_agorot} withTotal />
              </dl>
            </article>
          );
        })}
      {view === 'week' && totals.workplaces.length > 1 && (
        <article className="card">
          <h3 className="card-title">{t('totals.all_workplaces')}</h3>
          <WeekTable weeks={totals.combined.weeks} />
        </article>
      )}
      {view === 'week' &&
        totals.workplaces.map((w) => {
          const { name, colour } = nameOf(workplaces, w.workplace_id);
          return (
            <article key={w.workplace_id} className="card">
              <h3 className="card-title">
                <span className="chip-dot" style={{ backgroundColor: colour }} />
                {name}
              </h3>
              <WeekTable weeks={w.weeks} />
            </article>
          );
        })}
      {totals.workplaces.length === 0 && <p>{t('totals.empty')}</p>}
      <p className="hint">{t('totals.params_version', { version: totals.params_version })}</p>
    </div>
  );
}

function OvertimeRow({ rateBp, minutes }: { readonly rateBp: number; readonly minutes: number }) {
  return (
    <>
      <dt>{t('totals.overtime', { rate: formatBasisPoints(rateBp) })}</dt>
      <dd>
        <bdi>{formatDuration(minutes)}</bdi>
      </dd>
    </>
  );
}

export function CombinedTotals({ totals, workplaces }: { readonly totals: MonthTotals; readonly workplaces: readonly Workplace[] }) {
  return (
    <article className="card">
      <h3 className="card-title">{t('totals.combined_title', { month: formatMonthTitle(totals.month) })}</h3>
      <div className="stat-cards">
        <div className="stat-card stat-card-hours">
          <p className="stat-label">{t('totals.worked')}</p>
          <p className="stat-big">
            <bdi>{formatDuration(totals.combined.worked_minutes)}</bdi>
          </p>
        </div>
        <div className="stat-card stat-card-money">
          <p className="stat-label">{t('totals.income_total')}</p>
          <p className="stat-big">
            <bdi>{formatAgorot(incomeBeforeTravel(totals.combined.gross_agorot, totals.combined.bonus_agorot))}</bdi>
          </p>
          <p className="stat-note">{t('week.estimate_note')}</p>
        </div>
      </div>
      <dl className="stats">
        <IncomeRows grossAgorot={totals.combined.gross_agorot} bonusAgorot={totals.combined.bonus_agorot} withTotal={false} />
      </dl>
      {totals.workplaces.length > 1 && (
        <ul className="plain-list">
          {totals.workplaces.map((w) => {
            const { name, colour } = nameOf(workplaces, w.workplace_id);
            return (
              <li key={w.workplace_id} className="totals-line">
                <span className="chip-dot" style={{ backgroundColor: colour }} />
                {t('totals.workplace_line', { name, hours: formatDuration(w.worked_minutes), gross: formatAgorot(w.gross_agorot) })}
              </li>
            );
          })}
        </ul>
      )}
    </article>
  );
}

/** Weekly rows as computed by the server (ADR-0004: no sums in the browser). */
function WeekTable({ weeks }: { readonly weeks: readonly WeekTotals[] }) {
  return (
    <table className="table">
      <thead>
        <tr>
          <th scope="col">{t('totals.week_of')}</th>
          <th scope="col">{t('totals.worked')}</th>
          <th scope="col">{t('totals.gross')}</th>
        </tr>
      </thead>
      <tbody>
        {weeks.map((week) => (
          <tr key={week.week_start}>
            <td>
              <bdi>{formatShortDate(week.week_start)}</bdi>
            </td>
            <td>
              <bdi>{formatDuration(week.worked_minutes)}</bdi>
            </td>
            <td>
              <bdi>{formatAgorot(week.gross_agorot)}</bdi>
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
