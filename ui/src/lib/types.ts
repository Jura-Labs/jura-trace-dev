// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Jura Trace TypeScript type definitions.
 * These mirror the Rust structs in src-tauri/src/lib.rs.
 * Field names are camelCase (Rust uses serde rename_all).
 */

/**
 * Structured error response from Tauri commands that use AppError.
 *
 * Commands migrated to AppError serialise their errors as:
 *   { "code": "Sidecar", "message": "Analysis service unavailable: ..." }
 *
 * Commands still using `map_err(|e| e.to_string())` return a plain string.
 * Use `parseAppError` in api.ts to handle both forms.
 */
export interface AppErrorResponse {
  code: 'Database' | 'FileSystem' | 'Sidecar' | 'Validation' | 'C2pa' | 'Internal' | 'Ris';
  message: string;
  /** Reverse image search only (`code: 'Ris'`): what went wrong. The UI
   *  writes its copy from this; `message` is for logs. */
  kind?: RisErrorKind;
  /** Reverse image search only, with `kind: 'cooldown'`. */
  retryAfterSeconds?: number;
}

// ── Reverse image search (B3, v1.3.0) ──────────────────────────────
// Bring your own Google Cloud Vision key, Enhanced mode only, confirmed
// before every search. See docs/release/b3-ris-plan-2026-12.md.

export type RisErrorKind =
  | 'not_enhanced'
  | 'consent_required'
  | 'no_key'
  | 'keystore_unavailable'
  | 'invalid_key_format'
  | 'cooldown'
  | 'daily_cap_reached'
  | 'image_too_large'
  | 'unsupported_format'
  | 'file_changed'
  | 'metadata_not_removed'
  | 'key_rejected'
  | 'not_authorised'
  | 'provider_quota'
  | 'network'
  | 'provider_error';

export type RisProvider = 'google_vision';

/** `ris_get_status`, `ris_set_key`, `ris_delete_key`. Never carries the key. */
export interface RisStatus {
  enhanced: boolean;
  keystoreAvailable: boolean;
  provider: RisProvider;
  configured: boolean;
  callsToday: number;
  /** Searches this calendar month; Google bills by month. */
  callsThisMonth: number;
  dailyCap: number;
  maxImageBytes: number;
}

/** `ris_preflight`: reads the file locally and sends nothing. */
export interface RisPreflight {
  imageSha256: string;
  sizeBytes: number;
  maxImageBytes: number;
  fileName: string;
}

export type RisMatchKind = 'full' | 'partial' | 'similar';

export interface RisMatch {
  domain: string;
  pageUrl: string;
  pageTitle: string | null;
  imageUrl: string | null;
  matchKind: RisMatchKind;
}

/** `ris_search`. No numeric score by design. */
export interface RisSearchResult {
  provider: RisProvider;
  imageSha256: string;
  searchedAt: string;
  total: number;
  fullCount: number;
  partialCount: number;
  similarCount: number;
  callsToday: number;
  dailyCap: number;
  matches: RisMatch[];
  /** Something was removed from the copy sent (false: the image had none). */
  metadataRemoved: boolean;
}

/**
 * Verify pipeline investigation modes:
 * - standard: EXIF + C2PA + ELA + deepfake ensemble (~15s) — default
 * - deep: Full pipeline including all detectors (~60s)
 *
 * Legacy values retained for backwards compatibility but no longer exposed
 * in the UI:
 * - archival — retired 2026-04-22, silently aliased to 'deep' by the Rust
 *   backend. The advertised differentiation (scanner-calibrated tolerances,
 *   uncapped video frames) was never implemented and the third button has
 *   been removed from the mode selector. localStorage migration in the
 *   verify page lands stale 'archival' selections on 'deep' on next mount.
 *   Re-introducing a true archival mode is tracked as a backlog item.
 * - quick / fast — older API contract, accepted by Rust, never UI-exposed.
 */
export type VerifyMode = 'standard' | 'deep' | 'archival';

/**
 * Licence tier for this installation.
 *
 * Values mirror the `LicenceTier` Rust enum with `serde(rename_all = "camelCase")`.
 * Internal geological codenames: Community=Flint, Professional=Stratum,
 * Enterprise=Bedrock.
 *
 * The `team` tier was retired on 2026-05-04; the Rust enum carries
 * `#[serde(alias = "team")]` on Professional so legacy configs roll up
 * cleanly. Frontend code should never produce or branch on `'team'`.
 *
 * v1.0 launches Community-only — the tier picker in Settings is hidden.
 * The value is locked to 'community' for v1.0 installs. The TIER_INFO
 * record + tier-change IPC are retained for the v1.1 Pro-tier unhide
 * (JTV-170 — re-add tier UI in Settings). v1.1+ tier enforcement will
 * use a signed JWT issued by the licence-key backend (JTV-172/173).
 */
export type LicenceTier = 'community' | 'professional' | 'enterprise';

/** Display metadata for a licence tier. */
export interface TierInfo {
  /** Internal tier value (matches the Rust enum variant, camelCase). */
  tier: LicenceTier;
  /** User-facing plain name. */
  name: string;
  /** Internal geological codename (used only in admin/pilot UI). */
  codename: string;
  /** Short description for the Settings panel. */
  description: string;
  /** Tailwind colour class for the badge background. */
  badgeClass: string;
  /** Tailwind text colour class for the badge. */
  badgeTextClass: string;
}

/** Asset record stored in the local database */
export interface Asset {
  assetId: string;
  filePath: string;
  fileName: string;
  contentType: ContentType;
  mimeType: string;
  fileSize: number;
  width?: number;
  height?: number;
  aiDescription?: string;
  aiTags?: string[];
  metadataJson?: string;
  c2paSigned: boolean;
  watermarked: boolean;
  /** Whether at least one perceptual fingerprint exists for this asset. */
  fingerprinted: boolean;
  createdAt: string;
  sha256Hash?: string;
}

/** Supported content types */
export type ContentType = 'image' | 'document' | 'video' | 'audio' | 'unknown';

/** Error Level Analysis result from the ML sidecar */
export interface ElaResult {
  /** Filesystem path to the decoded PNG, served via Tauri asset protocol. */
  elaImageUrl: string;
  maxDifference: number;
  meanDifference: number;
  score: number;
  suspicious: boolean;
}

/** Block-wise noise variance analysis result from the ML sidecar */
export interface NoiseResult {
  /** Filesystem path to the decoded PNG, served via Tauri asset protocol. */
  heatmapUrl: string;
  blockVariances: number[];
  globalVariance: number;
  anomalousBlocks: number;
  totalBlocks: number;
  score: number;
  suspicious: boolean;
}

/** A detected clone region bounding box */
export interface CloneRegion {
  x: number;
  y: number;
  width: number;
  height: number;
  area: number;
  pointCount: number;
}

/** Copy-move forgery detection result from the ML sidecar */
export interface CopyMoveResult {
  /** Filesystem path to the decoded PNG, served via Tauri asset protocol. */
  visualisationUrl: string;
  cloneRegions: CloneRegion[];
  matchedPairs: number;
  score: number;
  suspicious: boolean;
}

/** A single signal from the deepfake detection ensemble */
export interface DeepfakeSignal {
  name: string;
  description: string;
  weight: number;
  triggered: boolean;
}

/** An invisible watermark detected in an image (e.g. Stable Diffusion, SDXL) */
export interface WatermarkDetection {
  watermarkType: string;
  detected: boolean;
  confidence: number;
  details: string;
}

/** Three-way verdict from deepfake detection */
export type VerdictLevel = 'authentic' | 'inconclusive' | 'synthetic';

/** Decision boundaries that govern an AI-detection verdict.
    Emitted by the sidecar on every detector response so the UI can
    display live values rather than hardcoding the boundary.  Field
    naming chosen for cross-examination defensibility — see the
    Pydantic class in `sidecar/app/models/schemas.py`. */
export interface VerdictThresholds {
  /** Scores at or above this value are classified `synthetic`. */
  syntheticMin: number;
  /** Scores at or below this value are classified `authentic`. */
  authenticMax: number;
  /** Detector + version label, e.g. `"gbm-v4"` or `"univfd-probe-v9"`. */
  modelVersion: string;
  /** Plain-English description of how the boundaries were derived,
      for citation in methodology statements. */
  thresholdBasis: string;
}

/** Deepfake / AI-generated image detection result from the ML sidecar */
export interface DeepfakeResult {
  score: number;
  suspicious: boolean;
  confidence: string;
  verdictLevel?: VerdictLevel;
  signals: DeepfakeSignal[];
  /** Filesystem path to the decoded PNG, served via Tauri asset protocol. */
  heatmapUrl: string;
  summary: string;
  watermarks?: WatermarkDetection[];
  classifierScore?: number | null;
  classifierAvailable?: boolean;
  verdictThresholds?: VerdictThresholds | null;
}

/** NPR (Neighbouring Pixel Relationships) analysis result */
export interface NprResult {
  score: number;
  suspicious: boolean;
  hvCorrelation: number;
  diffVarianceRatio: number;
  hfEnergyRatio: number;
  /** Filesystem path to the decoded PNG, served via Tauri asset protocol. */
  heatmapUrl: string;
  summary: string;
}

