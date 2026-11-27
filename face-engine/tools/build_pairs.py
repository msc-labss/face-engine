#!/usr/bin/env python3
"""Build a pairs file from a scanned evaluation set.

Usage:
  python3 tools/build_pairs.py <scan.tsv> <pairs.txt> [--root DIR]
      [--min-px 80] [--exclude PATH]

Reads the TSV produced by `face-engine scan <dir>` and writes:

  same  <person>/<i>  <person>/<j>     all within-person combinations
  diff  <personA>/<i> <personB>/<j>    all cross-person combinations

Only images with exactly one face and a largest side >= --min-px are used.
--root strips a dataset prefix from scan paths (for example `eval-data` or
`eval-data/candid`); without it, the first path component is discarded, which
preserves the original `eval-data/<person>/<file>` behavior. Paths in the
output are relative to the pairs file's directory.
"""
import argparse
import collections
import csv
import os


def read_excludes(path):
    if not path:
        return set()
    with open(path, encoding="utf-8") as handle:
        return {line.strip() for line in handle if line.strip() and not line.startswith("#")}


def relative_path(path, root, excludes):
    if root:
        root = os.path.normpath(root)
        normalized = os.path.normpath(path)
        try:
            rel = os.path.relpath(normalized, root)
        except ValueError:
            rel = path
        if rel.startswith(".."):
            rel = path
    else:
        rel = path.split("/", 1)[1] if "/" in path else path
    if path in excludes or rel in excludes:
        return None
    return rel


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scan_path")
    parser.add_argument("out_path")
    parser.add_argument("--root", default="")
    parser.add_argument("--min-px", type=float, default=80.0)
    parser.add_argument("--exclude", default="")
    args = parser.parse_args()

    excludes = read_excludes(args.exclude)
    by_person = collections.defaultdict(list)
    with open(args.scan_path, encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle, delimiter="\t")
        for row in reader:
            try:
                path = row["path"]
                faces = int(row["faces"])
                px = float(row["largest_px"])
            except (KeyError, TypeError, ValueError):
                continue
            if faces != 1 or px < args.min_px:
                continue
            rel = relative_path(path, args.root, excludes)
            if rel is None:
                continue
            person = rel.split("/")[0]
            by_person[person].append(rel)

    people = sorted(by_person)
    genuine = 0
    impostor = 0
    with open(args.out_path, "w", encoding="utf-8") as out:
        out.write("# same|diff  pathA  pathB\n")
        for person in people:
            files = by_person[person]
            for i in range(len(files)):
                for j in range(i + 1, len(files)):
                    out.write(f"same {files[i]} {files[j]}\n")
                    genuine += 1
        for a in range(len(people)):
            for b in range(a + 1, len(people)):
                for fa in by_person[people[a]]:
                    for fb in by_person[people[b]]:
                        out.write(f"diff {fa} {fb}\n")
                        impostor += 1

    print(
        f"{len(people)} people, {genuine} genuine pairs, "
        f"{impostor} impostor pairs -> {args.out_path}"
    )


if __name__ == "__main__":
    main()
