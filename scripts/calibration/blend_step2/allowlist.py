# SPDX-License-Identifier: AGPL-3.0-or-later
"""Path guard for the v1.3.0 blend-fix step 2 harness (plan section 0).

Every harness reads only from an explicit allowlist (the index CSV written
by make_lists.py) and refuses any path that names a restricted source.
"""

from __future__ import annotations

FORBIDDEN = (
    "mnw",
    "sealed",
    "qib150",
    "qib-photoreal-q75",
    "sealed-emb",
    "b2-sample-prompt-ids",
    # sealed families and reserve material, never opened
    "ernie",
    "moss",
    "reserve",
    "_rejected",
    "_staging",
    "_incoming",
    "_not-used",
    # the 4 Dec candidate-gate outputs held sealed rows
    "out-candgate",
)


class RestrictedPath(RuntimeError):
    pass


def check(path: str) -> str:
    low = str(path).lower()
    for word in FORBIDDEN:
        if word in low:
            raise RestrictedPath(f"refused (contains {word!r}): {path}")
    return str(path)
