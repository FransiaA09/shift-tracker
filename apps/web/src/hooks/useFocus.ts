import { useEffect, useRef, type RefObject } from 'react';

/*
 * Focus management for panels that open and close in place (T5.2, WCAG 2.4.3).
 * A form usually replaces the button that opened it, and closing the form removes the buttons
 * inside it; without help, keyboard focus would fall to the page body and the user would have to
 * tab from the top again.
 */

const FIELD = 'input:not([type="hidden"]):not(:disabled), select:not(:disabled), textarea:not(:disabled)';

let keyboardModality = false;
let modalityTracked = false;

/** True after a key press, false after a pointer press: focus is only rescued for keyboard users. */
function trackModality(): void {
  if (modalityTracked || typeof document === 'undefined') {
    return;
  }
  modalityTracked = true;
  document.addEventListener(
    'keydown',
    () => {
      keyboardModality = true;
    },
    true,
  );
  document.addEventListener(
    'pointerdown',
    () => {
      keyboardModality = false;
    },
    true,
  );
}

/** Focus is nowhere useful: the focused control was removed (or nothing was focused). */
export function focusLost(): boolean {
  const active = document.activeElement;
  return active === null || active === document.body;
}

/** Focuses the first enabled field inside `container` when the component mounts (a form that just opened). */
export function useFocusFirstField(container: RefObject<HTMLElement | null>, enabled = true): void {
  useEffect(() => {
    if (enabled) {
      container.current?.querySelector<HTMLElement>(FIELD)?.focus();
    }
  }, [container, enabled]);
}

/** Returns focus to the element that had it when the component mounted, if focus is lost when it unmounts. */
export function useRestoreFocusOnUnmount(): void {
  useEffect(() => {
    const opener = document.activeElement;
    return () => {
      // Runs after the DOM update, so a removed control has already dropped focus to the body.
      if (opener instanceof HTMLElement && opener.isConnected && focusLost()) {
        opener.focus();
      }
    };
  }, []);
}

/**
 * Keeps keyboard focus near `container`: when the focused control inside it disappears (a form
 * closes, an item is deleted), focus moves to `target` (a heading with tabIndex -1).
 */
export function useFocusRescue(container: RefObject<HTMLElement | null>, target: () => HTMLElement | null): void {
  const inside = useRef(false);

  useEffect(() => {
    trackModality();
    const element = container.current;
    if (element === null) {
      return undefined;
    }
    const onIn = (): void => {
      inside.current = true;
    };
    const onOut = (event: FocusEvent): void => {
      // relatedTarget null: focus went nowhere (the control was removed); keep watching.
      if (event.relatedTarget instanceof Node && !element.contains(event.relatedTarget)) {
        inside.current = false;
      }
    };
    element.addEventListener('focusin', onIn);
    element.addEventListener('focusout', onOut);
    return () => {
      element.removeEventListener('focusin', onIn);
      element.removeEventListener('focusout', onOut);
    };
  }, [container]);

  // After every render: the render may have removed the focused control.
  useEffect(() => {
    if (inside.current && keyboardModality && focusLost()) {
      target()?.focus();
    }
  });
}
