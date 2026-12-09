// SPDX-License-Identifier: AGPL-3.0-or-later
// Monitor's activity record pages through the log in the database: "Show
// more" reaches entries older than the newest page, and a filter searches the
// whole log, not only the entries already loaded (monitor review D1, D2).
import { test, expect, type Page } from '@playwright/test';

const TOTAL = 120;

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
        targetId: `entry-${n}`,
        details: null,
        createdAt: new Date(Date.UTC(2026, 0, 1, 0, n)).toISOString(),
      };
    });
    const calls: { cmd: string; args: Record<string, unknown> }[] = [];
    (window as unknown as { __auditCalls: typeof calls }).__auditCalls = calls;
    let nextCallback = 1;
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      transformCallback: () => nextCallback++,
      unregisterCallback: () => {},
      convertFileSrc: (p: string) => p,
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
        switch (cmd) {
          case 'get_audit_log': {
            calls.push({ cmd, args });
            const filter = args.actionFilter as string | null;
            const offset = (args.offset as number | null) ?? 0;
            const limit = (args.limit as number | null) ?? 50;
            // One action, or several separated by commas (History's grouped chips).
            const wanted = filter ? filter.split(',') : null;
            return log.filter((e) => !wanted || wanted.includes(e.action)).slice(offset, offset + limit);
          }
          // The library: rows show each file's name, not its ID.
          case 'get_assets':
            return log.map((e) => ({ assetId: e.targetId, fileName: e.targetId, filePath: `/library/${e.targetId}` }));
          case 'get_monitor_overview':
            return {
              protection: { totalAssets: total, c2paSigned: 0, watermarked: 0, fingerprinted: 0, byContentType: {} },
              trust: { total: 0, highCount: 0, mediumCount: 0, lowCount: 0, inconclusiveCount: 0, unbandedCount: 0, averageTrust: 0 },
              recentActivity: [],
              activityDays: [],
            };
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

test.describe('Monitor activity record paging', () => {
  test.beforeEach(async ({ page }) => {
    await installFakeTauri(page);
    await page.goto('/monitor');
  });

  test('"Show more" reaches entries older than the newest page', async ({ page }) => {
    await expect(page.getByText('entry-120', { exact: false })).toBeVisible();
    await expect(page.getByText(/entry-1\b/)).toHaveCount(0);
    const more = page.getByRole('button', { name: 'Load more activity entries' });
    await more.click();
    await expect(page.getByText(/entry-70\b/)).toBeVisible();
    await more.click();
    await expect(page.getByText(/entry-1\b/)).toBeVisible();
    // 120 entries: the third page is short, so there is nothing more to load.
    await expect(more).toHaveCount(0);
    const offsets = await page.evaluate(() =>
      (window as unknown as { __auditCalls: { args: { offset: number | null } }[] }).__auditCalls.map(
        (c) => c.args.offset ?? 0,
      ),
    );
    expect(offsets).toEqual([0, 50, 100]);
  });

  test('a filter searches the whole log, not only the loaded page', async ({ page }) => {
    await expect(page.getByText(/entry-120\b/)).toBeVisible();
    await page.getByRole('button', { name: /^Sign/ }).click();
    // 24 sign entries in all; the oldest, entry-5, was never in the first page.
    await expect(page.getByText(/entry-5\b/)).toBeVisible();
    await expect(page.getByText(/entry-119\b/)).toHaveCount(0);
  });
});