/** JPEG ghost detection result for splice/composite forgery analysis */
export interface JpegGhostResult {
  score: number;
  suspicious: boolean;
  ghostQuality: number;
  qualityVariance: number;
  deviatingBlocks: number;
  totalBlocks: number;
  /** Filesystem path to the decoded PNG, served via Tauri asset protocol. */
  heatmapUrl: string;
  summary: string;
}

// ── Region-based Forensic Detectors ───────────────────────────────

/** A single region analysed by the segmented ELA detector */
export interface ElaRegion {
  x: number;
  y: number;
  width: number;
  height: number;
  elaScore: number;
  anomalous: boolean;
}

/** Segmented (region-aware) Error Level Analysis result */
export interface SegmentedElaResult {
  /** Filesystem path to the decoded PNG, or null when absent. */
  heatmapUrl: string | null;
  regions: ElaRegion[];
  anomalousRegions: number;
  totalRegions: number;
  interRegionVariance: number;
  score: number;
  suspicious: boolean;
  summary: string;
}

/** A single region analysed by the shadow consistency detector */
export interface ShadowRegion {
  x: number;
  y: number;
  width: number;
  height: number;
  area: number;
  gradientAngleMean: number;
  deviationFromGlobal: number;
  inconsistent: boolean;
}

/** Shadow direction consistency analysis result */
export interface ShadowConsistencyResult {
  /** Filesystem path to the decoded PNG, or null when absent. */
  heatmapUrl: string | null;
  globalLightDirection: number;
  regions: ShadowRegion[];
  inconsistentRegions: number;
  totalRegions: number;
  score: number;
  suspicious: boolean;
  summary: string;
}

/** A single region analysed by the colour temperature detector */
export interface ColourTempRegion {
  x: number;
  y: number;
  width: number;
  height: number;
  meanA: number;
  meanB: number;
  deviationFromGlobal: number;
  anomalous: boolean;
}

/** Colour temperature consistency analysis result */
export interface ColourTemperatureResult {
  /** Filesystem path to the decoded PNG, or null when absent. */
  heatmapUrl: string | null;
  regions: ColourTempRegion[];
  anomalousRegions: number;
  totalRegions: number;
  globalMeanA: number;
  globalMeanB: number;
  score: number;
  suspicious: boolean;
  summary: string;
}

/** A candidate splice boundary detected at a grid junction */
export interface SpliceBoundary {
  x: number;
  y: number;
  width: number;
  height: number;
  jpegGridAligned: boolean;
  noiseAsymmetric: boolean;
  featheringDetected: boolean;
  signalsTriggered: number;
  confidence: number;
}

/** Splice boundary detection result */
export interface SpliceBoundaryResult {
  /** Filesystem path to the decoded PNG, or null when absent. */
  heatmapUrl: string | null;
  boundaries: SpliceBoundary[];
  suspiciousBoundaries: number;
  totalBoundariesChecked: number;
  score: number;
  suspicious: boolean;
  summary: string;
}

/** ML sidecar capability flags */
export interface SidecarCapabilities {
  ela: boolean;
  noise: boolean;
  copyMove: boolean;
  deepfake: boolean;
  jpegGhost: boolean;
  npr: boolean;
  watermark: boolean;
  clipDetect: boolean;
  videoMetadata: boolean;
  audioMetadata: boolean;
  videoFrames: boolean;
  videoDeepfake: boolean;
  transcription: boolean;
}

/** ML sidecar health response */
export interface SidecarHealth {
  status: string;
  version: string;
  service: string;
  capabilities: SidecarCapabilities;
}

/**
 * JTV-184 Phase 1 — sidecar startup lifecycle state surfaced to the
 * Settings page so users on a clean install see "Connecting…" instead of
 * "Offline" during the PyInstaller cold-extract window.
 *
 * - `notPresent` — dev build (debug_assertions) or spawn_sidecar returned
 *   None. The Settings page should render this with copy that explains
 *   the dev-mode manual-uvicorn path rather than implying a hung startup.
 * - `connecting` — background readiness probe is in flight. Settings
 *   should render an elapsed-time counter with explanatory copy
 *   ("Connecting (this can take ~1–2 minutes on the first launch after
 *   install while the analysis engine extracts).").
 * - `ready` — `/health/ready` returned 200. Sidecar is reachable.
 */
export type SidecarStartupStatus = 'notPresent' | 'connecting' | 'ready';

/**
 * JTV-184 Phase 1 — snapshot returned by the `get_sidecar_startup_status`
 * Tauri command. The elapsed-seconds counter lets the Settings page render
 * "Connecting (32s elapsed)" without the frontend having to track the
 * start time itself.
 */
export interface SidecarStartupSnapshot {
  status: SidecarStartupStatus;
  /** Seconds since the background probe started. 0 until the probe begins
      (approximately app startup) and remains monotonically increasing
      thereafter — does not reset on power-saver respawns. */
  elapsedSecs: number;
}

/** CLIP-based AI classification result from the ML sidecar */
export interface ClipDetectionResult {
  score: number;
  verdictLevel: VerdictLevel;
  confidence: string;
  classProbs: Record<string, number>;
  summary: string;
  /** Trained UnivFD logistic-regression probe score on CLIP ViT-B/32
      embeddings (AUC 0.9929 on a test split that overlaps training).  When present, this is the load-bearing
      signal driving `score`; the zero-shot `classProbs` become
      auxiliary text-similarity scores that are not arithmetically
      related to the probe score. */
  univfdScore?: number | null;
  /** True when the UnivFD probe ran successfully and `score` reflects
      its output rather than zero-shot text similarity. */
  univfdAvailable?: boolean;
  /** Decision boundaries used to classify this result.  Keep in mind
      that CLIP/UnivFD probe boundaries differ from GBM (see
      `modelVersion` and `thresholdBasis`); the two are validated on
      different corpora and should not be conflated. */
  verdictThresholds?: VerdictThresholds | null;
}

/** Solar position calculation result from the NOAA algorithm. */
export interface SolarPosition {
  azimuth: number;
  elevation: number;
  solarNoonUtc: number;
  dayLengthHours: number;
}

/** Noise pattern visualisation result. */
export interface NoiseVisualisationResult {
  noiseResidualBase64: string;
  varianceHeatmapBase64: string;
  noiseStd: number;
  noiseMean: number;
}

/** CLAHE enhancement result. */
export interface ClaheResult {
  enhancedImageBase64: string;
  clipLimit: number;
}

/** Frequency domain visualisation result. */
export interface FrequencyVisualisationResult {
  fftMagnitudeBase64: string;
  dctHeatmapBase64: string;
  hasJpegGrid: boolean;
  dominantFrequency: number;
}

/** JPEG quantisation grid visualisation result. */
export interface JpegGridResult {
  gridArtefactBase64: string;
  qTable: number[][] | null;
  gridConsistency: number;
}

/** Input quality assessment — identifies conditions that degrade detector reliability. */
export interface InputQualityAssessment {
  /**
   * A bytes-per-pixel band (20 to 95), not a JPEG quality: it calls a
   * normal quality 70 to 80 shared copy 35. Still used for the JPEG ghost
   * weight, so it stays until the blend replay; not shown since v1.3.0 (A6).
   * The file's real quality comes from `imageMetadata.jpegQuantTables`.
   * null for non-JPEG.
   */
  jpegQualityEstimate?: number | null;
  /**
   * The JPEG's quality from its own quantisation table (v1.3.0 A6), read
   * whether or not the file has EXIF. Display only. Absent on older results.
   */
  jpegTableQuality?: number | null;
  /** Resolution category: "high", "medium", "low", "thumbnail", "n/a". */
  resolutionCategory: string;
  /** Image width in pixels. */
  width?: number | null;
  /** Image height in pixels. */
  height?: number | null;
  /** Whether the image appears to be a screenshot. */
  isScreenshotLikely: boolean;
  /** Whether the file is JPEG format. */
  isJpeg: boolean;
  /** Whether EXIF GPS coordinates are present. */
  hasGps: boolean;
  /** Whether EXIF timestamp is present. */
  hasTimestamp: boolean;
  /**
   * Whether the file uses a modern lossy codec (AVIF or WebP) that destroys
   * JPEG-specific compression artefacts relied upon by ELA, noise analysis,
   * copy-move detection, and JPEG ghost. Both formats also aggressively strip
   * metadata in typical web delivery pipelines.
   */
  isModernLossyCodec: boolean;
  /**
   * Whether the file contains no EXIF data AND no XMP data.
   * A strong indicator of metadata stripping via social media, CDN processing,
   * or format conversion (e.g. AVIF downloaded from the web). When true, all
   * provenance-based checks (camera identification, timestamp verification,
   * AI-provenance declaration) are unavailable.
   */
  metadataCompletelyAbsent: boolean;
  /** Detector names with reduced reliability for this input. */
  degradedDetectors: string[];
}

/**
 * Semantic content-type classification from the ML sidecar.
 *
 * When `aiDetectionSuitable` is `false`, the deepfake and CLIP scores have been
 * neutralised in trust scoring — consumers should surface a notice to the user
 * explaining why AI-detection results are not shown.
 */
