# SPDX-License-Identifier: AGPL-3.0-or-later

"""Tests for the Shadow Consistency service."""

import io

import cv2
import numpy as np
from PIL import Image

from app.services.shadow_consistency import (
    _weighted_circular_mean,
    perform_shadow_consistency,
)


def _make_gradient_jpeg(
    size: tuple[int, int] = (256, 256),
) -> bytes:
    """Create a JPEG with a uniform horizontal gradient (consistent lighting)."""
    w, h = size
    # Horizontal gradient — bright on left, dark on right
    gradient = np.tile(np.linspace(255, 0, w, dtype=np.uint8), (h, 1))
    img = np.stack([gradient, gradient, gradient], axis=-1)
    _, buf = cv2.imencode(".jpg", img)
    return buf.tobytes()


def _make_solid_jpeg(
    size: tuple[int, int] = (256, 256),
    colour: tuple[int, int, int] = (128, 128, 128),
) -> bytes:
    """Create a solid-colour JPEG in memory."""
    img = Image.new("RGB", size, colour)
    buf = io.BytesIO()
    img.save(buf, format="JPEG", quality=95)
    return buf.getvalue()


def _make_scene_jpeg() -> bytes:
    """Create a JPEG with distinct foreground objects (high contrast)."""
    img = np.zeros((256, 256, 3), dtype=np.uint8)
    # Dark background
    img[:, :] = [30, 30, 30]
    # Bright rectangle (foreground object)
    img[50:150, 50:150] = [220, 220, 220]
    # Another bright rectangle
    img[100:200, 150:250] = [200, 200, 200]
    _, buf = cv2.imencode(".jpg", img)
    return buf.tobytes()


class TestShadowConsistency:
    def test_shadow_consistency_uniform_image(self):
        """A solid-colour image may lack foreground components."""
        result = perform_shadow_consistency(_make_solid_jpeg())
        # May return neutral if Otsu can't segment
        assert result["score"] >= 0.0
        assert isinstance(result["summary"], str)

    def test_shadow_consistency_returns_regions(self):
        """A scene with objects should return region data."""
        result = perform_shadow_consistency(_make_scene_jpeg())
        assert isinstance(result["regions"], list)
        assert result["total_regions"] >= 0
        if result["total_regions"] > 0:
            region = result["regions"][0]
            assert "x" in region
            assert "y" in region
            assert "width" in region
            assert "height" in region
            assert "gradient_angle_mean" in region
            assert "deviation_from_global" in region
            assert "inconsistent" in region

    def test_shadow_consistency_global_direction(self):
        """A gradient image should produce a meaningful global direction."""
        result = perform_shadow_consistency(_make_gradient_jpeg())
        # The global light direction should be a valid angle
        assert -180.0 <= result["global_light_direction"] <= 180.0

    def test_weighted_circular_mean(self):
        """Test the circular mean helper with known values."""
        # All angles at 0 degrees should give ~0
        angles = np.zeros(100)
        weights = np.ones(100)
        mean = _weighted_circular_mean(angles, weights)
        assert abs(mean) < 1.0

        # All angles at 90 degrees should give ~90
        angles_90 = np.full(100, 90.0)
        mean_90 = _weighted_circular_mean(angles_90, weights)
        assert abs(mean_90 - 90.0) < 1.0

        # Opposite angles should cancel depending on weights
        angles_mixed = np.array([0.0, 180.0])
        weights_equal = np.array([1.0, 1.0])
        # Result is undefined direction but should not raise
        _weighted_circular_mean(angles_mixed, weights_equal)

    def test_invalid_image_returns_neutral(self):
        """Invalid image data should return a neutral result."""
        result = perform_shadow_consistency(b"not an image")
        assert result["score"] == 0.0
        assert not result["suspicious"]
        assert "Could not decode" in result["summary"]

    def test_score_bounded(self):
        """Score should always be between 0.0 and 1.0."""
        result = perform_shadow_consistency(_make_scene_jpeg())
        assert 0.0 <= result["score"] <= 1.0


