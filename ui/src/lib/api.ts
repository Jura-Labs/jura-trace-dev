// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Tauri IPC wrapper for Jura Trace commands.
 *
 * When running inside Tauri, calls are dispatched via invoke().
 * When running in a browser (development), returns mock data so the
 * UI can be developed without the Rust backend running.
 */

import { SUPPORTED_EXTENSIONS } from './supportedFormats';
import type { Annotation, AppErrorResponse, AppStats, Asset, AudioMetadataResult, AuditLogEntry, CatalogueMatch, ConformantCertificateInfo, Fingerprint, HistoryPage, HistoryQuery, LicenceTier, ManifestInfo, MetadataSigningWarning, MonitorAlertCount, MonitorEvent, MonitorOverview, MonitorUrl, NetworkMode, NprResult, RisPreflight, RisSearchResult, RisStatus, ShadowConsistencyResult, SidecarHealth, SidecarStartupSnapshot, SidecarStartupStatus, SigningMode, SimilarAsset, SolarPosition, SpliceBoundaryResult, TimeEstimate, VerificationResult, VerificationSummary, VerifyMode, VideoDeepfakeResult, VideoFramesResult, VideoMetadataResult, WatermarkEmbedResult } from './types';
import type { SkippedFile } from './skippedFiles';
import type { VerificationRecordExport } from './verificationRecord';
import type { HowMade } from './howMade';

// Detect if running inside Tauri
const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/**
 * Parse an error thrown by a Tauri `invoke()` call into a structured object.
 *
 * Tauri commands that use `AppError` serialise their errors as a JSON object:
 *   `{ "code": "Sidecar", "message": "Analysis service unavailable: ..." }`
 *
 * Commands still using `map_err(|e| e.to_string())` return a plain string.
 * This helper normalises both into `{ code, message }` so callers can branch
 * on `code` without string-sniffing.
 */
export function parseAppError(err: unknown): { code: AppErrorResponse['code'] | null; message: string } {
  // Structured AppError from a migrated command — { code, message }
  if (
    err !== null &&
    typeof err === 'object' &&
    'code' in err &&
    'message' in err &&
    typeof (err as Record<string, unknown>).code === 'string' &&
    typeof (err as Record<string, unknown>).message === 'string'
  ) {
    return {
      code: (err as AppErrorResponse).code,
      message: (err as AppErrorResponse).message,
    };
  }

  // Plain string from a command using map_err(|e| e.to_string())
  if (typeof err === 'string') {
    return { code: null, message: err };
  }

  // Error object (e.g. thrown from the browser mock invoke())
  if (err instanceof Error) {
    return { code: null, message: err.message };
  }

  // Fallback for unknown shapes
  return { code: null, message: String(err) };
}

/**
 * Invoke a Tauri command, falling back to mock data in browser.
 */
async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri) {
    const { invoke: tauriInvoke } = await import('@tauri-apps/api/core');
    return tauriInvoke<T>(command, args);
  }
  throw new Error(`Tauri not available: ${command}`);
}

// ── Stats ──────────────────────────────────────────────────────────

export async function getStats(): Promise<AppStats> {
  try {
    return await invoke<AppStats>('get_stats');
  } catch {
    return { totalAssets: 0, totalFingerprints: 0, totalVerifications: 0, c2paSignedCount: 0 };
  }
}

// ── File picker filters ─────────────────────────────────────────────
//
// Single source of truth for which file extensions Jura Trace accepts in
// the Protect (import) and Verify (batch) workflows. Extracted for unit
// testability so future regressions that re-add unsupported formats
// trigger a Vitest failure before reaching pilots.
//
// Format support truth-grid (JTV-105 / 2026-04-28 four-agent audit, narrowed
// 2026-05-22 to C2PA validator-conformant scope):
//   * image/jpeg, png, tiff, webp — full pipeline AND validator-conformant
//     (matches the C2PA Validator submission accepted 2026-05-06).
// Removed from Protect for v1.0:
//   * heic, heif, avif, bmp — c2pa-rs CAN sign these (supports_signing on
//     the Rust side still allows them), but they are NOT in our validator-
//     conformance scope, so signing them produces output that we cannot
//     claim is conformant. Out of Protect; still accepted on Verify.
//   * pdf — never signed or watermarked. Verify reads it in document mode
//     (B5); the backend refuses to sign it.
//   * mp4, mov — video deepfake + C2PA experimental dropped from v1.0
//     per project_v1_video_audio_drop, returns in v1.0.1.
// Generator-track audit (2026-05-22) recommended restricting Protect's
// file dialog to the four conformant formats so users cannot inadvertently
// produce non-conformant signed output.

// v1.3.0: BMP is listed too, because Protect watermarks it, and HEIC and
// AVIF, which are fingerprinted. None of the three is signed. The drop zone
// takes the same set; see $lib/protectFormats.
export const PROTECT_FILE_FILTERS: { name: string; extensions: string[] }[] = [
  {
    name: 'Images Jura Trace can protect',
    extensions: ['jpg', 'jpeg', 'png', 'tiff', 'tif', 'webp', 'bmp', 'heic', 'heif', 'avif'],
  },
];

export const VERIFY_FILE_FILTERS: { name: string; extensions: string[] }[] = [
  {
    // Video dropped 2026-05-22 per project_v1_video_audio_drop. The
    // Verify pipeline accepts the wider image set (HEIC / HEIF / AVIF
    // included) because forensic analysis runs without signing. PDF
    // returned in B5 as read only document mode (no signing, no image
    // checks); Protect still refuses it.
    // MP4, MOV and M4A returned for a Content Credentials read only. The
    // list is SUPPORTED_EXTENSIONS, so the batch picker, the single picker
    // and both drop paths take the same files.
    name: 'Supported Files',
    extensions: [...SUPPORTED_EXTENSIONS],
  },
];

// ── Import ─────────────────────────────────────────────────────────

/**
 * Import files into the PROTECT pipeline.
 * In browser mode, returns mock assets for UI development.
 */
export async function importFiles(paths: string[]): Promise<ImportOutcome> {
  if (isTauri) {
    return invoke<ImportOutcome>('import_files', { paths });
  }
  // Browser mock: simulate importing by returning stub assets
  const assets: Asset[] = paths.map((p, i) => ({
    assetId: `mock-${Date.now()}-${i}`,
    filePath: p,
    fileName: p.split('/').pop() || p.split('\\').pop() || p,
    contentType: 'image' as const,
    mimeType: 'image/jpeg',
    fileSize: 1024 * (100 + Math.floor(Math.random() * 900)),
    width: 1920,
    height: 1080,
    c2paSigned: false,
    watermarked: false,
    fingerprinted: false,
    createdAt: new Date().toISOString(),
  }));
  return { assets, skipped: [] };
}

/**
 * What an import gives back: the files catalogued, and the files left out
 * for being over the pixel limit, each with its reason (v1.3.1).
 */
export interface ImportOutcome {
  assets: Asset[];
  skipped: SkippedFile[];
}

/**
 * Open a native file picker dialog and import selected files.
 * Returns an empty outcome if cancelled.
 */
/**
 * v1.3.0: fingerprint the HEIC and AVIF pictures in the library that have
 * none yet (the Analysis Engine decodes them). Returns the asset IDs now
 * being fingerprinted. The browser mock has none.
 */
export async function retryPendingFingerprints(): Promise<string[]> {
  if (!isTauri) return [];
  try {
    return await invoke<string[]>('retry_pending_fingerprints');
  } catch {
    return [];
  }
}

