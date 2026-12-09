# SPDX-License-Identifier: AGPL-3.0-or-later

"""v1.3.0 memory: the screenshot pre-check is skipped only when its result
could never be used (the bypass needs a confidence above 0.70)."""

import io
import itertools

import numpy as np
from PIL import Image

from app.services import deepfake as D


def _image(fmt: str, size=(1200, 900), exif: bool = False) -> bytes:
    arr = np.full((size[1], size[0], 3), 240, dtype=np.uint8)  # flat, UI-like
    arr[100:110, :, :] = 20  # a sharp one-colour bar
    im = Image.fromarray(arr)
    buf = io.BytesIO()
    kw = {}
    if exif:
        e = Image.Exif()
        e[0x010F] = "TestCam"
        kw["exif"] = e.tobytes()
    im.save(buf, fmt, **kw)
    return buf.getvalue()


def test_weights_cap_the_skipped_case_at_the_bypass_line():
    # With PNG, no-EXIF and screen size all 0, the most the score can reach
    # is the sum of the other four weights. It must not pass the line, or the
    # skip would hide a bypass. A re-weighting that breaks this fails here.
    w = D._SCREENSHOT_WEIGHTS
    best = sum(
        v
        for k, v in w.items()
        if k not in ("png_format", "no_exif", "screen_resolution")
    )
    assert round(best, 4) <= D._SCREENSHOT_BYPASS_MIN


def test_every_header_combination_matches_the_score_ceiling():
    w = D._SCREENSHOT_WEIGHTS
    for png, no_exif, screen in itertools.product((0.0, 1.0), repeat=3):
        fixed = {"png_format": png, "no_exif": no_exif, "screen_resolution": screen}
        best = sum(v * fixed.get(k, 1.0) for k, v in w.items())
        possible = round(best, 4) > D._SCREENSHOT_BYPASS_MIN
        # Only the JPEG-with-EXIF-at-a-non-screen-size case is skipped.
        assert possible == (png == 1.0 or no_exif == 1.0 or screen == 1.0)


def test_camera_jpeg_skips_and_could_not_have_bypassed():
    b = _image("JPEG", exif=True)
    assert not D.screenshot_bypass_possible(b)
    flag, conf, _ = D.is_likely_screenshot(b)
    assert not (flag and conf > D._SCREENSHOT_BYPASS_MIN)


def test_png_jpeg_without_exif_and_screen_sizes_still_run():
    assert D.screenshot_bypass_possible(_image("PNG"))
    assert D.screenshot_bypass_possible(_image("JPEG", exif=False))
    assert D.screenshot_bypass_possible(_image("JPEG", size=(1920, 1080), exif=True))


def test_undecodable_bytes_are_not_skipped():
    assert D.screenshot_bypass_possible(b"not an image")
