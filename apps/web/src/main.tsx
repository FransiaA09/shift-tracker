import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { createApi } from './api/client';
import { Outbox, startAutoSync } from './offline/outbox';
import { memoryStorage, openIdbStorage } from './offline/storage';
import { createInstallPromptStore } from './pwa/installPrompt';
import { registerServiceWorker } from './pwa/registerServiceWorker';
import { newShiftId } from './services';
import './styles/tokens.css';
import './styles/base.css';
import './styles/app.css';

// Created before React renders so an early beforeinstallprompt is not missed.
const installStore = createInstallPromptStore(window);

const rootElement = document.getElementById('root');
if (rootElement === null) {
  throw new Error('Root element #root not found');
}
const root = rootElement;

async function boot(): Promise<void> {
  const api = createApi((input, init) => window.fetch(input, init));
  const storage = await openIdbStorage().catch((error: unknown) => {
    // Without IndexedDB the queue only lasts until the tab closes; the banner still shows it.
    console.error('IndexedDB unavailable, using memory storage', error);
    return memoryStorage();
  });
  const outbox = await Outbox.open(storage, api);
  startAutoSync(outbox, window);

  createRoot(root).render(
    <StrictMode>
      <App installStore={installStore} services={{ api, outbox, now: Date.now, newId: newShiftId }} />
    </StrictMode>,
  );
}

void boot();

window.addEventListener('load', () => {
  registerServiceWorker(navigator, import.meta.env.PROD)?.catch((error: unknown) => {
    console.error('Service worker registration failed', error);
  });
});
