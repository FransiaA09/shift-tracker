import { useCallback, useRef, useState } from 'react';
import type { DayMark, Holiday, Shift, Workplace, WorkplaceId } from '../api/types';
import { Screen } from '../components/Screen';
import { errorMessage } from '../errors';
import { useAsync } from '../hooks/useAsync';
import { useFocusRescue } from '../hooks/useFocus';
import { t } from '../i18n';
import { defaultWorkplaceId } from '../lib/prefs';
import { addDays, formatDateRange, formatDuration, formatLongDate, formatMonthTitle, hebrewDate, jerusalemDate, jerusalemTime, minutesBetween, monthGrid, monthOf, weekday, weekdayNames, weekStartOf } from '../lib/time';
import { weekHash } from '../routes';
import { overlayPending } from '../offline/outbox';
import { useOutbox, useServices } from '../services';
import { useWorkplaces } from './ClockScreen';
import { DayMarksSection, markKindLabel } from './DayMarksSection';
import { ShiftForm } from './ShiftForm';
import { MonthNav } from './TotalsScreen';

interface MonthData {
  readonly shifts: Shift[];
  readonly holidays: Holiday[];
  /** Vacation and sick marks (T4.1); empty when they could not be loaded. */
  readonly marks: DayMark[];
  /** Holidays could not be loaded (the calendar still works without them). */
  readonly holidaysFailed: boolean;
}

type Editing = { readonly kind: 'add' } | { readonly kind: 'edit'; readonly shift: Shift } | null;

