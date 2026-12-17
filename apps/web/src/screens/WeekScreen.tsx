import { useCallback, useRef, useState } from 'react';
import type { Holiday, OvertimeBucket, RangeTotals, Shift, Workplace, WorkplaceTotals } from '../api/types';
import { Screen, screenTitleId } from '../components/Screen';
import { errorMessage } from '../errors';
import { useAsync } from '../hooks/useAsync';
import { useFocusRescue } from '../hooks/useFocus';
import { t } from '../i18n';
import { formatAgorot, formatBasisPoints } from '../lib/money';
import { defaultWorkplaceId } from '../lib/prefs';
import {
  addDays,
  formatDateRange,
  formatDayMonth,
  formatDuration,
  hebrewDate,
  isIsoDate,
  jerusalemDate,
  jerusalemTime,
  minutesBetween,
  weekdayLong,
  weekStartOf,
} from '../lib/time';
import { overlayPending } from '../offline/outbox';
import { weekHash } from '../routes';
import { useOutbox, useServices } from '../services';
import { useHashParam } from '../useHashRoute';
import { useWorkplaces } from './ClockScreen';
import { ShiftForm } from './ShiftForm';

/** The open form; `week` ties it to the week it was opened in, so another week starts closed. */
type Editing = ({ readonly kind: 'add'; readonly date: string } | { readonly kind: 'edit'; readonly shift: Shift }) & { readonly week: string };

interface WeekData {
  readonly shifts: Shift[];
  readonly holidays: Holiday[];
}

/** Shifts and holidays of the week starting on `sunday`. */
function useWeekDays(sunday: string) {
  const { api } = useServices();
  const loader = useCallback(async (): Promise<WeekData> => {
    const saturday = addDays(sunday, 6);
    const years = [...new Set([sunday.slice(0, 4), saturday.slice(0, 4)])].map(Number);
    const [shifts, holidays] = await Promise.all([
      api.listShifts(sunday, saturday),
      Promise.all(years.map((y) => api.holidays(y))).then(
        (lists) => lists.flat(),
        () => [] as Holiday[],
      ),
    ]);
    return { shifts, holidays };
  }, [api, sunday]);
  return useAsync(loader, sunday);
}

/** The server's totals for Sunday..Saturday (ADR-0004: nothing is summed in the browser). */
function useWeekTotals(sunday: string) {
  const { api } = useServices();
  const loader = useCallback(() => api.totalsRange(sunday, addDays(sunday, 6)), [api, sunday]);
  return useAsync(loader, sunday);
}

/**
 * One Sunday..Saturday week (#/week/YYYY-MM-DD): the server's totals for the week (ADR-0004: the
 * browser only formats them) and the seven days with their shifts, editable in place.
 */
