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
        'PDF, HEIC and AVIF files can be checked on the Check page, but not protected.',
    );
  });

  test('a dropped PDF is refused, with a control that opens it in Check', async ({ page }) => {
    await dropFiles(page.getByRole('button', { name: DROP_ZONE }), ['report.pdf']);

    const refusal = page.getByTestId('protect-refusal');
    await expect(refusal).toContainText('Jura Trace protects images only. You can still check this PDF on the Check page.');
    await refusal.getByRole('button', { name: 'Check report.pdf' }).click();
    await expect(page).toHaveURL(/\/verify$/);
  });

  test('a dropped video is refused, with no Check control', async ({ page }) => {
    await dropFiles(page.getByRole('button', { name: DROP_ZONE }), ['clip.mp4']);

    const refusal = page.getByTestId('protect-refusal');
    await expect(refusal).toHaveText(/^\s*Jura Trace protects images only\.\s*$/);
    await expect(refusal.getByRole('button', { name: /^Check / })).toHaveCount(0);
  });
});