/** Month calendar (T2.5): Sunday-first, workplace colours, holidays, Hebrew date (D9); tap a day to add, edit or delete. */
export function CalendarScreen() {
  const { api, now, outbox } = useServices();
  useOutbox(); // re-render when queued changes come and go
  const today = jerusalemDate(new Date(now()));
  const [month, setMonth] = useState(monthOf(today));
  const [selected, setSelected] = useState<string | null>(null);
  const [editing, setEditing] = useState<Editing>(null);
  const workplaces = useWorkplaces();
  const grid = monthGrid(month);

  const loader = useCallback(async (): Promise<MonthData> => {
    const days = monthGrid(month);
    const first = days[0] ?? `${month}-01`;
    const last = days[days.length - 1] ?? `${month}-28`;
    const years = [...new Set([first.slice(0, 4), last.slice(0, 4)])].map(Number);
    const [shifts, marks, holidays] = await Promise.all([
      api.listShifts(first, last),
      api.listDayMarks(first, last).catch(() => [] as DayMark[]),
      Promise.all(years.map((y) => api.holidays(y))).then(
        (lists) => ({ list: lists.flat(), failed: false }),
        () => ({ list: [] as Holiday[], failed: true }),
      ),
    ]);
    return { shifts, marks, holidays: holidays.list, holidaysFailed: holidays.failed };
  }, [api, month]);
  const data = useAsync(loader, month);

  const wpList = workplaces.status === 'ok' ? workplaces.data.list : [];
  const serverShifts = data.status === 'ok' ? data.data.shifts : [];
  const shifts = overlayPending(serverShifts, outbox.pendingOps());
  const holidays = data.status === 'ok' ? data.data.holidays : [];
  const marks = data.status === 'ok' ? data.data.marks : [];

  const shiftsOn = (date: string): Shift[] => shifts.filter((s) => jerusalemDate(new Date(s.start_utc)) === date);
  const holidayOn = (date: string): Holiday | undefined => holidays.find((h) => h.date === date);
  const marksOn = (date: string): DayMark[] => marks.filter((m) => m.date === date);
  const names = weekdayNames();

  return (
    <Screen id="calendar" title={t('screens.calendar.title')}>
      <MonthNav
        month={month}
        onChange={(m) => {
          setMonth(m);
          setSelected(null);
          setEditing(null);
        }}
      />
      {data.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {data.status === 'error' && <p role="alert">{errorMessage(data.error)}</p>}
      {data.status === 'ok' && data.data.holidaysFailed && <p className="hint">{t('calendar.holidays_unavailable')}</p>}

      <div className="calendar">
        <div className="calendar-weekdays" aria-hidden="true">
          <span className="calendar-weekday calendar-week-spacer" />
          {names.map((n) => (
            <span key={n.long} className="calendar-weekday">
              {n.narrow}
            </span>
          ))}
        </div>
        <ol className="calendar-grid" aria-label={formatMonthTitle(month)}>
          {grid.flatMap((date) => {
            const dayShifts = shiftsOn(date);
            const holiday = holidayOn(date);
            const dayMarks = marksOn(date);
            const outside = monthOf(date) !== month;
            const label = [
              formatLongDate(date),
              hebrewDate(date),
              holiday?.name_he,
              ...dayMarks.map((m) => markKindLabel(m.kind)),
              dayShifts.length > 0 ? t('calendar.shift_count', { count: dayShifts.length }) : undefined,
            ]
              .filter((part) => part !== undefined)
              .join(', ');
            const weekLink =
              weekday(date) === 0 ? (
                <li key={`week-${date}`} className="calendar-week-cell">
                  <a
                    className="calendar-week-link"
                    href={weekHash(date)}
                    aria-label={t('calendar.open_week', { range: formatDateRange(date, addDays(date, 6)) })}
                  >
                    <span className="calendar-week-text">{t('calendar.week_chip')}</span>
                    <svg className="calendar-week-icon" viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
                      <path d="M15 6l-6 6 6 6" />
                    </svg>
                  </a>
                </li>
              ) : null;
            return [
              weekLink,
              <li key={date} className="calendar-cell">
                <button
                  type="button"
                  className={`calendar-day${outside ? ' calendar-day-outside' : ''}${holiday === undefined ? '' : ' calendar-day-holiday'}${date === today ? ' calendar-day-today' : ''}`}
                  aria-label={label}
                  aria-pressed={selected === date}
                  aria-current={date === today ? 'date' : undefined}
                  onClick={() => {
                    setSelected(date);
                    setEditing(null);
                  }}
                >
                  <span className="calendar-day-number">
                    <bdi>{Number(date.slice(8))}</bdi>
                  </span>
                  <span className="calendar-hebrew">{hebrewDate(date)}</span>
                  {holiday !== undefined && <span className="calendar-holiday">{holiday.name_he}</span>}
                  {[...new Set(dayMarks.map((m) => m.kind))].map((k) => (
                    <span key={k} className={`calendar-mark day-mark-${k}`}>
                      {markKindLabel(k)}
                    </span>
                  ))}
                  <span className="calendar-chips">
                    {dayShifts.map((s) => (
                      <span key={s.id} className="chip-bar" style={{ backgroundColor: colourOf(wpList, s.workplace_id) }} />
                    ))}
                  </span>
                </button>
              </li>,
            ];
          })}
        </ol>
      </div>

      {selected !== null && (
        <DayPanel
          date={selected}
          holiday={holidayOn(selected)}
          shifts={shiftsOn(selected)}
          marks={marksOn(selected)}
          workplaces={wpList}
          editing={editing}
          setEditing={setEditing}
          onChanged={() => {
            setEditing(null);
            data.reload();
          }}
        />
      )}
    </Screen>
  );
}

function colourOf(workplaces: readonly Workplace[], id: WorkplaceId): string {
  return workplaces.find((w) => w.id === id)?.colour ?? 'currentColor';
}

function DayPanel({
  date,
  holiday,
  shifts,
  marks,
  workplaces,
  editing,
  setEditing,
  onChanged,
}: {
  readonly date: string;
  readonly holiday: Holiday | undefined;
  readonly shifts: readonly Shift[];
  readonly marks: readonly DayMark[];
  readonly workplaces: readonly Workplace[];
  readonly editing: Editing;
  readonly setEditing: (editing: Editing) => void;
  readonly onChanged: () => void;
}) {
  const panelRef = useRef<HTMLElement>(null);
  const titleRef = useRef<HTMLHeadingElement>(null);
  useFocusRescue(panelRef, () => titleRef.current);
  return (
    <section ref={panelRef} className="card day-panel" aria-labelledby="day-panel-title">
      <h2 id="day-panel-title" ref={titleRef} className="card-title" tabIndex={-1}>
        {formatLongDate(date)}
      </h2>
      <p className="hint">
        {hebrewDate(date)}
        {holiday !== undefined && ` · ${holiday.name_he}`}
      </p>
      <a className="text-link" href={weekHash(weekStartOf(date))}>
        {t('calendar.open_day_week')}
      </a>
      {shifts.length === 0 && <p>{t('calendar.no_shifts')}</p>}
      <ul className="plain-list shift-list">
        {shifts.map((s) => {
          const w = workplaces.find((x) => x.id === s.workplace_id);
          const range = `${jerusalemTime(new Date(s.start_utc))}–${s.end_utc === null ? t('calendar.running') : jerusalemTime(new Date(s.end_utc))}`;
          const minutes = s.end_utc === null ? null : minutesBetween(new Date(s.start_utc), new Date(s.end_utc)) - s.break_minutes;
          return (
            <li key={s.id} className="shift-item">
              <span className="chip-dot" style={{ backgroundColor: w?.colour ?? 'currentColor' }} />
              <span className="shift-item-text">
                {w?.name ?? t('totals.unknown_workplace')} <bdi dir="ltr">{range}</bdi>
                {minutes !== null && (
                  <>
                    {' '}
                    (<bdi>{formatDuration(minutes)}</bdi>)
                  </>
                )}
              </span>
              <button
                type="button"
                className="button button-secondary"
                aria-label={t('calendar.edit_shift', { range })}
                onClick={() => {
                  setEditing({ kind: 'edit', shift: s });
                }}
              >
                {t('common.edit')}
              </button>
            </li>
          );
        })}
      </ul>
      {editing === null && (
        <button
          type="button"
          className="button button-primary"
          onClick={() => {
            setEditing({ kind: 'add' });
          }}
        >
          {t('calendar.add_shift')}
        </button>
      )}
      {editing !== null && (
        <ShiftForm
          key={editing.kind === 'edit' ? editing.shift.id : `add-${date}`}
          workplaces={workplaces}
          {...(editing.kind === 'edit' ? { initial: editing.shift } : {})}
          defaultDate={date}
          defaultWorkplaceId={defaultWorkplaceId(workplaces)}
          autoFocus
          onDone={onChanged}
          onCancel={() => {
            setEditing(null);
          }}
        />
      )}
      <DayMarksSection key={date} date={date} marks={marks} workplaces={workplaces} onChanged={onChanged} />
    </section>
  );
}
