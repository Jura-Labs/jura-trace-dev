// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * History, "Everything that happened here" (W48-17): pages, page size and
 * filters. The filtering and counting happen in the database
 * (`get_history_page`); this turns what the person chose into that query
 * and into the words around the list.
 */

import { HISTORY_FILTERS, filterActions, filterEmptyText } from './historyRows';
import { VERDICT_BAND_LABEL } from './types';
import type { HistoryQuery, VerdictBand } from './types';

// ── Page size ───────────────────────────────────────────────────────

export const PAGE_SIZES = [10, 20, 50] as const;
export const DEFAULT_PAGE_SIZE = 10;
export const PAGE_SIZE_KEY = 'jura-history-page-size';

type Store = Pick<Storage, 'getItem' | 'setItem'> | null | undefined;

/** The remembered page size, or 10 if none is stored or it is not one offered. */
export function readPageSize(store: Store): number {
  try {
    const n = Number(store?.getItem(PAGE_SIZE_KEY));
    return (PAGE_SIZES as readonly number[]).includes(n) ? n : DEFAULT_PAGE_SIZE;
  } catch {
    return DEFAULT_PAGE_SIZE;
  }
}

export function savePageSize(store: Store, size: number): void {
  try {
    if ((PAGE_SIZES as readonly number[]).includes(size)) store?.setItem(PAGE_SIZE_KEY, String(size));
  } catch {
    // Storage blocked: the choice lasts for this visit.
  }
}

// ── Pager ───────────────────────────────────────────────────────────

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

// ── Filters ─────────────────────────────────────────────────────────

export interface HistoryFilters {
  /** A chip key from HISTORY_FILTERS. */
  kind: string;
  /** Part of a file name. */
  name: string;
  /** A result band, or '' for any result. */
  band: VerdictBand | '';
  /** Local dates as a date input gives them, `YYYY-MM-DD`, or ''. */
  from: string;
  to: string;
}

export const NO_FILTERS: HistoryFilters = { kind: 'all', name: '', band: '', from: '', to: '' };

/** The result filter's choices, in the order the bands are shown elsewhere. */
export const BAND_OPTIONS: { value: VerdictBand | ''; label: string }[] = [
  { value: '', label: 'Any result' },
  ...(['trusted', 'uncertain', 'untrusted', 'inconclusive'] as VerdictBand[]).map((value) => ({
    value,
    label: VERDICT_BAND_LABEL[value],
  })),
];

/** A chip key from a link such as /monitor?kind=check; anything else is All. */
export function parseKind(value: string | null | undefined): string {
  return HISTORY_FILTERS.some((f) => f.key === value) ? (value as string) : 'all';
}

/** True when a search, a result or a date is narrowing the list. The chip is not counted. */
export function filtersActive(f: HistoryFilters): boolean {
  return f.name.trim() !== '' || f.band !== '' || f.from !== '' || f.to !== '';
}

/** The same chip with the search, result and dates cleared. */
export function clearedFilters(f: HistoryFilters): HistoryFilters {
  return { ...NO_FILTERS, kind: f.kind };
}

function localDay(ymd: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(ymd);
  if (!m) return null;
  // Built from its parts: `new Date('2026-12-10')` would be midnight in UTC,
  // not on this computer's clock.
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return d.getFullYear() === Number(m[1]) && d.getMonth() === Number(m[2]) - 1 && d.getDate() === Number(m[3])
    ? d
    : null;
}

function ymd(d: Date): string {
  const two = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

/**
 * The chosen days as UTC times for the query: from the start of the From
 * day to the start of the day after the To day, on this computer's clock.
 * Both days are included. If the two are the wrong way round they are
 * swapped.
 */
export function dateBounds(from: string, to: string): { from?: string; to?: string } {
  let start = localDay(from);
  let end = localDay(to);
  if (start && end && start.getTime() > end.getTime()) [start, end] = [end, start];
  // The next local midnight, not 24 hours on: a day is 23 or 25 hours long
  // when the clocks change.
  const after = end ? new Date(end.getFullYear(), end.getMonth(), end.getDate() + 1) : null;
  return { from: start?.toISOString(), to: after?.toISOString() };
}

export type DatePreset = 'today' | 'last7' | 'last30';

export const DATE_PRESETS: { key: DatePreset; label: string }[] = [
  { key: 'today', label: 'Today' },
  { key: 'last7', label: 'Last 7 days' },
  { key: 'last30', label: 'Last 30 days' },
];

/** From and To for a preset. "Last 7 days" is today and the six days before. */
export function presetRange(preset: DatePreset, now: Date = new Date()): { from: string; to: string } {
  const days = preset === 'today' ? 1 : preset === 'last7' ? 7 : 30;
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate() - (days - 1));
  return { from: ymd(start), to: ymd(now) };
}

/** The database query for a set of filters and a page. */
export function buildQuery(f: HistoryFilters, page: number, size: number): HistoryQuery {
  const q: HistoryQuery = { limit: size, offset: (Math.max(1, Math.trunc(page)) - 1) * size };
  const actions = filterActions(f.kind);
  if (actions) q.actions = actions;
  const name = f.name.trim();
  if (name) q.name = name;
  if (f.band) q.band = f.band;
  const bounds = dateBounds(f.from, f.to);
  if (bounds.from) q.from = bounds.from;
  if (bounds.to) q.to = bounds.to;
  return q;
}

const NO_MATCH: Record<string, string> = {
  all: 'No activity matches these filters.',
  check: 'No checks match these filters.',
  files: 'No file activity matches these filters.',
  sign: 'Nothing signed matches these filters.',
  search: 'No reverse image searches match these filters.',
  export: 'No Examination Records match these filters.',
};

/**
 * The sentence for an empty list. With a search, result or date set it says
 * nothing matches; without, it says nothing of that kind is recorded yet.
 */
export function emptyText(f: HistoryFilters): string {
  if (!filtersActive(f)) return filterEmptyText(f.kind);
  // A result is something a check gives, so with a result chosen the list
  // holds checks whatever the chip.
  if (f.band && f.kind === 'all') return NO_MATCH.check;
  return NO_MATCH[f.kind] ?? NO_MATCH.all;
}
