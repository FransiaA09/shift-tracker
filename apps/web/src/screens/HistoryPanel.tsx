import { useEffect, useId, useRef, useState, type ReactNode, type SyntheticEvent } from 'react';
import type { Workplace } from '../api/types';
import { errorMessage } from '../errors';
import { useAsync } from '../hooks/useAsync';
import { useFocusRescue } from '../hooks/useFocus';
import { t } from '../i18n';
import { agorotToInput, formatAgorot, parseShekelsToAgorot } from '../lib/money';
import { formatShortDate, jerusalemDate } from '../lib/time';
import { useServices } from '../services';

/** One dated amount in a per-workplace history (hourly rate, monthly travel). */
export interface HistoryRow {
  readonly effective_from: string;
  readonly amount_agorot: number;
}

/** Already-translated labels, so the panel stays generic (every t() key is a literal at the call site). */
export interface HistoryLabels {
  readonly title: string;
  readonly amount: string;
  readonly add: string;
  readonly added: string;
  readonly saved: string;
  readonly deleted: string;
  readonly empty: string;
  readonly hint?: string;
}

/**
 * Dated amount history with add, inline edit and delete. Posting an existing date replaces it on the
 * server (idempotent). `allowZero` lets a 0 row through (travel: 0 stops payments from that date).
 */
export function HistoryPanel({
  workplace,
  labels,
  load,
  add,
  update,
  remove,
  allowZero = false,
  onChanged,
  warning,
  onDone,
}: {
  readonly workplace: Workplace;
  readonly labels: HistoryLabels;
  readonly load: () => Promise<readonly HistoryRow[]>;
  readonly add: (effectiveFrom: string, agorot: number) => Promise<unknown>;
  readonly update: (effectiveFrom: string, agorot: number) => Promise<unknown>;
  readonly remove: (effectiveFrom: string) => Promise<unknown>;
  readonly allowZero?: boolean;
  readonly onChanged?: () => Promise<void>;
  readonly warning?: ReactNode;
  readonly onDone: () => void;
}) {
  const { now } = useServices();
  const uid = useId();
  const rows = useAsync(load, String(workplace.id));
  const [from, setFrom] = useState(() => jerusalemDate(new Date(now())));
  const [amount, setAmount] = useState('');
  const [message, setMessage] = useState<string | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const [editAmount, setEditAmount] = useState('');
  const sectionRef = useRef<HTMLElement>(null);
  const titleRef = useRef<HTMLHeadingElement>(null);
  useFocusRescue(sectionRef, () => titleRef.current);
  // The panel replaces the workplace list: start reading at its title.
  useEffect(() => {
    titleRef.current?.focus();
  }, []);

  const parse = (text: string): number | null => {
    const agorot = parseShekelsToAgorot(text);
    return agorot === null || (agorot === 0 && !allowZero) ? null : agorot;
  };

  const run = async (action: () => Promise<unknown>, done: string): Promise<boolean> => {
    try {
      await action();
    } catch (e) {
      setMessage(errorMessage(e));
      return false;
    }
    setMessage(done);
    rows.reload();
    if (onChanged !== undefined) {
      await onChanged();
    }
    return true;
  };

  const saveEdit = async (effectiveFrom: string): Promise<void> => {
    const agorot = parse(editAmount);
    if (agorot === null) {
      setMessage(t('workplaces.error_number'));
      return;
    }
    if (await run(() => update(effectiveFrom, agorot), labels.saved)) {
      setEditing(null);
    }
  };

  const submit = async (event: SyntheticEvent): Promise<void> => {
    event.preventDefault();
    const agorot = parse(amount);
    if (agorot === null || from === '') {
      setMessage(t('workplaces.error_number'));
      return;
    }
    if (await run(() => add(from, agorot), labels.added)) {
      setAmount('');
    }
  };

  const sorted = rows.status === 'ok' ? [...rows.data].sort((a, b) => b.effective_from.localeCompare(a.effective_from)) : [];
  return (
    <section ref={sectionRef} className="card" aria-labelledby={`${uid}-title`}>
      <h2 id={`${uid}-title`} ref={titleRef} className="card-title" tabIndex={-1}>
        <span className="chip-dot" style={{ backgroundColor: workplace.colour }} />
        {labels.title}
      </h2>
      {warning}
      {labels.hint !== undefined && <p className="hint">{labels.hint}</p>}
      {rows.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {rows.status === 'error' && <p role="alert">{errorMessage(rows.error)}</p>}
      {rows.status === 'ok' && sorted.length === 0 && <p>{labels.empty}</p>}
      {sorted.length > 0 && (
        <table className="table">
          <thead>
            <tr>
              <th scope="col">{t('workplaces.effective_from')}</th>
              <th scope="col">{labels.amount}</th>
              <th scope="col">{t('common.edit')}</th>
            </tr>
          </thead>
          <tbody>
            {sorted.map((r) => (
              <tr key={r.effective_from}>
                <td>
                  <bdi>{formatShortDate(r.effective_from)}</bdi>
                </td>
                <td>
                  {editing === r.effective_from ? (
                    <input
                      aria-label={labels.amount}
                      className="input input-narrow"
                      type="text"
                      inputMode="decimal"
                      value={editAmount}
                      onChange={(e) => {
                        setEditAmount(e.target.value);
                      }}
                    />
                  ) : (
                    <bdi>{formatAgorot(r.amount_agorot)}</bdi>
                  )}
                </td>
                <td>
                  <div className="button-row">
                    {editing === r.effective_from ? (
                      <button
                        type="button"
                        className="button button-primary"
                        onClick={() => {
                          void saveEdit(r.effective_from);
                        }}
                      >
                        {t('common.save')}
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="button button-secondary"
                        onClick={() => {
                          setEditing(r.effective_from);
                          setEditAmount(agorotToInput(r.amount_agorot));
                        }}
                      >
                        {t('common.edit')}
                      </button>
                    )}
                    <button
                      type="button"
                      className="button button-secondary"
                      onClick={() => {
                        void run(() => remove(r.effective_from), labels.deleted);
                      }}
                    >
                      {t('common.delete')}
                    </button>
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <form
        className="form"
        noValidate
        onSubmit={(event) => {
          void submit(event);
        }}
      >
        <div className="field-row">
          <div className="field">
            <label htmlFor={`${uid}-from`}>{t('workplaces.effective_from')}</label>
            <input
              id={`${uid}-from`}
              className="input"
              type="date"
              value={from}
              onChange={(e) => {
                setFrom(e.target.value);
              }}
            />
          </div>
          <div className="field">
            <label htmlFor={`${uid}-amount`}>{labels.amount}</label>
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
        </div>
        <div className="button-row">
          <button type="submit" className="button button-primary">
            {labels.add}
          </button>
          <button type="button" className="button button-secondary" onClick={onDone}>
            {t('common.back')}
          </button>
        </div>
        <p role="status">{message}</p>
      </form>
    </section>
  );
}
