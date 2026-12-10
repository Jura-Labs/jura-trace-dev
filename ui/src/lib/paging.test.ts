// SPDX-License-Identifier: AGPL-3.0-or-later

/** Shared page maths for History, the Check batch table and the Protect library (W48-17). */

import { describe, expect, it } from 'vitest';
import {
  DEFAULT_PAGE_SIZE,
  PAGE_SIZES,
  PAGE_SIZE_KEYS,
  clampPage,
  pageCount,
  pageLine,
  pageOfIndex,
  pageSlice,
  readStoredPageSize,
  saveStoredPageSize,
  showingLine,
} from './paging';
import * as history from './historyPaging';

function store(initial: Record<string, string> = {}) {
  const data = { ...initial };
  return {
    data,
    getItem: (k: string) => data[k] ?? null,
    setItem: (k: string, v: string) => {
      data[k] = v;
    },
  };
}

const items = (n: number) => Array.from({ length: n }, (_, i) => i + 1);

describe('rows per page, remembered per list', () => {
  it('offers 10, 20 and 50, with 10 first', () => {
    expect([...PAGE_SIZES]).toEqual([10, 20, 50]);
    expect(DEFAULT_PAGE_SIZE).toBe(10);
  });

  it('keeps each list under its own key', () => {
    const s = store();
    saveStoredPageSize(s, PAGE_SIZE_KEYS.batch, 20);
    saveStoredPageSize(s, PAGE_SIZE_KEYS.library, 50);
    expect(readStoredPageSize(s, PAGE_SIZE_KEYS.batch)).toBe(20);
    expect(readStoredPageSize(s, PAGE_SIZE_KEYS.library)).toBe(50);
    expect(readStoredPageSize(s, PAGE_SIZE_KEYS.history)).toBe(10);
    expect(new Set(Object.values(PAGE_SIZE_KEYS)).size).toBe(3);
  });

  it('ignores sizes not on offer and blocked storage', () => {
    const s = store({ k: '15' });
    expect(readStoredPageSize(s, 'k')).toBe(10);
    saveStoredPageSize(s, 'k', 30);
    expect(s.data.k).toBe('15');
    const blocked = {
      getItem: () => {
        throw new Error('blocked');
      },
      setItem: () => {
        throw new Error('blocked');
      },
    };
    expect(readStoredPageSize(blocked, 'k')).toBe(10);
    expect(() => saveStoredPageSize(blocked, 'k', 20)).not.toThrow();
  });

  it('History still uses its own key through the shared helpers', () => {
    expect(history.PAGE_SIZE_KEY).toBe('jura-history-page-size');
    expect(history.pageCount).toBe(pageCount);
    expect(history.showingLine).toBe(showingLine);
  });
});

describe('page maths', () => {
  it('counts pages, with one page for an empty list', () => {
    expect(pageCount(0, 10)).toBe(1);
    expect(pageCount(10, 10)).toBe(1);
    expect(pageCount(11, 10)).toBe(2);
    expect(pageCount(64, 10)).toBe(7);
    expect(pageCount(64, 50)).toBe(2);
  });

  it('holds a page in range when rows per page grows', () => {
    // Page 7 of 64 at 10 a page; at 50 a page there are only 2.
    expect(clampPage(7, 64, 50)).toBe(2);
    expect(pageLine(7, 64, 50)).toBe('Page 2 of 2');
    expect(clampPage(0, 64, 10)).toBe(1);
    expect(clampPage(Number.NaN, 64, 10)).toBe(1);
  });

  it('holds a page in range when the list shrinks', () => {
    expect(clampPage(3, 21, 10)).toBe(3);
    expect(clampPage(3, 20, 10)).toBe(2);
    expect(clampPage(3, 0, 10)).toBe(1);
  });

  it('slices one page, clamped', () => {
    expect(pageSlice(items(25), 1, 10)).toEqual(items(10));
    expect(pageSlice(items(25), 3, 10)).toEqual([21, 22, 23, 24, 25]);
    // Removing items while on page 3 shows the new last page, not an empty one.
    expect(pageSlice(items(18), 3, 10)).toEqual([11, 12, 13, 14, 15, 16, 17, 18]);
    expect(pageSlice([], 2, 10)).toEqual([]);
  });

  it('finds the page that holds a row', () => {
    expect(pageOfIndex(0, 10)).toBe(1);
    expect(pageOfIndex(9, 10)).toBe(1);
    expect(pageOfIndex(10, 10)).toBe(2);
    expect(pageOfIndex(63, 20)).toBe(4);
    expect(pageOfIndex(-1, 10)).toBe(1);
  });

  it('says what is showing', () => {
    expect(showingLine(1, 64, 10)).toBe('Showing 1 to 10 of 64');
    expect(showingLine(7, 64, 10)).toBe('Showing 61 to 64 of 64');
    expect(showingLine(2, 11, 10)).toBe('Showing 11 of 11');
    expect(showingLine(1, 0, 10)).toBe('');
  });
});
