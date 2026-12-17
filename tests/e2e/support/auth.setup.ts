// Signs in once through the login screen and saves the session for the phone and desktop
// projects (fewer logins, so the login rate limit never interferes).
import { expect, test as setup } from '@playwright/test';
import { credentials, SESSION_FILE } from './env';
import { t } from './i18n';

setup('sign in once for the suite', async ({ page }) => {
  const { username, password } = credentials();
  await page.goto('/');
  await page.getByLabel(t('auth.username')).fill(username);
  await page.getByLabel(t('auth.password'), { exact: true }).fill(password);
  await page.getByRole('button', { name: t('auth.login'), exact: true }).click();
  await expect(page.getByRole('navigation', { name: t('nav.label') })).toBeVisible();
  await page.context().storageState({ path: SESSION_FILE });
});
