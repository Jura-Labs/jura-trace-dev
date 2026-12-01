// SPDX-License-Identifier: AGPL-3.0-or-later
//
// v1.3.0 A6 (BL-DOC-007): the in-app methodology page quotes the scoring
// numbers. This test reads them from the Rust source and fails when the page
// quotes something else, so a change to a constant cannot leave the help
// behind. If it fails, change the help page (or the constant) on purpose.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const read = (p: string) => readFileSync(resolve(root, p), 'utf8');

const trust = read('src-tauri/src/verify/trust.rs');
const verdict = read('src-tauri/src/verify/verdict.rs');
const page = read('ui/src/routes/help/methodology/+page.svelte');

/** The value of `const NAME: <type> = <value>;` in Rust source. */
function constant(src: string, name: string): number {
  const m = src.match(new RegExp(`const ${name}: (?:f64|u32|u64) = ([0-9_.]+);`));
  if (!m) throw new Error(`constant ${name} not found`);
  return Number(m[1].replace(/_/g, ''));
}

const pct = (x: number) => Math.round(x * 100);

describe('help/methodology quotes the numbers the code uses', () => {
  it('band boundaries', () => {
    const trusted = pct(constant(verdict, 'BAND_TRUSTED_MIN'));
    const uncertain = pct(constant(verdict, 'BAND_UNCERTAIN_MIN'));
    expect(page).toContain(`${trusted}% to 100%`);
    expect(page).toContain(`${uncertain}% to ${trusted - 1}%`);
    expect(page).toContain(`0% to ${uncertain - 1}%`);
  });

  it('manipulation weights: ELA, noise and copy-move at 1.0, JPEG Ghost formula', () => {
    // compute_trust pushes ELA, noise and copy-move at weight 1.0.
    expect(trust.match(/manipulation_signals\.push\(\(1\.0 - s, 1\.0\)\);/g)?.length).toBe(3);
    const ghost = constant(trust, 'JPEG_GHOST_BASE_WEIGHT');
    const floor = constant(trust, 'JPEG_GHOST_QUALITY_FLOOR');
    expect(page).toContain(`${ghost} × max(quality / 100, ${floor})`);
    const weightCell = (w: string) =>
      `<td class="py-2.5 pr-6 tabular-nums font-medium text-text-light dark:text-quartz">${w}</td>`;
    expect(page).not.toContain(weightCell('2.0'));
    expect(page).toContain(weightCell(constant(trust, 'REGIONAL_DETECTOR_WEIGHT').toFixed(1)));
  });

  it('score caps', () => {
    expect(page).toContain(
      `flag anomalies in the same image, the score is capped at ${pct(constant(trust, 'COMPOSITE_EVIDENCE_CAP'))}%`
    );
    expect(page).toContain(
      `capped at ${pct(constant(trust, 'VERDICT_CEILING_SYNTHETIC_HIGH'))}% for high confidence, ` +
        `${pct(constant(trust, 'VERDICT_CEILING_SYNTHETIC_MEDIUM'))}% for medium and ` +
        `${pct(constant(trust, 'VERDICT_CEILING_SYNTHETIC_LOW'))}% for low`
    );
    expect(page).toContain(
      `"inconclusive" verdict caps the score at ${pct(constant(trust, 'VERDICT_CEILING_INCONCLUSIVE'))}%`
    );
    const minDim = constant(trust, 'LOW_RES_MIN_DIMENSION_PX');
    const minPx = constant(trust, 'LOW_RES_MIN_TOTAL_PIXELS') / 1_000_000;
    expect(page).toContain(
      `shorter edge is under ${minDim} pixels, or it has fewer than ${minPx} million pixels in total, ` +
        `the score is capped at ${pct(constant(trust, 'LOW_RESOLUTION_CAP'))}%`
    );
    expect(page).toContain(
      `the score is capped at ${pct(constant(trust, 'SELF_DECLARED_AI_CEILING'))}%.`
    );
    expect(page).toContain(
      `generative fill), the score is capped at ${pct(constant(trust, 'SELF_DECLARED_COMPOSITE_CEILING'))}%`
    );
  });

  it('never calls the middle band Moderate Trust', () => {
    expect(page).not.toContain('Moderate Trust');
  });
});
