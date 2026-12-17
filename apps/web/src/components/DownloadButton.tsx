import { useState } from 'react';
import type { DownloadedFile } from '../api/client';
import { errorMessage } from '../errors';
import { t } from '../i18n';
import { saveFile } from '../lib/download';

/** A button that fetches a file from the API and saves it; shows a Hebrew error when the fetch fails. */
export function DownloadButton({
  label,
  load,
  fallbackName,
}: {
  readonly label: string;
  readonly load: () => Promise<DownloadedFile>;
  readonly fallbackName: string;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  return (
    <span className="download">
      <button
        type="button"
        className="button button-secondary"
        disabled={busy}
        aria-busy={busy}
        onClick={() => {
          setBusy(true);
          setError(null);
          load().then(
            (file) => {
              saveFile(file, fallbackName);
              setBusy(false);
            },
            (e: unknown) => {
              setError(e);
              setBusy(false);
            },
          );
        }}
      >
        {busy ? t('export.preparing') : label}
      </button>
      {error !== null && <span role="alert">{errorMessage(error)}</span>}
    </span>
  );
}
