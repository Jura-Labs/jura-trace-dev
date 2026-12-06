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

// ── What each check does (W48-17 P10) ────────────────────────────────
/**
 * One line per check, shared by the "How was this analysed?" panel and the
 * finding details (VER-057 wording, moved from MethodologyPanel.svelte).
 */
export const CHECK_DESCRIPTIONS = {
  exif_anomaly:
    'Reads the camera metadata and looks for gaps, contradictions and signs of editing software.',
  c2pa:
    'Reads the Content Credentials in the file, if there are any, and checks their signature.',
  watermark:
    'Looks for an invisible TrustMark watermark of the kind the Protect page adds.',
  ela:
    'Saves the image again at a known JPEG quality and compares the two. Areas that change more than the rest may have been edited.',
  noise:
    'Measures the fine grain (noise) in each block of the image. Areas that do not match the rest may have been pasted in or painted over.',
  copy_move:
    'Looks for areas copied from one part of the image to another. It matches SIFT features, keeps pairs that fit a consistent shift, rotation or scaling, and groups them into regions.',
  deepfake:
    'One of two AI checks: a classifier trained on image measurements. It gives a score.',
  clip:
    'The other AI check: a comparison with known AI images. It gives a score.',
  jpeg_ghost:
    'Saves the image again at many JPEG qualities. Areas with a different saving history may have been pasted in.',
  segmented_ela:
    'Runs error level analysis on each square of an 8 by 8 grid and compares the squares.',
  colour_temperature:
    'Measures the colour of the light in each area. Sudden changes can mean parts came from different photos.',
  dct:
    'Looks at the 8 by 8 pixel blocks that JPEG uses, for blocks that do not match the rest. Not part of the score.',
  fourier:
    'Looks for repeating patterns in the image frequencies, which some AI tools leave. Not part of the score.',
  npr:
    'Compares neighbouring pixels for patterns that AI image tools leave when they enlarge an image.',
  shadow_consistency:
    'Estimates where the light comes from in each area. Shadows that point different ways can mean parts were combined.',
  splice_boundary:
    'Looks for the edges left where two images were joined.',
} as const;

export type CheckId = keyof typeof CHECK_DESCRIPTIONS;

/**
 * What a finding means, per check: what was checked, what a flag means,
 * what nothing flagged means, and its limits. Approved as written by Paul,
 * 6 Dec 2026 (new_wording_for_review.md section 3). The lines never say
 * what the file is.
 */
export interface CheckMeaning {
  checked: string;
  flagged: string;
  clear: string;
  limits: string;
}

