# SPDX-License-Identifier: AGPL-3.0-or-later

"""
TrustMark-Q on whole files: what goes in and comes out besides the pixels.

``codec`` works on bare RGB. A real file also has an orientation tag, a
colour profile, transparency and camera metadata, and dropping any of them
changes the picture or what Trace later says about it. So:

- The image is turned upright (EXIF orientation applied) before marking, and
  the copy is written with no orientation tag. Reading does the same, so a
  copy that a later tool re-tags is still read the right way up.
- The ICC colour profile is copied as it is for RGB images. A greyscale or
  CMYK image becomes RGB, so it is converted through its profile to sRGB
  and the copy is left untagged.
- Transparency is kept: the mark goes into the colour channels and the alpha
  channel is put back unchanged.
- EXIF is copied, minus the orientation tag. It was in the original already;
  removing it is the job of the privacy check before signing, not of the
  watermark.
- A JPEG (without transparency) stays a JPEG at quality 95, which the mark
  survives with room to spare (it was tested at quality 70). Anything else
  becomes PNG, and ``converted`` says so, so the app can tell the user the
  copy is in another format and probably larger.
"""

from __future__ import annotations

import io
from dataclasses import dataclass

from PIL import Image, ImageOps

from . import codec

JPEG_QUALITY = 95
MIN_SIDE = 256  # the model's view; upstream gives about 150 px as a floor
_ORIENTATION = 0x0112


class UnreadableImage(ValueError):
    """The bytes are not an image Pillow can open."""


def _open(image_bytes: bytes) -> Image.Image:
    try:
        img = Image.open(io.BytesIO(image_bytes))
        img.load()
    except Exception as exc:  # noqa: BLE001 - any decode failure is a bad upload
        raise UnreadableImage("Could not read the image") from exc
    return img


def _has_alpha(img: Image.Image) -> bool:
    return "A" in img.getbands() or (img.mode == "P" and "transparency" in img.info)


def _to_srgb(img: Image.Image, icc: bytes) -> Image.Image:
    from PIL import ImageCms

    target = "RGBA" if _has_alpha(img) else "RGB"
    try:
        src = ImageCms.ImageCmsProfile(io.BytesIO(icc))
        return ImageCms.profileToProfile(
            img, src, ImageCms.createProfile("sRGB"), outputMode=target
        )
    except Exception:  # noqa: BLE001 - a profile that does not fit the pixels
        return img.convert(target)


@dataclass(frozen=True)
class MarkedFile:
    data: bytes
    format: str  # "jpeg" or "png"
    converted: bool  # the copy's format differs from the original's
    # PSNR in dB of the marked pixels against the upright source pixels,
    # measured before the copy is encoded: it measures the mark, not the
    # JPEG re-save. None when the pixels did not change at all.
    psnr: float | None = None
    # The mark covers only the centred square (long side over twice the
    # short side): see codec.centre_only.
    centre_only: bool = False


def embed_file(
    image_bytes: bytes, data_bits: str, strength: float = codec.DEFAULT_STRENGTH
) -> MarkedFile:
    original = _open(image_bytes)
    source_format = (original.format or "").upper()
    icc = original.info.get("icc_profile")
    # Turn upright first: exif_transpose reads the orientation tag from the
    # same EXIF object we then edit.
    upright = ImageOps.exif_transpose(original)
    if icc and upright.mode not in ("RGB", "RGBA"):
        # The copy is RGB, so a greyscale or CMYK profile no longer fits.
        # Convert through the profile to sRGB and write the copy untagged
        # (untagged is read as sRGB); without a usable profile, drop it.
        upright = _to_srgb(upright, icc)
        icc = None
    if min(upright.size) < MIN_SIDE:
        raise ValueError(
            f"image is too small to mark: the shorter side must be at least {MIN_SIDE} px"
        )
    exif = Image.Exif()
    exif.load(original.getexif().tobytes())
    if _ORIENTATION in exif:
        del exif[_ORIENTATION]
    alpha = upright.convert("RGBA").getchannel("A") if _has_alpha(upright) else None

    marked = codec.embed(upright, data_bits, strength)
    psnr = codec.psnr(upright, marked)
    if alpha is not None:
        marked.putalpha(alpha)

    # Phone photos often open as MPO (JPEG with a second picture): still JPEG.
    is_jpeg = source_format in ("JPEG", "MPO")
    out_format = "JPEG" if is_jpeg and alpha is None else "PNG"
    kwargs: dict = {}
    if icc:
        kwargs["icc_profile"] = icc
    if len(exif):
        kwargs["exif"] = exif.tobytes()
    if out_format == "JPEG":
        kwargs["quality"] = JPEG_QUALITY

    buf = io.BytesIO()
    marked.save(buf, format=out_format, **kwargs)
    return MarkedFile(
        data=buf.getvalue(),
        format=out_format.lower(),
        converted=out_format != ("JPEG" if is_jpeg else source_format),
        psnr=psnr,
        centre_only=codec.centre_only(*marked.size),
    )


def read_file(image_bytes: bytes) -> codec.Reading:
    return codec.read(ImageOps.exif_transpose(_open(image_bytes)))
