# SPDX-License-Identifier: AGPL-3.0-or-later

"""Decode a HEIC or AVIF picture to PNG, so the app can fingerprint it (v1.3.0).

The app makes perceptual fingerprints in Rust with the `image` crate, which
reads neither HEIC nor AVIF. The sidecar already ships readers for both
(pillow-heif, and pillow-avif-plugin with Pillow's own AVIF support), so it
turns the picture into PNG pixels and the app runs its usual fingerprint
code on them. The fingerprints are then made the same way as for a JPEG or
PNG copy of the same picture, which is what Check compares them with.

Memory: one picture per request, and the app sends one at a time. A
picture over MAX_PIXELS is refused before it is decoded, so a 12 MP photo
needs about 36 MB for its pixels plus the PNG it becomes.
"""

from __future__ import annotations

import io

from PIL import Image

# 64 MP: well above any phone camera (48 MP sensors save 12 or 48 MP), and
# a decoded RGB picture of this size is under 200 MB.
MAX_PIXELS = 64_000_000

# Only these are decoded here; every other format is read by the app itself.
ALLOWED_FORMATS = {"HEIF", "AVIF"}

_openers_registered = False


def _register_openers() -> None:
    """Register the HEIC and AVIF readers once. Safe to call repeatedly."""
    global _openers_registered
    if _openers_registered:
        return
    try:
        import pillow_heif  # noqa: PLC0415

        pillow_heif.register_heif_opener()
    except ImportError:
        pass
    try:
        import pillow_avif  # noqa: F401,PLC0415
    except ImportError:
        pass
    _openers_registered = True


class DecodeRefused(ValueError):
    """The bytes are not a HEIC or AVIF picture this endpoint decodes."""


def decode_to_png(image_bytes: bytes, max_pixels: int = MAX_PIXELS) -> bytes:
    """Return the picture in `image_bytes` as PNG bytes.

    Raises DecodeRefused for a format other than HEIC/HEIF or AVIF, for a
    picture over `max_pixels`, or for bytes that cannot be read.
    """
    _register_openers()
    try:
        img = Image.open(io.BytesIO(image_bytes))
    except Exception as exc:  # noqa: BLE001 - any reader error is a refusal
        raise DecodeRefused(f"cannot read the picture: {exc}") from exc
    try:
        if img.format not in ALLOWED_FORMATS:
            raise DecodeRefused(f"{img.format} is not decoded here")
        width, height = img.size
        if width * height > max_pixels:
            raise DecodeRefused(
                f"picture is {width}x{height}, over the {max_pixels} pixel limit"
            )
        img.load()
        if img.mode not in ("RGB", "RGBA", "L", "LA"):
            img = img.convert("RGBA" if "A" in img.getbands() else "RGB")
        buf = io.BytesIO()
        # Fast compression: the PNG lives only until the app has hashed it.
        img.save(buf, format="PNG", compress_level=1)
        return buf.getvalue()
    finally:
        img.close()
