// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Tests for the format gate shared by the file picker and both
 * drag-and-drop paths on the Verify page.
 *
 * Run with: cd ui && npm test
 */
import { describe, expect, it } from 'vitest';
import { SUPPORTED_EXTENSIONS, SUPPORTED_FORMATS_LABEL, isSupportedFile } from './supportedFormats';

describe('isSupportedFile — accepts what v1.0 verifies', () => {
  it('accepts every extension in the supported list', () => {
    for (const ext of SUPPORTED_EXTENSIONS) {
      expect(isSupportedFile(`photo.${ext}`)).toBe(true);
    }
  });

  it('is case insensitive, because file systems are not consistent', () => {
    expect(isSupportedFile('PHOTO.JPG')).toBe(true);
    expect(isSupportedFile('photo.JpEg')).toBe(true);
    expect(isSupportedFile('IMG_0001.HEIC')).toBe(true);
  });

  it('handles full paths on both separators', () => {
    expect(isSupportedFile('/Users/paul/Pictures/evidence.png')).toBe(true);
    expect(isSupportedFile('C:\\Users\\paul\\Pictures\\evidence.png')).toBe(true);
  });
});

describe('isSupportedFile — PDFs (B5 document mode)', () => {
  // PDFs returned in B5 as read only document mode. The picker, both single
  // drops and the batch drop all read this rule.
  it('accepts PDFs, in any case', () => {
    expect(isSupportedFile('report.pdf')).toBe(true);
    expect(isSupportedFile('/tmp/scan.PDF')).toBe(true);
  });

  it('labels PDF in the user-facing list', () => {
    expect(SUPPORTED_FORMATS_LABEL).toContain('PDF');
  });
});

describe('isSupportedFile — rejects what Jura Trace does not verify', () => {
  it('accepts MP4, MOV, M4A and DNG for a Content Credentials read (v1.3.x)', () => {
    for (const name of ['clip.mp4', 'CLIP.MOV', 'note.m4a', 'shot.DNG']) {
      expect(isSupportedFile(name)).toBe(true);
    }
    expect(SUPPORTED_FORMATS_LABEL).toContain('Content Credentials only');
  });

  it('still rejects other video and audio', () => {
    for (const name of ['clip.mkv', 'clip.webm', 'take.wav', 'take.mp3', 'voice.opus', 'voice.ogg']) {
      expect(isSupportedFile(name)).toBe(false);
    }
  });

  it('rejects office documents and archives', () => {
    for (const name of ['notes.docx', 'sheet.xlsx', 'bundle.zip', 'proof.zip']) {
      expect(isSupportedFile(name)).toBe(false);
    }
  });

  it('rejects executables, which a drop handler must never pass on', () => {
    for (const name of ['setup.exe', 'installer.msi', 'script.sh', 'payload.dll']) {
      expect(isSupportedFile(name)).toBe(false);
    }
  });

  it('rejects names with no extension at all', () => {
    expect(isSupportedFile('README')).toBe(false);
    expect(isSupportedFile('')).toBe(false);
    expect(isSupportedFile('/tmp/no-extension-here')).toBe(false);
  });

  it('rejects a dotfile with no real extension', () => {
    expect(isSupportedFile('.gitignore')).toBe(false);
    expect(isSupportedFile('/home/paul/.bashrc')).toBe(false);
  });

  it('judges by the final extension, not an earlier one', () => {
    // A file called photo.exe.pdf is a PDF, and photo.pdf.exe is not.
    expect(isSupportedFile('photo.exe.pdf')).toBe(true);
    expect(isSupportedFile('photo.pdf.exe')).toBe(false);
    // And archive.zip.png is, as far as this gate is concerned, a PNG. The
    // Rust format router sniffs the real content afterwards; this gate only
    // decides which pipeline the file is offered to.
    expect(isSupportedFile('archive.zip.png')).toBe(true);
  });
});