export interface ContentTypeResult {
  /** Semantic category returned by the sidecar classifier. */
  category: 'photograph' | 'screenshot' | 'document' | 'artwork' | 'unknown';
  /** Classifier confidence in [0.0, 1.0]. */
  confidence: number;
  /**
   * `false` when AI-detection models (deepfake GBM + CLIP probe) are not
   * reliable for this content type. The Rust pipeline neutralises those
   * signals to 0.5 (neutral) when this flag is false.
   */
  aiDetectionSuitable: boolean;
  /** Raw classification signals returned by the sidecar (passthrough dict). */
  signals: Record<string, unknown>;
  /** Human-readable reasoning string from the classifier. */
  reasoning: string;
}

/** Trust band, computed in Rust (`src-tauri/src/verify/verdict.rs`). */
export type VerdictBand = 'trusted' | 'uncertain' | 'untrusted' | 'inconclusive';

/** Why the band is not simply the score's own band. */
export type VerdictCeiling =
  | 'insufficientSignal'
  | 'noPositiveAuthenticitySignal'
  | 'credentialRejected'
  /** A check did not finish, so High Trust is held at Uncertain (9 Dec 2026). */
  | 'checksDidNotFinish'
  | 'credentialPartlyUnsigned'
  | 'deepfakeInconclusive'
  | 'deepfakeSynthetic'
  /** A PDF: the band comes from Content Credentials only; show no score. */
  | 'documentMode'
  /** Video or audio (v1.3.0): Content Credentials read only, same band rule
   *  as a PDF; show no score. */
  | 'credentialsOnly';

/** The `verdict` block on a verification result (v1.2.0). */
export interface Verdict {
  band: VerdictBand;
  /** The same number as `overallTrust`. */
  score: number;
  ceilingApplied: VerdictCeiling | null;
  bandBoundaries: { trusted: number; uncertain: number };
}

/** Verification result from the VERIFY pipeline */
export interface VerificationResult {
  /** Trust band with any cap applied. Absent on results saved before v1.2.0. */
  verdict?: Verdict | null;
  /** Size of the checked file in bytes. Absent on older saved results. */
  fileSizeBytes?: number;
  /** Investigation mode used: 'standard' | 'deep' | 'archival' */
  mode?: string;
  /** SHA-256 hash of the input file, if computed by the backend. */
  inputSha256?: string;
  sourceType: string;
  contentType: string;
  elaScore?: number;
  noiseScore?: number;
  copyMoveScore?: number;
  deepfakeScore?: number;
  c2paValid?: boolean;
  metadataFlags: string[];
  claimVerdict?: string | null;
  overallTrust: number;
  exifAnalysis?: ExifAnalysis;
  /** Raw EXIF/image metadata fields (Make, Model, DateTime, GPS, etc.). */
  imageMetadata?: ImageMetadata;
  c2paManifest?: ManifestInfo;
  c2paChain?: ManifestChain;
  elaResult?: ElaResult;
  noiseResult?: NoiseResult;
  copyMoveResult?: CopyMoveResult;
  deepfakeResult?: DeepfakeResult;
  nprResult?: NprResult;
  jpegGhostResult?: JpegGhostResult;
  clipResult?: ClipDetectionResult;
  segmentedElaResult?: SegmentedElaResult | null;
  shadowConsistencyResult?: ShadowConsistencyResult | null;
  colourTemperatureResult?: ColourTemperatureResult | null;
  spliceBoundaryResult?: SpliceBoundaryResult | null;
  aiGenerator?: string;
  /** TrustMark-Q watermark check (B1 phase 4b). Absent in quick mode. */
  watermarkCheck?: WatermarkCheck | null;
  videoDeepfakeResult?: VideoDeepfakeResult | null;
  transcriptionResult?: TranscriptionResult | null;
  /** EXIF thumbnail vs main image consistency check (images only). */
  thumbnailCheck?: ThumbnailCheck | null;
  /**
   * 8×8 block DCT coefficient map analysis result.
   * Only populated in deep mode when the sidecar is available.
   * Only present for image content.
   */
  dctAnalysisResult?: DctAnalysisResult | null;
  /**
   * 2D Fourier periodic pattern detection result.
   * Only populated in deep mode when the sidecar is available.
   * Only present for image content.
   */
  fourierAnalysisResult?: FourierAnalysisResult | null;
  /** Methodology metadata for reproducibility (pipeline version, sidecar version, classifier hash).
   *  New consumers should prefer {@link provenance} below — same data, spec-aligned field names. */
  methodology?: MethodologyRecord | null;
  /** JTV-181 spec-aligned provenance block — public API contract from v1.0.
   *  Same source data as {@link methodology} above, with field names that match
   *  the v1.0.1 `jura` CLI contract (engineVersion / sidecarVersion / modelHashes
   *  / verificationMode / timestampUtc). See an internal decision note. */
  provenance?: Provenance | null;
  /** Input quality assessment — conditions that degrade detector reliability. */
  inputQuality?: InputQualityAssessment | null;
  /**
   * Semantic content-type classification from the sidecar.
   * Present for image content when the sidecar is available.
   * When `aiDetectionSuitable` is `false`, the deepfake and CLIP contributions
   * have been neutralised in trust scoring.
   */
  contentTypeResult?: ContentTypeResult | null;
  /**
   * Stable string identifiers for every detector that actually produced a
   * result for this verification. Added in Sprint 28 (S28-FU1) alongside the
   * schema v6 `detectors_run` DB column. Consumers (PDF renderer, Expert
   * View badges) use this as an authoritative list of what ran, so missing
   * entries can be labelled "not run in this analysis" instead of silently
   * dropped.
   *
   * Vocabulary (must match `src-tauri/src/lib.rs` `detectors_run_list`):
   * `exif_anomaly`, `c2pa`, `ela`, `noise`, `copy_move`, `deepfake`,
   * `jpeg_ghost`, `segmented_ela`, `colour_temperature`, `clip`,
   * `watermark`, `video_deepfake`, `transcription`, and on-demand entries
   * `npr`, `shadow_consistency`, `splice_boundary` when triggered.
   *
   * Optional for backwards compatibility with old DB rows that predate
   * the schema v6 migration — when absent, consumers should fall back to
   * inferring detector presence from individual `*Result` field population.
   */
  detectorsRun?: string[];
  /**
   * Detectors that were asked for but errored or timed out (v1.3.0 A5).
   * The score and band were computed without them. Absent on results from
   * before v1.3.0.
   */
  failedDetectors?: string[];
  /**
   * Caps that set the trust score, each with the value it was held to
   * (v1.3.0 A5). Empty when no cap changed the score; absent on results
   * from before v1.3.0.
   */
  scoreCaps?: import('./resultWording').ScoreCap[];
  /**
   * Filename provenance heuristics. Populated for all content types.
   * Signals: camera naming convention, screenshot, AI generator, web download,
   * edited file copy, or unknown.
   */
  filenameAnalysis?: FilenameAnalysis | null;
  /**
   * PDF internal provenance signals (producer, creator, incremental saves,
   * digital signatures, redactions, PDF/A compliance). Only present for PDF
   * documents.
   */
  pdfProvenance?: PdfProvenance | null;
  /**
   * AI labels the file carries about itself (v1.3.1): the Chinese AI content
   * label (GB 45438-2025) and the IPTC 2025.1 AI fields. Image files only.
   * Absent when none was found. A missing key can also mean the file was not
   * read for labels (over the import limit, work limit used up, or the file
   * changed during the check), and older saved results never had it. Reports
   * only: it never changes the score or the band. Codes are masked by the
   * engine, so no field here holds a raw provider code.
   */
  declaredAiLabels?: DeclaredAiLabels | null;
  /**
   * Why the Content Credentials could not be read, in plain English, ready
   * to show: a damaged PDF or store (B5, A2), a check that could not run,
   * or what happened to credentials kept online (C3). Absent when they
   * were read or the file has none (`c2paManifest` says which).
   */
  c2paReadError?: string | null;
  /**
   * The address a file points to for Content Credentials kept online
   * (v1.3.0 A2). Fetched in Enhanced mode only (C3); reported in
   * `credentials`, not scored.
   */
  c2paRemoteManifestUrl?: string | null;
  /**
   * Set when the analysis engine did not answer, so none of its checks,
   * the AI checks included, ran (v1.3.0 A13). Plain English, ready to show.
   */
  analysisEngineNote?: string | null;
  /** One summary of the Content Credentials (v1.3.0 C1). Absent on older results. */
  credentials?: CredentialsSummary | null;
  /**
   * Withdrawn in v1.3.0 (A6): always null in new results and not shown.
   */
  platformFingerprintResult?: PlatformFingerprintResult | null;
  // ENF analysis + audio deepfake fields removed from VerificationResult on
  // 2026-04-25 — the verify pipeline never invoked these detectors so the
  // fields were always null.  Shipping null fields to a UI that displays
  // them creates a "tested and clean" disclosure problem.  The Python
  // services (sidecar/app/services/enf_analysis.py, audio_deepfake.py) and
  // the Rust client method (sidecar.rs::detect_audio_deepfake) are
  // preserved for the May Week 1 wire-up — see Plane JTV-85.
}

