// SPDX-License-Identifier: AGPL-3.0-or-later
// W48-17 P12: Protect shows its steps over the existing panels.

import { test, expect } from '@playwright/test';

test.describe('Protect steps', () => {
  test('shows five steps in order, with Choose files current on an empty library', async ({ page }) => {
    await page.goto('/protect');
    const steps = page.getByTestId('protect-steps').locator('li');
    await expect(steps).toHaveCount(5);
    await expect(steps.nth(0)).toContainText('1. Choose files');
    await expect(steps.nth(4)).toContainText('5. Check the signed copy');
    await expect(page.getByTestId('protect-step-1')).toHaveAttribute('aria-current', 'step');
    await expect(page.locator('[aria-current="step"]')).toHaveCount(1);
    // The drop zone is still there under the steps.
    await expect(page.getByRole('button', { name: /drop files/i })).toBeVisible();
  });

  test('the steps are a labelled navigation landmark', async ({ page }) => {
    await page.goto('/protect');
    await expect(page.getByRole('navigation', { name: 'Protect steps' })).toBeVisible();
  });
});

// One library file and a fake backend that can sign it.
const ASSET = {
  assetId: 'a1', filePath: '/tmp/harbour.jpg', fileName: 'harbour.jpg', contentType: 'image',
  mimeType: 'image/jpeg', fileSize: 1000, width: 10, height: 10, c2paSigned: false,
  watermarked: false, fingerprinted: true, createdAt: '2026-12-01T10:00:00Z',
};

async function fakeBackend(page: import('@playwright/test').Page, timestamp: 'use' | 'skip' | 'ask') {
  await page.addInitScript(([asset, ts]) => {
    localStorage.setItem('jura-onboarded', 'true');
    localStorage.setItem('jura-setup-complete', 'true');
    let n = 1;
    let signed = false;
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
      transformCallback: () => n++,
      unregisterCallback: () => {},
      convertFileSrc: (p: string) => p,
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      invoke: async (cmd: string) => {
        const a = signed ? { ...asset, c2paSigned: true, filePath: '/tmp/harbour_signed.jpg' } : asset;
        if (cmd === 'get_assets' || cmd === 'get_filtered_assets' || cmd === 'get_recent_assets') return [a];
        if (cmd === 'get_signing_timestamp_choice') {
          return { networkMode: 'standard', standardModeAnswer: ts === 'ask' ? null : ts === 'use', effective: ts };
        }
        if (cmd === 'set_signing_timestamp_choice') return { networkMode: 'standard', standardModeAnswer: true, effective: 'use' };
        if (cmd === 'sign_asset') {
          signed = true;
          return { ...asset, c2paSigned: true, filePath: '/tmp/harbour_signed.jpg' };
        }
        if (cmd === 'get_signing_mode') return 'sovereign';
        if (cmd === 'check_metadata_before_sign') return { hasGps: false, hasPersonalData: false, fields: [] };
        throw new Error('not available');
      },
    };
  }, [ASSET, timestamp] as const);
}

