# SPDX-License-Identifier: AGPL-3.0-or-later

"""The ELA picture a person looks at: brightness scale, size and smoothing.

Display only. The numbers the verdict reads are pinned in test_ela.py and
must not move with anything here.

Why (review of 9 December 2026): the picture drew a difference of 2 in 255
as full white on a clean camera photo, turned rounding noise into white
specks on a JPEG last saved at quality 90, and was too small to enlarge.
"""

import base64
import io
from pathlib import Path

import numpy as np
from PIL import Image

from app.services.display_stretch import (
    DISPLAY_MAX_SIDE,
    ELA_DISPLAY_FLOOR,
    block_mean,
    box_smooth,
    display_step_for,
    stretch_with_floor,
)
from app.services.ela import perform_ela

_SAMPLES = Path(__file__).resolve().parents[2] / "src-tauri" / "samples"


def _jpeg(image: Image.Image, quality: int) -> bytes:
    buf = io.BytesIO()
    image.save(buf, format="JPEG", quality=quality)
    return buf.getvalue()


def _picture(data: bytes) -> np.ndarray:
    result = perform_ela(data)
    return np.asarray(Image.open(io.BytesIO(base64.b64decode(result.ela_image_base64))))


def _camera() -> Image.Image:
    return Image.open(_SAMPLES / "camera-photo.jpg").convert("RGB")


# ── Brightness scale ─────────────────────────────────────────────────────────


def test_tiny_differences_are_not_drawn_white() -> None:
    """Rounding noise (0.125 of 255 in a few places) stays near black."""
    values = np.zeros((100, 100), dtype=np.float32)
    values[::7, ::7] = 0.125
    shown = stretch_with_floor(values)
    assert shown.dtype == np.uint8
    assert int(shown.max()) <= 40
    assert float((shown == 0).mean()) > 0.9


def test_zero_is_black_and_the_floor_is_white() -> None:
    values = np.array(
        [[0.0, ELA_DISPLAY_FLOOR / 4, ELA_DISPLAY_FLOOR]], dtype=np.float32
    )
    shown = stretch_with_floor(values, percentile=100.0)
    assert shown[0, 0] == 0
    assert shown[0, 2] == 255
    assert 100 <= shown[0, 1] <= 160


def test_a_large_difference_stands_out_from_ordinary_texture() -> None:
    """Texture at 2 of 255 is mid grey; a region at 30 is white."""
    values = np.full((200, 200), 0.25, dtype=np.float32)
    values[:100] = 2.0
    values[150:190, 150:190] = 30.0
    shown = stretch_with_floor(values)
    assert shown[170, 170] == 255
    assert shown[50, 50] < 160
    assert shown[120, 50] < 64


def test_differences_above_the_floor_are_scaled_so_they_do_not_burn_out() -> None:
    values = np.linspace(0.0, 100.0, 10_000, dtype=np.float32).reshape(100, 100)
    shown = stretch_with_floor(values)
    assert float((shown == 255).mean()) < 0.02


def test_no_spread_and_empty() -> None:
    assert not stretch_with_floor(np.zeros((4, 4))).any()
    assert stretch_with_floor(np.zeros((0, 3))).shape == (0, 3)
    # A flat array below the floor is an even dim grey, not white.
    flat = stretch_with_floor(np.full((4, 4), 1.0))
    assert flat.min() == flat.max() < 128


def test_clean_camera_photo_is_mostly_dark_and_not_a_black_box() -> None:
    picture = _picture((_SAMPLES / "camera-photo.jpg").read_bytes())
    # Not white: the tree line was a full-white band before.
    assert float((picture >= 200).mean()) < 0.005
    assert float(np.median(picture)) < 96
    # Not black either (the fault of 9 December 2026).
    assert float(np.median(picture)) >= 20
    assert float(picture.mean()) >= 30


def test_jpeg_resaved_at_quality_90_has_no_white_specks() -> None:
    """Near-zero range: the picture is evenly dark, and the numbers are the
    ones the app reads to show a sentence in place of the picture."""
    data = _jpeg(_camera(), 90)
    result = perform_ela(data)
    picture = np.asarray(
        Image.open(io.BytesIO(base64.b64decode(result.ela_image_base64)))
    )
    assert int(picture.max()) <= 96
    assert float((picture <= 40).mean()) > 0.99
    # ui/src/lib/detectorVisuals.ts: elaTooSmallToShow reads these numbers.
    assert result.mean_difference < 0.05
    assert result.max_difference <= 2


def test_a_small_textured_patch_on_a_flat_image_keeps_a_readable_picture() -> None:
    """The mean is tiny here, yet the patch is plain to see. The app must
    not swap this picture for the too-small sentence, which is why that
    rule also reads the largest difference."""
    rng = np.random.default_rng(1)
    flat = np.full((1000, 1500, 3), 128, dtype=np.uint8)
    flat[450:525, 700:800] = rng.integers(0, 255, (75, 100, 3), dtype=np.uint8)
    result = perform_ela(_jpeg(Image.fromarray(flat), 95))
    picture = np.asarray(
        Image.open(io.BytesIO(base64.b64decode(result.ela_image_base64)))
    )
    assert result.mean_difference < 0.05
    assert result.max_difference > 2
    assert int(picture[460:515, 710:790].max()) >= 200


