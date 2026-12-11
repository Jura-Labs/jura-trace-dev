# SPDX-License-Identifier: AGPL-3.0-or-later

"""v1.3.0 W1: a very confident probe on a small stripped file floors the score."""

import io

import numpy as np
import pytest
from PIL import Image, ImageCms

from app.services import deepfake as D


def _jpeg(size=(1024, 1024), icc=False) -> bytes:
    arr = np.random.default_rng(7).integers(
        60, 190, (size[1], size[0], 3), dtype=np.uint8
    )
    img = Image.fromarray(arr)
    buf = io.BytesIO()
    kw = {"quality": 85}
    if icc:
        kw["icc_profile"] = ImageCms.ImageCmsProfile(
            ImageCms.createProfile("sRGB")
        ).tobytes()
    img.save(buf, "JPEG", **kw)
    return buf.getvalue()


_REAL_PROBE_IS_B2 = D._probe_is_b2


@pytest.fixture(autouse=True)
def _b2_probe(monkeypatch):
    # The floor applies to B2 probe scores only; these tests are about B2.
    monkeypatch.setattr(D, "_probe_is_b2", lambda: True)


def _score(b: bytes, probe: float, cam: bool = False) -> float:
    resp, _ = D._perform_deepfake_detection_impl(
        b, mime_type="image/jpeg", has_camera_exif=cam, univfd_score=probe
    )
    return resp.score


class TestSmallStrippedFile:
    def test_small_no_icc(self):
        assert D._small_stripped_file(_jpeg((1024, 1024)))

    def test_icc_profile_excludes(self):
        assert not D._small_stripped_file(_jpeg((1024, 1024), icc=True))

    def test_over_limit_excludes(self):
        # 2000 x 1300 = 2.6 MP
        assert not D._small_stripped_file(_jpeg((2000, 1300)))

    def test_rounding_at_limit(self):
        # 2500 x 1001 = 2.5025 MP, rounds to 2.5: inside, as in the replay
        assert D._small_stripped_file(_jpeg((2500, 1001)))

    def test_undecodable(self):
        assert not D._small_stripped_file(b"not an image")


class TestProbeFloor:
    def test_constants(self):
        assert D.PROBE_FLOOR_MIN_PROBE == 0.90
        assert D.PROBE_FLOOR_SCORE == 0.67
        assert D.SYNTHETIC_THRESHOLD == 0.66
        assert D.PROBE_FLOOR_MAX_MEGAPIXELS == 2.5
        assert D.PROBE_FLOOR_SCORE > D.SYNTHETIC_THRESHOLD

    def test_confident_probe_small_stripped_reaches_floor(self):
        assert _score(_jpeg(), 0.95) >= D.PROBE_FLOOR_SCORE - 1e-9

    def test_probe_below_threshold_not_floored(self):
        b = _jpeg()
        # 0.89 must give the plain blend: never more than with the floor off
        assert _score(b, 0.89) <= _score(b, 0.95) + 1e-9

    def test_camera_exif_not_floored(self, monkeypatch):
        b = _jpeg()
        with_cam = _score(b, 0.95, cam=True)
        monkeypatch.setattr(D, "PROBE_FLOOR_MIN_PROBE", 2.0)  # floor off
        assert with_cam == pytest.approx(_score(b, 0.95, cam=True))

    def test_icc_not_floored(self, monkeypatch):
        b = _jpeg(icc=True)
        on = _score(b, 0.95)
        monkeypatch.setattr(D, "PROBE_FLOOR_MIN_PROBE", 2.0)
        assert on == pytest.approx(_score(b, 0.95))

    def test_raise_only(self, monkeypatch):
        b = _jpeg()
        on = _score(b, 0.99)
        monkeypatch.setattr(D, "PROBE_FLOOR_MIN_PROBE", 2.0)
        assert on >= _score(b, 0.99) - 1e-9


def test_floor_is_off_when_the_v10onnx_probe_is_in_use(monkeypatch):
    """Without the B2 probe the score is exactly the floor-off score."""
    b = _jpeg((1024, 1024))
    for probe in (0.91, 0.97, 0.99):
        monkeypatch.setattr(D, "_probe_is_b2", lambda: False)
        v10 = _score(b, probe)
        monkeypatch.setattr(D, "_probe_is_b2", lambda: True)
        monkeypatch.setattr(D, "PROBE_FLOOR_MIN_PROBE", 2.0)
        floor_off = _score(b, probe)
        monkeypatch.undo()
        assert v10 == floor_off


def test_probe_is_b2_is_false_when_clip_detector_fails(monkeypatch):
    from app.services import clip_detector

    def boom():
        raise RuntimeError("no B2 file")

    monkeypatch.setattr(clip_detector, "_b2_active", boom)
    assert _REAL_PROBE_IS_B2() is False
