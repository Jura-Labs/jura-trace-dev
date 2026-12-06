// SPDX-License-Identifier: AGPL-3.0-or-later
// W48-17 P14: Settings, Network activity, with the backend faked through
// window.__TAURI_INTERNALS__ (unknown commands throw, as in history-band).

import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';

const ROWS = [
  { id: 3, at: '2026-12-06T10:00:00Z', purpose: 'weather', host: 'archive-api.open-meteo.com', hops: [], startedBy: 'you', sent: 'location_and_date', outcome: 'ok', bytesIn: 900, mode: 'enhanced' },
  { id: 2, at: '2026-12-06T09:00:00Z', purpose: 'signing_timestamp', host: 'timestamp.digicert.com', hops: [], startedBy: 'you', sent: 'signature_hash', outcome: 'failed', bytesIn: null, mode: 'standard' },
  { id: 1, at: '2026-12-06T08:00:00Z', purpose: 'url_check', host: 'example.org', hops: [], startedBy: 'you', sent: 'request_only', outcome: 'refused_private_address', bytesIn: null, mode: 'standard' },
];

async function fakeBackend(page: Page, rows: unknown[]) {
  await page.addInitScript((initial) => {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
    let n = 1;
    let list = initial as Array<Record<string, unknown>>;
    (window as unknown as Record<string, unknown>).__juraClears = 0;
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      transformCallback: () => n++,
      unregisterCallback: () => {},
      convertFileSrc: (p: string) => p,
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      invoke: async (cmd: string, args: Record<string, unknown>) => {
        if (cmd === 'list_network_events') {
          const p = args?.purpose as string | null;
          return list.filter((r) => !p || r.purpose === p).slice(Number(args.offset), Number(args.offset) + Number(args.limit));
        }
        if (cmd === 'clear_network_events') {
          const k = list.length;
          list = [];
          (window as unknown as Record<string, number>).__juraClears++;
          return k;
        }
        throw new Error('not available');
      },
    };
  }, rows);
}

test.describe('Settings, Network activity', () => {
  test('lists each connection in plain words, newest first', async ({ page }) => {
    await fakeBackend(page, ROWS);
    await page.goto('/settings#network-activity');
    const card = page.getByTestId('network-activity');
    await expect(card.getByRole('heading', { name: 'Network activity' })).toBeVisible();
    const rows = card.getByTestId('network-activity-row');
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(0)).toContainText('Weather');
    await expect(rows.nth(0)).toContainText("Sent the photo's exact location and date to Open-Meteo");
    await expect(rows.nth(0).getByTestId('network-activity-globe')).toHaveCount(1);
    await expect(rows.nth(1)).toContainText('Attempted');
    await expect(rows.nth(1).getByTestId('network-activity-globe')).toHaveCount(0);
    await expect(rows.nth(2)).toContainText('Not sent, the address is on a private network');
    await expect(card).toContainText('Kept on this computer for 90 days.');
  });

  test('filters by purpose', async ({ page }) => {
    await fakeBackend(page, ROWS);
    await page.goto('/settings#network-activity');
    await page.getByTestId('network-activity-filter').selectOption('url_check');
    await expect(page.getByTestId('network-activity-row')).toHaveCount(1);
    await expect(page.getByTestId('network-activity-row')).toContainText('example.org');
  });

  test('shows the empty state', async ({ page }) => {
    await fakeBackend(page, []);
    await page.goto('/settings#network-activity');
    await expect(page.getByTestId('network-activity-empty')).toHaveText('Nothing has connected to the internet yet.');
    await expect(page.getByRole('button', { name: 'Clear this list' })).toHaveCount(0);
  });

  test('clears the list only after confirming', async ({ page }) => {
    await fakeBackend(page, ROWS);
    await page.goto('/settings#network-activity');
    await page.getByRole('button', { name: 'Clear this list' }).click();
    const dialog = page.getByRole('alertdialog', { name: 'Clear the network activity list?' });
    await expect(dialog).toContainText('It does not change your files, your settings or the activity log.');
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(page.getByTestId('network-activity-row')).toHaveCount(3);
    expect(await page.evaluate(() => (window as unknown as Record<string, number>).__juraClears)).toBe(0);

    await page.getByRole('button', { name: 'Clear this list' }).click();
    await page.getByRole('alertdialog').getByRole('button', { name: 'Clear list' }).click();
    await expect(page.getByTestId('network-activity-empty')).toBeVisible();
    expect(await page.evaluate(() => (window as unknown as Record<string, number>).__juraClears)).toBe(1);
  });

  test('the local-processing line links here', async ({ page }) => {
    await page.goto('/verify');
    await expect(page.getByTestId('local-processing-line').getByRole('link', { name: 'See what connects' })).toHaveAttribute(
      'href',
      '/settings#network-activity',
    );
  });
});
