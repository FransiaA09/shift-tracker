import { render } from '@testing-library/react';
import { App } from '../App';
import { memoryStorage, type OutboxStorage } from '../offline/storage';
import { createInstallPromptStore, type InstallPromptStore } from '../pwa/installPrompt';
import { createTestServices, type FakeServer } from './fakeServer';

export async function renderApp(
  server: FakeServer,
  options: { storage?: OutboxStorage; now?: () => number; installStore?: InstallPromptStore } = {},
) {
  const services = await createTestServices(server, options.storage ?? memoryStorage(), options.now ?? Date.now);
  const installStore = options.installStore ?? createInstallPromptStore(window);
  const utils = render(<App installStore={installStore} services={services} />);
  return { ...utils, services };
}
