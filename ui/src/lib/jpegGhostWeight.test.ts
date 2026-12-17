// SPDX-License-Identifier: AGPL-3.0-or-later
// W48-17: the JPEG ghost weight shown on the result row matches trust.rs.

import { describe, expect, it } from 'vitest';
import { jpegGhostWeight } from './scoring';

describe('jpegGhostWeight', () => {
  it('is 0.5 when the band is unknown', () => {
    expect(jpegGhostWeight(null)).toBe(0.5);
    expect(jpegGhostWeight(undefined)).toBe(0.5);
  });
  it('scales with the band', () => {
    expect(jpegGhostWeight(95)).toBeCloseTo(0.475);
    expect(jpegGhostWeight(75)).toBeCloseTo(0.375);
  });
  it('has a floor of 0.15', () => {
    expect(jpegGhostWeight(30)).toBeCloseTo(0.15);
    expect(jpegGhostWeight(20)).toBeCloseTo(0.15);
  });
});
