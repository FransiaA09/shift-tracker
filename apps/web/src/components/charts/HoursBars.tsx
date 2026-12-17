import { formatDuration } from '../../lib/time';
import { percentOf } from './scale';

export interface HoursBarRow {
  readonly key: number;
  readonly name: string;
  /** Workplace colour: a non-text marker only (outlined, never behind text). */
  readonly colour: string;
  readonly minutes: number;
}

/**
 * Horizontal bars of worked hours per workplace (ADR-0006). A category axis, so rows follow reading
 * order and bars grow from the inline start. Name and hours are real text; the bar is decoration.
 */
export function HoursBars({ rows, label }: { readonly rows: readonly HoursBarRow[]; readonly label: string }) {
  const max = Math.max(0, ...rows.map((r) => r.minutes));
  return (
    <ul className="hours-bars" aria-label={label}>
      {rows.map((row) => (
        <li key={row.key} className="hours-bar-row">
          <span className="hours-bar-name">{row.name}</span>
          <span className="hours-bar-track" aria-hidden="true">
            <span className="hours-bar-fill" style={{ backgroundColor: row.colour, inlineSize: `${percentOf(row.minutes, max)}%` }} />
          </span>
          <bdi className="hours-bar-value">{formatDuration(row.minutes)}</bdi>
        </li>
      ))}
    </ul>
  );
}
