// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * History, "Everything that happened here" (W48-17): each entry reads as a
 * plain sentence. A check shows the result it gave, a signed file links to
 * Protect, and nothing is printed as stored (no JSON, no internal action
 * name, no ID). The sentences themselves are pinned in
 * src/lib/historyRows.test.ts; this checks the page. All data is made up.
 */
import { test, expect, type Page } from '@playwright/test';

const SHA = 'c'.repeat(64);
const GONE = '0b6f1c1e-1111-2222-3333-444455556666';

const LOG = [
  { logId: 'l9', action: 'future_thing', targetType: 'widget', targetId: 'internal-42', details: '{"secret_field":1}', createdAt: '2026-12-03T10:20:00.000Z' },
  { logId: 'l8', action: 'verification_record_exported', targetType: 'file', targetId: SHA, details: `{"recordSha256":"${'d'.repeat(64)}","formatVersion":1}`, createdAt: '2026-12-03T10:19:00.000Z' },
  { logId: 'l7', action: 'ris_search', targetType: 'image_sha256', targetId: SHA, details: `{"provider":"google_vision","sizeBytes":2097152,"sentSha256":"${SHA}","metadataRemoved":true}`, createdAt: '2026-12-03T10:18:00.000Z' },
  { logId: 'l6', action: 'ris_key_set', targetType: 'ris_provider', targetId: 'google_vision', details: null, createdAt: '2026-12-03T10:17:00.000Z' },
  { logId: 'l5', action: 'verify', targetType: 'file', targetId: '/photos/a-very-long-file-name-that-goes-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-harbour.jpg', details: '{"mode":"deep","exif_trust":0.7000000000000001,"ela_score":0.0126,"c2pa_valid":null,"findings_count":1}', createdAt: '2026-12-03T10:15:00.500Z' },
  { logId: 'l4', action: 'verify', targetType: 'file', targetId: '/photos/report.pdf', details: '{"mode":"standard"}', createdAt: '2026-12-03T10:10:00.500Z' },
  { logId: 'l3', action: 'sign', targetType: 'asset', targetId: GONE, details: '{"creator":"Sam Lee","output":"/out/old-signed.jpg"}', createdAt: '2026-12-03T10:05:00.000Z' },
  { logId: 'l2', action: 'sign', targetType: 'asset', targetId: 'asset-1', details: '{"creator":"Sam Lee","output":"/out/harbour-signed.jpg"}', createdAt: '2026-12-03T10:04:00.000Z' },
  { logId: 'l1', action: 'import', targetType: 'asset', targetId: 'asset-1', details: '{"mime":"image/jpeg","size":4158975}', createdAt: '2026-12-03T10:03:00.000Z' },
];

const CHECKS = [
  { verificationId: 'v2', sourceType: 'file', contentType: 'image', overallTrust: 0.55, createdAt: '2026-12-03T10:15:00.498123+00:00', fileName: 'a-very-long-file-name-that-goes-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-harbour.jpg', verdictBand: 'uncertain' },
  { verificationId: 'v1', sourceType: 'file', contentType: 'document', overallTrust: 0.9, createdAt: '2026-12-03T10:10:00.498123+00:00', fileName: 'report.pdf', verdictBand: 'trusted' },
];

const OVERVIEW = {
  protection: { totalAssets: 1, c2paSigned: 1, watermarked: 0, fingerprinted: 0, byContentType: { image: 1 } },
  trust: { total: 2, highCount: 1, mediumCount: 1, lowCount: 0, inconclusiveCount: 0, unbandedCount: 0, averageTrust: 0.7, latestAt: '2026-12-03T10:15:00Z' },
  recentActivity: [],
  activityDays: [],
};

async function fakeBackend(page: Page, session: unknown = null) {
  await page.addInitScript(([log, checks, overview, session]) => {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
    if (session) sessionStorage.setItem('jura-verify-session', JSON.stringify(session));
    let n = 1;
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      transformCallback: () => n++,
      unregisterCallback: () => {},
      convertFileSrc: (p: string) => p,
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
        switch (cmd) {
          case 'get_audit_log': {
            const wanted = args.actionFilter ? String(args.actionFilter).split(',') : null;
            return (log as { action: string }[]).filter((e) => !wanted || wanted.includes(e.action));
          }
          case 'get_verification_history':
            return (args.offset as number) > 0 ? [] : checks;
          case 'get_monitor_overview':
            return overview;
          case 'get_assets':
            return [{ assetId: 'asset-1', fileName: 'harbour.jpg', filePath: '/out/harbour-signed.jpg', sha256Hash: null }];
          case 'get_network_mode':
            return 'standard';
          case 'list_monitor_urls':
          case 'get_monitor_alert_counts':
            return [];
          case 'plugin:event|listen':
            return n++;
          case 'plugin:event|unlisten':
            return null;
          default:
            throw new Error(`fake tauri: ${cmd} not mocked`);
        }
      },
    };
  }, [LOG, CHECKS, OVERVIEW, session] as const);
}

