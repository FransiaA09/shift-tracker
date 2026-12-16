import { createContext, useContext, useSyncExternalStore, type ReactNode } from 'react';
import type { Api } from './api/client';
import type { Outbox, OutboxSnapshot } from './offline/outbox';

export interface Services {
  readonly api: Api;
  readonly outbox: Outbox;
  /** Current time in ms; injectable so tests control the clock. */
  readonly now: () => number;
  readonly newId: () => string;
}

const ServicesContext = createContext<Services | null>(null);

export function ServicesProvider({ services, children }: { readonly services: Services; readonly children: ReactNode }) {
  return <ServicesContext value={services}>{children}</ServicesContext>;
}

export function useServices(): Services {
  const services = useContext(ServicesContext);
  if (services === null) {
    throw new Error('ServicesProvider missing');
  }
  return services;
}

export function useOutbox(): OutboxSnapshot {
  const { outbox } = useServices();
  return useSyncExternalStore(outbox.subscribe, outbox.getSnapshot);
}

/** Lowercase UUID v4 generated on the device (contract: client UUID v4, lowercase). */
export function newShiftId(): string {
  return crypto.randomUUID().toLowerCase();
}