/** Methodology metadata captured at verification time for reproducibility.
 *
 * **NOTE:** New consumers should prefer {@link Provenance} (the `provenance`
 * field on {@link VerificationResult}). This `MethodologyRecord` is retained
 * for backward compatibility with the existing PDF / ZIP exporters. Both
 * blocks are populated from the same source data; field naming differs.
 */
export interface MethodologyRecord {
  /** Jura Trace application version (e.g. "0.9.0"). */
  pipelineVersion: string;
  /** Python ML sidecar version (e.g. "0.9.0"), if available. */
  sidecarVersion?: string | null;
  /** SHA-256 hex digest of the GBM classifier model file, if present. */
  classifierModelHash?: string | null;
  /**
   * SHA-256 hex digest of the UnivFD CLIP probe (`models/univfd_probe.joblib`),
   * if present. Added in JTV-181 (v1.0 CLI groundwork) so the v1.0.1 `jura` CLI
   * and external reproducibility tooling can pin the exact CLIP ensemble used
   * to produce a verification result. `null` when the optional CLIP detector
   * is not installed.
   */
  univfdProbeModelHash?: string | null;
  /** Investigation mode used (quick, standard, deep, archival). */
  analysisMode: string;
  /** ISO 8601 timestamp when the analysis was performed. */
  analysedAt: string;
}

/**
 * JTV-181 — public provenance contract for the v1.0 `/api/v1/verify` response.
 *
 * Mirrors the Rust `Provenance` struct in `src-tauri/src/lib.rs`. From v1.0
 * onwards the `provenance` block on {@link VerificationResult} is a public API
 * contract: no breaking changes between minor versions. The v1.0.1 `jura` CLI
 * (JTV-182) reads this block to write per-verification reproducibility records
 * into case files.
 *
 * Field names match the spec in an internal decision note. The legacy
 * {@link MethodologyRecord} is retained for backward compatibility with the
 * existing PDF / ZIP exporters that read `methodology.pipelineVersion` etc.
 */
export interface Provenance {
  /** Jura Trace desktop application version (e.g. "0.9.0"). */
  engineVersion: string;
  /** Python ML sidecar version (e.g. "0.9.0"), or null when the sidecar was
   *  unavailable at verify time. */
  sidecarVersion?: string | null;
  /** SHA-256 hashes of the loaded ML model files. A null hash means the
   *  corresponding model was not present at verify time. */
  modelHashes: ProvenanceModelHashes;
  /** Investigation mode used for this run (`"quick"`, `"standard"`, `"deep"`).
   *  The legacy `"archival"` is normalised to `"deep"` upstream. */
  verificationMode: string;
  /** RFC 3339 / ISO 8601 UTC timestamp when verification completed. */
  timestampUtc: string;
  /** Date (YYYY-MM-DD) the C2PA trust lists in this build were fetched
   *  (v1.3.0 A2). Absent on results from earlier versions. */
  trustListFetched?: string;
}

/** SHA-256 hashes of the ML model files loaded at verify time. Exposed as a
 *  nested block so future model additions extend the surface without breaking
 *  the top-level {@link Provenance} shape. */
export interface ProvenanceModelHashes {
  /** SHA-256 hex digest of the GBM deepfake-classifier joblib, or null when
   *  the model is not loaded. */
  deepfakeClassifier?: string | null;
  /** SHA-256 hex digest of the UnivFD CLIP-LogReg probe joblib
   *  (`models/univfd_probe.joblib`), or null when the optional CLIP detector
   *  is not installed. */
  univfdProbe?: string | null;
}

/**
 * Filename provenance heuristics result.
 * Mirrors `filename_analysis::FilenameAnalysis` in the Rust backend.
 */
export interface FilenameAnalysis {
  /**
   * Provenance category:
   * `"camera"` | `"screenshot"` | `"ai_generated"` (an AI tool named in the
   * file name) | `"random_name"` (UUID or hash, since v1.3.0) |
   * `"web_download"` | `"edited"` | `"unknown"`
   */
  pattern: string;
  /** Confidence in the classification (0.0-1.0). */
  confidence: number;
  /** Human-readable description of the matched pattern. */
  matchedPattern?: string | null;
  /** Short summary for the UI provenance panel. */
  summary: string;
}

/**
 * JPEG quantisation tables extracted from DQT markers.
 * Mirrors `metadata::JpegQuantTables` in the Rust backend.
 * Only present for JPEG files.
 */
export interface JpegQuantTables {
  /** 64-value luminance Q-table, in the zigzag order the file stores it. */
  luminance?: number[] | null;
  /** 64-value chrominance Q-table, zigzag order. */
  chrominance?: number[] | null;
  /**
   * Estimated libjpeg-equivalent quality (1-100). Correct from v1.3.0;
   * older results carry about 100 minus the quality, so the UI works it
   * out from `luminance` instead (`jpegQualityFromTable`).
   */
  estimatedQuality?: number | null;
  /** Always null since v1.3.0 (A6): the encoder labels were withdrawn. */
  knownSource?: string | null;
}

/**
 * Social media / platform processing fingerprint result.
 * Mirrors `platform_fingerprint::PlatformFingerprintResult` in the Rust backend.
 * Withdrawn in v1.3.0 (provenance review A6): always null in new results and
 * not shown for older ones, until it is rebuilt from real app output.
 */
export interface PlatformFingerprintResult {
  /** Whether a known platform processing signature was detected. */
  detected: boolean;
  /** Name of the detected platform (e.g. "WhatsApp", "Twitter/X", "Facebook"). */
  platform?: string | null;
  /** Confidence in the platform identification (0.0–1.0). */
  confidence?: number | null;
  /** All candidate platforms with confidences, ordered by confidence descending. */
  allCandidates?: Array<{ platform: string; confidence: number }> | null;
  /** Maximum dimension of the image in pixels (largest of width/height). */
  maxDimension?: number | null;
  /** Estimated JPEG quality factor from quantisation tables (1–100). */
  estimatedQuality?: number | null;
  /** Whether any EXIF data is present. */
  hasExif?: boolean | null;
  /** Human-readable provenance summary. */
  summary: string;
}

// EnfAnalysisResult interface removed 2026-04-25 alongside the verify-result
// field — see comment above the field-removal site.  Restore both when JTV-85
// wires the audio detection pipeline.

/**
 * PDF internal provenance signals.
 * Mirrors `pdf_provenance::PdfProvenance` in the Rust backend.
 * Only present for PDF documents.
 */
export interface PdfProvenance {
  /** Producing software (e.g. "Adobe PDF Library 15.0"). */
  producer?: string | null;
  /** Originating application (e.g. "Microsoft Word 2019"). */
  creator?: string | null;
  /** PDF creation date (raw string from Info dictionary). */
  creationDate?: string | null;
  /** Last modification date (raw string). */
  modDate?: string | null;
  /** Number of pages. */
  pageCount: number;
  /** Whether the file contains a digital signature. */
  hasDigitalSignature: boolean;
  /**
   * The end of the file holds more than one cross-reference section. Not a
   * sign of editing: Office writes two in a single save. A neutral note.
   */
  hasIncrementalSaves: boolean;
  /** Whether the file contains redaction annotations. */
  hasRedactionAnnotations: boolean;
  /** PDF version string (e.g. "1.7", "2.0"). */
  pdfVersion: string;
  /** Whether PDF/A archival compliance is declared. */
  isPdfA: boolean;
  /** Number of embedded font names. */
  embeddedFontCount: number;
  /** Human-readable provenance summary. */
  summary: string;
  /** Info dictionary Title. */
  title?: string | null;
  /** Info dictionary Author. Personal data: shown on the result screen only. */
  author?: string | null;
  /** What the PDF's XMP record states. Absent when there is none. */
  xmp?: PdfXmp | null;
  /** Redaction marks not yet applied. Counting stops at a cap. */
  redactionMarkCount?: number;
  redactionMarksCapped?: boolean;
  /** Filled signatures and what each covers. Nothing is checked cryptographically. */
  signatures?: PdfSignature[];
  signaturesCapped?: boolean;
  /** Signature boxes with no signature in them. */
  emptySignatureFields?: number;
}

/** What a PDF's XMP record states (display only). */
export interface PdfXmp {
  creatorTool?: string | null;
  producer?: string | null;
  createDate?: string | null;
  modifyDate?: string | null;
  metadataDate?: string | null;
  documentId?: string | null;
  instanceId?: string | null;
  title?: string | null;
  /** Personal data: shown on the result screen only. */
  author?: string | null;
  history?: { action: string; softwareAgent: string; when?: string | null; parameters?: string | null }[];
  historyCapped?: boolean;
}

/** One filled PDF signature and the bytes it covers (display only). */
export interface PdfSignature {
  isTimeStamp: boolean;
  /** As the file states. A person's name: shown on the result screen only. */
  signerName?: string | null;
  signingTime?: string | null;
  /** Null or absent when the byte range could not be read. */
  coveredUpTo?: number | null;
  fileLen: number;
  coversWholeFile: boolean;
  laterSaves: number;
  laterSavesCapped?: boolean;
}

