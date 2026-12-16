// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Content Check Report PDF generation using jsPDF.
 * Client-side only — no server calls, no canvas dependency.
 */

import { AI_LABEL_HEADING, aiLabelView, scorePercent } from './evidenceRows';
import { jsPDF } from 'jspdf';
import type { VerificationResult, VerifyMode } from './types';
import { trustLevelLabel } from './types';
import { DETECTOR_ID_LABELS } from './detectorLabels';
import {
  FINDING_TONE_WORD,
  THUMBNAIL_LINES,
  findingTone,
  thumbnailNumbers,
  thumbnailState,
  tidy,
} from './fileDetails';
import {
  AI_CHECKS_METHOD,
  COPY_MOVE_METHOD,
  DETECTOR_CITATIONS,
  NOISE_METHOD,
  onlineLookupSentences,
  whereItRanText,
  type Citation,
  type OnlineLookup,
} from './methodText';
export {
  AI_CHECKS_METHOD,
  COPY_MOVE_METHOD,
  DETECTOR_CITATIONS,
  NOISE_METHOD,
  onlineLookupSentences,
  whereItRanText,
  type Citation,
  type OnlineLookup,
};
import {
  C2PA_ACTION_LABELS,
  C2PA_UNKNOWN_ACTION_LABEL,
  C2PA_STATUS_INVALID,
  DATA_INTEGRITY_TEXT,
  CAWG_IDENTITY_TEXT,
  dataIntegrityState,
} from './c2pa-labels';
// ── Single source of truth for the expected-detector matrix ──────────────
// Generated from src-tauri/src/gen_detectors.rs (MODE_MATRIX const).
// DO NOT edit this import or the file it points to by hand — run:
//   cargo run --bin gen-detectors -- <repo-root>
// or let `npm run predev` / `npm run prebuild` regenerate it automatically.
import { EXPECTED_DETECTORS_BY_MODE } from './generated/expectedDetectors';
import { CHECKS_DID_NOT_FINISH_NOTE, failedDetectorsNote } from './failedDetectors';
import { ELA_TOO_SMALL_NOTE, EXPORT_PICTURE_NOTES, elaTooSmallToShow } from './detectorVisuals';
import {
  NO_CREDENTIALS_NOTE,
  INTERIM_FREEZE_LINE,
  OWN_INSTALL_SIGNATURE_LINE,
  SHARED_COPY_NOTE,
  c2paSealState,
  c2paStatusText,
  effectiveTrustSource,
  looksLikeSharedCopy,
  revocationLine,
  scoreCapLines,
  signerTrusted,
  trustSourceLine,
  untrustedSignatureLine,
} from './resultWording';
import type { ContentCategory } from './generated/expectedDetectors';
import {
  DOCUMENT_MODE_HEADLINE,
  documentReportSection,
  isDocumentMode,
  noScoreBandRule,
  noScoreConformanceNote,
  noScoreHeadline,
  noScoreKind,
} from './documentMode';

/**
 * Resolve the expected detector IDs for a given mode and content-type string.
 * Returns an empty array when the combination is unrecognised.
 */
function expectedDetectors(mode: string | undefined, contentType: string | undefined): string[] {
  const m = (mode ?? 'standard') as keyof typeof EXPECTED_DETECTORS_BY_MODE;
  const modeMap = EXPECTED_DETECTORS_BY_MODE[m] ?? EXPECTED_DETECTORS_BY_MODE.standard;
  const ct = (contentType ?? 'other') as ContentCategory;
  const key: ContentCategory = ['image', 'video', 'audio', 'document'].includes(ct) ? ct : 'other';
  return modeMap[key] ?? [];
}

export interface ReportMeta {
  fileName: string;
  fileSize: number;
  analysedAt: string;
  analystNote?: string;
  appVersion?: string;
  /**
   * Online lookups the user ran for this file from the result screen
   * (VER-083, VER-084). Leave it out when the caller does not know: the
   * report then says these are not recorded, and never claims "none".
   */
  onlineLookups?: OnlineLookup[];
}

/**
 * Analyst declaration fields shown at the top of the PDF.
 * All fields are optional — if none are provided the header block is omitted
 * entirely so Community-tier users who skip the modal see no change.
 */
export interface ReportContext {
  analystName?: string;
  organisation?: string;
  caseReference?: string;
  analysisDate?: string;
}

const PAGE_WIDTH = 210; // A4 mm
const MARGIN = 15;
const CONTENT_WIDTH = PAGE_WIDTH - 2 * MARGIN;
const LINE_HEIGHT = 5;
const SECTION_GAP = 8;

// ── Column positions for signal score tables ─────────────────────
// The four columns are: Detector (widest), Score, Threshold, Status.
// Positions are absolute x values in mm from the left edge of the page.
const COL_DETECTOR = MARGIN;           // left-aligned label (~85 mm available)
const COL_SCORE = MARGIN + 88;         // right of label column
const COL_THRESHOLD = MARGIN + 110;    // next column
const COL_STATUS = MARGIN + 130;       // final column

// Known thresholds for primary detectors (mirrors Python sidecar defaults).
// Detectors without a single fixed published threshold use null — shown as "—".
const DETECTOR_THRESHOLDS: Record<string, number | null> = {
  ela: 0.30,
  noise: 0.25,
  copyMove: 0.10,
  deepfake: 0.50,
  npr: null,
  jpegGhost: null,
};

/**
 * The check mode as the screen names it (BL-DOC-009): Quick or Deep. The
 * backend calls Quick `standard` (and accepts `quick` from the API), and
 * `archival` was retired on 2026-04-22 and aliased to `deep`, so a legacy
 * archival record prints as Deep. The report never prints "Standard" for a
 * check mode; "Standard" is only the offline network mode.
 */
export function reportModeLabel(mode: string | null | undefined): 'Quick' | 'Deep' {
  const m = (mode ?? '').toLowerCase();
  return m === 'deep' || m === 'archival' ? 'Deep' : 'Quick';
}

/** Report format: 'standard' for the default report, 'berkeley' for Berkeley Protocol legal evidence format. */
export type ReportFormat = 'standard' | 'berkeley';

/** Transcode a heatmap image (identified by its on-disk path) to a JPEG data
 *  URL for PDF embedding, downscaled to `maxWidth` px.
 *
 *  In Tauri the path is converted to an asset:// URL via `convertFileSrc()`
 *  so the webview can load it. An empty or falsy path is rejected immediately.
 *  White background is painted first because JPEG has no alpha channel.
 */
async function transcodePngToJpeg(
  pathOrUrl: string,
  maxWidth = 800,
  quality = 0.75,
): Promise<string> {
  if (!pathOrUrl) throw new Error('empty heatmap path');
  let src: string;
  if (pathOrUrl.startsWith('data:') || pathOrUrl.startsWith('http')) {
    src = pathOrUrl;
  } else {
    try {
      const { convertFileSrc } = await import('@tauri-apps/api/core');
      src = convertFileSrc(pathOrUrl);
    } catch {
      src = pathOrUrl;
    }
  }
  const img = new Image();
  img.src = src;
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject(new Error('heatmap decode failed'));
  });
  const scale = Math.min(1, maxWidth / img.naturalWidth);
  const w = Math.max(1, Math.round(img.naturalWidth * scale));
  const h = Math.max(1, Math.round(img.naturalHeight * scale));
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const cctx = canvas.getContext('2d');
  if (!cctx) throw new Error('canvas 2d context unavailable');
  cctx.fillStyle = '#ffffff';
  cctx.fillRect(0, 0, w, h);
  cctx.drawImage(img, 0, 0, w, h);
  return canvas.toDataURL('image/jpeg', quality);
}

