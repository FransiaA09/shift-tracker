import { useCallback, useId, useRef, useState, type SyntheticEvent } from 'react';
import type { Bonus, BonusInput, Workplace, WorkplaceId } from '../api/types';
import { errorMessage } from '../errors';
import { useAsync } from '../hooks/useAsync';
import { useFocusFirstField, useFocusRescue } from '../hooks/useFocus';
import { t } from '../i18n';
import { agorotToInput, formatAgorot, parseShekelsToAgorot } from '../lib/money';
import { addDays, addMonths, formatShortDate, monthOf } from '../lib/time';
import { useServices } from '../services';
import { WorkplaceSelect } from './WorkplaceSelect';

type Editing = { readonly kind: 'none' } | { readonly kind: 'add' } | { readonly kind: 'edit'; readonly bonus: Bonus };

/**
 * Bonus entries of one month (T3.2, D4): a bonus belongs to the month whose income it is.
 * `onChanged` lets the totals reload, because the server adds bonuses to the month's figures.
 */
export function BonusesSection({
  month,
  workplaces,
  onChanged,
}: {
  readonly month: string;
  readonly workplaces: readonly Workplace[];
  readonly onChanged: () => void;
}) {
  const { api } = useServices();
  const uid = useId();
  const loader = useCallback(() => api.listBonuses(month), [api, month]);
  const bonuses = useAsync(loader, month);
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
    bonuses.reload();
    onChanged();
  };

  const remove = async (bonus: Bonus): Promise<void> => {
    try {
      await api.deleteBonus(bonus.id);
      changed(t('bonuses.deleted'));
    } catch (e) {
      setMessage(errorMessage(e));
    }
  };

  const nameOf = (id: WorkplaceId): Workplace | undefined => workplaces.find((w) => w.id === id);
  const active = workplaces.filter((w) => !w.archived);

  return (
    <section ref={sectionRef} className="card" aria-labelledby={`${uid}-title`}>
      <h3 id={`${uid}-title`} ref={titleRef} className="card-title" tabIndex={-1}>
        {t('bonuses.title')}
      </h3>
      <p className="hint">{t('bonuses.hint')}</p>
      {bonuses.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {bonuses.status === 'error' && <p role="alert">{errorMessage(bonuses.error)}</p>}
      {bonuses.status === 'ok' && bonuses.data.length === 0 && <p>{t('bonuses.empty')}</p>}
      {bonuses.status === 'ok' && bonuses.data.length > 0 && (
        <ul className="plain-list card-list">
          {bonuses.data.map((b) => {
            const w = nameOf(b.workplace_id);
            return (
              <li key={b.id}>
                <p className="totals-line">
                  <span className="chip-dot" style={{ backgroundColor: w?.colour ?? 'transparent' }} />
                  <span>{w?.name ?? t('totals.unknown_workplace')}</span>
                  <bdi className="stat-strong">{formatAgorot(b.amount_agorot)}</bdi>
                </p>
                {b.paid_on !== null && (
                  <p className="hint">
                    {t('bonuses.paid_on_value')} <bdi>{formatShortDate(b.paid_on)}</bdi>
                  </p>
                )}
                {b.note !== null && <p className="hint">{b.note}</p>}
                <div className="button-row">
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-label={t('bonuses.edit_label', { amount: formatAgorot(b.amount_agorot) })}
                    onClick={() => {
                      setMessage(null);
                      setEditing({ kind: 'edit', bonus: b });
                    }}
                  >
                    {t('common.edit')}
                  </button>
                  {confirmDelete === b.id ? (
                    <button
                      type="button"
                      className="button button-danger"
                      onClick={() => {
                        void remove(b);
                      }}
                    >
                      {t('bonuses.confirm_delete')}
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('bonuses.delete_label', { amount: formatAgorot(b.amount_agorot) })}
                      onClick={() => {
                        setConfirmDelete(b.id);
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
      {editing.kind === 'none' && active.length > 0 && (
        <button
          type="button"
          className="button button-primary"
          onClick={() => {
            setMessage(null);
            setEditing({ kind: 'add' });
          }}
        >
          {t('bonuses.add')}
        </button>
      )}
      {editing.kind !== 'none' && (
        <BonusForm
          key={editing.kind === 'edit' ? editing.bonus.id : 'add'}
          month={month}
          workplaces={editing.kind === 'edit' ? workplaces.filter((w) => !w.archived || w.id === editing.bonus.workplace_id) : active}
          initial={editing.kind === 'edit' ? editing.bonus : undefined}
          onSaved={changed}
          onCancel={() => {
            setEditing({ kind: 'none' });
          }}
        />
      )}
      <p role="status">{message}</p>
    </section>
  );
}

function BonusForm({
  month,
  workplaces,
  initial,
  onSaved,
  onCancel,
}: {
  readonly month: string;
  readonly workplaces: readonly Workplace[];
  readonly initial: Bonus | undefined;
  readonly onSaved: (message: string) => void;
  readonly onCancel: () => void;
}) {
  const { api } = useServices();
  const uid = useId();
  const [workplaceId, setWorkplaceId] = useState<WorkplaceId | null>(initial?.workplace_id ?? workplaces[0]?.id ?? null);
  const [amount, setAmount] = useState(initial === undefined ? '' : agorotToInput(initial.amount_agorot));
  const [paidOn, setPaidOn] = useState(initial?.paid_on ?? '');
  const [note, setNote] = useState(initial?.note ?? '');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const formRef = useRef<HTMLFormElement>(null);
  useFocusFirstField(formRef);

  const submit = async (event: SyntheticEvent): Promise<void> => {
    event.preventDefault();
    const agorot = parseShekelsToAgorot(amount);
    if (workplaceId === null || agorot === null || agorot === 0) {
      setError(t('bonuses.error_amount'));
      return;
    }
    if (paidOn !== '' && monthOf(paidOn) !== month) {
      setError(t('bonuses.error_paid_on'));
      return;
    }
    const input: BonusInput = {
      workplace_id: workplaceId,
      month,
      amount_agorot: agorot,
      paid_on: paidOn === '' ? null : paidOn,
      note: note.trim() === '' ? null : note.trim(),
    };
    setBusy(true);
    try {
      if (initial === undefined) {
        await api.createBonus(input);
        onSaved(t('bonuses.added'));
      } else {
        await api.updateBonus(initial.id, input);
        onSaved(t('bonuses.saved'));
      }
    } catch (e) {
      setError(errorMessage(e));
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
      <h4 className="card-title">{initial === undefined ? t('bonuses.add') : t('bonuses.edit_title')}</h4>
      <WorkplaceSelect id={`${uid}-workplace`} workplaces={workplaces} value={workplaceId} onChange={setWorkplaceId} />
      <div className="field-row">
        <div className="field">
          <label htmlFor={`${uid}-amount`}>{t('bonuses.amount')}</label>
          <input
            id={`${uid}-amount`}
            className="input input-narrow"
            type="text"
            inputMode="decimal"
            value={amount}
            onChange={(e) => {
              setAmount(e.target.value);
            }}
          />
        </div>
        <div className="field">
          <label htmlFor={`${uid}-paid`}>{t('bonuses.paid_on')}</label>
          <input
            id={`${uid}-paid`}
            className="input"
            type="date"
            min={`${month}-01`}
            max={addDays(`${addMonths(month, 1)}-01`, -1)}
            value={paidOn}
            onChange={(e) => {
              setPaidOn(e.target.value);
            }}
          />
        </div>
      </div>
      <div className="field">
        <label htmlFor={`${uid}-note`}>{t('bonuses.note')}</label>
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
