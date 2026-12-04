# SPDX-License-Identifier: AGPL-3.0-or-later
"""v1.3.0 B2: the candidate probe never falls back silently, and the learned
content gate is inert without its model file."""

import io

import numpy as np
from PIL import Image

from app.services import clip_detector, content_type


def _png() -> bytes:
    buf = io.BytesIO()
    Image.fromarray(
        (np.random.default_rng(0).random((64, 64, 3)) * 255).astype("uint8")
    ).save(buf, "PNG")
    return buf.getvalue()


def test_b2_absent_means_v10_probe_path(tmp_path, monkeypatch):
    monkeypatch.setenv("JURA_MODELS_DIR", str(tmp_path))
    monkeypatch.setattr(clip_detector, "_b2_state", None)
    assert clip_detector._load_b2() == {}
    assert clip_detector._active_model_version() == clip_detector._MODEL_VERSION


def test_b2_present_but_encoder_missing_reports_unavailable(tmp_path, monkeypatch):
    (tmp_path / clip_detector._B2_PROBE_FILE).write_bytes(b"not the probe")
    monkeypatch.setenv("JURA_MODELS_DIR", str(tmp_path))
    monkeypatch.setattr(clip_detector, "_b2_state", None)
    state = clip_detector._load_b2()
    assert "broken" in state
    # No silent fall back to the v10onnx probe.
    called = []
    monkeypatch.setattr(clip_detector, "_load_univfd_probe", lambda: called.append(1))
    assert clip_detector._score_univfd_probe(Image.new("RGB", (32, 32))) is None
    assert called == []


def test_gate_without_model_file_leaves_heuristic_result(tmp_path, monkeypatch):
    monkeypatch.setenv("JURA_MODELS_DIR", str(tmp_path))
    monkeypatch.setattr(content_type, "_gate_state", None)
    data = _png()
    assert content_type.classify_content(data) == content_type._classify_heuristic(data)


def test_gate_with_wrong_hash_is_ignored(tmp_path, monkeypatch):
    (tmp_path / content_type._GATE_FILE).write_bytes(b"tampered")
    monkeypatch.setenv("JURA_MODELS_DIR", str(tmp_path))
    monkeypatch.setattr(content_type, "_gate_state", None)
    assert content_type._load_gate() == {}
