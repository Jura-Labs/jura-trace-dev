/**
 * JPEG quality from the file's own quantisation table (v1.3.0 provenance
 * review A6). Mirrors `estimate_jpeg_quality` in `src-tauri/src/metadata.rs`.
 *
 * Worked out here from the stored luminance table rather than read from
 * `estimatedQuality`, because results saved before v1.3.0 carry the old
 * estimate, which was about 100 minus the true quality.
 */

/** Natural (row-major) index of each value in the zigzag order a file stores. */
const ZIGZAG_TO_NATURAL = [
  0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
  13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52,
  45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/** libjpeg's luminance table at quality 50, natural order. */
const IJG_LUMA_Q50 = [
  16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
  14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
  92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

/** The luminance table libjpeg writes at `quality`, natural order. */
export function ijgLumaTable(quality: number): number[] {
  const q = Math.min(100, Math.max(1, Math.round(quality)));
  const scale = q < 50 ? Math.floor(5000 / q) : 200 - 2 * q;
  return IJG_LUMA_Q50.map((b) => Math.min(255, Math.max(1, Math.floor((b * scale + 50) / 100))));
}

/**
 * The libjpeg quality (1 to 100) whose table is closest to `luminance`, a
 * table in the zigzag order the file stores it in. `null` when there is no
 * 64-value table.
 */
export function jpegQualityFromTable(luminance: readonly number[] | null | undefined): number | null {
  if (!luminance || luminance.length !== 64) return null;
  const natural = new Array<number>(64);
  luminance.forEach((v, zz) => {
    natural[ZIGZAG_TO_NATURAL[zz]] = v;
  });
  let best = 100;
  let bestErr = Infinity;
  for (let q = 100; q >= 1; q--) {
    const t = ijgLumaTable(q);
    let err = 0;
    for (let i = 0; i < 64; i++) err += Math.abs(t[i] - natural[i]);
    if (err < bestErr) {
      bestErr = err;
      best = q;
    }
  }
  return best;
}

/** Below this, the result says the JPEG was saved at low quality. */
export const LOW_JPEG_QUALITY = 50;

/** The limitation line for a JPEG saved at low quality, or `null`. */
export function lowJpegQualityLine(quality: number | null): string | null {
  if (quality == null || quality >= LOW_JPEG_QUALITY) return null;
  return `This JPEG was saved at low quality (about ${quality} out of 100). Strong compression reduces what ELA, noise analysis and JPEG ghost detection can see.`;
}
