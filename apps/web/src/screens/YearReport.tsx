import { useCallback } from 'react';
import type { Api } from '../api/client';
import type { EstimateYear, EstimateYearMonth, MonthTotals, RangeTotals, Workplace } from '../api/types';
import { DownloadButton } from '../components/DownloadButton';
import { monthsOfYear } from '../dashboard/data';
import { errorMessage } from '../errors';
import { useAsync } from '../hooks/useAsync';
import { t } from '../i18n';
import { formatAgorot } from '../lib/money';
import { formatDuration, formatMonthTitle } from '../lib/time';
import { reportsHash } from '../routes';
import { useServices } from '../services';
import { MissingCreditPoints, UnverifiedNote } from './EstimateSection';

/*
 * Yearly view (T4.5): month by month hours, income and the estimate, per-workplace yearly totals and
 * the annual estimate (refund or balance due). Every figure is a live server number (ADR-0004, D19):
 * /api/totals per month and for the whole year, /api/estimate/year for the estimate.
 */

export interface YearReportData {
  readonly year: number;
  /** One entry per month shown, January first (to the current month in the current year). */
  readonly months: readonly MonthTotals[];
  readonly yearTotals: RangeTotals;
  readonly estimate: EstimateYear;
}

/** The months to show: all twelve for a past year, up to `currentMonth` for the current year. */
export function reportMonths(year: number, currentMonth: string): string[] {
  return monthsOfYear(year).filter((m) => m <= currentMonth);
}

export async function loadYearReport(api: Api, year: number, currentMonth: string): Promise<YearReportData> {
  const y = String(year).padStart(4, '0');
  const [estimate, yearTotals, ...months] = await Promise.all([
    api.estimateYear(year),
    api.totalsRange(`${y}-01-01`, `${y}-12-31`),
    ...reportMonths(year, currentMonth).map((m) => api.totals(m)),
  ]);
  return { year, months, yearTotals, estimate };
}

function Money({ agorot }: { readonly agorot: number }) {
  return <bdi>{formatAgorot(agorot)}</bdi>;
}

function Dash() {
  return (
    <>
      <span aria-hidden="true">—</span>
      <span className="visually-hidden">{t('year.no_estimate')}</span>
    </>
  );
}

