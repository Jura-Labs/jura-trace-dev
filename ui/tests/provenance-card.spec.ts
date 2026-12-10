// SPDX-License-Identifier: AGPL-3.0-or-later

import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';

/**
 * Provenance card regression suite.
 *
 * Counterpart to integrity-card.spec.ts and ai-card.spec.ts.  The
 * "Does the provenance hold?" card is multi-section rather than
 * row-based — Filename Analysis, EXIF Metadata Analysis, and
 * Content Credentials each carry bespoke chrome — so this suite
 * targets the per-section contract rather than a single row pattern.
 *
 * Coverage:
 *   - card header pass/concern derivation
 *   - Filename Analysis pattern badge + confidence chip
 *   - EXIF: camera authenticity badge gating, no-anomalies branch,
 *     findings list with severity tags, "Show N more" accordion
 *   - C2PA: valid/invalid/missing manifest visual contract
 *   - visual regression baselines
 */

interface MockVerificationResult {
  mode: string;
  sourceType: string;
  contentType: string;
  overallTrust: number;
  metadataFlags: string[];
  elaResult: any;
  noiseResult: any;
  copyMoveResult: any;
  jpegGhostResult: any;
  segmentedElaResult: any;
  colourTemperatureResult: any;
  shadowConsistencyResult: any;
  spliceBoundaryResult: any;
  nprResult: any;
  dctAnalysisResult: any;
  fourierAnalysisResult: any;
  deepfakeResult: any;
  clipResult: any;
  exifAnalysis: any;
  c2paManifest: any;
  c2paValid: boolean | null;
  watermarkCheck: any;
  videoDeepfakeResult: any;
  videoFramesResult: any;
  transcriptionResult: any;
  aiGenerator: any;
  inputQuality: any;
  contentTypeResult: any;
  filenameAnalysis: any;
  imageMetadata: any;
  detectorsRun: string[];
  [key: string]: any;
}

function baseResult(): MockVerificationResult {
  return {
    mode: 'standard',
    sourceType: 'file',
    contentType: 'image',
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
    videoDeepfakeResult: null,
    videoFramesResult: null,
    transcriptionResult: null,
    aiGenerator: null,
    inputQuality: null,
    contentTypeResult: null,
    filenameAnalysis: null,
    imageMetadata: null,
    detectorsRun: [],
  };
}

interface ExifFinding {
  checkId: string;
  title: string;
  description: string;
  severity: 'critical' | 'high' | 'medium' | 'low';
  category?: string;
}

function exifAnalysisFixture(opts: {
  findings?: ExifFinding[];
  cameraAuthenticityBonus?: number;
  fieldsPopulated?: number;
  fieldsTotal?: number;
  trustScore?: number;
} = {}): any {
  return {
    findings: opts.findings ?? [],
    fieldsPopulated: opts.fieldsPopulated ?? 12,
    fieldsTotal: opts.fieldsTotal ?? 24,
    trustScore: opts.trustScore ?? 0.85,
    cameraAuthenticityBonus: opts.cameraAuthenticityBonus ?? 0,
  };
}

// ──────────────────────────────────────────────────────────────────
// Page injection helper
// ──────────────────────────────────────────────────────────────────

// W48-17 P9: the old provenance card is now two cards, Content
// Credentials and File details. Open the one the test reads.
async function injectAndOpenProvenanceCard(
  page: Page,
  result: MockVerificationResult,
  card: 'credentials' | 'file-details' = 'credentials',
): Promise<void> {
  await page.goto('/verify');
  await page.waitForSelector('h1');
  await page.waitForFunction(() => !!(window as any).__juraSetVerifyResult, {
    timeout: 5000,
  });

  await page.evaluate((r) => {
    (window as any).__juraSetVerifyResult(r);
  }, result);

  const cardButton = page.locator(`button[aria-controls="card-${card}-body"]`);
  await cardButton.waitFor({ state: 'visible', timeout: 8000 });
  const expanded = await cardButton.getAttribute('aria-expanded');
  if (expanded !== 'true') {
    await cardButton.click();
  }
  await page.waitForSelector(`#card-${card}-body`, { timeout: 5000 });
}

// ──────────────────────────────────────────────────────────────────
// Reliance note (JTV-208). Lives in the verdict card, not the
// provenance card, but reuses this file's result fixture.
// ──────────────────────────────────────────────────────────────────