def test_pasted_patch_is_brighter_than_the_smooth_area_around_it() -> None:
    """A patch that was never compressed, pasted into a photo that was.

    The patch is brighter than the picture as a whole. It is not brighter
    than ordinary fine texture such as trees, which is why the words under
    the picture say that the picture alone cannot show an edit.
    """
    camera = _camera()
    width, height = camera.size
    base = Image.open(io.BytesIO(_jpeg(camera, 75))).convert("RGB")
    fresh = Image.open(_SAMPLES / "ai-generated-openai.png").convert("RGB")
    pw, ph = width // 5, height // 5
    left, top = width // 3, height * 2 // 3  # in the snow, away from the trees
    patch = fresh.resize((width, height)).crop((0, 0, pw, ph))
    base.paste(patch, (left, top))
    picture = _picture(_jpeg(base, 98)).astype(np.float32).mean(axis=2)

    scale = picture.shape[1] / width
    box = picture[
        int(top * scale) : int((top + ph) * scale),
        int(left * scale) : int((left + pw) * scale),
    ]
    assert float(box.mean()) > 1.5 * float(np.median(picture))
    assert float((picture >= 250).mean()) < 0.005


# ── Size ─────────────────────────────────────────────────────────────────────


def test_display_step() -> None:
    assert display_step_for(602, 800) == 1
    assert display_step_for(1600, 1200) == 1
    assert display_step_for(1601, 1200) == 2
    assert display_step_for(3072, 4080) == 3
    # 48 MP: a 1600 x 1200 picture, not a full-size copy.
    assert display_step_for(8000, 6000) == 5
    # Never more than the short side, or a thin image would have no rows.
    assert display_step_for(4000, 3) == 3
    assert display_step_for(4000, 1) == 1
    assert display_step_for(1, 1) == 1


def test_a_very_thin_image_still_gets_a_picture() -> None:
    """A step larger than the short side left no rows, and ELA failed."""
    rng = np.random.default_rng(11)
    for width, height in ((4000, 1), (1, 1700), (4000, 3), (2, 2)):
        thin = Image.fromarray(rng.integers(0, 255, (height, width, 3), dtype=np.uint8))
        picture = _picture(_jpeg(thin, 85))
        assert picture.size > 0
        assert picture.shape[0] <= height and picture.shape[1] <= width


def test_picture_is_large_enough_to_enlarge_and_never_larger_than_the_file() -> None:
    big = _picture((_SAMPLES / "camera-photo.jpg").read_bytes())
    assert max(big.shape[:2]) <= DISPLAY_MAX_SIDE
    assert max(big.shape[:2]) >= 1000

    small = _picture((_SAMPLES / "resaved-uncertain.jpg").read_bytes())
    assert small.shape[:2] == (800, 602)

    tiny = _picture(_jpeg(_camera().resize((48, 36)), 90))
    assert tiny.shape[:2] == (36, 48)


def test_a_long_thin_image_is_capped_on_its_long_side() -> None:
    rng = np.random.default_rng(7)
    strip = Image.fromarray(rng.integers(0, 255, (120, 3300, 3), dtype=np.uint8))
    picture = _picture(_jpeg(strip, 80))
    assert picture.shape[1] == 3300 // 3
    assert picture.shape[1] <= DISPLAY_MAX_SIDE


# ── Smoothing ────────────────────────────────────────────────────────────────


def test_block_mean_matches_a_plain_mean_and_drops_ragged_edges() -> None:
    rng = np.random.default_rng(3)
    arr = rng.integers(0, 255, (203, 131, 3), dtype=np.uint8)
    got = block_mean(arr, 3)
    assert got.shape == (67, 43, 3)
    want = arr[:201, :129].reshape(67, 3, 43, 3, 3).mean(axis=(1, 3))
    assert np.allclose(got, want, atol=1e-4)
    assert block_mean(arr, 1).shape == arr.shape


def test_box_smooth_matches_a_plain_neighbourhood_mean() -> None:
    rng = np.random.default_rng(5)
    arr = rng.random((7, 9, 3), dtype=np.float32)
    for size in (2, 3, 4):
        before = size // 2
        after = size - 1 - before
        padded = np.pad(arr, ((before, after), (before, after), (0, 0)), mode="edge")
        want = np.zeros_like(arr)
        for i in range(arr.shape[0]):
            for j in range(arr.shape[1]):
                want[i, j] = padded[i : i + size, j : j + size].mean(axis=(0, 1))
        got = box_smooth(arr, size)
        assert got.shape == arr.shape
        assert np.allclose(got, want, atol=1e-5)
    assert np.array_equal(box_smooth(arr, 1), arr)
