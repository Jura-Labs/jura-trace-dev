// SPDX-License-Identifier: AGPL-3.0-or-later
// BL-UX-006: one first-run screen with the network choice and a sample.
import { test, expect } from '@playwright/test';

test.describe('First run', () => {
  test('one screen, then the verify page with your own file', async ({ page }) => {
    await page.goto('/');
    const dialog = page.getByTestId('first-run');
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('heading', { name: 'Check a photo on your own computer' })).toBeVisible();
    await expect(dialog.getByRole('radio', { name: /Enhanced: allow online features/ })).toBeVisible();
    await expect(dialog.getByRole('radio', { name: /Standard: stay offline/ })).toBeVisible();
    await page.getByTestId('first-run-own').click();
    await expect(page).toHaveURL(/\/verify$/);
    await expect(dialog).toHaveCount(0);
    expect(await page.evaluate(() => localStorage.getItem('jura-setup-complete'))).toBe('true');
    // No setup wizard follows the first-run screen.
    await expect(page.getByRole('dialog')).toHaveCount(0);
  });

  test('"Try a sample image" opens the AI practice image', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('first-run-sample').click();
    await expect(page).toHaveURL(/\/verify\?sample=ai-generated-openai\.png$/);
  });

  test('does not show again once done', async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
    });
    await page.goto('/');
    await expect(page.getByTestId('first-run')).toHaveCount(0);
  });
});
