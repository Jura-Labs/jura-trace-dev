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