/** EXIF thumbnail vs main image consistency check. */
export interface ThumbnailCheck {
  hasThumbnail: boolean;
  /** Width of the embedded EXIF thumbnail in pixels. */
  thumbnailWidth?: number | null;
  /** Height of the embedded EXIF thumbnail in pixels. */
  thumbnailHeight?: number | null;
  hammingDistance?: number | null;
  /**
   * Normalised mean squared error between thumbnail pixels and the
   * corresponding region of the full image, in [0, 1].
   * Values above ~0.02 suggest post-capture modification.
   */
  differenceScore?: number | null;
  mismatch: boolean;
  /** Human-readable summary of the consistency check result. */
  summary: string;
  /**
   * The outcome (v1.3.0). `matches` and `differs` mean a comparison ran.
   * Absent on results made before v1.3.0.
   */
  status?: 'matches' | 'differs' | 'notCompared';
  /** Why no comparison ran. Absent when one did. */
  reason?: 'noPreview' | 'fileTypeHasNone' | 'previewUnreadable' | 'imageUnreadable' | 'aspectMismatch' | null;
}

/** 8×8 block DCT coefficient map analysis result. */
export interface DctAnalysisResult {
  /** Filesystem path to the decoded PNG, served via Tauri asset protocol. */
  heatmapUrl: string;
  /** Standard deviation of the DC (mean brightness) coefficient across blocks. */
  dcStd: number;
  /** Mean AC energy across all blocks. */
  acMean: number;
  /** Standard deviation of AC energy across all blocks. */
  acStd: number;
  /**
   * AC energy coefficient of variation (acStd / acMean).
   * Values above ~0.5 indicate mixed compression levels (splice indicator).
   */
  acCoefficientOfVariation: number;
  suspicious: boolean;
  /** Normalised score in [0, 1]. */
  score: number;
  summary: string;
}

/** 2D Fourier periodic pattern detection result. */
export interface FourierAnalysisResult {
  /** Filesystem path to the decoded PNG, served via Tauri asset protocol. */
  spectrumUrl: string;
  /** Number of discrete spectral peaks above the 3-sigma detection threshold. */
  peakCount: number;
  suspicious: boolean;
  /** Normalised score in [0, 1] (peakCount / 100, capped at 1). */
  score: number;
  summary: string;
}

/** Severity level for an EXIF anomaly finding */
export type Severity = 'info' | 'low' | 'medium' | 'high' | 'critical';

/** A single anomaly finding from EXIF analysis */
export interface AnomalyFinding {
  checkId: string;
  title: string;
  description: string;
  severity: Severity;
  category: string;
}

/** Complete EXIF anomaly analysis result */
export interface ExifAnalysis {
  findings: AnomalyFinding[];
  trustScore: number;
  fieldsPopulated: number;
  fieldsTotal: number;
  hasExif: boolean;
  /** GPS latitude in decimal degrees (added by Rust backend; optional pending backend update). */
  gpsLatitude?: number;
  /** GPS longitude in decimal degrees (added by Rust backend; optional pending backend update). */
  gpsLongitude?: number;
  /**
   * MakerNote-derived camera authenticity confidence (0.0–1.0). Added in
   * Sprint 29 (Track 1). A value > 0.5 means the file carries a
   * vendor-recognised camera MakerNote — vendor-proprietary binary blobs
   * that AI image generators virtually never synthesise. Used as a
   * positive authenticity signal that suppresses the final deepfake score
   * proportionally to mitigate false positives on computational
   * photography output. 0.0 means no MakerNote, no signal either way.
   *
   * Field name on the Rust side: `camera_authenticity_bonus` on
   * `ExifAnalysis` in `src-tauri/src/exif_anomaly.rs`, serialised via
   * serde camelCase rename (see `camera_authenticity_bonus_serializes_camelcase`
   * test at line 900 of that file).
   */
  cameraAuthenticityBonus?: number;
  /**
   * True when the EXIF `Make` string matches a vendor in the backend's
   * `KNOWN_CAMERA_VENDORS` list (case-insensitive substring). Independent
   * of MakerNote presence — handles the common case of old phone photos
   * whose MakerNote was stripped during sharing but whose camera Make is
   * still intact. Used by `hasPositiveAuthenticitySignal` on the verify
   * page as a softer positive-authenticity signal when combined with a
   * non-empty Model, the exposure record a camera writes (since v1.3.0)
   * and no high-severity EXIF anomaly findings.
   *
   * Field name on the Rust side: `is_known_camera_make` on `ExifAnalysis`
   * in `src-tauri/src/exif_anomaly.rs`, serialised via serde camelCase.
   * Added 2026-05-22 after a user-reported false-positive cap on a 2015
   * Samsung Galaxy S5 photo.
   */
  isKnownCameraMake?: boolean;
}

/** Severity display configuration */
export const SEVERITY_CONFIG: Record<Severity, { label: string; textClass: string; bgClass: string }> = {
  info: { label: 'Info', textClass: 'text-flint-dark dark:text-flint-light', bgClass: 'bg-graphite' },
  low: { label: 'Low', textClass: 'text-lapis', bgClass: 'bg-lapis/10' },
  medium: { label: 'Medium', textClass: 'text-amber-dark dark:text-amber-light', bgClass: 'bg-amber/10' },
  high: { label: 'High', textClass: 'text-cinnabar-dark dark:text-cinnabar-light', bgClass: 'bg-cinnabar/10' },
  critical: { label: 'Critical', textClass: 'text-cinnabar-dark dark:text-cinnabar-light', bgClass: 'bg-cinnabar/20' },
};

/** Application statistics for the dashboard */
export interface AppStats {
  totalAssets: number;
  totalFingerprints: number;
  totalVerifications: number;
  c2paSignedCount: number;
}

/** A single edit event from the XMP edit-history stack (xmpMM:History). */
export interface XmpHistoryEvent {
  /** The action performed: "created", "saved", "converted", etc. */
  action: string;
  /** The software agent (e.g. "Adobe Photoshop 25.0 (Macintosh)"). */
  softwareAgent: string;
  /** ISO 8601 timestamp of the action, if present. */
  when?: string | null;
  /** Additional parameters (e.g. "converted from image/jpeg to image/jpeg"). */
  parameters?: string | null;
}

/** Parsed XMP metadata from an image */
export interface XmpMetadata {
  digitalSourceType?: string | null;
  creatorTool?: string | null;
  credit?: string | null;
  creator?: string | null;
  /** Parsed xmpMM:History edit-history stack. */
  history: XmpHistoryEvent[];
}

/** Parsed EXIF metadata from an image */
export interface ImageMetadata {
  cameraMake?: string;
  cameraModel?: string;
  software?: string;
  datetimeOriginal?: string;
  datetimeModified?: string;
  exifWidth?: number;
  exifHeight?: number;
  colorSpace?: string;
  gpsLatitude?: number;
  gpsLongitude?: number;
  iso?: number;
  focalLength?: string;
  exposureTime?: string;
  fNumber?: string;
  copyright?: string;
  artist?: string;
  description?: string;
  orientation?: number;
  /** Parsed XMP metadata including edit-history stack. */
  xmp?: XmpMetadata;
  /**
   * ICC colour profile description extracted from the embedded ICC profile
   * (e.g. "sRGB IEC61966-2.1", "Display P3", "Canon EOS R5").
   * Absent when no ICC profile is embedded or it could not be parsed.
   */
  iccProfileDescription?: string | null;
  /**
   * JPEG quantisation tables extracted from DQT markers.
   * Only present for JPEG files.
   */
  jpegQuantTables?: JpegQuantTables | null;
}

/** A complete C2PA provenance chain extracted from a file. */
export interface ManifestChain {
  /** The active (most recent) manifest. */
  active: ManifestInfo;
  /** Ingredient manifests in chain order: active's parent first → origin last. */
  ingredients: ManifestInfo[];
  /** Total manifest count in the store. */
  manifestCount: number;
}

/** Product-wide network access control. */
export type NetworkMode = 'standard' | 'enhanced';

/** C2PA manifest information read from a file */
/** `credentials.state` (v1.3.0 C1). */
export type CredentialsState =
  | 'none'
  | 'valid'
  | 'invalid'
  | 'unreadable'
  | 'remoteNotFetched'
  | 'remoteUnavailable';

/** `credentials.signer` (v1.3.0 C1). */
export type SignerStatus = 'trustListed' | 'ownInstall' | 'otherAnchor' | 'untrusted';

/**
 * The `credentials` block of a result (v1.3.0 C1). Mirrors
 * `CredentialsSummary` in `src-tauri/src/verify/credentials.rs`. Reporting
 * only: nothing in it feeds the score.
 */
export interface CredentialsSummary {
  state: CredentialsState;
  /** null when nothing was read. */
  signer: SignerStatus | null;
  /**
   * The online address, fetched or not. With `state` valid or invalid it
   * means the credentials were fetched in Enhanced mode: shown, not scored.
   */
  remoteUrl: string | null;
  /** Same text as `c2paReadError`. */
  readError: string | null;
  /** null when nothing was read. */
  ingredients: { count: number; notValid: number } | null;
  /** The signer says AI made or helped make the content. */
  aiDeclared: boolean;
  /** A JPEG photo with no credentials and no EXIF block: likely a shared copy. Never set for other formats. */
  probablyStripped: boolean;
  /** B7: see `ManifestInfo.signedAfterInterimFreeze`. Absent before v1.3.0. */
  signedAfterInterimFreeze?: boolean;
  /** Plain English, ready to show. */
  summary: string;
}

