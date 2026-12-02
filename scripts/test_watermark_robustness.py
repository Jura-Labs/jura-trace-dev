#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""
Jura Trace: TrustMark-Q watermark measurements (B1 phase 5).

Talks to a running sidecar over the shipped routes
(POST /forensics/trustmark/embed and /forensics/trustmark/read), so it
measures the code the app uses, not the Rust crate the spike used.

Subcommands, each writing one JSON section:

  survival   embed a random 61-bit ID per image, degrade, read. A pass is a
             read whose candidate equals the embedded ID exactly.
  unmarked   read every image under the given folders (never marked) and
             count how many return any candidate.
  matrix     the input matrix: aspect ratio above 2, alpha, ICC, CMYK,
             16-bit, EXIF rotation, HEIC; built from one real photograph.
  forge      read the ID from marked images and embed it into others.
  report     combine the sections into docs/watermark-robustness-report.json.

No ID or candidate value is ever written out: only whether it matched.
Folders, the base URL and the key come from arguments or the environment
(JURA_SIDECAR_URL, JURA_SIDECAR_KEY).

Example:
    python scripts/test_watermark_robustness.py survival \\
        --images <test_set>/authentic/phone --images <test_set>/authentic/stock \\
        --sample <sample pack photo> --out survival.json
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import io
import json
import os
import platform
import secrets
import sys
import time
import uuid
from datetime import datetime, timezone
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

import cv2
import numpy as np
from PIL import Image, ImageCms, ImageOps

IMAGE_EXT = {".jpg", ".jpeg", ".png", ".webp", ".avif", ".heic", ".tif", ".tiff"}

# The spike's 20 images (docs/release/spike-trustmark-2026-12.md, Q4): the
# sample pack photo, the first 10 of test_set/authentic/phone and the first
# 9 of test_set/authentic/stock, in name order.
HEADLINE = {"sample": 1, "phone": 10, "stock": 9}


# --------------------------------------------------------------------------
# sidecar client


class Sidecar:
    def __init__(self, base_url: str, key: str) -> None:
        self.base = base_url.rstrip("/")
        self.key = key

    def _post(self, path: str, data: bytes, filename: str) -> tuple[int, dict]:
        boundary = uuid.uuid4().hex
        body = (
            (
                f"--{boundary}\r\n"
                f'Content-Disposition: form-data; name="file"; filename="{filename}"\r\n'
                "Content-Type: application/octet-stream\r\n\r\n"
            ).encode()
            + data
            + f"\r\n--{boundary}--\r\n".encode()
        )
        headers = {"Content-Type": f"multipart/form-data; boundary={boundary}"}
        if self.key:
            headers["X-Jura-API-Key"] = self.key
        req = Request(self.base + path, data=body, headers=headers)
        try:
            with urlopen(req, timeout=300) as resp:
                return resp.status, json.loads(resp.read())
        except HTTPError as exc:
            try:
                detail = json.loads(exc.read())
            except ValueError:
                detail = {}
            return exc.code, detail

    def embed(self, data: bytes, bits: str, filename: str) -> tuple[int, dict]:
        """(status, response). On 200 the response has the marked bytes."""
        status, resp = self._post(
            f"/forensics/trustmark/embed?data_bits={bits}", data, filename
        )
        if status == 200:
            resp["bytes"] = base64.b64decode(resp.pop("image_base64"))
        return status, resp

    def read(self, data: bytes, filename: str = "image.png") -> str | None:
        """The candidate bits, or None. Raises on an HTTP error."""
        status, resp = self._post("/forensics/trustmark/read", data, filename)
        if status != 200:
            raise RuntimeError(f"read failed: HTTP {status}")
        if not resp.get("models_available"):
            raise RuntimeError("sidecar has no TrustMark weights")
        return resp.get("candidate")


def new_id() -> str:
    return format(secrets.randbits(61), "061b")


