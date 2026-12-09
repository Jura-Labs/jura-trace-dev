// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it, vi } from 'vitest';
import {
  RIS_ERROR_KINDS,
  RIS_GENERIC_ERROR,
  RIS_RESULTS_CAVEAT,
  RIS_STANDARD_MODE_TEXT,
  groupMatches,
  openResultUrl,
  risCountLine,
  risDialogBody,
  risSentLine,
  RIS_SENDS_TO_GOOGLE,
  RIS_REMOVED_TEXT,
  RIS_PANEL_PRIVACY,
  risErrorFrom,
  risErrorText,
  safeResultUrl,
} from './ris';
import type { RisMatch } from './types';

describe('risErrorText', () => {
  it('has specific copy for every kind in the contract', () => {
    expect(RIS_ERROR_KINDS).toHaveLength(16);
    const seen = new Set<string>();
    for (const kind of RIS_ERROR_KINDS) {
      const text = risErrorText(kind, 3);
      expect(text, kind).not.toBe(RIS_GENERIC_ERROR);
      expect(text.length, kind).toBeGreaterThan(10);
      seen.add(text);
    }
    expect(seen.size).toBe(RIS_ERROR_KINDS.length);
  });

  it('uses the plain copy style: no em dashes, no proof words', () => {
    const all = [
      ...RIS_ERROR_KINDS.map((k) => risErrorText(k, 5)),
      RIS_GENERIC_ERROR,
      RIS_RESULTS_CAVEAT,
      risDialogBody('a.jpg', '1.0 MB'),
      RIS_SENDS_TO_GOOGLE,
      RIS_REMOVED_TEXT,
      RIS_PANEL_PRIVACY,
      risSentLine(true),
      risSentLine(false),
    ];
    for (const t of all) {
      expect(t).not.toMatch(/—/);
      expect(t).not.toMatch(/\b(prove|proves|verif(y|ies)|guarantee)/i);
    }
  });

  it('says what each key case means', () => {
    expect(risErrorText('key_rejected')).toContain('Google did not accept the key');
    expect(risErrorText('provider_quota')).toContain("Google's quota on your account is used up");
    expect(risErrorText('daily_cap_reached')).toContain("today's 50 searches");
    expect(risErrorText('image_too_large')).toContain('up to 7 MB');
    expect(risErrorText('not_enhanced')).toBe(RIS_STANDARD_MODE_TEXT);
  });

  it('cooldown quotes the wait when given', () => {
    expect(risErrorText('cooldown', 2)).toBe('Please wait 2 seconds before searching again.');
    expect(risErrorText('cooldown', 1)).toBe('Please wait 1 second before searching again.');
    expect(risErrorText('cooldown', 0.4)).toBe('Please wait 1 second before searching again.');
    expect(risErrorText('cooldown')).toBe('Please wait a moment before searching again.');
  });

  it('falls back to generic copy for unknown or missing kinds', () => {
    expect(risErrorText('something_new')).toBe(RIS_GENERIC_ERROR);
    expect(risErrorText(null)).toBe(RIS_GENERIC_ERROR);
    expect(risErrorText(undefined)).toBe(RIS_GENERIC_ERROR);
  });
});

describe('risErrorFrom', () => {
  it('reads kind and retryAfterSeconds from a Ris error', () => {
    expect(risErrorFrom({ code: 'Ris', kind: 'cooldown', message: 'x', retryAfterSeconds: 2 })).toEqual({
      kind: 'cooldown',
      retryAfterSeconds: 2,
    });
    expect(risErrorFrom({ code: 'Ris', kind: 'network', message: 'x' })).toEqual({
      kind: 'network',
      retryAfterSeconds: null,
    });
  });

  it('ignores anything else', () => {
    expect(risErrorFrom({ code: 'Validation', message: 'not an image' }).kind).toBeNull();
    expect(risErrorFrom('command ris_search not found').kind).toBeNull();
    expect(risErrorFrom(new Error('x')).kind).toBeNull();
    expect(risErrorFrom(null).kind).toBeNull();
  });
});

describe('safeResultUrl', () => {
  it('accepts absolute http and https URLs', () => {
    expect(safeResultUrl('https://example.org/a?b=1')).toBe('https://example.org/a?b=1');
    expect(safeResultUrl('http://example.org/')).toBe('http://example.org/');
    expect(safeResultUrl('  HTTPS://Example.org/x  ')).toBe('https://example.org/x');
  });

  it('rejects other schemes', () => {
    expect(safeResultUrl('javascript:alert(1)')).toBeNull();
    expect(safeResultUrl('JavaScript:alert(1)')).toBeNull();
    expect(safeResultUrl(' javascript:alert(1)')).toBeNull();
    expect(safeResultUrl('data:text/html,<script>alert(1)</script>')).toBeNull();
    expect(safeResultUrl('file:///etc/passwd')).toBeNull();
    expect(safeResultUrl('ftp://example.org/x')).toBeNull();
    expect(safeResultUrl('mailto:a@example.org')).toBeNull();
    expect(safeResultUrl('vbscript:x')).toBeNull();
  });

  it('rejects relative and empty URLs', () => {
    expect(safeResultUrl('/settings')).toBeNull();
    expect(safeResultUrl('example.org/page')).toBeNull();
    expect(safeResultUrl('//example.org/page')).toBeNull();
    expect(safeResultUrl('')).toBeNull();
    expect(safeResultUrl(null)).toBeNull();
    expect(safeResultUrl(undefined)).toBeNull();
  });

  it('rejects URLs with credentials', () => {
    expect(safeResultUrl('https://user:pass@example.org/')).toBeNull();
  });
});