export async function openFileDialog(): Promise<ImportOutcome> {
  if (!isTauri) {
    // Browser fallback: use HTML file input
    return new Promise((resolve) => {
      const input = document.createElement('input');
      input.type = 'file';
      input.multiple = true;
      input.onchange = async () => {
        if (input.files?.length) {
          const paths = Array.from(input.files).map((f) => f.name);
          resolve(await importFiles(paths));
        } else {
          resolve({ assets: [], skipped: [] });
        }
      };
      input.click();
    });
  }

  const { open } = await import('@tauri-apps/plugin-dialog');
  const selected = await open({
    multiple: true,
    title: 'Import Files',
    filters: PROTECT_FILE_FILTERS,
  });

  if (!selected) return { assets: [], skipped: [] };
  const paths = Array.isArray(selected) ? selected : [selected];
  return importFiles(paths);
}

// ── Assets ─────────────────────────────────────────────────────────

export async function getAssets(): Promise<Asset[]> {
  try {
    return await invoke<Asset[]>('get_assets');
  } catch {
    return [];
  }
}

/** Get filtered assets with optional content type, signed status, fingerprint status, and search.
 *  Results are paginated — `limit` defaults to 200, `offset` to 0. */
export async function getFilteredAssets(
  contentType?: string,
  c2paSigned?: boolean,
  searchQuery?: string,
  fingerprinted?: boolean,
  limit?: number,
  offset?: number,
): Promise<Asset[]> {
  try {
    return await invoke<Asset[]>('get_filtered_assets', {
      contentType: contentType ?? null,
      c2paSigned: c2paSigned ?? null,
      fingerprinted: fingerprinted ?? null,
      searchQuery: searchQuery ?? null,
      limit: limit ?? null,
      offset: offset ?? null,
    });
  } catch {
    return [];
  }
}

/** Get recent assets for the dashboard. */
export async function getRecentAssets(limit?: number): Promise<Asset[]> {
  try {
    return await invoke<Asset[]>('get_recent_assets', {
      limit: limit ?? null,
    });
  } catch {
    return [];
  }
}

/** Delete an asset by ID. */
export async function deleteAsset(assetId: string): Promise<void> {
  await invoke<void>('delete_asset', { assetId });
}

/** Wipe the entire asset library. Returns the number of assets deleted.
 *  Destructive. UI must collect a typed-phrase confirmation before calling.
 *  Audit log is preserved so the wipe itself remains traceable. */
export async function clearAssetLibrary(): Promise<number> {
  return invoke<number>('clear_asset_library');
}

// ── Verify ─────────────────────────────────────────────────────────

export async function verifyContent(
  source: string,
  sourceType: string,
  mode: VerifyMode = 'deep',
): Promise<VerificationResult> {
  return invoke<VerificationResult>('verify_content', { source, sourceType, mode });
}

/** Run verification pipeline on a file.
 *  mode='fast' runs EXIF + C2PA only (<5 s).
 *  mode='deep' (default) runs the full forensic pipeline (30-60 s).
 */
export async function verifyFile(
  filePath: string,
  mode: VerifyMode = 'deep',
): Promise<VerificationResult> {
  return invoke<VerificationResult>('verify_content', {
    source: filePath,
    sourceType: 'file',
    mode,
  });
}

/** The practice images shipped with the app (BL-UX-006). */
export const SAMPLE_IMAGES = [
  'ai-generated-openai.png',
  'resaved-uncertain.jpg',
  'camera-photo.jpg',
  'jura-trace-signed.jpg',
] as const;
export type SampleImage = (typeof SAMPLE_IMAGES)[number];

/** Verify a bundled practice image. Recorded as a `sample` check, which the
 *  dashboard statistics leave out. */
export async function verifySample(name: SampleImage, mode: VerifyMode = 'deep'): Promise<VerificationResult> {
  return invoke<VerificationResult>('verify_sample', { name, mode });
}

/** Where a bundled practice image is on disk, for the preview. */
export async function getSampleImagePath(name: SampleImage): Promise<string> {
  return invoke<string>('get_sample_image_path', { name });
}

/** Verify content from a URL. Downloads and analyses the content.
 *  mode='fast' runs EXIF + C2PA only; mode='deep' (default) runs full pipeline.
 */
export async function verifyUrl(url: string, mode: VerifyMode = 'deep'): Promise<VerificationResult> {
  if (isTauri) {
    return invoke<VerificationResult>('verify_url', { url, mode });
  }
  // Browser mock
  return {
    sourceType: 'url',
    contentType: 'image',
    overallTrust: 0.65,
    metadataFlags: ['Mock URL verification'],
    elaScore: 0.2,
    c2paValid: false,
  };
}

/** Check ML sidecar health status. */
export async function checkSidecarHealth(): Promise<SidecarHealth | null> {
  try {
    if (isTauri) {
      return await invoke<SidecarHealth>('check_sidecar_health');
    }
    // Browser mock
    return {
      status: 'mock',
      version: '0.2.0-dev',
      service: 'jura-sidecar',
      capabilities: { ela: true, noise: true, copyMove: true, deepfake: true, jpegGhost: true, npr: true, watermark: true, clipDetect: false, videoMetadata: false, audioMetadata: false, videoFrames: false, videoDeepfake: false, transcription: false },
    };
  } catch {
    return null;
  }
}

/**
 * JTV-184 Phase 1 — fetch the current sidecar startup snapshot.
 *
 * Surfaces what the Rust shell knows about the sidecar lifecycle so the
 * Settings page can render a three-state badge instead of the old
 * binary online/offline indicator. The snapshot is cheap to fetch — it
 * reads a single AtomicU8 inside AppState; no HTTP probe to the sidecar
 * itself happens at this call site (the background probe in
 * `lib.rs:run()` owns that probing).
 *
 * Call this once on Settings-page mount to get the initial state
 * (events emitted before the listener attaches would otherwise be
 * missed) and then subscribe to {@link onSidecarStatusChanged} for
 * subsequent transitions.
 */
export async function getSidecarStartupStatus(): Promise<SidecarStartupSnapshot> {
  try {
    if (isTauri) {
      return await invoke<SidecarStartupSnapshot>('get_sidecar_startup_status');
    }
  } catch {
    // fall through to mock
  }
  return { status: 'notPresent', elapsedSecs: 0 };
}

/**
 * Subscribe to `sidecar-status-changed` Tauri events emitted by the
 * background readiness probe in the Rust shell. The callback fires on
 * each transition (NotPresent → Connecting → Ready). Returns an
 * unlisten function that must be called on component unmount.
 */
export async function onSidecarStatusChanged(
  callback: (status: SidecarStartupStatus) => void,
): Promise<() => void> {
  if (!isTauri) {
    return () => {};
  }
  // Lazy-import the event API so the browser-mock surface doesn't drag it.
  const { listen } = await import('@tauri-apps/api/event');
  const unlisten = await listen<SidecarStartupStatus>(
    'sidecar-status-changed',
    (event) => callback(event.payload),
  );
  return unlisten;
}

// ── Batch Verify ──────────────────────────────────────────────────

/**
 * Open a native file picker that allows multiple selections for batch verification.
 * Returns an array of { filePath, fileName } objects ready for batch queuing.
 */
