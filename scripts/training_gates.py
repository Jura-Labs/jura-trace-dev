#!/usr/bin/env python3
"""Training gates for the probe refit (W48-17, item 7e).

Four pure functions over manifests and score arrays. Each returns a
GateResult with a pass or fail and a reason. Stdlib only.

There is no default data path and nothing here opens a file. Callers pass
in manifests (lists of dicts) and score lists they have already loaded.
A manifest row is a dict with these keys:

    path    str, as recorded in the manifest (compared as text only)
    label   "real" or "ai"
    form    the file form, for example "as_held" or "jpeg_q75"
    family  optional, the generator family (AI rows)

Not wired into any training script. Source: the training protocol in
decisions/2026-12-08-v131-training-protocol.md and the stage 0 to 2 review.
"""

from __future__ import annotations

import math
import random
from collections import Counter
from dataclasses import dataclass, field
from typing import Any, Iterable, Mapping, Sequence

LABELS = ("real", "ai")

# Text that must never appear in a training manifest path or family. Compared
# after lower-casing and removing "-", "_", "." and spaces, so "Z-Image",
# "z_image" and "zimage" are one token.
FORBIDDEN_TOKENS = ("sealed", "reserve", "mnw", "ernie", "zimage")


@dataclass(frozen=True)
class GateResult:
    name: str
    passed: bool
    reason: str
    details: dict = field(default_factory=dict)


def _fail(name: str, reason: str, **details: Any) -> GateResult:
    return GateResult(name, False, reason, details)


def _ok(name: str, reason: str, **details: Any) -> GateResult:
    return GateResult(name, True, reason, details)


def _norm(text: str) -> str:
    out = str(text).lower()
    for ch in ("-", "_", ".", " "):
        out = out.replace(ch, "")
    return out


def _check_rows(manifest: Iterable[Mapping[str, Any]]) -> str | None:
    """Return a problem description, or None when every row is well formed."""
    for i, row in enumerate(manifest):
        if not isinstance(row, Mapping):
            return f"row {i} is not a mapping"
        if row.get("label") not in LABELS:
            return f"row {i} has label {row.get('label')!r}, expected 'real' or 'ai'"
        form = row.get("form")
        if not isinstance(form, str) or not form:
            return f"row {i} has no file form"
    return None


# 1. Matched re-saves --------------------------------------------------------


def check_matched_resaves(
    manifest: Sequence[Mapping[str, Any]],
    *,
    required_forms: Sequence[str] | None = None,
    count_tolerance: int = 0,
) -> GateResult:
    """Every file form is present for both real and AI, in matched counts.

    required_forms: forms that must exist. When omitted, the forms seen in
    the manifest are the forms required. count_tolerance is the largest
    allowed difference between the real and AI counts of one form (0 means
    exactly matched).
    """
    name = "matched_resaves"
    rows = list(manifest)
    if not rows:
        return _fail(name, "manifest is empty")
    problem = _check_rows(rows)
    if problem:
        return _fail(name, problem)
    if count_tolerance < 0:
        return _fail(name, "count_tolerance must not be negative")

    counts: dict[str, Counter] = {}
    for row in rows:
        counts.setdefault(row["form"], Counter())[row["label"]] += 1

    forms = list(required_forms) if required_forms is not None else sorted(counts)
    if not forms:
        return _fail(name, "no file forms to check")
    table = {f: {"real": counts.get(f, Counter())["real"], "ai": counts.get(f, Counter())["ai"]} for f in forms}

    problems = []
    for form in forms:
        real, ai = table[form]["real"], table[form]["ai"]
        if real == 0 or ai == 0:
            problems.append(f"{form}: real {real}, ai {ai} (missing for one class)")
        elif abs(real - ai) > count_tolerance:
            problems.append(f"{form}: real {real}, ai {ai} (not matched)")
    if problems:
        return _fail(name, "; ".join(problems), counts=table)
    return _ok(name, f"{len(forms)} forms present for both classes in matched counts", counts=table)


# 2. Format check ------------------------------------------------------------


def check_format_shift(
    jpeg_scores: Sequence[float],
    png_scores: Sequence[float],
    *,
    max_mean_move: float,
) -> GateResult:
    """The same real image as JPEG and as PNG moves the score by at most a mean.

    The two lists are paired by position: item i of each is the same image.
    The statistic is the mean of the absolute difference. max_mean_move has
    no default; the strategy review suggests 0.02 and says it is a choice.
    """
    name = "format_check"
    if isinstance(max_mean_move, bool) or not isinstance(max_mean_move, (int, float)):
        return _fail(name, "max_mean_move must be a number")
    if not math.isfinite(max_mean_move) or max_mean_move < 0:
        return _fail(name, "max_mean_move must be a finite number, zero or more")
    if len(jpeg_scores) != len(png_scores):
        return _fail(name, f"lists are not paired: {len(jpeg_scores)} JPEG scores, {len(png_scores)} PNG scores")
    if len(jpeg_scores) == 0:
        return _fail(name, "no scores")
    for s in list(jpeg_scores) + list(png_scores):
        if isinstance(s, bool) or not isinstance(s, (int, float)) or not math.isfinite(s):
            return _fail(name, "a score is missing, not a number or not finite")

    moves = [abs(a - b) for a, b in zip(jpeg_scores, png_scores)]
    mean_move = sum(moves) / len(moves)
    details = {"n": len(moves), "mean_move": mean_move, "max_move": max(moves), "limit": max_mean_move}
    if mean_move <= max_mean_move:
        return _ok(name, f"mean move {mean_move:.4f} is within {max_mean_move}", **details)
    return _fail(name, f"mean move {mean_move:.4f} is above {max_mean_move}", **details)


