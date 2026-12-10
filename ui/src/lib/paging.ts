// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Pages for a long list (W48-17): History, the Check batch table and the
 * Protect library. 10 rows by default, 10, 20 or 50 to choose from, the
 * choice remembered per list, "Page 2 of 7" and "Showing 11 to 20 of 64".
 * The pager itself is `components/Pager.svelte`.
 */

export const PAGE_SIZES = [10, 20, 50] as const;
export const DEFAULT_PAGE_SIZE = 10;

/** Where each list remembers its rows per page. */
export const PAGE_SIZE_KEYS = {
  history: 'jura-history-page-size',
  batch: 'jura-batch-page-size',
  library: 'jura-library-page-size',
} as const;

export type PageSizeStore = Pick<Storage, 'getItem' | 'setItem'> | null | undefined;

export function isPageSize(n: number): boolean {
  return (PAGE_SIZES as readonly number[]).includes(n);
}

/** The remembered page size under `key`, or 10 if none is stored or it is not one offered. */
export function readStoredPageSize(store: PageSizeStore, key: string): number {
  try {
    const n = Number(store?.getItem(key));
    return isPageSize(n) ? n : DEFAULT_PAGE_SIZE;
  } catch {
    return DEFAULT_PAGE_SIZE;
  }
}

export function saveStoredPageSize(store: PageSizeStore, key: string, size: number): void {
  try {
    if (isPageSize(size)) store?.setItem(key, String(size));
  } catch {
    // Storage blocked: the choice lasts for this visit.
  }
}

/** The browser's localStorage, or null where there is none (tests, SSR). */
export function browserStore(): PageSizeStore {
  return typeof localStorage !== 'undefined' ? localStorage : null;
}

/** How many pages there are. An empty list still has one page. */
export function pageCount(total: number, size: number): number {
  return Math.max(1, Math.ceil(Math.max(0, total) / Math.max(1, size)));
}

/** A page number held to 1..pageCount. */
export function clampPage(page: number, total: number, size: number): number {
  const n = Number.isFinite(page) ? Math.trunc(page) : 1;
  return Math.min(pageCount(total, size), Math.max(1, n));
}

/** "Page 2 of 7". */
export function pageLine(page: number, total: number, size: number): string {
  return `Page ${clampPage(page, total, size)} of ${pageCount(total, size)}`;
}

/** "Showing 11 to 20 of 64", or an empty string when there is nothing. */
export function showingLine(page: number, total: number, size: number): string {
  if (total <= 0) return '';
  const p = clampPage(page, total, size);
  const start = (p - 1) * size + 1;
  const end = Math.min(total, p * size);
  if (total === 1) return 'Showing 1 of 1';
  return start === end ? `Showing ${start} of ${total}` : `Showing ${start} to ${end} of ${total}`;
}

/** The rows of one page of a list held in memory. The page is clamped first. */
export function pageSlice<T>(items: readonly T[], page: number, size: number): T[] {
  const s = Math.max(1, size);
  const p = clampPage(page, items.length, s);
  return items.slice((p - 1) * s, p * s);
}

/** The page that holds row `index` (0-based), or 1 when it is not in the list. */
export function pageOfIndex(index: number, size: number): number {
  return index < 0 ? 1 : Math.floor(index / Math.max(1, size)) + 1;
}
