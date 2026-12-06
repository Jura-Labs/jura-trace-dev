// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { NAV_ITEMS, isNavActive } from './nav';

describe('NAV_ITEMS', () => {
  it('uses the menu Paul decided on 6 December 2026', () => {
    expect(NAV_ITEMS.map((i) => i.label)).toEqual(['Home', 'Check', 'Protect', 'History', 'Settings', 'Help']);
  });
  it('never changes a route with a label', () => {
    expect(NAV_ITEMS.map((i) => i.href)).toEqual(['/', '/verify', '/protect', '/monitor', '/settings', '/help']);
  });
});

describe('isNavActive', () => {
  it('matches the start page only on itself', () => {
    expect(isNavActive('/', '/')).toBe(true);
    expect(isNavActive('/', '/verify')).toBe(false);
  });
  it('matches sub-pages of other items', () => {
    expect(isNavActive('/help', '/help/glossary')).toBe(true);
    expect(isNavActive('/help', '/helpful')).toBe(false);
  });
});
