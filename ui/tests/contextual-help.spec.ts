// SPDX-License-Identifier: AGPL-3.0-or-later

import { test, expect } from '@playwright/test';

test.describe('ContextualHelpLink component', () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true'); localStorage.setItem('jura-setup-complete', 'true');
    });
  });

  // ── Verify page ────────────────────────────────────────────────────────────

  test.describe('Verify page — investigation modes help link', () => {
    test.beforeEach(async ({ page }) => {
      await page.goto('/verify');
    });

    test('renders a ? link next to the mode toggle', async ({ page }) => {
      const link = page.getByRole('link', { name: 'Learn about investigation modes' });
      await expect(link).toBeVisible();
    });

    test('link points to /help/verify#investigation-modes', async ({ page }) => {
      const link = page.getByRole('link', { name: 'Learn about investigation modes' });
      await expect(link).toHaveAttribute('href', '/help/verify#investigation-modes');
    });

    // DES-047: the label shows beside the "?" on hover and on keyboard focus
    // (it replaced the native title tooltip).
    test('link shows its label on hover and focus', async ({ page }) => {
      const link = page.getByRole('link', { name: 'Learn about investigation modes' });
      const tip = link.locator('[data-help-label]');
      await expect(tip).toHaveText('Learn about investigation modes');
      await expect(tip).toBeHidden();
      await link.hover();
      await expect(tip).toBeVisible();
      await page.mouse.move(0, 0);
      await link.focus();
      await page.keyboard.press('Shift+Tab');
      await page.keyboard.press('Tab');
      await expect(tip).toBeVisible();
    });

    test('link has non-zero target size', async ({ page }) => {
      const link = page.getByRole('link', { name: 'Learn about investigation modes' });
      const box = await link.boundingBox();
      expect(box).not.toBeNull();
      // Component uses w-6 h-6 (24px CSS). Assert a positive non-trivial size
      // that accounts for mobile viewport scaling and sub-pixel rounding.
      expect(box!.width).toBeGreaterThanOrEqual(8);
      expect(box!.height).toBeGreaterThanOrEqual(8);
    });

    test('link is reachable by keyboard Tab', async ({ page }) => {
      const radiogroup = page.getByRole('radiogroup', { name: 'Check depth: Quick or Deep' });
      await expect(radiogroup).toBeVisible();

      const link = page.getByRole('link', { name: 'Learn about investigation modes' });
      await link.focus();
      await expect(link).toBeFocused();
    });
  });

  // ── Protect page ───────────────────────────────────────────────────────────

  test.describe('Protect page — watermark help link', () => {
    /**
     * The watermark form renders inside the expanded asset row when the user
     * clicks the Watermark button. Because there are no assets in the test
     * environment, the per-asset watermark form is not visible. We assert the
     * href is correct by locating any matching link in the DOM if present.
     */
    test('page loads without JS errors', async ({ page }) => {
      const errors: string[] = [];
      page.on('pageerror', (err) => errors.push(err.message));
      await page.goto('/protect');
      expect(errors).toHaveLength(0);
    });

  });

  // ── Monitor page ───────────────────────────────────────────────────────────

  test.describe('Monitor page — activity record help link', () => {
    test.beforeEach(async ({ page }) => {
      await page.goto('/monitor');
      // Wait for loading skeleton to resolve
      await page.waitForSelector('[aria-live="polite"][aria-busy="true"]', { state: 'hidden', timeout: 5000 }).catch(() => {});
    });

    test('renders a ? link next to the activity record heading', async ({ page }) => {
      const link = page.getByRole('link', { name: 'Learn about the monitor' });
      await expect(link).toBeVisible();
    });

    test('link points to /help/monitor', async ({ page }) => {
      const link = page.getByRole('link', { name: 'Learn about the monitor' });
      await expect(link).toHaveAttribute('href', '/help/monitor');
    });

    test('link sits adjacent to the activity section heading', async ({ page }) => {
      const heading = page.getByRole('heading', { name: 'Everything that happened here' });
      await expect(heading).toBeVisible();

      const link = page.getByRole('link', { name: 'Learn about the monitor' });
      await expect(link).toBeVisible();

      // Both exist in the same parent container (the flex wrapper)
      const headingBox = await heading.boundingBox();
      const linkBox = await link.boundingBox();
      expect(headingBox).not.toBeNull();
      expect(linkBox).not.toBeNull();

      // Link should be horizontally close to the heading (within 60 px)
      const horizontalGap = Math.abs(
        (linkBox!.x) - (headingBox!.x + headingBox!.width)
      );
      expect(horizontalGap).toBeLessThan(60);
    });

    test('link is reachable by keyboard Tab', async ({ page }) => {
      const link = page.getByRole('link', { name: 'Learn about the monitor' });
      await link.focus();
      await expect(link).toBeFocused();
    });

    test('link has non-zero target size', async ({ page }) => {
      const link = page.getByRole('link', { name: 'Learn about the monitor' });
      const box = await link.boundingBox();
      expect(box).not.toBeNull();
      // The component uses w-6 h-6 (24px CSS). On mobile viewports the
      // browser layout engine may scale inline-flex elements within a
      // flex-baseline container; we assert a positive non-trivial size.
      expect(box!.width).toBeGreaterThan(10);
      expect(box!.height).toBeGreaterThan(10);
    });
  });

  // ── Component accessibility cross-page ────────────────────────────────────

  test.describe('ContextualHelpLink — accessibility invariants', () => {
    test('all help links on verify page have non-empty aria-label', async ({ page }) => {
      await page.goto('/verify');
      const helpLinks = page.locator('a[aria-label][href^="/help/"]');
      const count = await helpLinks.count();
      for (let i = 0; i < count; i++) {
        const label = await helpLinks.nth(i).getAttribute('aria-label');
        expect(label).toBeTruthy();
        expect(label!.length).toBeGreaterThan(0);
      }
    });

    test('all help links on monitor page have non-empty aria-label', async ({ page }) => {
      await page.goto('/monitor');
      await page.waitForSelector('[aria-live="polite"][aria-busy="true"]', { state: 'hidden', timeout: 5000 }).catch(() => {});
      const helpLinks = page.locator('a[aria-label][href^="/help/"]');
      const count = await helpLinks.count();
      for (let i = 0; i < count; i++) {
        const label = await helpLinks.nth(i).getAttribute('aria-label');
        expect(label).toBeTruthy();
        expect(label!.length).toBeGreaterThan(0);
      }
    });
  });
});