/** Generate a trust report PDF and return as a Blob. */
export async function generateTrustReport(result: VerificationResult, meta: ReportMeta, ctx?: ReportContext, reportFormat: ReportFormat = 'standard'): Promise<Blob> {
  const doc = new jsPDF({ unit: 'mm', format: 'a4', compress: true });
  const version = meta.appVersion ?? '1.0.0';
  let y = MARGIN;

  function addFooter() {
    const pageCount = doc.getNumberOfPages();
    for (let i = 1; i <= pageCount; i++) {
      doc.setPage(i);
      doc.setFontSize(7);
      doc.setTextColor(120);
      doc.text(
        `Generated by Jura Trace v${version}, Jura Labs CIC. The checks in this report ran on this computer.`,
        MARGIN, 287
      );
      doc.text(`Page ${i} of ${pageCount}`, PAGE_WIDTH - MARGIN, 287, { align: 'right' });
    }
  }

  function checkPage(needed: number) {
    if (y + needed > 270) {
      doc.addPage();
      y = MARGIN;
    }
  }

  function heading(text: string) {
    checkPage(12);
    doc.setFontSize(11);
    doc.setTextColor(40);
    doc.setFont('helvetica', 'bold');
    doc.text(text, MARGIN, y);
    y += 6;
    doc.setDrawColor(180);
    doc.line(MARGIN, y, PAGE_WIDTH - MARGIN, y);
    y += 4;
    doc.setFont('helvetica', 'normal');
  }

  function label(text: string) {
    doc.setFontSize(8);
    doc.setTextColor(100);
    doc.text(text, MARGIN, y);
  }

  function value(text: string, xOffset = 45) {
    doc.setFontSize(9);
    doc.setTextColor(40);
    doc.text(text, MARGIN + xOffset, y);
    y += LINE_HEIGHT;
  }

  function row(labelText: string, valueText: string) {
    checkPage(LINE_HEIGHT + 1);
    label(labelText);
    value(valueText);
  }

  function paragraph(text: string, fontSize = 8) {
    checkPage(10);
    doc.setFontSize(fontSize);
    doc.setTextColor(60);
    const lines = doc.splitTextToSize(text, CONTENT_WIDTH);
    doc.text(lines, MARGIN, y);
    y += lines.length * (fontSize * 0.4) + 2;
  }

  /** A label and a value that may wrap, for rows that can be long. */
  function wrappedRowEarly(labelText: string, valueText: string) {
    checkPage(LINE_HEIGHT + 1);
    doc.setFontSize(8);
    doc.setTextColor(100);
    const labelLines = doc.splitTextToSize(labelText, 43);
    doc.text(labelLines, MARGIN, y);
    doc.setFontSize(9);
    doc.setTextColor(40);
    const valLines = doc.splitTextToSize(valueText, CONTENT_WIDTH - 45);
    doc.text(valLines, MARGIN + 45, y);
    y += Math.max(LINE_HEIGHT, Math.max(labelLines.length, valLines.length) * 4 + 1);
  }

  /** Render the four-column header for a signal score table. */
  function signalTableHeader() {
    checkPage(10);
    doc.setFontSize(7);
    doc.setFont('helvetica', 'bold');
    doc.setTextColor(80);
    doc.text('Detector', COL_DETECTOR, y);
    doc.text('Score', COL_SCORE, y);
    doc.text('Threshold', COL_THRESHOLD, y);
    doc.text('Status', COL_STATUS, y);
    y += 3;
    doc.setDrawColor(160);
    doc.setLineWidth(0.2);
    doc.line(MARGIN, y, PAGE_WIDTH - MARGIN, y);
    y += 3;
    doc.setFont('helvetica', 'normal');
  }

  /**
   * Render a single row in a signal score table.
   * @param detectorLabel  Human-readable detector name
   * @param score          Normalised score 0.0–1.0, or null/undefined if not run
   * @param threshold      Fixed threshold 0.0–1.0, or null if no published threshold
   * @param suspicious     Result-level suspicious flag; used when threshold is null
   * @param notRunOverride When true, the row spans all data columns with the
   *                       italic grey label "Not run in this analysis", replacing
   *                       score/threshold/status cells. Used when a detector is
   *                       expected for the current mode/content-type but is absent
   *                       from result.detectorsRun.
   */
  function signalTableRow(
    detectorLabel: string,
    score: number | null | undefined,
    threshold: number | null,
    suspicious: boolean | null | undefined,
    notRunOverride = false
  ) {
    checkPage(LINE_HEIGHT + 1);

    doc.setFontSize(8);
    doc.setTextColor(50);
    doc.text(detectorLabel, COL_DETECTOR, y);

    if (notRunOverride) {
      // Italic grey spanning the three data columns
      doc.setFontSize(7);
      doc.setFont('helvetica', 'italic');
      doc.setTextColor(140);
      doc.text('Not run in this analysis', COL_SCORE, y);
      doc.setFont('helvetica', 'normal');
      doc.setTextColor(40);
    } else {
      const notRun = score == null;
      const scoreText = notRun ? '\u2014' : score.toFixed(2);
      const thresholdText = threshold != null ? threshold.toFixed(2) : '\u2014';

      let statusText: string;
      let statusR: number;
      let statusG: number;
      let statusB: number;
      if (notRun) {
        statusText = '\u2014';
        statusR = 140; statusG = 140; statusB = 140;
      } else if (threshold != null) {
        if (score! >= threshold) {
          statusText = 'Flagged';
          statusR = 180; statusG = 60; statusB = 60;
        } else {
          statusText = 'Clean';
          statusR = 40; statusG = 120; statusB = 60;
        }
      } else {
        // No fixed threshold — use the result's own suspicious flag
        if (suspicious === true) {
          statusText = 'Flagged';
          statusR = 180; statusG = 60; statusB = 60;
        } else if (suspicious === false) {
          statusText = 'Clean';
          statusR = 40; statusG = 120; statusB = 60;
        } else {
          statusText = '\u2014';
          statusR = 140; statusG = 140; statusB = 140;
        }
      }

      doc.setTextColor(40);
      doc.text(scoreText, COL_SCORE, y);
      doc.text(thresholdText, COL_THRESHOLD, y);

      doc.setTextColor(statusR, statusG, statusB);
      doc.text(statusText, COL_STATUS, y);
      doc.setTextColor(40); // reset
    }

    y += LINE_HEIGHT;

    // Light hairline separator between rows
    doc.setDrawColor(220);
    doc.setLineWidth(0.1);
    doc.line(MARGIN, y - 1, PAGE_WIDTH - MARGIN, y - 1);
  }

  // ── Header ──────────────────────────────────────────────────
  if (reportFormat === 'berkeley') {
    // Berkeley Protocol evidence documentation header
    doc.setDrawColor(40);
    doc.setLineWidth(0.6);
    doc.line(MARGIN, y, PAGE_WIDTH - MARGIN, y);
    y += 6;

    doc.setFontSize(12);
    doc.setTextColor(30);
    doc.setFont('helvetica', 'bold');
    doc.text('DIGITAL EVIDENCE EXAMINATION REPORT', MARGIN, y);
    y += 6;

    doc.setFontSize(8);
    doc.setFont('helvetica', 'normal');
    doc.setTextColor(60);
    doc.text('Berkeley Protocol on Digital Open Source Investigations (2020)', MARGIN, y);
    y += 5;

    doc.setDrawColor(40);
    doc.setLineWidth(0.6);
    doc.line(MARGIN, y, PAGE_WIDTH - MARGIN, y);
    y += 5;

    // Case metadata block
    doc.setFontSize(8);
    if (ctx?.caseReference?.trim()) {
      doc.setTextColor(100);
      doc.text('Case Reference:', MARGIN, y);
      doc.setTextColor(40);
      doc.text(ctx.caseReference.trim(), MARGIN + 30, y);
      y += LINE_HEIGHT;
    }
    if (ctx?.analysisDate?.trim()) {
      doc.setTextColor(100);
      doc.text('Date of Analysis:', MARGIN, y);
      doc.setTextColor(40);
      doc.text(ctx.analysisDate.trim(), MARGIN + 30, y);
      y += LINE_HEIGHT;
    }
    if (ctx?.analystName?.trim()) {
      doc.setTextColor(100);
      doc.text('Analyst:', MARGIN, y);
      doc.setTextColor(40);
      doc.text(ctx.analystName.trim(), MARGIN + 30, y);
      y += LINE_HEIGHT;
    }
    if (ctx?.organisation?.trim()) {
      doc.setTextColor(100);
      doc.text('Organisation:', MARGIN, y);
      doc.setTextColor(40);
      doc.text(ctx.organisation.trim(), MARGIN + 30, y);
      y += LINE_HEIGHT;
    }
    doc.setTextColor(100);
    doc.text('Report Generated:', MARGIN, y);
    doc.setTextColor(40);
    doc.text(new Date().toISOString(), MARGIN + 30, y);
    y += LINE_HEIGHT;

    doc.setDrawColor(40);
    doc.setLineWidth(0.3);
    doc.line(MARGIN, y + 1, PAGE_WIDTH - MARGIN, y + 1);
    y += SECTION_GAP;
  } else {
    doc.setFontSize(16);
    doc.setTextColor(30);
    doc.setFont('helvetica', 'bold');
    doc.text('Jura Trace', MARGIN, y);
    y += 6;
    doc.setFontSize(10);
    doc.setFont('helvetica', 'normal');
    doc.setTextColor(80);
    doc.text('Content Check Report', MARGIN, y);
    y += 4;
    doc.setFontSize(8);
    doc.text(`Jura Labs CIC, ${new Date(meta.analysedAt).toLocaleString('en-GB')}`, MARGIN, y);
    y += SECTION_GAP;
  }

  // ── Analyst Declaration (only when at least one field is populated) ──
  const hasDeclaration = ctx && (
    (ctx.analystName?.trim()) ||
    (ctx.organisation?.trim()) ||
    (ctx.caseReference?.trim()) ||
    (ctx.analysisDate?.trim())
  );

  if (hasDeclaration && ctx) {
    // Top rule
    doc.setDrawColor(60);
    doc.setLineWidth(0.4);
    doc.line(MARGIN, y, PAGE_WIDTH - MARGIN, y);
    y += 5;

    doc.setFontSize(9);
    doc.setTextColor(40);
    doc.setFont('helvetica', 'bold');
    doc.text('FORENSIC ANALYSIS REPORT', MARGIN, y);
    y += 5;

    // Divider
    doc.setDrawColor(60);
    doc.setLineWidth(0.4);
    doc.line(MARGIN, y, PAGE_WIDTH - MARGIN, y);
    y += 5;

    doc.setFont('helvetica', 'normal');

    // Analyst + Date on the same row when both present
    if (ctx.analystName?.trim() && ctx.analysisDate?.trim()) {
      doc.setFontSize(8);
      doc.setTextColor(100);
      doc.text('Analyst:', MARGIN, y);
      doc.setTextColor(40);
      doc.text(ctx.analystName.trim(), MARGIN + 20, y);
      doc.setTextColor(100);
      doc.text('Date:', PAGE_WIDTH / 2, y);
      doc.setTextColor(40);
      doc.text(ctx.analysisDate.trim(), PAGE_WIDTH / 2 + 12, y);
      y += LINE_HEIGHT;
    } else {
      if (ctx.analystName?.trim()) {
        doc.setFontSize(8);
        doc.setTextColor(100);
        doc.text('Analyst:', MARGIN, y);
        doc.setTextColor(40);
        doc.text(ctx.analystName.trim(), MARGIN + 20, y);
        y += LINE_HEIGHT;
      }
      if (ctx.analysisDate?.trim()) {
        doc.setFontSize(8);
        doc.setTextColor(100);
        doc.text('Date:', MARGIN, y);
        doc.setTextColor(40);
        doc.text(ctx.analysisDate.trim(), MARGIN + 20, y);
        y += LINE_HEIGHT;
      }
    }

    if (ctx.organisation?.trim()) {
      doc.setFontSize(8);
      doc.setTextColor(100);
      doc.text('Organisation:', MARGIN, y);
      doc.setTextColor(40);
      doc.text(ctx.organisation.trim(), MARGIN + 27, y);
      y += LINE_HEIGHT;
    }

    if (ctx.caseReference?.trim()) {
      doc.setFontSize(8);
      doc.setTextColor(100);
      doc.text('Case Reference:', MARGIN, y);
      doc.setTextColor(40);
      doc.text(ctx.caseReference.trim(), MARGIN + 31, y);
      y += LINE_HEIGHT;
    }

    // Bottom rule
    y += 2;
    doc.setDrawColor(60);
    doc.setLineWidth(0.4);
    doc.line(MARGIN, y, PAGE_WIDTH - MARGIN, y);
    y += SECTION_GAP;
  }

  // ── Berkeley: Capture Environment ───────────────────────────
  if (reportFormat === 'berkeley') {
    heading('Capture Environment');

    // Mode label normalisation: 'archival' was retired 2026-04-22 and
    // aliased to 'deep' in the Rust backend. Render legacy archival
    // result records as "Deep" so the PDF doesn't claim a mode the
    // current build no longer offers — the analysis was the same.
    const berkeleyAnalysisMode = reportModeLabel(result.mode);

    const berkeleyDetectors: string[] = [];
    // Names from the shared table (VER-090).
    if (result.elaResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.ela);
    if (result.noiseResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.noise);
    if (result.copyMoveResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.copy_move);
    if (result.deepfakeResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.deepfake);
    if (result.nprResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.npr);
    if (result.jpegGhostResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.jpeg_ghost);
    if (result.segmentedElaResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.segmented_ela);
    if (result.shadowConsistencyResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.shadow_consistency);
    if (result.colourTemperatureResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.colour_temperature);
    if (result.spliceBoundaryResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.splice_boundary);
    if (result.clipResult) berkeleyDetectors.push(DETECTOR_ID_LABELS.clip);
    if (result.exifAnalysis) berkeleyDetectors.push(DETECTOR_ID_LABELS.exif_anomaly);
    if (result.c2paManifest !== undefined) berkeleyDetectors.push(DETECTOR_ID_LABELS.c2pa);

    row('Platform', `Jura Trace v${version}`);
    row('Analysis Mode', berkeleyAnalysisMode);
    row('Detectors Executed', berkeleyDetectors.length > 0 ? String(berkeleyDetectors.length) : '0');
    checkPage(10);
    doc.setFontSize(7);
    doc.setTextColor(60);
    const detList = doc.splitTextToSize(berkeleyDetectors.join(', ') || 'None', CONTENT_WIDTH - 2);
    doc.text(detList, MARGIN + 2, y);
    y += detList.length * 3 + 2;
    wrappedRowEarly('Where it ran', whereItRanText(result, meta.onlineLookups));
    y += SECTION_GAP;
  }

  // ── Summary ─────────────────────────────────────────────────
  heading('Summary');
  const trustPercent = scorePercent(result.overallTrust);
  row('File', meta.fileName);
  row('File Size', formatBytes(meta.fileSize));
  // B5: a PDF has no score. Its band comes from Content Credentials only.
  const documentMode = isDocumentMode(result);
  const noScore = noScoreKind(result);
  if (documentMode) {
    row('Result', `${noScoreHeadline(noScore)}, ${trustLevelLabel(result)}. No score.`);
  } else {
    row('Combined signal score', `${trustPercent} out of 100 (${trustLevelLabel(result)})`);
  }
  row('Source Type', result.sourceType);
  row('Content Type', result.contentType);
  if (result.aiGenerator) {
    row('AI Generator', result.aiGenerator);
  }
  // v1.3.0 A5 (BL-UX-007): say why a capped score is not higher.
  for (const line of scoreCapLines(result.scoreCaps)) {
    paragraph(line);
  }

  y += SECTION_GAP;

  // ── Document provenance (B5 document mode) ─────────────────
  // What a PDF records about itself, what document mode checked, and where
  // Help says what the Content Credentials check covers. No score.
  const docSection = documentReportSection(result);
  if (docSection) {
    heading(docSection.heading);
    paragraph(docSection.sentence);
    if (docSection.readError) paragraph(docSection.readError);
    for (const r of docSection.rows) wrappedRowEarly(r.label, r.value);
    if (docSection.producerNote) paragraph(docSection.producerNote, 7);
    // Title, the XMP record, redaction marks and signatures. People's names
    // (author, signer) are left out of the report by documentReportSection.
    for (const g of docSection.groups) {
      paragraph(g.heading);
      for (const r of g.rows) wrappedRowEarly(r.label, r.value);
      for (const line of g.lines) paragraph(line, 7);
    }
    paragraph(docSection.credentialsNote, 7);
    y += SECTION_GAP;
  }

  // ── Partial Analysis Notice (Niamh fix, 2026-05-12) ─────────
  // When fewer detectors ran than expected for this mode + content-type,
  // the report is provisional. The notice appears at the front of the
  // report — right after the Summary, before the analyst note — so a
  // solicitor / audit reviewer cannot accept the analysis without first
  // confirming the scope. Hidden when analysis ran to full expected scope.
  //
  // Backed by `result.detectorsRun` (S28-FU1, JTV-181) against
  // `expectedDetectors(mode, contentType)` from the codegen-stable
  // EXPECTED_DETECTORS_BY_MODE matrix.
  //
  // The watermark check is left out of both counts: it does not feed the
  // score, and it cannot run on some images (AVIF, HEIC, very small files),
  // so its absence does not make an analysis partial.
  const outOfScope = (id: string) => id === 'watermark';
  const expectedIdsForNotice = expectedDetectors(result.mode, result.contentType).filter((id) => !outOfScope(id));
  const expectedCount = expectedIdsForNotice.length;
  const actualCount = (result.detectorsRun ?? []).filter((id) => !outOfScope(id)).length;
  const failedNote = failedDetectorsNote(result.failedDetectors);
  // A PDF expects only the credential read, and a read error is reported in
  // the Document provenance section, so document mode never shows this
  // notice for a missing detector.
  const isPartialAnalysis =
    (!documentMode && expectedCount > 0 && actualCount < expectedCount) || failedNote !== null;
  const noticeModeLabel = reportModeLabel(result.mode);

  if (isPartialAnalysis) {
    const partialMsg =
      (actualCount < expectedCount
        ? `This analysis ran ${actualCount} of ${expectedCount} expected detectors for ` +
          `${result.contentType} content in ${noticeModeLabel} mode. ` +
          'The report is provisional. Detectors marked "Not run in this analysis" did ' +
          'not contribute. Re-run with full Analysis Engine availability before ' +
          'treating any verdict as definitive evidence.'
        : 'The report is provisional. Re-run with full Analysis Engine availability ' +
          'before treating any verdict as definitive evidence.') +
      (failedNote ? ` ${failedNote}` : '') +
      (result.verdict?.ceilingApplied === 'checksDidNotFinish' ? ` ${CHECKS_DID_NOT_FINISH_NOTE}` : '');
    doc.setFont('helvetica', 'normal');
    doc.setFontSize(8);
    const msgLines = doc.splitTextToSize(partialMsg, CONTENT_WIDTH - 6);
    const bannerH = Math.max(26, 12 + msgLines.length * 3.6);
    checkPage(bannerH + 4);
    const bannerY = y;
    doc.setFillColor(252, 232, 232);    // light cinnabar tint
    doc.setDrawColor(160, 60, 50);      // cinnabar border
    doc.setLineWidth(0.6);
    doc.rect(MARGIN, bannerY, CONTENT_WIDTH, bannerH, 'FD');

    doc.setFont('helvetica', 'bold');
    doc.setFontSize(10);
    doc.setTextColor(140, 35, 30);
    doc.text('PARTIAL ANALYSIS NOTICE', MARGIN + 3, bannerY + 6);

    doc.setFont('helvetica', 'normal');
    doc.setFontSize(8);
    doc.setTextColor(70, 25, 25);
    doc.text(msgLines, MARGIN + 3, bannerY + 11);

    doc.setTextColor(0);
    doc.setFont('helvetica', 'normal');
    y = bannerY + bannerH + SECTION_GAP;
  }

  // ── Analyst Notes (dedicated section — only when note is non-empty) ──
  if (meta.analystNote?.trim()) {
    heading('Analyst Notes');
    // Split on explicit newlines first, then word-wrap each paragraph
    const noteParas = meta.analystNote.trim().split(/\r?\n/);
    for (const para of noteParas) {
      const trimmed = para.trim();
      if (trimmed.length === 0) {
        // Blank line between paragraphs — add a small gap
        y += 3;
        continue;
      }
      checkPage(10);
      doc.setFontSize(8);
      doc.setTextColor(50);
      const wrappedLines = doc.splitTextToSize(trimmed, CONTENT_WIDTH);
      doc.text(wrappedLines, MARGIN, y);
      y += wrappedLines.length * (8 * 0.4) + 2;
    }
    y += SECTION_GAP;
  }

  // ── Berkeley: Evidence Integrity ────────────────────────────
  if (reportFormat === 'berkeley') {
    heading('Evidence Integrity');
    if (result.inputSha256) {
      row('Input SHA-256', result.inputSha256);
    } else {
      row('Input SHA-256', 'Not computed');
    }
    row('File Name', meta.fileName);
    row('File Size', formatBytes(meta.fileSize));
    row('MIME Type', result.contentType || 'Unknown');
    y += 2;
    paragraph(
      'Chain of custody: This file was analysed on the analyst\u2019s device using Jura Trace. ' +
      onlineLookupSentences(result, meta.onlineLookups) + ' ' +
      'The SHA-256 hash above can be used to check that any subsequent copy matches the file as analysed.',
      7
    );
    y += SECTION_GAP;
  }

  // ── C2PA Credentials ────────────────────────────────────────
  // Renders a label/value pair where the value wraps onto subsequent lines
  // if it exceeds the column width. Used for fields that can be arbitrarily
  // long (signer CN, claim generator, Table 4 status strings).
  function wrappedRow(labelText: string, valueText: string, colour?: Rgb) {
    checkPage(LINE_HEIGHT + 1);
    doc.setFontSize(8);
    doc.setTextColor(100);
    doc.text(labelText, MARGIN, y);
    doc.setFontSize(9);
    if (colour) doc.setTextColor(colour[0], colour[1], colour[2]);
    else doc.setTextColor(40);
    const valLines = doc.splitTextToSize(valueText, CONTENT_WIDTH - 45);
    doc.text(valLines, MARGIN + 45, y);
    doc.setTextColor(40);
    y += Math.max(LINE_HEIGHT, valLines.length * 4 + 1);
  }

  // Green / red / amber / neutral colour triples (pass / fail / warn / info),
  // and lapis for a credential this install made, as on the verify page.
  type Rgb = [number, number, number];
  const OK: Rgb = [91, 138, 95];
  const FAIL: Rgb = [205, 92, 92];
  const WARN: Rgb = [180, 140, 50];
  const INFO: Rgb = [140, 140, 140];
  const OWN: Rgb = [55, 99, 153];

  heading(DETECTOR_ID_LABELS.c2pa);
  if (result.c2paManifest) {
    const m = result.c2paManifest;
    // Provenance review A1: three values, so a credential from a signer on
    // no trust list never reads as a plain pass.
    const source = effectiveTrustSource(m);
    const trusted = signerTrusted(source);
    // The same seal decision as the verify page: green only when a trust
    // list vouches for the signer, lapis for this install's own credential,
    // amber for any other signer. The result's own flag comes first, as on
    // the page: a manifest that leaves part of the file unsigned is valid to
    // c2pa-rs but not to Trace.
    const sealValid = result.c2paValid ?? m.isValid;
    const seal = c2paSealState(sealValid, source, m.signedByThisInstall === true);
    const SEAL_COLOUR: Record<typeof seal, Rgb> = {
      valid: OK,
      own: OWN,
      untrusted: WARN,
      invalid: FAIL,
      none: INFO,
    };
    wrappedRow(
      'Status',
      c2paStatusText(sealValid === true, source, m.signedByThisInstall === true) ??
        C2PA_STATUS_INVALID,
      SEAL_COLOUR[seal],
    );
    // What was actually checked, stated separately from which network mode was
    // selected, because the two are independent and used to be conflated.
    //
    // This row previously read "Enhanced (OCSP/CRL + remote manifest fetch)".
    // No such check happens. c2pa.rs reduces the enhanced flag to a label
    // string, its own comment records that c2pa-rs 0.79 does not expose
    // revocation checking at the Reader level (since c2pa-rs 0.92 it checks a
    // stapled OCSP response offline, with fetching off; see revocationLine),
    // and the crate is compiled with
    // features = ["file_io"] so remote manifest fetching is not built in
    // either. C2PA verification is byte-identical in both modes. (From
    // v1.3.0, C3, Trace itself fetches credentials a file keeps online in
    // Enhanced mode; they are reported separately, never in
    // `c2paManifest`, so this section is unchanged.)
    //
    // That mattered more here than anywhere else in the product. A PDF is
    // saved, emailed, attached to case notes and handed to third parties, so
    // every report exported in Enhanced mode since April is a standing
    // artefact asserting a check that never ran. Screen text is corrected by
    // the next release; these cannot be recalled.
    //
    // BL-CLAIM-003. Wording approved by Paul 2026-09-06, decision D7(a).
    // Deliberately not deleted: a forensic report should say what was and was
    // not checked, and removing the line would leave the reader to assume.
    wrappedRow(
      'Provenance checks performed',
      (trusted
        ? 'Signing certificate chain checked against the trust lists held on this ' +
          'device: the signer is on one of them.'
        : source === 'none'
          ? 'Signing certificate chain checked against the trust lists held on this ' +
            'device: no trust list vouches for the signer, so the name in its ' +
            'certificate has not been checked by anyone.'
          : source === 'other'
            ? 'Signing certificate chain checked against the trust lists held on this ' +
              'device: it could not be matched to the C2PA or Interim trust list, so ' +
              'who signed cannot be confirmed.'
          : 'Signing certificate chain checked against the trust lists held on this ' +
            'device. This result does not record whether the signer is on one, so ' +
            'who signed cannot be confirmed.') +
        ' ' +
        revocationLine(m.validationChecks)
    );
    // v1.3.0 A2 (BL-C2PA-001): how current that trust list is.
    if (result.provenance?.trustListFetched) {
      wrappedRow('C2PA trust list fetched', result.provenance.trustListFetched);
    }
    // v1.3.0 A3 (BL-C2PA-002): which list vouches for the signer.
    const sourceLine = trustSourceLine(source);
    if (sourceLine) {
      wrappedRow('Trust list', sourceLine);
    }
    // B7, option 1: amber and neutral; the signer is still trusted.
    if (m.signedAfterInterimFreeze === true && sealValid === true) {
      wrappedRow('Interim Trust List', INTERIM_FREEZE_LINE, WARN);
    }
    if (m.verificationMode) {
      wrappedRow(
        'Network mode at time of check',
        (m.verificationMode === 'enhanced' ? 'Enhanced. ' : 'Standard (offline). ') +
          'This setting controls optional online features such as historical ' +
          'weather lookup, reverse image search and fetching credentials a file keeps online. ' +
          'It does not change how credentials carried in the file are checked.'
      );
    }
    // C2PA UX Rec v1.4 Table 5 consumer-friendly labels.
    if (m.appOrDevice) wrappedRow('App or device used', m.appOrDevice);
    if (m.signedBy) {
      const via = m.signedByIssuer ? ` (via ${m.signedByIssuer})` : '';
      wrappedRow(trusted ? 'Issued by' : 'Name in certificate', m.signedBy + via);
    } else if (m.claimGenerator && !m.appOrDevice) {
      // Fall back to claim generator only when no richer label is available.
      wrappedRow('App or device used', m.claimGenerator);
    }
    // signedAt comes from the trusted timestamp; its absence is a fact about
    // the seal, so the report states it rather than dropping the row (BL-CLAIM-004).
    wrappedRow(
      'Date',
      m.signedAt
        ? new Date(m.signedAt).toLocaleString('en-GB')
        : 'No trusted timestamp. This seal does not show when it was signed.',
    );
    if (m.format) wrappedRow('Format', m.format);
    if (m.title) wrappedRow('Title', m.title);

    // Validation summary — human-readable translation of the raw c2pa-rs
    // check codes, mirroring the verify page's L3 panel (v2 +page.svelte
    // lines 2563–2605). The old per-code dump was L4 content in an L3 section
    // and overflowed the page when codes were long.
    if (m.validationChecks && m.validationChecks.length > 0) {
      const checks = m.validationChecks;
      const has = (code: string, outcome: 'pass' | 'fail' | 'info') =>
        checks.some(c => c.code === code && c.outcome === outcome);

      const sigValid = has('claimSignature.validated', 'pass');
      const integrity = dataIntegrityState(checks, m.unsignedBytes);
      const tsValid =
        has('timeStamp.validated', 'pass') || has('timeStamp.trusted', 'pass');

      y += 3;
      checkPage(12);
      doc.setFontSize(8);
      doc.setTextColor(80);
      doc.text('Validation summary', MARGIN, y);
      y += LINE_HEIGHT;

      // ASCII marker instead of ✓/✗/⚠ — WinAnsi Helvetica (jsPDF default)
      // does not map U+2713/U+2717/U+26A0 and renders them as stray glyphs.
      // Colour still conveys the outcome.
      function summaryLine(
        marker: string,
        r: number, g: number, b: number,
        text: string,
      ) {
        checkPage(LINE_HEIGHT);
        doc.setFontSize(8);
        doc.setTextColor(r, g, b);
        doc.text(marker, MARGIN + 2, y);
        doc.setTextColor(50);
        const lines = doc.splitTextToSize(text, CONTENT_WIDTH - 14);
        doc.text(lines, MARGIN + 12, y);
        y += Math.max(LINE_HEIGHT, lines.length * 4);
      }

      // Provenance review follow-up: an intact signature is a plain pass
      // only when a trust list vouches for the signer.
      if (!sigValid) {
        summaryLine('[FAIL]', ...FAIL, C2PA_STATUS_INVALID);
      } else if (trusted) {
        summaryLine('[OK]', ...OK, 'Signature valid');
      } else if (m.signedByThisInstall === true) {
        summaryLine('[-]', ...OWN, OWN_INSTALL_SIGNATURE_LINE);
      } else {
        summaryLine('[!]', ...WARN, untrustedSignatureLine(source));
      }
      summaryLine(
        integrity === 'confirmed' ? '[OK]' : integrity === 'not-checked' ? '[-]' : '[FAIL]',
        ...(integrity === 'confirmed' ? OK : integrity === 'not-checked' ? INFO : FAIL),
        DATA_INTEGRITY_TEXT[integrity],
      );
      if (tsValid) {
        summaryLine('[OK]', ...OK, 'Timestamp signature valid');
      }
      if (m.cawgIdentity) {
        const failed = m.cawgIdentity.status === 'failed';
        summaryLine(
          failed ? '[FAIL]' : '[-]',
          ...(failed ? FAIL : INFO),
          CAWG_IDENTITY_TEXT[m.cawgIdentity.status],
        );
      }
    }

    // Assertions block — consumer-facing summary only. Structural hash
    // assertions (c2pa.hash.data*, c2pa.hash.multi-asset) are skipped here
    // because they dump hundreds of lines of base64/exclusion JSON that
    // belong in an L4 technical appendix, not the main report body.
    // The claim generator, actions, and creative-work assertions carry the
    // meaningful provenance information.
    if (m.assertions.length > 0) {
      const contentAssertions = m.assertions.filter(a => {
        const label = a.label;
        if (label.startsWith('c2pa.hash.')) return false;
        if (label === 'c2pa.claim.v2' || label === 'c2pa.claim') return false;
        return true;
      });
      if (contentAssertions.length > 0) {
        y += 3;
        checkPage(10);
        doc.setFontSize(8);
        doc.setTextColor(80);
        doc.text(`Assertions (${contentAssertions.length}):`, MARGIN, y);
        y += LINE_HEIGHT;
        for (const a of contentAssertions) {
          checkPage(LINE_HEIGHT * 2);
          doc.setFontSize(7);
          doc.setTextColor(70);
          doc.text(a.label, MARGIN + 2, y);
          y += 3.5;
          const valLines = doc.splitTextToSize(a.value, CONTENT_WIDTH - 4);
          doc.setTextColor(50);
          doc.text(valLines, MARGIN + 4, y);
          y += valLines.length * 3 + 1;
        }
      }
      const skipped = m.assertions.length - contentAssertions.length;
      if (skipped > 0) {
        checkPage(5);
        doc.setFontSize(6.5);
        doc.setFont('helvetica', 'italic');
        doc.setTextColor(120);
        doc.text(
          `${skipped} structural hash assertion${skipped === 1 ? '' : 's'} omitted from this summary (available via raw manifest export).`,
          MARGIN + 2, y,
        );
        doc.setFont('helvetica', 'normal');
        doc.setTextColor(40);
        y += 4;
      }
    }

    // Provenance chain
    if (result.c2paChain && result.c2paChain.ingredients.length > 0) {
      const chain = result.c2paChain;
      // Sub-heading
      y += 3;
      checkPage(10);
      doc.setFontSize(9);
      doc.setFont('helvetica', 'bold');
      doc.setTextColor(60);
      const countLabel = chain.manifestCount === 1 ? 'manifest' : 'manifests';
      doc.text(`Provenance Chain (${chain.manifestCount} ${countLabel})`, MARGIN, y);
      y += 5;
      doc.setFont('helvetica', 'normal');

      // C2PA action label mapping — imported from the shared v1.4 Table 3
      // module so this file cannot drift from the verify page. See
      // ui/src/lib/c2pa-labels.ts for the full list and spec references.

      function parseActionSummary(assertions: { label: string; value: string }[]): string {
        const actionsAssertion = assertions.find(
          a => a.label === 'c2pa.actions' || a.label === 'c2pa.actions.v2'
        );
        if (!actionsAssertion) return '';
        try {
          const parsed = JSON.parse(actionsAssertion.value) as { actions?: { action?: string }[] };
          const actions = parsed?.actions ?? [];
          if (actions.length === 0) return '';
          const labels = actions
            .map(a => a.action ? (C2PA_ACTION_LABELS[a.action] ?? C2PA_UNKNOWN_ACTION_LABEL) : '')
            .filter(Boolean);
          return labels.join(', ');
        } catch {
          return '';
        }
      }

      const allNodes = [chain.active, ...chain.ingredients];
      const lastIdx = allNodes.length - 1;

      for (let idx = 0; idx < allNodes.length; idx++) {
        const node = allNodes[idx];
        // Chain-position labels per C2PA UX Rec v1.4:
        //   "Active" — §5.3 and §5.4 ("the active manifest at the top")
        //   "Origin" — §5.4 and Figure 12 ("origin ingredients … at the bottom")
        // The spec does not prescribe a label for middle manifests (it assumes
        // they are collapsed under "N additional manifests" when chain >= 4).
        // For the uncollapsed middle case we use a neutral positional label
        // rather than inventing terminology like "Intermediate".
        const nodeLabel = idx === 0 ? 'Active'
          : idx === lastIdx ? 'Origin'
          : `Step ${idx} of ${lastIdx}`;

        const signer = node.signedBy ?? node.claimGenerator ?? 'Unknown';
        const dateStr = node.signedAt
          ? new Date(node.signedAt).toLocaleString('en-GB')
          : '\u2014';
        const actionSummary = parseActionSummary(node.assertions);
        // Provenance review A1: per node, "Issued by" and a plain "Valid"
        // only when a trust list vouches for that node's signer.
        const nodeTrusted = signerTrusted(effectiveTrustSource(node));
        const validStatus = node.isValid
          ? (node.validAtSigning ? 'Valid at signing' : 'Valid') +
            (nodeTrusted ? '' : ', signer not confirmed by a trust list')
          : C2PA_STATUS_INVALID;

        // Reserve enough space so a node never splits across a page break.
        // Each node uses: label (3.5) + Issued-by (up to 2 lines × 4) +
        // Date (5) + optional Action (up to 2 × 3.5) + Status (up to 2 × 4)
        // + separator (2) ≈ 30 mm worst case.
        checkPage(32);

        // Node label in bold
        doc.setFontSize(7);
        doc.setFont('helvetica', 'bold');
        doc.setTextColor(60);
        doc.text(nodeLabel, MARGIN + 2, y);
        y += 3.5;
        doc.setFont('helvetica', 'normal');

        // Local helper for wrapped label/value rows inside a chain node.
        const FIELD_X = MARGIN + 4;
        const VALUE_X = MARGIN + 24;
        const VALUE_W = CONTENT_WIDTH - (VALUE_X - MARGIN);
        function nodeRow(fieldLabel: string, valueText: string, colour?: [number, number, number]) {
          doc.setFontSize(7);
          doc.setTextColor(100);
          doc.text(fieldLabel, FIELD_X, y);
          if (colour) doc.setTextColor(colour[0], colour[1], colour[2]);
          else doc.setTextColor(40);
          const lines = doc.splitTextToSize(valueText, VALUE_W);
          doc.text(lines, VALUE_X, y);
          y += Math.max(LINE_HEIGHT, lines.length * 4);
          doc.setTextColor(40);
        }

        nodeRow(nodeTrusted ? 'Issued by:' : 'Name in certificate:', signer);
        nodeRow('Date:', dateStr);
        if (actionSummary) nodeRow('Action:', actionSummary);
        nodeRow(
          'Status:',
          validStatus,
          !node.isValid ? [205, 92, 92] : nodeTrusted ? [91, 138, 95] : [160, 110, 30],
        );

        // Hairline separator between nodes (not after last)
        if (idx < lastIdx) {
          doc.setDrawColor(220);
          doc.setLineWidth(0.1);
          doc.line(MARGIN + 2, y, PAGE_WIDTH - MARGIN - 2, y);
          y += 2;
        }
      }
    }

  } else if (result.credentials?.remoteUrl) {
    // C3: credentials kept online. The backend's sentence says whether they
    // were fetched and what they showed; they are never scored.
    paragraph(result.credentials.summary);
  } else if (result.c2paReadError) {
    // B5: the credentials could not be read, so this report cannot say
    // whether the file has any.
    paragraph(result.c2paReadError);
  } else {
    paragraph(
      'No C2PA provenance manifest found in this file.' +
        (result.contentType === 'image' ? ` ${NO_CREDENTIALS_NOTE}` : '')
    );
  }
  // Provenance review A5 follow-up: a shared copy has lost what could show
  // where it came from, so the report says what to ask for.
  if (looksLikeSharedCopy(result.credentials)) paragraph(SHARED_COPY_NOTE);
  // Video and audio only: a PDF's report points to Help instead (main, #386).
  const mediaConformanceNote = noScoreConformanceNote(noScore);
  if (mediaConformanceNote) paragraph(mediaConformanceNote, 7);
  y += SECTION_GAP;

  // ── EXIF Analysis ───────────────────────────────────────────
  if (result.exifAnalysis) {
    heading(DETECTOR_ID_LABELS.exif_anomaly);
    const exif = result.exifAnalysis;
    row('File details score', `${scorePercent(exif.trustScore)} out of 100`);
    row('Fields Populated', `${exif.fieldsPopulated} / ${exif.fieldsTotal}`);
    row('EXIF Present', exif.hasExif ? 'Yes' : 'No');

    // ── Thumbnail consistency ────────────────────────────────────
    // The outcome comes from thumbnailState(), not the engine's summary: a
    // preview that could not be decoded carries no measurement, and the
    // summary still called that a match (W48-17, 9 Dec 2026).
    const thumbState = thumbnailState(result.thumbnailCheck);
    if (thumbState !== 'none') {
      const outcome = { 'not-compared': 'Not compared', match: 'Matches', mismatch: 'Does not match' }[thumbState];
      row('Preview picture in the file', outcome);
      const numbers = thumbnailNumbers(result.thumbnailCheck);
      const detail = `${THUMBNAIL_LINES[thumbState]}${numbers ? ` Measured: ${numbers}.` : ''}`;
      checkPage(LINE_HEIGHT * 2);
      doc.setFontSize(7);
      doc.setTextColor(80);
      const summaryLines = doc.splitTextToSize(detail, CONTENT_WIDTH - 4);
      doc.text(summaryLines, MARGIN + 2, y);
      y += summaryLines.length * 3 + 1;
    }

    if (exif.findings.length > 0) {
      y += 2;
      doc.setFontSize(8);
      doc.setTextColor(80);
      doc.text(`Findings (${exif.findings.length}):`, MARGIN, y);
      y += LINE_HEIGHT;
      for (const f of exif.findings) {
        checkPage(LINE_HEIGHT * 2);
        doc.setFontSize(8);
        // The same words as the File details card, in place of [HIGH].
        const tone = findingTone(f);
        doc.setTextColor(tone === 'concern' ? 180 : 60);
        doc.text(`${FINDING_TONE_WORD[tone]}: ${tidy(f.title)}`, MARGIN + 2, y);
        y += 3.5;
        doc.setTextColor(80);
        const descLines = doc.splitTextToSize(tidy(f.description), CONTENT_WIDTH - 4);
        doc.setFontSize(7);
        doc.text(descLines, MARGIN + 4, y);
        y += descLines.length * 3 + 2;
      }
    }
    y += SECTION_GAP;
  }

  // ── AI label the file carries about itself (v1.3.1, WS-06b) ──
  // What the file says about itself. It is not part of the score. The
  // provider code is never written here, only its length.
  const aiLabel = aiLabelView(result);
  if (aiLabel) {
    heading(AI_LABEL_HEADING);
    paragraph(aiLabel.headline);
    if (aiLabel.agreement) paragraph(aiLabel.agreement);
    for (const line of aiLabel.details) paragraph(line, 7);
    y += SECTION_GAP;
  }

  // ── Forensic Analysis ───────────────────────────────────────
  const hasForensics = result.elaScore != null || result.noiseScore != null || result.copyMoveScore != null;
  if (hasForensics) {
    heading('Forensic Analysis');

    if (result.elaScore != null) {
      row('ELA score', `${scorePercent(result.elaScore)} out of 100`);
    }
    if (result.noiseScore != null) {
      row('Noise score', `${scorePercent(result.noiseScore)} out of 100`);
    }
    if (result.copyMoveScore != null) {
      row('Copy-move score', `${scorePercent(result.copyMoveScore)} out of 100`);
    }

    // Embed heatmap images (paths resolved via Tauri asset protocol).
    // Each stretched picture carries one line saying so: a report reader
    // has none of the on-screen guidance (review of 9 December 2026).
    const elaTooSmall = elaTooSmallToShow(result.elaResult);
    const heatmaps: { label: string; data?: string; note?: string }[] = [
      { label: 'ELA heatmap', data: elaTooSmall ? undefined : result.elaResult?.elaImageUrl, note: EXPORT_PICTURE_NOTES.ela },
      { label: 'Noise heatmap', data: result.noiseResult?.heatmapUrl, note: EXPORT_PICTURE_NOTES.noise },
      { label: 'Copy-move visualisation', data: result.copyMoveResult?.visualisationUrl },
      { label: `${DETECTOR_ID_LABELS.deepfake} heatmap`, data: result.deepfakeResult?.heatmapUrl, note: EXPORT_PICTURE_NOTES.deepfake },
    ];

    if (elaTooSmall) {
      checkPage(10);
      doc.setFontSize(8);
      doc.setTextColor(80);
      doc.text('ELA heatmap', MARGIN, y);
      y += 4;
      doc.setFontSize(7);
      doc.text(ELA_TOO_SMALL_NOTE, MARGIN, y);
      y += LINE_HEIGHT;
    }

    for (const hm of heatmaps) {
      if (!hm.data) continue;
      doc.setFontSize(7);
      const noteLines: string[] = hm.note ? doc.splitTextToSize(hm.note, CONTENT_WIDTH) : [];
      checkPage(65 + noteLines.length * 3.2);
      doc.setFontSize(8);
      doc.setTextColor(80);
      doc.text(hm.label, MARGIN, y);
      y += 4;
      try {
        const jpegDataUrl = await transcodePngToJpeg(hm.data);
        doc.addImage(jpegDataUrl, 'JPEG', MARGIN, y, CONTENT_WIDTH * 0.7, 55, undefined, 'FAST');
        y += 58;
        if (noteLines.length > 0) {
          doc.setFontSize(7);
          doc.setTextColor(80);
          doc.text(noteLines, MARGIN, y);
          y += noteLines.length * 3.2 + 2;
        }
      } catch {
        doc.setFontSize(7);
        doc.setTextColor(120);
        doc.text('(Image could not be embedded)', MARGIN, y);
        y += LINE_HEIGHT;
      }
    }
    y += SECTION_GAP;
  }

  // ── AI Generation Detection ─────────────────────────────────
  if (result.deepfakeResult) {
    heading(DETECTOR_ID_LABELS.deepfake);
    const df = result.deepfakeResult;
    row('Score', `${scorePercent(df.score)} out of 100`);
    row('Confidence', df.confidence);
    row('Suspicious', df.suspicious ? 'Yes' : 'No');

    if (df.watermarks && df.watermarks.length > 0) {
      y += 2;
      doc.setFontSize(8);
      doc.setTextColor(80);
      doc.text('Watermarks detected:', MARGIN, y);
      y += LINE_HEIGHT;
      for (const wm of df.watermarks) {
        checkPage(LINE_HEIGHT);
        row(wm.watermarkType, `${wm.detected ? 'Detected' : 'Not detected'} (${scorePercent(wm.confidence)} out of 100)`);
      }
    }

    if (df.signals.length > 0) {
      y += 2;
      doc.setFontSize(8);
      doc.setTextColor(80);
      doc.text(`Signals (${df.signals.filter(s => s.triggered).length} of ${df.signals.length} triggered):`, MARGIN, y);
      y += LINE_HEIGHT;
      for (const s of df.signals) {
        checkPage(LINE_HEIGHT);
        doc.setFontSize(7);
        doc.setTextColor(s.triggered ? 160 : 100);
        doc.text(
          `${s.triggered ? '+' : '-'} ${s.name} (weight: ${s.weight.toFixed(1)})`,
          MARGIN + 2, y
        );
        y += 3.5;
      }
    }
    y += SECTION_GAP;
  }

  // Video Frame Analysis section removed — videoFramesResult not
  // populated by backend. Video deepfake per-frame scores still render
  // in the Video Deepfake section above.

  // Compute once here — used both in the signal-scores section below
  // and in the Methodology block further down.
  const hasAuthoritativeList = !!(result.detectorsRun && result.detectorsRun.length > 0);

  // ── Forensic Signal Scores ───────────────────────────────────
  // Determine which primary and regional detector results are present
  const hasAnySignalScores =
    result.elaResult != null ||
    result.noiseResult != null ||
    result.copyMoveResult != null ||
    result.deepfakeResult != null ||
    result.nprResult != null ||
    result.jpegGhostResult != null;

  const hasRegionalScores =
    result.segmentedElaResult != null ||
    result.shadowConsistencyResult != null ||
    result.colourTemperatureResult != null ||
    result.spliceBoundaryResult != null;

  // When we have the authoritative detectors-run list, also show rows for
  // any detector that was expected but did not run (labelled explicitly).
  const detRunSet = hasAuthoritativeList
    ? new Set(result.detectorsRun!)
    : null;
  const expDetectors = hasAuthoritativeList
    ? new Set(expectedDetectors(result.mode, result.contentType))
    : new Set<string>();

  // A detector row should appear if: (a) the result field is populated, OR
  // (b) it is expected for the mode/content-type but absent from detectorsRun.
  function shouldShowRow(id: string, resultPresent: boolean): boolean {
    if (resultPresent) return true;
    if (detRunSet && expDetectors.has(id) && !detRunSet.has(id)) return true;
    return false;
  }

  function isNotRun(id: string, resultPresent: boolean): boolean {
    if (!detRunSet) return false; // legacy — never force not-run label
    return expDetectors.has(id) && !detRunSet.has(id) && !resultPresent;
  }

  const showEla       = shouldShowRow('ela',               result.elaResult != null);
  const showNoise     = shouldShowRow('noise',             result.noiseResult != null);
  const showCopyMove  = shouldShowRow('copy_move',         result.copyMoveResult != null);
  const showDeepfake  = shouldShowRow('deepfake',          result.deepfakeResult != null);
  const showNpr       = shouldShowRow('npr',               result.nprResult != null);
  const showJpegGhost = shouldShowRow('jpeg_ghost',        result.jpegGhostResult != null);
  const showSegEla    = shouldShowRow('segmented_ela',     result.segmentedElaResult != null);
  const showShadow    = shouldShowRow('shadow_consistency',result.shadowConsistencyResult != null);
  const showColTemp   = shouldShowRow('colour_temperature',result.colourTemperatureResult != null);
  const showSplice    = shouldShowRow('splice_boundary',   result.spliceBoundaryResult != null);

  const hasPrimaryRows  = showEla || showNoise || showCopyMove || showDeepfake || showNpr || showJpegGhost;
  const hasRegionalRows = showSegEla || showShadow || showColTemp || showSplice;

  if (hasPrimaryRows || hasRegionalRows || hasAnySignalScores || hasRegionalScores) {
    heading('Forensic Signal Scores');

    paragraph(
      'Raw numerical scores from each detector (range 0.00 to 1.00, normalised). ' +
      'A score at or above the listed threshold triggers a \u201cFlagged\u201d status. ' +
      'Detectors without a fixed published threshold are marked with a dash and use their own internal suspicious flag instead. ' +
      '\u201cNot run in this analysis\u201d indicates the detector was expected for this mode and content type but did not produce a result.',
      7
    );
    y += 2;
  }

  if (hasPrimaryRows || hasAnySignalScores) {
    signalTableHeader();

    if (showEla) {
      signalTableRow(
        DETECTOR_ID_LABELS.ela,
        result.elaResult?.score,
        DETECTOR_THRESHOLDS.ela,
        result.elaResult?.suspicious,
        isNotRun('ela', result.elaResult != null)
      );
    }
    if (showNoise) {
      signalTableRow(
        DETECTOR_ID_LABELS.noise,
        result.noiseResult?.score,
        DETECTOR_THRESHOLDS.noise,
        result.noiseResult?.suspicious,
        isNotRun('noise', result.noiseResult != null)
      );
    }
    if (showCopyMove) {
      signalTableRow(
        DETECTOR_ID_LABELS.copy_move,
        result.copyMoveResult?.score,
        DETECTOR_THRESHOLDS.copyMove,
        result.copyMoveResult?.suspicious,
        isNotRun('copy_move', result.copyMoveResult != null)
      );
    }
    if (showDeepfake) {
      signalTableRow(
        DETECTOR_ID_LABELS.deepfake,
        result.deepfakeResult?.score,
        DETECTOR_THRESHOLDS.deepfake,
        result.deepfakeResult?.suspicious,
        isNotRun('deepfake', result.deepfakeResult != null)
      );
    }
    if (showNpr) {
      signalTableRow(
        DETECTOR_ID_LABELS.npr,
        result.nprResult?.score,
        DETECTOR_THRESHOLDS.npr,
        result.nprResult?.suspicious,
        isNotRun('npr', result.nprResult != null)
      );
    }
    if (showJpegGhost) {
      signalTableRow(
        DETECTOR_ID_LABELS.jpeg_ghost,
        result.jpegGhostResult?.score,
        DETECTOR_THRESHOLDS.jpegGhost,
        result.jpegGhostResult?.suspicious,
        isNotRun('jpeg_ghost', result.jpegGhostResult != null)
      );
      // Experimental weight note — ADR DEC-2026-04-09-001 / backlog item #11.
      // The 0.5× weight is a cross-review consensus value, not empirically
      // calibrated (S28-FU9: synthetic corpus could not exercise detector).
      checkPage(5);
      doc.setFontSize(6.5);
      doc.setFont('helvetica', 'italic');
      doc.setTextColor(120);
      doc.text(
        'Experimental weight (0.5\u00D7). Calibration tracked against a commercial-cleared ' +
        'splice benchmark. See methodology disclosure for current calibration state.',
        COL_DETECTOR + 2, y
      );
      doc.setFont('helvetica', 'normal');
      doc.setTextColor(40);
      y += 4;
    }

    y += 2;

    // Legacy footer — shown only when detectorsRun is absent, so we cannot
    // distinguish "ran and returned null" from "never ran in this mode".
    if (!hasAuthoritativeList) {
      checkPage(8);
      doc.setFontSize(7);
      doc.setFont('helvetica', 'italic');
      doc.setTextColor(120);
      const legacyNote = 'Older check record. Detector lineup inferred from result fields. ' +
        'Regenerate in this build for an authoritative list.';
      const legacyLines = doc.splitTextToSize(legacyNote, CONTENT_WIDTH);
      doc.text(legacyLines, MARGIN, y);
      y += legacyLines.length * 3 + 2;
      doc.setFont('helvetica', 'normal');
      doc.setTextColor(40);
    }
  }

  // Regional Analysis subsection (deep mode only; legacy archival aliased to deep)
  if (hasRegionalRows || hasRegionalScores) {
    checkPage(12);
    doc.setFontSize(9);
    doc.setFont('helvetica', 'bold');
    doc.setTextColor(60);
    doc.text('Regional Analysis Scores', MARGIN, y);
    y += 5;
    doc.setFont('helvetica', 'normal');

    signalTableHeader();

    if (showSegEla) {
      signalTableRow(
        DETECTOR_ID_LABELS.segmented_ela,
        result.segmentedElaResult?.score,
        null,
        result.segmentedElaResult?.suspicious,
        isNotRun('segmented_ela', result.segmentedElaResult != null)
      );
    }
    if (showShadow) {
      signalTableRow(
        DETECTOR_ID_LABELS.shadow_consistency,
        result.shadowConsistencyResult?.score,
        null,
        result.shadowConsistencyResult?.suspicious,
        isNotRun('shadow_consistency', result.shadowConsistencyResult != null)
      );
    }
    if (showColTemp) {
      signalTableRow(
        DETECTOR_ID_LABELS.colour_temperature,
        result.colourTemperatureResult?.score,
        null,
        result.colourTemperatureResult?.suspicious,
        isNotRun('colour_temperature', result.colourTemperatureResult != null)
      );
    }
    if (showSplice) {
      signalTableRow(
        DETECTOR_ID_LABELS.splice_boundary,
        result.spliceBoundaryResult?.score,
        null,
        result.spliceBoundaryResult?.suspicious,
        isNotRun('splice_boundary', result.spliceBoundaryResult != null)
      );
    }

    y += 2;
  }

  if (hasPrimaryRows || hasRegionalRows || hasAnySignalScores || hasRegionalScores) {
    y += SECTION_GAP;
  }

  // ── Methodology ─────────────────────────────────────────────
  heading('Methodology');

  // Structured pipeline metadata block. 'archival' was retired
  // 2026-04-22 and aliased to 'deep' in the Rust backend; render
  // legacy records as "Deep" rather than naming a mode the current
  // build no longer offers.
  const modeLabel = reportModeLabel(result.mode);

  // Build the list of detectors that actually ran.
  //
  // Prefer the authoritative `result.detectorsRun` list provided by the
  // Rust backend (Sprint 28 S28-FU1 — matches the schema v6 `detectors_run`
  // DB column). This avoids the previous "infer from *Result field
  // population" approach that couldn't distinguish "ran and returned null"
  // from "never ran in this build / mode". Fall back to the legacy
  // inference path when an older sidecar version (pre-FU1) returns a
  // result without the new field, so this file stays compatible with
  // case exports loaded from older DB rows.
  // (hasAuthoritativeList is declared earlier, before the signal-scores section.)
  let detectorsRun: string[];
  if (hasAuthoritativeList) {
    detectorsRun = result.detectorsRun!.map(
      (id) => DETECTOR_ID_LABELS[id] ?? id,
    );
  } else {
    // Legacy inference path for pre-S28-FU1 results.
    detectorsRun = [];
    if (result.elaResult) detectorsRun.push(DETECTOR_ID_LABELS.ela);
    if (result.noiseResult) detectorsRun.push(DETECTOR_ID_LABELS.noise);
    if (result.copyMoveResult) detectorsRun.push(DETECTOR_ID_LABELS.copy_move);
    if (result.deepfakeResult) detectorsRun.push(DETECTOR_ID_LABELS.deepfake);
    if (result.nprResult) detectorsRun.push(DETECTOR_ID_LABELS.npr);
    if (result.jpegGhostResult) detectorsRun.push(DETECTOR_ID_LABELS.jpeg_ghost);
    if (result.segmentedElaResult) detectorsRun.push(DETECTOR_ID_LABELS.segmented_ela);
    if (result.shadowConsistencyResult) detectorsRun.push(DETECTOR_ID_LABELS.shadow_consistency);
    if (result.colourTemperatureResult) detectorsRun.push(DETECTOR_ID_LABELS.colour_temperature);
    if (result.spliceBoundaryResult) detectorsRun.push(DETECTOR_ID_LABELS.splice_boundary);
    if (result.clipResult) detectorsRun.push(DETECTOR_ID_LABELS.clip);
    if (result.exifAnalysis) detectorsRun.push(DETECTOR_ID_LABELS.exif_anomaly);
    if (result.c2paManifest !== undefined) detectorsRun.push(DETECTOR_ID_LABELS.c2pa);
  }

  const detectorsRunText = detectorsRun.length > 0 ? detectorsRun.join(', ') : 'None recorded';

  // Model version labels
  const classifierModel = result.deepfakeResult?.classifierAvailable
    ? 'GBM v4 (AUC 0.9868) + AI image comparison (CLIP, PE-Core and Community Forensics features) ensemble'
    : 'Heuristic only';
  const clipModel = result.clipResult
    ? 'ViT-B/32 (open_clip)'
    : 'Not available';

  // Use MethodologyRecord from the backend when available, fall back to
  // locally-computed values for results from older pipeline versions.
  const meth = result.methodology;
  const pipelineVer = meth?.pipelineVersion ?? version;
  const sidecarVer = meth?.sidecarVersion ?? null;
  const classifierHash = meth?.classifierModelHash
    ? meth.classifierModelHash.substring(0, 12) + '…'
    : null;
  const analysedAtIso = meth?.analysedAt
    ? new Date(meth.analysedAt).toISOString()
    : new Date(meta.analysedAt).toISOString();

  // Analysis-completeness label — explicit X-of-Y disclosure for solicitor /
  // audit-reviewer use. The Partial Analysis Notice banner above carries the
  // prominent warning; this row carries the structured value for traceability.
  const completenessLabel = expectedCount > 0
    ? `${actualCount} of ${expectedCount} expected${isPartialAnalysis ? ' (partial)' : ''}`
    : `${actualCount} (expected count not derivable for this content type)`;

  // Trust-formula row updated 2026-05-22 after the doc-drift audit. The
  // earlier "40% EXIF + 60% forensic" string was a Berkeley Protocol (para. 210(b))
  // reproducibility risk: the code uses 20/80 (reduced from 40/60 after a
  // security audit). The new copy walks the actual algorithm shape so a
  // reviewer with the open-source AGPL source can trace any number printed
  // in this PDF back to the function that produced it. Full breakdown:
  // src-tauri/src/verify/trust.rs::compute_trust.
  const trustFormulaText =
    'Forensic signal analysis (primary, worst-case across pixel-level detectors). ' +
    'EXIF metadata consistency (corroborating, capped at 20% weight). ' +
    'C2PA provenance adjustment (+0.10 valid manifest, -0.25 self-declared AI). ' +
    'Composite-evidence cap at 0.55 when two regional detectors agree. ' +
    'AI classifier ceiling (synthetic-high 0.25, synthetic-medium 0.35, ' +
    'synthetic-low 0.45, inconclusive 0.55). Full algorithm published under ' +
    'AGPL-3.0 in src-tauri/src/verify/trust.rs::compute_trust.';

  // B5: a PDF has no score, so it gets the band rule instead of the trust
  // formula, and no classifier or CLIP rows (neither ran).
  const metaRows: [string, string][] = documentMode ? [
    ['Jura Trace version', `v${pipelineVer}`],
    ['Analysis mode', noScore === 'pdf' ? `${DOCUMENT_MODE_HEADLINE} (PDF)` : `${noScoreHeadline(noScore)} (${noScore})`],
    ['Analysis completeness', completenessLabel],
    ['Band rule', noScoreBandRule(noScore)],
    ['Detectors run', detectorsRunText],
    ['Analysis date', analysedAtIso],
  ] : [
    ['Jura Trace version', `v${pipelineVer}`],
    ...(sidecarVer ? [['Analysis Engine version', sidecarVer] as [string, string]] : []),
    ['Analysis mode', modeLabel],
    ['Analysis completeness', completenessLabel],
    ['Trust formula', trustFormulaText],
    ['Content Credentials', 'Valid manifest from a signer on the C2PA or Interim trust list: +0.10 trust signal. A valid manifest from any other signer, this install\u2019s own certificate included, adds nothing. A manifest or XMP that declares AI generation lowers the score by 0.25 instead.'],
    [DETECTOR_ID_LABELS.deepfake, classifierModel + (classifierHash ? ` (${classifierHash})` : '')],
    [DETECTOR_ID_LABELS.clip, clipModel],
    ['Detectors run', detectorsRunText],
    ['Analysis date', analysedAtIso],
  ];

  // Estimate height needed: 6 rows × 5 mm plus 2 mm padding each side
  checkPage(metaRows.length * 6 + 6);

  // Light box around the metadata block
  const boxStartY = y - 2;
  // Render rows first so we know the actual height consumed
  const boxContentStartY = y;
  doc.setDrawColor(200);
  doc.setLineWidth(0.2);

  for (const [k, v] of metaRows) {
    checkPage(LINE_HEIGHT);
    doc.setFont('helvetica', 'bold');
    doc.setFontSize(7);
    doc.setTextColor(80);
    doc.text(`${k}:`, MARGIN + 2, y);
    doc.setFont('helvetica', 'normal');
    doc.setTextColor(40);
    // Word-wrap long values (the detectors list in particular can overflow)
    const valueLines = doc.splitTextToSize(v, CONTENT_WIDTH - 42);
    doc.text(valueLines, MARGIN + 40, y);
    y += valueLines.length > 1 ? valueLines.length * 4 : LINE_HEIGHT;
  }

  y += 3;
  // Now draw the box retrospectively around the content we just rendered
  doc.rect(MARGIN, boxStartY, CONTENT_WIDTH, y - boxContentStartY + 4);

  // Inline disclaimer
  y += 3;
  checkPage(10);
  doc.setFontSize(7);
  doc.setFont('helvetica', 'italic');
  doc.setTextColor(100);
  const inlineDisclaimer =
    'This report was made by Jura Trace, free software from Jura Labs CIC for checking an image on your own computer. ' +
    'Its results are evidence for a person to weigh, not a finding of fact. ' +
    'See juralabs.org/methodology for full documentation.';
  const idLines = doc.splitTextToSize(inlineDisclaimer, CONTENT_WIDTH);
  doc.text(idLines, MARGIN, y);
  y += idLines.length * 3 + 2;
  doc.setFont('helvetica', 'normal');

  y += SECTION_GAP;

  // ── Methodology Disclosure (detector descriptions with citations) ────────
  heading('Methodology Disclosure');
  if (documentMode) {
    paragraph('The techniques below that examine images did not run on this file.', 7);
  }

  // Each entry pairs a description with an optional citation key from DETECTOR_CITATIONS.
  const methodologyEntries: { text: string; citationKey?: string }[] = [
    {
      text: `${DETECTOR_ID_LABELS.ela}: Recompresses the image at a fixed JPEG quality and measures pixel-level differences. Regions with inconsistent compression artefacts may indicate editing.`,
      citationKey: 'ela',
    },
    {
      text: `${DETECTOR_ID_LABELS.noise}: ${NOISE_METHOD}`,
      citationKey: 'noise',
    },
    {
      text: `${DETECTOR_ID_LABELS.copy_move}: ${COPY_MOVE_METHOD}`,
      citationKey: 'copyMove',
    },
    {
      text: `${DETECTOR_ID_LABELS.deepfake} and ${DETECTOR_ID_LABELS.clip}: ${AI_CHECKS_METHOD}`,
      citationKey: 'deepfake',
    },
    {
      text: `${DETECTOR_ID_LABELS.npr}: Analyses statistical correlations between adjacent pixels in horizontal, vertical, and diagonal directions. AI-generated images often exhibit atypical inter-pixel dependencies.`,
      citationKey: 'npr',
    },
    {
      text: `${DETECTOR_ID_LABELS.jpeg_ghost}: Recompresses the image across multiple JPEG quality levels and identifies regions that deviate significantly from a consistent quality history, suggesting prior manipulation.`,
      citationKey: 'jpegGhost',
    },
    {
      text: `${DETECTOR_ID_LABELS.segmented_ela}: Divides the image into an 8x8 grid and computes per-region ELA scores. High inter-region variance suggests inconsistent editing or compositing.`,
      citationKey: 'segmentedEla',
    },
    {
      text: `${DETECTOR_ID_LABELS.shadow_consistency}: Estimates the dominant light direction in each image region using gradient analysis. Significant directional inconsistencies between regions suggest compositing.`,
      citationKey: 'shadowConsistency',
    },
    {
      text: `${DETECTOR_ID_LABELS.colour_temperature}: Segments the image in CIELAB colour space and measures per-region colour temperature. Abrupt temperature changes across regions can indicate splicing.`,
      citationKey: 'colourTemperature',
    },
    {
      text: `${DETECTOR_ID_LABELS.splice_boundary}: Applies three complementary edge detectors (JPEG grid alignment, noise asymmetry, feathering patterns) at grid junctions to locate compositing boundaries.`,
      citationKey: 'spliceBoundary',
    },
    {
      text: `${DETECTOR_ID_LABELS.exif_anomaly}: Checks embedded metadata for consistency, completeness, and known manipulation patterns. Missing or contradictory metadata reduces trust.`,
      citationKey: 'exifAnomaly',
    },
    {
      text:
        `${DETECTOR_ID_LABELS.c2pa}: Reads the signed Content Credentials embedded in the file and checks them against the C2PA Technical Specification, version 2.2.` +
        (noScoreConformanceNote(noScore) ? ` ${noScoreConformanceNote(noScore)}` : ''),
      citationKey: 'c2pa',
    },
    {
      text: `The checks ran on the user\u2019s device. ${onlineLookupSentences(result, meta.onlineLookups)}`,
    },
  ];

  for (const entry of methodologyEntries) {
    paragraph(entry.text, 7);
    if (entry.citationKey) {
      const baseCit = DETECTOR_CITATIONS[entry.citationKey];
      // For a PDF the specification is cited as the reference read, not as
      // something the file or the tool conforms to.
      const cit =
        baseCit && documentMode && entry.citationKey === 'c2pa'
          ? { ...baseCit, prefix: 'Specification' }
          : baseCit;
      if (cit) {
        checkPage(5);
        doc.setFontSize(6.5);
        doc.setFont('helvetica', 'italic');
        doc.setTextColor(120);
        const citText = `${cit.prefix ? `${cit.prefix}: ` : ''}${cit.authors} (${cit.year}). ${cit.paper}.`;
        const citLines = doc.splitTextToSize(citText, CONTENT_WIDTH - 4);
        doc.text(citLines, MARGIN + 4, y);
        y += citLines.length * 3 + 1;
        doc.setFont('helvetica', 'normal');
        doc.setTextColor(60);
      }
    }
    y += 1;
  }

  // ── References ──────────────────────────────────────────────────────────
  // Full bibliography of all cited works, sorted alphabetically by first author surname.
  y += SECTION_GAP;
  heading('References');

  // Build sorted bibliography from all entries that carry a citation.
  const citedKeys = methodologyEntries
    .filter(e => e.citationKey)
    .map(e => e.citationKey as string);
  // Deduplicate by citation content, not key: distinct detectors may share a
  // reference (e.g. ELA and Segmented ELA both cite Krawetz 2007) and must
  // not produce duplicate bibliography entries.
  const uniqueKeys = [...new Set(citedKeys)];
  const seenWorks = new Set<string>();
  const uniqueWorks = uniqueKeys
    .map(k => ({ key: k, cit: DETECTOR_CITATIONS[k] }))
    .filter(e => !!e.cit)
    .filter(e => {
      const id = `${e.cit.authors}|${e.cit.year}|${e.cit.paper}`;
      if (seenWorks.has(id)) return false;
      seenWorks.add(id);
      return true;
    });

  // Sort by author surname (first word before comma or space).
  const sorted = uniqueWorks
    .sort((a, b) => {
      const surnameA = a.cit.authors.split(/[,\s]/)[0].toLowerCase();
      const surnameB = b.cit.authors.split(/[,\s]/)[0].toLowerCase();
      if (surnameA < surnameB) return -1;
      if (surnameA > surnameB) return 1;
      return a.cit.year - b.cit.year;
    });

  // Number sequentially for easy cross-referencing.
  for (let i = 0; i < sorted.length; i++) {
    const { cit } = sorted[i];
    const refText = `[${i + 1}] ${cit.authors} (${cit.year}). ${cit.paper}.`;
    checkPage(8);
    doc.setFontSize(7);
    doc.setFont('helvetica', 'normal');
    doc.setTextColor(50);
    const refLines = doc.splitTextToSize(refText, CONTENT_WIDTH);
    doc.text(refLines, MARGIN, y);
    y += refLines.length * 3.5 + 1;
  }

  // ── Signals caveat ──────────────────────────────────────────
  y += SECTION_GAP;
  checkPage(10);
  doc.setFontSize(7);
  doc.setTextColor(120);
  const signalsCaveat = 'Jura Trace reports signs found in the file and its provenance. On their own they do not show whether the file is real or where it came from.';
  const signalsCaveatLines = doc.splitTextToSize(signalsCaveat, CONTENT_WIDTH);
  doc.text(signalsCaveatLines, MARGIN, y);
  y += signalsCaveatLines.length * 3 + 2;

  // ── Disclaimer ──────────────────────────────────────────────
  y += SECTION_GAP;
  checkPage(15);
  doc.setFontSize(7);
  doc.setTextColor(120);
  const disclaimer = 'This report is generated by automated analysis tools and should be interpreted by qualified professionals. Results are indicative, not conclusive. To the maximum extent permitted by law, and consistent with the AGPL-3.0-or-later "no warranty" provisions, Jura Labs CIC excludes liability for indirect, consequential, or special losses arising from decisions made based on this report. Liability for death, personal injury, fraud or other matters that cannot lawfully be excluded is not affected.';
  const disclaimerLines = doc.splitTextToSize(disclaimer, CONTENT_WIDTH);
  doc.text(disclaimerLines, MARGIN, y);
  y += disclaimerLines.length * 3 + 2;

  // ── Berkeley: Known Limitations ───────────────────────────
  if (reportFormat === 'berkeley') {
    y += SECTION_GAP;
    heading('Known Limitations');
    const limitations = [
      '\u2022 JPEG recompression: Repeated JPEG saving at different quality levels can introduce artefacts that mimic manipulation. ELA and JPEG Ghost detectors are particularly sensitive to this.',
      '\u2022 Screenshots and re-encoded media: Screen captures, social media re-uploads, and messaging app compression destroy forensic signals, reducing detector reliability.',
      '\u2022 No Content Credentials: most images have none. A missing credential tells you nothing either way.',
      '\u2022 Probabilistic scores: All detector outputs are statistical estimates, not binary determinations. Scores near thresholds should be interpreted with caution and corroborated by other evidence.',
      '\u2022 Regional detector false flags: Segmented ELA, shadow consistency, colour temperature, and splice boundary detectors can produce false positives on images with natural lighting variation, complex scenes, or intentional artistic editing.',
    ];
    for (const text of limitations) {
      paragraph(text, 7);
      y += 1;
    }

    // ── Berkeley: Formal Analyst Declaration ──────────────────
    y += SECTION_GAP;
    heading('Analyst Declaration');

    doc.setDrawColor(60);
    doc.setLineWidth(0.3);
    doc.line(MARGIN, y, PAGE_WIDTH - MARGIN, y);
    y += 5;

    const declarantName = ctx?.analystName?.trim() || '[Name not provided]';
    const declarantOrg = ctx?.organisation?.trim() || '[Organisation not provided]';

    paragraph(
      `I, ${declarantName}, of ${declarantOrg}, declare that:`,
      8
    );
    y += 2;

    const declarations = [
      '1. The analysis documented in this report was conducted using the methodology described herein, following the principles of the Berkeley Protocol on Digital Open Source Investigations (2020).',
      `2. The checks in this report were run on my device using Jura Trace. ${onlineLookupSentences(result, meta.onlineLookups)}`,
      '3. The scores and bands in this report come from automated checks. They are estimates, and do not settle whether the file is real or was edited.',
      '4. I am aware of the known limitations of these tools as documented in this report, and I have taken these limitations into account in forming any opinions expressed in the analyst notes.',
    ];

    for (const decl of declarations) {
      paragraph(decl, 7);
      y += 2;
    }

    y += 4;
    // Signature lines
    doc.setFontSize(8);
    doc.setTextColor(80);
    doc.text('Signed: ___________________________________', MARGIN, y);
    y += LINE_HEIGHT + 2;
    doc.text('Date: ___________________________________', MARGIN, y);
    y += LINE_HEIGHT;

    doc.setDrawColor(60);
    doc.setLineWidth(0.3);
    doc.line(MARGIN, y + 2, PAGE_WIDTH - MARGIN, y + 2);

    // ── Berkeley: Appendix — Tool Versions ────────────────────
    y += SECTION_GAP + 4;
    heading('Appendix: Tool Versions');

    // Berkeley Protocol paras 25 and 210(b) ask for replicable methods, so we print identifiers, not marketing version
    // strings. The classifier is identified by the SHA-256 hash of the model file
    // captured in MethodologyRecord at verification time — a legally defensible
    // fingerprint that cannot go stale as models are retrained.
    const berkeleyClassifier = result.deepfakeResult?.classifierAvailable
      ? result.methodology?.classifierModelHash
        ? `GBM classifier (SHA-256: ${result.methodology.classifierModelHash.substring(0, 16)}…)`
        : 'GBM classifier (hash unavailable)'
      : 'Heuristic only';
    const berkeleyClip = result.clipResult
      ? 'ViT-B/32 (open_clip)'
      : 'Not available';

    const toolVersions: [string, string][] = [
      ['Jura Trace', `v${version}`],
      ['Report format', 'Berkeley Protocol (2020)'],
      [DETECTOR_ID_LABELS.deepfake, berkeleyClassifier],
      [DETECTOR_ID_LABELS.clip, berkeleyClip],
      ['C2PA library', 'c2pa-rs (Rust)'],
      ['Perceptual hashing', 'image_hasher (aHash, dHash, pHash)'],
      ['ML sidecar', 'Python 3.13 + FastAPI'],
      ['Report generator', 'jsPDF (client-side)'],
    ];

    for (const [k, v] of toolVersions) {
      checkPage(LINE_HEIGHT);
      label(k);
      value(v);
    }
  }

  addFooter();

  return doc.output('blob');
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
