# SPDX-License-Identifier: AGPL-3.0-or-later

"""Tests for the picture the DCT analysis hands back."""


def test_dct_picture_is_not_a_black_box() -> None:
    """Display only (9 December 2026): min/max scaling left the DCT picture
    of an ordinary camera JPEG with a median of 0."""
    import base64
    import io
    from pathlib import Path

    import numpy as np
    from PIL import Image

    from app.services.dct_analysis import analyse_dct

    sample = (
        Path(__file__).resolve().parents[2]
        / "src-tauri"
        / "samples"
        / "resaved-uncertain.jpg"
    )
    result = analyse_dct(sample.read_bytes())
    picture = np.asarray(
        Image.open(io.BytesIO(base64.b64decode(result["heatmapBase64"])))
    )
    assert float(np.median(picture)) >= 10
    assert float(picture.mean()) >= 40
    assert float(np.percentile(picture, 10)) < 128


def test_dct_numbers_do_not_move_with_the_display_change() -> None:
    """Measured on main before the picture changed."""
    from pathlib import Path

    import pytest

    from app.services.dct_analysis import analyse_dct

    sample = (
        Path(__file__).resolve().parents[2]
        / "src-tauri"
        / "samples"
        / "resaved-uncertain.jpg"
    )
    result = analyse_dct(sample.read_bytes())
    assert result["dcStd"] == pytest.approx(403.854147, abs=1e-5)
    assert result["acMean"] == pytest.approx(12497.705765, abs=1e-5)
    assert result["acStd"] == pytest.approx(28963.714888, abs=1e-5)
    assert result["acCoefficientOfVariation"] == pytest.approx(2.317523, abs=1e-6)
    assert result["score"] == 1.0
    assert result["suspicious"] is True
