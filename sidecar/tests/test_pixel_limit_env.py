# SPDX-License-Identifier: AGPL-3.0-or-later

"""The sidecar sets OpenCV's pixel limit before OpenCV can be imported."""

import pathlib

MAIN = pathlib.Path(__file__).resolve().parents[1] / "main.py"


def test_opencv_pixel_limit_is_set_before_any_import_that_loads_cv2():
    source = MAIN.read_text(encoding="utf-8")
    setter = source.index(
        'os.environ.setdefault("OPENCV_IO_MAX_IMAGE_PIXELS", "178956970")'
    )
    # Everything that can bring in cv2 comes from the app package.
    first_app_import = source.index("from app.")
    assert setter < first_app_import
    assert "import cv2" not in source[:setter]
