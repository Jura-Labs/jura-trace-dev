// SPDX-License-Identifier: AGPL-3.0-or-later

import { test, expect } from '@playwright/test';

test.describe('Navigation and layout', () => {
  test.beforeEach(async ({ page }) => {
    // Suppress onboarding overlay so it does not interfere with layout tests
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true'); localStorage.setItem('jura-setup-complete', 'true');
    });
    await page.goto('/');
  });

  test('page loads with title "Jura Trace"', async ({ page }) => {
    await expect(page).toHaveTitle("Jura Trace — Know What's Real");
  });

  test('logo mark SVG is visible in header', async ({ page }) => {
    const headerBrand = page.locator('header a[aria-label="Jura Trace home"]');
    await expect(headerBrand).toBeVisible();

    const logoSvg = headerBrand.locator('svg');
    await expect(logoSvg).toBeVisible();
  });

  test('skip link exists and is visually hidden until focused', async ({ page }) => {
    const skipLink = page.getByRole('link', { name: 'Skip to main content' });
    await expect(skipLink).toBeAttached();

    // Before focus: sr-only clips to 1×1 px
    const box = await skipLink.boundingBox();
    expect(box).not.toBeNull();
    expect(box!.width).toBeLessThanOrEqual(1);

    // After focus it becomes visible
    await skipLink.focus();
    const focusedBox = await skipLink.boundingBox();
    expect(focusedBox!.width).toBeGreaterThan(1);
    expect(focusedBox!.height).toBeGreaterThan(1);
  });

  test('footer contains Jura Labs CIC link', async ({ page }) => {
    const footer = page.locator('footer');
    const juralabsLink = footer.getByRole('link', { name: 'Jura Labs CIC' });
    await expect(juralabsLink).toBeVisible();
    await expect(juralabsLink).toHaveAttribute('href', 'https://juralabs.org');
  });

  test('footer contains Licences link', async ({ page }) => {
    // The About link was dropped from the footer in 176eef7 (2026-05-26);
    // the surviving footer links are Jura Labs CIC (tested above) and
    // Licences.
    const footer = page.locator('footer');
    const licencesLink = footer.getByRole('link', { name: 'Licences' });
    await expect(licencesLink).toBeVisible();
    await expect(licencesLink).toHaveAttribute('href', '/help/open-source');
  });

  test('footer contains version string', async ({ page }) => {
    const footer = page.locator('footer');
    await expect(footer).toContainText(/v\d+\.\d+\.\d+/);
  });
});

// These tests target desktop-specific UI elements that are hidden on mobile.
test.describe('Navigation and layout — desktop only', () => {
  test.use({ viewport: { width: 1280, height: 720 } });

  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true'); localStorage.setItem('jura-setup-complete', 'true');
    });
    await page.goto('/');
  });

  // Decision D3 (6 Dec): the menu keeps v2's items and labels, from one
  // NAV_ITEMS constant, until the menu names are decided (P15).
  test('nav lists NAV_ITEMS in order, Settings and Help apart at the right', async ({ page }) => {
    const desktopNav = page.locator('nav[aria-label="Main navigation"]');
    await expect(desktopNav.getByRole('link', { name: 'Settings' })).toBeVisible();
    const names = (await desktopNav.getByRole('link').allTextContents()).map((t) => t.trim());
    expect(names).toEqual(['Dashboard', 'Protect', 'Verify', 'Monitor', 'Settings', 'Help']);
  });

  test('dark mode toggle changes class on html element', async ({ page }) => {
    // The theme toggle is a sun or moon icon inside the main nav (DES-029).
    const toggle = page
      .locator('nav[aria-label="Main navigation"]')
      .getByRole('button', { name: /Switch to (light|dark) mode/ });

    const html = page.locator('html');
    const startsDark = /\bdark\b/.test((await html.getAttribute('class')) ?? '');

    await toggle.click();
    if (startsDark) await expect(html).not.toHaveClass(/dark/);
    else await expect(html).toHaveClass(/dark/);

    await toggle.click();
    if (startsDark) await expect(html).toHaveClass(/dark/);
    else await expect(html).not.toHaveClass(/dark/);
  });

  test('active nav link has aria-current="page"', async ({ page }) => {
    // On '/' the wordmark link and the Dashboard item (kept by decision
    // D3) are current, and no other nav item is.
    await expect(page.locator('header a[aria-label="Jura Trace home"]')).toHaveAttribute('aria-current', 'page');
    const desktopNav = page.locator('nav[aria-label="Main navigation"]');
    await expect(desktopNav.locator('[aria-current="page"]')).toHaveCount(1);
    await expect(desktopNav.getByRole('link', { name: 'Dashboard' })).toHaveAttribute('aria-current', 'page');

    await page.goto('/verify');
    await expect(desktopNav.getByRole('link', { name: 'Verify' })).toHaveAttribute('aria-current', 'page');
    await expect(desktopNav.getByRole('link', { name: 'Protect' })).not.toHaveAttribute('aria-current', 'page');
  });
});

// DES-030: with no saved choice the theme follows the OS.
test.describe('Theme default follows the OS', () => {
  for (const scheme of ['light', 'dark'] as const) {
    test(`first launch in ${scheme} OS mode`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.addInitScript(() => {
        localStorage.setItem('jura-onboarded', 'true'); localStorage.setItem('jura-setup-complete', 'true');
      });
      await page.goto('/');
      const html = page.locator('html');
      if (scheme === 'dark') await expect(html).toHaveClass(/dark/);
      else await expect(html).not.toHaveClass(/dark/);
    });
  }

  test('a saved choice wins over the OS', async ({ page }) => {
    await page.emulateMedia({ colorScheme: 'dark' });
    await page.addInitScript(() => {
      localStorage.setItem('jura-dark-mode', 'false');
      localStorage.setItem('jura-onboarded', 'true'); localStorage.setItem('jura-setup-complete', 'true');
    });
    await page.goto('/');
    await expect(page.locator('html')).not.toHaveClass(/dark/);
  });
});