export async function openBatchFileDialog(): Promise<{ filePath: string; fileName: string }[]> {
  if (!isTauri) {
    return new Promise((resolve) => {
      const input = document.createElement('input');
      input.type = 'file';
      input.multiple = true;
      input.onchange = () => {
        const files = Array.from(input.files ?? []);
        resolve(files.map(f => ({ filePath: f.name, fileName: f.name })));
      };
      input.click();
    });
  }

  const { open } = await import('@tauri-apps/plugin-dialog');
  const selected = await open({
    multiple: true,
    title: 'Select Files to Check',
    filters: VERIFY_FILE_FILTERS,
  });

  if (!selected) return [];
  const paths = Array.isArray(selected) ? selected : [selected];
  return paths.map(p => ({
    filePath: p,
    fileName: p.split('/').pop() ?? p.split('\\').pop() ?? p,
  }));
}

// ── C2PA ──────────────────────────────────────────────────────────

/** Check for existing metadata before C2PA signing. */
export async function checkMetadataBeforeSign(assetId: string): Promise<MetadataSigningWarning> {
  return invoke<MetadataSigningWarning>('check_metadata_before_sign', { assetId });
}


/** Sign an asset with C2PA provenance. */
/**
 * C2PA action vocabulary surfaced to the Protect-page selector.
 *
 *   * `'created'`  → the producer authored the content (default).
 *   * `'published'` → the producer is re-distributing pre-existing
 *                     content; the prior signer is preserved as a
 *                     `parentOf` ingredient.
 *
 * Maps to the Rust `c2pa::SignAction` enum (snake_case serde).
 * Generator-track audit item #9 (2026-05-22).
 */
export type SignAction = 'created' | 'published';

export async function signAsset(
  assetId: string,
  creatorName: string,
  license?: string,
  action: SignAction = 'created',
  howMade: HowMade | null = null,
  removeLocationAndSerial = false,
): Promise<Asset> {
  return invoke<Asset>('sign_asset', {
    assetId,
    creatorName,
    license: license || null,
    action,
    // Required by the backend for 'created' (v1.3.0).
    howMade,
    // Off keeps every metadata field in the signed copy (W48-17).
    removeLocationAndSerial,
  });
}

/** Read a C2PA manifest from a file. Returns null if no manifest found. */
export async function readManifest(filePath: string): Promise<ManifestInfo | null> {
  return invoke<ManifestInfo | null>('read_manifest', { filePath });
}

// ── Fingerprints ──────────────────────────────────────────────────

/** Get perceptual fingerprints for an asset. */
export async function getFingerprints(assetId: string): Promise<Fingerprint[]> {
  try {
    return await invoke<Fingerprint[]>('get_fingerprints', { assetId });
  } catch {
    return [];
  }
}

/** Find assets with similar perceptual hashes. */
export async function findSimilar(
  assetId: string,
  threshold?: number
): Promise<SimilarAsset[]> {
  try {
    return await invoke<SimilarAsset[]>('find_similar', {
      assetId,
      threshold: threshold ?? null,
    });
  } catch {
    return [];
  }
}

/**
 * Check whether an image already exists in the user's catalogue by
 * perceptual-fingerprint (pHash) matching.
 *
 * Strictly non-scoring: this command never affects `overallTrust` or any
 * `VerificationResult` field.  It is a standalone read-only catalogue
 * lookup intended for duplicate detection and re-upload guards.
 *
 * @param path - Absolute path to the query image file.
 * @param threshold - Maximum Hamming distance to include (default 10,
 *   maximum 15).  Pass 15 to widen the search into the "near" band.
 * @returns Array of catalogue matches sorted by distance ascending.
 *   Returns an empty array when the file is not an image type or no
 *   catalogued fingerprint is within the threshold.  In browser/mock mode
 *   always returns an empty array.
 */
export async function findCatalogueMatches(
  path: string,
  threshold?: number,
): Promise<CatalogueMatch[]> {
  if (!isTauri) {
    return [];
  }
  try {
    return await invoke<CatalogueMatch[]>('find_catalogue_matches', {
      path,
      threshold: threshold ?? null,
    });
  } catch {
    return [];
  }
}

// ── Version ────────────────────────────────────────────────────────

export async function getVersion(): Promise<string> {
  try {
    return await invoke<string>('get_version');
  } catch {
    return '0.1.0-dev';
  }
}

// ── False Positive Reporting ────────────────────────────────────────

/**
 * Submit a false positive report for a verification result.
 * Returns the generated report ID.
 *
 * # v1.0 caller contract (an internal decision note)
 *
 * The verify-page caller passes only the first three arguments
 * (`reasonCode`, `reasonNote`, `mimeType`). The Tier 2 fields below
 * (`deepfakeScore`, `deepfakeVerdict`, `signalScoresJson`) are
 * intentionally absent in v1.0 — they make the locally-stored report
 * a narrower fingerprint when combined with the timestamp and would
 * also need redaction at every export site. The signatures stay so
 * the Rust API is forward-compatible with the v1.0.1+ growth path.
 */
export async function markFalsePositive(
  reasonCode: string,
  reasonNote?: string,
  mimeType?: string,
  deepfakeScore?: number,
  deepfakeVerdict?: string,
  signalScoresJson?: string,
): Promise<string> {
  try {
    return await invoke<string>('mark_false_positive', {
      reasonCode,
      reasonNote: reasonNote ?? null,
      mimeType: mimeType ?? null,
      deepfakeScore: deepfakeScore ?? null,
      deepfakeVerdict: deepfakeVerdict ?? null,
      signalScoresJson: signalScoresJson ?? null,
    });
  } catch {
    // Browser mock: return a stub report ID
    return `mock-fp-${Date.now()}`;
  }
}

/**
 * Retrieve the total number of false positive reports submitted.
 */
export async function getFalsePositiveStats(): Promise<number> {
  try {
    return await invoke<number>('get_false_positive_stats');
  } catch {
    return 0;
  }
}

// ── Monitor ────────────────────────────────────────────────────────

/**
 * Retrieve the Monitor overview: protection summary, trust distribution,
 * recent audit activity, and daily activity counts.
 */
export async function getMonitorOverview(): Promise<MonitorOverview> {
  try {
    return await invoke<MonitorOverview>('get_monitor_overview');
  } catch {
    return {
      protection: {
        totalAssets: 0,
        c2paSigned: 0,
        watermarked: 0,
        fingerprinted: 0,
        byContentType: {},
      },
      trust: {
        total: 0,
        highCount: 0,
        mediumCount: 0,
        lowCount: 0,
        inconclusiveCount: 0,
        unbandedCount: 0,
        averageTrust: 0,
      },
      recentActivity: [],
      activityDays: [],
    };
  }
}

/**
 * Retrieve audit log entries.
 * @param limit  Maximum number of entries to return (default 50).
 * @param actionFilter  If provided, only return entries with this action value.
 * @param offset  Number of newer entries to skip, for paging.
 */
export async function getAuditLog(
  limit?: number,
  actionFilter?: string,
  offset?: number,
): Promise<AuditLogEntry[]> {
  try {
    return await invoke<AuditLogEntry[]>('get_audit_log', {
      limit: limit ?? null,
      offset: offset ?? null,
      actionFilter: actionFilter ?? null,
    });
  } catch {
    return [];
  }
}

/**
 * One page of History, filtered and counted in the database.
 * Read-only. Returns no rows if the backend is not there.
 */
export async function getHistoryPage(query: HistoryQuery): Promise<HistoryPage> {
  try {
    return await invoke<HistoryPage>('get_history_page', { query });
  } catch {
    return { entries: [], total: 0 };
  }
}

