#!/usr/bin/env python3
"""Fail when release notes use words Jura Trace does not use (BL-REL-012).

The release body (the template in release.yml plus the latest CHANGELOG.md
section) is the first thing anyone offered an update reads: the update
service serves it as the update notes. v1.3.0 went out saying "First-time
pilot tester?", "Content Credentials verification" and "before the v1.3.0
tag is cut". This check stops that before the draft release is created.

What it bans (case-insensitive, whole words):
  - pilot, pilots ...                   (v1.0 was a public release, not a pilot)
  - verify, verified, verification ...  (the visible verb is Check)
  - prove, proven, proof                (Jura Trace never proves anything)
  - authentic, authenticity, fake ...   (no verdict words)
  - guarantee, compliant                (no promises)
  - "before the tag is cut"             (an instruction to ourselves)
  - the em dash
The words are the list in ui/src/lib/aiLabel.test.ts ("copy rules"), plus
pilot, the tag-cut phrase and the em dash. "prove" is matched as whole
words, so "provenance" and "improve" pass.

What it ignores: fenced code blocks, inline code spans, link and image
targets "](...)", bare URLs and HTML tags. So `gh attestation verify` and a
link to SECURITY.md#verifying-a-download pass; the visible text does not.

Usage:
  check_release_notes.py BODY.md [MORE.md ...]
  check_release_notes.py --changelog CHANGELOG.md   (latest "## " section only)

Exit 0 when clean, 1 with one line per hit, 2 on a usage error.
Standard library only.
"""

from __future__ import annotations

import argparse
import re
import sys
from dataclasses import dataclass
from pathlib import Path

BANNED: list[tuple[str, re.Pattern[str]]] = [
    ("pilot", re.compile(r"\bpilots?\b", re.I)),
    ("verify / verification", re.compile(r"\bverif\w*", re.I)),
    ("prove / proof", re.compile(r"\b(?:prove|proves|proved|proven|proving|proofs?)\b", re.I)),
    ("authentic", re.compile(r"\bauthentic\w*", re.I)),
    ("fake", re.compile(r"\bfake\w*", re.I)),
    ("guarantee", re.compile(r"\bguarantee\w*", re.I)),
    ("compliant", re.compile(r"\bcompliant\b", re.I)),
    ("before the tag is cut", re.compile(r"\bbefore\s+the\s+(?:\S+\s+)?tag\s+is\s+cut\b", re.I)),
    ("em dash", re.compile("—")),
]

_FENCE = re.compile(r"^\s*(```|~~~)")
_INLINE_CODE = re.compile(r"`[^`\n]*`")
_LINK_TARGET = re.compile(r"\]\([^)\s]*(?:\s+\"[^\"]*\")?\)")
_BARE_URL = re.compile(r"\b(?:https?|mailto):[^\s)>\]]+", re.I)
_HTML_TAG = re.compile(r"<[^>\n]+>")


@dataclass(frozen=True)
class Hit:
    source: str
    line: int
    rule: str
    match: str
    text: str

    def __str__(self) -> str:
        return f"{self.source}:{self.line}: {self.rule}: {self.match!r} in: {self.text.strip()}"


def visible_lines(text: str) -> list[tuple[int, str]]:
    """Return (line number, visible text) pairs with code and URLs removed."""
    out: list[tuple[int, str]] = []
    in_fence = False
    for number, line in enumerate(text.splitlines(), start=1):
        if _FENCE.match(line):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        line = _INLINE_CODE.sub(" ", line)
        line = _LINK_TARGET.sub("]", line)
        line = _BARE_URL.sub(" ", line)
        line = _HTML_TAG.sub(" ", line)
        out.append((number, line))
    return out


def find_hits(text: str, source: str = "<notes>") -> list[Hit]:
    lines = visible_lines(text)
    hits: list[Hit] = []
    for number, line in lines:
        for rule, pattern in BANNED:
            for m in pattern.finditer(line):
                hits.append(Hit(source, number, rule, m.group(0), line))
    # The tag-cut phrase can break across lines in wrapped Markdown.
    rule, pattern = BANNED[-2]
    m = pattern.search(" ".join(line for _, line in lines))
    if m and not any(h.rule == rule for h in hits):
        hits.append(Hit(source, 0, rule, m.group(0), "(across a line break)"))
    return hits


def latest_changelog_section(text: str) -> str:
    """The first "## " block, as release.yml's awk takes it."""
    lines: list[str] = []
    in_section = False
    for line in text.splitlines():
        if line.startswith("## "):
            if in_section:
                break
            in_section = True
        if in_section:
            lines.append(line)
    return "\n".join(lines) + ("\n" if lines else "")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("files", nargs="*", type=Path, help="Markdown files to check whole")
    parser.add_argument("--changelog", type=Path, help="check only the latest section of this CHANGELOG.md")
    args = parser.parse_args(argv)
    if not args.files and not args.changelog:
        parser.print_usage(sys.stderr)
        return 2

    hits: list[Hit] = []
    for path in args.files:
        hits += find_hits(path.read_text(encoding="utf-8"), str(path))
    if args.changelog:
        section = latest_changelog_section(args.changelog.read_text(encoding="utf-8"))
        hits += find_hits(section, f"{args.changelog} (latest section)")

    if hits:
        for hit in hits:
            print(f"::error::Release notes: {hit}")
        print(
            f"\n{len(hits)} banned word(s) or phrase(s) in the release notes (BL-REL-012). "
            "Fix the CHANGELOG.md section or the template in release.yml. Nothing was created or uploaded."
        )
        return 1
    print("OK: the release notes use none of the banned words or phrases.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
