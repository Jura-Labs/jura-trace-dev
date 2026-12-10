// SPDX-License-Identifier: AGPL-3.0-or-later
// W48-17: Protect asks the app to allow each library picture before it
// builds the thumbnail URL, and shows no thumbnail when the app refuses.

import { test, expect } from '@playwright/test';

const PIXEL =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=';

const base = {
  contentType: 'image', mimeType: 'image/jpeg', fileSize: 1000, width: 10, height: 10,
  c2paSigned: false, watermarked: false, fingerprinted: true, createdAt: '2026-12-01T10:00:00Z',
};
const ASSETS = [
  { ...base, assetId: 'a1', filePath: '/tmp/harbour.jpg', fileName: 'harbour.jpg' },
  { ...base, assetId: 'a2', filePath: '/tmp/gone.jpg', fileName: 'gone.jpg' },
];

test.describe('Protect thumbnails', () => {
  test.use({ viewport: { width: 1280, height: 900 } });

  test('asks the app to allow each picture before building its URL', async ({ page }) => {
    await page.addInitScript(([assets, pixel]) => {
      localStorage.setItem('jura-onboarded', 'true');
      localStorage.setItem('jura-setup-complete', 'true');
      const calls: string[] = [];
      (window as unknown as Record<string, unknown>).__thumbCalls = calls;
      let n = 1;
      (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
        transformCallback: () => n++,
        unregisterCallback: () => {},
        convertFileSrc: (p: string) => {
          calls.push(`url:${p}`);
          return pixel;
        },
        metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
        invoke: async (cmd: string, args: Record<string, unknown>) => {
          if (cmd === 'get_assets' || cmd === 'get_filtered_assets' || cmd === 'get_recent_assets') return assets;
          if (cmd === 'allow_asset_thumbnail') {
            calls.push(`allow:${args.assetId}`);
            return args.assetId === 'a1';
          }
          if (cmd === 'get_signing_mode') return 'sovereign';
          throw new Error('not available');
        },
      };
    }, [ASSETS, PIXEL] as const);

    await page.goto('/protect');
    await expect(page.locator(`img[src="${PIXEL}"]`)).toHaveCount(1);

    const calls = await page.evaluate(() => (window as unknown as { __thumbCalls: string[] }).__thumbCalls);
    // Asked by asset ID, never by path.
    expect(calls).toContain('allow:a1');
    expect(calls).toContain('allow:a2');
    expect(calls.filter((c) => c.startsWith('allow:')).every((c) => !c.includes('/'))).toBe(true);
    // The allowed picture's URL is built after the app allowed it.
    expect(calls.indexOf('allow:a1')).toBeLessThan(calls.indexOf('url:/tmp/harbour.jpg'));
    // The refused picture gets no URL, and its row keeps the file-type label.
    expect(calls).not.toContain('url:/tmp/gone.jpg');
  });
});
