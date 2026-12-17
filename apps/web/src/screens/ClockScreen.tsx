import { useCallback, useEffect, useState } from 'react';
import type { ShiftInput, Workplace } from '../api/types';
import { HoldButton } from '../components/HoldButton';
import { Screen } from '../components/Screen';
import { errorMessage } from '../errors';
import { useAsync } from '../hooks/useAsync';
import { t } from '../i18n';
import { requestPersistentStorage } from '../offline/storage';
import { defaultWorkplaceId, prefs } from '../lib/prefs';
import { formatElapsed, jerusalemTime, toIsoUtc, TWELVE_HOURS_MS } from '../lib/time';
import { useOutbox, useServices } from '../services';
import { WorkplaceSelect } from './WorkplaceSelect';

/** Loads workplaces online and caches them; offline it falls back to the last list seen. */
export function useWorkplaces() {
  const { api } = useServices();
  const loader = useCallback(async (): Promise<{ list: Workplace[]; stale: boolean }> => {
    try {
      const list = await api.listWorkplaces();
      prefs.setCachedWorkplaces(list);
      return { list, stale: false };
    } catch (error) {
      const cached = prefs.cachedWorkplaces();
      if (cached.length > 0) {
        return { list: cached, stale: true };
      }
      throw error;
    }
  }, [api]);
  return useAsync(loader, 'workplaces');
}

export function ClockScreen() {
  const workplaces = useWorkplaces();
  return (
    <Screen id="clock" title={t('screens.clock.title')}>
      {workplaces.status === 'loading' && <p role="status">{t('common.loading')}</p>}
      {workplaces.status === 'error' && <p role="alert">{errorMessage(workplaces.error)}</p>}
      {workplaces.status === 'ok' && <Clock workplaces={workplaces.data.list} />}
      <p>
        <a className="text-link" href="#/entry">
          {t('clock.manual_link')}
        </a>
      </p>
    </Screen>
  );
}

function Clock({ workplaces }: { readonly workplaces: readonly Workplace[] }) {
  const { api, outbox, now, newId } = useServices();
  const { openShift } = useOutbox();
  const active = workplaces.filter((w) => !w.archived);
  const [workplaceId, setWorkplaceId] = useState(() => defaultWorkplaceId(workplaces));
  const [breakMinutes, setBreakMinutes] = useState('');
  const [nowMs, setNowMs] = useState(now);
  const [message, setMessage] = useState<string | null>(null);

  // Adopt a shift opened on another device (or kept by the server after a 409).
  useEffect(() => {
    let live = true;
    api.openShift().then(
      (shift) => {
        if (live) {
          void outbox.adoptServerOpenShift(shift);
        }
      },
      () => {
        // Offline: the local state stands.
      },
    );
    return () => {
      live = false;
    };
  }, [api, outbox]);

  // Running timer.
  useEffect(() => {
    if (openShift === null) {
      return undefined;
    }
    const timer = window.setInterval(() => {
      setNowMs(now());
    }, 1000);
    return () => {
      window.clearInterval(timer);
    };
  }, [openShift, now]);

  if (active.length === 0) {
    return (
      <p>
        {t('clock.no_workplaces')}{' '}
        <a className="text-link" href="#/workplaces">
          {t('clock.add_workplace_link')}
        </a>
      </p>
    );
  }

  const runningWorkplace = openShift === null ? undefined : workplaces.find((w) => w.id === openShift.workplace_id);
  const elapsed = openShift === null ? 0 : Math.max(0, nowMs - Date.parse(openShift.start_utc));

  const start = async (): Promise<void> => {
    if (workplaceId === null) {
      return;
    }
    const at = now();
    const shift: ShiftInput = {
      id: newId(),
      workplace_id: workplaceId,
      start_utc: toIsoUtc(new Date(at)),
      end_utc: null,
      break_minutes: 0,
      source: 'clock',
      note: null,
    };
    prefs.setLastWorkplace(workplaceId);
    setNowMs(at);
    await outbox.setOpenShift(shift);
    await outbox.enqueuePut(shift);
    setMessage(t('clock.started', { time: jerusalemTime(new Date(at)) }));
    void requestPersistentStorage(navigator);
    void outbox.sync();
  };

  const stop = async (shift: ShiftInput): Promise<void> => {
    const at = now();
    const parsedBreak = Number.parseInt(breakMinutes, 10);
    const done: ShiftInput = {
      ...shift,
      end_utc: toIsoUtc(new Date(at)),
      break_minutes: Number.isFinite(parsedBreak) && parsedBreak > 0 ? parsedBreak : shift.break_minutes,
    };
    await outbox.setOpenShift(null);
    await outbox.enqueuePut(done);
    setBreakMinutes('');
    setMessage(t('clock.stopped', { time: jerusalemTime(new Date(at)) }));
    void outbox.sync();
  };

  return (
    <div className="clock">
      {openShift === null ? (
        <WorkplaceSelect
          id="clock-workplace"
          workplaces={active}
          value={workplaceId}
          onChange={(id) => {
            setWorkplaceId(id);
            prefs.setLastWorkplace(id);
          }}
        />
      ) : (
        <div className="clock-status">
          <p className="clock-running-at">
            <span className="chip-dot" style={{ backgroundColor: runningWorkplace?.colour ?? 'currentColor' }} />
            {t('clock.running_at', { workplace: runningWorkplace?.name ?? '' })}
          </p>
          <p className="clock-timer">
            {/* aria-label is not allowed on a paragraph; the label is hidden text instead. */}
            <span className="visually-hidden">{t('clock.elapsed_label')} </span>
            <bdi dir="ltr">{formatElapsed(elapsed)}</bdi>
          </p>
          <p className="hint">{t('clock.since', { time: jerusalemTime(new Date(openShift.start_utc)) })}</p>
          {elapsed >= TWELVE_HOURS_MS && (
            <p className="warning" role="alert">
              {t('clock.twelve_hour_warning')}
            </p>
          )}
        </div>
      )}

      <HoldButton
        running={openShift !== null}
        label={openShift === null ? t('clock.hold_to_start') : t('clock.hold_to_stop')}
        confirmLabel={openShift === null ? t('clock.confirm_start') : t('clock.confirm_stop')}
        disabled={openShift === null && workplaceId === null}
        onComplete={() => {
          const action = openShift === null ? start() : stop(openShift);
          action.catch((error: unknown) => {
            setMessage(errorMessage(error));
          });
        }}
      />

      {openShift !== null && (
        <div className="field">
          <label htmlFor="clock-break">{t('clock.break_label')}</label>
          <input
            id="clock-break"
            className="input input-narrow"
            type="number"
            inputMode="numeric"
            min="0"
            step="1"
            value={breakMinutes}
            onChange={(event) => {
              setBreakMinutes(event.target.value);
            }}
          />
        </div>
      )}

      <p role="status" className="clock-message">
        {message}
      </p>
    </div>
  );
}
