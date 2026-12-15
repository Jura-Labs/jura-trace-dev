// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * History, "Everything that happened here" (W48-17): one plain sentence for
 * each entry in the activity record.
 *
 * The record keeps an internal action name and a block of technical details
 * for each entry. Neither is shown as stored. Every action gets a sentence
 * here; anything a person might want to look up goes in a short list of
 * labelled details; an action this version does not know gets a neutral
 * sentence, never its internal name, its ID or its stored details.
 *
 * Display only. Nothing here changes what is recorded, scored or sent.
 */

import { scoreOutOf, scorePercent } from './evidenceRows';
import { VERDICT_BAND_LABEL, formatFileSize } from './types';
import type { AuditLogEntry, HistoryEntry, VerdictBand, VerificationSummary } from './types';

// ── Filters ─────────────────────────────────────────────────────────

export interface HistoryFilter {
  key: string;
  label: string;
  /** The recorded actions this chip shows. Empty means every action. */
  actions: string[];
  /** The sentence shown when the filter has nothing to list. */
  empty: string;
}

export const HISTORY_FILTERS: HistoryFilter[] = [
  { key: 'all', label: 'All', actions: [], empty: 'No activity recorded yet.' },
  { key: 'check', label: 'Check', actions: ['verify', 'false_positive'], empty: 'No checks recorded yet.' },
  {
    key: 'files',
    label: 'Files',
    actions: ['import', 'fingerprint', 'delete', 'clear_library'],
    empty: 'No files added or removed yet.',
  },
  { key: 'sign', label: 'Sign', actions: ['sign', 'watermark'], empty: 'Nothing signed yet.' },
  {
    key: 'search',
    label: 'Search',
    actions: ['ris_search', 'ris_search_not_sent', 'ris_key_set', 'ris_key_removed'],
    empty: 'No reverse image searches recorded yet.',
  },
  {
    key: 'export',
    label: 'Export',
    actions: ['verification_record_exported'],
    empty: 'No Examination Records saved yet.',
  },
];

/** The value sent to the database for a filter chip; undefined for All. */
export function filterActions(key: string): string | undefined {
  const actions = HISTORY_FILTERS.find((f) => f.key === key)?.actions ?? [];
  return actions.length > 0 ? actions.join(',') : undefined;
}

export function filterEmptyText(key: string): string {
  return HISTORY_FILTERS.find((f) => f.key === key)?.empty ?? HISTORY_FILTERS[0].empty;
}

// ── Band colour ─────────────────────────────────────────────────────

export type BandTone = 'clear' | 'review' | 'concern' | 'neutral';

/** The badge tone each stored band is shown in (Home, History). */
export const BAND_TONE: Record<VerdictBand, BandTone> = {
  trusted: 'clear',
  uncertain: 'review',
  untrusted: 'concern',
  inconclusive: 'neutral',
};

// ── Reading what was stored ─────────────────────────────────────────

/** The last part of a path, with either kind of slash. */
export function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/**
 * A path as a person would write it. The activity record keeps the resolved
 * path: on Windows that starts with `\\?\`, and on macOS `/tmp` and `/var`
 * become `/private/tmp` and `/private/var`.
 */
export function plainPath(path: string): string {
  return path
    .replace(/^\\\\\?\\UNC\\/, '\\\\')
    .replace(/^\\\\\?\\/, '')
    .replace(/^\/private(?=\/(tmp|var)\/)/, '');
}

function parseDetails(raw: string | null | undefined): Record<string, unknown> {
  if (!raw) return {};
  try {
    const parsed: unknown = JSON.parse(raw);
    return parsed && typeof parsed === 'object' && !Array.isArray(parsed)
      ? (parsed as Record<string, unknown>)
      : {};
  } catch {
    return {};
  }
}

/**
 * The creator and saved copy of a signing entry. That entry is written
 * without escaping, so a Windows path or a quote mark in a name makes it
 * unreadable as JSON; it is read by its fixed shape instead.
 */
function signDetails(raw: string | null | undefined): { creator: string | null; output: string | null } {
  const parsed = parseDetails(raw);
  if (typeof parsed.creator === 'string' || typeof parsed.output === 'string') {
    return {
      creator: typeof parsed.creator === 'string' ? parsed.creator : null,
      output: typeof parsed.output === 'string' ? parsed.output : null,
    };
  }
  const m = /^\{"creator":"([\s\S]*)","output":"([\s\S]*)"\}$/.exec(raw ?? '');
  return { creator: m ? m[1] : null, output: m ? m[2] : null };
}

