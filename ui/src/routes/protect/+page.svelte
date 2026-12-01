<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { goto } from '$app/navigation';
  import HowMadeFields from '$lib/components/HowMadeFields.svelte';
  import { sourceSummary, toHowMade, usesAi, type SourceKind } from '$lib/howMade';
  import { getFilteredAssets, deleteAsset, importFiles, openFileDialog, signAsset, checkMetadataBeforeSign, embedWatermark, getVideoMetadata, getAudioMetadata, getVideoFrames, getSigningMode, getSigningDisclosure, getSigningTimestampChoice, setSigningTimestampChoice, findCatalogueMatches, parseAppError, type SignAction, type SigningDisclosure } from '$lib/api';
  import { V1_SHOW_CONFORMANT_SIGNING, V1_SHOW_WATERMARK } from '$lib/featureFlags';
  import { focusTrap } from '$lib/actions/focusTrap';

  // ── Tauri event listener types ────────────────────────────────────
  interface ImportProgressEvent {
    done: number;
    total: number;
    path: string;
  }

  interface FingerprintProgressEvent {
    assetId: string;
    done: number;
    total: number;
    ok: boolean;
    error: string | null;
  }

  interface FingerprintBatchCompleteEvent {
    total: number;
    failed: number;
  }
  import { setVerifyHandoff } from '$lib/stores/verifyHandoff';
  import ContextualHelpLink from '$lib/components/ContextualHelpLink.svelte';
  import { createBlobTracker, triggerDownload, escapeCsvField } from '$lib/blob';
  import {
    type Asset,
    type ContentType,
    type ImageMetadata,
    type VideoMetadataResult,
    type AudioMetadataResult,
    type VideoFramesResult,
    type MetadataSigningWarning,
    type SigningMode,
    type WatermarkEmbedResult,
    type CatalogueMatch,
    parseMetadata,
    formatFileSize,
    CONTENT_TYPE_LABELS,
  } from '$lib/types';

  const blobs = createBlobTracker();

  // ── Tauri event subscriptions (protect:* events) ──────────────────
  // Guard: all three listeners no-op in browser/mock mode (no Tauri).
  // The listeners are attached once on mount and torn down on destroy
  // alongside the drag-drop unlisten.
  async function setupProtectEventListeners() {
    if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) {
      return;
    }
    try {
      const { listen } = await import('@tauri-apps/api/event');

      _unlistenImportProgress = await listen<ImportProgressEvent>(
        'protect:import-progress',
        (event) => {
          importProgressDone  = event.payload.done;
          importProgressTotal = event.payload.total;
          currentImportFile   = event.payload.path.split('/').pop() ?? event.payload.path.split('\\').pop() ?? event.payload.path;
        },
      );

      _unlistenFingerprintProgress = await listen<FingerprintProgressEvent>(
        'protect:fingerprint-progress',
        (event) => {
          const { assetId, ok } = event.payload;
          if (ok) {
            // Asset is now fingerprinted: remove from pending/failed,
            // flip the flag on the local asset list so the chip disappears.
            const nextPending = new Set(fingerprintPending);
            nextPending.delete(assetId);
            fingerprintPending = nextPending;
            assets = assets.map(a =>
              a.assetId === assetId ? { ...a, fingerprinted: true } : a,
            );
            if (selectedAsset?.assetId === assetId) {
              selectedAsset = { ...selectedAsset, fingerprinted: true };
            }
          } else {
            // Fingerprinting failed for this asset.
            const nextPending = new Set(fingerprintPending);
            nextPending.delete(assetId);
            fingerprintPending = nextPending;
            const nextFailed = new Set(fingerprintFailed);
            nextFailed.add(assetId);
            fingerprintFailed = nextFailed;
          }
        },
      );

      _unlistenFingerprintBatchComplete = await listen<FingerprintBatchCompleteEvent>(
        'protect:fingerprint-batch-complete',
        (_event) => {
          // All background fingerprinting is done; any asset still in
          // fingerprintPending that did not receive a progress event
          // should be cleared (defensive clean-up).
          fingerprintPending = new Set();
        },
      );
    } catch {
      // Tauri event API unavailable — silently degrade.
    }
  }

  async function setupTauriProtectDragDrop() {
    try {
      const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow');
      const webview = getCurrentWebviewWindow();
      _unlistenProtectDragDrop = await webview.onDragDropEvent((event) => {
        if (event.payload.type === 'over') {
          dragOver = true;
        } else if (event.payload.type === 'leave') {
          dragOver = false;
        } else if (event.payload.type === 'drop') {
          dragOver = false;
          const paths = event.payload.paths;
          if (paths && paths.length > 0) {
            importingCount = paths.length;
            importProgressDone  = 0;
            importProgressTotal = paths.length;
            currentImportFile   = '';
            error = null;
            importFiles(paths).then((imported) => {
              if (imported.length) {
                assets = [...imported, ...assets];
                // Track which freshly imported assets still need fingerprinting.
                const needFingerprint = imported.filter(a => !a.fingerprinted).map(a => a.assetId);
                if (needFingerprint.length > 0) {
                  const next = new Set(fingerprintPending);
                  for (const id of needFingerprint) next.add(id);
                  fingerprintPending = next;
                }
                // Completion notice (item 3).
                lastImportCount = imported.length;
                showImportNotice = true;
                if (importNoticeTimer) clearTimeout(importNoticeTimer);
                importNoticeTimer = setTimeout(() => { showImportNotice = false; }, 12000);
              }
            }).catch((e) => {
              error = e instanceof Error ? e.message : String(e);
            }).finally(() => {
              importingCount = 0;
              importProgressDone  = 0;
              importProgressTotal = 0;
              currentImportFile   = '';
            });
          }
        }
      });
    } catch {
      // Not in Tauri — browser drag-and-drop handles it
    }
  }

  onMount(() => {
    setupTauriProtectDragDrop();
    setupProtectEventListeners();
  });

  onDestroy(() => {
    blobs.revokeAll();
    _unlistenProtectDragDrop?.();
    _unlistenImportProgress?.();
    _unlistenFingerprintProgress?.();
    _unlistenFingerprintBatchComplete?.();
    if (importNoticeTimer) clearTimeout(importNoticeTimer);
  });

  // ── View layout ──────────────────────────────────────────────────
  let viewLayout = $state<'list' | 'grid'>('list');

  // ── Filter state ───────────────────────────────────────────────────
  let filterContentType = $state<string>('');   // '' = All Types
  let filterStatus     = $state<string>('');   // '' | 'signed' | 'unsigned'
  let searchRaw        = $state('');            // bound to input, debounced below
  let searchDebounced  = $state('');            // used in effect

  // ── Asset list ────────────────────────────────────────────────────
  let assets: Asset[] = $state([]);

  // ── Sort state ────────────────────────────────────────────────────
  type SortKey = 'fileName' | 'fileSize' | 'createdAt';
  let sortKey = $state<SortKey>('createdAt');
  let sortDir = $state<'asc' | 'desc'>('desc');

  // ── Import state ─────────────────────────────────────────────────
  let importingCount = $state(0);   // 0 = not importing; >0 = N files in flight
  let dragOver       = $state(false);
  let error: string | null = $state(null);

  // ── Import progress (protect:import-progress events) ─────────────
  // done/total come from the backend; currentImportFile is the filename
  // displayed under the progress bar. These are reset to 0/'' when
  // importingCount returns to 0.
  let importProgressDone  = $state(0);
  let importProgressTotal = $state(0);
  let currentImportFile   = $state('');

  // ── Fingerprint-in-progress per-asset chip state ──────────────────
  // fingerprintPending: assetIds that arrived fingerprinted:false and
  //   whose background task has not yet emitted a result.
  // fingerprintFailed: assetIds whose ok:false result arrived.
  let fingerprintPending = $state<Set<string>>(new Set<string>());
  let fingerprintFailed  = $state<Set<string>>(new Set<string>());

  // ── Post-import completion notice ────────────────────────────────
  // shown after a batch import finishes; holds the count of imported files.
  let lastImportCount = $state(0);
  let showImportNotice = $state(false);
  let importNoticeTimer: ReturnType<typeof setTimeout> | null = null;

  // ── Tauri event unlisteners ───────────────────────────────────────
  let _unlistenImportProgress: (() => void) | null = null;
  let _unlistenFingerprintProgress: (() => void) | null = null;
  let _unlistenFingerprintBatchComplete: (() => void) | null = null;

  // ── C2PA signing state ────────────────────────────────────────────
  let signingAssetId: string | null = $state(null);
  let creatorName   = $state('');
  let selectedLicense = $state('All Rights Reserved');
  // Generator-track audit item #9: selectable action (c2pa.created vs
  // c2pa.published). Defaults to 'created' to match pre-2026-05-22
  // behaviour for the most common authorship workflow.
  let selectedAction = $state<SignAction>('created');
  // How this was made (v1.3.0). No default: the signer must choose.
  let howKind = $state<SourceKind | null>(null);
  let howTool = $state('');
  let howOther = $state('');
  const howReady = $derived(selectedAction !== 'created' || howKind !== null);
  let signing = $state(false);
  let metadataWarning = $state<MetadataSigningWarning | null>(null);
  let metadataWarningLoading = $state(false);
  let lastSignedAssetId: string | null = $state(null); // tracks which asset was most recently signed

  // Active signing mode (Local/Sovereign vs Conformant). The value is a
  // per-install setting managed in /settings; surfaced read-only here
  // so users see which mode they will sign in BEFORE clicking Sign.
  // JTV-115 — Amara persona blocker: Sovereign-mode credentials display
  // as `signingCredential.untrusted` in third-party validators, which
  // is non-negotiable for ICC submissions.
  let signingMode = $state<SigningMode>('bedrock');
  // Pre-seal disclosure data (claim generator + TSA URL + cert fingerprint).
  // Fetched lazily on the first mount of the protect page; null in
  // browser-mock mode and on any backend error (the disclosure UI
  // gracefully falls back to a single "Software: Jura Trace" row).
  let signingDisclosure = $state<SigningDisclosure | null>(null);

  // ── BL-CLAIM-004, option 3: ask once about the signing timestamp ─────
  // In Standard network mode a trusted timestamp means sending a hash of
  // the signature to DigiCert. The first signing in Standard mode asks
  // whether to do that and remembers the answer (changeable in Settings).
  // The backend refuses to sign until it is answered, so this is not the
  // only guard, just the one a person sees.
  let timestampAskOpen = $state(false);
  let timestampAskSaving = $state(false);
  let timestampAskResolve: ((proceed: boolean) => void) | null = null;

  /** Resolves true when signing may proceed, false if the person cancelled. */
  async function ensureTimestampChoice(): Promise<boolean> {
    const choice = await getSigningTimestampChoice();
    if (choice.effective !== 'ask') return true;
    timestampAskOpen = true;
    return new Promise<boolean>((resolve) => { timestampAskResolve = resolve; });
  }

  async function answerTimestampAsk(answer: boolean | null) {
    const resolve = timestampAskResolve;
    timestampAskResolve = null;
    if (answer === null) {
      timestampAskOpen = false;
      resolve?.(false);
      return;
    }
    timestampAskSaving = true;
    try {
      await setSigningTimestampChoice(answer);
      signingDisclosure = await getSigningDisclosure();
      resolve?.(true);
    } catch (e) {
      error = e instanceof Error ? e.message : typeof e === 'string' ? e : 'Could not save your choice';
      resolve?.(false);
    } finally {
      timestampAskSaving = false;
      timestampAskOpen = false;
    }
  }
  $effect(() => {
    void (async () => {
      try {
        signingMode = await getSigningMode();
      } catch {
        // getSigningMode throws in browser mock; default to bedrock.
        signingMode = 'bedrock';
      }
      signingDisclosure = await getSigningDisclosure();
    })();
  });


  // ── Watermark state ───────────────────────────────────────────────
  let watermarkAssetId: string | null = $state(null);
  let watermarkPayload = $state('');
  let watermarkStrength = $state<number>(2); // 1 = low, 2 = medium, 3 = high
  let watermarking = $state(false);
  let watermarkResult = $state<WatermarkEmbedResult | null>(null);

  // ── Batch panel element refs (JTV-126: focus management) ─────────
  let batchSignPanelEl: HTMLElement | null = $state(null);
  let batchWatermarkPanelEl: HTMLElement | null = $state(null);

  // ── Batch C2PA sign state ─────────────────────────────────────────
  let showBatchSign = $state(false);
  let batchSignCreatorName = $state('');
  let batchSignLicense = $state('All Rights Reserved');
  // Batch counterpart to selectedAction. Default 'created' matches the
  // single-asset default and the most common batch workflow (an
  // institution stamping its own photo archive).
  let batchSelectedAction = $state<SignAction>('created');
  let batchHowKind = $state<SourceKind | null>(null);
  let batchHowTool = $state('');
  let batchHowOther = $state('');
  const batchHowReady = $derived(batchSelectedAction !== 'created' || batchHowKind !== null);
  let batchSignRunning = $state(false);
  let batchSignProgress = $state(0);
  let batchSignTotal = $state(0);
  let batchSignCurrentFile = $state('');
  let batchSignSuccessCount = $state(0);
  let batchSignFailCount = $state(0);
  let batchSignCancelled = $state(false);
  let batchSignDone = $state(false);
  let batchSignEta = $state<string | null>(null);
  let batchSignErrors = $state<{ fileName: string; error: string }[]>([]);
  let showBatchSignErrors = $state(false);
  let _batchSignTimes: number[] = [];

  // ── Batch watermark state ─────────────────────────────────────────
  let showBatchWatermark = $state(false);
  let batchPayload = $state('');
  let batchStrength = $state<number>(2);
  let batchRunning = $state(false);
  let batchProgress = $state(0);
  let batchTotal = $state(0);
  let batchCurrentFile = $state('');
  let batchSuccessCount = $state(0);
  let batchFailCount = $state(0);
  let batchCancelled = $state(false);
  let batchDone = $state(false);
  let batchEta = $state<string | null>(null);  // "~X min remaining"
  let batchErrors = $state<{ fileName: string; error: string }[]>([]);
  let showBatchErrors = $state(false);
  let _batchTimes: number[] = [];  // per-file durations in ms for ETA

  // ── Video / Audio metadata state ───────────────────────────────────
  let videoMetadata = $state<VideoMetadataResult | null>(null);
  let audioMetadata = $state<AudioMetadataResult | null>(null);
  let videoFrames = $state<VideoFramesResult | null>(null);
  let loadingMediaMeta = $state(false);

  // ── Selected asset ────────────────────────────────────────────────
  let selectedAsset: Asset | null = $state(null);

  // ── Catalogue check (per-asset, on-demand, non-scoring) ──────────
  // Self-match caveat: the asset is already in the catalogue, so its own
  // fingerprint will always return distance 0.  We filter it out by
  // assetId client-side after the call returns.
  type CatalogueCheckState = 'idle' | 'loading' | 'done' | 'error';
  let catalogueCheckAssetId = $state<string | null>(null);
  let catalogueCheckState = $state<CatalogueCheckState>('idle');
  let catalogueCheckMatches = $state<CatalogueMatch[]>([]);
  let catalogueCheckError = $state<string | null>(null);

  async function runProtectCatalogueCheck(asset: Asset): Promise<void> {
    catalogueCheckAssetId = asset.assetId;
    catalogueCheckState = 'loading';
    catalogueCheckError = null;
    catalogueCheckMatches = [];
    try {
      const raw = await findCatalogueMatches(asset.filePath);
      // Exclude the asset's own entry to avoid a trivial self-match.
      catalogueCheckMatches = raw.filter(m => m.assetId !== asset.assetId);
      catalogueCheckState = 'done';
    } catch (err) {
      const parsed = parseAppError(err);
      catalogueCheckError = parsed.message;
      catalogueCheckState = 'error';
    }
  }

  // ── Multi-select (JTV-203) ────────────────────────────────────────
  // Per the 3-agent UX review (2026-05-23): the existing "Bulk Actions"
  // panel operates on ALL unsigned assets, which is unsafe at any volume
  // above ~30 files (Sarah Chen risks bulk-signing 4,000 assets when she
  // means to sign 340). Selection-scoped bulk actions close that gap.
  // When the selection is non-empty, all bulk derivations
  // (unsignedAssets, unwatermarkedImages) filter to selected assets only.
  // When empty, the existing whole-library semantics are preserved so
  // power users who want "sign everything that can be signed" still
  // have the one-click path.
  let selectedAssetIds = $state<Set<string>>(new Set<string>());
  let lastCheckedAssetId = $state<string | null>(null);

  function isAssetSelected(assetId: string): boolean {
    return selectedAssetIds.has(assetId);
  }

  function toggleAssetSelection(assetId: string, event?: MouseEvent) {
    const next = new Set(selectedAssetIds);
    // Shift-click range select within the current displayed list.
    if (event?.shiftKey && lastCheckedAssetId !== null && lastCheckedAssetId !== assetId) {
      const ids = displayedAssets.map(a => a.assetId);
      const a = ids.indexOf(lastCheckedAssetId);
      const b = ids.indexOf(assetId);
      if (a !== -1 && b !== -1) {
        const [lo, hi] = a < b ? [a, b] : [b, a];
        const shouldSelect = !next.has(assetId);
        for (let i = lo; i <= hi; i++) {
          if (shouldSelect) next.add(ids[i]);
          else next.delete(ids[i]);
        }
        selectedAssetIds = next;
        lastCheckedAssetId = assetId;
        return;
      }
    }
    if (next.has(assetId)) next.delete(assetId);
    else next.add(assetId);
    selectedAssetIds = next;
    lastCheckedAssetId = assetId;
  }

  function clearSelection() {
    selectedAssetIds = new Set();
    lastCheckedAssetId = null;
  }

  function selectAllVisible() {
    selectedAssetIds = new Set(displayedAssets.map(a => a.assetId));
  }

  // Note: allVisibleSelected and someVisibleSelected are declared after
  // displayedAssets below (Svelte $derived is block-scoped so must follow
  // the definition of the value it derives from).

  // ── Debounce search input (300 ms) ────────────────────────────────
  $effect(() => {
    const raw = searchRaw;
    const timer = setTimeout(() => {
      searchDebounced = raw;
    }, 300);
    return () => clearTimeout(timer);
  });

  // ── Re-fetch when filters change ─────────────────────────────────
  $effect(() => {
    const contentType = filterContentType || undefined;
    // 'watermarked', 'catalogued', and 'unsigned' are applied client-side; 'signed' goes to backend
    const c2paSigned  = filterStatus === 'signed' ? true : undefined;
    const query = searchDebounced.trim() || undefined;

    getFilteredAssets(contentType, c2paSigned, query).then((result) => {
      assets = result;
    });
  });

  // ── Sorted + client-side filtered derived list ───────────────────
  const displayedAssets = $derived(
    [...assets]
      .filter(a => {
        if (filterStatus === 'watermarked') return a.watermarked;
        // 'unsigned' replaces 'unprotected' — factually correct label for !signed assets
        if (filterStatus === 'unsigned') return !a.c2paSigned && !a.watermarked;
        // 'catalogued': fingerprinted but not yet signed (item 5)
        if (filterStatus === 'catalogued') return a.fingerprinted && !a.c2paSigned;
        return true;
      })
      .sort((a, b) => {
        let cmp = 0;
        if (sortKey === 'fileName') {
          cmp = a.fileName.localeCompare(b.fileName);
        } else if (sortKey === 'fileSize') {
          cmp = a.fileSize - b.fileSize;
        } else {
          // createdAt — ISO strings sort lexicographically
          cmp = a.createdAt.localeCompare(b.createdAt);
        }
        return sortDir === 'asc' ? cmp : -cmp;
      })
  );

  // ── Multi-select derived state (after displayedAssets is defined) ──
  const allVisibleSelected = $derived(
    displayedAssets.length > 0 &&
    displayedAssets.every(a => selectedAssetIds.has(a.assetId))
  );

  const someVisibleSelected = $derived(
    !allVisibleSelected && displayedAssets.some(a => selectedAssetIds.has(a.assetId))
  );

  // ── Images eligible for batch watermarking ───────────────────────
  // When selection is non-empty, scope to selected; else whole library.
  const unwatermarkedImages = $derived(
    selectedAssetIds.size > 0
      ? assets.filter(a => selectedAssetIds.has(a.assetId) && !a.watermarked && canWatermark(a))
      : assets.filter(a => !a.watermarked && canWatermark(a))
  );

  // ── Assets eligible for batch C2PA signing ────────────────────────
  // When selection is non-empty, scope to selected; else whole library.
  const unsignedAssets = $derived(
    selectedAssetIds.size > 0
      ? assets.filter(a => selectedAssetIds.has(a.assetId) && !a.c2paSigned && canSignC2pa(a))
      : assets.filter(a => !a.c2paSigned && canSignC2pa(a))
  );

  // ── True selection set, for the floating toolbar count + bulk delete ──
  const selectedAssetsArray = $derived(
    assets.filter(a => selectedAssetIds.has(a.assetId))
  );

  // ── Header micro-stats (item 5) ────────────────────────────────────
  const signedCount     = $derived(assets.filter(a => a.c2paSigned).length);
  const cataloguedCount = $derived(assets.filter(a => a.fingerprinted && !a.c2paSigned).length);

  // ── Sort handler ─────────────────────────────────────────────────
  function handleSort(key: SortKey) {
    if (sortKey === key) {
      sortDir = sortDir === 'asc' ? 'desc' : 'asc';
    } else {
      sortKey = key;
      sortDir = 'asc';
    }
  }

  // ── Import handlers ──────────────────────────────────────────────
  async function handleFilePicker() {
    importingCount = 1; // unknown count until dialog resolves
    importProgressDone  = 0;
    importProgressTotal = 0;
    currentImportFile   = '';
    error = null;
    try {
      const imported = await openFileDialog();
      if (imported.length) {
        assets = [...imported, ...assets];
        const needFingerprint = imported.filter(a => !a.fingerprinted).map(a => a.assetId);
        if (needFingerprint.length > 0) {
          const next = new Set(fingerprintPending);
          for (const id of needFingerprint) next.add(id);
          fingerprintPending = next;
        }
        lastImportCount = imported.length;
        showImportNotice = true;
        if (importNoticeTimer) clearTimeout(importNoticeTimer);
        importNoticeTimer = setTimeout(() => { showImportNotice = false; }, 12000);
      }
    } catch (e) {
      error = e instanceof Error ? e.message : 'Import failed';
    } finally {
      importingCount = 0;
      importProgressDone  = 0;
      importProgressTotal = 0;
      currentImportFile   = '';
    }
  }

  // ── Drag and drop ─────────────────────────────────────────────────
  let _unlistenProtectDragDrop: (() => void) | null = null;

  function handleDragOver(e: DragEvent) {
    e.preventDefault();
    dragOver = true;
  }

  function handleDragLeave() {
    dragOver = false;
  }

  async function handleDrop(e: DragEvent) {
    e.preventDefault();
    dragOver = false;

    const files = e.dataTransfer?.files;
    if (!files?.length) return;

    // Browser File objects don't have .path in Tauri v2 — Tauri drag-drop listener handles this
    const paths = Array.from(files).map((f) => (f as any).path || f.name);
    if (paths.every(p => !p.includes('/') && !p.includes('\\')) && typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
      // In Tauri but no full paths — the Tauri drag-drop listener should handle
      return;
    }
    importingCount = paths.length;
    importProgressDone  = 0;
    importProgressTotal = paths.length;
    currentImportFile   = '';
    error = null;
    try {
      const imported = await importFiles(paths);
      if (imported.length) {
        assets = [...imported, ...assets];
        const needFingerprint = imported.filter(a => !a.fingerprinted).map(a => a.assetId);
        if (needFingerprint.length > 0) {
          const next = new Set(fingerprintPending);
          for (const id of needFingerprint) next.add(id);
          fingerprintPending = next;
        }
        lastImportCount = imported.length;
        showImportNotice = true;
        if (importNoticeTimer) clearTimeout(importNoticeTimer);
        importNoticeTimer = setTimeout(() => { showImportNotice = false; }, 12000);
      }
    } catch (e) {
      error = e instanceof Error ? e.message : 'Import failed';
    } finally {
      importingCount = 0;
      importProgressDone  = 0;
      importProgressTotal = 0;
      currentImportFile   = '';
    }
  }

  // ── Asset selection ──────────────────────────────────────────────
  function selectAsset(asset: Asset) {
    if (selectedAsset?.assetId === asset.assetId) {
      selectedAsset = null;
      confirmDeleteId = null;
      videoMetadata = null;
      audioMetadata = null;
      videoFrames = null;
    } else {
      selectedAsset = asset;
      // Close any open panels when switching rows
      signingAssetId = null;
      watermarkAssetId = null;
      watermarkResult = null;
      lastSignedAssetId = null;
      confirmDeleteId = null;
      // Reset catalogue check when a different asset is selected
      catalogueCheckAssetId = null;
      catalogueCheckState = 'idle';
      catalogueCheckMatches = [];
      catalogueCheckError = null;
      // Reset and fetch media metadata for video/audio assets
      videoMetadata = null;
      audioMetadata = null;
      videoFrames = null;
      if (asset.contentType === 'video' || asset.contentType === 'audio') {
        fetchMediaMetadata(asset);
      }
    }
  }

  async function fetchMediaMetadata(asset: Asset) {
    loadingMediaMeta = true;
    try {
      if (asset.contentType === 'video') {
        const [meta, frames] = await Promise.all([
          getVideoMetadata(asset.assetId),
          getVideoFrames(asset.assetId, 4),
        ]);
        videoMetadata = meta;
        videoFrames = frames;
      } else if (asset.contentType === 'audio') {
        audioMetadata = await getAudioMetadata(asset.assetId);
      }
    } catch {
      // Non-fatal — media metadata is supplementary
    } finally {
      loadingMediaMeta = false;
    }
  }

  function getMetadata(asset: Asset): ImageMetadata | null {
    return parseMetadata(asset);
  }

  function canSignC2pa(asset: Asset): boolean {
    // v1.0 conformance scope: only the four formats accepted by the
    // C2PA Validator submission (2026-05-06). c2pa-rs supports HEIC,
    // HEIF, AVIF too, but signing them produces non-conformant output
    // we cannot claim is interoperable. Narrowed 2026-05-22 per the
    // Generator-track pre-submission audit. Returns in v1.0.x when we
    // re-validate the wider format set.
    if (asset.contentType !== 'image') return false;
    return ['image/jpeg', 'image/png', 'image/tiff', 'image/webp'].includes(asset.mimeType);
  }

  /** Mirror of Rust `supports_watermarking` — raster bitmaps only (DWT-DCT-SVD). */
  function canWatermark(asset: Asset): boolean {
    if (asset.contentType !== 'image') return false;
    return ['image/jpeg', 'image/png', 'image/tiff', 'image/webp', 'image/bmp', 'image/avif'].includes(asset.mimeType);
  }

  // ── C2PA signing ─────────────────────────────────────────────────
  async function openSigningPanel(assetId: string, existingArtist: string | null) {
    signingAssetId = assetId;
    creatorName = existingArtist ?? '';
    metadataWarning = null;
    metadataWarningLoading = true;
    try {
      metadataWarning = await checkMetadataBeforeSign(assetId);
    } catch {
      // Non-fatal: proceed without warning
    } finally {
      metadataWarningLoading = false;
    }
  }

  async function handleSign() {
    if (!signingAssetId || !creatorName.trim() || !howReady) return;
    try {
      if (!(await ensureTimestampChoice())) return;
    } catch (e) {
      error = e instanceof Error ? e.message : typeof e === 'string' ? e : 'Signing failed';
      return;
    }
    signing = true;
    error = null;
    try {
      const updated = await signAsset(
        signingAssetId,
        creatorName.trim(),
        selectedLicense,
        selectedAction,
        selectedAction === 'created' && howKind ? toHowMade(howKind, howTool, howOther) : null,
      );
      assets = assets.map(a => a.assetId === updated.assetId ? updated : a);
      selectedAsset = updated;
      signingAssetId = null;
      lastSignedAssetId = updated.assetId;
    } catch (e) {
      error = e instanceof Error ? e.message : typeof e === 'string' ? e : 'Signing failed';
    } finally {
      signing = false;
    }
  }

  // ── Watermark embedding ──────────────────────────────────────────
  async function handleWatermark() {
    if (!watermarkAssetId || !watermarkPayload.trim()) return;
    watermarking = true;
    watermarkResult = null;
    error = null;
    try {
      const result = await embedWatermark(
        watermarkAssetId,
        watermarkPayload.trim(),
        watermarkStrength,
      );
      watermarkResult = result;
      if (result.success) {
        // Mark asset as watermarked in the local list
        assets = assets.map(a =>
          a.assetId === watermarkAssetId ? { ...a, watermarked: true } : a,
        );
        if (selectedAsset?.assetId === watermarkAssetId) {
          selectedAsset = { ...selectedAsset, watermarked: true };
        }
      }
    } catch (e) {
      error = e instanceof Error ? e.message : typeof e === 'string' ? e : 'Watermark embedding failed';
    } finally {
      watermarking = false;
    }
  }

  // ── Delete confirmation state ─────────────────────────────────────
  let confirmDeleteId = $state<string | null>(null);

  // ── Delete asset ─────────────────────────────────────────────────
  async function handleDelete(assetId: string) {
    try {
      await deleteAsset(assetId);
      confirmDeleteId = null;
      assets = assets.filter(a => a.assetId !== assetId);
      if (selectedAsset?.assetId === assetId) selectedAsset = null;
      if (selectedAssetIds.has(assetId)) {
        const next = new Set(selectedAssetIds);
        next.delete(assetId);
        selectedAssetIds = next;
      }
    } catch (e) {
      error = e instanceof Error ? e.message : 'Delete failed';
    }
  }

  // ── Bulk delete (JTV-203 floating toolbar) ───────────────────────
  let bulkDeleteConfirmOpen = $state(false);
  let bulkDeleteRunning = $state(false);

  async function handleBulkDelete() {
    if (selectedAssetIds.size === 0 || bulkDeleteRunning) return;
    bulkDeleteRunning = true;
    const ids = [...selectedAssetIds];
    const failed: string[] = [];
    for (const id of ids) {
      try {
        await deleteAsset(id);
      } catch {
        failed.push(id);
      }
    }
    assets = assets.filter(a => !selectedAssetIds.has(a.assetId) || failed.includes(a.assetId));
    if (selectedAsset && selectedAssetIds.has(selectedAsset.assetId) && !failed.includes(selectedAsset.assetId)) {
      selectedAsset = null;
    }
    selectedAssetIds = new Set(failed);
    bulkDeleteRunning = false;
    bulkDeleteConfirmOpen = false;
    if (failed.length > 0) {
      error = `Removed ${ids.length - failed.length} of ${ids.length} assets. ${failed.length} failed.`;
    }
  }

  // ── CSV export ────────────────────────────────────────────────────
  // JTV-129 fix — the previous implementation used the bare anchor-click
  // pattern (createElement('a') + .click() with synchronous URL revoke)
  // which the Tauri webview silently blocks. Now routes through
  // triggerDownload() in $lib/blob, which opens the native save dialog
  // in Tauri and falls back to a properly DOM-attached anchor in the
  // browser. escapeCsvField() also patches the formula-injection
  // MEDIUM finding from the 2026-04-28 security audit.
  async function exportCsv() {
    const dateStr = new Date().toISOString().slice(0, 10); // YYYY-MM-DD
    const headers = [
      'File Name',
      'Content Type',
      'MIME Type',
      'File Size',
      'Width',
      'Height',
      'C2PA Signed',
      'Watermarked',
      'File Path',
      'Created',
    ];

    const rows = displayedAssets.map(a => [
      escapeCsvField(a.fileName),
      escapeCsvField(CONTENT_TYPE_LABELS[a.contentType] || a.contentType),
      escapeCsvField(a.mimeType),
      escapeCsvField(a.fileSize),
      escapeCsvField(a.width ?? ''),
      escapeCsvField(a.height ?? ''),
      escapeCsvField(a.c2paSigned ? 'Yes' : 'No'),
      escapeCsvField(a.watermarked ? 'Yes' : 'No'),
      escapeCsvField(a.filePath),
      escapeCsvField(new Date(a.createdAt).toISOString()),
    ].join(','));

    const csv = [headers.join(','), ...rows].join('\n');
    const blob = new Blob([csv], { type: 'text/csv;charset=utf-8;' });
    await triggerDownload(blob, `jura_assets_${dateStr}.csv`);
  }

  // ── Batch watermark handler ───────────────────────────────────────
  async function handleBatchWatermark() {
    if (!batchPayload.trim() || unwatermarkedImages.length === 0) return;
    batchRunning = true;
    batchDone = false;
    batchProgress = 0;
    batchTotal = unwatermarkedImages.length;
    batchSuccessCount = 0;
    batchFailCount = 0;
    batchCancelled = false;
    batchCurrentFile = '';
    batchEta = null;
    batchErrors = [];
    showBatchErrors = false;
    _batchTimes = [];

    for (const asset of unwatermarkedImages) {
      if (batchCancelled) break;
      batchCurrentFile = asset.fileName;
      batchProgress++;

      const t0 = performance.now();
      try {
        const result = await embedWatermark(asset.assetId, batchPayload.trim(), batchStrength);
        if (result.success) {
          assets = assets.map(a => a.assetId === asset.assetId ? { ...a, watermarked: true } : a);
          batchSuccessCount++;
        } else {
          batchFailCount++;
          batchErrors = [...batchErrors, { fileName: asset.fileName, error: result.message || 'Watermark failed' }];
        }
      } catch (e) {
        batchFailCount++;
        batchErrors = [...batchErrors, { fileName: asset.fileName, error: e instanceof Error ? e.message : 'Unknown error' }];
      }
      _batchTimes.push(performance.now() - t0);

      // Compute ETA from windowed rolling average (last 8 files)
      const remaining = batchTotal - batchProgress;
      if (remaining > 0 && _batchTimes.length > 0) {
        const window = _batchTimes.slice(-8);
        const avg = window.reduce((a, b) => a + b, 0) / window.length;
        const etaMs = avg * remaining;
        if (etaMs < 60_000) {
          batchEta = `~${Math.max(1, Math.round(etaMs / 1000))}s remaining`;
        } else {
          batchEta = `~${Math.ceil(etaMs / 60_000)} min remaining`;
        }
      } else {
        batchEta = null;
      }
    }

    batchRunning = false;
    batchDone = true;
    batchCurrentFile = '';
    batchEta = null;
  }

  async function exportBatchErrors() {
    if (batchErrors.length === 0) return;
    const csv = [
      'File Name,Error',
      ...batchErrors.map(e =>
        [escapeCsvField(e.fileName), escapeCsvField(e.error)].join(','),
      ),
    ].join('\n');
    const blob = new Blob([csv], { type: 'text/csv;charset=utf-8;' });
    await triggerDownload(
      blob,
      `jura_batch_errors_${new Date().toISOString().slice(0, 10)}.csv`,
    );
  }

  function openBatchWatermark() {
    showBatchSign = false; // JTV-126: mutual exclusion
    showBatchWatermark = true;
    batchDone = false;
    batchProgress = 0;
    batchSuccessCount = 0;
    batchFailCount = 0;
    batchCancelled = false;
    batchCurrentFile = '';
    batchEta = null;
    // Pre-fill from last single-asset watermark payload if available
    batchPayload = watermarkPayload || batchPayload;
  }

  // JTV-126: focus management — move keyboard focus to the panel heading
  // when a batch panel opens so screen readers and keyboard users land in
  // the right context without extra Tab presses.
  $effect(() => {
    if (showBatchSign && batchSignPanelEl) {
      const heading = batchSignPanelEl.querySelector<HTMLElement>('h2');
      heading?.focus();
    }
  });

  $effect(() => {
    if (showBatchWatermark && batchWatermarkPanelEl) {
      const heading = batchWatermarkPanelEl.querySelector<HTMLElement>('h2');
      heading?.focus();
    }
  });

  function closeBatchWatermark() {
    if (batchRunning) return; // block dismiss while running
    showBatchWatermark = false;
  }

  // ── Batch C2PA sign handlers ──────────────────────────────────────
  function openBatchSign() {
    showBatchWatermark = false; // JTV-126: mutual exclusion
    showBatchSign = true;
    batchSignDone = false;
    batchSignProgress = 0;
    batchSignSuccessCount = 0;
    batchSignFailCount = 0;
    batchSignCancelled = false;
    batchSignCurrentFile = '';
    batchSignEta = null;
    batchSignErrors = [];
    showBatchSignErrors = false;
    _batchSignTimes = [];
    batchSignCreatorName = creatorName || batchSignCreatorName;
  }

  function closeBatchSign() {
    if (batchSignRunning) return;
    showBatchSign = false;
  }

  async function handleBatchSign() {
    if (!batchSignCreatorName.trim() || unsignedAssets.length === 0 || !batchHowReady) return;
    try {
      if (!(await ensureTimestampChoice())) return;
    } catch (e) {
      error = e instanceof Error ? e.message : typeof e === 'string' ? e : 'Signing failed';
      return;
    }
    batchSignRunning = true;
    batchSignDone = false;
    batchSignProgress = 0;
    batchSignTotal = unsignedAssets.length;
    batchSignSuccessCount = 0;
    batchSignFailCount = 0;
    batchSignCancelled = false;
    batchSignCurrentFile = '';
    batchSignEta = null;
    batchSignErrors = [];
    showBatchSignErrors = false;
    _batchSignTimes = [];

    for (const asset of unsignedAssets) {
      if (batchSignCancelled) break;
      batchSignCurrentFile = asset.fileName;
      batchSignProgress++;

      const t0 = performance.now();
      try {
        const updated = await signAsset(
          asset.assetId,
          batchSignCreatorName.trim(),
          batchSignLicense,
          batchSelectedAction,
          batchSelectedAction === 'created' && batchHowKind
            ? toHowMade(batchHowKind, batchHowTool, batchHowOther)
            : null,
        );
        assets = assets.map(a => a.assetId === updated.assetId ? updated : a);
        if (selectedAsset?.assetId === updated.assetId) selectedAsset = updated;
        batchSignSuccessCount++;
      } catch (e) {
        batchSignFailCount++;
        batchSignErrors = [
          ...batchSignErrors,
          { fileName: asset.fileName, error: e instanceof Error ? e.message : 'Signing failed' },
        ];
      }
      _batchSignTimes.push(performance.now() - t0);

      const remaining = batchSignTotal - batchSignProgress;
      if (remaining > 0 && _batchSignTimes.length > 0) {
        const window = _batchSignTimes.slice(-8);
        const avg = window.reduce((a, b) => a + b, 0) / window.length;
        const etaMs = avg * remaining;
        if (etaMs < 60_000) {
          batchSignEta = `~${Math.max(1, Math.round(etaMs / 1000))}s remaining`;
        } else {
          batchSignEta = `~${Math.ceil(etaMs / 60_000)} min remaining`;
        }
      } else {
        batchSignEta = null;
      }
    }

    batchSignRunning = false;
    batchSignDone = true;
    batchSignCurrentFile = '';
    batchSignEta = null;
  }

  async function exportBatchSignErrors() {
    if (batchSignErrors.length === 0) return;
    const csv = [
      'File Name,Error',
      ...batchSignErrors.map(e =>
        [escapeCsvField(e.fileName), escapeCsvField(e.error)].join(','),
      ),
    ].join('\n');
    const blob = new Blob([csv], { type: 'text/csv;charset=utf-8;' });
    await triggerDownload(
      blob,
      `jura_sign_errors_${new Date().toISOString().slice(0, 10)}.csv`,
    );
  }

  // ── Format video/audio duration as mm:ss ──────────────────────────
  function formatDurationSecs(seconds: number): string {
    const m = Math.floor(seconds / 60);
    const s = Math.round(seconds % 60);
    return `${m}:${String(s).padStart(2, '0')}`;
  }

  // ── Format bitrate for display ────────────────────────────────────
  function formatBitrate(bps: number): string {
    if (bps >= 1_000_000) return `${(bps / 1_000_000).toFixed(1)} Mbps`;
    if (bps >= 1_000) return `${Math.round(bps / 1_000)} kbps`;
    return `${bps} bps`;
  }

  // ── Content type icon ────────────────────────────────────────────
  function contentTypeIcon(type: string): string {
    switch (type) {
      case 'image':    return 'IMG';
      case 'document': return 'DOC';
      case 'video':    return 'VID';
      case 'audio':    return 'AUD';
      default:         return 'FILE';
    }
  }

  // Sort arrow indicator
  function sortArrow(key: SortKey): string {
    if (sortKey !== key) return '';
    return sortDir === 'asc' ? ' ↑' : ' ↓';
  }

  // ── Tauri environment detection ───────────────────────────────────
  const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  // Platform detection for reveal-in-folder label
  const isWindows = typeof navigator !== 'undefined' && navigator.platform.toLowerCase().includes('win');
  const isLinux   = typeof navigator !== 'undefined' && !isWindows && navigator.platform.toLowerCase().includes('linux');
  const revealLabel = isWindows ? 'Show in Explorer' : isLinux ? 'Open folder' : 'Reveal in Finder';

  // ── Path utilities ────────────────────────────────────────────────
  let copyPathFeedback = $state<string | null>(null);
  let copyPathTimer: ReturnType<typeof setTimeout> | null = null;

  async function copyPath(path: string) {
    try {
      await navigator.clipboard.writeText(path);
      copyPathFeedback = path;
      if (copyPathTimer) clearTimeout(copyPathTimer);
      copyPathTimer = setTimeout(() => { copyPathFeedback = null; }, 2000);
    } catch {
      // Clipboard API unavailable — silently fail
    }
  }

  async function openInFinder(filePath: string) {
    if (!inTauri) return;
    try {
      const { Command } = await import('@tauri-apps/plugin-shell');
      if (isWindows) {
        // /select highlights the specific file in Explorer
        await Command.create('explorer', ['/select,', filePath]).execute();
      } else if (isLinux) {
        const dir = filePath.substring(0, filePath.lastIndexOf('/')) || filePath;
        await Command.create('xdg-open', [dir]).execute();
      } else {
        // macOS: -R reveals the file in Finder
        await Command.create('open', ['-R', filePath]).execute();
      }
    } catch (e) {
      console.warn('Reveal in file manager failed:', e);
    }
  }

  // ── Image thumbnail URLs ──────────────────────────────────────────
  // Reactive map of assetId -> safe asset:// URL for CSP-compliant thumbnail display
  let thumbnailUrls = $state<Record<string, string>>({});

  /**
   * Svelte action that resolves a thumbnail URL via Tauri's convertFileSrc
   * only when the row enters the viewport. Defers convertFileSrc calls for
   * off-screen rows so a 1,000-asset library does not trigger 1,000
   * simultaneous resolutions on mount. Safe no-op in browser mode and on
   * runtimes without IntersectionObserver (falls back to eager resolve).
   *
   * JTV-203 follow-up — addresses the scroll lag the UX agent flagged at
   * 100+ assets. The action is attached via `use:loadThumbnailEffect`
   * on every row container in both list view (line ~2367) and grid view
   * (line ~2086).
   */
  function loadThumbnailEffect(node: HTMLElement, asset: Asset) {
    let currentAsset = asset;

    function resolve(a: Asset) {
      if (inTauri && a.contentType === 'image' && !thumbnailUrls[a.assetId]) {
        import('@tauri-apps/api/core').then(({ convertFileSrc }) => {
          thumbnailUrls = { ...thumbnailUrls, [a.assetId]: convertFileSrc(a.filePath) };
        }).catch(() => { /* Tauri API unavailable */ });
      }
    }

    // Fallback path: SSR, jsdom in tests, or any runtime without IO.
    if (typeof IntersectionObserver === 'undefined') {
      resolve(asset);
      return {
        update(newAsset: Asset) { currentAsset = newAsset; resolve(newAsset); },
      };
    }

    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            resolve(currentAsset);
            // One-shot per row: once the URL is in thumbnailUrls the
            // subsequent intersections are cheap (the resolve early-returns)
            // but disconnecting frees the observer slot.
            observer.disconnect();
            break;
          }
        }
      },
      // 200 px rootMargin pre-resolves rows just below the fold so the
      // user sees thumbnails before they finish scrolling to them.
      { rootMargin: '200px 0px', threshold: 0 },
    );
    observer.observe(node);

    return {
      update(newAsset: Asset) {
        currentAsset = newAsset;
        // If the row is already past the observer (URL resolved or
        // intersection fired) and the asset prop changes to a new image,
        // resolve immediately for the new asset.
        if (thumbnailUrls[newAsset.assetId]) return;
        resolve(newAsset);
      },
      destroy() {
        observer.disconnect();
      },
    };
  }
