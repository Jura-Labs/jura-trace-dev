# SPDX-License-Identifier: AGPL-3.0-or-later
"""
TrustMark-Q port (B1, BL-WM-001).

The packet and BCH tests need nothing. The image tests need Adobe's Q weights
(scripts/fetch-trustmark-models.sh). They skip when the weights are absent,
except where JURA_REQUIRE_TRUSTMARK_MODELS=1 (CI), where they fail instead,
so a missing fetch cannot hide them.
"""

import importlib.util
import io
import json
import os
import random
from pathlib import Path

import pytest
from PIL import Image

from app.services.trustmark import bch, codec, payload

FIXTURES = Path(__file__).parent / "fixtures" / "trustmark"
SAMPLE_PHOTO = (
    Path(__file__).resolve().parents[2] / "src-tauri" / "samples" / "camera-photo.jpg"
)


def _load_make_fixtures():
    spec = importlib.util.spec_from_file_location(
        "make_fixtures", FIXTURES / "make_fixtures.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _flip(bits: str, positions) -> str:
    chars = list(bits)
    for i in positions:
        chars[i] = "1" if chars[i] == "0" else "0"
    return "".join(chars)


# ── Packets and BCH (no weights needed) ──────────────────────────────────────


class TestPacket:
    def test_generator_has_35_check_bits(self):
        assert bch.ecc_bit_count(5) == payload.ECC_BITS == 35

    def test_packets_match_the_crate(self):
        codewords = json.loads((FIXTURES / "codewords.json").read_text())
        assert len(codewords) >= 20
        for data, expected in codewords.items():
            assert payload.encode_packet(data) == expected, data

    def test_packet_shape(self):
        pk = payload.encode_packet("1" * 61)
        assert len(pk) == 100
        assert pk.endswith("0001")

    def test_short_data_is_padded_on_the_right(self):
        assert payload.encode_packet("101")[:61] == "101" + "0" * 58

    @pytest.mark.parametrize("bad", ["2", "10a", "1" * 62])
    def test_bad_data_is_refused(self, bad):
        with pytest.raises(ValueError):
            payload.encode_packet(bad)

    def test_up_to_five_flips_are_corrected(self):
        rng = random.Random(5)
        for _ in range(300):
            data = "".join(rng.choice("01") for _ in range(61))
            pk = payload.encode_packet(data)
            k = rng.randint(0, 5)
            got = payload.decode_packet(_flip(pk, rng.sample(range(96), k)))
            assert got is not None
            assert got.data == data
            assert got.bits_corrected == k

    def test_more_than_five_flips_rarely_pass_and_never_as_the_original(self):
        rng = random.Random(6)
        passed = 0
        for _ in range(300):
            data = "".join(rng.choice("01") for _ in range(61))
            pk = payload.encode_packet(data)
            got = payload.decode_packet(
                _flip(pk, rng.sample(range(96), rng.randint(6, 20)))
            )
            if got is not None:
                passed += 1
                assert got.data != data
        assert passed < 15  # a few miscorrections are expected; most must fail

    def test_other_schemas_are_not_read(self):
        pk = payload.encode_packet("1" * 61)
        assert payload.decode_packet(pk[:-2] + "00") is None  # BCH_SUPER
        assert payload.decode_packet(pk[:-2] + "11") is None  # BCH_3

    def test_flips_in_the_two_unused_version_bits_are_ignored(self):
        pk = payload.encode_packet("1" * 61)
        assert payload.decode_packet(pk[:96] + "1101").data == "1" * 61

    def test_a_correction_that_lands_in_the_padding_is_refused(self):
        rng = random.Random(8)
        refused = 0
        for _ in range(2000):
            raw = "".join(rng.choice("01") for _ in range(98)) + "01"
            got = payload.decode_packet(raw)
            if got is None:
                refused += 1
        # Random noise must almost never pass all three checks.
        assert refused > 1990

    def test_malformed_raw_is_an_error(self):
        with pytest.raises(ValueError):
            payload.decode_packet("01" * 10)


class TestGeometryAndPsnr:
    @pytest.mark.parametrize(
        "size,expected",
        [
            ((300, 300), False),
            ((600, 300), False),  # exactly 2:1 marks the whole picture
            ((300, 600), False),
            ((601, 300), True),
            ((300, 601), True),
            ((900, 300), True),
        ],
    )
    def test_centre_only_above_two_to_one(self, size, expected):
        assert codec.centre_only(*size) is expected
        assert (codec._crop_box(*size) != (0, 0, *size)) is expected

    def test_psnr_of_identical_pixels_is_none(self):
        img = Image.new("RGB", (8, 8), (10, 20, 30))
        assert codec.psnr(img, img.copy()) is None

    def test_psnr_of_a_known_difference(self):
        a = Image.new("RGB", (8, 8), (100, 100, 100))
        b = Image.new("RGB", (8, 8), (101, 101, 101))  # MSE 1
        assert codec.psnr(a, b) == pytest.approx(48.1308, abs=1e-3)

    def test_psnr_of_different_sizes_is_none(self):
        assert codec.psnr(Image.new("RGB", (8, 8)), Image.new("RGB", (8, 9))) is None


# ── Images (weights needed) ─────────────────────────────────────────────────

if os.environ.get("JURA_REQUIRE_TRUSTMARK_MODELS") == "1":
    needs_models = pytest.mark.usefixtures()
else:
    needs_models = pytest.mark.skipif(
        not codec.models_present(), reason="TrustMark Q weights not fetched"
    )


def _jpeg(img: Image.Image, quality: int) -> Image.Image:
    buf = io.BytesIO()
    img.save(buf, format="JPEG", quality=quality)
    buf.seek(0)
    return Image.open(buf).convert("RGB")


def _inputs():
    mf = _load_make_fixtures()
    photo = Image.open(SAMPLE_PHOTO).convert("RGB")
    photo.thumbnail((480, 480))
    return {
        "photo_480": photo,
        "synthetic_320x240": mf.synthetic(320, 240, 1),
        "synthetic_200x200": mf.synthetic(200, 200, 2),
        "synthetic_tall_180x420": mf.synthetic(180, 420, 3),
    }


@needs_models
class TestImages:
    def test_reads_the_crates_marks(self):
        ref = json.loads((FIXTURES / "crate.json").read_text())
        for name in ref["files"]:
            reading = codec.read(Image.open(FIXTURES / "crate" / name))
            assert reading.candidate is not None, name
            assert reading.candidate.data == ref["payload"], name
            same = sum(a == b for a, b in zip(reading.raw, ref["files"][name]["raw"]))
            assert same >= 97, (name, same)

    @pytest.mark.parametrize("name", list(_inputs().keys()))
    def test_round_trip_survives_jpeg_70(self, name):
        img = _inputs()[name]
        data = "0110" * 15 + "1"
        marked = codec.embed(img, data)
        assert marked.size == img.size
        reading = codec.read(_jpeg(marked, 70))
        assert reading.candidate is not None
        assert reading.candidate.data == data

    def test_unmarked_inputs_give_no_candidate(self):
        for name, img in _inputs().items():
            assert codec.read(img).candidate is None, name

    def test_mark_is_faint(self):
        import numpy as np

        img = _inputs()["photo_480"]
        marked = codec.embed(img, "1" * 61)
        diff = np.asarray(marked, dtype=np.float32) - np.asarray(img, dtype=np.float32)
        psnr = 10 * np.log10(255.0**2 / float(np.mean(diff**2)))
        assert psnr > 35

    def test_rgba_input_is_accepted(self):
        img = _inputs()["synthetic_320x240"].convert("RGBA")
        marked = codec.embed(img, "1" * 61)
        assert marked.mode == "RGB"
        assert codec.read(marked).candidate.data == "1" * 61


# ── Endpoints ───────────────────────────────────────────────────────────────


def _png_bytes(img: Image.Image) -> bytes:
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    return buf.getvalue()


@pytest.fixture()
def client():
    from fastapi import FastAPI
    from fastapi.testclient import TestClient

    from app.api.forensics import router

    app = FastAPI()
    app.include_router(router, prefix="/forensics")
    return TestClient(app)


def _get(body: dict, snake: str, camel: str):
    return body[snake] if snake in body else body[camel]


@needs_models
class TestEndpoints:
    def test_embed_then_read(self, client):
        import base64

        img = _load_make_fixtures().synthetic(400, 300, 1)
        r = client.post(
            "/forensics/trustmark/embed",
            params={"data_bits": "1" * 61},
            files={"file": ("a.png", _png_bytes(img), "image/png")},
        )
        assert r.status_code == 200, r.text
        assert r.json()["format"] == "png" and r.json()["converted"] is False
        assert r.json()["psnr"] > 30
        assert _get(r.json(), "centre_only", "centreOnly") is False
        marked = base64.b64decode(_get(r.json(), "image_base64", "imageBase64"))
        r = client.post(
            "/forensics/trustmark/read",
            files={"file": ("b.png", marked, "image/png")},
        )
        assert r.status_code == 200, r.text
        body = r.json()
        assert _get(body, "models_available", "modelsAvailable") is True
        assert body["candidate"] == "1" * 61

    def test_read_of_unmarked_has_no_candidate(self, client):
        img = _inputs()["synthetic_200x200"]
        r = client.post(
            "/forensics/trustmark/read",
            files={"file": ("a.png", _png_bytes(img), "image/png")},
        )
        assert r.status_code == 200
        assert r.json()["candidate"] is None

    @pytest.mark.parametrize("bits", ["2", "1" * 60, "1" * 62])
    def test_embed_refuses_bad_bits(self, client, bits):
        img = _inputs()["synthetic_200x200"]
        r = client.post(
            "/forensics/trustmark/embed",
            params={"data_bits": bits},
            files={"file": ("a.png", _png_bytes(img), "image/png")},
        )
        assert r.status_code == 422


def test_read_without_weights_says_so(client, monkeypatch, tmp_path):
    monkeypatch.setenv("JURA_MODELS_DIR", str(tmp_path))
    img = _inputs()["synthetic_200x200"]
    r = client.post(
        "/forensics/trustmark/read",
        files={"file": ("a.png", _png_bytes(img), "image/png")},
    )
    assert r.status_code == 200
    body = r.json()
    assert _get(body, "models_available", "modelsAvailable") is False
    assert body["candidate"] is None


# ── Whole files (weights needed) ────────────────────────────────────────────


def _file_bytes(img: Image.Image, fmt: str, **kwargs) -> bytes:
    buf = io.BytesIO()
    img.save(buf, format=fmt, **kwargs)
    return buf.getvalue()


ID = "10" * 30 + "1"


def _big() -> Image.Image:
    return _load_make_fixtures().synthetic(400, 300, 1)


@needs_models
class TestFiles:
    from app.services.trustmark import files as _files

    def test_jpeg_stays_jpeg_and_keeps_exif_but_not_orientation(self):
        files = self._files
        img = _big()
        exif = Image.Exif()
        exif[0x010F] = "ExampleCam"  # Make
        exif[0x0112] = 6  # rotate 90 on display
        exif.get_ifd(0x8769)[0x9003] = "2026:01:01 10:00:00"  # DateTimeOriginal
        marked = files.embed_file(_file_bytes(img, "JPEG", quality=95, exif=exif), ID)
        assert marked.format == "jpeg" and marked.converted is False
        out = Image.open(io.BytesIO(marked.data))
        assert out.format == "JPEG"
        # Turned upright: the stored pixels are now 300 x 400.
        assert out.size == (300, 400)
        got = out.getexif()
        assert got.get(0x010F) == "ExampleCam"
        assert 0x0112 not in got
        assert got.get_ifd(0x8769).get(0x9003) == "2026:01:01 10:00:00"
        assert files.read_file(marked.data).candidate.data == ID

    def test_a_retagged_copy_is_still_read_upright(self):
        files = self._files
        img = _big()
        marked = files.embed_file(_file_bytes(img, "PNG"), ID)
        upright = Image.open(io.BytesIO(marked.data))
        # A later tool stores the pixels rotated and tags them to display upright.
        exif = Image.Exif()
        exif[0x0112] = 6
        stored = upright.transpose(Image.Transpose.ROTATE_90)
        assert (
            files.read_file(_file_bytes(stored, "PNG", exif=exif)).candidate.data == ID
        )

    def test_icc_profile_is_kept(self):
        from PIL import ImageCms

        files = self._files
        icc = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
        img = _big()
        marked = files.embed_file(_file_bytes(img, "JPEG", icc_profile=icc), ID)
        assert Image.open(io.BytesIO(marked.data)).info.get("icc_profile") == icc

    def test_png_transparency_is_kept(self):
        import numpy as np

        files = self._files
        img = _big().convert("RGBA")
        alpha = Image.linear_gradient("L").resize(img.size)
        img.putalpha(alpha)
        marked = files.embed_file(_file_bytes(img, "PNG"), ID)
        assert marked.format == "png" and marked.converted is False
        out = Image.open(io.BytesIO(marked.data))
        assert out.mode == "RGBA"
        assert np.array_equal(np.asarray(out.getchannel("A")), np.asarray(alpha))
        assert files.read_file(marked.data).candidate.data == ID

    def test_psnr_is_reported_for_the_mark(self):
        marked = self._files.embed_file(_file_bytes(_big(), "PNG"), ID)
        assert marked.psnr is not None and 30 < marked.psnr < 70
        assert marked.centre_only is False

    def test_a_wide_picture_carries_the_mark_only_in_its_centre(self):
        files = self._files
        img = _load_make_fixtures().synthetic(900, 300, 4)
        marked = files.embed_file(_file_bytes(img, "PNG"), ID)
        assert marked.centre_only is True
        assert files.read_file(marked.data).candidate.data == ID
        out = Image.open(io.BytesIO(marked.data)).convert("RGB")
        # The centred square holds the mark; an end square does not.
        centre = out.crop((300, 0, 600, 300))
        end = out.crop((0, 0, 300, 300))
        assert codec.read(centre).candidate.data == ID
        assert codec.read(end).candidate is None

    def test_other_formats_become_png_and_say_so(self):
        files = self._files
        img = _big()
        marked = files.embed_file(_file_bytes(img, "WEBP", quality=95), ID)
        assert marked.format == "png" and marked.converted is True
        assert Image.open(io.BytesIO(marked.data)).format == "PNG"

    def test_unreadable_bytes_are_refused(self):
        with pytest.raises(self._files.UnreadableImage):
            self._files.embed_file(b"not an image", ID)

    def test_small_images_are_refused(self):
        img = _inputs()["synthetic_200x200"]
        with pytest.raises(ValueError, match="too small"):
            self._files.embed_file(_file_bytes(img, "PNG"), ID)

    def test_cmyk_and_grey_jpegs_come_back_as_rgb_jpegs_without_a_wrong_profile(self):
        from PIL import ImageCms

        files = self._files
        srgb = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
        for mode in ("CMYK", "L"):
            img = _big().convert(mode)
            # An RGB profile on a non-RGB image cannot be applied; it must not
            # be copied onto the RGB result either.
            marked = files.embed_file(
                _file_bytes(img, "JPEG", quality=95, icc_profile=srgb), ID
            )
            assert marked.format == "jpeg" and marked.converted is False, mode
            out = Image.open(io.BytesIO(marked.data))
            assert out.mode == "RGB", mode
            assert out.info.get("icc_profile") is None, mode
            assert files.read_file(marked.data).candidate.data == ID, mode

    def test_mpo_counts_as_jpeg(self):
        files = self._files
        img = _big()
        buf = io.BytesIO()
        img.save(
            buf, format="MPO", save_all=True, append_images=[img.copy()], quality=95
        )
        assert Image.open(io.BytesIO(buf.getvalue())).format == "MPO"
        marked = files.embed_file(buf.getvalue(), ID)
        assert marked.format == "jpeg" and marked.converted is False


def test_sixteen_bit_greyscale_is_scaled_not_clipped():
    """A 16-bit greyscale PNG must not turn white when converted to RGB."""
    import numpy as np

    grey = np.full((8, 8), 32768, dtype=np.uint16)
    img = Image.frombytes("I;16", (8, 8), grey.astype("<u2").tobytes())
    rgb = np.asarray(codec._to_rgb(img))
    assert rgb.shape == (8, 8, 3)
    assert abs(int(rgb[0, 0, 0]) - 128) <= 1
