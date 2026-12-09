// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Colour contrast and text rendering checks (W48-17), so the pairs fixed on
 * 9 December 2026 cannot drift back.
 *
 * Thresholds are the WCAG 2.2 AA ones: 4.5:1 for normal text, 3:1 for large
 * text (24px and up) and for the boundary of a control or a focus ring.
 *
 *   1. Token pairs: each documented text colour on each surface it is used
 *      on, in light and dark mode, with tints composited over the surface.
 *   2. Every Svelte source: a text colour and a background set on the same
 *      element, and any text colour with an opacity modifier, in four states
 *      (light, light hover, dark, dark hover).
 *   3. Text fields keep a boundary that reaches 3:1.
 *   4. app.css does not thin text with a font-smoothing override, and the
 *      selected nav link has no corner radius on its one-sided underline.
 *
 * What this cannot see: text over a tinted parent (a pill inside a tinted
 * panel), and text over an image. Those were checked in the browser.
 */

import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { colors } from '../../palette.js';

type Rgb = [number, number, number];

const TAILWIND: Record<string, string> = {
  white: '#FFFFFF',
  black: '#000000',
  'gray-50': '#F9FAFB',
  'gray-100': '#F3F4F6',
  'gray-200': '#E5E7EB',
  'gray-300': '#D1D5DB',
};

function rgb(hex: string): Rgb {
  return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;
}

