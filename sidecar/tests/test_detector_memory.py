# SPDX-License-Identifier: AGPL-3.0-or-later

"""v1.3.0: memory limits in copy-move and JPEG ghost (8 GB laptop target)."""

import io

import numpy as np
from PIL import Image

from app.services import copy_move as CM
from app.services import jpeg_ghost as JG


def _cloned_jpeg(size=(1600, 1200)) -> bytes:
    rng = np.random.default_rng(5)
    arr = rng.integers(40, 210, (size[1], size[0], 3), dtype=np.uint8)
    arr = np.asarray(
        Image.fromarray(arr).resize((size[0] // 4, size[1] // 4)).resize(size)
    )
    arr = arr.copy()
    arr[700:1000, 1100:1400] = arr[100:400, 100:400]
    buf = io.BytesIO()
    Image.fromarray(arr).save(buf, "JPEG", quality=95)
    return buf.getvalue()


class TestCopyMoveCap:
    def test_small_image_untouched(self):
        a = np.zeros((100, 200, 3), dtype=np.uint8)
        out, scale = CM._cap_pixels(a)
        assert out is a and scale == 1.0

    def test_large_image_reduced(self, monkeypatch):
        monkeypatch.setattr(CM, "COPY_MOVE_MAX_PIXELS", 10_000)
        out, scale = CM._cap_pixels(np.zeros((300, 400, 3), dtype=np.uint8))
        assert out.shape[0] * out.shape[1] <= 10_000
        assert abs(scale - (10_000 / 120_000) ** 0.5) < 1e-9

    def test_regions_in_original_pixels(self, monkeypatch):
        b = _cloned_jpeg()
        monkeypatch.setattr(CM, "COPY_MOVE_MAX_PIXELS", 480_000)  # 1600x1200 -> 800x600
        res = CM.perform_copy_move_detection(b, max_features=5000)
        for r in res.clone_regions:
            assert 0 <= r["x"] < 1600 and 0 <= r["y"] < 1200
            assert r["x"] + r["width"] <= 1600 + 2 and r["y"] + r["height"] <= 1200 + 2
        if res.clone_regions:
            assert max(r["x"] + r["width"] for r in res.clone_regions) > 800


class TestJpegGhostStrips:
    def test_strip_size_is_block_multiple(self):
        assert JG._STRIP_ROWS % JG.BLOCK_SIZE == 0

    def test_image_taller_than_one_strip(self):
        h = JG._STRIP_ROWS * 2 + 3 * JG.BLOCK_SIZE + 5
        arr = np.random.default_rng(1).integers(0, 255, (h, 96, 3), dtype=np.uint8)
        buf = io.BytesIO()
        Image.fromarray(arr).save(buf, "JPEG", quality=85)
        res = JG.perform_jpeg_ghost_detection(buf.getvalue())
        assert res.total_blocks == (h // JG.BLOCK_SIZE) * (96 // JG.BLOCK_SIZE)
