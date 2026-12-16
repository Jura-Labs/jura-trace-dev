# SPDX-License-Identifier: AGPL-3.0-or-later

"""Hand memory back to the operating system after a heavy forensics call.

A 48 MP check allocates several large NumPy buffers. Python frees them, but
the C allocator often keeps the pages, so the sidecar's resident size stays
high between requests. On an 8 GB laptop that adds up. This module runs a
garbage collection and then asks the platform allocator to return free
pages. It touches no numerical code and never changes a result.

Every platform call is optional: a missing library or symbol, or an
unexpected platform, makes it a no-op. Nothing here ever raises.
"""

from __future__ import annotations

import ctypes
import ctypes.util
import gc
import logging
import sys

logger = logging.getLogger(__name__)

_libc: ctypes.CDLL | None = None
_libc_loaded = False


def _glibc() -> ctypes.CDLL | None:
    """Load libc once. Returns None when it cannot be loaded."""
    global _libc, _libc_loaded
    if not _libc_loaded:
        _libc_loaded = True
        try:
            name = ctypes.util.find_library("c") or "libc.so.6"
            _libc = ctypes.CDLL(name)
        except Exception:  # noqa: BLE001 - any failure means no-op
            _libc = None
    return _libc


def _trim_linux() -> bool:
    """malloc_trim(0) on glibc. Absent on musl and other libcs."""
    libc = _glibc()
    fn = getattr(libc, "malloc_trim", None) if libc is not None else None
    if fn is None:
        return False
    fn.argtypes = [ctypes.c_size_t]
    fn.restype = ctypes.c_int
    fn(0)
    return True


def _release_platform(platform: str) -> bool:
    """Run the platform release. True when a release call was made.

    macOS and Windows: nothing. macOS has no safe public equivalent of
    malloc_trim, and the CRT heap on Windows returns pages by itself, so a
    call there would only risk a crash in a frozen build.
    """
    if platform.startswith("linux"):
        return _trim_linux()
    return False


def release_memory(platform: str | None = None) -> bool:
    """Collect garbage, then return freed pages to the OS where possible.

    Never raises. Returns True when a platform release call was made.
    """
    try:
        gc.collect()
    except Exception:  # noqa: BLE001
        logger.debug("gc.collect failed", exc_info=True)
    try:
        return _release_platform(sys.platform if platform is None else platform)
    except Exception:  # noqa: BLE001
        logger.debug("platform memory release failed", exc_info=True)
        return False
