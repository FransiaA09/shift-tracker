import { useSyncExternalStore } from 'react';

/** Chrome's non-standard install event (Android Chrome, desktop Chrome and Edge). */
export interface BeforeInstallPromptEvent extends Event {
  prompt(): Promise<void>;
  readonly userChoice: Promise<{ outcome: 'accepted' | 'dismissed'; platform: string }>;
}

export type InstallOutcome = 'accepted' | 'dismissed' | 'unavailable';

export interface InstallPromptState {
  /** True when the browser offered installation and the user has not hidden the offer. */
  readonly canInstall: boolean;
  readonly installed: boolean;
}

export interface InstallPromptStore {
  readonly subscribe: (listener: () => void) => () => void;
  readonly getState: () => InstallPromptState;
  readonly promptInstall: () => Promise<InstallOutcome>;
  readonly dismiss: () => void;
}

function isStandalone(target: Window): boolean {
  return typeof target.matchMedia === 'function' && target.matchMedia('(display-mode: standalone)').matches;
}

/**
 * Captures `beforeinstallprompt` as early as possible (the event can fire before React mounts)
 * and exposes it as a small external store.
 */
export function createInstallPromptStore(target: Window): InstallPromptStore {
  let deferred: BeforeInstallPromptEvent | null = null;
  let dismissed = false;
  let installed = isStandalone(target);
  let state: InstallPromptState = { canInstall: false, installed };
  const listeners = new Set<() => void>();

  const emit = (): void => {
    state = { canInstall: deferred !== null && !dismissed && !installed, installed };
    for (const listener of listeners) {
      listener();
    }
  };

  target.addEventListener('beforeinstallprompt', (event) => {
    event.preventDefault();
    deferred = event as BeforeInstallPromptEvent;
    emit();
  });

  target.addEventListener('appinstalled', () => {
    installed = true;
    deferred = null;
    emit();
  });

  return {
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    getState() {
      return state;
    },
    async promptInstall() {
      const event = deferred;
      if (event === null) {
        return 'unavailable';
      }
      // The event can be used once only.
      deferred = null;
      emit();
      await event.prompt();
      const choice = await event.userChoice;
      return choice.outcome;
    },
    dismiss() {
      dismissed = true;
      emit();
    },
  };
}

export function useInstallPrompt(store: InstallPromptStore): InstallPromptState {
  return useSyncExternalStore(store.subscribe, store.getState, store.getState);
}
