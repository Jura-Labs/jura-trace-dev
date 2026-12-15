#!/usr/bin/env python3
"""Tests for training_gates.py. Synthetic manifests and arrays only.

Run from the repo root:
    python3 -m unittest scripts/test_training_gates.py
"""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import training_gates as g  # noqa: E402


def row(label, form, path=None, family=None):
    r = {"path": path or f"synthetic/{label}/{form}/x.bin", "label": label, "form": form}
    if family:
        r["family"] = family
    return r


def matched(forms=("as_held", "jpeg_q75"), n=3):
    return [row(lab, f) for f in forms for lab in ("real", "ai") for _ in range(n)]


class MatchedResaves(unittest.TestCase):
    def test_pass(self):
        r = g.check_matched_resaves(matched())
        self.assertTrue(r.passed, r.reason)
        self.assertEqual(r.details["counts"]["jpeg_q75"], {"real": 3, "ai": 3})

    def test_missing_class_for_form(self):
        m = matched() + [row("ai", "png_resave")]
        r = g.check_matched_resaves(m)
        self.assertFalse(r.passed)
        self.assertIn("png_resave", r.reason)

    def test_unequal_counts(self):
        r = g.check_matched_resaves(matched() + [row("ai", "as_held")])
        self.assertFalse(r.passed)
        self.assertIn("not matched", r.reason)

    def test_tolerance(self):
        m = matched() + [row("ai", "as_held")]
        self.assertTrue(g.check_matched_resaves(m, count_tolerance=1).passed)

    def test_required_form_absent(self):
        r = g.check_matched_resaves(matched(), required_forms=["as_held", "jpeg_q75", "png"])
        self.assertFalse(r.passed)
        self.assertIn("png", r.reason)

    def test_empty_and_malformed(self):
        self.assertFalse(g.check_matched_resaves([]).passed)
        self.assertFalse(g.check_matched_resaves([{"label": "cat", "form": "a"}]).passed)
        self.assertFalse(g.check_matched_resaves([{"label": "real"}]).passed)


class FormatCheck(unittest.TestCase):
    def test_within_limit(self):
        r = g.check_format_shift([0.50, 0.60], [0.51, 0.59], max_mean_move=0.02)
        self.assertTrue(r.passed, r.reason)

    def test_exactly_at_limit_passes(self):
        r = g.check_format_shift([0.5, 0.5], [0.75, 0.75], max_mean_move=0.25)
        self.assertTrue(r.passed)

    def test_above_limit(self):
        r = g.check_format_shift([0.9, 0.9], [0.5, 0.5], max_mean_move=0.02)
        self.assertFalse(r.passed)
        self.assertAlmostEqual(r.details["mean_move"], 0.4)

    def test_opposite_moves_do_not_cancel(self):
        r = g.check_format_shift([0.6, 0.4], [0.4, 0.6], max_mean_move=0.02)
        self.assertFalse(r.passed)

    def test_limit_is_required(self):
        with self.assertRaises(TypeError):
            g.check_format_shift([0.5], [0.5])

    def test_bad_inputs(self):
        self.assertFalse(g.check_format_shift([0.5], [0.5, 0.6], max_mean_move=0.02).passed)
        self.assertFalse(g.check_format_shift([], [], max_mean_move=0.02).passed)
        self.assertFalse(g.check_format_shift([float("nan")], [0.5], max_mean_move=0.02).passed)
        self.assertFalse(g.check_format_shift([0.5], [None], max_mean_move=0.02).passed)
        self.assertFalse(g.check_format_shift([0.5], [0.5], max_mean_move=-1).passed)
        self.assertFalse(g.check_format_shift([0.5], [0.5], max_mean_move=True).passed)


FAMILIES = [f"fam{i:02d}" for i in range(20)]


class FamilyDraw(unittest.TestCase):
    def test_repeatable_and_order_independent(self):
        a = g.draw_held_out_families(FAMILIES, 4, 7)
        b = g.draw_held_out_families(list(reversed(FAMILIES)), 4, 7)
        self.assertEqual(a, b)
        self.assertEqual(len(set(a)), 4)

    def test_seed_changes_draw(self):
        draws = {tuple(g.draw_held_out_families(FAMILIES, 4, s)) for s in range(10)}
        self.assertGreater(len(draws), 1)

    def test_exclude_never_drawn(self):
        for s in range(30):
            self.assertNotIn("fam00", g.draw_held_out_families(FAMILIES, 19, s, exclude=["FAM00"]))

    def test_bad_arguments(self):
        with self.assertRaises(ValueError):
            g.draw_held_out_families(FAMILIES, 4, None)
        with self.assertRaises(ValueError):
            g.draw_held_out_families(FAMILIES, 4, True)
        with self.assertRaises(ValueError):
            g.draw_held_out_families(FAMILIES, 21, 1)

    def test_check_matches_recorded(self):
        rec = g.draw_held_out_families(FAMILIES, 4, 11)
        self.assertTrue(g.check_family_draw(FAMILIES, 4, 11, rec).passed)

    def test_check_rejects_edited_list_or_wrong_seed(self):
        rec = g.draw_held_out_families(FAMILIES, 4, 11)
        self.assertFalse(g.check_family_draw(FAMILIES, 4, 12, rec).passed)
        self.assertFalse(g.check_family_draw(FAMILIES, 4, 11, rec[:3] + ["fam19x"]).passed)

    def test_check_reports_bad_seed_as_fail(self):
        self.assertFalse(g.check_family_draw(FAMILIES, 4, "x", []).passed)