/**
 * Retrieve paginated verification history summaries.
 */
export async function getVerificationHistory(
  limit?: number,
  offset?: number,
): Promise<VerificationSummary[]> {
  try {
    return await invoke<VerificationSummary[]>('get_verification_history', {
      limit: limit ?? null,
      offset: offset ?? null,
    });
  } catch {
    return [];
  }
}

// ── Monitor URL Watchlist ────────────────────────────────────────────

/**
 * Register a URL for periodic monitoring.
 * @param url  The absolute URL to monitor.
 * @param label  Optional human-readable label.
 * @param frequency  Check cadence: "hourly" | "daily" (default) | "weekly".
 */
export async function addMonitorUrl(
  url: string,
  label?: string,
  frequency?: string,
): Promise<MonitorUrl> {
  return invoke<MonitorUrl>('add_monitor_url', {
    url,
    label: label ?? null,
    assetId: null,
    frequency: frequency ?? null,
  });
}

/**
 * Check one watched address now and record the event. A check the person
 * asks for, so it runs in Standard network mode too. Rejects with the
 * backend's error when the address is no longer on the list.
 * @param urlId  The URL record ID.
 */
export async function checkMonitorUrlNow(urlId: string): Promise<MonitorEvent> {
  return invoke<MonitorEvent>('check_monitor_url_now', { urlId });
}

/**
 * Remove a monitored URL and all its associated events.
 */
export async function removeMonitorUrl(urlId: string): Promise<void> {
  return invoke<void>('remove_monitor_url', { urlId });
}

/**
 * List all monitored URLs.
 * @param enabledOnly  If true, only return enabled (active) URLs.
 */
export async function listMonitorUrls(enabledOnly?: boolean): Promise<MonitorUrl[]> {
  try {
    return await invoke<MonitorUrl[]>('list_monitor_urls', {
      enabledOnly: enabledOnly ?? null,
    });
  } catch {
    return [];
  }
}

/**
 * Return the most recent check events for a given monitored URL.
 * @param urlId  The URL record ID.
 * @param limit  Maximum number of events to return (default 50).
 */
export async function getMonitorEvents(urlId: string, limit?: number): Promise<MonitorEvent[]> {
  try {
    return await invoke<MonitorEvent[]>('get_monitor_events', {
      urlId,
      limit: limit ?? null,
    });
  } catch {
    return [];
  }
}

/**
 * Unreviewed credential alerts (removed or changed Content Credentials not
 * yet reviewed) per watched address. Empty outside the desktop app.
 */
export async function getMonitorAlertCounts(): Promise<MonitorAlertCount[]> {
  if (!isTauri) return [];
  try {
    return await invoke<MonitorAlertCount[]>('get_monitor_alert_counts');
  } catch {
    return [];
  }
}

/**
 * Update the case management status and optional notes on a monitor event.
 * @param eventId  The event record ID.
 * @param status   One of: "new" | "investigating" | "resolved" | "escalated" | "dismissed".
 * @param notes    Optional free-text annotation.
 */
export async function updateMonitorCaseStatus(
  eventId: string,
  status: string,
  notes?: string,
): Promise<void> {
  return invoke<void>('update_monitor_case_status', {
    eventId,
    status,
    notes: notes ?? null,
  });
}

// ── Protect thumbnails ──────────────────────────────────────────────

/**
 * Ask the app to let the window show one library picture as a thumbnail.
 * The app looks the asset up by its ID and allows that one file when it is
 * a picture that still exists. Returns whether it was allowed.
 */
export async function allowAssetThumbnail(assetId: string): Promise<boolean> {
  if (isTauri) {
    return invoke<boolean>('allow_asset_thumbnail', { assetId });
  }
  return false;
}

// ── Watermarking ────────────────────────────────────────────────────

/**
 * Add an invisible TrustMark-Q watermark to an image asset. The mark
 * carries a random ID chosen by the app; nothing the user types goes in.
 * The marked copy becomes the asset's working file, ready to sign.
 */
export async function embedWatermark(assetId: string): Promise<WatermarkEmbedResult> {
  if (isTauri) {
    return invoke<WatermarkEmbedResult>('embed_watermark_asset', { assetId });
  }
  // Browser mock
  return {
    outputPath: `/mock/output/${assetId}_wm.jpg`,
    markId: '0123456789abcdef',
    formatChanged: false,
    psnr: 46.9,
    lowPsnr: false,
    centreOnly: false,
    success: true,
    message: 'Watermark added.',
  };
}

/**
 * The register's thumbnail of a marked copy, as base64 JPEG, or null when
 * this computer holds none. Render it through a blob: URL; the CSP blocks
 * data: images.
 */
export async function getWatermarkThumbnail(markId: string): Promise<string | null> {
  if (isTauri) {
    return invoke<string | null>('get_watermark_thumbnail', { markId });
  }
  // Browser mock: no register in the browser.
  return null;
}

// ── Video / Audio Metadata ──────────────────────────────────────────

/**
 * Retrieve technical metadata from a video asset.
 * @param assetId  The asset to inspect.
 */
export async function getVideoMetadata(assetId: string): Promise<VideoMetadataResult> {
  if (isTauri) {
    try {
      return await invoke<VideoMetadataResult>('get_video_metadata', { assetId });
    } catch {
      // Command not yet registered — return empty result
    }
  }
  // Browser mock
  return {
    duration: 142.5,
    codec: 'h264',
    width: 1920,
    height: 1080,
    fps: 25,
    hasAudio: true,
    audioCodec: 'aac',
    bitrate: 4500000,
    fileSize: undefined,
    success: true,
    message: 'Video metadata (mock)',
  };
}

/**
 * Retrieve technical metadata from an audio asset.
 * @param assetId  The asset to inspect.
 */
export async function getAudioMetadata(assetId: string): Promise<AudioMetadataResult> {
  if (isTauri) {
    try {
      return await invoke<AudioMetadataResult>('get_audio_metadata', { assetId });
    } catch {
      // Command not yet registered — return empty result
    }
  }
  // Browser mock
  return {
    duration: 210.3,
    codec: 'flac',
    sampleRate: 44100,
    channels: 2,
    bitrate: 1411200,
    fileSize: undefined,
    success: true,
    message: 'Audio metadata (mock)',
  };
}

/**
 * Extract representative frame thumbnails from a video asset.
 * Returns a small set of base64-encoded JPEG thumbnails evenly spaced
 * across the video duration.
 * @param assetId  The video asset to sample.
 * @param count    Number of frames to extract (default 4).
 */
export async function getVideoFrames(
  assetId: string,
  count: number = 4,
): Promise<VideoFramesResult> {
  if (isTauri) {
    try {
      return await invoke<VideoFramesResult>('get_video_frames', { assetId, count });
    } catch {
      // Command not yet registered — return empty result
    }
  }
  // Browser mock — return an empty result so the UI degrades gracefully
  return {
    frames: [],
    count: 0,
    duration: undefined,
    success: false,
    message: 'Video frame extraction not available (mock)',
  };
}

// ── Database Path Configuration ────────────────────────────────────

/**
 * Return the current database file path.
 * Returns an empty string if the command is unavailable (browser context).
 */
export async function getDbPath(): Promise<string> {
  try {
    return await invoke<string>('get_db_path');
  } catch {
    return '';
  }
}

