# SPDX-License-Identifier: AGPL-3.0-or-later

"""
Exit when the Jura Trace process that started this sidecar is gone.

The app passes its own pid in JURA_PARENT_PID. If the app is killed
(SIGKILL, a crash, `pkill`), nothing else would stop the sidecar, which
would be reparented and keep its models in memory (staging test, 6 Dec
2026). A daemon thread waits for that pid and ends this process when it
goes. The orphan sweep at the next start (sidecar_supervisor.rs) remains
the second line.

The pid is watched directly rather than through getppid(): on Linux the
--onefile bootloader sits between the app and this Python process, and on
Windows the launcher does, so the immediate parent is not the app.
"""

from __future__ import annotations

import logging
import os
import sys
import threading
import time
from typing import Callable

logger = logging.getLogger(__name__)

ENV_VAR = "JURA_PARENT_PID"
POLL_SECONDS = 2.0


def parent_pid_from_env(environ: dict[str, str] | None = None) -> int | None:
    """The pid to watch, or None when unset or not a positive integer."""
    raw = (environ if environ is not None else os.environ).get(ENV_VAR, "").strip()
    try:
        pid = int(raw)
    except ValueError:
        return None
    return pid if pid > 0 else None


def pid_alive(pid: int) -> bool:
    """Whether a process with this pid exists (POSIX)."""
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        # The pid exists but belongs to another user, so it is not our app.
        # Keep running rather than guess; the orphan sweep at the next start
        # is the second line.
        return True
    return True


def _wait_windows(pid: int) -> None:
    import ctypes  # noqa: PLC0415

    synchronize = 0x00100000
    infinite = 0xFFFFFFFF
    kernel32 = ctypes.windll.kernel32  # type: ignore[attr-defined]
    handle = kernel32.OpenProcess(synchronize, False, pid)
    if not handle:
        return  # already gone, or not ours to open
    kernel32.WaitForSingleObject(handle, infinite)
    kernel32.CloseHandle(handle)


def watch(
    pid: int,
    on_gone: Callable[[], None],
    alive: Callable[[int], bool] = pid_alive,
    sleep: Callable[[float], None] = time.sleep,
) -> None:
    """Block until `pid` is gone, then call `on_gone`."""
    if sys.platform == "win32":
        _wait_windows(pid)
    else:
        while alive(pid):
            sleep(POLL_SECONDS)
    on_gone()


def _exit_now() -> None:
    logger.warning(
        "Jura Trace (pid %s) has gone; the sidecar is stopping", os.environ.get(ENV_VAR)
    )
    os._exit(0)


def start(environ: dict[str, str] | None = None) -> threading.Thread | None:
    """Start the watch when JURA_PARENT_PID is set. Returns the thread."""
    pid = parent_pid_from_env(environ)
    if pid is None:
        return None
    t = threading.Thread(
        target=watch, args=(pid, _exit_now), name="parent-watch", daemon=True
    )
    t.start()
    logger.info("Watching Jura Trace (pid %s); the sidecar stops when it goes", pid)
    return t
