# SPDX-License-Identifier: AGPL-3.0-or-later
"""Build the step 2 development allowlist and its derived file forms.

Usage: make_lists.py DATA_ROOT GOLDEN_DIR SAMPLE_ZIP OUT_DIR [--full]

--full: every QIB holdout image (PNG originals in the held, q97 and
q75_1080 forms, all JPEG originals as held), no q90; and any source over
MAX_PIXELS is skipped and listed in OUT_DIR/skipped.csv.

Writes OUT_DIR/index.csv (one row per image to score) and derived images
under OUT_DIR/derived/. Reads only the development sources named below;
every path goes through allowlist.check. Never writes outside OUT_DIR.

Forms
  held      the file as held
  q97       JPEG quality 97, 4:4:4 (near-lossless); camera EXIF kept
  q90       JPEG quality 90, 4:2:0 (pre-test only); EXIF kept
  q75_1080  long side 1080 px (if larger), JPEG quality 75, EXIF stripped
  list_jpg  real photo centre-cropped and resized to a screen-list size,
            JPEG quality 90, EXIF stripped (derived slice)
  list_png  the same at 1920x1080 as PNG
"""

from __future__ import annotations

import csv
import hashlib
import io
import random
import sys
import zipfile
from pathlib import Path

from PIL import Image, ImageOps

sys.path.insert(0, str(Path(__file__).parent))
from allowlist import check  # noqa: E402

SEED = 20261207
FULL = "--full" in sys.argv
QIB_PER_GEN = 10**6 if FULL else 40
QIB_JPG_PER_GEN = 10**6 if FULL else 20
QIB_FORMS = ("q97", "q75_1080") if FULL else ("q97", "q90", "q75_1080")
MAX_PIXELS = 100_000_000  # the sidecar was killed twice on a 133 MP panorama
Image.MAX_IMAGE_PIXELS = None
DS_PER_PLATFORM = 60
LIST_SIZES = [(1280, 720), (1366, 768), (1920, 1080), (2048, 1152)]
LIST_PER_SIZE = 25

FAMILY = {
    "FLUX.2-pro": "FLUX.2", "FLUX.2_max": "FLUX.2",
    "GPT-Image-1": "GPT Image", "GPT-Image-1.5": "GPT Image", "gpt-image-2": "GPT Image",
    "Imagen-4.0": "Imagen", "Imagen-4.0-Ultra": "Imagen",
    "nano-banana-2.0": "Nano Banana", "nano-banana-pro": "Nano Banana",
    "Qwen-Image": "Qwen-Image", "Qwen-Image-2.0-pro": "Qwen-Image", "Qwen-Image-2512": "Qwen-Image",
    "Seedream-4.0": "Seedream", "Seedream-4.5": "Seedream", "Seedream-5.0": "Seedream",
    "HunyuanImage-3.0": "HunyuanImage", "GLM-Image": "GLM-Image", "kling_v2_1": "Kling",
    "StableDiffusion1.5": "Stable Diffusion", "StableDiffusion2": "Stable Diffusion",
    "StableDiffusion3": "Stable Diffusion", "StableDiffusionXL": "Stable Diffusion",
    "FLUX.1": "FLUX.1",
}


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save_form(src: Path, dst: Path, form: str) -> None:
    check(src)
    dst.parent.mkdir(parents=True, exist_ok=True)
    if dst.exists():
        return
    img = Image.open(src)
    exif = img.info.get("exif")
    icc = img.info.get("icc_profile")
    if form in ("q97", "q90"):
        rgb = img.convert("RGB")
        kw = {"quality": 97 if form == "q97" else 90}
        kw["subsampling"] = 0 if form == "q97" else 2
        if exif:
            kw["exif"] = exif
        if icc:
            kw["icc_profile"] = icc
        rgb.save(dst, "JPEG", **kw)
    elif form == "q75_1080":
        rgb = ImageOps.exif_transpose(img).convert("RGB")
        w, h = rgb.size
        if max(w, h) > 1080:
            s = 1080 / max(w, h)
            rgb = rgb.resize((max(1, round(w * s)), max(1, round(h * s))), Image.LANCZOS)
        rgb.save(dst, "JPEG", quality=75)
    else:
        raise ValueError(form)