# 3. Families held out by seed, and the path guard ---------------------------


def draw_held_out_families(
    families: Iterable[str],
    count: int,
    seed: int,
    *,
    exclude: Iterable[str] = (),
) -> list[str]:
    """Draw `count` families to hold out. Repeatable from the seed.

    The pool is sorted before the draw, so input order does not matter.
    Families named in `exclude` are never drawn (for example the OpenAI and
    Google families).
    """
    if isinstance(seed, bool) or not isinstance(seed, int):
        raise ValueError("seed must be an integer and must be recorded")
    skip = {_norm(f) for f in exclude}
    pool = sorted({f for f in families if _norm(f) not in skip})
    if count < 0 or count > len(pool):
        raise ValueError(f"cannot draw {count} families from a pool of {len(pool)}")
    return sorted(random.Random(seed).sample(pool, count))


def check_family_draw(
    families: Iterable[str],
    count: int,
    seed: int,
    recorded: Sequence[str],
    *,
    exclude: Iterable[str] = (),
) -> GateResult:
    """The recorded hold-out list is exactly what the seed gives again."""
    name = "families_held_out_by_seed"
    try:
        redrawn = draw_held_out_families(families, count, seed, exclude=exclude)
    except ValueError as exc:
        return _fail(name, str(exc))
    if sorted(recorded) != redrawn:
        return _fail(name, "recorded hold-out list does not match the draw from the seed",
                     recorded=sorted(recorded), redrawn=redrawn)
    skip = {_norm(f) for f in exclude}
    if any(_norm(f) in skip for f in recorded):
        return _fail(name, "recorded hold-out list contains an excluded family")
    return _ok(name, f"draw of {count} repeats from seed {seed}", held_out=redrawn)


def check_path_guard(
    training_manifest: Sequence[Mapping[str, Any]],
    held_out_families: Iterable[str],
    *,
    extra_forbidden: Iterable[str] = (),
) -> GateResult:
    """No held-out family, sealed, reserve, MNW, ERNIE or Z-Image row is in training.

    Matching is on text only, after lower-casing and dropping "-", "_", "."
    and spaces, against both the path and the family field. It errs towards
    refusing: a short family name that appears inside another word will also
    be refused, and that is intended.
    """
    name = "path_guard"
    rows = list(training_manifest)
    if not rows:
        return _fail(name, "manifest is empty")
    held = [_norm(f) for f in held_out_families if _norm(f)]
    tokens = [t for t in (*FORBIDDEN_TOKENS, *(_norm(t) for t in extra_forbidden)) if t]

    hits = []
    for i, row in enumerate(rows):
        haystack = _norm(row.get("path", "")) + "|" + _norm(row.get("family", "") or "")
        for tok in tokens:
            if tok in haystack:
                hits.append({"row": i, "match": tok, "kind": "forbidden"})
        for fam in held:
            if fam in haystack:
                hits.append({"row": i, "match": fam, "kind": "held_out_family"})
    if hits:
        return _fail(name, f"{len(hits)} match(es) in the training manifest, first at row {hits[0]['row']} ({hits[0]['match']})",
                     hits=hits)
    return _ok(name, f"{len(rows)} rows checked, no forbidden or held-out entries")


# 4. One threshold across degradations ---------------------------------------


def report_single_threshold(
    scores_by_form: Mapping[str, Mapping[str, Sequence[float]]],
    *,
    threshold: float,
    per_form_thresholds: Mapping[str, float] | None = None,
) -> GateResult:
    """Rates per file form at one threshold. Fails if a per-form threshold is given.

    scores_by_form: {form: {"real": [...], "ai": [...]}}. A score at or above
    the threshold counts as flagged. Reports the real flagged rate (false
    alarms) and the AI flagged rate (caught) for every form.
    """
    name = "single_threshold"
    if per_form_thresholds:
        return _fail(name, "a per-form threshold was supplied; one threshold must apply to every file form",
                     per_form_thresholds=dict(per_form_thresholds))
    if isinstance(threshold, bool) or not isinstance(threshold, (int, float)) or not math.isfinite(threshold):
        return _fail(name, "threshold must be a finite number")
    if not scores_by_form:
        return _fail(name, "no file forms")

    rates: dict[str, dict] = {}
    for form in sorted(scores_by_form):
        entry = scores_by_form[form]
        form_rates: dict[str, Any] = {}
        for label in LABELS:
            values = list(entry.get(label, ()))
            if not values:
                return _fail(name, f"{form}: no {label} scores")
            if any(isinstance(v, bool) or not isinstance(v, (int, float)) or not math.isfinite(v) for v in values):
                return _fail(name, f"{form}: a {label} score is missing, not a number or not finite")
            form_rates[label] = {"n": len(values), "flagged": sum(1 for v in values if v >= threshold)}
            form_rates[label]["rate"] = form_rates[label]["flagged"] / len(values)
        rates[form] = {
            "false_alarm_rate": form_rates["real"]["rate"],
            "caught_rate": form_rates["ai"]["rate"],
            "real": form_rates["real"],
            "ai": form_rates["ai"],
        }
    return _ok(name, f"rates reported for {len(rates)} forms at one threshold {threshold}",
               threshold=threshold, rates=rates)
