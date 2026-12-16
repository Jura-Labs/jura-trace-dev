"""Tests for scripts/check_release_notes.py (BL-REL-012). Standard library only.

Run: python3 -m unittest scripts/test_check_release_notes.py
"""

from __future__ import annotations

import re
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import check_release_notes as crn  # noqa: E402

RELEASE_YML = HERE.parent / ".github" / "workflows" / "release.yml"

# The v1.3.0 template lines that reached users (release.yml before BL-REL-012).
OLD_TEMPLATE = (
    "![Jura Trace — Know What's Real.](https://example.org/card.png)\n"
    "> **First-time pilot tester?** Read the guide — install + your first "
    "Content Credentials verification in 10 minutes.\n"
    "Twelve forensic detectors plus full C2PA Content Credentials verification.\n"
    "The update service must be deployed before the v1.3.0 tag is cut.\n"
)


def rules(text: str) -> list[str]:
    return [h.rule for h in crn.find_hits(text)]


def template_from_release_yml() -> str:
    """The HEADER and FOOTER heredocs of the Build release body step, as the shell writes them."""
    yml = RELEASE_YML.read_text(encoding="utf-8")
    parts = []
    for opener, closer in (('<<HEADER\n', 'HEADER\n'), ("<<'FOOTER'\n", 'FOOTER\n')):
        start = yml.index(opener) + len(opener)
        end = re.compile(r"^\s*" + closer, re.M).search(yml, start).start()
        parts.append(textwrap.dedent(yml[start:end]))
    body = "\n".join(parts)
    body = body.replace("\\`", "`")
    return re.sub(r"\$\{\w+\}", "v9.9.9", body)


class BannedWords(unittest.TestCase):
    def test_old_template_fails_on_each_known_phrase(self):
        found = set(rules(OLD_TEMPLATE))
        for rule in ("pilot", "verify / verification", "em dash", "before the tag is cut"):
            self.assertIn(rule, found)

    def test_each_word(self):
        cases = {
            "pilot": "Pilot testers welcome.",
            "verify / verification": "The file is verified.",
            "prove / proof": "This proves it is real. No proof.",
            "authentic": "Looks authentic.",
            "fake": "Spot fakes fast.",
            "guarantee": "We guarantee it.",
            "compliant": "Article 50 compliant.",
            "before the tag is cut": "Deploy before the tag is cut.",
            "em dash": "One—two.",
        }
        for rule, text in cases.items():
            with self.subTest(rule=rule):
                self.assertIn(rule, rules(text))

    def test_words_that_only_look_alike_pass(self):
        clean = (
            "Signed build provenance attestation.\n"
            "Detection improves on large images, as approved.\n"
            "Ranges such as 2–3 use an en dash.\n"
            "- a Markdown bullet - with a spaced hyphen\n"
            "Autopilots and pilotless are other words.\n"
        )
        # "autopilots" and "pilotless" are not whole-word "pilot".
        self.assertEqual(rules(clean), [])

    def test_tag_cut_phrase_across_a_line_break(self):
        self.assertIn("before the tag is cut", rules("Deploy it before the\nv1.3.1 tag is cut.\n"))

    def test_code_urls_and_tags_are_ignored(self):
        text = (
            "Run `gh attestation verify <file>` to check it.\n"
            "Details: [how to check a download](https://example.org/SECURITY.md#verifying-a-download).\n"
            "See https://example.org/help/verify for more.\n"
            "<summary><b>Technical changelog</b></summary>\n"
            "```\nverify --fake --proof\n```\n"
        )
        self.assertEqual(rules(text), [])

    def test_link_text_is_still_checked(self):
        self.assertIn("verify / verification", rules("[Verifying a download](https://example.org/x)"))

    def test_hit_reports_line_number(self):
        hits = crn.find_hits("fine\nalso fine\nverified here\n", "x.md")
        self.assertEqual([(h.source, h.line) for h in hits], [("x.md", 3)])


class Template(unittest.TestCase):
    def test_release_yml_template_passes(self):
        body = template_from_release_yml()
        self.assertIn("## Download", body)
        self.assertEqual([str(h) for h in crn.find_hits(body, "release.yml template")], [])

    def test_release_yml_runs_the_check_before_creating_the_release(self):
        yml = RELEASE_YML.read_text(encoding="utf-8")
        check = yml.index("scripts/check_release_notes.py")
        self.assertLess(yml.index("- name: Build release body"), check)
        self.assertLess(check, yml.index("- name: Create draft release"))


class Changelog(unittest.TestCase):
    def test_latest_section_only(self):
        text = "# Changelog\n\n## v2\n\nNew.\n\n## v1\n\nverified\n"
        self.assertEqual(crn.latest_changelog_section(text), "## v2\n\nNew.\n\n")

    def test_cli(self):
        with tempfile.TemporaryDirectory() as tmp:
            good = Path(tmp, "good.md")
            bad = Path(tmp, "bad.md")
            good.write_text("Check your download.\n", encoding="utf-8")
            bad.write_text(OLD_TEMPLATE, encoding="utf-8")
            self.assertEqual(crn.main([str(good)]), 0)
            self.assertEqual(crn.main([str(bad)]), 1)
            self.assertEqual(crn.main(["--changelog", str(good)]), 0)
            self.assertEqual(crn.main([]), 2)


if __name__ == "__main__":
    unittest.main()
