import { useCallback, useId, useState } from 'react';
import type { EstimateMonth, EstimateYear, MonthEstimate, Workplace, WorkplaceId, WorkplaceLines } from '../api/types';
import { errorMessage } from '../errors';
import { useAsync, type AsyncState } from '../hooks/useAsync';
import { t } from '../i18n';
import { formatAgorot } from '../lib/money';
import { formatMonthTitle } from '../lib/time';
import { useServices } from '../services';

/*
 * Net-income estimate (T3.3). Every figure comes from GET /api/estimate (crates/rules); the browser
 * only formats it (ADR-0004). Each load is a fresh request (the client sends `cache: 'no-store'`), so a
 * credit-point change in settings shows the next time this screen loads.
 */

export function useEstimate(month: string) {
  const { api } = useServices();
  const loader = useCallback(() => api.estimate(month), [api, month]);
  return useAsync(loader, month);
}

function useEstimateYear(year: number) {
  const { api } = useServices();
  const loader = useCallback(() => api.estimateYear(year), [api, year]);
  return useAsync(loader, String(year));
}

type Model = 'combined' | 'per_employer';

function nameOf(workplaces: readonly Workplace[], id: WorkplaceId): { name: string; colour: string } {
  const w = workplaces.find((x) => x.id === id);
  return { name: w?.name ?? t('totals.unknown_workplace'), colour: w?.colour ?? 'transparent' };
}

function Money({ agorot }: { readonly agorot: number }) {
  return <bdi>{formatAgorot(agorot)}</bdi>;
}

/** "Credit points missing": a pointer to settings and no figure at all (no guessed point count). */
function MissingCreditPoints({ year }: { readonly year: number }) {
  return (
    <div className="estimate-missing">
      <p>{t('estimate.missing_credit_points', { year })}</p>
      <a className="text-link" href="#/settings">
        {t('estimate.missing_link')}
      </a>
    </div>
  );
}

function UnverifiedNote({ params }: { readonly params: readonly string[] }) {
  return params.length > 0 ? <p className="hint">{t('estimate.unverified')}</p> : null;
}

/** Gross to net lines of one estimate (month total or one workplace). */
function EstimateLines({ lines, strongNet }: { readonly lines: MonthEstimate | WorkplaceLines; readonly strongNet: boolean }) {
  return (
    <dl className="stats">
      <dt>{t('estimate.gross')}</dt>
      <dd>
        <Money agorot={lines.gross} />
      </dd>
      <dt>{t('estimate.income_tax')}</dt>
      <dd>
        <Money agorot={lines.income_tax} />
      </dd>
      <dt>{t('estimate.national_insurance')}</dt>
      <dd>
        <Money agorot={lines.national_insurance} />
      </dd>
      <dt>{t('estimate.health_tax')}</dt>
      <dd>
        <Money agorot={lines.health_tax} />
      </dd>
      <dt>{t('estimate.total_deductions')}</dt>
      <dd>
        <Money agorot={lines.total_deductions} />
      </dd>
      <dt className={strongNet ? 'stat-strong' : undefined}>{t('estimate.net')}</dt>
      <dd className={strongNet ? 'stat-strong' : undefined}>
        <Money agorot={lines.net} />
      </dd>
    </dl>
  );
}

function WorkplaceSplit({
  estimate,
  workplaces,
  mainWorkplaceId,
}: {
  readonly estimate: MonthEstimate;
  readonly workplaces: readonly Workplace[];
  readonly mainWorkplaceId: WorkplaceId | null;
}) {
  if (estimate.workplaces.length === 0) {
    return null;
  }
  return (
    <details className="estimate-split">
      <summary>{t('estimate.by_workplace')}</summary>
      {estimate.workplaces.map((w) => {
        const { name, colour } = nameOf(workplaces, w.workplace_id);
        return (
          <section key={w.workplace_id} className="estimate-workplace">
            <h4 className="card-title">
              <span className="chip-dot" style={{ backgroundColor: colour }} />
              {name}
              {mainWorkplaceId === w.workplace_id && <span className="badge">{t('estimate.main_employer')}</span>}
            </h4>
            <EstimateLines lines={w} strongNet={false} />
          </section>
        );
      })}
    </details>
  );
}

