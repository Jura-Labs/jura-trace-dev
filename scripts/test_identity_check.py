# SPDX-License-Identifier: AGPL-3.0-or-later
"""Tests for identity_check.py and identity_run.sh. Synthetic data only: no
image, no model and no sidecar is used. Run with:

    python3 -m unittest scripts/test_identity_check.py
"""

import copy
import io
import json
import os
import stat
import subprocess
import tempfile
import unittest

import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import identity_check as ic  # noqa: E402

def slurp(path):
    with open(path) as f:
        return f.read()


HERE = os.path.dirname(os.path.abspath(__file__))


def row(sha, **data):
    base = {
        "inputSha256": sha,
        "overallTrust": 0.5,
        "clipResult": {"score": 0.123456789012345, "classProbs": [0.1, 0.2, 0.7]},
        "methodology": {"analysedAt": "2026-12-15T10:00:00+00:00"},
        "provenance": {"timestampUtc": "2026-12-15T10:00:00+00:00", "engineVersion": "1.3.0"},
        "exifAnalysis": {"findings": [{"checkId": "a"}, {"checkId": "b"}]},
    }
    base.update(data)
    return {"input": f"/x/{sha}.jpg", "exit": 0, "response": {"data": base, "apiVersion": "1.0", "degraded": False}}


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def write(self, name, rows):
        p = os.path.join(self.tmp.name, name)
        with open(p, "w") as f:
            for r in rows:
                f.write(json.dumps(r) + "\n")
        return p

    def run_check(self, control, candidate, *extra, kind="compare"):
        out = io.StringIO()
        c, d = self.write("c.ndjson", control), self.write("d.ndjson", candidate)
        args = ["--expect", str(len(control))] if not any(e == "--expect" for e in extra) else []
        rc = ic.check_cli(kind, c, d, list(extra) + args, out)
        return rc, out.getvalue()


# check_cli: run main() with output captured.
def _check_cli(kind, c, d, extra, out):
    saved = sys.stdout
    sys.stdout = out
    try:
        return ic.main([kind, c, d] + extra)
    finally:
        sys.stdout = saved


ic.check_cli = _check_cli


