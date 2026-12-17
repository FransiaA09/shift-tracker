import { useId, useRef, useState, type SyntheticEvent } from 'react';
import { ApiError } from '../api/client';
import type { DayMark, DayMarkKind, Workplace, WorkplaceId } from '../api/types';
import { errorMessage } from '../errors';
import { useFocusFirstField, useFocusRescue } from '../hooks/useFocus';
import { t } from '../i18n';
import { useServices } from '../services';

type Editing = { readonly kind: 'none' } | { readonly kind: 'add'; readonly markKind: DayMarkKind } | { readonly kind: 'edit'; readonly mark: DayMark };

export function markKindLabel(kind: DayMarkKind): string {
  return kind === 'vacation' ? t('day_marks.kind_vacation') : t('day_marks.kind_sick');
}

/** Vacation and sick marks of one day (T4.1, D18): a calendar note only, no pay effect, no balance. */
export function DayMarksSection({
  date,
  marks,
  workplaces,
  onChanged,
}: {
  readonly date: string;
  readonly marks: readonly DayMark[];
  readonly workplaces: readonly Workplace[];
  readonly onChanged: () => void;
}) {
  const { api } = useServices();
  const uid = useId();
  const [editing, setEditing] = useState<Editing>({ kind: 'none' });
  const [confirmDelete, setConfirmDelete] = useState<number | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const sectionRef = useRef<HTMLElement>(null);
  const titleRef = useRef<HTMLHeadingElement>(null);
  useFocusRescue(sectionRef, () => titleRef.current);

  const changed = (text: string): void => {
    setMessage(text);
    setEditing({ kind: 'none' });
    setConfirmDelete(null);
    onChanged();
  };

  const remove = async (mark: DayMark): Promise<void> => {
    try {
      await api.deleteDayMark(mark.id);
      changed(t('day_marks.deleted'));
    } catch (e) {
      setMessage(errorMessage(e));
    }
  };

  return (
    <section ref={sectionRef} className="day-marks" aria-labelledby={`${uid}-title`}>
      <h3 id={`${uid}-title`} ref={titleRef} className="card-title" tabIndex={-1}>
        {t('day_marks.title')}
      </h3>
      <p className="hint">{t('day_marks.hint')}</p>
      {marks.length > 0 && (
        <ul className="plain-list card-list">
          {marks.map((m) => {
            const w = workplaces.find((x) => x.id === m.workplace_id);
            const kind = markKindLabel(m.kind);
            return (
              <li key={m.id}>
                <p className="totals-line">
                  <span className={`day-mark-badge day-mark-${m.kind}`}>{kind}</span>
                  {w !== undefined && (
                    <>
                      <span className="chip-dot" style={{ backgroundColor: w.colour }} />
                      <span>{w.name}</span>
                    </>
                  )}
                </p>
                {m.note !== null && <p className="hint">{m.note}</p>}
                <div className="button-row">
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-label={t('day_marks.edit_label', { kind })}
                    onClick={() => {
                      setMessage(null);
                      setEditing({ kind: 'edit', mark: m });
                    }}
                  >
                    {t('common.edit')}
                  </button>
                  {confirmDelete === m.id ? (
                    <button
                      type="button"
                      className="button button-danger"
                      onClick={() => {
                        void remove(m);
                      }}
                    >
                      {t('day_marks.confirm_delete')}
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('day_marks.delete_label', { kind })}
                      onClick={() => {
                        setConfirmDelete(m.id);
                      }}
                    >
                      {t('common.delete')}
                    </button>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
      {editing.kind === 'none' && (
        <div className="button-row">
          {(['vacation', 'sick'] as const).map((k) => (
            <button
              key={k}
              type="button"
              className="button button-secondary"
              onClick={() => {
                setMessage(null);
                setEditing({ kind: 'add', markKind: k });
              }}
            >
              {k === 'vacation' ? t('day_marks.add_vacation') : t('day_marks.add_sick')}
            </button>
          ))}
        </div>
      )}
      {editing.kind !== 'none' && (
        <DayMarkForm
          key={editing.kind === 'edit' ? editing.mark.id : `add-${editing.markKind}`}
          date={date}
          workplaces={workplaces.filter((w) => !w.archived || (editing.kind === 'edit' && w.id === editing.mark.workplace_id))}
          initial={editing.kind === 'edit' ? editing.mark : undefined}
          defaultKind={editing.kind === 'add' ? editing.markKind : 'vacation'}
          onSaved={() => {
            changed(t('day_marks.saved'));
          }}
          onCancel={() => {
            setEditing({ kind: 'none' });
          }}
        />
      )}
      <p role="status">{message}</p>
    </section>
  );
}

function DayMarkForm({
  date,
  workplaces,
  initial,
  defaultKind,
  onSaved,
  onCancel,
}: {
  readonly date: string;
  readonly workplaces: readonly Workplace[];
  readonly initial: DayMark | undefined;
  readonly defaultKind: DayMarkKind;
  readonly onSaved: () => void;
  readonly onCancel: () => void;
}) {
  const { api } = useServices();
  const uid = useId();
  const [kind, setKind] = useState<DayMarkKind>(initial?.kind ?? defaultKind);
  const [workplaceId, setWorkplaceId] = useState<WorkplaceId | null>(initial?.workplace_id ?? null);
  const [note, setNote] = useState(initial?.note ?? '');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const formRef = useRef<HTMLFormElement>(null);
  useFocusFirstField(formRef);

  const submit = async (event: SyntheticEvent): Promise<void> => {
    event.preventDefault();
    const input = { date, kind, workplace_id: workplaceId, note: note.trim() === '' ? null : note.trim() };
    setBusy(true);
    try {
      if (initial === undefined) {
        await api.createDayMark(input);
      } else {
        await api.updateDayMark(initial.id, input);
      }
      onSaved();
    } catch (e) {
      setError(e instanceof ApiError && e.code === 'day_mark_exists' ? t('day_marks.exists') : errorMessage(e));
      setBusy(false);
    }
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
      <h4 className="card-title">{initial === undefined ? (kind === 'vacation' ? t('day_marks.add_vacation') : t('day_marks.add_sick')) : t('day_marks.edit_title')}</h4>
      <div className="field-row">
        <div className="field">
          <label htmlFor={`${uid}-kind`}>{t('day_marks.kind')}</label>
          <select
            id={`${uid}-kind`}
            className="input"
            value={kind}
            onChange={(e) => {
              setKind(e.target.value === 'sick' ? 'sick' : 'vacation');
            }}
          >
            <option value="vacation">{t('day_marks.kind_vacation')}</option>
            <option value="sick">{t('day_marks.kind_sick')}</option>
          </select>
        </div>
        <div className="field">
          <label htmlFor={`${uid}-workplace`}>{t('day_marks.workplace_optional')}</label>
          <select
            id={`${uid}-workplace`}
            className="input"
            value={workplaceId ?? ''}
            onChange={(e) => {
              setWorkplaceId(e.target.value === '' ? null : Number(e.target.value));
            }}
          >
            <option value="">{t('day_marks.no_workplace')}</option>
            {workplaces.map((w) => (
              <option key={w.id} value={w.id}>
                {w.name}
              </option>
            ))}
          </select>
        </div>
      </div>
      <div className="field">
        <label htmlFor={`${uid}-note`}>{t('day_marks.note')}</label>
        <input
          id={`${uid}-note`}
          className="input"
          type="text"
          maxLength={2000}
          value={note}
          onChange={(e) => {
            setNote(e.target.value);
          }}
        />
      </div>
      {error !== null && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="button-row">
        <button type="submit" className="button button-primary" disabled={busy}>
          {t('common.save')}
        </button>
        <button type="button" className="button button-secondary" onClick={onCancel}>
          {t('common.cancel')}
        </button>
      </div>
    </form>
  );
}