export const CHECK_MEANINGS: Record<CheckId, CheckMeaning> = {
  c2pa: {
    checked: 'Whether the file carries Content Credentials (the C2PA standard), whether their signature is intact, and whether the signer is on a trust list.',
    flagged: 'The signature failed, or the signer could not be confirmed, or the credentials say AI was used, so read the summary before relying on them.',
    clear: 'The file has not changed since it was signed, and the signer is on a trust list or is this computer.',
    limits: 'Credentials show how a file says it was made, not that what it shows happened. Most files have none, and their absence tells you nothing.',
  },
  watermark: {
    checked: 'Whether the image carries an invisible Jura Trace watermark (TrustMark) that matches its own credentials or a file marked on this computer.',
    flagged: 'This image carries a watermark that this computer or the file\'s credentials recorded. Compare the two pictures, because a watermark can be copied onto another image.',
    clear: 'No watermark was found, which tells you nothing either way.',
    limits: 'It only reads watermarks of the kind Jura Trace adds, and heavy cropping, rotation or screenshots often remove them.',
  },
  exif_anomaly: {
    checked: 'The camera details stored in the file (make, model, dates, settings, location, software) and whether they fit together.',
    flagged: 'Something does not fit, such as an editing or AI tool named in the file, dates in the wrong order, or a size that differs from the image.',
    clear: 'The file names a camera and its details fit together.',
    limits: 'Anyone can edit these details, and sharing apps usually remove them, so missing details are common and not a sign of editing.',
  },
  ela: {
    checked: 'Jura Trace saved the image again as a JPEG at quality 90 and compared it with the file, area by area.',
    flagged: 'Some areas changed more than the rest when saved again, which can happen when part of an image was edited.',
    clear: 'The image responded evenly to being saved again.',
    limits: 'Ordinary changes such as cropping, contrast changes or saving in another format can raise this reading on an image with no other edits.',
  },
  noise: {
    checked: 'The fine grain (noise) in each 32 by 32 pixel block, compared with the rest of the image.',
    flagged: 'Some blocks have grain that does not match the rest, which can happen when an area was pasted in or painted over.',
    clear: 'The grain is much the same across the image.',
    limits: 'Heavy JPEG compression, portrait blur or the camera\'s own noise reduction can make the grain uneven without any edit.',
  },
  copy_move: {
    checked: 'Whether parts of the image appear twice, by matching small distinctive points across the image.',
    flagged: 'Groups of matching points suggest one area may have been copied to another place in the same image.',
    clear: 'No repeated area was found.',
    limits: 'Repeating textures such as brickwork, fabric or leaves, and very symmetrical subjects, can match without any edit.',
  },
  jpeg_ghost: {
    checked: 'Jura Trace saved the image again at qualities from 50 to 95 and found, for each 16 by 16 block, which quality fits it best.',
    flagged: 'Some blocks fit a different quality from the rest, which can mean they came from another JPEG.',
    clear: 'The blocks share one saving history.',
    limits: 'It runs on JPEG files only, and an image saved many times during ordinary work can show the same pattern.',
  },
  segmented_ela: {
    checked: 'Error level analysis on each square of an 8 by 8 grid, compared with the other squares.',
    flagged: 'Several neighbouring squares stand out together, which can mark an area that was pasted in.',
    clear: 'No group of squares stood out.',
    limits: 'Text, logos, watermarks and sharp graphics in a photo often make squares stand out without any edit.',
  },
  colour_temperature: {
    checked: 'The colour of the light in each square of a 4 by 4 grid, compared with the whole image.',
    flagged: 'A group of squares has a clearly different colour cast, which can happen when parts came from different photos.',
    clear: 'The colour of the light is much the same across the image.',
    limits: 'Mixed light, such as a person indoors near a window, or a landscape at sunrise, can change the colour across a photo with no edit.',
  },
  deepfake: {
    checked: 'A classifier trained on measurements of camera photos and AI images (colour, grain, detail and compression) gave this image a score.',
    flagged: 'The image has patterns often seen in AI images.',
    clear: 'Looks like a camera photo to this check.',
    limits: 'It is weaker on shared, resized or heavily edited copies, and images from AI tools it was not trained on can be missed.',
  },
  clip: {
    checked: 'Image recognition models described the image, and a small classifier compared that description with camera photos and AI images it was trained on.',
    flagged: 'The image is closer to the AI images than to the camera photos.',
    clear: 'Looks like a camera photo to this check.',
    limits: 'It is weaker on shared or resized copies, it is not used for screenshots, scans or documents, and images from AI tools it was not trained on can be missed.',
  },
  npr: {
    checked: 'How each pixel relates to its neighbours, looking for the even patterns some AI tools leave when they enlarge an image.',
    flagged: 'The pixel patterns are closer to those often left by AI tools.',
    clear: 'The pixel patterns are closer to those of a camera.',
    limits: 'Strong resizing, heavy sharpening or strong noise reduction can change the pixel patterns of a camera photo enough to flag it. It is a set of fixed rules, not a trained model.',
  },
  shadow_consistency: {
    checked: 'Which way the light seems to fall in each area, estimated from the brightness changes in that area.',
    flagged: 'Some areas seem lit from a very different direction, which can happen when parts were combined.',
    clear: 'The light seems to fall the same way across the image.',
    limits: 'Several light sources, overcast light and shiny surfaces can make the light seem to fall different ways in a photo with no edit.',
  },
  splice_boundary: {
    checked: 'Edges where three signs of joining appear together: alignment with the JPEG block grid, different grain on each side, and a smoothed edge.',
    flagged: 'Some edges show all three signs, which can mark where two images were joined.',
    clear: 'No edge showed all three signs.',
    limits: 'Sharp natural edges, such as a person against a bright sky, can show one or two of the signs without any edit. Careful joins can avoid all three.',
  },
  dct: {
    checked: 'The 8 by 8 pixel blocks that JPEG uses, for blocks compressed differently from the rest.',
    flagged: 'Some blocks seem compressed differently, which can happen when parts came from another image.',
    clear: 'The blocks look compressed the same way.',
    limits: 'It does not change the score. Images that were cropped and saved again, or built from tiles by a website, can show this without any edit.',
  },
  fourier: {
    checked: 'Repeating patterns in the image\'s frequencies.',
    flagged: 'There are repeating patterns, which some AI tools leave, but so do screens, scans and enlarging.',
    clear: 'No strong repeating pattern was found.',
    limits: 'It does not change the score. Scans, photos through patterned glass or fabric, and screenshots of grids or tables can trigger it.',
  },
};

/** The method line and citation key for each check, where there is one. */
export const CHECK_METHOD: Partial<Record<CheckId, { method?: string; citation?: string }>> = {
  exif_anomaly: { citation: 'exifAnomaly' },
  c2pa: { citation: 'c2pa' },
  watermark: { citation: 'watermark' },
  ela: { citation: 'ela' },
  noise: { method: NOISE_METHOD, citation: 'noise' },
  copy_move: { method: COPY_MOVE_METHOD, citation: 'copyMove' },
  jpeg_ghost: { citation: 'jpegGhost' },
  segmented_ela: { citation: 'segmentedEla' },
  colour_temperature: { citation: 'colourTemperature' },
  deepfake: { method: AI_CHECKS_METHOD, citation: 'deepfake' },
  clip: { method: AI_CHECKS_METHOD, citation: 'univfd' },
  npr: { citation: 'npr' },
  shadow_consistency: { citation: 'shadowConsistency' },
  splice_boundary: { citation: 'spliceBoundary' },
};

/** "Krawetz, N. (2007). Paper title." with any prefix. */
export function citationText(c: Citation): string {
  return `${c.prefix ? c.prefix + ' ' : ''}${c.authors} (${c.year}). ${c.paper}.`;
}
