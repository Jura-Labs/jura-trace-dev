// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import {
  ELA_FLAT_NOTE,
  NOISE_NO_PICTURE_NOTE,
  NOISE_PICTURE_GUIDE,
  PICTURE_GONE_NOTE,
  PREVIEW_FAILED_NOTE,
  SCALED_PICTURE_NOTE,
  elaNotRunNote,
  isJpegName,
} from './detectorVisuals';

const png = { contentType: 'image', noiseResult: { score: 0.2 } };

describe('elaNotRunNote', () => {
  it('says why a PNG has no ELA picture', () => {
    expect(elaNotRunNote(png, 'ai-generated-openai.png')).toBe(
      'Error level analysis (ELA) was not run, so there is no ELA picture. ' +
        'ELA looks at how a JPEG was compressed, and this file is not a JPEG.',
    );
  });

  it('is silent when ELA ran', () => {
    expect(elaNotRunNote({ ...png, elaResult: { score: 0.02 } }, 'photo.png')).toBeNull();
  });

  it('is silent for a JPEG name, where a missing ELA has another cause', () => {
    expect(elaNotRunNote(png, 'photo.jpg')).toBeNull();
    expect(elaNotRunNote(png, 'PHOTO.JPEG')).toBeNull();
  });

  it('is silent when ELA failed, which the failed-checks note covers', () => {
    expect(elaNotRunNote({ ...png, failedDetectors: ['ela'] }, 'photo.png')).toBeNull();
  });

  it('is silent when no Analysis Engine check ran, or the file is not an image', () => {
    expect(elaNotRunNote({ contentType: 'image' }, 'photo.png')).toBeNull();
    expect(elaNotRunNote({ ...png, contentType: 'document' }, 'report.pdf')).toBeNull();
    expect(elaNotRunNote(null, 'photo.png')).toBeNull();
    expect(elaNotRunNote(png, null)).toBeNull();
  });
});

describe('isJpegName', () => {
  it('reads the extension, whatever its case', () => {
    expect(isJpegName('a.jpg')).toBe(true);
    expect(isJpegName('a.JPEG')).toBe(true);
    expect(isJpegName('a.jpg.png')).toBe(false);
    expect(isJpegName(null)).toBe(false);
  });
});

describe('wording', () => {
  const lines = [
    SCALED_PICTURE_NOTE,
    PICTURE_GONE_NOTE,
    PREVIEW_FAILED_NOTE,
    NOISE_PICTURE_GUIDE,
    NOISE_NO_PICTURE_NOTE,
    ELA_FLAT_NOTE,
    elaNotRunNote(png, 'a.png') ?? '',
  ];

  it('uses no em dash and none of the words Trace does not say', () => {
    for (const line of lines) {
      expect(line).not.toMatch(/—|–/);
      expect(line).not.toMatch(/\b(verif\w*|prove\w*|guarantee\w*|authentic\w*|fake\w*|compliant|only|first)\b/i);
    }
  });
});
