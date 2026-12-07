# SPDX-License-Identifier: AGPL-3.0-or-later
"""Step 2.1 and 2.3: join the app-level results to the component export and
measure the GBM veto per family and file form.

Usage: measure.py EXP_DIR RUN_NAME[,RUN_NAME...]

Several runs may be named (comma-separated); a later run's result for a
path replaces an earlier one (used when a run was resumed after the
sidecar stopped). Component exports are merged across the runs.

Veto (plan 2.3): of AI images with probe >= 0.60 and not routed, the share
whose final deepfake score (the blend after the camera caps) is <= 0.58.
Routed: the content-type check says AI detection is unsuitable, or the
deepfake.py screenshot bypass fired.
"""

from __future__ import annotations

import csv
import json
import statistics as st
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from allowlist import check  # noqa: E402

PROBE_MIN, LINE = 0.60, 0.58
PLAN_JPEG_FORMS = ("q97", "q75_1080")
MIN_N = 10  # a family counts towards the two-family condition only with >= 10 in the denominator


def load(exp: Path, run: str):
    index = {r["path"]: r for r in csv.DictReader(open(exp / "index.csv"))}
    for p in index:
        check(p)
    runs = run.split(",")
    comp: dict[str, dict] = defaultdict(dict)
    results: dict[str, dict] = {}
    for rn in runs:
        for line in open(exp / f"out-{rn}" / "components.jsonl"):
            d = json.loads(line)
            comp[d["sha256"]][d["kind"]] = d
        for line in open(exp / f"out-{rn}" / "results.ndjson"):
            if line.strip():
                j = json.loads(line)
                if (j.get("response") or {}).get("data", {}).get("deepfakeScore") is None and j.get("input") in results:
                    continue
                results[j.get("input")] = j
    rows, problems = [], defaultdict(list)
    for path in [p for p in index if p not in results]:
        problems["missing"].append(path)
    for path, j in results.items():
        meta = index.get(path)
        if meta is None:
            problems["not_in_index"].append(path)
            continue
        data = (j.get("response") or {}).get("data")
        if j.get("exit") != 0 or not data:
            problems["failed"].append(path)
            continue
        sha = data.get("inputSha256")
        c = comp.get(sha, {})
        df, ct = c.get("deepfake"), c.get("content_type")
        if df is None or ct is None:
            problems["no_export"].append(path)
            continue
        api_score = data.get("deepfakeScore")
        if api_score is None or abs(api_score - round(df["score"], 4)) > 1e-4:
            problems["score_mismatch"].append((path, api_score, df["score"]))
        routed_ct = not ct["ai_detection_suitable"]
        bypass = bool(df.get("bypass"))
        probe = df.get("probe")
        if probe is None:
            probe = (data.get("clipResult") or {}).get("univfdScore")
        rows.append(dict(
            **{k: meta[k] for k in ("slice", "label", "family", "generator", "form")},
            path=path, probe=probe, score=df["score"], pre=df.get("blend_pre_caps"),
            heuristic=df.get("heuristic"), gbm_raw=df.get("gbm_raw"), gbm_used=df.get("gbm_used"),
            codec=df.get("codec_class"), cam_exif=df.get("has_camera_exif"),
            bonus=df.get("camera_authenticity_bonus"), probe_version=df.get("probe_version"),
            ss_conf=df.get("screenshot_conf"), bypass=bypass, category=ct["category"],
            heur_category=ct.get("heuristic_category"), gate_p=(c.get("gate") or {}).get("p_not_photo"),
            routed_ct=routed_ct, routed=routed_ct or bypass,
            rust_screenshot=(data.get("inputQuality") or {}).get("isScreenshotLikely"),
            band=(data.get("verdict") or {}).get("band"), trust=data.get("overallTrust"),
            reasoning=ct.get("reasoning"),
        ))
    return rows, problems


