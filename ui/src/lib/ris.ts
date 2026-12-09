// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Reverse image search (B3, v1.3.0): copy and small helpers.
 *
 * Bring your own Google Cloud Vision key, Enhanced mode only, confirmed before
 * every search. All error copy is written here from the error `kind` the
 * backend sends; the backend's `message` is for logs only.
 *
 * Results are shown as text. Nothing is prefetched and no result image is
 * ever loaded: a page link opens in the person's own browser, through the
 * existing tauri-plugin-shell `open`, only after `safeResultUrl` accepts it.
 */

import type { RisErrorKind, RisMatch, RisMatchKind } from './types';

/** Every error kind in the IPC contract, in contract order. */
export const RIS_ERROR_KINDS: readonly RisErrorKind[] = [
  'not_enhanced',
  'consent_required',
  'no_key',
  'keystore_unavailable',
  'invalid_key_format',
  'cooldown',
  'daily_cap_reached',
  'image_too_large',
  'unsupported_format',
  'file_changed',
  'metadata_not_removed',
  'key_rejected',
  'not_authorised',
  'provider_quota',
  'network',
  'provider_error',
] as const;

/** Fixed in v1.3.0 (ris.rs DEFAULT_DAILY_CAP). */
export const RIS_DAILY_CAP = 50;

/** Google Cloud Vision's limit (ris.rs GOOGLE_VISION_MAX_IMAGE_BYTES). */
export const RIS_MAX_IMAGE_MB = 7;

/** Where the Check page sends people to add a key. */
export const RIS_SETTINGS_HREF = '/settings#reverse-image-search';

/** Where the Check page sends people to change network mode. */
export const NETWORK_SETTINGS_HREF = '/settings#network-access';

export const RIS_STANDARD_MODE_TEXT =
  'Reverse image search is off in Standard network mode, because it sends the image to Google. To use it, switch to Enhanced mode in Settings, Network access.';

export const RIS_DIALOG_TITLE = 'Send this image to Google?';

export function risDialogBody(name: string, size: string): string {
  return `Searching sends a copy of this image (${name}, ${size}) to Google Cloud Vision. It goes under your own Google account and API key, and Google's terms apply. The copy is sent once, for this search only. Jura Labs does not see it. Do not send images that are confidential or could put someone at risk.`;
}

/**
 * Shown on its own in the dialog and next to the search button (Paul, 9
 * Dec 2026): the copy is stripped to protect sensitive details, and the
 * image still goes to Google.
 */
export const RIS_SENDS_TO_GOOGLE = 'Using reverse image search sends this image to Google.';

export const RIS_REMOVED_HEADING = 'Removed before sending';

export const RIS_REMOVED_TEXT =
  'To protect sensitive details, Jura Trace removes the location, camera serial numbers and Content Credentials from the copy it sends. The picture itself, any caption, the time it was taken and the camera model still go to Google.';

export const RIS_PANEL_PRIVACY =
  'Using it sends a copy of this image to Google. The location, camera serial numbers and Content Credentials are removed from the copy first.';

export function risSentLine(metadataRemoved: boolean): string {
  return metadataRemoved
    ? 'Sent to Google with the location, camera serial numbers and Content Credentials removed.'
    : 'Sent to Google. This image had no location, camera serial numbers or Content Credentials to remove.';
}

/**
 * Cost notice (Paul, 6 Dec 2026): every search is a paid request to Google,
 * charged to the user's own Google account, and the dialog must say so and
 * link to the help. No prices in the app: Google's change.
 */
export const RIS_COST_TEXT =
  'Each search is one request to the Google Cloud Vision API, charged to your Google account. Google allows a number of free requests each month, then charges for each one. Jura Trace cannot see or limit your Google bill.';

export const RIS_COST_LINK_TEXT = 'How searches are charged';

export const RIS_COST_HELP_HREF = '/help/settings#ris-costs';

export function risMonthLine(callsThisMonth: number): string {
  return callsThisMonth === 1
    ? '1 search sent to Google this month from this computer.'
    : `${callsThisMonth} searches sent to Google this month from this computer.`;
}

export const RIS_DIALOG_CANCEL = 'Cancel';
export const RIS_DIALOG_CONFIRM = 'Send to Google and search';

