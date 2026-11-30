// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { failedDetectorLabel, failedDetectorsNote } from './failedDetectors';

describe('failedDetectorsNote', () => {
  it('is null when nothing failed', () => {
    expect(failedDetectorsNote(undefined)).toBeNull();
    expect(failedDetectorsNote([])).toBeNull();
  });

  it('names one check', () => {
    expect(failedDetectorsNote(['dct'])).toBe(
      'Not checked: DCT analysis. This check did not finish, so the score was worked out without it.'
    );
  });

  it('names several checks in order', () => {
    expect(failedDetectorsNote(['segmented_ela', 'dct'])).toBe(
      'Not checked: Segmented error level analysis, DCT analysis. These checks did not finish, so the score was worked out without them.'
    );
  });

  it('shows an unknown id as it is', () => {
    expect(failedDetectorLabel('future_detector')).toBe('future_detector');
  });
});
