// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest';
import { oversizeSkipFor, skippedFilesNotice } from './skippedFiles';

const SIDE = 'Too large to check: over 20,000 pixels on one side';
const TOTAL = 'Too large to check: over 179 megapixels in total';

describe('the end-of-run notice for skipped files', () => {
  it('shows nothing when no file was skipped', () => {
    expect(skippedFilesNotice([])).toBeNull();
    expect(skippedFilesNotice(null)).toBeNull();
    expect(skippedFilesNotice(undefined)).toBeNull();
  });

  it('names the one file and why', () => {
    expect(skippedFilesNotice([{ fileName: 'big.png', reason: SIDE }])).toEqual({
      heading: '1 file was skipped',
      lines: [`big.png (${SIDE})`],
    });
  });

  it('counts and lists several files', () => {
    const n = skippedFilesNotice([
      { fileName: 'a.png', reason: SIDE },
      { fileName: 'b.jpg', reason: TOTAL },
      { fileName: 'c.tif', reason: SIDE },
    ]);
    expect(n?.heading).toBe('3 files were skipped');
    expect(n?.lines).toEqual([`a.png (${SIDE})`, `b.jpg (${TOTAL})`, `c.tif (${SIDE})`]);
  });

  it('follows the copy rules', () => {
    const n = skippedFilesNotice([{ fileName: 'a.png', reason: SIDE }, { fileName: 'b.png', reason: TOTAL }])!;
    const text = [n.heading, ...n.lines].join(' ').toLowerCase();
    for (const banned of ['verif', 'prove', 'authentic', 'fake', '—', ' - ']) {
      expect(text).not.toContain(banned);
    }
  });
});

describe('a Check batch row that failed for its size', () => {
  it('reads the side limit from the message', () => {
    const msg =
      'This image is too large to check (25000 × 100, 2.5 megapixels). Jura Trace checks images up to 179 megapixels and 20,000 pixels on a side.';
    expect(oversizeSkipFor('w.png', msg)).toEqual({ fileName: 'w.png', reason: SIDE });
  });

  it('reads the total limit from the message', () => {
    const msg =
      'This image is too large to check (19000 × 19000, 361 megapixels). Jura Trace checks images up to 179 megapixels.';
    expect(oversizeSkipFor('h.png', msg)).toEqual({ fileName: 'h.png', reason: TOTAL });
  });

  it('ignores any other failure', () => {
    expect(oversizeSkipFor('x.png', 'The analysis engine is not running')).toBeNull();
    expect(oversizeSkipFor('x.png', null)).toBeNull();
  });
});