export interface ManifestInfo {
  title?: string;
  format?: string;
  claimGenerator?: string;
  assertions: AssertionInfo[];
  isValid: boolean;
  /** Cert expired but trusted timestamp + valid claim signature prove the signature
   *  was valid when issued (common for short-lived certs like Google Pixel Camera). */
  validAtSigning?: boolean;
  /** True when the leaf signing cert's notAfter is in the past at the time of
   *  this verification. Independent of `isValid`: a manifest can be fully valid
   *  (trusted chain + trusted timestamp) and have a signing cert that has since
   *  expired. L3 uses this flag to disclose the expiry without downgrading the
   *  Valid seal. Undefined when the cert chain couldn't be parsed. */
  certificateExpired?: boolean;
  /** Leaf signing certificate's `notBefore` (RFC 3339 / ISO 8601). Paired with
   *  `certNotAfter`. Surfaced at L3 so the expired-cert disclosure carries the
   *  concrete validity window rather than prose alone. Undefined when the cert
   *  chain couldn't be parsed. */
  certNotBefore?: string;
  /** Leaf signing certificate's `notAfter` (RFC 3339 / ISO 8601). See `certNotBefore`. */
  certNotAfter?: string;
  signedAt?: string;
  /** Signer common name from signature_info (e.g. "Pixel Camera"). */
  signedBy?: string;
  /** Signer issuer from signature_info (e.g. "Google LLC"). */
  signedByIssuer?: string;
  /** Individual validation checks from c2pa-rs, grouped by outcome. */
  validationChecks?: ValidationCheck[];
  /** Bytes the data hash leaves unsigned beyond the manifest store
   *  (BL-C2PA-004). Present only when part of the image is not covered. */
  unsignedBytes?: number;
  /** Which trust list vouches for the signer (v1.3.0 A3). Active manifest
   *  only; absent for ingredients and older results. */
  trustSource?: 'c2pa-trust-list' | 'interim-trust-list' | 'other' | 'none';
  /** This install made the credential with its own local CA (v1.3.0 B1).
   *  Active manifest only; absent on older results. */
  signedByThisInstall?: boolean;
  /** B7: Interim Trust List signer, trusted time-stamp on or after 1 January
   *  2026, when the list was frozen. Present only when true. Reporting only. */
  signedAfterInterimFreeze?: boolean;
  /** Verification mode used for this manifest: "standard" or "enhanced". */
  verificationMode?: string;
  /** The app or device that produced this content (e.g. "Pixel Camera", "Google Photos"). */
  appOrDevice?: string;
  /** Auto-generated plain-language content summary from actions + digitalSourceType. */
  contentSummary?: string;
  /** Base64-encoded manifest thumbnail image (when embedded in the assertion). */
  thumbnailBase64?: string;
  /** MIME type of the thumbnail (e.g. "image/jpeg"). */
  thumbnailMime?: string;
  /** True when this manifest is a C2PA update manifest (metadata-only change,
   *  not an edit to the asset). Per C2PA UX Rec v1.4 §6 the UI must not
   *  present update manifests as edits and must suppress their thumbnails. */
  isUpdateManifest?: boolean;
  /** Redactions declared by this manifest (JUMBF URIs of redacted assertions,
   *  with optional rationale from the matching c2pa.redacted action entry).
   *  Per C2PA UX Rec v1.4 §6 redaction details must be shown at L3. */
  redactions?: RedactionRecord[];
  /** CAWG identity assertions on this manifest. Absent when there are none.
   *  Jura Trace holds no list of trusted identity issuers, so an identity is
   *  "notChecked", never "untrusted"; "failed" means the identity assertion
   *  failed its own check. Never affects `isValid`. */
  cawgIdentity?: CawgIdentity;
}

/** What Jura Trace found about a manifest's CAWG identity assertions. */
export interface CawgIdentity {
  status: CawgIdentityStatus;
  /** Number of `cawg.identity` assertions on the manifest. */
  assertionCount: number;
  /** The `cawg.*` status codes c2pa-rs reported. */
  codes?: string[];
}

export type CawgIdentityStatus = 'notChecked' | 'failed';

/** A single redaction recorded on a C2PA manifest. */
export interface RedactionRecord {
  /** JUMBF URI of the redacted assertion. */
  target: string;
  /** Human-readable rationale from the accompanying c2pa.redacted action. */
  reason?: string;
}

/** A single C2PA validation check result. */
export interface ValidationCheck {
  code: string;
  outcome: 'pass' | 'info' | 'fail';
  explanation?: string;
}

/** A single assertion within a C2PA manifest */
export interface AssertionInfo {
  label: string;
  value: string;
}

/** Perceptual hash types */
export type HashType = 'ahash' | 'dhash' | 'phash';

/** Fingerprint record from the database */
export interface Fingerprint {
  fingerprintId: string;
  assetId: string;
  hashType: HashType;
  hashValue: string;
  createdAt: string;
}

/** Result of a similarity search */
export interface SimilarAsset {
  assetId: string;
  fileName: string;
  hashType: HashType;
  distance: number;
  similarity: number;
}

/**
 * A catalogue match returned by `findCatalogueMatches`.
 *
 * Represents an asset in the local catalogue whose pHash is within the
 * requested Hamming-distance threshold of a query image.  The lookup is
 * strictly non-scoring: it never affects `overallTrust` or
 * `VerificationResult`.
 *
 * Mirrors the Rust `CatalogueMatch` struct in `src-tauri/src/lib.rs`.
 */
export interface CatalogueMatch {
  /** UUID of the matching asset in the local catalogue. */
  assetId: string;
  /** Original file name of the matching asset (e.g. `"photo.jpg"`). */
  fileName: string;
  /** Absolute path of the matching asset on disk as stored at import time. */
  filePath: string;
  /** Hamming distance between the query pHash and the catalogued pHash (0–64). */
  distance: number;
  /** Normalised similarity score: `1.0 - distance / 64.0`. */
  similarity: number;
  /**
   * Proximity band:
   * - `"exact"` — distance 0–5 (visually identical or near-identical)
   * - `"likely"` — distance 6–10 (strong visual similarity)
   * - `"near"` — distance 11–15 (noticeable similarity at higher thresholds)
   */
  matchBand: 'exact' | 'likely' | 'near';
}

/** Hash type display labels */
export const HASH_TYPE_LABELS: Record<HashType, string> = {
  ahash: 'Average Hash',
  dhash: 'Difference Hash',
  phash: 'Perceptual Hash',
};

// ── Batch Verification ────────────────────────────────────────────

/** Status of a single item in a batch verification queue */
export type BatchItemStatus = 'queued' | 'running' | 'done' | 'error';

/** A single row in the batch verification results table */
export interface BatchItem {
  id: string;
  filePath: string;
  fileName: string;
  status: BatchItemStatus;
  result: VerificationResult | null;
  /**
   * Overall trust (0–1) for a completed item. Held separately from `result`
   * so the list row can still show the score when the heavy `result` is absent
   * — e.g. after the lightweight batch session is restored from navigation.
   */
  overallTrust: number | null;
  /**
   * B5: a PDF in document mode has no score, only a band. Held next to
   * `overallTrust` for the same reason: the row must still show it after
   * the lightweight batch session is restored. Absent on older sessions.
   */
  documentMode?: boolean;
  band?: VerdictBand | null;
  error: string | null;
  startedAt: number | null;
  finishedAt: number | null;
}

/** Duration string for a completed batch item */
export function formatDuration(startedAt: number, finishedAt: number): string {
  const ms = finishedAt - startedAt;
  if (ms < 1000) return `${ms} ms`;
  return `${(ms / 1000).toFixed(1)} s`;
}

// ── Metadata Signing Warning ──────────────────────────────────────

/** Warning about existing metadata before C2PA signing */
export interface MetadataSigningWarning {
  hasExistingArtist: boolean;
  existingArtist: string | null;
  hasExistingCopyright: boolean;
  existingCopyright: string | null;
  hasExistingDescription: boolean;
  existingDescription: string | null;
  hasExistingC2pa: boolean;
  warningMessage: string | null;
  /** The file carries a GPS location that signing can leave out. */
  hasLocation: boolean;
  /** The file carries a camera or lens serial number, owner name or maker note. */
  hasCameraSerial: boolean;
}

/** Trust level derived from overall trust score */
export type TrustLevel = 'high' | 'medium' | 'low';

/** Get trust level from score (0.0-1.0) */
export function getTrustLevel(score: number): TrustLevel {
  if (score >= 0.7) return 'high';
  if (score >= 0.4) return 'medium';
  return 'low';
}

/** A trust level as shown: the three score bands, or no usable verdict. */
export type DisplayTrustLevel = TrustLevel | 'inconclusive';

const BAND_LEVEL: Record<VerdictBand, DisplayTrustLevel> = {
  trusted: 'high',
  uncertain: 'medium',
  untrusted: 'low',
  inconclusive: 'inconclusive',
};

