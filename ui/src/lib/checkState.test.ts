// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { cardState, checkState, dotFor } from './scoring';
import { nextStepFor, gbmSignalLabel } from './resultWording';

const ctx = { aiSuppressed: false, c2paDeclaresAi: false, c2paSeal: null };

describe('checkState', () => {
  it('is not-run without a result', () => {
    expect(checkState(null, 'ela', ctx)).toBe('not-run');
  });
  it('never calls thin EXIF clear', () => {
    expect(checkState({ exifAnalysis: { findings: [] } }, 'exif_anomaly', ctx)).toBe('inconclusive');
  });
  it('does not call EXIF clear on make and model alone (v1.3.0)', () => {
    const r = { exifAnalysis: { findings: [] }, imageMetadata: { cameraMake: 'X', cameraModel: 'Y' } };
    expect(checkState(r, 'exif_anomaly', ctx)).toBe('inconclusive');
  });
  it('calls EXIF with make, model and the exposure record clear', () => {
    const r = {
      exifAnalysis: { findings: [] },
      imageMetadata: {
        cameraMake: 'X', cameraModel: 'Y', exposureTime: '1/120', fNumber: 'f/1.8',
        iso: 100, focalLength: '4.7 mm', datetimeOriginal: '2025:03:14 10:22:31'
      }
    };
    expect(checkState(r, 'exif_anomaly', ctx)).toBe('clear');
  });
  it('treats valid credentials that declare AI as a concern, shown amber', () => {
    const r = { c2paValid: true };
    const ai = { ...ctx, c2paDeclaresAi: true };
    expect(checkState(r, 'c2pa', ai)).toBe('concern');
    expect(dotFor(r, 'c2pa', ai)).toBe('concern');
  });
  it('treats valid credentials from a signer no trust list vouches for as a concern (#305)', () => {
    const r = { c2paValid: true };
    expect(checkState(r, 'c2pa', { ...ctx, c2paSeal: 'untrusted' })).toBe('concern');
    expect(dotFor(r, 'c2pa', { ...ctx, c2paSeal: 'untrusted' })).toBe('concern');
  });
  it('treats valid credentials signed on this computer as clear (#305)', () => {
    expect(checkState({ c2paValid: true }, 'c2pa', { ...ctx, c2paSeal: 'own' })).toBe('clear');
  });
  it('treats valid credentials from a trust-listed signer as clear', () => {
    expect(checkState({ c2paValid: true }, 'c2pa', { ...ctx, c2paSeal: 'valid' })).toBe('clear');
  });
  it('treats an invalid signature as a concern, shown red', () => {
    const r = { c2paValid: false };
    expect(checkState(r, 'c2pa', ctx)).toBe('concern');
    expect(dotFor(r, 'c2pa', ctx)).toBe('suspicious');
  });
  it('reads no credentials as not run', () => {
    expect(checkState({ c2paValid: null }, 'c2pa', ctx)).toBe('not-run');
  });
  it('suppresses the AI checks when unsuitable', () => {
    const r = { deepfakeResult: { verdictLevel: 'synthetic' } };
    expect(checkState(r, 'deepfake', { ...ctx, aiSuppressed: true })).toBe('not-run');
    expect(dotFor(r, 'deepfake', { ...ctx, aiSuppressed: true })).toBe('suppressed');
  });
  it('makes a card inconclusive, not clear, when one check is inconclusive', () => {
    const r = { exifAnalysis: { findings: [] }, c2paValid: true };
    expect(cardState(r, ['exif_anomaly', 'c2pa'], ctx)).toBe('inconclusive');
  });
  it('makes a card a concern if any check raised one', () => {
    const r = { elaResult: { suspicious: false }, noiseResult: { suspicious: true } };
    expect(cardState(r, ['ela', 'noise'], ctx)).toBe('concern');
  });
});

describe('result wording', () => {
  it('has a next step for every band', () => {
    for (const lv of ['high', 'medium', 'low', 'inconclusive']) expect(nextStepFor(lv)).toBeTruthy();
    expect(nextStepFor(null)).toBeNull();
  });
  it('falls back to the id for an unknown signal', () => {
    expect(gbmSignalLabel('vae_grid_artefacts')).toBe('Grid pattern left by AI image tools');
    expect(gbmSignalLabel('new_signal')).toBe('new_signal');
  });
});