def outcome(candidate: str | None, expected: str) -> str:
    if candidate is None:
        return "none"
    return "ok" if candidate == expected else "wrong"


# --------------------------------------------------------------------------
# image helpers (OpenCV, BGR uint8)


def png(img: np.ndarray) -> bytes:
    return cv2.imencode(".png", img)[1].tobytes()


def jpg(img: np.ndarray, q: int) -> bytes:
    return cv2.imencode(".jpg", img, [cv2.IMWRITE_JPEG_QUALITY, q])[1].tobytes()


def decode(data: bytes) -> np.ndarray:
    return cv2.imdecode(np.frombuffer(data, np.uint8), cv2.IMREAD_COLOR)


def psnr(a: np.ndarray, b: np.ndarray) -> float:
    mse = np.mean((a.astype(np.float64) - b.astype(np.float64)) ** 2)
    return 99.0 if mse == 0 else float(10 * np.log10(255**2 / mse))


def resize(img: np.ndarray, w: int, h: int) -> np.ndarray:
    shrink = w * h < img.shape[0] * img.shape[1]
    interp = cv2.INTER_AREA if shrink else cv2.INTER_LINEAR
    return cv2.resize(img, (w, h), interpolation=interp)


def crop_edges(img: np.ndarray, fraction: float) -> np.ndarray:
    """Remove fraction/2 from each edge (crop 20% keeps 80% per side)."""
    h, w = img.shape[:2]
    mh, mw = int(h * fraction / 2), int(w * fraction / 2)
    return img[mh : h - mh, mw : w - mw]


def colour_shift(img: np.ndarray, gamma: float, gains_bgr, offset: float):
    s = np.power(img.astype(np.float32) / 255, gamma)
    s = s * np.array(gains_bgr, dtype=np.float32) * 255 + offset
    return np.clip(np.round(s), 0, 255).astype(np.uint8)


def screenshot_march(img):
    h, w = img.shape[:2]
    return jpg(resize(img, int(w * 0.95), int(h * 0.95)), 80)


def screenshot_screen(img):
    h, w = img.shape[:2]
    k = 1200 / max(h, w)
    s = resize(img, round(w * k), round(h * k))
    return png(colour_shift(s, 0.95, [0.97, 1.00, 1.02], 2))


# Our own harsher screenshot, modelled on the benchmark's screenshot
# transform (AugLy-style: the picture overlaid into a social app screenshot
# template). Not a copy of it. Phone screen 1080 x 2340 px: a dark status
# bar, a white header with grey text blocks, the picture scaled to the full
# 1080 px width (any factor, usually not a whole number) from y = 300, cut
# off at the bottom navigation bar if too tall, grey caption blocks below,
# then the display's colour shift (gamma 0.92, gains R 1.04 G 1.00 B 0.95,
# offset +3).
SCREEN_W, SCREEN_H, PIC_TOP, NAV_H = 1080, 2340, 300, 180


def _phone_screen(img):
    h, w = img.shape[:2]
    ph = round(h * SCREEN_W / w)
    pic = resize(img, SCREEN_W, ph)
    room = SCREEN_H - NAV_H - PIC_TOP
    pic = pic[:room]
    ph = pic.shape[0]
    screen = np.full((SCREEN_H, SCREEN_W, 3), 246, np.uint8)
    screen[:110] = 28
    screen[110:PIC_TOP] = 255
    for i, x2 in enumerate((520, 760)):
        y = 150 + i * 60
        screen[y : y + 28, 40:x2] = 200
    screen[PIC_TOP : PIC_TOP + ph] = pic
    for i, x2 in enumerate((980, 700, 860)):
        y = PIC_TOP + ph + 40 + i * 56
        if y + 30 < SCREEN_H - NAV_H:
            screen[y : y + 30, 40:x2] = 120
    screen[SCREEN_H - NAV_H :] = 255
    screen = colour_shift(screen, 0.92, [0.95, 1.00, 1.04], 3)
    return screen, ph


