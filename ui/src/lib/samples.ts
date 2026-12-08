// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The practice images shipped with the app (BL-UX-006, Paul 1 Dec 2026: all
 * four ship, and "Try a sample image" opens the AI image first).
 *
 * The notes follow the practice pack's readme.txt, without its approximate
 * scores, so they stay true if a model changes.
 */

import type { SampleImage } from './api';

export const FIRST_SAMPLE: SampleImage = 'ai-generated-openai.png';

export interface SampleInfo {
  name: SampleImage;
  /** Short label for the "try another" links. */
  label: string;
  /** What the image is and what it teaches, shown above its result. */
  note: string;
}

export const SAMPLES: SampleInfo[] = [
  {
    name: 'ai-generated-openai.png',
    label: 'AI image with Content Credentials',
    note:
      "Practice image: made with OpenAI's image model. It carries valid Content Credentials that say it was made with AI. A valid credential tells you where an image came from, not that it is a real photograph.",
  },
  {
    name: 'resaved-uncertain.jpg',
    label: 'Re-saved photo',
    note:
      'Practice image: the camera photo, made smaller and re-saved the way a messaging app would, with its metadata removed. Re-saving weakens the signals the checks rely on, so "Uncertain" here is not a finding against the picture. Where you can, check the original file.',
  },
  {
    name: 'camera-photo.jpg',
    label: 'Camera photo',
    note:
      'Practice image: a photo taken on a Google Pixel 8, with location and serial numbers removed and the camera details kept. This is what a file straight from a camera looks like.',
  },
  {
    name: 'jura-trace-signed.jpg',
    label: 'Photo signed with Jura Trace',
    note:
      'Practice image: the camera photo, signed with Jura Trace in Local Signing mode. Other tools may call the signer untrusted, because the certificate is made on your own computer and is not on a shared trust list. That does not mean the signature failed.',
  },
];

export function sampleInfo(name: string | null | undefined): SampleInfo | null {
  return SAMPLES.find((s) => s.name === name) ?? null;
}
