// SPDX-License-Identifier: AGPL-3.0-or-later

import { test, expect } from '@playwright/test';
import type { Locator, Page } from '@playwright/test';

/**
 * B5 document mode: a PDF on Verify, in bulk verify and on Protect.
 *
 * DOM assertions only. No screenshots, and no snapshot baselines.
 *
 * The result is injected through the dev-only `__juraSetVerifyResult` hook,
 * the same mocked-IPC pattern the card specs use. The backend contract (B5
 * part 1): every PDF carries `verdict.ceilingApplied === 'documentMode'`,
 * the band comes from Content Credentials only, and `c2paReadError` is a
 * ready-to-show string when the credentials could not be read.
 */

const SENTENCE =
  'This is a PDF, so Jura Trace checked its structure, its recorded history and any Content Credentials. ' +
  'The image checks did not run, and images inside the PDF were not examined.';
const CREDENTIALS_HELP_LINE = 'Content Credentials in PDF files: see Help for what this check covers.';
const READ_ERROR =
  'Content Credentials could not be read from this PDF, so this result cannot say whether it has any.';

function pdfResult(over: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    mode: 'standard',
    sourceType: 'file',
    contentType: 'document',
    overallTrust: 0.5,
    metadataFlags: [],
    elaResult: null,
    noiseResult: null,
    copyMoveResult: null,
    jpegGhostResult: null,
    segmentedElaResult: null,
    colourTemperatureResult: null,
    shadowConsistencyResult: null,
    spliceBoundaryResult: null,
    nprResult: null,
    dctAnalysisResult: null,
    fourierAnalysisResult: null,
    deepfakeResult: null,
    clipResult: null,
    exifAnalysis: null,
    c2paManifest: null,
    c2paValid: null,
    watermarkCheck: null,
    aiGenerator: null,
    inputQuality: null,
    contentTypeResult: null,
    filenameAnalysis: null,
    imageMetadata: null,
    detectorsRun: ['c2pa'],
    verdict: {
      band: 'inconclusive',
      score: 0.5,
      ceilingApplied: 'documentMode',
      bandBoundaries: { trusted: 0.7, uncertain: 0.4 },
    },
    pdfProvenance: {
      producer: 'Example PDF Library 15.0',
      creator: 'Example Writer',
      creationDate: 'D:20261201120000Z',
      modDate: null,
      pageCount: 4,
      hasDigitalSignature: true,
      hasIncrementalSaves: true,
      hasRedactionAnnotations: false,
      pdfVersion: '1.7',
      isPdfA: true,
      embeddedFontCount: 2,
      summary: 'Produced by: Example PDF Library 15.0. PDF/A archival compliance declared.',
    },
    ...over,
  };
}

async function onboarded(page: Page) {
  await page.addInitScript(() => {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
    localStorage.setItem('jura-verify-intro-dismissed', 'true');
  });
}

async function injectResult(page: Page, result: Record<string, unknown>) {
  await page.goto('/verify');
  await page.waitForSelector('h1');
  await page.waitForFunction(() => !!(window as any).__juraSetVerifyResult, { timeout: 5000 });
  await page.evaluate((r) => (window as any).__juraSetVerifyResult(r), result);
  await page.getByTestId('document-mode-headline').waitFor({ state: 'visible', timeout: 8000 });
}

/** Dispatch a drop of small files with these names on the element. */
async function dropFiles(target: Locator, names: string[]) {
  const dataTransfer = await target.page().evaluateHandle((names) => {
    const dt = new DataTransfer();
    for (const n of names) dt.items.add(new File(['x'], n));
    return dt;
  }, names);
  await target.dispatchEvent('drop', { dataTransfer });
}

