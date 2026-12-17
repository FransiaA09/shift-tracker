// Journey: sign in with username and password; RTL page (html dir=rtl lang=he).
import { credentials } from '../support/env';
import { expect, test } from '../support/fixtures';
import { t } from '../support/i18n';

test.describe('sign-in', () => {
  // A fresh browser without the saved session.
  test.use({ storageState: { cookies: [], origins: [] } });

  test('the login screen is Hebrew and right-to-left', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.locator('html')).toHaveAttribute('lang', 'he');
    await expect(page.getByRole('heading', { name: t('auth.login_title') })).toBeVisible();
  });

  test('a wrong password is refused, the right one signs in', async ({ page }) => {
    const { username, password } = credentials();
    await page.goto('/');
    await page.getByLabel(t('auth.username')).fill(username);
    await page.getByLabel(t('auth.password'), { exact: true }).fill(`${password}-wrong`);
    await page.getByRole('button', { name: t('auth.login'), exact: true }).click();
    await expect(page.getByText(t('auth.error_invalid'))).toBeVisible();

    await page.getByLabel(t('auth.password'), { exact: true }).fill(password);
    await page.getByRole('button', { name: t('auth.login'), exact: true }).click();
    await expect(page.getByRole('navigation', { name: t('nav.label') })).toBeVisible();
    // The clock is the landing screen.
    await expect(page.getByRole('heading', { name: t('screens.clock.title'), exact: true })).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
    await expect(page.locator('html')).toHaveAttribute('lang', 'he');
  });
});
