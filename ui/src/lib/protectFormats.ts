// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Which dropped files the Protect page takes, and what it says about the
 * rest (v1.3.0).
 *
 * Signing follows the formats in Jura Trace's C2PA conformance listing:
 * JPEG, PNG, TIFF and WebP. BMP can be watermarked but not signed. HEIC and
 * AVIF join the library for fingerprinting, decoded by the Analysis Engine,
 * and are neither signed nor watermarked. Any other file is refused at the
 * drop, before it is imported, with a sentence that
 * says where to take it. Whether the Check page reads a file comes from
 * `$lib/supportedFormats`, so this page never offers a Check it cannot do.
 *
 * Extension based, like `supportedFormats`: a routing gate, not a security
 * boundary. The backend reads the bytes and refuses to sign anything outside
 * the four formats whatever the name says.
 */
import { isSupportedFile } from './supportedFormats';

/**
 * Extensions the Protect page imports: the four it signs, BMP for
 * watermarking, and HEIC and AVIF for fingerprinting.
 */
export const PROTECT_EXTENSIONS = ['jpg', 'jpeg', 'png', 'tif', 'tiff', 'webp', 'bmp', 'heic', 'heif', 'avif'] as const;

/** Drop zone text. */
export const PROTECT_DROP_HINT =
  'You can protect JPEG, PNG, TIFF and WebP images. BMP images can be watermarked but not signed. ' +
  'HEIC and AVIF images can be added for fingerprinting but not signed. ' +
  'PDF files can be checked on the Check page, but not protected.';

/** A HEIC or AVIF row while the Analysis Engine is not running yet. */
export const FINGERPRINT_WAITING = 'Fingerprinting waits for the Analysis Engine.';

/**
 * The line a HEIC or AVIF row carries, or `null` for any other file. The
 * MIME type is read from the file's bytes on import; the extension is the
 * fallback.
 */
export function fingerprintOnlyNote(asset: { mimeType: string; fileName: string }): string | null {
  const ext = extensionOf(asset.fileName);
  if (asset.mimeType === 'image/avif' || (asset.mimeType === '' && ext === 'avif')) {
    return 'AVIF files can be fingerprinted but not signed or watermarked.';
  }
  if (['image/heic', 'image/heif'].includes(asset.mimeType) || (asset.mimeType === '' && ['heic', 'heif'].includes(ext))) {
    return 'HEIC files can be fingerprinted but not signed or watermarked.';
  }
  return null;
}

export const PROTECT_IMAGES_ONLY = 'Jura Trace protects images only.';

function extensionOf(nameOrPath: string): string {
  const base = nameOrPath.split(/[\\/]/).pop() ?? '';
  const lastDot = base.lastIndexOf('.');
  if (lastDot <= 0) return '';
  return base.slice(lastDot + 1).toLowerCase();
}

function fileNameOf(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

/** True when the Protect page imports this file. */
export function isProtectable(nameOrPath: string): boolean {
  return (PROTECT_EXTENSIONS as readonly string[]).includes(extensionOf(nameOrPath));
}

export interface RefusedFile {
  filePath: string;
  fileName: string;
  /** The Check page reads it, so the refusal offers to open it there. */
  checkable: boolean;
}

export interface ProtectRefusal {
  message: string;
  files: RefusedFile[];
}

/** Split dropped paths into those to import and those refused. */
export function splitProtectable(paths: string[]): { accepted: string[]; refused: RefusedFile[] } {
  const accepted: string[] = [];
  const refused: RefusedFile[] = [];
  for (const p of paths) {
    if (isProtectable(p)) accepted.push(p);
    else refused.push({ filePath: p, fileName: fileNameOf(p), checkable: isSupportedFile(p) });
  }
  return { accepted, refused };
}

/** What to say about the refused files, or `null` when nothing was refused. */
export function protectRefusal(refused: RefusedFile[]): ProtectRefusal | null {
  if (refused.length === 0) return null;
  const checkable = refused.filter((f) => f.checkable);
  if (checkable.length === 0) return { message: PROTECT_IMAGES_ONLY, files: [] };
  let where: string;
  if (refused.length > 1) where = 'You can still check these files on the Check page.';
  else if (extensionOf(refused[0].fileName) === 'pdf') where = 'You can still check this PDF on the Check page.';
  else where = 'You can still check this file on the Check page.';
  if (checkable.length < refused.length) {
    where = 'You can still check some of these files on the Check page.';
  }
  return { message: `${PROTECT_IMAGES_ONLY} ${where}`, files: checkable };
}
