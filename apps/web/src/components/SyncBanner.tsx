import { t } from '../i18n';
import { useOutbox, useServices } from '../services';

/** Shown while unsynced changes exist on the device, and when the server refused one. */
export function SyncBanner() {
  const { outbox } = useServices();
  const snapshot = useOutbox();
  if (snapshot.pending === 0 && snapshot.problems.length === 0) {
    return null;
  }
  return (
    <section className="sync-banner" aria-label={t('sync.region_label')}>
      {snapshot.pending > 0 && (
        <div className="sync-row">
          <p role="status">
            {t('sync.pending', { count: snapshot.pending })}
            {snapshot.offline && ` ${t('sync.offline')}`}
          </p>
          <button
            type="button"
            className="button button-secondary"
            disabled={snapshot.syncing}
            onClick={() => {
              void outbox.sync();
            }}
          >
            {snapshot.syncing ? t('sync.syncing') : t('sync.retry')}
          </button>
        </div>
      )}
      {snapshot.problems.length > 0 && (
        <div className="sync-row" role="alert">
          <ul className="plain-list">
            {snapshot.problems.map((problem) => (
              <li key={`${problem.kind}-${problem.shiftId}`}>
                {problem.kind === 'open_shift_exists' ? t('sync.problem_open_shift') : t('sync.problem_rejected')}
              </li>
            ))}
          </ul>
          <button
            type="button"
            className="button button-secondary"
            onClick={() => {
              outbox.dismissProblems();
            }}
          >
            {t('common.dismiss')}
          </button>
        </div>
      )}
    </section>
  );
}