class Compare(Base):
    def test_equal_runs_pass(self):
        rows = [row("a" * 64), row("b" * 64)]
        rc, out = self.run_check(rows, copy.deepcopy(rows))
        self.assertEqual(rc, 0, out)
        self.assertIn("OK: identical", out)

    def test_order_and_path_do_not_matter(self):
        rows = [row("a" * 64), row("b" * 64)]
        other = copy.deepcopy(rows)[::-1]
        for r in other:
            r["input"] = "/elsewhere/" + r["input"].split("/")[-1]
        rc, out = self.run_check(rows, other)
        self.assertEqual(rc, 0, out)

    def test_one_changed_float_fails(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["clipResult"]["score"] = 0.123456789012346
        rc, out = self.run_check(a, b)
        self.assertEqual(rc, 1)
        self.assertIn("data.clipResult.score", out)

    def test_list_element_change_fails_and_counts_by_shape(self):
        a = [row("a" * 64), row("b" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["exifAnalysis"]["findings"][1]["checkId"] = "z"
        b[1]["response"]["data"]["exifAnalysis"]["findings"][0]["checkId"] = "z"
        rc, out = self.run_check(a, b)
        self.assertEqual(rc, 1)
        self.assertIn("2  data.exifAnalysis.findings[].checkId", out)

    def test_int_is_not_float(self):
        a = [row("a" * 64, overallTrust=1)]
        b = [row("a" * 64, overallTrust=1.0)]
        rc, _ = self.run_check(a, b)
        self.assertEqual(rc, 1)

    def test_negative_zero_is_not_zero(self):
        a = [row("a" * 64, overallTrust=0.0)]
        b = [row("a" * 64, overallTrust=-0.0)]
        rc, _ = self.run_check(a, b)
        self.assertEqual(rc, 1)

    def test_bool_is_not_int(self):
        a = [row("a" * 64, flag=True)]
        b = [row("a" * 64, flag=1)]
        rc, _ = self.run_check(a, b)
        self.assertEqual(rc, 1)

    def test_nan_equals_nan(self):
        a = [row("a" * 64, odd=float("nan"))]
        b = [row("a" * 64, odd=float("nan"))]
        rc, out = self.run_check(a, b)
        self.assertEqual(rc, 0, out)

    def test_missing_file_fails(self):
        a = [row("a" * 64), row("b" * 64)]
        b = [row("a" * 64)]
        rc, out = self.run_check(a, b, "--expect", "2")
        self.assertEqual(rc, 1)
        self.assertIn("only in control", out)

    def test_extra_file_fails(self):
        a = [row("a" * 64)]
        b = [row("a" * 64), row("c" * 64)]
        rc, out = self.run_check(a, b, "--expect", "1")
        self.assertEqual(rc, 1)
        self.assertIn("only in candidate", out)

    def test_expect_count_is_enforced(self):
        rows = [row("a" * 64)]
        rc, out = self.run_check(rows, copy.deepcopy(rows), "--expect", "4")
        self.assertEqual(rc, 1)
        self.assertIn("expected 4", out)

    def test_error_row_fails(self):
        a = [row("a" * 64)]
        b = [{"input": "/x/a.jpg", "exit": None, "error": {"message": "no usable result"}}]
        rc, out = self.run_check(a, b, "--expect", "1")
        self.assertEqual(rc, 1)
        self.assertIn("produced no analysis", out)

    def test_degraded_result_fails(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        a[0]["response"]["degraded"] = True
        b[0]["response"]["degraded"] = True
        rc, out = self.run_check(a, b)
        self.assertEqual(rc, 1)
        self.assertIn("degraded", out)

    def test_exit_code_difference_fails(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["exit"] = 20
        rc, out = self.run_check(a, b)
        self.assertEqual(rc, 1)
        self.assertIn("<exit>", out)

    def test_same_bytes_two_answers_fails(self):
        a = [row("a" * 64), row("a" * 64, overallTrust=0.9)]
        rc, out = self.run_check(a, [row("a" * 64)], "--expect", "1")
        self.assertEqual(rc, 1)
        self.assertIn("two answers", out)

    def test_not_json_is_exit_2(self):
        p = os.path.join(self.tmp.name, "bad.ndjson")
        with open(p, "w") as f:
            f.write("{not json\n")
        good = self.write("g.ndjson", [row("a" * 64)])
        out = io.StringIO()
        self.assertEqual(_check_cli("compare", p, good, [], out), 2)


class EmptyAndRepeats(Base):
    def test_two_empty_runs_fail(self):
        rc, out = self.run_check([], [], "--expect", "0")
        self.assertEqual(rc, 1)
        self.assertIn("holds no rows", out)

    def test_blank_lines_only_fails(self):
        p = os.path.join(self.tmp.name, "blank.ndjson")
        with open(p, "w") as f:
            f.write("\n\n  \n")
        rc = _check_cli("compare", p, p, [], io.StringIO())
        self.assertEqual(rc, 1)

    def test_one_empty_run_fails(self):
        rc, out = self.run_check([row("a" * 64)], [], "--expect", "1")
        self.assertEqual(rc, 1)
        self.assertIn("holds no rows", out)

    def test_file_listed_twice_in_one_run_only_fails(self):
        a = [row("a" * 64), row("a" * 64)]
        b = [row("a" * 64)]
        rc, out = self.run_check(a, b, "--expect", "1")
        self.assertEqual(rc, 1)
        self.assertIn("listed 2x in control, 1x in candidate", out)

    def test_same_repeats_in_both_runs_pass_and_are_reported(self):
        a = [row("a" * 64), row("a" * 64)]
        rc, out = self.run_check(a, copy.deepcopy(a), "--expect", "1")
        self.assertEqual(rc, 0, out)
        self.assertIn("lists 1 file(s) more than once", out)


class IgnoreList(Base):
    def test_default_timestamps_pass(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["methodology"]["analysedAt"] = "2026-12-16T00:00:00+00:00"
        b[0]["response"]["data"]["provenance"]["timestampUtc"] = "2026-12-16T00:00:00+00:00"
        rc, out = self.run_check(a, b)
        self.assertEqual(rc, 0, out)
        self.assertIn("differed 1x", out)  # the report says the ignore fired

    def test_no_default_ignore_sees_timestamps(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["provenance"]["timestampUtc"] = "2026-12-16T00:00:00+00:00"
        rc, out = self.run_check(a, b, "--no-default-ignore")
        self.assertEqual(rc, 1)
        self.assertIn("provenance.timestampUtc", out)

    def test_default_ignore_does_not_hide_a_neighbour(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["provenance"]["engineVersion"] = "1.3.1"
        rc, out = self.run_check(a, b)
        self.assertEqual(rc, 1)
        self.assertIn("provenance.engineVersion", out)

    def test_extra_ignore_passes_only_that_path(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["provenance"]["engineVersion"] = "1.3.1"
        rc, out = self.run_check(a, b, "--ignore", "data.provenance.engineVersion")
        self.assertEqual(rc, 0, out)
        b[0]["response"]["data"]["overallTrust"] = 0.6
        rc, _ = self.run_check(a, b, "--ignore", "data.provenance.engineVersion")
        self.assertEqual(rc, 1)

    def test_wildcard_ignore_covers_subtree(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["exifAnalysis"]["findings"][1]["checkId"] = "z"
        rc, out = self.run_check(a, b, "--ignore", "data.exifAnalysis.findings[*].checkId")
        self.assertEqual(rc, 0, out)
        rc, _ = self.run_check(a, b, "--ignore", "data.exifAnalysis.findings[0]")
        self.assertEqual(rc, 1)

    def test_ignore_hides_removed_and_added_keys_too(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        del b[0]["response"]["data"]["provenance"]["engineVersion"]
        rc, _ = self.run_check(a, b)
        self.assertEqual(rc, 1)
        rc, _ = self.run_check(a, b, "--ignore", "data.provenance.engineVersion")
        self.assertEqual(rc, 0)

    def test_bad_path_is_exit_2(self):
        rows = [row("a" * 64)]
        c, d = self.write("c.ndjson", rows), self.write("d.ndjson", rows)
        self.assertEqual(_check_cli("compare", c, d, ["--ignore", "data..x"], io.StringIO()), 2)


class NewKeys(Base):
    def test_unlisted_new_key_fails(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["labelReader"] = {"found": False}
        rc, out = self.run_check(a, b)
        self.assertEqual(rc, 1)
        self.assertIn("data.labelReader", out)

    def test_listed_new_key_passes(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["labelReader"] = {"found": False}
        rc, out = self.run_check(a, b, "--allow-new-key", "data.labelReader")
        self.assertEqual(rc, 0, out)
        self.assertIn("1 new value(s)", out)

    def test_allowed_key_does_not_allow_a_sibling(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["labelReader"] = {"found": False}
        b[0]["response"]["data"]["somethingElse"] = 1
        rc, out = self.run_check(a, b, "--allow-new-key", "data.labelReader")
        self.assertEqual(rc, 1)
        self.assertIn("somethingElse", out)

    def test_allowed_key_only_covers_new_keys_not_changes(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["clipResult"]["score"] = 0.5
        rc, _ = self.run_check(a, b, "--allow-new-key", "data.clipResult.score")
        self.assertEqual(rc, 1)

    def test_removed_key_fails_even_if_listed(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        del b[0]["response"]["data"]["clipResult"]
        rc, out = self.run_check(a, b, "--allow-new-key", "data.clipResult")
        self.assertEqual(rc, 1)
        self.assertIn("<removed>", out)

    def test_new_list_element_fails(self):
        a = [row("a" * 64)]
        b = copy.deepcopy(a)
        b[0]["response"]["data"]["exifAnalysis"]["findings"].append({"checkId": "c"})
        rc, _ = self.run_check(a, b, "--allow-new-key", "data.exifAnalysis.findings[*]")
        self.assertEqual(rc, 1)


class LargeStrings(Base):
    def test_large_string_difference_is_found_and_shown_as_hash(self):
        a = [row("a" * 64, heat="A" * 5000)]
        b = [row("a" * 64, heat="A" * 4999 + "B")]
        rc, out = self.run_check(a, b, "--hash-large-strings")
        self.assertEqual(rc, 1)
        self.assertIn("sha256:", out)
        self.assertNotIn("AAAAAAAAAAAAAAAAAAAA", out)
        rc, _ = self.run_check(a, copy.deepcopy(a), "--hash-large-strings")
        self.assertEqual(rc, 0)


class Endpoint(Base):
    def erow(self, name, **resp):
        return {"input": name, "response": dict({"score": 0.25, "regions": [1, 2]}, **resp)}

    def test_endpoint_equal_and_changed(self):
        a = [self.erow("/gone/a.jpg"), self.erow("/gone/b.jpg")]
        b = copy.deepcopy(a)
        rc, out = self.run_check(a, b, kind="endpoint")
        self.assertEqual(rc, 0, out)
        b[1]["response"]["regions"][1] = 3
        rc, out = self.run_check(a, b, kind="endpoint")
        self.assertEqual(rc, 1)
        self.assertIn("regions[]", out)

    def test_endpoint_keys_by_file_bytes(self):
        img = os.path.join(self.tmp.name, "i.bin")
        copy_ = os.path.join(self.tmp.name, "j.bin")
        for p in (img, copy_):
            with open(p, "wb") as f:
                f.write(b"same bytes")
        a = [self.erow(img)]
        b = [self.erow(copy_)]
        rc, out = self.run_check(a, b, kind="endpoint")
        self.assertEqual(rc, 0, out)

    def test_endpoint_does_not_apply_verify_timestamp_ignores_to_other_shapes(self):
        a = [self.erow("/gone/a.jpg", analysedAt="x")]
        b = [self.erow("/gone/a.jpg", analysedAt="y")]
        rc, _ = self.run_check(a, b, kind="endpoint")
        self.assertEqual(rc, 1)


class PathSyntax(unittest.TestCase):
    def test_parse(self):
        self.assertEqual(ic.parse_pattern("data.a[*].b"), ("data", "a", "[*]", "b"))
        self.assertEqual(ic.parse_pattern("data.a[3]"), ("data", "a", "[3]"))
        for bad in ("", ".a", "a.", "a..b", "a[x]"):
            with self.assertRaises(ValueError, msg=bad):
                ic.parse_pattern(bad)

    def test_covers(self):
        p = ic.parse_pattern("data.a")
        self.assertTrue(ic.covers(p, ("data", "a", "b")))
        self.assertFalse(ic.covers(p, ("data", "ab")))
        self.assertFalse(ic.covers(p, ("data",)))
        self.assertTrue(ic.covers(ic.parse_pattern("data.*.b"), ("data", "x", "b")))
        self.assertFalse(ic.covers(ic.parse_pattern("data.*.b"), ("data", "[0]", "b")))

    def test_default_ignore_list_is_justified(self):
        for path, reason in ic.DEFAULT_IGNORE:
            ic.parse_pattern(path)
            self.assertTrue(reason.strip(), f"{path} has no reason")


class RunScript(Base):
    """identity_run.sh with stub binaries: no server, sidecar or image."""

    def make_stubs(self):
        d = self.tmp.name
        binp = os.path.join(d, "bin")
        os.makedirs(binp)
        calls = os.path.join(d, "calls.log")
        api = os.path.join(binp, "jura-trace-api")
        cli = os.path.join(binp, "jura")
        py = os.path.join(d, "fakepy")
        with open(api, "w") as f:
            f.write("#!/bin/sh\necho 'key jt_testkey'\necho 'sidecar ready'\nexec sleep 600\n")
        with open(cli, "w") as f:
            f.write(
                "#!/bin/sh\n"
                'for a in "$@"; do f="$a"; done\n'
                f'echo "$f" >> "{calls}"\n'
                'printf \'{"input":"%s","exit":0,"response":{"data":{"inputSha256":"%s","deepfakeResult":{"score":0.5}},"degraded":false}}\\n\' "$f" "$f"\n'
            )
        with open(py, "w") as f:
            f.write("#!/bin/sh\necho 0.0.0\n")
        for p in (api, cli, py):
            os.chmod(p, os.stat(p).st_mode | stat.S_IXUSR)
        models = os.path.join(d, "models")
        os.makedirs(models)
        with open(os.path.join(models, "m.bin"), "wb") as f:
            f.write(b"model")
        lst = os.path.join(d, "list.txt")
        with open(lst, "w") as f:
            f.write("# comment\n/f/one.jpg\n\n/f/two.jpg\n/f/three.jpg\n")
        return binp, py, models, lst, calls

    def run_script(self, env_extra, *args):
        env = {k: v for k, v in os.environ.items() if k not in ("SIDECAR_PY", "MODELS_DIR")}
        env.update(env_extra)
        env["IDENTITY_STOP_WAIT"] = "1"
        return subprocess.run(
            ["bash", os.path.join(HERE, "identity_run.sh"), *args],
            env=env, capture_output=True, text=True, timeout=120,
        )

    def test_refuses_without_sidecar_py_or_models_dir(self):
        binp, py, models, lst, _ = self.make_stubs()
        base = ["--list", lst, "--label", "T", "--api-bin", binp, "--out", os.path.join(self.tmp.name, "o")]
        r = self.run_script({"MODELS_DIR": models}, *base)
        self.assertEqual(r.returncode, 2)
        self.assertIn("SIDECAR_PY", r.stderr)
        r = self.run_script({"SIDECAR_PY": py}, *base)
        self.assertEqual(r.returncode, 2)
        self.assertIn("MODELS_DIR", r.stderr)

    def test_refuses_reserved_ports(self):
        binp, py, models, lst, _ = self.make_stubs()
        for port in ("8300", "8317"):
            r = self.run_script({"SIDECAR_PY": py, "MODELS_DIR": models}, "--list", lst, "--label", "T",
                                "--api-bin", binp, "--port", port, "--out", os.path.join(self.tmp.name, "o"))
            self.assertEqual(r.returncode, 2)

    def test_resume_skips_done_files_and_drops_a_partial_line(self):
        binp, py, models, lst, calls = self.make_stubs()
        out = os.path.join(self.tmp.name, "out")
        env = {"SIDECAR_PY": py, "MODELS_DIR": models}
        args = ["--list", lst, "--label", "T", "--api-bin", binp, "--out", out, "--port", "8399"]

        # Run 1 does everything.
        r = self.run_script(env, *args)
        self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
        self.assertEqual(len(slurp(os.path.join(out, "results.ndjson")).splitlines()), 3)
        text = slurp(os.path.join(out, "FREEZE.txt"))
        for needle in ("commit:", "pywavelets: 0.0.0", "list-sha256:", "m.bin", "list-lines: 3"):
            self.assertIn(needle, text)

        # Power cut: the last line is half written.
        path = os.path.join(out, "results.ndjson")
        data = slurp(path).rstrip("\n").split("\n")
        with open(path, "w") as f:
            f.write("\n".join(data[:2]) + "\n" + data[2][:30])
        open(calls, "w").close()

        # Run 2 redoes only the file that was cut.
        r = self.run_script(env, *args)
        self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
        self.assertEqual(slurp(calls).split(), ["/f/three.jpg"])
        rows = [json.loads(line) for line in slurp(path).splitlines()]
        self.assertEqual([x["input"] for x in rows], ["/f/one.jpg", "/f/two.jpg", "/f/three.jpg"])

        # Run 3 finds nothing to do.
        open(calls, "w").close()
        r = self.run_script(env, *args)
        self.assertEqual(r.returncode, 0)
        self.assertEqual(slurp(calls).split(), [])
        self.assertIn("3 already done", r.stdout)

    def test_failure_rows_are_retried_on_rerun(self):
        binp, py, models, lst, calls = self.make_stubs()
        out = os.path.join(self.tmp.name, "out")
        env = {"SIDECAR_PY": py, "MODELS_DIR": models}
        args = ["--list", lst, "--label", "T", "--api-bin", binp, "--out", out, "--port", "8399"]
        self.assertEqual(self.run_script(env, *args).returncode, 0)
        path = os.path.join(out, "results.ndjson")
        lines = slurp(path).splitlines()
        lines[1] = json.dumps({"input": "/f/two.jpg", "exit": None, "error": {"message": "failed"}})
        with open(path, "w") as f:
            f.write("\n".join(lines) + "\n")
        open(calls, "w").close()
        r = self.run_script(env, *args)
        self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
        self.assertEqual(slurp(calls).split(), ["/f/two.jpg"])
        rows = [json.loads(x) for x in slurp(path).splitlines()]
        self.assertEqual(len(rows), 3)
        self.assertTrue(all(isinstance(x.get("response"), dict) for x in rows))

    def test_interrupt_stops_the_run(self):
        import signal
        import time
        binp, py, models, lst, calls = self.make_stubs()
        cli = os.path.join(binp, "jura")
        with open(cli, "w") as f:
            f.write("#!/bin/sh\nexec sleep 600\n")
        out = os.path.join(self.tmp.name, "out")
        env = dict(os.environ, SIDECAR_PY=py, MODELS_DIR=models, IDENTITY_STOP_WAIT="1")
        proc = subprocess.Popen(
            ["bash", os.path.join(HERE, "identity_run.sh"), "--list", lst, "--label", "T",
             "--api-bin", binp, "--out", out, "--port", "8399"],
            env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, start_new_session=True)
        server_log = os.path.join(out, "server.log")
        for _ in range(100):
            if os.path.exists(server_log) and "ready" in slurp(server_log):
                break
            time.sleep(0.1)
        time.sleep(1)
        os.killpg(proc.pid, signal.SIGINT)
        try:
            rc = proc.wait(timeout=30)
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid, signal.SIGKILL)
            self.fail("Ctrl-C did not stop the run")
        self.assertEqual(rc, 130)
        proc.stdout.close()
        proc.stderr.close()

    def test_resume_refuses_a_different_build(self):
        binp, py, models, lst, _ = self.make_stubs()
        out = os.path.join(self.tmp.name, "out")
        env = {"SIDECAR_PY": py, "MODELS_DIR": models}
        args = ["--list", lst, "--label", "T", "--api-bin", binp, "--out", out, "--port", "8399"]
        self.assertEqual(self.run_script(env, *args).returncode, 0)
        with open(os.path.join(models, "m.bin"), "wb") as f:
            f.write(b"a different model")
        r = self.run_script(env, *args)
        self.assertEqual(r.returncode, 3)
        self.assertIn("FREEZE.txt differs", r.stderr)


if __name__ == "__main__":
    unittest.main()