export function WeekScreen() {
  const { now, outbox } = useServices();
  useOutbox(); // re-render when queued changes come and go
  const param = useHashParam();
  const today = jerusalemDate(new Date(now()));
  const sunday = weekStartOf(isIsoDate(param) ? param : today);
  const saturday = addDays(sunday, 6);
  const days = Array.from({ length: 7 }, (_, i) => addDays(sunday, i));
  const [openForm, setEditing] = useState<Editing | null>(null);
  const daysRef = useRef<HTMLOListElement>(null);
  // A deleted shift takes its row (the form's opener) with it: focus goes to the screen title.
  useFocusRescue(daysRef, () => document.getElementById(screenTitleId('week')));
  const editing = openForm?.week === sunday ? openForm : null;
  const workplaces = useWorkplaces();
  const wpList = workplaces.status === 'ok' ? workplaces.data.list : [];

  const data = useWeekDays(sunday);
  const totals = useWeekTotals(sunday);

  const ops = outbox.pendingOps();
  const pendingIds = new Set(ops.map((op) => (op.kind === 'delete' ? op.id : op.shift.id)));
  const shifts = overlayPending(data.status === 'ok' ? data.data.shifts : [], ops).filter((s) => {
    const d = jerusalemDate(new Date(s.start_utc));
    return d >= sunday && d <= saturday;
  });
  const holidays = data.status === 'ok' ? data.data.holidays : [];

  const onChanged = (): void => {
    setEditing(null);
    data.reload();
    totals.reload();
  };

  return (
    <Screen id="week" title={t('screens.week.title')}>
      <div className="week-head">
        <a className="text-link back-link" href="#/calendar">
          {t('week.back_to_calendar')}
        </a>
        <div className="period-nav">
          <a className="button button-secondary period-step" href={weekHash(addDays(sunday, -7))} aria-label={t('common.previous_week')}>
            <Chevron />
          </a>
          <div className="period-title">
            <h2 className="month-title" aria-live="polite">
              <bdi>{formatDateRange(sunday, saturday)}</bdi>
            </h2>
            <p className="hint">{t('week.hebrew_start', { hebrew: hebrewDate(sunday), hebrew_end: hebrewDate(saturday) })}</p>
          </div>
          <a className="button button-secondary period-step" href={weekHash(addDays(sunday, 7))} aria-label={t('common.next_week')}>
            <Chevron flip />
          </a>
        </div>
        {weekStartOf(today) !== sunday && (
          <a className="text-link" href={weekHash(weekStartOf(today))}>
            {t('week.this_week')}
          </a>
        )}
      </div>

      <section className="week-summary" aria-label={t('week.summary_label')}>
        {totals.status === 'loading' && <p role="status">{t('common.loading')}</p>}
        {totals.status === 'error' && <p className="hint">{t('week.totals_unavailable')}</p>}
        {totals.status === 'ok' && <WeekSummary totals={totals.data} workplaces={wpList} />}
      </section>

      {data.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {data.status === 'error' && <p role="alert">{errorMessage(data.error)}</p>}

      <ol ref={daysRef} className="plain-list week-days" aria-label={t('week.days_label')}>
        {days.map((date) => {
          const dayShifts = shifts.filter((s) => jerusalemDate(new Date(s.start_utc)) === date);
          const holiday = holidays.find((h) => h.date === date);
          const dayTotals = totals.status === 'ok' ? dayLines(totals.data.workplaces, date) : [];
          return (
            <li key={date} className={`card week-day${date === today ? ' week-day-today' : ''}`}>
              <div className="week-day-head">
                <h3 className="week-day-title">
                  <span className="week-day-name">{weekdayLong(date)}</span>{' '}
                  <bdi className="week-day-date">{formatDayMonth(date)}</bdi>
                  {date === today && <span className="badge badge-primary">{t('week.today')}</span>}
                </h3>
                <p className="hint week-day-sub">
                  {hebrewDate(date)}
                  {holiday !== undefined && <span className="badge badge-holiday">{holiday.name_he}</span>}
                </p>
                <button
                  type="button"
                  className="button button-icon"
                  aria-label={t('week.add_on', { date: `${weekdayLong(date)} ${formatDayMonth(date)}` })}
                  onClick={() => {
                    setEditing({ kind: 'add', date, week: sunday });
                  }}
                >
                  <PlusIcon />
                </button>
              </div>

              {dayShifts.length === 0 && <p className="hint">{t('week.no_shifts')}</p>}
              {dayShifts.length > 0 && (
                <ul className="plain-list shift-list">
                  {dayShifts.map((s) => (
                    <li key={s.id}>
                      <ShiftRow
                        shift={s}
                        workplace={wpList.find((w) => w.id === s.workplace_id)}
                        pending={pendingIds.has(s.id)}
                        onEdit={() => {
                          setEditing({ kind: 'edit', shift: s, week: sunday });
                        }}
                      />
                    </li>
                  ))}
                </ul>
              )}

              {dayTotals.length > 0 && (
                <ul className="plain-list day-totals" aria-label={t('week.day_gross')}>
                  {dayTotals.map(({ workplaceId, minutes, gross }) => {
                    const w = wpList.find((x) => x.id === workplaceId);
                    return (
                      <li key={workplaceId} className="day-total">
                        {dayTotals.length > 1 && <span className="chip-dot" style={{ backgroundColor: w?.colour ?? 'currentColor' }} />}
                        <bdi>{formatDuration(minutes)}</bdi>
                        <span className="day-total-sep" aria-hidden="true">
                          ·
                        </span>
                        <bdi className="day-total-money">{formatAgorot(gross)}</bdi>
                      </li>
                    );
                  })}
                </ul>
              )}

              {editing !== null && (editing.kind === 'add' ? editing.date === date : jerusalemDate(new Date(editing.shift.start_utc)) === date) && (
                <ShiftForm
                  key={editing.kind === 'edit' ? editing.shift.id : `add-${date}`}
                  workplaces={wpList}
                  {...(editing.kind === 'edit' ? { initial: editing.shift } : {})}
                  defaultDate={date}
                  defaultWorkplaceId={defaultWorkplaceId(wpList)}
                  autoFocus
                  onDone={onChanged}
                  onCancel={() => {
                    setEditing(null);
                  }}
                />
              )}
            </li>
          );
        })}
      </ol>
    </Screen>
  );
}

/** Per-workplace hours and gross of one date, exactly as the server returned them. */
function dayLines(workplaces: readonly WorkplaceTotals[], date: string): { workplaceId: number; minutes: number; gross: number }[] {
  return workplaces.flatMap((w) => {
    const day = w.days?.find((d) => d.date === date);
    return day === undefined || day.worked_minutes === 0 ? [] : [{ workplaceId: w.workplace_id, minutes: day.worked_minutes, gross: day.gross_agorot }];
  });
}

function bucketLabel(b: OvertimeBucket): string {
  const rate = formatBasisPoints(b.rate_bp);
  if (b.kind === 'rest_day') {
    return t('week.rest_day', { rate });
  }
  if (b.kind === 'rest_day_overtime') {
    return t('week.rest_day_overtime', { rate });
  }
  return t('week.overtime', { rate });
}

function WeekSummary({ totals, workplaces }: { readonly totals: RangeTotals; readonly workplaces: readonly Workplace[] }) {
  const several = totals.workplaces.length > 1;
  return (
    <div className="summary">
      <div className="stat-cards">
        <article className="stat-card stat-card-hours">
          <h3 className="stat-label">{t('week.worked')}</h3>
          <p className="stat-big">
            <bdi>{formatDuration(totals.combined.worked_minutes)}</bdi>
          </p>
        </article>
        <article className="stat-card stat-card-money">
          <h3 className="stat-label">{t('week.gross')}</h3>
          <p className="stat-big">
            <bdi>{formatAgorot(totals.combined.gross_agorot)}</bdi>
          </p>
          <p className="stat-note">{t('week.estimate_note')}</p>
        </article>
      </div>
      {totals.unverified_params.length > 0 && (
        <p className="warning" role="note">
          {t('totals.unverified', { count: totals.unverified_params.length })}
        </p>
      )}
      {totals.workplaces.length > 0 && (
        <article className="card">
          <h3 className="card-title">{several ? t('week.by_workplace') : t('week.breakdown')}</h3>
          {totals.workplaces.map((w) => {
            const wp = workplaces.find((x) => x.id === w.workplace_id);
            return (
              <div key={w.workplace_id} className="wp-breakdown" style={{ borderInlineStartColor: wp?.colour ?? 'transparent' }}>
                {several && (
                  <p className="wp-breakdown-head">
                    <span className="chip-dot" style={{ backgroundColor: wp?.colour ?? 'currentColor' }} />
                    <span className="wp-breakdown-name">{wp?.name ?? t('totals.unknown_workplace')}</span>
                    <bdi>{formatDuration(w.worked_minutes)}</bdi>
                    <bdi className="wp-breakdown-money">{formatAgorot(w.gross_agorot)}</bdi>
                  </p>
                )}
                <dl className="stats">
                  <dt>{t('week.regular')}</dt>
                  <dd>
                    <bdi>{formatDuration(w.regular_minutes)}</bdi>
                  </dd>
                  {w.overtime_minutes.map((b) => (
                    <BucketRow key={`${b.kind ?? 'overtime'}-${b.rate_bp}`} bucket={b} />
                  ))}
                </dl>
                {w.overtime_minutes.length === 0 && <p className="hint">{t('week.no_overtime')}</p>}
              </div>
            );
          })}
        </article>
      )}
    </div>
  );
}

function BucketRow({ bucket }: { readonly bucket: OvertimeBucket }) {
  return (
    <>
      <dt>
        <span className={`rate-pill rate-pill-${bucket.kind ?? 'overtime'}`}>{bucketLabel(bucket)}</span>
      </dt>
      <dd>
        <bdi>{formatDuration(bucket.minutes)}</bdi>
      </dd>
    </>
  );
}

function ShiftRow({
  shift,
  workplace,
  pending,
  onEdit,
}: {
  readonly shift: Shift;
  readonly workplace: Workplace | undefined;
  readonly pending: boolean;
  readonly onEdit: () => void;
}) {
  const range = `${jerusalemTime(new Date(shift.start_utc))}–${shift.end_utc === null ? t('calendar.running') : jerusalemTime(new Date(shift.end_utc))}`;
  const minutes = shift.end_utc === null ? null : minutesBetween(new Date(shift.start_utc), new Date(shift.end_utc)) - shift.break_minutes;
  return (
    <button
      type="button"
      className="shift-row"
      style={{ borderInlineStartColor: workplace?.colour ?? 'currentColor' }}
      aria-label={`${t('week.edit_shift', { range })}, ${workplace?.name ?? t('totals.unknown_workplace')}${pending ? `, ${t('week.pending')}` : ''}`}
      onClick={onEdit}
    >
      <span className="shift-row-main">
        <bdi className="shift-row-range" dir="ltr">
          {range}
        </bdi>
        <span className="shift-row-place">{workplace?.name ?? t('totals.unknown_workplace')}</span>
      </span>
      {pending && <span className="badge badge-pending">{t('week.pending')}</span>}
      {minutes !== null && <bdi className="shift-row-hours">{formatDuration(minutes)}</bdi>}
    </button>
  );
}

/** Points to the inline start ("previous" in RTL reading order); mirrored with the text direction. */
function Chevron({ flip = false }: { readonly flip?: boolean }) {
  return (
    <svg className={`chevron${flip ? ' chevron-end' : ''}`} viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
      <path d="M9 6l6 6-6 6" />
    </svg>
  );
}

function PlusIcon() {
  return (
    <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round">
      <path d="M12 5v14M5 12h14" />
    </svg>
  );
}
