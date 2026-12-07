# SPDX-License-Identifier: AGPL-3.0-or-later
"""Write the run list from index.csv, AI slices first. Usage: order_list.py INDEX OUT_LIST"""
import csv
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from allowlist import check  # noqa: E402

ORDER = [
    ("qib-holdout", "held"), ("qib-holdout", "q97"), ("qib-holdout", "q90"),
    ("qib-holdout", "q75_1080"), ("qib-holdout", "held_jpeg"),
    ("zimage", None), ("zimage-listsize", None), ("deepshield-fake", None),
    ("phone-listsize", None), ("phone", None), ("stock", None),
    ("deepshield-real", None), ("golden", None),
]
rows = list(csv.DictReader(open(sys.argv[1])))
seen, out = set(), []
for sl, form in ORDER:
    for r in rows:
        if r["slice"] == sl and (form is None or r["form"] == form) and r["path"] not in seen:
            seen.add(r["path"])
            out.append(check(r["path"]))
assert len(seen) == len({r["path"] for r in rows}), "rows left out of the order"
Path(sys.argv[2]).write_text("\n".join(out) + "\n")
print(len(out))
