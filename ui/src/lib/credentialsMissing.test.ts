// SPDX-License-Identifier: AGPL-3.0-or-later
// v1.3.0 credentials-missing panel: each clue on its own, never added up.

import { describe, expect, it } from 'vitest';
import { CLUES, clueStatuses } from './credentialsMissing';
import panelSource from './components/CredentialsMissingPanel.svelte?raw';

const base = {
  watermark: null, registerMatch: false, library: 'idle', libraryMatches: 0,
  risSearched: false, probablyStripped: null, fileStatus: 'Not checked',
} as const;

describe('credentials-missing clues', () => {
  it('lists the six approved clues in order', () => {
    expect(CLUES.map((c) => c.title)).toEqual([
      'Watermark', 'Your register', 'Match in your library', 'Reverse image search', 'Signs of a shared copy', 'File details',
    ]);
  });

  it('gives each clue its own result', () => {
    const s = clueStatuses({ ...base, watermark: 'matched', registerMatch: true, library: 'done', libraryMatches: 0, probablyStripped: true, fileStatus: 'Inconclusive' });
    expect(s).toEqual({
      watermark: 'Found', register: 'Found', library: 'Not found', ris: 'Not checked', shared: 'Found', file: 'Inconclusive',
    });
    expect(clueStatuses({ ...base, watermark: 'noMark' }).watermark).toBe('Not found');
    expect(clueStatuses({ ...base, watermark: 'notMatched' }).register).toBe('Not found');
    expect(clueStatuses({ ...base, risSearched: true }).ris).toBe('');
  });

  it('describes the shared-copy clue as the backend tests it, a JPEG with no camera details and no credentials', () => {
    // src-tauri/src/verify/credentials.rs: probably_stripped is a JPEG image
    // with no EXIF and no Content Credentials. Nothing measures size.
    const shared = CLUES.find((c) => c.id === 'shared')!;
    expect(shared.canShow).toMatch(/JPEG/);
    expect(shared.canShow).toMatch(/no camera details/);
    expect(shared.canShow).toMatch(/no Content Credentials/);
    expect(shared.canShow).not.toMatch(/shr[iu]nk|smaller|resiz/i);
  });

  it('has no total, colour or score', () => {
    // Only the link uses lapis; nothing carries a band or warning colour.
    expect(panelSource).not.toMatch(/amber|cinnabar|malachite/);
    expect(panelSource.replace(/<!--[\s\S]*?-->/g, '')).not.toMatch(/\bscore\b|\btotal\b/i);
  });
});
