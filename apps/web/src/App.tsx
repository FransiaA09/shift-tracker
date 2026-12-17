import { useEffect, useRef, useState } from 'react';
import { ApiError } from './api/client';
import { t } from './i18n';
import { useHashRoute } from './useHashRoute';
import { NavBar } from './components/NavBar';
import { InstallBanner } from './components/InstallBanner';
import { screenTitleId } from './components/Screen';
import { SyncBanner } from './components/SyncBanner';
import { LoginScreen } from './auth/LoginScreen';
import { prefs } from './lib/prefs';
import { navRouteId, type RouteId } from './routes';
import { CalendarScreen } from './screens/CalendarScreen';
import { ClockScreen } from './screens/ClockScreen';
import { DashboardScreen } from './screens/DashboardScreen';
import { EntryScreen } from './screens/EntryScreen';
import { SettingsScreen } from './screens/SettingsScreen';
import { TotalsScreen } from './screens/TotalsScreen';
import { WeekScreen } from './screens/WeekScreen';
import { WorkplacesScreen } from './screens/WorkplacesScreen';
import { ServicesProvider, useOutbox, useServices, type Services } from './services';
import type { InstallPromptStore } from './pwa/installPrompt';

type AuthState = 'checking' | 'signed_in' | 'signed_out';

export function App({ installStore, services }: { readonly installStore: InstallPromptStore; readonly services: Services }) {
  return (
    <ServicesProvider services={services}>
      <Shell installStore={installStore} />
    </ServicesProvider>
  );
}

/**
 * Session check: /api/auth/me decides. Offline, a device that was signed in before keeps working
 * (the clock queues taps); a 401 from the server or from the sync queue shows the sign-in screen.
 */
function useAuth(): { state: AuthState; signedIn: () => void; signedOut: () => void } {
  const { api, outbox } = useServices();
  const { signedOut: queueSignedOut } = useOutbox();
  const [state, setState] = useState<AuthState>('checking');

  useEffect(() => {
    let live = true;
    api.me().then(
      () => {
        if (live) {
          prefs.setSignedIn(true);
          setState('signed_in');
        }
      },
      (error: unknown) => {
        if (!live) {
          return;
        }
        const unauthorised = error instanceof ApiError && error.status === 401;
        if (unauthorised) {
          prefs.setSignedIn(false);
        }
        setState(!unauthorised && prefs.wasSignedIn() ? 'signed_in' : 'signed_out');
      },
    );
    return () => {
      live = false;
    };
  }, [api]);

  return {
    state: queueSignedOut ? 'signed_out' : state,
    signedIn: () => {
      prefs.setSignedIn(true);
      outbox.markSignedIn();
      setState('signed_in');
      void outbox.sync();
    },
    signedOut: () => {
      prefs.setSignedIn(false);
      setState('signed_out');
    },
  };
}

function Shell({ installStore }: { readonly installStore: InstallPromptStore }) {
  const route = useHashRoute();
  const auth = useAuth();
  const isFirstRender = useRef(true);

  // After navigation (not on first load) move focus to the new screen's heading,
  // so screen-reader users hear which screen opened.
  useEffect(() => {
    if (isFirstRender.current) {
      isFirstRender.current = false;
      return;
    }
    document.getElementById(screenTitleId(route.id))?.focus();
  }, [route.id]);

  return (
    <div className="app">
      <a className="skip-link" href="#main">
        {t('app.skip_to_content')}
      </a>
      <header className="app-header">
        <p className="app-name">{t('app.name')}</p>
      </header>
      {auth.state === 'signed_in' && <NavBar current={navRouteId(route.id)} />}
      <main id="main" className="app-main" tabIndex={-1}>
        <InstallBanner store={installStore} />
        <SyncBanner />
        {auth.state === 'checking' && <p role="status">{t('common.loading')}</p>}
        {auth.state === 'signed_out' && <LoginScreen onSignedIn={auth.signedIn} />}
        {auth.state === 'signed_in' && <ScreenFor id={route.id} onSignedOut={auth.signedOut} />}
        <p className="estimate-notice">{t('app.estimate_notice')}</p>
      </main>
    </div>
  );
}

function ScreenFor({ id, onSignedOut }: { readonly id: RouteId; readonly onSignedOut: () => void }) {
  switch (id) {
    case 'clock':
      return <ClockScreen />;
    case 'home':
      return <DashboardScreen />;
    case 'entry':
      return <EntryScreen />;
    case 'calendar':
      return <CalendarScreen />;
    case 'week':
      return <WeekScreen />;
    case 'workplaces':
      return <WorkplacesScreen />;
    case 'reports':
      return <TotalsScreen />;
    case 'settings':
      return <SettingsScreen onSignedOut={onSignedOut} />;
  }
}
