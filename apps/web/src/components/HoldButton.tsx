import { useEffect, useId, useRef, useState, type PointerEvent } from 'react';
import { t } from '../i18n';
import { Fingerprint } from './Fingerprint';

export const HOLD_MS = 1500;
const TICK_MS = 50;
const RADIUS = 46;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

interface HoldButtonProps {
  /** Visible and accessible name, e.g. "hold to start". */
  readonly label: string;
  /** Question shown on the keyboard / screen-reader confirm step. */
  readonly confirmLabel: string;
  readonly onComplete: () => void;
  readonly disabled?: boolean;
  readonly running?: boolean;
}

/**
 * The clock button: press and hold for 1.5 s (progress ring); releasing early does nothing.
 * Keyboard and screen-reader activation (a click with no pointer) opens a confirm step instead.
 */
export function HoldButton({ label, confirmLabel, onComplete, disabled = false, running = false }: HoldButtonProps) {
  const [progress, setProgress] = useState(0);
  const [confirming, setConfirming] = useState(false);
  const timers = useRef<{ done: number; tick: number; start: number } | null>(null);
  const hintId = useId();
  const buttonRef = useRef<HTMLButtonElement>(null);

  /** Closes the keyboard confirm step and puts focus back on the clock button (WCAG 2.4.3). */
  const closeConfirm = (): void => {
    setConfirming(false);
    buttonRef.current?.focus();
  };

  const cancel = (): void => {
    if (timers.current !== null) {
      window.clearTimeout(timers.current.done);
      window.clearInterval(timers.current.tick);
      timers.current = null;
    }
    setProgress(0);
  };

  useEffect(
    () => () => {
      if (timers.current !== null) {
        window.clearTimeout(timers.current.done);
        window.clearInterval(timers.current.tick);
      }
    },
    [],
  );

  const begin = (event: PointerEvent<HTMLButtonElement>): void => {
    if (disabled || event.button !== 0 || timers.current !== null) {
      return;
    }
    const start = Date.now();
    const tick = window.setInterval(() => {
      setProgress(Math.min(1, (Date.now() - start) / HOLD_MS));
    }, TICK_MS);
    const done = window.setTimeout(() => {
      cancel();
      if (typeof navigator.vibrate === 'function') {
        navigator.vibrate(60);
      }
      onComplete();
    }, HOLD_MS);
    timers.current = { done, tick, start };
  };

  return (
    <div className="hold">
      <button
        ref={buttonRef}
        type="button"
        className={`hold-button${running ? ' hold-button-running' : ''}`}
        disabled={disabled}
        aria-describedby={hintId}
        onPointerDown={begin}
        onPointerUp={cancel}
        onPointerLeave={cancel}
        onPointerCancel={cancel}
        onContextMenu={(event) => {
          event.preventDefault();
        }}
        onClick={(event) => {
          // detail 0: activated by keyboard or assistive technology, not by a pointer.
          if (event.detail === 0 && !disabled) {
            setConfirming(true);
          }
        }}
      >
        <svg className="hold-ring" viewBox="0 0 100 100" aria-hidden="true" focusable="false">
          <circle className="hold-ring-track" cx="50" cy="50" r={RADIUS} fill="none" strokeWidth="5" />
          <circle
            className="hold-ring-progress"
            cx="50"
            cy="50"
            r={RADIUS}
            fill="none"
            strokeWidth="5"
            strokeDasharray={CIRCUMFERENCE.toFixed(2)}
            strokeDashoffset={(CIRCUMFERENCE * (1 - progress)).toFixed(2)}
            transform="rotate(-90 50 50)"
            data-progress={progress.toFixed(2)}
          />
        </svg>
        <Fingerprint />
        <span className="hold-label">{label}</span>
      </button>
      <p id={hintId} className="hint">
        {t('clock.hold_hint')}
      </p>
      {confirming && (
        <div
          className="confirm-box"
          role="group"
          aria-label={confirmLabel}
          onKeyDown={(event) => {
            if (event.key === 'Escape') {
              closeConfirm();
            }
          }}
        >
          <p>{confirmLabel}</p>
          <div className="button-row">
            <button
              type="button"
              className="button button-primary"
              autoFocus
              onClick={() => {
                closeConfirm();
                onComplete();
              }}
            >
              {t('common.confirm')}
            </button>
            <button
              type="button"
              className="button button-secondary"
              onClick={closeConfirm}
            >
              {t('common.cancel')}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
