# SPDX-License-Identifier: AGPL-3.0-or-later

"""
TrustMark variant Q embed and read, on the sidecar's onnxruntime.

The image handling follows Adobe's ``trustmark`` Rust crate (0.5.0), which
is what the B1 spike measured (docs/release/spike-trustmark-2026-12.md), not
the Python package, which differs (it decodes at 245 px, removes the
residual's mean and feathers the edges). The Python package needs torch,
which must not go into the sidecar.

Embed:
  1. If one side is more than twice the other, take the centred square.
  2. Resize to 256 x 256 (bilinear), scale to [-1, 1].
  3. Run the encoder with the 100-bit packet. Residual = output - input,
     times the strength, clamped to [-0.2, 0.2].
  4. Outside 2:1, fill a 2 px border of the residual with its channel mean
     and pad it to the image's aspect ratio with that mean.
  5. Resize the residual to the image size and add half of it to the image
     in [0, 1] (the crate adds it in [-1, 1]).

Read: steps 1 and 2, run the decoder, a logit >= 0 is a 1, then
``payload.decode_packet``.

The weights are Adobe's ``encoder_Q.onnx`` and ``decoder_Q.onnx`` (MIT),
fetched by ``scripts/fetch-trustmark-models.sh`` and checked against
``scripts/trustmark-model-sha256.manifest``.
"""

from __future__ import annotations

import os
import threading
from dataclasses import dataclass
from pathlib import Path

import numpy as np
from PIL import Image

from . import payload

MODEL_SIZE = 256
DEFAULT_STRENGTH = 0.95  # the crate's "normal strength", as measured in the spike
RESIDUAL_LIMIT = 0.2
BORDER = 2

ENCODER_FILE = "encoder_Q.onnx"
DECODER_FILE = "decoder_Q.onnx"


class ModelsMissing(RuntimeError):
    """The TrustMark weights are not where the sidecar looks."""


def models_dir() -> Path:
    """JURA_MODELS_DIR when set (the packaged app sets it), else <repo>/models."""
    env = os.environ.get("JURA_MODELS_DIR")
    if env:
        return Path(env)
    return Path(__file__).resolve().parents[4] / "models"


def models_present(directory: Path | None = None) -> bool:
    d = directory or models_dir()
    return (d / ENCODER_FILE).is_file() and (d / DECODER_FILE).is_file()


_sessions: dict[str, object] = {}
_lock = threading.Lock()


def _session(name: str, directory: Path | None = None):
    d = directory or models_dir()
    key = str(d / name)
    with _lock:
        if key not in _sessions:
            if not (d / name).is_file():
                raise ModelsMissing(f"{name} not found in {d}")
            import onnxruntime as ort

            _sessions[key] = ort.InferenceSession(
                key, providers=["CPUExecutionProvider"]
            )
        return _sessions[key]


def centre_only(width: int, height: int) -> bool:
    """
    True when one side is more than twice the other. The model then sees
    only the centred square (step 1), so the mark sits in that square and
    cropping it away removes the mark. Exactly 2:1 still marks the whole
    picture.
    """
    return height > width * 2 or width > height * 2


def _crop_box(width: int, height: int) -> tuple[int, int, int, int]:
    """(left, top, right, bottom) of the region the model sees."""
    if centre_only(width, height):
        m = min(width, height)
        offset = (max(width, height) - m) // 2
        if height > width:
            return 0, offset, m, offset + m
        return offset, 0, offset + m, m
    return 0, 0, width, height


def _to_rgb(img: Image.Image) -> Image.Image:
    if img.mode == "RGB":
        return img
    # Pillow converts 16-bit and 32-bit integer greyscale to RGB by clipping
    # at 255, so a 16-bit PNG came out almost white (8.4 dB in the December
    # 2026 robustness re-run). Scale to 8 bits first.
    if img.mode.startswith("I;16") or img.mode == "I":
        a = np.asarray(img, dtype=np.float64)
        scale = 257.0 if img.mode.startswith("I;16") or a.max() > 255 else 1.0
        img = Image.fromarray(
            np.clip(np.round(a / scale), 0, 255).astype(np.uint8), "L"
        )
    return img.convert("RGB")