test.describe('Verify, document mode', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test.beforeEach(async ({ page }) => {
    await onboarded(page);
  });

  test('shows the headline, the sentence and the band, and no score ring', async ({ page }) => {
    await injectResult(page, pdfResult());

    await expect(page.getByTestId('document-mode-headline')).toHaveText('Document mode');
    await expect(page.getByTestId('document-mode-sentence')).toHaveText(SENTENCE);
    await expect(page.getByTestId('document-mode-band')).toHaveText('Inconclusive');

    await expect(page.getByTestId('score-ring')).toHaveCount(0);
    await expect(page.getByText('What goes into this number?')).toHaveCount(0);
    await expect(page.getByText('Checks run')).toHaveCount(0);
  });

  test('hides the Integrity and AI cards, the on-demand tools and the image-only panels', async ({ page }) => {
    await injectResult(page, pdfResult());

    await expect(page.locator('#card-integrity')).toHaveCount(0);
    await expect(page.locator('#card-ai')).toHaveCount(0);
    await expect(page.locator('#card-integrity')).toHaveCount(0);
    await expect(page.locator('#card-ai')).toHaveCount(0);
    await expect(page.getByText('Further investigation')).toHaveCount(0);
    await expect(page.getByRole('button', { name: /Run neighbouring pixels|Run Shadow|Run Splice/ })).toHaveCount(0);
    // DES-012: the signal map is folded into the card headers; a PDF shows no check dots.
    await expect(page.getByTestId('card-check-dots')).toHaveCount(0);
    await expect(page.getByText('Library check')).toHaveCount(0);

    // The Content Credentials card stays, and opens by itself. Its header
    // claims no passes. File details is not shown: no EXIF check on a PDF.
    await expect(page.locator('#card-credentials-body')).toBeVisible();
    await expect(page.locator('#card-file-details')).toHaveCount(0);
    const header = page.locator('button[aria-controls="card-credentials-body"]');
    await expect(header).not.toContainText('passed');
    await expect(header).not.toContainText('Pass');
  });

  test('points to Help for Content Credentials and makes no conformance claim', async ({ page }) => {
    await injectResult(page, pdfResult());

    // A short line that links to Help. The account of what the conformance
    // listing covers lives there, not on the result.
    const note = page.getByTestId('pdf-credentials-help');
    await expect(note).toHaveText(CREDENTIALS_HELP_LINE);
    await expect(note.getByRole('link')).toHaveAttribute('href', '/help/verify#pdf-content-credentials');
    await expect(page.getByText(/Conformant|Conforming Products|That listing does not cover/)).toHaveCount(0);
  });

  test('the File details row shows what the PDF records about itself', async ({ page }) => {
    await injectResult(page, pdfResult());

    await expect(page.getByTestId('evidence-status-file')).toHaveText('Found');
    await expect(page.getByTestId('evidence-subline-file')).toHaveText(
      'Made with: Example Writer (producer: Example PDF Library 15.0). Created 1 December 2026. ' +
        'PDF version 1.7, 4 pages. ' +
        'The file states these details itself, and they are easy to change. Camera details do not apply to PDF files.',
    );
    // The row opens the card that lists the PDF's details.
    await page.getByTestId('evidence-row-file').click();
    const panel = page.getByTestId('pdf-provenance');
    await expect(panel).toBeVisible();
    // More than one saved section is a plain line, not an amber tag: Office
    // writes two in a single save.
    await expect(panel).toContainText(
      'This file has more than one saved section. Office and other tools often write more than one in a single save, so this alone says nothing about editing.',
    );
    await expect(page.getByText('Saved more than once')).toHaveCount(0);
  });

  test('the PDF details show the XMP record, redaction marks and signature coverage in neutral text', async ({ page }) => {
    const base = pdfResult().pdfProvenance as Record<string, unknown>;
    await injectResult(
      page,
      pdfResult({
        pdfProvenance: {
          ...base,
          modDate: "D:20261202093000+01'00'",
          title: 'Quarterly report',
          author: 'Test Author',
          xmp: {
            creatorTool: 'Example Writer',
            producer: 'Other PDF Editor 4.2',
            createDate: '2026-12-01T12:00:00Z',
            modifyDate: '2026-12-09T10:10:10Z',
            history: [{ action: 'saved', softwareAgent: 'Other PDF Editor 4.2', when: '2026-12-09T10:10:10Z' }],
          },
          hasRedactionAnnotations: true,
          redactionMarkCount: 2,
          signatures: [
            {
              isTimeStamp: false,
              signerName: 'Test Signer',
              signingTime: "D:20261203101500+01'00'",
              coveredUpTo: 3125,
              fileLen: 3699,
              coversWholeFile: false,
              laterSaves: 1,
            },
          ],
          emptySignatureFields: 1,
        },
      }),
    );

    const panel = page.getByTestId('pdf-provenance');
    await expect(page.getByTestId('pdf-group-names')).toContainText('Test Author');
    await expect(page.getByTestId('pdf-group-xmp')).toContainText(
      'The two places a PDF records its details disagree on the date it was last changed and the software that made it.',
    );
    await expect(page.getByTestId('pdf-group-history')).toContainText(
      'Saved with Other PDF Editor 4.2, 9 December 2026, 10:10:10 (UTC).',
    );
    await expect(page.getByTestId('pdf-group-redaction')).toContainText(
      '2 redaction marks not yet applied. The text under them may still be in the file.',
    );
    const signatures = page.getByTestId('pdf-group-signatures');
    await expect(signatures).toContainText(
      'This signature covers the file up to byte 3,125 of 3,699. 1 later save was added after signing.',
    );
    await expect(signatures).toContainText('1 signature box is empty. An empty box is not a signature.');
    await expect(signatures).toContainText(
      'Jura Trace does not check who the signer is or whether their certificate is trusted.',
    );
    // Display only: nothing in the PDF details is amber or red.
    await expect(panel.locator('[class*="amber"], [class*="cinnabar"]')).toHaveCount(0);
    // The band and the File details status do not move.
    await expect(page.getByTestId('document-mode-band')).toHaveText('Inconclusive');
    await expect(page.getByTestId('evidence-status-file')).toHaveText('Found');
  });

  test('the File details row says Could not be read when no document details came back', async ({ page }) => {
    await injectResult(page, pdfResult({ pdfProvenance: null }));

    await expect(page.getByTestId('evidence-status-file')).toHaveText('Could not be read');
    await expect(page.getByTestId('evidence-subline-file')).toContainText('Camera details do not apply to PDF files.');
  });

  test('the PDF panel words Producer as what the file states and says the signature is unchecked', async ({ page }) => {
    await injectResult(page, pdfResult());

    const panel = page.getByTestId('pdf-provenance');
    await expect(panel).toBeVisible();
    await expect(panel).toContainText('Producer, as the file states');
    await expect(panel).toContainText('Example PDF Library 15.0');
    await expect(panel).toContainText('Jura Trace has not checked this signature.');
    await expect(panel).not.toContainText('Digitally Signed');
    await expect(panel).not.toContainText('Origin metadata only');
    await expect(panel).not.toContainText(/compliance|compliant/i);
    await expect(panel).not.toContainText('Produced by:');
    await expect(page.getByTestId('pdf-scope-note')).not.toContainText(
      'Image manipulation detection is not available',
    );
  });

  test('shows the read error, and does not say the PDF has no credentials', async ({ page }) => {
    await injectResult(page, pdfResult({ c2paReadError: READ_ERROR }));

    await expect(page.getByTestId('c2pa-read-error')).toHaveText(READ_ERROR);
    await expect(page.getByText('No Content Credentials attached.')).toHaveCount(0);
    await expect(page.getByText('Not attached', { exact: true })).toHaveCount(0);
    await expect(page.getByText('Could not be read', { exact: true }).first()).toBeVisible();
    await expect(page.getByRole('img', { name: 'No Content Credentials attached' })).toHaveCount(0);
    await expect(page.getByRole('img', { name: 'Content Credentials could not be read' })).toHaveCount(1);
  });

  test('shows the band the backend set, e.g. Untrusted for AI declared', async ({ page }) => {
    await injectResult(
      page,
      pdfResult({
        verdict: { band: 'untrusted', score: 0.2, ceilingApplied: 'documentMode', bandBoundaries: { trusted: 0.7, uncertain: 0.4 } },
      }),
    );
    await expect(page.getByTestId('document-mode-band')).toHaveText('Low Trust');
    await expect(page.getByTestId('score-ring')).toHaveCount(0);
  });
});

