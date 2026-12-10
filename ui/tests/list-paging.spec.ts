// SPDX-License-Identifier: AGPL-3.0-or-later
// The Check batch table and the Protect library are paged the same way as
// History (W48-17): 10 rows by default, "Page 1 of N", Previous and Next,
// and 10, 20 or 50 rows per page remembered for each list.
import { test, expect, type Page } from '@playwright/test';

test.use({ viewport: { width: 1280, height: 900 } });

const BATCH = 25;
const LIBRARY = 64;

async function fakeBackend(page: Page) {
  await page.addInitScript(
    ([batch, library]) => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
      // Checks wait until the test lets them finish, so it can page while a batch runs.
      const waiting: (() => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__finishChecks = () => {
        while (waiting.length) waiting.shift()!();
      };
      w.__waitingChecks = () => waiting.length;
      // Newest first is the default sort, so file-64 is at the top.
      let assets = Array.from({ length: library }, (_, i) => {
        const n = i + 1;
        return {
          assetId: `a${n}`, filePath: `/tmp/file-${n}.jpg`, fileName: `file-${String(n).padStart(2, '0')}.jpg`,
          contentType: 'image', mimeType: 'image/jpeg', fileSize: 1000 + n, width: 10, height: 10,
          c2paSigned: n % 4 === 0, watermarked: false, fingerprinted: true,
          createdAt: new Date(Date.UTC(2026, 0, 1, 0, n)).toISOString(),
        };
      });
      let nextCallback = 1;
      w.__TAURI_INTERNALS__ = {
        transformCallback: () => nextCallback++,
        unregisterCallback: () => {},
        convertFileSrc: (p: string) => p,
        metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
        invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
          switch (cmd) {
            case 'plugin:dialog|open':
              return Array.from({ length: batch }, (_, i) => `/tmp/batch-${String(i + 1).padStart(2, '0')}.jpg`);
            case 'verify_content':
              await new Promise<void>((resolve) => waiting.push(resolve));
              throw new Error('Not checked in this test');
            case 'get_filtered_assets': {
              const signed = args.c2paSigned as boolean | null;
              const q = ((args.searchQuery as string | null) ?? '').toLowerCase();
              return assets.filter(
                (a) => (signed == null || a.c2paSigned === signed) && (!q || a.fileName.includes(q)),
              );
            }
            case 'get_assets':
            case 'get_recent_assets':
              return assets;
            case 'delete_asset':
              assets = assets.filter((a) => a.assetId !== args.assetId);
              return null;
            case 'get_signing_mode':
              return 'sovereign';
            case 'plugin:event|listen':
              return nextCallback++;
            case 'plugin:event|unlisten':
              return null;
            default:
              throw new Error(`fake tauri: ${cmd} not mocked`);
          }
        },
      };
    },
    [BATCH, LIBRARY] as const,
  );
}

test.describe('Check batch table pages', () => {
  test.beforeEach(async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/verify');
    await page.getByRole('tab', { name: 'Batch' }).click();
    await page.getByRole('button', { name: /Drop multiple files to check/ }).click();
    await expect(page.getByText(`0 of ${BATCH} complete`)).toBeVisible();
  });

  test('ten rows a page, Previous and Next, and a live Showing line', async ({ page }) => {
    const pager = page.getByRole('navigation', { name: 'Batch result pages' });
    const current = page.getByTestId('batch-page');
    const showing = page.getByTestId('batch-showing');
    const previous = pager.getByRole('button', { name: 'Previous page' });
    const next = pager.getByRole('button', { name: 'Next page' });
    const rows = page.getByRole('button', { name: /Remove batch-\d+\.jpg from queue/ });

    await expect(rows).toHaveCount(10);
    await expect(current).toHaveText('Page 1 of 3');
    await expect(current).toHaveAttribute('aria-current', 'page');
    await expect(showing).toHaveText('Showing 1 to 10 of 25');
    await expect(showing).toHaveAttribute('aria-live', 'polite');
    await expect(previous).toBeDisabled();

    await next.click();
    await expect(current).toHaveText('Page 2 of 3');
    await expect(page.getByText('batch-11.jpg')).toBeVisible();
    await expect(page.getByText('batch-01.jpg')).toHaveCount(0);

    await next.click();
    await expect(rows).toHaveCount(5);
    await expect(next).toBeDisabled();
    await expect(current).toBeFocused();
  });

  test('a running batch keeps the chosen page, and the totals cover every file', async ({ page }) => {
    await page.getByRole('button', { name: 'Next page' }).click();
    await expect(page.getByTestId('batch-page')).toHaveText('Page 2 of 3');
    await page.getByRole('button', { name: 'Run batch' }).click();
    // The first file is running on page 1; the page on screen does not move.
    await expect.poll(() => page.evaluate(() => (window as unknown as { __waitingChecks: () => number }).__waitingChecks())).toBe(1);
    await expect(page.getByTestId('batch-page')).toHaveText('Page 2 of 3');
    await expect(page.getByText('batch-11.jpg')).toBeVisible();

    for (let i = 0; i < BATCH; i++) {
      await page.evaluate(() => (window as unknown as { __finishChecks: () => void }).__finishChecks());
      await page.waitForTimeout(10);
    }
    await expect(page.getByText(`${BATCH} of ${BATCH} complete`)).toBeVisible();
    await expect(page.getByTestId('batch-page')).toHaveText('Page 2 of 3');
  });

  test('rows per page is remembered for the batch table only', async ({ page }) => {
    const size = page.getByLabel('Rows per page');
    await expect(size).toHaveValue('10');
    await page.getByRole('button', { name: 'Next page' }).click();
    await size.selectOption('20');
    await expect(page.getByTestId('batch-page')).toHaveText('Page 1 of 2');
    await expect(page.getByTestId('batch-showing')).toHaveText('Showing 1 to 20 of 25');
    expect(await page.evaluate(() => localStorage.getItem('jura-batch-page-size'))).toBe('20');
    expect(await page.evaluate(() => localStorage.getItem('jura-history-page-size'))).toBeNull();
  });

  test('removing files on the last page moves back a page', async ({ page }) => {
    const size = page.getByLabel('Rows per page');
    await size.selectOption('20');
    await page.getByRole('button', { name: 'Next page' }).click();
    for (let n = 21; n <= 25; n++) {
      await page.getByRole('button', { name: `Remove batch-${n}.jpg from queue` }).click();
    }
    await expect(page.getByText('0 of 20 complete')).toBeVisible();
    // Twenty files fit on one page of 20.
    await expect(page.getByTestId('batch-page')).toHaveText('Page 1 of 1');
    await expect(page.getByTestId('batch-showing')).toHaveText('Showing 1 to 20 of 20');
    await expect(page.getByText('batch-01.jpg')).toBeVisible();
  });
});

