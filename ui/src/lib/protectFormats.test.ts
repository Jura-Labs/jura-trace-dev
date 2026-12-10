// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest';
import { PROTECT_DROP_HINT, isProtectable, protectRefusal, splitProtectable } from './protectFormats';

describe('isProtectable', () => {
  it('takes the four signing formats and BMP, in any case', () => {
    for (const name of ['a.jpg', 'a.JPEG', 'b.png', 'c.tif', 'c.tiff', 'd.webp', 'e.bmp', 'C:\\x\\F.PNG']) {
      expect(isProtectable(name), name).toBe(true);
    }
  });

  it('refuses PDFs, HEIC, AVIF, video, audio and files with no extension', () => {
    for (const name of ['r.pdf', 'p.heic', 'p.heif', 'p.avif', 'v.mp4', 'v.mov', 's.wav', 'l.docx', 'noext', '.png']) {
      expect(isProtectable(name), name).toBe(false);
    }
  });
});

describe('protectRefusal', () => {
  it('says nothing when every file was taken', () => {
    expect(protectRefusal(splitProtectable(['/a/one.jpg', '/a/two.bmp']).refused)).toBeNull();
  });

  it('offers to check one refused PDF', () => {
    const { accepted, refused } = splitProtectable(['/a/one.jpg', '/a/report.pdf']);
    expect(accepted).toEqual(['/a/one.jpg']);
    expect(protectRefusal(refused)).toEqual({
      message: 'Jura Trace protects images only. You can still check this PDF on the Check page.',
      files: [{ filePath: '/a/report.pdf', fileName: 'report.pdf', checkable: true }],
    });
  });

  it('offers to check a HEIC file', () => {
    const r = protectRefusal(splitProtectable(['/a/photo.heic']).refused);
    expect(r?.message).toBe('Jura Trace protects images only. You can still check this file on the Check page.');
    expect(r?.files.map((f) => f.fileName)).toEqual(['photo.heic']);
  });

  it('offers no Check for a video, which the Check page does not read', () => {
    expect(protectRefusal(splitProtectable(['/a/clip.mp4']).refused)).toEqual({
      message: 'Jura Trace protects images only.',
      files: [],
    });
  });

  it('offers a Check for each refused file the Check page reads', () => {
    const r = protectRefusal(splitProtectable(['/a/one.pdf', '/a/two.avif']).refused);
    expect(r?.message).toBe('Jura Trace protects images only. You can still check these files on the Check page.');
    expect(r?.files.map((f) => f.fileName)).toEqual(['one.pdf', 'two.avif']);

    const mixed = protectRefusal(splitProtectable(['/a/one.pdf', '/a/clip.mp4']).refused);
    expect(mixed?.message).toBe('Jura Trace protects images only. You can still check some of these files on the Check page.');
    expect(mixed?.files.map((f) => f.fileName)).toEqual(['one.pdf']);
  });
});

describe('copy', () => {
  it('uses none of the words the copy rules forbid', () => {
    const text = [
      PROTECT_DROP_HINT,
      protectRefusal(splitProtectable(['a.pdf', 'b.heic', 'c.mp4']).refused)?.message ?? '',
    ].join(' ');
    expect(text).not.toMatch(/verif|prove|guarantee|authentic|fake|compliant|\bfirst\b|—/i);
  });
});