test.describe('Verdict card — reliance note', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test('shows with every result, even after the old first-run card was dismissed', async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
      localStorage.setItem('jura-verify-intro-dismissed', 'true');
    });
    await injectAndOpenProvenanceCard(page, baseResult());

    const note = page.getByRole('note').filter({ hasText: 'a second opinion, not a verdict' });
    await expect(note).toHaveCount(1);
    await expect(note).toBeVisible();
    await expect(page.getByRole('button', { name: 'Dismiss this note' })).toHaveCount(0);
  });
});

// ──────────────────────────────────────────────────────────────────
// Verification Record export (v1.2.0 B3). The signing is in Rust and is
// tested there, against openssl. What this suite can see is the browser
// build, where there is no key: the button must say the record was not
// made and why, and must never report a save that did not happen.
// ──────────────────────────────────────────────────────────────────

test.describe('Actions footer — Verification Record', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test('outside the desktop app, the button says no record was made', async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
    });
    await injectAndOpenProvenanceCard(page, baseResult());

    // DES-017: the exports sit under one "Save evidence" button.
    await page.getByRole('button', { name: 'Save evidence' }).click();
    await page.getByRole('button', { name: /^Signed record/ }).click();

    const alert = page.getByRole('alert').filter({ hasText: 'The Examination Record was not made.' });
    await expect(alert).toBeVisible();
    await expect(alert).toContainText('only be signed in the desktop application');
    await expect(page.getByText('Verification Record saved.')).toHaveCount(0);
  });
});

// ──────────────────────────────────────────────────────────────────
// Card header
// ──────────────────────────────────────────────────────────────────