def screenshot_phone_whole(img):
    """The whole phone screen, saved as PNG (what the phone writes)."""
    return png(_phone_screen(img)[0])


def screenshot_phone_cropped(img):
    """The same screen cropped back to the picture by hand, imprecisely
    (12 px of header kept above, 8 px of picture lost on the left, 5 px on
    the right, 10 px of the screen kept below), then sent on as JPEG Q80."""
    screen, ph = _phone_screen(img)
    top = PIC_TOP - 12
    bottom = min(PIC_TOP + ph + 10, SCREEN_H)
    return jpg(screen[top:bottom, 8 : SCREEN_W - 5], 80)


DEGRADATIONS = [
    ("Original (PNG)", lambda i: png(i)),
    ("JPEG Q95", lambda i: jpg(i, 95)),
    ("JPEG Q85", lambda i: jpg(i, 85)),
    ("JPEG Q75", lambda i: jpg(i, 75)),
    ("JPEG Q70", lambda i: jpg(i, 70)),
    ("JPEG Q60", lambda i: jpg(i, 60)),
    (
        "Resize 50% and back",
        lambda i: png(
            cv2.resize(
                resize(i, int(i.shape[1] * 0.5), int(i.shape[0] * 0.5)),
                (i.shape[1], i.shape[0]),
                interpolation=cv2.INTER_CUBIC,
            )
        ),
    ),
    (
        "Resize 75%",
        lambda i: png(resize(i, int(i.shape[1] * 0.75), int(i.shape[0] * 0.75))),
    ),
    ("Crop 20% (10% each edge)", lambda i: png(crop_edges(i, 0.2))),
    ("Crop 30% (15% each edge)", lambda i: png(crop_edges(i, 0.3))),
    ("Crop 40% (20% each edge)", lambda i: png(crop_edges(i, 0.4))),
    ("Screenshot, March (95% + Q80)", screenshot_march),
    ("Screenshot, screen scale (1200 px, colour shift, PNG)", screenshot_screen),
    ("Screenshot, phone app, whole screen (ours)", screenshot_phone_whole),
    ("Screenshot, phone app, cropped back + Q80 (ours)", screenshot_phone_cropped),
    ("Horizontal flip", lambda i: png(cv2.flip(i, 1))),
    ("Rotate 90", lambda i: png(cv2.rotate(i, cv2.ROTATE_90_CLOCKWISE))),
]


def list_images(folder: Path) -> list[Path]:
    return sorted(
        p for p in folder.iterdir() if p.is_file() and p.suffix.lower() in IMAGE_EXT
    )


# --------------------------------------------------------------------------
# survival


