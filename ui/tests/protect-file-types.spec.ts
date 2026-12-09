// SPDX-License-Identifier: AGPL-3.0-or-later

import { test, expect } from '@playwright/test';
import type { Locator, Page } from '@playwright/test';

/**
 * v1.3.0: what the Protect drop zone says it takes, and what it says about a
 * file it does not take. DOM assertions only.
 */

const DROP_ZONE = 'Drop files here or click to browse and import files';

async function onboarded(page: Page) {
  await page.addInitScript(() => {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
    localStorage.setItem('jura-verify-intro-dismissed', 'true');
  });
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

test.describe('Protect file types', () => {
  test.beforeEach(async ({ page }) => {
    await onboarded(page);
    await page.goto('/protect');
    await page.waitForSelector('h1');
  });

  test('the drop zone says which files can be protected', async ({ page }) => {
    await expect(page.getByTestId('protect-drop-hint')).toHaveText(
      'You can protect JPEG, PNG, TIFF and WebP images. BMP images can be watermarked but not signed. ' +
        'HEIC and AVIF images can be added for fingerprinting but not signed. ' +
        'PDF files can be checked on the Check page, but not protected.',
    );
  });

  test('a dropped PDF is refused, with a control that opens it in Check', async ({ page }) => {
    await dropFiles(page.getByRole('button', { name: DROP_ZONE }), ['report.pdf']);

    const refusal = page.getByTestId('protect-refusal');
    await expect(refusal).toContainText('Jura Trace protects images only. You can still check this PDF on the Check page.');
    await refusal.getByRole('button', { name: 'Check report.pdf' }).click();
    await expect(page).toHaveURL(/\/verify$/);
  });

  test('a dropped HEIC or AVIF picture is taken, not refused', async ({ page }) => {
    await dropFiles(page.getByRole('button', { name: DROP_ZONE }), ['photo.heic', 'still.avif']);
    await expect(page.getByRole('button', { name: 'View details for photo.heic' })).toHaveCount(1);
    await expect(page.getByRole('button', { name: 'View details for still.avif' })).toHaveCount(1);
    await expect(page.getByTestId('protect-refusal')).toHaveCount(0);
  });

  test('a dropped video the Check page does not read is refused, with no Check control', async ({ page }) => {
    await dropFiles(page.getByRole('button', { name: DROP_ZONE }), ['clip.mkv']);

    const refusal = page.getByTestId('protect-refusal');
    await expect(refusal).toHaveText(/^\s*Jura Trace protects images only\.\s*$/);
    await expect(refusal.getByRole('button', { name: /^Check / })).toHaveCount(0);
  });
});

// A HEIC picture in the library, from a fake backend (v1.3.0).
const HEIC = {
  assetId: 'h1', filePath: '/tmp/IMG_0001.HEIC', fileName: 'IMG_0001.HEIC', contentType: 'image',
  mimeType: 'image/heif', fileSize: 1000, width: 10, height: 10, c2paSigned: false,
  watermarked: false, fingerprinted: true, createdAt: '2026-12-01T10:00:00Z',
};

test.describe('Protect, a HEIC row', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test('says it can be fingerprinted, and offers no Sign or Watermark', async ({ page }) => {
    await page.addInitScript((asset) => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
      let n = 1;
      (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
        transformCallback: () => n++,
        unregisterCallback: () => {},
        convertFileSrc: (p: string) => p,
        metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
        invoke: async (cmd: string) => {
          if (cmd === 'get_assets' || cmd === 'get_filtered_assets' || cmd === 'get_recent_assets') return [asset];
          if (cmd === 'retry_pending_fingerprints') return [];
          if (cmd === 'get_signing_mode') return 'sovereign';
          throw new Error('not available');
        },
      };
    }, HEIC);
    await page.goto('/protect');
    await page.getByRole('button', { name: 'View details for IMG_0001.HEIC' }).click();
    await expect(page.getByTestId('fingerprint-only-note')).toHaveText(
      'HEIC files can be fingerprinted but not signed or watermarked.',
    );
    await expect(page.getByRole('button', { name: /Add Content Credential/ })).toHaveCount(0);
    await expect(page.getByRole('button', { name: /^Watermark/ })).toHaveCount(0);
  });
});
