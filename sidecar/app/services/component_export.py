# SPDX-License-Identifier: AGPL-3.0-or-later
"""Experiment-only component export (v1.3.0 blend-fix plan, step 2).

Off unless the environment variable JURA_COMPONENT_EXPORT names a file.
When set, the deepfake blend and the content-type check each append one
JSON line per call, keyed by the SHA-256 of the image bytes, so an
app-level run can be joined to the blend inputs it does not return.
It never changes a score, a verdict or a response. Branch exp/blend-step2
only; not for main.
"""

from __future__ import annotations

import hashlib
import json
import os
import threading

_lock = threading.Lock()


def export(kind: str, image_bytes: bytes, **fields: object) -> None:
    path = os.environ.get("JURA_COMPONENT_EXPORT")
    if not path:
        return
    try:
        record = {
            "kind": kind,
            "sha256": hashlib.sha256(image_bytes).hexdigest(),
            "pid": os.getpid(),
            **fields,
        }
        line = json.dumps(record, default=lambda o: float(o) if o is not None else None)
        with _lock, open(path, "a", encoding="utf-8") as fh:
            fh.write(line + "\n")
    except Exception:
        pass
