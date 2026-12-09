// SPDX-License-Identifier: AGPL-3.0-or-later

/** History pages, page size and filters (W48-17). */

import { describe, expect, it } from 'vitest';
import {
  BAND_OPTIONS,
  DATE_PRESETS,
  NO_FILTERS,
  PAGE_SIZE_KEY,
  buildQuery,
  clampPage,
  clearedFilters,
  dateBounds,
  emptyText,
  filtersActive,
  pageCount,
  pageLine,
  parseKind,
  presetRange,
  readPageSize,
  savePageSize,
  showingLine,
  type HistoryFilters,
} from './historyPaging';
import { HISTORY_FILTERS } from './historyRows';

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

const f = (over: Partial<HistoryFilters> = {}): HistoryFilters => ({ ...NO_FILTERS, ...over });

describe('page size', () => {
  it('is 10 unless a size on offer was remembered', () => {
    expect(readPageSize(store())).toBe(10);
    expect(readPageSize(store({ [PAGE_SIZE_KEY]: '20' }))).toBe(20);
    expect(readPageSize(store({ [PAGE_SIZE_KEY]: '50' }))).toBe(50);
    for (const bad of ['0', '15', '5000', '-10', 'abc', '']) {
      expect(readPageSize(store({ [PAGE_SIZE_KEY]: bad })), bad).toBe(10);
    }
    expect(readPageSize(null)).toBe(10);
    expect(
      readPageSize({
        getItem: () => {
          throw new Error('blocked');
        },
        setItem: () => {},
      }),
    ).toBe(10);
  });

  it('remembers a size on offer and nothing else', () => {
    const s = store();
    savePageSize(s, 50);
    expect(s.data[PAGE_SIZE_KEY]).toBe('50');
    savePageSize(s, 37);
    expect(s.data[PAGE_SIZE_KEY]).toBe('50');
    expect(() =>
      savePageSize(
        {
          getItem: () => null,
          setItem: () => {
            throw new Error('full');
          },
        },
        20,
      ),
    ).not.toThrow();
  });
});

describe('pager', () => {
  it('counts pages', () => {
    expect(pageCount(0, 10)).toBe(1);
    expect(pageCount(1, 10)).toBe(1);
    expect(pageCount(10, 10)).toBe(1);
    expect(pageCount(11, 10)).toBe(2);
    expect(pageCount(64, 10)).toBe(7);
    expect(pageCount(64, 20)).toBe(4);
    expect(pageCount(64, 50)).toBe(2);
  });

  it('keeps the page inside the list', () => {
    expect(clampPage(0, 64, 10)).toBe(1);
    expect(clampPage(-3, 64, 10)).toBe(1);
    expect(clampPage(7, 64, 10)).toBe(7);
    expect(clampPage(8, 64, 10)).toBe(7);
    expect(clampPage(NaN, 64, 10)).toBe(1);
    expect(clampPage(3, 0, 10)).toBe(1);
  });

  it('says which page and which rows', () => {
    expect(pageLine(2, 64, 10)).toBe('Page 2 of 7');
    expect(pageLine(1, 0, 10)).toBe('Page 1 of 1');
    expect(showingLine(1, 64, 10)).toBe('Showing 1 to 10 of 64');
    expect(showingLine(2, 64, 10)).toBe('Showing 11 to 20 of 64');
    expect(showingLine(7, 64, 10)).toBe('Showing 61 to 64 of 64');
    expect(showingLine(7, 61, 10)).toBe('Showing 61 of 61');
    expect(showingLine(1, 1, 10)).toBe('Showing 1 of 1');
    expect(showingLine(2, 64, 50)).toBe('Showing 51 to 64 of 64');
    expect(showingLine(1, 0, 10)).toBe('');
  });
});

