# SPDX-License-Identifier: AGPL-3.0-or-later

"""HEIC and AVIF to PNG for the app's fingerprints (v1.3.0).

The pictures are made here, in memory, with the same libraries the sidecar
ships. No fixture files and no corpus data.
"""

import io

import pytest
from PIL import Image

from app.services.fingerprint_decode import DecodeRefused, decode_to_png
from tests.sidecar_auth import AUTH_HEADERS


def _picture(size=(320, 200)) -> Image.Image:
    img = Image.new("RGB", size)
    img.putdata(
        [
            ((x * 7) % 256, (y * 5) % 256, 90)
            for y in range(size[1])
            for x in range(size[0])
        ]
    )
    return img


def _encode(fmt: str, size=(320, 200)) -> bytes:
    if fmt == "HEIF":
        import pillow_heif

        pillow_heif.register_heif_opener()
    else:
        import pillow_avif  # noqa: F401
    buf = io.BytesIO()
    _picture(size).save(buf, format=fmt, quality=90)
    return buf.getvalue()


@pytest.mark.parametrize("fmt", ["HEIF", "AVIF"])
def test_decodes_to_png_of_the_same_size(fmt):
    png = decode_to_png(_encode(fmt))
    out = Image.open(io.BytesIO(png))
    assert out.format == "PNG"
    assert out.size == (320, 200)


def test_refuses_other_formats():
    buf = io.BytesIO()
    _picture().save(buf, format="JPEG")
    with pytest.raises(DecodeRefused):
        decode_to_png(buf.getvalue())
    with pytest.raises(DecodeRefused):
        decode_to_png(b"not a picture at all")


def test_refuses_a_picture_over_the_pixel_limit():
    with pytest.raises(DecodeRefused, match="pixel limit"):
        decode_to_png(_encode("AVIF"), max_pixels=1000)


@pytest.fixture()
def client():
    from fastapi import FastAPI
    from fastapi.testclient import TestClient

    from app.api.forensics import router

    app = FastAPI()
    app.include_router(router, prefix="/forensics")
    return TestClient(app)


def test_endpoint_returns_png_and_refuses_jpeg(client):
    r = client.post(
        "/forensics/decode-png",
        files={"file": ("p.heic", _encode("HEIF"), "image/heic")},
        headers=AUTH_HEADERS,
    )
    assert r.status_code == 200, r.text
    assert r.headers["content-type"] == "image/png"
    assert Image.open(io.BytesIO(r.content)).size == (320, 200)

    buf = io.BytesIO()
    _picture().save(buf, format="JPEG")
    r = client.post(
        "/forensics/decode-png",
        files={"file": ("p.jpg", buf.getvalue(), "image/jpeg")},
        headers=AUTH_HEADERS,
    )
    assert r.status_code == 415
