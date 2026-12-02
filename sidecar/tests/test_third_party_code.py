# SPDX-License-Identifier: AGPL-3.0-or-later
"""
Third-party code that must stay out of the sidecar (B1 phase 5).

Adobe's TrustMark repository ships ``bchecc.py``, its Python BCH error
correction. Its header carries an Adobe notice rather than a plain MIT
grant, and the TrustMark approach review (December 2026) notes that it
resembles the Linux kernel's ``lib/bch.c``, which is under the GPL version 2. That
resemblance is not proven, but if it holds the file could not be combined
with this AGPL-3.0-or-later code. So Jura Trace uses its own BCH
(``app/services/trustmark/bch.py``, written from the textbook construction)
and never vendors ``bchecc.py`` or installs the ``trustmark`` Python package,
which bundles it.
"""

import re
from pathlib import Path

SIDECAR = Path(__file__).resolve().parents[1]
SKIP_DIRS = {".venv", "venv", "build", "dist", "__pycache__", ".pytest_cache"}


def _files():
    for path in SIDECAR.rglob("*"):
        if any(part in SKIP_DIRS for part in path.relative_to(SIDECAR).parts):
            continue
        if path.is_file():
            yield path


def test_bchecc_py_is_absent():
    found = [str(p.relative_to(SIDECAR)) for p in _files() if p.name == "bchecc.py"]
    assert found == [], f"bchecc.py must not be in the sidecar: {found}"


def test_no_python_source_carries_bchecc_internals():
    # ``ECCstate`` is the state object that bchecc.py's BCH class is built on.
    hits = [
        str(p.relative_to(SIDECAR))
        for p in _files()
        if p.suffix == ".py"
        and p.name != Path(__file__).name
        and "ECCstate" in p.read_text(encoding="utf-8", errors="ignore")
    ]
    assert hits == [], f"code resembling bchecc.py found: {hits}"


def test_trustmark_python_package_is_not_a_dependency():
    pattern = re.compile(r"^\s*trustmark\b", re.IGNORECASE | re.MULTILINE)
    for name in (
        "requirements.txt",
        "requirements-ci.txt",
        "requirements-build.txt",
        "requirements.lock",
    ):
        path = SIDECAR / name
        if path.is_file():
            assert not pattern.search(path.read_text(encoding="utf-8")), name
