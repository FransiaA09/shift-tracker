import type { DownloadedFile } from '../api/client';

/**
 * Hands a downloaded blob to the browser as a file save: a temporary object URL on a hidden link.
 * The data was fetched same-origin with the session cookie; nothing leaves the device here.
 */
export function saveFile(file: DownloadedFile, fallbackName: string, doc: Document = document): void {
  const url = URL.createObjectURL(file.blob);
  const link = doc.createElement('a');
  link.href = url;
  link.download = file.filename ?? fallbackName;
  link.hidden = true;
  doc.body.append(link);
  link.click();
  link.remove();
  // Revoke after the click has been handled (some browsers read the URL asynchronously).
  setTimeout(() => {
    URL.revokeObjectURL(url);
  }, 0);
}