function str(v: unknown): string | null {
  return typeof v === 'string' && v.trim() ? v : null;
}

function num(v: unknown): number | null {
  return typeof v === 'number' && Number.isFinite(v) ? v : null;
}

const SHA256 = /^[0-9a-f]{64}$/i;

// ── What the page of entries says about itself ──────────────────────

/** What the Check page has open, as far as History needs to know. */
export interface OpenResult {
  filePath: string | null;
  /** 0.0 to 1.0. */
  overallTrust: number;
  band: VerdictBand | null;
}

function hasResult(e: HistoryEntry): boolean {
  return e.action === 'verify' && !!e.verificationId && typeof e.overallTrust === 'number';
}

/**
 * The check whose full result is still open on the Check page, if any: the
 * latest check of that file, and only when its stored score and band agree
 * with the open result. Jura Trace keeps the full result of the latest
 * check until the app closes; older checks keep a summary. The database
 * says which check of a file is the latest, so this holds on any page.
 */
export function openResultLogId(entries: HistoryEntry[], open: OpenResult | null): string | null {
  if (!open?.filePath) return null;
  const openPath = plainPath(open.filePath);
  const latest = entries.find(
    (e) => e.action === 'verify' && e.latestCheckOfFile === true && plainPath(e.targetId) === openPath,
  );
  if (!latest || !hasResult(latest)) return null;
  if (scorePercent(latest.overallTrust ?? 0) !== scorePercent(open.overallTrust)) return null;
  if ((latest.verdictBand ?? null) !== (open.band ?? null)) return null;
  return String(latest.logId);
}

/**
 * Everything `describeEntry` needs, read from the page of entries. The
 * database has already paired each check with its result, named each file
 * and said whether it is still in the library.
 */
export function contextFor(entries: HistoryEntry[], open: OpenResult | null): HistoryContext {
  const assetNames: Record<string, string> = {};
  const assetNamesBySha: Record<string, string> = {};
  const checks: Record<string, VerificationSummary> = {};
  const unsent = new Set<string>();
  for (const e of entries) {
    if (e.fileName && e.targetType === 'asset' && e.inLibrary) assetNames[e.targetId] = e.fileName;
    if (e.fileName && (e.targetType === 'image_sha256' || e.action === 'verification_record_exported')) {
      assetNamesBySha[e.targetId.toLowerCase()] = e.fileName;
    }
    if (hasResult(e)) {
      checks[String(e.logId)] = {
        verificationId: e.verificationId ?? '',
        sourceType: e.sourceType ?? 'file',
        contentType: e.contentType ?? '',
        overallTrust: e.overallTrust ?? 0,
        createdAt: e.createdAt,
        fileName: e.fileName ?? undefined,
        verdictBand: e.verdictBand ?? undefined,
      };
    }
    if (e.notSent) unsent.add(String(e.logId));
  }
  return { assetNames, assetNamesBySha, assetsComplete: true, checks, unsent, openLogId: openResultLogId(entries, open) };
}

// ── One row ─────────────────────────────────────────────────────────

export interface HistoryContext {
  /** Library files by ID. */
  assetNames: Record<string, string>;
  /** Library file names by SHA-256, lower case. */
  assetNamesBySha: Record<string, string>;
  /**
   * True once the whole library list is loaded. Until then a file that is
   * not found is not described as removed.
   */
  assetsComplete: boolean;
  /** Each check's stored result, by entry ID. */
  checks: Record<string, VerificationSummary>;
  /** Searches that were recorded and then not sent, by entry ID. */
  unsent: Set<string>;
  /** From `openResultLogId`. */
  openLogId: string | null;
}

export interface HistoryDetail {
  label: string;
  value: string;
}

export interface HistoryCheck {
  band: VerdictBand | null;
  /** The band in words, or null where the check kept none. */
  bandLabel: string | null;
  /** 0 to 100, or null for a document, which has no score. */
  score: number | null;
  /** "55 out of 100", or null. */
  scoreText: string | null;
}

export interface HistoryLink {
  href: string;
  label: string;
  /** The label with the file name, for a screen reader. */
  ariaLabel: string;
}

