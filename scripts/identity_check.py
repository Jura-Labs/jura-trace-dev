#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Identity check: is every output field of two runs the same?

v1.3.1 must not change any score. `golden_verdicts.py` compares nine named
fields; this compares every field of the answer, so a change that moves a
field nobody thought to list still fails.

    identity_check.py compare  CONTROL.ndjson CANDIDATE.ndjson [options]
    identity_check.py endpoint CONTROL.ndjson CANDIDATE.ndjson [options]

`compare` reads the output of `jura verify --format ndjson` (one JSON object
per file: input, exit, response), as written by scripts/identity_run.sh.
`endpoint` reads raw sidecar endpoint responses, one JSON object per line:

    {"input": "/path/to/file.jpg", "response": {...}}

and an optional "sha256" (otherwise the SHA-256 of the file at "input" is
used, and if that file is gone the input string itself). It is for endpoints
the app never calls (for example /forensics/shadow-consistency), so Check
output cannot show them.

Images are keyed by the SHA-256 of their bytes (data.inputSha256 for
`compare`), so the two runs may use different folders and different order.

The check fails (exit 1) when:
  - a run has a row with no analysis (error, no response), or two rows for
    the same bytes that disagree with each other;
  - the two runs do not hold the same set of images, or --expect N is given
    and either run does not hold exactly N;
  - any field differs after the ignore list is applied. Numbers are compared
    exactly, with no tolerance. An integer is not equal to a float with the
    same value, and 0.0 is not equal to -0.0, because the serialised answer
    differs.
Exit 0 means identical. Exit 2 means the input could not be read.

THE IGNORE LIST IS THE RISK. Every field you ignore is a field that can
change without anyone noticing. DEFAULT_IGNORE below is the whole built-in
list, each entry with its reason. When unsure, do not ignore: run with
--no-default-ignore, look at what differs, and decide. The report always
says how many times each ignored path actually differed, so an ignore that
is hiding real movement is visible.

Paths look like `data.clipResult.score` or `data.exifAnalysis.findings[2].checkId`.
In --ignore and --allow-new-key, `*` matches one key, `[*]` matches any list
index, and a path covers everything beneath it. `--ignore data.methodology`
would ignore the whole object; prefer the narrowest path that works.
"""

import argparse
import hashlib
import json
import math
import os
import re
import sys
from collections import Counter, defaultdict

# --- the built-in ignore list ------------------------------------------------
# One line of reason per entry. Both are wall-clock stamps written when the
# analysis ran. They are the only fields that differed between two runs of the
# same build on the four sample images (deep and standard), checked on
# 15 Dec 2026. Nothing else is ignored by default.
DEFAULT_IGNORE = (
    # Wall-clock time the analysis ran; differs on every run by design.
    ("data.methodology.analysedAt", "time of the run"),
    # Same wall-clock stamp, repeated in the provenance block.
    ("data.provenance.timestampUtc", "time of the run"),
)

# Strings longer than this are compared and shown by SHA-256 when
# --hash-large-strings is given (heatmaps, embedded images).
LARGE_STRING = 256

# Reports show at most this many differing files per path.
EXAMPLES_PER_PATH = 3


# --- paths -------------------------------------------------------------------

_TOKEN = re.compile(r"\[(\*|\d+)\]|([^.\[\]]+)")


def parse_pattern(text):
    """'data.a[*].b' -> ('data', 'a', '[*]', 'b'). Index tokens keep brackets."""
    if not text or text.startswith(".") or text.endswith("."):
        raise ValueError(f"bad path: {text!r}")
    out = []
    pos = 0
    for m in _TOKEN.finditer(text):
        gap = text[pos:m.start()]
        if gap not in ("", "."):
            raise ValueError(f"bad path: {text!r}")
        out.append(f"[{m.group(1)}]" if m.group(1) is not None else m.group(2))
        pos = m.end()
    if text[pos:] not in ("",):
        raise ValueError(f"bad path: {text!r}")
    return tuple(out)


def covers(pattern, path):
    """True if pattern is a prefix of path (a path covers its whole subtree)."""
    if len(pattern) > len(path):
        return False
    for p, q in zip(pattern, path):
        if p == q or p == "*" and not q.startswith("[") or p == "[*]" and q.startswith("["):
            continue
        return False
    return True


def show(path):
    out = ""
    for tok in path:
        out += tok if tok.startswith("[") else ("." if out else "") + tok
    return out or "<row>"


def shape(path):
    """The path with list indexes generalised, for counting."""
    return show(tuple("[]" if t.startswith("[") else t for t in path))


# --- loading -----------------------------------------------------------------


class ReadError(Exception):
    pass


def hash_large(value):
    if isinstance(value, str) and len(value) > LARGE_STRING:
        return f"<string {len(value)} chars sha256:{hashlib.sha256(value.encode()).hexdigest()[:16]}>"
    if isinstance(value, dict):
        return {k: hash_large(v) for k, v in value.items()}
    if isinstance(value, list):
        return [hash_large(v) for v in value]
    return value


def file_sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def read_rows(path):
    rows = []
    try:
        with open(path, encoding="utf-8") as f:
            for n, line in enumerate(f, 1):
                line = line.strip()
                if not line:
                    continue
                try:
                    rows.append(json.loads(line))
                except ValueError as exc:
                    raise ReadError(f"{path}:{n}: not JSON ({exc})")
    except OSError as exc:
        raise ReadError(f"cannot read {path}: {exc}")
    return rows


def row_key(row, kind):
    """(key, problem). The key is the SHA-256 of the file's bytes."""
    resp = row.get("response")
    if kind == "compare":
        if not isinstance(resp, dict):
            return None, "no response"
        sha = (resp.get("data") or {}).get("inputSha256") if isinstance(resp.get("data"), dict) else None
        if not sha:
            return None, "response has no data.inputSha256"
        return sha, None
    if not isinstance(resp, (dict, list)):
        return None, "no response"
    if row.get("sha256"):
        return row["sha256"], None
    inp = row.get("input")
    if inp and os.path.isfile(inp):
        return file_sha256(inp), None
    if inp:
        return f"input:{inp}", None
    return None, "no sha256 and no input"


