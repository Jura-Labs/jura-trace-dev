<script lang="ts">
  import SigningOrganisation from '$lib/components/SigningOrganisation.svelte';
  import { onMount, onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { getVersion, checkSidecarHealth, getSidecarStartupStatus, onSidecarStatusChanged, getDbPath, setDbPath, getLicenceTier, setLicenceTier, getPowerSaverMode, setPowerSaverMode, getApiKeylessLocal, setApiKeylessLocal, createApiKey, listApiKeys, revokeApiKey, getSigningMode, setSigningMode, getConformantCertInfo, importConformantCertificate, clearConformantCert, getNetworkMode, setNetworkMode, getSigningTimestampChoice, setSigningTimestampChoice, clearAssetLibrary } from '$lib/api';
  import type { ApiKeyInfo, CreateKeyResult } from '$lib/api';
  import type { ConformantCertificateInfo, LicenceTier, NetworkMode, SidecarHealth, SidecarStartupSnapshot, SidecarStartupStatus, SigningMode, TierInfo } from '$lib/types';
  import { V1_SHOW_CONFORMANT_SIGNING, V1_SHOW_API_KEYS, V1_SHOW_WATCHED_LOCATIONS } from '$lib/featureFlags';
  import { WATCHED_LOCATIONS_SETTINGS } from '$lib/watchedLocations';
  import { checkForUpdate as runCheckForUpdate, type UpdateStatus } from '$lib/updater';
  import ContextualHelpLink from '$lib/components/ContextualHelpLink.svelte';
  import RisKeySettings from '$lib/components/RisKeySettings.svelte';
  import { focusTrap } from '$lib/actions/focusTrap';
  import NetworkActivityCard from '$lib/components/NetworkActivityCard.svelte';
  import { DETECTOR_ID_LABELS } from '$lib/detectorLabels';
  import { DONATE_URL, DONATE_BODY_SETTINGS, DONATE_BUTTON_LABEL } from '$lib/donate';
  import {
    NEWSLETTER_HEADING,
    NEWSLETTER_BODY,
    NEWSLETTER_BUTTON_LABEL,
    openNewsletterSignup,
  } from '$lib/newsletter';
  import PageHeader from '$lib/components/ui/PageHeader.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Badge from '$lib/components/ui/Badge.svelte';

  // The five groups of the page and its section nav (DES-041, W48-17).
  const SETTINGS_GROUPS = [
    { id: 'analysis', label: 'Analysis' },
    { id: 'signing', label: 'Signing' },
    { id: 'privacy-and-network', label: 'Privacy and network' },
    { id: 'data-and-backups', label: 'Data and backups' },
    { id: 'about', label: 'About' },
  ] as const;

  let appVersion   = $state('0.2.0-dev');


  // ── Service health ────────────────────────────────────────────
  let sidecarHealth = $state<SidecarHealth | null>(null);
  let healthLoading = $state(false);

  // JTV-184 Phase 1 — sidecar startup status.  On a clean install of the
  // .app, the PyInstaller cold-extract takes ~90 s (post-Phase-0
  // CLIP-strip; previously 4+ min). Without this state the Settings page
  // showed "Offline" for the entire cold-extract window because the
  // previous wait_for_sidecar_ready gave up at ~140 s and the Settings
  // page only re-polled on manual Refresh.  Now the Rust shell emits a
  // `sidecar-status-changed` event on every transition and Settings
  // renders three states: NotPresent / Connecting (with elapsed counter)
  // / Ready.  See lib.rs JTV-184 Phase 1 block.
  let sidecarStartup = $state<SidecarStartupSnapshot>({
    status: 'notPresent',
    elapsedSecs: 0,
  });
  // Local tick to advance the elapsed-seconds counter while in Connecting
  // state without round-tripping to the Rust shell every second. Reset to
  // server-authoritative on every event.
  let sidecarConnectingTick = $state(0);
  let sidecarTickHandle: ReturnType<typeof setInterval> | null = null;
  let sidecarUnlisten: (() => void) | null = null;

  // JTV-138 (2026-05-02): capabilities deferred to v1.0.x. The /health
  // response still reports them as `false` for v1.0.x re-add detection
  // (Setup wizard previews ffprobe etc.) but they should not render as
  // greyed pills in the Settings UI — that reads as "broken" rather
  // than "intentionally out of scope". JTV-139 v1.0.x re-add will
  // remove these entries from the set when restoring the routes.
  const V1_DEFERRED_CAPABILITIES = new Set([
    'videoMetadata',
    'audioMetadata',
    'videoFrames',
    'videoDeepfake',
    'transcription',
    'audioDeepfake',
    // `watermark` was hidden here from 2026-05-21 while V1_SHOW_WATERMARK
    // was false. It shows again from v1.3.0 (B1 phase 5): the sidecar
    // reports it true when the TrustMark model files are present.
  ]);

  // Engine capability keys to the check names used everywhere else
  // (DETECTOR_ID_LABELS); copy review SPM-039.
  const CAPABILITY_DETECTOR_IDS: Record<string, string> = {
    ela: 'ela',
    noise: 'noise',
    copyMove: 'copy_move',
    deepfake: 'deepfake',
    jpegGhost: 'jpeg_ghost',
    npr: 'npr',
    watermark: 'watermark',
    clipDetect: 'clip',
  };

  function capabilityLabel(cap: string): string {
    const id = CAPABILITY_DETECTOR_IDS[cap];
    return (id && DETECTOR_ID_LABELS[id]) || cap;
  }

  const sidecarOnline = $derived(sidecarHealth?.status === 'ok');

  async function refreshHealth() {
    healthLoading = true;
    sidecarHealth = await checkSidecarHealth();
    healthLoading = false;
  }

  // ── Database location state ───────────────────────────────────────
  let currentDbPath   = $state('');
  let dbPathChanging  = $state(false);
  let dbPathFeedback  = $state<{ ok: boolean; message: string } | null>(null);
  let dbFeedbackTimer: ReturnType<typeof setTimeout> | null = null;

  async function handleChangeDbLocation() {
    if (!isTauri()) return;
    dbPathChanging = true;
    dbPathFeedback = null;

    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const selected = await open({
        directory: true,
        title: 'Choose Database location',
      });
      if (!selected || typeof selected !== 'string') {
        dbPathChanging = false;
        return;
      }

      // Append the filename to the chosen directory using the platform-aware path API
      const { join } = await import('@tauri-apps/api/path');
      const newPath = await join(selected, 'jura_trace.db');

      const result = await setDbPath(newPath);
      currentDbPath = result;
      dbPathFeedback = { ok: true, message: 'Database moved. Restart Jura Trace to finish.' };
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      dbPathFeedback = { ok: false, message: `Failed to move database: ${msg}` };
    } finally {
      dbPathChanging = false;
      if (dbFeedbackTimer !== null) clearTimeout(dbFeedbackTimer);
      dbFeedbackTimer = setTimeout(() => { dbPathFeedback = null; }, 8000);
    }
  }

  function isTauri(): boolean {
    return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
  }

  // ── Backup & Restore state (JTV-130) ──────────────────────────
  let backupBusy        = $state(false);
  let backupSuccess     = $state<import('$lib/api').BackupResult | null>(null);
  let backupError       = $state<string | null>(null);

  let restoreBusy       = $state(false);
  let restoreFeedback   = $state<{ ok: boolean; message: string } | null>(null);
  let pendingRestore    = $state<{ path: string; preflight: import('$lib/api').RestoreResult } | null>(null);

  let csvImportBusy     = $state(false);
  let csvImportResult   = $state<import('$lib/api').CsvImportResult | null>(null);
  let csvImportError    = $state<string | null>(null);

  async function handleBackupDatabase() {
    if (!isTauri()) return;
    backupBusy = true;
    backupSuccess = null;
    backupError = null;
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const { backupDatabase } = await import('$lib/api');
      const selected = await open({
        directory: true,
        title: 'Choose backup destination',
      });
      if (!selected || typeof selected !== 'string') {
        backupBusy = false;
        return;
      }
      backupSuccess = await backupDatabase(selected);
    } catch (err: unknown) {
      backupError = err instanceof Error ? err.message : String(err);
    } finally {
      backupBusy = false;
    }
  }

  async function copyToClipboard(text: string) {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // Clipboard API may be unavailable in some Tauri webview contexts;
      // fall back to a hidden textarea + execCommand as a last resort.
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      try { document.execCommand('copy'); } catch { /* ignore */ }
      document.body.removeChild(ta);
    }
  }

  async function handleRestorePreflight() {
    if (!isTauri()) return;
    restoreBusy = true;
    restoreFeedback = null;
    pendingRestore = null;
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const { restoreDatabase } = await import('$lib/api');
      const selected = await open({
        title: 'Select snapshot to restore',
        filters: [{ name: 'SQLite snapshot', extensions: ['sqlite', 'db', 'sqlite3'] }],
      });
      if (!selected || typeof selected !== 'string') {
        restoreBusy = false;
        return;
      }
      const preflight = await restoreDatabase(selected, false);
      pendingRestore = { path: selected, preflight };
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      restoreFeedback = { ok: false, message: `Cannot restore: ${msg}` };
    } finally {
      restoreBusy = false;
    }
  }

  async function handleRestoreConfirmed() {
    if (!pendingRestore || !isTauri()) return;
    restoreBusy = true;
    try {
      const { restoreDatabase } = await import('$lib/api');
      const result = await restoreDatabase(pendingRestore.path, true);
      restoreFeedback = { ok: result.success, message: result.message };
      pendingRestore = null;
      // Reload to re-initialise the in-memory app state against the new DB.
      setTimeout(() => window.location.reload(), 1500);
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      restoreFeedback = { ok: false, message: `Restore failed: ${msg}` };
      pendingRestore = null;
    } finally {
      restoreBusy = false;
    }
  }

  function handleRestoreCancel() {
    pendingRestore = null;
  }

  async function handleImportCsv() {
    if (!isTauri()) return;
    csvImportBusy = true;
    csvImportResult = null;
    csvImportError = null;
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const { importAssetsCsv } = await import('$lib/api');
      const selected = await open({
        title: 'Select CSV file',
        filters: [{ name: 'CSV', extensions: ['csv'] }],
      });
      if (!selected || typeof selected !== 'string') {
        csvImportBusy = false;
        return;
      }
      csvImportResult = await importAssetsCsv(selected);
    } catch (err: unknown) {
      csvImportError = err instanceof Error ? err.message : String(err);
    } finally {
      csvImportBusy = false;
    }
  }

  onMount(async () => {
    appVersion  = await getVersion();
    sidecarHealth = await checkSidecarHealth();

    // Arriving from the Check for updates menu item, which navigates here
    // with ?check=1 rather than running its own parallel check. Running it
    // here means the status this page already renders is the status of the
    // check the person actually asked for.
    if (new URLSearchParams(window.location.search).get('check') === '1') {
      void checkForUpdate();
      // The update status shows in About, now the last group on the page.
      document.getElementById('about')?.scrollIntoView();
    }

    // JTV-184 Phase 1 — initial snapshot + subscribe to transitions.
    // The initial snapshot covers the case where the sidecar reached
    // Ready before this page mounted (the event fired earlier and was
    // missed). The listener covers all subsequent transitions.
    sidecarStartup = await getSidecarStartupStatus();
    sidecarConnectingTick = 0;
    sidecarUnlisten = await onSidecarStatusChanged(async (status) => {
      // Re-fetch the full snapshot rather than constructing from just the
      // status enum — gives us the authoritative elapsedSecs from the
      // Rust shell rather than guessing from the local tick.
      sidecarStartup = await getSidecarStartupStatus();
      sidecarConnectingTick = 0;
      // If the sidecar reached Ready, also refresh the full /health
      // capability list so the Analysis Engine card flips immediately.
      if (status === 'ready') {
        sidecarHealth = await checkSidecarHealth();
      }
    });
    // While the sidecar is Connecting, advance a local seconds counter
    // every second so the elapsed display updates smoothly.
    sidecarTickHandle = setInterval(() => {
      if (sidecarStartup.status === 'connecting') {
        sidecarConnectingTick += 1;
      }
    }, 1000);
    currentDbPath = await getDbPath();
    currentTier = await getLicenceTier();
    powerSaverMode = await getPowerSaverMode();
    apiKeylessLocal = await getApiKeylessLocal();
    await loadApiKeys();
    // Load signing mode + conformant cert (BYOC)
    try {
      signingMode = await getSigningMode();
    } catch {
      signingMode = 'bedrock';
    }
    try {
      conformantCert = await getConformantCertInfo();
    } catch {
      conformantCert = null;
    }
    // Load network access mode
    networkMode = await getNetworkMode();
    try {
      signingTimestampAnswer = (await getSigningTimestampChoice()).standardModeAnswer;
    } catch {
      // Leave as "ask": the Protect page asks before signing either way.
    }
    // The cards above About have filled in by now and may have pushed it
    // down, so scroll to it again for the Check for updates menu item.
    if (new URLSearchParams(window.location.search).get('check') === '1') {
      document.getElementById('about')?.scrollIntoView();
    }
  });

  onDestroy(() => {
    // JTV-184 Phase 1 — clean up sidecar startup listener + tick timer.
    if (sidecarUnlisten) {
      sidecarUnlisten();
      sidecarUnlisten = null;
    }
    if (sidecarTickHandle !== null) {
      clearInterval(sidecarTickHandle);
      sidecarTickHandle = null;
    }
  });

  function handleRerunWizard() {
    localStorage.removeItem('jura-setup-complete');
    // Navigate to root layout where the wizard is mounted
    window.location.href = '/';
  }

  // ── Auto-updater ──────────────────────────────────────────────────────
  // State machine logic lives in $lib/updater.ts for unit-testability.
  // This block owns the reactive state variable and wires up the real deps.

  let updateStatus = $state<UpdateStatus>({ state: 'idle' });

  async function checkForUpdate() {
    const { makeTauriDeps } = await import('$lib/updater');
    const deps = isTauri()
      ? await makeTauriDeps()
      : {
          isTauri: () => false as boolean,
          checkPlugin: async () => null as null,
          backup: async () => ({ snapshotPath: '', sha256: '' }),
          relaunch: async () => undefined,
        };
    await runCheckForUpdate((s) => { updateStatus = s; }, deps);
  }

  // ── Licence Tier ──────────────────────────────────────────────────────────
  // Jura Trace ships one Community release. The Professional and Enterprise
  // entries are reserved enum values kept for config compatibility; the UI
  // shows only the Community description.

  const TIER_INFO: Record<LicenceTier, TierInfo> = {
    community: {
      tier: 'community',
      name: 'Community',
      codename: 'Flint',
      description: 'Free for everyone under AGPL-3.0-or-later. Full checking pipeline (15 forensic checks: 11 image checks that run by themselves, 3 you start yourself and 1 for PDFs), batch processing, PDF trust reports, Case Export ZIP, and Watched Locations monitoring. Community support by email at feedback@juralabs.org.',
      badgeClass: 'bg-flint/15 border border-flint/30',
      badgeTextClass: 'text-flint-dark dark:text-flint-light',
    },
    professional: {
      tier: 'professional',
      name: 'Professional',
      codename: 'Stratum',
      description: 'Reserved. Not offered.',
      badgeClass: 'bg-lapis/15 border border-lapis/30',
      badgeTextClass: 'text-lapis dark:text-lapis-light',
    },
    enterprise: {
      tier: 'enterprise',
      name: 'Enterprise',
      codename: 'Bedrock',
      description: 'Reserved. Not offered.',
      badgeClass: 'bg-amber/15 border border-amber/30',
      badgeTextClass: 'text-amber-dark dark:text-amber-light',
    },
  };

  let currentTier = $state<LicenceTier>('community');
  let tierChanging = $state(false);
  let tierFeedback = $state<{ ok: boolean; message: string } | null>(null);
  let tierFeedbackTimer: ReturnType<typeof setTimeout> | null = null;

  const currentTierInfo = $derived(TIER_INFO[currentTier]);

  async function handleTierChange(event: Event) {
    const select = event.currentTarget as HTMLSelectElement;
    const newTier = select.value as LicenceTier;
    if (newTier === currentTier) return;

    tierChanging = true;
    tierFeedback = null;

    try {
      await setLicenceTier(newTier);
      currentTier = newTier;
      tierFeedback = { ok: true, message: `Plan updated to ${TIER_INFO[newTier].name}.` };
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      tierFeedback = { ok: false, message: `Failed to update plan: ${msg}` };
    } finally {
      tierChanging = false;
      if (tierFeedbackTimer !== null) clearTimeout(tierFeedbackTimer);
      tierFeedbackTimer = setTimeout(() => { tierFeedback = null; }, 5000);
    }
  }

  // ── Power-saver mode ────────────────────────────────────────────────────
  let powerSaverMode = $state(false);
  let powerSaverChanging = $state(false);
  let powerSaverFeedback = $state<{ ok: boolean; message: string } | null>(null);
  let powerSaverFeedbackTimer: ReturnType<typeof setTimeout> | null = null;

  async function handlePowerSaverToggle(event: Event) {
    const checkbox = event.currentTarget as HTMLInputElement;
    const next = checkbox.checked;
    powerSaverChanging = true;
    powerSaverFeedback = null;
    try {
      await setPowerSaverMode(next);
      powerSaverMode = next;
      powerSaverFeedback = {
        ok: true,
        message: next
          ? 'Power-saver mode enabled. The analysis engine will stop after five minutes of inactivity.'
          : 'Power-saver mode disabled. The analysis engine stays running.',
      };
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      powerSaverFeedback = { ok: false, message: `Failed to update preference: ${msg}` };
      checkbox.checked = powerSaverMode;
    } finally {
      powerSaverChanging = false;
      if (powerSaverFeedbackTimer !== null) clearTimeout(powerSaverFeedbackTimer);
      powerSaverFeedbackTimer = setTimeout(() => { powerSaverFeedback = null; }, 5000);
    }
  }

  // ── Keyless local API access (v1.3.0) ──────────────────────────────────
  // Off by default. When on, programs on this computer may check files
  // through the REST API without a key; everything else still needs one.
  let apiKeylessLocal = $state(false);
  let apiKeylessChanging = $state(false);
  let apiKeylessFeedback = $state<{ ok: boolean; message: string } | null>(null);

  async function handleApiKeylessToggle(event: Event) {
    const checkbox = event.currentTarget as HTMLInputElement;
    const next = checkbox.checked;
    apiKeylessChanging = true;
    apiKeylessFeedback = null;
    try {
      await setApiKeylessLocal(next);
      apiKeylessLocal = next;
      apiKeylessFeedback = {
        ok: true,
        message: next
          ? 'Programs on this computer can now check files without a key.'
          : 'Programs on this computer need a key again.',
      };
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      apiKeylessFeedback = { ok: false, message: `Could not change this setting: ${msg}` };
      checkbox.checked = apiKeylessLocal;
    } finally {
      apiKeylessChanging = false;
    }
  }

  // ── API Key Management ──────────────────────────────────────────────────
  // Every tier from v1.2.0. Keys authenticate against the local REST API on
  // port 8300.

  let apiKeys = $state<ApiKeyInfo[]>([]);
  let apiKeysLoading = $state(false);
  let newKeyName = $state('');
  let newKeyRateLimit = $state(100);
  let creatingKey = $state(false);
  let newlyCreatedKey = $state<CreateKeyResult | null>(null);
  let apiKeyFeedback = $state<{ ok: boolean; message: string } | null>(null);
  let apiKeyFeedbackTimer: ReturnType<typeof setTimeout> | null = null;
  let pendingRevokeId = $state<string | null>(null);

  const activeKeyCount = $derived(apiKeys.filter(k => !k.revoked).length);

  async function loadApiKeys() {
    apiKeysLoading = true;
    apiKeys = await listApiKeys();
    apiKeysLoading = false;
  }

  async function handleCreateKey() {
    if (!newKeyName.trim()) return;
    creatingKey = true;
    apiKeyFeedback = null;
    newlyCreatedKey = null;

    try {
      const result = await createApiKey(newKeyName.trim(), newKeyRateLimit);
      newlyCreatedKey = result;
      newKeyName = '';
      newKeyRateLimit = 100;
      await loadApiKeys();
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      apiKeyFeedback = { ok: false, message: `Failed to create key: ${msg}` };
      if (apiKeyFeedbackTimer !== null) clearTimeout(apiKeyFeedbackTimer);
      apiKeyFeedbackTimer = setTimeout(() => { apiKeyFeedback = null; }, 8000);
    } finally {
      creatingKey = false;
    }
  }

  function handleRequestRevoke(keyId: string) {
    pendingRevokeId = keyId;
  }

  async function handleConfirmRevoke() {
    if (!pendingRevokeId) return;
    try {
      await revokeApiKey(pendingRevokeId);
      pendingRevokeId = null;
      await loadApiKeys();
      apiKeyFeedback = { ok: true, message: 'API key revoked.' };
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      apiKeyFeedback = { ok: false, message: `Failed to revoke key: ${msg}` };
    }
    if (apiKeyFeedbackTimer !== null) clearTimeout(apiKeyFeedbackTimer);
    apiKeyFeedbackTimer = setTimeout(() => { apiKeyFeedback = null; }, 5000);
  }

  function handleCancelRevoke() {
    pendingRevokeId = null;
  }

  function handleCopyKey() {
    if (newlyCreatedKey) {
      navigator.clipboard.writeText(newlyCreatedKey.key);
    }
  }

  function handleDismissNewKey() {
    newlyCreatedKey = null;
  }

  // ── Signing mode (BYOC) ───────────────────────────────────────────────────
  // Bedrock = per-install local CA (default, offline-first).
  // Conformant = user-imported C2PA-trust-list cert for cross-tool interoperability.

  let signingMode = $state<SigningMode>('bedrock');
  let conformantCert = $state<ConformantCertificateInfo | null>(null);
  let signingModeLoading = $state(false);

  // Cert import flow
  let showCertImport = $state(false);
  let certPath = $state('');
  let keyPath = $state('');
  let importLoading = $state(false);
  let importError = $state<string | null>(null);

  // Post-import mode-switch offer
  let offerModeSwitch = $state(false);
  let modeSwitchLoading = $state(false);
  let modeSwitchError = $state<string | null>(null);

  // Clear cert confirmation
  let pendingClearCert = $state(false);
  let clearCertLoading = $state(false);

  // Local Signing certificate details toggle
  let showLocalCertDetails = $state(false);

  // Fingerprint copy feedback
  let fingerprintCopied = $state(false);
  let fingerprintCopyTimer: ReturnType<typeof setTimeout> | null = null;

  const canImport = $derived(certPath.trim().length > 0 && keyPath.trim().length > 0);

  async function handlePickCertFile() {
    if (!isTauri()) return;
    const { open } = await import('@tauri-apps/plugin-dialog');
    const selected = await open({
      title: 'Select Certificate Chain (PEM)',
      filters: [{ name: 'Certificate', extensions: ['pem', 'crt', 'cer'] }],
    });
    if (selected && typeof selected === 'string') {
      certPath = selected;
    }
  }

  async function handlePickKeyFile() {
    if (!isTauri()) return;
    const { open } = await import('@tauri-apps/plugin-dialog');
    const selected = await open({
      title: 'Select Private Key (PEM)',
      filters: [{ name: 'Private key', extensions: ['pem', 'key'] }],
    });
    if (selected && typeof selected === 'string') {
      keyPath = selected;
    }
  }

  async function handleImportCert() {
    if (!canImport) return;
    importLoading = true;
    importError = null;
    try {
      const info = await importConformantCertificate(certPath.trim(), keyPath.trim());
      conformantCert = info;
      showCertImport = false;
      certPath = '';
      keyPath = '';
      // Offer to switch mode if currently on Bedrock
      if (signingMode === 'bedrock') {
        offerModeSwitch = true;
      }
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      // AppError objects from Tauri come as { code, message }
      if (err !== null && typeof err === 'object' && 'message' in err) {
        importError = (err as { message: string }).message;
      } else {
        importError = msg;
      }
    } finally {
      importLoading = false;
    }
  }

  async function handleSwitchToConformant() {
    modeSwitchLoading = true;
    modeSwitchError = null;
    try {
      await setSigningMode('conformant');
      signingMode = 'conformant';
      offerModeSwitch = false;
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      modeSwitchError = msg;
    } finally {
      modeSwitchLoading = false;
    }
  }

  async function handleSwitchToBedrock() {
    signingModeLoading = true;
    try {
      await setSigningMode('bedrock');
      signingMode = 'bedrock';
    } catch {
      // Switching to Bedrock cannot fail (no cert required)
    } finally {
      signingModeLoading = false;
    }
  }

  function handleRequestClearCert() {
    pendingClearCert = true;
  }

  function handleCancelClearCert() {
    pendingClearCert = false;
  }

  async function handleConfirmClearCert() {
    clearCertLoading = true;
    try {
      await clearConformantCert();
      conformantCert = null;
      signingMode = 'bedrock';
      pendingClearCert = false;
    } catch {
      // Idempotent — treat any error as a no-op
      pendingClearCert = false;
    } finally {
      clearCertLoading = false;
    }
  }

  async function handleCopyFingerprint() {
    if (!conformantCert) return;
    await navigator.clipboard.writeText(conformantCert.fingerprintSha256);
    fingerprintCopied = true;
    if (fingerprintCopyTimer !== null) clearTimeout(fingerprintCopyTimer);
    fingerprintCopyTimer = setTimeout(() => { fingerprintCopied = false; }, 2000);
  }

  function handleCancelImport() {
    showCertImport = false;
    certPath = '';
    keyPath = '';
    importError = null;
  }

  /** Format an ISO 8601 date as a short absolute date. */
  function formatAbsoluteDate(iso: string): string {
    try {
      return new Date(iso).toLocaleDateString('en-GB', {
        day: 'numeric', month: 'short', year: 'numeric',
      });
    } catch {
      return iso;
    }
  }

  /** Return a human-friendly relative distance from now. */
  function humaniseDistance(iso: string): string {
    try {
      const ms = new Date(iso).getTime() - Date.now();
      const abs = Math.abs(ms);
      const past = ms < 0;
      const days = Math.round(abs / 86_400_000);
      const months = Math.round(days / 30.4);
      const years = Math.round(days / 365);
      let label: string;
      if (days < 1) label = 'today';
      else if (days < 2) label = '1 day';
      else if (days < 60) label = `${days} days`;
      else if (months < 24) label = `${months} month${months === 1 ? '' : 's'}`;
      else label = `${years} year${years === 1 ? '' : 's'}`;
      if (label === 'today') return past ? 'expired today' : 'valid until today';
      return past ? `expired ${label} ago` : `expires in ${label}`;
    } catch {
      return '';
    }
  }

  /** Format an ISO date as "X days/months ago" (for importedAt). */
  function humaniseAgo(iso: string): string {
    try {
      const ms = Date.now() - new Date(iso).getTime();
      const days = Math.round(ms / 86_400_000);
      if (days < 1) return 'today';
      if (days < 2) return '1 day ago';
      if (days < 60) return `${days} days ago`;
      const months = Math.round(days / 30.4);
      return `${months} month${months === 1 ? '' : 's'} ago`;
    } catch {
      return '';
    }
  }

  // ── Network access Mode ──────────────────────────────────────────────────
  // Controls whether Jura Trace makes outbound network connections during
  // verification. Enhanced (default) = automatic update check and weather lookup allowed.
  // Standard = those off; signing timestamps follow the remembered answer (BL-CLAIM-004).

  let networkMode = $state<NetworkMode>('standard');
  let networkModeChanging = $state(false);
  let networkModeFeedback = $state<{ ok: boolean; message: string } | null>(null);
  let networkModeFeedbackTimer: ReturnType<typeof setTimeout> | null = null;

  // BL-CLAIM-004 option 3: the remembered answer to "timestamp signatures in
  // Standard mode?". null = ask at the next signing in Standard mode.
  let signingTimestampAnswer = $state<boolean | null>(null);
  let signingTimestampSaving = $state(false);
  let signingTimestampFeedback = $state<{ ok: boolean; message: string } | null>(null);

  async function handleSigningTimestampChange(answer: boolean | null) {
    signingTimestampSaving = true;
    signingTimestampFeedback = null;
    try {
      signingTimestampAnswer = (await setSigningTimestampChoice(answer)).standardModeAnswer;
      signingTimestampFeedback = { ok: true, message: 'Saved.' };
    } catch (err: unknown) {
      signingTimestampFeedback = { ok: false, message: err instanceof Error ? err.message : String(err) };
    } finally {
      signingTimestampSaving = false;
    }
  }

  // ── Danger Zone — Clear library (JTV-204) ──────────────────
  // Destructive wipe of assets, fingerprints, verifications, annotations.
  // Audit log is preserved server-side. Modal collects a typed-phrase
  // confirmation ("clear library") before the IPC fires. Monitor URLs
  // and API keys are configuration and survive the wipe.
  let clearLibraryModalOpen = $state(false);
  let clearLibraryConfirmText = $state('');
  let clearLibraryRunning = $state(false);
  let clearLibraryFeedback = $state<{ ok: boolean; message: string } | null>(null);
  const CLEAR_LIBRARY_PHRASE = 'clear library';
  const clearLibraryConfirmReady = $derived(
    clearLibraryConfirmText.trim().toLowerCase() === CLEAR_LIBRARY_PHRASE,
  );

  function openClearLibraryModal() {
    clearLibraryConfirmText = '';
    clearLibraryFeedback = null;
    clearLibraryModalOpen = true;
  }

  function closeClearLibraryModal() {
    if (clearLibraryRunning) return;
    clearLibraryModalOpen = false;
    clearLibraryConfirmText = '';
  }

  async function handleClearLibrary() {
    if (!clearLibraryConfirmReady || clearLibraryRunning) return;
    clearLibraryRunning = true;
    clearLibraryFeedback = null;
    try {
      const deleted = await clearAssetLibrary();
      clearLibraryFeedback = {
        ok: true,
        message: `Library cleared. ${deleted} ${deleted === 1 ? 'file' : 'files'} removed. Activity log kept.`,
      };
      clearLibraryModalOpen = false;
      clearLibraryConfirmText = '';
    } catch (err) {
      clearLibraryFeedback = {
        ok: false,
        message: err instanceof Error ? err.message : String(err),
      };
    } finally {
      clearLibraryRunning = false;
    }
  }

  async function handleNetworkModeChange(mode: NetworkMode) {
    if (mode === networkMode) return;
    networkModeChanging = true;
    networkModeFeedback = null;
    try {
      const resolved = await setNetworkMode(mode);
      networkMode = resolved;
      networkModeFeedback = {
        ok: true,
        message: mode === 'standard'
          ? 'Standard mode is on. Automatic update checks, weather lookups, Watched Locations checks, reverse image search and fetching Content Credentials kept online are off.'
          : 'Network mode set to Enhanced. Optional online features are now available, including reading Content Credentials that a file keeps online.',
      };
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      networkModeFeedback = { ok: false, message: `Failed to update network mode: ${msg}` };
    } finally {
      networkModeChanging = false;
      if (networkModeFeedbackTimer !== null) clearTimeout(networkModeFeedbackTimer);
      networkModeFeedbackTimer = setTimeout(() => { networkModeFeedback = null; }, 5000);
    }
  }
