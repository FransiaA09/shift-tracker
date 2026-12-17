// Journeys: press-and-hold 1.5 s to start and stop; releasing early changes nothing; start while
// offline and sync when back online (exactly one shift); switch workplace on the clock screen.
import { expect, hold, test, uniqueName, type Api } from '../support/fixtures';
import { re, t } from '../support/i18n';

const HOLD = 1_500;
const FULL = HOLD + 400;


/** A range wide enough for a shift started just before midnight. */
function aroundToday(): { from: string; to: string } {
  const day = 86_400_000;
  const fmt = (ms: number): string => new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Jerusalem' }).format(new Date(ms));
  return { from: fmt(Date.now() - day), to: fmt(Date.now() + day) };
}

async function shiftsToday(api: Api, workplaceId: number) {
  const { from, to } = aroundToday();
  return api.shiftsOf(workplaceId, from, to);
}

test.describe('clock', () => {
  test.beforeEach(async ({ api }) => {
    await api.closeStrayOpenShift();
  });

  test('hold 1.5 s starts a shift and hold again stops it', async ({ page, api }) => {
    const name = uniqueName('E2E clock');
    const w = await api.createWorkplace(name);
    await page.goto('/#/clock');
    await page.getByLabel(t('common.workplace')).selectOption({ label: name });

    await hold(page, t('clock.hold_to_start'), FULL);
    await expect(page.getByText(t('clock.running_at', { workplace: name }))).toBeVisible();
    await expect(page.getByRole('button', { name: t('clock.hold_to_stop') })).toBeVisible();
    await expect.poll(async () => (await api.openShift())?.workplace_id).toBe(w.id);

    await hold(page, t('clock.hold_to_stop'), FULL);
    await expect(page.getByRole('button', { name: t('clock.hold_to_start') })).toBeVisible();
    await expect.poll(async () => api.openShift()).toBeNull();
    const shifts = await shiftsToday(api, w.id);
    expect(shifts).toHaveLength(1);
    expect(shifts[0]?.end_utc).not.toBeNull();
    expect(shifts[0]?.source).toBe('clock');
  });

  test('releasing the hold early changes nothing', async ({ page, api }) => {
    const name = uniqueName('E2E early');
    const w = await api.createWorkplace(name);
    await page.goto('/#/clock');
    await page.getByLabel(t('common.workplace')).selectOption({ label: name });

    await hold(page, t('clock.hold_to_start'), 700);
    // Wait past the point where a full hold would have fired.
    await page.waitForTimeout(HOLD);
    await expect(page.getByRole('button', { name: t('clock.hold_to_start') })).toBeVisible();
    await expect(page.getByText(t('clock.running_at', { workplace: name }))).toHaveCount(0);
    expect(await api.openShift()).toBeNull();
    expect(await shiftsToday(api, w.id)).toHaveLength(0);

    // Same for stopping: a short hold on a running shift leaves it running.
    await hold(page, t('clock.hold_to_start'), FULL);
    await expect(page.getByRole('button', { name: t('clock.hold_to_stop') })).toBeVisible();
    await expect.poll(async () => (await api.openShift())?.workplace_id).toBe(w.id);
    await hold(page, t('clock.hold_to_stop'), 700);
    await page.waitForTimeout(HOLD);
    await expect(page.getByRole('button', { name: t('clock.hold_to_stop') })).toBeVisible();
    expect((await api.openShift())?.workplace_id).toBe(w.id);

    await hold(page, t('clock.hold_to_stop'), FULL);
    await expect.poll(async () => api.openShift()).toBeNull();
  });

  test('a shift started offline syncs once back online, exactly one shift', async ({ page, context, api }) => {
    const name = uniqueName('E2E offline');
    const w = await api.createWorkplace(name);
    await page.goto('/#/clock');
    await page.getByLabel(t('common.workplace')).selectOption({ label: name });

    await context.setOffline(true);
    await hold(page, t('clock.hold_to_start'), FULL);
    await expect(page.getByText(t('clock.running_at', { workplace: name }))).toBeVisible();
    // The sync banner says the change is kept on the device.
    await expect(page.getByText(re(t('sync.pending', { count: 1 })))).toBeVisible();

    await context.setOffline(false);
    // The browser "online" event triggers the outbox; the server gets the open shift.
    await expect.poll(async () => (await api.openShift())?.workplace_id, { timeout: 30_000 }).toBe(w.id);
    await expect(page.getByText(re(t('sync.pending', { count: 1 })))).toHaveCount(0);

    await hold(page, t('clock.hold_to_stop'), FULL);
    await expect.poll(async () => api.openShift()).toBeNull();
    const shifts = await shiftsToday(api, w.id);
    expect(shifts).toHaveLength(1);
    expect(shifts[0]?.end_utc).not.toBeNull();
  });

  test('switching workplace on the clock screen clocks the chosen one', async ({ page, api }) => {
    const first = await api.createWorkplace(uniqueName('E2E first'));
    const second = await api.createWorkplace(uniqueName('E2E second'));
    await page.goto('/#/clock');
    const select = page.getByLabel(t('common.workplace'));
    await select.selectOption({ label: first.name });
    await select.selectOption({ label: second.name });

    // The choice survives a reload (last workplace is remembered).
    await page.reload();
    await expect(page.getByLabel(t('common.workplace'))).toHaveValue(String(second.id));

    await hold(page, t('clock.hold_to_start'), FULL);
    await expect(page.getByText(t('clock.running_at', { workplace: second.name }))).toBeVisible();
    await expect.poll(async () => (await api.openShift())?.workplace_id).toBe(second.id);
    await hold(page, t('clock.hold_to_stop'), FULL);
    await expect.poll(async () => api.openShift()).toBeNull();
    expect(await shiftsToday(api, second.id)).toHaveLength(1);
    expect(await shiftsToday(api, first.id)).toHaveLength(0);
  });
});