test.describe('Verify, image results keep the score ring', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test('an image still shows the ring and no document mode', async ({ page }) => {
    await onboarded(page);
    await page.goto('/verify');
    await page.waitForSelector('h1');
    await page.waitForFunction(() => !!(window as any).__juraSetVerifyResult, { timeout: 5000 });
    await page.evaluate(
      (r) => (window as any).__juraSetVerifyResult(r),
      pdfResult({ contentType: 'image', pdfProvenance: null, verdict: null }),
    );
    await expect(page.getByTestId('score-ring')).toBeVisible();
    await expect(page.getByTestId('document-mode-headline')).toHaveCount(0);
    await expect(page.locator('#card-integrity')).toHaveCount(1);
    await expect(page.locator('#card-ai')).toHaveCount(1);
  });
});

test.describe('Bulk verify, document mode', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test('a PDF row shows the band and a Document mode tag, and no score', async ({ page }) => {
    await onboarded(page);
    await page.addInitScript(() => {
      sessionStorage.setItem(
        'jura-verify-batch-session',
        JSON.stringify({
          items: [
            {
              id: 'pdf-1', fileName: 'report.pdf', filePath: '/tmp/report.pdf', status: 'done',
              overallTrust: 0.5, documentMode: true, band: 'uncertain', error: null,
              startedAt: 1000, finishedAt: 2000,
            },
            {
              id: 'img-1', fileName: 'photo.jpg', filePath: '/tmp/photo.jpg', status: 'done',
              overallTrust: 0.82, error: null, startedAt: 1000, finishedAt: 2000,
            },
          ],
          mode: 'standard',
          savedAt: '2026-12-02T12:00:00.000Z',
        }),
      );
    });
    await page.goto('/verify');
    await page.waitForSelector('h1');
    await page.getByRole('tab', { name: 'Batch' }).click();

    const pdfRow = page.getByRole('button').filter({ hasText: 'report.pdf' });
    await expect(pdfRow.getByTestId('batch-document-mode-tag')).toHaveText('Document mode');
    await expect(pdfRow.getByTestId('batch-document-band')).toHaveText('Uncertain');
    await expect(pdfRow).not.toContainText('%');

    const imageRow = page.getByRole('button').filter({ hasText: 'photo.jpg' });
    await expect(imageRow).toContainText('82 out of 100');
    await expect(imageRow.getByTestId('batch-document-mode-tag')).toHaveCount(0);
  });

  test('the batch drop takes PDFs and refuses formats Jura Trace does not verify', async ({ page }) => {
    await onboarded(page);
    await page.goto('/verify');
    await page.waitForSelector('h1');
    await page.getByRole('tab', { name: 'Batch' }).click();
    const dropZone = page.getByRole('button').filter({ hasText: 'Drop multiple files to check' });
    await dropZone.waitFor();

    await dropFiles(dropZone, ['report.pdf', 'setup.exe']);

    await expect(page.getByText('report.pdf')).toBeVisible();
    await expect(page.getByText('setup.exe', { exact: true })).toHaveCount(0);
    const banner = page.getByTestId('error-banner');
    await expect(banner).toContainText('"setup.exe" is not a format Jura Trace can check.');
    await expect(banner).toContainText('MP4, MOV and M4A for Content Credentials only');
    await expect(banner).not.toContainText('Video and audio are not supported yet.');
    await expect(banner).not.toContainText('PDF are not supported');
  });
});

test.describe('Protect refuses PDFs', () => {
  test('dropping a PDF says Jura Trace protects images only', async ({ page }) => {
    await onboarded(page);
    await page.goto('/protect');
    await page.waitForSelector('h1');

    await dropFiles(page.getByRole('button', { name: 'Drop files here or click to browse and import files' }), ['report.pdf']);

    await expect(page.getByRole('alert').filter({ hasText: 'Jura Trace protects images only. You can still check this PDF on the Check page.' })).toBeVisible();
  });
});