/**
 * The trust level of a result from its `verdict` block, which the backend
 * computes once so the screen, the reports and the REST API cannot disagree.
 * Returns null for a result saved before v1.2.0, which has no block; callers
 * then fall back to what they did before.
 */
export function verdictTrustLevel(
  result: Pick<VerificationResult, 'verdict'>
): DisplayTrustLevel | null {
  const band = result.verdict?.band;
  return band ? (BAND_LEVEL[band] ?? null) : null;
}

/** The name each stored band is shown under (Home, Monitor). */
export const VERDICT_BAND_LABEL: Record<VerdictBand, string> = {
  trusted: 'High Trust',
  uncertain: 'Uncertain',
  untrusted: 'Low Trust',
  inconclusive: 'Inconclusive',
};

/** Report wording for a result's trust level. */
export function trustLevelLabel(result: Pick<VerificationResult, 'verdict' | 'overallTrust'>): string {
  const level = verdictTrustLevel(result) ?? getTrustLevel(result.overallTrust);
  if (level === 'high') return 'High Trust';
  if (level === 'medium') return 'Uncertain';
  if (level === 'low') return 'Low Trust';
  return 'Inconclusive';
}

/** Parse the metadataJson field from an asset */
export function parseMetadata(asset: Asset): ImageMetadata | null {
  if (!asset.metadataJson) return null;
  try {
    return JSON.parse(asset.metadataJson) as ImageMetadata;
  } catch {
    return null;
  }
}

/** Format file size for display */
export function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
}

/** Content type display labels */
export const CONTENT_TYPE_LABELS: Record<ContentType, string> = {
  image: 'Image',
  document: 'Document',
  video: 'Video',
  audio: 'Audio',
  unknown: 'Unknown',
};

// ── Transcription types ───────────────────────────────────────────

/** A single timestamped segment from speech transcription */
export interface TranscriptionSegment {
  start: number;
  end: number;
  text: string;
}

/** Audio/video speech transcription result from the ML sidecar */
export interface TranscriptionResult {
  text: string;
  segments: TranscriptionSegment[];
  language?: string;
  languageProbability?: number;
  duration?: number;
  modelSize: string;
  success: boolean;
  message: string;
}

// ── Video / Audio types ───────────────────────────────────────────

/** Technical metadata extracted from a video file */
export interface VideoMetadataResult {
  duration?: number;
  codec?: string;
  width?: number;
  height?: number;
  fps?: number;
  hasAudio: boolean;
  audioCodec?: string;
  bitrate?: number;
  fileSize?: number;
  success: boolean;
  message: string;
}

/** Technical metadata extracted from an audio file */
export interface AudioMetadataResult {
  duration?: number;
  codec?: string;
  sampleRate?: number;
  channels?: number;
  bitrate?: number;
  fileSize?: number;
  success: boolean;
  message: string;
}

/** A set of representative frame thumbnails from a video */
export interface VideoFramesResult {
  frames: string[];  // base64-encoded JPEG thumbnails
  count: number;
  duration?: number;
  success: boolean;
  message: string;
}

// ── Video Deepfake Analysis ───────────────────────────────────────

/** Per-frame deepfake analysis result within a video */
export interface FrameDeepfakeResult {
  frameIndex: number;
  timestamp: number;
  score: number;
  suspicious: boolean;
  verdictLevel: VerdictLevel;
  signals: DeepfakeSignal[];
  classifierScore?: number | null;
  classifierAvailable?: boolean;
  /** Filesystem path to the decoded PNG heatmap, served via Tauri asset protocol. */
  heatmapUrl?: string;
  /** Filesystem path to the frame thumbnail JPEG, served via Tauri asset protocol.
      Optional — the v2 verify UI renders the "F{n}" text label as a fallback. */
  frameImageUrl?: string;
}

/** Video-level deepfake analysis result aggregated from per-frame scoring */
export interface VideoDeepfakeResult {
  frameResults: FrameDeepfakeResult[];
  aggregateScore: number;
  aggregateVerdict: VerdictLevel;
  aggregateConfidence: string;
  framesAnalysed: number;
  framesRequested: number;
  temporalAvailable: boolean;
  temporalNoiseDrift?: number | null;
  temporalSpectralDrift?: number | null;
  temporalLbpDrift?: number | null;
  mode: string;
  duration?: number | null;
  success: boolean;
  message: string;
}

// ── Audio deepfake detection ──────────────────────────────────────

/**
 * Result from the two-stage audio deepfake ensemble (Sprint 35).
 * `modelLoaded` is false until trained probe files are deployed; the
 * UI should render "Audio deepfake detection available after model training"
 * rather than a failure indicator in that state.
 */
export interface AudioDeepfakeResult {
  /** Ensemble score 0–1 (0 = authentic, 1 = synthetic). Null when no probe is loaded. */
  score: number | null;
  /** "authentic" | "inconclusive" | "likely_synthetic" | "model_not_loaded" */
  verdict: string;
  /** Stage 1 score from MFCC + GradientBoostingClassifier. */
  stage1Score: number | null;
  /** Stage 2 score from Wav2Vec2-Base + LogisticRegression. */
  stage2Score: number | null;
  /** Which stages actually ran, e.g. ["stage1"] or ["stage1", "stage2"]. */
  stagesAvailable: string[];
  /** False until trained probe files are deployed to models/. */
  modelLoaded: boolean;
  /** Audio duration in seconds if the file could be loaded. */
  durationSeconds: number | null;
  /** Sample rate after resampling (16 000 Hz when librosa is available). */
  sampleRate: number | null;
  /** True when a 160-dim MFCC feature vector was successfully extracted. */
  mfccFeaturesExtracted: boolean;
  /** True when a 768-dim Wav2Vec2 embedding was successfully extracted. */
  wav2vec2EmbeddingExtracted: boolean;
  /** Wall-clock time for the full ensemble call in milliseconds. */
  processingTimeMs: number | null;
}

// ── Watermarking ──────────────────────────────────────────────────

/** Result from embedding an invisible watermark into an asset */
export interface WatermarkEmbedResult {
  outputPath: string;
  /** The random 61-bit ID, 16 hex characters, as kept in the register. */
  markId: string;
  /** The copy is PNG while the original was another format. */
  formatChanged: boolean;
  /** PSNR of the marked copy against the source, in dB; null when not reported. */
  psnr: number | null;
  /** The watermark changed the picture more than usual (PSNR under 38 dB). */
  lowPsnr: boolean;
  /** Long, narrow picture: only its centred square carries the mark. */
  centreOnly: boolean;
  success: boolean;
  /** "Watermark added." followed by any warnings, ready to show. */
  message: string;
}

/** Outcome of the Verify watermark check. */
export type WatermarkState = 'matched' | 'notMatched' | 'noMark' | 'notRun';

/** Why the watermark check did not run. */
export type WatermarkNotRunReason =
  | 'modelsUnavailable'
  | 'unsupportedFormat'
  | 'sidecarUnavailable'
  | 'readFailed';

/**
 * A matched mark's entry in this computer's register. For the person who
 * holds this computer only: shown on screen, never exported.
 */
export interface WatermarkRegisterLink {
  markId: string;
  /** Base name of the marked copy when it was made. */
  fileName: string;
  markedAt: string;
  signedAt?: string | null;
  hasCredentials: boolean;
}

/**
 * The TrustMark-Q watermark check on a verified file. A mark only counts when
 * it matches the file's Content Credentials or this computer's register;
 * `notMatched` carries no ID.
 */
export interface WatermarkCheck {
  state: WatermarkState;
  algorithm: string;
  /** The mark matches a soft binding in the active manifest. */
  inManifest: boolean;
  register?: WatermarkRegisterLink | null;
  /** Only when matched. */
  markId?: string | null;
  /** Only when matched. */
  bitsCorrected?: number | null;
  notRunReason?: WatermarkNotRunReason | null;
}

// ── Monitor types ────────────────────────────────────────────────

/** A single entry from the audit log */
export interface AuditLogEntry {
  logId: number;
  action: string;
  targetType: string;
  targetId: string;
  details?: string;
  createdAt: string;
}

/** What History asks the database for (mirrors Rust `HistoryQuery`). */
export interface HistoryQuery {
  /** One action or a comma-separated group; absent means all. */
  actions?: string;
  /** Part of a file name. */
  name?: string;
  band?: VerdictBand;
  /** UTC time, inclusive. */
  from?: string;
  /** UTC time, exclusive. */
  to?: string;
  limit: number;
  offset: number;
}

/**
 * One row of History: an activity entry with what the page needs to
 * describe it, worked out in the same query (mirrors Rust `HistoryEntry`).
 */
export interface HistoryEntry extends AuditLogEntry {
  /** The file this entry is about, where the record can name it. */
  fileName?: string | null;
  /** For an entry about a library file: whether it is still in the library. */
  inLibrary?: boolean | null;
  /** For a check: the result it gave. */
  verificationId?: string | null;
  verdictBand?: VerdictBand | null;
  overallTrust?: number | null;
  contentType?: string | null;
  sourceType?: string | null;
  /** A reverse image search that was recorded and then not sent. */
  notSent?: boolean;
  /** A check with no later check of the same file. */
  latestCheckOfFile?: boolean;
}

