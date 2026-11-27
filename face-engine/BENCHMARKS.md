# Face-engine benchmarks

Local-only benchmark matrix. Datasets are not redistributed; every run records its
`dataset.json` provenance. Metrics use the default matching threshold 0.363 unless noted.
Dates are run dates.

| Dataset / protocol | n | TAR@FAR 0.01 | TAR@FAR 0.001 | AUC | EER | rank-1 / rank-5 / DIR / FPIR | Date | Provenance |
|---|---|---|---|---|---|---|---|---|
| local-portraits 1:1 | 1,596 pairs (55 genuine / 1,541 impostor) | 1.0000 | 1.0000 (underpowered) | 1.0000 | 0.360 (0.0%) | — | 2026-11-26 | `eval-data/dataset.json`; `eval-data/pairs.txt` |
| local-portraits 1:N | 58 probes (57 closed-set, 1 skipped) | — | — | — | — | rank-1 57/57; rank-5 57/57; DIR 56/57; FPIR 0/58 | 2026-11-26 | `eval-data/dataset.json`; `identify eval-data` |
| LFW 1:1 (ungated) | 6,000 pairs (3,000 / 3,000) | 0.9003 | 0.7783 (underpowered) | 0.9821 | 0.275 (5.23%) | — | 2026-11-26 | `LFW` dataset; `pairs-face-engine.txt` |
| LFW 1:1 (gated) | 4,449 pairs (2,290 / 2,159) | 0.9031 | 0.7812 (underpowered) | 0.9837 | 0.275 (4.97%) | — | 2026-11-26 | same, `--gate`; 1,551 pairs / 1,053 images excluded |
| portrait-vs-candid 1:1 | 924 pairs (61 genuine / 863 impostor) | 0.8852 | 0.8525 (underpowered) | 0.9771 | 0.260 (4.79%) | — | 2026-11-26 | `eval-candid/cross/dataset.json`; 15 identities |
| portrait-vs-candid 1:1 (gated) | 504 pairs (35 / 469) | 0.9143 (underpowered) | 0.9143 (underpowered) | 0.9656 | 0.320 (4.39%) | — | 2026-11-26 | same, `--gate`; 420 pairs / 10 images excluded |
| candid 1:N (default) | 22 probes (14 closed-set, 8 skipped) | — | — | — | — | rank-1 14/14; rank-5 14/14; DIR 14/14; FPIR 4/22 (18.2%) | 2026-11-26 | `eval-candid/candid/dataset.json`; 15 identities |
| candid 1:N (gated gallery) | 22 probes (7 closed-set, 15 skipped) | — | — | — | — | rank-1 7/7; DIR 7/7; FPIR 2/22 (9.1%) | 2026-11-26 | same, `--gate` |
| candid 1:N (gated probes) | 12 probes (7 closed-set, 5 skipped) | — | — | — | — | rank-1 7/7; DIR 7/7; FPIR 2/12 (16.7%) | 2026-11-26 | same, `--gate-probes` |
| CFP-FP 1:1 | not run | — | — | — | — | — | — | dataset not available; generic importer tested |
| AgeDB 1:1 | not run | — | — | — | — | — | — | dataset not available; generic importer tested |

## Notes

- The local portrait set is the easy baseline; LFW is the first external check. The LFW
  drop is the finding this change is for: AUC 0.982 is still high, but TAR@FAR 0.01 is
  0.900 and TAR@FAR 0.001 is 0.778 on 3,000 impostor pairs.
- LFW TAR@FAR 0.001 is underpowered: 3,000 impostors expect three false accepts at 0.001
  (below the five-event threshold), so read it as a direction, not a precise FAR.
- LFW images were obtained from the Hugging Face `bitmind/lfw` parquet mirror because the
  official UMass host did not resolve from this environment. The official 10-fold pair
  list came from the scikit-learn/figshare mirror (`files/5976006`). All 13,233 images and
  6,000 pairs are local-only and are not redistributed. The mirror parquet has 13,233 rows;
  extracting `filename` and `image.bytes` into `<identity>/<filename>` produces the
  standard LFW layout used by `import_lfw.py` (pyarrow was used only for that local
  extraction).
- The gated LFW row is not the standard LFW protocol. It shows the enrollment quality
  gate's effect: 1,053 images (many LFW faces below 80 px) and 1,551 pairs are excluded.
  The ungated row is the standard protocol.
- LFW runtime: 623 s (10.4 min) for 6,000 pairs, cached per image, on this machine.
- The candid set is an audited subset: 22 solo event photos across 15 of the 20 identities.
  Hillary Clinton had only a campaign poster; Kamala Harris, Condoleezza Rice, Colin Powell and
  Al Gore had no usable solo candid image. 61 downloaded images were excluded; they are in
  `eval-candid/candid-rejected/` and listed in `eval-candid/candid/excluded.txt`. Eight identities
  have one candid image and are skipped by closed-set 1:N.
- The candid 1:N FPIR 4/22 (18.2%, Wilson CI 7.3–38.5%) is the most important result in this
  table: on 15 identities, four probes matched another identity above 0.363. Gating the gallery
  halves it to 2/22 but leaves only seven closed-set probes. The set is too small for a production
  FPIR claim; it is a clear reason to collect more candid data and revisit 1:N calibration.
- The cross-set 1:1 numbers use curated solo speech photos, not crowds or heavy occlusion. The
  LFW row is the external generalization check; the candid row is the domain-shift check.
- CFP-FP and AgeDB were not available locally. `tools/import_pairs.py` is tested with a
  normalized fixture and documented for those datasets; the rows are marked not run
  rather than silently omitted.

## Commands

```bash
# Local portrait set
face-engine eval eval-data/pairs.txt --gate --json
face-engine identify eval-data --json

# LFW (LFW_ROOT is a local copy; not in the repository)
python3 tools/import_lfw.py "$LFW_ROOT"
face-engine eval "$LFW_ROOT/pairs-face-engine.txt" --gate --json

# Generic normalized pair list (CFP-FP / AgeDB path)
python3 tools/import_pairs.py "$DATASET_ROOT" --pairs "$PAIRS" \
  --name "<name>" --version "<version>" --source "<source>" --licence "<licence>"

# Candid set (after the manual audit)
face-engine scan eval-candid/candid > /tmp/candid-scan.tsv
python3 tools/build_pairs.py /tmp/candid-scan.tsv eval-candid/candid/pairs.txt \
  --root eval-candid/candid --min-px 60 --exclude eval-candid/candid/excluded.txt
python3 tools/build_cross_pairs.py /tmp/portrait-scan.tsv /tmp/candid-scan.tsv \
  eval-candid/cross/pairs.txt --portrait-root eval-data --candid-root eval-candid/candid
face-engine eval eval-candid/cross/pairs.txt --gate --json
face-engine identify eval-candid/candid --json
face-engine identify eval-candid/candid --gate --json
face-engine identify eval-candid/candid --gate-probes --json
```
