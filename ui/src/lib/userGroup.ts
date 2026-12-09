// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Opt-in user group invitation for Jura Trace (W48-17, v1.3.0).
 *
 * Two places carry the invitation: a "What's new" screen shown once on 1.3
 * (after updating, and on a fresh install's first run, in both cases after
 * the setup wizard closes), and a Help menu item, "Join the User Group…".
 * Both open the same page on juralabs.org in the user's default browser.
 *
 * What this module deliberately does NOT do:
 *
 *   - It sends nothing. Opening the link hands one plain web address to the
 *     operating system's browser through the existing tauri-plugin-shell
 *     `open` (already allowed by `shell:allow-open`). No query string, no
 *     fragment: no version, platform, identifier or anything else is added.
 *     Do not add UTM or `source=` parameters here.
 *   - It makes no network request of its own. No fetch, no XHR, no beacon,
 *     and no "seen" ping. The update check is untouched.
 *   - Inside the desktop app it never falls back to `window.open`. If the
 *     shell call fails the link simply does not open; the webview must not
 *     load the page itself.
 *
 * The only local state is one localStorage flag recording that the 1.3
 * "What's new" screen has been shown. It holds the string "1.3" and nothing
 * else, and is never read by anything outside this app.
 */

/**
 * The sign-up page. One constant, used by the screen, the Help menu item and
 * (as text) the CHANGELOG entry.
 *
 * NOTE: placeholder path agreed with the website session; it returned 404 on
 * 30 Nov 2026. Confirm the final address with the website session before the
 * v1.3.0 tag is cut, and change CHANGELOG.md in the same commit.
 */
export const USER_GROUP_URL = 'https://juralabs.org/jura-trace/users';

/** Approved wording (Paul, 17 Nov and 30 Nov 2026; brand guide line proposed 9 Dec 2026). Do not reword. */
export const USER_GROUP_INVITATION =
  'We are looking for organisations to try Jura Trace in their work. Join the user group and tell us what it needs.';

export const WHATS_NEW_HEADING = "Jura Trace 1.3 is installed";

export const USER_GROUP_LINK_LABEL = 'Join the user group';

export const WHATS_NEW_CLOSE_LABEL = 'Close';

/** localStorage key recording that the 1.3 screen has been shown. */
export const WHATS_NEW_SEEN_KEY = 'jura-whats-new-seen';

/** Value stored under WHATS_NEW_SEEN_KEY. */
export const WHATS_NEW_RELEASE = '1.3';

/** The subset of Storage this module needs, so tests can pass a fake. */
export type FlagStorage = Pick<Storage, 'getItem' | 'setItem'>;

/**
 * True when `version` is 1.3.0 or later (pre-release suffixes ignored).
 *
 * The browser dev build reports `0.1.0-dev`, so the screen never appears in
 * plain-browser development or in the Playwright suite.
 */
export function isAtLeastRelease(version: string | null | undefined): boolean {
  if (!version) return false;
  const match = /^(\d+)\.(\d+)/.exec(version.trim());
  if (!match) return false;
  const major = Number(match[1]);
  const minor = Number(match[2]);
  return major > 1 || (major === 1 && minor >= 3);
}

export interface WhatsNewGate {
  /** Version reported by the desktop runtime. */
  appVersion: string | null | undefined;
  storage: FlagStorage | null | undefined;
}

/**
 * Whether the 1.3 "What's new" screen should be shown on this launch.
 *
 * Shown to any install running 1.3 or later that has not seen it: after an
 * update and on a fresh install's first run alike (Paul, 30 Nov 2026). The
 * layout holds it back until onboarding and the setup wizard have closed.
 * If storage cannot be read the screen is not shown: without storage the
 * dismissal could not be remembered and the screen would reappear on every
 * launch. The Help menu item is always there.
 */
export function shouldShowWhatsNew(gate: WhatsNewGate): boolean {
  if (!isAtLeastRelease(gate.appVersion)) return false;
  if (!gate.storage) return false;
  try {
    return gate.storage.getItem(WHATS_NEW_SEEN_KEY) !== WHATS_NEW_RELEASE;
  } catch {
    return false;
  }
}

/** Remember that the screen has been shown. Local only. Never throws. */
export function markWhatsNewSeen(storage: FlagStorage | null | undefined): void {
  if (!storage) return;
  try {
    storage.setItem(WHATS_NEW_SEEN_KEY, WHATS_NEW_RELEASE);
  } catch {
    // Storage unavailable; shouldShowWhatsNew already hides the screen then.
  }
}

export interface OpenUserGroupDeps {
  isTauri: () => boolean;
  /** Opens a URL in the default browser (tauri-plugin-shell `open`). */
  shellOpen: (url: string) => Promise<void>;
  /** Used only outside the desktop app (browser development). */
  windowOpen: (url: string) => void;
}

/**
 * Open the user group page in the user's default browser.
 *
 * Desktop app: tauri-plugin-shell `open` with the plain URL and nothing else.
 * Plain browser (development only): `window.open`.
 */
export async function openUserGroupPage(deps?: OpenUserGroupDeps): Promise<void> {
  const d = deps ?? defaultOpenDeps();
  if (d.isTauri()) {
    try {
      await d.shellOpen(USER_GROUP_URL);
    } catch (err) {
      console.warn('[user-group] could not open the browser:', err);
    }
    return;
  }
  d.windowOpen(USER_GROUP_URL);
}

function defaultOpenDeps(): OpenUserGroupDeps {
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