</script>

<div class="space-y-6">
  <!-- Beta notice — JTV-116. Rewritten 2026-04-28 to drop the
       "Content Credentials" Adobe trademark, clarify the actual
       conformance status (Validator-submitted / Generator-deferred),
       and name the active signing mode at the point of disclosure.
       Cross-reference: an internal decision note +
       an internal decision note. -->
  <div
    role="note"
    class="rounded-lg border border-amber/40 bg-amber/10 dark:bg-amber/5 px-4 py-3 text-sm text-amber-dark dark:text-amber-light leading-relaxed"
  >
    {#if signingMode === 'conformant'}
      <strong class="font-semibold">Conformant Signing.</strong>
      Your imported trust-list certificate signs the manifest, so third-party
      validators (Adobe Inspector, ProofCheck, c2patool) will recognise
      the signer against the C2PA trust list.
    {:else}
      <strong class="font-semibold">Local Signing.</strong>
      Signed files carry a valid C2PA v2.x manifest. Our per-install
      certificate is not on the C2PA public trust list, so third-party validators
      will display the signer as
      <code class="font-mono text-[11px]">signingCredential.untrusted</code>.
      This is expected for Local Signing. The certificate is your own
      per-install authority rather than a public trust-list CA. The credential
      still proves the file has not changed since you signed it.
      <a href="/help/bedrock-signing#untrusted" class="underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Why does it show "untrusted"?</a>
      {#if V1_SHOW_CONFORMANT_SIGNING}
      Import a trust-list certificate from
      <a href="/settings#signing-mode-heading" class="underline underline-offset-2 hover:no-underline">Settings → Signing Mode</a>
      to switch to Conformant Signing.{/if}
    {/if}
  </div>

  <!-- Page header -->
  <div class="flex items-start justify-between gap-4">
    <div>
      <h1 class="text-2xl font-heading text-text-light dark:text-quartz">Protect</h1>
      <p class="muted-help text-sm mt-1">
        Import and catalogue your content. Each file is fingerprinted for reuse detection, then you can add Content Credentials to establish provenance.
      </p>
    </div>

    <!-- Asset count micro-stats + CSV export -->
    <div class="flex items-center gap-3 flex-shrink-0 pt-1 flex-wrap justify-end">
      <div class="text-xs muted-help flex items-center gap-2 flex-wrap" aria-live="polite" aria-atomic="true">
        <span>
          {displayedAssets.length} asset{displayedAssets.length !== 1 ? 's' : ''}
          {#if displayedAssets.length !== assets.length}
            <span class="sr-only">(filtered)</span>
          {/if}
        </span>
        {#if assets.length > 0 && (signedCount > 0 || cataloguedCount > 0)}
          <span class="text-flint-dark/40 dark:text-flint-light/40" aria-hidden="true">·</span>
          {#if signedCount > 0}
            <span class="text-malachite-dark dark:text-malachite-light">{signedCount} signed</span>
          {/if}
          {#if cataloguedCount > 0}
            {#if signedCount > 0}
              <span class="text-flint-dark/40 dark:text-flint-light/40" aria-hidden="true">,</span>
            {/if}
            <span class="text-lapis dark:text-lapis-light">{cataloguedCount} catalogued</span>
          {/if}
        {/if}
      </div>
      {#if displayedAssets.length > 0}
        <button
          class="text-xs px-3 py-2.5 min-h-[44px] inline-flex items-center rounded border border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz hover:border-lapis/50 transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
          onclick={exportCsv}
          title="Download a spreadsheet of all assets in your collection, including protection status, file paths, and metadata."
          aria-label="Export Asset Database: download all visible assets as a spreadsheet"
        >
          Export Asset Database
        </button>
      {/if}
    </div>
  </div>

  <!-- Error banner -->
  {#if error}
    <div
      class="bg-cinnabar/10 border border-cinnabar/30 rounded-lg px-4 py-3 text-sm text-cinnabar-dark dark:text-cinnabar-light"
      role="alert"
      aria-live="assertive"
    >
      {error}
    </div>
  {/if}

  <!-- Import progress affordance (item 1) — visible while importingCount > 0
       and importProgressTotal > 0 (i.e. the backend sent at least one
       protect:import-progress event). Falls back gracefully to the
       existing indefinite spinner inside the drop-zone if no events arrive. -->
  {#if importingCount > 0 && importProgressTotal > 0}
    <div
      class="rounded-lg border border-lapis/30 bg-lapis/5 dark:bg-lapis/10 px-4 py-3 space-y-2"
      role="status"
      aria-live="polite"
      aria-atomic="false"
      aria-label="Cataloguing files"
    >
      <div class="flex items-center justify-between gap-4">
        <div class="flex items-center gap-2 min-w-0">
          <span
            class="w-3.5 h-3.5 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin flex-shrink-0"
            aria-hidden="true"
          ></span>
          <p class="text-sm text-text-light dark:text-quartz">
            Cataloguing {importProgressDone} of {importProgressTotal} file{importProgressTotal !== 1 ? 's' : ''}
          </p>
        </div>
        <span class="text-xs muted-help flex-shrink-0">
          {importProgressTotal > 0 ? Math.round((importProgressDone / importProgressTotal) * 100) : 0}%
        </span>
      </div>
      <!-- Deterministic progress bar -->
      <div
        class="h-1.5 w-full rounded-full bg-lapis/20 overflow-hidden"
        role="progressbar"
        aria-valuenow={importProgressDone}
        aria-valuemin={0}
        aria-valuemax={importProgressTotal}
        aria-label="Import progress"
      >
        <div
          class="h-full bg-lapis rounded-full motion-safe:transition-all motion-safe:duration-200"
          style="width: {importProgressTotal > 0 ? Math.round((importProgressDone / importProgressTotal) * 100) : 0}%"
        ></div>
      </div>
      {#if currentImportFile}
        <p class="text-xs muted-help truncate">
          <span class="sr-only">Current file:</span>{currentImportFile}
        </p>
      {/if}
    </div>
  {/if}

  <!-- Post-import completion notice (item 3).
       Dismissed automatically after 12 s or when the user clicks close.
       Critical message: imported is NOT protected; signing is the next step. -->
  {#if showImportNotice && importingCount === 0}
    <div
      class="rounded-lg border border-lapis/30 bg-lapis/8 dark:bg-lapis/10 px-4 py-3 flex items-start gap-3"
      role="status"
      aria-live="polite"
    >
      <svg class="w-4 h-4 flex-shrink-0 mt-0.5 text-lapis dark:text-lapis-light" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"
          d="M9 12.75L11.25 15 15 9.75M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
      </svg>
      <div class="flex-1 min-w-0">
        <p class="text-sm text-text-light dark:text-quartz">
          <strong class="font-semibold">{lastImportCount} {lastImportCount === 1 ? 'file' : 'files'} catalogued.</strong>
          None are protected yet. To add provenance, sign them with Content Credentials.
        </p>
      </div>
      <button
        class="flex-shrink-0 p-1 rounded text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1"
        onclick={() => { showImportNotice = false; }}
        aria-label="Dismiss import notice"
      >
        <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
        </svg>
      </button>
    </div>
  {/if}

  <!-- Drop zone / import button.
       JTV-123: collapses to a compact bar when assets are present so the
       large dead zone doesn't dominate a populated collection. The Tauri
       drag-drop listener attached in setupTauriProtectDragDrop() fires
       regardless of the visual variant — both variants carry the same
       ondragover/ondragleave/ondrop handlers. -->
  {#if assets.length === 0}
    <!-- Empty-state variant: full-height drop zone -->
    <button
      class="w-full border-2 border-dashed rounded-lg p-14 text-center transition-all duration-200 cursor-pointer
             {dragOver
               ? 'border-lapis bg-lapis/5 scale-[1.01]'
               : 'border-border-light dark:border-[rgba(122,119,112,0.2)] hover:border-lapis/40 dark:hover:border-lapis/30'}
             {importingCount > 0 ? 'opacity-60 pointer-events-none' : ''}
             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
      ondragover={handleDragOver}
      ondragleave={handleDragLeave}
      ondrop={handleDrop}
      onclick={handleFilePicker}
      disabled={importingCount > 0}
      aria-label={importingCount > 0 ? 'Importing files, please wait' : 'Drop files here or click to browse and import files'}
    >
      {#if importingCount > 0}
        <div class="flex flex-col items-center gap-3">
          <div
            class="w-6 h-6 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin"
            aria-hidden="true"
          ></div>
          {#if importProgressTotal > 0}
            <p class="text-sm muted-help" aria-live="polite">
              Cataloguing {importProgressDone} of {importProgressTotal} file{importProgressTotal !== 1 ? 's' : ''}
            </p>
          {:else}
            <p class="text-sm muted-help" aria-live="polite">
              {importingCount > 1
                ? `Importing ${importingCount} file${importingCount !== 1 ? 's' : ''}...`
                : 'Importing files...'}
            </p>
          {/if}
        </div>
      {:else}
        <div class="flex flex-col items-center gap-2">
          <svg class="w-10 h-10 text-flint-dark dark:text-flint-light" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"
              d="M12 16V4m0 0L8 8m4-4l4 4M4 14v4a2 2 0 002 2h12a2 2 0 002-2v-4" />
          </svg>
          <p class="font-heading text-text-light dark:text-quartz">Drop files or folders here</p>
          <p class="text-xs muted-help mt-1">
            or click to browse. JPEG, PNG, TIFF, WebP supported.
          </p>
        </div>
      {/if}
    </button>
  {:else}
    <!-- Populated-state variant: compact import bar -->
    <button
      class="w-full border border-dashed rounded-lg p-3 flex items-center gap-3 transition-all duration-200 cursor-pointer text-left
             {dragOver
               ? 'border-lapis bg-lapis/5'
               : 'border-border-light dark:border-[rgba(122,119,112,0.2)] hover:border-lapis/40 dark:hover:border-lapis/30'}
             {importingCount > 0 ? 'opacity-60 pointer-events-none' : ''}
             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
      ondragover={handleDragOver}
      ondragleave={handleDragLeave}
      ondrop={handleDrop}
      onclick={handleFilePicker}
      disabled={importingCount > 0}
      aria-label={importingCount > 0 ? 'Importing files, please wait' : 'Import more files, drop here or click to browse'}
    >
      {#if importingCount > 0}
        <div
          class="w-4 h-4 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin flex-shrink-0"
          aria-hidden="true"
        ></div>
        <p class="text-sm muted-help" aria-live="polite">
          {#if importProgressTotal > 0}
            Cataloguing {importProgressDone} of {importProgressTotal}...
          {:else}
            {importingCount > 1
              ? `Importing ${importingCount} files...`
              : 'Importing files...'}
          {/if}
        </p>
      {:else}
        <svg class="w-4 h-4 text-flint-dark dark:text-flint-light flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"
            d="M12 16V4m0 0L8 8m4-4l4 4M4 14v4a2 2 0 002 2h12a2 2 0 002-2v-4" />
        </svg>
        <span class="text-sm muted-help">Import more files</span>
        <span class="text-xs text-flint-dark/60 dark:text-flint-light/60 hidden sm:inline">(drop here or click to browse)</span>
      {/if}
    </button>
  {/if}

  <!-- Filter bar -->
  <div
    class="flex flex-wrap items-center gap-3"
    role="search"
    aria-label="Filter assets"
  >
    <!-- Content type filter -->
    <div class="flex items-center gap-2">
      <label for="filter-content-type" class="text-xs section-label uppercase tracking-wide flex-shrink-0">Type</label>
      <select
        id="filter-content-type"
        bind:value={filterContentType}
        class="px-3 py-2 rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite text-text-light dark:text-quartz text-sm
               hover:border-lapis/50 transition-colors
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
      >
        <option value="">All Types</option>
        <option value="image">{CONTENT_TYPE_LABELS['image']}</option>
        <option value="document">{CONTENT_TYPE_LABELS['document']}</option>
        <option value="video">{CONTENT_TYPE_LABELS['video']}</option>
        <option value="audio">{CONTENT_TYPE_LABELS['audio']}</option>
      </select>
    </div>

    <!-- Status filter -->
    <div class="flex items-center gap-2">
      <label for="filter-status" class="text-xs section-label uppercase tracking-wide flex-shrink-0">Status</label>
      <select
        id="filter-status"
        bind:value={filterStatus}
        class="px-3 py-2 rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite text-text-light dark:text-quartz text-sm
               hover:border-lapis/50 transition-colors
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
      >
        <option value="">All Status</option>
        <option value="signed">Signed</option>
        <option value="catalogued">Catalogued (fingerprinted, unsigned)</option>
        {#if V1_SHOW_WATERMARK}
          <option value="watermarked">Watermarked</option>
        {/if}
        <option value="unsigned">Unsigned</option>
      </select>
    </div>

    <!-- Sort dropdown -->
    <div class="flex items-center gap-2">
      <label for="filter-sort" class="text-xs section-label uppercase tracking-wide flex-shrink-0">Sort</label>
      <select
        id="filter-sort"
        onchange={(e) => {
          const val = (e.currentTarget as HTMLSelectElement).value;
          if (val === 'name-asc')   { sortKey = 'fileName';  sortDir = 'asc';  }
          else if (val === 'size-desc') { sortKey = 'fileSize';  sortDir = 'desc'; }
          else if (val === 'size-asc')  { sortKey = 'fileSize';  sortDir = 'asc';  }
          else if (val === 'date-asc')  { sortKey = 'createdAt'; sortDir = 'asc';  }
          else                          { sortKey = 'createdAt'; sortDir = 'desc'; }
        }}
        value={sortKey === 'fileName' ? 'name-asc' : sortKey === 'fileSize' ? (sortDir === 'desc' ? 'size-desc' : 'size-asc') : (sortDir === 'asc' ? 'date-asc' : 'date-desc')}
        class="px-3 py-2 rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite text-text-light dark:text-quartz text-sm
               hover:border-lapis/50 transition-colors
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
        aria-label="Sort assets by"
      >
        <option value="date-desc">Date (newest first)</option>
        <option value="date-asc">Date (oldest first)</option>
        <option value="name-asc">Name (A–Z)</option>
        <option value="size-desc">Size (largest first)</option>
        <option value="size-asc">Size (smallest first)</option>
      </select>
    </div>

    <!-- Search input -->
    <div class="flex items-center gap-2 flex-1 min-w-48">
      <label for="filter-search" class="text-xs section-label uppercase tracking-wide flex-shrink-0 sr-only">Search</label>
      <div class="relative flex-1">
        <svg
          class="absolute left-2.5 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-flint-dark dark:text-flint-light pointer-events-none"
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
          aria-hidden="true"
        >
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2"
            d="M21 21l-4.35-4.35M17 11A6 6 0 1 1 5 11a6 6 0 0 1 12 0z" />
        </svg>
        <input
          id="filter-search"
          type="search"
          bind:value={searchRaw}
          placeholder="Search files..."
          class="w-full pl-8 pr-3 py-2 rounded border border-border-light dark:border-border-dark bg-white dark:bg-graphite text-text-light dark:text-quartz text-sm
                 placeholder:text-flint-dark dark:text-flint-light
                 hover:border-lapis/50 transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
          aria-label="Search files by name"
        />
      </div>
    </div>

    <!-- Clear filters -->
    {#if filterContentType || filterStatus || searchRaw}
      <button
        class="text-xs text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors underline underline-offset-2
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian rounded"
        onclick={() => { filterContentType = ''; filterStatus = ''; searchRaw = ''; }}
        aria-label="Clear all filters"
      >
        Clear filters
      </button>
    {/if}

    <!-- View toggle: List / Grid -->
    <div
      class="ml-auto flex-shrink-0 flex items-center rounded border border-border-light dark:border-border-dark overflow-hidden text-xs"
      role="group"
      aria-label="Asset view layout"
    >
      <button
        onclick={() => viewLayout = 'list'}
        class="px-2.5 py-1.5 min-h-[36px] flex items-center gap-1.5 transition-colors duration-150
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis
               {viewLayout === 'list'
                 ? 'bg-lapis/15 text-lapis dark:text-lapis-light'
                 : 'text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz'}"
        aria-pressed={viewLayout === 'list'}
        title="List view"
        aria-label="Switch to list view"
      >
        <!-- List icon -->
        <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2"
            d="M4 6h16M4 10h16M4 14h16M4 18h16" />
        </svg>
        <span class="hidden sm:inline">List</span>
      </button>
      <button
        onclick={() => viewLayout = 'grid'}
        class="px-2.5 py-1.5 min-h-[36px] flex items-center gap-1.5 border-l border-border-light dark:border-border-dark transition-colors duration-150
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis
               {viewLayout === 'grid'
                 ? 'bg-lapis/15 text-lapis dark:text-lapis-light'
                 : 'text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz'}"
        aria-pressed={viewLayout === 'grid'}
        title="Grid view"
        aria-label="Switch to grid view"
      >
        <!-- Grid icon -->
        <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2"
            d="M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z" />
        </svg>
        <span class="hidden sm:inline">Grid</span>
      </button>
    </div>
  </div>

  <!-- Bulk actions — shown only when eligible assets exist.
       Extracted from the filter bar (JTV-122): batch triggers are
       destructive operations and must not live in a role="search" region. -->
  {#if unsignedAssets.length > 0 || unwatermarkedImages.length > 0}
    <section
      aria-labelledby="bulk-actions-heading"
      class="bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl px-4 py-3 flex flex-wrap items-center gap-3"
    >
      <h2
        id="bulk-actions-heading"
        class="text-xs section-label uppercase tracking-wide flex-shrink-0 mr-1"
      >
        Bulk Actions
      </h2>

      {#if unsignedAssets.length > 0}
        <button
          class="text-xs px-3 py-2 min-h-[44px] inline-flex items-center gap-1.5 rounded border border-lapis/50 text-lapis dark:text-lapis-light hover:bg-lapis/10 transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian flex-shrink-0"
          onclick={openBatchSign}
          aria-label="{selectedAssetIds.size > 0 ? 'Add credentials to selected assets' : 'Add credentials to all unsigned assets'} ({unsignedAssets.length} eligible)"
        >
          <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"
              d="M9 12.75L11.25 15 15 9.75M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
          </svg>
          {selectedAssetIds.size > 0 ? 'Add Credentials to Selected' : 'Add Credentials to All'}
          <span class="inline-flex items-center justify-center min-w-[18px] h-[18px] rounded-full bg-lapis/20 text-lapis dark:text-lapis-light text-[10px] font-medium px-1" aria-hidden="true">
            {unsignedAssets.length}
          </span>
          <span class="sr-only">({unsignedAssets.length} eligible)</span>
        </button>
      {/if}

      {#if V1_SHOW_WATERMARK && unwatermarkedImages.length > 0}
        <button
          class="text-xs px-3 py-2 min-h-[44px] inline-flex items-center gap-1.5 rounded border border-lapis/50 text-lapis dark:text-lapis-light hover:bg-lapis/10 transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian flex-shrink-0"
          onclick={openBatchWatermark}
          aria-label="{selectedAssetIds.size > 0 ? 'Watermark selected images' : 'Watermark all unwatermarked images'} ({unwatermarkedImages.length} eligible)"
        >
          <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"
              d="M9 12.75L11.25 15 15 9.75m-3-7.036A11.959 11.959 0 013.598 6 11.955 11.955 0 010 12c0 6.627 5.373 12 12 12s12-5.373 12-12c0-2.416-.714-4.668-1.952-6.56m-8.048.56A4 4 0 0112 8v4m0 0v4m0-4h4m-4 0H8" />
          </svg>
          {selectedAssetIds.size > 0 ? 'Watermark Selected' : 'Watermark All'}
          <span class="inline-flex items-center justify-center min-w-[18px] h-[18px] rounded-full bg-lapis/20 text-lapis dark:text-lapis-light text-[10px] font-medium px-1" aria-hidden="true">
            {unwatermarkedImages.length}
          </span>
          <span class="sr-only">({unwatermarkedImages.length} eligible)</span>
        </button>
      {/if}
    </section>
  {/if}

  <!-- Batch C2PA sign panel -->
  {#if showBatchSign}
    <div
      bind:this={batchSignPanelEl}
      class="bg-white dark:bg-graphite rounded-lg border border-lapis/30 dark:border-lapis/20 shadow-sm overflow-hidden"
      role="region"
      aria-label="Batch content credential signing panel"
      aria-live="polite"
    >
      <!-- Panel header -->
      <div class="px-5 py-4 border-b border-border-light dark:border-graphite-light/50 flex items-center justify-between gap-4">
        <h2 class="text-base text-text-light dark:text-quartz" tabindex="-1">
          Add Credentials to All
        </h2>
        {#if !batchSignRunning}
          <button
            class="text-xs text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite rounded px-2 py-1 min-h-[44px] inline-flex items-center"
            onclick={closeBatchSign}
            aria-label="Close batch signing panel"
          >
            Close
          </button>
        {/if}
      </div>

      <div class="px-5 py-4">

        <!-- Stage: configuration -->
        {#if !batchSignRunning && !batchSignDone}
          <div class="space-y-4">

            <!-- Eligible asset count -->
            <p class="text-sm muted-help">
              <span class="font-medium text-text-light dark:text-quartz">{unsignedAssets.length}</span>
              {unsignedAssets.length === 1 ? 'image' : 'images'} eligible (not yet signed).
            </p>

            <!-- Creator name input -->
            <div>
              <label
                class="text-xs section-label uppercase tracking-wide"
                for="batch-sign-creator"
              >
                Creator / Rights Holder Name
              </label>
              <input
                id="batch-sign-creator"
                type="text"
                bind:value={batchSignCreatorName}
                placeholder="e.g. Jane Smith / National Archive UK"
                maxlength={128}
                class="w-full mt-1.5 px-3 py-2.5 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian-dark text-text-light dark:text-quartz text-sm
                       placeholder:text-flint-dark dark:text-flint-light
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                aria-describedby="batch-sign-creator-hint"
              />
              <p id="batch-sign-creator-hint" class="mt-1 text-xs muted-help leading-relaxed">
                Written into the manifest as the declared creator. This is a self-attestation: Jura Trace does not verify the name. A third-party validator will display it alongside an "Issuer not trusted" warning until you import a trust-list certificate.
              </p>
            </div>

            <!-- Licence selector -->
            <div>
              <label
                class="text-xs section-label uppercase tracking-wide"
                for="batch-sign-licence"
              >
                Licence
              </label>
              <select
                id="batch-sign-licence"
                bind:value={batchSignLicense}
                class="mt-1.5 w-full rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian-dark text-text-light dark:text-quartz text-sm px-3 py-2.5
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
              >
                <option value="All Rights Reserved">All Rights Reserved</option>
                <option value="CC BY 4.0">CC BY 4.0: Attribution</option>
                <option value="CC BY-SA 4.0">CC BY-SA 4.0: Attribution-ShareAlike</option>
                <option value="CC BY-NC 4.0">CC BY-NC 4.0: Attribution-NonCommercial</option>
                <option value="CC BY-ND 4.0">CC BY-ND 4.0: Attribution-NoDerivatives</option>
                <option value="CC0 1.0">CC0 1.0: Public Domain</option>
              </select>
            </div>

            <!-- Active signing-mode badge — JTV-115. Read-only here;
                 mode is set per-install in Settings. Critical for the
                 Amara persona who must sign in Conformant mode for
                 ICC-tribunal-grade evidence submissions. -->
            <div
              class="rounded-md border px-3 py-2 mb-1 text-xs leading-relaxed
                     {signingMode === 'conformant'
                       ? 'bg-malachite/10 border-malachite/30 text-malachite-dark dark:text-malachite-light'
                       : 'bg-lapis/10 border-lapis/30 text-lapis-dark dark:text-lapis-light'}"
              data-testid="batch-signing-mode-badge"
            >
              <span class="font-semibold">Active signing mode:</span>
              {#if signingMode === 'conformant'}
                Conformant: credentials validate against the C2PA trust list.
              {:else}
                Local Signing: signer shows as
                <code class="font-mono text-[10px]">signingCredential.untrusted</code>
                in external validators. This is expected for Local Signing. The manifest is
                cryptographically valid and proves the file has not changed since you signed it.
                Trust scope is local to this install.
                <a href="/help/bedrock-signing#untrusted" class="underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Why does it show "untrusted"?</a>
                {#if V1_SHOW_CONFORMANT_SIGNING}
                <a
                  href="/settings#signing-mode-heading"
                  class="underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                >Switch to Conformant Signing →</a>{/if}
              {/if}
            </div>

            <!-- Action selector (Generator-track audit item #9 + #11) for
                 the batch panel. Applies to every file in the batch — useful
                 for an institution-wide "we are publishing these" or "we
                 created these" declaration. Mixed batches that need
                 per-file action selection are deferred to v1.0.x. -->
            <fieldset>
              <legend class="text-xs section-label uppercase tracking-wide mb-1.5">
                What is this batch signature recording?
              </legend>
              <div class="space-y-1.5">
                <label class="flex items-start gap-2 cursor-pointer text-sm text-text-light dark:text-quartz leading-snug">
                  <input
                    type="radio"
                    bind:group={batchSelectedAction}
                    value="created"
                    class="mt-0.5 accent-lapis dark:accent-lapis-light focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                  />
                  <span>
                    <span class="font-medium">We created this content</span>
                    <span class="block text-xs muted-help">
                      <code class="font-mono text-[10px]">c2pa.created</code> for every file in this batch (typical archive-stamping workflow).
                    </span>
                    <span class="block text-[11px] text-flint-dark/80 dark:text-flint-light/80 italic mt-0.5">
                      Use this for content your organisation originated, including digital scans of physical artefacts in your collection.
                    </span>
                  </span>
                </label>
                <label class="flex items-start gap-2 cursor-pointer text-sm text-text-light dark:text-quartz leading-snug">
                  <input
                    type="radio"
                    bind:group={batchSelectedAction}
                    value="published"
                    class="mt-0.5 accent-lapis dark:accent-lapis-light focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                  />
                  <span>
                    <span class="font-medium">We are publishing pre-existing content</span>
                    <span class="block text-xs muted-help">
                      <code class="font-mono text-[10px]">c2pa.opened</code> then <code class="font-mono text-[10px]">c2pa.published</code>. Any existing manifest on each source is preserved as a parent ingredient.
                    </span>
                    <span class="block text-[11px] text-flint-dark/80 dark:text-flint-light/80 italic mt-0.5">
                      Use this for content received from third parties (agency photographs, contributor submissions, syndicated press images) where the original creator stays in the chain.
                    </span>
                  </span>
                </label>
              </div>
            </fieldset>
            {#if batchSelectedAction === 'created'}
              <HowMadeFields
                idPrefix="batch-sign"
                batch
                bind:kind={batchHowKind}
                bind:toolChoice={batchHowTool}
                bind:otherTool={batchHowOther}
              />
            {/if}

            <!-- Pre-seal disclosure (Generator-track audit recommendation #10).
                 Mirrors the single-asset panel so batch signers get the same
                 transparency before sealing many files at once. -->
            <div
              class="px-3 py-2 rounded-md border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40 text-xs"
              role="region"
              aria-label="What will be embedded in each manifest"
            >
              <p class="font-medium text-text-light dark:text-quartz mb-1.5">
                What each signature embeds
              </p>
              <ul class="space-y-0.5 muted-help leading-relaxed">
                <li>Signing mode:
                  <span class="text-text-light dark:text-quartz">
                    {signingMode === 'conformant' ? 'Conformant (trust-list anchored)' : 'Local Signing (per-install certificate)'}
                  </span>
                  {#if signingMode !== 'conformant'}
                    <span class="block text-[11px] italic">Credential appears as <code class="font-mono text-[10px]">signingCredential.untrusted</code> in third-party validators. This is expected for Local Signing. The credential still proves the file has not changed since you signed it. <a href="/help/bedrock-signing#untrusted" class="underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Why?</a></span>
                  {/if}
                </li>
                <li>Producer: <span class="text-text-light dark:text-quartz">{batchSignCreatorName.trim() || '(blank)'}</span></li>
                <li>Action: <span class="text-text-light dark:text-quartz">c2pa.{batchSelectedAction}</span>
                  ({batchSelectedAction === 'created' ? 'you created this content' : 'you are publishing pre-existing content'})
                </li>
                <li>Licence: <span class="text-text-light dark:text-quartz">{batchSignLicense}</span></li>
                <li>
                  AI training and data mining:
                  <span class="text-text-light dark:text-quartz">
                    {batchSignLicense === 'CC0 1.0' ? 'Allowed' : 'Not allowed'}
                  </span>
                  {#if batchSignLicense === 'CC0 1.0'}
                    <span class="block mt-0.5 italic">CC0 is a public-domain waiver — it cannot legally prohibit training. The manifest declares this honestly.</span>
                  {/if}
                </li>
                {#if batchSelectedAction === 'created'}
                  <li>How it was made, as you state it: <span class="text-text-light dark:text-quartz">{sourceSummary(batchHowKind)}</span>
                    {#if usesAi(batchHowKind) && toHowMade(batchHowKind!, batchHowTool, batchHowOther).model}
                      (AI tool: {toHowMade(batchHowKind!, batchHowTool, batchHowOther).model})
                    {/if}
                  </li>
                {:else}
                  <li>Source: described by each file's parent ingredient (preserved from any existing manifest)</li>
                {/if}
                {#if signingDisclosure}
                  <li>Claim generator: <span class="text-text-light dark:text-quartz">{signingDisclosure.claim_generator}</span></li>
                  <li>Timestamp authority: <span class="text-text-light dark:text-quartz font-mono text-[11px] break-all">{signingDisclosure.tsa_url ?? 'none. This seal will carry no trusted timestamp, as you chose for Standard mode'}</span></li>
                  <li>Signing certificate (SHA-256): <span class="text-text-light dark:text-quartz font-mono text-[10px] break-all">{signingDisclosure.cert_sha256_fingerprint}</span></li>
                {:else}
                  <li>Software: <span class="text-text-light dark:text-quartz">Jura Trace</span> + timestamp + content hash</li>
                {/if}
              </ul>
            </div>

            <!-- Action buttons -->
            <div class="flex gap-3 pt-1">
              <button
                class="px-5 py-2.5 min-h-[44px] inline-flex items-center gap-2 bg-lapis text-white text-sm rounded hover:bg-lapis-dark dark:hover:bg-lapis-light transition-colors
                       disabled:opacity-50 disabled:cursor-not-allowed
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                onclick={handleBatchSign}
                disabled={!batchSignCreatorName.trim() || unsignedAssets.length === 0 || !batchHowReady}
                aria-label="Begin adding credentials to {unsignedAssets.length} {unsignedAssets.length === 1 ? 'image' : 'images'} in {signingMode === 'conformant' ? 'Conformant' : 'Local'} signing mode"
              >
                Begin Signing
              </button>
              <button
                class="px-4 py-2.5 min-h-[44px] inline-flex items-center text-flint-dark dark:text-flint-light text-sm rounded hover:text-text-light dark:hover:text-quartz transition-colors
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                onclick={closeBatchSign}
              >
                Cancel
              </button>
            </div>
          </div>

        <!-- Stage: in progress -->
        {:else if batchSignRunning}
          <div class="space-y-4" aria-live="polite" aria-atomic="false">
            <p class="text-sm text-text-light dark:text-quartz font-medium">
              Signing {batchSignProgress} of {batchSignTotal} {batchSignTotal === 1 ? 'image' : 'images'}...
            </p>

            <!-- Progress bar -->
            <div class="h-2 bg-gray-200 dark:bg-graphite-light rounded-full overflow-hidden" role="progressbar"
                 aria-valuenow={batchSignProgress} aria-valuemin={0} aria-valuemax={batchSignTotal}
                 aria-label="Signing progress">
              <div
                class="h-full bg-lapis rounded-full motion-safe:transition-all motion-safe:duration-300"
                style="width: {batchSignTotal > 0 ? Math.round((batchSignProgress / batchSignTotal) * 100) : 0}%"
              ></div>
            </div>

            {#if batchSignCurrentFile}
              <p class="text-xs muted-help truncate">
                Signing: <span class="text-text-light dark:text-quartz">{batchSignCurrentFile}</span>
              </p>
            {/if}
            {#if batchSignEta}
              <p class="text-xs muted-help">{batchSignEta}</p>
            {/if}

            <button
              class="px-4 py-2 min-h-[44px] text-sm text-cinnabar-dark dark:text-cinnabar-light border border-cinnabar/30 rounded hover:bg-cinnabar/10 transition-colors
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
              onclick={() => { batchSignCancelled = true; }}
            >
              Cancel
            </button>
          </div>

        <!-- Stage: complete -->
        {:else if batchSignDone}
          <div class="space-y-4" role="status" aria-live="polite">
            <div class="flex items-center gap-3">
              <div class="w-8 h-8 rounded-full bg-malachite/15 flex items-center justify-center flex-shrink-0" aria-hidden="true">
                <svg class="w-4 h-4 text-malachite-dark dark:text-malachite-light" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
                </svg>
              </div>
              <div>
                <p class="text-sm font-medium text-text-light dark:text-quartz">
                  {batchSignCancelled ? 'Signing cancelled' : 'Signing complete'}
                </p>
                <p class="text-xs muted-help mt-0.5">
                  {batchSignSuccessCount} signed successfully{batchSignFailCount > 0 ? `, ${batchSignFailCount} failed` : ''}
                </p>
              </div>
            </div>

            {#if batchSignErrors.length > 0}
              <div>
                <button
                  class="text-xs text-amber-dark dark:text-amber-light hover:underline focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-lapis rounded"
                  onclick={() => { showBatchSignErrors = !showBatchSignErrors; }}
                  aria-expanded={showBatchSignErrors}
                >
                  {showBatchSignErrors ? 'Hide' : 'Show'} {batchSignErrors.length} {batchSignErrors.length === 1 ? 'error' : 'errors'}
                </button>
                {#if showBatchSignErrors}
                  <ul class="mt-2 space-y-1" aria-label="Signing errors">
                    {#each batchSignErrors as err}
                      <li class="text-xs text-cinnabar-dark dark:text-cinnabar-light">
                        <span class="font-medium">{err.fileName}</span>: {err.error}
                      </li>
                    {/each}
                  </ul>
                  <button
                    class="mt-2 text-xs text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz underline focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-lapis rounded"
                    onclick={exportBatchSignErrors}
                  >
                    Download error log
                  </button>
                {/if}
              </div>
            {/if}

            <!-- JTV-126: Sign Remaining — re-opens the config form so the
                 user can resume with the same creator name, useful when
                 signing was cancelled mid-run. Only shown when there are
                 still unsigned assets left. -->
            <div class="flex gap-3">
              {#if unsignedAssets.length > 0}
                <button
                  class="px-4 py-2.5 min-h-[44px] text-sm bg-lapis text-white rounded hover:bg-lapis-dark dark:hover:bg-lapis-light transition-colors
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                  onclick={() => {
                    batchSignDone = false;
                    batchSignRunning = false;
                    batchSignProgress = 0;
                    batchSignSuccessCount = 0;
                    batchSignFailCount = 0;
                    batchSignCancelled = false;
                    batchSignCurrentFile = '';
                    batchSignEta = null;
                    batchSignErrors = [];
                    showBatchSignErrors = false;
                    _batchSignTimes = [];
                  }}
                  aria-label="Sign remaining {unsignedAssets.length} {unsignedAssets.length === 1 ? 'image' : 'images'}"
                >
                  Sign Remaining
                  <span class="ml-1.5 inline-flex items-center justify-center min-w-[18px] h-[18px] rounded-full bg-white/20 text-[10px] font-medium px-1">
                    {unsignedAssets.length}
                  </span>
                </button>
              {/if}
              <button
                class="px-4 py-2.5 min-h-[44px] text-sm text-lapis dark:text-lapis-light border border-lapis/40 rounded hover:bg-lapis/10 transition-colors
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                onclick={closeBatchSign}
              >
                Close
              </button>
            </div>
          </div>
        {/if}
      </div>
    </div>
  {/if}

  <!-- Batch watermark panel -->
  {#if V1_SHOW_WATERMARK && showBatchWatermark}
    <div
      bind:this={batchWatermarkPanelEl}
      class="bg-white dark:bg-graphite rounded-lg border border-lapis/30 dark:border-lapis/20 shadow-sm overflow-hidden"
      role="region"
      aria-label="Batch watermark panel"
      aria-live="polite"
    >
      <!-- Panel header -->
      <div class="px-5 py-4 border-b border-border-light dark:border-graphite-light/50 flex items-center justify-between gap-4">
        <div class="flex items-center gap-1.5">
          <h2 class="text-base text-text-light dark:text-quartz" tabindex="-1">
            Watermark All Images
          </h2>
          <ContextualHelpLink href="/help/protect#watermarking" label="Learn about invisible watermarking" />
        </div>
        {#if !batchRunning}
          <button
            class="text-xs text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite rounded px-2 py-1 min-h-[44px] inline-flex items-center"
            onclick={closeBatchWatermark}
            aria-label="Close batch watermark panel"
          >
            Close
          </button>
        {/if}
      </div>

      <div class="px-5 py-4">

        <!-- Stage: configuration -->
        {#if !batchRunning && !batchDone}
          <div class="space-y-4">

            <!-- Eligible image count -->
            <p class="text-sm muted-help">
              <span class="font-medium text-text-light dark:text-quartz">{unwatermarkedImages.length}</span>
              {unwatermarkedImages.length === 1 ? 'image' : 'images'} eligible (not yet watermarked).
            </p>

            <!-- Institution name input -->
            <div>
              <label
                class="text-xs section-label uppercase tracking-wide"
                for="batch-watermark-payload"
              >
                Organisation Name or Identifier
              </label>
              <input
                id="batch-watermark-payload"
                type="text"
                bind:value={batchPayload}
                placeholder="e.g. National Archive UK, 2026"
                maxlength={64}
                class="w-full mt-1.5 px-3 py-2.5 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian-dark text-text-light dark:text-quartz text-sm
                       placeholder:text-flint-dark dark:text-flint-light
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                aria-describedby="batch-payload-hint"
              />
              <p id="batch-payload-hint" class="mt-1 text-xs muted-help">
                Encoded invisibly into each file. Maximum 64 characters.
              </p>
            </div>

            <!-- Strength selector -->
            <fieldset>
              <legend class="text-xs section-label uppercase tracking-wide mb-2">
                Embedding Strength
              </legend>
              <div class="flex gap-2">
                {#each [
                  { value: 1, label: 'Low' },
                  { value: 2, label: 'Medium' },
                  { value: 3, label: 'High' },
                ] as opt (opt.value)}
                  <button
                    type="button"
                    class="flex-1 min-h-[44px] px-3 py-2 text-sm rounded border transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite
                           {batchStrength === opt.value
                             ? 'border-lapis bg-lapis/10 text-lapis dark:text-lapis-light font-medium'
                             : 'border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light hover:border-lapis/50 hover:text-text-light dark:hover:text-quartz'}"
                    onclick={() => batchStrength = opt.value}
                    aria-pressed={batchStrength === opt.value}
                  >
                    {opt.label}
                  </button>
                {/each}
              </div>

              <!-- Live explainer — updates to match the selected strength.
                   Rewritten 2026-04-28 (JTV-117) to ground claims in
                   PSNR/SSIM and remove overstated robustness language
                   (cropping/screenshot survival was not defensible). -->
              <p
                class="mt-2 text-xs muted-help leading-relaxed"
                aria-live="polite"
              >
                {#if batchStrength === 1}
                  <strong class="text-text-light dark:text-quartz">Low:</strong>
                  PSNR ≈ 48 dB, SSIM &gt; 0.99, imperceptible on all content.
                  Fragile: does not survive JPEG re-saves below quality 75. Use
                  for archival originals that stay in your own storage.
                {:else if batchStrength === 2}
                  <strong class="text-text-light dark:text-quartz">Medium (recommended):</strong>
                  PSNR ≈ 42 dB, SSIM &gt; 0.98, imperceptible on ordinary
                  content. Survives JPEG re-saves at quality 75+ and routine
                  platform re-encoding.
                {:else}
                  <strong class="text-text-light dark:text-quartz">High:</strong>
                  PSNR ≈ 36 dB, SSIM &gt; 0.96, imperceptible on most content,
                  faintly visible on smooth gradients under magnification.
                  Survives JPEG re-saves at quality 50+ and multi-platform
                  forwarding.
                {/if}
              </p>

              <!-- Limits — common to all strengths. JTV-117. -->
              <div class="mt-2 px-3 py-2 rounded border border-amber/30 bg-amber/5 text-[11px] text-amber-dark dark:text-amber-light leading-relaxed">
                <strong class="font-semibold">Limits, common to all strengths.</strong>
                Frequency-domain watermarks do <em>not</em> survive: screenshots,
                geometric cropping greater than ~10% of any edge, AI image-to-image
                regeneration, or adversarial removal. They are an attribution
                signal, not a tamper-proof seal.
              </div>

              <!-- Expandable trade-off explanation -->
              <details class="mt-2 group">
                <summary class="text-xs text-lapis dark:text-lapis-light cursor-pointer inline-flex items-center gap-1 hover:underline underline-offset-2
                                focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded px-1 list-none">
                  <svg class="w-3 h-3 transition-transform group-open:rotate-90"
                       fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
                  </svg>
                  How the strengths differ
                </summary>
                <div class="mt-2 p-3 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian/30 text-xs text-flint-dark dark:text-flint-light leading-relaxed space-y-1.5">
                  <p>
                    Strength controls the magnitude of singular-value perturbation
                    in the DCT-of-DWT-LL subband (DWT-DCT-SVD; Cox, Miller &amp;
                    Bloom, <em>Digital Watermarking</em> 2nd ed., 2008). Higher
                    strength shifts more energy into mid-frequency bands, raising
                    survival against re-compression but lowering structural
                    similarity (SSIM).
                  </p>
                  <ul class="list-disc pl-5 space-y-1">
                    <li><strong class="text-text-light dark:text-quartz">Low:</strong> PSNR ≈ 48 dB, SSIM &gt; 0.99, fragile against JPEG &lt; 75</li>
                    <li><strong class="text-text-light dark:text-quartz">Medium:</strong> PSNR ≈ 42 dB, SSIM &gt; 0.98, survives JPEG ≥ 75, typical platform re-encoding</li>
                    <li><strong class="text-text-light dark:text-quartz">High:</strong> PSNR ≈ 36 dB, SSIM &gt; 0.96, survives JPEG ≥ 50, multi-platform forwarding</li>
                  </ul>
                  <p class="text-[11px] italic">
                    Output is always written as a new PNG file alongside the
                    original. JPEG inputs are decoded, watermarked, and saved
                    as PNG.
                  </p>
                </div>
              </details>
            </fieldset>

            <!-- PNG-output advisory before Embed (JTV-118).
                 watermark.rs:152 forces .png output; users dropping
                 JPEG/TIFF/HEIC files would otherwise be surprised
                 only after the operation runs. -->
            <p class="text-[11px] muted-help pt-1" data-testid="batch-watermark-png-notice">
              <span class="font-semibold text-text-light dark:text-quartz">Output:</span>
              every watermarked file is saved as a new PNG alongside the
              original. Originals are not modified.
            </p>

            <!-- Action buttons -->
            <div class="flex gap-3 pt-1">
              <button
                class="px-5 py-2.5 min-h-[44px] inline-flex items-center gap-2 bg-lapis text-white text-sm rounded hover:bg-lapis-dark dark:hover:bg-lapis-light transition-colors
                       disabled:opacity-50 disabled:cursor-not-allowed
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                onclick={handleBatchWatermark}
                disabled={!batchPayload.trim() || unwatermarkedImages.length === 0}
                aria-label="Begin watermarking {unwatermarkedImages.length} {unwatermarkedImages.length === 1 ? 'image' : 'images'}, output saved as PNG alongside original"
              >
                Begin Watermarking
              </button>
              <button
                class="px-4 py-2.5 min-h-[44px] inline-flex items-center text-flint-dark dark:text-flint-light text-sm rounded hover:text-text-light dark:hover:text-quartz transition-colors
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                onclick={closeBatchWatermark}
              >
                Cancel
              </button>
            </div>
          </div>

        <!-- Stage: in progress -->
        {:else if batchRunning}
          <div class="space-y-4" aria-live="polite" aria-atomic="false">
            <!-- Progress status label -->
            <p class="text-sm text-text-light dark:text-quartz font-medium">
              Watermarking {batchProgress} of {batchTotal} {batchTotal === 1 ? 'image' : 'images'}...
            </p>

            <!-- Current file name + ETA -->
            {#if batchCurrentFile}
              <p class="text-xs muted-help truncate" aria-live="polite">
                Current: <span class="text-text-light dark:text-quartz">{batchCurrentFile}</span>
                {#if batchEta}
                  <span class="ml-2 muted-help">{batchEta}</span>
                {/if}
              </p>
            {/if}

            <!-- Progress bar -->
            <div
              class="h-1.5 w-full rounded-full bg-gray-200 dark:bg-graphite-light overflow-hidden"
              role="progressbar"
              aria-valuenow={batchProgress}
              aria-valuemin={0}
              aria-valuemax={batchTotal}
              aria-label="Batch watermarking progress"
            >
              <div
                class="h-full bg-lapis dark:bg-lapis-light rounded-full motion-safe:transition-all motion-safe:duration-200"
                style="width: {batchTotal > 0 ? Math.round((batchProgress / batchTotal) * 100) : 0}%"
              ></div>
            </div>

            <!-- Cancel -->
            <button
              class="px-4 py-2.5 min-h-[44px] inline-flex items-center text-flint-dark dark:text-flint-light text-sm rounded border border-border-light dark:border-border-dark hover:text-text-light dark:hover:text-quartz hover:border-cinnabar/50 transition-colors
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
              onclick={() => batchCancelled = true}
              aria-label="Cancel batch watermarking after current file completes"
            >
              Stop after Current File
            </button>

            {#if batchCancelled}
              <p class="text-xs text-amber-dark dark:text-amber-light" role="status" aria-live="polite">
                Cancelling after current file...
              </p>
            {/if}
          </div>

        <!-- Stage: complete -->
        {:else if batchDone}
          <div class="space-y-4">
            {#if batchFailCount === 0}
              <div
                class="px-4 py-3 rounded-md bg-malachite/10 border border-malachite/30 text-sm text-malachite-dark dark:text-malachite-light"
                role="status"
                aria-live="polite"
              >
                <span class="font-medium">Complete.</span>
                {batchSuccessCount} {batchSuccessCount === 1 ? 'image' : 'images'} watermarked successfully.
                {#if batchCancelled}
                  <span class="block mt-0.5 text-xs opacity-80">Stopped early by request.</span>
                {/if}
              </div>
            {:else if batchSuccessCount === 0}
              <div
                class="px-4 py-3 rounded-md bg-cinnabar/10 border border-cinnabar/30 text-sm text-cinnabar-dark dark:text-cinnabar-light"
                role="alert"
                aria-live="assertive"
              >
                <span class="font-medium">No images watermarked.</span>
                {batchFailCount} {batchFailCount === 1 ? 'file' : 'files'} failed.
              </div>
            {:else}
              <div
                class="px-4 py-3 rounded-md bg-amber/10 border border-amber/30 text-sm text-amber-dark dark:text-amber-light"
                role="status"
                aria-live="polite"
              >
                <span class="font-medium">Partial success.</span>
                {batchSuccessCount} succeeded, {batchFailCount} failed.
                {#if batchCancelled}
                  <span class="block mt-0.5 text-xs opacity-80">Stopped early by request.</span>
                {/if}
              </div>
            {/if}

            <!-- Per-file error list (dismissible) -->
            {#if batchErrors.length > 0}
              <div class="space-y-2">
                <button
                  class="text-xs text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                  onclick={() => showBatchErrors = !showBatchErrors}
                  aria-expanded={showBatchErrors}
                  aria-controls="batch-error-list"
                >
                  {showBatchErrors ? 'Hide' : 'Show'} {batchErrors.length} failed {batchErrors.length === 1 ? 'file' : 'files'}
                </button>

                {#if showBatchErrors}
                  <ul id="batch-error-list" aria-label="Failed watermark files" class="text-xs space-y-1 max-h-32 overflow-y-auto rounded border border-border-light dark:border-border-dark p-2 bg-white/50 dark:bg-obsidian/50">
                    {#each batchErrors as err}
                      <li class="flex gap-2">
                        <span class="text-text-light dark:text-quartz truncate flex-1">{err.fileName}</span>
                        <span class="text-cinnabar-dark dark:text-cinnabar-light flex-shrink-0">{err.error}</span>
                      </li>
                    {/each}
                  </ul>

                  <button
                    class="text-xs text-lapis dark:text-lapis-light hover:text-lapis-dark dark:hover:text-lapis transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded min-h-[24px]"
                    onclick={exportBatchErrors}
                    aria-label="Export failed watermark files as CSV"
                  >
                    Export errors as CSV
                  </button>
                {/if}
              </div>
            {/if}

            <!-- JTV-126: Watermark Remaining — reset to config form so the
                 user can resume after a cancelled run. -->
            <div class="flex gap-3">
              {#if unwatermarkedImages.length > 0}
                <button
                  class="px-4 py-2.5 min-h-[44px] text-sm bg-lapis text-white rounded hover:bg-lapis-dark dark:hover:bg-lapis-light transition-colors
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite inline-flex items-center"
                  onclick={() => {
                    batchDone = false;
                    batchRunning = false;
                    batchProgress = 0;
                    batchSuccessCount = 0;
                    batchFailCount = 0;
                    batchCancelled = false;
                    batchCurrentFile = '';
                    batchEta = null;
                    batchErrors = [];
                    showBatchErrors = false;
                    _batchTimes = [];
                  }}
                  aria-label="Watermark remaining {unwatermarkedImages.length} {unwatermarkedImages.length === 1 ? 'image' : 'images'}"
                >
                  Watermark Remaining
                  <span class="ml-1.5 inline-flex items-center justify-center min-w-[18px] h-[18px] rounded-full bg-white/20 text-[10px] font-medium px-1">
                    {unwatermarkedImages.length}
                  </span>
                </button>
              {/if}
              <button
                class="px-5 py-2.5 min-h-[44px] inline-flex items-center bg-lapis text-white text-sm rounded hover:bg-lapis-dark dark:hover:bg-lapis-light transition-colors
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                onclick={closeBatchWatermark}
              >
                Done
              </button>
            </div>
          </div>
        {/if}

      </div>
    </div>
  {/if}

  <!-- Asset list -->
  {#if displayedAssets.length === 0 && importingCount === 0}
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark p-10 text-center">
      {#if filterContentType || filterStatus || searchRaw}
        <p class="muted-help">No assets match the current filters.</p>
        <button
          class="mt-3 text-sm text-lapis dark:text-lapis-light hover:text-lapis-dark dark:hover:text-lapis transition-colors underline underline-offset-2
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian rounded"
          onclick={() => { filterContentType = ''; filterStatus = ''; searchRaw = ''; }}
        >
          Clear filters
        </button>
      {:else}
        <div class="max-w-md mx-auto">
          <h2
            class="font-heading text-xl font-normal text-text-light dark:text-quartz mb-3"
            style="letter-spacing: -0.01em;"
          >
            Your collection is empty
          </h2>
          <div class="earth-line mb-5" aria-hidden="true"></div>
          <p class="text-sm muted-help leading-relaxed mb-2">
            Import images to catalogue them, generate a perceptual fingerprint for reuse detection, and then add Content Credentials to establish provenance.
          </p>
          <p class="text-sm text-text-light dark:text-quartz leading-relaxed mb-5">
            Drop files above or click to browse. JPEG, PNG, TIFF, and WebP are supported.
          </p>
          <button
            class="inline-flex items-center gap-2 px-6 py-3 min-h-[44px] bg-lapis text-white text-sm rounded hover:bg-lapis-dark dark:hover:bg-lapis-light transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
            onclick={handleFilePicker}
            aria-label="Import files, open file browser"
          >
            <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"
                d="M12 16V4m0 0L8 8m4-4l4 4M4 14v4a2 2 0 002 2h12a2 2 0 002-2v-4" />
            </svg>
            Import Files
          </button>
        </div>
      {/if}
    </div>

  {:else if displayedAssets.length > 0}

    <!-- ── Selection toolbar (JTV-203) ──────────────────────────────
         Appears when the user has at least one asset selected via the
         row checkboxes. Bulk actions (Add Credentials, Watermark when
         enabled, Remove) become selection-scoped: openBatchSign +
         openBatchWatermark already read from unsignedAssets /
         unwatermarkedImages which honour the selection filter. -->
    {#if selectedAssetIds.size > 0}
      <div
        class="mb-3 px-4 py-3 rounded-lg border border-lapis/40 bg-lapis/5 dark:bg-lapis/10
               flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3"
        role="toolbar"
        aria-label="Actions for selected assets"
        aria-live="polite"
      >
        <p class="text-sm text-text-light dark:text-quartz">
          <span class="font-medium">{selectedAssetIds.size}</span>
          {selectedAssetIds.size === 1 ? 'asset' : 'assets'} selected.
          {#if unsignedAssets.length < selectedAssetIds.size}
            <span class="text-xs muted-help">
              ({unsignedAssets.length} eligible for signing)
            </span>
          {/if}
        </p>
        <div class="flex flex-wrap gap-2">
          {#if unsignedAssets.length > 0}
            <button
              type="button"
              onclick={openBatchSign}
              class="px-3 py-1.5 min-h-[36px] text-sm rounded border border-lapis/60 text-lapis dark:text-lapis-light hover:bg-lapis/15 transition-colors
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1"
            >
              Add credentials to {unsignedAssets.length}
            </button>
          {/if}
          {#if V1_SHOW_WATERMARK && unwatermarkedImages.length > 0}
            <button
              type="button"
              onclick={openBatchWatermark}
              class="px-3 py-1.5 min-h-[36px] text-sm rounded border border-lapis/60 text-lapis dark:text-lapis-light hover:bg-lapis/15 transition-colors
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1"
            >
              Watermark {unwatermarkedImages.length}
            </button>
          {/if}
          <button
            type="button"
            onclick={() => { bulkDeleteConfirmOpen = true; }}
            class="px-3 py-1.5 min-h-[36px] text-sm rounded border border-cinnabar/50 text-cinnabar-dark dark:text-cinnabar-light hover:bg-cinnabar/10 transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar focus-visible:ring-offset-1"
          >
            Remove from library
          </button>
          <button
            type="button"
            onclick={clearSelection}
            class="px-3 py-1.5 min-h-[36px] text-sm rounded text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1"
          >
            Clear selection
          </button>
        </div>
      </div>
    {/if}

    <!-- ── Grid view ──────────────────────────────────────────────── -->
    {#if viewLayout === 'grid'}
      <div
        class="grid gap-3"
        style="grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));"
        role="list"
        aria-label="Asset grid"
      >
        {#each displayedAssets as asset (asset.assetId)}
          <div role="listitem" use:loadThumbnailEffect={asset}>
            <button
              class="w-full flex flex-col rounded-lg border overflow-hidden text-left transition-all duration-150 group
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian
                     {selectedAsset?.assetId === asset.assetId
                       ? 'border-lapis bg-lapis/5 dark:bg-lapis/10'
                       : 'border-border-light dark:border-border-dark bg-white dark:bg-graphite hover:border-lapis/50 hover:shadow-sm'}"
              onclick={() => selectAsset(asset)}
              aria-expanded={selectedAsset?.assetId === asset.assetId}
              aria-label="View details for {asset.fileName}"
            >
              <!-- Thumbnail -->
              <div class="w-full aspect-square bg-gray-100 dark:bg-graphite-light flex items-center justify-center overflow-hidden relative">
                {#if asset.contentType === 'image' && thumbnailUrls[asset.assetId]}
                  <img
                    src={thumbnailUrls[asset.assetId]}
                    alt=""
                    class="w-full h-full object-cover transition-transform duration-200 group-hover:scale-105"
                    loading="lazy"
                    onerror={() => { thumbnailUrls = { ...thumbnailUrls, [asset.assetId]: '' }; }}
                  />
                {:else}
                  <span class="text-xl font-mono section-label uppercase">
                    {asset.fileName.split('.').pop()?.slice(0, 4) ?? contentTypeIcon(asset.contentType)}
                  </span>
                {/if}
                <!-- Status badge overlay (item 4 dot truth + item 2 fingerprint chip) -->
                {#if asset.c2paSigned}
                  <span
                    class="absolute top-1.5 right-1.5 w-5 h-5 rounded-full bg-malachite/90 flex items-center justify-center"
                    title="Signed"
                    aria-label="Content credential signed"
                  >
                    <svg class="w-3 h-3 text-white" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2.5" d="M5 13l4 4L19 7" />
                    </svg>
                  </span>
                {:else if fingerprintPending.has(asset.assetId)}
                  <span
                    class="absolute top-1.5 right-1.5 px-1.5 py-0.5 rounded bg-lapis/80 text-white text-[9px] leading-tight"
                    aria-label="Fingerprinting in progress"
                  >Hashing</span>
                {:else if fingerprintFailed.has(asset.assetId)}
                  <span
                    class="absolute top-1.5 right-1.5 px-1.5 py-0.5 rounded bg-amber/80 text-white text-[9px] leading-tight"
                    aria-label="Fingerprint failed"
                  >FP fail</span>
                {:else if asset.fingerprinted}
                  <!-- Lapis dot: catalogued but not signed -->
                  <span
                    class="absolute top-1.5 right-1.5 w-3 h-3 rounded-full bg-lapis/80"
                    title="Catalogued"
                    aria-label="Catalogued"
                  ></span>
                {/if}
              </div>
              <!-- Filename -->
              <div class="px-2 py-2 w-full min-w-0">
                <p class="text-xs text-text-light dark:text-quartz truncate leading-tight" title={asset.fileName}>
                  {asset.fileName}
                </p>
                <p class="text-[10px] muted-help mt-0.5 truncate">{formatFileSize(asset.fileSize)}</p>
              </div>
            </button>

            <!-- Expanded detail panel for grid selected asset -->
            {#if selectedAsset?.assetId === asset.assetId}
              {@const meta = getMetadata(asset)}
              <div
                class="mt-1 rounded-lg border border-lapis/30 bg-gray-50 dark:bg-obsidian-dark/50 p-3 text-xs space-y-1.5"
                role="region"
                aria-label="Asset details for {asset.fileName}"
              >
                <p class="muted-help truncate" title={asset.filePath}>{asset.filePath}</p>
                {#if asset.width && asset.height}
                  <p class="text-text-light dark:text-quartz">{asset.width} &times; {asset.height} px</p>
                {/if}
                {#if meta?.cameraMake || meta?.cameraModel}
                  <p class="muted-help">{[meta.cameraMake, meta.cameraModel].filter(Boolean).join(' ')}</p>
                {/if}
                <!-- Quick action buttons -->
                <div class="flex flex-wrap gap-1.5 pt-1">
                  {#if !asset.c2paSigned && canSignC2pa(asset)}
                    <button
                      class="text-[10px] px-2 py-1 min-h-[28px] rounded border border-lapis/50 text-lapis dark:text-lapis-light hover:bg-lapis/10 transition-colors
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1"
                      onclick={() => openSigningPanel(asset.assetId, getMetadata(asset)?.artist ?? null)}
                      aria-label="Add content credential to {asset.fileName}"
                    >
                      Sign
                    </button>
                  {/if}
                  {#if V1_SHOW_WATERMARK && !asset.watermarked && canWatermark(asset)}
                    <button
                      class="text-[10px] px-2 py-1 min-h-[28px] rounded border border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light hover:border-lapis/50 hover:text-lapis dark:hover:text-lapis dark:text-lapis-light transition-colors
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1"
                      onclick={() => { watermarkAssetId = asset.assetId; }}
                      aria-label="Watermark {asset.fileName}"
                    >
                      Watermark
                    </button>
                  {/if}
                  {#if confirmDeleteId === asset.assetId}
                    <button
                      class="text-[10px] px-2 py-1 min-h-[28px] rounded border border-cinnabar bg-cinnabar text-white hover:bg-cinnabar/80 transition-colors
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar focus-visible:ring-offset-1"
                      onclick={() => handleDelete(asset.assetId)}
                      aria-label="Confirm deletion of {asset.fileName}"
                    >
                      Confirm
                    </button>
                    <button
                      class="text-[10px] px-2 py-1 min-h-[28px] rounded border border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light hover:border-lapis/50 transition-colors
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1"
                      onclick={() => { confirmDeleteId = null; }}
                      aria-label="Cancel deletion of {asset.fileName}"
                    >
                      Cancel
                    </button>
                  {:else}
                    <button
                      class="text-[10px] px-2 py-1 min-h-[28px] rounded border border-cinnabar/30 text-cinnabar-dark dark:text-cinnabar-light hover:bg-cinnabar/10 transition-colors
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar focus-visible:ring-offset-1"
                      onclick={() => { confirmDeleteId = asset.assetId; }}
                      aria-label="Delete {asset.fileName}"
                    >
                      Delete
                    </button>
                  {/if}
                </div>
              </div>
            {/if}
          </div>
        {/each}
      </div>

    {:else}

    <!-- ── List view (default) ─────────────────────────────────────── -->
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark overflow-hidden">

      <!-- Column headers (sortable) — desktop only.
           JTV-203: leading flex wrapper hosts a 44 px checkbox column +
           the existing 5-column grid that aligns with each row's grid. -->
      <div
        class="hidden sm:flex items-center border-b border-border-light dark:border-border-dark text-xs text-flint-dark dark:text-flint-light uppercase tracking-wide"
        role="row"
        aria-label="Asset list column headers"
      >
        <!-- Select-all-visible checkbox (44 px column matching the rows) -->
        <label
          class="flex items-center justify-center cursor-pointer w-11 h-10 flex-shrink-0"
          title={allVisibleSelected ? 'Clear selection' : 'Select all visible'}
        >
          <input
            type="checkbox"
            checked={allVisibleSelected}
            indeterminate={someVisibleSelected}
            onchange={() => allVisibleSelected ? clearSelection() : selectAllVisible()}
            class="w-4 h-4 rounded border-flint cursor-pointer accent-lapis"
            aria-label={allVisibleSelected ? 'Clear all selections' : 'Select all visible assets'}
          />
        </label>
        <div class="flex-1 min-w-0 grid grid-cols-[1fr_80px_220px_90px_130px] gap-4 px-4 py-2">
        <!-- File Name -->
        <button
          class="flex items-center gap-1 text-left hover:text-text-light dark:hover:text-quartz transition-colors select-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite rounded-sm
                 {sortKey === 'fileName' ? 'text-text-light dark:text-quartz' : ''}"
          onclick={() => handleSort('fileName')}
          aria-label={sortKey === 'fileName'
            ? `Sort by file name, currently ${sortDir === 'asc' ? 'ascending' : 'descending'}`
            : 'Sort by file name'}
        >
          <span>File</span>
          {#if sortKey === 'fileName'}
            <span aria-hidden="true" class="text-lapis dark:text-lapis-light font-normal normal-case tracking-normal">
              {sortDir === 'asc' ? '↑' : '↓'}
            </span>
          {/if}
        </button>

        <!-- Type (non-sortable label) -->
        <span role="columnheader">Type</span>

        <!-- Status (non-sortable label) -->
        <span role="columnheader">Status</span>

        <!-- File Size -->
        <button
          class="flex items-center gap-1 text-left hover:text-text-light dark:hover:text-quartz transition-colors select-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite rounded-sm
                 {sortKey === 'fileSize' ? 'text-text-light dark:text-quartz' : ''}"
          onclick={() => handleSort('fileSize')}
          aria-label={sortKey === 'fileSize'
            ? `Sort by file size, currently ${sortDir === 'asc' ? 'ascending' : 'descending'}`
            : 'Sort by file size'}
        >
          <span>Size</span>
          {#if sortKey === 'fileSize'}
            <span aria-hidden="true" class="text-lapis dark:text-lapis-light font-normal normal-case tracking-normal">
              {sortDir === 'asc' ? '↑' : '↓'}
            </span>
          {/if}
        </button>

        <!-- Date -->
        <button
          class="flex items-center gap-1 text-left hover:text-text-light dark:hover:text-quartz transition-colors select-none
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite rounded-sm
                 {sortKey === 'createdAt' ? 'text-text-light dark:text-quartz' : ''}"
          onclick={() => handleSort('createdAt')}
          aria-label={sortKey === 'createdAt'
            ? `Sort by import date, currently ${sortDir === 'asc' ? 'ascending' : 'descending'}`
            : 'Sort by import date'}
        >
          <span>Imported</span>
          {#if sortKey === 'createdAt'}
            <span aria-hidden="true" class="text-lapis dark:text-lapis-light font-normal normal-case tracking-normal">
              {sortDir === 'asc' ? '↑' : '↓'}
            </span>
          {/if}
        </button>
        </div>
      </div>

      <!-- Rows -->
      {#each displayedAssets as asset (asset.assetId)}
        <!-- Mobile card row with leading checkbox -->
        <div
          class="sm:hidden flex items-start gap-2 px-4 py-3 border-b border-border-light/50 dark:border-graphite-light/50
                 {selectedAssetIds.has(asset.assetId) ? 'bg-lapis/5 dark:bg-lapis/10' : ''}"
        >
          <label
            class="flex items-center justify-center cursor-pointer min-h-[44px] min-w-[44px] flex-shrink-0 -ml-2"
          >
            <input
              type="checkbox"
              checked={selectedAssetIds.has(asset.assetId)}
              onclick={(e) => toggleAssetSelection(asset.assetId, e as unknown as MouseEvent)}
              class="w-4 h-4 rounded border-flint cursor-pointer accent-lapis"
              aria-label="Select {asset.fileName}"
            />
          </label>
        <button
          class="flex-1 min-w-0 flex flex-col hover:bg-gray-50 dark:hover:bg-graphite-light/30 transition-colors text-left rounded focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis
                 {selectedAsset?.assetId === asset.assetId ? 'bg-lapis/10 border-l-2 border-l-lapis' : ''}"
          onclick={() => selectAsset(asset)}
          aria-expanded={selectedAsset?.assetId === asset.assetId}
          aria-label="View details for {asset.fileName}"
        >
          <div class="flex items-center gap-2">
            <span class="text-xs font-mono px-1.5 py-0.5 rounded bg-gray-100 dark:bg-graphite-light text-text-light dark:text-flint-light flex-shrink-0" aria-hidden="true">{contentTypeIcon(asset.contentType)}</span>
            <p class="text-sm text-text-light dark:text-quartz truncate flex-1">{asset.fileName}</p>
            {#if asset.c2paSigned}
              <span class="text-xs px-1.5 py-0.5 rounded bg-malachite/15 text-malachite-dark dark:text-malachite-light flex-shrink-0">Signed</span>
            {/if}
            {#if asset.watermarked}
              <span class="text-xs px-1.5 py-0.5 rounded bg-lapis/15 text-lapis dark:text-lapis-light flex-shrink-0">Watermarked</span>
            {/if}
          </div>
          <div class="flex items-center gap-3 mt-1.5 text-xs muted-help">
            <span>{asset.mimeType}</span>
            <span>{formatFileSize(asset.fileSize)}</span>
            <span>{new Date(asset.createdAt).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })}</span>
          </div>
        </button>
        </div>

        <!-- Desktop row with leading checkbox -->
        <div
          class="hidden sm:flex items-stretch border-b border-border-light/50 dark:border-graphite-light/50
                 {selectedAssetIds.has(asset.assetId) ? 'bg-lapis/5 dark:bg-lapis/10' : ''}"
        >
          <label
            class="flex items-center justify-center cursor-pointer w-11 flex-shrink-0"
          >
            <input
              type="checkbox"
              checked={selectedAssetIds.has(asset.assetId)}
              onclick={(e) => toggleAssetSelection(asset.assetId, e as unknown as MouseEvent)}
              class="w-4 h-4 rounded border-flint cursor-pointer accent-lapis"
              aria-label="Select {asset.fileName}"
            />
          </label>
        <button
          class="flex-1 min-w-0 grid grid-cols-[1fr_80px_220px_90px_130px] gap-4 px-4 py-3
                 hover:bg-gray-50 dark:hover:bg-graphite-light/30 transition-colors text-left
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis
                 {selectedAsset?.assetId === asset.assetId
                   ? 'bg-lapis/10 border-l-2 border-l-lapis'
                   : ''}"
          onclick={() => selectAsset(asset)}
          aria-expanded={selectedAsset?.assetId === asset.assetId}
          aria-label="View details for {asset.fileName}"
        >
          <div class="flex items-center gap-3 min-w-0" use:loadThumbnailEffect={asset}>
            <!-- Thumbnail or type badge -->
            <div
              class="w-10 h-10 rounded overflow-hidden flex-shrink-0 bg-gray-100 dark:bg-graphite-light flex items-center justify-center"
              aria-hidden="true"
            >
              {#if asset.contentType === 'image' && thumbnailUrls[asset.assetId]}
                <img
                  src={thumbnailUrls[asset.assetId]}
                  alt=""
                  class="w-full h-full object-cover"
                  loading="lazy"
                  onerror={() => {
                    thumbnailUrls = { ...thumbnailUrls, [asset.assetId]: '' };
                  }}
                />
              {:else}
                <span class="text-xs font-mono text-text-light dark:text-flint-light uppercase">
                  {asset.fileName.split('.').pop()?.slice(0, 4) ?? contentTypeIcon(asset.contentType)}
                </span>
              {/if}
            </div>
            <div class="min-w-0">
              <p class="text-sm text-text-light dark:text-quartz truncate">{asset.fileName}</p>
              <p class="text-xs muted-help truncate">{asset.mimeType}</p>
            </div>
          </div>

          <span class="text-sm muted-help self-center">
            {CONTENT_TYPE_LABELS[asset.contentType] || asset.contentType}
          </span>

          <!-- Status cell: leading dot + badges + optional signing-mode badge.
               JTV-124: aligns with the DetectorRow [icon · name · badges] pattern.
               Item 4 dot truth fix:
                 malachite = c2paSigned
                 lapis     = fingerprinted && !c2paSigned (Catalogued)
                 amber     = !fingerprinted && !c2paSigned (no data yet)
               Item 2 fingerprint chip: shown when asset is in fingerprintPending
               or fingerprintFailed sets. -->
          <div class="self-center flex items-center gap-2 flex-wrap" aria-label="Protection status">
            <!-- 10×10 status dot -->
            <span
              class="w-2.5 h-2.5 rounded-full flex-shrink-0
                     {asset.c2paSigned
                       ? 'bg-malachite dark:bg-malachite-light'
                       : asset.fingerprinted
                         ? 'bg-lapis dark:bg-lapis-light'
                         : 'bg-amber dark:bg-amber-light'}"
              aria-hidden="true"
            ></span>

            {#if asset.c2paSigned}
              <span class="text-[10px] px-1.5 py-0.5 rounded bg-malachite/15 text-malachite-dark dark:text-malachite-light leading-tight">Signed</span>
              <span
                class="text-[10px] px-1.5 py-0.5 rounded bg-lapis/10 text-lapis-dark dark:text-lapis-light leading-tight"
                title="Signing mode used when this credential was created"
              >
                {signingMode === 'conformant' ? 'Conformant' : 'Local'}
              </span>
            {:else if asset.fingerprinted}
              <span class="text-[10px] px-1.5 py-0.5 rounded bg-lapis/15 text-lapis dark:text-lapis-light leading-tight">Catalogued</span>
            {:else if fingerprintPending.has(asset.assetId)}
              <span class="text-[10px] px-1.5 py-0.5 rounded bg-lapis/10 text-lapis dark:text-lapis-light leading-tight italic">Fingerprinting...</span>
            {:else if fingerprintFailed.has(asset.assetId)}
              <span class="text-[10px] px-1.5 py-0.5 rounded bg-amber/15 text-amber-dark dark:text-amber-light leading-tight">Fingerprint failed</span>
            {:else}
              <span class="text-[10px] muted-help italic">Not catalogued</span>
            {/if}
            {#if asset.watermarked}
              <span class="text-[10px] px-1.5 py-0.5 rounded bg-lapis/15 text-lapis dark:text-lapis-light leading-tight">Watermarked</span>
            {/if}
          </div>

          <span class="text-sm muted-help self-center">{formatFileSize(asset.fileSize)}</span>

          <span class="text-xs muted-help self-center">
            {new Date(asset.createdAt).toLocaleDateString('en-GB', {
              day: 'numeric',
              month: 'short',
              hour: '2-digit',
              minute: '2-digit',
            })}
          </span>
        </button>
        </div>

        <!-- Expanded detail panel -->
        {#if selectedAsset?.assetId === asset.assetId}
          {@const meta = getMetadata(asset)}
          <div
            class="px-4 py-4 bg-gray-50 dark:bg-obsidian-dark/50 border-b border-border-light dark:border-border-dark"
            role="region"
            aria-label="Asset details for {asset.fileName}"
          >
            <div class="grid grid-cols-2 md:grid-cols-3 gap-x-8 gap-y-3 text-sm">

              <!-- File path -->
              <div class="col-span-2 md:col-span-3">
                <span class="text-xs section-label uppercase tracking-wide">Path</span>
                <div class="flex items-center gap-2 mt-0.5">
                  <p
                    class="text-text-light dark:text-quartz text-xs truncate max-w-[300px] select-all"
                    title={asset.filePath}
                  >
                    {asset.filePath}
                  </p>
                  <!-- Copy path button -->
                  <button
                    type="button"
                    onclick={() => copyPath(asset.filePath)}
                    class="flex-shrink-0 p-1 rounded text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz hover:bg-gray-100 dark:hover:bg-graphite-light transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
                    aria-label="Copy file path to clipboard"
                    title="Copy path"
                  >
                    {#if copyPathFeedback === asset.filePath}
                      <!-- Tick — confirmed -->
                      <svg class="w-3.5 h-3.5 text-malachite-dark dark:text-malachite-light" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
                      </svg>
                      <span class="sr-only">Path copied</span>
                    {:else}
                      <!-- Clipboard icon -->
                      <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2"
                          d="M8 5H6a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2v-1M8 5a2 2 0 002 2h2a2 2 0 002-2M8 5a2 2 0 012-2h2a2 2 0 012 2m0 0h2a2 2 0 012 2v3" />
                      </svg>
                    {/if}
                  </button>
                  <!-- Open in Finder / Explorer button (Tauri only) -->
                  {#if inTauri}
                    <button
                      type="button"
                      onclick={() => openInFinder(asset.filePath)}
                      class="flex-shrink-0 p-1 rounded text-flint-dark dark:text-flint-light hover:text-text-light dark:hover:text-quartz hover:bg-gray-100 dark:hover:bg-graphite-light transition-colors
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
                      aria-label="{revealLabel}, {asset.fileName}"
                      title={revealLabel}
                    >
                      <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2"
                          d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z" />
                      </svg>
                    </button>
                  {/if}
                </div>
              </div>

              {#if asset.width && asset.height}
                <div>
                  <span class="text-xs section-label uppercase tracking-wide">Dimensions</span>
                  <p class="text-text-light dark:text-quartz mt-0.5">{asset.width} &times; {asset.height} px</p>
                </div>
              {/if}

              <!-- EXIF metadata -->
              {#if meta}
                {#if meta.cameraMake || meta.cameraModel}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">Camera</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">{[meta.cameraMake, meta.cameraModel].filter(Boolean).join(' ')}</p>
                  </div>
                {/if}
                {#if meta.datetimeOriginal}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">Date Taken</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">{meta.datetimeOriginal}</p>
                  </div>
                {/if}
                {#if meta.software}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">Software</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">{meta.software}</p>
                  </div>
                {/if}
                {#if meta.iso}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">ISO</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">{meta.iso}</p>
                  </div>
                {/if}
                {#if meta.focalLength}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">Focal Length</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">{meta.focalLength}</p>
                  </div>
                {/if}
                {#if meta.exposureTime}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">Exposure</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">{meta.exposureTime}</p>
                  </div>
                {/if}
                {#if meta.fNumber}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">Aperture</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">{meta.fNumber}</p>
                  </div>
                {/if}
                {#if meta.copyright}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">Copyright</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">{meta.copyright}</p>
                  </div>
                {/if}
                {#if meta.artist}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">Artist</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">{meta.artist}</p>
                  </div>
                {/if}
                {#if meta.gpsLatitude != null && meta.gpsLongitude != null}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">GPS</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">{meta.gpsLatitude.toFixed(6)}, {meta.gpsLongitude.toFixed(6)}</p>
                  </div>
                {/if}
              {/if}

              <!-- ── Video metadata ──────────────────────────────── -->
              {#if asset.contentType === 'video'}
                {#if loadingMediaMeta && selectedAsset?.assetId === asset.assetId}
                  <div class="col-span-full flex items-center gap-2 mt-1">
                    <span
                      class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin"
                      aria-hidden="true"
                    ></span>
                    <p class="text-xs muted-help">Loading video metadata...</p>
                  </div>
                {:else if videoMetadata && selectedAsset?.assetId === asset.assetId && videoMetadata.success}
                  {#if videoMetadata.duration != null}
                    <div>
                      <span class="text-xs section-label uppercase tracking-wide">Duration</span>
                      <p class="text-text-light dark:text-quartz mt-0.5">{formatDurationSecs(videoMetadata.duration)}</p>
                    </div>
                  {/if}
                  {#if videoMetadata.codec}
                    <div>
                      <span class="text-xs section-label uppercase tracking-wide">Video Codec</span>
                      <p class="text-text-light dark:text-quartz mt-0.5 uppercase">{videoMetadata.codec}</p>
                    </div>
                  {/if}
                  {#if videoMetadata.width && videoMetadata.height}
                    <div>
                      <span class="text-xs section-label uppercase tracking-wide">Resolution</span>
                      <p class="text-text-light dark:text-quartz mt-0.5">{videoMetadata.width} &times; {videoMetadata.height}</p>
                    </div>
                  {/if}
                  {#if videoMetadata.fps != null}
                    <div>
                      <span class="text-xs section-label uppercase tracking-wide">Frame Rate</span>
                      <p class="text-text-light dark:text-quartz mt-0.5">{videoMetadata.fps} fps</p>
                    </div>
                  {/if}
                  {#if videoMetadata.bitrate != null}
                    <div>
                      <span class="text-xs section-label uppercase tracking-wide">Bitrate</span>
                      <p class="text-text-light dark:text-quartz mt-0.5">{formatBitrate(videoMetadata.bitrate)}</p>
                    </div>
                  {/if}
                  <div>
                    <span class="text-xs section-label uppercase tracking-wide">Audio</span>
                    <p class="text-text-light dark:text-quartz mt-0.5">
                      {videoMetadata.hasAudio
                        ? videoMetadata.audioCodec
                          ? videoMetadata.audioCodec.toUpperCase()
                          : 'Present'
                        : 'None'}
                    </p>
                  </div>
                {/if}

                <!-- Video frame thumbnails -->
                {#if videoFrames && selectedAsset?.assetId === asset.assetId && videoFrames.success && videoFrames.frames.length > 0}
                  <div class="col-span-full mt-2">
                    <span class="text-xs section-label uppercase tracking-wide block mb-2">
                      Frame Samples
                    </span>
                    <div
                      class="grid gap-1.5"
                      style="grid-template-columns: repeat({Math.min(videoFrames.frames.length, 4)}, 1fr);"
                      role="list"
                      aria-label="Representative video frame thumbnails"
                    >
                      {#each videoFrames.frames as frame, i (i)}
                        <div
                          class="rounded overflow-hidden border border-border-light dark:border-border-dark bg-gray-100 dark:bg-obsidian aspect-video"
                          role="listitem"
                        >
                          <img
                            src={blobs.url(frame, 'image/jpeg')}
                            alt="Frame {i + 1} of {videoFrames.frames.length}"
                            class="w-full h-full object-cover"
                          />
                        </div>
                      {/each}
                    </div>
                  </div>
                {/if}
              {/if}

              <!-- ── Audio metadata ──────────────────────────────── -->
              {#if asset.contentType === 'audio'}
                {#if loadingMediaMeta && selectedAsset?.assetId === asset.assetId}
                  <div class="col-span-full flex items-center gap-2 mt-1">
                    <span
                      class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin"
                      aria-hidden="true"
                    ></span>
                    <p class="text-xs muted-help">Loading audio metadata...</p>
                  </div>
                {:else if audioMetadata && selectedAsset?.assetId === asset.assetId && audioMetadata.success}
                  {#if audioMetadata.duration != null}
                    <div>
                      <span class="text-xs section-label uppercase tracking-wide">Duration</span>
                      <p class="text-text-light dark:text-quartz mt-0.5">{formatDurationSecs(audioMetadata.duration)}</p>
                    </div>
                  {/if}
                  {#if audioMetadata.codec}
                    <div>
                      <span class="text-xs section-label uppercase tracking-wide">Codec</span>
                      <p class="text-text-light dark:text-quartz mt-0.5 uppercase">{audioMetadata.codec}</p>
                    </div>
                  {/if}
                  {#if audioMetadata.sampleRate != null}
                    <div>
                      <span class="text-xs section-label uppercase tracking-wide">Sample Rate</span>
                      <p class="text-text-light dark:text-quartz mt-0.5">{(audioMetadata.sampleRate / 1000).toFixed(1)} kHz</p>
                    </div>
                  {/if}
                  {#if audioMetadata.channels != null}
                    <div>
                      <span class="text-xs section-label uppercase tracking-wide">Channels</span>
                      <p class="text-text-light dark:text-quartz mt-0.5">
                        {audioMetadata.channels === 1 ? 'Mono' : audioMetadata.channels === 2 ? 'Stereo' : `${audioMetadata.channels} ch`}
                      </p>
                    </div>
                  {/if}
                  {#if audioMetadata.bitrate != null}
                    <div>
                      <span class="text-xs section-label uppercase tracking-wide">Bitrate</span>
                      <p class="text-text-light dark:text-quartz mt-0.5">{formatBitrate(audioMetadata.bitrate)}</p>
                    </div>
                  {/if}
                {/if}
              {/if}

              <!-- Status badges + fingerprint detail (item 6) -->
              <div class="col-span-full flex gap-2 mt-2 flex-wrap">
                <!-- Fingerprint badge: always shown.
                     Item 2: show Fingerprinting.../Fingerprint failed chip when in-progress. -->
                {#if fingerprintPending.has(asset.assetId)}
                  <span
                    class="text-xs px-2 py-0.5 rounded bg-lapis/10 text-lapis dark:text-lapis-light italic"
                    aria-live="polite"
                    aria-atomic="true"
                  >
                    Fingerprinting...
                  </span>
                {:else if fingerprintFailed.has(asset.assetId)}
                  <span class="text-xs px-2 py-0.5 rounded bg-amber/15 text-amber-dark dark:text-amber-light">
                    Fingerprint failed
                  </span>
                {:else}
                  <span
                    class="text-xs px-2 py-0.5 rounded {asset.fingerprinted
                      ? 'bg-lapis/10 text-lapis-dark dark:text-lapis-light'
                      : 'bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light'}"
                  >
                    {asset.fingerprinted ? 'Fingerprinted' : 'Not fingerprinted'}
                  </span>
                {/if}
                <span
                  class="text-xs px-2 py-0.5 rounded {asset.c2paSigned
                    ? 'bg-malachite/15 text-malachite-dark dark:text-malachite-light'
                    : 'bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light'}"
                >
                  {asset.c2paSigned ? 'Signed' : 'Unsigned'}
                </span>
                {#if V1_SHOW_WATERMARK || asset.watermarked}
                <span
                  class="text-xs px-2 py-0.5 rounded {asset.watermarked
                    ? 'bg-malachite/15 text-malachite-dark dark:text-malachite-light'
                    : 'bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light'}"
                >
                  {asset.watermarked ? 'Watermarked' : 'No Watermark'}
                </span>
                {/if}
              </div>

              <!-- Fingerprint detail block (item 6): honest framing of what the
                   fingerprint does and does not do. Gated on image assets
                   (fingerprinting is image-only in v1.0). The find-similar
                   action is disabled while fingerprinting is still in progress. -->
              {#if asset.contentType === 'image'}
                <div class="col-span-full mt-1">
                  {#if fingerprintPending.has(asset.assetId)}
                    <div class="px-3 py-2 rounded border border-lapis/20 bg-lapis/5 text-xs muted-help leading-relaxed">
                      <p>
                        <strong class="text-text-light dark:text-quartz">Fingerprint computing.</strong>
                        A perceptual fingerprint is being computed in the background. Actions that require it will become available shortly.
                      </p>
                    </div>
                  {:else if asset.fingerprinted}
                    <div class="px-3 py-2 rounded border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/30 text-xs muted-help leading-relaxed space-y-1">
                      <p>
                        <strong class="text-text-light dark:text-quartz">Fingerprint stored.</strong>
                        Algorithm: pHash (perceptual hash). Stored locally in the Jura Trace database.
                      </p>
                      <p>
                        The fingerprint identifies this image by comparison when you bring a candidate to Jura Trace: re-verifying the file, registering a URL in Monitor, or a future reverse-image-search action will check it against candidates you submit. It does not travel with the file and does not search the web on its own. It enables detection of reuse or alteration of copies you bring back to Jura Trace; it does not prevent copying.
                      </p>
                      <p>
                        Matching tolerates re-uploads, re-encoding, format conversion, resizing and full-frame screenshots. It may not match heavy crops, rotations or flips, or images that have been edited or regenerated.
                      </p>
                    </div>
                  {:else if fingerprintFailed.has(asset.assetId)}
                    <p class="text-xs text-amber-dark dark:text-amber-light">
                      Fingerprinting failed for this asset. Re-import the file to retry.
                    </p>
                  {/if}
                </div>
              {/if}

              <!-- C2PA signing form — first-time sign -->
              {#if !asset.c2paSigned && canSignC2pa(asset)}
                {#if signingAssetId === asset.assetId}
                  <div class="col-span-full mt-3 p-3 bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark">
                    <div class="flex items-center gap-1.5 mb-2">
                      <p class="text-sm text-text-light dark:text-quartz">Add Content Credential</p>
                      <ContextualHelpLink href="/help/protect#c2pa-signing" label="Learn about content credentials" />
                    </div>

                    <p class="text-xs text-malachite-dark dark:text-malachite-light mb-2 leading-relaxed">
                      No data leaves your device. This creates a fully valid content credential embedded in your file.
                    </p>

                    <!-- Active signing-mode badge — JTV-115. -->
                    <div
                      class="rounded-md border px-3 py-2 mb-3 text-xs leading-relaxed
                             {signingMode === 'conformant'
                               ? 'bg-malachite/10 border-malachite/30 text-malachite-dark dark:text-malachite-light'
                               : 'bg-lapis/10 border-lapis/30 text-lapis-dark dark:text-lapis-light'}"
                      data-testid="single-signing-mode-badge"
                    >
                      <span class="font-semibold">Active signing mode:</span>
                      {#if signingMode === 'conformant'}
                        Conformant: credentials validate against the C2PA trust list.
                      {:else}
                        Local Signing: signer shows as
                        <code class="font-mono text-[10px]">signingCredential.untrusted</code>
                        in external validators. This is expected for Local Signing. The manifest is
                        cryptographically valid and proves the file has not changed since you signed it.
                        Trust scope is local to this install.
                        <a href="/help/bedrock-signing#untrusted" class="underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Why does it show "untrusted"?</a>
                        {#if V1_SHOW_CONFORMANT_SIGNING}
                        <a
                          href="/settings#signing-mode-heading"
                          class="underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                        >Switch to Conformant Signing →</a>{/if}
                      {/if}
                    </div>

                    {#if metadataWarningLoading}
                      <div class="mb-3 flex items-center gap-2 text-xs muted-help">
                        <span
                          class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin"
                          aria-hidden="true"
                        ></span>
                        Checking existing metadata...
                      </div>
                    {/if}

                    {#if metadataWarning?.warningMessage}
                      <div
                        class="mb-3 px-3 py-2 rounded-md bg-amber/10 border border-amber/30 text-xs text-amber-dark dark:text-amber-light"
                        role="alert"
                      >
                        <span class="font-medium">Note:</span>
                        {metadataWarning.warningMessage}
                        {#if metadataWarning.hasExistingC2pa}
                          The new content credential will be added as an additional assertion layer.
                        {/if}
                      </div>
                    {/if}

                    <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
                      <div>
                        <label
                          class="text-xs section-label uppercase tracking-wide"
                          for="creator-name"
                        >
                          Creator Name
                        </label>
                        <input
                          id="creator-name"
                          type="text"
                          bind:value={creatorName}
                          class="w-full mt-1 px-3 py-2 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian-dark text-text-light dark:text-quartz text-sm
                                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                          placeholder="e.g. Jane Smith / National Archive UK"
                          aria-describedby="creator-name-hint"
                        />
                        <p id="creator-name-hint" class="mt-1 text-xs muted-help leading-relaxed">
                          Written into the manifest as the declared creator. This is a self-attestation: Jura Trace does not verify the name. A third-party validator will display it alongside an "Issuer not trusted" warning until you import a trust-list certificate.
                        </p>
                      </div>
                      <div>
                        <label
                          class="text-xs section-label uppercase tracking-wide"
                          for="license-select"
                        >
                          Licence
                        </label>
                        <select
                          id="license-select"
                          bind:value={selectedLicense}
                          class="w-full mt-1 px-3 py-2 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian-dark text-text-light dark:text-quartz text-sm
                                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                        >
                          <!-- Option values MUST match license_to_uri() in src-tauri/src/c2pa.rs.
                               Hyphenated SPDX-style values (e.g. "CC-BY-4.0") previously
                               failed the lookup, silently dropping the stds.schema-org.CreativeWork
                               assertion from every single-asset sign. Aligned to the batch
                               panel and the lookup table 2026-05-22. -->
                          <option value="All Rights Reserved">All Rights Reserved</option>
                          <option value="CC BY 4.0">CC BY 4.0</option>
                          <option value="CC BY-NC 4.0">CC BY-NC 4.0</option>
                          <option value="CC BY-SA 4.0">CC BY-SA 4.0</option>
                          <option value="CC BY-ND 4.0">CC BY-ND 4.0</option>
                          <option value="CC0 1.0">CC0 (Public Domain)</option>
                        </select>
                      </div>
                    </div>

                    <!-- Action selector (Generator-track audit item #9 + #11).
                         Two-radio chooser between c2pa.created (the producer
                         authored the content; default) and c2pa.published
                         (re-distribution of pre-existing content; the prior
                         signer is preserved as a parentOf ingredient by the
                         backend per audit item #8). -->
                    <fieldset class="mt-3">
                      <legend class="text-xs section-label uppercase tracking-wide mb-1.5">
                        What is this signature recording?
                      </legend>
                      <div class="space-y-1.5">
                        <label class="flex items-start gap-2 cursor-pointer text-sm text-text-light dark:text-quartz leading-snug">
                          <input
                            type="radio"
                            bind:group={selectedAction}
                            value="created"
                            class="mt-0.5 accent-lapis dark:accent-lapis-light focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                          />
                          <span>
                            <span class="font-medium">I created this content</span>
                            <span class="block text-xs muted-help">
                              <code class="font-mono text-[10px]">c2pa.created</code> — the standard authorship claim for an original photograph or your own digital work.
                            </span>
                            <span class="block text-[11px] text-flint-dark/80 dark:text-flint-light/80 italic mt-0.5">
                              Use this for content you or your team originated, including digital scans of physical artefacts you own.
                            </span>
                          </span>
                        </label>
                        <label class="flex items-start gap-2 cursor-pointer text-sm text-text-light dark:text-quartz leading-snug">
                          <input
                            type="radio"
                            bind:group={selectedAction}
                            value="published"
                            class="mt-0.5 accent-lapis dark:accent-lapis-light focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis"
                          />
                          <span>
                            <span class="font-medium">I am publishing pre-existing content</span>
                            <span class="block text-xs muted-help">
                              <code class="font-mono text-[10px]">c2pa.opened</code> then <code class="font-mono text-[10px]">c2pa.published</code>: re-distribution of an asset that someone else captured or created. Any existing manifest on the source is preserved as a parent ingredient.
                            </span>
                            <span class="block text-[11px] text-flint-dark/80 dark:text-flint-light/80 italic mt-0.5">
                              Use this for content you received from another party (e.g. an agency photo, a community contributor's submission, a press image) where you are adding your own signing event on top.
                            </span>
                          </span>
                        </label>
                      </div>
                    </fieldset>

                    {#if selectedAction === 'created'}
                      <HowMadeFields
                        idPrefix="sign"
                        bind:kind={howKind}
                        bind:toolChoice={howTool}
                        bind:otherTool={howOther}
                      />
                    {/if}

                    <!-- Pre-seal disclosure (Generator-track audit recommendation
                         #10 of 11, 2026-05-22). Lists what will be permanently
                         embedded so the user can review before sealing. The
                         training-mining row flips based on licence: CC0 cannot
                         legally prohibit training, so it is the one case where
                         AI training is permitted by default. The source-type row
                         only appears for c2pa.created — for c2pa.published the
                         backend omits digitalSourceType because the original
                         capture is described by the parent ingredient. -->
                    <div
                      class="mt-3 px-3 py-2 rounded-md border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian/40 text-xs"
                      role="region"
                      aria-label="What will be embedded in the manifest"
                    >
                      <p class="font-medium text-text-light dark:text-quartz mb-1.5">
                        What this signature embeds in the file
                      </p>
                      <ul class="space-y-0.5 muted-help leading-relaxed">
                        <li>Signing mode:
                          <span class="text-text-light dark:text-quartz">
                            {signingMode === 'conformant' ? 'Conformant (trust-list anchored)' : 'Local Signing (per-install certificate)'}
                          </span>
                          {#if signingMode !== 'conformant'}
                            <span class="block text-[11px] italic">Credential appears as <code class="font-mono text-[10px]">signingCredential.untrusted</code> in third-party validators. This is expected for Local Signing. The credential still proves the file has not changed since you signed it. <a href="/help/bedrock-signing#untrusted" class="underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Why?</a></span>
                          {/if}
                        </li>
                        <li>Signer shown by other tools:
                          <span class="text-text-light dark:text-quartz">{signingDisclosure?.signer_name ?? 'Jura Trace Local Signing'}</span>
                          {#if !signingDisclosure?.organisation}
                            <a href="/settings#signing-mode-heading" class="underline underline-offset-2 hover:no-underline">Set your organisation</a>
                          {/if}
                        </li>
                        <li>Producer: <span class="text-text-light dark:text-quartz">{creatorName.trim() || '(blank)'}</span></li>
                        <li>Action: <span class="text-text-light dark:text-quartz">c2pa.{selectedAction}</span>
                          ({selectedAction === 'created' ? 'you created this content' : 'you are publishing pre-existing content'})
                        </li>
                        <li>Licence: <span class="text-text-light dark:text-quartz">{selectedLicense}</span></li>
                        <li>
                          AI training and data mining:
                          <span class="text-text-light dark:text-quartz">
                            {selectedLicense === 'CC0 1.0' ? 'Allowed' : 'Not allowed'}
                          </span>
                          {#if selectedLicense === 'CC0 1.0'}
                            <span class="block mt-0.5 italic">CC0 is a public-domain waiver — it cannot legally prohibit training. The manifest declares this honestly.</span>
                          {/if}
                        </li>
                        {#if selectedAction === 'created'}
                          <li>How it was made, as you state it: <span class="text-text-light dark:text-quartz">{sourceSummary(howKind)}</span>
                            {#if usesAi(howKind) && toHowMade(howKind!, howTool, howOther).model}
                              (AI tool: {toHowMade(howKind!, howTool, howOther).model})
                            {/if}
                          </li>
                        {:else}
                          <li>Source: described by the parent ingredient (preserved from the source file's existing manifest, if any)</li>
                        {/if}
                        {#if signingDisclosure}
                          <li>Claim generator: <span class="text-text-light dark:text-quartz">{signingDisclosure.claim_generator}</span></li>
                          <li>Timestamp authority: <span class="text-text-light dark:text-quartz font-mono text-[11px] break-all">{signingDisclosure.tsa_url ?? 'none. This seal will carry no trusted timestamp, as you chose for Standard mode'}</span></li>
                          <li>Signing certificate (SHA-256): <span class="text-text-light dark:text-quartz font-mono text-[10px] break-all">{signingDisclosure.cert_sha256_fingerprint}</span></li>
                        {:else}
                          <li>Software: <span class="text-text-light dark:text-quartz">Jura Trace</span> + timestamp + content hash</li>
                        {/if}
                      </ul>
                    </div>

                    <div class="flex gap-2 mt-3">
                      <button
                        class="px-4 py-2.5 min-h-[44px] inline-flex items-center bg-lapis text-white text-sm rounded hover:bg-lapis-dark dark:hover:bg-lapis-light transition-colors
                               disabled:opacity-50 disabled:cursor-not-allowed
                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                        onclick={handleSign}
                        disabled={signing || !creatorName.trim() || !howReady}
                      >
                        {signing ? 'Signing...' : 'Sign'}
                      </button>
                      <button
                        class="px-4 py-2.5 min-h-[44px] inline-flex items-center text-flint-dark dark:text-flint-light text-sm rounded hover:text-text-light dark:hover:text-quartz transition-colors
                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                        onclick={() => signingAssetId = null}
                        disabled={signing}
                      >
                        Cancel
                      </button>
                    </div>
                  </div>
                {:else}
                  <button
                    class="col-span-full mt-2 px-4 py-2.5 min-h-[44px] inline-flex items-center text-sm border border-lapis/50 text-lapis dark:text-lapis-light rounded
                           hover:bg-lapis/10 transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
                    onclick={() => openSigningPanel(asset.assetId, meta?.artist ?? null)}
                  >
                    Add Content Credential
                  </button>
                {/if}
              {/if}

              <!-- Metadata preservation statement — shown after a successful C2PA sign in this session -->
              {#if asset.c2paSigned && lastSignedAssetId === asset.assetId}
                <div
                  class="col-span-full rounded-lg border border-malachite/20 bg-malachite/5 px-4 py-3 mt-3"
                  role="status"
                  aria-live="polite"
                >
                  <div class="flex items-start gap-3">
                    <svg
                      class="w-4 h-4 flex-shrink-0 mt-0.5 text-malachite-dark dark:text-malachite-light"
                      aria-hidden="true"
                      fill="none"
                      viewBox="0 0 24 24"
                      stroke-width="2"
                      stroke="currentColor"
                    >
                      <path stroke-linecap="round" stroke-linejoin="round" d="M9 12.75 11.25 15 15 9.75M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z" />
                    </svg>
                    <div class="text-xs text-malachite-dark dark:text-malachite-light leading-relaxed">
                      <p class="font-semibold mb-1">Content credential added successfully</p>
                      <p>Existing file metadata (EXIF, IPTC, XMP) has been preserved. The content credential was added alongside your existing metadata: no fields were removed or overwritten.</p>
                    </div>
                  </div>
                </div>
              {/if}

              <!-- Re-sign path (item 8): offer "Update Credential" for assets
                   that are already signed. Opens the same signing form; the
                   backend chains the new signing event as c2pa.published
                   (parent ingredient) per the Generator-track audit.
                   Visually distinct from the first-time sign button to avoid
                   confusion. Only shown when the signing panel is NOT open. -->
              {#if asset.c2paSigned && canSignC2pa(asset) && signingAssetId !== asset.assetId}
                <div class="col-span-full mt-2">
                  <button
                    class="px-4 py-2.5 min-h-[44px] inline-flex items-center gap-2 text-sm border border-lapis/30 text-lapis dark:text-lapis-light rounded
                           hover:bg-lapis/10 transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
                    onclick={() => openSigningPanel(asset.assetId, meta?.artist ?? null)}
                    aria-label="Update Content Credential for {asset.fileName}: add a new signing event that chains the existing credential as a parent ingredient"
                  >
                    <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"
                        d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
                    </svg>
                    Update Credential
                  </button>
                  <p class="mt-1 text-[11px] muted-help">
                    Adds a new signing event. The existing credential is preserved as a parent ingredient in the chain.
                  </p>
                </div>
              {/if}

              <!-- Re-sign: signing form (re-used from the first-time sign path). -->
              {#if asset.c2paSigned && canSignC2pa(asset) && signingAssetId === asset.assetId}
                <div class="col-span-full mt-3 p-3 bg-white dark:bg-graphite rounded-lg border border-lapis/30 dark:border-lapis/20">
                  <div class="flex items-center gap-1.5 mb-2">
                    <p class="text-sm text-text-light dark:text-quartz">Update Content Credential</p>
                    <ContextualHelpLink href="/help/protect#c2pa-signing" label="Learn about content credentials" />
                  </div>
                  <p class="text-xs muted-help mb-3 leading-relaxed">
                    The existing credential will be preserved as a parent ingredient. A new signing event will be added on top, chaining the provenance history.
                  </p>

                  <!-- Active signing-mode badge -->
                  <div
                    class="rounded-md border px-3 py-2 mb-3 text-xs leading-relaxed
                           {signingMode === 'conformant'
                             ? 'bg-malachite/10 border-malachite/30 text-malachite-dark dark:text-malachite-light'
                             : 'bg-lapis/10 border-lapis/30 text-lapis-dark dark:text-lapis-light'}"
                  >
                    <span class="font-semibold">Active signing mode:</span>
                    {#if signingMode === 'conformant'}
                      Conformant: credentials validate against the C2PA trust list.
                    {:else}
                      Local Signing: signer shows as
                      <code class="font-mono text-[10px]">signingCredential.untrusted</code>
                      in external validators. This is expected for Local Signing.
                    {/if}
                  </div>

                  <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
                    <div>
                      <label class="text-xs section-label uppercase tracking-wide" for="resign-creator-{asset.assetId}">
                        Creator Name
                      </label>
                      <input
                        id="resign-creator-{asset.assetId}"
                        type="text"
                        bind:value={creatorName}
                        class="w-full mt-1 px-3 py-2 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian-dark text-text-light dark:text-quartz text-sm
                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                        placeholder="e.g. Jane Smith / National Archive UK"
                      />
                    </div>
                    <div>
                      <label class="text-xs section-label uppercase tracking-wide" for="resign-licence-{asset.assetId}">
                        Licence
                      </label>
                      <select
                        id="resign-licence-{asset.assetId}"
                        bind:value={selectedLicense}
                        class="w-full mt-1 px-3 py-2 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian-dark text-text-light dark:text-quartz text-sm
                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                      >
                        <option value="All Rights Reserved">All Rights Reserved</option>
                        <option value="CC BY 4.0">CC BY 4.0</option>
                        <option value="CC BY-NC 4.0">CC BY-NC 4.0</option>
                        <option value="CC BY-SA 4.0">CC BY-SA 4.0</option>
                        <option value="CC BY-ND 4.0">CC BY-ND 4.0</option>
                        <option value="CC0 1.0">CC0 (Public Domain)</option>
                      </select>
                    </div>
                  </div>
                  <!-- Force c2pa.published for re-sign (item 8 — existing manifest becomes parent ingredient) -->
                  <p class="mt-2 text-xs muted-help leading-relaxed">
                    Action: <span class="text-text-light dark:text-quartz font-mono text-[11px]">c2pa.published</span>
                    (re-distribution with parent provenance chain preserved).
                  </p>

                  <div class="flex gap-2 mt-3">
                    <button
                      class="px-4 py-2.5 min-h-[44px] inline-flex items-center bg-lapis text-white text-sm rounded hover:bg-lapis-dark dark:hover:bg-lapis-light transition-colors
                             disabled:opacity-50 disabled:cursor-not-allowed
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                      onclick={handleSign}
                      disabled={signing || !creatorName.trim()}
                    >
                      {signing ? 'Updating...' : 'Update Credential'}
                    </button>
                    <button
                      class="px-4 py-2.5 min-h-[44px] inline-flex items-center text-flint-dark dark:text-flint-light text-sm rounded hover:text-text-light dark:hover:text-quartz transition-colors
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                      onclick={() => signingAssetId = null}
                      disabled={signing}
                    >
                      Cancel
                    </button>
                  </div>
                </div>
              {/if}

              <!-- Watermark embedding -->
              {#if V1_SHOW_WATERMARK && canWatermark(asset)}
                {#if watermarkAssetId === asset.assetId}
                  <!-- Watermark form -->
                  <div
                    class="col-span-full mt-3 p-3 bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark"
                    role="region"
                    aria-label="Embed watermark"
                  >
                    <div class="flex items-center gap-1.5 mb-3">
                      <p class="font-heading text-sm text-text-light dark:text-quartz">
                        Embed Invisible Watermark
                      </p>
                      <ContextualHelpLink href="/help/protect#watermarking" label="Learn about watermarking" />
                    </div>

                    {#if watermarkResult}
                      <!-- Success / error feedback -->
                      {#if watermarkResult.success}
                        <div
                          class="mb-3 px-3 py-2 rounded-md bg-malachite/10 border border-malachite/30 text-xs text-malachite-dark dark:text-malachite-light"
                          role="status"
                          aria-live="polite"
                        >
                          <span class="font-medium">Watermark embedded.</span>
                          Output saved to:
                          <span class="block mt-0.5 font-mono break-all">{watermarkResult.outputPath}</span>
                        </div>
                      {:else}
                        <div
                          class="mb-3 px-3 py-2 rounded-md bg-cinnabar/10 border border-cinnabar/30 text-xs text-cinnabar-dark dark:text-cinnabar-light"
                          role="alert"
                          aria-live="assertive"
                        >
                          <span class="font-medium">Embedding failed:</span> {watermarkResult.message}
                        </div>
                      {/if}
                    {/if}

                    <div class="grid grid-cols-1 gap-3">
                      <!-- Institution / payload input -->
                      <div>
                        <label
                          class="text-xs section-label uppercase tracking-wide"
                          for="watermark-payload-{asset.assetId}"
                        >
                          Institution Name or Identifier
                        </label>
                        <input
                          id="watermark-payload-{asset.assetId}"
                          type="text"
                          bind:value={watermarkPayload}
                          placeholder="e.g. National Archive UK, 2026"
                          class="w-full mt-1 px-3 py-2 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian-dark text-text-light dark:text-quartz text-sm
                                 placeholder:text-flint-dark dark:text-flint-light
                                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                          aria-describedby="watermark-payload-hint-{asset.assetId}"
                        />
                        <p
                          id="watermark-payload-hint-{asset.assetId}"
                          class="mt-1 text-xs muted-help"
                        >
                          This text will be encoded invisibly into the file. Max 64 characters.
                        </p>
                      </div>

                      <!-- Strength selector -->
                      <fieldset>
                        <legend class="text-xs section-label uppercase tracking-wide mb-2">
                          Embedding Strength
                        </legend>
                        <div
                          class="flex gap-2"
                          role="group"
                          aria-label="Embedding strength"
                        >
                          {#each [
                            { value: 1, label: 'Low' },
                            { value: 2, label: 'Medium' },
                            { value: 3, label: 'High' },
                          ] as opt (opt.value)}
                            <button
                              type="button"
                              class="flex-1 min-h-[44px] px-3 py-2 text-sm rounded border transition-colors
                                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite
                                     {watermarkStrength === opt.value
                                       ? 'border-lapis bg-lapis/10 text-lapis dark:text-lapis-light font-medium'
                                       : 'border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light hover:border-lapis/50 hover:text-text-light dark:hover:text-quartz'}"
                              onclick={() => watermarkStrength = opt.value}
                              aria-pressed={watermarkStrength === opt.value}
                            >
                              {opt.label}
                            </button>
                          {/each}
                        </div>

                        <!-- Live explainer (JTV-117 — calibrated PSNR/SSIM). -->
                        <p
                          class="mt-2 text-xs muted-help leading-relaxed"
                          aria-live="polite"
                        >
                          {#if watermarkStrength === 1}
                            <strong class="text-text-light dark:text-quartz">Low:</strong>
                            PSNR ≈ 48 dB, SSIM &gt; 0.99, imperceptible on all
                            content. Fragile: does not survive JPEG re-saves
                            below quality 75. Use for archival originals that
                            stay in your own storage.
                          {:else if watermarkStrength === 2}
                            <strong class="text-text-light dark:text-quartz">Medium (recommended):</strong>
                            PSNR ≈ 42 dB, SSIM &gt; 0.98, imperceptible on
                            ordinary content. Survives JPEG re-saves at
                            quality 75+ and routine platform re-encoding.
                          {:else}
                            <strong class="text-text-light dark:text-quartz">High:</strong>
                            PSNR ≈ 36 dB, SSIM &gt; 0.96, imperceptible on
                            most content, faintly visible on smooth gradients
                            under magnification. Survives JPEG re-saves at
                            quality 50+ and multi-platform forwarding.
                          {/if}
                        </p>

                        <!-- Limits — common to all strengths. -->
                        <div class="mt-2 px-3 py-2 rounded border border-amber/30 bg-amber/5 text-[11px] text-amber-dark dark:text-amber-light leading-relaxed">
                          <strong class="font-semibold">Limits, common to all strengths.</strong>
                          Frequency-domain watermarks do <em>not</em> survive:
                          screenshots, geometric cropping greater than ~10% of
                          any edge, AI image-to-image regeneration, or
                          adversarial removal. They are an attribution signal,
                          not a tamper-proof seal.
                        </div>

                        <!-- Expandable explanation -->
                        <details class="mt-2 group">
                          <summary class="text-xs text-lapis dark:text-lapis-light cursor-pointer inline-flex items-center gap-1 hover:underline underline-offset-2
                                          focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded px-1 list-none">
                            <svg class="w-3 h-3 transition-transform group-open:rotate-90"
                                 fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
                            </svg>
                            How the strengths differ
                          </summary>
                          <div class="mt-2 p-3 rounded border border-border-light dark:border-border-dark bg-white dark:bg-obsidian/30 text-xs text-flint-dark dark:text-flint-light leading-relaxed space-y-1.5">
                            <p>
                              Strength controls the magnitude of singular-value
                              perturbation in the DCT-of-DWT-LL subband
                              (DWT-DCT-SVD; Cox, Miller &amp; Bloom,
                              <em>Digital Watermarking</em> 2nd ed., 2008).
                              Higher strength shifts more energy into
                              mid-frequency bands, raising survival against
                              re-compression but lowering structural similarity.
                            </p>
                            <ul class="list-disc pl-5 space-y-1">
                              <li><strong class="text-text-light dark:text-quartz">Low:</strong> PSNR ≈ 48 dB, SSIM &gt; 0.99, fragile against JPEG &lt; 75</li>
                              <li><strong class="text-text-light dark:text-quartz">Medium:</strong> PSNR ≈ 42 dB, SSIM &gt; 0.98, survives JPEG ≥ 75</li>
                              <li><strong class="text-text-light dark:text-quartz">High:</strong> PSNR ≈ 36 dB, SSIM &gt; 0.96, survives JPEG ≥ 50</li>
                            </ul>
                            <p class="text-[11px] italic">
                              Output is always saved as a new PNG file alongside
                              the original. JPEG inputs are decoded, watermarked
                              and re-encoded as PNG.
                            </p>
                          </div>
                        </details>
                      </fieldset>
                    </div>

                    <!-- PNG-output advisory before Embed (JTV-118). -->
                    <p class="text-[11px] text-flint-dark dark:text-flint-light mt-3" data-testid="single-watermark-png-notice">
                      <span class="font-semibold text-text-light dark:text-quartz">Output:</span>
                      this file will be saved as a new PNG alongside the
                      original. The original is not modified.
                    </p>

                    <div class="flex gap-2 mt-3">
                      <button
                        class="px-4 py-2.5 min-h-[44px] inline-flex items-center gap-2 bg-lapis text-white text-sm rounded hover:bg-lapis-dark dark:hover:bg-lapis-light transition-colors
                               disabled:opacity-50 disabled:cursor-not-allowed
                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                        onclick={handleWatermark}
                        disabled={watermarking || !watermarkPayload.trim()}
                        aria-busy={watermarking}
                        aria-label="Embed watermark, output saved as PNG alongside original"
                      >
                        {#if watermarking}
                          <span
                            class="w-3.5 h-3.5 border-2 border-white border-t-transparent rounded-full motion-safe:animate-spin"
                            aria-hidden="true"
                          ></span>
                          Embedding...
                        {:else}
                          Embed Watermark
                        {/if}
                      </button>
                      <button
                        class="px-4 py-2.5 min-h-[44px] inline-flex items-center text-flint-dark dark:text-flint-light text-sm rounded hover:text-text-light dark:hover:text-quartz transition-colors
                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
                        onclick={() => { watermarkAssetId = null; watermarkResult = null; }}
                        disabled={watermarking}
                      >
                        Cancel
                      </button>
                    </div>
                  </div>
                {:else if !asset.watermarked}
                  <!-- Watermark trigger button (only when not yet watermarked) -->
                  <button
                    class="col-span-full mt-2 px-4 py-2.5 min-h-[44px] inline-flex items-center text-sm border border-lapis/50 text-lapis dark:text-lapis-light rounded
                           hover:bg-lapis/10 transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
                    onclick={() => {
                      watermarkAssetId = asset.assetId;
                      watermarkPayload = '';
                      watermarkStrength = 2;
                      watermarkResult = null;
                      // Close other panels
                      signingAssetId = null;
                    }}
                    aria-label="Embed invisible watermark in {asset.fileName}"
                  >
                    Watermark
                  </button>
                {/if}
              {/if}

              <!-- Verify this asset cross-link (JTV-125).
                   Gate: canSignC2pa confirms this is a supported raster image
                   format that the forensic pipeline can process. -->
              {#if canSignC2pa(asset)}
                <div class="col-span-full mt-2">
                  <button
                    class="px-4 py-2 min-h-[44px] inline-flex items-center gap-2 text-sm border border-lapis/30 text-lapis dark:text-lapis-light rounded
                           hover:bg-lapis/10 transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
                    onclick={() => {
                      setVerifyHandoff({ filePath: asset.filePath, fileName: asset.fileName });
                      goto('/verify');
                    }}
                    aria-label="Verify {asset.fileName}, open in the Verify page and run authenticity analysis"
                  >
                    <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"
                        d="M9 12.75L11.25 15 15 9.75M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
                    </svg>
                    Verify this asset
                  </button>
                </div>
              {/if}

              <!-- Catalogue check (on-demand, non-scoring).
                   Self-match caveat: the asset is already in the catalogue,
                   so its own fingerprint is filtered out client-side.
                   Surfaced as a lightweight notice; not blocking. -->
              <div
                class="col-span-full mt-3 pt-3 border-t border-border-light/50 dark:border-graphite-light/50"
              >
                <div class="flex items-center justify-between gap-3 flex-wrap">
                  <p class="text-xs section-label uppercase tracking-wide">
                    Near-duplicates in catalogue
                  </p>
                  {#if catalogueCheckAssetId !== asset.assetId || catalogueCheckState === 'idle' || catalogueCheckState === 'error'}
                    <button
                      type="button"
                      onclick={() => runProtectCatalogueCheck(asset)}
                      disabled={catalogueCheckState === 'loading' && catalogueCheckAssetId === asset.assetId}
                      class="text-[10px] px-2 py-1 min-h-[28px] rounded border border-lapis/40 text-lapis dark:text-lapis-light
                             hover:bg-lapis/10 transition-colors disabled:opacity-50 disabled:cursor-not-allowed
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1"
                      aria-label="Check whether {asset.fileName} is visually similar to other assets in your catalogue"
                    >
                      Check
                    </button>
                  {/if}
                </div>

                {#if catalogueCheckAssetId === asset.assetId}
                  {#if catalogueCheckState === 'loading'}
                    <div class="mt-1.5 flex items-center gap-2">
                      <span
                        class="w-3 h-3 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin flex-shrink-0"
                        aria-hidden="true"
                      ></span>
                      <p class="text-xs muted-help" aria-live="polite">Checking your catalogue...</p>
                    </div>
                  {:else if catalogueCheckState === 'error'}
                    <p class="mt-1.5 text-xs text-cinnabar-dark dark:text-cinnabar-light" role="alert">
                      {catalogueCheckError ?? 'Check could not complete.'}
                    </p>
                  {:else if catalogueCheckState === 'done'}
                    {#if catalogueCheckMatches.length === 0}
                      <p class="mt-1.5 text-xs muted-help" aria-live="polite">
                        No near-duplicates found.
                      </p>
                    {:else}
                      <ul class="mt-1.5 space-y-1.5" aria-label="Near-duplicate assets in catalogue" aria-live="polite">
                        {#each catalogueCheckMatches as match (match.assetId)}
                          <li class="flex items-center justify-between gap-2">
                            <div class="min-w-0 flex-1">
                              <p
                                class="text-xs text-text-light dark:text-quartz font-medium truncate"
                                title={match.filePath}
                              >
                                {match.fileName}
                              </p>
                              <div class="flex items-center gap-2 mt-px flex-wrap">
                                <span class="text-[10px] muted-help tabular-nums">{Math.round(match.similarity * 100)}% similar</span>
                                <span class="text-[10px] px-1 py-px rounded font-medium
                                  {match.matchBand === 'exact'
                                    ? 'bg-malachite/15 text-malachite-dark dark:text-malachite-light'
                                    : match.matchBand === 'likely'
                                      ? 'bg-lapis/15 text-lapis dark:text-lapis-light'
                                      : 'bg-amber/15 text-amber-dark dark:text-amber-light'}">
                                  {match.matchBand === 'exact' ? 'Exact' : match.matchBand === 'likely' ? 'Likely' : 'Near'}
                                </span>
                              </div>
                            </div>
                          </li>
                        {/each}
                      </ul>
                      <p class="mt-1.5 text-[10px] muted-help leading-relaxed">
                        Informational. Does not affect protection status or provenance.
                      </p>
                    {/if}
                  {/if}
                {:else}
                  <p class="mt-1 text-[10px] muted-help">
                    Check whether this asset is visually similar to others in your catalogue.
                  </p>
                {/if}
              </div>

              <!-- Delete asset -->
              <div class="col-span-full mt-3 pt-3 border-t border-border-light/50 dark:border-graphite-light/50 flex items-center justify-end gap-2">
                {#if confirmDeleteId === asset.assetId}
                  <span class="text-xs muted-help" id="delete-confirm-label-{asset.assetId}">
                    Permanently delete this asset?
                  </span>
                  <button
                    class="text-sm px-3 py-1.5 min-h-[44px] inline-flex items-center rounded border border-cinnabar/60 bg-cinnabar text-white
                           hover:bg-cinnabar/80 transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
                    onclick={() => handleDelete(asset.assetId)}
                    aria-describedby="delete-confirm-label-{asset.assetId}"
                    aria-label="Confirm deletion of {asset.fileName}"
                  >
                    Confirm Delete
                  </button>
                  <button
                    class="text-sm px-3 py-1.5 min-h-[44px] inline-flex items-center rounded border border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light
                           hover:text-text-light dark:hover:text-quartz hover:border-lapis/50 transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian"
                    onclick={() => { confirmDeleteId = null; }}
                    aria-label="Cancel deletion of {asset.fileName}"
                  >
                    Cancel
                  </button>
                {:else}
                  <button
                    class="text-sm text-cinnabar-dark dark:text-cinnabar-light hover:text-cinnabar-dark dark:text-cinnabar-light dark:hover:text-cinnabar-light transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-obsidian rounded px-2 py-1 min-h-[44px] inline-flex items-center"
                    onclick={() => { confirmDeleteId = asset.assetId; }}
                    aria-label="Delete asset {asset.fileName}"
                  >
                    Delete Asset
                  </button>
                {/if}
              </div>

            </div>
          </div>
        {/if}
      {/each}
    </div>
    <!-- End list view -->
    {/if}
    <!-- End viewLayout conditional -->

  {/if}
  <!-- End displayedAssets conditional -->

</div>

<!-- Bulk-delete confirmation modal (JTV-203). Mirrors the per-asset
     two-step confirm but for the selection set. Operates on whatever is
     in selectedAssetIds at modal-open time; the toolbar's clearSelection
     button is the natural escape hatch. -->
{#if timestampAskOpen}
  <!-- BL-CLAIM-004 option 3. No backdrop dismiss: an accidental click must
       not count as an answer. Escape and "Not now" cancel the signing. -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-obsidian/70 backdrop-blur-sm px-4"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="timestamp-ask-heading"
    aria-describedby="timestamp-ask-body"
    tabindex="-1"
    use:focusTrap={{ onEscape: () => { if (!timestampAskSaving) void answerTimestampAsk(null); } }}
  >
    <div class="bg-white dark:bg-graphite rounded-lg border border-border-light dark:border-border-dark max-w-lg w-full p-6 shadow-2xl" role="document">
      <h3 id="timestamp-ask-heading" class="text-base font-heading text-text-light dark:text-quartz mb-2">
        Add a trusted timestamp to your signatures?
      </h3>
      <div id="timestamp-ask-body" class="text-sm text-flint-dark dark:text-flint-light leading-relaxed space-y-2 mb-5">
        <p>
          You are in Standard network mode. A trusted timestamp records when a file was signed,
          and lets its seal be checked after your signing certificate expires. Getting one means
          sending a hash of the signature to DigiCert's timestamp service. No file content is sent.
        </p>
        <p>
          Without it, nothing leaves this device, but the seal carries no proof of when it was
          made, and tools that check it will show no trusted time.
        </p>
        <p>Jura Trace will remember your answer. You can change it in Settings, Network Access.</p>
      </div>
      <div class="flex flex-col sm:flex-row gap-2 justify-end">
        <button
          type="button"
          onclick={() => void answerTimestampAsk(null)}
          disabled={timestampAskSaving}
          class="px-4 py-2 min-h-[44px] text-sm font-medium rounded border border-border-light dark:border-border-dark text-text-light dark:text-quartz
                 hover:bg-gray-100 dark:hover:bg-graphite-light/40 transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
                 disabled:opacity-50 disabled:cursor-not-allowed"
        >
          Not now
        </button>
        <button
          type="button"
          onclick={() => void answerTimestampAsk(false)}
          disabled={timestampAskSaving}
          class="px-4 py-2 min-h-[44px] text-sm font-medium rounded border border-border-light dark:border-border-dark text-text-light dark:text-quartz
                 hover:bg-gray-100 dark:hover:bg-graphite-light/40 transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
                 disabled:opacity-50 disabled:cursor-not-allowed"
        >
          Sign without a timestamp
        </button>
        <button
          type="button"
          onclick={() => void answerTimestampAsk(true)}
          disabled={timestampAskSaving}
          class="px-4 py-2 min-h-[44px] text-sm font-medium rounded bg-lapis text-white hover:bg-lapis-dark transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-offset-2 focus-visible:ring-lapis
                 disabled:opacity-50 disabled:cursor-not-allowed"
        >
          Use a trusted timestamp
        </button>
      </div>
    </div>
  </div>
{/if}

{#if bulkDeleteConfirmOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- Backdrop onclick is a redundant pointer convenience; Escape (via focusTrap) and the Cancel button are the keyboard paths. -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-obsidian/70 backdrop-blur-sm px-4"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="bulk-delete-heading"
    aria-describedby="bulk-delete-body"
    tabindex="-1"
    use:focusTrap={{ onEscape: () => { if (!bulkDeleteRunning) bulkDeleteConfirmOpen = false; } }}
    onclick={() => { if (!bulkDeleteRunning) bulkDeleteConfirmOpen = false; }}
  >
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <!-- stopPropagation prevents the backdrop dismiss from firing when clicking inside the card; Escape is the keyboard close path. -->
    <div
      class="bg-white dark:bg-graphite rounded-lg border border-cinnabar/40 max-w-md w-full p-6 shadow-2xl"
      onclick={(e) => e.stopPropagation()}
      role="document"
    >
      <h3
        id="bulk-delete-heading"
        class="text-base font-heading text-cinnabar-dark dark:text-cinnabar-light mb-2"
      >
        Remove {selectedAssetIds.size} {selectedAssetIds.size === 1 ? 'asset' : 'assets'} from the library?
      </h3>
      <p id="bulk-delete-body" class="text-sm text-flint-dark dark:text-flint-light leading-relaxed mb-5">
        Their database records, fingerprints, and verification history will be removed. The original files on disk are not deleted. The audit log entry for this removal is preserved.
      </p>
      <div class="flex flex-col sm:flex-row gap-2 justify-end">
        <button
          type="button"
          onclick={() => { bulkDeleteConfirmOpen = false; }}
          disabled={bulkDeleteRunning}
          class="px-4 py-2 min-h-[44px] text-sm font-medium rounded border border-border-light dark:border-border-dark text-text-light dark:text-quartz
                 hover:bg-gray-100 dark:hover:bg-graphite-light/40 transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
                 disabled:opacity-50 disabled:cursor-not-allowed"
        >
          Cancel
        </button>
        <button
          type="button"
          onclick={handleBulkDelete}
          disabled={bulkDeleteRunning}
          aria-busy={bulkDeleteRunning}
          class="px-4 py-2 min-h-[44px] text-sm font-medium rounded bg-cinnabar text-white
                 hover:bg-cinnabar-dark transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cinnabar focus-visible:ring-offset-2
                 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite
                 disabled:opacity-40 disabled:cursor-not-allowed"
        >
          {#if bulkDeleteRunning}
            <span class="flex items-center gap-1.5">
              <span class="w-3 h-3 border-2 border-white border-t-transparent rounded-full motion-safe:animate-spin" aria-hidden="true"></span>
              Removing...
            </span>
          {:else}
            Remove from library
          {/if}
        </button>
      </div>
    </div>
  </div>
{/if}
