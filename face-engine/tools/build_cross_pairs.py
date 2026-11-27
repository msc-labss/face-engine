#!/usr/bin/env python3
"""Build portrait-vs-candid 1:1 pairs from two scan TSVs.

Usage:
  python3 tools/build_cross_pairs.py <portrait-scan.tsv> <candid-scan.tsv> \
      <pairs.txt> [--portrait-root DIR] [--candid-root DIR] \
      [--portrait-min-px 80] [--candid-min-px 60] [--exclude PATH]

The output paths are relative to the pairs file's directory, so a file in
`eval-data/cross/` can reference `../<identity>/...` and
`../candid/<identity>/...`. The script writes `dataset.json` next to the pairs
file. Images are only referenced; nothing is copied.
"""
import argparse
import collections
import csv
import datetime
import json
import os
import sys


def read_scan(path, root, min_px, excludes):
    by_identity = collections.defaultdict(list)
    with open(path, encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle, delimiter="\t")
        for row in reader:
            try:
                image_path = row["path"]
                faces = int(row["faces"])
                px = float(row["largest_px"])
            except (KeyError, TypeError, ValueError):
                continue
            if faces != 1 or px < min_px:
                continue
            relative = os.path.relpath(os.path.normpath(image_path), os.path.normpath(root))
            if relative.startswith(".."):
                print(
                    f"error: {image_path} is outside {root}",
                    file=sys.stderr,
                )
                raise SystemExit(1)
            if image_path in excludes or relative in excludes:
                continue
            identity = relative.split(os.sep)[0]
            by_identity[identity].append(image_path)
    return by_identity


def read_excludes(path):
    if not path:
        return set()
    with open(path, encoding="utf-8") as handle:
        return {line.strip() for line in handle if line.strip() and not line.startswith("#")}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("portrait_scan")
    parser.add_argument("candid_scan")
    parser.add_argument("out")
    parser.add_argument("--portrait-root", default="eval-data")
    parser.add_argument("--candid-root", default="eval-data/candid")
    parser.add_argument("--portrait-min-px", type=float, default=80.0)
    parser.add_argument("--candid-min-px", type=float, default=60.0)
    parser.add_argument("--exclude", default="")
    parser.add_argument("--name", default="portrait-vs-candid")
    parser.add_argument("--version", default=datetime.date.today().isoformat())
    parser.add_argument("--source", default="local portrait + candid sets")
    parser.add_argument(
        "--licence",
        default="mixed; see eval-data/manifest.jsonl and eval-data/candid/manifest.jsonl",
    )
    parser.add_argument(
        "--notes",
        default="1:1 cross-set; genuine portrait-to-candid pairs; local-only",
    )
    args = parser.parse_args()

    excludes = read_excludes(args.exclude)
    portrait = read_scan(
        args.portrait_scan, args.portrait_root, args.portrait_min_px, excludes
    )
    candid = read_scan(args.candid_scan, args.candid_root, args.candid_min_px, excludes)

    shared = sorted(set(portrait) & set(candid))
    if not shared:
        print("error: no identities present in both sets", file=sys.stderr)
        return 1

    out_dir = os.path.dirname(os.path.abspath(args.out)) or "."
    os.makedirs(out_dir, exist_ok=True)

    def rel(image_path):
        return os.path.relpath(os.path.abspath(image_path), out_dir)

    genuine = 0
    impostor = 0
    with open(args.out, "w", encoding="utf-8") as out:
        out.write("# same|diff  pathA  pathB\n")
        for identity in shared:
            for portrait_path in portrait[identity]:
                for candid_path in candid[identity]:
                    out.write(f"same {rel(portrait_path)} {rel(candid_path)}\n")
                    genuine += 1
        for portrait_identity in shared:
            for candid_identity in shared:
                if portrait_identity == candid_identity:
                    continue
                for portrait_path in portrait[portrait_identity]:
                    for candid_path in candid[candid_identity]:
                        out.write(f"diff {rel(portrait_path)} {rel(candid_path)}\n")
                        impostor += 1

    metadata = {
        "name": args.name,
        "version": args.version,
        "source": args.source,
        "licence": args.licence,
        "notes": args.notes,
        "pairs": genuine + impostor,
        "identities": len(shared),
    }
    meta_path = os.path.join(out_dir, "dataset.json")
    meta_tmp = meta_path + ".tmp"
    with open(meta_tmp, "w", encoding="utf-8") as handle:
        json.dump(metadata, handle, indent=2)
        handle.write("\n")
    os.replace(meta_tmp, meta_path)

    print(
        f"{len(shared)} identities, {genuine} genuine, {impostor} impostor pairs -> {args.out}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