export const RIS_RESULTS_CAVEAT =
  'These are pages where Google found this image or similar ones. They show where else it appears. They do not show whether it is real or who made it.';

export const RIS_NO_KEY_TEXT =
  'Reverse image search needs your own Google Cloud Vision API key. Add one in Settings, Reverse image search.';

/** Key store messages, one per operating system (each names the store that platform uses). */
export const RIS_KEYSTORE_TEXT_MAC =
  'Jura Trace cannot use the macOS keychain on this computer, so a key cannot be saved. Check that your login keychain is unlocked, then try again.';
export const RIS_KEYSTORE_TEXT_WINDOWS =
  'Jura Trace cannot use Windows Credential Manager on this computer, so a key cannot be saved. Restart Jura Trace and try again.';
export const RIS_KEYSTORE_TEXT_LINUX =
  "Jura Trace cannot use your operating system's key store on this computer, so a key cannot be saved. On Linux, this needs a Secret Service such as GNOME Keyring or KWallet, installed and unlocked.";
export const RIS_KEYSTORE_TEXT_OTHER =
  "Jura Trace cannot use your operating system's key store on this computer, so a key cannot be saved.";

/** The key store message for a platform string (`macOS`, `MacIntel`, `Windows`, `Win32`, `Linux x86_64`, ...). */
export function risKeystoreText(platform?: string | null): string {
  const p = (platform ?? currentPlatform()).toLowerCase();
  if (p.startsWith('mac')) return RIS_KEYSTORE_TEXT_MAC;
  if (p.startsWith('win')) return RIS_KEYSTORE_TEXT_WINDOWS;
  if (p.includes('linux')) return RIS_KEYSTORE_TEXT_LINUX;
  return RIS_KEYSTORE_TEXT_OTHER;
}

function currentPlatform(): string {
  if (typeof navigator === 'undefined') return '';
  const uad = navigator as Navigator & { userAgentData?: { platform?: string } };
  return uad.userAgentData?.platform ?? navigator.platform ?? '';
}

/** Fallback for an error that is not a reverse image search error. */
export const RIS_GENERIC_ERROR = 'The search did not run. Try again, and if it keeps failing, restart Jura Trace.';

function seconds(n: number): string {
  return n === 1 ? '1 second' : `${n} seconds`;
}

/**
 * Plain, specific copy for each error kind. Unknown or missing kinds get the
 * generic line, so a new backend kind never shows a raw message.
 */
export function risErrorText(
  kind: RisErrorKind | string | null | undefined,
  retryAfterSeconds?: number | null,
): string {
  switch (kind) {
    case 'not_enhanced':
      return RIS_STANDARD_MODE_TEXT;
    case 'consent_required':
      return 'Nothing was sent, because the search was not confirmed. Search again and choose "Send to Google and search".';
    case 'no_key':
      return RIS_NO_KEY_TEXT;
    case 'keystore_unavailable':
      return risKeystoreText();
    case 'invalid_key_format':
      return 'That does not look like a Google Cloud API key. Check that you copied the whole key, with no spaces.';
    case 'cooldown':
      return typeof retryAfterSeconds === 'number' && retryAfterSeconds > 0
        ? `Please wait ${seconds(Math.ceil(retryAfterSeconds))} before searching again.`
        : 'Please wait a moment before searching again.';
    case 'daily_cap_reached':
      return `You have used today's ${RIS_DAILY_CAP} searches. You can search again tomorrow.`;
    case 'image_too_large':
      return `This image is too large to search. Google accepts images up to ${RIS_MAX_IMAGE_MB} MB.`;
    case 'unsupported_format':
      return 'Google cannot search this type of file. Save a copy as JPEG or PNG and search that.';
    case 'file_changed':
      return 'The file changed after you confirmed, so nothing was sent. Search again to use the file as it is now.';
    case 'metadata_not_removed':
      return 'Jura Trace could not remove the location and camera details from this copy, so it was not sent.';
    case 'key_rejected':
      return 'Google did not accept the key. Check it in Settings, Reverse image search, and replace it if needed.';
    case 'not_authorised':
      return "Google refused the search. Check that the Cloud Vision API is turned on for the key's project, that billing is set up, and that the key is allowed to use it.";
    case 'provider_quota':
      return "Google's quota on your account is used up. Try again later, or raise the quota in Google Cloud.";
    case 'network':
      return 'Jura Trace could not reach Google. Check your internet connection and try again.';
    case 'provider_error':
      return 'Google could not complete the search. Try again later.';
    default:
      return RIS_GENERIC_ERROR;
  }
}

