// SPDX-License-Identifier: AGPL-3.0-or-later
// v1.3.0 W48-17: Settings, API keys, the keyless local access switch, with
// the backend faked through window.__TAURI_INTERNALS__.

import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';

async function fakeBackend(page: Page, initial: boolean, failSet = false) {
  await page.addInitScript(
    ({ initial, failSet }) => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
      let n = 1;
      const w = window as unknown as Record<string, unknown>;
      w.__juraKeyless = initial;
      w.__TAURI_INTERNALS__ = {
        transformCallback: () => n++,
        unregisterCallback: () => {},
        convertFileSrc: (p: string) => p,
        metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
        invoke: async (cmd: string, args: Record<string, unknown>) => {
          if (cmd === 'get_api_keyless_local') return w.__juraKeyless;
          if (cmd === 'set_api_keyless_local') {
            if (failSet) throw new Error('disk full');
            w.__juraKeyless = args.enabled;
            return null;
          }
          if (cmd === 'list_api_keys') return [];
          // Settings subscribes to engine status before it reads this setting.
          if (cmd === 'plugin:event|listen') return n++;
          if (cmd === 'plugin:event|unlisten') return null;
          throw new Error('not available');
        },
      };
    },
    { initial, failSet },
  );
}

test.describe('Settings, API without a key', () => {
  test('is off by default, warns in plain words, and turns on', async ({ page }) => {
    await fakeBackend(page, false);
    await page.goto('/settings');
    const toggle = page.getByLabel('Let programs on this computer use the API without a key');
    await expect(toggle).not.toBeChecked();
    const card = page.getByTestId('api-keyless');
    await expect(card).toContainText('any program on this computer, and anyone else who has an account on this computer');
    await expect(card).toContainText('Signing, keys, settings and History still need a key');
    await toggle.check({ force: true });
    await expect(page.getByTestId('api-keyless-feedback')).toHaveText(
      'Programs on this computer can now check files without a key.',
    );
    expect(await page.evaluate(() => (window as unknown as Record<string, unknown>).__juraKeyless)).toBe(true);
  });

  test('shows the saved setting and turns off', async ({ page }) => {
    await fakeBackend(page, true);
    await page.goto('/settings');
    const toggle = page.getByLabel('Let programs on this computer use the API without a key');
    await expect(toggle).toBeChecked();
    await toggle.uncheck({ force: true });
    await expect(page.getByTestId('api-keyless-feedback')).toHaveText('Programs on this computer need a key again.');
    expect(await page.evaluate(() => (window as unknown as Record<string, unknown>).__juraKeyless)).toBe(false);
  });

  test('stays off when the change cannot be saved', async ({ page }) => {
    await fakeBackend(page, false, true);
    await page.goto('/settings');
    const toggle = page.getByLabel('Let programs on this computer use the API without a key');
    // click(), not check(): check() clicks and then reads the box once, and it
    // fails with "Clicking the checkbox did not change its state" when the
    // component has already put the box back after the failed save. Here the
    // expected end state is unchecked, so assert it with auto-retry instead.
    await toggle.click({ force: true });
    await expect(page.getByTestId('api-keyless-feedback')).toContainText('Could not change this setting');
    await expect(toggle).not.toBeChecked();
    await expect(toggle).toBeEnabled();
  });
});
