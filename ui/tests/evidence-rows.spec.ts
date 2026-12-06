// SPDX-License-Identifier: AGPL-3.0-or-later
//
// W48-17 P9: the four evidence rows at the top of a result. Each says what
// was found, in the status words of decision 4, and opens its card. The
// small ring carries the label "Combined signal score".

import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';

type R = Record<string, any>;

function result(patch: R = {}): R {
  return {
    mode: 'standard',
    sourceType: 'file',
    contentType: 'image',
    overallTrust: 0.61,
    metadataFlags: [],
    elaResult: { score: 0.1, suspicious: false, heatmapBase64: null },
    noiseResult: null,
    copyMoveResult: null,
    jpegGhostResult: null,
    segmentedElaResult: null,
    colourTemperatureResult: null,
    shadowConsistencyResult: null,
    spliceBoundaryResult: null,
    nprResult: null,
    deepfakeResult: {
      score: 0.1, suspicious: false, confidence: 'medium', verdictLevel: 'authentic', signals: [],
      summary: 'GBM detector summary', classifierScore: 0.1, classifierAvailable: true,
    },
    clipResult: null,
    exifAnalysis: null,
    c2paManifest: null,
    c2paValid: null,
    watermarkCheck: null,
    imageMetadata: null,
    detectorsRun: ['exif_anomaly', 'c2pa', 'ela', 'deepfake'],
    ...patch,
  };
}

async function show(page: Page, r: R) {
  await page.addInitScript(() => {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
  });
  await page.goto('/verify');
  await page.waitForSelector('h1');
  await page.waitForFunction(() => !!(window as any).__juraSetVerifyResult, { timeout: 5000 });
  await page.evaluate((x) => (window as any).__juraSetVerifyResult(x), r);
  await page.getByTestId('evidence-rows').waitFor({ timeout: 8000 });
}

test.describe('Evidence rows', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test('four rows in order, with status words and sub-lines', async ({ page }) => {
    await show(page, result());
    const rows = page.getByTestId('evidence-rows').locator('li');
    await expect(rows).toHaveCount(4);
    await expect(rows.nth(0)).toContainText('Content Credentials');
    await expect(rows.nth(1)).toContainText('Signs of editing');
    await expect(rows.nth(2)).toContainText('Signs of AI');
    await expect(rows.nth(3)).toContainText('File details');

    await expect(page.getByTestId('evidence-status-credentials')).toHaveText('Not found');
    await expect(page.getByTestId('evidence-subline-credentials')).toHaveText(
      'Most files have none. This tells you nothing either way.',
    );
    await expect(page.getByTestId('evidence-status-credentials')).not.toHaveClass(/amber|cinnabar/);
    await expect(page.getByTestId('evidence-status-editing')).toHaveText('Nothing flagged');
    await expect(page.getByTestId('evidence-subline-editing')).toHaveText(
      'Only 1 check ran (Quick). A Deep check runs 5 more.',
    );
    await expect(page.getByTestId('evidence-status-ai')).toHaveText('Nothing flagged');
    await expect(page.getByTestId('evidence-subline-ai')).toHaveText('The AI check: looks like a camera photo.');
    await expect(page.getByTestId('evidence-status-file')).toHaveText('Not checked');
  });

  test('an unlisted signer is amber with Signature valid (#305)', async ({ page }) => {
    await show(page, result({
      c2paValid: true,
      c2paManifest: { title: 'a.jpg', claimGenerator: 'x', assertions: [], isValid: true, trustSource: 'none' },
    }));
    const st = page.getByTestId('evidence-status-credentials');
    await expect(st).toHaveText('Signature valid');
    await expect(st).toHaveClass(/amber/);

  });

  test('own install is lapis (#305)', async ({ page }) => {
    await show(page, result({
      c2paValid: true,
      c2paManifest: { title: 'a.jpg', claimGenerator: 'x', assertions: [], isValid: true, trustSource: 'none', signedByThisInstall: true },
    }));
    const st = page.getByTestId('evidence-status-credentials');
    await expect(st).toHaveText('Signature valid');
    await expect(st).toHaveClass(/lapis/);
    await expect(page.getByTestId('evidence-subline-credentials')).toContainText('Signed on this computer by Jura Trace.');
  });

  test('a failed signature is the only cinnabar row', async ({ page }) => {
    await show(page, result({ c2paValid: false }));
    const st = page.getByTestId('evidence-status-credentials');
    await expect(st).toHaveText('Signature failed');
    await expect(st).toHaveClass(/cinnabar/);
  });

  test('a flagged editing check reads Flagged in amber', async ({ page }) => {
    await show(page, result({ elaResult: { score: 0.9, suspicious: true, heatmapBase64: null } }));
    const st = page.getByTestId('evidence-status-editing');
    await expect(st).toHaveText('Flagged');
    await expect(st).toHaveClass(/amber/);
    await expect(page.getByTestId('evidence-subline-editing')).toHaveText(
      '1 of 1 checks found an area that differs from the rest.',
    );
  });

  test('a row opens its card', async ({ page }) => {
    await show(page, result());
    await page.getByTestId('evidence-row-ai').click();
    await expect(page.locator('#card-ai-body')).toBeVisible();
    await page.getByTestId('evidence-row-credentials').click();
    await expect(page.locator('#card-credentials-body')).toBeVisible();
    await page.getByTestId('evidence-row-file').click();
    await expect(page.locator('#card-file-details-body')).toBeVisible();
    await page.getByTestId('evidence-row-editing').click();
    await expect(page.locator('#card-integrity-body')).toBeVisible();
  });

  test('rows are buttons in reading order and move focus to the card', async ({ page }) => {
    await show(page, result());
    const ids = await page.locator('[data-testid^="evidence-row-"]').evaluateAll((els) =>
      els.map((e) => `${e.tagName}:${e.getAttribute('data-testid')}`),
    );
    expect(ids).toEqual([
      'BUTTON:evidence-row-credentials',
      'BUTTON:evidence-row-editing',
      'BUTTON:evidence-row-ai',
      'BUTTON:evidence-row-file',
    ]);
    await page.getByTestId('evidence-row-ai').focus();
    await page.keyboard.press('Enter');
    await expect(page.locator('button[aria-controls="card-ai-body"]')).toBeFocused();
  });

  test('the ring is small and labelled', async ({ page }) => {
    await show(page, result());
    const ring = page.getByTestId('score-ring');
    await expect(ring).toHaveAttribute('aria-label', /^Combined signal score 61 out of 100\./);
    const box = await ring.boundingBox();
    expect(Math.round(box!.width)).toBe(64);
    await expect(page.getByTestId('score-block')).toContainText('Combined signal score');
    await expect(page.getByTestId('score-out-of')).toHaveText('61 out of 100');
    await expect(page.getByRole('link', { name: 'What goes into this number?' })).toHaveAttribute(
      'href',
      '/help/methodology#scoring-formula',
    );
  });
});
