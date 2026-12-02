// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Watched Locations on the Monitor tab (B4 part 3, BL-MON-001).
 *
 * The dev server runs without Tauri, so this spec installs a small fake of
 * `window.__TAURI_INTERNALS__` before the page loads. Its `invoke` answers
 * the monitor and network-mode commands from fixed data; any other command
 * rejects, which the app already treats as "not available". Text and role
 * assertions only: no screenshots.
 *
 * Run with: cd ui && npx playwright test watched-locations
 */
import { test, expect, type Page } from '@playwright/test';

const MARK_ID = 'deadbeefcafe1234';

async function installFakeTauri(page: Page, networkMode: 'standard' | 'enhanced') {
  await page.addInitScript(
    ({ networkMode, markId }) => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
      localStorage.setItem('jura-whats-new-seen', '9.9.9');

      const now = '2026-12-02T10:00:00Z';
      const urls = [
        {
          urlId: 'u1',
          assetId: null,
          url: 'https://example.com/images/harbour.jpg',
          label: 'Harbour photo',
          checkFrequency: 'daily',
          lastCheckedAt: now,
          lastStatus: 'c2pa_stripped',
          lastContentHash: null,
          lastC2paValid: false,
          lastWatermarkMatch: true,
          enabled: true,
          createdAt: now,
          updatedAt: now,
        },
        {
          urlId: 'u2',
          assetId: null,
          url: 'https://example.com/images/market.png',
          label: null,
          checkFrequency: 'weekly',
          lastCheckedAt: null,
          lastStatus: null,
          lastContentHash: null,
          lastC2paValid: null,
          lastWatermarkMatch: null,
          enabled: true,
          createdAt: now,
          updatedAt: now,
        },
      ];
      const events: Record<string, unknown[]> = {
        u1: [
          {
            eventId: 'e2',
            urlId: 'u1',
            eventType: 'c2pa_stripped',
            checkedAt: now,
            contentHash: null,
            c2paValid: false,
            watermarkConfidence: 0.99,
            // Not sent by the backend; here to prove the page never shows it.
            watermarkUuid: markId,
            watermarkLink: { fileName: 'harbour-signed.jpg', markedAt: '2026-11-20T09:00:00Z', signed: true },
            httpStatus: 200,
            responseTimeMs: 120,
            caseStatus: 'new',
            caseNotes: null,
            caseUpdatedAt: null,
          },
          {
            eventId: 'e1',
            urlId: 'u1',
            eventType: 'check_ok',
            checkedAt: '2026-12-01T10:00:00Z',
            contentHash: null,
            c2paValid: true,
            watermarkConfidence: null,
            httpStatus: 200,
            responseTimeMs: 110,
            caseStatus: 'new',
            caseNotes: null,
            caseUpdatedAt: null,
          },
        ],
        u2: [],
      };
      let alertCounts = [{ urlId: 'u1', count: 1 }];
      const calls: string[] = [];
      (window as unknown as { __fakeTauriCalls: string[] }).__fakeTauriCalls = calls;

      let nextCallback = 1;
      (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
        transformCallback: () => nextCallback++,
        unregisterCallback: () => {},
        convertFileSrc: (p: string) => p,
        metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
        invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
          calls.push(cmd);
          switch (cmd) {
            case 'get_network_mode':
              return networkMode;
            case 'list_monitor_urls':
              return urls;
            case 'get_monitor_events':
              return events[args.urlId as string] ?? [];
            case 'get_monitor_alert_counts':
              return alertCounts;
            case 'check_monitor_url_now':
              return (events[args.urlId as string] ?? [])[0] ?? null;
            case 'update_monitor_case_status':
              for (const list of Object.values(events)) {
                for (const ev of list as { eventId: string; caseStatus: string }[]) {
                  if (ev.eventId === args.eventId) ev.caseStatus = args.status as string;
                }
              }
              alertCounts = [];
              return null;
            case 'get_audit_log':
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
    },
    { networkMode, markId: MARK_ID },
  );
}

async function openMonitor(page: Page) {
  await page.goto('/monitor');
  await expect(page.locator('#watchlist-heading')).toBeVisible();
}

for (const mode of ['enhanced', 'standard'] as const) {
  test.describe(`Watched Locations, ${mode} mode`, () => {
    test.beforeEach(async ({ page }) => {
      await installFakeTauri(page, mode);
      await openMonitor(page);
    });

    test('intro says what it checks and that it is not a web search', async ({ page }) => {
      const intro = page.getByTestId('watched-locations-intro');
      await expect(intro).toContainText('While Jura Trace is open');
      await expect(intro).toContainText('It is not a web search and cannot find copies anywhere else.');
    });

    test('Standard mode note shows only in Standard mode', async ({ page }) => {
      const note = page.getByTestId('watched-locations-standard');
      if (mode === 'standard') {
        await expect(note).toBeVisible();
        await expect(note).toContainText('Watched Locations is off because Network Access is set to Standard.');
        await expect(note).toContainText('Your list is kept.');
      } else {
        await expect(note).toHaveCount(0);
      }
    });

    test('list is kept and every row has Check now', async ({ page }) => {
      const rows = page.getByTestId('watched-row');
      await expect(rows).toHaveCount(2);
      await expect(page.getByRole('button', { name: 'Check Harbour photo now' })).toBeEnabled();
      await expect(
        page.getByRole('button', { name: 'Check https://example.com/images/market.png now' }),
      ).toBeEnabled();
    });

    test('row status maps the event type', async ({ page }) => {
      const statuses = page.getByTestId('watched-row-status');
      await expect(statuses.nth(0)).toHaveText('Stripped');
      await expect(statuses.nth(1)).toHaveText('Not checked');
      await expect(page.getByTestId('watched-row-alerts')).toHaveText('1 alert to review');
    });

    test('Check now calls the backend', async ({ page }) => {
      await page.getByRole('button', { name: 'Check Harbour photo now' }).click();
      await expect
        .poll(() => page.evaluate(() => (window as unknown as { __fakeTauriCalls: string[] }).__fakeTauriCalls))
        .toContain('check_monitor_url_now');
    });

    test('event shows its sentence and the watermark line, never the mark ID', async ({ page }) => {
      await page.getByRole('button', { name: /Harbour photo/, expanded: false }).click();
      const events = page.getByTestId('watched-event');
      await expect(events).toHaveCount(2);
      await expect(events.nth(0)).toContainText(
        'Content Credentials removed. The image at this address had valid Content Credentials at the last check and has none now.',
      );
      await expect(page.getByTestId('watched-event-watermark')).toHaveText(
        /^Your marked picture is at this address\. It is linked to signed file harbour-signed\.jpg, marked on .+\.$/,
      );
      await expect(events.nth(1)).toContainText('No change since the last check.');
      await expect(page.getByTestId('watched-locations-watermark-note')).toHaveText(
        "A watermark is shown only when it matches a picture marked on this computer or the picture's own Content Credentials. A missing watermark proves nothing.",
      );
      const html = await page.content();
      expect(html).not.toContain(MARK_ID);
    });

    test('review controls appear only on credential alerts', async ({ page }) => {
      await page.getByRole('button', { name: /Harbour photo/, expanded: false }).click();
      const events = page.getByTestId('watched-event');
      await expect(events.nth(0).getByRole('button', { name: 'Dismiss' })).toBeVisible();
      await expect(events.nth(1).getByRole('button', { name: 'Dismiss' })).toHaveCount(0);
    });

    test('add form offers hourly, daily and weekly with daily chosen', async ({ page }) => {
      await page.getByRole('button', { name: 'Add an image address' }).click();
      const select = page.getByLabel('How often to check');
      await expect(select).toHaveValue('daily');
      await expect(select.locator('option')).toHaveText(['Hourly', 'Daily', 'Weekly']);
    });

    test('no false or retired copy', async ({ page }) => {
      const section = page.locator('section[aria-labelledby="watchlist-heading"]');
      const text = (await section.innerText()).toLowerCase();
      expect(text).not.toContain('perceptual fingerprint');
      expect(text).not.toContain('planned');
      expect(text).not.toContain('—');
    });
  });
}

test.describe('Monitor nav count', () => {
  test.use({ viewport: { width: 1280, height: 800 } });

  test('shows unreviewed credential alerts and hides at zero', async ({ page }) => {
    await installFakeTauri(page, 'enhanced');
    await openMonitor(page);
    const badge = page.getByTestId('monitor-alert-count');
    await expect(badge).toBeVisible();
    await expect(badge).toContainText('1');
    await expect(badge).toContainText('1 Content Credentials alert to review');

    await page.getByRole('button', { name: /Harbour photo/, expanded: false }).click();
    await page.getByTestId('watched-event').nth(0).getByRole('button', { name: 'Dismiss' }).click();
    await expect(badge).toHaveCount(0);
  });

  test('is absent outside the desktop app', async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
    });
    await page.goto('/monitor');
    await expect(page.locator('#watchlist-heading')).toBeVisible();
    await expect(page.getByTestId('monitor-alert-count')).toHaveCount(0);
  });
});