function MonthEstimateBody({ data, workplaces }: { readonly data: EstimateMonth; readonly workplaces: readonly Workplace[] }) {
  const [model, setModel] = useState<Model>('combined');
  if (data.missing_inputs.includes('credit_points') || data.combined_estimate === null) {
    return <MissingCreditPoints year={data.tax_year} />;
  }
  const perEmployer = data.per_employer_estimate;
  const shown = model === 'per_employer' && perEmployer !== null ? perEmployer : data.combined_estimate;
  const tab = (id: Model, label: string) => (
    <button
      type="button"
      className="segment"
      aria-pressed={shown.model === id}
      onClick={() => {
        setModel(id);
      }}
    >
      {label}
    </button>
  );
  return (
    <>
      {perEmployer !== null && (
        <>
          <div className="segments" role="group" aria-label={t('estimate.view_label')}>
            {tab('combined', t('estimate.view_combined'))}
            {tab('per_employer', t('estimate.view_per_employer'))}
          </div>
          <p className="hint">{shown.model === 'per_employer' ? t('estimate.per_employer_hint') : t('estimate.combined_hint')}</p>
        </>
      )}
      <EstimateLines lines={shown} strongNet />
      <WorkplaceSplit
        estimate={shown}
        workplaces={workplaces}
        mainWorkplaceId={shown.model === 'per_employer' ? (data.per_employer_setup?.main_workplace_id ?? null) : null}
      />
      <UnverifiedNote params={data.unverified_params} />
    </>
  );
}

/** The month's net estimate card on the totals screen. */
export function MonthEstimateCard({
  estimate,
  workplaces,
}: {
  readonly estimate: AsyncState<EstimateMonth>;
  readonly workplaces: readonly Workplace[];
}) {
  return (
    <article className="card" aria-labelledby="net-estimate-title">
      <h3 id="net-estimate-title" className="card-title">
        {t('totals.net_title')}
      </h3>
      <p className="hint">{t('estimate.notice')}</p>
      {estimate.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {estimate.status === 'error' && <p role="alert">{errorMessage(estimate.error)}</p>}
      {estimate.status === 'ok' && <MonthEstimateBody key={estimate.data.month} data={estimate.data} workplaces={workplaces} />}
    </article>
  );
}

/** Annual section: closed by default, loaded only when opened (and again each time it is reopened). */
export function YearEstimateSection({ year }: { readonly year: number }) {
  const [open, setOpen] = useState(false);
  const uid = useId();
  return (
    <section className="card" aria-labelledby={`${uid}-toggle`}>
      <button
        id={`${uid}-toggle`}
        type="button"
        className="button button-secondary"
        aria-expanded={open}
        aria-controls={`${uid}-body`}
        onClick={() => {
          setOpen((v) => !v);
        }}
      >
        {t('estimate.year_show', { year })}
      </button>
      {open && (
        <div id={`${uid}-body`}>
          <YearEstimateBody year={year} />
        </div>
      )}
    </section>
  );
}

function YearEstimateBody({ year }: { readonly year: number }) {
  const state = useEstimateYear(year);
  if (state.status === 'loading') {
    return <p role="status">{t('common.loading')}</p>;
  }
  if (state.status === 'error') {
    return <p role="alert">{errorMessage(state.error)}</p>;
  }
  return <YearEstimateView data={state.data} />;
}

function YearEstimateView({ data }: { readonly data: EstimateYear }) {
  if (data.missing_inputs.includes('credit_points')) {
    return <MissingCreditPoints year={data.year} />;
  }
  const annual = data.annual_estimate;
  return (
    <>
      <h3 className="card-title">{t('estimate.year_title', { year: data.year })}</h3>
      <p className="hint">{t('estimate.notice')}</p>
      {data.months.length === 0 ? (
        <p>{t('estimate.year_empty')}</p>
      ) : (
        <table className="table">
          <thead>
            <tr>
              <th scope="col">{t('estimate.month')}</th>
              <th scope="col">{t('estimate.gross')}</th>
              <th scope="col">{t('estimate.total_deductions')}</th>
              <th scope="col">{t('estimate.net')}</th>
            </tr>
          </thead>
          <tbody>
            {data.months.map((m) => (
              <tr key={m.month}>
                <th scope="row">{formatMonthTitle(m.month)}</th>
                <td>
                  <Money agorot={m.gross} />
                </td>
                <td>
                  <Money agorot={m.total_deductions} />
                </td>
                <td>
                  <Money agorot={m.net} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {annual !== null && (
        <dl className="stats">
          <dt>{t('estimate.year_liability')}</dt>
          <dd>
            <Money agorot={annual.liability.estimated_tax} />
          </dd>
          <dt>{t('estimate.year_withheld')}</dt>
          <dd>
            <Money agorot={annual.withheld} />
          </dd>
          {annual.outcome === 'expected_refund' && (
            <>
              <dt className="stat-strong">{t('estimate.year_refund')}</dt>
              <dd className="stat-strong">
                {/* Sign shown as words; the magnitude is the server's difference (display only). */}
                <Money agorot={Math.abs(annual.difference)} />
              </dd>
            </>
          )}
          {annual.outcome === 'balance_due' && (
            <>
              <dt className="stat-strong">{t('estimate.year_balance_due')}</dt>
              <dd className="stat-strong">
                <Money agorot={Math.abs(annual.difference)} />
              </dd>
            </>
          )}
        </dl>
      )}
      {annual?.outcome === 'even' && <p>{t('estimate.year_even')}</p>}
      <UnverifiedNote params={data.unverified_params} />
    </>
  );
}