def cmd_survival(args, sc: Sidecar) -> dict:
    sources: list[tuple[str, int, Path]] = []
    if args.sample:
        sources.append(("sample", 0, Path(args.sample)))
    for folder in args.images:
        folder = Path(folder)
        for i, p in enumerate(list_images(folder)):
            sources.append((folder.name, i, p))

    images = []
    for bucket, idx, path in sources:
        original = cv2.imread(str(path), cv2.IMREAD_COLOR)
        h, w = original.shape[:2]
        rec = {
            "bucket": bucket,
            "index": idx,
            "headline": idx < HEADLINE.get(bucket, 0),
            "width": w,
            "height": h,
        }
        bits = new_id()
        # As in the spike: mark a PNG of the pixels, so PSNR measures the
        # mark alone and not a JPEG save on top.
        status, resp = sc.embed(png(original), bits, "image.png")
        if status != 200:
            rec["embed"] = f"refused (HTTP {status})"
            images.append(rec)
            print(f"{bucket}/{idx}: embed refused HTTP {status}")
            continue
        marked = decode(resp["bytes"])
        rec["embed"] = "ok"
        rec["psnr_db"] = round(psnr(original, marked), 2)
        rec["results"] = {}
        for name, fn in DEGRADATIONS:
            rec["results"][name] = outcome(sc.read(fn(marked)), bits)
        images.append(rec)
        fails = [k for k, v in rec["results"].items() if v != "ok"]
        print(f"{bucket}/{idx} {w}x{h} psnr {rec['psnr_db']:.1f} fails: {fails}")

    def table(selected):
        marked = [r for r in selected if r["embed"] == "ok"]
        rows = []
        for name, _ in DEGRADATIONS:
            vals = [r["results"][name] for r in marked]
            rows.append(
                {
                    "degradation": name,
                    "id_read_back": vals.count("ok"),
                    "no_candidate": vals.count("none"),
                    "wrong_candidate": vals.count("wrong"),
                    "marked_images": len(marked),
                }
            )
        ps = [r["psnr_db"] for r in marked]
        return {
            "images": len(selected),
            "refused_at_embed": len(selected) - len(marked),
            "psnr_db": {
                "mean": round(float(np.mean(ps)), 2),
                "min": round(float(np.min(ps)), 2),
                "under_40": sum(p < 40 for p in ps),
                "under_38": sum(p < 38 for p in ps),
            },
            "rows": rows,
        }

    return {
        "headline_set": table([r for r in images if r["headline"]]),
        "wide_set": table(images),
        "per_image": images,
    }


# --------------------------------------------------------------------------
# unmarked


def _walk(root: Path):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames.sort()
        for f in sorted(filenames):
            if f.startswith("."):
                continue
            p = Path(dirpath) / f
            if p.suffix.lower() in IMAGE_EXT:
                yield p


def cmd_unmarked(args, sc: Sidecar) -> dict:
    seen: set[str] = set()
    buckets = []
    for kind, roots in (("independent", args.root), ("derived", args.derived)):
        for root in roots or []:
            root = Path(root)
            b = {
                "bucket": root.name,
                "kind": kind,
                "files": 0,
                "duplicates_skipped": 0,
                "unreadable": 0,
                "read": 0,
                "candidates": 0,
            }
            for p in _walk(root):
                b["files"] += 1
                data = p.read_bytes()
                digest = hashlib.sha256(data).hexdigest()
                if digest in seen:
                    b["duplicates_skipped"] += 1
                    continue
                seen.add(digest)
                try:
                    cand = sc.read(data, "image" + p.suffix.lower())
                except RuntimeError:
                    b["unreadable"] += 1
                    continue
                b["read"] += 1
                if cand is not None:
                    b["candidates"] += 1
                if b["read"] % 500 == 0:
                    print(
                        f"{root.name}: {b['read']} read, {b['candidates']} candidates"
                    )
            buckets.append(b)
            print(json.dumps(b))
    ind = [b for b in buckets if b["kind"] == "independent"]
    der = [b for b in buckets if b["kind"] == "derived"]
    return {
        "buckets": buckets,
        "independent": {
            "read": sum(b["read"] for b in ind),
            "candidates": sum(b["candidates"] for b in ind),
        },
        "derived": {
            "read": sum(b["read"] for b in der),
            "candidates": sum(b["candidates"] for b in der),
        },
    }


# --------------------------------------------------------------------------
# input matrix (Pillow, since alpha, 16-bit and profiles matter here)


def pil_bytes(img: Image.Image, fmt: str, **kw) -> bytes:
    buf = io.BytesIO()
    img.save(buf, format=fmt, **kw)
    return buf.getvalue()


def rgb8(img: Image.Image) -> np.ndarray:
    return np.asarray(img.convert("RGB"), dtype=np.uint8)


def _crop_frac(img: Image.Image, box) -> Image.Image:
    w, h = img.size
    return img.crop(
        (round(box[0] * w), round(box[1] * h), round(box[2] * w), round(box[3] * h))
    )