/**
 * Move the database to a new location.
 *
 * The Rust backend copies the existing database to the new path atomically
 * (copy to temp, verify with SQLite, rename), then persists the new path in
 * config.json. If any step fails, the original path is unchanged.
 *
 * @param newPath  Absolute path to the new database file location.
 * @returns        The resolved new path on success, or throws with an error message.
 */
export async function setDbPath(newPath: string): Promise<string> {
  return invoke<string>('set_db_path', { newPath });
}

// ── Backup & Restore (JTV-130) ─────────────────────────────────────

/** Result of `backupDatabase`. */
export interface BackupResult {
  snapshotPath: string;
  manifestPath: string;
  sha256: string;
  schemaVersion: number;
  timestamp: string;
}

/** Result of `restoreDatabase` — returned for both validate-only and confirmed runs. */
export interface RestoreResult {
  success: boolean;
  snapshotSchemaVersion: number;
  currentSchemaVersion: number;
  assetCount: number;
  auditChainValid: boolean;
  message: string;
}

/** Result of `importAssetsCsv`. */
export interface CsvImportResult {
  imported: number;
  skippedDuplicates: number;
  failed: number;
  errors: string[];
}

/**
 * Write a `VACUUM INTO` snapshot of the current database to a user-chosen
 * directory.  The snapshot file plus a JSON manifest sidecar are placed in
 * `destDir` with timestamps in their names.  POSIX permissions are set
 * to 0o600 on the snapshot file.
 */
export async function backupDatabase(destDir: string): Promise<BackupResult> {
  return invoke<BackupResult>('backup_database', { destDir });
}

/**
 * Auto-backup the database before the Tauri updater applies a new install.
 *
 * Resolves a stable per-user auto-backup directory under the OS-standard
 * application-data location (e.g. `~/Library/Application Support/Jura Trace/auto-backups/`
 * on macOS), creates it if missing, and writes the snapshot there.  Returns
 * the same `BackupResult` shape as the manual backup path so the snapshot
 * path can be surfaced to the user before the install proceeds.
 *
 * Call this between confirming an update is available and invoking
 * `update.downloadAndInstall()`.  If it throws, the caller should offer the
 * user a clear "abort update" choice — proceeding without a backup risks
 * data loss if the new version's schema migration fails.
 */
export async function autoBackupBeforeUpdate(): Promise<BackupResult> {
  return invoke<BackupResult>('auto_backup_before_update');
}

/**
 * Validate or restore a database snapshot.
 *
 * Two-phase pattern: call with `confirmed=false` first to populate the
 * destructive-action confirmation modal, then re-call with `confirmed=true`
 * if the user proceeds.  The Rust backend re-runs validation on the
 * confirmed call as a last-second tamper guard.
 */
export async function restoreDatabase(
  snapshotPath: string,
  confirmed: boolean,
): Promise<RestoreResult> {
  return invoke<RestoreResult>('restore_database', { snapshotPath, confirmed });
}

/**
 * Import asset metadata rows from a CSV catalogue file.
 *
 * The CSV must have a `file_path` column at minimum.  Optional columns:
 * `sha256_hash`, `file_name`, `content_type`, `c2pa_signed`, `watermarked`.
 * Rows whose SHA-256 already exists in the catalogue are skipped silently.
 * Hard cap of 10 000 rows.
 */
export async function importAssetsCsv(csvPath: string): Promise<CsvImportResult> {
  return invoke<CsvImportResult>('import_assets_csv', { csvPath });
}

// ── Setup wizard Flag ───────────────────────────────────────────────

/**
 * Return whether the first-run setup wizard should be suppressed.
 *
 * When an IT administrator sets `"skip_setup_wizard": true` in the
 * application's `config.json`, this returns `true` and the wizard is not
 * shown, regardless of localStorage state.
 *
 * Defaults to `false` when the field is absent (backward-compatible with
 * existing installations that have no such key in config.json).
 */
export async function getSkipWizard(): Promise<boolean> {
  try {
    return await invoke<boolean>('get_skip_wizard');
  } catch {
    // In browser mode or if the command is unavailable, never suppress the wizard.
    return false;
  }
}

// ── Licence Tier ────────────────────────────────────────────────────

/**
 * Return the current licence tier from the Rust backend.
 *
 * The tier is loaded from config.json at startup and defaults to 'community'.
 * This is a pilot-phase helper — it does not enforce feature gates.
 */
export async function getLicenceTier(): Promise<LicenceTier> {
  try {
    return await invoke<LicenceTier>('get_licence_tier');
  } catch {
    return 'community';
  }
}

/**
 * Persist a licence tier change to config.json.
 *
 * For pilot/admin use only. The change takes effect immediately in the
 * running session and survives application restarts.
 *
 * @param tier  The tier to activate.
 */
export async function setLicenceTier(tier: LicenceTier): Promise<void> {
  return invoke<void>('set_licence_tier', { tier });
}

// ── Power-saver mode ─────────────────────────────────────────────────

/**
 * Return the current power-saver mode preference.
 * Defaults to `false` when the setting has not been written to config.json.
 */
export async function getPowerSaverMode(): Promise<boolean> {
  try {
    return await invoke<boolean>('get_power_saver_mode');
  } catch {
    return false;
  }
}

/**
 * Persist the power-saver mode preference.
 *
 * When enabled, the analysis engine is stopped after five minutes of
 * inactivity. The first verification afterwards takes 30–90 seconds longer
 * while the engine reloads.
 */
export async function setPowerSaverMode(enabled: boolean): Promise<void> {
  return invoke<void>('set_power_saver_mode', { enabled });
}

// ── Keyless local API access (v1.3.0) ──────────────────────────────

/**
 * Whether programs on this computer may check files through the local
 * REST API without a key. Off by default; `false` outside Tauri.
 */
export async function getApiKeylessLocal(): Promise<boolean> {
  try {
    return await invoke<boolean>('get_api_keyless_local');
  } catch {
    return false;
  }
}

/**
 * Turn keyless local access on or off. Saved, and applied to the running
 * API at once. Signing, keys, settings and History still need a key.
 */
export async function setApiKeylessLocal(enabled: boolean): Promise<void> {
  return invoke<void>('set_api_keyless_local', { enabled });
}

// ── API Key Management ─────────────────────────────────────────────

export interface ApiKeyInfo {
  keyId: string;
  name: string;
  rateLimit: number;
  revoked: boolean;
  createdAt: string;
}

export interface CreateKeyResult {
  keyId: string;
  key: string;
  name: string;
  rateLimit: number;
}

/** Create a new API key for the local REST API (port 8300). */
export async function createApiKey(name: string, rateLimit?: number): Promise<CreateKeyResult> {
  return invoke<CreateKeyResult>('create_api_key', { name, rateLimit });
}

/** List all API keys (active and revoked). */
export async function listApiKeys(): Promise<ApiKeyInfo[]> {
  try {
    return await invoke<ApiKeyInfo[]>('list_api_keys');
  } catch {
    return [];
  }
}

/** Revoke an API key by ID. */
export async function revokeApiKey(keyId: string): Promise<void> {
  return invoke<void>('revoke_api_key', { keyId });
}

// ── Video Deepfake Analysis ─────────────────────────────────────────

/**
 * Analyse a video file for AI-generated or manipulated frames.
 * @param filePath  Path to the video file.
 * @param mode      Analysis mode: 'standard' (6 frames) or 'deep' (20).
 *                  Legacy 'archival' is accepted by the Rust backend and
 *                  aliased to 'deep' (retired 2026-04-22); the previously
 *                  advertised 40-frame extraction was never realised — the
 *                  sidecar capped at 20.
 */