test.describe('History rows', () => {
  test('every entry is a plain sentence, with nothing printed as stored', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    const rows = page.getByTestId('history-row');
    await expect(rows).toHaveCount(LOG.length);

    const sentences = await page.getByTestId('history-summary').allTextContents();
    expect(sentences.map((s) => s.trim())).toEqual([
      'Something else was recorded. This version of Jura Trace cannot describe it.',
      'Saved an Examination Record',
      'Searched Google for copies of an image (location and camera details removed)',
      'Saved your Google Cloud Vision key',
      `Checked ${CHECKS[0].fileName}`,
      'Checked report.pdf',
      'Signed old-signed.jpg as Sam Lee',
      'Signed harbour.jpg as Sam Lee',
      'Added harbour.jpg to your library',
    ]);

    const list = page.getByRole('list', { name: 'Activity log entries' });
    const text = await list.innerText();
    expect(text).not.toMatch(/[{}]/);
    expect(text).not.toMatch(/[a-z]+_[a-z]+/);
    expect(text).not.toContain('0.7000000000000001');
    expect(text).not.toContain(GONE);
    expect(text).not.toContain('internal-42');
    // No hover text carries the ID either.
    await expect(list.locator('[title]')).toHaveCount(0);
  });

  test('a check shows its band in words and its score; a PDF has no score', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    const rows = page.getByTestId('history-row');
    const image = rows.nth(4).getByTestId('history-result');
    await expect(image).toContainText('Uncertain');
    await expect(image).toContainText('55 out of 100');
    const pdf = rows.nth(5).getByTestId('history-result');
    await expect(pdf).toContainText('High Trust');
    await expect(pdf).not.toContainText('out of 100');
    // Without the full result open on the Check page there is nothing to reopen.
    await expect(rows.nth(4).getByTestId('history-link')).toHaveCount(0);
  });

  test('the check still open on the Check page can be opened again', async ({ page }) => {
    await fakeBackend(page, {
      result: { overallTrust: 0.55, verdict: { band: 'uncertain' } },
      fileName: CHECKS[0].fileName,
      filePath: LOG[4].targetId,
      previewDataUrl: null,
      mode: 'deep',
      verifiedAt: '2026-12-03T10:15:01.000Z',
    });
    await page.goto('/monitor');
    const rows = page.getByTestId('history-row');
    const link = rows.nth(4).getByRole('link', { name: /^Open result/ });
    await expect(link).toHaveAttribute('href', '/verify');
    await expect(rows.nth(5).getByTestId('history-link')).toHaveCount(0);
  });

  test('a signed file links to Protect; one no longer in the library says so', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    const rows = page.getByTestId('history-row');
    await expect(rows.nth(7).getByRole('link', { name: 'Show in Protect: harbour.jpg' })).toHaveAttribute(
      'href',
      '/protect?asset=asset-1',
    );
    await expect(rows.nth(6)).toContainText('This file is no longer in your Protect library.');
    await expect(rows.nth(6).getByTestId('history-link')).toHaveCount(0);
  });

  test('Details opens with the keyboard and lists labelled values', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    const row = page.getByTestId('history-row').nth(8);
    const summary = row.locator('summary');
    await expect(row.locator('dl')).toBeHidden();
    await summary.focus();
    await page.keyboard.press('Enter');
    await expect(row.locator('dl')).toBeVisible();
    await expect(row.locator('dt')).toHaveText(['File type', 'Size']);
    await expect(row.locator('dd')).toHaveText(['image/jpeg', '4.0 MB']);
  });

  test('a long file name wraps inside the page', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    await expect(page.getByTestId('history-row')).toHaveCount(LOG.length);
    const wide = await page.evaluate(() => {
      const limit = document.documentElement.clientWidth + 1;
      return Array.from(document.querySelectorAll('[data-testid="history-row"], [data-testid="history-row"] *'))
        .filter((el) => !el.closest('.sr-only') && el.getBoundingClientRect().right > limit)
        .map((el) => `${el.tagName} ${el.className}`.slice(0, 80));
    });
    expect(wide).toEqual([]);
  });

  test('each filter lists its kind, and an empty one reads naturally', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    const group = page.getByRole('group', { name: 'Filter activity by action type' });
    const rows = page.getByTestId('history-row');

    await group.getByRole('button', { name: 'Search', exact: true }).click();
    await expect(rows).toHaveCount(2);
    await group.getByRole('button', { name: 'Export', exact: true }).click();
    await expect(rows).toHaveCount(1);
    await group.getByRole('button', { name: 'Check', exact: true }).click();
    await expect(rows).toHaveCount(2);
    await group.getByRole('button', { name: 'Sign', exact: true }).click();
    await expect(rows).toHaveCount(2);
    await group.getByRole('button', { name: 'Files', exact: true }).click();
    await expect(rows).toHaveCount(1);
  });

  test('empty filters say what is missing in plain words', async ({ page }) => {
    await fakeBackend(page);
    await page.addInitScript(() => {
      const t = (window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a?: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__;
      const real = t.invoke;
      t.invoke = async (cmd, args) => (cmd === 'get_audit_log' ? [] : real(cmd, args));
    });
    await page.goto('/monitor');
    const group = page.getByRole('group', { name: 'Filter activity by action type' });
    const empty = page.getByTestId('history-empty');
    await expect(empty).toHaveText('No activity recorded yet.');
    await group.getByRole('button', { name: 'Check', exact: true }).click();
    await expect(empty).toHaveText('No checks recorded yet.');
    await group.getByRole('button', { name: 'Search', exact: true }).click();
    await expect(empty).toHaveText('No reverse image searches recorded yet.');
    await group.getByRole('button', { name: 'Export', exact: true }).click();
    await expect(empty).toHaveText('No Examination Records saved yet.');
  });
});
