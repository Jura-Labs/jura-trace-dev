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
const LONG = 'a-very-long-file-name-that-goes-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-and-on-harbour.jpg';

// Rows as `get_history_page` returns them: the database has named each file,
// paired each check with its result and said whether a library file is still there.
const LOG = [
  { logId: 'l9', action: 'future_thing', targetType: 'widget', targetId: 'internal-42', details: '{"secret_field":1}', createdAt: '2026-12-03T10:20:00.000Z' },
  { logId: 'l8', action: 'verification_record_exported', targetType: 'file', targetId: SHA, details: `{"recordSha256":"${'d'.repeat(64)}","formatVersion":1}`, createdAt: '2026-12-03T10:19:00.000Z' },
  { logId: 'l7', action: 'ris_search', targetType: 'image_sha256', targetId: SHA, details: `{"provider":"google_vision","sizeBytes":2097152,"sentSha256":"${SHA}","metadataRemoved":true}`, createdAt: '2026-12-03T10:18:00.000Z' },
  { logId: 'l6', action: 'ris_key_set', targetType: 'ris_provider', targetId: 'google_vision', details: null, createdAt: '2026-12-03T10:17:00.000Z' },
  { logId: 'l5', action: 'verify', targetType: 'file', targetId: `/photos/${LONG}`, details: '{"mode":"deep","exif_trust":0.7000000000000001,"ela_score":0.0126,"c2pa_valid":null,"findings_count":1}', createdAt: '2026-12-03T10:15:00.500Z', fileName: LONG, verificationId: 'v2', verdictBand: 'uncertain', overallTrust: 0.55, contentType: 'image', sourceType: 'file', latestCheckOfFile: true },
  { logId: 'l4', action: 'verify', targetType: 'file', targetId: '/photos/report.pdf', details: '{"mode":"standard"}', createdAt: '2026-12-03T10:10:00.500Z', fileName: 'report.pdf', verificationId: 'v1', verdictBand: 'trusted', overallTrust: 0.9, contentType: 'document', sourceType: 'file', latestCheckOfFile: true },
  { logId: 'l3', action: 'sign', targetType: 'asset', targetId: GONE, details: '{"creator":"Sam Lee","output":"/out/old-signed.jpg"}', createdAt: '2026-12-02T10:05:00.000Z', fileName: null, inLibrary: false },
  { logId: 'l2', action: 'sign', targetType: 'asset', targetId: 'asset-1', details: '{"creator":"Sam Lee","output":"/out/harbour-signed.jpg"}', createdAt: '2026-12-02T10:04:00.000Z', fileName: 'harbour.jpg', inLibrary: true },
  { logId: 'l1', action: 'import', targetType: 'asset', targetId: 'asset-1', details: '{"mime":"image/jpeg","size":4158975}', createdAt: '2026-12-01T10:03:00.000Z', fileName: 'harbour.jpg', inLibrary: true },
];

const OVERVIEW = {
  protection: { totalAssets: 1, c2paSigned: 1, watermarked: 0, fingerprinted: 0, byContentType: { image: 1 } },
  trust: { total: 2, highCount: 1, mediumCount: 1, lowCount: 0, inconclusiveCount: 0, unbandedCount: 0, averageTrust: 0.7, latestAt: '2026-12-03T10:15:00Z' },
  recentActivity: [],
  activityDays: [],
};

