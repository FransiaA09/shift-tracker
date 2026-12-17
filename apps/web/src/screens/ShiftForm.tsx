import { useId, useRef, useState, type SyntheticEvent } from 'react';
import { useFocusFirstField, useRestoreFocusOnUnmount } from '../hooks/useFocus';
import type { Shift, ShiftInput, Workplace, WorkplaceId } from '../api/types';
import { t } from '../i18n';
import { TimeField } from '../components/TimeField';
import { prefs } from '../lib/prefs';
import { parseTimeText } from '../lib/timeInput';
import { addDays, formatDuration, formatShortDate, jerusalemDate, jerusalemTime, minutesBetween, toIsoUtc, zonedToUtc } from '../lib/time';
import { useServices } from '../services';
import { WorkplaceSelect } from './WorkplaceSelect';

export type SaveOutcome = 'saved' | 'queued' | 'rejected';

interface ShiftFormProps {
  readonly workplaces: readonly Workplace[];
  /** Edit this shift; when absent the form adds a new manual shift. */
  readonly initial?: Shift;
  readonly defaultDate: string;
  readonly defaultWorkplaceId: WorkplaceId | null;
  /** Back-fill mode: after saving, stay in the form and move to the next day (T2.4). */
  readonly stayAfterSave?: boolean;
  readonly onDone?: (outcome: SaveOutcome | 'deleted', shift: ShiftInput) => void;
  readonly onCancel?: () => void;
  /** Move focus into the form when it opens (it was opened by a button, not shown on page load). */
  readonly autoFocus?: boolean;
}

interface Fields {
  workplaceId: WorkplaceId | null;
  date: string;
  start: string;
  end: string;
  breakMinutes: string;
  note: string;
}

function initialFields(props: ShiftFormProps): Fields {
  const s = props.initial;
  if (s === undefined) {
    return { workplaceId: props.defaultWorkplaceId, date: props.defaultDate, start: '', end: '', breakMinutes: '0', note: '' };
  }
  return {
    workplaceId: s.workplace_id,
    date: jerusalemDate(new Date(s.start_utc)),
    start: jerusalemTime(new Date(s.start_utc)),
    end: s.end_utc === null ? '' : jerusalemTime(new Date(s.end_utc)),
    breakMinutes: String(s.break_minutes),
    note: s.note ?? '',
  };
}

/** Computes the UTC instants; an end time at or before the start time means the next day. */
function toInstants(f: Fields): { start: Date; end: Date | null } {
  const start = zonedToUtc(f.date, f.start);
  if (f.end === '') {
    return { start, end: null };
  }
  const endDate = f.end <= f.start ? addDays(f.date, 1) : f.date;
  return { start, end: zonedToUtc(endDate, f.end) };
}

type FieldError = 'required' | 'break_too_long' | 'invalid_break' | 'invalid_time';

/** Typed times normalised to "HH:MM" ("8" -> "08:00"); null when a non-empty time cannot be read. */
function normalise(f: Fields): Fields | null {
  const start = f.start.trim() === '' ? '' : parseTimeText(f.start);
  const end = f.end.trim() === '' ? '' : parseTimeText(f.end);
  if (start === null || end === null) {
    return null;
  }
  return { ...f, start, end };
}

function validate(raw: Fields, allowOpen: boolean): FieldError | null {
  if (raw.workplaceId === null || raw.date === '' || raw.start.trim() === '' || (raw.end.trim() === '' && !allowOpen)) {
    return 'required';
  }
  const f = normalise(raw);
  if (f === null) {
    return 'invalid_time';
  }
  const breakMinutes = Number(f.breakMinutes === '' ? '0' : f.breakMinutes);
  if (!Number.isInteger(breakMinutes) || breakMinutes < 0) {
    return 'invalid_break';
  }
  const { start, end } = toInstants(f);
  if (end !== null && breakMinutes >= minutesBetween(start, end)) {
    return 'break_too_long';
  }
  return null;
}

