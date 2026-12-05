import { describe, expect, it } from 'vitest';
import { ijgLumaTable, jpegQualityFromTable, lowJpegQualityLine } from './jpegQuality';

const ZZ = [
  0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
  13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52,
  45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
const stored = (q: number) => {
  const t = ijgLumaTable(q);
  return ZZ.map((n) => t[n]);
};

describe('jpegQualityFromTable', () => {
  it('matches the tables measured on real shared copies', () => {
    expect(ijgLumaTable(75).slice(0, 4)).toEqual([8, 6, 5, 8]);
    expect(ijgLumaTable(70).slice(0, 4)).toEqual([10, 7, 6, 10]);
  });

  it('reads each standard table back as its quality, not 100 minus it', () => {
    for (const q of [10, 30, 50, 70, 75, 80, 87, 95]) {
      expect(jpegQualityFromTable(stored(q))).toBe(q);
    }
  });

  it('gives null without a full table', () => {
    expect(jpegQualityFromTable(null)).toBeNull();
    expect(jpegQualityFromTable([1, 2, 3])).toBeNull();
  });
});

describe('lowJpegQualityLine', () => {
  it('says nothing for a normal shared copy at Q70 or Q75', () => {
    expect(lowJpegQualityLine(75)).toBeNull();
    expect(lowJpegQualityLine(70)).toBeNull();
    expect(lowJpegQualityLine(null)).toBeNull();
  });

  it('names the quality when it is low, without claiming more', () => {
    const line = lowJpegQualityLine(30)!;
    expect(line).toContain('about 30 out of 100');
    expect(line).not.toMatch(/heavily|verify|prove|guarantee/i);
  });
});
