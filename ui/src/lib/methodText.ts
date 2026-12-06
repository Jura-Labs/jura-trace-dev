// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Method sentences, citations and online-lookup wording shared by the PDF
 * report, the case ZIP and the methodology panel. Kept apart from pdf.ts so
 * the panel and the ZIP do not load jsPDF (copy review, W48-17).
 */

import type { VerificationResult } from './types';

/** An optional online feature that sent something about the file elsewhere. */
export type OnlineLookup = 'weather' | 'reverse-image-search';

const LOOKUP_SHORT: Record<OnlineLookup | 'url', string> = {
  url: 'download from a web address',
  weather: 'weather lookup (Open-Meteo)',
  'reverse-image-search': 'reverse image search (Google Cloud Vision)',
};

const LOOKUP_SENTENCE: Record<OnlineLookup | 'url', string> = {
  url: 'The file was downloaded from a web address.',
  weather: 'The photo\u2019s location and date were sent to Open-Meteo for a weather lookup.',
  'reverse-image-search': 'A copy of the image was sent to Google Cloud Vision for a reverse image search.',
};

function lookupsUsed(
  result: Pick<VerificationResult, 'sourceType'>,
  lookups: readonly OnlineLookup[] | undefined,
): (OnlineLookup | 'url')[] {
  const used: (OnlineLookup | 'url')[] = result.sourceType === 'url' ? ['url'] : [];
  for (const l of lookups ?? []) if (!used.includes(l)) used.push(l);
  return used;
}

/** The "Where it ran" value (VER-083). */
export function whereItRanText(
  result: Pick<VerificationResult, 'sourceType'>,
  lookups: readonly OnlineLookup[] | undefined,
): string {
  const used = lookupsUsed(result, lookups);
  const list = used.map((u) => LOOKUP_SHORT[u]).join(', ');
  if (lookups === undefined) {
    return 'On this computer. ' +
      (used.length > 0 ? `Online lookups used: ${list}. ` : '') +
      'Weather lookups and reverse image searches are not recorded in this report.';
  }
  return `On this computer. Online lookups used: ${used.length > 0 ? list : 'none'}`;
}

/**
 * What left this computer, in sentences (VER-083, VER-084). Says "nothing"
 * only when the caller has said which lookups ran.
 */
export function onlineLookupSentences(
  result: Pick<VerificationResult, 'sourceType'>,
  lookups: readonly OnlineLookup[] | undefined,
): string {
  const used = lookupsUsed(result, lookups);
  const parts = used.map((u) => LOOKUP_SENTENCE[u]);
  if (lookups === undefined) {
    parts.push('This report does not record whether a weather lookup or reverse image search was used.');
  } else if (used.length === 0) {
    parts.push('No copy of the file was sent to any online service.');
  }
  return parts.join(' ');
}

// ── Academic citations for each detector ─────────────────────────────────
// Cited in the Methodology Disclosure section and the References appendix.
// Keys match the detector description entries in methodologyEntries below.
export interface Citation {
  paper: string;
  authors: string;
  year: number;
  /**
   * Fidelity prefix rendered before the inline citation so the report never
   * implies we implement a paper we only follow loosely:
   * 'Adapted from' = our implementation diverges materially from the paper;
   * 'Informed by'  = the paper motivates a simpler heuristic;
   * 'Conforms to'  = a standard/specification, not a paper.
   * Absent = the citation describes the implemented method.
   */
  prefix?: string;
}

export const DETECTOR_CITATIONS: Record<string, Citation> = {
  ela:               { paper: 'A Picture\'s Worth: Digital Image Analysis and Forensics', authors: 'Krawetz, N.', year: 2007 },
  noise:             { paper: 'Using Noise Inconsistencies for Blind Image Forensics', authors: 'Mahdian, B. & Saic, S.', year: 2009 },
  copyMove:          { paper: 'Distinctive Image Features from Scale-Invariant Keypoints', authors: 'Lowe, D.G.', year: 2004 },
  deepfake:          { paper: 'Greedy Function Approximation: A Gradient Boosting Machine', authors: 'Friedman, J.H.', year: 2001 },
  clipDetect:        { paper: 'Towards Universal Fake Image Detectors that Generalise Across Generative Models', authors: 'Ojha, U. et al.', year: 2023 },
  univfd:            { paper: 'Towards Universal Fake Image Detectors that Generalise Across Generative Models', authors: 'Ojha, U. et al.', year: 2023 },
  jpegGhost:         { paper: 'Exposing Digital Forgeries from JPEG Ghosts', authors: 'Farid, H.', year: 2009 },
  segmentedEla:      { paper: 'A Picture\'s Worth: Digital Image Analysis and Forensics', authors: 'Krawetz, N.', year: 2007, prefix: 'Regional application of' },
  shadowConsistency: { paper: 'Exposing Photo Manipulation with Inconsistent Shadows', authors: "Kee, E., O'Brien, J.F. & Farid, H.", year: 2013, prefix: 'Adapted from' },
  colourTemperature: { paper: 'Exposing Digital Image Forgeries by Illuminant Color Classification', authors: 'de Carvalho, T.J. et al.', year: 2013, prefix: 'Informed by' },
  spliceBoundary:    { paper: 'Multi-signal splice boundary heuristic ensemble (no external citation)', authors: 'Jura Trace', year: 2026 },
  npr:               { paper: 'Rethinking the Up-Sampling Operations in CNN-based Generative Network for Generalizable Deepfake Detection', authors: 'Tan, C. et al.', year: 2024, prefix: 'Adapted from' },
  c2pa:              { paper: 'C2PA Technical Specification, version 2.2', authors: 'Coalition for Content Provenance and Authenticity', year: 2024, prefix: 'Conforms to' },
  watermark:         { paper: 'TrustMark: Universal Watermarking for Arbitrary Resolution Images', authors: 'Bui, T., Agarwal, S. & Collomosse, J.', year: 2023 },
  exifAnomaly:       { paper: 'Exchangeable image file format for digital still cameras: Exif Version 3.0 (CIPA DC-008-2023) and IPTC Photo Metadata Standard', authors: 'Camera & Imaging Products Association, JEITA & IPTC', year: 2023, prefix: 'Conforms to' },
};

// ── Method sentences shared by this report and the ZIP's methodology.txt ──
// One wording for both (VER-058, VER-087). Copy-move uses SIFT with RANSAC:
// sidecar/app/services/copy_move.py:113 (cv2.SIFT_create).
export const NOISE_METHOD =
  'Divides the image into blocks and measures variance in each. Inconsistent noise patterns across blocks can indicate splicing or inpainting.';
export const COPY_MOVE_METHOD =
  'Matches SIFT features within the image, keeps only pairs that fit a consistent shift, rotation or scaling (RANSAC), and groups them into regions (DBSCAN). The score rises with the share of the image those regions cover; two or more regions suggest content has been cloned from one area to another.';
export const AI_CHECKS_METHOD =
  'Two AI checks, each giving its own score. The AI classifier is GBM v4, an 80-feature gradient-boosted classifier on hand-engineered forensic features (AUC 0.9868). ' +
  'The AI image comparison is a logistic regression on image features from three encoders (CLIP ViT-B/32, PE-Core-B16 and Community Forensics ViT-S/16), trained on the v10 training set plus images from 2026 generators; its results will be published with v1.3.0. ' +
  'Both run independently and the result reflects their combined output.';
