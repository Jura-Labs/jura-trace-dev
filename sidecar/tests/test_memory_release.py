# SPDX-License-Identifier: AGPL-3.0-or-later

"""W48-17 WS-12: memory is handed back after each forensics response."""

import io

import numpy as np
import pytest
from httpx import ASGITransport, AsyncClient
from PIL import Image

import main
from app.services import memory
from tests.sidecar_auth import AUTH_HEADERS


def test_unknown_platform_is_a_noop(monkeypatch):
    called = []
    monkeypatch.setattr(memory, "_trim_linux", lambda: called.append(1) or True)
    assert memory.release_memory("plan9") is False
    assert called == []


@pytest.mark.parametrize("platform", ["darwin", "win32"])
def test_macos_and_windows_make_no_platform_call(monkeypatch, platform):
    monkeypatch.setattr(memory, "_trim_linux", lambda: pytest.fail("called"))
    assert memory.release_memory(platform) is False


def test_missing_malloc_trim_symbol_is_a_noop(monkeypatch):
    class NoSymbol:
        pass

    monkeypatch.setattr(memory, "_glibc", lambda: NoSymbol())
    assert memory.release_memory("linux") is False


def test_missing_libc_is_a_noop(monkeypatch):
    monkeypatch.setattr(memory, "_glibc", lambda: None)
    assert memory.release_memory("linux") is False


def test_failures_never_raise(monkeypatch):
    def boom(*_a, **_k):
        raise OSError("no")

    monkeypatch.setattr(memory.gc, "collect", boom)
    monkeypatch.setattr(memory, "_release_platform", boom)
    assert memory.release_memory("linux") is False


def test_linux_calls_malloc_trim_zero(monkeypatch):
    seen = []

    class Fn:
        def __call__(self, n):
            seen.append(n)
            return 1

    class Libc:
        malloc_trim = Fn()

    monkeypatch.setattr(memory, "_glibc", lambda: Libc())
    assert memory.release_memory("linux") is True
    assert seen == [0]


@pytest.mark.asyncio
async def test_hook_runs_once_per_forensics_request(monkeypatch):
    count = []
    monkeypatch.setattr(main, "release_memory", lambda: count.append(1))
    buf = io.BytesIO()
    Image.fromarray(np.zeros((64, 64, 3), np.uint8)).save(buf, "JPEG")
    async with AsyncClient(
        transport=ASGITransport(app=main.app), base_url="http://t"
    ) as c:
        r = await c.post(
            "/forensics/ela",
            files={"file": ("a.jpg", buf.getvalue(), "image/jpeg")},
            headers=AUTH_HEADERS,
        )
        assert r.status_code == 200
        assert count == [1]
        await c.get("/health")
        assert count == [1]


@pytest.mark.asyncio
async def test_hook_failure_does_not_break_the_response(monkeypatch):
    # release_memory itself never raises; a broken platform call is swallowed.
    monkeypatch.setattr(memory, "_release_platform", lambda p: 1 / 0)
    buf = io.BytesIO()
    Image.fromarray(np.zeros((64, 64, 3), np.uint8)).save(buf, "JPEG")
    async with AsyncClient(
        transport=ASGITransport(app=main.app), base_url="http://t"
    ) as c:
        r = await c.post(
            "/forensics/ela",
            files={"file": ("a.jpg", buf.getvalue(), "image/jpeg")},
            headers=AUTH_HEADERS,
        )
    assert r.status_code == 200
