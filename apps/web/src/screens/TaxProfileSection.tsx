import { useCallback, useId, useState, type SyntheticEvent } from 'react';
import type { TaxProfile } from '../api/types';
import { errorMessage } from '../errors';
import { useAsync } from '../hooks/useAsync';
import { t } from '../i18n';
import { formatCreditPoints, parseCreditPoints } from '../lib/creditPoints';
import { jerusalemDate } from '../lib/time';
import { useServices } from '../services';

/** Tax profile (T3.3): credit points per tax year, stored as hundredths. Input to the net estimate only. */
export function TaxProfileSection() {
  const { api, now } = useServices();
  const currentYear = Number(jerusalemDate(new Date(now())).slice(0, 4));
  const [year, setYear] = useState(currentYear);
  const loader = useCallback(() => api.taxProfile(year), [api, year]);
  const profile = useAsync(loader, String(year));
  const uid = useId();

  return (
    <section className="card" aria-labelledby={`${uid}-title`}>
      <h2 id={`${uid}-title`} className="card-title">
        {t('tax_profile.title')}
      </h2>
      <p className="hint">{t('tax_profile.intro')}</p>
      <div className="month-nav">
        <button
          type="button"
          className="button button-secondary"
          onClick={() => {
            setYear((y) => y - 1);
          }}
        >
          {t('tax_profile.previous_year')}
        </button>
        <h3 className="month-title" aria-live="polite">
          {t('tax_profile.year', { year })}
        </h3>
        <button
          type="button"
          className="button button-secondary"
          disabled={year >= currentYear + 1}
          onClick={() => {
            setYear((y) => y + 1);
          }}
        >
          {t('tax_profile.next_year')}
        </button>
      </div>
      {profile.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {profile.status === 'error' && <p role="alert">{errorMessage(profile.error)}</p>}
      {profile.status === 'ok' && <CreditPointsForm key={year} profile={profile.data} onSaved={profile.reload} />}
    </section>
  );
}

function CreditPointsForm({ profile, onSaved }: { readonly profile: TaxProfile; readonly onSaved: () => void }) {
  const { api } = useServices();
  const uid = useId();
  const stored = profile.credit_points_hundredths;
  const [text, setText] = useState(stored === null ? '' : formatCreditPoints(stored));
  const [message, setMessage] = useState<string | null>(null);

  const submit = async (event: SyntheticEvent): Promise<void> => {
    event.preventDefault();
    // Empty = not entered (null); the server then has no credit points for that year.
    const hundredths = text.trim() === '' ? null : parseCreditPoints(text);
    if (text.trim() !== '' && hundredths === null) {
      setMessage(t('tax_profile.error_invalid'));
      return;
    }
    try {
      const saved = await api.putTaxProfile(profile.tax_year, hundredths);
      setMessage(t('tax_profile.saved'));
      setText(saved.credit_points_hundredths === null ? '' : formatCreditPoints(saved.credit_points_hundredths));
      onSaved();
    } catch (e) {
      setMessage(errorMessage(e));
    }
  };

  return (
    <form
      className="form"
      noValidate
      onSubmit={(event) => {
        void submit(event);
      }}
    >
      <p>
        {stored === null ? (
          t('tax_profile.not_entered')
        ) : (
          <>
            {t('tax_profile.stored')} <bdi>{formatCreditPoints(stored)}</bdi>
          </>
        )}
      </p>
      <div className="field">
        <label htmlFor={`${uid}-points`}>{t('tax_profile.credit_points')}</label>
        <input
          id={`${uid}-points`}
          className="input input-narrow"
          type="text"
          inputMode="decimal"
          value={text}
          aria-describedby={`${uid}-hint`}
          onChange={(e) => {
            setText(e.target.value);
          }}
        />
        <p id={`${uid}-hint`} className="hint">
          {t('tax_profile.credit_points_hint')}
        </p>
      </div>
      <button type="submit" className="button button-primary">
        {t('tax_profile.save')}
      </button>
      <p role="status">{message}</p>
    </form>
  );
}
