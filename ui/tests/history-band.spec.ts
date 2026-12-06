// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * History rows keep the file name and the band the result showed (schema
 * v11, W48-17 answers 2, 12 and 13). Home and Monitor read the stored band
 * and never work one out from the score; older rows show a neutral score.
 *
 * The Tauri backend is faked through `window.__TAURI_INTERNALS__`; any
 * command not listed rejects, which the app treats as "not available".
 */
import { test, expect, type Page } from '@playwright/test';

const HISTORY = [
  // A capped result: score 0.82 but the band shown was Uncertain.
  { verificationId: 'a', sourceType: 'file', contentType: 'image', overallTrust: 0.82, createdAt: '2026-12-03T10:15:00Z', fileName: 'harbour.jpg', verdictBand: 'uncertain' },
  { verificationId: 'b', sourceType: 'url', contentType: 'image', overallTrust: 0.31, createdAt: '2026-12-03T09:00:00Z', fileName: 'photo.png', verdictBand: 'untrusted' },
  { verificationId: 'c', sourceType: 'file', contentType: 'document', overallTrust: 0.9, createdAt: '2026-12-02T09:00:00Z', fileName: 'report.pdf', verdictBand: 'trusted' },
  // Made before v11: no name, no band.
  { verificationId: 'd', sourceType: 'file', contentType: 'image', overallTrust: 0.75, createdAt: '2026-11-01T09:00:00Z' },
];

const OVERVIEW = {
  protection: { totalAssets: 0, c2paSigned: 0, watermarked: 0, fingerprinted: 0, byContentType: {}, earliestAt: null, latestAt: null },
  trust: { total: 4, highCount: 1, mediumCount: 1, lowCount: 1, inconclusiveCount: 0, unbandedCount: 1, averageTrust: 0.7, latestAt: '2026-12-03T10:15:00Z' },
  recentActivity: [],
  activityDays: [],
};

async function fakeBackend(page: Page) {
  await page.addInitScript(([history, overview]) => {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
    let n = 1;
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      transformCallback: () => n++,
      unregisterCallback: () => {},
      convertFileSrc: (p: string) => p,
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      invoke: async (cmd: string) => {
        if (cmd === 'get_verification_history') return history;
        if (cmd === 'get_monitor_overview') return overview;
        if (cmd === 'get_stats') return { totalAssets: 0, totalFingerprints: 0, totalVerifications: 4, c2paSignedCount: 0 };
        throw new Error('not available');
      },
    };
  }, [HISTORY, OVERVIEW] as const);
}

test('Home shows each check by file name with the band its result showed', async ({ page }) => {
  await fakeBackend(page);
  await page.goto('/');
  const rows = page.getByTestId('recent-checks').locator('li');
  await expect(rows).toHaveCount(4);

  // The stored band, not one from the score: 0.82 shows as Uncertain.
  await expect(rows.nth(0)).toContainText('harbour.jpg');
  await expect(rows.nth(0).getByTestId('recent-band')).toHaveText('Uncertain');
  await expect(rows.nth(0)).toContainText('82 out of 100');

  await expect(rows.nth(1)).toContainText('photo.png');
  await expect(rows.nth(1)).toContainText('Image from a web address');
  await expect(rows.nth(1).getByTestId('recent-band')).toHaveText('Low Trust');

  // A PDF shows its band and no score.
  await expect(rows.nth(2).getByTestId('recent-band')).toHaveText('High Trust');
  await expect(rows.nth(2)).not.toContainText('out of 100');

  // An older check: kind of file and a neutral score, no band.
  await expect(rows.nth(3)).toContainText('Image');
  await expect(rows.nth(3).getByTestId('recent-band')).toHaveCount(0);
  await expect(rows.nth(3)).toContainText('75 out of 100');
});

test('Monitor counts by stored band and lists older checks apart', async ({ page }) => {
  await fakeBackend(page);
  await page.goto('/monitor');
  const summary = page.getByTestId('results-summary');
  await expect(summary).toContainText('4 checks: 1 High Trust, 1 Uncertain, 1 Low Trust.');
  await expect(summary).toContainText('1 check was made before Jura Trace kept the result band');
  await expect(page.getByText('No band kept (1)')).toBeAttached();
  await expect(page.getByText('Inconclusive (')).toHaveCount(0);
});

test('the identity strip shows the file size when the result has it', async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
  });
  await page.goto('/verify');
  await page.waitForFunction(() => !!(window as unknown as Record<string, unknown>).__juraSetVerifyResult);
  await page.evaluate(() => {
    (window as unknown as { __juraSetVerifyResult: (r: unknown) => void }).__juraSetVerifyResult({
      mode: 'standard', sourceType: 'file', contentType: 'image', overallTrust: 0.61, metadataFlags: [],
      verdict: { band: 'uncertain', score: 0.61, ceilingApplied: null, bandBoundaries: { trusted: 0.7, uncertain: 0.4 } },
      fileSizeBytes: 2411724, detectorsRun: [],
    });
  });
  await expect(page.getByTestId('identity-size')).toHaveText('2.3 MB');
});