def to_list_size(src: Path, size: tuple[int, int]) -> Image.Image:
    img = ImageOps.exif_transpose(Image.open(check(src))).convert("RGB")
    tw, th = size
    w, h = img.size
    target = tw / th
    if w / h > target:
        nw = round(h * target)
        img = img.crop(((w - nw) // 2, 0, (w - nw) // 2 + nw, h))
    else:
        nh = round(w / target)
        img = img.crop((0, (h - nh) // 2, w, (h - nh) // 2 + nh))
    return img.resize(size, Image.LANCZOS)


def main() -> None:
    root, golden_dir, sample_zip, out = (Path(a) for a in sys.argv[1:5])
    derived = out / "derived"
    rows: list[dict] = []
    rng = random.Random(SEED)

    skipped: list[tuple[str, int]] = []

    def too_big(p: Path) -> bool:
        if not FULL:
            return False
        with Image.open(p) as im:
            px = im.size[0] * im.size[1]
        if px > MAX_PIXELS:
            skipped.append((str(p), px))
            return True
        return False

    def add(slice_, label, family, generator, form, path, source):
        check(path)
        check(source)
        rows.append(dict(slice=slice_, label=label, family=family, generator=generator,
                         form=form, path=str(path), source=str(source)))

    # ── QIB development holdout (trained generators), manifest split == holdout
    man = root / "dev" / "qib-manifest-2026-12-03-rules.csv"
    hold = [r for r in csv.DictReader(open(man)) if r["split"] == "holdout"]
    assert len(hold) == 4500, len(hold)
    by_gen: dict[str, list[dict]] = {}
    for r in hold:
        assert r["split"] == "holdout"
        by_gen.setdefault(r["generator"], []).append(r)
    for gen in sorted(by_gen):
        items = sorted(by_gen[gen], key=lambda r: r["path"])
        pngs = [r for r in items if r["path"].lower().endswith(".png")]
        jpgs = [r for r in items if not r["path"].lower().endswith(".png")]
        for r in rng.sample(pngs, min(QIB_PER_GEN, len(pngs))):
            src = Path(check(r["path"]))
            stem = f"{gen}__{src.stem}"
            add("qib-holdout", "ai", FAMILY[gen], gen, "held", src, src)
            for form in QIB_FORMS:
                dst = derived / "qib" / form / f"{stem}.jpg"
                save_form(src, dst, form)
                add("qib-holdout", "ai", FAMILY[gen], gen, form, dst, src)
        if jpgs:
            for r in rng.sample(jpgs, min(QIB_JPG_PER_GEN, len(jpgs))):
                src = Path(check(r["path"]))
                add("qib-holdout", "ai", FAMILY[gen], gen, "held_jpeg", src, src)

    # ── Z-Image-Turbo development set: completed MANIFEST rows only
    zdir = root / "dev" / "localgen" / "z-image-turbo"
    for r in csv.DictReader(open(zdir / "MANIFEST.csv")):
        src = zdir / r["file"]
        if not src.exists() or sha(src) != r["sha256"]:
            continue
        listed = (int(r["w"]), int(r["h"])) != (1024, 1024)
        sl = "zimage-listsize" if listed else "zimage"
        add(sl, "ai", "Z-Image (unseen)", "Z-Image-Turbo", "held", src, src)
        for form in ("q97", "q75_1080"):
            dst = derived / "zimage" / form / f"{src.stem}.jpg"
            save_form(src, dst, form)
            add(sl, "ai", "Z-Image (unseen)", "Z-Image-Turbo", form, dst, src)

    # ── DeepShield (development): fakes and FORLAB reals, per platform
    ds = root / "dev" / "usable-now" / "deepshield" / "DeepShield"
    for plat in ("PreSocial", "Facebook", "Telegram", "X"):
        fakes = sorted(p for p in (ds / plat / "Fake").rglob("*") if p.is_file())
        reals = sorted(p for p in (ds / plat / "Real").rglob("*") if p.is_file())
        for p in rng.sample(fakes, DS_PER_PLATFORM):
            gen = p.relative_to(ds / plat / "Fake").parts[0]
            add("deepshield-fake", "ai", FAMILY[gen], gen, f"ds_{plat}", p, p)
        for p in rng.sample(reals, DS_PER_PLATFORM):
            add("deepshield-real", "real", "real", "FORLAB", f"ds_{plat}", p, p)

    # ── Real phone (development) and stock (development)
    phone = root / "real-slices" / "commons-phone-2026-12-05" / "phone-dev"
    stock = root / "real-slices" / "stock-2026-12-05" / "dev"
    for sl, d in (("phone", phone), ("stock", stock)):
        files = sorted(p for p in d.iterdir() if p.is_file() and not p.name.startswith("."))
        for src in files:
            if too_big(src):
                continue
            add(sl, "real", "real", sl, "held", src, src)
            for form in ("q97", "q75_1080"):
                dst = derived / sl / form / f"{src.stem}.jpg"
                try:
                    save_form(src, dst, form)
                except Image.DecompressionBombError:
                    print("skipped derived form (over the decode limit):", src.name)
                    continue
                add(sl, "real", "real", sl, form, dst, src)

    # ── Derived: development phone reals at screen-list sizes, EXIF stripped
    phones = sorted(p for p in phone.iterdir() if p.is_file() and not p.name.startswith("."))
    pick = rng.sample(phones, LIST_PER_SIZE * len(LIST_SIZES))
    for i, size in enumerate(LIST_SIZES):
        for src in pick[i * LIST_PER_SIZE:(i + 1) * LIST_PER_SIZE]:
            img = to_list_size(src, size)
            dst = derived / "phone-listsize" / f"{size[0]}x{size[1]}" / f"{src.stem}.jpg"
            dst.parent.mkdir(parents=True, exist_ok=True)
            if not dst.exists():
                img.save(dst, "JPEG", quality=90)
            add("phone-listsize", "real", "real", "phone", f"list_jpg_{size[0]}x{size[1]}", dst, src)
            if size == (1920, 1080):
                dpng = dst.with_suffix(".png")
                if not dpng.exists():
                    img.save(dpng, "PNG")
                add("phone-listsize", "real", "real", "phone", "list_png_1920x1080", dpng, src)

    # ── Golden 217: corpus test_set (213) + sample pack (4)
    for p in sorted(golden_dir.rglob("*")):
        if p.is_file() and p.suffix.lower() in (".jpg", ".jpeg", ".png"):
            lab = "ai" if "ai_generated" in p.parts else "golden-other"
            add("golden", lab, "golden", p.parent.name, "held", p, p)
    gdir = derived / "golden-sample-pack"
    gdir.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(sample_zip) as z:
        for n in z.namelist():
            if n.lower().endswith((".jpg", ".png")):
                dst = gdir / Path(n).name
                if not dst.exists():
                    dst.write_bytes(z.read(n))
                add("golden", "sample-pack", "golden", "sample-pack", "held", dst, dst)

    out.mkdir(parents=True, exist_ok=True)
    if FULL:
        with open(out / "skipped.csv", "w", newline="") as fh:
            sw = csv.writer(fh)
            sw.writerow(["path", "pixels"])
            sw.writerows(sorted(set(skipped)))
        print(len(set(skipped)), "skipped over", MAX_PIXELS, "pixels")
    with open(out / "index.csv", "w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(rows[0].keys()) + ["sha256"])
        w.writeheader()
        for r in rows:
            r["sha256"] = sha(Path(r["path"]))
            w.writerow(r)
    print(len(rows), "rows")


if __name__ == "__main__":
    main()