def row_problem(row, kind):
    if row.get("error") or row.get("response") is None:
        err = row.get("error")
        msg = err.get("message") if isinstance(err, dict) else err
        return f"produced no analysis ({msg or 'no response'})"
    if kind == "compare" and row.get("response", {}).get("degraded"):
        return "result is degraded (a part of the analysis did not run)"
    return None


def load_run(path, kind, label, problems):
    """Return ({key: (input, exit, response)}, {key: row count}, rows read)
    and note problems."""
    run = {}
    counts = Counter()
    rows = read_rows(path)
    if not rows:
        problems.append(f"{label}: {path} holds no rows (an empty run proves nothing)")
    for row in rows:
        name = row.get("input") or "<no input>"
        bad = row_problem(row, kind)
        if bad:
            problems.append(f"{label}: {name} {bad}")
            continue
        key, why = row_key(row, kind)
        if key is None:
            problems.append(f"{label}: {name}: {why}")
            continue
        counts[key] += 1
        entry = (name, row.get("exit"), row.get("response"))
        if key in run:
            if run[key][1:] != entry[1:]:
                problems.append(
                    f"{label}: {name} has the same bytes as {run[key][0]} "
                    f"but the two answers differ (the same file gave two answers)"
                )
            continue
        run[key] = entry
    return run, counts, len(rows)


# --- diffing -----------------------------------------------------------------


def same_scalar(a, b):
    if isinstance(a, bool) or isinstance(b, bool):
        return isinstance(a, bool) and isinstance(b, bool) and a == b
    if isinstance(a, float) or isinstance(b, float):
        if not (isinstance(a, float) and isinstance(b, float)):
            return False  # 1 and 1.0 serialise differently
        if math.isnan(a) and math.isnan(b):
            return True
        return a == b and math.copysign(1.0, a) == math.copysign(1.0, b)
    return type(a) is type(b) and a == b