test.describe('Protect steps, signing one file', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test('moves forward and back, and ends on Check the signed copy', async ({ page }) => {
    await fakeBackend(page, 'use');
    await page.goto('/protect');
    await page.getByRole('button', { name: 'View details for harbour.jpg' }).click();
    await page.getByRole('button', { name: /Add Content Credential/ }).first().click();
    await expect(page.getByTestId('protect-step-2')).toHaveAttribute('aria-current', 'step');

    const steps = page.getByTestId('protect-steps');
    await steps.getByRole('button', { name: 'Next' }).click();
    await expect(page.getByTestId('protect-step-3')).toHaveAttribute('aria-current', 'step');
    // Next and Back move focus to the step heading.
    await expect(page.getByTestId('protect-step-3').locator('h2')).toBeFocused();
    await steps.getByRole('button', { name: 'Back' }).click();
    await expect(page.getByTestId('protect-step-2')).toHaveAttribute('aria-current', 'step');
    await steps.getByRole('button', { name: 'Next' }).click();
    await steps.getByRole('button', { name: 'Next' }).click();
    await expect(page.getByTestId('protect-step-4')).toHaveAttribute('aria-current', 'step');
    // A time-stamp will be used, so step 4 says where the request goes.
    await expect(page.getByTestId('protect-step-detail')).toContainText(
      'A time-stamp request goes to DigiCert. It carries no part of your file.',
    );

    await page.locator('#creator-name').fill('A. Photographer');
    await page.locator('[data-testid$="how-made-capture"]').first().check();
    await page.getByRole('button', { name: 'Sign', exact: true }).click();
    await expect(page.getByTestId('protect-step-5')).toHaveAttribute('aria-current', 'step');
    await steps.getByRole('button', { name: 'Check the signed copy' }).click();
    await expect(page).toHaveURL(/\/verify/);
  });

  test('without a time-stamp, step 4 has no time-stamp line', async ({ page }) => {
    await fakeBackend(page, 'skip');
    await page.goto('/protect');
    await page.getByRole('button', { name: 'View details for harbour.jpg' }).click();
    await page.getByRole('button', { name: /Add Content Credential/ }).first().click();
    const steps = page.getByTestId('protect-steps');
    await steps.getByRole('button', { name: 'Next' }).click();
    await steps.getByRole('button', { name: 'Next' }).click();
    await expect(page.getByTestId('protect-step-4')).toHaveAttribute('aria-current', 'step');
    await expect(page.getByTestId('protect-step-detail')).not.toContainText('DigiCert');
  });

  test('after the time-stamp question, signing goes on to step 5', async ({ page }) => {
    await fakeBackend(page, 'ask');
    await page.goto('/protect');
    await page.getByRole('button', { name: 'View details for harbour.jpg' }).click();
    await page.getByRole('button', { name: /Add Content Credential/ }).first().click();
    await page.locator('#creator-name').fill('A. Photographer');
    await page.locator('[data-testid$="how-made-capture"]').first().check();
    await page.getByRole('button', { name: 'Sign', exact: true }).click();
    await page.getByRole('alertdialog').getByRole('button', { name: 'Use a trusted timestamp' }).click();
    await expect(page.getByTestId('protect-step-5')).toHaveAttribute('aria-current', 'step');
  });
});

test.describe('Protect steps, round 2', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test('steps 2 and 3 say they are there to read', async ({ page }) => {
    await fakeBackend(page, 'skip');
    await page.goto('/protect');
    await page.getByRole('button', { name: 'View details for harbour.jpg' }).click();
    await page.getByRole('button', { name: /Add Content Credential/ }).first().click();
    await expect(page.getByTestId('protect-steps-optional')).toHaveText(
      'Steps 2 and 3 are there to read. You can sign from the form below at any step.',
    );
  });

  test('a batch offers Check the signed copy for each signed file', async ({ page }) => {
    await fakeBackend(page, 'skip');
    await page.goto('/protect');
    await page.getByRole('button', { name: /Add credentials to all unsigned assets/ }).click();
    await page.locator('#batch-sign-creator').fill('A. Photographer');
    const capture = page.locator('[data-testid$="how-made-capture"]').first();
    if (await capture.count()) await capture.check();
    await page.getByRole('button', { name: /Begin adding credentials/ }).click();
    const list = page.getByTestId('batch-signed-list');
    await expect(list).toContainText('harbour.jpg');
    await list.getByRole('button', { name: 'Check the signed copy of harbour.jpg' }).click();
    await expect(page).toHaveURL(/\/verify/);
  });
});

// History links a signed file to its place in the library (W48-17).
test.describe('Protect, a file linked from History', () => {
  test('?asset=<id> opens that file and gives it keyboard focus', async ({ page }) => {
    await fakeBackend(page, 'use');
    await page.goto('/protect?asset=a1');
    const row = page.locator('[data-asset-row="a1"]:visible');
    await expect(row).toHaveCount(1);
    await expect(row).toHaveAttribute('aria-expanded', 'true');
    await expect(row).toBeFocused();
  });

  test('an ID that is not in the library opens nothing', async ({ page }) => {
    await fakeBackend(page, 'use');
    await page.goto('/protect?asset=not-here');
    const row = page.locator('[data-asset-row="a1"]:visible');
    await expect(row).toHaveCount(1);
    await expect(row).toHaveAttribute('aria-expanded', 'false');
  });
});
