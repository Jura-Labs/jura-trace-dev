// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Design rules from the copy and design review (W48-17), checked on every
 * Svelte source so they cannot drift back:
 *   DES-049  12px minimum text, no all-caps labels
 *   DES-050  no hex colour literals in classes: tokens come from palette.js,
 *            and the brand document's colour table matches palette.js
 *   P8       status words come from lib/scoring.ts (decision 4): the old
 *            labels "Clear" and "Not run" are not used as a status
 *
 * A deliberate all-caps exception (the wordmark) carries `data-caps-ok` on
 * the same line. Acronyms such as JPEG are written in capitals, not styled.
 */

import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { render } from '../../scripts/brand-palette.mjs';

const sources = import.meta.glob('/src/**/*.svelte', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>;

function offenders(test: (line: string) => boolean): string[] {
  const out: string[] = [];
  for (const [path, text] of Object.entries(sources)) {
    text.split('\n').forEach((line, i) => {
      if (test(line)) out.push(`${path}:${i + 1}`);
    });
  }
  return out;
}

const scripts = import.meta.glob(['/src/**/*.ts', '!/src/**/*.test.ts'], {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>;

describe('design rules', () => {
  // P8: a quoted or rendered "Clear" or "Not run" on its own is an old status
  // label. "Clear this list" and other button verbs are not caught.
  it('uses no "Clear" or "Not run" status labels', () => {
    const old = /(['"`>])\s*(?:Clear|Not run)\s*(['"`<])/;
    const hits: string[] = [];
    for (const [path, text] of Object.entries({ ...sources, ...scripts })) {
      text.split('\n').forEach((line, i) => {
        if (old.test(line)) hits.push(`${path}:${i + 1}`);
      });
    }
    expect(hits).toEqual([]);
  });

  it('uses no text smaller than 12px', () => {
    expect(offenders((l) => /text-\[(?:[0-9]|1[01])(?:\.\d+)?px\]/.test(l))).toEqual([]);
  });

  // Also catches rem sizes and inline font-size.
  it('uses no text smaller than 12px in rem or inline styles', () => {
    expect(
      offenders(
        (l) =>
          /text-\[(?:[0-9]|1[01])(?:\.\d+)?px\]/.test(l) ||
          /text-\[0?\.(?:[0-6]\d*|7[0-4]\d*)r?em\]/.test(l) ||
          /font-size:\s*(?:[0-9]|1[01])(?:\.\d+)?px/.test(l)
      )
    ).toEqual([]);
  });

  it('uses no all-caps labels', () => {
    expect(
      offenders(
        (l) => /(^|[\s"'{`])uppercase(?=[\s"'}`]|$)/.test(l) && !l.includes('caps-ok') && !/text-transform/.test(l)
      )
    ).toEqual([]);
  });

  it('uses no hex colour literals in classes', () => {
    expect(offenders((l) => /-\[#[0-9A-Fa-f]{3,8}\]/.test(l))).toEqual([]);
  });

  it('uses palette colours, not default Tailwind shades such as amber-600', () => {
    expect(
      offenders((l) =>
        /\b(bg|text|border|ring|from|to)-(amber|red|green|yellow|blue|emerald|orange)-[0-9]{2,3}\b/.test(l)
      )
    ).toEqual([]);
  });

  it('keeps the brand document colour table in step with palette.js', () => {
    // vitest runs from ui/, so the brand document is one level up.
    const doc = readFileSync(resolve(process.cwd(), '../docs/BRAND_GUIDELINES.md'), 'utf8');
    expect(render(doc)).toBe(doc);
  });
});
