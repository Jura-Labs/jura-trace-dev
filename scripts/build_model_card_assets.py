#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""
Build the model-card metadata files attached to each release.

The help page's model cards point readers at "the model-card metadata JSON
shipped alongside each release" (BL-CLAIM-002). This writes those files from
the training metadata in models/, with two things removed:

- generator names, replaced by the public family labels in
  models/generator_family_labels.json. A key with no label is an error, so
  a retrain that adds a generator cannot publish its name by accident;
- local filesystem paths from the training corpus record. Counts are kept.

Each file also records the SHA-256 of the model file the installer ships, so
a reader can tie the card to the artefact. For the UnivFD and B2 probes and
the content gate the training metadata carries its own hash, and a mismatch
is an error.

The B2 card (v1.3.0) also lists the image encoders the probe reads. They are
too large for git and come from release assets, so their hashes are taken
from the committed manifests in scripts/; when a file is present in models/
it is hashed too, and a mismatch with the manifest is an error.

Standard library only, so it runs on a bare CI runner.

Usage: python3 scripts/build_model_card_assets.py <output-dir>
"""

import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MODELS = ROOT / "models"
SHIPPED = ROOT / "src-tauri" / "models"
SCRIPTS = ROOT / "scripts"


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def read_manifest(rel: str) -> dict:
    """File name to SHA-256 from a `sha256sum`-style manifest in scripts/."""
    hashes = {}
    for line in (ROOT / rel).read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        digest, name = line.split(maxsplit=1)
        hashes[Path(name).name] = digest
    return hashes


def check_hash(path: Path, expected: str, described_by: str) -> str:
    actual = sha256(path)
    if actual != expected:
        raise SystemExit(
            f"{path.relative_to(ROOT)} is {actual}, but {described_by} "
            f"describes {expected}. The card would describe a model the "
            "installer does not ship."
        )
    return actual


def family_recall(per_generator: dict, labels: dict) -> list:
    """Per-generator recall keyed by public family label, never by name."""
    unlabelled = sorted(k for k in per_generator if k not in labels)
    if unlabelled:
        raise SystemExit(
            f"{len(unlabelled)} generator key(s) have no public label in "
            "models/generator_family_labels.json. Add one for each before "
            "publishing; the key itself is not written out."
        )
    return [
        {"family": labels[k], **v}
        for k, v in sorted(
            per_generator.items(),
            key=lambda kv: (-kv[1]["n"], labels[kv[0]]),
        )
    ]


def gbm_card() -> dict:
    meta = load(MODELS / "deepfake_classifier_v4_meta.json")
    shipped = SHIPPED / "deepfake_classifier.joblib"
    return {
        "model": "GBM classifier v4",
        "shipped_file": "deepfake_classifier.joblib",
        "shipped_sha256": sha256(shipped),
        "trained_at": meta["trained_at"],
        "n_samples": meta["n_samples"],
        "n_authentic": meta["n_authentic"],
        "n_ai_generated": meta["n_ai_generated"],
        "n_features": meta["n_features"],
        "feature_names": meta["feature_names"],
        "cv_folds": meta["cv_folds"],
        "cv_auc_roc": meta["cv_auc_roc"],
        "model_params": meta["model_params"],
        "top_features": meta["top_features"],
        "per_generator_recall": None,
        "note": (
            "Per-generator recall was not recorded when this model was trained. "
            "It is reported for the UnivFD probe."
        ),
    }


def univfd_card(labels: dict) -> dict:
    meta = load(MODELS / "univfd_probe_v10onnx_meta.json")
    shipped_hash = check_hash(
        SHIPPED / "univfd_probe.joblib",
        meta["sha256"],
        "univfd_probe_v10onnx_meta.json",
    )
    families = family_recall(meta["per_generator_recall"], labels)
    corpus = meta["training_corpus"]
    return {
        "model": f"UnivFD linear probe {meta['model_version']}",
        "shipped_file": "univfd_probe.joblib",
        "shipped_sha256": shipped_hash,
        "trained_at": meta["trained_at"],
        "approach": meta["approach"],
        "clip_model": meta["clip_model"],
        "clip_pretrained": meta["clip_pretrained"],
        "embedding_dim": meta["embedding_dim"],
        "random_seed": meta["random_seed"],
        "probe_params": meta["probe_params"],
        "training_corpus": {
            k: corpus[k]
            for k in ("n_train", "n_test", "n_train_authentic", "n_train_ai")
        },
        "evaluation": {
            k: v for k, v in meta["evaluation"].items() if k != "split_json"
        },
        "per_variant_auc": meta["per_variant_auc"],
        "per_generator_family_recall": families,
        "regression_gates": meta["regression_gates"],
        "note": (
            "From v1.3.0 the B2 probe (model-card-b2.json) replaces this probe. "
            "This probe still ships and runs only when univfd_probe_b2.joblib "
            "is missing."
        ),
    }


def b2_card(labels: dict) -> dict:
    meta = load(MODELS / "univfd_probe_b2_meta.json")
    # The probe and the gate are committed to models/ and copied into the
    # bundle by both release paths, so models/ is what the installer ships.
    probe_hash = check_hash(
        MODELS / "univfd_probe_b2.joblib", meta["sha256"], "univfd_probe_b2_meta.json"
    )
    gate = meta["content_gate"]
    gate_hash = check_hash(
        MODELS / gate["file"], gate["sha256"], "univfd_probe_b2_meta.json"
    )

    encoders = []
    for enc in meta["encoders"]:
        manifest = read_manifest(enc["manifest"])
        files = []
        for name in enc["files"]:
            if name not in manifest:
                raise SystemExit(f"{name} is not listed in {enc['manifest']}.")
            local = MODELS / name
            if local.exists():
                check_hash(local, manifest[name], enc["manifest"])
            files.append({"file": name, "sha256": manifest[name]})
        encoders.append(
            {
                **{k: v for k, v in enc.items() if k not in ("files", "manifest")},
                "files": files,
                "sha256_from": enc["manifest"],
            }
        )

    recall = meta["per_generator_recall"]
    return {
        "model": "B2 AI image probe",
        "model_version": meta["model_version"],
        "shipped_file": "univfd_probe_b2.joblib",
        "shipped_sha256": probe_hash,
        "trained_at": meta["trained_at"],
        "approach": meta["approach"],
        "lineage": meta["lineage"],
        "embedding_dim": meta["embedding_dim"],
        "encoders": encoders,
        "probe_params": meta["probe_params"],
        "training_corpus": {
            k: meta["training_corpus"][k]
            for k in ("n_train", "n_train_real", "n_train_ai", "description", "sources")
        },
        "content_gate": {
            "shipped_file": gate["file"],
            "shipped_sha256": gate_hash,
            "approach": gate["approach"],
            "routing_threshold": gate["routing_threshold"],
            "runs_when": gate["runs_when"],
        },
        "evaluation": meta["evaluation"],
        "per_generator_family_recall": (
            None if recall is None else family_recall(recall, labels)
        ),
        "note": (
            "From v1.3.0 this probe replaces the v10onnx probe; the two are not "
            "blended. Its score is combined with the GBM v4 classifier and a "
            "heuristic (0.50 probe, 0.30 GBM, 0.20 heuristic). The v10onnx probe "
            "runs only when univfd_probe_b2.joblib is missing; if this file is "
            "present and an encoder is missing or fails its hash, the probe "
            "reports itself unavailable. Evaluation figures are published with "
            "v1.3.0, from one sealed run on generator families held out of "
            "training. Human-readable card: docs/model-cards/b2-probe.md."
        ),
    }


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit(__doc__.strip().splitlines()[-1])
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)

    labels = load(MODELS / "generator_family_labels.json")["labels"]
    cards = {
        "model-card-b2.json": b2_card(labels),
        "model-card-gbm.json": gbm_card(),
        "model-card-univfd.json": univfd_card(labels),
    }

    for name, card in cards.items():
        text = json.dumps(card, indent=2, ensure_ascii=False) + "\n"
        for key in labels:
            if key.strip("_") and f'"{key}"' in text:
                raise SystemExit(f"{name} still contains a withheld generator key.")
        if "/Volumes/" in text or "/Users/" in text:
            raise SystemExit(f"{name} contains a local filesystem path.")
        (out / name).write_text(text, encoding="utf-8")
        print(f"wrote {out / name}")


if __name__ == "__main__":
    main()