# ---------------------------------------------------------------------------
# Identity regression (W48-17, v1.3.1 WS-11).
#
# The memory work on perform_shadow_consistency must not move a single bit
# of the answer. Two guards:
#
# 1. GOLDEN: the full response for three synthetic images (made here) and
#    for the four sample-pack images, captured from main before the change,
#    with the heatmap replaced by the SHA-256 of its base64 text.
# 2. FROZEN: a verbatim copy of the algorithm as it was on main, run side by
#    side with the service on the same machine, compared with rounding
#    switched off, so the unrounded floats and the heatmap bytes must match.
#    This guard does not depend on the platform's libm.
# ---------------------------------------------------------------------------

import base64  # noqa: E402
import hashlib  # noqa: E402
import json  # noqa: E402
import sys  # noqa: E402
import zipfile  # noqa: E402
from pathlib import Path  # noqa: E402

import pytest  # noqa: E402

import app.services.shadow_consistency as shadow_module  # noqa: E402

SAMPLE_ZIP = (
    Path(__file__).resolve().parents[2]
    / "docs"
    / "sample-media"
    / "jura-trace-sample-images.zip"
)
SAMPLE_NAMES = (
    "ai-generated-openai.png",
    "authentic.jpg",
    "jura-trace-signed.jpg",
    "resaved-uncertain.jpg",
)


def _encode_png(img: np.ndarray) -> bytes:
    ok, buf = cv2.imencode(".png", img)
    assert ok
    return buf.tobytes()


def _lit_blob(img, mask, light_deg, low, high):
    """Paint a blob shaded by a linear light ramp running towards light_deg."""
    h, w = mask.shape
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float64)
    rad = np.radians(light_deg)
    ramp = xx * np.cos(rad) + yy * np.sin(rad)
    ramp = (ramp - ramp.min()) / (ramp.max() - ramp.min())
    shade = (low + (high - low) * ramp).astype(np.uint8)
    for c in range(3):
        img[..., c][mask] = shade[mask]


def _synthetic_mixed_lighting() -> bytes:
    """Odd size, four lit blobs, two lit from the opposite side."""
    h, w = 769, 1031
    rng = np.random.default_rng(20261216)
    img = rng.integers(10, 40, size=(h, w, 3), dtype=np.uint8)
    yy, xx = np.mgrid[0:h, 0:w]
    blobs = [
        ((180, 220), 130, 20.0),
        ((560, 230), 120, 25.0),
        ((200, 760), 140, 200.0),
        ((560, 800), 125, 210.0),
    ]
    for (cy, cx), r, light in blobs:
        mask = (yy - cy) ** 2 + (xx - cx) ** 2 <= r * r
        _lit_blob(img, mask, light, 140, 250)
    return _encode_png(img)


def _synthetic_consistent_lighting() -> bytes:
    """Three rectangles lit from one side, on a smooth background."""
    h, w = 480, 640
    img = np.zeros((h, w, 3), dtype=np.uint8)
    img[:] = np.linspace(20, 60, w, dtype=np.uint8)[None, :, None]
    for y0, y1, x0, x1 in (
        (40, 200, 40, 280),
        (260, 440, 60, 300),
        (80, 400, 360, 600),
    ):
        mask = np.zeros((h, w), dtype=bool)
        mask[y0:y1, x0:x1] = True
        _lit_blob(img, mask, 45.0, 150, 240)
    return _encode_png(img)