export interface HistoryRow {
  /** The whole entry as one sentence. */
  summary: string;
  /** The sentence without the result, for a check row that shows a badge. */
  lead: string;
  check?: HistoryCheck;
  /** A second line, such as "no longer in your library". */
  note?: string;
  link?: HistoryLink;
  details: HistoryDetail[];
}

export const UNKNOWN_ACTION_SUMMARY =
  'Something else was recorded. This version of Jura Trace cannot describe it.';

const GONE = 'a file that is no longer in your library';
const NOT_IN_LIBRARY = 'This file is no longer in your Protect library.';

const MODE_LABEL: Record<string, string> = { deep: 'Deep', standard: 'Quick', quick: 'Quick' };

const PROVIDER_LABEL: Record<string, string> = { google_vision: 'Google Cloud Vision' };

const FP_REASON_LABEL: Record<string, string> = {
  modern_codec: 'Modern codec (AVIF/WebP)',
  high_iso: 'High ISO / grain',
  heavy_editing: 'Heavy post-processing',
  scanner: 'Scanned document',
  other: 'Other',
};

const KIND_LABEL: Record<string, string> = {
  image: 'Image',
  document: 'Document',
  video: 'Video',
  audio: 'Audio',
};

/**
 * A check with no score: a PDF, or a video or audio file, whose band comes
 * from Content Credentials alone. History stores the kind (`video`,
 * `audio`); older test data used MIME types, so both are read.
 */
function isDocument(check: VerificationSummary): boolean {
  const ct = check.contentType.toLowerCase();
  return (
    ct === 'document' || ct === 'application/pdf' ||
    ct === 'video' || ct.startsWith('video/') ||
    ct === 'audio' || ct.startsWith('audio/')
  );
}

/** A library file's name, or how to refer to it when it is not there. */
function libraryFile(id: string, ctx: HistoryContext): { name: string | null; phrase: string; gone: boolean } {
  const name = ctx.assetNames[id] ?? null;
  if (name) return { name, phrase: name, gone: false };
  return ctx.assetsComplete ? { name: null, phrase: GONE, gone: true } : { name: null, phrase: 'a file', gone: false };
}

function plain(summary: string, details: HistoryDetail[] = [], extra: Partial<HistoryRow> = {}): HistoryRow {
  return { summary, lead: summary, details, ...extra };
}

function protectLink(id: string, name: string): HistoryLink {
  return {
    href: `/protect?asset=${encodeURIComponent(id)}`,
    label: 'Show in Protect',
    ariaLabel: `Show in Protect: ${name}`,
  };
}

function checkRow(entry: AuditLogEntry, ctx: HistoryContext): HistoryRow {
  const d = parseDetails(entry.details);
  const details: HistoryDetail[] = [];
  const mode = MODE_LABEL[str(d.mode) ?? ''];
  if (mode) details.push({ label: 'Check mode', value: mode });

  if (d.record === 'none') {
    return plain('Checked a file through the API. The result was not kept.', details);
  }

  const check = ctx.checks[String(entry.logId)];
  const fromWeb = check?.sourceType === 'url';
  // A check is recorded against the file's path. Anything else is not a
  // name a person gave, so it is not shown.
  const name =
    check?.fileName ||
    (entry.targetType === 'file' ? baseName(entry.targetId) : ctx.assetNames[entry.targetId]) ||
    'a file';
  const lead = fromWeb ? `Checked ${name} from a web address` : `Checked ${name}`;
  if (!fromWeb && entry.targetType === 'file' && /[\\/]/.test(entry.targetId)) {
    details.push({ label: 'File location', value: plainPath(entry.targetId) });
  }
  if (!check) return { summary: lead, lead, details };

  const score = isDocument(check) ? null : scorePercent(check.overallTrust);
  const scoreText = score === null ? null : scoreOutOf(score);
  // The band is the one the result showed. It is never worked out from the
  // score: a check from before bands were kept shows its score alone.
  const band = check.verdictBand ?? null;
  const bandLabel = band ? (VERDICT_BAND_LABEL[band] ?? null) : null;
  const result = [scoreText, bandLabel].filter(Boolean).join(', ');
  const row: HistoryRow = {
    summary: result ? `${lead}: ${result}` : lead,
    lead,
    check: { band, bandLabel, score, scoreText },
    details,
  };
  if (ctx.openLogId === String(entry.logId)) {
    row.link = { href: '/verify', label: 'Open result', ariaLabel: `Open result for ${name}` };
  }
  return row;
}

