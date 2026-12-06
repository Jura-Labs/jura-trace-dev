# SPDX-License-Identifier: AGPL-3.0-or-later
"""The sidecar stops when the Jura Trace process that started it goes."""

import os
import subprocess
import sys

import pytest

from app import parent_watch


def test_parent_pid_from_env():
    assert parent_watch.parent_pid_from_env({}) is None
    assert parent_watch.parent_pid_from_env({"JURA_PARENT_PID": "abc"}) is None
    assert parent_watch.parent_pid_from_env({"JURA_PARENT_PID": "0"}) is None
    assert parent_watch.parent_pid_from_env({"JURA_PARENT_PID": " 4242 "}) == 4242


def test_no_watch_without_the_variable():
    assert parent_watch.start({}) is None


@pytest.mark.skipif(sys.platform == "win32", reason="POSIX polling path")
def test_watch_calls_on_gone_once_the_pid_is_gone():
    calls = []
    states = iter([True, True, False])
    parent_watch.watch(
        1234,
        lambda: calls.append("gone"),
        alive=lambda _: next(states),
        sleep=lambda _: None,
    )
    assert calls == ["gone"]


@pytest.mark.skipif(sys.platform == "win32", reason="POSIX pid check")
def test_pid_alive_for_this_process_and_a_finished_one():
    assert parent_watch.pid_alive(os.getpid())
    p = subprocess.Popen([sys.executable, "-c", "pass"])
    p.wait()
    assert not parent_watch.pid_alive(p.pid)


@pytest.mark.skipif(sys.platform == "win32", reason="POSIX polling path")
def test_a_process_with_the_watch_exits_when_the_parent_goes(monkeypatch):
    # A stand-in for the app that lives a second, and a stand-in sidecar
    # that would otherwise sleep for a minute.
    parent = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(1)"])
    monkeypatch.setattr(parent_watch, "POLL_SECONDS", 0.1)
    code = "import time, app.parent_watch as w; w.POLL_SECONDS = 0.1; w.start(); time.sleep(60)"
    env = {**os.environ, "JURA_PARENT_PID": str(parent.pid)}
    child = subprocess.Popen(
        [sys.executable, "-c", code],
        env=env,
        cwd=os.path.dirname(os.path.dirname(__file__)),
    )
    parent.wait()
    assert child.wait(timeout=15) == 0
