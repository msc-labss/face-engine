#!/usr/bin/env python3
"""Import a normalized `same|diff pathA pathB` pair list and dataset metadata.

Usage:
  python3 tools/import_pairs.py <dataset-root> --pairs <list> \
      --name <name> --version <version> --source <source> --licence <licence> \
      [--notes <notes>] [--output <name>]

Paths in the input list are relative to <dataset-root>. The importer validates
every referenced image before writing `pairs-face-engine.txt` and `dataset.json`
into the dataset root. It does not copy images.
"""
import argparse
import json
import os
import sys
from pathlib import Path

LABELS = {"same", "diff"}


def read_pairs(path: Path):
    pairs = []
    for line_no, line in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split()
        if len(parts) != 3 or parts[0] not in LABELS:
            raise ValueError(f"{path}:{line_no}: expected `same|diff pathA pathB`")
        pairs.append((parts[0], parts[1], parts[2]))
    if not pairs:
        raise ValueError(f"{path}: no pairs")
    return pairs


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dataset_root", type=Path)
    parser.add_argument("--pairs", type=Path, required=True)
    parser.add_argument("--name", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--source", required=True)
    parser.add_argument("--licence", required=True)
    parser.add_argument("--notes", default="")
    parser.add_argument("--output", default="pairs-face-engine.txt")
    args = parser.parse_args()

    root = args.dataset_root
    if not root.is_dir():
        print(f"error: {root} is not a directory", file=sys.stderr)
        return 1
    if not args.pairs.is_file():
        print(f"error: {args.pairs} not found", file=sys.stderr)
        return 1

    try:
        pairs = read_pairs(args.pairs)
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    missing = [
        relative
        for _, path_a, path_b in pairs
        for relative in (path_a, path_b)
        if not (root / relative).is_file()
    ]
    if missing:
        unique = sorted(set(missing))
        print(
            f"error: {len(unique)} referenced image(s) missing, e.g. {unique[:5]}",
            file=sys.stderr,
        )
        return 1

    out_pairs = root / args.output
    out_meta = root / "dataset.json"
    pairs_text = "".join(f"{label} {a} {b}\n" for label, a, b in pairs)
    metadata = {
        "name": args.name,
        "version": args.version,
        "source": args.source,
        "licence": args.licence,
        "notes": args.notes,
        "pairs": len(pairs),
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

    print(f"imported {len(pairs)} pairs -> {out_pairs}")
    print(f"metadata -> {out_meta}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
