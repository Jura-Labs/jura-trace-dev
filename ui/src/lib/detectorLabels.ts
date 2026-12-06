// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Stable detector ID vocabulary and display-name labels.
 *
 * IDs are permanent and must not change across builds — they are stored in
 * the SQLite `detectors_run` column (schema v6) and embedded in ZIP case
 * exports. Labels may change but IDs are the canonical reference.
 *
 * Vocabulary mirrors `src-tauri/src/lib.rs` `detectors_run_list`.
 */
export const DETECTOR_ID_LABELS: Record<string, string> = {
  exif_anomaly:       'Camera metadata',
  c2pa:               'Content Credentials',
  ela:                'Error level analysis (ELA)',
  noise:              'Noise analysis',
  copy_move:          'Copy-move check',
  deepfake:           'AI classifier',
  jpeg_ghost:         'JPEG ghost',
  segmented_ela:      'Regional ELA',
  colour_temperature: 'Colour temperature',
  clip:               'AI image comparison',
  watermark:          'Watermark',
  dct:                'DCT analysis',
  fourier:            'Fourier analysis',
  video_deepfake:     'Video AI check',
  transcription:      'Audio and video transcription',
  // On-demand checks: only populated when the user starts them from the results
  npr:                'Neighbouring pixels (on demand)',
  shadow_consistency: 'Shadow consistency (on demand)',
  splice_boundary:    'Splice boundary (on demand)',
};

/**
 * Short names for the Signal Map, where space is tight. Same words as
 * DETECTOR_ID_LABELS, shortened only where needed (copy review, VER-090).
 */
export const DETECTOR_SHORT_LABELS: Record<string, string> = {
  exif_anomaly:       'Metadata',
  c2pa:               'Content Credentials',
  watermark:          'Watermark',
  ela:                'ELA',
  noise:              'Noise',
  copy_move:          'Copy-move',
  jpeg_ghost:         'JPEG ghost',
  segmented_ela:      'Regional ELA',
  colour_temperature: 'Colour temperature',
  shadow_consistency: 'Shadow',
  splice_boundary:    'Splice',
  npr:                'Neighbouring pixels',
  deepfake:           'AI classifier',
  clip:               'AI image comparison',
};