def veto_stats(rs):
    n = len(rs)
    routed = sum(r["routed"] for r in rs)
    den = [r for r in rs if not r["routed"] and r["probe"] is not None and r["probe"] >= PROBE_MIN]
    v = [r for r in den if r["score"] <= LINE]
    return dict(n=n, routed=routed, den=len(den), veto=len(v),
                pct=(100.0 * len(v) / len(den)) if den else None)


def pct(x):
    return "n/a" if x is None else f"{x:.1f}%"


def main():
    exp, run = Path(sys.argv[1]), sys.argv[2]
    tag = run.replace(",", "+")
    rows, problems = load(exp, run)
    out = []
    out.append(f"rows joined: {len(rows)}; problems: " + json.dumps({k: len(v) for k, v in problems.items()}))
    pv = defaultdict(int)
    for r in rows:
        pv[r["probe_version"]] += 1
    out.append("probe versions: " + json.dumps(pv))
    ai = [r for r in rows if r["label"] == "ai" and r["slice"] != "golden"]

    # ── 2.1 pre-test: QIB PNG originals, as held / q97 / q90
    out.append("\n## 2.1 pre-test (QIB holdout PNG originals, trained generators)\n")
    out.append("| Form | n | GBM raw median | GBM raw < 0.30 | GBM raw < 0.50 | heuristic median | probe >= 0.60, not routed | veto | veto rate |")
    out.append("|---|---|---|---|---|---|---|---|---|")
    for form in ("held", "q97", "q90"):
        rs = [r for r in ai if r["slice"] == "qib-holdout" and r["form"] == form]
        g = [r["gbm_raw"] for r in rs if r["gbm_raw"] is not None]
        h = [r["heuristic"] for r in rs if r["heuristic"] is not None]
        s = veto_stats(rs)
        out.append(f"| {form} | {len(rs)} | {st.median(g):.3f} | {sum(x < .3 for x in g)} | {sum(x < .5 for x in g)} | "
                   f"{st.median(h):.3f} | {s['den']} | {s['veto']} | {pct(s['pct'])} |" if g else f"| {form} | 0 |")

    # ── 2.3 per family and form
    out.append("\n## 2.3 veto per family and form (AI images)\n")
    out.append("| Family | Form | n | routed | probe >= 0.60, not routed | veto | veto rate |")
    out.append("|---|---|---|---|---|---|---|")
    fams = sorted({r["family"] for r in ai})
    forms = ["held", "held_jpeg", "q97", "q90", "q75_1080", "ds_PreSocial", "ds_Facebook", "ds_Telegram", "ds_X"]
    table = {}
    for fam in fams:
        for form in forms:
            for sl in sorted({r["slice"] for r in ai if r["family"] == fam}):
                rs = [r for r in ai if r["family"] == fam and r["form"] == form and r["slice"] == sl]
                if not rs:
                    continue
                s = veto_stats(rs)
                table[(fam, form, sl)] = s
                label = fam + (" (list sizes)" if sl == "zimage-listsize" else "")
                out.append(f"| {label} | {form} | {s['n']} | {s['routed']} | {s['den']} | {s['veto']} | {pct(s['pct'])} |")

    out.append("\n## Pooled per form (all AI families; list-size Z-Image apart)\n")
    out.append("| Form | n | routed | den | veto | rate |")
    out.append("|---|---|---|---|---|---|")
    pooled = {}
    for form in forms:
        rs = [r for r in ai if r["form"] == form and r["slice"] != "zimage-listsize"]
        if rs:
            s = veto_stats(rs)
            pooled[form] = s
            out.append(f"| {form} | {s['n']} | {s['routed']} | {s['den']} | {s['veto']} | {pct(s['pct'])} |")

    # ── stop rule, two readings of "two families"
    out.append("\n## Stop rule\n")
    for form in PLAN_JPEG_FORMS:
        fam_rates = {}
        for fam in fams:
            rs = [r for r in ai if r["family"] == fam and r["form"] == form and r["slice"] != "zimage-listsize"]
            s = veto_stats(rs)
            if s["den"] >= MIN_N:
                fam_rates[fam] = s["pct"]
        hi = sorted(f for f, p in fam_rates.items() if p >= 10)
        out.append(f"- {form}: pooled {pct(pooled.get(form, {}).get('pct'))}; families >= 10% (n >= {MIN_N}): {len(hi)} {hi}")
    fam_pool = {}
    for fam in fams:
        rs = [r for r in ai if r["family"] == fam and r["form"] in PLAN_JPEG_FORMS and r["slice"] != "zimage-listsize"]
        s = veto_stats(rs)
        if s["den"] >= MIN_N:
            fam_pool[fam] = s["pct"]
    out.append("- families pooled over the plan's JPEG forms (q97 + q75_1080), >= 10%: "
               + json.dumps({f: round(p, 1) for f, p in sorted(fam_pool.items()) if p >= 10}))
    allforms = {f: s["pct"] for f, s in pooled.items() if s["pct"] is not None}
    out.append("- every form under 5%? " + str(all(p < 5 for p in allforms.values())))

    # ── real slices
    out.append("\n## Real and golden slices: Low Trust and deepfake verdicts\n")
    out.append("| Slice | Form | n | routed | Low Trust | Uncertain | High Trust | deepfake > 0.58 (not routed) | probe >= 0.60 |")
    out.append("|---|---|---|---|---|---|---|---|---|")
    reals = [r for r in rows if r["label"] != "ai" or r["slice"] == "golden"]
    for sl in sorted({r["slice"] for r in reals}):
        for form in sorted({r["form"] for r in reals if r["slice"] == sl}):
            for lab in sorted({r["label"] for r in reals if r["slice"] == sl and r["form"] == form}):
                rs = [r for r in reals if r["slice"] == sl and r["form"] == form and r["label"] == lab]
                b = defaultdict(int)
                for r in rs:
                    b[r["band"]] += 1
                syn = sum(1 for r in rs if not r["routed"] and r["score"] > LINE)
                pr = sum(1 for r in rs if r["probe"] is not None and r["probe"] >= PROBE_MIN)
                name = sl if sl != "golden" else f"golden ({lab})"
                out.append(f"| {name} | {form} | {len(rs)} | {sum(r['routed'] for r in rs)} | {b['untrusted']} | "
                           f"{b['uncertain']} | {b['trusted']} | {syn} | {pr} |")

    # ── screen-size routing check
    out.append("\n## No-EXIF real photographs at list sizes: routing\n")
    out.append("| Form | n | routed (content type) | category screenshot | deepfake bypass | Rust isScreenshotLikely |")
    out.append("|---|---|---|---|---|---|")
    for form in sorted({r["form"] for r in rows if r["slice"] == "phone-listsize"}):
        rs = [r for r in rows if r["slice"] == "phone-listsize" and r["form"] == form]
        out.append(f"| {form} | {len(rs)} | {sum(r['routed_ct'] for r in rs)} | "
                   f"{sum(r['category'] == 'screenshot' for r in rs)} | {sum(r['bypass'] for r in rs)} | "
                   f"{sum(bool(r['rust_screenshot']) for r in rs)} |")
    rs = [r for r in rows if r["slice"] == "phone" and r["form"] == "held"]
    out.append(f"| native phone-dev held (control) | {len(rs)} | {sum(r['routed_ct'] for r in rs)} | "
               f"{sum(r['category'] == 'screenshot' for r in rs)} | {sum(r['bypass'] for r in rs)} | "
               f"{sum(bool(r['rust_screenshot']) for r in rs)} |")

    text = "\n".join(out)
    (exp / f"measure-{tag}.md").write_text(text + "\n")
    with open(exp / f"joined-{tag}.csv", "w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(rows[0].keys()))
        w.writeheader()
        w.writerows(rows)
    if problems:
        (exp / f"problems-{tag}.json").write_text(json.dumps(problems, indent=1, default=str))
    print(text)


if __name__ == "__main__":
    main()