async function fakeBackend(page: Page, session: unknown = null, log: unknown[] = LOG) {
  await page.addInitScript(([log, overview, session]) => {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
    if (session) sessionStorage.setItem('jura-verify-session', JSON.stringify(session));
    type Row = { action: string; fileName?: string | null; verdictBand?: string; createdAt: string };
    type Query = { actions?: string; name?: string; band?: string; from?: string; to?: string; limit: number; offset: number };
    const queries: Query[] = [];
    (window as unknown as { __historyQueries: Query[] }).__historyQueries = queries;
    let n = 1;
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      transformCallback: () => n++,
      unregisterCallback: () => {},
      convertFileSrc: (p: string) => p,
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
        switch (cmd) {
          // The same filters the database applies (src-tauri/src/db.rs, get_history_page).
          case 'get_history_page': {
            const q = args.query as Query;
            queries.push(q);
            const wanted = q.actions ? q.actions.split(',') : null;
            const name = (q.name ?? '').toLowerCase();
            const rows = (log as Row[]).filter(
              (e) =>
                (!wanted || wanted.includes(e.action)) &&
                (!name || (e.fileName ?? '').toLowerCase().includes(name)) &&
                (!q.band || (e.action === 'verify' && e.verdictBand === q.band)) &&
                (!q.from || e.createdAt >= q.from) &&
                (!q.to || e.createdAt < q.to),
            );
            return { entries: rows.slice(q.offset, q.offset + q.limit), total: rows.length };
          }
          case 'get_monitor_overview':
            return overview;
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
  }, [log, OVERVIEW, session] as const);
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
      `Checked ${LONG}`,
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
      fileName: LONG,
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

  test('each kind chip lists its kind', async ({ page }) => {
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

  test('empty kinds say what is missing in plain words', async ({ page }) => {
    await fakeBackend(page, null, []);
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
    await expect(page.getByTestId('history-clear')).toHaveCount(0);
  });
});

test.describe('History filters', () => {
  const queries = (page: Page) =>
    page.evaluate(() => (window as unknown as { __historyQueries: Record<string, unknown>[] }).__historyQueries);

  test('search by file name: any case, after a pause, with a clear button', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    const rows = page.getByTestId('history-row');
    await expect(rows).toHaveCount(LOG.length);
    const search = page.getByLabel('Search by file name');
    await search.fill('HARBOUR');
    await expect(rows).toHaveCount(3);
    await expect(page.getByTestId('history-showing')).toHaveText('Showing 1 to 3 of 3');
    // One query for the finished word, not one for each letter.
    const sent = (await queries(page)).filter((q) => q.name !== undefined);
    expect(sent.map((q) => q.name)).toEqual(['HARBOUR']);

    await page.getByRole('button', { name: 'Clear search' }).click();
    await expect(search).toHaveValue('');
    await expect(search).toBeFocused();
    await expect(rows).toHaveCount(LOG.length);
    await expect(page.getByRole('button', { name: 'Clear search' })).toHaveCount(0);

    await search.fill('report');
    await expect(rows).toHaveCount(1);
    await search.press('Escape');
    await expect(rows).toHaveCount(LOG.length);
  });

  test('filter by result, in words, with "Any result" as the default', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    const result = page.getByLabel('Result', { exact: true });
    await expect(result).toHaveValue('');
    await expect(result.locator('option')).toHaveText(['Any result', 'High Trust', 'Uncertain', 'Low Trust', 'Inconclusive']);
    const rows = page.getByTestId('history-row');

    await result.selectOption({ label: 'Uncertain' });
    await expect(rows).toHaveCount(1);
    await expect(rows.first().getByTestId('history-result')).toContainText('Uncertain');

    await result.selectOption({ label: 'Low Trust' });
    await expect(page.getByTestId('history-empty')).toHaveText('No checks match these filters.');
    await page.getByRole('button', { name: 'Clear filters' }).click();
    await expect(rows).toHaveCount(LOG.length);
    await expect(result).toHaveValue('');
    await expect(page.getByLabel('Search by file name')).toBeFocused();
  });

  test('date range: both days included, sent as local midnights', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    const rows = page.getByTestId('history-row');
    await expect(rows).toHaveCount(LOG.length);
    await page.getByLabel('From').fill('2026-12-02');
    await expect(rows).toHaveCount(8);
    await page.getByLabel('To', { exact: true }).fill('2026-12-02');
    await expect(rows).toHaveCount(2);
    const last = (await queries(page)).at(-1) ?? {};
    const expected = await page.evaluate(() => [new Date(2026, 11, 2).toISOString(), new Date(2026, 11, 3).toISOString()]);
    expect([last.from, last.to]).toEqual(expected);

    await page.getByRole('button', { name: 'Clear filters' }).click();
    await expect(page.getByLabel('From')).toHaveValue('');
    await expect(rows).toHaveCount(LOG.length);

    // A preset fills both dates.
    await page.getByRole('button', { name: 'Last 7 days' }).click();
    const today = await page.evaluate(() => {
      const d = new Date();
      return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    });
    await expect(page.getByLabel('To', { exact: true })).toHaveValue(today);
    await expect(page.getByLabel('From')).not.toHaveValue('');
  });

  test('filters combine with the kind chips, and the empty sentence follows the chip', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    const rows = page.getByTestId('history-row');
    await page.getByRole('button', { name: 'Sign', exact: true }).click();
    await expect(rows).toHaveCount(2);
    await page.getByLabel('Search by file name').fill('harbour');
    await expect(rows).toHaveCount(1);
    const last = (await queries(page)).at(-1) ?? {};
    expect(last).toMatchObject({ actions: 'sign,watermark', name: 'harbour', offset: 0 });

    await page.getByLabel('Search by file name').fill('zebra');
    await expect(page.getByTestId('history-empty')).toHaveText('Nothing signed matches these filters.');
    await page.getByRole('button', { name: 'Clear filters' }).click();
    // The chip stays.
    await expect(rows).toHaveCount(2);
    await expect(page.getByRole('button', { name: 'Sign', exact: true })).toHaveAttribute('aria-pressed', 'true');
  });

  test('the filter row stays inside a narrow window', async ({ page }) => {
    await fakeBackend(page);
    await page.goto('/monitor');
    await expect(page.getByTestId('history-row')).toHaveCount(LOG.length);
    const wide = await page.evaluate(() => {
      const limit = document.documentElement.clientWidth + 1;
      return Array.from(document.querySelectorAll('[data-testid="history-filters"] *, [data-testid="history-pager"] *'))
        .filter((el) => el.getBoundingClientRect().right > limit)
        .map((el) => `${el.tagName}#${el.id}`);
    });
    expect(wide).toEqual([]);
  });
});