function luminance(c: Rgb): number {
  const [r, g, b] = c.map((x) => x / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function ratio(a: Rgb, b: Rgb): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (hi + 0.05) / (lo + 0.05);
}

function over(fg: Rgb, alpha: number, bg: Rgb): Rgb {
  return fg.map((x, i) => x * alpha + bg[i] * (1 - alpha)) as Rgb;
}

/** A Tailwind colour name such as `lapis-light/15` or `white`. */
function token(name: string): { c: Rgb; a: number } | null {
  const [base, alpha] = name.split('/');
  const a = alpha ? Number(alpha) / 100 : 1;
  if (base === 'transparent') return { c: [0, 0, 0], a: 0 };
  if (TAILWIND[base]) return { c: rgb(TAILWIND[base]), a };
  const m = base.match(/^([a-z]+)(?:-([a-z]+))?$/);
  if (!m) return null;
  const group = (colors as Record<string, Record<string, string>>)[m[1]];
  const hex = group?.[m[2] ?? 'DEFAULT'];
  return hex ? { c: rgb(hex), a } : null;
}

/** Contrast of `text` on `bg` layers, the last layer being the page surface. */
function contrastOn(text: string, ...layers: string[]): number {
  let bg: Rgb = [255, 255, 255];
  for (const layer of [...layers].reverse()) {
    const t = token(layer);
    if (!t) throw new Error(`unknown colour ${layer}`);
    bg = over(t.c, t.a, bg);
  }
  const t = token(text);
  if (!t) throw new Error(`unknown colour ${text}`);
  return ratio(over(t.c, t.a, bg), bg);
}

const LIGHT_SURFACES = ['surface-light', 'white', 'gray-50', 'gray-100'];
const DARK_SURFACES = ['obsidian', 'graphite'];

const sources = import.meta.glob('/src/**/*.svelte', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>;

describe('token pairs', () => {
  it('light mode text tokens reach 4.5:1 on every light surface', () => {
    const text = ['text-light', 'obsidian', 'graphite', 'flint-dark', 'lapis', 'lapis-dark', 'malachite-dark', 'amber-dark', 'cinnabar-dark'];
    const low: string[] = [];
    for (const t of text)
      for (const s of LIGHT_SURFACES) {
        const r = contrastOn(t, s);
        if (r < 4.5) low.push(`${t} on ${s} ${r.toFixed(2)}`);
      }
    expect(low).toEqual([]);
  });

  it('dark mode text tokens reach 4.5:1 on obsidian and graphite', () => {
    const text = ['quartz', 'text-dark', 'flint-light', 'lapis-light', 'malachite-light', 'amber-light', 'cinnabar-light'];
    const low: string[] = [];
    for (const t of text)
      for (const s of DARK_SURFACES) {
        const r = contrastOn(t, s);
        if (r < 4.5) low.push(`${t} on ${s} ${r.toFixed(2)}`);
      }
    expect(low).toEqual([]);
  });

  // Secondary text (intro lines, meta lines, the score line, footers) is
  // held above the 4.5:1 minimum: it was readable on paper and still read
  // too light in the app (eye-check, 9 December 2026).
  it('secondary text reaches 7:1 in both modes', () => {
    const low: string[] = [];
    for (const [t, surfaces] of [
      ['flint-dark', LIGHT_SURFACES],
      ['flint-light', DARK_SURFACES],
    ] as [string, string[]][])
      for (const s of surfaces) {
        const r = contrastOn(t, s);
        if (r < 7) low.push(`${t} on ${s} ${r.toFixed(2)}`);
      }
    expect(low).toEqual([]);
  });

  // Light mode structure: a white card has to stand off the page about as
  // far as graphite does from obsidian, and its border has to be visible.
  // These are decorative edges, so the floor is set by eye, not by 3:1.
  it('light mode cards stand off the page', () => {
    expect(contrastOn('white', 'surface-light')).toBeGreaterThanOrEqual(1.1);
    expect(contrastOn('border-light', 'white')).toBeGreaterThanOrEqual(2);
    expect(contrastOn('border-light', 'surface-light')).toBeGreaterThanOrEqual(2);
  });

  // Every card edge comes from the border.light token, so one value moves
  // them all. Default Tailwind greys would stay faint.
  it('card borders use the border.light token, not a default grey', () => {
    const grey: string[] = [];
    for (const [path, src] of Object.entries(sources))
      src.split('\n').forEach((line, i) => {
        if (/(^|[\s"'])(border|divide)-gray-\d+/.test(line)) grey.push(`${path}:${i + 1}`);
      });
    expect(grey).toEqual([]);
  });

  // The tint each status colour is allowed behind its own text. Light mode
  // takes /15 on white or cream; dark mode takes /10 on graphite (lapis /15).
  it('status pills reach 4.5:1 on their own tint', () => {
    const pairs: [string, string, string[]][] = [
      ['lapis-dark', 'lapis/15', LIGHT_SURFACES],
      ['lapis', 'lapis/10', ['white', 'surface-light']],
      ['malachite-dark', 'malachite/15', LIGHT_SURFACES],
      ['amber-dark', 'amber/15', ['white', 'surface-light']],
      ['cinnabar-dark', 'cinnabar/10', LIGHT_SURFACES],
      ['flint-dark', 'gray-100', ['white']],
      ['lapis-light', 'lapis/15', DARK_SURFACES],
      ['malachite-light', 'malachite/10', DARK_SURFACES],
      ['amber-light', 'amber/15', DARK_SURFACES],
      ['cinnabar-light', 'cinnabar/10', DARK_SURFACES],
      ['flint-light', 'graphite-light', ['graphite']],
    ];
    const low: string[] = [];
    for (const [t, tint, surfaces] of pairs)
      for (const s of surfaces) {
        const r = contrastOn(t, tint, s);
        if (r < 4.5) low.push(`${t} on ${tint} over ${s} ${r.toFixed(2)}`);
      }
    expect(low).toEqual([]);
  });

  it('text on solid fills reaches 4.5:1', () => {
    const pairs: [string, string][] = [
      ['white', 'lapis'],
      ['white', 'lapis-dark'],
      ['obsidian', 'lapis-light'],
      ['white', 'malachite-dark'],
      ['white', 'cinnabar-dark'],
      ['obsidian', 'amber'],
      ['obsidian', 'amber-light'],
      ['obsidian', 'malachite-light'],
      ['obsidian', 'cinnabar-light'],
    ];
    const low = pairs.map(([t, b]) => [t, b, contrastOn(t, b)] as const).filter(([, , r]) => r < 4.5);
    expect(low.map(([t, b, r]) => `${t} on ${b} ${r.toFixed(2)}`)).toEqual([]);
  });

  it('focus rings and text field boundaries reach 3:1', () => {
    const pairs: [string, string[]][] = [
      // focus-visible:ring-lapis in light mode; app.css swaps it to
      // lapis-light in dark mode.
      ['lapis', LIGHT_SURFACES],
      ['lapis-light', [...DARK_SURFACES, 'graphite-light']],
      // border-flint on a text field, both modes.
      ['flint', ['white', 'surface-light', 'gray-50', 'obsidian', 'graphite', 'obsidian-dark']],
    ];
    const low: string[] = [];
    for (const [t, surfaces] of pairs)
      for (const s of surfaces) {
        const r = contrastOn(t, s);
        if (r < 3) low.push(`${t} on ${s} ${r.toFixed(2)}`);
      }
    expect(low).toEqual([]);
  });
});

/** Dialogs that sit on a graphite panel in both modes. */
const ALWAYS_DARK = /\/(SetupWizard|FirstRun|FeedbackPanel|WhatsNewDialog)\.svelte$/;

type Hit = { where: string; state: string; text: string; bg: string; ratio: string };

function checkClasses(cls: string, path: string, line: number, hits: Hit[]): void {
  const where = `${path}:${line}`;
  const words = cls.split(/\s+/).filter(Boolean);
  const find = (prefix: string, kind: 'text' | 'bg') => {
    let found: { name: string; c: Rgb; a: number } | null = null;
    for (const w of words) {
      const m = w.match(/^((?:[a-z-]+:)*)(text|bg)-([a-z0-9/-]+)$/);
      if (!m || m[1] !== prefix || m[2] !== kind) continue;
      const t = token(m[3]);
      if (t) found = { name: w, ...t };
    }
    return found;
  };
  const first = (prefixes: string[], kind: 'text' | 'bg') => {
    for (const p of prefixes) {
      const f = find(p, kind);
      if (f) return f;
    }
    return null;
  };
  const large = words.some((w) => /^(?:sm:|md:|lg:)?text-[2-9]xl$/.test(w));
  const hasHover = words.some((w) => /(^|:)hover:(text|bg)-/.test(w));
  // With darkMode 'class', a dark: utility outranks a plain hover: one.
  const states: [string, 'light' | 'dark', string[]][] = [
    ['light', 'light', ['']],
    ['light hover', 'light', ['hover:', '']],
    ['dark', 'dark', ['dark:', '']],
    ['dark hover', 'dark', ['dark:hover:', 'dark:', 'hover:', '']],
  ];
  for (const [state, mode, prefixes] of states) {
    if (state.endsWith('hover') && !hasHover) continue;
    const t = first(prefixes, 'text');
    const b = first(prefixes, 'bg');
    if (!t) continue;
    // White or black text with no background of its own sits on a parent's
    // fill, which this check cannot see.
    if (!b && /text-(white|black)$/.test(t.name)) continue;
    const surfaces = ALWAYS_DARK.test(path) || mode === 'dark' ? ['obsidian', 'graphite'] : ['white', 'surface-light'];
    let worst = Infinity;
    for (const s of surfaces) {
      const base = token(s)!.c;
      const bg = b ? over(b.c, b.a, base) : base;
      worst = Math.min(worst, ratio(over(t.c, t.a, bg), bg));
    }
    if (worst < (large ? 3 : 4.5)) {
      hits.push({ where, state, text: t.name, bg: b ? b.name : '(surface)', ratio: worst.toFixed(2) });
    }
  }
}

/** Start and end of each opening tag of the given names, braces skipped. */
function openingTags(src: string, names: string): [number, number][] {
  const out: [number, number][] = [];
  for (const m of src.matchAll(new RegExp(`<(?:${names})\\b`, 'g'))) {
    let i = m.index + m[0].length;
    let depth = 0;
    let quote = '';
    for (; i < src.length; i++) {
      const ch = src[i];
      if (ch === '{') depth++;
      else if (ch === '}') depth--;
      else if (depth === 0 && quote && ch === quote) quote = '';
      else if (depth === 0 && !quote && (ch === '"' || ch === "'")) quote = ch;
      else if (depth === 0 && !quote && ch === '>') break;
    }
    out.push([m.index, i + 1]);
  }
  return out;
}

const lineOf = (src: string, index: number) => src.slice(0, index).split('\n').length;

describe('text and background pairs in every Svelte source', () => {
  it('reach 4.5:1 (3:1 for 24px text and up) in light, dark and hover states', () => {
    const hits: Hit[] = [];
    for (const [path, src] of Object.entries(sources)) {
      // class="..." attributes; each quoted branch inside {...} is tried
      // together with the fixed part.
      for (const m of src.matchAll(/class="([^"]*)"/gs)) {
        const raw = m[1];
        const fixed = raw.replace(/\{[^}]*\}/gs, ' ');
        const branches = [...raw.matchAll(/\{([^}]*)\}/gs)].flatMap((x) =>
          [...x[1].matchAll(/'([^']*)'/g)].map((y) => y[1])
        );
        const line = lineOf(src, m.index);
        if (branches.length === 0) checkClasses(fixed, path, line, hits);
        else for (const b of branches) checkClasses(`${fixed} ${b}`, path, line, hits);
      }
      // Class strings kept in script (tone maps and the like).
      src.split('\n').forEach((line, i) => {
        if (line.includes('class="')) return;
        for (const m of line.matchAll(/'([^']*(?:text|bg)-[^']*)'/g)) checkClasses(m[1], path, i + 1, hits);
      });
    }
    expect(hits).toEqual([]);
  });

  it('give every text field a boundary that reaches 3:1', () => {
    const faint: string[] = [];
    for (const [path, src] of Object.entries(sources)) {
      for (const [a, b] of openingTags(src, 'input|select|textarea')) {
        const tag = src.slice(a, b);
        if (/type="(checkbox|radio|range|file|hidden)"/.test(tag) || tag.includes('sr-only')) continue;
        if (/(^|[\s"'])(dark:)?border-(border-light|border-dark|graphite-light)\b/.test(tag) || /border-\[rgba/.test(tag)) {
          faint.push(`${path}:${lineOf(src, a)}`);
        }
      }
    }
    expect(faint).toEqual([]);
  });

  // Opacity on a container fades its text below the ratios above. It is kept
  // for controls that are switched off, which WCAG leaves out.
  it('fade only switched-off controls with an opacity class', () => {
    const faded: string[] = [];
    for (const [path, src] of Object.entries(sources)) {
      src.split('\n').forEach((line, i) => {
        if (!/(^|[\s"'])opacity-[3-8]0(?=[\s"'])/.test(line)) return;
        if (/cursor-not-allowed|pointer-events-none|cursor-default|disabled/.test(line)) return;
        faded.push(`${path}:${i + 1}`);
      });
    }
    expect(faded).toEqual([]);
  });

  // A radius on an element with a border on one side bends the line and
  // leaves faint arcs at the other corners (seen on the selected nav link).
  it('put no corner radius on a link marked by a one-sided border', () => {
    const bent: string[] = [];
    for (const [path, src] of Object.entries(sources)) {
      for (const [a, b] of openingTags(src, 'a')) {
        const tag = src.slice(a, b);
        if (!/aria-current/.test(tag)) continue;
        // rounded-r is fine beside a left border: the bordered corners stay square.
        const radius = [...tag.matchAll(/(?:^|[\s"'])(rounded(?:-[a-z0-9]+)*)(?=[\s"'])/g)].map((x) => x[1]);
        const under = /\bborder-b-2\b/.test(tag) && radius.length > 0;
        const side = /\bborder-l-2\b/.test(tag) && radius.some((r) => !/^rounded-r(-|$)/.test(r));
        if (under || side) bent.push(`${path}:${lineOf(src, a)}`);
      }
    }
    expect(bent).toEqual([]);
  });
});

describe('cards and raised panels', () => {
  const SHADOW = /(?:^|[\s"'`])((?:[a-z-]+:)*shadow(?:-(?:sm|md|lg|xl|2xl|inner))?)(?=[\s"'`])/g;

  // Cards are flat: page colour, white card, border. A shadow means the
  // thing floats, so it is allowed on .raised-panel (dialogs, the image
  // preview) and on pop-overs positioned absolute or fixed, nowhere else.
  it('no ordinary card or block carries a shadow class', () => {
    const shadowed: string[] = [];
    for (const [path, src] of Object.entries(sources)) {
      for (const m of src.matchAll(/class(?:="([^"]*)"|=\{`([^`]*)`\})/gs)) {
        const cls = m[1] ?? m[2];
        const found = [...cls.matchAll(SHADOW)].map((x) => x[1]).filter((c) => c !== 'dark:shadow-none');
        if (found.length === 0) continue;
        if (/(^|[\s"'])((?:[a-z-]+:)*(absolute|fixed))(?=[\s"']|$)/.test(cls)) continue;
        shadowed.push(`${path}:${lineOf(src, m.index)} ${found.join(' ')}`);
      }
      // Class strings built in script, such as the Card component's.
      src.split('\n').forEach((line, i) => {
        if (/class=/.test(line)) return;
        if (!/\b(bg-white|border-border-light)\b/.test(line)) return;
        const found = [...line.matchAll(SHADOW)].map((x) => x[1]).filter((c) => c !== 'dark:shadow-none');
        if (found.length) shadowed.push(`${path}:${i + 1} ${found.join(' ')}`);
      });
    }
    expect(shadowed).toEqual([]);
  });

  it('every modal dialog dims the page and raises its panel', () => {
    // These four draw their own dark panel on a near-opaque dark backdrop
    // in both modes, so they need no shadow to read as above the page.
    const ownBackdrop = /\/(SetupWizard|FirstRun|FeedbackPanel|WhatsNewDialog)\.svelte$/;
    const flat: string[] = [];
    for (const [path, src] of Object.entries(sources)) {
      if (ownBackdrop.test(path)) continue;
      for (const m of src.matchAll(/\srole="(?:dialog|alertdialog)"/g)) {
        const start = src.lastIndexOf('<', m.index);
        if (src.startsWith('<!--', start)) continue;
        // The backdrop is the dialog element itself or the sibling just before it.
        const tag = src.slice(Math.max(0, start - 600), src.indexOf('>', m.index));
        const after = src.slice(m.index, m.index + 2500);
        if (!/bg-(black|obsidian)\/\d+/.test(tag)) flat.push(`${path}:${lineOf(src, m.index)} no backdrop`);
        if (!/raised-panel/.test(after)) flat.push(`${path}:${lineOf(src, m.index)} no raised-panel`);
      }
    }
    expect(flat).toEqual([]);
  });

  it('shared card classes in app.css carry no shadow', () => {
    const css = readFileSync(resolve(process.cwd(), 'src/app.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    for (const name of ['surface-card', 'sanctuary-card']) {
      const rule = css.match(new RegExp(`\\.${name}\\s*\\{[^}]*\\}`))?.[0] ?? '';
      expect(rule).toContain('@apply');
      expect(rule).not.toMatch(/shadow/);
    }
    expect(css).toMatch(/\.raised-panel\s*\{\s*@apply shadow-2xl;/);
  });
});

describe('app.css', () => {
  // vitest runs from ui/. Read from disk: a ?raw import of a stylesheet
  // comes back empty under vitest, which would pass these checks on nothing.
  const css = readFileSync(resolve(process.cwd(), 'src/app.css'), 'utf8');
  const code = css.replace(/\/\*[\s\S]*?\*\//g, '');

  // `antialiased` turns off the macOS stroke weighting. Measured in WebKit it
  // took 11% of the ink out of light mode text and 22% out of dark mode text.
  it('does not override font smoothing', () => {
    expect(code).toContain('@tailwind base');
    expect(code).not.toMatch(/font-smoothing/);
  });

  it('draws small secondary text at weight 500 without outranking a weight class', () => {
    expect(code).toMatch(
      /:where\(\.text-flint-dark, \.text-flint-light\):where\(\.text-xs, \.text-sm\)\s*\{\s*font-weight:\s*500/
    );
  });

  it('draws the lapis focus ring in lapis-light in dark mode', () => {
    expect(code).toMatch(/\.dark \.focus-visible\\:ring-lapis:focus-visible[\s\S]*?--tw-ring-color:\s*theme\('colors\.lapis\.light'\)/);
  });
});
