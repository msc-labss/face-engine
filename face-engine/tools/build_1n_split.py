#!/usr/bin/env python3
"""Build a deterministic LFW open-set 1:N split.

The split has three roles:

  gallery/<identity>/<image>        one image for every gallery identity
  probes/<identity>/<image>         one known probe for a subset of gallery identities,
                                    plus one unknown probe for identities absent from the gallery
  split.json                        the authoritative manifest
  gallery/dataset.json              provenance for the gallery root
  probes/dataset.json               provenance for the probe root (what `identify` reads)

Identity order is SHA-256(seed + NUL + identity), so the same source, seed and
counts always produce the same split. Images are taken in sorted filename order:
the first image is the gallery image and, for a known probe, the second image is
the probe. A known-probe identity is always present in the gallery; an unknown
identity is never present in it.

The output is a symlink tree: source images are referenced, never copied. The
split root, manifest and dataset metadata are local-only and must not be
committed or redistributed.
"""
import argparse
import hashlib
import json
import os
import shutil
import sys
import tempfile
from pathlib import Path

IMAGE_SUFFIXES = {".jpg", ".jpeg", ".png"}
PROTOCOL = "lfw_open_set_1n"
DEFAULT_SEED = "lfw-1n-v1"
DEFAULT_VERSION = "lfw-1n-v1"
SOURCE = "LFW (local copy; official 13,233-image set)"
LICENCE = "LFW research-use terms; images local-only and not redistributed"


class SplitError(Exception):
    """A user-facing split problem."""


def positive_int(value: str) -> int:
    try:
        parsed = int(value)
    except ValueError as exc:
        raise argparse.ArgumentTypeError(f"not an integer: {value!r}") from exc
    if parsed <= 0:
        raise argparse.ArgumentTypeError(f"must be positive: {value!r}")
    return parsed


def parse_args(argv):
    parser = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "lfw_root",
        type=Path,
        help="LFW root containing <identity>/<image> directories",
    )
    parser.add_argument(
        "--out",
        type=Path,
        required=True,
        help="split root to create; must not exist or must be empty",
    )
    parser.add_argument(
        "--gallery",
        type=positive_int,
        default=1000,
        help="number of gallery identities (default: 1000; minimum: 2)",
    )
    parser.add_argument(
        "--known",
        type=positive_int,
        default=500,
        help="number of known probes, drawn from gallery identities (default: 500)",
    )
    parser.add_argument(
        "--unknown",
        type=positive_int,
        default=1000,
        help="number of unknown probes, from identities absent from the gallery (default: 1000)",
    )
    parser.add_argument(
        "--seed",
        default=DEFAULT_SEED,
        help=f"deterministic selection seed (default: {DEFAULT_SEED})",
    )
    parser.add_argument(
        "--version",
        default=DEFAULT_VERSION,
        help=f"dataset version written to metadata (default: {DEFAULT_VERSION})",
    )
    return parser.parse_args(argv)


def selection_key(seed: str, identity: str) -> str:
    """Return the stable ordering key for an identity."""
    return hashlib.sha256(seed.encode("utf-8") + b"\0" + identity.encode("utf-8")).hexdigest()


def scan_identities(root: Path, out: Path):
    """Return (identity, sorted image paths) for every usable identity directory."""
    root = root.resolve()
    out_absolute = out.absolute()
    identities = []
    for entry in sorted(root.iterdir(), key=lambda path: path.name):
        if not entry.is_dir() or entry.is_symlink():
            continue
        if entry.name.startswith("."):
            continue
        if entry.resolve() == out_absolute:
            continue
        images = sorted(
            path
            for path in entry.iterdir()
            if path.is_file() and not path.is_symlink() and path.suffix.lower() in IMAGE_SUFFIXES
        )
        if images:
            identities.append((entry.name, images))
    return identities


def select(identities, gallery_count: int, known_count: int, unknown_count: int, seed: str):
    """Select disjoint roles deterministically.

    Known probes are selected first from identities with at least two images, then
    added to the gallery. The rest of the gallery comes from the remaining
    identities. Unknown probes come from identities not in the gallery.
    """
    if gallery_count < 2:
        raise SplitError("--gallery must be at least 2; identify needs two gallery identities")
    ordered = sorted(
        identities,
        key=lambda item: (selection_key(seed, item[0]), item[0]),
    )
    if gallery_count > len(ordered):
        raise SplitError(
            f"source has {len(ordered)} identities, cannot take {gallery_count} gallery identities"
        )

    multi = [item for item in ordered if len(item[1]) >= 2]
    if known_count > len(multi):
        raise SplitError(
            f"source has {len(multi)} identities with at least two images, "
            f"cannot take {known_count} known probes"
        )
    if known_count > gallery_count:
        raise SplitError(
            f"--known ({known_count}) cannot exceed --gallery ({gallery_count}); "
            "known probes must be gallery identities"
        )

    known = multi[:known_count]
    known_names = {name for name, _ in known}
    remaining = [item for item in ordered if item[0] not in known_names]
    gallery_extra = remaining[: gallery_count - known_count]
    gallery = known + gallery_extra
    gallery_names = {name for name, _ in gallery}

    remaining = [item for item in remaining if item[0] not in gallery_names]
    if unknown_count > len(remaining):
        raise SplitError(
            f"source has {len(remaining)} identities outside the gallery, "
            f"cannot take {unknown_count} unknown probes"
        )
    unknown = remaining[:unknown_count]

    return sorted(gallery, key=lambda item: item[0]), sorted(known, key=lambda item: item[0]), sorted(
        unknown, key=lambda item: item[0]
    )