test.describe('Provenance card — header', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
    });
  });

  test('Nothing flagged when camera data is present and c2paValid (DES-004)', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.95, cameraAuthenticityBonus: 0.85 });
    r.c2paValid = true;
    (r as any).c2paManifest = {
      title: 'photo.jpg',
      claimGenerator: 'c2pa-rs',
      assertions: [],
      isValid: true,
      validAtSigning: false,
      validationChecks: [{ code: 'signingCredential.trusted', outcome: 'success' }],
      trustSource: 'c2pa-trust-list',
    };
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const status = page.getByTestId('file-details-card-status');
    await expect(status).toHaveText('Nothing flagged');
    // VER-027: no fixed "of 2" count.
    const header = page.locator('button[aria-controls="card-file-details-body"]');
    await expect(header).not.toContainText('of 2');
  });

  test('Inconclusive, never green, when there is no camera data (DES-001)', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.95 });
    r.c2paValid = true;
    (r as any).c2paManifest = {
      title: 'photo.jpg',
      claimGenerator: 'c2pa-rs',
      assertions: [],
      isValid: true,
      validAtSigning: false,
      validationChecks: [{ code: 'signingCredential.trusted', outcome: 'success' }],
      trustSource: 'c2pa-trust-list',
    };
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const status = page.getByTestId('file-details-card-status');
    await expect(status).toHaveText('Inconclusive');
    await expect(status).not.toHaveClass(/malachite/);
  });

  test('with no credentials, counts one check, not two (A9)', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.95 });
    r.c2paValid = null;
    await injectAndOpenProvenanceCard(page, r, 'file-details');
    const header = page.locator('button[aria-controls="card-file-details-body"]');
    await expect(page.getByTestId('file-details-card-status')).toHaveText('Inconclusive');
    await expect(header).not.toContainText('2 of 2 passed');
  });

  test('says revocation was not checked, without a warning colour', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.95 });
    r.c2paValid = true;
    await injectAndOpenProvenanceCard(page, r);
    const line = page.getByTestId('revocation-status');
    await expect(line).toHaveText(
      'Revocation: not checked. Jura Trace never contacts certificate authorities, in either network mode.'
    );
    await expect(line).not.toHaveClass(/cinnabar|amber/);
  });

  test('says when the trust list was fetched', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.95 });
    r.c2paValid = true;
    (r as any).provenance = {
      engineVersion: '1.3.0',
      modelHashes: {},
      verificationMode: 'standard',
      timestampUtc: '2026-12-01T00:00:00Z',
      trustListFetched: '2026-12-01',
    };
    await injectAndOpenProvenanceCard(page, r);
    await expect(page.getByTestId('trust-list-fetched')).toContainText('fetched 1 December 2026');
  });

  test('says the signer is on the older Interim Trust List', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.95 });
    r.c2paValid = true;
    (r as any).c2paManifest = {
      title: 'reference.png',
      claimGenerator: 'c2pa-rs',
      assertions: [],
      isValid: true,
      validAtSigning: false,
      validationChecks: [{ code: 'signingCredential.trusted', outcome: 'success' }],
      trustSource: 'interim-trust-list',
    };
    await injectAndOpenProvenanceCard(page, r);
    await expect(page.getByTestId('trust-source')).toHaveText(
      'Signed with a certificate on the older Interim Trust List, which closed in January 2026.'
    );
  });

  const strippedBlock = (probablyStripped: boolean) => ({
    state: 'none' as const,
    signer: null,
    remoteUrl: null,
    readError: null,
    ingredients: null,
    aiDeclared: false,
    probablyStripped,
    summary: 'This file carries no Content Credentials.',
  });

  test('a high score on a stripped JPEG says it looks like a shared copy (A5)', async ({ page }) => {
    const r = baseResult();
    r.overallTrust = 0.85;
    r.detectorsRun = ['exif_anomaly', 'c2pa', 'ela', 'deepfake'];
    r.exifAnalysis = { ...exifAnalysisFixture({ findings: [], trustScore: 0.7 }), hasExif: false };
    r.credentials = strippedBlock(true);
    await injectAndOpenProvenanceCard(page, r);
    const note = page.getByTestId('shared-copy-note');
    await expect(note).toContainText('This looks like a shared copy.');
    await expect(note).toContainText('ask the sender for the original file');
    await expect(page.getByTestId('shared-copy-row-note')).toContainText('This looks like a shared copy.');
  });

  test('a stripped JPEG with a low score still asks for the original file (A5 follow-up)', async ({ page }) => {
    const r = baseResult();
    r.overallTrust = 0.3;
    r.exifAnalysis = { ...exifAnalysisFixture({ findings: [], trustScore: 0.4 }), hasExif: false };
    r.credentials = strippedBlock(true);
    await injectAndOpenProvenanceCard(page, r);
    await expect(page.getByTestId('shared-copy-note')).toHaveCount(0);
    const note = page.getByTestId('shared-copy-row-note');
    await expect(note).toContainText('This looks like a shared copy.');
    await expect(note).toContainText('or for the photo sent as a document');
  });

  test('a credential read error is not announced as "Not attached"', async ({ page }) => {
    const r = baseResult();
    r.c2paValid = null;
    (r as any).c2paReadError = 'The Content Credentials in this file could not be read.';
    await injectAndOpenProvenanceCard(page, r);
    await expect(page.locator('[aria-label^="Content Credentials: Could not be read."]')).toHaveCount(1);
    await expect(page.locator('[aria-label^="Content Credentials: Not attached."]')).toHaveCount(0);
  });

  test('an interim credential time-stamped after the freeze says so, in amber (B7)', async ({ page }) => {
    const r = baseResult();
    r.c2paValid = true;
    (r as any).c2paManifest = {
      title: 'photo.jpg',
      claimGenerator: 'c2pa-rs',
      assertions: [],
      isValid: true,
      validAtSigning: false,
      validationChecks: [{ code: 'signingCredential.trusted', outcome: 'pass' }],
      trustSource: 'interim-trust-list',
      signedAfterInterimFreeze: true,
    };
    await injectAndOpenProvenanceCard(page, r);
    const line = page.getByTestId('c2pa-interim-freeze');
    await expect(line).toHaveText(
      'Signed after the Interim Trust List was frozen (1 January 2026); the CAI keeps interim certificates valid for older content and asks readers to show them apart.'
    );
    await expect(line).toHaveClass(/text-amber-dark/);
  });

  test('no interim freeze line without the flag (B7)', async ({ page }) => {
    const r = baseResult();
    r.c2paValid = true;
    (r as any).c2paManifest = {
      title: 'photo.jpg',
      claimGenerator: 'c2pa-rs',
      assertions: [],
      isValid: true,
      validAtSigning: false,
      validationChecks: [{ code: 'signingCredential.trusted', outcome: 'pass' }],
      trustSource: 'interim-trust-list',
    };
    await injectAndOpenProvenanceCard(page, r);
    await expect(page.getByTestId('c2pa-interim-freeze')).toHaveCount(0);
  });

  test('a shared copy with no EXIF still shows its JPEG quality (A6)', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = { ...exifAnalysisFixture({ findings: [], trustScore: 0.7 }), hasExif: false };
    (r as any).imageMetadata = null;
    r.inputQuality = { jpegTableQuality: 72 };
    await injectAndOpenProvenanceCard(page, r, 'file-details');
    await expect(page.getByTestId('jpeg-quality')).toHaveText('about 72 out of 100');
    // The figure is explained, and a file with no camera details gets a
    // sentence, a neutral row and no warning tint (W48-17).
    await expect(page.getByTestId('jpeg-quality-note')).toContainText('Moderately compressed');
    await expect(page.getByTestId('no-camera-details')).toContainText('no camera details');
  });

  test('no shared-copy note for a PNG or other format with no EXIF (Paul, 5 Dec)', async ({ page }) => {
    const r = baseResult();
    r.overallTrust = 0.85;
    r.detectorsRun = ['exif_anomaly', 'c2pa', 'ela', 'deepfake'];
    r.exifAnalysis = { ...exifAnalysisFixture({ findings: [], trustScore: 0.7 }), hasExif: false };
    r.credentials = strippedBlock(false);
    await injectAndOpenProvenanceCard(page, r);
    await expect(page.getByText('No camera or credential evidence.')).toBeVisible();
    await expect(page.getByTestId('shared-copy-note')).toHaveCount(0);
    await expect(page.getByTestId('shared-copy-row-note')).toHaveCount(0);
  });

  test('no shared-copy note when the file has EXIF (A5)', async ({ page }) => {
    const r = baseResult();
    r.overallTrust = 0.85;
    r.detectorsRun = ['exif_anomaly', 'c2pa', 'ela', 'deepfake'];
    r.exifAnalysis = { ...exifAnalysisFixture({ findings: [], trustScore: 0.95 }), hasExif: true };
    await injectAndOpenProvenanceCard(page, r);
    await expect(page.getByText('No camera or credential evidence.')).toBeVisible();
    await expect(page.getByTestId('shared-copy-note')).toHaveCount(0);
  });

  test('a signer on no trust list gets no green seal and no "Issued by" (A1)', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.95 });
    r.c2paValid = true;
    (r as any).c2paManifest = {
      title: 'photo.jpg',
      claimGenerator: 'c2pa-rs',
      signedBy: 'Example Newsroom',
      assertions: [],
      isValid: true,
      validAtSigning: false,
      validationChecks: [{ code: 'signingCredential.untrusted', outcome: 'informational' }],
      trustSource: 'none',
    };
    await injectAndOpenProvenanceCard(page, r);
    const section = page.locator('#section-c2pa');
    await expect(page.getByTestId('c2pa-untrusted-signer')).toHaveText(
      'Content Credentials present; the signer is not on a trust list, so who signed cannot be confirmed.'
    );
    await expect(section).toContainText('Name in the certificate: Example Newsroom.');
    await expect(section).not.toContainText('Issued by');
    await expect(section.getByRole('img').first()).not.toHaveAttribute('aria-label', /verified/);
  });

  test('a signer trusted by neither list gets the amber state, not green (Paul, 5 Dec)', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.95 });
    r.c2paValid = true;
    (r as any).c2paManifest = {
      title: 'photo.jpg',
      claimGenerator: 'c2pa-rs',
      signedBy: 'Example Newsroom',
      assertions: [],
      isValid: true,
      validAtSigning: false,
      validationChecks: [{ code: 'signingCredential.trusted', outcome: 'success' }],
      trustSource: 'other',
    };
    await injectAndOpenProvenanceCard(page, r);
    const section = page.locator('#section-c2pa');
    await expect(page.getByTestId('c2pa-untrusted-signer')).toHaveText(
      'Content Credentials present; Jura Trace could not match the signing certificate to the C2PA or Interim trust list, so who signed cannot be confirmed and it does not count as evidence.'
    );
    await expect(section).not.toContainText('Issued by');
    await expect(section.getByRole('img').first()).not.toHaveAttribute('aria-label', /trust list$/);
  });

  test("a credential made by this install gets its own label (F1)", async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.95 });
    r.c2paValid = true;
    (r as any).c2paManifest = {
      title: 'photo.jpg',
      claimGenerator: 'Jura Trace',
      signedBy: 'Jura Trace Local CA',
      assertions: [],
      isValid: true,
      validAtSigning: false,
      validationChecks: [{ code: 'signingCredential.untrusted', outcome: 'informational' }],
      trustSource: 'none',
      signedByThisInstall: true,
    };
    await injectAndOpenProvenanceCard(page, r);
    const section = page.locator('#section-c2pa');
    await expect(page.getByTestId('c2pa-own-install')).toContainText(
      'Signed on this computer by Jura Trace.'
    );
    await expect(page.getByTestId('c2pa-untrusted-signer')).toHaveCount(0);
    await expect(section).not.toContainText('Issued by');
    await expect(section.getByRole('img').first()).toHaveAttribute(
      'aria-label',
      /signed on this computer by Jura Trace/
    );
  });

  test('credentials kept online and not read without Enhanced mode show a warning (C3)', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.9 });
    r.c2paValid = null;
    (r as any).c2paRemoteManifestUrl = 'https://example.org/m.c2pa';
    (r as any).c2paReadError = 'This file points to Content Credentials stored online.';
    (r as any).credentials = {
      state: 'remoteNotFetched',
      signer: null,
      remoteUrl: 'https://example.org/m.c2pa',
      readError: 'This file points to Content Credentials stored online.',
      ingredients: null,
      aiDeclared: false,
      probablyStripped: false,
      summary:
        'This file points to Content Credentials stored online. Jura Trace fetches them only in Enhanced mode, which is off.',
    };
    await injectAndOpenProvenanceCard(page, r);
    const remote = page.getByTestId('c2pa-remote');
    await expect(remote).toContainText('fetches them only in Enhanced mode');
    await expect(remote.getByRole('link', { name: 'Open Network Access in Settings' })).toHaveAttribute(
      'href',
      '/settings'
    );
    await expect(page.getByTestId('remote-credentials-warning')).toContainText('Enhanced mode is off');
    await expect(page.locator('#section-c2pa')).not.toContainText('No Content Credentials attached');
  });

  test('credentials fetched online in Enhanced mode are shown, not reported as unread (C3)', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [], trustScore: 0.9 });
    r.c2paValid = null;
    (r as any).c2paRemoteManifestUrl = 'https://example.org/m.c2pa';
    (r as any).c2paReadError = "This file's Content Credentials are stored online.";
    (r as any).credentials = {
      state: 'valid',
      signer: 'trustListed',
      remoteUrl: 'https://example.org/m.c2pa',
      readError: "This file's Content Credentials are stored online.",
      ingredients: { count: 0, notValid: 0 },
      aiDeclared: false,
      probablyStripped: false,
      summary:
        'This file carries Content Credentials that pass validation, from a signer on the C2PA trust list. They are kept online and were fetched because Enhanced mode is on. In this version they are shown but do not count towards the score.',
    };
    await injectAndOpenProvenanceCard(page, r);
    await expect(page.getByTestId('c2pa-remote')).toContainText('shown but do not count towards the score');
    await expect(page.getByTestId('remote-credentials-warning')).toHaveCount(0);
    const card = page.locator('#card-credentials');
    await expect(card).not.toContainText('could not be read');
    await expect(card).not.toContainText('Could not be read');
  });

  test('the analysis engine note replaces the generic partial-check text (A13)', async ({ page }) => {
    const r = baseResult();
    r.mode = 'deep';
    r.detectorsRun = ['exif_anomaly', 'c2pa'];
    r.failedDetectors = ['ela', 'deepfake'];
    (r as any).analysisEngineNote =
      'The analysis engine did not answer, so none of its checks ran, the AI checks included.';
    await injectAndOpenProvenanceCard(page, r);
    await expect(page.getByTestId('analysis-engine-note')).toHaveText(
      'The analysis engine did not answer, so none of its checks ran, the AI checks included.'
    );
  });

  test('Flagged when EXIF has high-severity finding', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({
      findings: [
        {
          checkId: 'metadata_stripped',
          title: 'Metadata stripped',
          description: 'No EXIF data present',
          severity: 'high',
        },
      ],
      trustScore: 0.4,
    });
    r.c2paValid = true;
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const header = page.locator('button[aria-controls="card-file-details-body"]');
    await expect(page.getByTestId('file-details-card-status')).toHaveText('Flagged');
  });
});