function searchedFor(entry: AuditLogEntry, ctx: HistoryContext): string {
  return ctx.assetNamesBySha[entry.targetId.toLowerCase()] ?? 'an image';
}

/** The sentence, details and actions for one activity entry. */
export function describeEntry(entry: AuditLogEntry, ctx: HistoryContext): HistoryRow {
  const d = parseDetails(entry.details);
  switch (entry.action) {
    case 'verify':
      return checkRow(entry, ctx);

    case 'import': {
      const f = libraryFile(entry.targetId, ctx);
      const details: HistoryDetail[] = [];
      const mime = str(d.mime);
      if (mime) details.push({ label: 'File type', value: mime });
      const size = num(d.size);
      if (size !== null) details.push({ label: 'Size', value: formatFileSize(size) });
      return plain(f.name ? `Added ${f.name} to your library` : `Added ${f.phrase}${f.gone ? '' : ' to your library'}`, details);
    }

    case 'fingerprint':
      return plain(`Made a fingerprint of ${libraryFile(entry.targetId, ctx).phrase}`);

    case 'sign':
    case 'watermark': {
      const f = libraryFile(entry.targetId, ctx);
      const sign = entry.action === 'sign' ? signDetails(entry.details) : { creator: null, output: str(d.output) };
      const name = f.name ?? (sign.output ? baseName(sign.output) : null) ?? 'a file';
      const details: HistoryDetail[] = sign.output ? [{ label: 'Copy saved as', value: sign.output }] : [];
      const summary =
        entry.action === 'sign'
          ? `Signed ${name}${sign.creator ? ` as ${sign.creator}` : ''}`
          : `Added a watermark to ${name}`;
      return plain(summary, details, {
        link: f.name ? protectLink(entry.targetId, f.name) : undefined,
        note: f.gone ? NOT_IN_LIBRARY : undefined,
      });
    }

    case 'delete':
      return plain('Removed a file from your library');

    case 'clear_library': {
      const n = num(d.assets_deleted);
      if (n === null) return plain('Cleared your library');
      return plain(`Cleared your library (${n.toLocaleString('en-GB')} ${n === 1 ? 'file' : 'files'} removed)`);
    }

    case 'false_positive': {
      const details: HistoryDetail[] = [];
      const reason = FP_REASON_LABEL[str(d.reason_code) ?? ''];
      if (reason) details.push({ label: 'Reason', value: reason });
      const kind = KIND_LABEL[str(d.mime_type) ?? ''];
      if (kind) details.push({ label: 'File type', value: kind });
      return plain('Reported a wrong result', details);
    }

    case 'ris_search': {
      const what = searchedFor(entry, ctx);
      if (ctx.unsent.has(String(entry.logId))) {
        return plain(`Started a Google search for copies of ${what}`, [], {
          note: 'It could not connect, so the image was not sent.',
        });
      }
      const details: HistoryDetail[] = [];
      const provider = PROVIDER_LABEL[str(d.provider) ?? ''];
      if (provider) details.push({ label: 'Sent to', value: provider });
      const size = num(d.sizeBytes);
      if (size !== null) details.push({ label: 'Size sent', value: formatFileSize(size) });
      // Said when the copy that was sent had them removed, and not otherwise:
      // `false` also covers an image that had none to remove.
      const removed = d.metadataRemoved === true ? ' (location and camera details removed)' : '';
      return plain(`Searched Google for copies of ${what}${removed}`, details);
    }

    case 'ris_search_not_sent':
      return plain(`A Google search for copies of ${searchedFor(entry, ctx)} could not connect. The image was not sent.`);

    case 'ris_key_set':
      return plain('Saved your Google Cloud Vision key');

    case 'ris_key_removed':
      return plain('Removed your Google Cloud Vision key');

    case 'verification_record_exported': {
      const name = ctx.assetNamesBySha[entry.targetId.toLowerCase()];
      const details: HistoryDetail[] = [];
      if (SHA256.test(entry.targetId)) details.push({ label: 'File SHA-256', value: entry.targetId });
      const record = str(d.recordSha256);
      if (record && SHA256.test(record)) details.push({ label: 'Record SHA-256', value: record });
      return plain(name ? `Saved an Examination Record for ${name}` : 'Saved an Examination Record', details);
    }

    case 'backup_restored':
      return plain('Restored your data from a backup');

    default:
      return plain(UNKNOWN_ACTION_SUMMARY);
  }
}
