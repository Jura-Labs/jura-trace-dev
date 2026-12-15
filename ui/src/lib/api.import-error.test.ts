// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest';
import { parseAppError } from './api';

const TOO_LARGE =
  'This image is too large to check (50000 \u00d7 50000, 2500 megapixels). Jura Trace checks images up to 179 megapixels.';

describe('the size refusal reaches the screen as written', () => {
  it('reads the message from a Validation error object', () => {
    expect(parseAppError({ code: 'Validation', message: TOO_LARGE })).toEqual({
      code: 'Validation',
      message: TOO_LARGE,
    });
  });

  it('follows the copy rules', () => {
    const lower = TOO_LARGE.toLowerCase();
    for (const banned of ['verif', 'prove', 'guarantee', 'authentic', 'fake', '\u2014', ' - ']) {
      expect(lower).not.toContain(banned);
    }
  });
});