// ──────────────────────────────────────────────────────────────────
// EXIF section
// ──────────────────────────────────────────────────────────────────

test.describe('Provenance card — EXIF section', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
    });
  });

  test('renders fields-populated chip from exifAnalysis', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({
      fieldsPopulated: 18,
      fieldsTotal: 24,
    });
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const cardBody = page.locator('#card-file-details-body');
    await expect(cardBody.getByText('18 of 24 common camera fields filled in')).toBeVisible();
  });

  test('a plain sentence when the findings list is empty', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [] });
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    await expect(
      page.locator('#card-file-details-body').getByText(/Nothing out of place in the camera details/),
    ).toBeVisible();
  });

  test('camera-authenticity badge renders when bonus > 0.5', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({
      cameraAuthenticityBonus: 0.85,
      findings: [],
    });
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const cardBody = page.locator('#card-file-details-body');
    await expect(
      cardBody.getByText("Camera maker's note present and consistent with the camera make"),
    ).toBeVisible();
    // Provenance review A3: no "Authentic" pill and no "verified".
    await expect(cardBody.getByText('Authentic', { exact: true })).toHaveCount(0);
    await expect(cardBody.getByText(/MakerNote signature verified/)).toHaveCount(0);
    // Confidence percentage rendered
    await expect(cardBody.getByText(/Confidence: 85 out of 100/)).toBeVisible();
  });

  test('camera-authenticity badge NOT rendered when bonus <= 0.5', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({
      cameraAuthenticityBonus: 0.3,
      findings: [],
    });
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    await expect(
      page.locator('#card-file-details-body').getByText(
        "Camera maker's note present and consistent with the camera make",
      ),
    ).toHaveCount(0);
  });

  test('findings list renders a plain word, the title and the description', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({
      findings: [
        {
          checkId: 'check1',
          title: 'Software field present',
          description: 'Editing software detected in EXIF',
          severity: 'high',
        },
        {
          checkId: 'check2',
          title: 'Timestamp anomaly',
          description: 'DateTime fields inconsistent',
          severity: 'medium',
        },
      ],
    });
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const cardBody = page.locator('#card-file-details-body');
    await expect(cardBody.getByText('Does not fit:')).toBeVisible();
    await expect(cardBody.getByText('Software field present')).toBeVisible();
    await expect(cardBody.getByText('Worth a look:')).toBeVisible();
    await expect(cardBody.getByText('Timestamp anomaly')).toBeVisible();
    await expect(cardBody.getByText(/\[(HIGH|MEDIUM)\]/)).toHaveCount(0);
  });

  test('"Show N more findings" accordion appears when >5 findings', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({
      findings: Array.from({ length: 8 }, (_, i) => ({
        checkId: `check_${i}`,
        title: `Finding ${i}`,
        description: `Description ${i}`,
        severity: 'medium' as const,
      })),
    });
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const cardBody = page.locator('#card-file-details-body');
    // First 5 are visible.
    await expect(cardBody.getByText('Finding 0')).toBeVisible();
    await expect(cardBody.getByText('Finding 4')).toBeVisible();
    // The expand summary should appear with "Show 3 more findings".
    const summary = cardBody.getByText(/Show 3 more findings/);
    await expect(summary).toBeVisible();
    // Findings 5-7 should NOT be visible until clicked.  Accordion is
    // collapsed by default — children of <details> are visually hidden
    // but technically present in DOM, so check via :visible.
    await expect(cardBody.getByText('Finding 7')).not.toBeVisible();
    // Click to expand.
    await summary.click();
    await expect(cardBody.getByText('Finding 7')).toBeVisible();
  });

  test('a plain sentence when exifAnalysis is null', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = null;
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    await expect(
      page.locator('#card-file-details-body').getByText(
        /Jura Trace did not read camera details from this file/,
      ),
    ).toBeVisible();
  });
});