test.describe('Home, Recent checks', () => {
  const check = (i: number) => ({
    verificationId: `v${i}`, sourceType: 'file', contentType: 'image', overallTrust: 0.5,
    createdAt: `2026-12-03T10:0${i}:00Z`, fileName: `photo-${i}.jpg`, verdictBand: 'uncertain',
  });

  test('shows at most five, then a link to all history with checks selected', async ({ page }) => {
    await page.addInitScript((history) => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
      let n = 1;
      (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
        transformCallback: () => n++,
        unregisterCallback: () => {},
        convertFileSrc: (p: string) => p,
        metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
        invoke: async (cmd: string) => {
          // More than was asked for, to show the page itself holds to five.
          if (cmd === 'get_verification_history') return history;
          if (cmd === 'get_stats') return { totalAssets: 0, totalFingerprints: 0, totalVerifications: 8, c2paSignedCount: 0 };
          if (cmd === 'get_history_page') return { entries: [], total: 0 };
          throw new Error('not available');
        },
      };
    }, Array.from({ length: 8 }, (_, i) => check(i)));
    await page.goto('/');
    const recent = page.getByTestId('recent-checks');
    await expect(recent.locator('li')).toHaveCount(5);
    const link = recent.getByRole('link', { name: 'See all history' });
    await expect(link).toHaveAttribute('href', '/monitor?kind=check');

    await link.click();
    await expect(page.getByRole('button', { name: 'Check', exact: true })).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#activity-heading')).toBeFocused();
    await expect(page.getByTestId('history-empty')).toHaveText('No checks recorded yet.');
  });
});
