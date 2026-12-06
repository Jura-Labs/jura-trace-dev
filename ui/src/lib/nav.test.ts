// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { NAV_ITEMS, isNavActive } from './nav';

describe('NAV_ITEMS', () => {
  it('keeps the current menu until the names are decided (D3)', () => {
    expect(NAV_ITEMS.map((i) => i.label)).toEqual(['Dashboard', 'Protect', 'Verify', 'Monitor', 'Settings', 'Help']);
  });
  it('never changes a route with a label', () => {
    expect(NAV_ITEMS.map((i) => i.href)).toEqual(['/', '/protect', '/verify', '/monitor', '/settings', '/help']);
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