// ──────────────────────────────────────────────────────────────────
// Filename analysis section
// ──────────────────────────────────────────────────────────────────

test.describe('Provenance card — Filename Analysis', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
    });
  });

  test('camera pattern renders with malachite-tinted badge and no confidence figure', async ({ page }) => {
    const r = baseResult();
    r.filenameAnalysis = {
      pattern: 'camera',
      confidence: 0.92,
      matchedPattern: 'IMG_\\d{4}\\.JPG',
      summary: 'Filename matches camera default naming pattern.',
    };
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const cardBody = page.locator('#card-file-details-body');
    await expect(cardBody.getByText('File name', { exact: true })).toBeVisible();
    const badge = cardBody.getByText('Camera-style name', { exact: true });
    await expect(badge).toBeVisible();
    await expect(badge).toHaveClass(/text-malachite/);
    await expect(page.getByTestId('file-name-line')).toContainText(
      'The file name matches camera default naming pattern. A file name is easy to change',
    );
    // A pattern match is not a measurement, so no percentage is shown.
    await expect(cardBody.getByText(/% confidence/)).toHaveCount(0);
  });

  test('ai_generated pattern renders with amber-tinted badge', async ({ page }) => {
    const r = baseResult();
    r.filenameAnalysis = {
      pattern: 'ai_generated',
      confidence: 0.88,
      matchedPattern: 'midjourney_.*',
      summary: 'Filename matches a known AI generator naming pattern.',
    };
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const cardBody = page.locator('#card-file-details-body');
    const badge = cardBody.getByText('Names an AI tool', { exact: true });
    await expect(badge).toBeVisible();
    await expect(badge).toHaveClass(/text-amber/);
  });

  test('a UUID file name gets a grey "Random name" badge, not amber (A9)', async ({ page }) => {
    const r = baseResult();
    r.filenameAnalysis = {
      pattern: 'random_name',
      confidence: 0.75,
      matchedPattern: 'UUID or hash file name',
      summary: 'The file name is a random or hash string.',
    };
    await injectAndOpenProvenanceCard(page, r, 'file-details');
    const badge = page.locator('#card-file-details-body').getByText('Random name', { exact: true });
    await expect(badge).toBeVisible();
    await expect(badge).not.toHaveClass(/amber/);
  });

  test('what the name matched is shown in words', async ({ page }) => {
    const r = baseResult();
    r.filenameAnalysis = {
      pattern: 'camera',
      confidence: 0.8,
      matchedPattern: 'Canon IMG_NNNN',
      summary: 'Filename matches the Canon IMG_NNNN camera naming convention.',
    };
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    await expect(
      page.locator('#card-file-details-body').getByText('Matched: Canon IMG_NNNN'),
    ).toBeVisible();
  });

  test('a name that matches nothing gets a sentence, not an "unknown" pill', async ({ page }) => {
    const r = baseResult();
    r.filenameAnalysis = {
      pattern: 'unknown',
      confidence: 0,
      matchedPattern: null,
      summary: 'Filename does not match any known provenance pattern.',
    };
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const cardBody = page.locator('#card-file-details-body');
    await expect(page.getByTestId('file-name-line')).toHaveText(
      'The file name does not follow a pattern Jura Trace knows. That is common and tells you nothing either way.',
    );
    await expect(page.getByTestId('file-name-chip')).toHaveCount(0);
    await expect(cardBody.getByText(/0% confidence|provenance pattern/)).toHaveCount(0);
  });
});

