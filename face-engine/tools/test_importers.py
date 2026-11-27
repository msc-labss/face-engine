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


if __name__ == "__main__":
    unittest.main()
