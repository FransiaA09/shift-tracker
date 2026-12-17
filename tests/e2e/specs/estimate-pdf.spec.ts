// Journeys: toggle a workplace deduction checkbox and the credit points and see the net estimate
// change; download the month PDF (built from live data, D19).
import { readFile } from 'node:fs/promises';
import type { Page } from '@playwright/test';
import { expect, test, uniqueName, type Api } from '../support/fixtures';
import { t } from '../support/i18n';
import { addMonths, currentMonth, israelToUtc } from '../support/dates';

const YEAR = Number(currentMonth().slice(0, 4));

/** Two months back, inside the current tax year when possible. */
function estimateMonth(): string {
  const month = addMonths(currentMonth(), -2);
  return month.startsWith(String(YEAR)) ? month : `${YEAR}-01`;
}

/** Twelve 8-hour weekday-ish shifts at ₪100/h: enough income for every deduction to show. */
async function seedMonth(api: Api, workplaceId: number, month: string): Promise<void> {
  for (let day = 1; day <= 12; day += 1) {
    const date = `${month}-${String(day).padStart(2, '0')}`;
    await api.putShift(workplaceId, israelToUtc(date, 8), israelToUtc(date, 16));
  }
}

function amount(text: string): number {
  return Number(text.replace(/[^\d.]/g, ''));
}

/** Net and national-insurance lines of the combined estimate on the month's totals screen. */
async function readEstimate(page: Page, month: string): Promise<{ net: number; ni: number }> {
  await page.goto(`/#/reports/${month}`);
  const card = page.locator('article[aria-labelledby="net-estimate-title"]');
  const stats = card.locator('dl.stats').first();
  await expect(stats).toBeVisible();
  const value = async (key: string): Promise<number> => amount(await stats.locator('dt', { hasText: t(key) }).first().locator('xpath=following-sibling::dd[1]').innerText());
  return { net: await value('estimate.net'), ni: await value('estimate.national_insurance') };
}

async function setCreditPointsInSettings(page: Page, points: string): Promise<void> {
  await page.goto('/#/settings');
  await page.getByLabel(t('tax_profile.credit_points'), { exact: true }).fill(points);
  await page.getByRole('button', { name: t('tax_profile.save') }).click();
  await expect(page.getByText(t('tax_profile.saved'))).toBeVisible();
}

test('deduction checkbox and credit points change the net estimate', async ({ page, api }) => {
  const before = await api.creditPoints(YEAR);
  try {
    const name = uniqueName('E2E estimate');
    const month = estimateMonth();
    const w = await api.createWorkplace(name, 10_000);
    await seedMonth(api, w.id, month);

    // Without credit points there is no figure, only a pointer to settings. Checked only while the
    // year has none: points cannot be cleared again (see docs/requests/bug-qa-devops-t5.1-clear-credit-points.md).
    if (before === null) {
      await page.goto(`/#/reports/${month}`);
      await expect(page.getByText(t('estimate.missing_credit_points', { year: YEAR }))).toBeVisible();
    }

    await setCreditPointsInSettings(page, '2.25');
    const base = await readEstimate(page, month);
    expect(base.net).toBeGreaterThan(0);
    expect(base.ni).toBeGreaterThan(0);

    // Untick "Bituach Leumi deducted" for this workplace: less deducted, higher net.
    await page.goto('/#/workplaces');
    const card = page.locator('article.workplace-card').filter({ has: page.getByRole('heading', { name }) });
    await card.getByRole('button', { name: t('common.edit'), exact: true }).click();
    const ni = page.getByLabel(t('workplaces.ni_enabled'));
    await expect(ni).toBeChecked();
    await ni.uncheck();
    await page.getByRole('button', { name: t('common.save'), exact: true }).click();
    await expect(card.getByRole('button', { name: t('common.edit'), exact: true })).toBeVisible();
    expect((await api.workplaceByName(name)).ni_enabled).toBe(false);
    const noNi = await readEstimate(page, month);
    expect(noNi.ni).toBeLessThan(base.ni);
    expect(noNi.net).toBeGreaterThan(base.net);

    // Fewer credit points: more income tax, lower net.
    await setCreditPointsInSettings(page, '0');
    const noPoints = await readEstimate(page, month);
    expect(noPoints.net).toBeLessThan(noNi.net);
  } finally {
    await api.setCreditPoints(YEAR, before ?? 225);
  }
});

test('download the month PDF', async ({ page, api }) => {
  const name = uniqueName('E2E pdf');
  const month = estimateMonth();
  const w = await api.createWorkplace(name);
  await api.putShift(w.id, israelToUtc(`${month}-05`, 9), israelToUtc(`${month}-05`, 17));

  await page.goto(`/#/reports/${month}`);
  const responsePromise = page.waitForResponse((r) => r.url().includes(`/api/months/${month}/pdf`));
  const downloadPromise = page.waitForEvent('download');
  await page.getByRole('button', { name: t('export.month_pdf') }).click();
  const response = await responsePromise;
  expect(response.status()).toBe(200);
  expect(response.headers()['content-type']).toContain('application/pdf');

  // The file the browser saved: a real, non-empty PDF. (The page-level response body is not
  // readable here; inference: the service worker relays the fetch.)
  const download = await downloadPromise;
  const saved = await readFile(await download.path());
  expect(saved.length).toBeGreaterThan(1_000);
  expect(saved.subarray(0, 5).toString('latin1')).toBe('%PDF-');

  // The same endpoint straight from the API: headers of the contract.
  const direct = await page.request.get(`/api/months/${month}/pdf`);
  expect(direct.status()).toBe(200);
  expect(direct.headers()['content-type']).toContain('application/pdf');
  expect(direct.headers()['content-disposition']).toContain(`shifts-${month}.pdf`);
  expect((await direct.body()).length).toBeGreaterThan(1_000);
  expect(download.suggestedFilename()).toBe(`shifts-${month}.pdf`);
});