// ──────────────────────────────────────────────────────────────────
// Camera details, location and missing details (W48-17, 9 Dec 2026)
// ──────────────────────────────────────────────────────────────────

test.describe('File details card: camera details and location', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
    });
  });

  test('a shared JPEG with no camera details reads Inconclusive, with the engine sentence and no warning tag', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = {
      ...exifAnalysisFixture({
        findings: [
          {
            checkId: 'no_exif_data',
            title: 'No EXIF metadata',
            description: 'This file has no EXIF metadata. It is common for shared copies.',
            severity: 'high',
          },
        ],
        trustScore: 0.7,
        fieldsPopulated: 0,
      }),
      // No hasExif flag: the finding alone is enough (older saved results).
    };
    (r as any).imageMetadata = null;
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    await expect(page.getByTestId('file-details-card-status')).toHaveText('Inconclusive');
    await expect(page.getByTestId('no-camera-details')).toHaveText(
      'This file has no EXIF metadata. It is common for shared copies.',
    );
    const cardBody = page.locator('#card-file-details-body');
    await expect(cardBody.getByText('Does not fit:')).toHaveCount(0);
    await expect(cardBody.getByTestId('exif-fields')).toHaveCount(0);
  });

  test('camera details have units, dates in words and a note with the location', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [] });
    (r as any).imageMetadata = {
      cameraMake: 'Google',
      cameraModel: 'Pixel 8',
      datetimeOriginal: '2025-02-15 15:35:27',
      iso: 32,
      focalLength: '6.9 mm',
      exposureTime: '1/149.45449110745778 s',
      fNumber: 'f/1.68',
      gpsLatitude: 55.6761,
      gpsLongitude: 12.5683,
      artist: 'A. Photographer',
    };
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const cardBody = page.locator('#card-file-details-body');
    const toggle = cardBody.getByText('Show the camera details stored in this file');
    // Keyboard: the toggle takes focus and opens with Enter.
    await toggle.focus();
    await page.keyboard.press('Enter');

    const list = page.getByTestId('camera-details-list');
    await expect(list).toContainText('15 February 2025, 15:35:27');
    await expect(list).toContainText('1/149 s');
    await expect(list).toContainText('f/1.68');
    await expect(page.getByTestId('gps-value')).toContainText('55.67610° N, 12.56830° E');
    await expect(page.getByTestId('location-note')).toContainText(
      'Opening the map sends the coordinates to openstreetmap.org',
    );
    await expect(page.getByTestId('camera-clock-note')).toContainText("camera's clock");
    await expect(page.getByTestId('personal-details-note')).toBeVisible();
  });

  test('a preview with no measurement is not called a match', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [] });
    (r as any).thumbnailCheck = {
      hasThumbnail: true,
      hammingDistance: null,
      differenceScore: null,
      mismatch: false,
      summary: 'Thumbnail matches full image.',
    };
    await injectAndOpenProvenanceCard(page, r, 'file-details');
    await expect(page.getByTestId('thumbnail-line')).toHaveCount(0);
  });

  test('a compared preview that matches says so', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({ findings: [] });
    (r as any).thumbnailCheck = {
      hasThumbnail: true,
      hammingDistance: 2,
      differenceScore: 0.001,
      mismatch: false,
      summary: 'Thumbnail matches full image.',
    };
    await injectAndOpenProvenanceCard(page, r, 'file-details');
    await expect(page.getByTestId('thumbnail-line')).toHaveText(
      'The small preview picture stored in the file matches the main image.',
    );
  });
});