describe('filters', () => {
  it('the result choices use the names the app shows, with "Any result" as the default', () => {
    expect(BAND_OPTIONS.map((o) => o.label)).toEqual(['Any result', 'High Trust', 'Uncertain', 'Low Trust', 'Inconclusive']);
    expect(BAND_OPTIONS[0].value).toBe('');
    expect(NO_FILTERS.band).toBe('');
  });

  it('reads the chip from a link and ignores anything else', () => {
    expect(parseKind('check')).toBe('check');
    expect(parseKind('export')).toBe('export');
    expect(parseKind('verify')).toBe('all');
    expect(parseKind("x' OR 1=1")).toBe('all');
    expect(parseKind(null)).toBe('all');
  });

  it('knows when something is narrowing the list; the chip does not count', () => {
    expect(filtersActive(f())).toBe(false);
    expect(filtersActive(f({ kind: 'check' }))).toBe(false);
    expect(filtersActive(f({ name: '   ' }))).toBe(false);
    expect(filtersActive(f({ name: 'cat' }))).toBe(true);
    expect(filtersActive(f({ band: 'uncertain' }))).toBe(true);
    expect(filtersActive(f({ from: '2026-12-01' }))).toBe(true);
    expect(filtersActive(f({ to: '2026-12-01' }))).toBe(true);
  });

  it('clearing keeps the chip', () => {
    expect(clearedFilters(f({ kind: 'sign', name: 'cat', band: 'trusted', from: '2026-12-01', to: '2026-12-02' }))).toEqual(
      f({ kind: 'sign' }),
    );
  });

  it('builds the query: page, size, chip, trimmed name, band', () => {
    expect(buildQuery(f(), 1, 10)).toEqual({ limit: 10, offset: 0 });
    expect(buildQuery(f(), 3, 20)).toEqual({ limit: 20, offset: 40 });
    expect(buildQuery(f(), 0, 10).offset).toBe(0);
    expect(buildQuery(f({ kind: 'check', name: '  Cat.png ', band: 'untrusted' }), 2, 50)).toEqual({
      limit: 50,
      offset: 50,
      actions: 'verify,false_positive',
      name: 'Cat.png',
      band: 'untrusted',
    });
    expect(buildQuery(f({ kind: 'nonsense' }), 1, 10).actions).toBeUndefined();
  });

  it('empty lists read naturally for every chip, with and without filters', () => {
    expect(emptyText(f())).toBe('No activity recorded yet.');
    expect(emptyText(f({ kind: 'check' }))).toBe('No checks recorded yet.');
    expect(emptyText(f({ kind: 'check', name: 'cat' }))).toBe('No checks match these filters.');
    expect(emptyText(f({ name: 'cat' }))).toBe('No activity matches these filters.');
    expect(emptyText(f({ band: 'uncertain' }))).toBe('No checks match these filters.');
    expect(emptyText(f({ kind: 'files', from: '2026-12-01' }))).toBe('No file activity matches these filters.');
    expect(emptyText(f({ kind: 'sign', to: '2026-12-01' }))).toBe('Nothing signed matches these filters.');
    expect(emptyText(f({ kind: 'search', name: 'x' }))).toBe('No reverse image searches match these filters.');
    expect(emptyText(f({ kind: 'export', name: 'x' }))).toBe('No Examination Records match these filters.');
    const banned = /\b(verif\w*|prove\w*|guarantee\w*|authentic\w*|fake\w*|compliant|only|first)\b|—|_/i;
    for (const k of HISTORY_FILTERS) {
      for (const active of [f({ kind: k.key }), f({ kind: k.key, name: 'x' })]) {
        expect(emptyText(active)).not.toMatch(banned);
        expect(emptyText(active)).toMatch(/\.$/);
      }
    }
    for (const p of DATE_PRESETS) expect(p.label).not.toMatch(banned);
  });
});

describe('date range', () => {
  it('runs from the start of the From day to the start of the day after the To day, local time', () => {
    const b = dateBounds('2026-12-01', '2026-12-03');
    expect(b.from).toBe(new Date(2026, 11, 1).toISOString());
    expect(b.to).toBe(new Date(2026, 11, 4).toISOString());
    // One day: both ends included.
    const one = dateBounds('2026-12-01', '2026-12-01');
    expect(new Date(one.to ?? '').getTime() - new Date(one.from ?? '').getTime()).toBe(24 * 3600 * 1000);
  });

  it('is local midnight, not UTC midnight', () => {
    const b = dateBounds('2026-07-15', '');
    const d = new Date(b.from ?? '');
    expect([d.getFullYear(), d.getMonth(), d.getDate(), d.getHours(), d.getMinutes()]).toEqual([2026, 6, 15, 0, 0]);
  });

  it('either end can be left open', () => {
    expect(dateBounds('2026-12-01', '')).toEqual({ from: new Date(2026, 11, 1).toISOString(), to: undefined });
    expect(dateBounds('', '2026-12-01')).toEqual({ from: undefined, to: new Date(2026, 11, 2).toISOString() });
    expect(dateBounds('', '')).toEqual({ from: undefined, to: undefined });
  });

  it('crosses a month, a year and a clock change by the calendar, not by 24 hours', () => {
    expect(dateBounds('', '2026-12-31').to).toBe(new Date(2027, 0, 1).toISOString());
    expect(dateBounds('', '2026-02-28').to).toBe(new Date(2026, 2, 1).toISOString());
    // The last Sunday of March and of October, when UK and Danish clocks change.
    for (const day of ['2026-03-29', '2026-10-25']) {
      const end = new Date(dateBounds('', day).to ?? '');
      expect([end.getHours(), end.getMinutes()], day).toEqual([0, 0]);
    }
  });

  it('the wrong way round is swapped; a date that is not one is ignored', () => {
    expect(dateBounds('2026-12-05', '2026-12-01')).toEqual(dateBounds('2026-12-01', '2026-12-05'));
    for (const bad of ['yesterday', '2026-13-01', '2026-02-30', '01/12/2026', "'; DROP TABLE"]) {
      expect(dateBounds(bad, bad), bad).toEqual({ from: undefined, to: undefined });
    }
  });

  it('presets end today and count today', () => {
    const now = new Date(2026, 11, 10, 15, 30);
    expect(presetRange('today', now)).toEqual({ from: '2026-12-10', to: '2026-12-10' });
    expect(presetRange('last7', now)).toEqual({ from: '2026-12-04', to: '2026-12-10' });
    expect(presetRange('last30', now)).toEqual({ from: '2026-11-11', to: '2026-12-10' });
    expect(presetRange('last7', new Date(2027, 0, 3))).toEqual({ from: '2026-12-28', to: '2027-01-03' });
  });

  it('the dates reach the query', () => {
    const q = buildQuery(f({ from: '2026-12-01', to: '2026-12-01' }), 1, 10);
    expect(q.from).toBe(new Date(2026, 11, 1).toISOString());
    expect(q.to).toBe(new Date(2026, 11, 2).toISOString());
  });
});
