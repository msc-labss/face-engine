#!/usr/bin/env python3
"""Import the official LFW verification pair list into the face-engine format.

Usage:  python3 tools/import_lfw.py <lfw-root>

The LFW root must contain the official `pairs.txt` and the identity directories
(`<name>/<name>_<idx:04d>.jpg`). The importer writes `pairs-face-engine.txt` and
`dataset.json` next to it; the official `pairs.txt` is never overwritten. Source
images stay in the local LFW tree and are not redistributed.
"""
import argparse
import json
import os
import sys
from pathlib import Path

EXPECTED_FOLDS = 10
PAIRS_PER_FOLD = 300
EXPECTED_SAME = 3000
EXPECTED_DIFF = 3000
EXPECTED_TOTAL = EXPECTED_SAME + EXPECTED_DIFF


def image_path(name: str, index: str) -> str:
    try:
        number = int(index)
    except ValueError as exc:
        raise ValueError(f"invalid image index {index!r} for {name}") from exc
    if number <= 0:
        raise ValueError(f"image index must be positive: {name} {index}")
    return f"{name}/{name}_{number:04d}.jpg"


def parse_pairs(path: Path):
    lines = [line.strip() for line in path.read_text(encoding="utf-8").splitlines()]
    lines = [line for line in lines if line]
    if not lines:
        raise ValueError(f"{path}: empty pair list")

    try:
        first = lines[0].split()
        if len(first) == 1:
            folds = int(first[0])
            per_fold = PAIRS_PER_FOLD
        elif len(first) == 2:
            folds = int(first[0])
            per_fold = int(first[1])
        else:
            raise ValueError(f"{path}: first line must contain the fold count and pairs per fold")
    except ValueError as exc:
        raise ValueError(f"{path}: first line must be the fold count") from exc
    if folds != EXPECTED_FOLDS or per_fold != PAIRS_PER_FOLD:
        raise ValueError(
            f"{path}: expected {EXPECTED_FOLDS} folds of {PAIRS_PER_FOLD} pairs per class, "
            f"found {folds} folds of {per_fold}"
        )

    pairs = []
    for line_no, line in enumerate(lines[1:], start=2):
        parts = line.split()
        if len(parts) == 3:
            name, idx_a, idx_b = parts
            pairs.append(("same", image_path(name, idx_a), image_path(name, idx_b)))
        elif len(parts) == 4:
            name_a, idx_a, name_b, idx_b = parts
            pairs.append(
                (
                    "diff",
                    image_path(name_a, idx_a),
                    image_path(name_b, idx_b),
                )
            )
        else:
            raise ValueError(f"{path}:{line_no}: expected 3 or 4 fields, got {len(parts)}")

    same = sum(1 for label, _, _ in pairs if label == "same")
    diff = len(pairs) - same
    if len(pairs) != EXPECTED_TOTAL or same != EXPECTED_SAME or diff != EXPECTED_DIFF:
        raise ValueError(
            f"{path}: expected {EXPECTED_TOTAL} pairs "
            f"({EXPECTED_SAME} same, {EXPECTED_DIFF} diff), "
            f"found {len(pairs)} ({same} same, {diff} diff)"
        )
    return pairs


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lfw_root", type=Path, help="directory containing pairs.txt and identity folders")
    args = parser.parse_args()

    root = args.lfw_root
    source_pairs = root / "pairs.txt"
    if not source_pairs.is_file():
        print(f"error: {source_pairs} not found", file=sys.stderr)
        return 1

    try:
        pairs = parse_pairs(source_pairs)
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    missing = []
    for _, path_a, path_b in pairs:
        for relative in (path_a, path_b):
            if not (root / relative).is_file():
                missing.append(relative)
    if missing:
        unique = sorted(set(missing))
        print(
            f"error: {len(unique)} referenced image(s) missing, e.g. {unique[:5]}",
            file=sys.stderr,
        )
        return 1

    out_pairs = root / "pairs-face-engine.txt"
    out_meta = root / "dataset.json"
    pairs_text = "".join(f"{label} {a} {b}\n" for label, a, b in pairs)
    metadata = {
        "name": "LFW",
        "version": "official-10-fold",
        "source": "http://vis-www.cs.umass.edu/lfw/",
        "licence": "LFW research-use terms; see the official site",
        "notes": "6000 pairs from the official 10-fold protocol; images local-only and not redistributed",
        "pairs": EXPECTED_TOTAL,
        "identities": 5749,
    }

    pairs_tmp = out_pairs.with_suffix(out_pairs.suffix + ".tmp")
    meta_tmp = out_meta.with_suffix(out_meta.suffix + ".tmp")
    try:
        pairs_tmp.write_text(pairs_text, encoding="utf-8")
        meta_tmp.write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
        os.replace(pairs_tmp, out_pairs)
        os.replace(meta_tmp, out_meta)
    finally:
        for path in (pairs_tmp, meta_tmp):
            if path.exists():
                path.unlink()

    print(f"LFW: {len(pairs)} pairs -> {out_pairs}")
    print(f"LFW: metadata -> {out_meta}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
