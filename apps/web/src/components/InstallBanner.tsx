import { t } from '../i18n';
import { useInstallPrompt, type InstallPromptStore } from '../pwa/installPrompt';

/** Shown only when Chrome has offered installation (beforeinstallprompt, D8). */
export function InstallBanner({ store }: { readonly store: InstallPromptStore }) {
  const { canInstall } = useInstallPrompt(store);
  if (!canInstall) {
    return null;
  }
  return (
    <section className="install-banner" aria-label={t('install.region_label')}>
      <div className="install-text">
        <h2 className="install-title">{t('install.title')}</h2>
        <p className="install-body">{t('install.body')}</p>
      </div>
      <div className="install-actions">
        <button
          type="button"
          className="button button-primary"
          onClick={() => {
            void store.promptInstall();
          }}
        >
          {t('install.accept')}
        </button>
        <button
          type="button"
          className="button button-secondary"
          onClick={() => {
            store.dismiss();
          }}
        >
          {t('install.dismiss')}
        </button>
      </div>
    </section>
  );
}