export interface HistoryPage {
  entries: HistoryEntry[];
  /** How many entries match in all, for the pager. */
  total: number;
}

/** Summary row from the verifications table */
export interface VerificationSummary {
  verificationId: string;
  sourceType: string;
  contentType: string;
  elaScore?: number;
  deepfakeScore?: number;
  c2paValid?: boolean;
  overallTrust: number;
  createdAt: string;
  /** Ordered list of detector IDs from schema v6 `detectors_run` column.
   *  Absent for rows written before schema v6. */
  detectorsRun?: string[];
  /** The checked file's name (schema v11). For a web address, the last part
   *  of its path. Absent on older rows and API uploads. */
  fileName?: string;
  /** The band the result showed (schema v11). Absent on older rows: never
   *  work it out from `overallTrust`. */
  verdictBand?: VerdictBand;
}

/** Aggregate trust distribution across all verifications */
export interface TrustDistribution {
  total: number;
  highCount: number;
  mediumCount: number;
  lowCount: number;
  /** Stored band `inconclusive` (schema v11). */
  inconclusiveCount?: number;
  /** Checks from before schema v11, whose band was not kept. */
  unbandedCount?: number;
  averageTrust: number;
  latestAt?: string;
}

/** Aggregate protection statistics across all assets */
export interface ProtectionSummary {
  totalAssets: number;
  c2paSigned: number;
  watermarked: number;
  fingerprinted: number;
  byContentType: Record<string, number>;
  earliestAt?: string;
  latestAt?: string;
}

/** Activity counts for a single calendar day */
export interface ActivityDay {
  date: string;
  imports: number;
  verifications: number;
  signings: number;
  deletions: number;
}

/** Top-level monitor overview combining all data sources */
export interface MonitorOverview {
  protection: ProtectionSummary;
  trust: TrustDistribution;
  recentActivity: AuditLogEntry[];
  activityDays: ActivityDay[];
}

// ── Monitor URL Watchlist types ───────────────────────────────────

/** A URL registered for periodic monitoring */
export interface MonitorUrl {
  urlId: string;
  assetId: string | null;
  url: string;
  label: string | null;
  checkFrequency: string;
  lastCheckedAt: string | null;
  /** Event type of the most recent check: "check_ok" | "content_changed" | "c2pa_stripped" | "c2pa_changed" | "error" */
  lastStatus: string | null;
  lastContentHash: string | null;
  lastC2paValid: boolean | null;
  lastWatermarkMatch: boolean | null;
  enabled: boolean;
  createdAt: string;
  updatedAt: string;
}

/** Unreviewed credential alerts for one watched address (B4 part 3). */
export interface MonitorAlertCount {
  urlId: string;
  count: number;
}

/** What a Watched Locations watermark match links to (B4 part 2). */
export type MonitorWatermarkLink =
  | { fileName: string; markedAt: string; signed: boolean }
  | { inManifest: true };

/** One recorded check result for a monitored URL */
export interface MonitorEvent {
  eventId: string;
  urlId: string;
  /** "check_ok" | "content_changed" | "c2pa_stripped" | "c2pa_changed" | "error" */
  eventType: string;
  checkedAt: string;
  contentHash: string | null;
  c2paValid: boolean | null;
  watermarkConfidence: number | null;
  /**
   * A matched watermark, looked up when the events are read: the register
   * entry this computer made, or a match with the picture's own Content
   * Credentials. Absent unless the mark matched. The mark ID never reaches
   * the webview.
   */
  watermarkLink?: MonitorWatermarkLink;
  /** Why an "error" check failed, for example the web page refusal. Absent on other events. */
  errorMessage?: string;
  httpStatus: number | null;
  responseTimeMs: number | null;
  /** Case state: "new" | "investigating" | "resolved" | "escalated" | "dismissed" */
  caseStatus: string;
  caseNotes: string | null;
  caseUpdatedAt: string | null;
}

// ── Sprint 24 investigation types ────────────────────────────────

/** A candidate time estimate from shadow azimuth inversion. */
export interface TimeEstimate {
  hourUtc: number;
  timeFormatted: string;
  sunElevation: number;
  azimuthError: number;
}

// ── Annotation types ─────────────────────────────────────────────

/**
 * A persisted annotation drawn on a verification result image.
 * The geometry is serialised as JSON in `dataJson` so that the
 * Rust backend can store it without knowing the annotation shape.
 */
export interface Annotation {
  annotationId: string;
  verificationId?: string;
  assetId?: string;
  annotationType: 'arrow' | 'circle' | 'rectangle' | 'text' | 'freehand';
  dataJson: string;
  createdAt: string;
}

/**
 * The geometry payload serialised into `Annotation.dataJson`.
 * All coordinate values are in natural image pixels so that
 * annotations remain accurate regardless of display size.
 */
export interface AnnotationData {
  x: number;
  y: number;
  x2?: number;
  y2?: number;
  width?: number;
  height?: number;
  radius?: number;
  text?: string;
  colour: string;
  strokeWidth: number;
}

// ===== Conformant Signing (BYOC) Types =====

/**
 * C2PA signing mode.
 *
 * `bedrock` — per-install local CA chain (offline-first, default).
 *   Produces manifests that show signingCredential.untrusted in external
 *   validators. This is intentional — the Jura Labs offline-first USP.
 *
 * `conformant` — institution-imported certificate from a CA on the C2PA
 *   trust list. Produces manifests that validate in Adobe Inspect and
 *   any conformant C2PA validator. Requires cert import via Settings.
 */
export type SigningMode = 'bedrock' | 'conformant';

/**
 * Metadata about an imported conformant certificate.
 *
 * Mirrors the Rust `ConformantCertificateInfo` struct in `src-tauri/src/c2pa.rs`.
 * All timestamps are ISO 8601 UTC strings.
 */
export interface ConformantCertificateInfo {
  /** Common Name of the end-entity certificate subject. */
  subjectCn: string;
  /** Common Name of the issuing CA (informational — see full chain for detail). */
  issuerCn: string;
  /** ISO 8601 not-before timestamp (certificate valid from). */
  notBefore: string;
  /** ISO 8601 not-after timestamp (certificate expiry). */
  notAfter: string;
  /** SHA-256 fingerprint of the end-entity DER, colon-separated lowercase hex pairs. */
  fingerprintSha256: string;
  /** Signing algorithm (e.g. `"ECDSA-P256-SHA256"`). */
  signingAlgorithm: string;
  /** Key usage flags present on the certificate (e.g. `["DigitalSignature"]`). */
  keyUsage: string[];
  /** Extended key usage friendly names (e.g. `["emailProtection"]`). */
  extendedKeyUsage: string[];
  /** Whether the certificate is currently valid (not expired, not yet-valid). */
  isCurrentlyValid: boolean;
  /** ISO 8601 timestamp when the certificate was imported into Jura Trace. */
  importedAt: string;
}

/** Supported file extensions by content type */
export const SUPPORTED_EXTENSIONS: Record<ContentType, string[]> = {
  image: ['.jpg', '.jpeg', '.png', '.tiff', '.tif', '.webp', '.heic', '.heif', '.bmp', '.gif', '.svg', '.avif', '.ico'],
  document: ['.pdf', '.docx', '.odt', '.epub', '.txt', '.rtf', '.html', '.md', '.csv', '.xlsx'],
  video: ['.mp4', '.mov', '.webm', '.avi', '.mkv', '.m4v'],
  audio: ['.wav', '.mp3', '.flac', '.ogg', '.aac', '.m4a', '.aiff', '.opus'],
  unknown: [],
};

// ── AI labels declared in the file (v1.3.1, WS-06) ───────────────────

/** A value the engine reports by length only. */
export interface DeclaredLength {
  length: number;
}

/** A maker or sharing platform code, masked by the engine. */
export interface DeclaredProviderCode {
  /** Masked form. Not shown by the app: only `length` is. */
  shown: string;
  masked: boolean;
  form: 'standardCode' | 'name' | 'other' | string;
  subject?: string | null;
  service?: string | null;
  length: number;
}

export interface DeclaredAiLabel {
  scheme: string;
  /** Where it was found, as the engine's enum value. */
  foundIn: string;
  foundInText?: string;
  readable: boolean;
  labelValue?: string | null;
  otherLabelValue?: DeclaredLength | null;
  labelSays?: string | null;
  contentProducer?: DeclaredProviderCode | null;
  contentPropagator?: DeclaredProviderCode | null;
  sharedByMaker?: boolean | null;
  produceId?: DeclaredLength | null;
  propagateId?: DeclaredLength | null;
  reservedCode1?: DeclaredLength | null;
  reservedCode2?: DeclaredLength | null;
  notes?: string[] | null;
}

export interface DeclaredIptcAiFields {
  foundIn: string;
  aiSystemUsed?: { shown?: string | null; length: number } | null;
  aiSystemVersionUsed?: { shown?: string | null; length: number } | null;
  aiPromptInformation?: DeclaredLength | null;
  aiPromptWriterName?: DeclaredLength | null;
}

export interface DeclaredAiLabels {
  labels: DeclaredAiLabel[];
  moreThanOneLabel: boolean;
  labelsDisagree: boolean;
  iptcAiFields?: DeclaredIptcAiFields | null;
}