test.describe('Protect library pages', () => {
  test.beforeEach(async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/protect');
    await expect(page.getByTestId('library-page')).toHaveText('Page 1 of 7');
  });

  const rowButtons = (page: Page) => page.locator('button[data-asset-row]:visible');

  test('ten files a page, with Previous and Next reaching every file', async ({ page }) => {
    const pager = page.getByRole('navigation', { name: 'Library pages' });
    const next = pager.getByRole('button', { name: 'Next page' });
    await expect(rowButtons(page)).toHaveCount(10);
    await expect(page.getByTestId('library-showing')).toHaveText('Showing 1 to 10 of 64');
    await expect(page.getByTestId('library-page')).toHaveAttribute('aria-current', 'page');
    await expect(page.getByText('64 files')).toBeVisible();
    await expect(pager.getByRole('button', { name: 'Previous page' })).toBeDisabled();

    for (let i = 0; i < 6; i++) await next.click();
    await expect(page.getByTestId('library-page')).toHaveText('Page 7 of 7');
    await expect(rowButtons(page)).toHaveCount(4);
    await expect(next).toBeDisabled();
    await expect(page.getByTestId('library-page')).toBeFocused();
  });

  test('a search, a filter or a sort goes back to page 1', async ({ page }) => {
    const next = page.getByRole('button', { name: 'Next page' });
    await next.click();
    await expect(page.getByTestId('library-page')).toHaveText('Page 2 of 7');
    await page.getByRole('button', { name: /Sort by file name/ }).click();
    await expect(page.getByTestId('library-page')).toHaveText('Page 1 of 7');
    await expect(rowButtons(page).first()).toContainText('file-01.jpg');

    await next.click();
    await page.getByPlaceholder(/search/i).fill('file-1');
    // file-10 to file-19: ten files, one page, so no pager.
    await expect(page.getByTestId('library-showing')).toHaveText('');
    await expect(page.getByRole('navigation', { name: 'Library pages' })).toHaveCount(0);
    await expect(rowButtons(page)).toHaveCount(10);
  });

  test('rows per page is remembered for the library only', async ({ page }) => {
    await page.getByRole('button', { name: 'Next page' }).click();
    await page.getByLabel('Rows per page').selectOption('50');
    await expect(page.getByTestId('library-page')).toHaveText('Page 1 of 2');
    await expect(rowButtons(page)).toHaveCount(50);
    expect(await page.evaluate(() => localStorage.getItem('jura-library-page-size'))).toBe('50');
    await page.reload();
    await expect(page.getByLabel('Rows per page')).toHaveValue('50');
    expect(await page.evaluate(() => localStorage.getItem('jura-batch-page-size'))).toBeNull();
  });

  test('a selection holds across pages, and select all means every matching file', async ({ page }) => {
    await page.getByRole('checkbox', { name: 'Select file-64.jpg' }).filter({ visible: true }).check();
    await page.getByRole('button', { name: 'Next page' }).click();
    await page.getByRole('checkbox', { name: 'Select file-54.jpg' }).filter({ visible: true }).check();
    const toolbar = page.getByRole('toolbar', { name: 'Actions for selected assets' });
    await expect(toolbar).toContainText('2 assets selected.');
    await expect(page.getByTestId('selection-off-page')).toHaveText('(1 not on this page)');
    await page.getByRole('button', { name: 'Previous page' }).click();
    await expect(page.getByRole('checkbox', { name: 'Select file-64.jpg' }).filter({ visible: true })).toBeChecked();

    const all = page.getByRole('checkbox', { name: 'Select all 64 matching files, on every page' });
    await all.check();
    await expect(toolbar).toContainText('64 assets selected.');
    await expect(page.getByTestId('selection-off-page')).toHaveText('(54 not on this page)');
    // The bulk action still covers every selected file, not only this page.
    await expect(toolbar.getByRole('button', { name: /Add credentials to 48/ })).toBeVisible();
  });

  test('a file linked from History opens on the page that holds it', async ({ page }) => {
    await page.goto('/protect?asset=a5');
    await expect(page.getByTestId('library-page')).toHaveText('Page 6 of 7');
    await expect(page.locator('button[data-asset-row="a5"]:visible')).toBeFocused();
  });
});