def _synthetic_colour_texture() -> bytes:
    """Colour noise texture with five coloured rectangles, varied lighting."""
    h, w = 600, 800
    rng = np.random.default_rng(7)
    img = rng.integers(0, 70, size=(h, w, 3), dtype=np.uint8)
    rects = (
        (20, 200, 20, 260, 0.0),
        (20, 200, 300, 560, 90.0),
        (20, 260, 600, 790, 180.0),
        (300, 580, 30, 380, 270.0),
        (320, 580, 420, 780, 135.0),
    )
    for y0, y1, x0, x1, light in rects:
        mask = np.zeros((h, w), dtype=bool)
        mask[y0:y1, x0:x1] = True
        _lit_blob(img, mask, light, 130, 255)
    img[..., 0] = (img[..., 0].astype(np.uint16) * 3 // 4).astype(np.uint8)
    noise = rng.integers(0, 12, size=(h, w, 3), dtype=np.uint8)
    img = np.clip(img.astype(np.int16) + noise, 0, 255).astype(np.uint8)
    return _encode_png(img)


SYNTHETIC = {
    "synthetic-mixed-lighting": _synthetic_mixed_lighting,
    "synthetic-consistent-lighting": _synthetic_consistent_lighting,
    "synthetic-colour-texture": _synthetic_colour_texture,
}


def _sample_bytes(name: str) -> bytes:
    if not SAMPLE_ZIP.is_file():
        pytest.skip(
            "sample pack zip is not committed (gitignored); "
            "run locally with docs/sample-media/jura-trace-sample-images.zip"
        )
    with zipfile.ZipFile(SAMPLE_ZIP) as zf:
        return zf.read(f"jura-trace-sample-images/{name}")


def _hashed(result: dict) -> dict:
    """The full response, with the heatmap replaced by its SHA-256."""
    out = dict(result)
    heatmap = out.pop("heatmap_base64")
    out["heatmap_sha256"] = (
        None if heatmap is None else hashlib.sha256(heatmap.encode()).hexdigest()
    )
    return out


# Captured from main (77705c48) before the memory change, with
# perform_shadow_consistency unchanged. Do not regenerate to make a test pass.
GOLDEN_JSON = r"""
{
 "ai-generated-openai.png": {
  "global_light_direction": 0.0,
  "heatmap_sha256": null,
  "inconsistent_regions": 0,
  "regions": [],
  "score": 0.0,
  "summary": "Insufficient foreground components for shadow analysis",
  "suspicious": false,
  "total_regions": 0
 },
 "authentic.jpg": {
  "global_light_direction": 0.0,
  "heatmap_sha256": null,
  "inconsistent_regions": 0,
  "regions": [],
  "score": 0.0,
  "summary": "Insufficient foreground components for shadow analysis",
  "suspicious": false,
  "total_regions": 0
 },
 "jura-trace-signed.jpg": {
  "global_light_direction": 0.0,
  "heatmap_sha256": null,
  "inconsistent_regions": 0,
  "regions": [],
  "score": 0.0,
  "summary": "Insufficient foreground components for shadow analysis",
  "suspicious": false,
  "total_regions": 0
 },
 "resaved-uncertain.jpg": {
  "global_light_direction": 0.0,
  "heatmap_sha256": null,
  "inconsistent_regions": 0,
  "regions": [],
  "score": 0.0,
  "summary": "Insufficient foreground components for shadow analysis",
  "suspicious": false,
  "total_regions": 0
 },
 "synthetic-colour-texture": {
  "global_light_direction": 95.79,
  "heatmap_sha256": "8f16a4bcb233ae5f3de3e0efe9fa8cea17086eba4a3752459f74b38625877735",
  "inconsistent_regions": 3,
  "regions": [
   {
    "area": 43200,
    "deviation_from_global": 97.36,
    "gradient_angle_mean": -1.57,
    "height": 180,
    "inconsistent": true,
    "width": 240,
    "x": 20,
    "y": 20
   },
   {
    "area": 46800,
    "deviation_from_global": 4.07,
    "gradient_angle_mean": 91.72,
    "height": 180,
    "inconsistent": false,
    "width": 260,
    "x": 300,
    "y": 20
   },
   {
    "area": 45600,
    "deviation_from_global": 81.49,
    "gradient_angle_mean": 177.27,
    "height": 240,
    "inconsistent": true,
    "width": 190,
    "x": 600,
    "y": 20
   },
   {
    "area": 98000,
    "deviation_from_global": 173.39,
    "gradient_angle_mean": -90.82,
    "height": 280,
    "inconsistent": true,
    "width": 350,
    "x": 30,
    "y": 300
   },
   {
    "area": 93600,
    "deviation_from_global": 38.41,
    "gradient_angle_mean": 134.2,
    "height": 260,
    "inconsistent": false,
    "width": 360,
    "x": 420,
    "y": 320
   }
  ],
  "score": 0.36,
  "summary": "Global light direction: 96 degrees. 3/5 regions show inconsistent shadow direction (>80 degree deviation)",
  "suspicious": false,
  "total_regions": 5
 },
 "synthetic-consistent-lighting": {
  "global_light_direction": 0.0,
  "heatmap_sha256": "ae20991518ba36e1e4cc5b263e433cae7ebb04e76d8a5906507fe49a8265982a",
  "inconsistent_regions": 0,
  "regions": [
   {
    "area": 38400,
    "deviation_from_global": 29.24,
    "gradient_angle_mean": 29.24,
    "height": 160,
    "inconsistent": false,
    "width": 240,
    "x": 40,
    "y": 40
   },
   {
    "area": 76800,
    "deviation_from_global": 29.31,
    "gradient_angle_mean": 29.31,
    "height": 320,
    "inconsistent": false,
    "width": 240,
    "x": 360,
    "y": 80
   },
   {
    "area": 43200,
    "deviation_from_global": 29.26,
    "gradient_angle_mean": 29.26,
    "height": 180,
    "inconsistent": false,
    "width": 240,
    "x": 60,
    "y": 260
   }
  ],
  "score": 0.0,
  "summary": "Global light direction: 0 degrees. All 3 foreground regions consistent",
  "suspicious": false,
  "total_regions": 3
 },
 "synthetic-mixed-lighting": {
  "global_light_direction": 91.81,
  "heatmap_sha256": "195c0e5f4ddb9914aab45074cf71c9b474546b69da9091b3258214e1f9bd63d9",
  "inconsistent_regions": 2,
  "regions": [
   {
    "area": 53077,
    "deviation_from_global": 72.1,
    "gradient_angle_mean": 19.71,
    "height": 261,
    "inconsistent": false,
    "width": 261,
    "x": 90,
    "y": 50
   },
   {
    "area": 61529,
    "deviation_from_global": 108.44,
    "gradient_angle_mean": -159.75,
    "height": 281,
    "inconsistent": true,
    "width": 281,
    "x": 620,
    "y": 60
   },
   {
    "area": 49077,
    "deviation_from_global": 119.68,
    "gradient_angle_mean": -148.5,
    "height": 251,
    "inconsistent": true,
    "width": 251,
    "x": 675,
    "y": 435
   },
   {
    "area": 45225,
    "deviation_from_global": 66.44,
    "gradient_angle_mean": 25.38,
    "height": 241,
    "inconsistent": false,
    "width": 241,
    "x": 110,
    "y": 440
   }
  ],
  "score": 0.3,
  "summary": "Global light direction: 92 degrees. 2/4 regions show inconsistent shadow direction (>80 degree deviation)",
  "suspicious": false,
  "total_regions": 4
 }
}
"""
GOLDEN = json.loads(GOLDEN_JSON)


class TestShadowConsistencyIdentity:
    @pytest.mark.parametrize("name", sorted(SYNTHETIC))
    def test_synthetic_reaches_full_path(self, name):
        result = perform_shadow_consistency(SYNTHETIC[name]())
        assert result["heatmap_base64"] is not None
        assert result["total_regions"] >= 3

    @pytest.mark.parametrize("name", sorted(SYNTHETIC))
    def test_golden_synthetic(self, name):
        result = perform_shadow_consistency(SYNTHETIC[name]())
        assert _hashed(result) == GOLDEN[name]

    @pytest.mark.parametrize("name", SAMPLE_NAMES)
    def test_golden_sample_pack(self, name):
        result = perform_shadow_consistency(_sample_bytes(name))
        assert _hashed(result) == GOLDEN[name]

    @pytest.mark.parametrize(
        "name", sorted(SYNTHETIC) + [f"sample:{n}" for n in SAMPLE_NAMES]
    )
    def test_matches_frozen_reference_unrounded(self, name, monkeypatch):
        if name.startswith("sample:"):
            data = _sample_bytes(name.split(":", 1)[1])
        else:
            data = SYNTHETIC[name]()

        def no_round(x, ndigits=None):
            return x

        monkeypatch.setattr(shadow_module, "round", no_round, raising=False)
        monkeypatch.setattr(sys.modules[__name__], "round", no_round, raising=False)

        got = perform_shadow_consistency(data)
        want = _frozen_reference(data)
        assert got.keys() == want.keys()
        for key in want:
            if key == "heatmap_base64" and want[key] is not None:
                assert base64.b64decode(got[key]) == base64.b64decode(want[key])
            else:
                assert repr(got[key]) == repr(want[key]), key


# Verbatim copy of the algorithm on main (77705c48) before the memory change.
# Frozen: never edit it to follow the service.
def _frozen_reference(image_bytes: bytes) -> dict:
    nparr = np.frombuffer(image_bytes, np.uint8)
    img = cv2.imdecode(nparr, cv2.IMREAD_COLOR)
    if img is None:
        return shadow_module._neutral_result("Could not decode image")

    h, w = img.shape[:2]
    grey = cv2.cvtColor(img, cv2.COLOR_BGR2GRAY).astype(np.float64)

    grad_x = cv2.Sobel(grey, cv2.CV_64F, 1, 0, ksize=3)
    grad_y = cv2.Sobel(grey, cv2.CV_64F, 0, 1, ksize=3)
    magnitude = np.sqrt(grad_x**2 + grad_y**2)
    angle = np.arctan2(grad_y, grad_x) * 180 / np.pi

    global_direction = _frozen_circular_mean(angle, magnitude)

    grey_u8 = cv2.cvtColor(img, cv2.COLOR_BGR2GRAY)
    _, binary = cv2.threshold(grey_u8, 0, 255, cv2.THRESH_BINARY + cv2.THRESH_OTSU)

    num_labels, labels, stats, centroids = cv2.connectedComponentsWithStats(
        binary, connectivity=8
    )

    regions = []
    min_area = (h * w) * 0.03

    for label_id in range(1, num_labels):
        area = stats[label_id, cv2.CC_STAT_AREA]
        if area < min_area:
            continue

        x = int(stats[label_id, cv2.CC_STAT_LEFT])
        y = int(stats[label_id, cv2.CC_STAT_TOP])
        rw = int(stats[label_id, cv2.CC_STAT_WIDTH])
        rh = int(stats[label_id, cv2.CC_STAT_HEIGHT])

        mask = labels[y : y + rh, x : x + rw] == label_id
        region_angle = angle[y : y + rh, x : x + rw][mask]
        region_mag = magnitude[y : y + rh, x : x + rw][mask]

        if len(region_angle) < 100:
            continue

        region_direction = _frozen_circular_mean(region_angle, region_mag)
        deviation = abs(
            shadow_module._circular_difference(region_direction, global_direction)
        )
        inconsistent = deviation > 80.0

        regions.append(
            {
                "x": x,
                "y": y,
                "width": rw,
                "height": rh,
                "area": int(area),
                "gradient_angle_mean": round(region_direction, 2),
                "deviation_from_global": round(deviation, 2),
                "inconsistent": inconsistent,
            }
        )

    inconsistent_count = sum(1 for r in regions if r["inconsistent"])
    total = len(regions)

    if total < 3:
        return shadow_module._neutral_result(
            "Insufficient foreground components for shadow analysis"
        )

    score = (
        min(inconsistent_count / max(total, 1) * 0.6, 1.0)
        if inconsistent_count > 0
        else 0.0
    )
    suspicious = inconsistent_count >= 2 and score > 0.4

    heatmap = _frozen_heatmap(angle, magnitude, h, w)

    summary = f"Global light direction: {global_direction:.0f} degrees. "
    if inconsistent_count > 0:
        summary += (
            f"{inconsistent_count}/{total} regions show inconsistent "
            f"shadow direction (>80 degree deviation)"
        )
        if suspicious:
            summary += ". Pattern suggests possible composite"
    else:
        summary += f"All {total} foreground regions consistent"

    return {
        "heatmap_base64": heatmap,
        "global_light_direction": round(global_direction, 2),
        "regions": regions,
        "inconsistent_regions": inconsistent_count,
        "total_regions": total,
        "score": round(score, 4),
        "suspicious": suspicious,
        "summary": summary,
    }


def _frozen_circular_mean(angles, weights) -> float:
    rad = np.radians(angles)
    w = weights / (np.sum(weights) + 1e-10)
    sin_mean = np.sum(w * np.sin(rad))
    cos_mean = np.sum(w * np.cos(rad))
    return float(np.degrees(np.arctan2(sin_mean, cos_mean)))


def _frozen_heatmap(angle, magnitude, h, w) -> str:
    hue = ((angle + 180) / 360 * 179).astype(np.uint8)
    sat = np.full_like(hue, 255)
    val = np.clip(magnitude / (np.max(magnitude) + 1e-10) * 255, 0, 255).astype(
        np.uint8
    )
    hsv = np.stack([hue, sat, val], axis=-1)
    bgr = cv2.cvtColor(hsv, cv2.COLOR_HSV2BGR)
    _, buf = cv2.imencode(".png", bgr)
    return base64.b64encode(buf).decode("utf-8")