describe('openResultUrl', () => {
  const deps = (tauri: boolean) => ({
    isTauri: () => tauri,
    shellOpen: vi.fn(async () => {}),
    windowOpen: vi.fn(),
  });

  it('opens safe URLs with the shell in the desktop app', async () => {
    const d = deps(true);
    expect(await openResultUrl('https://example.org/', d)).toBe(true);
    expect(d.shellOpen).toHaveBeenCalledWith('https://example.org/');
    expect(d.windowOpen).not.toHaveBeenCalled();
  });

  it('never falls back to the webview when the shell fails', async () => {
    const d = { ...deps(true), shellOpen: vi.fn(async () => { throw new Error('no'); }) };
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    await openResultUrl('https://example.org/', d);
    expect(d.windowOpen).not.toHaveBeenCalled();
    warn.mockRestore();
  });

  it('opens nothing for unsafe URLs', async () => {
    const d = deps(true);
    expect(await openResultUrl('javascript:alert(1)', d)).toBe(false);
    expect(d.shellOpen).not.toHaveBeenCalled();
  });
});

describe('results helpers', () => {
  const m = (matchKind: RisMatch['matchKind']): RisMatch => ({
    domain: 'example.org',
    pageUrl: 'https://example.org/',
    pageTitle: null,
    imageUrl: null,
    matchKind,
  });

  it('groups matches by kind', () => {
    const g = groupMatches([m('full'), m('similar'), m('full'), m('partial')]);
    expect(g.full).toHaveLength(2);
    expect(g.partial).toHaveLength(1);
    expect(g.similar).toHaveLength(1);
  });

  it('writes the count line', () => {
    expect(risCountLine({ total: 0, fullCount: 0, partialCount: 0, similarCount: 0 })).toBe(
      'Google found no pages with this image or similar ones.',
    );
    expect(risCountLine({ total: 1, fullCount: 1, partialCount: 0, similarCount: 0 })).toBe(
      'Google found 1 page: 1 with the same image, 0 with part of it, 0 with similar images.',
    );
  });

  it('fills the dialog body', () => {
    expect(risDialogBody('photo.jpg', '2.4 MB')).toContain('(photo.jpg, 2.4 MB)');
  });

  it('says what is removed from the copy and what still goes', () => {
    expect(RIS_REMOVED_TEXT).toContain('removes the location, camera serial numbers and Content Credentials from the copy');
    expect(RIS_REMOVED_TEXT).toContain('any caption, the time it was taken and the camera model still go to Google');
    expect(RIS_PANEL_PRIVACY).toContain('sends a copy of this image to Google');
    expect(RIS_SENDS_TO_GOOGLE).toContain('sends this image to Google');
    const body = risDialogBody('photo.jpg', '2.4 MB');
    expect(body).toContain('sends a copy of this image');
    expect(body).not.toMatch(/exactly as it is/);
    expect(body).not.toMatch(/\bauthentic/i);
  });

  it('says after the search what was removed, or that there was nothing to remove', () => {
    expect(risSentLine(true)).toContain('removed');
    expect(risSentLine(false)).toContain('had no location');
    expect(risSentLine(false)).not.toMatch(/ with the location/);
  });
});

describe('risKeystoreText', () => {
  it('names the store each platform uses', async () => {
    const m = await import('./ris');
    expect(m.risKeystoreText('macOS')).toBe(m.RIS_KEYSTORE_TEXT_MAC);
    expect(m.risKeystoreText('MacIntel')).toBe(m.RIS_KEYSTORE_TEXT_MAC);
    expect(m.risKeystoreText('Windows')).toBe(m.RIS_KEYSTORE_TEXT_WINDOWS);
    expect(m.risKeystoreText('Win32')).toBe(m.RIS_KEYSTORE_TEXT_WINDOWS);
    expect(m.risKeystoreText('Linux x86_64')).toBe(m.RIS_KEYSTORE_TEXT_LINUX);
    expect(m.risKeystoreText('Plan9')).toBe(m.RIS_KEYSTORE_TEXT_OTHER);
  });
  it('mentions Linux only in the Linux message', async () => {
    const m = await import('./ris');
    for (const t of [m.RIS_KEYSTORE_TEXT_MAC, m.RIS_KEYSTORE_TEXT_WINDOWS, m.RIS_KEYSTORE_TEXT_OTHER]) {
      expect(t).not.toMatch(/Linux|GNOME|KWallet/);
    }
  });
});
