# SPDX-License-Identifier: AGPL-3.0-or-later

"""v1.3.0: one Check computes the AI probe and the CLIP embedding once per
file. The cache must never change a result, never keep an unavailable one,
and must clear on unload."""

import threading
import time

import numpy as np
import pytest

from app.models.schemas import ClipDetectionResponse
from app.services import clip_detector as C


def _resp(score: float, available: bool = True) -> ClipDetectionResponse:
    return ClipDetectionResponse(
        score=score,
        suspicious=score > 0.5,
        verdict_level="inconclusive",
        confidence="low",
        class_probabilities={"photograph": 0.2},
        model_name="test",
        model_available=True,
        summary="s",
        univfd_score=score if available else None,
        univfd_available=available,
    )


@pytest.fixture(autouse=True)
def _fresh(monkeypatch):
    C.clear_result_cache()
    monkeypatch.setattr(C, "_ensure_model", lambda: True)
    monkeypatch.setattr(C, "_active_model_version", lambda: "test-probe")
    yield
    C.clear_result_cache()


def _counting(monkeypatch, result, delay=0.0):
    calls = []

    def fake(image_bytes):
        calls.append(image_bytes)
        time.sleep(delay)
        return result() if callable(result) else result

    monkeypatch.setattr(C, "_perform_clip_detection_uncached", fake)
    return calls


def test_same_file_twice_computes_once_and_returns_equal_copies(monkeypatch):
    calls = _counting(monkeypatch, _resp(0.91))
    a = C.perform_clip_detection(b"file-a")
    b = C.perform_clip_detection(b"file-a")
    assert len(calls) == 1
    assert a == b and a is not b
    a.class_probabilities["photograph"] = 0.99  # a caller changing its copy
    assert C.perform_clip_detection(b"file-a").class_probabilities["photograph"] == 0.2


def test_different_files_and_models_are_not_shared(monkeypatch):
    calls = _counting(monkeypatch, _resp(0.4))
    C.perform_clip_detection(b"file-a")
    C.perform_clip_detection(b"file-b")
    monkeypatch.setattr(C, "_active_model_version", lambda: "other-probe")
    C.perform_clip_detection(b"file-a")
    assert len(calls) == 3


def test_a_result_without_the_probe_is_never_kept(monkeypatch):
    calls = _counting(monkeypatch, _resp(0.3, available=False))
    C.perform_clip_detection(b"file-a")
    C.perform_clip_detection(b"file-a")
    assert len(calls) == 2


def test_unavailable_model_is_not_cached(monkeypatch):
    monkeypatch.setattr(C, "_ensure_model", lambda: False)
    calls = _counting(monkeypatch, _resp(0.9))
    r = C.perform_clip_detection(b"file-a")
    assert r.model_available is False and calls == []


def test_concurrent_calls_for_one_file_compute_once(monkeypatch):
    calls = _counting(monkeypatch, _resp(0.77), delay=0.3)
    out = []
    ts = [
        threading.Thread(target=lambda: out.append(C.perform_clip_detection(b"same")))
        for _ in range(3)
    ]
    for t in ts:
        t.start()
    for t in ts:
        t.join()
    assert len(calls) == 1
    assert len(out) == 3 and all(o == out[0] for o in out)


def test_a_failed_first_call_lets_the_waiter_compute(monkeypatch):
    state = {"n": 0}

    def flaky(image_bytes):
        state["n"] += 1
        time.sleep(0.2)
        if state["n"] == 1:
            raise ValueError("Cannot decode image")
        return _resp(0.5)

    monkeypatch.setattr(C, "_perform_clip_detection_uncached", flaky)
    errs, out = [], []

    def run():
        try:
            out.append(C.perform_clip_detection(b"x"))
        except ValueError as e:
            errs.append(e)

    t1 = threading.Thread(target=run)
    t1.start()
    time.sleep(0.05)
    t2 = threading.Thread(target=run)
    t2.start()
    t1.join()
    t2.join()
    assert len(errs) == 1 and len(out) == 1 and state["n"] == 2


def test_unload_clears_the_cache(monkeypatch):
    calls = _counting(monkeypatch, _resp(0.9))
    C.perform_clip_detection(b"file-a")
    monkeypatch.setattr(C, "gc", type("G", (), {"collect": staticmethod(lambda: 0)}))
    C.unload_clip_model()
    C.perform_clip_detection(b"file-a")
    assert len(calls) == 2


def test_cache_is_bounded(monkeypatch):
    calls = _counting(monkeypatch, _resp(0.9))
    for i in range(C._CACHE_MAX + 2):
        C.perform_clip_detection(bytes([i]))
    C.perform_clip_detection(bytes([0]))  # evicted, so computed again
    assert len(calls) == C._CACHE_MAX + 3


def test_embedding_is_encoded_once_per_file_and_copied(monkeypatch):
    n = []

    def enc(img):
        n.append(1)
        return np.arange(4, dtype=np.float32)

    monkeypatch.setattr(C, "_encode_image", enc)
    import io

    from PIL import Image

    buf = io.BytesIO()
    Image.new("RGB", (8, 8), (1, 2, 3)).save(buf, "PNG")
    b = buf.getvalue()
    e1 = C.clip_embedding(b)
    e1[0] = 99
    e2 = C.clip_embedding(b)
    assert len(n) == 1 and e2[0] == 0
