import { useCallback, useId, useState, type SyntheticEvent } from 'react';
import { ApiError } from '../api/client';
import { Screen } from '../components/Screen';
import { errorMessage } from '../errors';
import { useAsync } from '../hooks/useAsync';
import { t } from '../i18n';
import { useServices } from '../services';
import { TaxProfileSection } from './TaxProfileSection';

/** Settings: tax profile (credit points), password change and sign-out (this device or everywhere). */
export function SettingsScreen({ onSignedOut }: { readonly onSignedOut: () => void }) {
  const { api } = useServices();
  const uid = useId();
  const loader = useCallback(() => api.me(), [api]);
  const me = useAsync(loader, 'me');
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [confirm, setConfirm] = useState('');
  const [message, setMessage] = useState<string | null>(null);

  const changePassword = async (event: SyntheticEvent): Promise<void> => {
    event.preventDefault();
    if (current === '' || next === '') {
      setMessage(t('auth.error_required'));
      return;
    }
    if (next !== confirm) {
      setMessage(t('auth.error_mismatch'));
      return;
    }
    try {
      await api.changePassword(current, next);
      setCurrent('');
      setNext('');
      setConfirm('');
      setMessage(t('settings.password_changed'));
    } catch (e) {
      setMessage(e instanceof ApiError && e.status === 401 ? t('auth.error_invalid') : errorMessage(e));
    }
  };

  const signOut = (all: boolean): void => {
    (all ? api.logoutAll() : api.logout()).then(onSignedOut, (e: unknown) => {
      setMessage(errorMessage(e));
    });
  };

  return (
    <Screen id="settings" title={t('screens.settings.title')}>
      {me.status === 'ok' && <p>{t('settings.signed_in_as', { username: me.data.username })}</p>}
      <TaxProfileSection />
      <form
        className="form card"
        noValidate
        onSubmit={(event) => {
          void changePassword(event);
        }}
      >
        <h2 className="card-title">{t('settings.change_password')}</h2>
        <div className="field">
          <label htmlFor={`${uid}-current`}>{t('settings.current_password')}</label>
          <input
            id={`${uid}-current`}
            className="input"
            type="password"
            autoComplete="current-password"
            value={current}
            onChange={(e) => {
              setCurrent(e.target.value);
            }}
          />
        </div>
        <div className="field">
          <label htmlFor={`${uid}-new`}>{t('auth.new_password')}</label>
          <input
            id={`${uid}-new`}
            className="input"
            type="password"
            autoComplete="new-password"
            value={next}
            onChange={(e) => {
              setNext(e.target.value);
            }}
          />
        </div>
        <div className="field">
          <label htmlFor={`${uid}-confirm`}>{t('auth.confirm_password')}</label>
          <input
            id={`${uid}-confirm`}
            className="input"
            type="password"
            autoComplete="new-password"
            value={confirm}
            onChange={(e) => {
              setConfirm(e.target.value);
            }}
          />
        </div>
        <button type="submit" className="button button-primary">
          {t('common.save')}
        </button>
      </form>
      <p role="status">{message}</p>
      <div className="button-row">
        <button
          type="button"
          className="button button-secondary"
          onClick={() => {
            signOut(false);
          }}
        >
          {t('settings.logout')}
        </button>
        <button
          type="button"
          className="button button-secondary"
          onClick={() => {
            signOut(true);
          }}
        >
          {t('settings.logout_all')}
        </button>
      </div>
    </Screen>
  );
}
