# SPDX-License-Identifier: AGPL-3.0-or-later
"""
Regenerate the TrustMark reference fixtures with Adobe's ``trustmark`` Rust
crate (0.5.0). Not run in CI: it needs the spike's probe binary
(docs/release/spike-trustmark-2026-12-evidence/tmprobe, built against the
crate with its two raw-bit functions) and the Q weights.

    python make_fixtures.py <tmprobe> <models-dir> <sample camera-photo.jpg>

Writes:
  codewords.json   100-bit packets the crate makes for 23 distinct payloads
  crate/*.jpg      the crate's marks of those inputs, saved as JPEG quality 90
  crate.json       payload used, and the crate's raw bits for each crate/*.jpg
"""

import json
import random
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
PAYLOAD = "1011001110001111000011111000001111110000001111111000000001101"


def synthetic(w: int, h: int, seed: int) -> Image.Image:
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    base = np.stack(
        [
            128 + 90 * np.sin(x / (17 + seed) + y / 41),
            128 + 80 * np.cos(y / (23 + seed) - x / 53),
            128 + 70 * np.sin((x + y) / (31 + seed)),
        ],
        axis=-1,
    )
    base += rng.normal(0, 12, base.shape)
    return Image.fromarray(np.clip(base, 0, 255).astype(np.uint8), "RGB")


def main() -> None:
    probe, models, sample = sys.argv[1], sys.argv[2], sys.argv[3]
    random.seed(7)
    payloads = [PAYLOAD, "0" * 61, "1" * 61, "101"] + [
        "".join(random.choice("01") for _ in range(random.randint(1, 61)))
        for _ in range(20)
    ]
    codewords = {
        p: subprocess.run(
            [probe, models, "BCH_5", "codeword", p],
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
        for p in payloads
    }
    (HERE / "codewords.json").write_text(json.dumps(codewords, indent=1) + "\n")

    inputs = Path(tempfile.mkdtemp())  # rebuilt by the tests, not committed
    crate = HERE / "crate"
    crate.mkdir(exist_ok=True)
    photo = Image.open(sample).convert("RGB")
    photo.thumbnail((480, 480))
    images = {
        "photo_480": photo,
        "synthetic_320x240": synthetic(320, 240, 1),
        "synthetic_200x200": synthetic(200, 200, 2),
        "synthetic_tall_180x420": synthetic(
            180, 420, 3
        ),  # beyond 2:1: centre square and border fix
    }
    lines = []
    for name, img in images.items():
        img.save(inputs / f"{name}.png")
        lines.append(f"{inputs / name}.png\t{crate / name}.png")
    subprocess.run(
        [probe, models, "BCH_5", "encode", PAYLOAD, "0.95"],
        input="\n".join(lines) + "\n",
        capture_output=True,
        text=True,
        check=True,
    )
    for name in images:
        png = crate / f"{name}.png"
        Image.open(png).convert("RGB").save(crate / f"{name}.jpg", quality=90)
        png.unlink()
    out = subprocess.run(
        [probe, models, "BCH_5", "decode"],
        input="\n".join(str(crate / f"{n}.jpg") for n in images) + "\n",
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()
    raw = {Path(json.loads(line)["file"]).name: json.loads(line) for line in out}
    (HERE / "crate.json").write_text(
        json.dumps(
            {
                "payload": PAYLOAD,
                "strength": 0.95,
                "crate": "trustmark 0.5.0",
                "files": {
                    k: {"raw": v["raw"], "corrected": v["corrected"]}
                    for k, v in raw.items()
                },
            },
            indent=1,
        )
        + "\n"
    )


if __name__ == "__main__":
    main()
