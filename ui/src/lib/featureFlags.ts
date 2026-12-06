// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * V1.0 launch feature flags.
 *
 * Each flag is a single boolean that gates a UI surface. Backend code paths
 * for the gated features remain in tree — flipping a flag to `true` is the
 * only change required to re-enable the surface in a future release.
 *
 * Naming convention:  V1_SHOW_<feature>  — true = show, false = hide.
 *
 * Strategic context: the v1.0 live release (22 June 2026) deliberately ships
 * a reduced scope to make the launch achievable for a solo founder and to
 * create credible v1.1+ deliverables for the grant pipeline. Each flag here
 * has a paired plan for re-enable.
 */

/**
 * Conformant C2PA signing UI (Settings → Signing mode section + the
 * dual-card Bedrock/Conformant selector + cert-import flow).
 *
 * v1.0:  false  — hide the entire Signing mode section. Bedrock remains the
 *                 implicit default; users sign with the per-install local CA
 *                 and never see a mode toggle. Backend signing dispatcher
 *                 still routes via `signing_mode` state, which stays at the
 *                 'bedrock' default for new installs.
 * v1.1:  true   — re-enable when the C2PA Conformance Programme Validator
 *                 round 3 lands and a documented procurement path exists for
 *                 institution-supplied certificates.
 *
 * Edge case: an rc.x install that previously set 'conformant' will retain
 * that state after v1.0 upgrade; the existing protect-page conformant code
 * paths still execute. Forcing all installs to bedrock at v1.0 boot would
 * be more scope and is deferred unless it surfaces as an issue.
 */
export const V1_SHOW_CONFORMANT_SIGNING = false;

/**
 * API key management in Settings.
 *
 * v1.0 to v1.1: false, hidden with the Pro-tier UI.
 * v1.2.0: true, for every tier. The REST API and the jura CLI are free in
 *         Community (decided 23 September 2026), and the installers ship
 *         jura and jura-trace-api, so a user needs somewhere to make a key.
 */
export const V1_SHOW_API_KEYS = true;

/**
 * Invisible-watermark embed UI (Protect page: single-asset embed form,
 * batch-watermark panel, header trigger button, "watermarked" filter chip).
 *
 * v1.0:  false  — hide the entire watermark surface. The 2026-05-21
 *                 production diagnosis (commits c8b82bf + 9fc4a22) found two
 *                 coupled bugs: Rust blind_watermark embed + Python
 *                 imwatermark extract use incompatible bit placement, and
 *                 imwatermark's package init eagerly imports rivaGan ->
 *                 torch which PyInstaller statically analyses and pulls
 *                 torch into the bundle even with `excludes = ["torch"]`,
 *                 doubling the bundle to 1.5 GB. Three agents (persona-
 *                 testing, content-authenticity-expert, tech-debt-analyst)
 *                 agreed v1.0 should ship without the feature. 9 of 10 B2B
 *                 personas don't need it; the risk to JTV-184 onedir size
 *                 envelope is real; the manifest-strip-backstop value prop
 *                 is theoretical and not demanded by any pilot user.
 * v1.3.0: true (B1 phase 5). The DWT-DCT-SVD code and the
 *         blind_watermark crate are gone. Watermarks are Adobe TrustMark-Q
 *         in the sidecar: a random 61-bit ID per file that carries no name,
 *         a local register, mark first then sign. Protect offers marking
 *         per file; Verify reports a mark only when it matches the file's
 *         Content Credentials or this computer's register, and says that a
 *         missing mark tells you nothing. Needs the sidecar's `watermark`
 *         capability (TrustMark model files present).
 */
export const V1_SHOW_WATERMARK = true;


/**
 * Watched Locations section on the Monitor tab (add form, list of watched
 * image addresses, events per address, Check now) and the count of
 * unreviewed credential alerts on the Monitor nav item.
 *
 * v1.0 to v1.2: false. The section was hidden: the scheduler idled on
 *         Community and nothing showed its results.
 * v1.3.0: true (B4, BL-MON-001). The scheduler runs on every install,
 *         in Enhanced network mode, only while the app is open. It fetches
 *         each listed image address hourly, daily or weekly and records
 *         when the image's Content Credentials are removed (c2pa_stripped)
 *         or changed (c2pa_changed). Alerts are in the app only: the row
 *         status and the nav count. Check now works in either mode. A
 *         watermark match is shown only when it links to this computer's
 *         register or the picture's own Content Credentials, never its ID.
 *         It checks only the listed addresses; it is not a web search.
 */
export const V1_SHOW_WATCHED_LOCATIONS = true;
