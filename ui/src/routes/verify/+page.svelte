<script lang="ts">
  import { V1_SHOW_WATERMARK } from '$lib/featureFlags';
  import { watermarkReaderRan } from '$lib/watermarkExport';
  import WatermarkRow from '$lib/components/WatermarkRow.svelte';
  import {
    SUPPORTED_EXTENSIONS,
    SUPPORTED_FORMATS_LABEL,
    isSupportedFile,
  } from '$lib/supportedFormats';
  import { onMount, onDestroy } from 'svelte';
  import { writable } from 'svelte/store';
  import {
    verifyFile, verifyUrl, verifySample, getSampleImagePath, SAMPLE_IMAGES, checkSidecarHealth, markFalsePositive, exportVerificationRecord,
    parseAppError, getLicenceTier, getVersion,
    openBatchFileDialog,
    getNetworkMode, getPowerSaverMode,
    runNprOnDemand, runShadowConsistencyOnDemand, runSpliceBoundaryOnDemand,
    findCatalogueMatches, getWatermarkThumbnail,
  } from '$lib/api';
  import { getTrustLevel, verdictTrustLevel, trustLevelLabel, formatFileSize, formatDuration } from '$lib/types';
  import {
    DOCUMENT_MODE_HEADLINE,
    DOCUMENT_MODE_SENTENCE,
    PDF_CONFORMANCE_NOTE,
    PDF_PANEL_SCOPE_NOTE,
    PDF_PRODUCER_NOTE,
    bandLabel,
    isDocumentMode,
    pdfProvenanceRows,
  } from '$lib/documentMode';
  import type {
    VerificationResult, SidecarHealth, VerifyMode, LicenceTier, Verdict, DisplayTrustLevel,
    AnomalyFinding, InputQualityAssessment, ManifestInfo,
    BatchItem, BatchItemStatus, NetworkMode, CatalogueMatch,
  } from '$lib/types';
  import { createBlobTracker } from '$lib/blob';
  import { failedDetectorsNote } from '$lib/failedDetectors';
  import { DETECTOR_ID_LABELS, DETECTOR_SHORT_LABELS } from '$lib/detectorLabels';
  import { FIRST_SAMPLE, SAMPLES, sampleInfo } from '$lib/samples';
  import { noteCheckResult, ranWithoutEngine } from '$lib/engineReminder';
  import { AI_SOURCE_TERMS, sourceTypeLabel } from '$lib/howMade';
  import type { SampleImage } from '$lib/api';
  import {
    NO_CREDENTIALS_NOTE,
    revocationLine,
    c2paSealState as sealStateFor,
    effectiveTrustSource,
    UNKNOWN_SIGNER_TRUST_LINE,
    SHARED_COPY_NOTE,
    INTERIM_FREEZE_LINE,
    looksLikeSharedCopy,
    untrustedSignerLine,
    OWN_INSTALL_LINE,
    OWN_INSTALL_SHORT,
    REMOTE_NOT_FETCHED_SHORT,
    remoteSealLabel,
    remoteStatusShort,
    aiCheckLead,
    basisLine,
    scoreCapLines,
    trustListLine,
    trustSourceLine,
  } from '$lib/resultWording';
  import {
    buildFpPayload,
    openFpMailto,
    copyFpReport,
    FP_FEEDBACK_EMAIL,
    type FpReportPayload,
  } from '$lib/fp-report';
  import {
    C2PA_ACTION_LABELS,
    C2PA_STATUS_INVALID,
    DATA_INTEGRITY_TEXT,
    dataIntegrityState,
    CAWG_IDENTITY_TEXT,
    C2PA_STATUS_INVALID_SHORT,
    C2PA_STATUS_VALID_AT_SIGNING,
    C2PA_MSG_VALID_AT_SIGNING_DETAIL,
    C2PA_TRAINING_MINING_REASONS,
    c2paTrainingMiningPolicyLabel,
    formatSoftwareAgent,
    parseTrainingMiningEntries,
    isTrainingMiningLabel,
  } from '$lib/c2pa-labels';
  import LimitationBanner from '$lib/components/LimitationBanner.svelte';
  import { jpegQualityFromTable } from '$lib/jpegQuality';
  // EnhancedModeBanner removed — see comment near its previous mount point.
  import ExperimentalPill from '$lib/components/ExperimentalPill.svelte';
  import ContentCredentialsSeal from '$lib/components/ContentCredentialsSeal.svelte';
  import ContextualHelpLink from '$lib/components/ContextualHelpLink.svelte';
  import DetectorRow from '$lib/components/DetectorRow.svelte';
  import AiDetectorRow from '$lib/components/AiDetectorRow.svelte';
  import ImageZoom from '$lib/components/ImageZoom.svelte';
  import ReverseImageSearch from '$lib/components/ReverseImageSearch.svelte';
  import { forensicScoreClass } from '$lib/scoring';
  import SignalAgreement from '$lib/components/SignalAgreement.svelte';
  import MethodologyPanel from '$lib/components/MethodologyPanel.svelte';
  import { generateTrustReport } from '$lib/pdf';
  import type { ReportContext, ReportFormat, OnlineLookup } from '$lib/pdf';
  import { exportCaseZip } from '$lib/zip';
  import { packVerificationRecord, verificationRecordFileName } from '$lib/verificationRecord';
  import { saveVerifySession, restoreVerifySession, clearVerifySession, saveBatchSession, restoreBatchSession, clearBatchSession } from '$lib/stores/verifySession';
  import { consumeVerifyHandoff } from '$lib/stores/verifyHandoff';
  import { focusTrap } from '$lib/actions/focusTrap';

  // ── State ──────────────────────────────────────────────────────────
  let activeTab = $state<'file' | 'batch' | 'url'>('file');
  let filePath = $state<string | null>(null);
  let fileName = $state<string | null>(null);
  // BL-UX-006: the bundled practice image being shown, if any.
  let sampleName = $state<string | null>(null);
  let urlInput = $state('');
  let result = $state<VerificationResult | null>(null);
  let checked = $state(false);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let errorType = $state<'sidecar' | 'format' | 'network' | 'general' | null>(null);
  /** The raw backend message, shown under a general error so it can be sent on (VER-019). */
  let errorDetail = $state<string | null>(null);
  let dragOver = $state(false);
  let sidecarHealth = $state<SidecarHealth | null>(null);
  let verifyMode = $state<VerifyMode>('standard');
  let analysisElapsed = $state(0);
  let analysisStartTime = $state<number | null>(null);
  let powerSaverEnabled = $state(false);
  let cancelled = $state(false);
  let previewUrl = $state<string | null>(null);
  let showImageOverlay = $state(false);
  let appVersion = $state('1.0.0');
  let licenceTier = $state<LicenceTier>('community');
  let exportingReport = $state(false);
  let exportingCase = $state(false);
  let exportingRecord = $state(false);
  // What the last Verification Record export did, said in the page: the
  // download itself is silent, and a refusal has to give its reason.
  let recordExportNote = $state<{ ok: boolean; text: string } | null>(null);
  let showReportModal = $state(false);
  let analystName = $state('');
  let analystOrg = $state('');
  let analystCaseRef = $state('');
  let analystDate = $state('');
  let analystNote = $state('');
  let reportFormat = $state<ReportFormat>('standard');
  let showFalsePositiveModal = $state(false);
  let fpReasonCode = $state('modern_codec');
  let fpReasonNote = $state('');
  let fpSubmitting = $state(false);
  let fpSubmitted = $state(false);
  // Tier 1 payload retained after submit so the success state can offer
  // a clipboard-copy fallback if the mailto launch didn't open the user's
  // mail client (no reliable way to detect that — always show the option).
  let fpPayload = $state<FpReportPayload | null>(null);
  let fpClipboardCopied = $state(false);

  // Forensic question card expand state
  let openCard = $state<'provenance' | 'integrity' | 'ai' | null>(null);

  // Raw scores toggle (persisted to localStorage)
  let showRawScores = $state(false);

  // Batch state
  let batchItems = $state<BatchItem[]>([]);
  let batchRunning = $state(false);
  let batchDragOver = $state(false);
  let expandedBatchId = $state<string | null>(null);
  // True while the full forensic result of a single batch item is shown
  // (the "investigate further" drill-in). Hides the batch list and reveals a
  // "back to results" control on the result view.
  let batchDrilldownActive = $state(false);

  // Video analysis — index of the frame whose detail accordion is expanded.
  let expandedFrameIndex = $state<number | null>(null);

  // CLIP zero-shot bars are hidden by default (per JTV-86 / agent review
  // 2026-04-28: 4 of 5 personas read them as contradicting the headline
  // probe score).  This local toggle exposes them on a per-row basis so a
  // power user can inspect without flipping the global Settings raw-scores
  // toggle.  The global toggle still reveals them automatically.
  let showClipZeroShot = $state(false);

  // Catalogue check state.
  // The check is entirely on-demand: never auto-triggered, never contributes
  // to the trust score.  Rendered outside the forensic-question card stack.
  type CatalogueCheckState = 'idle' | 'loading' | 'done' | 'error';
  let catalogueCheckState = $state<CatalogueCheckState>('idle');
  let catalogueMatches = $state<CatalogueMatch[]>([]);
  let catalogueCheckError = $state<string | null>(null);
  let catalogueShowAll = $state(false);

  async function runCatalogueCheck(): Promise<void> {
    if (!filePath) return;
    catalogueCheckState = 'loading';
    catalogueCheckError = null;
    catalogueMatches = [];
    catalogueShowAll = false;
    try {
      catalogueMatches = await findCatalogueMatches(filePath);
      catalogueCheckState = 'done';
    } catch (err) {
      const parsed = parseAppError(err);
      catalogueCheckError = parsed.message;
      catalogueCheckState = 'error';
    }
  }

  // Reset catalogue check when a new verification begins.
  $effect(() => {
    if (loading) {
      catalogueCheckState = 'idle';
      catalogueMatches = [];
      catalogueCheckError = null;
      catalogueShowAll = false;
    }
  });

  // On-demand detector loading state — set per detector while the
  // sidecar request is in-flight, cleared when the result merges back
  // into `result` (which then triggers the row to render in place of
  // the on-demand-tools footer).  String-keyed so a single error
  // message can be surfaced if the sidecar refuses, without bloating
  // the result shape.
  type OnDemandKey = 'npr' | 'shadow' | 'splice';
  let onDemandLoading = $state<Record<OnDemandKey, boolean>>({ npr: false, shadow: false, splice: false });
  let onDemandError = $state<Record<OnDemandKey, string | null>>({ npr: null, shadow: null, splice: null });

  async function runOnDemand(kind: OnDemandKey): Promise<void> {
    if (!filePath || !result) return;
    onDemandLoading[kind] = true;
    onDemandError[kind] = null;
    try {
      if (kind === 'npr') {
        const r = await runNprOnDemand(filePath);
        result = { ...result, nprResult: r };
      } else if (kind === 'shadow') {
        const r = await runShadowConsistencyOnDemand(filePath);
        result = { ...result, shadowConsistencyResult: r };
      } else {
        const r = await runSpliceBoundaryOnDemand(filePath);
        result = { ...result, spliceBoundaryResult: r };
      }
    } catch (err) {
      const parsed = parseAppError(err);
      onDemandError[kind] = parsed?.message ?? String(err);
    } finally {
      onDemandLoading[kind] = false;
    }
  }

  // GBM Deepfake synthetic verdict boundary fallback.
  //
  // The live value arrives on `result.deepfakeResult.verdictThresholds`
  // from the sidecar (JTV-97 landed 2026-04-28).  This constant is the
  // dev-only fallback for the rollout overlap window — only used when
  // a developer is running an older `uvicorn` sidecar against a newer
  // Tauri build.  Production end-users always get a matched
  // sidecar+Rust+UI bundle from the Tauri installer, so the field is
  // guaranteed present.  Remove the fallback in a follow-up release
  // once no developer is running pre-2026-04-28 sidecars.
  const GBM_SYNTHETIC_THRESHOLD_FALLBACK = 0.55;

  // Test hook store
  const _testResultStore = writable<VerificationResult | null>(null);
  let _testApplied = false;

  // Blob URL tracker
  const blobs = createBlobTracker();
  let _unlistenDragDrop: (() => void) | null = null;

  onDestroy(() => {
    blobs.revokeAll();
    _unlistenDragDrop?.();
  });

  const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  // ── Weather Context state ──────────────────────────────────────────
  interface WeatherData {
    temperature: number;
    cloudCover: number;
    precipitation: number;
    visibility: number;
    windSpeed: number;
  }
  let weatherData = $state<WeatherData | null>(null);
  // VER-083: online lookups made for this result, for the PDF and case ZIP.
  // [] for a fresh check; undefined for a result restored from the saved
  // session, where we cannot know what was looked up.
  let onlineLookups = $state<OnlineLookup[] | undefined>([]);
  function noteOnlineLookup(kind: OnlineLookup) {
    if (onlineLookups && !onlineLookups.includes(kind)) onlineLookups = [...onlineLookups, kind];
  }
  let weatherLoading = $state(false);
  let weatherError = $state<string | null>(null);
  // NetworkMode gates the Weather Context section below — Standard mode
  // hides it because the open-meteo fetch needs Enhanced.  Defaults to
  // 'standard' (the local-first default); refreshed on mount.
  let networkMode = $state<NetworkMode>('standard');

  const gpsCoords = $derived(
    result?.imageMetadata?.gpsLatitude != null && result?.imageMetadata?.gpsLongitude != null
      ? { lat: result.imageMetadata.gpsLatitude, lon: result.imageMetadata.gpsLongitude }
      : null
  );

  const exifDate = $derived(() => {
    const dt = result?.imageMetadata?.datetimeOriginal;
    if (!dt) return null;
    const m = dt.match(/(\d{4})[:\-](\d{2})[:\-](\d{2})/);
    if (!m) return null;
    return `${m[1]}-${m[2]}-${m[3]}`;
  });

  const exifHour = $derived(() => {
    const dt = result?.imageMetadata?.datetimeOriginal;
    if (!dt) return 12;
    const m = dt.match(/\s(\d{2}):\d{2}/);
    return m ? parseInt(m[1], 10) : 12;
  });

  async function handleFetchWeather() {
    if (!gpsCoords || weatherLoading) return;
    const date = exifDate();
    if (!date) { weatherError = 'No date available from EXIF metadata.'; return; }
    weatherLoading = true;
    weatherError = null;
    weatherData = null;
    try {
      // Routed through Rust IPC (security audit 2026-05-16 NEW-MED-1 /
      // JTV-183). The Enhanced-mode network gate is enforced server-side
      // before any HTTP call is made; the CSP no longer permits a direct
      // browser fetch to archive-api.open-meteo.com.
      const { fetchWeatherContext } = await import('$lib/api');
      weatherData = await fetchWeatherContext(
        gpsCoords.lat,
        gpsCoords.lon,
        date,
        exifHour(),
      );
      noteOnlineLookup('weather');
    } catch (e) {
      weatherError = e instanceof Error ? e.message : 'Weather lookup failed.';
    } finally {
      weatherLoading = false;
    }
  }



  // Reset weather state when result changes
  $effect(() => {
    void result;
    weatherData = null;
    weatherError = null;
  });

  // ── Derived ────────────────────────────────────────────────────────

  const rawTrustLevel = $derived(result ? getTrustLevel(result.overallTrust) : null);

  // B5 document mode: a PDF. The band comes from Content Credentials only,
  // there is no score, and the image checks did not run, so the ring, the
  // Integrity and AI cards and the image-only panels are not shown.
  const documentMode = $derived(isDocumentMode(result));

  // A deepfake verdict only counts when AI detection was not suppressed for
  // the content type. On a screenshot or document the backend already leaves
  // the score out of the trust band (BL-SILENT-002); letting its verdictLevel
  // through here put "Low Trust" over an amber, uncertain-band ring.
  const hasUncertainDeepfake = $derived(
    result?.contentTypeResult?.aiDetectionSuitable !== false &&
    (result?.deepfakeResult?.verdictLevel === 'inconclusive' ||
      result?.deepfakeResult?.verdictLevel === 'synthetic')
  );

  // A verdict is "insufficient signal" when the core image forensic detectors
  // (ELA + deepfake) did not run. This indicates the sidecar was unreachable
  // mid-run, producing an arithmetically valid but operationally hollow score.
  //
  // Design principles:
  //   - Uses the authoritative result.detectorsRun list from the backend
  //     (schema v6, Sprint 28) as the source of truth, not result-field
  //     presence. The backend records "c2pa" even when no manifest is found,
  //     so a normal unsigned JPEG correctly shows ["exif_anomaly","c2pa","ela",
  //     "deepfake",...] rather than the old ["exif_anomaly","ela","deepfake",...].
  //   - For IMAGE content: insufficient = neither "ela" nor "deepfake" ran.
  //     Standard mode always runs both when the sidecar is up; their absence
  //     means the engine was down. A no-C2PA JPEG with sidecar up = 4+ entries
  //     (exif+c2pa+ela+deepfake) and is never insufficient. A sidecar-down
  //     run = 2 entries (exif+c2pa) and correctly fires.
  //   - For NON-IMAGE content (document, video, audio): sidecar image detectors
  //     do not run by design. Never flag insufficient for these content types.
  //   - Falls back to the old absolute-count heuristic only when detectorsRun
  //     comes from the legacy slot-counter (no result.detectorsRun list), to
  //     maintain back-compat with old DB records opened in newer builds.
  const insufficientSignal = $derived(() => {
    if (!result) return false;
    // v1.2.0: the backend decides this once (verify/verdict.rs). What
    // follows is kept only for results saved before the verdict block.
    if (result.verdict) return result.verdict.ceilingApplied === 'insufficientSignal';
    const ran: string[] | undefined = result.detectorsRun;
    if (ran && ran.length > 0) {
      // Authoritative path: use the backend list.
      // Non-image content never trips insufficient (no sidecar image detectors
      // are expected). Image content needs at least one of ela/deepfake.
      const isImageContent =
        result.exifAnalysis != null ||
        ran.includes('ela') ||
        ran.includes('deepfake') ||
        ran.includes('exif_anomaly');
      if (!isImageContent) return false;
      return !ran.includes('ela') && !ran.includes('deepfake');
    }
    // Legacy fallback: result.detectorsRun absent (old DB record or old build).
    // Use slot-counting with threshold 4 (post-c2pa-fix baseline: a healthy
    // standard run of a no-C2PA JPEG = exif+c2pa+ela+deepfake = 4).
    return detectorsRun() < 4;
  });

  // Positive authenticity evidence — at least ONE of:
  //   (a) Real camera detected via MakerNote (vendor-recognised binary blob,
  //       AI generators virtually never synthesise these). Strongest signal.
  //   (b) Valid C2PA Content Credentials with NO AI declaration (manifest
  //       cryptographically valid AND no DigitalSourceType=trainedAlgorithmicMedia
  //       or compositeSynthetic action assertion).
  //   (c) Soft positive signal added 2026-05-22 after a user-reported false-
  //       positive cap on a 2015 Samsung Galaxy S5 photo: EXIF Make matches
  //       a vendor in KNOWN_CAMERA_VENDORS AND camera Model is non-empty
  //       AND no high-severity EXIF anomaly finding fired. Catches old
  //       phone photos whose MakerNote was stripped during sharing while
  //       still letting the injection-detection suite (templated
  //       timestamps, integer-degree GPS, pipeline library in Software,
  //       missing-MakerNote-on-mandatory-vendor) reject AI-forged EXIF.
  //
  // Without ONE of these signals, a "High Trust / Authentic" claim is unsafe:
  // it rests purely on the absence of negative findings, which a re-encoded
  // AI image (e.g. PNG export of a JPEG-generated synthetic) routinely
  // produces because JPEG-specific detectors codec-gate off and the AI
  // ensemble can drift on format conversion.  Cap at Uncertain / Review.
  const hasPositiveAuthenticitySignal = $derived(() => {
    if (!result) return false;
    const cameraBonus = result.exifAnalysis?.cameraAuthenticityBonus ?? 0;
    if (cameraBonus > 0.5) return true;
    // A valid credential counts only from a signer on a C2PA trust list
    // (Paul, 1 December 2026): a self-signed credential does not say who
    // signed, and the signer chooses what it states. The one exception is
    // a credential this install made with its own CA (decision F1, 5 Dec
    // 2026), as in verify/verdict.rs `signer_counts_as_evidence`.
    if (
      result.c2paValid === true &&
      !c2paDeclaresAi() &&
      (result.c2paManifest?.trustSource === 'c2pa-trust-list' ||
        result.c2paManifest?.trustSource === 'interim-trust-list' ||
        result.c2paManifest?.signedByThisInstall === true)
    ) return true;

    // Soft tier: recognised camera Make + non-empty Model + no high-severity
    // EXIF finding. Both Make and Model must come through the EXIF block;
    // a forged EXIF with templated values would have tripped the injection-
    // detection suite and the high-severity check below would fail.
    const exif = result.exifAnalysis;
    const meta = result.imageMetadata;
    if (
      exif?.isKnownCameraMake &&
      meta?.cameraModel != null &&
      meta.cameraModel.trim().length > 0 &&
      !(exif.findings ?? []).some((f) => f.severity === 'high' || f.severity === 'critical')
    ) {
      return true;
    }
    return false;
  });

  const trustLevel = $derived(() => {
    if (!rawTrustLevel || !result) return null;
    // v1.2.0: read the band the backend computed (verify/verdict.rs), the
    // same one the REST API and the reports give. The rule below is the one
    // that was ported, kept only for results saved before the verdict block.
    const fromVerdict = verdictTrustLevel(result);
    if (fromVerdict) return fromVerdict;
    if (insufficientSignal()) return 'inconclusive' as const;
    // Safety cap (added 2026-05-11 after a re-encoded AI PNG passed as High
    // Trust): cannot claim "Authentic" without positive provenance evidence.
    if (rawTrustLevel === 'high' && !hasPositiveAuthenticitySignal()) return 'medium';
    if (hasUncertainDeepfake && rawTrustLevel === 'high') return 'medium';
    return rawTrustLevel;
  });

  const trustScorePercent = $derived(result ? Math.round(result.overallTrust * 100) : 0);

  const trustColorClass = $derived(() => {
    const lv = trustLevel();
    if (lv === 'high') return 'text-malachite-dark dark:text-malachite-light';
    if (lv === 'medium') return 'text-amber-dark dark:text-amber-light';
    if (lv === 'low') return 'text-cinnabar-dark dark:text-cinnabar-light';
    if (lv === 'inconclusive') return 'text-flint-dark dark:text-flint-light';
    return 'text-flint-dark dark:text-flint-light';
  });

  const trustStrokeColor = $derived(() => {
    const lv = trustLevel();
    if (lv === 'high') return '#5B8A5F';
    if (lv === 'medium') return '#D4943A';
    if (lv === 'low') return '#C45B52';
    if (lv === 'inconclusive') return '#78756D';
    return '#78756D';
  });

  // v1.3.0 A5: the headline follows the band, so it always agrees with the
  // badge and the ring. It used to say "Low Trust" whenever the AI checks
  // said synthetic, even when the band (and badge) was Uncertain / Review.
  const trustLabelText = $derived(() => {
    if (insufficientSignal()) return 'Inconclusive';
    const lv = trustLevel();
    if (lv === 'high') return 'High Trust';
    if (lv === 'medium') return 'Uncertain';
    if (lv === 'low') return 'Low Trust';
    if (lv === 'inconclusive') return 'Inconclusive';
    return '';
  });

  // v1.3.0 A5 (BL-CLAIM-007): what the verdict rests on.
  const verdictBasis = $derived(() =>
    result
      ? basisLine({
          contentType: result.contentType,
          c2paValid: result.c2paValid,
          credentialsDeclareAi: c2paSourceStatement()?.term === 'trainedAlgorithmicMedia',
          insufficientSignal: insufficientSignal(),
          scoreCaps: result.scoreCaps,
        })
      : null
  );

  // v1.3.0 A5 (BL-UX-007): why a capped score is not higher, led by the AI
  // check's own finding so two images held to the same score read differently.
  const capLines = $derived(() => scoreCapLines(result?.scoreCaps));
  const capLead = $derived(() =>
    capLines().length > 0 && !aiDetectionSuppressed
      ? aiCheckLead(result?.deepfakeResult?.verdictLevel, result?.deepfakeResult?.confidence)
      : null
  );

  // DES-003: one plain next step under the band name. New copy for Paul to
  // review; it belongs in resultWording.ts with the other band wording.
  const nextStepLine = $derived(() => {
    const lv = insufficientSignal() ? 'inconclusive' : trustLevel();
    if (lv === 'high') return 'Compare it with your other evidence before you rely on it.';
    if (lv === 'medium') return 'Read why below, and try to find the original file.';
    if (lv === 'low') return 'Look at what was flagged below, and look for other evidence before you decide.';
    if (lv === 'inconclusive') return 'Rely on your other checks. Too few of these ran to help.';
    return null;
  });

  const aiDetectionSuppressed = $derived(
    result?.contentTypeResult != null &&
    result.contentTypeResult.aiDetectionSuitable === false
  );

  const sidecarAvailable = $derived(sidecarHealth?.status === 'ok');

  // Degraded-mode run: the verification completed but the forensic and AI detectors did NOT run
  // because the Analysis Engine (Python sidecar) was offline. Only C2PA and EXIF ran.
  // This is distinct from insufficientSignal (which also fires for format-gated results);
  // here we specifically detect the sidecar-offline case so we can surface a clear banner.
  // Detection logic: the result is image content AND neither 'ela' nor 'deepfake' appear in
  // detectorsRun (the authoritative backend list), AND the sidecar remains unavailable NOW
  // (to avoid re-showing the banner if the user manually re-verified after bringing it back up).
  // Falls back to: sidecar offline and insufficient signal fires, for legacy records without detectorsRun.
  const isDegradedRun = $derived((): boolean => {
    if (!result) return false;
    const ran: string[] | undefined = result.detectorsRun;
    if (ran && ran.length > 0) {
      // Authoritative path: degraded = image content where ela + deepfake both absent.
      return ranWithoutEngine(result);
    }
    // Legacy fallback: no detectorsRun list, so use insufficientSignal as the proxy.
    return insufficientSignal();
  });

  // Benign-uncertain: inconclusive verdict with no active manipulation or AI-generation signals.
  // Used to surface the "Uncertain does not mean fake" explanation in both Simple and Expert views.
  // Excluded from degraded-mode runs so the "Uncertain does not mean fake" note does not
  // fire alongside the more important degraded-mode banner.
  const isBenignUncertain = $derived(
    result != null &&
    !insufficientSignal() &&
    !isDegradedRun() &&
    trustLevel() !== 'high' &&
    !result.elaResult?.suspicious &&
    // noise (and jpeg-ghost, which is not checked here) are intentionally
    // allowed: re-compression trips them, which is exactly the benign
    // "Uncertain" case this note explains. The structural-manipulation
    // detectors below still block the note when there are real editing signals.
    !result.copyMoveResult?.suspicious &&
    !result.shadowConsistencyResult?.suspicious &&
    !result.colourTemperatureResult?.suspicious &&
    !(result.spliceBoundaryResult?.suspicious && result.segmentedElaResult?.suspicious) &&
    !(result.exifAnalysis?.findings ?? []).some((f) => f.severity === 'critical' || f.severity === 'high') &&
    result.deepfakeResult?.verdictLevel !== 'synthetic' &&
    // Gated with the watermark row (on from B1 phase 5).
    !(V1_SHOW_WATERMARK && result.watermarkCheck?.state === 'matched')
  );

  // JPEG quality for the metadata card (v1.3.0 A6): from the file's own
  // table, read from the stored tables first, then the backend's figure,
  // which is there even when the file has no EXIF block.
  const jpegQualityShown = $derived(
    result
      ? (jpegQualityFromTable(result.imageMetadata?.jpegQuantTables?.luminance) ??
          result.inputQuality?.jpegTableQuality ??
          null)
      : null
  );

  // ── Content Credentials (C2PA) derived state ───────────────────────
  // sealState drives the ContentCredentialsSeal icon colour. Green only when
  // a trust list vouches for the signer (provenance review A1).
  const c2paSealState = $derived(() =>
    result
      ? sealStateFor(
          result.c2paValid,
          effectiveTrustSource(result.c2paManifest),
          result.c2paManifest?.signedByThisInstall === true
        )
      : 'none' as const
  );

  // Signer display name: prefer signedBy (human-readable org), fall back to
  // claimGenerator (tool identifier). Both are permitted by the spec; signedBy
  // is the "Issued by" field per C2PA UX Rec v1.4 §4.2.
  const c2paSignerName = $derived(
    result?.c2paManifest?.signedBy ||
    result?.c2paManifest?.claimGenerator ||
    null
  );

  // Parse the signed date into a locale string for display.
  const c2paSignedDate = $derived(() => {
    const raw = result?.c2paManifest?.signedAt;
    if (!raw) return null;
    try {
      return new Date(raw).toLocaleDateString('en-GB', {
        day: 'numeric', month: 'long', year: 'numeric',
      });
    } catch {
      return raw;
    }
  });

  // Expand/collapse state for L2 and L3 disclosure panels.
  let c2paShowL2 = $state(false);
  let c2paShowL3 = $state(false);

  // Provenance chain timeline expand state (§5.4 collapse when >= 4 manifests).
  let c2paChainExpanded = $state(false);

  // L3 manifest selector — 0 = active manifest, 1+ = ingredients in chain order.
  let selectedManifestIndex = $state(0);

  const allManifests = $derived(() => {
    if (!result?.c2paChain) return result?.c2paManifest ? [result.c2paManifest] : [];
    return [result.c2paChain.active, ...result.c2paChain.ingredients];
  });

  const selectedManifest = $derived(() => allManifests()[selectedManifestIndex] ?? null);

  /**
   * Top-level "Valid at signing" state — the Pixel-Camera-style
   * short-lived-credential case.  True when the asset is cryptographically
   * Valid AND the active manifest's leaf signing cert has since expired
   * (trusted timestamp confirms signing-time validity).  Promotes the L2
   * seal label per C2PA UX Rec v1.4 Table 2 "Signed on <date>" pattern
   * without downgrading the Valid state.  Sovereign-mode chains that do
   * not expose a parseable leaf return `certificateExpired === undefined`
   * and collapse back to plain "Valid".
   */
  const isValidAtSigning = $derived(() =>
    result?.c2paValid === true
    && result?.c2paManifest?.certificateExpired === true
  );

  /** Format a ManifestInfo signer name for chain timeline display. */
  function chainSignerName(manifest: ManifestInfo): string {
    return manifest.signedBy || manifest.claimGenerator || 'Unknown';
  }

  /** Format a ManifestInfo date for chain timeline display (en-GB locale). */
  function chainSignedDate(manifest: ManifestInfo): string | null {
    const raw = manifest.signedAt;
    if (!raw) return null;
    try {
      return new Date(raw).toLocaleDateString('en-GB', {
        day: 'numeric', month: 'short', year: 'numeric',
      });
    } catch {
      return raw;
    }
  }

  /** Format an ISO 8601 / RFC 3339 timestamp to en-GB long form for L3. */
  function formatCertDate(raw: string | undefined | null): string | null {
    if (!raw) return null;
    try {
      return new Date(raw).toLocaleDateString('en-GB', {
        day: 'numeric', month: 'long', year: 'numeric',
      });
    } catch {
      return raw;
    }
  }

  /**
   * Parse the first action label from a ManifestInfo's c2pa.actions assertion.
   * Returns a short one-line summary suitable for chain timeline display.
   */
  function chainActionSummary(manifest: ManifestInfo): string | null {
    const actionsAssertion = manifest.assertions.find(
      (a) => a.label === 'c2pa.actions' || a.label === 'c2pa.actions.v2'
    );
    if (!actionsAssertion) return null;
    try {
      const parsed = JSON.parse(actionsAssertion.value);
      const actions: { action: string }[] = parsed?.actions ?? parsed ?? [];
      if (actions.length === 0) return null;
      const first = C2PA_ACTION_LABELS[actions[0].action] ?? actions[0].action;
      return actions.length > 1 ? `${first} +${actions.length - 1} more` : first;
    } catch {
      return null;
    }
  }

  // Action URI -> consumer label map is imported from $lib/c2pa-labels so the
  // verify page and the PDF report cannot drift. See that module for the
  // v1.4 Table 3 references.

  // Parse actions from the c2pa.actions.v2 assertion with full detail.
  const c2paActions = $derived(() => {
    const assertions = result?.c2paManifest?.assertions ?? [];
    const actionsAssertion = assertions.find(
      (a) => a.label === 'c2pa.actions' || a.label === 'c2pa.actions.v2'
    );
    if (!actionsAssertion) return [];
    try {
      const parsed = JSON.parse(actionsAssertion.value);
      // Field types are not trusted: a manifest is external input, and
      // softwareAgent changed from a string (1.x) to an object (2.x).
      const actions: { action: string; description?: unknown; digitalSourceType?: unknown; softwareAgent?: unknown }[] = parsed?.actions ?? parsed ?? [];
      return actions.map((a) => ({
        raw: a.action,
        label: C2PA_ACTION_LABELS[a.action] ?? a.action,
        description: typeof a.description === 'string' ? a.description : null,
        sourceType: typeof a.digitalSourceType === 'string' ? sourceTypeLabel(a.digitalSourceType) : null,
        softwareAgent: formatSoftwareAgent(a.softwareAgent),
      }));
    } catch {
      return [];
    }
  });

  // The source type a manifest states, as its IPTC local name
  // (`digitalCapture` and so on), and the AI tool named on that action. Walks
  // the full manifest chain (active first, then ingredients) so a declaration
  // in the deepest ingredient (e.g. Gemini's pure-AI declaration under a
  // downstream edit) is found. Mirrors the Rust-side chain walk (cc5cc75).
  const c2paSourceStatement = $derived((): { term: string; tool: string | null } | null => {
    const chain = result?.c2paChain;
    const manifests = chain
      ? [chain.active, ...(chain.ingredients ?? [])]
      : (result?.c2paManifest ? [result.c2paManifest] : []);
    const local = (raw: string) => raw.replace(/^.*[/#]/, '');
    for (const m of manifests) {
      for (const a of m?.assertions ?? []) {
        try {
          const parsed = JSON.parse(a.value);
          const directDst = parsed?.digitalSourceType ?? parsed?.schema_org?.digitalSourceType;
          if (directDst && typeof directDst === 'string') {
            return { term: local(directDst), tool: null };
          }
          const actions = parsed?.actions;
          if (Array.isArray(actions)) {
            for (const action of actions) {
              const dst = action?.digitalSourceType;
              if (dst && typeof dst === 'string') {
                const agent = action?.softwareAgent;
                const tool =
                  typeof agent === 'string' ? agent : typeof agent?.name === 'string' ? agent.name : null;
                return { term: local(dst), tool };
              }
            }
          }
        } catch { /* skip */ }
      }
    }
    return null;
  });

  // Plain words for each source type, matching the Protect choices (v1.3.0).
  const c2paSourceLabel = $derived(() => {
    const st = c2paSourceStatement();
    return st ? sourceTypeLabel(st.term) : null;
  });

  // True only when the stated source type involves generative AI. Before
  // v1.3.0 any stated source type counted, so a camera's own
  // "digitalCapture" turned the Content Credentials dot amber.
  const c2paDeclaresAi = $derived(() => {
    const st = c2paSourceStatement();
    return st ? AI_SOURCE_TERMS.has(st.term) : false;
  });

  // The AI tool the signer named, shown only alongside an AI declaration.
  const c2paAiToolNamed = $derived(() => {
    const st = c2paSourceStatement();
    return st && AI_SOURCE_TERMS.has(st.term) ? st.tool : null;
  });

  // Extract the c2pa.training-mining policy from the active manifest if
  // present. Walks both label variants (`c2pa.training-mining` and the
  // `.v2` suffixed form c2pa-rs may auto-upgrade to). Returns null when
  // no assertion is present, so the verify panel renders nothing rather
  // than a misleading "Not declared" row. Generator-track audit followup
  // item #1 (2026-05-22) — the assertion is signed in the protect path
  // (c2pa.rs sign_file) but was never displayed on the verify side.
  const c2paTrainingMiningPolicy = $derived(() => {
    const chain = result?.c2paChain;
    const active = chain?.active ?? result?.c2paManifest;
    if (!active) return null;
    for (const a of active.assertions ?? []) {
      if (!isTrainingMiningLabel(a.label)) continue;
      try {
        const parsed = JSON.parse(a.value);
        return parseTrainingMiningEntries(parsed);
      } catch { /* skip */ }
    }
    return null;
  });

  // ── SVG ring animation ─────────────────────────────────────────────
  // circumference for r=47: 2π×47 ≈ 295.3
  const RING_CIRC = 295.3;

  // ── Trust-score display (DES-019) ──────────────────────────────────
  // The settled result shows at once. The ring used to fill over a second
  // with the number fading in after it, which dramatised a probabilistic
  // number and left half-drawn rings in screenshots. The name is kept so the
  // screen-reader summary and meta block below need no other change.
  const scoreRevealVisible = $derived(result != null);
  const ringDashoffset = $derived(
    result ? RING_CIRC * (1 - result.overallTrust) : RING_CIRC
  );

  // ── Signal map dots ────────────────────────────────────────────────
  // Colour semantics (locked 2026-05-10):
  //   green  (pass)         — detector ran, returned positive evidence (e.g. authentic EXIF)
  //   amber  (concern)      — uncertain or honestly-disclosed AI in a valid manifest
  //   red    (suspicious)   — explicit evidence of AI / manipulation
  //   grey   (not-run/empty/suppressed) — no positive OR negative signal to surface
  // The map mirrors the overall-trust pill vocabulary so the per-detector dots
  // do not contradict the headline verdict.
  type DotState = 'pass' | 'concern' | 'suspicious' | 'inconclusive' | 'suppressed' | 'not-run' | 'empty-data';

  // ── One state per check (DES-001, DES-004) ─────────────────────────
  // The signal-map dot, the card header and the flagged-check counts all
  // read from checkState(), so they can never disagree. Inconclusive is
  // neutral (flint), never green: only 'clear' may be shown in green.
  // TODO: move to lib/scoring.ts so the PDF and batch rows can share it.
  type CheckState = 'clear' | 'concern' | 'inconclusive' | 'not-run';

  const PROVENANCE_CHECK_IDS = ['exif_anomaly', 'c2pa'];
  const INTEGRITY_CHECK_IDS = [
    'ela', 'noise', 'copy_move', 'jpeg_ghost', 'segmented_ela',
    'colour_temperature', 'shadow_consistency', 'splice_boundary',
  ];
  const AI_CHECK_IDS = ['deepfake', 'clip'];

  function aiCheckState(r: { suspicious?: boolean; verdictLevel?: string } | null | undefined): CheckState {
    if (!r) return 'not-run';
    if (r.suspicious === true || r.verdictLevel === 'synthetic') return 'concern';
    if (r.verdictLevel === 'authentic') return 'clear';
    return 'inconclusive';
  }

  function integrityResult(id: string): { suspicious: boolean } | null | undefined {
    if (!result) return null;
    switch (id) {
      case 'ela': return result.elaResult;
      case 'noise': return result.noiseResult;
      case 'copy_move': return result.copyMoveResult;
      case 'jpeg_ghost': return result.jpegGhostResult;
      case 'segmented_ela': return result.segmentedElaResult;
      case 'colour_temperature': return result.colourTemperatureResult;
      case 'shadow_consistency': return result.shadowConsistencyResult;
      case 'splice_boundary': return result.spliceBoundaryResult;
      case 'npr': return result.nprResult;
      default: return null;
    }
  }

  function checkState(id: string): CheckState {
    if (!result) return 'not-run';
    switch (id) {
      case 'exif_anomaly': {
        if (!result.exifAnalysis) return 'not-run';
        const high = (result.exifAnalysis.findings ?? []).some(
          (f: AnomalyFinding) => f.severity === 'high' || f.severity === 'critical'
        );
        if (high) return 'concern';
        // Clear only for positive camera evidence: a recognised MakerNote or
        // both Make and Model (they live on imageMetadata). Thin or missing
        // metadata is common on real and AI images alike, so it is
        // inconclusive, not a concern and never green.
        const meta = result.imageMetadata as any;
        const make = meta?.cameraMake ?? meta?.make ?? null;
        const model = meta?.cameraModel ?? meta?.model ?? null;
        const cameraBonus = result.exifAnalysis.cameraAuthenticityBonus ?? 0;
        return cameraBonus > 0 || (make && model) ? 'clear' : 'inconclusive';
      }
      case 'c2pa':
        if (result.c2paValid === false) return 'concern';
        if (result.c2paValid !== true) return 'not-run';
        // Valid credentials that say the file was made with AI are a concern
        // for this question, even though the signature is fine.
        if (c2paDeclaresAi()) return 'concern';
        // Provenance review A1: valid, but no trust list vouches for the signer.
        if (c2paSealState() === 'untrusted') return 'concern';
        return 'clear';
      case 'deepfake':
        return aiDetectionSuppressed ? 'not-run' : aiCheckState(result.deepfakeResult);
      case 'clip':
        return aiDetectionSuppressed ? 'not-run' : aiCheckState(result.clipResult);
      default: {
        const r = integrityResult(id);
        if (!r) return 'not-run';
        return r.suspicious ? 'concern' : 'clear';
      }
    }
  }

  /** A card's state: concern if any check raised one, clear only if every check that ran is clear. */
  function cardState(ids: string[]): CheckState {
    const ran = ids.map(checkState).filter((st) => st !== 'not-run');
    if (ran.length === 0) return 'not-run';
    if (ran.includes('concern')) return 'concern';
    if (ran.every((st) => st === 'clear')) return 'clear';
    return 'inconclusive';
  }

  function flaggedCount(ids: string[]): number {
    return ids.filter((id) => checkState(id) === 'concern').length;
  }

  function ranCount(ids: string[]): number {
    return ids.filter((id) => checkState(id) !== 'not-run').length;
  }

  /** The signal-map dot for a check, from checkState(). Red or amber only says how strong the concern is. */
  function dotFor(id: string): DotState {
    if ((id === 'deepfake' || id === 'clip') && aiDetectionSuppressed) return 'suppressed';
    const st = checkState(id);
    if (st === 'clear') return 'pass';
    if (st === 'inconclusive') return 'inconclusive';
    if (st === 'not-run') return 'not-run';
    // Credentials that honestly declare AI are amber; failed ones are red.
    if (id === 'c2pa' && result?.c2paValid === true) return 'concern';
    return 'suspicious';
  }

  function cardStatusLabel(st: CheckState): string {
    if (st === 'clear') return 'Clear';
    if (st === 'concern') return 'Concern';
    if (st === 'inconclusive') return 'Inconclusive';
    return 'Not run';
  }

  function cardStatusClass(st: CheckState): string {
    if (st === 'clear') return 'text-malachite-dark dark:text-malachite-light';
    if (st === 'concern') return 'text-amber-dark dark:text-amber-light';
    return 'text-flint-dark dark:text-flint-light';
  }

  const signalDots = $derived(() => {
    if (!result) return { provenance: [], integrity: [], ai: [] };

    const exifHighFindings = (result.exifAnalysis?.findings ?? []).filter(
      (f: AnomalyFinding) => f.severity === 'high' || f.severity === 'critical'
    );
    const exifSuspicious = exifHighFindings.length > 0;

    const c2paAiType = c2paDeclaresAi() ? c2paSourceLabel() : null;
    const c2paState = dotFor('c2pa');
    const exifState = dotFor('exif_anomaly');

    return {
      provenance: [
        {
          id: 'card-provenance', label: DETECTOR_SHORT_LABELS.exif_anomaly,
          state: exifState,
          ariaDetail: exifState === 'suspicious'
            ? `${exifHighFindings.length} high-severity anomal${exifHighFindings.length === 1 ? 'y' : 'ies'}`
            : exifState === 'pass' ? 'Camera data present, no serious problems'
            : exifState === 'inconclusive'
              ? (result.exifAnalysis?.hasExif === false
                  ? 'No EXIF metadata, common for shared copies'
                  : 'No camera provenance in the metadata')
            : 'Not run',
        },
        {
          id: 'card-provenance', label: DETECTOR_SHORT_LABELS.c2pa,
          state: c2paState,
          // Invalid label is the C2PA UX Rec Table 4 verbatim string.  "Valid at
          // signing" is the Jura Trace extension for the Pixel-Camera-style
          // short-lived-credential case (cert has since expired, but the timestamp
          // confirms signing-time validity) — flagged in the submission letter.
          // 'concern' state means the manifest is valid AND discloses AI generation —
          // honest disclosure is not penalised but is also not a green-light signal.
          ariaDetail: c2paState === 'concern' && c2paAiType
            ? `Valid, says it was made with AI (${c2paAiType})`
            : c2paSealState() === 'untrusted'
              ? 'Valid, but the signer is not confirmed by a trust list'
            : c2paSealState() === 'own'
              ? OWN_INSTALL_SHORT
            : result.c2paValid === true
              ? (result.c2paManifest?.certificateExpired === true ? C2PA_STATUS_VALID_AT_SIGNING : 'Valid')
              : result.c2paValid === false ? C2PA_STATUS_INVALID
              : result.credentials?.remoteUrl ? remoteSealLabel(result.credentials.state)
              : result.c2paReadError ? 'Could not be read'
              : 'Not attached',
        },
        // Watermark dot (B1 phase 5). Provenance, like its row in the
        // provenance card; images only, like the row. Always neutral when
        // the reader ran: a match does not change the trust score and a
        // missing mark proves nothing.
        ...(V1_SHOW_WATERMARK && result.contentType === 'image' ? [{
          id: 'card-provenance', label: DETECTOR_SHORT_LABELS.watermark,
          state: (watermarkReaderRan(result.watermarkCheck) ? 'empty-data' : 'not-run') as DotState,
          ariaDetail:
            result.watermarkCheck?.state === 'matched' ? 'Watermark linked'
            : result.watermarkCheck?.state === 'notMatched' ? 'Possible watermark, not linked'
            : result.watermarkCheck?.state === 'noMark' ? 'No watermark found'
            : 'Not run',
        }] : []),
      ],
      integrity: [
        {
          id: 'card-integrity', label: DETECTOR_SHORT_LABELS.ela,
          state: dotFor('ela'),
          ariaDetail: result.elaResult ? `Score ${Math.round((result.elaResult.score) * 100)}%` : 'Not run',
        },
        {
          id: 'card-integrity', label: DETECTOR_SHORT_LABELS.noise,
          state: dotFor('noise'),
          ariaDetail: result.noiseResult ? `Score ${Math.round((result.noiseResult.score) * 100)}%` : 'Not run',
        },
        {
          id: 'card-integrity', label: DETECTOR_SHORT_LABELS.copy_move,
          state: dotFor('copy_move'),
          ariaDetail: result.copyMoveResult ? `Score ${Math.round((result.copyMoveResult.score) * 100)}%` : 'Not run',
        },
        {
          id: 'card-integrity', label: DETECTOR_SHORT_LABELS.jpeg_ghost,
          state: dotFor('jpeg_ghost'),
          ariaDetail: result.jpegGhostResult ? `Score ${Math.round((result.jpegGhostResult.score) * 100)}%` : 'Not run',
        },
        {
          id: 'card-integrity', label: DETECTOR_SHORT_LABELS.segmented_ela,
          state: dotFor('segmented_ela'),
          ariaDetail: result.segmentedElaResult ? `Score ${Math.round((result.segmentedElaResult.score) * 100)}%` : 'Not run',
        },
        {
          id: 'card-integrity', label: DETECTOR_SHORT_LABELS.colour_temperature,
          state: dotFor('colour_temperature'),
          ariaDetail: result.colourTemperatureResult ? `Score ${Math.round((result.colourTemperatureResult.score) * 100)}%` : 'Not run',
        },
        {
          id: 'card-integrity', label: DETECTOR_SHORT_LABELS.shadow_consistency,
          state: dotFor('shadow_consistency'),
          ariaDetail: result.shadowConsistencyResult ? `Score ${Math.round((result.shadowConsistencyResult.score) * 100)}%` : 'Not run',
        },
        {
          id: 'card-integrity', label: DETECTOR_SHORT_LABELS.splice_boundary,
          state: dotFor('splice_boundary'),
          ariaDetail: result.spliceBoundaryResult ? `Score ${Math.round((result.spliceBoundaryResult.score) * 100)}%` : 'Not run',
        },
        {
          id: 'card-integrity', label: DETECTOR_SHORT_LABELS.npr,
          state: dotFor('npr'),
          ariaDetail: result.nprResult ? `Score ${Math.round((result.nprResult.score) * 100)}%` : 'Not run',
        },
      ],
      ai: [
        {
          id: 'card-ai', label: DETECTOR_SHORT_LABELS.deepfake,
          state: dotFor('deepfake'),
          ariaDetail: aiDetectionSuppressed ? 'Not used for this kind of image' : result.deepfakeResult ? `Score ${Math.round((result.deepfakeResult.score) * 100)}%` : 'Not run',
        },
        // CLIP cross-check is conditional on the sidecar shipping with open-clip-torch.
        // The CI-built sidecar (requirements-ci.txt) excludes it (~2 GB install size);
        // dev builds with the full requirements.txt include it.  When the Analysis
        // Engine reports clipDetect=false we omit the chip entirely rather than
        // show a permanently-grey dot the user has no way to act on.
        ...(sidecarHealth?.capabilities?.clipDetect ? [{
          id: 'card-ai', label: DETECTOR_SHORT_LABELS.clip,
          state: dotFor('clip'),
          ariaDetail: aiDetectionSuppressed ? 'Not used for this kind of image' : result.clipResult ? `Score ${Math.round((result.clipResult.score) * 100)}%` : 'Not run',
        }] : []),
      ],
    };
  });

  // ── Card states (DES-001, DES-004) ─────────────────────────────────
  // One rule for all three cards, from checkState(): Clear only when every
  // check that ran is clear, Concern when any raised one, Inconclusive
  // (neutral, never green) otherwise, and a dash when nothing ran.
  const provenanceState = $derived(() => cardState(PROVENANCE_CHECK_IDS));
  const integrityState = $derived(() => cardState(INTEGRITY_CHECK_IDS));
  const aiState = $derived(() => (aiDetectionSuppressed ? 'not-run' as CheckState : cardState(AI_CHECK_IDS)));

  // State-label for the AI-card panel header (JTV-92).  Replaces the
  // mathematically correct but communicatively backwards "X of 2 passed"
  // — for AI detection, a "pass" means "not flagged as synthetic" and
  // pass-counting framed positive AI flags as failures.  This label
  // tells the user the *agreement state* directly.
  const aiStateLabel = $derived(() => {
    if (!result || aiDetectionSuppressed) return null;
    const gbm = result.deepfakeResult;
    const clip = result.clipResult;
    const ranCount = [gbm, clip].filter(Boolean).length;
    if (ranCount === 0) return null;
    const gbmSyn = gbm?.suspicious === true || gbm?.verdictLevel === 'synthetic';
    const clipSyn = clip?.verdictLevel === 'synthetic';
    const gbmAuth = gbm?.verdictLevel === 'authentic';
    const clipAuth = clip?.verdictLevel === 'authentic';
    if (ranCount === 1) {
      if (gbmSyn || clipSyn) return 'Detector flagged AI';
      if (gbmAuth || clipAuth) return 'No AI patterns found';
      return 'Detector inconclusive';
    }
    if (gbmSyn && clipSyn) return 'Both detectors flagged AI';
    if (gbmAuth && clipAuth) return 'Neither check found AI patterns';
    if (gbmSyn !== clipSyn) return 'Detectors disagree';
    return 'Both detectors inconclusive';
  });

  // Plain-English one-liner shown as the first element inside the AI card
  // body (JTV-89, agent review 2026-04-28).  Goal: a non-technical reader
  // gets the conclusion before encountering scores, percentages, or signal
  // breakdowns.  Derived from the two detector verdicts so it never drifts
  // from what the rows below claim.
  const aiVerdictSentence = $derived(() => {
    if (!result || aiDetectionSuppressed) return null;
    const gbm = result.deepfakeResult;
    const clip = result.clipResult;
    const gbmSyn = gbm?.suspicious === true || gbm?.verdictLevel === 'synthetic';
    const clipSyn = clip?.verdictLevel === 'synthetic';
    const gbmAuth = gbm?.verdictLevel === 'authentic';
    const clipAuth = clip?.verdictLevel === 'authentic';
    const ranCount = [gbm, clip].filter(Boolean).length;
    if (ranCount === 0) return null;
    if (ranCount === 1) {
      // Only one of the two detectors ran.  Use whichever's verdict is
      // present.  GBM has `suspicious`; CLIP does not — fall back to the
      // verdictLevel comparison which both expose.
      const singleSyn = gbmSyn || clipSyn;
      const singleAuth = gbmAuth || clipAuth;
      if (singleSyn) {
        return 'One AI check found patterns often seen in AI images. The second check was not available. This is a statistical signal, not proof.';
      }
      if (singleAuth) {
        return 'One AI check found it looks like a camera photo. It does not check for editing. The second check was not available.';
      }
      return 'One AI check ran with an inconclusive result. Cross-checking with a second detector was unavailable.';
    }
    if (gbmSyn && clipSyn) {
      return 'Both AI checks found patterns often seen in AI images. This is a statistical signal, not proof. Look for other evidence before relying on it.';
    }
    if (gbmAuth && clipAuth) {
      return 'Both AI checks found it looks like a camera photo. They do not check for editing.';
    }
    if (gbmSyn !== clipSyn) {
      return 'AI checks disagree. One found patterns often seen in AI images, the other did not. Treat the result as inconclusive and look at each check below.';
    }
    return 'AI checks ran with mixed or inconclusive results. Inspect the per-detector evidence below.';
  });

  // Count of flagged checks per card, from the same checkState().
  const provenanceFindings = $derived(result ? flaggedCount(PROVENANCE_CHECK_IDS) : 0);
  const integrityFindings = $derived(result ? flaggedCount(INTEGRITY_CHECK_IDS) : 0);
  const aiFindings = $derived(!result || aiDetectionSuppressed ? 0 : flaggedCount(AI_CHECK_IDS));

  // Total detectors that ran.
  //
  // Primary path: use result.detectorsRun (authoritative backend list, schema
  // v6). This correctly counts "c2pa" even for unsigned files (no manifest),
  // because the backend now records c2pa as "ran" whenever the verification
  // stage executed, not only when a manifest was found.
  //
  // Fallback (legacy records / old builds without result.detectorsRun): count
  // truthy result slots. CLIP is excluded from the slot-count when the sidecar
  // build does not ship open-clip-torch (CI builds exclude it for size reasons).
  // The watermark check is excluded from both counts: it is a provenance
  // lookup that never changes the trust score, not a forensic detector.
  const detectorsRun = $derived(() => {
    if (!result) return 0;
    if (result.detectorsRun && result.detectorsRun.length > 0) {
      // Authoritative: exclude on-demand / watermark from the "ran" display
      // count the same way detectorsAvailable() excludes them from the
      // denominator.  On-demand detectors (npr, shadow_consistency,
      // splice_boundary) and watermark are separate from the automatic
      // pipeline count shown in the "X / Y" display.
      const automaticIds = new Set([
        'exif_anomaly','c2pa','ela','noise','copy_move','deepfake',
        'jpeg_ghost','segmented_ela','colour_temperature','clip',
        'video_deepfake','transcription',
      ]);
      return result.detectorsRun.filter((id) => automaticIds.has(id)).length;
    }
    // Legacy slot-counting fallback.
    const slots: Array<unknown> = [
      result.exifAnalysis, result.c2paValid !== undefined && result.c2paValid !== null,
      result.elaResult, result.noiseResult, result.copyMoveResult,
      result.deepfakeResult, result.jpegGhostResult, result.segmentedElaResult,
      result.colourTemperatureResult,
    ];
    if (sidecarHealth?.capabilities?.clipDetect) {
      slots.push(result.clipResult);
    }
    return slots.filter(Boolean).length;
  });

  // The automatic checks expected for this file's mode (VER-012), the
  // denominator for "N of M". It used to be a fixed 13 that counted the three
  // on-demand tools, so a complete, healthy check read 10 / 13. The lists
  // follow src-tauri/src/verify/pipeline.rs: Quick runs the standard group,
  // Deep adds the deep group. CLIP counts only when the engine has it (or it
  // ran). Never below the number that ran.
  const QUICK_CHECK_IDS = ['exif_anomaly', 'c2pa', 'ela', 'deepfake', 'clip'];
  const DEEP_ONLY_CHECK_IDS = ['noise', 'copy_move', 'jpeg_ghost', 'segmented_ela', 'colour_temperature'];
  const ON_DEMAND_CHECK_IDS = ['npr', 'shadow_consistency', 'splice_boundary'];
  const detectorsAvailable = $derived(() => {
    const mode = result?.mode ?? verifyMode;
    const deep = mode === 'deep' || mode === 'archival';
    const hasClip = !!sidecarHealth?.capabilities?.clipDetect || !!result?.detectorsRun?.includes('clip');
    const expected = [...QUICK_CHECK_IDS, ...(deep ? DEEP_ONLY_CHECK_IDS : [])]
      .filter((id) => id !== 'clip' || hasClip).length;
    return Math.max(expected, detectorsRun());
  });

  // On-demand tools not yet run on this file ("3 more on request").
  const onDemandRemaining = $derived(() =>
    result ? ON_DEMAND_CHECK_IDS.filter((id) => checkState(id) === 'not-run').length : 0
  );

  const totalFindings = $derived(provenanceFindings + integrityFindings + aiFindings);

  // Camera make/model live on imageMetadata, not exifAnalysis.
  const cameraLabel = $derived(() => {
    const meta = result?.imageMetadata as any;
    if (!meta) return null;
    const make = meta.cameraMake ?? meta.make ?? null;
    const model = meta.cameraModel ?? meta.model ?? null;
    if (make && model) return `${make} ${model}`;
    if (model) return model;
    return null;
  });

  const imageDimensions = $derived(() => {
    if (!result) return null;
    const iq = result.inputQuality;
    if (iq?.width && iq?.height) {
      const mp = ((iq.width * iq.height) / 1_000_000).toFixed(1);
      return `${iq.width.toLocaleString()} × ${iq.height.toLocaleString()} · ${mp} MP`;
    }
    return null;
  });

  // Auto-expand the card with findings when result arrives
  $effect(() => {
    if (!result) { openCard = null; return; }
    // A PDF shows only the provenance card, so open it.
    if (documentMode) { openCard = 'provenance'; return; }
    if (integrityFindings > 0) { openCard = 'integrity'; return; }
    if (provenanceFindings > 0) { openCard = 'provenance'; return; }
    if (aiFindings > 0) { openCard = 'ai'; return; }
    openCard = null;
  });

  // ── Error classification ───────────────────────────────────────────
  function setError(e: unknown, context: string) {
    const { code, message } = parseAppError(e);
    errorDetail = null;
    if (code !== null) {
      switch (code) {
        case 'Sidecar':
          errorType = 'sidecar';
          error = 'The Analysis Engine is not running. Core checks (Content Credentials, EXIF) are still available.';
          break;
        case 'Validation':
          errorType = 'format';
          error = message;
          break;
        default:
          errorType = 'general';
          error = message;
      }
      return;
    }
    const lower = message.toLowerCase();
    if (lower.includes('unsupported') || lower.includes('format') || lower.includes('mime')) {
      errorType = 'format';
      error = `Unsupported file format. Jura Trace supports ${SUPPORTED_FORMATS_LABEL}. Video and audio are not supported yet.`;
    } else if (lower.includes('sidecar') || lower.includes('connection refused')) {
      errorType = 'sidecar';
      error = 'The Analysis Engine is not running. Core checks are still available.';
    } else if (lower.includes('fetch') || lower.includes('network')) {
      errorType = 'network';
      error = 'Could not fetch the URL. Check the address is correct and publicly accessible.';
    } else {
      errorType = 'general';
      // A context written as a full sentence stands alone, with the
      // backend's message shown underneath it.
      if (context.endsWith('.')) {
        error = context;
        errorDetail = message;
      } else {
        error = `${context}: ${message}`;
      }
    }
  }

  // ── Preview URL ────────────────────────────────────────────────────
  // Generate a Tauri asset:// URL for any media we can render in-webview.
  // Images go through <img>; mp4/mov/webm go through <video controls>;
  // unsupported codecs (mkv/avi) and non-media types fall back to a
  // text-only placeholder downstream.  We still emit the URL for video
  // so the renderer can decide; the URL itself is cheap.
  $effect(() => {
    const path = filePath;
    const res = result;
    previewUrl = null;
    if (!path || !res || !inTauri) return;
    if (res.contentType !== 'image' && res.contentType !== 'video' && res.contentType !== 'audio') return;
    import('@tauri-apps/api/core').then(({ convertFileSrc }) => {
      previewUrl = convertFileSrc(path);
    }).catch(() => {});
  });

  // ── Preview kind ───────────────────────────────────────────────────
  // Decide which renderer to use in the trust-score banner.  Webview
  // codec support varies by platform — see project memory and the
  // CLAUDE.md backlog notes — so unsupported video codecs fall back to
  // a "preview unavailable" tile rather than a broken <video> element.
  function previewKind(name: string | null, contentType: string | undefined): 'image' | 'video' | 'audio' | 'unsupported' {
    if (!name) return 'unsupported';
    if (contentType === 'image' || /\.(jpe?g|png|webp|tiff?|avif|heic|heif|gif)$/i.test(name)) return 'image';
    if (contentType === 'video' || /\.(mp4|mov|webm|m4v)$/i.test(name)) {
      // mkv and avi are rejected — neither WKWebView (macOS) nor
      // WebView2 (Windows) plays them reliably.  Sidecar still
      // analyses them; only the preview is unavailable.
      if (/\.(mkv|avi)$/i.test(name)) return 'unsupported';
      return 'video';
    }
    if (contentType === 'audio' || /\.(mp3|wav|m4a|flac|ogg|aac)$/i.test(name)) return 'audio';
    return 'unsupported';
  }
  const currentPreviewKind = $derived<'image' | 'video' | 'audio' | 'unsupported'>(
    previewKind(fileName, result?.contentType)
  );

  /**
   * Convert an on-disk heatmap path to an asset:// URL that the webview can
   * load.  Falls back to passing the value through as-is so data: URLs and
   * empty strings are never broken.
   *
   * Module-level closure (no window namespace pollution).  The dynamic
   * import below populates `_convertFileSrc`; until it resolves we
   * pass-through the path unchanged, which is fine because the heatmap
   * `<img>` tags are reactive and will re-render once the closure is set.
   */
  let _convertFileSrc: ((path: string) => string) = (p) => p;
  import('@tauri-apps/api/core').then(({ convertFileSrc }) => {
    _convertFileSrc = convertFileSrc;
  }).catch(() => {});

  function heatmapSrc(pathOrUrl: string | null | undefined): string {
    if (!pathOrUrl) return '';
    if (pathOrUrl.startsWith('data:') || pathOrUrl.startsWith('http') || pathOrUrl.startsWith('asset:')) {
      return pathOrUrl;
    }
    try {
      return _convertFileSrc(pathOrUrl);
    } catch {
      return pathOrUrl;
    }
  }

  // ── Playwright test hooks ──────────────────────────────────────────
  // Both hooks are gated behind import.meta.env.DEV so they tree-shake out of
  // production builds, closing the arbitrary-injection surface.
  if (typeof window !== 'undefined' && import.meta.env.DEV) {
    (window as any).__juraSetVerifyResult = (data: VerificationResult) => {
      _testResultStore.set(data);
    };
    (window as any).__juraSetVerifyError = (msg: string) => {
      const lower = msg.toLowerCase();
      if (lower.includes('sidecar') || lower.includes('connection refused') || lower.includes('127.0.0.1')) {
        errorType = 'sidecar';
      } else if (lower.includes('unsupported') || lower.includes('format') || lower.includes('mime')) {
        errorType = 'format';
      } else if (lower.includes('fetch') || lower.includes('network')) {
        errorType = 'network';
      } else {
        errorType = 'general';
      }
      error = msg;
    };
  }
  $effect(() => {
    const injected = $_testResultStore;
    if (injected && !_testApplied) {
      _testApplied = true;
      result = structuredClone(injected) as VerificationResult;
      checked = true;
      loading = false;
      error = null;
    }
  });

  // ── Elapsed timer ─────────────────────────────────────────────────
  $effect(() => {
    if (loading && analysisStartTime) {
      const interval = setInterval(() => {
        analysisElapsed = Math.floor((Date.now() - (analysisStartTime ?? Date.now())) / 1000);
      }, 1000);
      return () => clearInterval(interval);
    } else {
      analysisElapsed = 0;
    }
  });

  // ── Session persistence ────────────────────────────────────────────
  $effect(() => {
    if (result && fileName) {
      saveVerifySession({
        result,
        fileName,
        filePath,
        previewDataUrl: previewUrl,
        mode: verifyMode,
        verifiedAt: new Date().toISOString(),
      });
    }
  });

  // ── Lifecycle ─────────────────────────────────────────────────────
  onMount(() => {
    const savedMode = localStorage.getItem('jura-verify-mode');
    // Migrate 'archival' -> 'deep' — archival was removed 2026-04-22 because
    // it ran the identical pipeline to Deep.  Existing pilot users had
    // 'archival' persisted and must land on a still-offered mode.
    if (savedMode === 'archival') {
      verifyMode = 'deep';
      localStorage.setItem('jura-verify-mode', 'deep');
    } else if (savedMode === 'standard' || savedMode === 'deep') {
      verifyMode = savedMode;
    }
    showRawScores = localStorage.getItem('jura-raw-scores-default') === 'true';

    // Load NetworkMode so the Weather Context section can gate itself.
    // Weather requires an outbound HTTPS call to archive-api.open-meteo.com,
    // which is only allowed in Enhanced mode.  In Standard mode the section
    // is hidden entirely; the EnhancedModeBanner above offers the upgrade.
    getNetworkMode().then((m) => { networkMode = m; }).catch(() => {});
    analystName = localStorage.getItem('jura-analyst-name') ?? '';
    analystOrg = localStorage.getItem('jura-analyst-org') ?? '';
    analystNote = localStorage.getItem('jura-analyst-note') ?? '';
    analystDate = new Date().toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' });

    // Check for a protect→verify handoff (JTV-125).  consumeVerifyHandoff()
    // is one-shot: it returns and clears the payload in a single call so a
    // back-navigation doesn't re-trigger the analysis.
    const handoff = consumeVerifyHandoff();
    // BL-UX-006: the first-run screen opens /verify?sample=<name>.
    const requestedSample = new URLSearchParams(window.location.search).get('sample');
    if (requestedSample && (SAMPLE_IMAGES as readonly string[]).includes(requestedSample)) {
      void runSampleVerification(requestedSample as SampleImage);
    } else if (handoff) {
      // Don't restore a stale session — the handoff takes priority.
      void runFileVerification(handoff.filePath, handoff.fileName);
    } else if (!result) {
      // Restore session
      const saved = restoreVerifySession();
      if (saved) {
        onlineLookups = undefined;
        result = saved.result;
        fileName = saved.fileName;
        filePath = saved.filePath;
        verifyMode = (saved.mode as VerifyMode) || 'standard';
        checked = true;
        previewUrl = saved.previewDataUrl;
      }
    }

    // Restore the lightweight batch list (scores only) so the user can
    // navigate away and back to it. Per-item `result` is not cached, so
    // restored rows re-verify on drill-in. Don't override a fresh in-memory
    // batch or a protect→verify handoff.
    if (!handoff && batchItems.length === 0) {
      const savedBatch = restoreBatchSession();
      if (savedBatch && savedBatch.items.length) {
        batchItems = savedBatch.items.map(ci => ({
          id: ci.id,
          filePath: ci.filePath ?? '',
          fileName: ci.fileName,
          status: ci.status as BatchItemStatus,
          result: null,
          overallTrust: ci.overallTrust,
          documentMode: ci.documentMode ?? false,
          band: ci.band ?? null,
          error: ci.error,
          startedAt: ci.startedAt,
          finishedAt: ci.finishedAt,
        }));
        // Land on the batch tab when there's no single result to show.
        if (!checked) activeTab = 'batch';
      }
    }

    (async () => {
      sidecarHealth = await checkSidecarHealth();
      appVersion = await getVersion();
      licenceTier = await getLicenceTier();
      powerSaverEnabled = await getPowerSaverMode();
      await setupTauriDragDrop();
    })();

    function handleEsc(e: KeyboardEvent) {
      if (e.key === 'Escape') {
        if (showImageOverlay) showImageOverlay = false;
        else if (showFalsePositiveModal) handleFpModalClose();
        else if (showReportModal) showReportModal = false;
      }
    }
    window.addEventListener('keydown', handleEsc);
    return () => window.removeEventListener('keydown', handleEsc);
  });

  // ── Supported formats ─────────────────────────────────────────────
  // The rule lives in $lib/supportedFormats so the picker, both drop paths
  // and the unit tests all read one definition. See that file for why.
  function rejectUnsupported(name: string) {
    errorType = 'format';
    error =
      `"${name}" is not a format Jura Trace can verify. ` +
      `Supported formats are ${SUPPORTED_FORMATS_LABEL}. ` +
      'Video and audio are not supported yet.';
  }

  // ── Drag and drop ─────────────────────────────────────────────────
  function handleDragOver(e: DragEvent) { e.preventDefault(); dragOver = true; }
  function handleDragLeave() { dragOver = false; }

  async function handleDrop(e: DragEvent) {
    e.preventDefault();
    dragOver = false;
    const files = e.dataTransfer?.files;
    if (!files?.length) return;
    const file = files[0];
    const path = (file as any).path || file.name;
    if (path === file.name && inTauri) return;
    if (!isSupportedFile(file.name)) {
      rejectUnsupported(file.name);
      return;
    }
    await runFileVerification(path, file.name);
  }

  async function setupTauriDragDrop() {
    try {
      const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow');
      const webview = getCurrentWebviewWindow();
      _unlistenDragDrop = await webview.onDragDropEvent((event) => {
        if (event.payload.type === 'over') {
          dragOver = true;
        } else if (event.payload.type === 'leave') {
          dragOver = false;
        } else if (event.payload.type === 'drop') {
          dragOver = false;
          const paths = event.payload.paths;
          if (paths?.length > 0) {
            const p = paths[0];
            const n = p.split('/').pop() || p.split('\\').pop() || p;
            // Same gate as the picker and the browser drop handler. This is
            // the path that actually fires in the desktop app.
            if (!isSupportedFile(n)) {
              rejectUnsupported(n);
              return;
            }
            runFileVerification(p, n);
          }
        }
      });
    } catch {}
  }

  async function handleFileClick() {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const selected = await open({
        multiple: false,
        title: 'Select File to Verify',
        filters: [
          // v1.0 = images only. MP4/MOV dropped per JTV-138 (video deepfake
          // returns in v1.0.x). PDF dropped 2026-05-11 — document-format
          // forensics are deferred to v1.1+; v1.0 focuses on image verification.
          // Reads SUPPORTED_EXTENSIONS so the picker and the drop handlers
          // cannot drift apart again.
          { name: 'Supported Files', extensions: [...SUPPORTED_EXTENSIONS] },
        ],
      });
      if (selected && typeof selected === 'string') {
        const name = selected.split('/').pop() || selected.split('\\').pop() || selected;
        await runFileVerification(selected, name);
      }
    } catch {}
  }

  // ── Core verification ─────────────────────────────────────────────
  function cancelAnalysis() {
    cancelled = true;
    loading = false;
    error = 'Analysis cancelled.';
    errorType = 'general';
  }

  // BL-UX-006: check one of the practice images shipped with the app. The
  // check is recorded as a `sample`, which the statistics leave out.
  async function runSampleVerification(name: SampleImage) {
    clearVerifySession();
    clearBatchSession();
    blobs.revokeAll();
    try {
      filePath = await getSampleImagePath(name);
    } catch {
      filePath = null;
    }
    fileName = name;
    sampleName = name;
    result = null;
    onlineLookups = [];
    recordExportNote = null;
    checked = false;
    error = null;
    errorType = null;
    cancelled = false;
    loading = true;
    analysisStartTime = Date.now();
    try {
      result = await verifySample(name, verifyMode);
      noteCheckResult(result);
      if (!cancelled) checked = true;
    } catch (e) {
      if (!cancelled) setError(e, 'The practice image could not be checked');
    } finally {
      if (!cancelled) loading = false;
    }
  }

  async function runFileVerification(path: string, name: string) {
    sampleName = null;
    clearVerifySession();
    clearBatchSession();
    blobs.revokeAll();
    filePath = path;
    fileName = name;
    result = null;
    onlineLookups = [];
    recordExportNote = null;
    checked = false;
    error = null;
    errorType = null;
    cancelled = false;
    loading = true;
    analysisStartTime = Date.now();
    try {
      result = await verifyFile(path, verifyMode);
      noteCheckResult(result);
      if (!cancelled) checked = true;
    } catch (e) {
      if (!cancelled) setError(e, `This file could not be checked. Try again, or send the message below to ${FP_FEEDBACK_EMAIL}.`);
    } finally {
      if (!cancelled) loading = false;
    }
  }

  async function runUrlVerification() {
    const url = urlInput.trim();
    if (!url) return;
    sampleName = null;
    clearVerifySession();
    clearBatchSession();
    fileName = url.split('/').pop()?.split('?')[0] || url;
    filePath = null;
    result = null;
    onlineLookups = [];
    recordExportNote = null;
    checked = false;
    error = null;
    errorType = null;
    loading = true;
    analysisStartTime = Date.now();
    try {
      result = await verifyUrl(url, verifyMode);
      noteCheckResult(result);
      checked = true;
    } catch (e) {
      setError(e, 'URL verification failed');
    } finally {
      loading = false;
    }
  }

  function reset() {
    filePath = null; fileName = null; urlInput = ''; sampleName = null;
    result = null; checked = false; error = null; recordExportNote = null; onlineLookups = [];
    loading = false; cancelled = false;
    openCard = null; showImageOverlay = false;
    previewUrl = null;
  }

  // ── Export helpers ────────────────────────────────────────────────
  // Returns false when the user cancels the save dialog, so callers do not
  // report a file as saved when none was written. The browser fallback
  // cannot tell, and returns true once the download has been started.
  async function triggerDownload(blob: Blob, filename: string): Promise<boolean> {
    if (inTauri) {
      try {
        const { save } = await import('@tauri-apps/plugin-dialog');
        const { writeFile } = await import('@tauri-apps/plugin-fs');
        const chosen = await save({ defaultPath: filename });
        if (!chosen) return false;
        await writeFile(chosen, new Uint8Array(await blob.arrayBuffer()));
        console.log(`Saved to: ${chosen}`);
        return true;
      } catch (e) {
        console.warn('Tauri save dialog failed, falling back to browser download:', e);
      }
    }
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url; a.download = filename; a.click();
    URL.revokeObjectURL(url);
    return true;
  }

  async function handleExportReport() {
    if (!result || exportingReport) return;
    exportingReport = true;
    try {
      if (analystName.trim()) localStorage.setItem('jura-analyst-name', analystName.trim());
      if (analystOrg.trim()) localStorage.setItem('jura-analyst-org', analystOrg.trim());
      const ctx: ReportContext = {
        analystName: analystName.trim() || undefined,
        organisation: analystOrg.trim() || undefined,
        caseReference: analystCaseRef.trim() || undefined,
        analysisDate: analystDate.trim() || undefined,
      };
      const blob = await generateTrustReport(result, {
        fileName: fileName ?? 'Unknown',
        fileSize: 0,
        analysedAt: new Date().toISOString(),
        analystNote: analystNote.trim() || undefined,
        appVersion,
        onlineLookups,
      }, ctx, reportFormat);
      const ts = Math.floor(Date.now() / 1000);
      const safe = (fileName ?? 'file').replace(/[^a-zA-Z0-9._-]/g, '_');
      triggerDownload(blob, `jura-report-${safe}-${ts}.pdf`);
    } finally {
      exportingReport = false;
      showReportModal = false;
      analystCaseRef = '';
    }
  }

  async function handleExportCase() {
    if (!result || exportingCase) return;
    exportingCase = true;
    try {
      const blob = await exportCaseZip(result, {
        fileName: fileName ?? 'Unknown',
        fileSize: 0,
        exportedAt: new Date().toISOString(),
        appVersion,
        onlineLookups,
      });
      const ts = Math.floor(Date.now() / 1000);
      const safe = (fileName ?? 'file').replace(/[^a-zA-Z0-9._-]/g, '_');
      triggerDownload(blob, `jura-case-${safe}-${ts}.zip`);
    } finally {
      exportingCase = false;
    }
  }

  async function handleExportRecord() {
    if (!result || exportingRecord) return;
    exportingRecord = true;
    recordExportNote = null;
    try {
      const ex = await exportVerificationRecord(result, fileName ?? null);
      const blob = await packVerificationRecord(ex);
      const saved = await triggerDownload(blob, verificationRecordFileName(fileName, Math.floor(Date.now() / 1000)));
      if (!saved) return;
      recordExportNote = {
        ok: true,
        text: `Verification Record saved. It is signed in Local Signing mode, with a key made on this computer. HOW-TO-CHECK.txt inside tells the person you send it to how to check it. Signing certificate SHA-256: ${ex.certificateSha256}`,
      };
    } catch (e) {
      recordExportNote = { ok: false, text: `The Verification Record was not made. ${parseAppError(e).message}` };
    } finally {
      exportingRecord = false;
    }
  }

  async function handleFalsePositiveSubmit() {
    if (!result || fpSubmitting) return;
    fpSubmitting = true;
    try {
      // 1. Local SQLite write — only the API fields that are written to disk.
      //    Tier 2 fields (deepfake_score, deepfake_verdict, signalScoresJson)
      //    are intentionally NOT passed: per an internal decision note
      //    they stay absent from the v1.0 payload. The Rust API still accepts
      //    them so the contract is forward-compatible; we just stop sending.
      await markFalsePositive(
        fpReasonCode,
        fpReasonNote.trim() || undefined,
        result.contentType,
      );

      // 2. Build the Tier 1 payload for the clipboard / mailto export.
      //    reason_note is deliberately excluded — free text inherently carries
      //    PII risk and the saved-locally write above is the user's audit
      //    trail of that text. Nothing else leaves the device automatically.
      fpPayload = buildFpPayload(fpReasonCode, result.contentType, appVersion);

      // 3. Best-effort attempt to launch the user's mail client. There is no
      //    reliable way to detect whether the OS actually handled the URI, so
      //    the success state always renders the clipboard fallback as well.
      openFpMailto(fpPayload);

      fpSubmitted = true;
      // Do NOT auto-close the modal — the user needs the clipboard / email
      // fallback to remain visible.
    } finally {
      fpSubmitting = false;
    }
  }

  async function handleFpCopyToClipboard() {
    if (!fpPayload) return;
    fpClipboardCopied = await copyFpReport(fpPayload);
    if (fpClipboardCopied) {
      setTimeout(() => { fpClipboardCopied = false; }, 2000);
    }
  }

  function handleFpModalClose() {
    showFalsePositiveModal = false;
    fpSubmitted = false;
    fpPayload = null;
    fpClipboardCopied = false;
    fpReasonCode = 'modern_codec';
    fpReasonNote = '';
  }

  // ── Signal dot scroll ─────────────────────────────────────────────
  function jumpToCard(cardId: 'provenance' | 'integrity' | 'ai') {
    openCard = cardId;
    requestAnimationFrame(() => {
      const el = document.getElementById(`card-${cardId}`);
      if (!el) return;
      const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
      el.scrollIntoView({ behavior: reduced ? 'auto' : 'smooth', block: 'start' });
      // Move focus to the card's toggle so keyboard users land on it too.
      el.querySelector<HTMLElement>(`[aria-controls="card-${cardId}-body"]`)?.focus({ preventScroll: true });
    });
  }

  // ── Dot colour helpers ─────────────────────────────────────────────
  // Locked 2026-05-10: green=positive, amber=concern/uncertain, red=explicit
  // suspicious/manipulation evidence, grey=no signal to surface.  Mirrors the
  // overall-trust pill colour vocabulary for consistency.
  function dotBgClass(state: DotState): string {
    if (state === 'pass') return 'bg-malachite dark:bg-malachite-light';
    if (state === 'concern') return 'bg-amber dark:bg-amber-light';
    if (state === 'suspicious') return 'bg-cinnabar dark:bg-cinnabar-light';
    if (state === 'suppressed') return 'bg-flint/40';
    if (state === 'empty-data') return 'bg-flint/30';
    return 'bg-flint/30';
  }

  function dotPulse(state: DotState): boolean {
    return state === 'suspicious' || state === 'concern';
  }

  function highestSeverityFindings(findings: AnomalyFinding[]): AnomalyFinding[] {
    const order: Record<string, number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };
    return [...findings].sort((a, b) => (order[a.severity] ?? 5) - (order[b.severity] ?? 5));
  }

  // VER-049: plain names for the AI classifier's named measurements. The ids
  // come from sidecar/app/services/deepfake.py (_heuristic_score). An id not
  // listed here is shown as it is.
  const GBM_SIGNAL_LABELS: Record<string, string> = {
    prnu_asymmetry: 'Camera sensor noise pattern',
    benford_divergence: 'Distribution of compression values',
    bitplane_regularity: 'Regularity of the lowest pixel bits',
    ca_absence: 'Missing lens colour fringing',
    channel_correlation: 'Colour channel correlation',
    color_gamut: 'Range of colours',
    cross_channel_noise_corr: 'Noise shared across colour channels',
    demosaicing_traces: 'Camera sensor colour pattern',
    frequency_energy: 'Fine detail energy',
    glcm_texture_structure: 'Texture structure',
    multiscale_gradient: 'Edges at different scales',
    noise_autocorr_tau: 'Noise grain size',
    noise_consistency: 'Noise consistency across the image',
    noise_residual: 'Noise level',
    noise_smoothed_kurtosis: 'Noise shape',
    patch_spectral_variance: 'Detail variation between areas',
    sat_lum_anomaly: 'Saturation and brightness balance',
    sharpness_consistency: 'Sharpness consistency',
    spectral_decay: 'Fall-off of fine detail',
    texture_consistency: 'Texture consistency',
    vae_grid_artefacts: 'Grid pattern left by AI image tools',
    screenshot_detected: 'Looks like a screenshot',
  };

  function gbmSignalLabel(id: string): string {
    return GBM_SIGNAL_LABELS[id] ?? id;
  }

  // An on-demand check's name without "(on demand)": its row already has an On-demand chip.
  function onDemandName(id: string): string {
    return (DETECTOR_ID_LABELS[id] ?? id).replace(/ \(on demand\)$/, '');
  }

  // HLP1-045 (Paul, W48-17): the AI image comparison's per-class bars show
  // about 20% for every class whatever the image, so they are not reliable.
  // Hidden until a fix ships; the comparison's own score still shows.
  const SHOW_CLIP_CLASS_BARS = false;

  // ── Batch helpers ──────────────────────────────────────────────────
  // VER-021, VER-022: a batch row shows the band the backend set (the one the
  // result page shows), not a guess from the raw score. A restored session
  // has no result, so fall back to the stored band, then to the score.
  function batchBand(item: BatchItem): { level: DisplayTrustLevel; label: string } {
    const band = item.result?.verdict?.band ?? item.band ?? null;
    const pick = { verdict: band ? ({ band } as Verdict) : null, overallTrust: item.overallTrust ?? 0 };
    return {
      level: verdictTrustLevel(pick) ?? getTrustLevel(pick.overallTrust),
      label: trustLevelLabel(pick),
    };
  }

  const batchCompleted = $derived(batchItems.filter(i => i.status === 'done' || i.status === 'error').length);
  const batchQueued = $derived(batchItems.filter(i => i.status === 'queued').length);

  function addBatchFiles(files: { filePath: string; fileName: string }[]) {
    const existing = new Set(batchItems.map(i => i.filePath));
    const newItems: BatchItem[] = files
      .filter(f => !existing.has(f.filePath))
      .map(f => ({
        id: `${Date.now()}-${Math.random()}`,
        filePath: f.filePath,
        fileName: f.fileName,
        status: 'queued' as BatchItemStatus,
        result: null,
        overallTrust: null,
        error: null,
        startedAt: null,
        finishedAt: null,
      }));
    batchItems = [...batchItems, ...newItems];
  }

  async function handleBatchDrop(e: DragEvent) {
    e.preventDefault();
    batchDragOver = false;
    const files = e.dataTransfer?.files;
    if (!files?.length) return;
    // Same gate as the picker and the single drops: a file Jura Trace says
    // it does not verify never enters the queue.
    const all = Array.from(files);
    const supported = all.filter(f => isSupportedFile(f.name));
    const rejected = all.find(f => !isSupportedFile(f.name));
    if (rejected) rejectUnsupported(rejected.name);
    if (supported.length) {
      addBatchFiles(supported.map(f => ({ filePath: (f as any).path || f.name, fileName: f.name })));
    }
  }

  async function handleBatchBrowse() {
    const files = await openBatchFileDialog();
    if (files.length) addBatchFiles(files);
  }

  async function runBatch() {
    if (batchRunning) return;
    batchRunning = true;

    async function processItem(item: BatchItem) {
      batchItems = batchItems.map(i => i.id === item.id ? { ...i, status: 'running' as BatchItemStatus, startedAt: Date.now() } : i);
      try {
        const res = await verifyFile(item.filePath, verifyMode);
        noteCheckResult(res);
        batchItems = batchItems.map(i => i.id === item.id ? {
          ...i, status: 'done' as BatchItemStatus, result: res, overallTrust: res.overallTrust,
          documentMode: isDocumentMode(res), band: res.verdict?.band ?? null, finishedAt: Date.now(),
        } : i);
      } catch (err: any) {
        batchItems = batchItems.map(i => i.id === item.id ? { ...i, status: 'error' as BatchItemStatus, error: err?.message ?? 'Unknown error', finishedAt: Date.now() } : i);
      }
    }

    const queued = batchItems.filter(i => i.status === 'queued');
    for (const item of queued) {
      await processItem(item);
    }
    batchRunning = false;
    persistBatchList();
  }

  /** Cache the lightweight batch list (scores only) so it survives navigation.
   *  The heavy per-item `result` is intentionally not persisted. */
  function persistBatchList() {
    const items = batchItems
      .filter(i => i.status === 'done' || i.status === 'error')
      .map(i => ({
        id: i.id,
        fileName: i.fileName,
        filePath: i.filePath,
        status: i.status as 'done' | 'error',
        overallTrust: i.overallTrust,
        documentMode: i.documentMode ?? false,
        band: i.band ?? null,
        error: i.error,
        startedAt: i.startedAt,
        finishedAt: i.finishedAt,
      }));
    if (items.length) {
      saveBatchSession({ items, mode: verifyMode, savedAt: new Date().toISOString() });
    } else {
      clearBatchSession();
    }
  }

  function removeBatchItem(id: string) {
    batchItems = batchItems.filter(i => i.id !== id);
    if (expandedBatchId === id) expandedBatchId = null;
    if (!batchRunning) persistBatchList();
  }

  function clearBatch() {
    batchItems = [];
    expandedBatchId = null;
    batchDrilldownActive = false;
    clearBatchSession();
  }

  /** Open the full forensic result for a single batch item ("investigate
   *  further").  Reuses the single-image result view by pointing the shared
   *  result state at this item; the preview `$effect` rebuilds from filePath. */
  function openBatchResult(item: BatchItem) {
    if (item.result) {
      result = item.result;
      onlineLookups = [];
      fileName = item.fileName;
      filePath = item.filePath;
      sampleName = null;
      checked = true;
      error = null;
      errorType = null;
      batchDrilldownActive = true;
      if (typeof window !== 'undefined') window.scrollTo({ top: 0, behavior: 'smooth' });
    } else if (item.filePath) {
      // List was restored from cache — the heavy result is gone, so re-verify
      // this file on demand to populate the full view. This is a fresh verify
      // and therefore clears the batch cache (see runFileVerification).
      batchDrilldownActive = true;
      void runFileVerification(item.filePath, item.fileName);
    }
  }

  /** Return from a batch drill-in to the batch results list. */
  function backToBatchList() {
    batchDrilldownActive = false;
    result = null;
    onlineLookups = [];
    recordExportNote = null;
    checked = false;
    error = null;
    errorType = null;
    activeTab = 'batch';
  }

  /** Tab switch that also leaves any batch drill-in. */
  function selectTab(tab: 'file' | 'batch' | 'url') {
    if (tab !== 'batch') batchDrilldownActive = false;
    activeTab = tab;
  }

  function downloadBatchReport() {
    const completed = batchItems.filter(i => i.status === 'done' && i.result);
    if (completed.length === 0) return;
    const dateStr = new Date().toISOString().slice(0, 10);
    const csvHeaders = 'Filename,Verdict,AI check,Trust Score,Mode,Date\n';
    const csvRows = completed.map(item => {
      const r = item.result!;
      // B5: a PDF has no score and no AI verdict, only its band.
      const docMode = isDocumentMode(r);
      // VER-020: the Verdict column is the band shown on screen. The AI
      // check's own reading goes in its own column.
      const verdict = docMode
        ? `document mode, ${trustLevelLabel(r).toLowerCase()}`
        : trustLevelLabel(r);
      const aiCheck = docMode ? '' : (r.deepfakeResult?.verdictLevel ?? '');
      const trust = docMode ? '' : Math.round(r.overallTrust * 100);
      const rawMode = r.mode ?? verifyMode;
      const mode = rawMode === 'standard' ? 'Quick' : 'Deep';
      const date = item.finishedAt ? new Date(item.finishedAt).toISOString().slice(0, 10) : dateStr;
      const name = item.fileName.replace(/"/g, '""');
      return `"${name}","${verdict}","${aiCheck}",${trust},"${mode}","${date}"`;
    }).join('\n');
    const blob = new Blob([csvHeaders + csvRows], { type: 'text/csv;charset=utf-8;' });
    const dlUrl = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = dlUrl;
    a.download = `jura-batch-results-${dateStr}.csv`;
    a.click();
    URL.revokeObjectURL(dlUrl);
  }
</script>

<!-- ─── Full-size image overlay ────────────────────────────────────── -->
{#if showImageOverlay && previewUrl}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <!-- Backdrop onclick is a redundant pointer convenience; Escape (via focusTrap) and the close button are the keyboard paths. -->
  <div
    class="fixed inset-0 z-[100] bg-black/85 flex items-center justify-center cursor-zoom-out"
    role="dialog"
    aria-label="Full-size image preview, press Escape to close"
    aria-modal="true"
    tabindex="-1"
    use:focusTrap={{ onEscape: () => { showImageOverlay = false; } }}
    onclick={() => showImageOverlay = false}
  >
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <!-- stopPropagation on the image prevents the backdrop dismiss from firing when clicking the image itself; Escape is the keyboard close path. -->
    <img
      src={previewUrl}
      alt="Full-size preview of {fileName}"
      class="max-w-[90vw] max-h-[90vh] rounded-lg shadow-2xl"
      onclick={(e) => e.stopPropagation()}
    />
    <button
      class="absolute top-4 right-4 w-10 h-10 flex items-center justify-center rounded-full bg-white/80 dark:bg-graphite/80 text-obsidian dark:text-quartz
             hover:bg-white dark:hover:bg-graphite focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
      aria-label="Close image preview"
      onclick={() => showImageOverlay = false}
    >
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>
      </svg>
    </button>
  </div>
{/if}

<!-- ─── Export report modal ────────────────────────────────────────── -->
{#if showReportModal}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <!-- Backdrop onclick is a redundant pointer convenience; Escape (via focusTrap) and the close button are the keyboard paths. -->
  <div
    class="fixed inset-0 z-50 bg-black/60 flex items-center justify-center p-4"
    role="dialog"
    aria-label="Export report"
    aria-modal="true"
    tabindex="-1"
    use:focusTrap={{ onEscape: () => { showReportModal = false; } }}
    onclick={(e) => { if (e.target === e.currentTarget) showReportModal = false; }}
  >
    <div class="bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl p-6 w-full max-w-md space-y-4">
      <h2 class="font-serif text-lg text-obsidian dark:text-quartz">Export report</h2>
      <div class="space-y-3">
        <div>
          <label for="v2-analyst-name" class="block text-xs muted-help mb-1">Analyst name (optional)</label>
          <input id="v2-analyst-name" type="text" bind:value={analystName}
            class="w-full bg-gray-50 dark:bg-obsidian border border-border-light dark:border-border-dark rounded px-3 py-2 text-sm text-obsidian dark:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light" />
        </div>
        <div>
          <label for="v2-analyst-org" class="block text-xs muted-help mb-1">Organisation (optional)</label>
          <input id="v2-analyst-org" type="text" bind:value={analystOrg}
            class="w-full bg-gray-50 dark:bg-obsidian border border-border-light dark:border-border-dark rounded px-3 py-2 text-sm text-obsidian dark:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light" />
        </div>
        <div>
          <label for="v2-case-ref" class="block text-xs muted-help mb-1">Case reference (optional)</label>
          <input id="v2-case-ref" type="text" bind:value={analystCaseRef}
            class="w-full bg-gray-50 dark:bg-obsidian border border-border-light dark:border-border-dark rounded px-3 py-2 text-sm text-obsidian dark:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light" />
        </div>
        <div>
          <label for="v2-report-format" class="block text-xs muted-help mb-1">Format</label>
          <select id="v2-report-format" bind:value={reportFormat}
            class="w-full bg-gray-50 dark:bg-obsidian border border-border-light dark:border-border-dark rounded px-3 py-2 text-sm text-obsidian dark:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light">
            <option value="standard">Short</option>
            <option value="detailed">Full</option>
          </select>
          <p class="mt-1 text-xs muted-help">Full adds the technical appendix and a declaration for you to sign.</p>
        </div>
      </div>
      <div class="flex gap-3 justify-end pt-2">
        <button
          class="px-4 py-2 min-h-[44px] text-sm text-flint-dark dark:text-flint-light border border-border-light dark:border-border-dark rounded-lg hover:text-obsidian dark:hover:text-quartz transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
          onclick={() => showReportModal = false}
        >Cancel</button>
        <button
          class="px-4 py-2 min-h-[44px] text-sm bg-lapis text-white rounded-lg font-medium hover:bg-lapis-dark transition-colors disabled:opacity-50
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
          disabled={exportingReport}
          onclick={handleExportReport}
        >{exportingReport ? 'Generating…' : 'Export PDF'}</button>
      </div>
    </div>
  </div>
{/if}

<!-- ─── False positive modal ───────────────────────────────────────── -->
{#if showFalsePositiveModal}
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
  <!-- Backdrop onclick is a redundant pointer convenience; Escape (via focusTrap) and the close button are the keyboard paths. -->
  <div
    class="fixed inset-0 z-50 bg-black/60 flex items-center justify-center p-4"
    role="dialog"
    aria-label="Report a wrong result"
    aria-modal="true"
    tabindex="-1"
    use:focusTrap={{ onEscape: () => { handleFpModalClose(); } }}
    onclick={(e) => { if (e.target === e.currentTarget) handleFpModalClose(); }}
  >
    <div class="bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl p-6 w-full max-w-md space-y-4">
      <h2 class="font-serif text-lg text-obsidian dark:text-quartz">Report a wrong result</h2>
      {#if fpSubmitted}
        <!-- Success state — user has saved locally + a mailto launch was attempted.
             We cannot reliably detect whether the OS handled the mailto:, so the
             clipboard fallback is always offered alongside the verbal hint. -->
        <div role="status" aria-live="polite" class="space-y-3">
          <p class="text-malachite-dark dark:text-malachite-light text-sm">
            ✓ Saved locally.
          </p>
          <p class="text-xs muted-help leading-relaxed">
            Your email client should have opened with a pre-filled report. Review and send
            it to contribute this case to model improvement.
          </p>
          <p class="text-xs muted-help leading-relaxed">
            If nothing opened, you can copy the report and email it manually:
          </p>
          <div class="flex flex-wrap gap-2 items-center pt-1">
            <button
              type="button"
              class="px-3 py-2 min-h-[44px] text-xs bg-gray-100 dark:bg-obsidian border border-border-light dark:border-border-dark rounded-lg text-obsidian dark:text-quartz hover:bg-gray-200 dark:hover:bg-graphite-dark transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
              onclick={handleFpCopyToClipboard}
              aria-live="polite"
            >{fpClipboardCopied ? '✓ Copied' : 'Copy report to clipboard'}</button>
            <span class="text-xs muted-help">Send to</span>
            <a
              href="mailto:{FP_FEEDBACK_EMAIL}"
              class="text-xs text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded"
            >{FP_FEEDBACK_EMAIL}</a>
          </div>
          <p class="text-[11px] muted-help leading-relaxed pt-2 border-t border-border-light dark:border-border-dark">
            The email holds only the reason, the file type, the app version, your operating system and the time. Your notes stay on this computer.
          </p>
          <div class="flex justify-end pt-2">
            <button
              class="px-4 py-2 min-h-[44px] text-sm text-flint-dark dark:text-flint-light border border-border-light dark:border-border-dark rounded-lg hover:text-obsidian dark:hover:text-quartz transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
              onclick={handleFpModalClose}
            >Close</button>
          </div>
        </div>
      {:else}
        <div class="space-y-3">
          <div>
            <label for="v2-fp-reason" class="block text-xs muted-help mb-1">Reason</label>
            <select id="v2-fp-reason" bind:value={fpReasonCode}
              class="w-full bg-gray-50 dark:bg-obsidian border border-border-light dark:border-border-dark rounded px-3 py-2 text-sm text-obsidian dark:text-quartz focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light">
              <option value="modern_codec">Modern codec (AVIF/WebP)</option>
              <option value="high_iso">High ISO / grain</option>
              <option value="heavy_editing">Heavy post-processing</option>
              <option value="scanner">Scanned document</option>
              <option value="other">Other</option>
            </select>
          </div>
          <div>
            <label for="v2-fp-note" class="block text-xs muted-help mb-1">
              Additional notes (optional, max 500 characters)
            </label>
            <p id="v2-fp-note-help" class="text-xs muted-help mb-1">
              Do not include personal data. Notes stay on this computer and are not added to the email.
            </p>
            <textarea id="v2-fp-note" bind:value={fpReasonNote} rows="3" maxlength="500"
              aria-describedby="v2-fp-note-help"
              class="w-full bg-gray-50 dark:bg-obsidian border border-border-light dark:border-border-dark rounded px-3 py-2 text-sm text-obsidian dark:text-quartz resize-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"></textarea>
          </div>
          <p class="text-xs muted-help leading-relaxed">
            Your report is saved on this device. Clicking <strong>Save &amp; prepare email</strong>
            will also open your email client with a pre-filled draft. Nothing is sent
            automatically. You choose whether to send it.
          </p>
        </div>
        <div class="flex gap-3 justify-end pt-2">
          <button
            class="px-4 py-2 min-h-[44px] text-sm text-flint-dark dark:text-flint-light border border-border-light dark:border-border-dark rounded-lg hover:text-obsidian dark:hover:text-quartz transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
            onclick={handleFpModalClose}
          >Cancel</button>
          <button
            class="px-4 py-2 min-h-[44px] text-sm bg-lapis text-white rounded-lg font-medium hover:bg-lapis-dark transition-colors disabled:opacity-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
            disabled={fpSubmitting}
            onclick={handleFalsePositiveSubmit}
          >{fpSubmitting ? 'Saving…' : 'Save & prepare email'}</button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<!-- ─── Page ─────────────────────────────────────────────────────────────
     NOTE: this component renders inside the layout <main id="main-content">
     wrapper. Using a second <main> here is invalid HTML (nested main) and
     creates a duplicate id that breaks skip-link navigation. Use <div>. -->
<div class="max-w-[900px] mx-auto px-6 py-8 pb-16">

  <!-- Header -->
  <div class="flex items-center gap-3 mb-6">
    <h1 class="font-serif text-2xl text-obsidian dark:text-quartz">Verify</h1>
  </div>

  <!-- EnhancedModeBanner removed 2026-04-25 — Enhanced is now the
       default NetworkMode (set in src-tauri/src/network_mode.rs::Default
       and the get_network_mode fallbacks), so first-run users already
       get full validation without a nudge. -->

  <!-- Mode selector + sidecar status row -->
  <div class="flex items-center gap-3 mb-5 flex-wrap">
    <!-- ARIA radiogroup pattern: checked radio is in the tab sequence (tabindex 0),
         unchecked radios are removed from it (tabindex -1). Arrow keys move focus
         and selection within the group. This matches the ARIA 1.2 radio-group pattern. -->
    <div
      role="radiogroup"
      aria-label="Check depth: Quick or Deep"
      aria-describedby="v2-mode-hint"
      class="flex rounded-lg border border-border-light dark:border-border-dark overflow-hidden"
      tabindex="-1"
      onkeydown={(e) => {
        const modes: VerifyMode[] = ['standard', 'deep'];
        const idx = modes.indexOf(verifyMode);
        if (e.key === 'ArrowRight' || e.key === 'ArrowDown') {
          e.preventDefault();
          const next = modes[(idx + 1) % modes.length];
          verifyMode = next;
          localStorage.setItem('jura-verify-mode', next);
          (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[role=radio]')[modes.indexOf(next)]?.focus();
        } else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') {
          e.preventDefault();
          const prev = modes[(idx - 1 + modes.length) % modes.length];
          verifyMode = prev;
          localStorage.setItem('jura-verify-mode', prev);
          (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[role=radio]')[modes.indexOf(prev)]?.focus();
        }
      }}
    >
      {#each [
        // VER-015: shown as Quick. The value stays 'standard' (stored
        // setting and backend mode); "Standard" now names only the network mode.
        { mode: 'standard' as VerifyMode, label: 'Quick', description: '~15s' },
        { mode: 'deep' as VerifyMode, label: 'Deep', description: '~60s' },
        // Archival mode removed 2026-04-22 — it ran the same pipeline as Deep
        // (src-tauri/src/lib.rs:1986) and the advertised 40-frame video
        // extraction was capped at 12 by the sidecar.  Re-introduce once
        // proper differentiation lands (uncapped frames, scanner-calibrated
        // tolerances).  The 'archival' VerifyMode value is retained in
        // `lib/types.ts` for API back-compat and aliases to 'deep' in Rust.
      ] as opt}
        <button
          class="px-3 py-1.5 text-xs font-medium transition-colors min-h-[36px]
                 {verifyMode === opt.mode
                   ? 'bg-lapis text-white dark:bg-lapis-light dark:text-obsidian'
                   : 'text-flint-dark dark:text-flint-light hover:text-obsidian dark:hover:text-quartz'}
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis-light"
          role="radio"
          aria-checked={verifyMode === opt.mode}
          tabindex={verifyMode === opt.mode ? 0 : -1}
          onclick={() => { verifyMode = opt.mode; localStorage.setItem('jura-verify-mode', opt.mode); }}
        >{opt.label} <span class="ml-0.5 {verifyMode === opt.mode ? 'text-white dark:text-obsidian' : 'text-flint-dark dark:text-flint-light'}">{opt.description}</span></button>
      {/each}
    </div>
    <ContextualHelpLink
      href="/help/verify#investigation-modes"
      label="Learn about investigation modes"
    />

    <!-- DES-024: the engine status shows once. The pill is hidden while the
         error banner already says the engine is not running, and after a
         check, where the "Checks run" line in the result says it instead. -->
    {#if !(checked && result) && errorType !== 'sidecar'}
    <div
      class="flex items-center gap-1.5 text-xs px-3 py-1.5 rounded-full border
             {sidecarAvailable
               ? 'bg-malachite/10 text-malachite-dark dark:text-malachite-light border-malachite/20'
               : 'bg-amber/10 text-amber-dark dark:text-amber-light border-amber/20'}"
      role="status"
      aria-label={sidecarAvailable ? 'Analysis Engine running' : 'Analysis Engine not running. Some checks will not run.'}
    >
      <span class="w-1.5 h-1.5 rounded-full {sidecarAvailable ? 'bg-malachite' : 'bg-amber dark:bg-amber-light'}" aria-hidden="true"></span>
      {sidecarAvailable ? 'Analysis Engine running' : 'Analysis Engine not running'}
      {#if !sidecarAvailable}
        <a
          href="/settings"
          class="ml-1 underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-amber-dark dark:focus-visible:ring-amber-light rounded"
          aria-label="Analysis Engine not running. Go to Settings to check service status."
        >Settings</a>
      {/if}
    </div>
    {/if}

    {#if checked && result}
      <button
        class="text-xs text-lapis dark:text-lapis-light hover:text-lapis-dark dark:hover:text-quartz underline underline-offset-2 hover:no-underline transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded px-2 py-1 min-h-[36px]"
        onclick={reset}
        aria-label="Clear this result and verify a different file"
      >Verify another file</button>
    {/if}

    <!-- VER-014: what Deep adds. Quick and Deep checks follow
         src-tauri/src/verify/pipeline.rs (standard and deep groups). -->
    <p id="v2-mode-hint" class="basis-full text-xs muted-help">
      Deep adds five checks that count in the score, and two that are shown but do not change it. About 60 seconds.
    </p>
  </div>

  <!-- Error banner -->
  {#if error}
    <div
      class="mb-5 rounded-lg px-4 py-3 text-sm border
        {errorType === 'sidecar' ? 'bg-amber/10 border-amber/30 text-amber-dark dark:text-amber-light' :
         errorType === 'format'  ? 'bg-lapis/10 border-lapis/30 text-lapis dark:text-lapis-light' :
         'bg-cinnabar/10 border-cinnabar/30 text-cinnabar-dark dark:text-cinnabar-light'}"
      role="alert"
      aria-live="assertive"
      data-testid="error-banner"
      data-error-code={errorType}
    >
      <span class="font-medium">{errorType === 'sidecar' ? 'Analysis Engine not running' : errorType === 'format' ? 'Unsupported format' : errorType === 'network' ? 'Network error' : 'Error'}:</span>
      {error}
      {#if errorType === 'general' && errorDetail}
        <p class="mt-1 font-mono text-xs break-words select-text" data-testid="error-detail">{errorDetail}</p>
      {/if}
      {#if errorType === 'sidecar'}
        <a
          href="/settings"
          class="ml-1 underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-amber-dark dark:focus-visible:ring-amber-light rounded"
        >Go to Settings to check service status.</a>
      {/if}
    </div>
  {/if}

  <!-- ── Input panel ─────────────────────────────────────────────── -->
  {#if !checked || !result}
    <div class="mb-6 bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl overflow-hidden">
      <!-- Tab bar -->
      <div
        role="tablist"
        aria-label="Verification input method"
        tabindex="-1"
        class="flex border-b border-border-light dark:border-border-dark"
        onkeydown={(e) => {
          // DES-022: ARIA tabs pattern, as the mode radiogroup above.
          const tabs: Array<'file' | 'batch' | 'url'> = ['file', 'batch', 'url'];
          const idx = tabs.indexOf(activeTab as 'file' | 'batch' | 'url');
          let next: 'file' | 'batch' | 'url' | null = null;
          if (e.key === 'ArrowRight') next = tabs[(idx + 1) % tabs.length];
          else if (e.key === 'ArrowLeft') next = tabs[(idx - 1 + tabs.length) % tabs.length];
          else if (e.key === 'Home') next = tabs[0];
          else if (e.key === 'End') next = tabs[tabs.length - 1];
          if (!next) return;
          e.preventDefault();
          selectTab(next);
          document.getElementById(`v2-tab-btn-${next}`)?.focus();
        }}
      >
        {#each [
          { id: 'file', label: 'File' },
          { id: 'batch', label: 'Batch', badge: batchItems.length > 0 ? batchItems.length : null },
          { id: 'url', label: 'URL' },
        ] as tab}
          <button
            class="px-5 py-3 text-sm font-medium border-b-2 -mb-px transition-colors flex items-center gap-1.5
                   {activeTab === tab.id
                     ? 'text-lapis dark:text-lapis-light border-lapis-light'
                     : 'text-flint-dark dark:text-flint-light border-transparent hover:text-obsidian dark:hover:text-quartz'}
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis-light"
            role="tab"
            aria-selected={activeTab === tab.id}
            tabindex={activeTab === tab.id ? 0 : -1}
            aria-controls="v2-tab-{tab.id}"
            id="v2-tab-btn-{tab.id}"
            onclick={() => selectTab(tab.id as 'file' | 'batch' | 'url')}
          >
            {tab.label}
            {#if (tab as any).badge}
              <span class="text-[10px] text-flint-dark dark:text-flint-light" aria-label="{(tab as any).badge} files queued">({(tab as any).badge})</span>
            {/if}
          </button>
        {/each}
      </div>

      <!-- File tab -->
      {#if activeTab === 'file'}
        <div id="v2-tab-file" role="tabpanel" aria-labelledby="v2-tab-btn-file" class="p-4">
          <button
            class="w-full border-2 border-dashed rounded-lg p-10 text-center transition-all duration-200 cursor-pointer
                   {dragOver ? 'border-lapis-light bg-lapis/5' : 'border-border-light dark:border-border-dark hover:border-lapis/50'}
                   {loading ? 'opacity-60 pointer-events-none' : ''}
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
            ondragover={handleDragOver}
            ondragleave={handleDragLeave}
            ondrop={handleDrop}
            onclick={handleFileClick}
            aria-busy={loading}
            aria-label={loading ? undefined : `Drop a file to check, or press Enter to choose one. Formats: ${SUPPORTED_FORMATS_LABEL}.`}
          >
            {#if loading}
              <div class="flex flex-col items-center gap-3">
                <div class="w-6 h-6 border-2 border-lapis-light border-t-transparent rounded-full motion-safe:animate-spin" role="status" aria-label="Analysing"></div>
                <p class="text-sm text-obsidian dark:text-quartz font-medium">
                  {#if powerSaverEnabled && analysisElapsed >= 5}
                    Restarting analysis engine…
                  {:else}
                    {verifyMode === 'deep' ? 'Running a deep check, up to 60 seconds…' : 'Running a quick check, usually under 15 seconds…'}
                  {/if}
                </p>
                {#if fileName}
                  <p class="text-xs muted-help">{fileName}</p>
                {/if}
                <!-- Power-saver disclosure shown immediately (not after 5 s) so a
                     respawn pause is recognisable as expected behaviour from the
                     start of the verify, not 5 s in.  Persona-testing 30 April
                     2026 flagged the silent first 5 s as a crash-look that
                     drives force-quits during respawn. -->
                {#if powerSaverEnabled && analysisElapsed < 5}
                  <p class="text-xs muted-help max-w-xs text-center">
                    Power-saver mode is on. If the engine was idle, the first verification may take an extra 30–90 seconds.
                  </p>
                {/if}
                {#if analysisElapsed > 2}
                  <p class="text-xs muted-help tabular-nums">{analysisElapsed}s elapsed</p>
                {/if}
              </div>
            {:else}
              <div class="flex flex-col items-center gap-2">
                <svg class="w-10 h-10 text-flint-dark dark:text-flint-light" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"
                    d="M9 12l2 2 4-4m5.618-4.016A11.955 11.955 0 0112 2.944a11.955 11.955 0 01-8.618 3.04A12.02 12.02 0 003 9c0 5.591 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.042-.133-2.052-.382-3.016z"/>
                </svg>
                <p class="text-obsidian dark:text-quartz font-medium">Drop a file to verify</p>
                <p class="text-xs muted-help">or click to browse</p>
                <p class="text-xs muted-help mt-1">JPEG · PNG · TIFF · WebP · HEIC · AVIF · PDF</p>
                <p class="text-xs muted-help mt-2">
                  Detection accuracy varies by image type and source device. For high-stakes or
                  evidentiary work, read
                  <a
                    href="/help/model-cards"
                    class="underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                    onclick={(e) => e.stopPropagation()}
                  >what the models do and do not cover</a>.
                </p>
              </div>
            {/if}
          </button>
          {#if !loading && !result}
            <!-- BL-UX-006: the practice images stay reachable after first run. -->
            <p class="mt-3 text-center text-xs muted-help">
              No file to hand?
              <button
                type="button"
                class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                onclick={() => runSampleVerification(FIRST_SAMPLE)}
                data-testid="try-practice-image"
              >Try a practice image</button>.
            </p>
          {/if}
          {#if loading}
            <div class="mt-3 flex justify-center">
              <button
                class="text-xs text-flint-dark dark:text-flint-light hover:text-cinnabar-dark dark:text-cinnabar-light dark:hover:text-cinnabar-light transition-colors px-3 py-1.5 min-h-[36px]
                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded"
                onclick={cancelAnalysis}
              >Cancel analysis</button>
            </div>
          {/if}
        </div>
      {/if}

      <!-- URL tab -->
      {#if activeTab === 'url'}
        <div id="v2-tab-url" role="tabpanel" aria-labelledby="v2-tab-btn-url" class="p-4">
          <label for="v2-url-input" class="block text-xs muted-help mb-2">
            Image URL
          </label>
          <div class="flex gap-2">
            <input
              id="v2-url-input"
              type="url"
              bind:value={urlInput}
              placeholder="https://example.com/image.jpg"
              disabled={loading}
              onkeydown={(e) => { if (e.key === 'Enter' && urlInput.trim() && !loading) runUrlVerification(); }}
              class="flex-1 bg-gray-50 dark:bg-obsidian border border-border-light dark:border-border-dark rounded-lg px-3 py-2.5 text-sm text-obsidian dark:text-quartz placeholder:text-flint-dark dark:text-flint-light dark:placeholder:text-flint-light/50
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light disabled:opacity-50"
            />
            <button
              class="px-4 py-2.5 min-h-[44px] bg-lapis text-white text-sm font-medium rounded-lg hover:bg-lapis-dark transition-colors disabled:opacity-50
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
              disabled={!urlInput.trim() || loading}
              onclick={runUrlVerification}
            >{loading ? 'Analysing…' : 'Verify'}</button>
          </div>
        </div>
      {/if}

      <!-- Batch tab -->
      {#if activeTab === 'batch' && !batchDrilldownActive}
        <div id="v2-tab-batch" role="tabpanel" aria-labelledby="v2-tab-btn-batch" class="p-4">
          <!-- Drop zone -->
          <button
            class="w-full border-2 border-dashed rounded-lg p-8 text-center transition-all duration-200 cursor-pointer
                   {batchDragOver ? 'border-lapis-light bg-lapis/5' : 'border-border-light dark:border-border-dark hover:border-lapis/50'}
                   {batchRunning ? 'opacity-60 pointer-events-none' : ''}
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light focus-visible:ring-offset-2 focus-visible:ring-offset-white dark:focus-visible:ring-offset-graphite"
            ondragover={(e) => { e.preventDefault(); batchDragOver = true; }}
            ondragleave={() => { batchDragOver = false; }}
            ondrop={handleBatchDrop}
            onclick={handleBatchBrowse}
            aria-label="Drop multiple files to verify, or click to browse for batch verification"
          >
            <div class="flex flex-col items-center gap-2">
              <svg class="w-8 h-8 text-flint-dark dark:text-flint-light" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"
                  d="M9 12l2 2 4-4m5.618-4.016A11.955 11.955 0 0112 2.944a11.955 11.955 0 01-8.618 3.04A12.02 12.02 0 003 9c0 5.591 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.042-.133-2.052-.382-3.016z" />
              </svg>
              <p class="text-obsidian dark:text-quartz font-medium">Drop multiple files to verify</p>
              <p class="text-xs muted-help">or click to choose files. They are checked one at a time.</p>
              <p class="text-xs muted-help mt-1">JPEG · PNG · TIFF · WebP · HEIC · AVIF · PDF</p>
            </div>
          </button>

          <!-- Batch controls -->
          {#if batchItems.length > 0}
            <div class="flex items-center justify-between mt-4 flex-wrap gap-3">
              <div class="flex items-center gap-3">
                <button
                  class="px-4 py-2.5 min-h-[44px] bg-lapis text-white text-sm font-medium rounded-lg hover:bg-lapis-dark transition-colors
                         disabled:opacity-50 disabled:cursor-not-allowed
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
                  onclick={runBatch}
                  disabled={batchRunning || batchQueued === 0}
                >
                  {batchRunning ? 'Running…' : 'Run Batch'}
                </button>
                <span class="text-xs muted-help">{batchCompleted} of {batchItems.length} complete</span>
              </div>
              <div class="flex items-center gap-2">
                {#if batchCompleted > 0}
                  <button
                    class="text-xs px-3 py-2 min-h-[44px] inline-flex items-center gap-1.5 rounded border border-malachite/50
                           text-malachite-dark dark:text-malachite-light hover:bg-malachite/10 transition-colors
                           focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
                    onclick={downloadBatchReport}
                    aria-label="Download batch verification results as a CSV spreadsheet"
                  >
                    <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12 16v-8m0 8l-3-3m3 3l3-3M4 20h16" />
                    </svg>
                    Download CSV
                  </button>
                {/if}
                <button
                  class="text-xs text-flint-dark dark:text-flint-light hover:text-obsidian dark:hover:text-quartz transition-colors px-2 py-1 rounded
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
                  onclick={clearBatch}
                  disabled={batchRunning}
                >Clear all</button>
              </div>
            </div>

            <!-- Results table -->
            <div class="mt-4 bg-gray-50 dark:bg-obsidian border border-border-light dark:border-border-dark rounded-lg overflow-x-auto">
              <div class="grid grid-cols-[1fr_90px_70px_70px_36px] gap-3 px-4 py-2 border-b border-border-light dark:border-border-dark
                          text-[10px] section-label uppercase tracking-wide min-w-[480px]">
                <span>File</span>
                <span>Status</span>
                <span>Trust</span>
                <span>Duration</span>
                <span></span>
              </div>
              {#each batchItems as item (item.id)}
                <div class="border-b border-border-light dark:border-border-dark/50 last:border-0 min-w-[480px]">
                  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
                  <!-- role="button" and tabindex=0 are set together when status is 'done'; the element is interactive in that state. -->
                  <div
                    class="w-full grid grid-cols-[1fr_90px_70px_70px_36px] gap-3 px-4 py-2.5 text-left
                           {item.status === 'done' ? 'cursor-pointer hover:bg-white/[0.03]' : ''}
                           {expandedBatchId === item.id ? 'bg-lapis/5' : ''}"
                    onclick={() => { if (item.status === 'done') expandedBatchId = expandedBatchId === item.id ? null : item.id; }}
                    onkeydown={(e) => { if ((e.key === 'Enter' || e.key === ' ') && item.status === 'done') { e.preventDefault(); expandedBatchId = expandedBatchId === item.id ? null : item.id; } }}
                    role={item.status === 'done' ? 'button' : undefined}
                    tabindex={item.status === 'done' ? 0 : undefined}
                    aria-expanded={item.status === 'done' ? expandedBatchId === item.id : undefined}
                  >
                    <span class="text-sm text-obsidian dark:text-quartz truncate self-center" title={item.filePath}>{item.fileName}</span>
                    <span class="text-xs self-center">
                      {#if item.status === 'queued'}
                        <span class="text-flint-dark dark:text-flint-light">Queued</span>
                      {:else if item.status === 'running'}
                        <span class="flex items-center gap-1.5">
                          <span class="w-3 h-3 border-2 border-lapis-light border-t-transparent rounded-full motion-safe:animate-spin" role="status" aria-label="Verifying"></span>
                          <span class="text-lapis dark:text-lapis-light">Running</span>
                        </span>
                      {:else if item.status === 'done' && item.documentMode}
                        <span class="font-medium px-1.5 py-0.5 rounded text-flint-dark dark:text-flint-light bg-flint/10" data-testid="batch-document-mode-tag">Document mode</span>
                      {:else if item.status === 'done'}
                        <!-- VER-021, VER-022: the band the backend set, by name, with colour as a second cue. -->
                        {@const bb = batchBand(item)}
                        <span class="font-medium px-1.5 py-0.5 rounded
                          {bb.level === 'high' ? 'text-malachite-dark dark:text-malachite-light bg-malachite/10'
                           : bb.level === 'medium' ? 'text-amber-dark dark:text-amber-light bg-amber/10'
                           : bb.level === 'inconclusive' ? 'text-flint-dark dark:text-flint-light bg-flint/10'
                           : 'text-cinnabar-dark dark:text-cinnabar-light bg-cinnabar/10'}" data-testid="batch-band">{bb.label}</span>
                      {:else}
                        <span class="text-cinnabar-dark dark:text-cinnabar-light">Error</span>
                      {/if}
                    </span>
                    <span class="text-xs tabular-nums self-center">
                      {#if item.status === 'done' && item.documentMode}
                        <!-- B5: no score for a PDF, the band only. -->
                        <span class="{item.band === 'trusted' ? 'text-malachite-dark dark:text-malachite-light' : item.band === 'uncertain' ? 'text-amber-dark dark:text-amber-light' : item.band === 'untrusted' ? 'text-cinnabar-dark dark:text-cinnabar-light' : 'text-flint-dark dark:text-flint-light'}" data-testid="batch-document-band">
                          {bandLabel(item.band)}
                        </span>
                      {:else if item.status === 'done' && item.overallTrust !== null}
                        {@const lv = batchBand(item).level}
                        <span class="{lv === 'high' ? 'text-malachite-dark dark:text-malachite-light' : lv === 'medium' ? 'text-amber-dark dark:text-amber-light' : lv === 'inconclusive' ? 'text-flint-dark dark:text-flint-light' : 'text-cinnabar-dark dark:text-cinnabar-light'}">
                          {Math.round(item.overallTrust * 100)}%
                        </span>
                      {:else}
                        <span class="text-flint-dark dark:text-flint-light">—</span>
                      {/if}
                    </span>
                    <span class="text-xs text-flint-dark dark:text-flint-light tabular-nums self-center">
                      {#if item.startedAt && item.finishedAt}
                        {formatDuration(item.startedAt, item.finishedAt)}
                      {:else}—{/if}
                    </span>
                    <button
                      class="w-9 h-9 flex items-center justify-center rounded hover:bg-white/10 text-flint-dark dark:text-flint-light hover:text-cinnabar-light transition-colors self-center
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
                      onclick={(e) => { e.stopPropagation(); removeBatchItem(item.id); }}
                      aria-label="Remove {item.fileName} from queue"
                      disabled={batchRunning && item.status === 'running'}
                    >
                      <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>
                      </svg>
                    </button>
                  </div>
                  <!-- Expanded result row -->
                  {#if expandedBatchId === item.id}
                    <div class="px-4 py-3 border-t border-border-light dark:border-border-dark/40 bg-gray-50 dark:bg-obsidian/50 text-xs space-y-2">
                      {#if item.result && item.documentMode}
                        <p class="text-flint-dark dark:text-flint-light">{DOCUMENT_MODE_SENTENCE}</p>
                        {#if item.result.c2paReadError}
                          <p class="text-flint-dark dark:text-flint-light">{item.result.c2paReadError}</p>
                        {/if}
                      {:else if item.result}
                        <p class="text-flint-dark dark:text-flint-light">
                          Detectors:
                          {[item.result.exifAnalysis, item.result.elaResult, item.result.noiseResult, item.result.copyMoveResult, item.result.deepfakeResult].filter(Boolean).length} ran
                          {#if item.result.exifAnalysis?.findings.some((f: AnomalyFinding) => f.severity === 'high' || f.severity === 'critical')}
                            · <span class="text-amber-dark dark:text-amber-light">EXIF anomalies</span>
                          {/if}
                          {#if item.result.elaResult?.suspicious}
                            · <span class="text-amber-dark dark:text-amber-light">ELA concern</span>
                          {/if}
                          {#if item.result.deepfakeResult?.suspicious}
                            · <span class="text-amber-dark dark:text-amber-light">AI detection concern</span>
                          {/if}
                        </p>
                      {:else}
                        <p class="text-flint-dark dark:text-flint-light">
                          The full detail was not kept when you left this page. Opening it checks the file again.
                        </p>
                      {/if}
                      <button
                        class="inline-flex items-center gap-1.5 px-3 py-2 min-h-[44px] rounded border border-lapis/40
                               text-lapis dark:text-lapis-light hover:bg-lapis/10 transition-colors font-medium
                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
                        onclick={(e) => { e.stopPropagation(); openBatchResult(item); }}
                      >
                        Investigate further
                        <svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
                        </svg>
                      </button>
                    </div>
                  {/if}
                  {#if item.status === 'error' && item.error}
                    <div class="px-4 py-2 border-t border-cinnabar/20 bg-cinnabar/5 text-xs text-cinnabar-dark dark:text-cinnabar-light">
                      {item.error}
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  {/if}

  <!-- ═══════════════════════════════════════════════════════════════ -->
  <!-- RESULTS — shown only after a successful verification            -->
  <!-- ═══════════════════════════════════════════════════════════════ -->
  {#if checked && result}

    <!-- ── Back to batch results (drill-in only) ─────────────────── -->
    {#if batchDrilldownActive}
      <button
        class="mb-4 inline-flex items-center gap-2 px-3 py-2 min-h-[44px] rounded-lg border border-border-light dark:border-border-dark
               text-sm text-flint-dark dark:text-flint-light hover:text-obsidian dark:hover:text-quartz hover:border-lapis/50 transition-colors
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
        onclick={backToBatchList}
      >
        <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 19l-7-7 7-7" />
        </svg>
        Back to batch results
      </button>
    {/if}

    <!-- ── Content-type suppression banner ───────────────────────── -->
    {#if aiDetectionSuppressed && result.contentTypeResult}
      <div
        class="mb-4 px-4 py-3 rounded-xl border bg-amber/10 border-amber/25"
        role="note"
        aria-label="AI checks not used"
        aria-live="polite"
      >
        <div class="flex items-start gap-3">
          <svg class="flex-shrink-0 mt-0.5 text-amber-light" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="12" cy="12" r="10"/><line x1="12" y1="16" x2="12" y2="12"/><line x1="12" y1="8" x2="12.01" y2="8"/>
          </svg>
          <div class="flex-1 min-w-0">
            <p class="text-sm text-amber-light">
              The AI checks were not used: this file looks like
              <strong class="font-medium">{result.contentTypeResult.category}</strong>
              content (confidence: {Math.round(result.contentTypeResult.confidence * 100)}%). AI-detection models are calibrated for photographs and may produce unreliable results for this content type. Documents made with an AI image tool, such as fake receipts, look the same to this check, so this result says nothing about whether the document is real.
            </p>
            <details class="mt-2 group">
              <summary class="list-none text-xs text-amber-dark dark:text-amber-light/70 cursor-pointer flex items-center gap-1.5 hover:text-amber-light transition-colors min-h-[24px]
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-amber rounded" aria-label="Why was AI detection suppressed?">
                <svg class="w-3 h-3 motion-safe:group-open:rotate-90 transition-transform duration-150 flex-shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M9 5l7 7-7 7"/>
                </svg>
                Why?
              </summary>
              <p class="mt-2 text-xs text-amber-dark dark:text-amber-light/65 leading-relaxed">{result.contentTypeResult.reasoning}</p>
            </details>
          </div>
        </div>
      </div>
    {/if}

    <!-- ── 1. Trust Score Banner ───────────────────────────────────── -->
    <section aria-label="Verification result summary" class="mb-4">
      <div class="bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl p-6 flex items-center gap-6 flex-wrap sm:flex-nowrap">

        <!-- Media preview — kind-aware: image (clickable enlarge), video
             (native controls + native fullscreen), audio (native controls),
             or a placeholder when the codec isn't webview-renderable. -->
        {#if currentPreviewKind === 'image' && previewUrl}
          <button
            class="flex-shrink-0 w-[200px] h-[150px] rounded-lg overflow-hidden border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian relative group
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
            aria-label="Image preview, click to enlarge"
            onclick={() => showImageOverlay = true}
          >
            <img
              src={previewUrl}
              alt="Preview of {fileName}"
              class="w-full h-full object-cover block"
            />
            <span
              class="absolute bottom-2 right-2 bg-black/60 text-obsidian dark:text-quartz text-[10px] px-1.5 py-0.5 rounded opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100 transition-opacity duration-150"
              aria-hidden="true"
            >Enlarge</span>
          </button>
        {:else if currentPreviewKind === 'video' && previewUrl}
          <div
            class="flex-shrink-0 w-[200px] h-[150px] rounded-lg overflow-hidden border border-border-light dark:border-border-dark bg-black relative"
          >
            <!-- preload="metadata" only fetches the moov atom (~hundreds of
                 KB); fullscreen and seeking come from the webview controls. -->
            <!-- svelte-ignore a11y_media_has_caption — local user-supplied media,
                 captions not authored by us; transcription appears in the
                 "What does it claim?" card when available. -->
            <video
              src={previewUrl}
              controls
              preload="metadata"
              muted
              class="w-full h-full object-contain bg-black"
              aria-label="Video preview of {fileName}"
            ></video>
          </div>
        {:else if currentPreviewKind === 'audio' && previewUrl}
          <div
            class="flex-shrink-0 w-[200px] h-[150px] rounded-lg overflow-hidden border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian flex flex-col items-center justify-center gap-2 px-3"
          >
            <svg class="w-8 h-8 text-flint-dark dark:text-flint-light" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M9 18V5l12-2v13" />
              <circle cx="6" cy="18" r="3" />
              <circle cx="18" cy="16" r="3" />
            </svg>
            <!-- svelte-ignore a11y_media_has_caption — see video note above. -->
            <audio
              src={previewUrl}
              controls
              preload="metadata"
              class="w-full"
              aria-label="Audio preview of {fileName}"
            ></audio>
          </div>
        {:else if fileName && (currentPreviewKind === 'unsupported' || (!previewUrl && (result?.contentType === 'video' || result?.contentType === 'audio' || result?.contentType === 'image')))}
          <div
            class="flex-shrink-0 w-[200px] h-[150px] rounded-lg overflow-hidden border border-border-light dark:border-border-dark bg-gray-50 dark:bg-obsidian flex flex-col items-center justify-center gap-2 px-4 text-center"
            role="img"
            aria-label="Preview unavailable for this file format"
          >
            <svg class="w-7 h-7 text-flint-dark dark:text-flint-light" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="3" y="3" width="18" height="18" rx="2" />
              <line x1="3" y1="9" x2="21" y2="9" />
              <line x1="9" y1="21" x2="9" y2="9" />
            </svg>
            <p class="text-[11px] muted-help leading-tight">
              {#if documentMode}
                No preview for PDF files.
              {:else}
                Preview unavailable for this codec.<br />Analysis still ran.
              {/if}
            </p>
          </div>
        {/if}

        <!-- Trust ring. Not shown in document mode: a PDF has no score. -->
        {#if !documentMode}
        <div class="flex-shrink-0 relative w-[110px] h-[110px]" data-testid="score-ring" role="img" aria-label="Trust score {trustScorePercent} per cent, {trustLabelText() || 'no result yet'}.">
          <svg class="w-full h-full -rotate-90" viewBox="0 0 100 100" aria-hidden="true" focusable="false">
            <!-- DES-007: a theme token for the track, so the full circle shows in both themes. -->
            <circle cx="50" cy="50" r="47" fill="none" class="stroke-border-light dark:stroke-graphite-light" stroke-width="9"/>
            <circle
              cx="50" cy="50" r="47"
              fill="none"
              stroke={trustStrokeColor()}
              stroke-width="9"
              stroke-linecap="round"
              stroke-dasharray="{RING_CIRC}"
              stroke-dashoffset="{ringDashoffset}"
            />
          </svg>
          <div
            class="absolute inset-0 flex flex-col items-center justify-center"
            style="opacity: {scoreRevealVisible ? 1 : 0}"
            aria-hidden="true"
          >
            <span class="font-serif text-2xl leading-none {trustColorClass()}">{trustScorePercent}<span class="text-sm">%</span></span>
          </div>
        </div>
        {/if}

        <!-- Screen-reader live summary: announces the complete settled result
             once, after the reveal animation completes (or immediately under
             prefers-reduced-motion). The animated badge and heading above still
             carry their own role="status" for immediate rendering, but this
             region provides the authoritative one-shot announcement that
             includes score + verdict + detectors-run so the user gets the full
             picture without waiting for individual elements to come into view.
             aria-live="polite" avoids interrupting in-progress speech. -->
        <div
          class="sr-only"
          role="status"
          aria-live="polite"
          aria-atomic="true"
        >
          {#if scoreRevealVisible && result}
            {#if documentMode}
              Check complete. {DOCUMENT_MODE_HEADLINE}. {trustLevelLabel(result)}. No score.
            {:else}
              Check complete. Trust score {trustScorePercent} per cent, {trustLabelText() || 'no result'}. {detectorsRun()} of {detectorsAvailable()} automatic checks ran.
            {/if}
          {/if}
        </div>

        <!-- Meta — opacity-fades in alongside the score reveal so the
             title + verdict badge + filename land as one visual unit
             at the end of the ring fill (2026-05-22 reveal animation).
             aria-live regions inside still announce immediately at
             render time, so screen reader users do not wait. -->
        <div
          class="flex-1 min-w-0"
          style="opacity: {scoreRevealVisible ? 1 : 0}"
        >
          {#if documentMode}
            <!-- B5 document mode: no score, the band from Content Credentials. -->
            <div class="flex items-center gap-2 mb-1 flex-wrap">
              <h2 class="font-serif text-xl text-obsidian dark:text-quartz" data-testid="document-mode-headline">{DOCUMENT_MODE_HEADLINE}</h2>
              <!-- The only place a PDF's band shows, so it stays, as plain text (DES-003). -->
              <span class="text-sm font-medium {trustColorClass()}" data-testid="document-mode-band">
                {trustLevelLabel(result)}
              </span>
            </div>
            <p class="text-sm text-obsidian dark:text-quartz mb-2" data-testid="document-mode-sentence">{DOCUMENT_MODE_SENTENCE}</p>
          {:else}
          <!-- VER-001, VER-002, DES-003: one name for the result, the band, as
               the heading, with one plain next step under it. The second
               label in a pill (Authentic, Review, Suspicious, Insufficient
               signal) is gone. -->
          <h2 class="font-serif text-xl text-obsidian dark:text-quartz mb-1">{trustLabelText()}</h2>
          {#if nextStepLine()}
            <p class="text-sm text-obsidian dark:text-quartz mb-1" data-testid="next-step">{nextStepLine()}</p>
          {/if}

          <!-- Methodology disclosure (Generator-track audit + trust-score doc
               review 2026-05-22): one-click path to the algorithm description.
               Placed directly under the verdict pill per pilot feedback so
               it sits in the trust card, not between the question cards
               below. Closes the Berkeley Protocol §6 reproducibility
               expectation that the scoring method be discoverable in-context. -->
          <a
            href="/help/methodology#scoring-formula"
            class="inline-block mb-2 text-[11px] text-lapis dark:text-lapis-light underline decoration-lapis/30 hover:decoration-lapis
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
          >
            How this score is calculated
          </a>
          {/if}

          <!-- Reliance note (JTV-208). Always shown with the verdict and never
               dismissible: it used to be a first-run card above the input panel
               with a dismiss button, so most people read it once, before they had
               a result to apply it to. -->
          <p class="text-xs text-text-light dark:text-quartz mb-2" role="note">
            Jura Trace gives you a second opinion, not a verdict. Use it alongside your other verification steps.
          </p>

          {#if sampleInfo(sampleName)}
            <!-- BL-UX-006: what this practice image is and what it teaches. -->
            <div class="mb-3 px-3 py-2 rounded-lg border border-lapis/30 bg-lapis/5 text-xs text-obsidian/90 dark:text-quartz/90 leading-relaxed" data-testid="sample-note">
              <p>{sampleInfo(sampleName)?.note}</p>
              <p class="mt-1.5">
                Try another practice image:
                {#each SAMPLES.filter((x) => x.name !== sampleName) as other, i (other.name)}
                  {#if i > 0}<span aria-hidden="true"> · </span>{/if}
                  <button
                    type="button"
                    class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                    onclick={() => runSampleVerification(other.name)}
                  >{other.label}</button>
                {/each}
              </p>
            </div>
          {/if}

          {#if !documentMode && verdictBasis()}
            <p class="text-xs text-obsidian/80 dark:text-quartz/80 mb-2" data-testid="verdict-basis">{verdictBasis()}</p>
          {/if}

          {#if !documentMode && capLines().length > 0}
            <!-- v1.3.0 A5 (BL-UX-007): information, not a warning colour. -->
            <div class="text-xs text-obsidian/80 dark:text-quartz/80 mb-2 space-y-0.5" data-testid="score-caps">
              {#if capLead()}<p class="font-medium">{capLead()}</p>{/if}
              {#each capLines() as line (line)}<p>{line}</p>{/each}
            </div>
          {/if}

          <p class="text-sm muted-help mb-3">
            {fileName}{#if imageDimensions()} · {imageDimensions()}{/if}
          </p>

          {#if documentMode}
            {#if result.c2paReadError}
              <!-- B5: the backend's read error, ready to show. -->
              <p role="status" class="mb-3 px-3 py-2 rounded-lg border border-flint/30 bg-flint/5 text-xs text-obsidian/90 dark:text-quartz/90 leading-relaxed" data-testid="c2pa-read-error">
                {result.c2paReadError}
              </p>
            {/if}
          {:else if isDegradedRun()}
            <div role="status" aria-live="polite" class="mb-3 px-3 py-2 rounded-lg border border-amber/30 bg-amber/5 text-xs text-amber-dark dark:text-amber-light leading-relaxed">
              <strong class="text-text-light dark:text-quartz">Partial check only.</strong>
              {#if result.analysisEngineNote}
                <!-- A13: the backend's own sentence, ready to show. -->
                <span data-testid="analysis-engine-note">{result.analysisEngineNote}</span>
              {:else}
              Only the Content Credentials and metadata checks ran. The Analysis Engine was not running (no other checks, including AI detection, ran).
              {/if}
              <a
                href="/settings"
                class="ml-1 text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
              >Check service status in Settings.</a>
            </div>
          {:else if insufficientSignal()}
            <div role="status" aria-live="polite" class="mb-3 px-3 py-2 rounded-lg border border-flint/30 bg-flint/5 text-xs text-flint-dark dark:text-flint-light leading-relaxed">
              <strong class="text-text-light dark:text-quartz">Not enough checks ran.</strong>
              Only {detectorsRun()} of {detectorsAvailable()} automatic checks ran on this file.
              Ignore the score above. Too few checks ran to judge this file. Common causes:
              the Analysis Engine was not running, it stopped during the check, or most checks do not work on this file type.
              Check the file again with the Analysis Engine running.
              <a
                href="/settings"
                class="ml-1 text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
              >Check service status in Settings.</a>
            </div>
          <!-- JTV-225 partial-analysis banner removed 2026-05-27. Its trigger
               (detectorsRun < 13) fired on every healthy verify, because the 13
               forensic detectors include the 3 on-demand tools (user-triggered,
               so they never auto-run) and format-gated detectors (e.g. JPEG Ghost
               does not run on a PNG). That produced a false "provisional / check
               Settings" warning while Settings correctly showed the engine healthy.
               Genuine under-coverage is already caught by the insufficient-signal
               banner (<5 detectors); "you can run more" is covered by the on-demand
               discoverability hint. A real partial-run signal needs a backend
               expected-vs-ran-for-this-file comparison, not a count against 13. -->
          {:else if result.verdict?.ceilingApplied === 'credentialRejected' || result.verdict?.ceilingApplied === 'credentialPartlyUnsigned'}
            <!-- v1.3.0 A5: the file's own Content Credentials failed, so the
                 verdict is capped at Uncertain / Review whatever the forensic
                 scores (decided 30 Nov 2026). -->
            <div role="status" aria-live="polite" data-testid="credential-cap-note" class="mb-3 px-3 py-2 rounded-lg border border-amber/30 bg-amber/5 text-xs text-amber-dark dark:text-amber-light leading-relaxed">
              {#if result.verdict?.ceilingApplied === 'credentialPartlyUnsigned'}
                <strong>Content Credentials do not cover the whole file.</strong>
                Part of this file is outside the credential's signature, so that part could have
                been changed without the credential showing it.
              {:else}
                <strong>Content Credentials failed.</strong>
                This file's Content Credentials did not pass validation, so they cannot vouch for it.
              {/if}
              So the result is held at Uncertain, whatever the other checks found.
            </div>
          {:else if rawTrustLevel === 'high' && !hasPositiveAuthenticitySignal()}
            <div role="status" aria-live="polite" class="mb-3 px-3 py-2 rounded-lg border border-amber/30 bg-amber/5 text-xs text-amber-dark dark:text-amber-light leading-relaxed">
              <strong>No camera or credential evidence.</strong>
              The score is high, but nothing in the file shows it came from a camera. There is no camera maker data and no valid Content Credentials that describe a photo.
              Finding nothing wrong is not the same as finding it genuine, above all for re-saved or converted files. So the result is held at Uncertain.
              {#if looksLikeSharedCopy(result.credentials)}
                <!-- Provenance review A5: say why, and what to ask for. -->
                <span class="block mt-1.5" data-testid="shared-copy-note">{SHARED_COPY_NOTE}</span>
              {/if}
            </div>
          {:else if isBenignUncertain}
            <div role="status" aria-live="polite" class="mb-3 px-3 py-2 rounded-lg border border-flint/30 bg-flint/5 text-xs text-flint-dark dark:text-flint-light leading-relaxed">
              <strong class="text-text-light dark:text-quartz">"Uncertain" does not mean fake.</strong>
              Re-saving, exporting from editing or collection software, cropping, or sending a photo
              through a messaging app re-compresses the image and strips its metadata, which weakens or
              removes the signals these checks rely on. Where you can, verify the original file.
            </div>
          {/if}

          {#if result.credentials?.state === 'remoteNotFetched'}
            <!-- C3, decision F3: the credentials kept online were not read
                 because Enhanced mode is off. A warning, with the way out. -->
            <p role="status" class="mb-2 text-xs text-amber-dark dark:text-amber-light leading-relaxed" data-testid="remote-credentials-warning">
              {REMOTE_NOT_FETCHED_SHORT}
              <a href="/settings" class="ml-1 text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded">Open Network Access in Settings</a>
            </p>
          {/if}

          {#if failedDetectorsNote(result.failedDetectors)}
            <!-- A5: checks that were asked for but did not finish. Information,
                 not a warning colour (BL-UX-005). -->
            <p class="text-xs text-obsidian/80 dark:text-quartz/80" data-testid="failed-detectors-note">
              {failedDetectorsNote(result.failedDetectors)}
            </p>
          {/if}

          <!-- Breakdown row -->
          <div class="flex items-center gap-4 flex-wrap border-t border-border-light dark:border-border-dark/60 pt-3" role="list" aria-label="Verification summary">
            {#if !documentMode}
            <!-- VER-012: automatic checks for this file's mode only; the
                 on-demand tools are counted separately. DES-024: the engine
                 status shows here after a check, not in the pill above. -->
            <div role="listitem" class="flex flex-col gap-0.5">
              <span class="text-[11px] {insufficientSignal() ? 'text-cinnabar-dark dark:text-cinnabar-light font-semibold' : 'section-label'}">
                Checks run{insufficientSignal() ? ' (partial)' : ''}
              </span>
              <span class="text-sm {insufficientSignal() ? 'text-cinnabar-dark dark:text-cinnabar-light font-bold' : 'text-obsidian dark:text-quartz font-medium'}" data-testid="checks-run">
                {detectorsRun()} of {detectorsAvailable()}
              </span>
              {#if onDemandRemaining() > 0 || !sidecarAvailable}
                <span class="text-[11px] muted-help">
                  {#if onDemandRemaining() > 0}{onDemandRemaining()} more on request{/if}{#if onDemandRemaining() > 0 && !sidecarAvailable}. {/if}{#if !sidecarAvailable}Analysis Engine not running{/if}
                </span>
              {/if}
            </div>
            <div role="separator" aria-hidden="true" class="w-px h-6 bg-border-light dark:bg-border-dark"></div>
            <!-- DES-002: neutral when nothing was flagged. Green is kept for the
                 trusted band, so "none" never reads as an all-clear here. -->
            <div role="listitem" class="flex flex-col gap-0.5">
              <span class="text-[11px] section-label">Findings</span>
              <span class="text-sm font-medium {totalFindings > 0 ? 'text-amber-dark dark:text-amber-light' : 'text-obsidian dark:text-quartz'}" data-testid="flagged-count">
                {totalFindings === 1 ? '1 flagged check' : `${totalFindings} flagged checks`}
              </span>
            </div>
            {#if cameraLabel()}
              <div role="separator" aria-hidden="true" class="w-px h-6 bg-border-light dark:bg-border-dark"></div>
              <div role="listitem" class="flex flex-col gap-0.5">
                <span class="text-[11px] section-label">Camera</span>
                <span class="text-sm text-obsidian dark:text-quartz font-medium">{cameraLabel()}</span>
              </div>
            {/if}
            <div role="separator" aria-hidden="true" class="w-px h-6 bg-border-light dark:bg-border-dark"></div>
            {/if}
            <div role="listitem" class="flex flex-col gap-0.5">
              <span class="text-[11px] section-label">Content Credentials</span>
              <!--
                Status labels per C2PA UX Rec v1.4 Table 4:
                  invalid -> "Content Credential unavailable or invalid" (verbatim).
                The header strip summary compresses the label visually
                to "Invalid or unavailable" for layout reasons, but the
                full verbatim Table 4 string is exposed to screen readers
                via aria-label AND is also rendered as a direct disclosure
                in the L1 card at :2239.  Valid/Not attached are
                spec-silent — plain consumer copy used.

                "Valid at signing" is the Jura Trace extension for the
                Pixel-Camera-style case where the leaf signing cert has
                since expired but a trusted timestamp + valid claim
                signature confirm signing-time validity.  Flagged in the
                C2PA conformance submission letter as a deliberate
                nuance preserved from Table 4 Valid, not a new state.
              -->
              <!-- DES-005: a valid signature is shown in neutral text with an
                   icon. Green would say "supports authenticity", but it only
                   means the signature checks out. What the credential says
                   (made with AI) sits beside it in the band's colour. -->
              <span
                class="text-sm font-medium {c2paSealState() === 'valid' ? 'text-malachite-dark dark:text-malachite-light' : c2paSealState() === 'own' ? 'text-lapis dark:text-lapis-light' : c2paSealState() === 'untrusted' ? 'text-amber-dark dark:text-amber-light' : result.c2paValid === false ? 'text-cinnabar-dark dark:text-cinnabar-light' : 'text-flint-dark dark:text-flint-light'}"
                title={result.c2paValid === false
                  ? C2PA_STATUS_INVALID
                  : isValidAtSigning() ? C2PA_MSG_VALID_AT_SIGNING_DETAIL : undefined}
                aria-label={result.c2paValid === false
                  ? C2PA_STATUS_INVALID
                  : isValidAtSigning() ? `${C2PA_STATUS_VALID_AT_SIGNING}: ${C2PA_MSG_VALID_AT_SIGNING_DETAIL}` : undefined}
              >
                {c2paSealState() === 'untrusted'
                  ? 'Valid, signer not confirmed'
                  : c2paSealState() === 'own'
                  ? OWN_INSTALL_SHORT
                  : result.c2paValid === true
                  ? (isValidAtSigning() ? C2PA_STATUS_VALID_AT_SIGNING : 'Valid')
                  : result.c2paValid === false ? C2PA_STATUS_INVALID_SHORT
                  : result.credentials?.remoteUrl ? remoteStatusShort(result.credentials.state)
                  : result.c2paReadError ? 'Could not be read' : 'Not attached'}
              </span>
              {#if result.c2paValid === true && c2paDeclaresAi()}
                <span class="text-xs font-medium {trustColorClass()}" data-testid="credentials-declare-ai">{c2paSourceStatement()?.term === 'trainedAlgorithmicMedia' ? 'Made with an AI tool' : 'Says AI was used'}</span>
              {/if}
            </div>
          </div>
        </div>

      </div>
    </section>

    <!-- VER-053: the input limitations show once, under the result summary,
         not repeated inside each of the three cards. -->
    {#if result.inputQuality}
      <div class="mb-4">
        <LimitationBanner quality={result.inputQuality} quantTables={result.imageMetadata?.jpegQuantTables} />
      </div>
    {/if}

    <!-- ── R1: Contextual next-step prompt ───────────────────────── -->
    <!-- Shown when a verdict has landed and the signal is not insufficient.
         Copy is tailored to the trust level so the journey closes with a
         clear, actionable cue rather than a dead end.
         Inconclusive / insufficient-signal states are excluded: the existing
         insufficient-signal banner inside the trust card already handles that
         state and duplicating it would add noise. -->
    {#if !documentMode && !insufficientSignal() && trustLevel() && trustLevel() !== 'inconclusive'}
      <div
        class="mb-4 px-4 py-3 rounded-xl border
               {trustLevel() === 'high'
                 ? 'bg-malachite/5 border-malachite/20'
                 : 'bg-amber/5 border-amber/20'}"
        role="note"
        aria-label="Suggested next steps"
      >
        {#if trustLevel() === 'high'}
          <p class="text-sm text-obsidian dark:text-quartz leading-relaxed mb-2">
            None of the checks raised a concern. That makes editing or AI generation less likely, but it does not show that the image is real.
          </p>
          <div class="flex items-center gap-3 flex-wrap">
            <button
              class="text-xs px-3 py-1.5 min-h-[32px] rounded border border-malachite/40 text-malachite-dark dark:text-malachite-light hover:bg-malachite/10 transition-colors
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
              onclick={() => showReportModal = true}
            >Export report</button>
            <button
              class="text-xs text-flint-dark dark:text-flint-light hover:text-obsidian dark:hover:text-quartz underline underline-offset-2 hover:no-underline transition-colors min-h-[32px] px-1
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded"
              onclick={reset}
              aria-label="Clear this result and verify a different file"
            >Verify another file</button>
          </div>
        {:else}
          <!-- medium or low trust -->
          <p class="text-sm text-obsidian dark:text-quartz leading-relaxed mb-2">
            {trustLevel() === 'low'
              ? 'One or more checks raised concerns. Expand the sections below to review the forensic evidence before drawing conclusions.'
              : 'Some signals require further review. Expand the sections below to inspect the detail behind this result.'}
          </p>
          <div class="flex items-center gap-3 flex-wrap">
            <button
              class="text-xs px-3 py-1.5 min-h-[32px] rounded border border-border-light dark:border-border-dark text-obsidian dark:text-quartz hover:bg-white/5 transition-colors
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
              onclick={() => showReportModal = true}
            >Export report</button>
            <button
              class="text-xs text-flint-dark dark:text-flint-light hover:text-obsidian dark:hover:text-quartz underline underline-offset-2 hover:no-underline transition-colors min-h-[32px] px-1
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded"
              onclick={reset}
              aria-label="Clear this result and verify a different file"
            >Verify another file</button>
          </div>
        {/if}
      </div>
    {/if}

    <!-- ── 2. Signal Map Strip ────────────────────────────────────── -->
    <!-- Image detectors only, so not shown in document mode. -->
    {#if !documentMode}
    <section aria-label="Signal overview, all detectors at a glance" class="mb-5">
      <div class="bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl px-5 py-4">
        <p class="text-[11px] section-label mb-3">Signal map: select a check to jump to its detail below</p>

        <div class="flex items-start gap-0" role="group" aria-label="Detector signals grouped by category">

          <!-- Provenance group -->
          <div class="flex-1 pr-4">
            <p class="text-[11px] section-label mb-2" id="sm-prov">Provenance</p>
            <div class="flex flex-wrap gap-x-4 gap-y-2" role="list" aria-labelledby="sm-prov">
              {#each signalDots().provenance as dot}
                <button
                  class="flex items-center gap-1.5 rounded px-1 py-0.5 min-h-[28px] transition-colors hover:bg-white/5
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
                  aria-label="{dot.label}: {dot.ariaDetail}. Click to jump to provenance section"
                  onclick={() => jumpToCard('provenance')}
                >
                  <span
                    class="w-2.5 h-2.5 rounded-full flex-shrink-0 {dotBgClass(dot.state)}
                           {dotPulse(dot.state) ? 'motion-safe:animate-pulse' : ''}"
                    aria-hidden="true"
                  ></span>
                  <span class="text-xs text-flint-dark dark:text-flint-light {dot.state === 'suspicious' ? 'text-amber-light font-medium' : ''}">{dot.label}</span>
                </button>
              {/each}
            </div>
          </div>

          <div class="w-px bg-border-light dark:bg-border-dark self-stretch mx-1" role="separator" aria-hidden="true"></div>

          <!-- Integrity group -->
          <div class="flex-[2] px-4">
            <p class="text-[11px] section-label mb-2" id="sm-int">Integrity</p>
            <div class="flex flex-wrap gap-x-4 gap-y-2" role="list" aria-labelledby="sm-int">
              {#each signalDots().integrity as dot}
                <button
                  class="flex items-center gap-1.5 rounded px-1 py-0.5 min-h-[28px] transition-colors hover:bg-white/5
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
                  aria-label="{dot.label}: {dot.ariaDetail}. Click to jump to integrity section"
                  onclick={() => jumpToCard('integrity')}
                >
                  <span
                    class="w-2.5 h-2.5 rounded-full flex-shrink-0 {dotBgClass(dot.state)}
                           {dotPulse(dot.state) ? 'motion-safe:animate-pulse' : ''}"
                    aria-hidden="true"
                  ></span>
                  <span class="text-xs text-flint-dark dark:text-flint-light {dot.state === 'suspicious' ? 'text-amber-light font-medium' : ''}">{dot.label}</span>
                </button>
              {/each}
            </div>
          </div>

          <div class="w-px bg-border-light dark:bg-border-dark self-stretch mx-1" role="separator" aria-hidden="true"></div>

          <!-- AI Detection group -->
          <div class="flex-1 pl-4">
            <p class="text-[11px] section-label mb-2" id="sm-ai">AI detection</p>
            <div class="flex flex-wrap gap-x-4 gap-y-2" role="list" aria-labelledby="sm-ai">
              {#each signalDots().ai as dot}
                <button
                  class="flex items-center gap-1.5 rounded px-1 py-0.5 min-h-[28px] transition-colors hover:bg-white/5
                         focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
                  aria-label="{dot.label}: {dot.ariaDetail}. Click to jump to AI detection section"
                  onclick={() => jumpToCard('ai')}
                >
                  <span
                    class="w-2.5 h-2.5 rounded-full flex-shrink-0 {dotBgClass(dot.state)}
                           {dotPulse(dot.state) ? 'motion-safe:animate-pulse' : ''}"
                    aria-hidden="true"
                  ></span>
                  <span class="text-xs {dot.state === 'suppressed' ? 'text-flint-dark dark:text-flint-light line-through' : 'text-flint-dark dark:text-flint-light'} {dot.state === 'suspicious' ? 'text-amber-light font-medium' : ''}">{dot.label}</span>
                </button>
              {/each}
            </div>
          </div>

        </div>
      </div>
    </section>
    {/if}

    <!-- ── 3. Four Forensic Question Cards ────────────────────────── -->
    <section aria-label="Forensic analysis by question" class="space-y-2 mb-5">
      <div class="flex items-baseline gap-2 mb-3">
        <h2 class="font-serif text-lg text-obsidian dark:text-quartz">All checks</h2>
      </div>

      <!-- Card 1: Where did it come from? -->
      <div
        id="card-provenance"
        class="scroll-mt-20 bg-white dark:bg-graphite border rounded-xl overflow-hidden transition-colors
               {openCard === 'provenance' ? 'border-lapis/30' : 'border-border-light dark:border-border-dark'}
               focus-within:border-lapis/25"
      >
        <button
          class="w-full flex items-center gap-3 px-5 py-4 text-left min-h-[56px] hover:bg-white/[0.02] transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis-light rounded-xl"
          aria-expanded={openCard === 'provenance'}
          aria-controls="card-provenance-body"
          onclick={() => openCard = openCard === 'provenance' ? null : 'provenance'}
        >
          <svg
            class="w-4 h-4 text-flint-dark dark:text-flint-light flex-shrink-0 motion-safe:transition-transform motion-safe:duration-200 {openCard === 'provenance' ? 'rotate-90' : ''}"
            viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            aria-hidden="true"
          ><path d="M9 5l7 7-7 7"/></svg>

          <span class="flex-1 font-serif text-base text-obsidian dark:text-quartz">Where did it come from?</span>

          {#if documentMode}
            <!-- B5: the EXIF check does not run on a PDF, so no pass count.
                 Only failed credentials raise a concern here; the band above
                 says the rest. -->
            <span class="text-xs font-semibold {cardStatusClass(result.c2paValid === false ? 'concern' : 'not-run')}" data-testid="provenance-card-status">
              {result.c2paValid === false ? 'Concern' : '—'}
            </span>
          {:else}
          <!-- VER-027, DES-004: no fixed "of 2" count; the status comes from
               the same checkState() as the signal-map dots. -->
          <span class="text-xs font-semibold {cardStatusClass(provenanceState())}" data-testid="provenance-card-status">
            {cardStatusLabel(provenanceState())}
          </span>
          {/if}
        </button>

        {#if openCard === 'provenance'}
          <div id="card-provenance-body" class="border-t border-border-light dark:border-border-dark/60">
            <ul class="divide-y divide-border-light/70 dark:divide-border-dark/40" aria-label="Provenance checks">

              <!-- Filename Analysis -->
              {#if result.filenameAnalysis}
                {@const fa = result.filenameAnalysis}
                <li class="px-5 py-4">
                  <div class="flex items-start gap-3">
                    <svg class="w-4 h-4 mt-0.5 flex-shrink-0 text-lapis dark:text-lapis-light" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M14 2H6a2 2 0 00-2 2v16a2 2 0 002 2h12a2 2 0 002-2V8z"/><polyline points="14 2 14 8 20 8"/>
                    </svg>
                    <div class="flex-1 min-w-0">
                      <div class="flex items-center gap-2 mb-1 flex-wrap">
                        <span class="text-sm font-medium text-obsidian dark:text-quartz">Filename Analysis</span>
                        <span class="text-[10px] px-1.5 py-0.5 rounded-full font-medium border
                          {fa.pattern === 'camera' ? 'bg-malachite/15 text-malachite-dark dark:text-malachite-light border-malachite/30'
                           : fa.pattern === 'ai_generated' ? 'bg-amber/15 text-amber-dark dark:text-amber-light border-amber/30'                           : fa.pattern === 'screenshot' ? 'bg-lapis/15 text-lapis dark:text-lapis-light border-lapis/30'
                           : 'bg-gray-100 dark:bg-graphite-light text-flint-dark dark:text-flint-light border-border-light dark:border-border-dark'}">
                          {fa.pattern.replace('_', ' ')}
                        </span>
                        <span class="text-[10px] px-1.5 py-0.5 rounded bg-gray-100 dark:bg-graphite-light border border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light tabular-nums">
                          {Math.round(fa.confidence * 100)}% confidence
                        </span>
                      </div>
                      <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed">{fa.summary}</p>
                      {#if fa.matchedPattern}
                        <p class="text-[11px] mt-1 font-mono text-flint-dark dark:text-flint-light break-all">{fa.matchedPattern}</p>
                      {/if}
                    </div>
                  </div>
                </li>
              {/if}

              <!-- EXIF -->
              <li class="px-5 py-4 {(result.exifAnalysis?.findings ?? []).some((f: AnomalyFinding) => f.severity === 'high' || f.severity === 'critical') ? 'bg-amber/[0.04]' : ''}">
                <div class="flex items-start gap-3">
                  <svg class="w-4 h-4 mt-0.5 flex-shrink-0 {result.exifAnalysis ? forensicScoreClass(1 - result.exifAnalysis.trustScore) : 'text-flint-dark dark:text-flint-light'}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    {#if !result.exifAnalysis}
                      <!-- No EXIF to read: neutral, never a green tick (principle 3, DES-004) -->
                      <line x1="6" y1="12" x2="18" y2="12"/>
                    {:else if (result.exifAnalysis.findings ?? []).some((f: AnomalyFinding) => f.severity === 'high' || f.severity === 'critical')}
                      <path d="M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/>
                    {:else}
                      <path d="M22 11.08V12a10 10 0 11-5.93-9.14"/><polyline points="22 4 12 14.01 9 11.01"/>
                    {/if}
                  </svg>
                  <div class="flex-1 min-w-0">
                    <div class="flex items-center gap-2 mb-1">
                      <span class="text-sm font-medium text-obsidian dark:text-quartz">Camera metadata (EXIF)</span>
                      {#if result.exifAnalysis}
                        <span class="text-xs px-1.5 py-0.5 rounded bg-gray-100 dark:bg-graphite-light border border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light">
                          {result.exifAnalysis.fieldsPopulated} / {result.exifAnalysis.fieldsTotal} fields
                        </span>
                      {/if}
                    </div>
                    {#if result.exifAnalysis}
                      <!-- MakerNote camera authenticity badge -->
                      {#if (result.exifAnalysis as any).cameraAuthenticityBonus != null && (result.exifAnalysis as any).cameraAuthenticityBonus > 0.5}
                        <div
                          class="mb-2 flex items-start gap-2 rounded px-2.5 py-2 bg-malachite/10 border border-malachite/30"
                          role="note"
                          aria-label="Camera maker's note"
                        >
                          <span class="flex-shrink-0 text-[10px] font-semibold px-1.5 py-0.5 rounded-full bg-malachite/15 text-malachite-dark dark:text-malachite-light border border-malachite/30">
                            Camera
                          </span>
                          <div class="flex-1 min-w-0">
                            <p class="text-xs font-medium text-malachite-dark dark:text-malachite-light leading-snug">
                              Camera maker's note present and consistent with the camera make
                            </p>
                            <p class="text-[11px] text-flint-dark dark:text-flint-light leading-relaxed mt-0.5">
                              Camera firmware writes this block in its own format, and AI generators do not usually write one. It can be copied from another photo, and its content is not checked.
                              Confidence: <span class="tabular-nums font-medium">{Math.round((result.exifAnalysis as any).cameraAuthenticityBonus * 100)}%</span>.
                            </p>
                          </div>
                        </div>
                      {/if}

                      {#if result.exifAnalysis.findings.length === 0}
                        <p class="text-xs text-malachite-dark dark:text-malachite-light">No anomalies detected</p>
                      {:else}
                        <ul class="space-y-1.5 mt-1">
                          {#each highestSeverityFindings(result.exifAnalysis.findings).slice(0, 5) as finding}
                            <li class="text-xs leading-relaxed">
                              <span class="font-medium {finding.severity === 'critical' || finding.severity === 'high' ? 'text-amber-dark dark:text-amber-light' : finding.severity === 'medium' ? 'text-amber-dark/70 dark:text-amber-light/70' : 'text-flint-dark dark:text-flint-light'}">
                                [{finding.severity.toUpperCase()}]
                              </span>
                              <span class="text-obsidian dark:text-quartz ml-1">{finding.title}</span>
                              <span class="text-flint-dark dark:text-flint-light ml-1">: {finding.description}</span>
                            </li>
                          {/each}
                          {#if result.exifAnalysis.findings.length > 5}
                            <li>
                              <details class="group">
                                <summary class="list-none text-xs text-lapis dark:text-lapis-light cursor-pointer hover:text-obsidian dark:hover:text-quartz flex items-center gap-1 min-h-[24px]
                                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded">
                                  <svg class="w-3 h-3 motion-safe:group-open:rotate-90 transition-transform duration-150" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 5l7 7-7 7"/></svg>
                                  Show {result.exifAnalysis.findings.length - 5} more finding{result.exifAnalysis.findings.length - 5 === 1 ? '' : 's'}
                                </summary>
                                <ul class="space-y-1.5 mt-1.5">
                                  {#each highestSeverityFindings(result.exifAnalysis.findings).slice(5) as finding}
                                    <li class="text-xs leading-relaxed">
                                      <span class="font-medium {finding.severity === 'critical' || finding.severity === 'high' ? 'text-amber-dark dark:text-amber-light' : finding.severity === 'medium' ? 'text-amber-dark/70 dark:text-amber-light/70' : 'text-flint-dark dark:text-flint-light'}">
                                        [{finding.severity.toUpperCase()}]
                                      </span>
                                      <span class="text-obsidian dark:text-quartz ml-1">{finding.title}</span>
                                      <span class="text-flint-dark dark:text-flint-light ml-1">: {finding.description}</span>
                                    </li>
                                  {/each}
                                </ul>
                              </details>
                            </li>
                          {/if}
                        </ul>
                      {/if}
                    {:else}
                      <p class="text-xs text-flint-dark dark:text-flint-light">EXIF data not available for this file type.</p>
                    {/if}

                    <!-- Expandable raw EXIF metadata fields -->
                    {#if result.imageMetadata}
                      {@const meta = result.imageMetadata}
                      <details class="mt-2">
                        <summary class="text-[11px] text-lapis cursor-pointer hover:text-lapis dark:text-lapis-light">
                          View EXIF metadata fields
                        </summary>
                        <div class="mt-2 grid grid-cols-2 gap-x-6 gap-y-1.5 text-xs">
                          {#if meta.cameraMake || meta.cameraModel}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">Camera</p>
                              <p class="text-obsidian dark:text-quartz">{[meta.cameraMake, meta.cameraModel].filter(Boolean).join(' ')}</p>
                            </div>
                          {/if}
                          {#if meta.software}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">Software</p>
                              <p class="text-obsidian dark:text-quartz">{meta.software}</p>
                            </div>
                          {/if}
                          {#if meta.datetimeOriginal}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">Date taken</p>
                              <p class="text-obsidian dark:text-quartz">{meta.datetimeOriginal}</p>
                            </div>
                          {/if}
                          {#if meta.datetimeModified}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">Date modified</p>
                              <p class="text-obsidian dark:text-quartz">{meta.datetimeModified}</p>
                            </div>
                          {/if}
                          {#if meta.iso}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">ISO</p>
                              <p class="text-obsidian dark:text-quartz">{meta.iso}</p>
                            </div>
                          {/if}
                          {#if meta.focalLength}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">Focal length</p>
                              <p class="text-obsidian dark:text-quartz">{meta.focalLength}</p>
                            </div>
                          {/if}
                          {#if meta.exposureTime}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">Exposure</p>
                              <p class="text-obsidian dark:text-quartz">{meta.exposureTime}</p>
                            </div>
                          {/if}
                          {#if meta.fNumber}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">Aperture</p>
                              <p class="text-obsidian dark:text-quartz">{meta.fNumber}</p>
                            </div>
                          {/if}
                          {#if meta.colorSpace}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">Colour space</p>
                              <p class="text-obsidian dark:text-quartz">{meta.colorSpace}</p>
                            </div>
                          {/if}
                          {#if meta.exifWidth && meta.exifHeight}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">EXIF dimensions</p>
                              <p class="text-obsidian dark:text-quartz">{meta.exifWidth} x {meta.exifHeight}</p>
                            </div>
                          {/if}
                          {#if meta.gpsLatitude != null && meta.gpsLongitude != null}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">GPS</p>
                              <p class="text-obsidian dark:text-quartz">
                                {meta.gpsLatitude.toFixed(6)}, {meta.gpsLongitude.toFixed(6)}
                                <a
                                  href="https://www.openstreetmap.org/?mlat={meta.gpsLatitude}&mlon={meta.gpsLongitude}#map=16/{meta.gpsLatitude}/{meta.gpsLongitude}"
                                  target="_blank"
                                  rel="noopener noreferrer"
                                  class="ml-1.5 text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline text-[11px]"
                                >View on map</a>
                              </p>
                            </div>
                          {/if}
                          {#if meta.iccProfileDescription}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">ICC Profile</p>
                              <p class="text-obsidian dark:text-quartz">{meta.iccProfileDescription}</p>
                            </div>
                          {/if}
                          {#if meta.artist}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">Artist</p>
                              <p class="text-obsidian dark:text-quartz">{meta.artist}</p>
                            </div>
                          {/if}
                          {#if meta.copyright}
                            <div>
                              <p class="text-[10px] section-label uppercase tracking-wider">Copyright</p>
                              <p class="text-obsidian dark:text-quartz">{meta.copyright}</p>
                            </div>
                          {/if}
                          {#if meta.description}
                            <div class="col-span-2">
                              <p class="text-[10px] section-label uppercase tracking-wider">Description</p>
                              <p class="text-obsidian dark:text-quartz">{meta.description}</p>
                            </div>
                          {/if}
                        </div>
                      </details>
                    {/if}
                    {#if jpegQualityShown != null}
                      <!-- v1.3.0 A6: outside the EXIF grid, so a shared copy with
                           no EXIF block shows it too. Worked out from the stored
                           table first, so older results (which carried about 100
                           minus the quality) show the right figure. The
                           "Q-table encoder" row was withdrawn: its labels
                           matched no real table. -->
                      <p class="mt-2 text-xs text-flint-dark dark:text-flint-light">
                        <span class="section-label uppercase tracking-wider text-[10px]">JPEG Quality</span>
                        <span class="text-obsidian dark:text-quartz tabular-nums ml-1" data-testid="jpeg-quality">about {jpegQualityShown} / 100</span>
                      </p>
                    {/if}
                  </div>
                  {#if result.exifAnalysis}
                    <div class="flex flex-col items-end gap-0.5 flex-shrink-0">
                      <span class="text-sm font-medium tabular-nums {forensicScoreClass(1 - result.exifAnalysis.trustScore)}">
                        {Math.round(result.exifAnalysis.trustScore * 100)}%
                      </span>
                      {#if showRawScores}
                        <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">trust score</span>
                      {/if}
                    </div>
                  {/if}
                </div>
              </li>

              <!-- Historical Weather Context — Enhanced mode, GPS + date required.
                   Hidden in Standard mode entirely (no broken button surface).
                   The EnhancedModeBanner higher up the page offers the upgrade. -->
              {#if gpsCoords && exifDate() && networkMode === 'enhanced'}
                <li class="px-5 py-4">
                  <div class="flex items-start gap-3">
                    <svg class="w-4 h-4 mt-0.5 flex-shrink-0 text-lapis dark:text-lapis-light" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M3 15h4l3-6 4 12 3-6h4"/>
                    </svg>
                    <div class="flex-1 min-w-0">
                      <div class="flex items-center gap-2 mb-2">
                        <span class="text-sm font-medium text-obsidian dark:text-quartz">Weather Context</span>
                        <span class="text-[10px] px-1.5 py-px rounded-full bg-amber/15 text-amber-dark dark:text-amber-light border border-amber/30">Enhanced</span>
                        <span class="text-[10px] px-1.5 py-px rounded-full bg-lapis/15 text-lapis dark:text-lapis-light border border-lapis/30">Does not affect trust score</span>
                      </div>
                      <p class="text-xs text-flint-dark dark:text-flint-light mb-3">
                        Historical weather at {gpsCoords.lat.toFixed(4)}, {gpsCoords.lon.toFixed(4)} on {exifDate()} ~{exifHour()}:00 UTC.
                        Useful for verifying that visible conditions match the claimed time and location.
                        Fetching this data does not change the trust score.
                      </p>

                      {#if weatherData}
                        <dl class="grid grid-cols-2 sm:grid-cols-3 gap-x-6 gap-y-2 text-xs" aria-label="Historical weather conditions">
                          <div>
                            <dt class="text-[10px] section-label uppercase tracking-wider">Temperature</dt>
                            <dd class="text-obsidian dark:text-quartz font-medium">{weatherData.temperature.toFixed(1)} °C</dd>
                          </div>
                          <div>
                            <dt class="text-[10px] section-label uppercase tracking-wider">Cloud cover</dt>
                            <dd class="text-obsidian dark:text-quartz font-medium">{weatherData.cloudCover.toFixed(0)}%
                              {#if weatherData.cloudCover > 80}
                                <span class="text-flint-dark dark:text-flint-light ml-1">(overcast, no sharp shadows expected)</span>
                              {:else if weatherData.cloudCover > 50}
                                <span class="text-flint-dark dark:text-flint-light ml-1">(partly cloudy)</span>
                              {:else}
                                <span class="text-flint-dark dark:text-flint-light ml-1">(clear)</span>
                              {/if}
                            </dd>
                          </div>
                          <div>
                            <dt class="text-[10px] section-label uppercase tracking-wider">Precipitation</dt>
                            <dd class="text-obsidian dark:text-quartz font-medium">{weatherData.precipitation.toFixed(1)} mm</dd>
                          </div>
                          <div>
                            <dt class="text-[10px] section-label uppercase tracking-wider">Visibility</dt>
                            <dd class="text-obsidian dark:text-quartz font-medium">{(weatherData.visibility / 1000).toFixed(1)} km
                              {#if weatherData.visibility < 1000}
                                <span class="text-amber-dark dark:text-amber-light ml-1">(fog/mist)</span>
                              {/if}
                            </dd>
                          </div>
                          <div>
                            <dt class="text-[10px] section-label uppercase tracking-wider">Wind speed</dt>
                            <dd class="text-obsidian dark:text-quartz font-medium">{weatherData.windSpeed.toFixed(1)} km/h</dd>
                          </div>
                        </dl>
                        {#if result.shadowConsistencyResult && weatherData.cloudCover > 80}
                          <p class="mt-2 text-xs text-amber-dark dark:text-amber-light">
                            Shadow consistency analysis may be unreliable. Cloud cover was {weatherData.cloudCover.toFixed(0)}% (overcast), producing diffuse lighting without distinct shadows.
                          </p>
                        {/if}
                      {:else if weatherError}
                        <p class="text-xs text-cinnabar-dark dark:text-cinnabar-light" role="alert">{weatherError}</p>
                      {:else}
                        <button
                          type="button"
                          onclick={handleFetchWeather}
                          disabled={weatherLoading}
                          class="px-3 py-1.5 min-h-[32px] text-xs rounded bg-lapis text-white hover:bg-lapis-dark
                                 transition-colors duration-150 disabled:opacity-50 disabled:cursor-not-allowed
                                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-2
                                 dark:focus-visible:ring-offset-obsidian"
                        >
                          {#if weatherLoading}
                            <span class="flex items-center gap-1.5">
                              <span class="w-3 h-3 border-2 border-white border-t-transparent rounded-full motion-safe:animate-spin" role="status" aria-label="Loading"></span>
                              Fetching weather...
                            </span>
                          {:else}
                            Fetch historical weather
                          {/if}
                        </button>
                        <p class="mt-1.5 text-[10px] text-flint-dark dark:text-flint-light">Needs the internet. Sends this photo's location and date, not the photo, to Open-Meteo. Data: Open-Meteo, CC BY.</p>
                      {/if}
                    </div>
                  </div>
                </li>
              {/if}

              <!-- Platform Fingerprint withdrawn in v1.3.0 (provenance review A6):
                   its profiles were guesses and its quality estimate was wrong,
                   so it told nearly every messaging-app copy "No social media
                   processing detected". To be rebuilt from real app output
                   (plan C7), as context only. Older stored results still carry
                   the field; it is not shown. -->

              <!-- Content Credentials (C2PA) — 3-tier progressive disclosure
                   per C2PA UX Recommendations v1.4. Internal identifiers
                   (c2paManifest, c2paValid, card-provenance) are unchanged.
              -->
              <li
                id="section-c2pa"
                class="px-5 py-4 {result.c2paValid === false ? 'bg-cinnabar/[0.03]' : ''}"
                aria-label="Content Credentials"
              >

                <!-- ── L1: Icon + one-line summary (always visible) ──
                     The seal is the official C2PA "cr" information pin per
                     UX Recommendations v1.4 §4.1 — circle with squared
                     lower-right corner, "cr" lettermark inside.  Invalid
                     state adds a secondary warning marker that leaves the
                     "cr" fully legible.  Colour and tooltip are driven by
                     the component itself from `c2paSealState`. -->
                <div class="flex items-start gap-3">
                  <span class="mt-0.5 flex-shrink-0">
                    <ContentCredentialsSeal
                      state={c2paSealState()}
                      size="sm"
                      label={result.c2paValid == null && result.credentials?.remoteUrl
                        ? remoteSealLabel(result.credentials.state)
                        : result.c2paValid == null && result.c2paReadError
                        ? 'Content Credentials could not be read'
                        : c2paSealState() === 'untrusted' && effectiveTrustSource(result.c2paManifest) === undefined
                          ? UNKNOWN_SIGNER_TRUST_LINE
                          : null}
                    />
                  </span>

                  <div class="flex-1 min-w-0">
                    <div class="flex items-center gap-2 mb-1 flex-wrap">
                      <span class="text-sm font-medium text-obsidian dark:text-quartz">Content Credentials</span>
                    </div>

                    <!-- L1 one-line summary -->
                    {#if result.c2paValid === true && result.c2paManifest}
                      {@const manifest = result.c2paManifest}
                      {#if c2paSealState() === 'untrusted'}
                        <!-- Provenance review A1: anyone can put any name in a
                             self-signed certificate, so no green and no "Issued by". -->
                        <p class="text-xs text-obsidian/80 dark:text-quartz/80 leading-relaxed" data-testid="c2pa-untrusted-signer">
                          {untrustedSignerLine(effectiveTrustSource(manifest))}
                        </p>
                        {#if c2paSignerName || c2paSignedDate()}
                          <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mt-1">
                            {#if c2paSignerName}Name in the certificate: {c2paSignerName}.{/if}
                            {#if c2paSignedDate()}Signed on {c2paSignedDate()}.{:else}No trusted timestamp.{/if}
                          </p>
                        {/if}
                      {:else if c2paSealState() === 'own'}
                        <!-- Decision F1: this install's own credential. Its own
                             label, not the trust-listed green and not amber. -->
                        <p class="text-xs text-lapis dark:text-lapis-light font-medium leading-relaxed" data-testid="c2pa-own-install">
                          {OWN_INSTALL_LINE}
                        </p>
                        <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mt-1">
                          {#if c2paSignedDate()}Signed on {c2paSignedDate()}.{:else}No trusted timestamp.{/if}
                        </p>
                      {:else}
                      <p class="text-xs text-malachite-dark dark:text-malachite-light leading-relaxed">
                        {#if c2paSignerName && c2paSignedDate()}
                          Issued by {c2paSignerName} on {c2paSignedDate()}
                        {:else if c2paSignerName}
                          Issued by {c2paSignerName}, with no trusted timestamp
                        {:else if c2paSignedDate()}
                          Signed on {c2paSignedDate()}
                        {:else}
                          Content Credentials attached and intact.
                        {/if}
                      </p>
                      {#if manifest.signedAfterInterimFreeze === true}
                        <!-- B7, option 1: neutral amber, never "invalid". The
                             signer is still trusted. -->
                        <p class="text-xs text-amber-dark dark:text-amber-light leading-relaxed mt-1" data-testid="c2pa-interim-freeze">
                          {INTERIM_FREEZE_LINE}
                        </p>
                      {/if}
                      {/if}

                      <!-- Content summary — plain-language description like Adobe's tool -->
                      {#if manifest.contentSummary}
                        <p class="text-xs text-obsidian/80 dark:text-quartz/80 mt-1 leading-relaxed">
                          {manifest.contentSummary}
                        </p>
                      {/if}

                      <!-- Certificate expiry detail deferred to L3 validation summary
                           per C2PA UX Rec v1.4: timestamped credentials are Valid, not a separate state.
                           Adobe's verify.contentauthenticity.org shows no caveat for this case. -->
                    {:else if result.c2paValid === false}
                      <p class="text-xs text-cinnabar-dark dark:text-cinnabar-light leading-relaxed">
                        Content Credential unavailable or invalid. The record may have been altered.
                      </p>
                    {:else if result.credentials?.remoteUrl}
                      <!-- C3: credentials kept online. Not fetched without
                           Enhanced mode (a warning, with the way to switch it
                           on), or fetched and shown but not scored. -->
                      <div
                        role="status"
                        data-testid="c2pa-remote"
                        class="text-xs leading-relaxed {result.credentials.state === 'remoteNotFetched' ? 'px-3 py-2 rounded-lg border border-amber/30 bg-amber/5 text-amber-dark dark:text-amber-light' : 'text-flint-dark dark:text-flint-light'}"
                      >
                        <p>{result.credentials.summary}</p>
                        {#if result.credentials.state === 'remoteNotFetched'}
                          <a
                            href="/settings"
                            class="inline-block mt-1 text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                          >Open Network Access in Settings</a>
                        {/if}
                      </div>
                    {:else if result.c2paReadError}
                      <!-- B5: unread is not the same as absent. -->
                      <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed">
                        {result.c2paReadError}
                      </p>
                    {:else}
                      <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed">
                        No Content Credentials attached.{#if result.contentType === 'image'}{' '}{NO_CREDENTIALS_NOTE}{/if}
                      </p>
                    {/if}
                    {#if looksLikeSharedCopy(result.credentials)}
                      <!-- Provenance review A5 follow-up: whatever the score,
                           say why a shared copy shows nothing and what to ask for. -->
                      <p class="text-xs text-obsidian/80 dark:text-quartz/80 leading-relaxed mt-1" data-testid="shared-copy-row-note">
                        {SHARED_COPY_NOTE}
                      </p>
                    {/if}

                    {#if documentMode}
                      <!-- B5: the conformance listing does not cover PDF. -->
                      <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mt-1" data-testid="pdf-conformance-note">
                        {PDF_CONFORMANCE_NOTE}
                      </p>
                    {/if}

                    {#if result.c2paValid === true || result.c2paValid === false}
                      <!-- v1.3.0 A5 (BL-UX-005): information, not a warning. -->
                      <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mt-1" data-testid="revocation-status">
                        {revocationLine(result.c2paManifest?.validationChecks)}
                      </p>
                      {#if c2paSealState() !== 'untrusted' && c2paSealState() !== 'own' && trustSourceLine(effectiveTrustSource(result.c2paManifest))}
                        <!-- v1.3.0 A3 (BL-C2PA-002): which list vouches for the signer. -->
                        <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mt-1" data-testid="trust-source">
                          {trustSourceLine(effectiveTrustSource(result.c2paManifest))}
                        </p>
                      {/if}
                      {#if trustListLine(result.provenance?.trustListFetched)}
                        <!-- v1.3.0 A2 (BL-C2PA-001): how current "untrusted" is. -->
                        <p class="text-xs text-flint-dark dark:text-flint-light leading-relaxed mt-1" data-testid="trust-list-fetched">
                          {trustListLine(result.provenance?.trustListFetched)}
                        </p>
                      {/if}
                    {/if}

                    <!-- L2 / L3 triggers — only shown when manifest is valid -->
                    {#if result.c2paValid === true && result.c2paManifest}
                      <div class="mt-2 flex items-center gap-3 flex-wrap">
                        <button
                          class="text-xs text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline
                                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1
                                 dark:focus-visible:ring-offset-obsidian rounded min-h-[32px] px-0"
                          aria-expanded={c2paShowL2}
                          aria-controls="c2pa-l2"
                          onclick={() => { c2paShowL2 = !c2paShowL2; if (!c2paShowL2) c2paShowL3 = false; }}
                        >
                          {c2paShowL2 ? 'Hide details' : 'View more'}
                        </button>
                      </div>

                      <!-- ── L2: App/device, Issued by, Edits, Digital source type ── -->
                      {#if c2paShowL2}
                        <div id="c2pa-l2" class="mt-3 space-y-3 border-t border-border-light dark:border-border-dark/40 pt-3">

                          <!-- Manifest thumbnail (when embedded in assertion).
                               Suppressed on update manifests per C2PA UX Rec
                               v1.4 §6 — an update manifest describes a metadata-
                               only change and MUST NOT display a thumbnail that
                               could be mistaken for the current asset state. -->
                          {#if result.c2paManifest.thumbnailBase64 && !result.c2paManifest.isUpdateManifest}
                            <div class="mb-1">
                              <ImageZoom
                                src="data:{result.c2paManifest.thumbnailMime ?? 'image/jpeg'};base64,{result.c2paManifest.thumbnailBase64}"
                                alt="Content Credentials thumbnail"
                                thumbClass="w-24 h-auto rounded border border-border-light dark:border-border-dark"
                              />
                            </div>
                          {/if}

                          <!-- App or device used — prominent standalone field like Adobe -->
                          {#if result.c2paManifest.appOrDevice}
                            <div>
                              <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-0.5">App or device used</p>
                              <p class="text-xs text-obsidian dark:text-quartz font-medium">{result.c2paManifest.appOrDevice}</p>
                            </div>
                          {/if}

                          <!-- Issued by — mandatory per C2PA UX Rec v1.4 §4.2 -->
                          <div>
                            <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-0.5">{c2paSealState() === 'valid' ? 'Issued by' : 'Name in the certificate'}</p>
                            <p class="text-xs text-obsidian dark:text-quartz">
                              {c2paSignerName ?? 'Unknown'}
                            </p>
                            {#if result.c2paManifest.signedByIssuer}
                              <p class="text-[11px] text-flint-dark dark:text-flint-light mt-0.5">
                                via {result.c2paManifest.signedByIssuer}
                              </p>
                            {/if}
                          </div>

                          <!-- Signed date. signedAt comes from the RFC 3161 timestamp
                               (signature_info.time), so its absence means the seal
                               carries no trusted time, which a Standard-mode user can
                               now choose (BL-CLAIM-004). Say so rather than omit it. -->
                          <div>
                            <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-0.5">Date</p>
                            {#if c2paSignedDate()}
                              <p class="text-xs text-obsidian dark:text-quartz">{c2paSignedDate()}</p>
                            {:else}
                              <p class="text-xs text-obsidian dark:text-quartz">No trusted timestamp. This seal does not show when it was signed.</p>
                            {/if}
                          </div>

                          <!-- Edits and activity — per C2PA UX Rec v1.4 §4.3 -->
                          {#if c2paActions().length > 0}
                            <div>
                              <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-1.5">Edits and activity</p>
                              <ul class="space-y-2" aria-label="Recorded edits and activity">
                                {#each c2paActions() as action}
                                  <li class="flex items-start gap-2">
                                    <span class="inline-flex items-center px-2 py-0.5 rounded-full text-[11px] shrink-0
                                                 bg-gray-100 dark:bg-graphite-light border border-border-light dark:border-border-dark text-obsidian dark:text-quartz">
                                      {action.label}
                                    </span>
                                    <div class="text-[11px] leading-snug">
                                      {#if action.description}
                                        <p class="text-obsidian dark:text-quartz">{action.description}</p>
                                      {/if}
                                      {#if action.sourceType}
                                        <p class="text-flint-dark dark:text-flint-light">
                                          Source: {action.sourceType}
                                        </p>
                                      {/if}
                                      {#if action.softwareAgent}
                                        <p class="text-flint-dark dark:text-flint-light">
                                          Tool: {action.softwareAgent}
                                        </p>
                                      {/if}
                                      {#if !action.description && !action.sourceType && !action.softwareAgent}
                                        <p class="text-flint-dark dark:text-flint-light italic">No additional detail recorded</p>
                                      {/if}
                                    </div>
                                  </li>
                                {/each}
                              </ul>
                            </div>
                          {/if}

                          <!-- How it was made, as the signer states it (C2PA UX Rec v1.4 §4.4; v1.3.0 plain words) -->
                          {#if c2paSourceLabel()}
                            <div data-testid="c2pa-source-statement">
                              <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-0.5">How it was made, as the signer states it</p>
                              <p class="text-xs text-obsidian dark:text-quartz">{c2paSourceLabel()}</p>
                              {#if c2paAiToolNamed()}
                                <p class="text-xs text-obsidian dark:text-quartz">AI tool named by the signer: {c2paAiToolNamed()}</p>
                              {/if}
                              <p class="text-[11px] muted-help">The signer stated this when signing. Jura Trace does not check it.</p>
                            </div>
                          {/if}

                          <!-- c2pa.training-mining policy (C2PA Spec 2.1 §18.18,
                               UX Rec v1.4 §6 emerging vocabulary). Surfaces what
                               the signer declared about AI training + data mining
                               so the verify side honours the round-trip from
                               protect. -->
                          {#if c2paTrainingMiningPolicy()}
                            {@const policy = c2paTrainingMiningPolicy()!}
                            <div>
                              <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-1">AI training and data mining</p>
                              <ul class="text-xs text-obsidian dark:text-quartz space-y-0.5">
                                {#each Object.entries(C2PA_TRAINING_MINING_REASONS) as [reasonId, reasonLabel]}
                                  {@const value = policy[reasonId]}
                                  {#if value}
                                    <li class="flex items-baseline gap-2">
                                      <span class="text-flint-dark dark:text-flint-light flex-1">{reasonLabel}:</span>
                                      <span class="font-medium {value === 'allowed' ? 'text-amber-dark dark:text-amber-light' : value === 'notAllowed' ? 'text-malachite-dark dark:text-malachite-light' : 'text-obsidian dark:text-quartz'}">
                                        {c2paTrainingMiningPolicyLabel(value)}
                                      </span>
                                    </li>
                                  {/if}
                                {/each}
                              </ul>
                            </div>
                          {/if}

                          <!-- ── Provenance chain timeline (C2PA UX Rec v1.4 §5.4) ── -->
                          {#if result.c2paChain && result.c2paChain.ingredients.length > 0}
                            {@const chain = result.c2paChain}
                            {@const originManifest = chain.ingredients[chain.ingredients.length - 1]}
                            {@const middleIngredients = chain.ingredients.slice(0, -1)}
                            {@const shouldCollapse = chain.manifestCount >= 4}
                            <div class="mt-1 pt-3 border-t border-border-light dark:border-border-dark/40">
                              <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-2">Provenance chain</p>
                              <ol
                                class="relative ml-1.5"
                                aria-label="Content Credentials provenance chain"
                              >

                                <!-- Active manifest node -->
                                <li class="relative pl-5 pb-3">
                                  <span
                                    class="absolute left-0 top-1.5 w-2.5 h-2.5 rounded-full bg-malachite border-2 border-malachite/30"
                                    aria-hidden="true"
                                  ></span>
                                  <!-- Connector line down to next node -->
                                  <span
                                    class="absolute left-[4.5px] top-4 bottom-0 w-px bg-malachite/40"
                                    aria-hidden="true"
                                  ></span>
                                  <div class="flex items-start gap-2">
                                    <!-- Thumbnail suppressed on update manifests per §6. -->
                                    {#if chain.active.thumbnailBase64 && !chain.active.isUpdateManifest}
                                      <ImageZoom
                                        src="data:{chain.active.thumbnailMime ?? 'image/jpeg'};base64,{chain.active.thumbnailBase64}"
                                        alt="Active manifest thumbnail"
                                        thumbClass="w-10 h-10 rounded border border-border-light dark:border-border-dark object-cover flex-shrink-0"
                                      />
                                    {/if}
                                    <div>
                                      <!-- "Active" label per C2PA UX Rec v1.4 §5.3 and §5.4. -->
                                      <p class="text-[10px] font-semibold text-flint-dark dark:text-flint-light uppercase tracking-wider leading-none mb-0.5">Active</p>
                                      <p class="text-xs text-obsidian dark:text-quartz leading-snug">{chain.active.appOrDevice ?? chainSignerName(chain.active)}</p>
                                      {#if chainSignedDate(chain.active)}
                                        <p class="text-[11px] text-flint-dark dark:text-flint-light">{chainSignedDate(chain.active)}</p>
                                      {/if}
                                      {#if chainActionSummary(chain.active)}
                                        <p class="text-[11px] text-flint-dark dark:text-flint-light italic">{chainActionSummary(chain.active)}</p>
                                      {/if}
                                    </div>
                                  </div>
                                </li>

                                <!-- Middle ingredients (collapsed when >= 4 manifests) -->
                                {#if shouldCollapse && !c2paChainExpanded && middleIngredients.length > 0}
                                  <!-- Collapsed pill -->
                                  <li class="relative pl-5 pb-3">
                                    <span
                                      class="absolute left-[4.5px] top-0 bottom-0 w-px bg-malachite/40"
                                      aria-hidden="true"
                                    ></span>
                                    <button
                                      type="button"
                                      onclick={() => { c2paChainExpanded = true; }}
                                      class="inline-flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-medium
                                             bg-gray-100 dark:bg-obsidian border border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light
                                             hover:text-obsidian dark:hover:text-quartz hover:border-lapis/50 transition-colors
                                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1 dark:focus-visible:ring-offset-obsidian"
                                      aria-label="Show {middleIngredients.length} additional manifest{middleIngredients.length === 1 ? '' : 's'} in chain"
                                    >
                                      {middleIngredients.length} additional manifest{middleIngredients.length === 1 ? '' : 's'}
                                      <svg class="w-3 h-3" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
                                        <path d="M6 3.5L11 8l-5 4.5V3.5z"/>
                                      </svg>
                                    </button>
                                  </li>
                                {:else}
                                  {#each middleIngredients as ingredient, idx}
                                    <li class="relative pl-5 pb-3">
                                      <span
                                        class="absolute left-0 top-1.5 w-2 h-2 rounded-full bg-malachite/50 border border-malachite/50"
                                        aria-hidden="true"
                                      ></span>
                                      <span
                                        class="absolute left-[4.5px] top-3.5 bottom-0 w-px bg-malachite/40"
                                        aria-hidden="true"
                                      ></span>
                                      <p class="text-xs text-obsidian dark:text-quartz leading-snug">{chainSignerName(ingredient)}</p>
                                      {#if chainSignedDate(ingredient)}
                                        <p class="text-[11px] text-flint-dark dark:text-flint-light">{chainSignedDate(ingredient)}</p>
                                      {/if}
                                      {#if chainActionSummary(ingredient)}
                                        <p class="text-[11px] text-flint-dark dark:text-flint-light italic">{chainActionSummary(ingredient)}</p>
                                      {/if}
                                    </li>
                                  {/each}
                                  {#if shouldCollapse && c2paChainExpanded}
                                    <!-- Collapse button after revealed items -->
                                    <li class="relative pl-5 pb-1">
                                      <span
                                        class="absolute left-[4.5px] top-0 bottom-0 w-px bg-malachite/40"
                                        aria-hidden="true"
                                      ></span>
                                      <button
                                        type="button"
                                        onclick={() => { c2paChainExpanded = false; }}
                                        class="text-[11px] text-lapis dark:text-lapis-light hover:no-underline underline underline-offset-2
                                               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis rounded"
                                      >
                                        Show fewer
                                      </button>
                                    </li>
                                  {/if}
                                {/if}

                                <!-- Origin node (last ingredient) -->
                                <li class="relative pl-5">
                                  <span
                                    class="absolute left-0 top-1.5 w-2.5 h-2.5 rounded-full border-2 border-malachite bg-white dark:bg-obsidian"
                                    aria-hidden="true"
                                  ></span>
                                  <div class="flex items-start gap-2">
                                    <!-- Thumbnail suppressed on update manifests per §6. -->
                                    {#if originManifest.thumbnailBase64 && !originManifest.isUpdateManifest}
                                      <ImageZoom
                                        src="data:{originManifest.thumbnailMime ?? 'image/jpeg'};base64,{originManifest.thumbnailBase64}"
                                        alt="Origin manifest thumbnail"
                                        thumbClass="w-10 h-10 rounded border border-border-light dark:border-border-dark object-cover flex-shrink-0"
                                      />
                                    {/if}
                                    <div>
                                      <!-- "Origin" label per C2PA UX Rec v1.4 §5.4 and Figure 12. -->
                                      <p class="text-[10px] font-semibold text-flint-dark dark:text-flint-light uppercase tracking-wider leading-none mb-0.5">Origin</p>
                                      <p class="text-xs text-obsidian dark:text-quartz leading-snug">{originManifest.appOrDevice ?? chainSignerName(originManifest)}</p>
                                      {#if chainSignedDate(originManifest)}
                                        <p class="text-[11px] text-flint-dark dark:text-flint-light">{chainSignedDate(originManifest)}</p>
                                      {/if}
                                      {#if chainActionSummary(originManifest)}
                                        <p class="text-[11px] text-flint-dark dark:text-flint-light italic">{chainActionSummary(originManifest)}</p>
                                      {/if}
                                    </div>
                                  </div>
                                </li>
                              </ol>
                            </div>
                          {/if}

                          <!-- L3 trigger -->
                          <button
                            class="text-xs text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline
                                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis focus-visible:ring-offset-1
                                   dark:focus-visible:ring-offset-obsidian rounded min-h-[32px] px-0"
                            aria-expanded={c2paShowL3}
                            aria-controls="c2pa-l3"
                            onclick={() => { if (!c2paShowL3) selectedManifestIndex = 0; c2paShowL3 = !c2paShowL3; }}
                          >
                            {c2paShowL3 ? 'Hide full details' : 'View full details'}
                          </button>

                          <!-- ── L3: Validation checks, assertions, format ── -->
                          {#if c2paShowL3}
                            {@const manifests = allManifests()}
                            {@const hasChain = manifests.length > 1}
                            <div id="c2pa-l3" class="space-y-3 border-t border-border-light dark:border-border-dark/40 pt-3">

                              <!-- Manifest selector tabs — only shown when chain has multiple manifests -->
                              {#if hasChain}
                                <div role="tablist" aria-label="Manifest in chain" class="flex flex-wrap gap-1.5">
                                  {#each manifests as manifest, idx}
                                    <!--
                                      Chain-position labels per C2PA UX Rec v1.4:
                                        "Active" — spec-sanctioned (§5.3 and §5.4:
                                          "the active manifest at the top").
                                        "Origin" — spec-sanctioned (§5.4 and Figure
                                          12: "origin ingredients … at the bottom").
                                        Middle positions — spec is silent (it assumes
                                          they are collapsed under "N additional
                                          manifests" when chain count >= 4). We use a
                                          neutral positional label for the uncollapsed
                                          <4 case rather than invent terminology like
                                          "Intermediate".
                                    -->
                                    {@const tabLabel = idx === 0 ? 'Active'
                                      : idx === manifests.length - 1 ? 'Origin'
                                      : `Step ${idx} of ${manifests.length - 1}`}
                                    {@const isSelected = selectedManifestIndex === idx}
                                    {@const isValid = manifest.isValid && !manifest.unsignedBytes}
                                    <button
                                      role="tab"
                                      aria-selected={isSelected}
                                      class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded text-[11px] font-medium
                                             transition-colors duration-150
                                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis
                                             focus-visible:ring-offset-1 dark:focus-visible:ring-offset-obsidian
                                             {isSelected
                                               ? 'bg-lapis/20 text-lapis dark:bg-lapis/30 dark:text-lapis-light'
                                               : 'bg-gray-100 dark:bg-graphite-light/40 text-flint-dark dark:text-flint-light hover:bg-gray-200 dark:hover:bg-graphite-light/70 hover:text-obsidian dark:hover:text-quartz'}"
                                      onclick={() => { selectedManifestIndex = idx; }}
                                    >
                                      <span
                                        class="w-1.5 h-1.5 rounded-full flex-shrink-0
                                               {isValid ? 'bg-malachite dark:bg-malachite-light' : 'bg-cinnabar dark:bg-cinnabar-light'}"
                                        aria-hidden="true"
                                      ></span>
                                      {tabLabel}
                                    </button>
                                  {/each}
                                </div>
                              {/if}

                              <!-- Selected manifest detail panel -->
                              {#if selectedManifest() !== null}
                                {@const sm = selectedManifest()}
                                <div role="tabpanel" aria-label="Manifest details" class="space-y-3">

                                  <!-- Format / title -->
                                  {#if sm && (sm.format || sm.title)}
                                    <div class="flex gap-4 flex-wrap">
                                      {#if sm.title}
                                        <div>
                                          <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-0.5">Title</p>
                                          <p class="text-xs text-obsidian dark:text-quartz">{sm.title}</p>
                                        </div>
                                      {/if}
                                      {#if sm.format}
                                        <div>
                                          <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-0.5">Format</p>
                                          <p class="text-xs text-obsidian dark:text-quartz font-mono">{sm.format}</p>
                                        </div>
                                      {/if}
                                    </div>
                                  {/if}

                                  <!-- L3: Validation summary (human-readable) -->
                                  {#if sm && sm.validationChecks && sm.validationChecks.length > 0}
                                    {@const checks = sm.validationChecks}
                                    {@const sigValid = checks.some(c => c.code === 'claimSignature.validated' && c.outcome === 'pass')}
                                    {@const integrity = dataIntegrityState(checks, sm.unsignedBytes)}
                                    {@const tsValid = checks.some(c => (c.code === 'timeStamp.validated' || c.code === 'timeStamp.trusted') && c.outcome === 'pass')}
                                    <!-- certExpired / certUntrusted removed from L3 display (always-on noise); raw codes in L4 -->
                                    {@const passCount = checks.filter(c => c.outcome === 'pass').length}
                                    {@const failCount = checks.filter(c => c.outcome === 'fail').length}
                                    {@const infoCount = checks.filter(c => c.outcome === 'info').length}
                                    <div>
                                      <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-2">Validation summary</p>
                                      <div class="space-y-1.5">
                                        <div class="flex items-center gap-2 text-xs">
                                          <span class="w-4 text-center {sigValid ? 'text-malachite-dark dark:text-malachite-light' : 'text-cinnabar-dark dark:text-cinnabar-light'}">{sigValid ? '\u2713' : '\u2717'}</span>
                                          <!-- Spec copy: pass is "Signature valid" (Table 2 Signer
                                               vocabulary + Table 4 valid/invalid state pair, §5.3).
                                               Fail is the verbatim Table 4 row 1 string — mandatory,
                                               not a suggestion.  "Claim signature" is core-spec JSON-LD
                                               vocabulary and must not appear at L3 per §5.2 + Table 5. -->
                                          <span class="text-obsidian dark:text-quartz">{sigValid ? 'Signature valid' : C2PA_STATUS_INVALID}</span>
                                        </div>
                                        <div class="flex items-center gap-2 text-xs">
                                          <span class="w-4 text-center {integrity === 'confirmed' ? 'text-malachite-dark dark:text-malachite-light' : integrity === 'not-checked' ? 'text-flint-dark dark:text-flint-light' : 'text-cinnabar-dark dark:text-cinnabar-light'}">{integrity === 'confirmed' ? '\u2713' : integrity === 'not-checked' ? '\u2014' : '\u2717'}</span>
                                          <span class="text-obsidian dark:text-quartz">{DATA_INTEGRITY_TEXT[integrity]}</span>
                                        </div>
                                        {#if tsValid}
                                          <div class="flex items-center gap-2 text-xs">
                                            <span class="w-4 text-center text-malachite-dark dark:text-malachite-light">{'\u2713'}</span>
                                            <span class="text-obsidian dark:text-quartz">Timestamp verified</span>
                                          </div>
                                        {/if}
                                        {#if sm.cawgIdentity}
                                          {@const idFailed = sm.cawgIdentity.status === 'failed'}
                                          <div class="flex items-center gap-2 text-xs">
                                            <span class="w-4 text-center {idFailed ? 'text-cinnabar-dark dark:text-cinnabar-light' : 'text-flint-dark dark:text-flint-light'}">{idFailed ? '\u2717' : '\u2014'}</span>
                                            <span class="text-obsidian dark:text-quartz">{CAWG_IDENTITY_TEXT[sm.cawgIdentity.status]}</span>
                                          </div>
                                        {/if}
                                        <!-- Certificate-expired disclosure (informational, L3 only).
                                             Spec: C2PA UX Rec v1.4 treats timestamped-valid as a
                                             Valid state, so this must NOT be a failure, warning,
                                             or red mark.  It is an amber advisory that preserves
                                             audit-trail transparency for the Pixel-Camera-style
                                             short-lived-credential case now that c2pa-rs no
                                             longer emits `signingCredential.expired` under a
                                             trusted chain.

                                             Copy is shared via C2PA_MSG_VALID_AT_SIGNING_DETAIL
                                             so v1, v2 and the PDF renderer cannot drift.  Below
                                             the prose we render the concrete validity window and
                                             TSA-asserted signing time as field rows — §6 requires
                                             the L3 detail view to expose underlying data, not
                                             prose alone.  Trigger: signing cert's notAfter is in
                                             the past, regardless of `isValid`. -->
                                        {#if sm.certificateExpired === true}
                                          {@const certUntil = formatCertDate(sm.certNotAfter)}
                                          {@const certFrom = formatCertDate(sm.certNotBefore)}
                                          {@const tsAsserted = formatCertDate(sm.signedAt)}
                                          <div class="flex items-start gap-2 text-xs">
                                            <span class="w-4 text-center text-amber-dark dark:text-amber-light shrink-0" aria-hidden="true">{'ⓘ'}</span>
                                            <span class="text-obsidian/90 dark:text-quartz/90 leading-relaxed">
                                              {C2PA_MSG_VALID_AT_SIGNING_DETAIL}
                                            </span>
                                          </div>
                                          {#if certUntil || certFrom || tsAsserted}
                                            <dl class="ml-6 mt-1 grid grid-cols-[max-content_1fr] gap-x-3 gap-y-0.5 text-[11px]">
                                              {#if certFrom}
                                                <dt class="text-flint-dark dark:text-flint-light">Certificate valid from</dt>
                                                <dd class="text-obsidian dark:text-quartz">{certFrom}</dd>
                                              {/if}
                                              {#if certUntil}
                                                <dt class="text-flint-dark dark:text-flint-light">Certificate valid until</dt>
                                                <dd class="text-obsidian dark:text-quartz">{certUntil}</dd>
                                              {/if}
                                              {#if tsAsserted}
                                                <dt class="text-flint-dark dark:text-flint-light">Timestamp asserted</dt>
                                                <dd class="text-obsidian dark:text-quartz">{tsAsserted}</dd>
                                              {/if}
                                            </dl>
                                          {/if}
                                        {/if}
                                        <!-- Trust-list warnings remain out of L3. `certUntrusted`
                                             used to fire on every file because c2pa-rs had no default
                                             trust list — now suppressed because the official CA + TSA
                                             lists are loaded.  Raw codes remain visible in L4 for
                                             forensic users. -->
                                        <!-- Pass/fail/info counters removed — the "failed" count includes
                                             cert-expired and cert-untrusted which are suppressed noise, making
                                             the counter misleading. Raw codes in L4 show the full picture. -->
                                      </div>

                                      <!-- L4: Raw validation codes (collapsible) -->
                                      <details class="mt-2">
                                        <summary class="text-[11px] text-lapis cursor-pointer hover:text-lapis dark:text-lapis-light">
                                          Show raw validation codes
                                        </summary>
                                        <ul class="mt-1.5 space-y-1 ml-1" aria-label="Raw C2PA validation codes">
                                          {#each checks as check}
                                            <li class="flex items-start gap-2">
                                              <span
                                                class="flex-shrink-0 w-1.5 h-1.5 rounded-full mt-1.5
                                                       {check.outcome === 'pass' ? 'bg-malachite dark:bg-malachite-light'
                                                        : check.outcome === 'fail' ? 'bg-cinnabar dark:bg-cinnabar-light'
                                                        : 'bg-flint dark:bg-flint-light'}"
                                                aria-hidden="true"
                                              ></span>
                                              <div>
                                                <span class="text-[11px] font-mono text-flint-dark dark:text-flint-light">{check.code}</span>
                                                {#if check.explanation}
                                                  <p class="text-[11px] text-obsidian/70 dark:text-quartz/70 mt-0.5">{check.explanation}</p>
                                                {/if}
                                              </div>
                                            </li>
                                          {/each}
                                        </ul>
                                      </details>
                                    </div>
                                  {/if}

                                  <!-- Redactions — spec MUST surface at L3 per C2PA UX
                                       Recommendations v1.4 §6 with both target and rationale,
                                       so users can see exactly which assertions were removed
                                       and why (e.g. "Rights-holder request"). -->
                                  {#if sm && sm.redactions && sm.redactions.length > 0}
                                    <div>
                                      <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-1.5">
                                        Redactions ({sm.redactions.length})
                                      </p>
                                      <ul class="space-y-2" aria-label="Redacted assertions">
                                        {#each sm.redactions as redaction}
                                          <li class="text-[11px] border-l-2 border-amber/60 pl-2">
                                            <span class="font-mono text-flint-dark dark:text-flint-light break-all">
                                              {redaction.target}
                                            </span>
                                            {#if redaction.reason}
                                              <p class="text-obsidian/80 dark:text-quartz/80 mt-0.5 italic">{redaction.reason}</p>
                                            {:else}
                                              <p class="text-flint-dark dark:text-flint-light mt-0.5 italic">No rationale provided</p>
                                            {/if}
                                          </li>
                                        {/each}
                                      </ul>
                                    </div>
                                  {/if}

                                  <!-- Assertions -->
                                  {#if sm && sm.assertions.length > 0}
                                    <div>
                                      <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider mb-1.5">Assertions</p>
                                      <ul class="space-y-1" aria-label="Manifest assertions">
                                        {#each sm.assertions as assertion}
                                          <li class="text-[11px]">
                                            <span class="font-mono text-flint-dark dark:text-flint-light">{assertion.label}</span>
                                          </li>
                                        {/each}
                                      </ul>
                                    </div>
                                  {/if}

                                </div>
                              {/if}

                            </div>
                          {/if}
                          <!-- /L3 -->

                        </div>
                      {/if}
                      <!-- /L2 -->
                    {/if}
                    <!-- /valid manifest gate -->

                  </div>
                  <!-- /flex-1 -->
                </div>
                <!-- /L1 -->

              </li>

              <!-- Watermark check (B1 phase 4b): a provenance signal, kept out of
                   provenanceFindings. Shown from B1 phase 5 (V1_SHOW_WATERMARK).
                   Never shows a mark ID. -->
              {#if V1_SHOW_WATERMARK && result.watermarkCheck && result.contentType === 'image'}
                <WatermarkRow
                  check={result.watermarkCheck}
                  checkedSrc={currentPreviewKind === 'image' ? previewUrl : null}
                  loadThumbnail={getWatermarkThumbnail}
                  c2paValid={result.c2paValid ?? null}
                  trustSource={result.c2paManifest?.trustSource ?? null}
                />
              {/if}

              <!-- PDF Provenance (B5). The rows come from the fields, not the
                   backend's summary string, so the wording follows the copy
                   rules in $lib/documentMode: Producer is what the file says
                   made it, and a signature field has not been checked. -->
              {#if result.pdfProvenance}
                {@const pdf = result.pdfProvenance}
                <li class="px-5 py-4" data-testid="pdf-provenance">
                  <div class="flex items-start gap-3">
                    <svg class="w-4 h-4 mt-0.5 flex-shrink-0 text-lapis dark:text-lapis-light" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M14 2H6a2 2 0 00-2 2v16a2 2 0 002 2h12a2 2 0 002-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/>
                    </svg>
                    <div class="flex-1 min-w-0">
                      <div class="flex items-center gap-2 mb-2 flex-wrap">
                        <span class="text-sm font-medium text-obsidian dark:text-quartz">What the PDF records about itself</span>
                        {#if pdf.hasDigitalSignature}
                          <span class="text-[10px] px-1.5 py-0.5 rounded-full font-medium bg-flint/15 text-flint-dark dark:text-flint-light border border-flint/30">Signature field</span>
                        {/if}
                        {#if pdf.hasIncrementalSaves}
                          <span class="text-[10px] px-1.5 py-0.5 rounded-full font-medium bg-amber/15 text-amber-dark dark:text-amber-light border border-amber/30">Saved more than once</span>
                        {/if}
                        {#if pdf.hasRedactionAnnotations}
                          <span class="text-[10px] px-1.5 py-0.5 rounded-full font-medium bg-amber/15 text-amber-dark dark:text-amber-light border border-amber/30">Redaction marks</span>
                        {/if}
                      </div>
                      <p class="text-[11px] text-flint-dark dark:text-flint-light italic mb-2" data-testid="pdf-scope-note">
                        {PDF_PANEL_SCOPE_NOTE}
                      </p>
                      <dl class="grid grid-cols-1 sm:grid-cols-2 gap-x-6 gap-y-1.5 text-xs">
                        {#each pdfProvenanceRows(pdf) as row (row.label)}
                          <div>
                            <dt class="text-[10px] section-label uppercase tracking-wider">{row.label}</dt>
                            <dd class="text-obsidian dark:text-quartz break-words">{row.value}</dd>
                          </div>
                        {/each}
                      </dl>
                      {#if pdf.producer || pdf.creator}
                        <p class="text-[11px] text-flint-dark dark:text-flint-light mt-2">{PDF_PRODUCER_NOTE}</p>
                      {/if}
                    </div>
                  </div>
                </li>
              {/if}

              <!-- Audio ENF Analysis card removed 2026-04-25 — the verify
                   pipeline never invoked enf_analysis (zero call-sites in
                   lib.rs) so the field was always null.  Restore both this
                   block and the enfAnalysisResult field on VerificationResult
                   when JTV-85 wires the audio detection pipeline (May Week 1). -->

            </ul>
          </div>
        {/if}
      </div>

      <!-- Cards 2 and 3 are image checks; document mode does not show them,
           or the on-demand footer inside card 2. -->
      {#if !documentMode}
      <!-- Card 2: Is the content intact? -->
      <div
        id="card-integrity"
        class="scroll-mt-20 bg-white dark:bg-graphite border rounded-xl overflow-hidden transition-colors
               {openCard === 'integrity' ? 'border-lapis/30' : 'border-border-light dark:border-border-dark'}
               focus-within:border-lapis/25"
      >
        <button
          class="w-full flex items-center gap-3 px-5 py-4 text-left min-h-[56px] hover:bg-white/[0.02] transition-colors
                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis-light rounded-xl"
          aria-expanded={openCard === 'integrity'}
          aria-controls="card-integrity-body"
          onclick={() => openCard = openCard === 'integrity' ? null : 'integrity'}
        >
          <svg
            class="w-4 h-4 text-flint-dark dark:text-flint-light flex-shrink-0 motion-safe:transition-transform motion-safe:duration-200 {openCard === 'integrity' ? 'rotate-90' : ''}"
            viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            aria-hidden="true"
          ><path d="M9 5l7 7-7 7"/></svg>

          <span class="flex-1 font-serif text-base text-obsidian dark:text-quartz">Is the content intact?</span>

          {#if ranCount(INTEGRITY_CHECK_IDS) > 0}
            <span class="text-xs text-flint-dark dark:text-flint-light mr-2">
              {integrityFindings} of {ranCount(INTEGRITY_CHECK_IDS)} flagged
            </span>
          {/if}

          <span class="text-xs font-semibold {cardStatusClass(integrityState())}" data-testid="integrity-card-status">
            {cardStatusLabel(integrityState())}
          </span>
        </button>

        <!-- R2: Further investigation tools hint — shown only when the card
             is collapsed, the sidecar is available, and a file path is held
             (all three conditions must hold for the tools to be usable).
             Visually quiet (no alarm colours). Activating the link opens
             the card and scrolls to it so the buttons become visible.
             Hidden when the sidecar is offline: the tools are disabled in
             that state and surfacing the hint would create a dead end. -->
        {#if openCard !== 'integrity' && sidecarAvailable && filePath && (!result.shadowConsistencyResult || !result.spliceBoundaryResult || !result.nprResult)}
          <div class="px-5 pb-3 pt-0">
            <button
              type="button"
              class="text-[11px] text-flint-dark dark:text-flint-light underline underline-offset-2 hover:text-lapis dark:hover:text-lapis-light hover:no-underline transition-colors min-h-[24px]
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded"
              onclick={() => jumpToCard('integrity')}
              aria-label="Further investigation tools available. Open the integrity card to access them."
            >Further investigation tools available</button>
          </div>
        {/if}

        {#if openCard === 'integrity'}
          <div id="card-integrity-body" class="border-t border-border-light dark:border-border-dark/60">
            <ul class="divide-y divide-border-light/70 dark:divide-border-dark/40" aria-label="Integrity checks">

              {#if result.elaResult}
                {@const ela = result.elaResult}
                <DetectorRow
                  showScore={showRawScores}
                  name={DETECTOR_ID_LABELS.ela}
                  score={ela.score}
                  suspicious={ela.suspicious}
                  helpAnchor="ela"
                  helpLabel={`What does ${DETECTOR_ID_LABELS.ela} check?`}
                >
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">score: {ela.score.toFixed(4)} · threshold: {(ela as any).threshold?.toFixed(4) ?? '—'}</span>
                    {/if}
                  {/snippet}
                  {#if ela.elaImageUrl}
                    <p class="mt-2 ml-6 mb-1 text-xs text-flint-dark dark:text-flint-light leading-relaxed max-w-prose">
                      Bright regions show where the image's compression error differs from the rest of the photo.
                      Look for <strong class="font-medium text-text-light dark:text-quartz">coherent patches</strong>
                      that follow the shape of an object. That suggests something was pasted or edited in.
                      Bright <em>edges and textured areas</em> (hair, foliage, text) are normal and not evidence of tampering.
                      ELA is unreliable on PNGs, screenshots, or images re-saved many times.
                    </p>
                    <div class="mt-2 ml-6">
                      <ImageZoom
                        src={heatmapSrc(ela.elaImageUrl)}
                        alt="ELA heatmap showing compression artefact distribution"
                        caption={ela.suspicious
                          ? 'Click to enlarge: bright regions indicate higher compression-error mismatch'
                          : 'Click to enlarge: no significant compression anomalies detected'}
                      />
                    </div>
                    {#if ela.suspicious}
                      <p class="mt-2 ml-6 text-xs text-amber-dark dark:text-amber-light leading-snug max-w-prose">
                        One or more regions absorbed compression differently from the surrounding image.
                        Common causes: edited areas, pasted objects, or format conversion before the final save.
                      </p>
                    {:else}
                      <p class="mt-2 ml-6 text-xs text-flint-dark dark:text-flint-light leading-snug max-w-prose">
                        Compression error is consistent across the image. No regions stand out.
                      </p>
                    {/if}
                  {/if}
                </DetectorRow>
              {/if}

              {#if result.noiseResult}
                {@const noise = result.noiseResult}
                <DetectorRow
                  showScore={showRawScores}
                  name={DETECTOR_ID_LABELS.noise}
                  score={noise.score}
                  suspicious={noise.suspicious}
                  helpAnchor="noise-pattern"
                  helpLabel={`What does ${DETECTOR_ID_LABELS.noise} check?`}
                  alwaysVisibleHint="Measures whether noise distribution is uniform across the photo. Uneven noise across regions can indicate compositing."
                >
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">score: {noise.score.toFixed(4)}</span>
                    {/if}
                  {/snippet}
                  {#if noise.suspicious}
                    <p class="text-xs text-flint-dark dark:text-flint-light mt-1 ml-6">{noise.anomalousBlocks} of {noise.totalBlocks} blocks flagged</p>
                  {/if}
                </DetectorRow>
              {/if}

              {#if result.copyMoveResult}
                {@const cm = result.copyMoveResult}
                <DetectorRow
                  showScore={showRawScores}
                  name={DETECTOR_ID_LABELS.copy_move}
                  score={cm.score}
                  suspicious={cm.suspicious}
                  helpAnchor="copy-move"
                  helpLabel={`What does ${DETECTOR_ID_LABELS.copy_move} check?`}
                >
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">score: {cm.score.toFixed(4)}</span>
                    {/if}
                  {/snippet}
                  {#if cm.suspicious && cm.cloneRegions.length > 0}
                    <p class="text-xs text-flint-dark dark:text-flint-light mt-1 ml-6">{cm.cloneRegions.length} cloned region{cm.cloneRegions.length === 1 ? '' : 's'} detected</p>
                  {:else if cm.visualisationUrl}
                    <p class="text-xs text-flint-dark dark:text-flint-light mt-1 ml-6">No cloned regions detected.</p>
                  {/if}
                  {#if cm.visualisationUrl}
                    <div class="mt-2 ml-6">
                      <ImageZoom
                        src={heatmapSrc(cm.visualisationUrl)}
                        alt={cm.suspicious
                          ? 'Copy-move detection visualisation showing cloned regions'
                          : 'Copy-move analysis: no cloned regions detected'}
                        caption={cm.suspicious
                          ? 'Click to enlarge: matched coloured pairs join the cloned regions'
                          : 'Click to enlarge: no cloned regions detected, image shown unmarked'}
                      />
                    </div>
                  {/if}
                </DetectorRow>
              {/if}

              {#if result.jpegGhostResult}
                {@const jg = result.jpegGhostResult}
                <DetectorRow
                  showScore={showRawScores}
                  name={DETECTOR_ID_LABELS.jpeg_ghost}
                  score={jg.score}
                  suspicious={jg.suspicious}
                  helpAnchor="jpeg-ghost"
                  helpLabel={`What does ${DETECTOR_ID_LABELS.jpeg_ghost} check?`}
                >
                  {#snippet badges()}
                    <ExperimentalPill variant="uncalibrated" tooltip="JPEG ghost counts for half in the trust score until it is tested further." />
                  {/snippet}
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">score: {jg.score.toFixed(4)} · weight: 0.5×</span>
                    {/if}
                  {/snippet}
                  {#if jg.heatmapUrl}
                    <div class="mt-2 ml-6">
                      <ImageZoom
                        src={heatmapSrc(jg.heatmapUrl)}
                        alt="JPEG Ghost heatmap showing re-compression artefact regions"
                        caption={jg.suspicious
                          ? 'Click to enlarge: dark regions deviate from the dominant compression history'
                          : 'Click to enlarge: no compression-history anomalies detected'}
                      />
                    </div>
                  {/if}
                </DetectorRow>
              {/if}

              {#if result.segmentedElaResult}
                {@const sela = result.segmentedElaResult}
                <DetectorRow
                  showScore={showRawScores}
                  name={DETECTOR_ID_LABELS.segmented_ela}
                  score={sela.score}
                  suspicious={sela.suspicious}
                  helpAnchor="segmented-ela"
                  helpLabel={`What does ${DETECTOR_ID_LABELS.segmented_ela} check?`}
                >
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">score: {sela.score.toFixed(4)}</span>
                    {/if}
                  {/snippet}
                  {#if sela.suspicious}
                    <p class="text-xs text-flint-dark dark:text-flint-light mt-1 ml-6">
                      {sela.anomalousRegions} of {sela.totalRegions} image blocks show unusual compression. The help link explains what this means.
                    </p>
                  {/if}
                  {#if sela.heatmapUrl}
                    <div class="mt-2 ml-6">
                      <ImageZoom
                        src={heatmapSrc(sela.heatmapUrl)}
                        alt="Segmented ELA region heatmap"
                        caption={sela.suspicious
                          ? 'Click to enlarge: flagged blocks show locally anomalous compression error'
                          : 'Click to enlarge: no localised compression anomalies detected'}
                      />
                    </div>
                  {/if}
                </DetectorRow>
              {/if}

              {#if result.colourTemperatureResult}
                {@const ct = result.colourTemperatureResult}
                <DetectorRow
                  showScore={showRawScores}
                  name={DETECTOR_ID_LABELS.colour_temperature}
                  score={ct.score}
                  suspicious={ct.suspicious}
                  helpAnchor="colour-temperature"
                  helpLabel={`What does ${DETECTOR_ID_LABELS.colour_temperature} check?`}
                >
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">score: {ct.score.toFixed(4)}</span>
                    {/if}
                  {/snippet}
                  {#if ct.suspicious}
                    <p class="text-xs text-flint-dark dark:text-flint-light mt-1 ml-6">{ct.anomalousRegions} of {ct.totalRegions} regions flagged</p>
                  {/if}
                  {#if ct.heatmapUrl}
                    <div class="mt-2 ml-6">
                      <ImageZoom
                        src={heatmapSrc(ct.heatmapUrl)}
                        alt="Colour temperature heatmap showing regions deviating from the global colour balance"
                        caption={ct.suspicious
                          ? 'Click to enlarge: flagged regions deviate in colour balance from the global average'
                          : 'Click to enlarge: no colour-balance anomalies detected'}
                      />
                    </div>
                  {/if}
                  {#if showRawScores}
                    <div class="mt-1 ml-6 grid grid-cols-2 gap-x-4 gap-y-0.5 text-[10px] text-flint-dark dark:text-flint-light tabular-nums">
                      <span>Global A (green-red): {ct.globalMeanA.toFixed(2)}</span>
                      <span>Global B (blue-yellow): {ct.globalMeanB.toFixed(2)}</span>
                    </div>
                  {/if}
                </DetectorRow>
              {/if}

              <!-- Shadow Consistency — deep mode, on-demand -->
              {#if result.shadowConsistencyResult}
                {@const sh = result.shadowConsistencyResult}
                <DetectorRow
                  showScore={showRawScores}
                  name={onDemandName('shadow_consistency')}
                  score={sh.score}
                  suspicious={sh.suspicious}
                  helpAnchor="shadow-consistency"
                  helpLabel={`What does ${onDemandName('shadow_consistency')} check?`}
                >
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">score: {sh.score.toFixed(4)} · light dir: {sh.globalLightDirection.toFixed(1)}&deg;</span>
                    {/if}
                  {/snippet}
                  {#if sh.suspicious}
                    <p class="text-xs text-flint-dark dark:text-flint-light mt-1 ml-6">{sh.inconsistentRegions} of {sh.totalRegions} regions inconsistent · global light {sh.globalLightDirection.toFixed(0)}&deg;</p>
                  {/if}
                  {#if sh.heatmapUrl}
                    <div class="mt-2 ml-6">
                      <ImageZoom
                        src={heatmapSrc(sh.heatmapUrl)}
                        alt="Shadow consistency heatmap showing regions with inconsistent light direction"
                        caption={sh.suspicious
                          ? 'Click to enlarge: flagged regions cast shadows inconsistent with the global light direction'
                          : 'Click to enlarge: shadow directions consistent across the image'}
                      />
                    </div>
                  {/if}
                </DetectorRow>
              {/if}

              <!-- Splice Boundary — deep mode, on-demand -->
              {#if result.spliceBoundaryResult}
                {@const sb = result.spliceBoundaryResult}
                <DetectorRow
                  showScore={showRawScores}
                  name={onDemandName('splice_boundary')}
                  score={sb.score}
                  suspicious={sb.suspicious}
                  helpAnchor="splice-boundary"
                  helpLabel={`What does ${onDemandName('splice_boundary')} check?`}
                >
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">score: {sb.score.toFixed(4)} · {sb.suspiciousBoundaries}/{sb.totalBoundariesChecked} boundaries</span>
                    {/if}
                  {/snippet}
                  {#if sb.suspicious}
                    <p class="text-xs text-flint-dark dark:text-flint-light mt-1 ml-6">{sb.suspiciousBoundaries} of {sb.totalBoundariesChecked} boundaries flagged</p>
                  {/if}
                  {#if sb.heatmapUrl}
                    <div class="mt-2 ml-6">
                      <ImageZoom
                        src={heatmapSrc(sb.heatmapUrl)}
                        alt="Splice boundary heatmap showing candidate cut edges between composited regions"
                        caption={sb.suspicious
                          ? 'Click to enlarge: bright lines mark candidate composite-edge boundaries'
                          : 'Click to enlarge: no splice-boundary candidates detected'}
                      />
                    </div>
                  {/if}
                  {#if sb.boundaries.length > 0}
                    <details class="mt-2 ml-6 group">
                      <summary class="list-none text-[11px] text-lapis dark:text-lapis-light cursor-pointer hover:text-obsidian dark:hover:text-quartz flex items-center gap-1 min-h-[24px]
                                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded">
                        <svg class="w-3 h-3 motion-safe:group-open:rotate-90 transition-transform duration-150" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 5l7 7-7 7"/></svg>
                        {sb.suspiciousBoundaries} candidate {sb.suspiciousBoundaries === 1 ? 'boundary' : 'boundaries'}
                      </summary>
                      <ul class="mt-1.5 space-y-1" aria-label="Splice boundary candidates">
                        {#each sb.boundaries as boundary, i (i)}
                          <li class="text-[11px] text-flint-dark dark:text-flint-light flex items-center justify-between gap-2">
                            <span class="font-mono">({boundary.x}, {boundary.y}) {boundary.width}&times;{boundary.height}px</span>
                            <span class="flex items-center gap-1.5 shrink-0">
                              {#if boundary.jpegGridAligned}<span class="text-[10px] px-1 py-px rounded bg-amber/10 text-amber-dark dark:text-amber-light">JPEG grid</span>{/if}
                              {#if boundary.noiseAsymmetric}<span class="text-[10px] px-1 py-px rounded bg-amber/10 text-amber-dark dark:text-amber-light">Noise</span>{/if}
                              {#if boundary.featheringDetected}<span class="text-[10px] px-1 py-px rounded bg-amber/10 text-amber-dark dark:text-amber-light">Feathering</span>{/if}
                              <span class="tabular-nums">{(boundary.confidence * 100).toFixed(0)}%</span>
                            </span>
                          </li>
                        {/each}
                      </ul>
                    </details>
                  {/if}
                </DetectorRow>
              {/if}

              <!-- NPR — deep mode, on-demand -->
              {#if result.nprResult}
                {@const npr = result.nprResult}
                <DetectorRow
                  showScore={showRawScores}
                  name={onDemandName('npr')}
                  score={npr.score}
                  suspicious={npr.suspicious}
                  helpAnchor="npr"
                  helpLabel={`What does ${onDemandName('npr')} check?`}
                >
                  {#snippet badges()}
                    <span class="text-[10px] px-1.5 py-px rounded-full bg-lapis/15 text-lapis dark:text-lapis-light border border-lapis/30 font-normal">On-demand</span>
                  {/snippet}
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">score: {npr.score.toFixed(4)} · threshold: 40%</span>
                    {/if}
                  {/snippet}
                  {#if npr.suspicious}
                    <p class="text-xs text-flint-dark dark:text-flint-light mt-1 ml-6">{npr.summary}</p>
                  {/if}
                  {#if npr.heatmapUrl}
                    <div class="mt-2 ml-6">
                      <ImageZoom
                        src={heatmapSrc(npr.heatmapUrl)}
                        alt="Neighbouring pixel relationship heatmap showing local correlation anomalies"
                        caption={npr.suspicious
                          ? 'Click to enlarge: anomalies indicate atypical local pixel correlations versus natural images'
                          : 'Click to enlarge: pixel correlations consistent with a natural photograph'}
                      />
                    </div>
                  {/if}
                  {#if showRawScores}
                    <div class="mt-1 ml-6 grid grid-cols-3 gap-x-4 gap-y-0.5 text-[10px] text-flint-dark dark:text-flint-light tabular-nums">
                      <span>H-V correlation: {npr.hvCorrelation.toFixed(4)}</span>
                      <span>Diff variance ratio: {npr.diffVarianceRatio.toFixed(4)}</span>
                      <span>HF energy ratio: {npr.hfEnergyRatio.toFixed(4)}</span>
                    </div>
                  {/if}
                </DetectorRow>
              {/if}

              <!-- DCT Analysis — deep mode -->
              {#if result.dctAnalysisResult}
                {@const dct = result.dctAnalysisResult}
                <DetectorRow
                  showScore={showRawScores}
                  name="DCT analysis"
                  score={dct.score}
                  suspicious={dct.suspicious}
                  helpAnchor="dct-analysis"
                  helpLabel="What does DCT analysis check?"
                >
                  {#snippet badges()}
                    <span class="text-[10px] px-1.5 py-px rounded-full bg-lapis/15 text-lapis dark:text-lapis-light border border-lapis/30 font-normal">Deep</span>
                    <ExperimentalPill variant="not-in-scoring" tooltip="DCT block analysis is informational and does not contribute to the trust score." />
                  {/snippet}
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">AC CV: {dct.acCoefficientOfVariation.toFixed(4)}</span>
                    {/if}
                  {/snippet}
                  {#if dct.suspicious}
                    <p class="text-xs text-flint-dark dark:text-flint-light mt-1 ml-6">{dct.summary}</p>
                  {/if}
                  {#if dct.heatmapUrl}
                    <div class="mt-2 ml-6">
                      <ImageZoom
                        src={heatmapSrc(dct.heatmapUrl)}
                        alt="DCT coefficient energy heatmap showing per-block AC distribution"
                        caption={dct.suspicious
                          ? 'Click to enlarge: uneven AC energy across JPEG blocks'
                          : 'Click to enlarge: uniform compression energy across the image'}
                      />
                    </div>
                  {/if}
                  {#if showRawScores}
                    <div class="mt-1 ml-6 grid grid-cols-3 gap-x-4 gap-y-0.5 text-[10px] text-flint-dark dark:text-flint-light tabular-nums">
                      <span>DC std: {dct.dcStd.toFixed(4)}</span>
                      <span>AC mean: {dct.acMean.toFixed(4)}</span>
                      <span>AC std: {dct.acStd.toFixed(4)}</span>
                    </div>
                  {/if}
                </DetectorRow>
              {/if}

              <!-- Fourier Analysis — deep mode.
                   Spectrum visual is hidden by default (showRawScores=false) because
                   an FFT log-magnitude image is not interpretable to non-experts —
                   pilots reported confusion. The score + plain-English interpretation
                   carry the user-actionable signal. Spectrum still available behind
                   the raw-scores toggle for analysts who want the picture. -->
              {#if result.fourierAnalysisResult}
                {@const fou = result.fourierAnalysisResult}
                <DetectorRow
                  showScore={showRawScores}
                  name="Fourier analysis"
                  score={fou.score}
                  suspicious={fou.suspicious}
                  helpAnchor="fourier-analysis"
                  helpLabel="What does Fourier analysis check?"
                >
                  {#snippet badges()}
                    <span class="text-[10px] px-1.5 py-px rounded-full bg-lapis/15 text-lapis dark:text-lapis-light border border-lapis/30 font-normal">Deep</span>
                    <ExperimentalPill variant="not-in-scoring" tooltip="Fourier analysis is informational and does not contribute to the trust score." />
                  {/snippet}
                  {#snippet rawScore()}
                    {#if showRawScores}
                      <span class="text-[10px] text-flint-dark dark:text-flint-light tabular-nums">peaks: {fou.peakCount}</span>
                    {/if}
                  {/snippet}
                  <p class="text-xs text-flint-dark dark:text-flint-light mt-1 ml-6 leading-relaxed max-w-prose">
                    {#if fou.suspicious}
                      {fou.peakCount} periodic peak{fou.peakCount === 1 ? '' : 's'} detected in the frequency spectrum,
                      more than expected for a natural photograph. Common causes: AI generation,
                      upscaling, or images captured through patterned materials.
                    {:else}
                      Frequency spectrum consistent with a natural photograph. No unusual periodic patterns found.
                    {/if}
                  </p>
                  {#if fou.spectrumUrl && showRawScores}
                    <p class="mt-2 ml-6 mb-1 text-xs text-flint-dark dark:text-flint-light leading-relaxed max-w-prose">
                      This is a frequency map of the image. A natural photograph produces a roughly circular
                      spread of brightness from the centre outward. Look for sharp bright dots or rings
                      <em>away</em> from the centre. Those are the periodic peaks the detector counted.
                    </p>
                    <div class="mt-2 ml-6">
                      <ImageZoom
                        src={heatmapSrc(fou.spectrumUrl)}
                        alt="Fourier spectrum showing log-magnitude FFT with detected periodic peaks"
                        caption={fou.suspicious
                          ? 'Tap to enlarge: look for bright dots away from the centre'
                          : 'Tap to enlarge: spread of brightness from centre is the natural pattern'}
                      />
                    </div>
                    <p class="mt-1 ml-6 text-[10px] text-flint-dark dark:text-flint-light tabular-nums">peak count: {fou.peakCount}</p>
                  {/if}
                </DetectorRow>
              {/if}

              {#if !result.elaResult && !result.noiseResult && !result.copyMoveResult}
                <li class="px-5 py-4">
                  <p class="text-sm text-flint-dark dark:text-flint-light">
                    {sidecarAvailable
                      ? 'Integrity checks could not run for this file type or size.'
                      : 'Integrity checks require the Analysis Engine, which is currently offline.'}
                    <a href="/settings" class="text-lapis dark:text-lapis-light underline hover:text-obsidian dark:hover:text-quartz ml-1 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded">Check service status in Settings.</a>
                  </p>
                </li>
              {/if}

            </ul>

            <!-- On-demand detectors footer.
                 Shadow Consistency, Splice Boundary, and NPR do NOT auto-run
                 in any verify mode (see src-tauri/src/lib.rs:1621-1627 — the
                 deep group pins their results to None).  Each button below
                 invokes the dedicated Tauri command which calls the sidecar
                 endpoint and merges the result back into the active
                 VerificationResult.  When a detector returns, its row
                 appears above and disappears from this footer (gated on
                 result.<detector>Result presence per-button).
            -->
            {#if !result.shadowConsistencyResult || !result.spliceBoundaryResult || !result.nprResult}
              <div class="px-5 py-3 border-t border-border-light dark:border-border-dark/40 bg-white/[0.01]">
                <div class="mb-2">
                  <p class="text-[10px] text-flint-dark dark:text-flint-light uppercase tracking-wider font-semibold mb-0.5">
                    Further investigation
                  </p>
                  <p class="text-[11px] text-flint-dark dark:text-flint-light leading-snug max-w-prose">
                    These tools run on request and are for cross-examination only.
                    Running them <strong class="text-text-light dark:text-quartz">will not change the trust score above</strong>.
                    They are left out of the score because they often flag ordinary photos. Use them to test a specific question.
                  </p>
                </div>
                <div class="flex flex-wrap gap-2">
                  {#if !result.nprResult}
                    <button
                      type="button"
                      class="text-xs px-3 py-1.5 rounded-md border border-border-light dark:border-border-dark bg-white dark:bg-graphite hover:border-lapis hover:text-lapis dark:hover:text-lapis-light transition-colors min-h-[32px]
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light disabled:opacity-50 disabled:cursor-not-allowed"
                      disabled={!filePath || !sidecarAvailable || onDemandLoading.npr}
                      onclick={() => runOnDemand('npr')}
                      title="Analyses pixel correlations for AI generation artefacts. Takes 5–15 seconds."
                      aria-label={onDemandLoading.npr ? 'Running neighbouring pixels check' : 'Run neighbouring pixels (pixel correlation check for AI artefacts)'}
                    >
                      {onDemandLoading.npr ? 'Running neighbouring pixels…' : 'Run neighbouring pixels'}
                    </button>
                  {/if}
                  {#if !result.shadowConsistencyResult}
                    <button
                      type="button"
                      class="text-xs px-3 py-1.5 rounded-md border border-border-light dark:border-border-dark bg-white dark:bg-graphite hover:border-lapis hover:text-lapis dark:hover:text-lapis-light transition-colors min-h-[32px]
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light disabled:opacity-50 disabled:cursor-not-allowed"
                      disabled={!filePath || !sidecarAvailable || onDemandLoading.shadow}
                      onclick={() => runOnDemand('shadow')}
                      title="Checks whether shadows across the image point in the same direction. Takes 5–20 seconds."
                      aria-label={onDemandLoading.shadow ? 'Running shadow consistency analysis' : 'Run shadow consistency (checks whether shadows in the image are physically consistent)'}
                    >
                      {onDemandLoading.shadow ? 'Running shadow consistency…' : 'Run shadow consistency'}
                    </button>
                  {/if}
                  {#if !result.spliceBoundaryResult}
                    <button
                      type="button"
                      class="text-xs px-3 py-1.5 rounded-md border border-border-light dark:border-border-dark bg-white dark:bg-graphite hover:border-lapis hover:text-lapis dark:hover:text-lapis-light transition-colors min-h-[32px]
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light disabled:opacity-50 disabled:cursor-not-allowed"
                      disabled={!filePath || !sidecarAvailable || onDemandLoading.splice}
                      onclick={() => runOnDemand('splice')}
                      title="Looks for cut edges between composited image regions. Takes 5–20 seconds."
                      aria-label={onDemandLoading.splice ? 'Running splice boundary analysis' : 'Run splice boundary (looks for composite cut edges between image regions)'}
                    >
                      {onDemandLoading.splice ? 'Running splice boundary…' : 'Run splice boundary'}
                    </button>
                  {/if}
                </div>
                {#if onDemandError.npr || onDemandError.shadow || onDemandError.splice}
                  <p class="mt-2 text-xs text-cinnabar-dark dark:text-cinnabar-light" role="alert">
                    {onDemandError.npr ?? onDemandError.shadow ?? onDemandError.splice}
                  </p>
                {/if}
                {#if !sidecarAvailable}
                  <p class="mt-2 text-[11px] text-flint-dark dark:text-flint-light">
                    Analysis Engine not running. <a href="/settings" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded">Check service status in Settings.</a>
                  </p>
                {/if}
                {#if !filePath}
                  <p class="mt-2 text-[11px] text-flint-dark dark:text-flint-light">
                    The original file path was not kept. Check the file again to run these tools.
                  </p>
                {/if}
              </div>
            {/if}

          </div>
        {/if}
      </div>

      <!-- Card 3: Is this AI-generated? -->
      <div
        id="card-ai"
        class="scroll-mt-20 bg-white dark:bg-graphite border rounded-xl overflow-hidden transition-colors
               {openCard === 'ai' ? 'border-lapis/30' : 'border-border-light dark:border-border-dark'}
               focus-within:border-lapis/25"
      >
        <div class="flex items-center pr-5">
          <button
            class="flex-1 flex items-center gap-3 px-5 py-4 text-left min-h-[56px] hover:bg-white/[0.02] transition-colors
                   focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis-light rounded-xl"
            aria-expanded={openCard === 'ai'}
            aria-controls="card-ai-body"
            onclick={() => openCard = openCard === 'ai' ? null : 'ai'}
          >
            <svg
              class="w-4 h-4 text-flint-dark dark:text-flint-light flex-shrink-0 motion-safe:transition-transform motion-safe:duration-200 {openCard === 'ai' ? 'rotate-90' : ''}"
              viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
              aria-hidden="true"
            ><path d="M9 5l7 7-7 7"/></svg>

            <span class="flex-1 font-serif text-base text-obsidian dark:text-quartz">Is this AI-generated?</span>

            {#if aiDetectionSuppressed}
              <span class="text-xs text-flint-dark dark:text-flint-light mr-2">Not used for this kind of image</span>
            {:else}
              <!-- State-label (JTV-92): replaces "X of 2 passed" — the old
                   counter framed a positive AI flag as a failure to "pass". -->
              {#if aiStateLabel()}
                <span class="text-xs text-flint-dark dark:text-flint-light mr-2">{aiStateLabel()}</span>
              {/if}
              <span class="text-xs font-semibold {cardStatusClass(aiState())}" data-testid="ai-card-status">
                {cardStatusLabel(aiState())}
              </span>
            {/if}
          </button>
          <ContextualHelpLink
            href="/help/how-it-works#two-ai-checks"
            label="Why two AI checks appear, open guide"
          />
        </div>

        <!-- Collapsed-state subhead — surfaces the "two independent detectors"
             framing before the user expands the card.  Hidden when the card
             is open so the explanation does not duplicate what the body shows. -->
        {#if openCard !== 'ai' && !aiDetectionSuppressed}
          <p class="px-5 pb-3 text-xs text-flint-dark dark:text-flint-light leading-snug">
            Two independent detectors assess whether this content was produced by an AI image generator.
            The trust score reflects their combined finding.
          </p>
        {/if}

        {#if openCard === 'ai'}
          <div id="card-ai-body" class="border-t border-border-light dark:border-border-dark/60">
            {#if aiDetectionSuppressed}
              <div class="px-5 py-4">
                <p class="text-sm text-obsidian dark:text-quartz">
                  The AI checks were not used for this file. They are not reliable on this kind of image.
                  Their scores are left out of the trust score.
                </p>
                <p class="text-xs text-flint-dark dark:text-flint-light mt-2">
                  Enable raw scores in Settings to inspect the suppressed values.
                </p>
              </div>
            {:else}
              <!-- Plain-English verdict sentence — first element inside the
                   AI card body so a non-technical reader gets the conclusion
                   before any score, badge, or signal list (JTV-89). -->
              {#if aiVerdictSentence()}
                <p
                  class="px-5 pt-4 text-sm text-obsidian dark:text-quartz leading-snug"
                  data-testid="ai-verdict-sentence"
                >
                  {aiVerdictSentence()}
                </p>
              {/if}
              <ul class="divide-y divide-border-light/70 dark:divide-border-dark/40 mt-3" aria-label="AI detection checks">

                {#if result.deepfakeResult}
                  {@const gbm = result.deepfakeResult}
                  {@const gbmSignals = gbm.signals ?? []}
                  {@const gbmTriggered = gbmSignals.filter((s) => s.triggered).length}
                  {@const gbmHighScoreNoSignals = gbmTriggered === 0 && (gbm.suspicious || gbm.verdictLevel === 'synthetic' || gbm.verdictLevel === 'inconclusive')}
                  <AiDetectorRow
                    name={DETECTOR_ID_LABELS.deepfake}
                    score={gbm.score}
                    suspicious={gbm.suspicious}
                    confidence="{gbm.confidence} confidence"
                  >
                    {#snippet badges()}
                      <!-- Threshold (JTV-93 / JTV-97): live value from
                           the sidecar response when present, else the
                           version-pinned fallback.  See comment on the
                           constant above for the rollout policy. -->
                      <span class="text-xs text-flint-dark dark:text-flint-light tabular-nums">
                        flagged above {Math.round((gbm.verdictThresholds?.syntheticMin ?? GBM_SYNTHETIC_THRESHOLD_FALLBACK) * 100)}%
                      </span>
                    {/snippet}
                    <!-- VER-047: 10,712 training images (docs/model-cards/gbm-v4.md);
                         the help page gives about 14 generator families. -->
                    <p class="text-[10px] text-flint-dark dark:text-flint-light leading-snug mb-1">
                      Trained on more than 10,000 images from about 14 families of AI tools.
                      <a href="/help/model-cards#gbm-classifier" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded">See the model card.</a>
                    </p>
                    <p class="text-xs text-flint-dark dark:text-flint-light">{gbm.summary}</p>
                    <!-- Verdict text is gated behind raw-scores (JTV-91):
                         the row already communicates the verdict via three
                         redundant signals (amber/cinnabar background tint,
                         coloured icon, coloured title).  A fourth duplicate
                         text label was the surface that made "Synthetic"
                         read as a separate claim from the signal accordion
                         when 0 indicators triggered. -->
                    {#if showRawScores && gbm.verdictLevel}
                      <p class="text-xs mt-1 font-medium {gbm.verdictLevel === 'synthetic' ? 'text-cinnabar-dark dark:text-cinnabar-light' : gbm.verdictLevel === 'inconclusive' ? 'text-amber-dark dark:text-amber-light' : 'text-malachite-dark dark:text-malachite-light'}">
                        Verdict: {gbm.verdictLevel.charAt(0).toUpperCase() + gbm.verdictLevel.slice(1)}
                      </p>
                    {/if}
                    <!-- Bridging sentence (JTV-88): when the headline
                         verdict is non-authentic but no per-feature signal
                         individually tripped, explain the architecture so
                         the accordion below does not read as a contradiction. -->
                    {#if gbmHighScoreNoSignals && gbmSignals.length > 0}
                      <p class="text-[11px] text-flint-dark dark:text-flint-light italic mt-1.5 leading-snug">
                        The score comes from all the measurements together. None of the {gbmSignals.length} named measurements was high enough on its own.
                      </p>
                    {/if}
                    {#if gbmSignals.length > 0}
                      <details class="mt-2 group {gbmTriggered === 0 ? 'opacity-60' : ''}">
                        <summary class="list-none text-[11px] text-lapis dark:text-lapis-light cursor-pointer hover:text-obsidian dark:hover:text-quartz flex items-center gap-1 min-h-[24px]
                                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded">
                          <svg class="w-3 h-3 motion-safe:group-open:rotate-90 transition-transform duration-150" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 5l7 7-7 7"/></svg>
                          {#if gbmTriggered === 0}
                            {gbmSignals.length} named measurement{gbmSignals.length === 1 ? '' : 's'} (none flagged)
                          {:else}
                            {gbmTriggered} of {gbmSignals.length} measurement{gbmSignals.length === 1 ? '' : 's'} flagged
                          {/if}
                        </summary>
                        <ul class="mt-1.5 space-y-1 ml-4" aria-label="AI classifier measurements">
                          {#each gbmSignals as sig}
                            <li class="flex items-center justify-between gap-3 text-[11px]">
                              <span class="text-flint-dark dark:text-flint-light" title={sig.name}>
                                {gbmSignalLabel(sig.name)}
                              </span>
                              <span class="{sig.triggered ? 'text-amber-dark dark:text-amber-light font-medium' : 'text-malachite-dark dark:text-malachite-light'}">
                                {sig.triggered ? 'Triggered' : 'Clear'} · w={sig.weight.toFixed(2)}
                              </span>
                            </li>
                          {/each}
                        </ul>
                      </details>
                    {/if}
                    {#if showRawScores}
                      <p class="text-[10px] text-flint-dark dark:text-flint-light mt-1 tabular-nums font-mono">
                        score: {gbm.score.toFixed(6)} · threshold: {(gbm as any).threshold?.toFixed(6) ?? '—'}
                      </p>
                    {/if}
                  </AiDetectorRow>
                {/if}

                {#if result.clipResult}
                  {@const clip = result.clipResult}
                  <AiDetectorRow
                    name={DETECTOR_ID_LABELS.clip}
                    score={clip.score}
                    suspicious={clip.verdictLevel === 'synthetic'}
                  >
                    <!-- VER-047: 50,710 training images (docs/model-cards/v10onnx.md). -->
                    <p class="text-[10px] text-flint-dark dark:text-flint-light leading-snug mb-1">
                      Trained on more than 50,000 images in JPEG, PNG, TIFF, WebP and HEIC.
                      <a href="/help/model-cards#univfd-probe" class="text-lapis dark:text-lapis-light underline underline-offset-2 hover:no-underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded">See the model card.</a>
                    </p>
                    <p class="text-xs text-flint-dark dark:text-flint-light">{clip.summary}</p>
                    <!-- Class probability distribution (JTV-86).
                         Hidden by default because the zero-shot bars are
                         CLIP text-similarity to label prompts and are NOT
                         arithmetically related to the probe score that
                         drives the headline percentage.  Showing them by
                         default produced the pilot complaint that "87% +
                         ~20% bars" looked self-contradictory.  Surface
                         via either the per-row toggle or the global
                         Settings raw-scores switch. -->
                    {#if SHOW_CLIP_CLASS_BARS && clip.classProbs && Object.keys(clip.classProbs).length > 0}
                      {@const isAuxiliary = clip.univfdAvailable === true}
                      <!-- Bars are hidden by default ONLY when UnivFD is the
                           headline signal (auxiliary case).  When UnivFD is
                           unavailable, the zero-shot bars ARE the headline
                           signal and must render by default — the toggle
                           below only applies to the auxiliary case. -->
                      {@const showZeroShot = !isAuxiliary || showRawScores || showClipZeroShot}
                      {#if !showZeroShot && isAuxiliary}
                        <button
                          type="button"
                          class="mt-2 text-[11px] text-lapis dark:text-lapis-light underline underline-offset-2 hover:text-obsidian dark:hover:text-quartz min-h-[24px]
                                 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded"
                          onclick={() => (showClipZeroShot = true)}
                        >
                          Show the label scores (not used in the trust score)
                        </button>
                      {/if}
                      {#if showZeroShot}
                        <div class="mt-2 space-y-1" aria-label="CLIP class probability distribution">
                          <div class="flex items-center justify-between mb-1">
                            <p class="text-[10px] section-label uppercase tracking-wider">
                              {#if isAuxiliary}
                                Label scores (not used in the trust score)
                              {:else}
                                Zero-shot class probabilities
                              {/if}
                            </p>
                            {#if showClipZeroShot && !showRawScores}
                              <button
                                type="button"
                                class="text-[10px] text-flint-dark dark:text-flint-light hover:text-obsidian dark:hover:text-quartz underline underline-offset-2 min-h-[24px]
                                       focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded"
                                onclick={() => (showClipZeroShot = false)}
                                aria-label="Hide the label scores"
                              >Hide</button>
                            {/if}
                          </div>
                          {#each Object.entries(clip.classProbs) as [cls, prob]}
                            <div class="flex items-center gap-2">
                              <span class="text-[10px] text-flint-dark dark:text-flint-light w-20 shrink-0 truncate" title={cls}>{cls}</span>
                              <div class="flex-1 bg-gray-200 dark:bg-graphite-light/50 rounded-full h-1.5 overflow-hidden" role="progressbar" aria-valuenow={Math.round(prob * 100)} aria-valuemin={0} aria-valuemax={100} aria-label="{cls}: {Math.round(prob * 100)}%">
                                <div
                                  class="h-full rounded-full {prob > 0.5 ? 'bg-amber dark:bg-amber-light' : 'bg-lapis dark:bg-lapis-light'}"
                                  style="width: {Math.round(prob * 100)}%"
                                ></div>
                              </div>
                              <span class="text-[10px] tabular-nums {forensicScoreClass(prob)} w-8 text-right">{Math.round(prob * 100)}%</span>
                            </div>
                          {/each}
                        </div>
                      {/if}
                    {/if}
                    {#if clip.univfdAvailable && showRawScores && clip.univfdScore != null}
                      <p class="text-[10px] text-flint-dark dark:text-flint-light mt-1 tabular-nums font-mono">
                        UnivFD probe score: {clip.univfdScore.toFixed(6)}
                      </p>
                    {/if}
                    {#if showRawScores}
                      <p class="text-[10px] text-flint-dark dark:text-flint-light mt-1 tabular-nums font-mono">
                        score: {clip.score.toFixed(6)} · confidence: {clip.confidence}
                      </p>
                    {/if}
                  </AiDetectorRow>
                {/if}

                {#if !result.deepfakeResult && !result.clipResult}
                  <li class="px-5 py-4">
                    <p class="text-sm text-flint-dark dark:text-flint-light">
                      AI detection requires the Analysis Engine
                      {#if !sidecarAvailable}
                        , which is currently offline.
                        <a href="/settings" class="text-lapis dark:text-lapis-light underline hover:text-obsidian dark:hover:text-quartz ml-1 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded">Check service status in Settings.</a>
                      {:else}
                        . No data was returned for this file.
                      {/if}
                    </p>
                  </li>
                {/if}

              </ul>
            {/if}

            <!-- VER-018 (Paul, W48-17): the Video Analysis panel is removed
                 until video checks return in a later release. Video files
                 are not accepted (lib/supportedFormats.ts), so no result
                 reaches this card for one. Restore from git history with
                 the video pipeline (JTV-139). -->



          </div>
        {/if}
      </div>
      {/if}
    </section>

    <!-- ── Signal Agreement Table ────────────────────────────────────── -->
    {#if !documentMode}
    <section class="mb-4" aria-label="Signal agreement across all detectors">
      <details class="group bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl overflow-hidden">
        <summary class="list-none flex items-center gap-3 px-5 py-4 cursor-pointer hover:bg-white/[0.02] transition-colors min-h-[56px]
                        focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-lapis-light"
                 aria-label="Signal Agreement: cross-detector summary table">
          <svg class="w-4 h-4 text-flint-dark dark:text-flint-light flex-shrink-0 motion-safe:group-open:rotate-90 transition-transform duration-200"
               viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
               aria-hidden="true"><path d="M9 5l7 7-7 7"/></svg>
          <span class="font-serif text-base text-obsidian dark:text-quartz flex-1">Signal Agreement</span>
          <span class="text-xs text-flint-dark dark:text-flint-light">Cross-detector overview</span>
        </summary>
        <div class="border-t border-border-light dark:border-border-dark/60 px-5 py-4">
          <SignalAgreement {result} />
        </div>
      </details>
    </section>
    {/if}

    <!-- ── Catalogue check (on-demand, non-scoring) ─────────────────
         Strictly informational: does not affect overallTrust or any
         detector result.  Placed outside the forensic-question card
         stack so the non-scoring status is unambiguous.
         role="note" signals supplementary information to screen readers. -->
    <!-- Compares image fingerprints, so not shown in document mode. -->
    {#if !documentMode}
    <section
      class="mb-4 bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl overflow-hidden"
      role="note"
      aria-labelledby="catalogue-check-heading"
    >
      <div class="px-5 py-4">
        <div class="flex items-start justify-between gap-3 flex-wrap">
          <div>
            <h2 id="catalogue-check-heading" class="font-serif text-base text-obsidian dark:text-quartz">
              Library check
            </h2>
            <p class="text-[11px] text-flint-dark dark:text-flint-light mt-0.5">
              Informational. Does not affect the trust score.
            </p>
          </div>
          {#if (catalogueCheckState === 'idle' || catalogueCheckState === 'error') && filePath}
            <button
              type="button"
              onclick={runCatalogueCheck}
              disabled={!filePath}
              class="flex-shrink-0 text-xs px-3 py-2 min-h-[44px] rounded border border-lapis/40 text-lapis dark:text-lapis-light
                     hover:bg-lapis/10 transition-colors disabled:opacity-50 disabled:cursor-not-allowed
                     focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
              aria-label="Check whether this image is visually similar to anything in your library"
              title={!filePath ? 'No local file path retained. Re-verify from file to enable this check.' : undefined}
            >
              Check your library
            </button>
          {/if}
        </div>

        {#if catalogueCheckState === 'idle'}
          <p class="mt-2 text-xs text-flint-dark dark:text-flint-light leading-relaxed max-w-prose">
            Search your library for images that are visually similar to this one.
            {#if !filePath}
              <!-- DES-016: a check that cannot run is neutral information, not a warning. -->
              <span class="muted-help"> This check needs the original file, so it cannot run on this result.</span>
            {/if}
          </p>
        {:else if catalogueCheckState === 'loading'}
          <div class="mt-3 flex items-center gap-2" aria-live="polite" aria-busy="true">
            <span
              class="w-3.5 h-3.5 border-2 border-lapis border-t-transparent rounded-full motion-safe:animate-spin flex-shrink-0"
              aria-hidden="true"
            ></span>
            <p class="text-xs text-flint-dark dark:text-flint-light">Checking your library…</p>
          </div>
        {:else if catalogueCheckState === 'error'}
          <p class="mt-3 text-xs text-cinnabar-dark dark:text-cinnabar-light" role="alert">
            {catalogueCheckError ?? 'The check could not complete. Please try again.'}
          </p>
        {:else if catalogueCheckState === 'done'}
          {#if catalogueMatches.length === 0}
            <p class="mt-3 text-xs text-flint-dark dark:text-flint-light" aria-live="polite">
              No near-duplicates in your library.
            </p>
          {:else}
            {@const visibleMatches = catalogueShowAll ? catalogueMatches : catalogueMatches.slice(0, 3)}
            <div class="mt-3" aria-live="polite">
              <p class="text-sm font-medium text-obsidian dark:text-quartz">
                Near-duplicate{catalogueMatches.length === 1 ? '' : 's'} in your library
              </p>
              <p class="text-xs text-flint-dark dark:text-flint-light mt-1 leading-relaxed max-w-prose">
                An image in your library is visually similar to this one. That does not show the image is genuine
                or where it came from.
              </p>
              <ul
                class="mt-3 space-y-2"
                aria-label="Near-duplicates in your library"
              >
                {#each visibleMatches as match (match.assetId)}
                  <li class="flex items-center justify-between gap-3 rounded-lg bg-gray-50 dark:bg-obsidian/40 border border-border-light dark:border-border-dark px-3 py-2.5">
                    <div class="min-w-0 flex-1">
                      <p
                        class="text-sm text-obsidian dark:text-quartz font-medium truncate"
                        title={match.filePath}
                      >
                        {match.fileName}
                      </p>
                      <div class="flex items-center gap-3 mt-0.5 flex-wrap">
                        <span class="text-xs text-flint-dark dark:text-flint-light tabular-nums">
                          {Math.round(match.similarity * 100)}% similar
                        </span>
                        <span class="text-[10px] px-1.5 py-px rounded-full font-medium
                          {match.matchBand === 'exact'
                            ? 'bg-malachite/15 text-malachite-dark dark:text-malachite-light border border-malachite/30'
                            : match.matchBand === 'likely'
                              ? 'bg-lapis/15 text-lapis dark:text-lapis-light border border-lapis/30'
                              : 'bg-amber/15 text-amber-dark dark:text-amber-light border border-amber/30'}">
                          {match.matchBand === 'exact' ? 'Exact' : match.matchBand === 'likely' ? 'Likely' : 'Near'}
                        </span>
                      </div>
                    </div>
                    <a
                      href="/protect"
                      class="flex-shrink-0 text-xs px-2.5 py-1.5 min-h-[36px] inline-flex items-center rounded border border-lapis/40 text-lapis dark:text-lapis-light
                             hover:bg-lapis/10 transition-colors
                             focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
                      aria-label="View {match.fileName} in Protect"
                    >
                      View in Protect
                    </a>
                  </li>
                {/each}
              </ul>
              {#if catalogueMatches.length > 3}
                <button
                  type="button"
                  onclick={() => { catalogueShowAll = !catalogueShowAll; }}
                  class="mt-2 text-xs text-lapis dark:text-lapis-light hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light rounded"
                  aria-expanded={catalogueShowAll}
                >
                  {catalogueShowAll
                    ? 'Show fewer'
                    : `Show ${catalogueMatches.length - 3} more`}
                </button>
              {/if}
            </div>
          {/if}
          <p class="mt-3 text-[11px] text-flint-dark dark:text-flint-light leading-relaxed max-w-prose border-t border-border-light dark:border-border-dark/60 pt-3">
            Matching tolerates re-encoding, resizing, and full-frame screenshots.
            It may not match heavy crops, rotations, or edited versions.
          </p>
        {/if}
      </div>
    </section>
    {/if}

    <!-- ── Reverse image search (B3, on-demand, non-scoring) ──────────
         Bring your own Google Cloud Vision key, Enhanced mode only, and a
         confirmation before every search. The component hides itself for
         URL verifies (no local file) and for the bundled practice images.
         Keyed on the file so results never sit under a different image. -->
    {#if !documentMode && result.contentType === 'image'}
      {#key filePath}
        <ReverseImageSearch {filePath} {sampleName} onSearched={() => noteOnlineLookup('reverse-image-search')} />
      {/key}
    {/if}

    <!-- ── Actions footer ──────────────────────────────────────────── -->
    <div class="flex items-center gap-3 flex-wrap bg-white dark:bg-graphite border border-border-light dark:border-border-dark rounded-xl px-5 py-4">
      <button
        class="flex items-center gap-2 px-4 py-2.5 min-h-[44px] bg-lapis text-white text-sm font-medium rounded-lg hover:bg-lapis-dark transition-colors disabled:opacity-50
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
        disabled={exportingReport}
        onclick={() => showReportModal = true}
        aria-label="Export report as PDF"
      >
        <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M14 2H6a2 2 0 00-2 2v16a2 2 0 002 2h12a2 2 0 002-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/>
        </svg>
        Export report
      </button>

      <button
        class="flex items-center gap-2 px-4 py-2.5 min-h-[44px] border border-border-light dark:border-border-dark text-obsidian dark:text-quartz text-sm font-medium rounded-lg hover:bg-white/5 transition-colors disabled:opacity-50
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
        disabled={exportingCase}
        onclick={handleExportCase}
      >
        <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M21 15v4a2 2 0 01-2 2H5a2 2 0 01-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>
        </svg>
        {exportingCase ? 'Exporting…' : 'Export case files (ZIP)'}
      </button>

      <button
        class="flex items-center gap-2 px-4 py-2.5 min-h-[44px] border border-border-light dark:border-border-dark text-obsidian dark:text-quartz text-sm font-medium rounded-lg hover:bg-white/5 transition-colors disabled:opacity-50
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
        disabled={exportingRecord}
        onclick={handleExportRecord}
        aria-describedby="v2-record-hint"
      >
        <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><polyline points="9 12 11 14 15 10"/>
        </svg>
        {exportingRecord ? 'Signing…' : 'Export signed record'}
      </button>

      <button
        class="flex items-center gap-2 px-4 py-2.5 min-h-[44px] border border-border-light dark:border-border-dark text-flint-dark dark:text-flint-light text-sm rounded-lg hover:text-obsidian dark:hover:text-quartz hover:bg-white/5 transition-colors
               focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-lapis-light"
        onclick={() => showFalsePositiveModal = true}
      >
        Report a wrong result
      </button>

      <!-- VER-062: the explanation used to sit only in a hover tooltip. -->
      <p id="v2-record-hint" class="basis-full text-xs muted-help">
        The signed record lists the checks that were run, and someone else can check it without Jura Trace.
      </p>

      {#if recordExportNote}
        <p
          class="basis-full text-xs break-words {recordExportNote.ok ? 'text-flint-dark dark:text-flint-light' : 'text-red-700 dark:text-red-300'}"
          role={recordExportNote.ok ? 'status' : 'alert'}
        >{recordExportNote.text}</p>
      {/if}

    </div>

    <!-- ── Methodology Panel ────────────────────────────────────────── -->
    <div class="mt-4">
      <MethodologyPanel {result} {sidecarHealth} {appVersion} />
    </div>

  {/if}<!-- end #if checked && result -->

</div>
