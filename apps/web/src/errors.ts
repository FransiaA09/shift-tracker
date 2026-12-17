import { ApiError, NetworkError } from './api/client';
import { t } from './i18n';

/** Maps an API or network failure to a Hebrew message (contract error codes are English). */
export function errorMessage(error: unknown): string {
  if (error instanceof NetworkError) {
    return t('errors.offline');
  }
  if (error instanceof ApiError) {
    if (error.code === 'open_shift_exists') {
      return t('errors.open_shift_exists');
    }
    if (error.code === 'params_not_available') {
      return t('errors.params_not_available');
    }
    if (error.status === 401) {
      return t('errors.unauthorized');
    }
    if (error.status === 429) {
      return t('errors.too_many');
    }
    if (error.status === 404) {
      return t('errors.not_found');
    }
    if (error.status === 400 || error.status === 422 || error.status === 409) {
      return t('errors.invalid');
    }
  }
  return t('errors.generic');
}
