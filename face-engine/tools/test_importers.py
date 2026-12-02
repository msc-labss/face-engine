#!/usr/bin/env python3
"""Fixture tests for the dataset importers and pair builders."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ENGINE = TOOLS.parent


def run(script: Path, *args, cwd: Path = ENGINE):
    return subprocess.run(
        [sys.executable, str(script), *map(str, args)],
        cwd=cwd,
        capture_output=True,
        text=True,
    )


def write_empty_images(root: Path, people=("alice", "bob"), count=2):
    for person in people:
        directory = root / person
        directory.mkdir(parents=True, exist_ok=True)
        for index in range(1, count + 1):
            (directory / f"{person}_{index:04d}.jpg").write_bytes(b"")


class LfwImportTests(unittest.TestCase):
    def make_lfw(self, root: Path):
        write_empty_images(root)
        lines = ["10\t300"]
        for _ in range(10):
            for _ in range(300):
                lines.append("alice 1 2")
            for _ in range(300):
                lines.append("alice 1 bob 1")
        (root / "pairs.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")

    def test_imports_official_pair_count(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            self.make_lfw(root)
            result = run(TOOLS / "import_lfw.py", root)
            self.assertEqual(result.returncode, 0, result.stderr)

            output = (root / "pairs-face-engine.txt").read_text(encoding="utf-8").splitlines()
            self.assertEqual(len(output), 6000)
            self.assertEqual(
                output[0],
                "same alice/alice_0001.jpg alice/alice_0002.jpg",
            )
            metadata = json.loads((root / "dataset.json").read_text(encoding="utf-8"))
            self.assertEqual(metadata["name"], "LFW")
            self.assertEqual(metadata["pairs"], 6000)

    def test_missing_image_writes_nothing(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            self.make_lfw(root)
            (root / "bob" / "bob_0001.jpg").unlink()
            result = run(TOOLS / "import_lfw.py", root)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("missing", result.stderr)
            self.assertFalse((root / "pairs-face-engine.txt").exists())
            self.assertFalse((root / "dataset.json").exists())


class GenericImportTests(unittest.TestCase):
    def test_imports_normalized_pairs_and_metadata(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            write_empty_images(root)
            pairs = root / "normalized.txt"
            pairs.write_text(
                "same alice/alice_0001.jpg alice/alice_0002.jpg\n"
                "diff alice/alice_0001.jpg bob/bob_0001.jpg\n",
                encoding="utf-8",
            )
            result = run(
                TOOLS / "import_pairs.py",
                root,
                "--pairs",
                pairs,
                "--name",
                "fixture",
                "--version",
                "1",
                "--source",
                "unit-test",
                "--licence",
                "test-only",
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            output = (root / "pairs-face-engine.txt").read_text(encoding="utf-8")
            self.assertEqual(len(output.splitlines()), 2)
            metadata = json.loads((root / "dataset.json").read_text(encoding="utf-8"))
            self.assertEqual(metadata["name"], "fixture")
            self.assertEqual(metadata["pairs"], 2)

    def test_missing_path_writes_nothing(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            write_empty_images(root)
            pairs = root / "normalized.txt"
            pairs.write_text("same alice/missing.jpg bob/bob_0001.jpg\n", encoding="utf-8")
            result = run(
                TOOLS / "import_pairs.py",
                root,
                "--pairs",
                pairs,
                "--name",
                "fixture",
                "--version",
                "1",
                "--source",
                "unit-test",
                "--licence",
                "test-only",
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("missing", result.stderr)
            self.assertFalse((root / "pairs-face-engine.txt").exists())
            self.assertFalse((root / "dataset.json").exists())


class CrossPairTests(unittest.TestCase):
    def test_cross_pairs_counts_and_relative_paths(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            portrait = root / "portrait"
            candid = root / "candid"
            for person in ("alice", "bob"):
                (portrait / person).mkdir(parents=True)
                (candid / person).mkdir(parents=True)
                for index in (1, 2):
                    (portrait / person / f"{index}.jpg").write_bytes(b"")
                    (candid / person / f"{index}.jpg").write_bytes(b"")

            portrait_scan = root / "portrait.tsv"
            candid_scan = root / "candid.tsv"
            header = "path\tfaces\tbest_score\tlargest_px\n"
            rows = []
            for person in ("alice", "bob"):
                for index in (1, 2):
                    path = portrait / person / f"{index}.jpg"
                    rows.append(f"{path}\t1\t0.900\t200")
            portrait_scan.write_text(header + "\n".join(rows) + "\n", encoding="utf-8")
            rows = []
            for person in ("alice", "bob"):
                for index in (1, 2):
                    path = candid / person / f"{index}.jpg"
                    rows.append(f"{path}\t1\t0.850\t120")
            candid_scan.write_text(header + "\n".join(rows) + "\n", encoding="utf-8")

            out = root / "cross" / "pairs.txt"
            result = run(
                TOOLS / "build_cross_pairs.py",
                portrait_scan,
                candid_scan,
                out,
                "--portrait-root",
                portrait,
                "--candid-root",
                candid,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            lines = out.read_text(encoding="utf-8").splitlines()
            # two identities, 2 portrait x 2 candid each: 8 genuine;
            # 2 cross-identity directions x 2 x 2: 8 impostor.
            self.assertEqual(sum(1 for line in lines if line.startswith("same ")), 8)
            self.assertEqual(sum(1 for line in lines if line.startswith("diff ")), 8)
            first = lines[1]
            self.assertIn("../portrait/alice/1.jpg", first)
            self.assertIn("../candid/alice/1.jpg", first)
            metadata = json.loads((root / "cross" / "dataset.json").read_text(encoding="utf-8"))
            self.assertEqual(metadata["pairs"], 16)
            self.assertEqual(metadata["identities"], 2)


def write_lfw_counts(root: Path, counts):
    for identity, count in counts.items():
        directory = root / identity
        directory.mkdir(parents=True, exist_ok=True)
        for index in range(1, count + 1):
            (directory / f"{identity}_{index:04d}.jpg").write_bytes(b"")


def image_paths(tree: Path):
    return {path.resolve() for path in tree.rglob("*.jpg")}


class LfwSplitTests(unittest.TestCase):
    MULTI = ("alice", "bob", "carol", "dave", "erin", "frank")
    SINGLE = ("grace", "heidi", "ivan", "judy", "mallory", "niaj")

    def make_lfw(self, root: Path):
        counts = {name: 2 for name in self.MULTI}
        counts.update({name: 1 for name in self.SINGLE})
        write_lfw_counts(root, counts)

    def build(self, root: Path, out: Path, gallery="4", known="2", unknown="3", seed="fixture-seed"):
        return run(
            TOOLS / "build_1n_split.py",
            root,
            "--out",
            out,
            "--gallery",
            gallery,
            "--known",
            known,
            "--unknown",
            unknown,
            "--seed",
            seed,
        )

    def test_help_lists_split_arguments(self):
        result = run(TOOLS / "build_1n_split.py", "--help")
        self.assertEqual(result.returncode, 0, result.stderr)
        for flag in ("--out", "--gallery", "--known", "--unknown", "--seed"):
            self.assertIn(flag, result.stdout)

    def test_deterministic_counts_and_disjoint_roles(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary) / "lfw"
            out_a = Path(temporary) / "split-a"
            out_b = Path(temporary) / "split-b"
            self.make_lfw(root)

            first = self.build(root, out_a)
            second = self.build(root, out_b)
            self.assertEqual(first.returncode, 0, first.stderr)
            self.assertEqual(second.returncode, 0, second.stderr)
            self.assertEqual(
                (out_a / "split.json").read_bytes(),
                (out_b / "split.json").read_bytes(),
            )

            manifest = json.loads((out_a / "split.json").read_text(encoding="utf-8"))
            self.assertEqual(manifest["protocol"], "lfw_open_set_1n")
            self.assertEqual(manifest["seed"], "fixture-seed")
            self.assertEqual(manifest["source_root"], str(root.resolve()))
            self.assertEqual(manifest["counts"]["gallery_identities"], 4)
            self.assertEqual(manifest["counts"]["known_probes"], 2)
            self.assertEqual(manifest["counts"]["unknown_probes"], 3)
            self.assertEqual(manifest["counts"]["probe_images"], 5)
            self.assertEqual(manifest["counts"]["total_images"], 9)

            gallery_ids = {row["identity"] for row in manifest["gallery"]}
            known_ids = {row["identity"] for row in manifest["known_probes"]}
            unknown_ids = {row["identity"] for row in manifest["unknown_probes"]}
            self.assertTrue(known_ids <= gallery_ids, "known probes must be gallery identities")
            self.assertTrue(unknown_ids.isdisjoint(gallery_ids), "unknown identities must be absent")

            gallery_images = image_paths(out_a / "gallery")
            probe_images = image_paths(out_a / "probes")
            self.assertEqual(len(gallery_images), 4)
            self.assertEqual(len(probe_images), 5)
            self.assertTrue(gallery_images.isdisjoint(probe_images))

            entries = list((out_a / "gallery").rglob("*.jpg")) + list(
                (out_a / "probes").rglob("*.jpg")
            )
            self.assertEqual(len(entries), 9)
            for entry in entries:
                self.assertTrue(entry.is_symlink(), f"not a symlink: {entry}")

            source_images = list(root.rglob("*.jpg"))
            self.assertEqual(len(source_images), 18)
            for source in source_images:
                self.assertTrue(source.is_file())
                self.assertFalse(source.is_symlink())

    def test_metadata_records_provenance_and_local_only(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary) / "lfw"
            out = Path(temporary) / "split"
            self.make_lfw(root)
            result = self.build(root, out)
            self.assertEqual(result.returncode, 0, result.stderr)

            for role in ("gallery", "probes"):
                metadata = json.loads(
                    (out / role / "dataset.json").read_text(encoding="utf-8")
                )
                self.assertEqual(metadata["name"], f"LFW open-set 1:N ({role})")
                self.assertEqual(metadata["version"], "lfw-1n-v1")
                self.assertIn("LFW", metadata["source"])
                self.assertIn("research-use", metadata["licence"])
                self.assertIn("fixture-seed", metadata["notes"])
                self.assertIn("lfw_open_set_1n", metadata["notes"])

            manifest = json.loads((out / "split.json").read_text(encoding="utf-8"))
            self.assertEqual(manifest["schema_version"], 1)
            self.assertIn("research-use", manifest["licence"])
            self.assertEqual(manifest["requested"]["gallery_identities"], 4)

    def test_insufficient_source_writes_nothing(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary) / "lfw"
            self.make_lfw(root)
            cases = {
                "known": {"known": "7"},
                "gallery": {"gallery": "20"},
                "unknown": {"unknown": "20"},
            }
            for name, overrides in cases.items():
                out = Path(temporary) / f"out-{name}"
                result = self.build(root, out, **overrides)
                self.assertNotEqual(result.returncode, 0, name)
                self.assertIn("cannot take", result.stderr, name)
                self.assertFalse(out.exists(), f"{name} wrote partial output")

    def test_non_empty_destination_is_refused(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary) / "lfw"
            out = Path(temporary) / "split"
            self.make_lfw(root)
            out.mkdir()
            keep = out / "keep.txt"
            keep.write_text("keep", encoding="utf-8")

            result = self.build(root, out)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("not empty", result.stderr)
            self.assertEqual(keep.read_text(encoding="utf-8"), "keep")
            self.assertFalse((out / "split.json").exists())

    def test_gallery_must_have_two_identities(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary) / "lfw"
            out = Path(temporary) / "split"
            self.make_lfw(root)
            result = self.build(root, out, gallery="1")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("at least 2", result.stderr)
            self.assertFalse(out.exists())

    def test_output_inside_source_is_not_an_identity(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary) / "lfw"
            self.make_lfw(root)
            out = root / "splits" / "1n"
            result = self.build(root, out)
            self.assertEqual(result.returncode, 0, result.stderr)
            manifest = json.loads((out / "split.json").read_text(encoding="utf-8"))
            selected = {
                row["identity"]
                for key in ("gallery", "known_probes", "unknown_probes")
                for row in manifest[key]
            }
            self.assertNotIn("splits", selected)


if __name__ == "__main__":
    unittest.main()