export async function analyseVideoDeepfake(
  filePath: string,
  mode: string = 'standard',
): Promise<VideoDeepfakeResult> {
  if (isTauri) {
    try {
      return await invoke<VideoDeepfakeResult>('analyse_video_deepfake', { filePath, mode });
    } catch {
      // Command not yet registered or sidecar unavailable
    }
  }
  // Browser mock
  return {
    frameResults: [
      { frameIndex: 0, timestamp: 1.5, score: 0.22, suspicious: false, verdictLevel: 'authentic', signals: [] },
      { frameIndex: 1, timestamp: 3.0, score: 0.38, suspicious: false, verdictLevel: 'inconclusive', signals: [] },
      { frameIndex: 2, timestamp: 4.5, score: 0.65, suspicious: true, verdictLevel: 'synthetic', signals: [] },
      { frameIndex: 3, timestamp: 6.0, score: 0.31, suspicious: false, verdictLevel: 'authentic', signals: [] },
      { frameIndex: 4, timestamp: 7.5, score: 0.28, suspicious: false, verdictLevel: 'authentic', signals: [] },
      { frameIndex: 5, timestamp: 9.0, score: 0.19, suspicious: false, verdictLevel: 'authentic', signals: [] },
    ],
    aggregateScore: 0.37,
    aggregateVerdict: 'inconclusive',
    aggregateConfidence: 'medium',
    framesAnalysed: 6,
    framesRequested: 6,
    temporalAvailable: true,
    temporalNoiseDrift: 0.12,
    temporalSpectralDrift: 0.08,
    temporalLbpDrift: 0.15,
    mode: 'standard',
    duration: 10.5,
    success: true,
    message: 'Analysed 6 frames in standard mode. 1 frame flagged as suspicious.',
  };
}

// ── Solar Position ──────────────────────────────────────────────────

/**
 * Calculate the solar position (azimuth and elevation) at a given GPS
 * coordinate and UTC datetime using the NOAA solar position algorithm.
 *
 * Useful for cross-referencing image shadow direction with the expected
 * sun position at the reported capture location and time.
 *
 * @param lat      GPS latitude in decimal degrees.
 * @param lon      GPS longitude in decimal degrees.
 * @param year     Year (e.g. 2024).
 * @param month    Month (1–12).
 * @param day      Day of month (1–31).
 * @param hourUtc  Hour of day in UTC (0–23).
 */
export async function calculateSunPosition(
  lat: number,
  lon: number,
  year: number,
  month: number,
  day: number,
  hourUtc: number,
): Promise<SolarPosition> {
  return invoke<SolarPosition>('calculate_sun_position', {
    latitude: lat,
    longitude: lon,
    year,
    month,
    day,
    hourUtc,
  });
}

// ── Sprint 24 investigation APIs ────────────────────────────────────

/**
 * Estimate the time of day from a measured shadow azimuth angle.
 *
 * Given a GPS coordinate, date, and the azimuth of a shadow measured from
 * an image, returns up to two candidate UTC times at which the sun would
 * have cast a shadow in that direction.
 *
 * @param lat            GPS latitude in decimal degrees.
 * @param lon            GPS longitude in decimal degrees.
 * @param year           Year (e.g. 2024).
 * @param month          Month (1–12).
 * @param day            Day of month (1–31).
 * @param shadowAzimuth  Measured shadow direction in degrees (0–360, clockwise from north).
 */
export async function estimateShadowTime(
  lat: number,
  lon: number,
  year: number,
  month: number,
  day: number,
  shadowAzimuth: number,
): Promise<TimeEstimate[]> {
  return invoke<TimeEstimate[]>('estimate_shadow_time', {
    latitude: lat,
    longitude: lon,
    year,
    month,
    day,
    shadowAzimuth,
  });
}

// ── Annotations ─────────────────────────────────────────────────────

/**
 * Persist an annotation associated with a verification result or asset.
 *
 * The geometry is stored as a JSON string (`dataJson`) so the Rust backend
 * can record it without parsing the shape. All coordinates should be in
 * natural image pixels so annotations scale correctly on different displays.
 *
 * @param annotationType  Shape type: 'arrow' | 'circle' | 'rectangle' | 'text'.
 * @param dataJson        Serialised `AnnotationData` geometry.
 * @param assetId         Optional asset the annotation belongs to.
 * @param verificationId  Optional verification the annotation belongs to.
 */
export async function saveAnnotation(
  annotationType: string,
  dataJson: string,
  assetId?: string,
  verificationId?: string,
): Promise<Annotation> {
  if (isTauri) {
    return invoke<Annotation>('save_annotation', {
      annotationType,
      dataJson,
      assetId: assetId ?? null,
      verificationId: verificationId ?? null,
    });
  }
  // Browser mock — return a stub with a generated ID so the UI can render immediately
  return {
    annotationId: crypto.randomUUID(),
    annotationType: annotationType as Annotation['annotationType'],
    dataJson,
    assetId,
    verificationId,
    createdAt: new Date().toISOString(),
  };
}

/**
 * Retrieve all annotations for a given asset or verification result.
 *
 * Returns an empty array if neither `assetId` nor `verificationId` is
 * provided, or when running in browser mode.
 *
 * @param assetId         Filter by asset ID.
 * @param verificationId  Filter by verification ID.
 */
export async function getAnnotations(
  assetId?: string,
  verificationId?: string,
): Promise<Annotation[]> {
  try {
    if (isTauri) {
      return await invoke<Annotation[]>('get_annotations', {
        assetId: assetId ?? null,
        verificationId: verificationId ?? null,
      });
    }
    // Browser mock — no persisted annotations available
    return [];
  } catch {
    return [];
  }
}

/**
 * Delete a single annotation by its ID.
 *
 * @param annotationId  The ID of the annotation to remove.
 */
export async function deleteAnnotationApi(annotationId: string): Promise<void> {
  if (isTauri) {
    return invoke<void>('delete_annotation', { annotationId });
  }
  // Browser mock — no-op
}

// ── BYOC Signing mode ──────────────────────────────────────────────────────

/**
 * Returns the active C2PA signing mode for this installation.
 * Defaults to 'bedrock' on first run (before signing_config.json is written).
 */
export async function getSigningMode(): Promise<SigningMode> {
  if (isTauri) {
    return invoke<SigningMode>('get_signing_mode');
  }
  return 'bedrock';
}

/**
 * Pre-seal disclosure data for the Protect Sign panel. Surfaces three
 * signed-but-previously-hidden claims (claim generator, TSA URL, cert
 * fingerprint) so producers can review them before sealing. C2PA UX Rec
 * v1.4 §3 Transparency.
 */
export interface SigningDisclosure {
  claim_generator: string;
  /** null when Standard mode's remembered answer is "no timestamp" (BL-CLAIM-004). */
  tsa_url: string | null;
  cert_sha256_fingerprint: string;
  /** The organisation set in Settings; null when never set (v1.3.0). */
  organisation: string | null;
  /** What other tools show as the signer, read from the certificate. */
  signer_name: string;
}

/** The organisation this install signs as (v1.3.0), or null. */
export async function getSigningOrganisation(): Promise<string | null> {
  if (!isTauri) return null;
  return invoke<string | null>('get_signing_organisation');
}

