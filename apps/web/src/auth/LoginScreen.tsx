import { useEffect, useId, useRef, useState, type SyntheticEvent } from 'react';
import { ApiError } from '../api/client';
import { Screen, screenTitleId } from '../components/Screen';
import { errorMessage } from '../errors';
import { t } from '../i18n';
import { useServices } from '../services';

function loginError(error: unknown): string {
  if (error instanceof ApiError && (error.status === 401 || error.status === 400)) {
    return t('auth.error_invalid');
  }
  return errorMessage(error);
}

/** Username and password sign-in (D6), with the recovery-phrase path. */
export function LoginScreen({ onSignedIn }: { readonly onSignedIn: () => void }) {
  const [mode, setMode] = useState<'login' | 'recover'>('login');
  const firstRender = useRef(true);
  // Switching between sign-in and recovery replaces the whole screen: announce the new title.
  useEffect(() => {
    if (firstRender.current) {
      firstRender.current = false;
      return;
    }
    document.getElementById(screenTitleId('login'))?.focus();
  }, [mode]);
  return mode === 'login' ? (
    <LoginForm
      onSignedIn={onSignedIn}
      onRecover={() => {
        setMode('recover');
      }}
    />
  ) : (
    <RecoverForm
      onSignedIn={onSignedIn}
      onBack={() => {
        setMode('login');
      }}
    />
  );
}

function LoginForm({ onSignedIn, onRecover }: { readonly onSignedIn: () => void; readonly onRecover: () => void }) {
  const { api } = useServices();
  const uid = useId();
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async (event: SyntheticEvent): Promise<void> => {
    event.preventDefault();
    if (username.trim() === '' || password === '') {
      setError(t('auth.error_required'));
      return;
    }
    setBusy(true);
    try {
      await api.login(username.trim(), password);
      setPassword('');
      onSignedIn();
    } catch (e) {
      setError(loginError(e));
      setBusy(false);
    }
  };

  return (
    <Screen id="login" title={t('auth.login_title')}>
      <form
        className="form"
        noValidate
        onSubmit={(event) => {
          void submit(event);
        }}
      >
        <div className="field">
          <label htmlFor={`${uid}-user`}>{t('auth.username')}</label>
          <input
            id={`${uid}-user`}
            className="input"
            type="text"
            autoComplete="username"
            autoCapitalize="none"
            spellCheck={false}
            value={username}
            onChange={(e) => {
              setUsername(e.target.value);
            }}
          />
        </div>
        <div className="field">
          <label htmlFor={`${uid}-pass`}>{t('auth.password')}</label>
          <input
            id={`${uid}-pass`}
            className="input"
            type="password"
            autoComplete="current-password"
            value={password}
            onChange={(e) => {
              setPassword(e.target.value);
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
            {t('auth.login')}
          </button>
          <button type="button" className="button button-secondary" onClick={onRecover}>
            {t('auth.forgot')}
          </button>
        </div>
      </form>
    </Screen>
  );
}

/** The server signs the caller in after a successful recovery (T1.3), so "saved" continues into the app. */
function RecoverForm({ onBack, onSignedIn }: { readonly onBack: () => void; readonly onSignedIn: () => void }) {
  const { api } = useServices();
  const uid = useId();
  const [username, setUsername] = useState('');
  const [phrase, setPhrase] = useState('');
  const [password, setPassword] = useState('');
  const [confirm, setConfirm] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [newPhrase, setNewPhrase] = useState<string | null>(null);
  useEffect(() => {
    if (newPhrase !== null) {
      document.getElementById(screenTitleId('login'))?.focus();
    }
  }, [newPhrase]);
  const [busy, setBusy] = useState(false);

  const submit = async (event: SyntheticEvent): Promise<void> => {
    event.preventDefault();
    if (username.trim() === '' || phrase.trim() === '' || password === '') {
      setError(t('auth.error_required'));
      return;
    }
    if (password !== confirm) {
      setError(t('auth.error_mismatch'));
      return;
    }
    setBusy(true);
    try {
      const result = await api.recover(username.trim(), phrase.trim(), password);
      setPhrase('');
      setPassword('');
      setConfirm('');
      setNewPhrase(result.new_recovery_phrase);
    } catch (e) {
      setError(e instanceof ApiError && (e.status === 401 || e.status === 400) ? t('auth.error_phrase') : errorMessage(e));
      setBusy(false);
    }
  };

  if (newPhrase !== null) {
    return (
      <Screen id="login" title={t('auth.recover_done_title')}>
        <p>{t('auth.new_phrase_intro')}</p>
        <p className="phrase">
          <bdi>{newPhrase}</bdi>
        </p>
        <p className="warning">{t('auth.new_phrase_warning')}</p>
        <button
          type="button"
          className="button button-primary"
          onClick={() => {
            setNewPhrase(null);
            onSignedIn();
          }}
        >
          {t('auth.phrase_saved')}
        </button>
      </Screen>
    );
  }

  return (
    <Screen id="login" title={t('auth.recover_title')}>
      <p className="hint">{t('auth.recover_intro')}</p>
      <form
        className="form"
        noValidate
        onSubmit={(event) => {
          void submit(event);
        }}
      >
        <div className="field">
          <label htmlFor={`${uid}-user`}>{t('auth.username')}</label>
          <input
            id={`${uid}-user`}
            className="input"
            type="text"
            autoComplete="username"
            autoCapitalize="none"
            spellCheck={false}
            value={username}
            onChange={(e) => {
              setUsername(e.target.value);
            }}
          />
        </div>
        <div className="field">
          <label htmlFor={`${uid}-phrase`}>{t('auth.recovery_phrase')}</label>
          <textarea
            id={`${uid}-phrase`}
            className="input"
            rows={3}
            autoComplete="off"
            autoCapitalize="none"
            spellCheck={false}
            value={phrase}
            onChange={(e) => {
              setPhrase(e.target.value);
            }}
          />
        </div>
        <div className="field">
          <label htmlFor={`${uid}-pass`}>{t('auth.new_password')}</label>
          <input
            id={`${uid}-pass`}
            className="input"
            type="password"
            autoComplete="new-password"
            value={password}
            onChange={(e) => {
              setPassword(e.target.value);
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
        {error !== null && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <div className="button-row">
          <button type="submit" className="button button-primary" disabled={busy}>
            {t('auth.recover')}
          </button>
          <button type="button" className="button button-secondary" onClick={onBack}>
            {t('common.back')}
          </button>
        </div>
      </form>
    </Screen>
  );
}
