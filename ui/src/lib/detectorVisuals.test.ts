// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import {
  ELA_BRIGHTENED_NOTE,
  ELA_CAPTION_NOT_FLAGGED,
  ELA_FLAT_NOTE,
  ELA_PICTURE_READING,
  ELA_TOO_SMALL_NOTE,
  EXPORT_PICTURE_NOTES,
  NOISE_RELATIVE_NOTE,
  elaTooSmallToShow,
  heatmapsReadme,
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

describe('elaTooSmallToShow', () => {
  // Numbers measured on the sample images (10 December 2026).
  it('is true for a camera JPEG re-saved at quality 90', () => {
    expect(elaTooSmallToShow({ maxDifference: 2, meanDifference: 0 })).toBe(true);
    expect(elaTooSmallToShow({ maxDifference: 1, meanDifference: 0.01 })).toBe(true);
  });

  it('is false for files whose picture is readable', () => {
    expect(elaTooSmallToShow({ maxDifference: 14, meanDifference: 0.55 })).toBe(false); // clean camera photo
    expect(elaTooSmallToShow({ maxDifference: 12, meanDifference: 0.24 })).toBe(false); // pasted patch
    expect(elaTooSmallToShow({ maxDifference: 7, meanDifference: 0.24 })).toBe(false); // re-saved at quality 75
  });

  it('is false for a small patch on an unchanged image, where the mean is tiny and the picture is readable', () => {
    expect(elaTooSmallToShow({ maxDifference: 45, meanDifference: 0.04 })).toBe(false);
    expect(elaTooSmallToShow({ maxDifference: 7, meanDifference: 0 })).toBe(false);
    expect(elaTooSmallToShow({ maxDifference: 3, meanDifference: 0.01 })).toBe(false);
  });

  it('leaves a file with no difference at all to its own sentence', () => {
    expect(elaTooSmallToShow({ maxDifference: 0, meanDifference: 0 })).toBe(false);
  });

  it('keeps the picture when the mean is not known', () => {
    expect(elaTooSmallToShow({ maxDifference: 14 })).toBe(false);
    expect(elaTooSmallToShow({ meanDifference: 0 })).toBe(false);
    expect(elaTooSmallToShow({})).toBe(false);
    expect(elaTooSmallToShow(null)).toBe(false);
  });
});

describe('pictures in the PDF report and the ZIP export', () => {
  it('says each stretched picture is brightened or scaled for display', () => {
    expect(EXPORT_PICTURE_NOTES.ela).toMatch(/brightened for display/);
    // The ELA scale is fixed for small differences, so it is not relative.
    expect(EXPORT_PICTURE_NOTES.ela).not.toMatch(/relative|within this file/);
    expect(EXPORT_PICTURE_NOTES.noise).toMatch(/scaled for display/);
    expect(EXPORT_PICTURE_NOTES.noise).toMatch(/within this file/);
    expect(EXPORT_PICTURE_NOTES.deepfake).toMatch(/relative to this file/);
  });

  it('writes one line for each picture that is in the ZIP, and none for a missing one', () => {
    const text = heatmapsReadme(['ela.png', 'noise.png']);
    expect(text).toContain(`ela.png: ${EXPORT_PICTURE_NOTES.ela}`);
    expect(text).toContain(`noise.png: ${EXPORT_PICTURE_NOTES.noise}`);
    expect(text).not.toContain('deepfake.png');
    expect(text).not.toContain('copy_move.png');
  });

  it('says so in the ZIP when the ELA differences are too small to show', () => {
    const text = heatmapsReadme(['ela.png'], true);
    expect(text).toContain(`ela.png: ${ELA_TOO_SMALL_NOTE}`);
    expect(text).not.toContain('brightened');
  });
});

describe('noise and ELA wording', () => {
  it('says the noise colours are relative to this picture', () => {
    expect(NOISE_RELATIVE_NOTE).toBe(
      'Colours compare the blocks within this picture. They do not show how much grain the photo has.',
    );
  });

  it('does not claim that nothing stands out in an ELA picture', () => {
    for (const line of [ELA_PICTURE_READING, ELA_CAPTION_NOT_FLAGGED]) {
      expect(line).not.toMatch(/stand out|no significant|nothing/i);
    }
    expect(ELA_PICTURE_READING).toMatch(/alone cannot show that a file was edited/);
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
    ELA_BRIGHTENED_NOTE,
    ELA_PICTURE_READING,
    ELA_CAPTION_NOT_FLAGGED,
    ELA_TOO_SMALL_NOTE,
    NOISE_RELATIVE_NOTE,
    ...Object.values(EXPORT_PICTURE_NOTES),
    heatmapsReadme(['ela.png', 'noise.png', 'copy_move.png', 'deepfake.png']),
    elaNotRunNote(png, 'a.png') ?? '',
  ];

  it('uses no em dash and none of the words Trace does not say', () => {
    for (const line of lines) {
      expect(line).not.toMatch(/—|–/);
      expect(line).not.toMatch(/\b(verif\w*|prove\w*|guarantee\w*|authentic\w*|fake\w*|compliant|only|first)\b/i);
    }
  });
});