/**
 * Set, or clear with null, the organisation this install signs as. Issues a
 * new local signing certificate that names it; returns its fingerprint.
 */
export async function setSigningOrganisation(name: string | null): Promise<string> {
  return invoke<string>('set_signing_organisation', { name });
}

/**
 * Returns the disclosure data for the current install. Backend reads the
 * active signing certificate and hashes it; result is safe to display.
 * Returns null in browser-mock mode (the Sign panel falls back to the
 * pre-existing "Software: Jura Trace" row).
 */
export async function getSigningDisclosure(): Promise<SigningDisclosure | null> {
  if (!isTauri) return null;
  try {
    return await invoke<SigningDisclosure>('get_signing_disclosure');
  } catch {
    return null;
  }
}

/**
 * Builds and signs a Verification Record for a result, in Rust.
 * The signing key stays on the Rust side; what comes back is the four files'
 * contents. Throws with the reason when the record cannot be made, for
 * example when the result carries no SHA-256 of the file.
 */
export async function exportVerificationRecord(
  result: VerificationResult,
  fileName: string | null,
): Promise<VerificationRecordExport> {
  if (!isTauri) {
    throw new Error('An Examination Record can only be signed in the desktop application.');
  }
  return invoke<VerificationRecordExport>('export_verification_record', { result, fileName });
}

/**
 * Switches the active C2PA signing mode.
 * Throws if caller tries to set 'conformant' while no cert is imported.
 */
export async function setSigningMode(mode: SigningMode): Promise<void> {
  if (isTauri) {
    return invoke<void>('set_signing_mode', { mode });
  }
  // Browser mock — no-op
}

/**
 * Returns metadata for the currently imported conformant certificate,
 * or null if no certificate has been imported.
 */
export async function getConformantCertInfo(): Promise<ConformantCertificateInfo | null> {
  if (isTauri) {
    return invoke<ConformantCertificateInfo | null>('get_conformant_cert_info');
  }
  return null;
}

/**
 * Imports a user-provided PEM certificate chain and private key.
 * Validates against the C2PA conformance profile (AKI, SKI, Key Usage, EKU),
 * verifies the key matches the cert, and persists both to the app data directory.
 *
 * @param certPath  Absolute path to the PEM certificate chain file.
 * @param keyPath   Absolute path to the PEM private key file.
 * @returns Metadata for the imported certificate.
 * @throws AppError with a descriptive message if validation fails.
 */
export async function importConformantCertificate(
  certPath: string,
  keyPath: string,
): Promise<ConformantCertificateInfo> {
  if (isTauri) {
    return invoke<ConformantCertificateInfo>('import_conformant_certificate', { certPath, keyPath });
  }
  throw new Error('Certificate import is only available in the desktop application.');
}

/**
 * Deletes the stored conformant certificate files and reverts the active
 * signing mode to Bedrock. Idempotent — safe to call when no cert is imported.
 */
export async function clearConformantCert(): Promise<void> {
  if (isTauri) {
    return invoke<void>('clear_conformant_cert');
  }
  // Browser mock — no-op
}

// ── Network access Mode ────────────────────────────────────────────

/**
 * Returns the current network access mode for this installation.
 *
 * - `standard`: fully local, no outbound network connections.
 * - `enhanced` (the shipped default since 2026-04-25): enables optional online
 *   features: the historical weather lookup, the Watched Locations
 *   scheduler and, from v1.3.0 (C3), fetching Content Credentials a file
 *   keeps online (Trace fetches them itself through its public-address
 *   checks; the c2pa crate is still built without `fetch_remote_manifests`).
 *
 * The mode does NOT change how credentials carried in the file are checked,
 * which is byte-identical either way: `c2pa.rs` reduces the flag to a
 * recorded label, and c2pa-rs never fetches OCSP or CRL (it checks a
 * stapled OCSP response offline in both modes).
 * This comment previously claimed OCSP/CRL revocation checks and remote
 * Content Credentials retrieval; neither has ever happened. See BL-CLAIM-003.
 *
 * Defaults to 'standard' when the command is unavailable (browser context).
 */
export async function getNetworkMode(): Promise<NetworkMode> {
  if (isTauri) {
    try {
      return await invoke<NetworkMode>('get_network_mode');
    } catch {
      // Command not yet registered — fall through to default
    }
  }
  return 'standard';
}

/**
 * Persist a network access mode change.
 *
 * @param mode  'standard' for fully local; 'enhanced' for online verification features.
 * @returns     The resolved mode on success.
 */
export async function setNetworkMode(mode: NetworkMode): Promise<NetworkMode> {
  if (isTauri) {
    try {
      return await invoke<NetworkMode>('set_network_mode', { mode });
    } catch {
      // Command not yet registered — return the requested mode as a no-op mock
    }
  }
  return mode;
}

/**
 * What signing does about the trusted timestamp (BL-CLAIM-004, option 3).
 * `effective` is 'ask' when Standard mode is on and the user has not yet
 * answered; signing is refused in that state, so the UI asks first.
 */
export interface SigningTimestampChoice {
  networkMode: NetworkMode;
  /** true = timestamp in Standard mode, false = no timestamp, null = not asked yet. */
  standardModeAnswer: boolean | null;
  effective: 'use' | 'skip' | 'ask';
}

export async function getSigningTimestampChoice(): Promise<SigningTimestampChoice> {
  if (isTauri) {
    return await invoke<SigningTimestampChoice>('get_signing_timestamp_choice');
  }
  return { networkMode: 'enhanced', standardModeAnswer: null, effective: 'use' };
}

/** Remember the Standard-mode answer; null forgets it so the app asks again. */
export async function setSigningTimestampChoice(
  answer: boolean | null,
): Promise<SigningTimestampChoice> {
  if (isTauri) {
    return await invoke<SigningTimestampChoice>('set_signing_timestamp_choice', { answer });
  }
  return {
    networkMode: 'standard',
    standardModeAnswer: answer,
    effective: answer === null ? 'ask' : answer ? 'use' : 'skip',
  };
}

// ──────────────────────────────────────────────────────────────────
// On-demand investigation tools (NPR, Shadow Consistency, Splice
// Boundary).  These detectors do not auto-run in any verify mode —
// see src-tauri/src/lib.rs:1620 — and are surfaced via dedicated
// IPC commands so the v2 verify page's on-demand-tools footer can
// trigger them without re-running the full pipeline.  Each command
// expects a previously-verified file path; the caller is responsible
// for merging the returned result back into the active
// VerificationResult so subsequent renders pick up the new row.
// ──────────────────────────────────────────────────────────────────

/**
 * Run NPR (Neighbouring Pixel Relationships) analysis on demand.
 */
export async function runNprOnDemand(filePath: string): Promise<NprResult> {
  if (isTauri) {
    return await invoke<NprResult>('run_npr_on_demand', { filePath });
  }
  // Browser mock — returns a benign clean-state result so dev preview
  // does not visually claim manipulation when no sidecar is attached.
  return {
    score: 0.05,
    suspicious: false,
    hvCorrelation: 0.91,
    diffVarianceRatio: 0.6,
    hfEnergyRatio: 0.4,
    heatmapUrl: '',
    summary: 'Browser preview — no analysis run.',
  };
}

/**
 * Run shadow consistency analysis on demand.
 */