/** Manual shift entry and editing; keyboard-first (Enter saves, focus returns to the date). */
export function ShiftForm(props: ShiftFormProps) {
  const { workplaces, initial, stayAfterSave = false, onDone, onCancel, autoFocus = false } = props;
  const { outbox, newId } = useServices();
  const [fields, setFields] = useState<Fields>(() => initialFields(props));
  const [error, setError] = useState<FieldError | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const dateRef = useRef<HTMLInputElement>(null);
  const formRef = useRef<HTMLFormElement>(null);
  useFocusFirstField(formRef, autoFocus);
  useRestoreFocusOnUnmount();
  const uid = useId();
  const active = workplaces.filter((w) => !w.archived || w.id === fields.workplaceId);
  const allowOpen = initial?.end_utc === null;

  const set = (key: Exclude<keyof Fields, 'workplaceId'>) => (value: string) => {
    setFields((prev) => ({ ...prev, [key]: value }));
  };

  const preview = ((): string | null => {
    const f = normalise(fields);
    if (f === null || validate(fields, allowOpen) !== null || f.end === '') {
      return null;
    }
    const { start, end } = toInstants(f);
    if (end === null) {
      return null;
    }
    const minutes = minutesBetween(start, end) - Number(f.breakMinutes || '0');
    const overnight = f.end <= f.start;
    return overnight ? t('shift_form.duration_overnight', { duration: formatDuration(minutes) }) : t('shift_form.duration', { duration: formatDuration(minutes) });
  })();

  const outcomeOf = async (id: string): Promise<SaveOutcome> => {
    const report = await outbox.sync();
    if (report.sent.includes(id)) {
      return 'saved';
    }
    return outbox.getSnapshot().problems.some((p) => p.shiftId === id) ? 'rejected' : 'queued';
  };

  const submit = async (event: SyntheticEvent): Promise<void> => {
    event.preventDefault();
    const problem = validate(fields, allowOpen);
    setError(problem);
    const normal = normalise(fields);
    const workplaceId = fields.workplaceId;
    if (problem !== null || normal === null || workplaceId === null) {
      return;
    }
    setFields(normal);
    setBusy(true);
    const { start, end } = toInstants(normal);
    const shift: ShiftInput = {
      id: initial?.id ?? newId(),
      workplace_id: workplaceId,
      start_utc: toIsoUtc(start),
      end_utc: end === null ? null : toIsoUtc(end),
      break_minutes: Number(fields.breakMinutes || '0'),
      source: initial?.source ?? 'manual',
      note: fields.note.trim() === '' ? null : fields.note.trim(),
    };
    prefs.setLastWorkplace(shift.workplace_id);
    await outbox.enqueuePut(shift);
    const outcome = await outcomeOf(shift.id);
    setBusy(false);
    const label = { date: formatShortDate(normal.date), start: normal.start, end: normal.end };
    if (outcome === 'saved') {
      setStatus(t('shift_form.saved', label));
    } else if (outcome === 'queued') {
      setStatus(t('shift_form.queued', label));
    } else {
      setStatus(t('shift_form.rejected'));
    }
    if (stayAfterSave && outcome !== 'rejected') {
      // Next shift: same workplace and hours, next day; focus back on the date.
      setFields((prev) => ({ ...prev, date: addDays(normal.date, 1), note: '' }));
      dateRef.current?.focus();
      dateRef.current?.select();
    }
    onDone?.(outcome, shift);
  };

  const remove = async (): Promise<void> => {
    if (initial === undefined) {
      return;
    }
    setBusy(true);
    await outbox.enqueueDelete(initial.id);
    await outbox.sync();
    setBusy(false);
    onDone?.('deleted', initial);
  };

  return (
    <form
      ref={formRef}
      className="form"
      noValidate
      onSubmit={(event) => {
        void submit(event);
      }}
    >
      <WorkplaceSelect id={`${uid}-workplace`} workplaces={active} value={fields.workplaceId} onChange={(id) => {
          setFields((prev) => ({ ...prev, workplaceId: id }));
        }} />
      <div className="field-row">
        <div className="field">
          <label htmlFor={`${uid}-date`}>{t('shift_form.date')}</label>
          <input
            ref={dateRef}
            id={`${uid}-date`}
            className="input"
            type="date"
            required
            value={fields.date}
            onChange={(e) => {
              set('date')(e.target.value);
            }}
          />
        </div>
        <TimeField id={`${uid}-start`} label={t('shift_form.start')} required value={fields.start} onChange={set('start')} />
        <TimeField id={`${uid}-end`} label={t('shift_form.end')} required={!allowOpen} value={fields.end} onChange={set('end')} />
        <div className="field">
          <label htmlFor={`${uid}-break`}>{t('shift_form.break')}</label>
          <input
            id={`${uid}-break`}
            className="input input-narrow"
            type="number"
            inputMode="numeric"
            min="0"
            step="1"
            value={fields.breakMinutes}
            onChange={(e) => {
              set('breakMinutes')(e.target.value);
            }}
          />
        </div>
      </div>
      <div className="field">
        <label htmlFor={`${uid}-note`}>{t('shift_form.note')}</label>
        <input
          id={`${uid}-note`}
          className="input"
          type="text"
          value={fields.note}
          onChange={(e) => {
            set('note')(e.target.value);
          }}
        />
      </div>
      {preview !== null && <p className="hint">{preview}</p>}
      {error !== null && (
        <p className="error" role="alert">
          {error === 'required' && t('shift_form.error_required')}
          {error === 'break_too_long' && t('shift_form.error_break_too_long')}
          {error === 'invalid_break' && t('shift_form.error_invalid_break')}
          {error === 'invalid_time' && t('shift_form.error_invalid_time')}
        </p>
      )}
      <div className="button-row">
        <button type="submit" className="button button-primary" disabled={busy}>
          {initial === undefined ? t('shift_form.add') : t('common.save')}
        </button>
        {initial !== undefined &&
          (confirmDelete ? (
            <button
              type="button"
              className="button button-danger"
              disabled={busy}
              onClick={() => {
                void remove();
              }}
            >
              {t('shift_form.confirm_delete')}
            </button>
          ) : (
            <button
              type="button"
              className="button button-secondary"
              onClick={() => {
                setConfirmDelete(true);
              }}
            >
              {t('common.delete')}
            </button>
          ))}
        {onCancel !== undefined && (
          <button type="button" className="button button-secondary" onClick={onCancel}>
            {t('common.cancel')}
          </button>
        )}
      </div>
      <p role="status" className="form-status">
        {status}
      </p>
    </form>
  );
}
