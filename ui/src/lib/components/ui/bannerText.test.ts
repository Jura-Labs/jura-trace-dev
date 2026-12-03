// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { stripLeadingLabel } from './bannerText';

describe('stripLeadingLabel', () => {
  it('drops a leading error label', () => {
    expect(stripLeadingLabel('Error: file not found')).toBe('File not found');
    expect(stripLeadingLabel('Verification failed: the engine stopped')).toBe('The engine stopped');
  });
  it('keeps a message without a label', () => {
    expect(stripLeadingLabel('The file could not be read.')).toBe('The file could not be read.');
  });
  it('keeps a colon later in the sentence', () => {
    expect(stripLeadingLabel('Could not open the file: it is locked.')).toBe('Could not open the file: it is locked.');
  });
});
