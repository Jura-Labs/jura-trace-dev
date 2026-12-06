// SPDX-License-Identifier: AGPL-3.0-or-later

import { test, expect } from '@playwright/test';

test.describe('Page smoke tests', () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem('jura-onboarded', 'true'); localStorage.setItem('jura-setup-complete', 'true');
    });
  });

  test.describe('Home (/)', () => {
    test('page loads successfully', async ({ page }) => {
      await page.goto('/');
      await expect(page).toHaveTitle('Jura Trace');
      // No JS errors
    });

    test('start page leads with one "Check a file" action (DES-033, DES-034)', async ({ page }) => {
      await page.goto('/');
      await expect(page.locator('h1')).toHaveText('Home');
      const check = page.getByRole('link', { name: 'Check a file' });
      await expect(check).toBeVisible();
      await expect(check).toHaveAttribute('href', '/verify');
    });

    test('no counters before any activity (DES-032)', async ({ page }) => {
      await page.goto('/');
      // Browser dev mode has no backend, so every count is zero.
      await expect(page.getByTestId('activity-summary')).toHaveCount(0);
      await expect(page.locator('section[aria-label="Summary statistics"]')).toHaveCount(0);
    });

    test('a new user sees three cards and the local-processing line (P11)', async ({ page }) => {
      await page.goto('/');
      // Browser dev mode has no backend, so there are no checks yet.
      const cards = page.getByTestId('home-new-user-cards').locator('li');
      await expect(cards).toHaveCount(3);
      await expect(page.getByTestId('home-card-check')).toContainText(
        "See what a file's Content Credentials, camera details and pixels show.",
      );
      await expect(page.getByRole('link', { name: 'Protect a file' })).toHaveAttribute('href', '/protect');
      await expect(page.getByRole('link', { name: 'Open history' })).toHaveAttribute('href', '/monitor');
      const line = page.getByTestId('local-processing-line');
      await expect(line).toContainText('Files are checked on this computer. Some optional features connect to the internet.');
      await expect(line.getByRole('link', { name: 'See what connects' })).toHaveAttribute('href', /\/settings#/);
    });

    test('the Check page shows the local-processing line by the drop area (P11)', async ({ page }) => {
      await page.goto('/verify');
      await expect(page.getByTestId('local-processing-line')).toBeVisible();
    });

    test('"What else you can do" is one linked line each (DES-035)', async ({ page }) => {
      await page.goto('/');
      const more = page.locator('section[aria-labelledby="more-heading"]');
      await expect(more).toBeVisible();
      await expect(more.getByRole('link', { name: /See what you have signed and checked/i })).toHaveAttribute('href', '/monitor');
      await expect(more.getByRole('link', { name: /Read how Jura Trace checks a file/i })).toHaveAttribute('href', '/help');
    });
  });

  test.describe('Protect (/protect)', () => {
    test('page loads with h1 "Protect"', async ({ page }) => {
      await page.goto('/protect');
      await expect(page.locator('h1')).toHaveText('Protect');
    });

    test('shows drop zone for file import', async ({ page }) => {
      await page.goto('/protect');
      const dropZone = page.getByRole('button', { name: /drop files/i });
      await expect(dropZone).toBeVisible();
    });

    test('hides the filter bar while the library is empty', async ({ page }) => {
      // DES-037/038: an empty library shows only the drop zone; the
      // filters appear once there are files.
      await page.goto('/protect');
      await expect(page.getByRole('button', { name: /drop files/i })).toBeVisible();
      await expect(page.locator('[role="search"][aria-label="Filter assets"]')).toHaveCount(0);
    });
  });

  test.describe('Verify (/verify)', () => {
    test('page loads with h1 "Verify"', async ({ page }) => {
      await page.goto('/verify');
      await expect(page.locator('h1')).toHaveText('Verify');
    });

    test('shows File, Batch, and URL tabs', async ({ page }) => {
      await page.goto('/verify');

      const tablist = page.getByRole('tablist');
      await expect(tablist).toBeVisible();

      await expect(tablist.getByRole('tab', { name: 'File' })).toBeVisible();
      await expect(tablist.getByRole('tab', { name: 'Batch' })).toBeVisible();
      await expect(tablist.getByRole('tab', { name: 'URL' })).toBeVisible();
    });

    test('File tab is selected by default', async ({ page }) => {
      await page.goto('/verify');
      const fileTab = page.getByRole('tab', { name: 'File' });
      await expect(fileTab).toHaveAttribute('aria-selected', 'true');
    });

    test('clicking URL tab switches to URL panel', async ({ page }) => {
      await page.goto('/verify');
      const urlTab = page.getByRole('tab', { name: 'URL' });
      await urlTab.click();
      await expect(urlTab).toHaveAttribute('aria-selected', 'true');
    });
  });

  test.describe('Monitor (/monitor)', () => {
    test('page loads with h1 "Monitor"', async ({ page }) => {
      // DES-039: one page header on every route, titled with the page name.
      await page.goto('/monitor');
      await expect(page.locator('h1')).toHaveText('Monitor');
      await expect(page.getByText('What this machine knows about your content')).toBeVisible();
    });

    test('shows Protection Chronicle section', async ({ page }) => {
      await page.goto('/monitor');
      const chronicle = page.locator('#chronicle-heading');
      await expect(chronicle).toBeVisible();
      await expect(chronicle).toContainText('Your files');
    });

    test('shows Trust Landscape section', async ({ page }) => {
      await page.goto('/monitor');
      const trustHeading = page.locator('#trust-heading');
      await expect(trustHeading).toBeVisible();
      await expect(trustHeading).toContainText('Results of your checks');
    });

    test('shows Activity Record section', async ({ page }) => {
      await page.goto('/monitor');
      const activityHeading = page.locator('#activity-heading');
      await expect(activityHeading).toBeVisible();
      await expect(activityHeading).toContainText('happened here');
    });

    test('activity filter buttons are present and operable', async ({ page }) => {
      await page.goto('/monitor');
      const filterGroup = page.locator('[role="group"][aria-label="Filter activity by action type"]');
      await expect(filterGroup).toBeVisible();

      // All four filter tabs present
      await expect(filterGroup.getByRole('button', { name: 'All' })).toBeVisible();
      await expect(filterGroup.getByRole('button', { name: 'Import' })).toBeVisible();
      await expect(filterGroup.getByRole('button', { name: 'Verify' })).toBeVisible();
      await expect(filterGroup.getByRole('button', { name: 'Sign' })).toBeVisible();

      // All is pressed by default
      const allBtn = filterGroup.getByRole('button', { name: 'All' });
      await expect(allBtn).toHaveAttribute('aria-pressed', 'true');
    });

    test('Monitor link appears on the start page', async ({ page }) => {
      await page.goto('/');
      const more = page.locator('section[aria-labelledby="more-heading"]');
      await expect(more.getByRole('link', { name: /See what you have signed and checked/i })).toHaveAttribute('href', '/monitor');
    });
  });

  test.describe('Settings (/settings)', () => {
    test('page loads with h1 "Settings"', async ({ page }) => {
      await page.goto('/settings');
      await expect(page.locator('h1')).toHaveText('Settings');
    });
  });

  test.describe('Help: Signing modes (/help/bedrock-signing)', () => {
    test('signing modes help page loads', async ({ page }) => {
      await page.goto('/help/bedrock-signing');
      await expect(page.locator('h1')).toContainText('Signing modes');
    });
  });
});
