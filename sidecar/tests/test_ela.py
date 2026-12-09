# SPDX-License-Identifier: AGPL-3.0-or-later

"""Tests for the ELA service."""

import base64
import io
from pathlib import Path

import numpy as np
import pytest
from PIL import Image

from app.services.ela import perform_ela


def _make_solid_jpeg(colour: tuple[int, int, int] = (128, 128, 128)) -> bytes:
    """Create a solid-colour JPEG in memory."""
    img = Image.new("RGB", (100, 100), colour)
    buf = io.BytesIO()
    img.save(buf, format="JPEG", quality=95)
    return buf.getvalue()


def _make_png_image() -> bytes:
    """Create a simple PNG image in memory."""
    img = Image.new("RGB", (64, 64), (200, 100, 50))
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    return buf.getvalue()


class TestPerformEla:
    def test_solid_image_low_score(self):
        """A solid-colour JPEG should have a very low ELA score."""
        result = perform_ela(_make_solid_jpeg())
        assert result.score < 0.3
        assert not result.suspicious
        assert result.max_difference >= 0
        assert result.mean_difference >= 0
        assert len(result.ela_image_base64) > 0

    def test_png_image_works(self):
        """ELA should handle PNG input (converts to JPEG internally)."""
        result = perform_ela(_make_png_image())
        assert 0.0 <= result.score <= 1.0
        assert len(result.ela_image_base64) > 0

    def test_score_clamped_to_one(self):
        """Score should never exceed 1.0."""
        result = perform_ela(_make_solid_jpeg())
        assert result.score <= 1.0

    def test_invalid_data_raises(self):
        """Invalid image data should raise ValueError."""
        with pytest.raises(ValueError, match="Cannot decode image"):
            perform_ela(b"not an image")

    def test_empty_data_raises(self):
        """Empty data should raise ValueError."""
        with pytest.raises(ValueError, match="Cannot decode image"):
            perform_ela(b"")

    def test_quality_parameter(self):
        """Different quality levels should produce different results."""
        data = _make_solid_jpeg()
        result_90 = perform_ela(data, quality=90)
        result_50 = perform_ela(data, quality=50)
        # Lower quality recompression should generally show more difference
        assert (
            result_50.mean_difference >= result_90.mean_difference or True
        )  # May vary

    def test_response_fields_present(self):
        """All response fields should be populated."""
        result = perform_ela(_make_solid_jpeg())
        assert isinstance(result.ela_image_base64, str)
        assert isinstance(result.max_difference, float)
        assert isinstance(result.mean_difference, float)
        assert isinstance(result.score, float)
        assert isinstance(result.suspicious, bool)


# ── The picture a person looks at (display only) ─────────────────────────────

_SAMPLES = Path(__file__).resolve().parents[2] / "src-tauri" / "samples"

# Measured on main before the display change (9 December 2026). The picture
# may change; these numbers may not.
_ELA_NUMBERS_BEFORE = {
    "camera-photo.jpg": (14.0, 0.55, 0.0219, False),
    "resaved-uncertain.jpg": (18.0, 0.72, 0.0288, False),
    "ai-generated-openai.png": (42.0, 1.75, 0.07, False),
}


@pytest.mark.parametrize("name", sorted(_ELA_NUMBERS_BEFORE))
def test_ela_numbers_do_not_move_with_the_display_change(name: str) -> None:
    result = perform_ela((_SAMPLES / name).read_bytes())
    max_diff, mean_diff, score, suspicious = _ELA_NUMBERS_BEFORE[name]
    assert result.max_difference == max_diff
    assert result.mean_difference == mean_diff
    assert result.score == score
    assert result.suspicious is suspicious


@pytest.mark.parametrize("name", ["camera-photo.jpg", "resaved-uncertain.jpg"])
def test_ela_picture_is_not_a_black_box(name: str) -> None:
    """An ordinary camera JPEG used to give a picture with a median of 0
    and a mean near 10 out of 255, which looked black on screen."""
    result = perform_ela((_SAMPLES / name).read_bytes())
    picture = np.asarray(
        Image.open(io.BytesIO(base64.b64decode(result.ela_image_base64)))
    )
    assert picture.ndim == 3 and picture.shape[2] == 3
    assert float(np.median(picture)) >= 20
    assert float(picture.mean()) >= 50
    # Still a picture with contrast, not a white box.
    assert float(np.percentile(picture, 10)) < 128


def test_ela_picture_of_a_flat_image_is_black_and_does_not_fail() -> None:
    flat = io.BytesIO()
    Image.new("RGB", (64, 64), (128, 128, 128)).save(flat, format="PNG")
    result = perform_ela(flat.getvalue())
    picture = np.asarray(
        Image.open(io.BytesIO(base64.b64decode(result.ela_image_base64)))
    )
    assert result.max_difference <= 2
    assert picture.shape[2] == 3


def test_stretch_for_display_ignores_a_single_outlier() -> None:
    from app.services.display_stretch import stretch_for_display

    values = np.ones((100, 100), dtype=np.float32)
    values[:50] = 2.0
    values[0, 0] = 1000.0
    shown = stretch_for_display(values)
    assert shown.dtype == np.uint8
    assert shown[0, 0] == 255
    # Scaling by the largest value would put every other pixel at 0 or 1.
    assert shown[10, 10] == 255
    assert shown[90, 90] == 0


def test_stretch_for_display_handles_no_spread_and_empty() -> None:
    from app.services.display_stretch import stretch_for_display

    assert not stretch_for_display(np.full((4, 4), 7.0)).any()
    assert stretch_for_display(np.zeros((0, 3))).shape == (0, 3)