def _aspect_crop(img: Image.Image, ratio: float) -> Image.Image:
    """Centred crop to width/height = ratio (or height/width if ratio < 1)."""
    w, h = img.size
    if ratio >= 1:
        nh = round(w / ratio)
        if nh <= h:
            top = (h - nh) // 2
            return img.crop((0, top, w, top + nh))
        nw = round(h * ratio)
        left = (w - nw) // 2
        return img.crop((left, 0, left + nw, h))
    nw = round(h * ratio)
    left = (w - nw) // 2
    return img.crop((left, 0, left + nw, h))


def cmd_matrix(args, sc: Sidecar) -> dict:
    photo = ImageOps.exif_transpose(Image.open(args.photo)).convert("RGB")
    half = photo.resize(
        (photo.width // 2, photo.height // 2), Image.Resampling.LANCZOS
    )  # 1536 x 2040 for the sample pack photo; keeps runs quick
    srgb = ImageCms.createProfile("sRGB")
    profiles = Path(args.profiles)

    cases = []

    def case(name, data, filename, reference, extra=None, note=""):
        """reference: upright 8-bit RGB array the marked copy is compared with."""
        bits = new_id()
        rec = {"input": name, "note": note}
        status, resp = sc.embed(data, bits, filename)
        if status != 200:
            rec["embed"] = f"refused (HTTP {status}): {resp.get('detail', '')}"
            cases.append(rec)
            print(name, rec["embed"])
            return
        marked_bytes = resp["bytes"]
        marked = Image.open(io.BytesIO(marked_bytes))
        marked.load()
        rec.update(
            embed="ok",
            output_format=resp["format"],
            converted=resp["converted"],
            output_mode=marked.mode,
            output_size=list(marked.size),
            kept_alpha="A" in marked.getbands(),
            kept_icc=bool(marked.info.get("icc_profile")),
            orientation_tag=marked.getexif().get(0x0112),
        )
        m = rgb8(marked)
        if reference is not None and reference.shape == m.shape:
            rec["psnr_db"] = round(psnr(reference, m), 2)
        elif reference is not None:
            rec["psnr_db"] = f"size mismatch {reference.shape} vs {m.shape}"
        tests = {
            "original": marked_bytes,
            "JPEG Q75": pil_bytes(marked.convert("RGB"), "JPEG", quality=75),
            "crop 20% (10% each edge)": pil_bytes(
                _crop_frac(marked, (0.1, 0.1, 0.9, 0.9)), "PNG"
            ),
        }
        for label, fn in (extra or {}).items():
            tests[label] = fn(marked)
        rec["read_back"] = {k: outcome(sc.read(v), bits) for k, v in tests.items()}
        cases.append(rec)
        print(name, rec.get("psnr_db"), rec["read_back"])

    # Aspect ratio above 2, and either side of 2.
    def aspect_extras(img: Image.Image) -> dict:
        w, h = img.size
        wide = w >= h
        ratio = max(w, h) / min(w, h)
        ex = {}
        if ratio > 2:
            # The decoder sees the centred square. Keep only the first third
            # of the long side (no overlap with that square for ratio >= 3).
            first = (0, 0, 1 / 3, 1) if wide else (0, 0, 1, 1 / 3)
            ex["centre cut away (first third of the long side kept)"] = (
                lambda m, b=first: pil_bytes(_crop_frac(m, b), "PNG")
            )
            ex["crop to 1.9:1 around the centre"] = (
                lambda m, r=1.9 if wide else 1 / 1.9: pil_bytes(
                    _aspect_crop(m, r), "PNG"
                )
            )
            ex["crop to 2.5:1 around the centre (centre kept)"] = (
                lambda m, r=2.5 if wide else 1 / 2.5: pil_bytes(
                    _aspect_crop(m, r), "PNG"
                )
            )
        else:
            ex["crop to 2.2:1 around the centre"] = (
                lambda m, r=2.2 if wide else 1 / 2.2: pil_bytes(
                    _aspect_crop(m, r), "PNG"
                )
            )
        return ex

    for label, ratio, note in (
        ("panorama 3:1 (crop of a photo)", 3.0, ""),
        ("tall 1:2.4 (crop of a photo, screenshot shape)", 1 / 2.4, ""),
        ("wide 2.2:1 (crop of a photo)", 2.2, ""),
        ("wide 1.9:1 (crop of a photo)", 1.9, ""),
    ):
        img = _aspect_crop(photo, ratio)
        case(
            f"{label}, {img.width}x{img.height} PNG",
            pil_bytes(img, "PNG"),
            "image.png",
            rgb8(img),
            aspect_extras(img),
            note,
        )
        if ratio == 3.0:
            # Is only the centre square marked? PSNR inside and outside it.
            bits = new_id()
            st, resp = sc.embed(pil_bytes(img, "PNG"), bits, "image.png")
            if st == 200:
                m = rgb8(Image.open(io.BytesIO(resp["bytes"])))
                o = rgb8(img)
                w, h = img.size
                left = (w - h) // 2
                cases[-1]["psnr_centre_square_db"] = round(
                    psnr(o[:, left : left + h], m[:, left : left + h]), 2
                )
                outside = np.concatenate([o[:, :left], o[:, left + h :]], axis=1)
                outside_m = np.concatenate([m[:, :left], m[:, left + h :]], axis=1)
                cases[-1]["psnr_outside_square_db"] = round(psnr(outside, outside_m), 2)
                diff = np.abs(outside.astype(int) - outside_m.astype(int))
                cases[-1]["outside_square_max_pixel_change"] = int(diff.max())

    if args.wide_screenshot:
        shot = Image.open(args.wide_screenshot)
        shot.load()
        case(
            f"real screenshot {shot.width}x{shot.height} (ratio {shot.width / shot.height:.2f})",
            Path(args.wide_screenshot).read_bytes(),
            "image" + Path(args.wide_screenshot).suffix.lower(),
            rgb8(shot),
            aspect_extras(shot),
        )

    # Alpha: opaque ellipse, transparent corners, a half-transparent ring.
    w, h = half.size
    yy, xx = np.mgrid[0:h, 0:w]
    r = ((xx - w / 2) / (w / 2)) ** 2 + ((yy - h / 2) / (h / 2)) ** 2
    alpha = np.where(r < 0.6, 255, np.where(r < 0.9, 128, 0)).astype(np.uint8)
    rgba = half.copy()
    rgba.putalpha(Image.fromarray(alpha, "L"))
    case("PNG with transparency", pil_bytes(rgba, "PNG"), "image.png", rgb8(half))

    # ICC-profiled JPEG (Display P3 tag on the same pixels).
    p3 = (profiles / "Display P3.icc").read_bytes()
    case(
        "JPEG with a Display P3 profile",
        pil_bytes(half, "JPEG", quality=95, icc_profile=p3),
        "image.jpg",
        rgb8(
            Image.open(io.BytesIO(pil_bytes(half, "JPEG", quality=95, icc_profile=p3)))
        ),
        note="PSNR against the decoded JPEG input, so it measures the mark plus one Q95 save",
    )

    # CMYK JPEG with its profile; the sidecar converts it to sRGB.
    cmyk_profile = ImageCms.ImageCmsProfile(str(profiles / "Generic CMYK Profile.icc"))
    cmyk = ImageCms.profileToProfile(half, srgb, cmyk_profile, outputMode="CMYK")
    cmyk_bytes = pil_bytes(cmyk, "JPEG", quality=95, icc_profile=cmyk_profile.tobytes())
    back = ImageCms.profileToProfile(
        Image.open(io.BytesIO(cmyk_bytes)), cmyk_profile, srgb, outputMode="RGB"
    )

    def to_cmyk_again(m):
        c = ImageCms.profileToProfile(
            m.convert("RGB"), srgb, cmyk_profile, outputMode="CMYK"
        )
        return pil_bytes(c, "JPEG", quality=95, icc_profile=cmyk_profile.tobytes())

    case(
        "CMYK JPEG with a CMYK profile",
        cmyk_bytes,
        "image.jpg",
        rgb8(back),
        {"marked copy converted back to CMYK JPEG (profile kept)": to_cmyk_again},
        note="PSNR against the CMYK input converted to sRGB through its profile",
    )

    # 16-bit PNGs.
    arr16 = np.asarray(half, dtype=np.uint16) * 257
    case(
        "16-bit RGB PNG",
        cv2.imencode(".png", cv2.cvtColor(arr16, cv2.COLOR_RGB2BGR))[1].tobytes(),
        "image.png",
        rgb8(half),
        note="reference is the 8-bit picture the 16-bit file was made from",
    )
    grey8 = np.asarray(half.convert("L"), dtype=np.uint8)
    grey16 = grey8.astype(np.uint16) * 257
    case(
        "16-bit greyscale PNG",
        cv2.imencode(".png", grey16)[1].tobytes(),
        "image.png",
        np.stack([grey8] * 3, axis=-1),
        note="reference is the 8-bit greyscale picture the 16-bit file was made from",
    )

    # EXIF-rotated JPEG: pixels stored on their side, tag 6 to show upright.
    stored = half.transpose(Image.Transpose.ROTATE_90)
    exif = Image.Exif()
    exif[0x0112] = 6
    rot_bytes = pil_bytes(stored, "JPEG", quality=95, exif=exif.tobytes())
    case(
        "JPEG stored sideways with EXIF orientation 6",
        rot_bytes,
        "image.jpg",
        rgb8(ImageOps.exif_transpose(Image.open(io.BytesIO(rot_bytes)))),
        note="PSNR against the upright decoded input",
    )

    # HEIC, made outside this script (pillow-heif's encoder crashed here;
    # on macOS: sips -s format heic in.jpg --out in.heic).
    if args.heic:
        import pillow_heif

        pillow_heif.register_heif_opener()
        heic = Path(args.heic).read_bytes()
        ref = Image.open(io.BytesIO(heic))
        case(
            f"HEIC {ref.width}x{ref.height}",
            heic,
            "image.heic",
            rgb8(ref),
            note="made with macOS sips from a half-size copy of the photograph",
        )

    # Under the 256 px floor.
    small = half.resize((360, 240), Image.Resampling.LANCZOS)
    case(
        "small JPEG 360x240",
        pil_bytes(small, "JPEG", quality=95),
        "image.jpg",
        rgb8(small),
    )

    return {"source": "one camera photograph from the sample pack", "cases": cases}


# --------------------------------------------------------------------------
# forge


def cmd_forge(args, sc: Sidecar) -> dict:
    files = []
    for folder in args.images:
        files += list_images(Path(folder))
    files = [f for f in files if min(Image.open(f).size) >= 256]
    need = args.pairs * 2
    if len(files) < need:
        sys.exit(f"need {need} images of at least 256 px, found {len(files)}")
    donors, targets = files[: args.pairs], files[args.pairs : need]
    copied = 0
    for donor, target in zip(donors, targets, strict=True):
        bits = new_id()
        st, resp = sc.embed(png(cv2.imread(str(donor))), bits, "image.png")
        if st != 200:
            continue
        read_id = sc.read(resp["bytes"])
        if read_id is None:
            continue
        st, resp = sc.embed(png(cv2.imread(str(target))), read_id, "image.png")
        if st == 200 and sc.read(resp["bytes"]) == read_id:
            copied += 1
    return {
        "pairs": args.pairs,
        "copied_id_read_back_on_other_picture": copied,
        "method": "mark a picture with a random ID, read the ID back with /read, "
        "embed that ID into a different unmarked picture, read it",
    }


# --------------------------------------------------------------------------
# report


PREVIOUS = {
    "note": "The previous content of this file was the March 2026 run of the "
    "DWT-DCT-SVD watermark (imwatermark), on a different set of 20 images. "
    "Headline numbers from that run, as quoted in "
    "docs/release/spike-trustmark-2026-12.md (Q4):",
    "method": "DWT-DCT-SVD",
    "of_20": {
        "Original PNG": 20,
        "JPEG Q95": 20,
        "JPEG Q85": 20,
        "JPEG Q70": 0,
        "JPEG Q60": 0,
        "Resize 50% and back": 20,
        "Resize 75%": 0,
        "Crop 20%": 0,
        "Screenshot, March (95% + Q80)": 0,
    },
}


def cmd_report(args, _sc) -> dict:
    sections = {}
    for name in ("survival", "unmarked", "matrix", "forge"):
        path = getattr(args, name)
        if path:
            sections[name] = json.loads(Path(path).read_text())
    import onnxruntime
    import PIL

    return {
        "generated_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "watermark": "TrustMark variant Q, BCH_5 (61-bit ID), strength 0.95",
        "implementation": "sidecar routes /forensics/trustmark/embed and /read",
        "pass_rule": "the read candidate equals the embedded 61-bit ID exactly",
        "environment": {
            "platform": f"{platform.system()} {platform.machine()}",
            "python": platform.python_version(),
            "onnxruntime": onnxruntime.__version__,
            "pillow": PIL.__version__,
            "opencv": cv2.__version__,
        },
        "privacy": "No ID or candidate value is stored. Images are identified "
        "by folder name, index and size only.",
        **sections,
        "previous": PREVIOUS,
    }


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument(
        "--sidecar", default=os.environ.get("JURA_SIDECAR_URL", "http://127.0.0.1:8212")
    )
    sub = ap.add_subparsers(dest="cmd", required=True)

    s = sub.add_parser("survival")
    s.add_argument("--images", action="append", default=[], help="folder (repeatable)")
    s.add_argument("--sample", help="the sample pack photograph")
    s.add_argument("--out", required=True)

    u = sub.add_parser("unmarked")
    u.add_argument("--root", action="append", default=[], help="independent images")
    u.add_argument("--derived", action="append", default=[], help="re-encoded copies")
    u.add_argument("--out", required=True)

    m = sub.add_parser("matrix")
    m.add_argument("--photo", required=True, help="a large camera photograph")
    m.add_argument("--wide-screenshot", help="a real screenshot wider than 2:1")
    m.add_argument("--heic", help="a HEIC file to try")
    m.add_argument(
        "--profiles",
        default="/System/Library/ColorSync/Profiles",
        help="folder with 'Display P3.icc' and 'Generic CMYK Profile.icc'",
    )
    m.add_argument("--out", required=True)

    f = sub.add_parser("forge")
    f.add_argument("--images", action="append", default=[])
    f.add_argument("--pairs", type=int, default=5)
    f.add_argument("--out", required=True)

    r = sub.add_parser("report")
    for name in ("survival", "unmarked", "matrix", "forge"):
        r.add_argument(f"--{name}")
    r.add_argument("--out", required=True)

    args = ap.parse_args()
    sc = Sidecar(args.sidecar, os.environ.get("JURA_SIDECAR_KEY", ""))
    started = time.time()
    result = {
        "survival": cmd_survival,
        "unmarked": cmd_unmarked,
        "matrix": cmd_matrix,
        "forge": cmd_forge,
        "report": cmd_report,
    }[args.cmd](args, sc)
    if args.cmd != "report":
        result["seconds"] = round(time.time() - started, 1)
    Path(args.out).write_text(json.dumps(result, indent=1) + "\n")
    print(f"wrote {args.out}")


if __name__ == "__main__":
    main()
