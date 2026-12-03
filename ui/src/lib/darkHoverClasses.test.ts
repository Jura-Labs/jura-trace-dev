// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Guard for the dark-mode link bug (copy review DES-027, W48-17).
 *
 * A hover class split into "dark:hover:text-lapis dark:text-lapis-light"
 * leaves the element lapis in dark mode all the time, so headings, footer
 * links and nav items read as links. The intended class is
 * "dark:hover:text-lapis-light".
 */

import { describe, expect, it } from 'vitest';

const sources = import.meta.glob('/src/**/*.svelte', {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>;

const BAD = /dark:(group-)?hover:text-lapis(\/\d+)? dark:text-lapis-light/;

describe('dark-mode hover classes', () => {
  it('finds the Svelte sources', () => {
    expect(Object.keys(sources).length).toBeGreaterThan(20);
  });

  it('never follows a dark hover class with a permanent dark lapis colour', () => {
    const offenders = Object.entries(sources)
      .filter(([, text]) => BAD.test(text))
      .map(([path]) => path);
    expect(offenders).toEqual([]);
  });
});