export async function runShadowConsistencyOnDemand(
  filePath: string,
): Promise<ShadowConsistencyResult> {
  if (isTauri) {
    return await invoke<ShadowConsistencyResult>('run_shadow_consistency_on_demand', { filePath });
  }
  return {
    score: 0.05,
    suspicious: false,
    inconsistentRegions: 0,
    totalRegions: 12,
    globalLightDirection: 90.0,
    heatmapUrl: '',
    summary: 'Browser preview — no analysis run.',
  } as ShadowConsistencyResult;
}

/**
 * Run splice boundary analysis on demand.
 */
export async function runSpliceBoundaryOnDemand(
  filePath: string,
): Promise<SpliceBoundaryResult> {
  if (isTauri) {
    return await invoke<SpliceBoundaryResult>('run_splice_boundary_on_demand', { filePath });
  }
  return {
    score: 0.05,
    suspicious: false,
    suspiciousBoundaries: 0,
    totalBoundariesChecked: 0,
    boundaries: [],
    heatmapUrl: '',
    summary: 'Browser preview — no analysis run.',
  } as SpliceBoundaryResult;
}

/**
 * Historical weather conditions for a single (lat, lon, date, hour) tuple.
 * Returned by `fetchWeatherContext`; mirrors the Rust `WeatherContext` struct.
 */
export interface WeatherContext {
  temperature: number;
  cloudCover: number;
  precipitation: number;
  visibility: number;
  windSpeed: number;
}

/**
 * Fetch historical weather conditions for a GPS coordinate, date, and hour
 * from the Open-Meteo archive. Moved server-side to the Rust IPC layer so
 * the Enhanced-mode network gate is enforced before any outbound HTTP call
 * is made — the previous frontend `networkMode === 'enhanced'` check was
 * bypassable from the browser console (security audit 2026-05-16 NEW-MED-1
 * / JTV-183).
 *
 * Throws if network mode is Standard, if inputs are out of range, or if the
 * upstream API is unreachable.
 */
export async function fetchWeatherContext(
  latitude: number,
  longitude: number,
  date: string,
  hour: number,
): Promise<WeatherContext> {
  if (isTauri) {
    return await invoke<WeatherContext>('fetch_weather_context', {
      latitude,
      longitude,
      date,
      hour,
    });
  }
  throw new Error('Weather context lookup is only available in the desktop application.');
}


// ── Reverse image search (B3, v1.3.0) ──────────────────────────────
// Bring your own Google Cloud Vision key. The key goes to the backend in
// `risSetKey` and nowhere else: it is never returned, cached or logged here.
// The backend enforces Enhanced mode, the per-search consent, the file hash
// binding and the daily cap; the UI only mirrors those gates.
//
// Browser mocks (plain `npm run dev`) keep one boolean for "a key is saved",
// never the key itself, so the whole flow can be exercised without Rust.

const RIS_MOCK_CAP = 50;
const RIS_MOCK_MAX_BYTES = 7 * 1024 * 1024;
let risMockConfigured = false;
let risMockCalls = 0;

function risMockStatus(): RisStatus {
  return {
    enhanced: true,
    keystoreAvailable: true,
    provider: 'google_vision',
    configured: risMockConfigured,
    callsToday: risMockCalls,
    callsThisMonth: risMockCalls,
    dailyCap: RIS_MOCK_CAP,
    maxImageBytes: RIS_MOCK_MAX_BYTES,
  };
}

function risMockError(kind: string, message: string): AppErrorResponse {
  return { code: 'Ris', kind: kind as AppErrorResponse['kind'], message };
}

/** Reverse image search status: mode, key store, whether a key is saved, today's count. */
export async function risGetStatus(): Promise<RisStatus> {
  if (isTauri) return invoke<RisStatus>('ris_get_status');
  return risMockStatus();
}

/** Save (or replace) the Google Cloud Vision key in the OS key store. */
export async function risSetKey(key: string): Promise<RisStatus> {
  if (isTauri) return invoke<RisStatus>('ris_set_key', { key });
  if (key.trim().length < 20) throw risMockError('invalid_key_format', 'mock: key too short');
  risMockConfigured = true;
  return risMockStatus();
}

/** Remove the saved key. Idempotent. */
export async function risDeleteKey(): Promise<RisStatus> {
  if (isTauri) return invoke<RisStatus>('ris_delete_key');
  risMockConfigured = false;
  return risMockStatus();
}

/** Hash and size the file locally before asking for consent. Sends nothing. */
export async function risPreflight(filePath: string): Promise<RisPreflight> {
  if (isTauri) return invoke<RisPreflight>('ris_preflight', { filePath });
  return {
    imageSha256: '0'.repeat(64),
    sizeBytes: 1_234_567,
    maxImageBytes: RIS_MOCK_MAX_BYTES,
    fileName: filePath.split(/[\\/]/).pop() || filePath,
  };
}

/**
 * Send the image to Google Cloud Vision. Call only after the person has
 * confirmed the dialog; `expectedSha256` comes from `risPreflight`, so a
 * file changed in between is refused (`file_changed`) before anything is sent.
 */
export async function risSearch(
  filePath: string,
  consentGiven: boolean,
  expectedSha256: string,
): Promise<RisSearchResult> {
  if (isTauri) return invoke<RisSearchResult>('ris_search', { filePath, consentGiven, expectedSha256 });
  if (!consentGiven) throw risMockError('consent_required', 'mock: no consent');
  if (!risMockConfigured) throw risMockError('no_key', 'mock: no key');
  if (risMockCalls >= RIS_MOCK_CAP) throw risMockError('daily_cap_reached', 'mock: cap');
  risMockCalls += 1;
  await new Promise((r) => setTimeout(r, 600));
  return {
    provider: 'google_vision',
    imageSha256: expectedSha256,
    searchedAt: new Date().toISOString(),
    total: 4,
    fullCount: 2,
    metadataRemoved: true,
    partialCount: 1,
    similarCount: 1,
    callsToday: risMockCalls,
    dailyCap: RIS_MOCK_CAP,
    matches: [
      { domain: 'example.org', pageUrl: 'https://example.org/news/2026/flood', pageTitle: 'Flooding in the valley', imageUrl: 'https://example.org/img/flood.jpg', matchKind: 'full' },
      { domain: 'example.com', pageUrl: 'https://example.com/gallery?id=42', pageTitle: null, imageUrl: null, matchKind: 'full' },
      { domain: 'example.net', pageUrl: 'http://example.net/blog/post', pageTitle: 'A blog post', imageUrl: 'http://example.net/crop.jpg', matchKind: 'partial' },
      { domain: 'example.edu', pageUrl: 'https://example.edu/archive/1998', pageTitle: 'Archive, 1998', imageUrl: null, matchKind: 'similar' },
    ],
  };
}

// ── Network activity (W48-17 P13/P14) ──────────────────────────────────

/** One connection the app made to the internet. Host names and codes only. */
export interface NetworkEvent {
  id: number;
  at: string;
  purpose: string;
  host: string;
  hops: string[];
  startedBy: string;
  sent: string;
  outcome: string;
  bytesIn: number | null;
  mode: string;
}

/** Newest first. Outside the desktop app there is no list. */
export async function listNetworkEvents(
  limit: number,
  offset: number,
  purpose: string | null = null,
): Promise<NetworkEvent[]> {
  if (!isTauri) return [];
  return await invoke<NetworkEvent[]>('list_network_events', { limit, offset, purpose });
}

/** "Clear this list". Returns the number of rows removed. */
export async function clearNetworkEvents(): Promise<number> {
  if (!isTauri) return 0;
  return await invoke<number>('clear_network_events');
}