class Differ:
    def __init__(self, ignore, allow_new, hash_strings):
        self.ignore = ignore
        self.allow_new = allow_new
        self.hash_strings = hash_strings
        self.ignored_diffs = Counter()  # ignore pattern text -> times it hid a difference
        self.ignored_seen = Counter()  # ignore pattern text -> times it matched anything
        self.allowed_new = Counter()  # allow pattern text -> times a new key was allowed
        self.diffs = []  # (path tuple, control, candidate)

    def _ignored(self, path):
        for text, pat in self.ignore:
            if covers(pat, path):
                return text
        return None

    def _walk(self, path, a, b):
        hit = self._ignored(path)
        if hit is not None:
            self.ignored_seen[hit] += 1
            if not self._equal(a, b):
                self.ignored_diffs[hit] += 1
            return
        if isinstance(a, dict) and isinstance(b, dict):
            for k in a:
                if k not in b:
                    self._missing(path + (k,), a[k], "removed")
                else:
                    self._walk(path + (k,), a[k], b[k])
            for k in b:
                if k not in a:
                    self._new(path + (k,), b[k])
        elif isinstance(a, list) and isinstance(b, list):
            for i in range(max(len(a), len(b))):
                p = path + (f"[{i}]",)
                if i >= len(a):
                    self._new(p, b[i], in_list=True)
                elif i >= len(b):
                    self._missing(p, a[i], "removed")
                else:
                    self._walk(p, a[i], b[i])
        elif not same_scalar(a, b):
            self.diffs.append((path, a, b))

    def _equal(self, a, b):
        if isinstance(a, dict) and isinstance(b, dict):
            return a.keys() == b.keys() and all(self._equal(a[k], b[k]) for k in a)
        if isinstance(a, list) and isinstance(b, list):
            return len(a) == len(b) and all(self._equal(x, y) for x, y in zip(a, b))
        return same_scalar(a, b)

    def _missing(self, path, a, what):
        if self._ignored(path) is not None:
            self.ignored_seen[self._ignored(path)] += 1
            self.ignored_diffs[self._ignored(path)] += 1
            return
        self.diffs.append((path, a, f"<{what}>"))

    def _new(self, path, b, in_list=False):
        hit = self._ignored(path)
        if hit is not None:
            self.ignored_seen[hit] += 1
            self.ignored_diffs[hit] += 1
            return
        if not in_list:
            for text, pat in self.allow_new:
                if covers(pat, path):
                    self.allowed_new[text] += 1
                    return
        self.diffs.append((path, "<absent>", b))

    def compare(self, a, b):
        before = len(self.diffs)
        self._walk((), a, b)
        return len(self.diffs) - before


def clip(value, hash_strings):
    if hash_strings:
        value = hash_large(value)
    text = json.dumps(value, sort_keys=True)
    return text if len(text) <= 90 else text[:87] + "..."


# --- the check ---------------------------------------------------------------