def image_relative(root: Path, path: Path) -> str:
    return path.relative_to(root).as_posix()


def build_manifest(root: Path, args, gallery, known, unknown):
    gallery_rows = [
        {"identity": identity, "image": image_relative(root, images[0])}
        for identity, images in gallery
    ]
    known_rows = [
        {"identity": identity, "image": image_relative(root, images[1])}
        for identity, images in known
    ]
    unknown_rows = [
        {"identity": identity, "image": image_relative(root, images[0])}
        for identity, images in unknown
    ]
    return {
        "schema_version": 1,
        "protocol": PROTOCOL,
        "name": "LFW open-set 1:N",
        "version": args.version,
        "source": SOURCE,
        "licence": LICENCE,
        "seed": args.seed,
        "source_root": str(root),
        "requested": {
            "gallery_identities": args.gallery,
            "known_probes": args.known,
            "unknown_probes": args.unknown,
        },
        "counts": {
            "gallery_identities": len(gallery_rows),
            "gallery_images": len(gallery_rows),
            "known_probes": len(known_rows),
            "unknown_probes": len(unknown_rows),
            "probe_images": len(known_rows) + len(unknown_rows),
            "total_images": len(gallery_rows) + len(known_rows) + len(unknown_rows),
        },
        "gallery": gallery_rows,
        "known_probes": known_rows,
        "unknown_probes": unknown_rows,
    }


def dataset_metadata(role: str, args) -> dict:
    return {
        "name": f"LFW open-set 1:N ({role})",
        "version": args.version,
        "source": SOURCE,
        "licence": LICENCE,
        "notes": (
            f"protocol={PROTOCOL}; seed={args.seed}; "
            f"gallery_identities={args.gallery}; known_probes={args.known}; "
            f"unknown_probes={args.unknown}; local-only symlinks; see split.json"
        ),
        "protocol": PROTOCOL,
        "seed": args.seed,
    }


def write_json(path: Path, value) -> None:
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def link_images(destination: Path, root: Path, rows) -> None:
    for identity, images, image_index in rows:
        link = destination / identity / images[image_index].name
        link.parent.mkdir(parents=True, exist_ok=True)
        source = images[image_index].resolve()
        try:
            os.symlink(os.path.relpath(source, link.parent), link)
        except OSError as exc:
            raise SplitError(f"cannot create symlink for {source}: {exc}") from exc


def validate_destination(out: Path) -> None:
    if out.is_symlink():
        raise SplitError(f"destination is a symlink, refusing to replace it: {out}")
    if out.exists():
        if not out.is_dir():
            raise SplitError(f"destination is not a directory: {out}")
        if any(out.iterdir()):
            raise SplitError(f"destination is not empty: {out}")


def write_split(root: Path, out: Path, args, gallery, known, unknown) -> None:
    out.parent.mkdir(parents=True, exist_ok=True)
    temporary = Path(tempfile.mkdtemp(prefix=f".{out.name}.tmp-", dir=out.parent))
    try:
        gallery_root = temporary / "gallery"
        probe_root = temporary / "probes"
        gallery_root.mkdir()
        probe_root.mkdir()

        link_images(gallery_root, root, [(identity, images, 0) for identity, images in gallery])
        link_images(
            probe_root,
            root,
            [(identity, images, 1) for identity, images in known]
            + [(identity, images, 0) for identity, images in unknown],
        )

        write_json(gallery_root / "dataset.json", dataset_metadata("gallery", args))
        write_json(probe_root / "dataset.json", dataset_metadata("probes", args))
        write_json(temporary / "split.json", build_manifest(root, args, gallery, known, unknown))
        os.replace(temporary, out)
    except Exception:
        shutil.rmtree(temporary, ignore_errors=True)
        raise


def main(argv=None) -> int:
    args = parse_args(argv)
    try:
        root = args.lfw_root
        if not root.is_dir():
            raise SplitError(f"LFW root is not a directory: {root}")
        root = root.resolve()
        validate_destination(args.out)

        identities = scan_identities(root, args.out)
        if not identities:
            raise SplitError(f"no identity directories with images found under {root}")
        gallery, known, unknown = select(
            identities, args.gallery, args.known, args.unknown, args.seed
        )
        write_split(root, args.out, args, gallery, known, unknown)
    except SplitError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    except OSError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    print(f"LFW 1:N split: {args.out}")
    print(f"  seed             : {args.seed}")
    print(f"  gallery          : {len(gallery)} identities")
    print(f"  known probes     : {len(known)}")
    print(f"  unknown probes   : {len(unknown)}")
    print(f"  manifest         : {args.out / 'split.json'}")
    print("  images are symlinked from the local source; nothing was copied")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
