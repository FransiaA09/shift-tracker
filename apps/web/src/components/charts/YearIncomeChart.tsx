import { useId, useState } from 'react';
import type { YearPoint } from '../../dashboard/data';
import { monthsOfYear } from '../../dashboard/data';
import { t } from '../../i18n';
import { formatAgorot, formatShekelsAxis } from '../../lib/money';
import { formatMonthTitle } from '../../lib/time';
import { bands, niceMax, scaleLinear, ticks } from './scale';

/*
 * Month-by-month gross vs estimated net for one year: hand-drawn SVG grouped bars (ADR-0006).
 * The time axis runs left to right, January first, even in RTL (hebrew-rtl-ui skill); the SVG's text
 * direction is set to LTR in CSS (.chart-svg), not with a dir attribute.
 * Accessibility: the SVG is a labelled group with a title and description; each month with data is a
 * keyboard stop whose label reads both amounts, and the same numbers are in a table below.
 * (ADR-0006 asks for role="img"; a role="img" root would hide the focusable months from screen readers,
 * so the root is a group and each month is the image.)
 */

const WIDTH = 360;
const HEIGHT = 210;
const PLOT_START = 46;
const PLOT_END = WIDTH - 6;
const PLOT_TOP = 10;
const PLOT_BOTTOM = HEIGHT - 26;
const PLOT_HEIGHT = PLOT_BOTTOM - PLOT_TOP;

function Money({ agorot }: { readonly agorot: number }) {
  return <bdi>{formatAgorot(agorot)}</bdi>;
}

export function YearIncomeChart({ year, points }: { readonly year: number; readonly points: readonly YearPoint[] }) {
  const uid = useId();
  const byMonth = new Map(points.map((p) => [p.month, p]));
  const months = monthsOfYear(year);
  const [active, setActive] = useState<string | null>(() => points.at(-1)?.month ?? null);
  const max = niceMax(Math.max(0, ...points.map((p) => Math.max(p.grossAgorot, p.netAgorot))));
  const axis = ticks(max, 4);
  const columns = bands(12, PLOT_END - PLOT_START, 0.25);
  const activePoint = active === null ? undefined : byMonth.get(active);
  const title = t('dashboard.chart_title', { year });

  return (
    <figure className="chart">
      <ul className="chart-legend">
        <li>
          <span className="chart-key chart-key-gross" aria-hidden="true" />
          {t('dashboard.legend_gross')}
        </li>
        <li>
          <span className="chart-key chart-key-net" aria-hidden="true" />
          {t('dashboard.legend_net')}
        </li>
      </ul>
      <svg
        className="chart-svg"
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        role="group"
        aria-labelledby={`${uid}-title`}
        aria-describedby={`${uid}-desc`}
      >
        <title id={`${uid}-title`}>{title}</title>
        <desc id={`${uid}-desc`}>{t('dashboard.chart_desc')}</desc>
        <g aria-hidden="true">
          {axis.map((value) => {
            const y = PLOT_BOTTOM - scaleLinear(value, max, PLOT_HEIGHT);
            return (
              <g key={value}>
                <line className="chart-grid" x1={PLOT_START} x2={PLOT_END} y1={y} y2={y} />
                <text className="chart-axis-text" x={PLOT_START - 4} y={y} textAnchor="end" dominantBaseline="middle">
                  {formatShekelsAxis(value)}
                </text>
              </g>
            );
          })}
          {months.map((month, i) => {
            const band = columns[i];
            return band === undefined ? null : (
              <text key={month} className="chart-axis-text" x={PLOT_START + band.start + band.width / 2} y={HEIGHT - 8} textAnchor="middle">
                {i + 1}
              </text>
            );
          })}
        </g>
        {months.map((month, i) => {
          const point = byMonth.get(month);
          const band = columns[i];
          if (point === undefined || band === undefined) {
            return null;
          }
          const x = PLOT_START + band.start;
          const barWidth = band.width / 2;
          const grossH = scaleLinear(point.grossAgorot, max, PLOT_HEIGHT);
          const netH = scaleLinear(point.netAgorot, max, PLOT_HEIGHT);
          const select = () => {
            setActive(month);
          };
          return (
            <g
              key={month}
              className="chart-month"
              data-active={active === month ? 'true' : undefined}
              role="img"
              tabIndex={0}
              aria-label={t('dashboard.chart_month_label', {
                month: formatMonthTitle(month),
                gross: formatAgorot(point.grossAgorot),
                net: formatAgorot(point.netAgorot),
              })}
              onFocus={select}
              onMouseEnter={select}
              onClick={select}
            >
              <rect className="chart-hit" x={x - 2} y={PLOT_TOP} width={band.width + 4} height={PLOT_HEIGHT} rx={3} />
              <rect className="chart-bar chart-bar-gross" x={x} y={PLOT_BOTTOM - grossH} width={barWidth} height={grossH} />
              <rect className="chart-bar chart-bar-net" x={x + barWidth} y={PLOT_BOTTOM - netH} width={barWidth} height={netH} />
            </g>
          );
        })}
        <line className="chart-baseline" x1={PLOT_START} x2={PLOT_END} y1={PLOT_BOTTOM} y2={PLOT_BOTTOM} aria-hidden="true" />
      </svg>
      <figcaption className="hint">{t('dashboard.chart_axis_note')}</figcaption>
      {activePoint !== undefined && (
        <dl className="stats chart-readout">
          <dt className="stat-strong">{t('dashboard.chart_selected')}</dt>
          <dd className="stat-strong">{formatMonthTitle(activePoint.month)}</dd>
          <dt>{t('dashboard.legend_gross')}</dt>
          <dd>
            <Money agorot={activePoint.grossAgorot} />
          </dd>
          <dt>{t('dashboard.legend_net')}</dt>
          <dd>
            <Money agorot={activePoint.netAgorot} />
          </dd>
        </dl>
      )}
      <details className="chart-table">
        <summary>{t('dashboard.chart_table')}</summary>
        <table className="table">
          <caption className="visually-hidden">{title}</caption>
          <thead>
            <tr>
              <th scope="col">{t('estimate.month')}</th>
              <th scope="col">{t('dashboard.legend_gross')}</th>
              <th scope="col">{t('dashboard.legend_net')}</th>
            </tr>
          </thead>
          <tbody>
            {points.map((p) => (
              <tr key={p.month}>
                <th scope="row">{formatMonthTitle(p.month)}</th>
                <td>
                  <Money agorot={p.grossAgorot} />
                </td>
                <td>
                  <Money agorot={p.netAgorot} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </figure>
  );
}