</script>

<PageHeader title="Settings" />

<!-- Five groups with an in-page section nav (DES-041, W48-17). Every card,
     control, id and anchor is unchanged; only the order and the wrappers
     are new. Other pages link to #network-access, #reverse-image-search,
     #signing-organisation and #signing-mode-heading. -->
<div class="flex flex-col lg:flex-row gap-0 lg:gap-10">
  <!-- Wide screens: sticky left section nav, like Help's sidebar. -->
  <nav class="hidden lg:block flex-none w-[160px] pt-1" aria-label="Settings sections">
    <ul role="list" class="sticky top-24 space-y-1">
      {#each SETTINGS_GROUPS as group (group.id)}
        <li>
          <a
            href="#{group.id}"
            class="flex items-center min-h-[44px] px-3 rounded text-sm muted-help hover:text-lapis dark:hover:text-lapis-light hover:bg-lapis/5 transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
          >{group.label}</a>
        </li>
      {/each}
    </ul>
  </nav>

  <!-- Narrow screens: a horizontal strip of the same links. -->
  <nav class="lg:hidden overflow-x-auto -mx-6 px-6 pb-3 mb-6 border-b border-border-light dark:border-border-dark" aria-label="Settings sections">
    <ul role="list" class="flex gap-1 min-w-max">
      {#each SETTINGS_GROUPS as group (group.id)}
        <li>
          <a
            href="#{group.id}"
            class="inline-flex items-center min-h-[44px] px-3 py-1 rounded text-sm whitespace-nowrap muted-help hover:text-lapis dark:hover:text-lapis-light transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
          >{group.label}</a>
        </li>
      {/each}
    </ul>
  </nav>
  <div class="flex-1 min-w-0 space-y-12">
    <section id="analysis" class="scroll-mt-24 space-y-6" aria-labelledby="group-analysis-heading">
      <h2 id="group-analysis-heading" class="font-heading text-2xl text-text-light dark:text-quartz">Analysis</h2>

      <!-- Service status -->
      <Card
        aria-labelledby="status-heading"
      >
        <div class="flex items-center justify-between mb-4">
          <div class="flex items-center gap-1.5">
            <h3 id="status-heading" class="font-heading text-xl text-text-light dark:text-quartz">Service status</h3>
            <ContextualHelpLink href="/help/settings#service-status" label="Learn about service status indicators" />
          </div>
          <Button onclick={refreshHealth} disabled={healthLoading}>
            {#if healthLoading}
              <span class="flex items-center gap-1.5">
                <span
                  class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin"
                  aria-hidden="true"
                ></span>
                Checking...
              </span>
            {:else}
              Refresh
            {/if}
          </Button>
        </div>

        <div class="grid grid-cols-1 gap-4">
          <!-- Analysis Engine card -->
          <!-- JTV-184 Phase 1 — three-state badge (NotPresent / Connecting / Ready)
               driven by the sidecar startup snapshot. The legacy binary
               Online/Offline indicator was misleading during the PyInstaller
               cold-extract window — it showed "Offline" for the entire ~90s
               wait on a clean install even though the sidecar was actively
               starting. The Connecting state with elapsed counter makes that
               wait honest. -->
          <div class="rounded-lg border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40 p-4">
            <div class="flex items-center justify-between mb-3">
              <span class="text-[13px] font-medium text-text-light dark:text-quartz">Analysis Engine</span>
              {#if sidecarOnline}
                <!-- Live /health is the ground truth: if the engine answers, it is
                     running, whether the app spawned it (production) or it is an
                     external sidecar (dev `make dev-sidecar`, where the startup
                     snapshot stays NotPresent). This keeps Settings consistent with
                     the Verify page, which also keys off the live health check. -->
                <Badge tone="info">Ready</Badge>
              {:else if sidecarStartup.status === 'connecting'}
                <Badge aria-live="polite">
                  <span
                    class="w-2.5 h-2.5 border-2 border-flint-dark dark:border-flint-light border-t-transparent rounded-full motion-safe:animate-spin"
                    aria-hidden="true"
                  ></span>
                  Connecting ({sidecarStartup.elapsedSecs + sidecarConnectingTick}s)
                </Badge>
              {:else if sidecarStartup.status === 'notPresent'}
                <Badge>Not running</Badge>
              {:else}
                <!-- Status says ready but /health hasn't reported back yet
                     (race between the event-driven status update and the
                     separate checkSidecarHealth call). Render as Connecting
                     to keep the UI honest rather than flicker to Ready
                     before the capability list populates. -->
                <Badge>Initialising</Badge>
              {/if}
            </div>

            {#if sidecarOnline && sidecarHealth}
              <p class="text-xs muted-help mb-2">Version: <span class="text-text-light dark:text-quartz">{sidecarHealth.version}</span></p>
              <div class="flex flex-wrap gap-1.5">
                {#each Object.entries(sidecarHealth.capabilities).filter(([cap]) => !V1_DEFERRED_CAPABILITIES.has(cap)) as [cap, enabled]}
                  <span
                    class="text-xs px-2 py-0.5 rounded
                           {enabled
                             ? 'bg-lapis/10 text-lapis dark:text-lapis-light border border-lapis/30'
                             : 'bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light border border-border-light dark:border-graphite-light'}"
                    title={cap === 'clipDetect' && !enabled
                      ? `Some AI model files are missing, so the ${DETECTOR_ID_LABELS.clip} is off. The ${DETECTOR_ID_LABELS.deepfake} still runs but will miss more AI images. Reinstall Jura Trace to fix this.`
                      : cap === 'watermark' && !enabled
                        ? 'The TrustMark model files are missing, so Protect cannot add a watermark and Check cannot read one.'
                        : ''}
                  >
                    {capabilityLabel(cap)}
                  </span>
                {/each}
              </div>
            {:else if sidecarStartup.status === 'connecting'}
              <div class="mt-2 space-y-2">
                <p class="text-xs muted-help leading-relaxed">
                  The first start after installing can take 1 to 2 minutes. Content
                  Credentials and metadata checks work now. The forensic and AI
                  checks start when this shows Ready.
                </p>
              </div>
            {:else if sidecarStartup.status === 'notPresent'}
              <div class="mt-2 space-y-2">
                {#if import.meta.env.DEV}
                  <p class="text-xs muted-help leading-relaxed">
                    The analysis engine is not running (development build). To enable
                    full forensic analysis in dev mode, start the sidecar manually:
                    <code class="text-xs font-mono px-1 py-0.5 rounded bg-gray-100 dark:bg-graphite-light">cd sidecar &amp;&amp; uvicorn main:app --host 127.0.0.1 --port 8200</code>
                  </p>
                {:else}
                  <p class="text-xs muted-help leading-relaxed">
                    The analysis engine did not start. Restart Jura Trace. If it still
                    does not start, email
                    <a href="mailto:feedback@juralabs.org" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">feedback@juralabs.org</a>.
                  </p>
                {/if}
              </div>
            {:else}
              <div class="mt-2 space-y-2">
                <p class="text-xs font-medium text-cinnabar-dark dark:text-cinnabar-light leading-relaxed">
                  Analysis Engine: not responding
                </p>
                <p class="text-xs muted-help leading-relaxed">
                  Content Credentials and metadata checks work without it. For full
                  forensic analysis including AI detection, restart Jura Trace. If
                  the engine remains unavailable after restarting, visit the Help
                  section, or email
                  <a href="mailto:feedback@juralabs.org" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">feedback@juralabs.org</a>.
                </p>
              </div>
            {/if}
          </div>
        </div>
      </Card>

      <!-- Analysis preferences -->
      <Card
        aria-labelledby="analysis-heading"
      >
        <div class="flex items-center gap-1.5 mb-1">
          <h3 id="analysis-heading" class="font-heading text-xl text-text-light dark:text-quartz">Analysis preferences</h3>
        </div>
        <p class="text-xs muted-help mb-4">
          Choose how the analysis engine uses this computer's memory.
        </p>

        <!-- Power-saver mode -->
        <div class="flex items-start justify-between gap-4 p-4 rounded-lg border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40">
          <div class="min-w-0 flex-1">
            <label for="power-saver-toggle" class="block text-[13px] font-medium text-text-light dark:text-quartz">
              Power-saver mode
            </label>
            <p id="power-saver-hint" class="text-xs muted-help mt-1 leading-relaxed">
              Stops the analysis engine after five minutes of inactivity, freeing about 300 to 500 MB of memory. The next check then takes 30 to 90 seconds longer. Use it only on computers with less than 16 GB of memory.
            </p>
          </div>
          <label class="relative inline-flex items-center cursor-pointer shrink-0 mt-1">
            <input
              id="power-saver-toggle"
              type="checkbox"
              class="sr-only peer"
              checked={powerSaverMode}
              disabled={powerSaverChanging}
              onchange={handlePowerSaverToggle}
              aria-describedby="power-saver-hint"
            />
            <span
              class="w-11 h-6 bg-gray-300 dark:bg-flint/40 rounded-full peer peer-checked:bg-lapis dark:peer-checked:bg-lapis-light
                     peer-focus-visible:ring-2 peer-focus-visible:ring-lapis peer-focus-visible:ring-offset-2
                     dark:peer-focus-visible:ring-offset-graphite
                     peer-disabled:opacity-50 peer-disabled:cursor-not-allowed
                     after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:rounded-full
                     after:h-5 after:w-5 after:transition-transform peer-checked:after:translate-x-5"
              aria-hidden="true"
            ></span>
          </label>
        </div>

        {#if powerSaverFeedback !== null}
          <p
            class="mt-3 text-sm px-3 py-2 rounded border
                   {powerSaverFeedback.ok
                     ? 'text-text-light dark:text-quartz border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'
                     : 'text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/20 bg-cinnabar/5'}"
            role="status"
            aria-live="polite"
          >
            {powerSaverFeedback.message}
          </p>
        {/if}
      </Card>

      <!-- Setup wizard -->
      <Card
        aria-labelledby="setup-wizard-heading"
      >
        <div class="flex items-center gap-1.5 mb-1">
          <h3 id="setup-wizard-heading" class="font-heading text-xl text-text-light dark:text-quartz">Setup wizard</h3>
          <ContextualHelpLink href="/help/settings#setup-wizard" label="Learn about the setup wizard" />
        </div>
        <p class="text-xs muted-help mb-4">
          Run the setup steps again to check that the analysis engine works.
          Useful after reinstalling or upgrading Jura Trace.
        </p>

        <Button onclick={handleRerunWizard}>
          Re-run setup wizard
        </Button>
      </Card>
    </section>

    <section id="signing" class="scroll-mt-24 space-y-6" aria-labelledby="group-signing-heading">
      <h2 id="group-signing-heading" class="font-heading text-2xl text-text-light dark:text-quartz">Signing</h2>

      <!-- Signing mode (BYOC) — gated for v1.0 live release.
           V1_SHOW_CONFORMANT_SIGNING=false hides the dual-card mode selector.
           Bedrock signing remains the implicit default; the backend signing
           dispatcher still routes via the persisted signing_mode state (which
           stays 'bedrock' for new installs). Re-enable for v1.1 by flipping
           the flag in $lib/featureFlags.ts. See that file's comment for the
           paired re-enable plan. -->
      <!-- Signing: the organisation this install signs as. Always shown
           (copy review SPM-001, SPM-034); it used to sit inside the hidden
           Conformant block, so nobody could reach it. -->
      <Card
        id="signing-organisation"
        class="scroll-mt-24"
        aria-labelledby="signing-organisation-heading"
      >
        {#if !V1_SHOW_CONFORMANT_SIGNING}
          <!-- Protect links to /settings#signing-mode-heading. With the
               Signing mode card hidden, that id lands here, on Signing. -->
          <span id="signing-mode-heading" class="block scroll-mt-32" aria-hidden="true"></span>
        {/if}
        <div class="flex items-center gap-1.5 mb-4">
          <h3 id="signing-organisation-heading" class="font-heading text-xl text-text-light dark:text-quartz">Who you sign as</h3>
          <ContextualHelpLink href="/help/bedrock-signing" label="Learn about Local Signing" />
        </div>
        <SigningOrganisation />
      </Card>

      {#if V1_SHOW_CONFORMANT_SIGNING}
      <Card
        aria-labelledby="signing-mode-heading"
      >
        <div class="flex items-center gap-1.5 mb-1">
          <h3 id="signing-mode-heading" class="font-heading text-xl text-text-light dark:text-quartz">Signing mode</h3>
          <ContextualHelpLink href="/help/bedrock-signing" label="Learn about Local and Conformant signing modes" />
        </div>
        <p class="text-xs muted-help mb-5">
          Controls which certificate Jura Trace uses when embedding C2PA manifests into protected assets.
        </p>

        <!-- Mode cards -->
        <div class="grid grid-cols-1 md:grid-cols-2 gap-4 mb-5" role="group" aria-label="Signing mode selection">

          <!-- Bedrock card -->
          <div
            class="relative flex flex-col rounded-lg border-2 p-5 transition-colors
                   {signingMode === 'bedrock'
                     ? 'border-lapis bg-lapis/5 dark:bg-lapis/5'
                     : 'border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'}"
            aria-current={signingMode === 'bedrock' ? 'true' : undefined}
          >
            {#if signingMode === 'bedrock'}
              <span
                class="absolute top-3 right-3 inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium bg-lapis text-white dark:bg-lapis-light dark:text-obsidian border border-lapis/0"
                aria-label="Currently active"
              >
                Active
              </span>
            {/if}

            <div class="mb-3">
              <p class="text-sm font-semibold text-text-light dark:text-quartz">Local Signing</p>
              <p class="text-xs muted-help mt-0.5">Offline-first default</p>
            </div>

            <p class="text-xs muted-help leading-relaxed mb-3">
              Uses a per-install certificate authority generated on first launch. Fully offline,
              with no account, no external connections, and no dependency on external services. Produces
              fully valid C2PA v2.x manifests readable by any C2PA-capable tool worldwide.
            </p>

            <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed pt-3 border-t border-border-light dark:border-border-dark">
              Other C2PA tools can check that a signed file has not changed. They will show you as an
              unknown signer, because your signing certificate is made on this computer and is not on
              the C2PA trust list. That is expected in Local Signing mode. Conformant Signing (checked
              against the C2PA trust list) is planned, with no release date yet.
            </p>

            <!-- Certificate Details expandable -->
            <div class="mt-3">
              <button
                onclick={() => showLocalCertDetails = !showLocalCertDetails}
                class="text-xs text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline underline-offset-2 transition-colors
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded flex items-center gap-1"
                aria-expanded={showLocalCertDetails}
                aria-controls="local-cert-details"
              >
                <svg
                  class="w-3 h-3 transition-transform {showLocalCertDetails ? 'rotate-90' : ''}"
                  fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true"
                >
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
                </svg>
                Certificate details
              </button>
              {#if showLocalCertDetails}
                <div
                  id="local-cert-details"
                  class="mt-2 p-3 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian/30 text-xs text-flint-dark dark:text-flint-light leading-relaxed space-y-2"
                >
                  <div>
                    <span class="font-medium text-text-light dark:text-quartz">Algorithm:</span>
                    ECDSA P-256 (industry-standard elliptic curve)
                  </div>
                  <div>
                    <span class="font-medium text-text-light dark:text-quartz">Key storage:</span>
                    Private key stored only on this device, in the application data directory with restricted file permissions. Never transmitted.
                  </div>
                  <div>
                    <span class="font-medium text-text-light dark:text-quartz">Scope:</span>
                    Unique to this installation. Each device generates its own certificate authority on first launch.
                  </div>
                  <div>
                    <span class="font-medium text-text-light dark:text-quartz">If reinstalled:</span>
                    A new certificate authority is generated. Files signed previously remain fully valid C2PA manifests, because the signature and assertions are intact regardless of whether the original certificate still exists.
                  </div>
                  <div>
                    <span class="font-medium text-text-light dark:text-quartz">Backup:</span>
                    Not required. The certificate shows <em>which device</em> signed a file, not <em>whether</em> what the file shows is true. Checking works without the original signing device.
                  </div>
                </div>
              {/if}
            </div>

            {#if signingMode === 'conformant'}
              <button
                onclick={handleSwitchToBedrock}
                disabled={signingModeLoading}
                class="mt-4 self-start px-4 py-2 min-h-[44px] text-sm font-medium rounded border border-lapis/60 text-lapis dark:text-lapis-light
                       hover:bg-lapis/10 hover:border-lapis transition-colors
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2
                       focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite
                       disabled:opacity-50 disabled:cursor-not-allowed"
                aria-busy={signingModeLoading}
              >
                {#if signingModeLoading}
                  <span class="flex items-center gap-1.5">
                    <span class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
                    Switching...
                  </span>
                {:else}
                  Switch to Local Signing
                {/if}
              </button>
            {/if}
          </div>

          <!-- Conformant card -->
          <div
            class="relative flex flex-col rounded-lg border-2 p-5 transition-colors
                   {signingMode === 'conformant'
                     ? 'border-lapis bg-lapis/5 dark:bg-lapis/5'
                     : 'border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'}"
            aria-current={signingMode === 'conformant' ? 'true' : undefined}
          >
            {#if signingMode === 'conformant'}
              <span
                class="absolute top-3 right-3 inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium bg-lapis text-white dark:bg-lapis-light dark:text-obsidian border border-lapis/0"
                aria-label="Currently active"
              >
                Active
              </span>
            {/if}

            <div class="mb-3">
              <p class="text-sm font-semibold text-text-light dark:text-quartz">Conformant Signing</p>
              <p class="text-xs muted-help mt-0.5">Trust-list certificate (optional)</p>
            </div>

            <p class="text-xs muted-help leading-relaxed mb-3">
              Uses an institution-supplied certificate from a C2PA-approved certificate authority.
              Manifests signed with this certificate validate cleanly in any conformant C2PA tool,
              including Adobe Inspect and enterprise procurement gates. Requires an annual certificate
              from a C2PA-approved CA (typically £200 to £1,500).
            </p>

            {#if conformantCert === null}
              <!-- No cert — offer import -->
              <button
                onclick={() => { showCertImport = true; offerModeSwitch = false; }}
                class="mt-auto self-start px-4 py-2.5 min-h-[44px] text-sm font-medium rounded bg-lapis text-white
                       hover:bg-lapis-dark dark:hover:bg-lapis-light dark:hover:text-obsidian transition-colors
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2
                       focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
              >
                Import certificate
              </button>
            {:else}
              <!-- Cert present — show summary -->
              <div class="mt-auto pt-3 border-t border-border-light dark:border-border-dark space-y-2">

                <!-- Validity warning -->
                {#if !conformantCert.isCurrentlyValid}
                  <p
                    class="text-xs px-3 py-2 rounded border border-cinnabar/30 bg-cinnabar/5 text-cinnabar-dark dark:text-cinnabar-light"
                    role="alert"
                  >
                    This certificate is expired or not yet valid. Signing with it will fail.
                  </p>
                {/if}

                <p class="text-sm font-medium text-text-light dark:text-quartz truncate" title={conformantCert.subjectCn}>
                  {conformantCert.subjectCn}
                </p>
                <p class="text-xs muted-help">
                  {formatAbsoluteDate(conformantCert.notBefore)} to {formatAbsoluteDate(conformantCert.notAfter)}
                  <span
                    class="ml-1 {conformantCert.isCurrentlyValid ? 'text-text-light dark:text-quartz' : 'text-cinnabar-dark dark:text-cinnabar-light'}"
                  >
                    ({humaniseDistance(conformantCert.notAfter)})
                  </span>
                </p>
                <p class="text-xs muted-help">Imported {humaniseAgo(conformantCert.importedAt)}</p>

                <!-- Action row -->
                <div class="flex flex-wrap items-center gap-2 pt-1">
                  {#if signingMode !== 'conformant'}
                    <button
                      onclick={handleSwitchToConformant}
                      disabled={modeSwitchLoading || !conformantCert.isCurrentlyValid}
                      class="px-3 py-1.5 text-xs font-medium rounded bg-lapis text-white hover:bg-lapis-dark dark:hover:bg-lapis-light dark:hover:text-obsidian
                             transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
                             disabled:opacity-50 disabled:cursor-not-allowed"
                      aria-busy={modeSwitchLoading}
                    >
                      {#if modeSwitchLoading}
                        <span class="flex items-center gap-1">
                          <span class="w-2.5 h-2.5 border-2 border-white border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
                          Activating...
                        </span>
                      {:else}
                        Activate
                      {/if}
                    </button>
                  {/if}
                  <button
                    onclick={() => { showCertImport = true; importError = null; }}
                    class="px-3 py-1.5 text-xs font-medium rounded border border-lapis/50 text-lapis dark:text-lapis-light
                           hover:bg-lapis/10 hover:border-lapis transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                  >
                    Replace
                  </button>
                  {#if !pendingClearCert}
                    <Button variant="danger" onclick={handleRequestClearCert}>
                      Remove
                    </Button>
                  {:else}
                    <span class="flex items-center gap-2 text-xs text-cinnabar-dark dark:text-cinnabar-light">
                      Remove certificate?
                      <button
                        onclick={handleConfirmClearCert}
                        disabled={clearCertLoading}
                        class="font-medium underline underline-offset-2 disabled:opacity-50
                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar rounded"
                        aria-busy={clearCertLoading}
                      >
                        {clearCertLoading ? 'Removing...' : 'Confirm'}
                      </button>
                      <button
                        onclick={handleCancelClearCert}
                        class="text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors
                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                      >
                        Cancel
                      </button>
                    </span>
                  {/if}
                </div>

                {#if modeSwitchError !== null}
                  <p class="text-xs text-cinnabar-dark dark:text-cinnabar-light" role="alert" aria-live="assertive">
                    {modeSwitchError}
                  </p>
                {/if}
              </div>
            {/if}
          </div>
        </div>

        <!-- Post-import mode-switch offer -->
        {#if offerModeSwitch}
          <div
            class="mb-4 p-4 rounded-lg border border-lapis/30 bg-lapis/5"
            role="status"
            aria-live="polite"
          >
            <p class="text-sm text-text-light dark:text-quartz mb-3">
              Certificate imported. Switch active signing mode to Conformant now?
            </p>
            <div class="flex items-center gap-3">
              <button
                onclick={handleSwitchToConformant}
                disabled={modeSwitchLoading}
                class="px-4 py-2 min-h-[44px] text-sm font-medium rounded bg-lapis text-white hover:bg-lapis-dark dark:hover:bg-lapis-light dark:hover:text-obsidian
                       transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2
                       focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite
                       disabled:opacity-50 disabled:cursor-not-allowed"
                aria-busy={modeSwitchLoading}
              >
                {modeSwitchLoading ? 'Switching...' : 'Yes, switch now'}
              </button>
              <button
                onclick={() => { offerModeSwitch = false; }}
                class="px-4 py-2 min-h-[44px] text-sm font-medium rounded border border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light
                       hover:text-text-light dark:hover:text-quartz hover:border-lapis/50 transition-colors
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2
                       focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
              >
                Not now
              </button>
            </div>
            {#if modeSwitchError !== null}
              <p class="mt-2 text-xs text-cinnabar-dark dark:text-cinnabar-light" role="alert" aria-live="assertive">
                {modeSwitchError}
              </p>
            {/if}
          </div>
        {/if}

        <!-- Cert import form -->
        {#if showCertImport}
          <div
            class="p-5 rounded-lg border border-lapis/30 bg-gray-50 dark:bg-obsidian/40"
            role="region"
            aria-label="Import conformant certificate"
          >
            <h4 class="font-body text-sm font-semibold text-text-light dark:text-quartz mb-4">Import certificate</h4>

            <!-- Certificate chain picker -->
            <div class="mb-4">
              <label class="block text-[13px] font-medium text-text-light dark:text-quartz mb-1" for="cert-path-display">
                Certificate chain (PEM)
              </label>
              <div class="flex items-center gap-2">
                <input
                  id="cert-path-display"
                  type="text"
                  readonly
                  value={certPath || 'No file selected'}
                  aria-label="Selected certificate chain path"
                  class="flex-1 min-w-0 px-3 py-2 rounded border border-flint bg-white dark:bg-obsidian
                         text-text-light dark:text-quartz text-sm font-mono truncate cursor-not-allowed opacity-80"
                />
                <button
                  type="button"
                  onclick={handlePickCertFile}
                  class="shrink-0 px-4 py-2 min-h-[44px] text-sm font-medium rounded border border-lapis/60 text-lapis dark:text-lapis-light
                         hover:bg-lapis/10 hover:border-lapis transition-colors
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2
                         focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
                  aria-label="Browse for certificate chain file"
                >
                  Browse…
                </button>
              </div>
              <p class="text-xs muted-help mt-1">Accepted formats: .pem, .crt, .cer</p>
            </div>

            <!-- Private key picker -->
            <div class="mb-4">
              <label class="block text-[13px] font-medium text-text-light dark:text-quartz mb-1" for="key-path-display">
                Private key (PEM)
              </label>
              <div class="flex items-center gap-2">
                <input
                  id="key-path-display"
                  type="text"
                  readonly
                  value={keyPath || 'No file selected'}
                  aria-label="Selected private key path"
                  class="flex-1 min-w-0 px-3 py-2 rounded border border-flint bg-white dark:bg-obsidian
                         text-text-light dark:text-quartz text-sm font-mono truncate cursor-not-allowed opacity-80"
                />
                <button
                  type="button"
                  onclick={handlePickKeyFile}
                  class="shrink-0 px-4 py-2 min-h-[44px] text-sm font-medium rounded border border-lapis/60 text-lapis dark:text-lapis-light
                         hover:bg-lapis/10 hover:border-lapis transition-colors
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2
                         focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
                  aria-label="Browse for private key file"
                >
                  Browse…
                </button>
              </div>
              <p class="text-xs muted-help mt-1">Accepted formats: .pem, .key</p>
            </div>

            <!-- Help text -->
            <div class="mb-4 p-3 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian/30 text-xs text-flint-dark dark:text-flint-light leading-relaxed space-y-1.5">
              <p>
                The <strong class="text-text-light dark:text-quartz">certificate chain</strong> is a PEM file containing your end-entity certificate followed by any intermediate CA certificates. Your institution's IT security team or the CA that issued the certificate will have provided this file.
              </p>
              <p>
                The <strong class="text-text-light dark:text-quartz">private key</strong> is the PEM file generated alongside the certificate signing request (CSR). It never leaves this device. Jura Trace stores it in the application data directory with restricted permissions.
              </p>
              <p>
                Certificates must be issued by a C2PA-approved certificate authority and carry the correct key usage and extended key usage extensions.
                <a
                  href="/help/bedrock-signing"
                  class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline underline-offset-2
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                >
                  Learn more about signing modes
                </a>.
              </p>
            </div>

            <!-- Import error -->
            {#if importError !== null}
              <div
                class="mb-4 px-3 py-2 rounded border border-cinnabar/30 bg-cinnabar/5"
                role="alert"
                aria-live="assertive"
              >
                <p class="text-xs text-cinnabar-dark dark:text-cinnabar-light">{importError}</p>
              </div>
            {/if}

            <!-- Action row -->
            <div class="flex items-center gap-3">
              <button
                type="button"
                onclick={handleImportCert}
                disabled={!canImport || importLoading}
                class="px-5 py-2.5 min-h-[44px] text-sm font-medium rounded bg-lapis text-white
                       hover:bg-lapis-dark dark:hover:bg-lapis-light dark:hover:text-obsidian transition-colors
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2
                       focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
                       disabled:opacity-50 disabled:cursor-not-allowed"
                aria-busy={importLoading}
              >
                {#if importLoading}
                  <span class="flex items-center gap-1.5">
                    <span class="w-3 h-3 border-2 border-white border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
                    Importing...
                  </span>
                {:else}
                  Import
                {/if}
              </button>
              <button
                type="button"
                onclick={handleCancelImport}
                disabled={importLoading}
                class="px-4 py-2.5 min-h-[44px] text-sm font-medium rounded border border-border-light dark:border-border-dark
                       text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz hover:border-lapis/50
                       transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2
                       focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
              >
                Cancel
              </button>
            </div>
          </div>
        {/if}

        <!-- Cert detail panel (when cert present and import form closed) -->
        {#if conformantCert !== null && !showCertImport}
          <details class="group mt-4">
            <summary
              class="list-none flex items-center gap-2 cursor-pointer text-xs text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
              aria-label="Certificate details"
            >
              <svg
                class="w-3.5 h-3.5 motion-safe:group-open:rotate-90 transition-transform duration-200"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M6 3.5L11 8l-5 4.5V3.5z"/>
              </svg>
              Certificate details
            </summary>

            <div class="mt-3 p-4 rounded-lg border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40 space-y-3">

              <!-- Fingerprint -->
              <div>
                <p class="text-xs font-medium text-text-light dark:text-quartz mb-1">SHA-256 fingerprint</p>
                <div class="flex items-center gap-2">
                  <code
                    class="flex-1 min-w-0 px-2 py-1.5 rounded bg-white dark:bg-obsidian border border-border-light dark:border-border-dark
                           text-xs font-mono text-text-light dark:text-quartz break-all select-all"
                    title="Full fingerprint: click to select all"
                  >
                    {conformantCert.fingerprintSha256.slice(0, 48)}…
                  </code>
                  <button
                    onclick={handleCopyFingerprint}
                    class="shrink-0 px-2.5 py-1.5 text-xs font-medium rounded border border-lapis/50 text-lapis dark:text-lapis-light
                           hover:bg-lapis/10 transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                    aria-label="Copy full SHA-256 fingerprint"
                  >
                    {fingerprintCopied ? 'Copied' : 'Copy'}
                  </button>
                </div>
              </div>

              <!-- Issuer CN. The Rust side extracts this via x509-parser from
                   the tbsCertificate.issuer field. Hidden when the extraction
                   fails and returns an empty string, or when an older install
                   returns the legacy "(see certificate chain)" placeholder. -->
              {#if conformantCert.issuerCn && !conformantCert.issuerCn.startsWith('(see')}
                <div>
                  <p class="text-xs font-medium text-text-light dark:text-quartz mb-0.5">Issuer</p>
                  <p class="text-xs muted-help">{conformantCert.issuerCn}</p>
                </div>
              {/if}

              <!-- Algorithm -->
              <div>
                <p class="text-xs font-medium text-text-light dark:text-quartz mb-0.5">Algorithm</p>
                <p class="text-xs text-flint-dark dark:text-flint-light font-mono">{conformantCert.signingAlgorithm}</p>
              </div>

              <!-- Key usage chips -->
              {#if conformantCert.keyUsage.length > 0}
                <div>
                  <p class="text-xs font-medium text-text-light dark:text-quartz mb-1.5">Key usage</p>
                  <div class="flex flex-wrap gap-1.5" aria-label="Key usage flags">
                    {#each conformantCert.keyUsage as usage}
                      <span class="px-2 py-0.5 rounded text-xs bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light border border-border-light dark:border-graphite-light">
                        {usage}
                      </span>
                    {/each}
                  </div>
                </div>
              {/if}

              <!-- Extended key usage chips -->
              {#if conformantCert.extendedKeyUsage.length > 0}
                <div>
                  <p class="text-xs font-medium text-text-light dark:text-quartz mb-1.5">Extended key usage</p>
                  <div class="flex flex-wrap gap-1.5" aria-label="Extended key usage flags">
                    {#each conformantCert.extendedKeyUsage as eku}
                      <span class="px-2 py-0.5 rounded text-xs bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light border border-border-light dark:border-graphite-light">
                        {eku}
                      </span>
                    {/each}
                  </div>
                </div>
              {/if}
            </div>
          </details>
        {/if}
      </Card>
      {/if}
    </section>

    <section id="privacy-and-network" class="scroll-mt-24 space-y-6" aria-labelledby="group-privacy-and-network-heading">
      <h2 id="group-privacy-and-network-heading" class="font-heading text-2xl text-text-light dark:text-quartz">Privacy and network</h2>

      <!-- Network access -->
      <Card
        id="network-access"
        class="scroll-mt-24"
        aria-labelledby="network-access-heading"
      >
        <h3 id="network-access-heading" class="font-heading text-xl text-text-light dark:text-quartz mb-1">Network access</h3>
        <p class="text-xs muted-help mb-5">
          Standard mode makes no automatic connections: no update check, weather lookup, Watched Locations schedule, reverse image search or fetching of Content Credentials kept online. Enhanced mode allows them. In both modes, actions you start still connect: Check for updates, verifying a URL and Check now. Set signing timestamps below. Full list:
          <a href="/help/compliance" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">Help, IT security summary</a>.
        </p>

        <!-- Mode cards -->
        <div class="grid grid-cols-1 md:grid-cols-2 gap-4 mb-4" role="group" aria-label="Network access mode selection">

          <!-- Standard card -->
          <div
            class="relative flex flex-col rounded-lg border-2 p-5 transition-colors
                   {networkMode === 'standard'
                     ? 'border-lapis bg-lapis/5 dark:bg-lapis/5'
                     : 'border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'}"
            aria-current={networkMode === 'standard' ? 'true' : undefined}
          >
            {#if networkMode === 'standard'}
              <span
                class="absolute top-3 right-3 inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium bg-lapis text-white dark:bg-lapis-light dark:text-obsidian border border-lapis/0"
                aria-label="Currently active"
              >
                Active
              </span>
            {/if}

            <h4 class="font-body text-sm font-semibold text-text-light dark:text-quartz mb-1 pr-14">Standard</h4>
            <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mb-4">
              No automatic connections. Signing adds a trusted timestamp only if you choose it below. Checking a URL downloads that file. Content Credentials in the file are checked the same way in both modes; credentials a file keeps online are not fetched, and the result says so.
            </p>

            {#if networkMode !== 'standard'}
              <Button class="mt-auto self-start" onclick={() => handleNetworkModeChange('standard')} disabled={networkModeChanging} aria-busy={networkModeChanging}>
                {#if networkModeChanging}
                  <span class="flex items-center gap-1.5">
                    <span class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
                    Switching...
                  </span>
                {:else}
                  Switch to Standard
                {/if}
              </Button>
            {/if}
          </div>

          <!-- Enhanced card -->
          <div
            class="relative flex flex-col rounded-lg border-2 p-5 transition-colors
                   {networkMode === 'enhanced'
                     ? 'border-lapis bg-lapis/5 dark:bg-lapis/5'
                     : 'border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'}"
            aria-current={networkMode === 'enhanced' ? 'true' : undefined}
          >
            {#if networkMode === 'enhanced'}
              <span
                class="absolute top-3 right-3 inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium bg-lapis text-white dark:bg-lapis-light dark:text-obsidian border border-lapis/0"
                aria-label="Currently active"
              >
                Active
              </span>
            {/if}

            <h4 class="font-body text-sm font-semibold text-text-light dark:text-quartz mb-1 pr-14">Enhanced</h4>
            <!-- A neutral cue that this mode goes online (W48-17 Q15b). Not
                 amber: amber means "needs review" only (principle 1). -->
            <p class="flex items-center gap-1.5 text-xs text-flint-dark dark:text-flint-light mb-2" data-testid="enhanced-online-cue">
              <svg class="w-3.5 h-3.5 flex-none" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" aria-hidden="true">
                <circle cx="12" cy="12" r="9" />
                <path d="M3 12h18M12 3c2.5 2.7 3.8 5.7 3.8 9s-1.3 6.3-3.8 9c-2.5-2.7-3.8-5.7-3.8-9S9.5 5.7 12 3z" />
              </svg>
              Connects to the internet
            </p>
            <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mb-4">
              Turns on weather lookup for photos with a location, scheduled Watched Locations checks, reverse image search with your own Google key (you confirm each search), and fetching Content Credentials that a file keeps online. Content Credentials are checked the same way in both modes, against a trust list kept on this computer. Neither mode contacts a certificate authority; a certificate status response stored in a credential is checked on this computer.
            </p>

            {#if networkMode !== 'enhanced'}
              <Button variant="primary" class="mt-auto self-start" onclick={() => handleNetworkModeChange('enhanced')} disabled={networkModeChanging} aria-busy={networkModeChanging}>
                {#if networkModeChanging}
                  <span class="flex items-center gap-1.5">
                    <span class="w-3 h-3 border-2 border-white border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
                    Switching...
                  </span>
                {:else}
                  Switch to Enhanced
                {/if}
              </Button>
            {/if}
          </div>
        </div>

        <!-- Current mode note -->
        <p
          class="text-xs px-3 py-2 rounded border inline-flex items-center gap-1.5 text-text-light dark:text-quartz border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40"
          aria-live="polite"
        >
          <span class="font-medium">Current mode:</span>
          {networkMode === 'standard' ? 'Standard' : 'Enhanced'}
        </p>

        {#if V1_SHOW_WATCHED_LOCATIONS}
          <p class="mt-4 text-xs muted-help leading-relaxed" data-testid="settings-watched-locations">
            {WATCHED_LOCATIONS_SETTINGS}
          </p>
        {/if}

        {#if networkModeFeedback !== null}
          <p
            class="mt-3 text-sm px-3 py-2 rounded border
                   {networkModeFeedback.ok
                     ? 'text-text-light dark:text-quartz border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'
                     : 'text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/20 bg-cinnabar/5'}"
            role="status"
            aria-live="polite"
          >
            {networkModeFeedback.message}
          </p>
        {/if}

        <fieldset class="mt-6 pt-5 border-t border-border-light dark:border-border-dark">
          <legend class="text-sm font-semibold text-text-light dark:text-quartz mb-1">Signing timestamps in Standard mode</legend>
          <p class="text-xs muted-help mb-3">
            A trusted timestamp records when a file was signed. In Enhanced mode signatures always get one.
            In Standard mode Jura Trace asks the first time you sign and remembers your answer here.
          </p>
          <p class="text-xs muted-help mb-3" data-testid="timestamp-limits">
            The request goes to DigiCert unencrypted, as is usual for timestamp services, so anyone
            watching the network can see that this computer signed something, and when, but not what.
            DigiCert's general timestamp service is not on the C2PA list of trusted timestamp services,
            so other C2PA tools may show the time as untrusted.
            <a href="/help/protect#timestamp-limits" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline">About timestamps</a>.
          </p>
          <div class="space-y-2">
            {#each [
                { value: null, label: 'Ask the next time I sign' },
                { value: true, label: 'Use a trusted timestamp (sends a hash of the signature to DigiCert)' },
                { value: false, label: 'Sign without a timestamp (nothing leaves this device; the signature has no trusted time)' },
              ] as opt (String(opt.value))}
              <label class="flex items-start gap-2 text-sm text-text-light dark:text-quartz cursor-pointer">
                <input
                  type="radio"
                  name="signing-timestamp"
                  class="mt-1"
                  checked={signingTimestampAnswer === opt.value}
                  disabled={signingTimestampSaving}
                  onchange={() => void handleSigningTimestampChange(opt.value)}
                />
                <span>{opt.label}</span>
              </label>
            {/each}
          </div>
          {#if signingTimestampFeedback !== null}
            <p
              class="mt-2 text-xs {signingTimestampFeedback.ok ? 'text-text-light dark:text-quartz' : 'text-cinnabar-dark dark:text-cinnabar-light'}"
              role="status"
              aria-live="polite"
            >
              {signingTimestampFeedback.message}
            </p>
          {/if}
        </fieldset>
      </Card>

      <!-- Network activity (W48-17 P14): every connection the app made. -->
      <NetworkActivityCard />

      <!-- Reverse image search (B3): bring your own Google Cloud Vision key.
           Shown to every tier; the key is entered in either network mode, and
           searching itself needs Enhanced mode (Network access, above). -->
      <RisKeySettings {networkMode} />

      <!-- API Key Management. Shown to every tier from v1.2.0: the REST API and
           the jura CLI are free in Community (decided 23 September 2026). Hidden
           until then, which also hid that keys made here never authenticated
           (they were hashed with their jt_ prefix; fixed in api::auth::new_key). -->
      {#if V1_SHOW_API_KEYS}
      <Card
        aria-labelledby="api-keys-heading"
      >
        <div class="flex items-center gap-1.5 mb-1">
          <h3 id="api-keys-heading" class="font-heading text-xl text-text-light dark:text-quartz">API keys</h3>
          <ContextualHelpLink href="/help/settings#api-keys" label="Learn about API key management" />
        </div>
        <p class="text-xs muted-help mb-4">
          Keys let scripts and other programs on this computer, such as the <code>jura</code> command-line tool, run the same checks as this app. Each key is shown once, when you create it.
        </p>
        <p class="text-xs muted-help mb-4">
          The <code>jura</code> and <code>jura-trace-api</code> programs are installed beside the app.
          <a
            href="/help/settings#api-keys"
            class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >Help</a> says where they are and how to run a first check.
        </p>

        <!-- Keyless local access (v1.3.0). Off by default. -->
        <div class="mb-5 flex items-start justify-between gap-4 p-4 rounded-lg border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40" data-testid="api-keyless">
          <div class="min-w-0 flex-1">
            <label for="api-keyless-toggle" class="block text-[13px] font-medium text-text-light dark:text-quartz">
              Let programs on this computer use the API without a key
            </label>
            <p id="api-keyless-hint" class="text-xs muted-help mt-1 leading-relaxed">
              Off unless you turn it on. When it is on, any program on this computer, and anyone else who has an account on this computer, can check files through Jura Trace without a key. Those checks are not saved to History. Signing, keys, settings and History still need a key, and web pages are refused either way.
            </p>
          </div>
          <label class="relative inline-flex items-center cursor-pointer shrink-0 mt-1">
            <input
              id="api-keyless-toggle"
              type="checkbox"
              class="sr-only peer"
              checked={apiKeylessLocal}
              disabled={apiKeylessChanging}
              onchange={handleApiKeylessToggle}
              aria-describedby="api-keyless-hint"
            />
            <span
              class="w-11 h-6 bg-gray-300 dark:bg-flint/40 rounded-full peer peer-checked:bg-lapis dark:peer-checked:bg-lapis-light
                     peer-focus-visible:ring-2 peer-focus-visible:ring-lapis peer-focus-visible:ring-offset-2
                     dark:peer-focus-visible:ring-offset-graphite
                     peer-disabled:opacity-50 peer-disabled:cursor-not-allowed
                     after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:rounded-full
                     after:h-5 after:w-5 after:transition-transform peer-checked:after:translate-x-5"
              aria-hidden="true"
            ></span>
          </label>
        </div>
        {#if apiKeylessFeedback !== null}
          <p
            class="-mt-3 mb-5 text-sm px-3 py-2 rounded border
                   {apiKeylessFeedback.ok
                     ? 'text-text-light dark:text-quartz border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'
                     : 'text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/20 bg-cinnabar/5'}"
            role="status"
            aria-live="polite"
            data-testid="api-keyless-feedback"
          >
            {apiKeylessFeedback.message}
          </p>
        {/if}

          <!-- Newly created key banner (shown once, dismissed by user) -->
          {#if newlyCreatedKey}
            <div
              class="mb-4 p-4 rounded-lg border border-lapis/30 bg-lapis/5"
              role="alert"
              aria-live="polite"
            >
              <p class="text-sm font-medium text-text-light dark:text-quartz mb-2">
                API key created. Copy it now. It will not be shown again.
              </p>
              <div class="flex items-center gap-2 mb-3">
                <code class="flex-1 px-3 py-2 rounded bg-white dark:bg-obsidian border border-border-light dark:border-border-dark text-xs font-mono text-text-light dark:text-quartz break-all select-all">
                  {newlyCreatedKey.key}
                </code>
                <button
                  onclick={handleCopyKey}
                  class="shrink-0 px-3 py-2 text-xs font-medium rounded border border-lapis/50 text-lapis dark:text-lapis-light hover:bg-lapis/10 transition-colors
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                  aria-label="Copy API key to clipboard"
                >
                  Copy
                </button>
              </div>
              <p class="text-xs text-text-light dark:text-quartz mb-3" data-testid="api-key-next-step">
                <strong>Next step:</strong> to use this key with the <code>jura</code> command, run
                <code>jura auth set-key -</code> in a terminal and paste the key when asked. If the
                terminal says <code>jura</code> is not found,
                <a
                  href="/help/settings#cli-commands"
                  class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                >Help</a> gives the full command for your system.
                If you lose the key, make a new one and revoke this one.
              </p>
              <div class="flex items-center justify-between text-xs text-flint-dark dark:text-flint-light">
                <span>Name: <strong>{newlyCreatedKey.name}</strong> &middot; Rate limit: {newlyCreatedKey.rateLimit} requests per minute</span>
                <button
                  onclick={handleDismissNewKey}
                  class="text-xs text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                >
                  Dismiss
                </button>
              </div>
            </div>
          {/if}

          <!-- Create new key form -->
          <div class="mb-5 p-4 rounded-lg border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40">
            <h4 class="font-body text-sm font-semibold text-text-light dark:text-quartz mb-3">Create new key</h4>
            <div class="flex flex-col sm:flex-row gap-3">
              <div class="flex-1">
                <label for="api-key-name" class="sr-only">Key name</label>
                <input
                  id="api-key-name"
                  type="text"
                  bind:value={newKeyName}
                  placeholder="Key name (e.g. CI pipeline)"
                  maxlength="100"
                  class="w-full px-3 py-2 rounded border border-flint bg-white dark:bg-obsidian text-text-light dark:text-quartz text-sm
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:border-transparent transition-colors"
                />
              </div>
              <div class="w-28">
                <label for="api-key-rate" class="sr-only">Rate limit per minute</label>
                <input
                  id="api-key-rate"
                  type="number"
                  bind:value={newKeyRateLimit}
                  min="1"
                  max="10000"
                  class="w-full px-3 py-2 rounded border border-flint bg-white dark:bg-obsidian text-text-light dark:text-quartz text-sm
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:border-transparent transition-colors"
                  aria-label="Rate limit per minute"
                  title="Requests per minute"
                />
              </div>
              <Button variant="primary" class="shrink-0" onclick={handleCreateKey} disabled={creatingKey || !newKeyName.trim()}>
                {#if creatingKey}
                  <span class="inline-flex items-center gap-1.5">
                    <span class="w-3 h-3 border-2 border-white border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
                    Creating...
                  </span>
                {:else}
                  Create key
                {/if}
              </Button>
            </div>
            <p class="mt-2 text-xs text-flint-dark dark:text-flint-light">
              Up to {newKeyRateLimit} requests a minute.
            </p>
          </div>

          <!-- Feedback banner -->
          {#if apiKeyFeedback}
            <p
              class="mb-4 text-sm px-3 py-2 rounded border
                     {apiKeyFeedback.ok
                       ? 'text-text-light dark:text-quartz border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'
                       : 'text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/20 bg-cinnabar/5'}"
              role="status"
              aria-live="polite"
            >
              {apiKeyFeedback.message}
            </p>
          {/if}

          <!-- Key list -->
          {#if apiKeysLoading}
            <div class="flex items-center gap-2 text-sm text-flint-dark dark:text-flint-light py-4">
              <span class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
              Loading keys...
            </div>
          {:else}
            {#if activeKeyCount === 0}
              <p class="text-sm text-flint-dark dark:text-flint-light py-4" data-testid="api-keys-empty">
                No active API keys. Create one above to get started.
              </p>
            {/if}
            {#if apiKeys.length > 0}
            <div class="overflow-x-auto">
              <table class="w-full text-sm" aria-label="API keys">
                <thead>
                  <tr class="border-b border-border-light dark:border-border-dark text-left">
                    <th class="py-2 pr-4 font-medium text-flint-dark dark:text-flint-light">Name</th>
                    <th class="py-2 pr-4 font-medium text-flint-dark dark:text-flint-light">Key ID</th>
                    <th class="py-2 pr-4 font-medium text-flint-dark dark:text-flint-light">Rate Limit</th>
                    <th class="py-2 pr-4 font-medium text-flint-dark dark:text-flint-light">Status</th>
                    <th class="py-2 pr-4 font-medium text-flint-dark dark:text-flint-light">Created</th>
                    <th class="py-2 font-medium text-flint-dark dark:text-flint-light"><span class="sr-only">Actions</span></th>
                  </tr>
                </thead>
                <tbody>
                  {#each apiKeys as key (key.keyId)}
                    <tr class="border-b border-border-light/50 dark:border-border-dark/50">
                      <td class="py-2.5 pr-4 text-text-light dark:text-quartz">{key.name}</td>
                      <td class="py-2.5 pr-4">
                        <code class="text-xs muted-help">{key.keyId.slice(0, 8)}...</code>
                      </td>
                      <td class="py-2.5 pr-4 text-flint-dark dark:text-flint-light">{key.rateLimit} requests per minute</td>
                      <td class="py-2.5 pr-4">
                        {#if key.revoked}
                          <Badge>Revoked</Badge>
                        {:else}
                          <Badge tone="info">Active</Badge>
                        {/if}
                      </td>
                      <td class="py-2.5 pr-4 text-xs text-flint-dark dark:text-flint-light">
                        {new Date(key.createdAt).toLocaleDateString()}
                      </td>
                      <td class="py-2.5 text-right">
                        {#if !key.revoked}
                          {#if pendingRevokeId === key.keyId}
                            <span class="inline-flex items-center gap-2">
                              <button
                                onclick={handleConfirmRevoke}
                                class="text-xs font-medium text-cinnabar-dark hover:text-cinnabar-dark dark:text-cinnabar-light transition-colors
                                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar rounded"
                              >
                                Revoke: scripts using this key will stop working
                              </button>
                              <button
                                onclick={handleCancelRevoke}
                                class="text-xs text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors
                                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                              >
                                Cancel
                              </button>
                            </span>
                          {:else}
                            <button
                              onclick={() => handleRequestRevoke(key.keyId)}
                              class="text-xs font-medium text-cinnabar-dark dark:text-cinnabar-light underline underline-offset-2 hover:no-underline
                                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar rounded"
                            >
                              Revoke
                            </button>
                          {/if}
                        {/if}
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
            <p class="mt-3 text-xs text-flint-dark dark:text-flint-light">
              {activeKeyCount} active key{activeKeyCount === 1 ? '' : 's'} &middot; {apiKeys.length} total
            </p>
            {/if}
          {/if}
      </Card>
      {/if}

    </section>

    <section id="data-and-backups" class="scroll-mt-24 space-y-6" aria-labelledby="group-data-and-backups-heading">
      <h2 id="group-data-and-backups-heading" class="font-heading text-2xl text-text-light dark:text-quartz">Data and backups</h2>

      <!-- Database location -->
      <Card
        aria-labelledby="db-location-heading"
      >
        <div class="flex items-center gap-1.5 mb-1">
          <h3 id="db-location-heading" class="font-heading text-xl text-text-light dark:text-quartz">Database location</h3>
          <ContextualHelpLink href="/help/settings#database" label="Learn about database storage and location settings" />
        </div>
        <p class="text-xs muted-help mb-4">
          Where Jura Trace keeps your library, fingerprints and past checks. Move it if your organisation needs the data on a managed drive.
        </p>

        <div>
          <label for="db-path" class="block text-[13px] font-medium text-text-light dark:text-quartz mb-1">
            Current database file
          </label>
          <div class="flex gap-2 max-w-xl">
            <input
              id="db-path"
              type="text"
              value={currentDbPath || 'Loading…'}
              readonly
              class="flex-1 px-3 py-2 rounded border border-flint bg-white dark:bg-obsidian text-text-light dark:text-quartz text-sm font-mono
                     cursor-not-allowed opacity-70"
              aria-readonly="true"
              aria-describedby="db-path-hint"
            />
            <Button class="shrink-0" onclick={handleChangeDbLocation} disabled={dbPathChanging || !isTauri()} aria-busy={dbPathChanging}>
              {#if dbPathChanging}
                <span class="flex items-center gap-1.5">
                  <span
                    class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin"
                    aria-hidden="true"
                  ></span>
                  Moving…
                </span>
              {:else}
                Change location…
              {/if}
            </Button>
          </div>

          <p id="db-path-hint" class="text-xs muted-help mt-1">
            Jura Trace copies the database to the new place and checks the copy. The old file is not deleted.
          </p>

          {#if dbPathFeedback !== null}
            <p
              class="mt-3 text-sm px-3 py-2 rounded border
                     {dbPathFeedback.ok
                       ? 'text-text-light dark:text-quartz border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'
                       : 'text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/20 bg-cinnabar/5'}"
              role="status"
              aria-live="polite"
            >
              {dbPathFeedback.message}
            </p>
          {/if}
        </div>
      </Card>

      <!-- Data management (JTV-130) -->
      <Card
        aria-labelledby="data-mgmt-heading"
      >
        <div class="flex items-center gap-1.5 mb-1">
          <h3 id="data-mgmt-heading" class="font-heading text-xl text-text-light dark:text-quartz">Data management</h3>
        </div>
        <p class="text-xs muted-help mb-5">
          Back up or restore everything Jura Trace stores: your library, fingerprints, activity log and past checks.
        </p>

        <!-- Backup -->
        <div class="mb-6">
          <h4 class="font-body text-sm font-semibold text-text-light dark:text-quartz mb-1">Backup</h4>
          <p class="text-xs muted-help mb-2">
            Save a copy of the database to a folder you choose. A small file saved beside it lets Jura Trace check the copy later.
          </p>
          <Button onclick={handleBackupDatabase} disabled={backupBusy || !isTauri()} aria-busy={backupBusy}>
            {#if backupBusy}
              <span class="flex items-center gap-1.5">
                <span class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
                Writing snapshot…
              </span>
            {:else}
              Create snapshot…
            {/if}
          </Button>
          {#if backupSuccess !== null}
            <div
              class="mt-3 text-sm px-3 py-2 rounded border text-text-light dark:text-quartz border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40"
              role="status"
              aria-live="polite"
            >
              <p class="font-medium mb-1">Snapshot written.</p>
              <dl class="grid grid-cols-[max-content_1fr] gap-x-3 gap-y-1 text-xs">
                <dt class="muted-help">File</dt>
                <dd class="break-all font-mono select-all">{backupSuccess.snapshotPath}</dd>
                <dt class="muted-help">Manifest</dt>
                <dd class="break-all font-mono select-all">{backupSuccess.manifestPath}</dd>
                <dt class="muted-help">Schema</dt>
                <dd>v{backupSuccess.schemaVersion}</dd>
                <dt class="muted-help">SHA-256</dt>
                <dd class="flex items-start gap-2 min-w-0">
                  <code class="break-all font-mono text-xs select-all flex-1">{backupSuccess.sha256}</code>
                  <button
                    type="button"
                    onclick={() => backupSuccess && copyToClipboard(backupSuccess.sha256)}
                    class="shrink-0 px-2 py-0.5 text-xs rounded border border-border-light dark:border-border-dark text-lapis dark:text-lapis-light hover:bg-lapis/10
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                    aria-label="Copy SHA-256 to clipboard"
                  >Copy</button>
                </dd>
              </dl>
            </div>
          {/if}
          {#if backupError !== null}
            <p
              class="mt-3 text-sm px-3 py-2 rounded border text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/20 bg-cinnabar/5"
              role="status"
              aria-live="polite"
            >
              Backup failed: {backupError}
            </p>
          {/if}
        </div>

        <!-- Restore -->
        <div class="mb-6 pt-5 border-t border-border-light dark:border-border-dark">
          <h4 class="font-body text-sm font-semibold text-text-light dark:text-quartz mb-1">Restore</h4>
          <p class="text-xs muted-help mb-2">
            Replace everything in Jura Trace with a saved backup. Jura Trace checks the backup first. This cannot be undone, so back up first.
          </p>
          <button
            onclick={handleRestorePreflight}
            disabled={restoreBusy || !isTauri()}
            class="px-4 py-2.5 min-h-[44px] rounded border text-sm font-medium transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
                   {restoreBusy || !isTauri()
                     ? 'border-graphite-light text-flint-dark dark:text-flint-light cursor-not-allowed opacity-50'
                     : 'border-cinnabar-dark/60 text-cinnabar-dark dark:border-cinnabar-light/60 dark:text-cinnabar-light hover:bg-cinnabar/10 dark:hover:bg-cinnabar/15'}"
            aria-busy={restoreBusy}
          >
            {#if restoreBusy}
              <span class="flex items-center gap-1.5">
                <span class="w-3 h-3 border-2 border-cinnabar border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
                Working…
              </span>
            {:else}
              Restore from snapshot…
            {/if}
          </button>
          {#if restoreFeedback !== null}
            <p
              class="mt-3 text-sm px-3 py-2 rounded border
                     {restoreFeedback.ok
                       ? 'text-text-light dark:text-quartz border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'
                       : 'text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/20 bg-cinnabar/5'}"
              role="status"
              aria-live="polite"
            >
              {restoreFeedback.message}
            </p>
          {/if}
        </div>

        <!-- Import CSV catalogue -->
        <div class="pt-5 border-t border-border-light dark:border-border-dark">
          <h4 class="font-body text-sm font-semibold text-text-light dark:text-quartz mb-1">Import from a CSV file</h4>
          <p class="text-xs muted-help mb-2">
            Add many files to the library from a CSV file. The CSV must have a <code class="font-mono text-xs">file_path</code> column. Files already in the library are skipped and counted.
          </p>
          <Button onclick={handleImportCsv} disabled={csvImportBusy || !isTauri()} aria-busy={csvImportBusy}>
            {#if csvImportBusy}
              <span class="flex items-center gap-1.5">
                <span class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
                Importing…
              </span>
            {:else}
              Import from CSV…
            {/if}
          </Button>
          {#if csvImportResult !== null}
            <div
              class="mt-3 text-sm px-3 py-2 rounded border text-text-light dark:text-quartz border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40"
              role="status"
              aria-live="polite"
            >
              <p>
                {csvImportResult.imported} imported,
                {csvImportResult.skippedDuplicates} skipped (already in library),
                {csvImportResult.failed} failed.
              </p>
              {#if csvImportResult.errors.length > 0}
                <details class="mt-2">
                  <summary class="cursor-pointer text-xs text-flint-dark dark:text-flint-light">
                    Show {csvImportResult.errors.length} row error{csvImportResult.errors.length === 1 ? '' : 's'}
                  </summary>
                  <ul class="mt-1 text-xs text-cinnabar-dark dark:text-cinnabar-light list-disc list-inside space-y-0.5">
                    {#each csvImportResult.errors as err}
                      <li>{err}</li>
                    {/each}
                  </ul>
                </details>
              {/if}
            </div>
          {/if}
          {#if csvImportError !== null}
            <p
              class="mt-3 text-sm px-3 py-2 rounded border text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/20 bg-cinnabar/5"
              role="status"
              aria-live="polite"
            >
              Import failed: {csvImportError}
            </p>
          {/if}
        </div>
      </Card>

      <!-- Danger Zone — JTV-204.
           Destructive operations live here, visually separated by a cinnabar
           border rule. Each action confirms with a typed phrase before firing.
           Audit log is preserved across the wipe so the wipe itself is traceable. -->
      <section
        id="danger-zone"
        class="scroll-mt-24 rounded-lg border border-cinnabar/40 bg-cinnabar/5 dark:bg-cinnabar/5 p-6"
        aria-labelledby="danger-zone-heading"
      >
        <h3
          id="danger-zone-heading"
          class="font-heading text-xl text-cinnabar-dark dark:text-cinnabar-light mb-1"
        >
          Delete data
        </h3>
        <p class="text-xs text-flint-dark dark:text-flint-light mb-5 max-w-2xl">
          This cannot be undone. You will be asked to type a phrase first.
        </p>

        <div class="flex flex-col gap-3 max-w-2xl">
          <div class="flex flex-col sm:flex-row sm:items-start sm:justify-between gap-3 p-4 rounded border border-cinnabar/30 bg-white dark:bg-graphite">
            <div class="flex-1 min-w-0">
              <h4 class="font-body text-sm font-semibold text-text-light dark:text-quartz mb-1">Clear library</h4>
              <p class="text-xs muted-help leading-relaxed">
                Removes every file record, fingerprint, past check and note from this computer, and clears the Network activity list. Watched Locations, API keys, signing settings and the activity log are kept.
              </p>
            </div>
            <Button variant="danger" onclick={openClearLibraryModal} class="self-start sm:self-center whitespace-nowrap">
              Clear library
            </Button>
          </div>
        </div>

        {#if clearLibraryFeedback !== null}
          <p
            class="mt-4 text-sm px-3 py-2 rounded border max-w-2xl
                   {clearLibraryFeedback.ok
                     ? 'text-text-light dark:text-quartz border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40'
                     : 'text-cinnabar-dark dark:text-cinnabar-light border-cinnabar/20 bg-cinnabar/5'}"
            role="status"
            aria-live="polite"
          >
            {clearLibraryFeedback.message}
          </p>
        {/if}
      </section>
    </section>

    <section id="about" class="scroll-mt-24 space-y-6" aria-labelledby="group-about-heading">
      <h2 id="group-about-heading" class="font-heading text-2xl text-text-light dark:text-quartz">About</h2>

      <!-- About -->
      <Card
        aria-labelledby="about-heading"
      >
        <h3 id="about-heading" class="font-heading text-xl text-text-light dark:text-quartz mb-4">Version and updates</h3>
        <dl class="grid grid-cols-[max-content_1fr] gap-x-8 gap-y-2 text-sm max-w-md">
          <dt class="muted-help">Version</dt>
          <dd class="text-text-light dark:text-quartz">{appVersion}</dd>
          <dt class="muted-help">Licence</dt>
          <dd class="text-text-light dark:text-quartz">AGPL-3.0-or-later</dd>
          <dt class="muted-help">Developer</dt>
          <dd class="text-text-light dark:text-quartz">
            <a
              href="https://juralabs.org"
              target="_blank"
              rel="noopener noreferrer"
              class="text-lapis dark:text-lapis-light hover:text-lapis-dark dark:hover:text-lapis-light underline underline-offset-2 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
            >Jura Labs CIC<span class="sr-only"> (opens in new tab)</span></a>
          </dd>
        </dl>

        <!-- Software updates -->
        <div class="mt-6">
          <div class="flex items-center gap-4 flex-wrap">
            <Button onclick={checkForUpdate} disabled={updateStatus.state === 'checking' || updateStatus.state === 'downloading' || updateStatus.state === 'installing'} aria-busy={updateStatus.state === 'checking' || updateStatus.state === 'downloading'}>
              {#if updateStatus.state === 'checking'}
                <span class="flex items-center gap-1.5">
                  <span
                    class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin"
                    aria-hidden="true"
                  ></span>
                  Checking for updates...
                </span>
              {:else if updateStatus.state === 'downloading'}
                <span class="flex items-center gap-1.5">
                  <span
                    class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin"
                    aria-hidden="true"
                  ></span>
                  Downloading update...
                </span>
              {:else if updateStatus.state === 'installing'}
                <span class="flex items-center gap-1.5">
                  <span
                    class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin"
                    aria-hidden="true"
                  ></span>
                  Installing, restarting shortly...
                </span>
              {:else}
                Check for updates
              {/if}
            </Button>

            <!-- Inline status feedback -->
            {#if updateStatus.state === 'up-to-date'}
              <p
                class="text-sm text-text-light dark:text-quartz"
                role="status"
                aria-live="polite"
              >
                Jura Trace is up to date.
              </p>
            {:else if updateStatus.state === 'available'}
              <p
                class="text-sm text-lapis dark:text-lapis-light"
                role="status"
                aria-live="polite"
              >
                Version {updateStatus.version} is available, downloading...
              </p>
            {:else if updateStatus.state === 'error'}
              <p
                class="text-sm text-cinnabar-dark dark:text-cinnabar-light"
                role="alert"
                aria-live="assertive"
              >
                {updateStatus.message}
              </p>
            {/if}
          </div>

          <p class="text-xs muted-help mt-2">
            Updates are downloaded and applied locally. No telemetry is sent.
          </p>
        </div>
      </Card>

      <!-- Newsletter and donation (DES-041): their own card in the About
           group, away from the technical settings. -->
      <Card
        aria-labelledby="about-support-heading"
      >
        <h3 id="about-support-heading" class="font-heading text-xl text-text-light dark:text-quartz mb-4">Newsletter and support</h3>

        <!-- Newsletter (W38-3). Opens juralabs.org in the default browser; the
             app never handles an email address. Not gated on network mode:
             opening a page in the user's browser is a user action outside the
             app. See $lib/newsletter.ts. -->
        <div>
          <h4 class="font-body text-sm font-semibold text-text-light dark:text-quartz mb-2">{NEWSLETTER_HEADING}</h4>
          <p class="text-xs muted-help mb-4 max-w-2xl leading-relaxed">
            {NEWSLETTER_BODY}
          </p>
          <Button onclick={() => openNewsletterSignup()}>
            {NEWSLETTER_BUTTON_LABEL}
            <span class="sr-only">(opens in your browser)</span>
          </Button>
        </div>

        <!-- Support development -->
        <div class="mt-6">
          <h4 class="font-body text-sm font-semibold text-text-light dark:text-quartz mb-2">Support development</h4>
          <p class="text-xs muted-help mb-4 max-w-2xl leading-relaxed">
            {DONATE_BODY_SETTINGS}
          </p>
          <a
            href={DONATE_URL}
            target="_blank"
            rel="noopener noreferrer"
            class="inline-flex items-center gap-1.5 px-5 py-2.5 min-h-[44px] rounded border text-sm font-medium transition-colors
                   border-lapis/60 text-lapis dark:text-lapis-light hover:bg-lapis/10 hover:border-lapis
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
          >
            {DONATE_BUTTON_LABEL}
            <span class="sr-only">(opens in new tab)</span>
          </a>
        </div>
      </Card>
    </section>
  </div>
</div>

  <!-- Restore confirmation modal (JTV-130) -->
  {#if pendingRestore !== null}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="restore-modal-heading"
    >
      <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark max-w-lg w-full p-6 raised-panel dark:shadow-none">
        <h2 id="restore-modal-heading" class="font-heading text-xl text-text-light dark:text-quartz mb-3">
          Replace database with snapshot?
        </h2>
        <p class="text-sm text-text-light dark:text-quartz mb-3">
          The current database will be replaced with the snapshot you selected. <strong>This cannot be undone.</strong>
        </p>
        <dl class="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-1 text-xs mb-4">
          <dt class="muted-help">Snapshot path</dt>
          <dd class="text-text-light dark:text-quartz break-all font-mono">{pendingRestore.path}</dd>
          <dt class="muted-help">Asset count</dt>
          <dd class="text-text-light dark:text-quartz">{pendingRestore.preflight.assetCount}</dd>
          <dt class="muted-help">Schema version</dt>
          <dd class="text-text-light dark:text-quartz">v{pendingRestore.preflight.snapshotSchemaVersion}{pendingRestore.preflight.snapshotSchemaVersion !== pendingRestore.preflight.currentSchemaVersion ? ` → v${pendingRestore.preflight.currentSchemaVersion} (forward migration on open)` : ''}</dd>
          <dt class="muted-help">Activity log</dt>
          <dd class="text-text-light dark:text-quartz">{pendingRestore.preflight.auditChainValid ? 'Intact' : 'Changed or damaged. Jura Trace will not restore this backup.'}</dd>
        </dl>
        <p class="text-xs muted-help mb-3">
          The application will reload after the restore completes.
        </p>
        <!-- P1-2: Offer to back up the current database first.
             Niamh Gallagher persona flagged the destructive replace
             without an undo path. -->
        {#if !backupSuccess}
          <p class="text-xs muted-help mb-5">
            <button
              type="button"
              onclick={handleBackupDatabase}
              disabled={backupBusy || restoreBusy}
              class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:text-obsidian dark:hover:text-quartz
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded
                     {backupBusy || restoreBusy ? 'opacity-50 cursor-not-allowed' : ''}"
            >
              {backupBusy ? 'Writing snapshot of current database…' : 'Back up the current database first →'}
            </button>
          </p>
        {:else}
          <p class="text-xs text-text-light dark:text-quartz mb-5">
            Current database backed up to <span class="font-mono break-all select-all">{backupSuccess.snapshotPath}</span>.
          </p>
        {/if}
        <div class="flex gap-3 justify-end">
          <Button onclick={handleRestoreCancel} disabled={restoreBusy}>
            Cancel
          </Button>
          <Button variant="danger" onclick={handleRestoreConfirmed} disabled={restoreBusy || !pendingRestore.preflight.auditChainValid} aria-busy={restoreBusy}>
            {#if restoreBusy}
              Restoring…
            {:else}
              Restore: I understand this will replace all current data
            {/if}
          </Button>
        </div>
      </div>
    </div>
  {/if}


<!-- Clear library confirmation modal (JTV-204). Renders outside the
     main settings wrapper so it overlays everything. role="alertdialog" plus
     aria-modal communicates the modal nature to screen readers. -->
{#if clearLibraryModalOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- Backdrop onclick is a redundant pointer convenience; Escape (via focusTrap) and the Cancel button are the keyboard paths. -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-obsidian/70 backdrop-blur-sm px-4"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="clear-library-modal-heading"
    aria-describedby="clear-library-modal-body"
    tabindex="-1"
    use:focusTrap={{ onEscape: closeClearLibraryModal }}
    onclick={closeClearLibraryModal}
  >
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <!-- stopPropagation prevents the backdrop dismiss from firing when clicking inside the card; Escape is the keyboard close path. -->
    <div
      class="bg-white dark:bg-graphite rounded-lg border border-cinnabar/40 max-w-lg w-full p-6 raised-panel"
      onclick={(e) => e.stopPropagation()}
      role="document"
    >
      <h3
        id="clear-library-modal-heading"
        class="font-heading text-xl text-cinnabar-dark dark:text-cinnabar-light mb-2"
      >
        Clear the asset library?
      </h3>
      <div id="clear-library-modal-body" class="text-sm text-flint-dark dark:text-flint-light leading-relaxed mb-4 space-y-2">
        <p>
          Every file record, fingerprint, past check and note will be removed from this computer, and the Network activity list will be cleared.
        </p>
        <p>
          {#if !backupSuccess}
            <button
              type="button"
              onclick={handleBackupDatabase}
              disabled={backupBusy || clearLibraryRunning}
              class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:text-obsidian dark:hover:text-quartz
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded
                     {backupBusy || clearLibraryRunning ? 'opacity-50 cursor-not-allowed' : ''}"
            >
              {backupBusy ? 'Writing a backup of the current database…' : 'Back up first'}
            </button>
          {:else}
            <span class="text-text-light dark:text-quartz">
              Current database backed up to <span class="font-mono break-all select-all">{backupSuccess.snapshotPath}</span>.
            </span>
          {/if}
          {#if backupError !== null && !backupSuccess}
            <span class="block mt-1 text-cinnabar-dark dark:text-cinnabar-light" role="alert">
              Backup failed: {backupError}
            </span>
          {/if}
        </p>
        <p>
          The activity log is kept, so this clear is recorded. Watched Locations, API keys and signing settings are not affected.
        </p>
        <p>
          This cannot be undone. Type <span class="font-mono text-text-light dark:text-quartz bg-cinnabar/10 px-1.5 py-0.5 rounded">{CLEAR_LIBRARY_PHRASE}</span> below to confirm.
        </p>
      </div>

      <label
        for="clear-library-confirm-input"
        class="block text-[13px] font-medium text-text-light dark:text-quartz mb-1"
      >
        Type the phrase to enable the button
      </label>
      <input
        id="clear-library-confirm-input"
        type="text"
        bind:value={clearLibraryConfirmText}
        autocomplete="off"
        autocapitalize="off"
        autocorrect="off"
        spellcheck="false"
        disabled={clearLibraryRunning}
        class="w-full px-3 py-2 text-sm font-mono rounded border border-flint bg-white dark:bg-obsidian
               text-text-light dark:text-quartz
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar focus-visible:border-cinnabar
               disabled:opacity-50"
      />

      <div class="flex flex-col sm:flex-row gap-2 justify-end mt-5">
        <Button onclick={closeClearLibraryModal} disabled={clearLibraryRunning}>
          Cancel
        </Button>
        <Button variant="danger" onclick={handleClearLibrary} disabled={!clearLibraryConfirmReady || clearLibraryRunning} aria-busy={clearLibraryRunning}>
          {#if clearLibraryRunning}
            <span class="flex items-center gap-1.5">
              <span class="w-3 h-3 border-2 border-current border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
              Clearing...
            </span>
          {:else}
            Clear library permanently
          {/if}
        </Button>
      </div>
    </div>
  </div>
{/if}
