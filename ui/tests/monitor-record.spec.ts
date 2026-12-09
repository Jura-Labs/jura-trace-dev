// SPDX-License-Identifier: AGPL-3.0-or-later
// History's activity record is read a page at a time from the database:
// Previous and Next reach every entry, the page size can be 10, 20 or 50, and
// a filter searches the whole record, not only the page on screen (monitor
// review D1, D2; pages W48-17).
import { test, expect, type Page } from '@playwright/test';

const TOTAL = 64;

async function installFakeTauri(page: Page) {
  await page.addInitScript((total: number) => {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
    // Newest first, as the database returns them; every fifth entry is a sign.
    const log = Array.from({ length: total }, (_, i) => {
      const n = total - i;
      return {
        logId: `log-${n}`,
        action: n % 5 === 0 ? 'sign' : 'import',
        targetType: 'asset',
        targetId: `id-${n}`,
        details: null,
        createdAt: new Date(Date.UTC(2026, 0, 1, 0, n)).toISOString(),
        fileName: `entry-${n}.jpg`,
        inLibrary: true,
        notSent: false,
        latestCheckOfFile: false,
      };
    });
    const calls: Record<string, unknown>[] = [];
    (window as unknown as { __historyCalls: typeof calls }).__historyCalls = calls;
    let nextCallback = 1;
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      transformCallback: () => nextCallback++,
      unregisterCallback: () => {},
      convertFileSrc: (p: string) => p,
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
        switch (cmd) {
          case 'get_history_page': {
            const q = args.query as { actions?: string; name?: string; limit: number; offset: number };
            calls.push(q);
            const wanted = q.actions ? q.actions.split(',') : null;
            const name = (q.name ?? '').toLowerCase();
            const rows = log.filter(
              (e) => (!wanted || wanted.includes(e.action)) && (!name || e.fileName.toLowerCase().includes(name)),
            );
            return { entries: rows.slice(q.offset, q.offset + q.limit), total: rows.length };
          }
          case 'get_network_mode':
            return 'standard';
          case 'list_monitor_urls':
          case 'get_monitor_alert_counts':
            return [];
          case 'plugin:event|listen':
            return nextCallback++;
          case 'plugin:event|unlisten':
            return null;
          default:
            throw new Error(`fake tauri: ${cmd} not mocked`);
        }
      },
    };
  }, TOTAL);
}

const calls = (page: Page) =>
  page.evaluate(() => (window as unknown as { __historyCalls: { limit: number; offset: number }[] }).__historyCalls);

test.describe('History activity record pages', () => {
  test.beforeEach(async ({ page }) => {
    await installFakeTauri(page);
    await page.goto('/monitor');
  });

  test('ten rows to a page, with Previous and Next reaching every entry', async ({ page }) => {
    const rows = page.getByTestId('history-row');
    const showing = page.getByTestId('history-showing');
    const pager = page.getByRole('navigation', { name: 'Activity pages' });
    const previous = pager.getByRole('button', { name: 'Previous page' });
    const next = pager.getByRole('button', { name: 'Next page' });
    const current = page.getByTestId('history-page');

    await expect(rows).toHaveCount(10);
    await expect(rows.first()).toContainText('entry-64.jpg');
    await expect(showing).toHaveText('Showing 1 to 10 of 64');
    await expect(showing).toHaveAttribute('aria-live', 'polite');
    await expect(current).toHaveText('Page 1 of 7');
    await expect(current).toHaveAttribute('aria-current', 'page');
    await expect(previous).toBeDisabled();

    await next.click();
    await expect(showing).toHaveText('Showing 11 to 20 of 64');
    await expect(current).toHaveText('Page 2 of 7');
    await expect(rows.first()).toContainText('entry-54.jpg');
    await expect(previous).toBeEnabled();

    for (let i = 0; i < 5; i++) await next.click();
    await expect(showing).toHaveText('Showing 61 to 64 of 64');
    await expect(rows).toHaveCount(4);
    await expect(rows.last()).toContainText('entry-1.jpg');
    // On the last page Next is off, and the keyboard's place moves to the page line.
    await expect(next).toBeDisabled();
    await expect(current).toBeFocused();

    await previous.click();
    await expect(current).toHaveText('Page 6 of 7');
    await expect(showing).toHaveText('Showing 51 to 60 of 64');
    expect((await calls(page)).map((c) => c.offset)).toEqual([0, 10, 20, 30, 40, 50, 60, 50]);
  });

  test('the pager works from the keyboard', async ({ page }) => {
    const next = page.getByRole('button', { name: 'Next page' });
    await next.focus();
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('history-page')).toHaveText('Page 2 of 7');
    await expect(next).toBeFocused();
    await page.keyboard.press('Space');
    await expect(page.getByTestId('history-page')).toHaveText('Page 3 of 7');
  });

  test('rows per page: 10, 20 or 50, remembered, and back to page 1', async ({ page }) => {
    const size = page.getByLabel('Rows per page');
    await expect(size).toHaveValue('10');
    await expect(size.locator('option')).toHaveText(['10', '20', '50']);
    await page.getByRole('button', { name: 'Next page' }).click();
    await expect(page.getByTestId('history-page')).toHaveText('Page 2 of 7');

    await size.selectOption('20');
    await expect(page.getByTestId('history-row')).toHaveCount(20);
    await expect(page.getByTestId('history-showing')).toHaveText('Showing 1 to 20 of 64');
    await expect(page.getByTestId('history-page')).toHaveText('Page 1 of 4');

    await size.selectOption('50');
    await expect(page.getByTestId('history-page')).toHaveText('Page 1 of 2');
    expect(await page.evaluate(() => localStorage.getItem('jura-history-page-size'))).toBe('50');

    await page.reload();
    await expect(page.getByLabel('Rows per page')).toHaveValue('50');
    await expect(page.getByTestId('history-row')).toHaveCount(50);
  });

  test('a filter searches the whole record and starts again from page 1', async ({ page }) => {
    await page.getByRole('button', { name: 'Next page' }).click();
    await expect(page.getByTestId('history-page')).toHaveText('Page 2 of 7');
    await page.getByRole('button', { name: 'Sign', exact: true }).click();
    // 12 sign entries in all; the oldest, entry-5, was never on the newest page.
    await expect(page.getByTestId('history-showing')).toHaveText('Showing 1 to 10 of 12');
    await expect(page.getByTestId('history-page')).toHaveText('Page 1 of 2');
    await page.getByRole('button', { name: 'Next page' }).click();
    await expect(page.getByTestId('history-row')).toHaveCount(2);
    await expect(page.getByText(/entry-5\.jpg/)).toBeVisible();
    await expect(page.getByText(/entry-63\.jpg/)).toHaveCount(0);
  });

  test('a list of ten or fewer has no pager', async ({ page }) => {
    await page.getByLabel('Search by file name').fill('entry-6');
    // entry-6 and entry-60 to entry-64.
    await expect(page.getByTestId('history-showing')).toHaveText('Showing 1 to 6 of 6');
    await expect(page.getByRole('navigation', { name: 'Activity pages' })).toHaveCount(0);
  });
});