def model_input(img: Image.Image) -> np.ndarray:
    """(1, 3, 256, 256) float32 in [-1, 1]."""
    rgb = _to_rgb(img)
    w, h = rgb.size
    if w == 0 or h == 0:
        raise ValueError("empty image")
    region = rgb.crop(_crop_box(w, h))
    small = region.resize((MODEL_SIZE, MODEL_SIZE), Image.Resampling.BILINEAR)
    arr = np.asarray(small, dtype=np.float32) / 255.0
    arr = arr * 2.0 - 1.0
    return arr.transpose(2, 0, 1)[None].astype(np.float32)


def _remove_boundary_artifact(
    residual: np.ndarray, width: int, height: int
) -> np.ndarray:
    means = residual[0].mean(axis=(1, 2))
    r = residual.copy()
    for c in range(3):
        r[0, c, :BORDER, :] = means[c]
        r[0, c, -BORDER:, :] = means[c]
        r[0, c, :, -BORDER:] = means[c]
        r[0, c, :, :BORDER] = means[c]
    if width > height:
        other = int((width / height) * MODEL_SIZE)
        padded = np.empty((1, 3, MODEL_SIZE, other), dtype=np.float32)
        for c in range(3):
            padded[0, c] = means[c]
        left = (other - MODEL_SIZE) // 2
        padded[:, :, :, left : left + MODEL_SIZE] = r
    else:
        other = int((height / width) * MODEL_SIZE)
        padded = np.empty((1, 3, other, MODEL_SIZE), dtype=np.float32)
        for c in range(3):
            padded[0, c] = means[c]
        top = (other - MODEL_SIZE) // 2
        padded[:, :, top : top + MODEL_SIZE, :] = r
    return padded


def _resize_plane(plane: np.ndarray, width: int, height: int) -> np.ndarray:
    return np.asarray(
        Image.fromarray(plane.astype(np.float32), mode="F").resize(
            (width, height), Image.Resampling.BILINEAR
        ),
        dtype=np.float32,
    )


def embed(
    img: Image.Image,
    data_bits: str,
    strength: float = DEFAULT_STRENGTH,
    directory: Path | None = None,
) -> Image.Image:
    """
    Embed ``data_bits`` (up to 61 bits) and return an RGB image of the same
    size. Alpha, if any, is dropped; callers that need it must put it back.
    """
    packet = payload.encode_packet(data_bits)
    rgb = _to_rgb(img)
    width, height = rgb.size
    x = model_input(rgb)
    bits = np.array([[float(c) for c in packet]], dtype=np.float32)
    out = _session(ENCODER_FILE, directory).run(
        ["image"], {"onnx::Concat_0": x, "onnx::Gemm_1": bits}
    )[0]
    residual = np.clip(strength * (out - x), -RESIDUAL_LIMIT, RESIDUAL_LIMIT)
    aspect = width / height
    if not (0.5 <= aspect <= 2.0):
        residual = _remove_boundary_artifact(residual, width, height)
    full = np.stack(
        [_resize_plane(residual[0, c], width, height) for c in range(3)], axis=-1
    )
    base = np.asarray(rgb, dtype=np.float32) / 255.0
    marked = np.minimum(base + full / 2.0, 1.0)
    return Image.fromarray(
        np.clip(np.rint(marked * 255.0), 0, 255).astype(np.uint8), mode="RGB"
    )


def psnr(original: Image.Image, marked: Image.Image) -> float | None:
    """
    Peak signal to noise ratio of ``marked`` against ``original`` in dB,
    over the RGB channels with a peak of 255. ``None`` when the two are
    identical (no finite value) or differ in size.
    """
    a = np.asarray(_to_rgb(original), dtype=np.float64)
    b = np.asarray(_to_rgb(marked), dtype=np.float64)
    if a.shape != b.shape:
        return None
    mse = float(np.mean((a - b) ** 2))
    if mse == 0.0:
        return None
    return float(10.0 * np.log10(255.0**2 / mse))


def raw_bits(img: Image.Image, directory: Path | None = None) -> str:
    """The decoder's 100 raw bits, before any error correction."""
    logits = _session(DECODER_FILE, directory).run(
        ["output"], {"image": model_input(img)}
    )[0]
    return "".join("1" if v >= 0 else "0" for v in logits[0])


@dataclass(frozen=True)
class Reading:
    """What a read found. ``candidate`` is None unless all three checks pass."""

    raw: str
    candidate: payload.ReadResult | None


def read(img: Image.Image, directory: Path | None = None) -> Reading:
    raw = raw_bits(img, directory)
    return Reading(raw, payload.decode_packet(raw))
