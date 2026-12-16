import { useCallback, useId, useState, type SyntheticEvent } from 'react';
import type { ScheduleType, Workplace, WorkplaceInput } from '../api/types';
import { Screen } from '../components/Screen';
import { errorMessage } from '../errors';
import { useAsync } from '../hooks/useAsync';
import { t } from '../i18n';
import { agorotToInput, formatAgorot, parseShekelsToAgorot } from '../lib/money';
import { formatShortDate, jerusalemDate } from '../lib/time';
import { useServices } from '../services';
import { contractFieldsFrom, contractInput, ContractTermsSection, type ContractFields } from './ContractTerms';
import { useWorkplaces } from './ClockScreen';

const DEFAULT_COLOUR = '#1f6fb2';

type Mode = { readonly kind: 'list' } | { readonly kind: 'add' } | { readonly kind: 'edit'; readonly workplace: Workplace } | { readonly kind: 'rates'; readonly workplace: Workplace };

/** Workplace manager (T2.1): add, edit, archive, rate history, schedule type (D7). */
export function WorkplacesScreen() {
  const workplaces = useWorkplaces();
  const [mode, setMode] = useState<Mode>({ kind: 'list' });
  const back = (): void => {
    setMode({ kind: 'list' });
    workplaces.reload();
  };

  return (
    <Screen id="workplaces" title={t('screens.workplaces.title')}>
      {workplaces.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {workplaces.status === 'error' && <p role="alert">{errorMessage(workplaces.error)}</p>}
      {workplaces.status === 'ok' && workplaces.data.stale && <p className="hint">{t('workplaces.offline_copy')}</p>}
      {workplaces.status === 'ok' && mode.kind === 'list' && (
        <WorkplaceList
          workplaces={workplaces.data.list}
          onAdd={() => {
            setMode({ kind: 'add' });
          }}
          onEdit={(w) => {
            setMode({ kind: 'edit', workplace: w });
          }}
          onRates={(w) => {
            setMode({ kind: 'rates', workplace: w });
          }}
          onArchived={workplaces.reload}
        />
      )}
      {mode.kind === 'add' && <WorkplaceForm onDone={back} />}
      {mode.kind === 'edit' && <WorkplaceForm initial={mode.workplace} onDone={back} />}
      {mode.kind === 'rates' && <RatesPanel workplace={mode.workplace} onDone={back} />}
    </Screen>
  );
}

function scheduleLabel(type: ScheduleType): string {
  return type === 'shift_based' ? t('workplaces.schedule_shift_based') : t('workplaces.schedule_day_five_day');
}

function WorkplaceList({
  workplaces,
  onAdd,
  onEdit,
  onRates,
  onArchived,
}: {
  readonly workplaces: readonly Workplace[];
  readonly onAdd: () => void;
  readonly onEdit: (w: Workplace) => void;
  readonly onRates: (w: Workplace) => void;
  readonly onArchived: () => void;
}) {
  const active = workplaces.filter((w) => !w.archived);
  const archived = workplaces.filter((w) => w.archived);
  return (
    <>
      <button type="button" className="button button-primary" onClick={onAdd}>
        {t('workplaces.add')}
      </button>
      {active.length === 0 && <p>{t('workplaces.empty')}</p>}
      <ul className="plain-list card-list">
        {active.map((w) => (
          <li key={w.id}>
            <WorkplaceCard workplace={w} onEdit={onEdit} onRates={onRates} onArchived={onArchived} />
          </li>
        ))}
      </ul>
      {archived.length > 0 && (
        <details className="archived">
          <summary>{t('workplaces.archived_title', { count: archived.length })}</summary>
          <ul className="plain-list">
            {archived.map((w) => (
              <li key={w.id} className="totals-line">
                <span className="chip-dot" style={{ backgroundColor: w.colour }} />
                {w.name}
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}

function WorkplaceCard({
  workplace: w,
  onEdit,
  onRates,
  onArchived,
}: {
  readonly workplace: Workplace;
  readonly onEdit: (w: Workplace) => void;
  readonly onRates: (w: Workplace) => void;
  readonly onArchived: () => void;
}) {
  const { api } = useServices();
  const [confirmArchive, setConfirmArchive] = useState(false);
  const [error, setError] = useState<string | null>(null);
  return (
    <article className="card workplace-card">
      <h2 className="card-title">
        <span className="chip-dot" style={{ backgroundColor: w.colour }} />
        {w.name}
      </h2>
      <p className="hint">
        {scheduleLabel(w.schedule_type)} · {t('workplaces.week_days_value', { days: w.week_days })}
      </p>
      <p>
        {w.current_rate_agorot === null ? (
          t('workplaces.no_rate')
        ) : (
          <>
            {t('workplaces.current_rate')} <bdi>{formatAgorot(w.current_rate_agorot)}</bdi>
          </>
        )}
      </p>
      {w.below_minimum_wage === true && (
        <p className="warning" role="note">
          {t('workplaces.below_minimum_wage')}
        </p>
      )}
      <div className="button-row">
        <button
          type="button"
          className="button button-secondary"
          onClick={() => {
            onEdit(w);
          }}
        >
          {t('common.edit')}
        </button>
        <button
          type="button"
          className="button button-secondary"
          onClick={() => {
            onRates(w);
          }}
        >
          {t('workplaces.rates')}
        </button>
        {confirmArchive ? (
          <button
            type="button"
            className="button button-danger"
            onClick={() => {
              api.archiveWorkplace(w.id).then(onArchived, (e: unknown) => {
                setError(errorMessage(e));
              });
            }}
          >
            {t('workplaces.confirm_archive')}
          </button>
        ) : (
          <button
            type="button"
            className="button button-secondary"
            onClick={() => {
              setConfirmArchive(true);
            }}
          >
            {t('workplaces.archive')}
          </button>
        )}
      </div>
      {error !== null && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </article>
  );
}

interface FormFields {
  name: string;
  colour: string;
  scheduleType: ScheduleType;
  weekDays: 5 | 6;
  startDate: string;
  dailyHours: string;
  travelEnabled: boolean;
  travelMonthly: string;
  niEnabled: boolean;
  healthEnabled: boolean;
  rate: string;
  /** Edit mode: from which date a changed hourly rate applies. */
  rateFrom: string;
}

function rateChanged(text: string, current: number | null): boolean {
  const parsed = text.trim() === '' ? null : parseShekelsToAgorot(text);
  return parsed !== null && parsed !== current;
}

function WorkplaceForm({ initial, onDone }: { readonly initial?: Workplace; readonly onDone: () => void }) {
  const { api, now } = useServices();
  const uid = useId();
  const [f, setF] = useState<FormFields>(() => ({
    name: initial?.name ?? '',
    colour: initial?.colour ?? DEFAULT_COLOUR,
    scheduleType: initial?.schedule_type ?? 'shift_based',
    weekDays: initial?.week_days ?? 5,
    startDate: initial?.start_date ?? jerusalemDate(new Date(now())),
    dailyHours: initial?.daily_standard_minutes == null ? '' : String(initial.daily_standard_minutes / 60),
    travelEnabled: initial?.travel_enabled ?? false,
    travelMonthly: initial === undefined ? '' : agorotToInput(initial.travel_monthly_agorot),
    niEnabled: initial?.ni_enabled ?? true,
    healthEnabled: initial?.health_enabled ?? true,
    rate: initial?.current_rate_agorot == null ? '' : agorotToInput(initial.current_rate_agorot),
    rateFrom: jerusalemDate(new Date(now())),
  }));
  const [contract, setContract] = useState<ContractFields>(() => contractFieldsFrom(initial));
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const patch = (p: Partial<FormFields>): void => {
    setF((prev) => ({ ...prev, ...p }));
  };
  const weekDays = f.scheduleType === 'day_five_day' ? 5 : f.weekDays;

  const submit = async (event: SyntheticEvent): Promise<void> => {
    event.preventDefault();
    const travel = f.travelMonthly.trim() === '' ? 0 : parseShekelsToAgorot(f.travelMonthly);
    const rate = f.rate.trim() === '' ? null : parseShekelsToAgorot(f.rate);
    const hours = f.dailyHours.trim() === '' ? null : Number(f.dailyHours);
    if (f.name.trim() === '' || f.startDate === '') {
      setError(t('workplaces.error_required'));
      return;
    }
    if (travel === null || (f.rate.trim() !== '' && rate === null) || (hours !== null && !(hours > 0 && hours <= 24))) {
      setError(t('workplaces.error_number'));
      return;
    }
    const terms = contractInput(contract, initial?.pay_rules ?? [], weekDays === 6);
    if (!terms.ok) {
      setError(terms.error === 'number' ? t('workplaces.error_number') : t('workplaces.contract.error_incomplete'));
      return;
    }
    const input: WorkplaceInput = {
      name: f.name.trim(),
      colour: f.colour,
      schedule_type: f.scheduleType,
      week_days: weekDays,
      start_date: f.startDate,
      daily_standard_minutes: hours === null ? null : Math.round(hours * 60),
      travel_enabled: f.travelEnabled,
      travel_monthly_agorot: f.travelEnabled ? travel : 0,
      ni_enabled: f.niEnabled,
      health_enabled: f.healthEnabled,
      ...terms.value,
    };
    setBusy(true);
    try {
      if (initial === undefined) {
        const created = await api.createWorkplace(input);
        if (rate !== null) {
          await api.addRate(created.id, { effective_from: f.startDate, hourly_rate_agorot: rate });
        }
      } else {
        await api.updateWorkplace(initial.id, input);
        if (rate !== null && rate !== initial.current_rate_agorot) {
          // A rate change is a new row in the history, from the chosen date (same date = replace).
          await api.addRate(initial.id, { effective_from: f.rateFrom, hourly_rate_agorot: rate });
        }
      }
      onDone();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };

  const id = (name: string): string => `${uid}-${name}`;
  return (
    <form
      className="form"
      noValidate
      onSubmit={(event) => {
        void submit(event);
      }}
    >
      <h2 className="card-title">{initial === undefined ? t('workplaces.add') : t('workplaces.edit_title', { name: initial.name })}</h2>
      <div className="field">
        <label htmlFor={id('name')}>{t('workplaces.name')}</label>
        <input
          id={id('name')}
          className="input"
          type="text"
          required
          value={f.name}
          onChange={(e) => {
            patch({ name: e.target.value });
          }}
        />
      </div>
      <div className="field">
        <label htmlFor={id('colour')}>{t('workplaces.colour')}</label>
        <input
          id={id('colour')}
          className="input input-colour"
          type="color"
          value={f.colour}
          onChange={(e) => {
            patch({ colour: e.target.value });
          }}
        />
      </div>
      <fieldset className="fieldset">
        <legend>{t('workplaces.schedule_type')}</legend>
        {(['shift_based', 'day_five_day'] as const).map((type) => (
          <label key={type} className="choice">
            <input
              type="radio"
              name={id('schedule')}
              checked={f.scheduleType === type}
              onChange={() => {
                patch({ scheduleType: type, ...(type === 'day_five_day' ? { weekDays: 5 } : {}) });
              }}
            />
            {scheduleLabel(type)}
          </label>
        ))}
      </fieldset>
      <fieldset className="fieldset">
        <legend>{t('workplaces.week_days')}</legend>
        {([5, 6] as const).map((days) => (
          <label key={days} className="choice">
            <input
              type="radio"
              name={id('days')}
              checked={f.weekDays === days}
              disabled={days === 6 && f.scheduleType === 'day_five_day'}
              onChange={() => {
                patch({ weekDays: days });
              }}
            />
            {t('workplaces.week_days_value', { days })}
          </label>
        ))}
      </fieldset>
      <div className="field">
        <label htmlFor={id('start')}>{t('workplaces.start_date')}</label>
        <input
          id={id('start')}
          className="input"
          type="date"
          required
          value={f.startDate}
          onChange={(e) => {
            patch({ startDate: e.target.value });
          }}
        />
      </div>
      <div className="field">
        <label htmlFor={id('daily')}>{t('workplaces.daily_standard')}</label>
        <input
          id={id('daily')}
          className="input input-narrow"
          type="number"
          inputMode="decimal"
          min="0"
          step="0.25"
          value={f.dailyHours}
          aria-describedby={id('daily-hint')}
          onChange={(e) => {
            patch({ dailyHours: e.target.value });
          }}
        />
        <p id={id('daily-hint')} className="hint">
          {t('workplaces.daily_standard_hint')}
        </p>
      </div>
      <ContractTermsSection
        idPrefix={uid}
        fields={contract}
        sixDayWeek={weekDays === 6}
        onChange={(p) => {
          setContract((prev) => ({ ...prev, ...p }));
        }}
      />
      <div className="field-row">
        <div className="field">
          <label htmlFor={id('rate')}>{initial === undefined ? t('workplaces.initial_rate') : t('workplaces.hourly_rate')}</label>
          <input
            id={id('rate')}
            className="input input-narrow"
            type="text"
            inputMode="decimal"
            value={f.rate}
            onChange={(e) => {
              patch({ rate: e.target.value });
            }}
          />
        </div>
        {initial !== undefined && rateChanged(f.rate, initial.current_rate_agorot) && (
          <div className="field">
            <label htmlFor={id('rate-from')}>{t('workplaces.rate_from')}</label>
            <input
              id={id('rate-from')}
              className="input"
              type="date"
              value={f.rateFrom}
              onChange={(e) => {
                patch({ rateFrom: e.target.value });
              }}
            />
          </div>
        )}
      </div>
      <label className="choice">
        <input
          type="checkbox"
          checked={f.travelEnabled}
          onChange={(e) => {
            patch({ travelEnabled: e.target.checked });
          }}
        />
        {t('workplaces.travel_enabled')}
      </label>
      {f.travelEnabled && (
        <div className="field">
          <label htmlFor={id('travel')}>{t('workplaces.travel_monthly')}</label>
          <input
            id={id('travel')}
            className="input input-narrow"
            type="text"
            inputMode="decimal"
            value={f.travelMonthly}
            onChange={(e) => {
              patch({ travelMonthly: e.target.value });
            }}
          />
        </div>
      )}
      <label className="choice">
        <input
          type="checkbox"
          checked={f.niEnabled}
          onChange={(e) => {
            patch({ niEnabled: e.target.checked });
          }}
        />
        {t('workplaces.ni_enabled')}
      </label>
      <label className="choice">
        <input
          type="checkbox"
          checked={f.healthEnabled}
          onChange={(e) => {
            patch({ healthEnabled: e.target.checked });
          }}
        />
        {t('workplaces.health_enabled')}
      </label>
      {error !== null && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="button-row">
        <button type="submit" className="button button-primary" disabled={busy}>
          {t('common.save')}
        </button>
        <button type="button" className="button button-secondary" onClick={onDone}>
          {t('common.cancel')}
        </button>
      </div>
    </form>
  );
}

function RatesPanel({ workplace, onDone }: { readonly workplace: Workplace; readonly onDone: () => void }) {
  const { api, now } = useServices();
  const uid = useId();
  const loader = useCallback(() => api.listRates(workplace.id), [api, workplace.id]);
  const rates = useAsync(loader, String(workplace.id));
  const [from, setFrom] = useState(() => jerusalemDate(new Date(now())));
  const [amount, setAmount] = useState('');
  const [message, setMessage] = useState<string | null>(null);
  const [belowMinimum, setBelowMinimum] = useState(workplace.below_minimum_wage === true);
  const [editing, setEditing] = useState<string | null>(null);
  const [editAmount, setEditAmount] = useState('');

  const refresh = async (text: string): Promise<void> => {
    setMessage(text);
    rates.reload();
    // The minimum-wage flag is computed by the server; refresh it.
    const fresh = (await api.listWorkplaces()).find((w) => w.id === workplace.id);
    setBelowMinimum(fresh?.below_minimum_wage === true);
  };

  const saveEdit = async (effectiveFrom: string): Promise<void> => {
    const agorot = parseShekelsToAgorot(editAmount);
    if (agorot === null || agorot === 0) {
      setMessage(t('workplaces.error_number'));
      return;
    }
    try {
      await api.updateRate(workplace.id, effectiveFrom, agorot);
      setEditing(null);
      await refresh(t('workplaces.rate_saved'));
    } catch (e) {
      setMessage(errorMessage(e));
    }
  };

  const remove = async (effectiveFrom: string): Promise<void> => {
    try {
      await api.deleteRate(workplace.id, effectiveFrom);
      await refresh(t('workplaces.rate_deleted'));
    } catch (e) {
      setMessage(errorMessage(e));
    }
  };

  const submit = async (event: SyntheticEvent): Promise<void> => {
    event.preventDefault();
    const agorot = parseShekelsToAgorot(amount);
    if (agorot === null || agorot === 0 || from === '') {
      setMessage(t('workplaces.error_number'));
      return;
    }
    try {
      await api.addRate(workplace.id, { effective_from: from, hourly_rate_agorot: agorot });
      setAmount('');
      await refresh(t('workplaces.rate_added'));
    } catch (e) {
      setMessage(errorMessage(e));
    }
  };

  const sorted = rates.status === 'ok' ? [...rates.data].sort((a, b) => b.effective_from.localeCompare(a.effective_from)) : [];
  return (
    <section className="card" aria-labelledby={`${uid}-title`}>
      <h2 id={`${uid}-title`} className="card-title">
        <span className="chip-dot" style={{ backgroundColor: workplace.colour }} />
        {t('workplaces.rates_title', { name: workplace.name })}
      </h2>
      {belowMinimum && (
        <p className="warning" role="note">
          {t('workplaces.below_minimum_wage')}
        </p>
      )}
      {rates.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {rates.status === 'error' && <p role="alert">{errorMessage(rates.error)}</p>}
      {rates.status === 'ok' && sorted.length === 0 && <p>{t('workplaces.no_rate')}</p>}
      {sorted.length > 0 && (
        <table className="table">
          <thead>
            <tr>
              <th scope="col">{t('workplaces.effective_from')}</th>
              <th scope="col">{t('workplaces.hourly_rate')}</th>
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
                      aria-label={t('workplaces.hourly_rate')}
                      className="input input-narrow"
                      type="text"
                      inputMode="decimal"
                      value={editAmount}
                      onChange={(e) => {
                        setEditAmount(e.target.value);
                      }}
                    />
                  ) : (
                    <bdi>{formatAgorot(r.hourly_rate_agorot)}</bdi>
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
                          setEditAmount(agorotToInput(r.hourly_rate_agorot));
                        }}
                      >
                        {t('common.edit')}
                      </button>
                    )}
                    <button
                      type="button"
                      className="button button-secondary"
                      onClick={() => {
                        void remove(r.effective_from);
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
            <label htmlFor={`${uid}-amount`}>{t('workplaces.hourly_rate')}</label>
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
            {t('workplaces.add_rate')}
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