/**
 * Pull `kind` and `retryAfterSeconds` from a rejected invoke. Returns null
 * kind for anything that is not a `{ code: "Ris" }` error (for example a
 * Validation error for a file that is not an image).
 */
export function risErrorFrom(err: unknown): { kind: RisErrorKind | null; retryAfterSeconds: number | null } {
  if (err !== null && typeof err === 'object') {
    const e = err as Record<string, unknown>;
    if (e.code === 'Ris' && typeof e.kind === 'string') {
      return {
        kind: e.kind as RisErrorKind,
        retryAfterSeconds: typeof e.retryAfterSeconds === 'number' ? e.retryAfterSeconds : null,
      };
    }
  }
  return { kind: null, retryAfterSeconds: null };
}

/** The copy for a rejected invoke. */
export function risErrorTextFrom(err: unknown): string {
  const { kind, retryAfterSeconds } = risErrorFrom(err);
  return risErrorText(kind, retryAfterSeconds);
}

/**
 * The URL to open, or null. Absolute http(s) only: relative URLs,
 * `javascript:`, `data:`, `file:` and everything else are refused, as are
 * URLs carrying a user name or password.
 */
export function safeResultUrl(url: string | null | undefined): string | null {
  if (typeof url !== 'string') return null;
  const trimmed = url.trim();
  if (!trimmed) return null;
  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    return null;
  }
  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return null;
  if (!parsed.hostname) return null;
  if (parsed.username || parsed.password) return null;
  return parsed.href;
}

export const RIS_GROUPS: { kind: RisMatchKind; heading: string }[] = [
  { kind: 'full', heading: 'Same image' },
  { kind: 'partial', heading: 'Part of this image' },
  { kind: 'similar', heading: 'Similar images' },
];

export function groupMatches(matches: RisMatch[]): Record<RisMatchKind, RisMatch[]> {
  const out: Record<RisMatchKind, RisMatch[]> = { full: [], partial: [], similar: [] };
  for (const m of matches) {
    if (m.matchKind in out) out[m.matchKind].push(m);
  }
  return out;
}

function pages(n: number): string {
  return n === 1 ? '1 page' : `${n} pages`;
}

/** The count line shown above the results. */
export function risCountLine(r: { total: number; fullCount: number; partialCount: number; similarCount: number }): string {
  if (r.total === 0) return 'Google found no pages with this image or similar ones.';
  return `Google found ${pages(r.total)}: ${r.fullCount} with the same image, ${r.partialCount} with part of it, ${r.similarCount} with similar images.`;
}

export interface OpenResultDeps {
  isTauri: () => boolean;
  shellOpen: (url: string) => Promise<void>;
  windowOpen: (url: string) => void;
}

/**
 * Open a result page in the person's default browser, only if
 * `safeResultUrl` accepts it. Same mechanism as the user group link
 * (tauri-plugin-shell `open`, allowed by `shell:allow-open`); inside the
 * desktop app it never falls back to loading the page in the webview.
 * Returns whether an open was attempted.
 */
export async function openResultUrl(url: string, deps?: OpenResultDeps): Promise<boolean> {
  const safe = safeResultUrl(url);
  if (!safe) return false;
  const d = deps ?? defaultOpenDeps();
  if (d.isTauri()) {
    try {
      await d.shellOpen(safe);
    } catch (err) {
      console.warn('[ris] could not open the browser:', err);
    }
    return true;
  }
  d.windowOpen(safe);
  return true;
}

function defaultOpenDeps(): OpenResultDeps {
  return {
    isTauri: () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window,
    shellOpen: async (url) => {
      const { open } = await import('@tauri-apps/plugin-shell');
      await open(url);
    },
    windowOpen: (url) => {
      window.open(url, '_blank', 'noopener,noreferrer');
    },
  };
}
