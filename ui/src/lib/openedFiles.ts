// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Files the operating system hands to the app (v1.3.1, W48-17 WS-09a).
 *
 * Rust queues paths from the app's own command line, from a second launch
 * (one running copy) and from macOS open events, and keeps only existing
 * regular files (src-tauri/src/open_files.rs). The layout listens for the
 * queue event, reads the queue into `openedFilesInbox` and goes to Check.
 * The Check page empties the inbox and takes the files through the same
 * type gate as the picker and drag and drop (`isSupportedFile`).
 *
 * The only thing that can happen to a file that arrives this way is a Check
 * in the user's saved mode. The page holds the files while the Analysis
 * Engine is starting or another check is running (`waitingMessage`). Then
 * one file is checked straight away, as a drop would be, and several go to
 * the batch list.
 */
import { get, writable } from 'svelte/store';
import { isSupportedFile, SUPPORTED_FORMATS_LABEL } from './supportedFormats';

/** Must match `OPEN_FILES_EVENT` in src-tauri/src/open_files.rs. */
export const OPEN_FILES_EVENT = 'open-files:queued';

/** Must match `MAX_PATHS_PER_HANDOFF` in src-tauri/src/open_files.rs. */
export const MAX_OPENED_FILES = 100;

/**
 * Several launches can arrive within a few milliseconds (Windows can start
 * one copy per selected file). The layout waits this long after the last
 * event before reading the queue, so they arrive as one batch.
 */
export const OPEN_FILES_SETTLE_MS = 200;

/**
 * The longest the Check page holds opened files for the Analysis Engine,
 * from when the page loads. The first start after an install can take one
 * to two minutes; an engine that never starts stays "connecting" for ever,
 * and the files must not wait for ever. After this they are checked as a
 * drop would be, with whatever checks can run.
 */
export const OPENED_FILES_ENGINE_WAIT_MS = 180_000;

export type RefusalReason = 'missing' | 'notAFile' | 'webAddress' | 'tooMany';

export interface RefusedOpen {
  name: string;
  reason: RefusalReason;
}

export interface OpenedFiles {
  paths: string[];
  refused: RefusedOpen[];
}

export interface FileToCheck {
  filePath: string;
  fileName: string;
}

export interface OpenedFilesPlan {
  /** Check this one file now, as a single result. */
  single: FileToCheck | null;
  /** Add these to the batch list. */
  batch: FileToCheck[];
  /** What to tell the user about files that were not taken, or null. */
  message: string | null;
  /** 'format' when every refusal is a type Jura Trace does not check. */
  messageType: 'format' | 'general' | null;
}

export function isEmptyOpened(o: OpenedFiles): boolean {
  return o.paths.length === 0 && o.refused.length === 0;
}

export function mergeOpened(list: OpenedFiles[]): OpenedFiles {
  return {
    paths: list.flatMap((o) => o.paths),
    refused: list.flatMap((o) => o.refused),
  };
}

export function fileNameOf(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

function nameList(names: string[]): string {
  const quoted = names.map((n) => `"${n}"`);
  if (quoted.length <= 3) {
    if (quoted.length === 1) return quoted[0];
    return `${quoted.slice(0, -1).join(', ')} and ${quoted[quoted.length - 1]}`;
  }
  return `${quoted.slice(0, 2).join(', ')} and ${quoted.length - 2} more`;
}

/** One plain sentence or two per kind of refusal, in a fixed order. */
export function refusalMessage(unsupported: string[], refused: RefusedOpen[]): string | null {
  const parts: string[] = [];
  const named = (reason: RefusalReason) => refused.filter((r) => r.reason === reason).map((r) => r.name);

  if (unsupported.length === 1) {
    parts.push(
      `"${unsupported[0]}" is not a format Jura Trace can check. Supported formats are ${SUPPORTED_FORMATS_LABEL}.`,
    );
  } else if (unsupported.length > 1) {
    parts.push(
      `${nameList(unsupported)} are not in a format Jura Trace can check. Supported formats are ${SUPPORTED_FORMATS_LABEL}.`,
    );
  }

  const missing = named('missing');
  if (missing.length === 1) {
    parts.push(`"${missing[0]}" could not be found. It may have been moved or deleted.`);
  } else if (missing.length > 1) {
    parts.push(`${nameList(missing)} could not be found. They may have been moved or deleted.`);
  }

  const folders = named('notAFile');
  if (folders.length === 1) {
    parts.push(`"${folders[0]}" is a folder, not a file. Open the files inside it instead.`);
  } else if (folders.length > 1) {
    parts.push(`${nameList(folders)} are folders, not files. Open the files inside them instead.`);
  }

  if (named('webAddress').length > 0) {
    parts.push('Only files on this computer can be opened this way. Web addresses and links were left out.');
  }

  const tooMany = refused.find((r) => r.reason === 'tooMany');
  if (tooMany) {
    parts.push(`Jura Trace takes up to ${MAX_OPENED_FILES} files at a time. ${tooMany.name} more were left out.`);
  }

  return parts.length ? parts.join(' ') : null;
}

/**
 * Decide what the Check page does with files from the operating system.
 * `busy` is true while a single check or a batch is running.
 */
export function planOpenedFiles(opened: OpenedFiles, busy: boolean): OpenedFilesPlan {
  const accepted: FileToCheck[] = [];
  const unsupported: string[] = [];
  const seen = new Set<string>();
  for (const filePath of opened.paths) {
    if (seen.has(filePath)) continue;
    seen.add(filePath);
    const fileName = fileNameOf(filePath);
    if (isSupportedFile(fileName)) accepted.push({ filePath, fileName });
    else unsupported.push(fileName);
  }

  const message = refusalMessage(unsupported, opened.refused);
  const messageType = message === null ? null : opened.refused.length === 0 ? 'format' : 'general';

  if (accepted.length === 1 && !busy) {
    return { single: accepted[0], batch: [], message, messageType };
  }
  return { single: null, batch: accepted, message, messageType };
}

/**
 * What the Check page says while opened files wait. They wait while the
 * Analysis Engine is starting, so a file opened at a cold start is not
 * checked without its AI and editing checks, and while another check or a
 * batch is running, so one result never replaces another mid-check.
 */
export function waitingMessage(files: number, reason: 'engine' | 'busy'): string {
  const what = files === 1 ? 'the file you opened' : `the ${files} files you opened`;
  return reason === 'engine'
    ? `Jura Trace will check ${what} when the Analysis Engine has started.`
    : `Jura Trace will check ${what} when the current check has finished.`;
}

export function fileCount(list: OpenedFiles[]): number {
  return list.reduce((n, o) => n + o.paths.length, 0);
}

// ── Inbox between the layout and the Check page ─────────────────────

/** Filled by the layout, emptied by the Check page. */
export const openedFilesInbox = writable<OpenedFiles[]>([]);

export function addToInbox(o: OpenedFiles): void {
  if (isEmptyOpened(o)) return;
  openedFilesInbox.update((list) => [...list, o]);
}

/** Empty the inbox and return everything in it as one set. */
export function drainInbox(): OpenedFiles {
  const list = get(openedFilesInbox);
  if (list.length === 0) return { paths: [], refused: [] };
  openedFilesInbox.set([]);
  return mergeOpened(list);
}

/** Read and empty the Rust queue. Outside the desktop app there is none. */
export async function takeOpenedFiles(): Promise<OpenedFiles> {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) {
    return { paths: [], refused: [] };
  }
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<OpenedFiles>('take_opened_files');
}
