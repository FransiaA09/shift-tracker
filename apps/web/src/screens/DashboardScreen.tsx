import { useCallback } from 'react';
import type { Workplace, WorkplaceId } from '../api/types';
import { HoursBars, type HoursBarRow } from '../components/charts/HoursBars';
import { YearIncomeChart } from '../components/charts/YearIncomeChart';
import { Screen } from '../components/Screen';
import { loadMonthSummary, loadWeekHours, loadYearSeries, type MonthSummary, type WorkplaceHours, type YearSeries } from '../dashboard/data';
import { errorMessage } from '../errors';
import { useAsync, type AsyncState } from '../hooks/useAsync';
import { t } from '../i18n';
import { formatAgorot } from '../lib/money';
import { formatMonthTitle, jerusalemDate, monthOf, weekStartOf } from '../lib/time';
import { useServices } from '../services';
import { useWorkplaces } from './ClockScreen';
import { MissingCreditPoints } from './EstimateSection';

/*
 * Home dashboard (T4.4): this month's income before and after tax, hours per workplace this week and
 * this month, and the year's month-by-month gross vs estimated net. Display only (ADR-0004).
 * The clock stays the landing screen and one tap away in the navigation.
 */

/** Loading or error line; `quiet` repeats a state already announced elsewhere without a second live region. */
function Status({ state, quiet = false }: { readonly state: AsyncState<unknown>; readonly quiet?: boolean }) {
  if (state.status === 'loading') {
    return <p role={quiet ? undefined : 'status'}>{t('common.loading')}</p>;
  }
  if (state.status === 'error') {
    return <p role={quiet ? undefined : 'alert'}>{errorMessage(state.error)}</p>;
  }
  return null;
}

function hoursRows(hours: readonly WorkplaceHours[], workplaces: readonly Workplace[]): HoursBarRow[] {
  const find = (id: WorkplaceId) => workplaces.find((w) => w.id === id);
  return hours.map((h) => ({
    key: h.workplaceId,
    name: find(h.workplaceId)?.name ?? t('totals.unknown_workplace'),
    colour: find(h.workplaceId)?.colour ?? 'transparent',
    minutes: h.minutes,
  }));
}

export function DashboardScreen() {
  const { api, now } = useServices();
  const today = jerusalemDate(new Date(now()));
  const month = monthOf(today);
  const sunday = weekStartOf(today);
  const year = Number(month.slice(0, 4));

  const monthLoader = useCallback(() => loadMonthSummary(api, month), [api, month]);
  const weekLoader = useCallback(() => loadWeekHours(api, sunday), [api, sunday]);
  const yearLoader = useCallback(() => loadYearSeries(api, year), [api, year]);
  const summary = useAsync(monthLoader, month);
  const week = useAsync(weekLoader, sunday);
  const series = useAsync(yearLoader, String(year));
  const workplaces = useWorkplaces();
  const list = workplaces.status === 'ok' ? workplaces.data.list : [];

  return (
    <Screen id="home" title={t('screens.home.title')}>
      <p className="hint">{t('estimate.notice')}</p>
      <article className="card" aria-labelledby="dash-income-title">
        <h2 id="dash-income-title" className="card-title">
          {t('dashboard.income_title', { month: formatMonthTitle(month) })}
        </h2>
        <Status state={summary} />
        {summary.status === 'ok' && <IncomeCards summary={summary.data} />}
      </article>

      <article className="card" aria-labelledby="dash-hours-title">
        <h2 id="dash-hours-title" className="card-title">
          {t('dashboard.hours_title')}
        </h2>
        <h3 className="dash-subtitle">{t('dashboard.hours_week')}</h3>
        <Status state={week} />
        {week.status === 'ok' && <HoursOrEmpty rows={hoursRows(week.data, list)} label={t('dashboard.hours_week')} />}
        <h3 className="dash-subtitle">{t('dashboard.hours_month')}</h3>
        <Status state={summary} quiet />
        {summary.status === 'ok' && <HoursOrEmpty rows={hoursRows(summary.data.hours, list)} label={t('dashboard.hours_month')} />}
      </article>

      <article className="card" aria-labelledby="dash-year-title">
        <h2 id="dash-year-title" className="card-title">
          {t('dashboard.year_title', { year })}
        </h2>
        <Status state={series} />
        {series.status === 'ok' && <YearBody series={series.data} />}
      </article>

      <p className="dash-links">
        <a className="button button-secondary" href="#/clock">
          {t('dashboard.to_clock')}
        </a>
        <a className="button button-secondary" href="#/reports">
          {t('dashboard.to_reports')}
        </a>
      </p>
    </Screen>
  );
}

function IncomeCards({ summary }: { readonly summary: MonthSummary }) {
  return (
    <>
      <div className="stat-cards">
        <div className="stat-card">
          <p className="stat-label">{t('dashboard.before_tax')}</p>
          <p className="stat-big">
            <bdi>{formatAgorot(summary.grossAgorot)}</bdi>
          </p>
          <p className="stat-sub">
            {summary.grossKind === 'with_travel' ? t('dashboard.gross_with_travel') : t('dashboard.gross_wages_bonus')}
          </p>
        </div>
        {summary.netAgorot !== null ? (
          <div className="stat-card stat-card-money">
            <p className="stat-label">{t('dashboard.after_tax')}</p>
            <p className="stat-big">
              <bdi>{formatAgorot(summary.netAgorot)}</bdi>
            </p>
            <p className="stat-note">{t('dashboard.net_note')}</p>
          </div>
        ) : (
          <div className="stat-card">
            <p className="stat-label">{t('dashboard.after_tax')}</p>
            <MissingCreditPoints year={summary.taxYear} />
          </div>
        )}
      </div>
    </>
  );
}

function HoursOrEmpty({ rows, label }: { readonly rows: readonly HoursBarRow[]; readonly label: string }) {
  const worked = rows.filter((r) => r.minutes > 0);
  return worked.length === 0 ? <p>{t('dashboard.hours_empty')}</p> : <HoursBars rows={worked} label={label} />;
}

function YearBody({ series }: { readonly series: YearSeries }) {
  if (series.missingCreditPoints) {
    return <MissingCreditPoints year={series.year} />;
  }
  if (series.months.length === 0) {
    return <p>{t('estimate.year_empty')}</p>;
  }
  return <YearIncomeChart year={series.year} points={series.months} />;
}