class PathGuard(unittest.TestCase):
    HELD = ["fam03", "fam09"]

    def test_clean(self):
        m = [row("ai", "as_held", "pool/fam01/a.bin", "fam01"), row("real", "as_held", "pool/real/a.bin")]
        self.assertTrue(g.check_path_guard(m, self.HELD).passed)

    def test_held_out_family_by_field_and_by_path(self):
        self.assertFalse(g.check_path_guard([row("ai", "a", "p/a.bin", "fam03")], self.HELD).passed)
        self.assertFalse(g.check_path_guard([row("ai", "a", "p/FAM09/a.bin")], self.HELD).passed)

    def test_forbidden_tokens_in_any_spelling(self):
        for bad in ["x/sealed/a.bin", "x/Reserve_set/a", "x/MNW/a", "x/ernie-5/a", "x/Z-Image/a", "x/z_image/a", "x/zimage/a"]:
            r = g.check_path_guard([row("ai", "a", bad)], self.HELD)
            self.assertFalse(r.passed, bad)

    def test_extra_forbidden(self):
        self.assertFalse(g.check_path_guard([row("ai", "a", "x/golden/a")], [], extra_forbidden=["golden"]).passed)

    def test_empty_manifest_fails(self):
        self.assertFalse(g.check_path_guard([], self.HELD).passed)

    def test_row_without_family_or_path_does_not_crash(self):
        self.assertTrue(g.check_path_guard([{"label": "ai", "form": "a"}], self.HELD).passed)


class SingleThreshold(unittest.TestCase):
    DATA = {
        "as_held": {"real": [0.1, 0.2, 0.7, 0.3], "ai": [0.9, 0.8, 0.5, 0.95]},
        "jpeg_q75": {"real": [0.1, 0.1, 0.1, 0.1], "ai": [0.6, 0.6, 0.6, 0.2]},
    }

    def test_rates_per_form(self):
        r = g.report_single_threshold(self.DATA, threshold=0.6)
        self.assertTrue(r.passed, r.reason)
        self.assertEqual(r.details["rates"]["as_held"]["false_alarm_rate"], 0.25)
        self.assertEqual(r.details["rates"]["as_held"]["caught_rate"], 0.75)
        self.assertEqual(r.details["rates"]["jpeg_q75"]["false_alarm_rate"], 0.0)
        self.assertEqual(r.details["rates"]["jpeg_q75"]["caught_rate"], 0.75)

    def test_score_at_threshold_is_flagged(self):
        r = g.report_single_threshold({"f": {"real": [0.6], "ai": [0.6]}}, threshold=0.6)
        self.assertEqual(r.details["rates"]["f"]["false_alarm_rate"], 1.0)

    def test_per_form_threshold_fails(self):
        r = g.report_single_threshold(self.DATA, threshold=0.6, per_form_thresholds={"jpeg_q75": 0.5})
        self.assertFalse(r.passed)
        self.assertIn("per-form", r.reason)

    def test_empty_per_form_mapping_is_not_supplied(self):
        self.assertTrue(g.report_single_threshold(self.DATA, threshold=0.6, per_form_thresholds={}).passed)

    def test_missing_class_or_bad_values(self):
        self.assertFalse(g.report_single_threshold({"f": {"real": [0.1]}}, threshold=0.6).passed)
        self.assertFalse(g.report_single_threshold({"f": {"real": [0.1], "ai": [float("nan")]}}, threshold=0.6).passed)
        self.assertFalse(g.report_single_threshold({}, threshold=0.6).passed)
        self.assertFalse(g.report_single_threshold(self.DATA, threshold=float("inf")).passed)


class NoDataPath(unittest.TestCase):
    def test_module_has_no_path_or_file_access(self):
        src = (Path(__file__).resolve().parent / "training_gates.py").read_text()
        for needle in ("open(", "Path(", "/Volumes", "os.walk", "glob", "argparse", "sys.argv"):
            self.assertNotIn(needle, src, needle)


if __name__ == "__main__":
    unittest.main()
