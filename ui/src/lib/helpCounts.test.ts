// SPDX-License-Identifier: AGPL-3.0-or-later
//
// v1.3.1 BL-DOC-009: Help gives the number of forensic checks and the
// Quick and Deep lists. This test works them out from the Rust source and
// fails when Help quotes something else, the way helpNumbers.test.ts does
// for the scoring numbers. If it fails, change the Help text (or the code)
// on purpose, and docs/forensic-checks.md with it.
//
// Sources:
// - engine_detectors_expected in src-tauri/src/verify/pipeline.rs: the
//   analysis engine's checks for Quick (the standard group) and Deep, with
//   the JPEG-only gates.
// - MODE_MATRIX in src-tauri/src/gen_detectors.rs: camera metadata
//   (exif_anomaly) runs on images in Quick and Deep.
// - the run_*_on_demand commands in src-tauri/src/lib.rs: the checks you
//   start yourself.
// - pdf_provenance.rs: the one check for PDFs.

import { readFileSync, readdirSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const read = (p: string) => readFileSync(resolve(root, p), 'utf8');

const pipeline = read('src-tauri/src/verify/pipeline.rs');
const genDetectors = read('src-tauri/src/gen_detectors.rs');
const lib = read('src-tauri/src/lib.rs');

/** The ids in engine_detectors_expected, split into the Quick part and the Deep part. */
function engineGroups(): { quick: string[]; deepExtra: string[]; jpegOnly: string[] } {
  const fn = pipeline.match(/fn engine_detectors_expected\([\s\S]*?\n\}\n/)?.[0];
  if (!fn) throw new Error('engine_detectors_expected not found in pipeline.rs');
  const ids = (src: string) => [...src.matchAll(/"([a-z_]+)"/g)].map((m) => m[1]);
  const split = fn.indexOf('if deep {');
  if (split < 0) throw new Error('no deep group in engine_detectors_expected');
  const jpegOnly = [
    ...fn.matchAll(/if format_router::should_run_(?:ela|jpeg_ghost)\(mime\) \{\s*ids\.push\("([a-z_]+)"\);/g),
  ].map((m) => m[1]);
  return { quick: ids(fn.slice(0, split)), deepExtra: ids(fn.slice(split)), jpegOnly };
}

/** The image row of one mode in MODE_MATRIX. */
function matrixImageRow(mode: string): string[] {
  const row = genDetectors.match(
    new RegExp(`mode: "${mode}",\\s*category: "image",\\s*detectors: &\\[([^\\]]*)\\]`)
  )?.[1];
  if (row === undefined) throw new Error(`MODE_MATRIX has no image row for ${mode}`);
  return [...row.matchAll(/"([a-z_]+)"/g)].map((m) => m[1]);
}

const { quick, deepExtra, jpegOnly } = engineGroups();
const onDemand = [...lib.matchAll(/^fn run_([a-z_]+)_on_demand\(/gm)].map((m) => m[1]);

// Camera metadata runs in the app, not the engine, in both modes.
const quickChecks = ['exif_anomaly', ...quick];
const deepChecks = [...quickChecks, ...deepExtra];
const pdfChecks = 1;
const imageChecks = deepChecks.length + onDemand.length;
const total = imageChecks + pdfChecks;

describe('the count of checks, from the code', () => {
  it('matches docs/forensic-checks.md', () => {
    expect(matrixImageRow('standard')).toContain('exif_anomaly');
    expect(matrixImageRow('deep')).toContain('exif_anomaly');
    expect(quickChecks).toHaveLength(4);
    expect(deepChecks).toHaveLength(11);
    expect(jpegOnly.sort()).toEqual(['ela', 'jpeg_ghost', 'segmented_ela']);
    expect(deepChecks.length - jpegOnly.length).toBe(8);
    expect(onDemand).toEqual(['npr', 'shadow_consistency', 'splice_boundary']);
    expect(imageChecks).toBe(14);
    expect(total).toBe(15);
    const doc = read('docs/forensic-checks.md');
    expect(doc).toContain(`There are ${total}: ${imageChecks} for images and ${pdfChecks} for PDFs.`);
  });
});

/** Every Help page, and the Settings page, flattened to one line of text. */
function helpPages(): Record<string, string> {
  const out: Record<string, string> = {};
  const walk = (dir: string) => {
    for (const name of readdirSync(dir)) {
      const p = join(dir, name);
      if (statSync(p).isDirectory()) walk(p);
      else if (name === '+page.svelte') out[p.slice(root.length + 1)] = readFileSync(p, 'utf8').replace(/\s+/g, ' ');
    }
  };
  walk(resolve(root, 'ui/src/routes/help'));
  out['ui/src/routes/settings/+page.svelte'] = read('ui/src/routes/settings/+page.svelte').replace(/\s+/g, ' ');
  return out;
}

const pages = helpPages();
const flat = (p: string) => pages[p] ?? (() => { throw new Error(`no page ${p}`); })();

describe('Help quotes the counts the code gives', () => {
  it('no page gives an old count', () => {
    for (const [path, text] of Object.entries(pages)) {
      // Strip HTML comments: they hold the history of the lineup.
      const visible = text.replace(/<!--[\s\S]*?-->/g, '');
      expect(visible, path).not.toMatch(/\b(?:1[0-3]|ten|twelve|thirteen) (?:forensic |automatic )?(?:detectors|checks)\b/i);
      expect(visible, path).not.toMatch(/\bup to 1[0-3] forensic/i);
      expect(visible, path).not.toMatch(/A PDF gets no score/);
    }
  });

  it('the pages that give a total say 15, with 14 for images and 1 for PDFs', () => {
    expect(flat('ui/src/routes/help/+page.svelte')).toContain(
      `${total} forensic checks (${imageChecks} for images, ${pdfChecks} for PDFs)`
    );
    expect(flat('ui/src/routes/help/methodology/+page.svelte')).toContain(
      `Jura Trace has ${total} forensic checks: ${imageChecks} for images and ${pdfChecks} for PDFs.`
    );
    expect(flat('ui/src/routes/help/berkeley-protocol/+page.svelte')).toContain(
      `${total} forensic checks documented in-app (${imageChecks} for images, ${pdfChecks} for PDFs`
    );
    expect(flat('ui/src/routes/help/settings/+page.svelte')).toContain(
      `the ${deepChecks.length - 1} that run by themselves in a Deep check of a JPEG`
    );
  });

  // The names Help uses for each check id, in the Quick and Deep lists.
  const NAME: Record<string, RegExp> = {
    exif_anomaly: /camera metadata/i,
    ela: /\bELA\b|error level analysis/i,
    deepfake: /AI classifier/i,
    clip: /AI image comparison/i,
    noise: /noise analysis/i,
    copy_move: /copy-move/i,
    jpeg_ghost: /JPEG ghost/i,
    segmented_ela: /regional ELA|regional checks/i,
    colour_temperature: /colour temperature|regional checks/i,
    dct: /\bDCT\b/,
    fourier: /Fourier/,
  };

  const modeCells: Array<[string, RegExp, RegExp]> = [
    [
      'ui/src/routes/help/methodology/+page.svelte',
      />Quick<\/td>.*?<td[^>]*>~15 s<\/td>\s*<td[^>]*>(.*?)<\/td>/,
      />Deep<\/td>.*?<td[^>]*>~60 s<\/td>\s*<td[^>]*>(.*?)<\/td>/,
    ],
    [
      'ui/src/routes/help/verify/+page.svelte',
      />Quick<\/td>.*?<td[^>]*>~15 s<\/td>\s*<td[^>]*>(.*?)<\/td>/,
      />Deep<\/td>.*?<td[^>]*>~60 s<\/td>\s*<td[^>]*>(.*?)<\/td>/,
    ],
  ];

  for (const [path, quickRe, deepRe] of modeCells) {
    it(`${path}: the Quick and Deep rows name every check the code runs`, () => {
      const text = flat(path);
      const q = text.match(quickRe)?.[1];
      const d = text.match(deepRe)?.[1];
      if (!q || !d) throw new Error(`mode table not found in ${path}`);
      for (const id of quickChecks) expect(q, `Quick, ${id}`).toMatch(NAME[id]);
      for (const id of deepExtra) expect(d, `Deep, ${id}`).toMatch(NAME[id]);
      // Deep checks are not in the Quick row.
      for (const id of ['noise', 'copy_move', 'jpeg_ghost', 'dct', 'fourier']) expect(q, `Quick, ${id}`).not.toMatch(NAME[id]);
    });
  }

  it('the glossary Quick and Deep entries name every check the code runs', () => {
    const text = flat('ui/src/routes/help/glossary/+page.svelte');
    const entry = (id: string) =>
      text.match(new RegExp(`id="${id}"[^>]*>[^<]*</dt>\\s*<dd[^>]*>(.*?)</dd>`))?.[1] ?? '';
    const q = entry('term-quick-mode').split('Use Deep mode')[0];
    const d = entry('term-deep-mode');
    for (const id of quickChecks) expect(q, `Quick, ${id}`).toMatch(NAME[id]);
    for (const id of deepExtra) expect(d, `Deep, ${id}`).toMatch(NAME[id]);
  });
});