// Note: the C2PA Content Credentials section is intentionally NOT
// exercised here.  Its rendering chain (L1 seal → L2 summary → L3
// detail per UX Recommendations spec, manifest chain visualisation,
// signer-name fallbacks, validation states) is owned by the
// c2pa-ux-conformance audit suite which has dedicated test fixtures
// matching the spec.  Duplicating that contract in this file would
// drift against the audit reference; keep the boundary clean.

// ──────────────────────────────────────────────────────────────────
// Visual regression baselines
// ──────────────────────────────────────────────────────────────────

test.describe('Provenance card — visual regression', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
    });
  });

  test('visual: provenance card with clean EXIF + valid C2PA', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({
      findings: [],
      cameraAuthenticityBonus: 0.85,
      trustScore: 0.95,
    });
    r.filenameAnalysis = {
      pattern: 'camera',
      confidence: 0.92,
      matchedPattern: 'IMG_\\d{4}\\.JPG',
      summary: 'Camera-default filename pattern.',
    };
    r.c2paValid = true;
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const card = page.locator('#card-file-details-body');
    await expect(card).toHaveScreenshot('provenance-card-clean.png', {
      maxDiffPixelRatio: 0.02,
    });
  });

  test('visual: provenance card with high-severity EXIF findings', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = exifAnalysisFixture({
      findings: [
        {
          checkId: 'metadata_stripped',
          title: 'Metadata stripped',
          description: 'No EXIF data present in the file.',
          severity: 'high',
        },
        {
          checkId: 'software_field',
          title: 'Editing software detected',
          description: 'Adobe Photoshop signature in Software field.',
          severity: 'medium',
        },
      ],
      trustScore: 0.4,
    });
    r.filenameAnalysis = {
      pattern: 'unknown',
      confidence: 0.5,
      matchedPattern: null,
      summary: 'Filename does not match any known pattern.',
    };
    r.c2paValid = null;
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const card = page.locator('#card-file-details-body');
    await expect(card).toHaveScreenshot('provenance-card-high-severity.png', {
      maxDiffPixelRatio: 0.02,
    });
  });

  test('visual: provenance card with no EXIF data', async ({ page }) => {
    const r = baseResult();
    r.exifAnalysis = null;
    r.c2paValid = null;
    await injectAndOpenProvenanceCard(page, r, 'file-details');

    const card = page.locator('#card-file-details-body');
    await expect(card).toHaveScreenshot('provenance-card-no-exif.png', {
      maxDiffPixelRatio: 0.02,
    });
  });
});