def check(kind, control_path, candidate_path, expect, ignore_texts, allow_texts,
          use_default, hash_strings, out=None):
    out = out or sys.stdout
    ignore_all = list(DEFAULT_IGNORE) if use_default else []
    ignore = [(t, parse_pattern(t)) for t, _ in ignore_all]
    ignore += [(t, parse_pattern(t)) for t in ignore_texts]
    allow = [(t, parse_pattern(t)) for t in allow_texts]

    problems = []
    runs = {}
    counts = {}
    for label, path in (("control", control_path), ("candidate", candidate_path)):
        runs[label], counts[label], _ = load_run(path, kind, label, problems)
        if expect is not None and len(runs[label]) != expect:
            problems.append(f"{label}: {len(runs[label])} distinct images, expected {expect}")
    ctl, cand = runs["control"], runs["candidate"]
    only_ctl, only_cand = sorted(ctl.keys() - cand.keys()), sorted(cand.keys() - ctl.keys())
    for k in only_ctl[:20]:
        problems.append(f"only in control: {ctl[k][0]}")
    for k in only_cand[:20]:
        problems.append(f"only in candidate: {cand[k][0]}")
    if len(only_ctl) > 20 or len(only_cand) > 20:
        problems.append(f"... {len(only_ctl)} only in control, {len(only_cand)} only in candidate in all")

    # The same bytes listed a different number of times is a different run,
    # even though both answers match (the key is the hash, so a repeat is
    # otherwise invisible).
    for k in sorted(ctl.keys() & cand.keys()):
        if counts["control"][k] != counts["candidate"][k]:
            problems.append(
                f"{ctl[k][0]}: listed {counts['control'][k]}x in control, "
                f"{counts['candidate'][k]}x in candidate (same bytes)")
    for label in ("control", "candidate"):
        dups = sum(1 for n in counts[label].values() if n > 1)
        if dups:
            print(f"note: {label} lists {dups} file(s) more than once (same bytes)", file=out)

    differ = Differ(ignore, allow, hash_strings)
    per_path = defaultdict(list)  # shape -> [(file, path, a, b)]
    files_differing = 0
    for key in sorted(ctl.keys() & cand.keys()):
        c_name, c_exit, c_resp = ctl[key]
        d_name, d_exit, d_resp = cand[key]
        n_before = len(differ.diffs)
        if c_exit != d_exit:
            differ.diffs.append((("<exit>",), c_exit, d_exit))
        differ.compare(c_resp, d_resp)
        new = differ.diffs[n_before:]
        if new:
            files_differing += 1
            for path, a, b in new:
                per_path[shape(path)].append((c_name, path, a, b))

    compared = len(ctl.keys() & cand.keys())
    print(f"control {control_path}: {len(ctl)} images", file=out)
    print(f"candidate {candidate_path}: {len(cand)} images", file=out)
    print(f"compared {compared} images, every field, no tolerance", file=out)
    if ignore:
        print("ignored paths (and how often each one hid a real difference):", file=out)
        for text, _ in ignore:
            print(f"  {text}: matched {differ.ignored_seen[text]}x, "
                  f"differed {differ.ignored_diffs[text]}x", file=out)
    else:
        print("ignored paths: none", file=out)
    for text, _ in allow:
        print(f"allowed new key {text}: {differ.allowed_new[text]} new value(s) in the candidate", file=out)

    if problems or per_path:
        n = len(differ.diffs)
        print(f"FAIL: {len(problems)} problem(s), {n} differing field(s) in {files_differing} image(s)", file=out)
        for p in problems[:60]:
            print(f"  - {p}", file=out)
        if per_path:
            print("differences by path:", file=out)
            for sh, items in sorted(per_path.items(), key=lambda kv: (-len(kv[1]), kv[0])):
                print(f"  {len(items):5d}  {sh}", file=out)
                for name, path, a, b in items[:EXAMPLES_PER_PATH]:
                    print(f"           {os.path.basename(str(name))}: {show(path)}: "
                          f"{clip(a, hash_strings)} -> {clip(b, hash_strings)}", file=out)
        return 1
    print("OK: identical. Every field of every answer is equal.", file=out)
    return 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name, help_ in (("compare", "diff two `jura verify --format ndjson` runs"),
                        ("endpoint", "diff two sets of raw sidecar endpoint responses")):
        p = sub.add_parser(name, help=help_)
        p.add_argument("control")
        p.add_argument("candidate")
        p.add_argument("--expect", type=int, metavar="N",
                       help="each run must hold exactly N distinct images")
        p.add_argument("--ignore", action="append", default=[], metavar="PATH",
                       help="also ignore this path (repeatable). Say why in the pull request.")
        p.add_argument("--allow-new-key", action="append", default=[], metavar="PATH",
                       help="a key that may exist only in the candidate (repeatable). "
                            "A key in both runs that differs still fails.")
        p.add_argument("--no-default-ignore", action="store_true",
                       help="do not apply the built-in ignore list")
        p.add_argument("--hash-large-strings", action="store_true",
                       help=f"show strings over {LARGE_STRING} characters (heatmaps) as a hash in reports")
    args = ap.parse_args(argv)
    try:
        return check(args.cmd, args.control, args.candidate, args.expect, args.ignore,
                     args.allow_new_key, not args.no_default_ignore, args.hash_large_strings)
    except (ReadError, ValueError) as exc:
        print(f"identity_check: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
