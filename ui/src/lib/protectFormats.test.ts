// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest';
import { FINGERPRINT_WAITING, PROTECT_DROP_HINT, fingerprintOnlyNote, isProtectable, protectRefusal, splitProtectable } from './protectFormats';

describe('isProtectable', () => {
  it('takes the four signing formats, BMP, HEIC and AVIF, in any case', () => {
    for (const name of ['a.jpg', 'a.JPEG', 'b.png', 'c.tif', 'c.tiff', 'd.webp', 'e.bmp', 'p.heic', 'p.HEIF', 'p.avif', 'C:\\x\\F.PNG']) {
      expect(isProtectable(name), name).toBe(true);
    }
  });

  it('refuses PDFs, GIF, video, audio and files with no extension', () => {
    for (const name of ['r.pdf', 'g.gif', 'j.jfif', 'v.mp4', 'v.mov', 's.wav', 'l.docx', 'noext', '.png']) {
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

  it('takes a HEIC and an AVIF file without a refusal', () => {
    const { accepted, refused } = splitProtectable(['/a/photo.heic', '/a/b.avif']);
    expect(accepted).toEqual(['/a/photo.heic', '/a/b.avif']);
    expect(protectRefusal(refused)).toBeNull();
  });

  it('offers no Check for a video the Check page does not read', () => {
    expect(protectRefusal(splitProtectable(['/a/clip.mkv']).refused)).toEqual({
      message: 'Jura Trace protects images only.',
      files: [],
    });
  });

  it('offers a Check for an MP4, which the Check page reads for Content Credentials', () => {
    const r = protectRefusal(splitProtectable(['/a/clip.mp4']).refused);
    expect(r?.message).toBe('Jura Trace protects images only. You can still check this file on the Check page.');
    expect(r?.files.map((f) => f.fileName)).toEqual(['clip.mp4']);
  });

  it('offers a Check for each refused file the Check page reads', () => {
    const r = protectRefusal(splitProtectable(['/a/one.pdf', '/a/two.PDF']).refused);
    expect(r?.message).toBe('Jura Trace protects images only. You can still check these files on the Check page.');
    expect(r?.files.map((f) => f.fileName)).toEqual(['one.pdf', 'two.PDF']);

    const mixed = protectRefusal(splitProtectable(['/a/one.pdf', '/a/clip.mkv']).refused);
    expect(mixed?.message).toBe('Jura Trace protects images only. You can still check some of these files on the Check page.');
    expect(mixed?.files.map((f) => f.fileName)).toEqual(['one.pdf']);
  });
});

describe('fingerprintOnlyNote', () => {
  it('names HEIC and AVIF rows, read from the MIME type', () => {
    expect(fingerprintOnlyNote({ mimeType: 'image/heif', fileName: 'IMG_1.HEIC' })).toBe(
      'HEIC files can be fingerprinted but not signed or watermarked.',
    );
    expect(fingerprintOnlyNote({ mimeType: 'image/heic', fileName: 'x' })).toBe(
      'HEIC files can be fingerprinted but not signed or watermarked.',
    );
    expect(fingerprintOnlyNote({ mimeType: 'image/avif', fileName: 'a.avif' })).toBe(
      'AVIF files can be fingerprinted but not signed or watermarked.',
    );
  });

  it('says nothing for other files, whatever the name', () => {
    expect(fingerprintOnlyNote({ mimeType: 'image/jpeg', fileName: 'a.jpg' })).toBeNull();
    expect(fingerprintOnlyNote({ mimeType: 'image/jpeg', fileName: 'renamed.heic' })).toBeNull();
  });
});

describe('copy', () => {
  it('uses none of the words the copy rules forbid', () => {
    const text = [
      PROTECT_DROP_HINT,
      FINGERPRINT_WAITING,
      fingerprintOnlyNote({ mimeType: 'image/avif', fileName: 'a.avif' }) ?? '',
      protectRefusal(splitProtectable(['a.pdf', 'b.heic', 'c.mp4']).refused)?.message ?? '',
    ].join(' ');
    expect(text).not.toMatch(/verif|prove|guarantee|authentic|fake|compliant|\bfirst\b|—/i);
  });
});
