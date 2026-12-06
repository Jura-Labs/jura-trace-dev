// SPDX-License-Identifier: AGPL-3.0-or-later
// W48-17 P8: one set of status words for the rows and the card headers.

import { describe, expect, it } from 'vitest';
import {
  ALL_STATUS_WORDS,
  cardStatusClass,
  cardStatusLabel,
  credentialsRowState,
  credentialsStatusClass,
  credentialsStatusLabel,
  type CredentialsRowState,
} from './scoring';

describe('detector status words', () => {
  it('maps each check state to one word', () => {
    expect(cardStatusLabel('concern')).toBe('Flagged');
    expect(cardStatusLabel('clear')).toBe('Nothing flagged');
    expect(cardStatusLabel('inconclusive')).toBe('Inconclusive');
    expect(cardStatusLabel('not-run')).toBe('Not checked');
  });

  it('is amber only for Flagged and never green', () => {
    expect(cardStatusClass('concern')).toContain('amber');
    for (const st of ['clear', 'inconclusive', 'not-run'] as const) {
      expect(cardStatusClass(st)).not.toMatch(/amber|cinnabar|malachite/);
    }
  });
});

describe('Content Credentials row state', () => {
  const run = { detectorsRun: ['c2pa'] };

  // Trap 1: none present must read "Not found", not "Not checked".
  it('reads Not found when the check ran and found none', () => {
    const st = credentialsRowState({ ...run, c2paValid: null }, 'none');
    expect(st).toBe('none');
    expect(credentialsStatusLabel(st)).toBe('Not found');
    expect(credentialsStatusClass(st)).not.toMatch(/amber|cinnabar/);
  });

  it('also reads Not found from the credentials block alone', () => {
    expect(credentialsRowState({ credentials: { state: 'none', remoteUrl: null } }, 'none')).toBe('none');
  });

  it('reads Not checked when the check did not run', () => {
    const st = credentialsRowState({ detectorsRun: ['ela'], c2paValid: null }, 'none');
    expect(credentialsStatusLabel(st)).toBe('Not checked');
  });

  // Trap 2: a failed signature is the only cinnabar status.
  it('reads Signature failed in cinnabar when the signature fails', () => {
    const st = credentialsRowState({ ...run, c2paValid: false }, 'invalid');
    expect(credentialsStatusLabel(st)).toBe('Signature failed');
    expect(credentialsStatusClass(st)).toContain('cinnabar');
  });

  // Trap 3: own install is valid and lapis, never amber (#305).
  it('reads Signature valid in lapis for a signature made on this computer', () => {
    const st = credentialsRowState({ ...run, c2paValid: true }, 'own');
    expect(st).toBe('own');
    expect(credentialsStatusLabel(st)).toBe('Signature valid');
    expect(credentialsStatusClass(st)).toContain('lapis');
  });

  it('marks an unlisted signer amber, with Signature valid (#305)', () => {
    const st = credentialsRowState({ ...run, c2paValid: true }, 'untrusted');
    expect(credentialsStatusLabel(st)).toBe('Signature valid');
    expect(credentialsStatusClass(st)).toContain('amber');
  });

  it('keeps a listed signer neutral, and amber when the credentials say AI', () => {
    const st = credentialsRowState({ ...run, c2paValid: true }, 'valid');
    expect(st).toBe('trusted');
    expect(credentialsStatusClass(st)).not.toMatch(/amber|cinnabar|malachite/);
    expect(credentialsStatusClass(st, true)).toContain('amber');
  });

  // Trap 4: credentials kept online and not fetched are Not checked, not a warning.
  it('reads Not checked for online credentials not fetched in Standard mode', () => {
    const st = credentialsRowState(
      { ...run, c2paValid: null, credentials: { state: 'remoteNotFetched', remoteUrl: 'https://example.org/m' } },
      'none',
    );
    expect(st).toBe('not-fetched');
    expect(credentialsStatusLabel(st)).toBe('Not checked');
    expect(credentialsStatusClass(st)).not.toMatch(/amber|cinnabar/);
  });

  it('separates the other online cases', () => {
    const online = (state: string) =>
      credentialsRowState({ ...run, credentials: { state, remoteUrl: 'https://example.org/m' } }, 'none');
    expect(credentialsStatusLabel(online('valid'))).toBe('Found');
    expect(credentialsStatusLabel(online('invalid'))).toBe('Signature failed');
    expect(credentialsStatusLabel(online('remoteUnavailable'))).toBe('Could not be read');
  });

  it('reads Could not be read when the credentials are present but unreadable', () => {
    const st = credentialsRowState({ ...run, credentials: { state: 'unreadable', remoteUrl: null } }, 'none');
    expect(credentialsStatusLabel(st)).toBe('Could not be read');
    expect(credentialsStatusClass(st)).not.toMatch(/amber|cinnabar/);
  });

  it('reads Could not be read from a read error alone', () => {
    expect(credentialsRowState({ ...run, c2paValid: null, c2paReadError: 'x' }, 'none')).toBe('unread');
  });

  it('reads Not checked with no result', () => {
    expect(credentialsRowState(null, null)).toBe('not-checked');
  });
});

describe('status vocabulary', () => {
  it('uses only the decision 4 words', () => {
    const allowed = [
      'Found', 'Not found', 'Could not be read', 'Not checked', 'Signature valid', 'Signature failed',
      'Signer on a trust list', 'Signer not on a trust list',
      'Flagged', 'Nothing flagged', 'Inconclusive',
    ];
    expect([...ALL_STATUS_WORDS].sort()).toEqual([...allowed].sort());
  });

  it('never uses the old labels', () => {
    const states: CredentialsRowState[] = [
      'trusted', 'own', 'untrusted', 'invalid', 'none', 'unread', 'not-fetched', 'fetched', 'fetched-invalid', 'not-checked',
    ];
    for (const st of states) expect(credentialsStatusLabel(st)).not.toMatch(/^(Clear|Not run|Concern)$/);
  });
});