export function YearReport({
  year,
  currentMonth,
  workplaces,
}: {
  readonly year: number;
  readonly currentMonth: string;
  readonly workplaces: readonly Workplace[];
}) {
  const { api } = useServices();
  const loader = useCallback(() => loadYearReport(api, year, currentMonth), [api, year, currentMonth]);
  const state = useAsync(loader, `${year}/${currentMonth}`);
  return (
    <>
      <p className="hint">{t('estimate.notice')}</p>
      {state.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {state.status === 'error' && <p role="alert">{errorMessage(state.error)}</p>}
      {state.status === 'ok' && <YearReportBody data={state.data} workplaces={workplaces} />}
      <ExportCard />
    </>
  );
}

function YearReportBody({ data, workplaces }: { readonly data: YearReportData; readonly workplaces: readonly Workplace[] }) {
  const missing = data.estimate.missing_inputs.includes('credit_points');
  const byMonth = new Map<string, EstimateYearMonth>(data.estimate.months.map((m) => [m.month, m]));
  const combined = data.yearTotals.combined;
  return (
    <>
      <article className="card" aria-labelledby="year-months-title">
        <h3 id="year-months-title" className="card-title">
          {t('year.months_title', { year: data.year })}
        </h3>
        {missing && <MissingCreditPoints year={data.year} />}
        {data.months.length === 0 ? (
          <p>{t('estimate.year_empty')}</p>
        ) : (
          <div className="table-scroll">
            <table className="table">
              <thead>
                <tr>
                  <th scope="col">{t('estimate.month')}</th>
                  <th scope="col">{t('totals.worked')}</th>
                  <th scope="col">{t('totals.gross_wages')}</th>
                  <th scope="col">{t('totals.bonus')}</th>
                  <th scope="col">{t('year.gross_all')}</th>
                  <th scope="col">{t('year.deductions')}</th>
                  <th scope="col">{t('year.net')}</th>
                </tr>
              </thead>
              <tbody>
                {data.months.map((m) => {
                  const est = byMonth.get(m.month);
                  return (
                    <tr key={m.month}>
                      <th scope="row">
                        <a className="text-link" href={reportsHash(m.month)}>
                          {formatMonthTitle(m.month)}
                        </a>
                      </th>
                      <td>
                        <bdi>{formatDuration(m.combined.worked_minutes)}</bdi>
                      </td>
                      <td>
                        <Money agorot={m.combined.gross_agorot} />
                      </td>
                      <td>
                        <Money agorot={m.combined.bonus_agorot ?? 0} />
                      </td>
                      <td>{est === undefined ? <Dash /> : <Money agorot={est.gross} />}</td>
                      <td>{est === undefined ? <Dash /> : <Money agorot={est.total_deductions} />}</td>
                      <td>{est === undefined ? <Dash /> : <Money agorot={est.net} />}</td>
                    </tr>
                  );
                })}
              </tbody>
              <tfoot>
                {/* Year line: the server's own totals for the whole year (no sums in the browser). */}
                <tr>
                  <th scope="row">{t('year.total_row')}</th>
                  <td>
                    <bdi>{formatDuration(combined.worked_minutes)}</bdi>
                  </td>
                  <td>
                    <Money agorot={combined.gross_agorot} />
                  </td>
                  <td>
                    <Money agorot={combined.bonus_agorot ?? 0} />
                  </td>
                  <td />
                  <td />
                  <td />
                </tr>
              </tfoot>
            </table>
          </div>
        )}
        <p className="hint">{t('year.gross_hint')}</p>
      </article>

      <article className="card" aria-labelledby="year-workplaces-title">
        <h3 id="year-workplaces-title" className="card-title">
          {t('year.workplaces_title')}
        </h3>
        {data.yearTotals.workplaces.length === 0 ? (
          <p>{t('year.no_work')}</p>
        ) : (
          <div className="table-scroll">
            <table className="table">
              <thead>
                <tr>
                  <th scope="col">{t('year.workplace')}</th>
                  <th scope="col">{t('totals.worked')}</th>
                  <th scope="col">{t('totals.gross_wages')}</th>
                  <th scope="col">{t('totals.bonus')}</th>
                </tr>
              </thead>
              <tbody>
                {data.yearTotals.workplaces.map((w) => {
                  const wp = workplaces.find((x) => x.id === w.workplace_id);
                  return (
                    <tr key={w.workplace_id}>
                      <th scope="row">
                        <span className="chip-dot" style={{ backgroundColor: wp?.colour ?? 'transparent' }} />
                        {wp?.name ?? t('totals.unknown_workplace')}
                      </th>
                      <td>
                        <bdi>{formatDuration(w.worked_minutes)}</bdi>
                      </td>
                      <td>
                        <Money agorot={w.gross_agorot} />
                      </td>
                      <td>
                        <Money agorot={w.bonus_agorot ?? 0} />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </article>

      {!missing && <AnnualEstimate estimate={data.estimate} />}
    </>
  );
}

function AnnualEstimate({ estimate }: { readonly estimate: EstimateYear }) {
  const annual = estimate.annual_estimate;
  return (
    <article className="card" aria-labelledby="year-annual-title">
      <h3 id="year-annual-title" className="card-title">
        {t('estimate.year_title', { year: estimate.year })}
      </h3>
      {annual === null ? (
        <p>{t('estimate.year_empty')}</p>
      ) : (
        <dl className="stats">
          <dt>{t('estimate.year_liability')}</dt>
          <dd>
            <Money agorot={annual.liability.estimated_tax} />
          </dd>
          <dt>{t('estimate.year_withheld')}</dt>
          <dd>
            <Money agorot={annual.withheld} />
          </dd>
          {annual.outcome !== 'even' && (
            <>
              <dt className="stat-strong">{annual.outcome === 'expected_refund' ? t('estimate.year_refund') : t('estimate.year_balance_due')}</dt>
              <dd className="stat-strong">
                {/* The sign is shown as words; the magnitude is the server's difference (display only). */}
                <Money agorot={Math.abs(annual.difference)} />
              </dd>
            </>
          )}
        </dl>
      )}
      {annual?.outcome === 'even' && <p>{t('estimate.year_even')}</p>}
      <UnverifiedNote params={estimate.unverified_params} />
    </article>
  );
}

function ExportCard() {
  const { api } = useServices();
  return (
    <article className="card" aria-labelledby="export-title">
      <h3 id="export-title" className="card-title">
        {t('export.title')}
      </h3>
      <p className="hint">{t('export.hint')}</p>
      <div className="button-row">
        <DownloadButton label={t('export.json')} fallbackName="shifts-export.json" load={() => api.exportData('json')} />
        <DownloadButton label={t('export.csv')} fallbackName="shifts-export.csv" load={() => api.exportData('csv')} />
      </div>
    </article>
  );
}
