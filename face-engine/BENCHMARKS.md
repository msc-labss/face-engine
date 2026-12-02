# Face-engine benchmarks

Local-only benchmark matrix. Datasets are not redistributed; every run records its
`dataset.json` provenance. 1:1 rows use the default matching threshold 0.363 unless noted;
1:N rows state their selected threshold and source. Dates are run dates.

| Dataset / protocol | n | TAR@FAR 0.01 | TAR@FAR 0.001 | AUC | EER | rank-1 / rank-5 / DIR / FPIR | Date | Provenance |
|---|---|---|---|---|---|---|---|---|
| local-portraits 1:1 | 1,596 pairs (55 genuine / 1,541 impostor) | 1.0000 | 1.0000 (underpowered) | 1.0000 | 0.360 (0.0%) | — | 2026-11-26 | `eval-data/dataset.json`; `eval-data/pairs.txt` |
| local-portraits 1:N (simulation) | 58 probes (57 closed-set, 1 skipped) | — | — | — | — | rank-1 57/57; rank-5 57/57; DIR 56/57; FPIR 0/58 at 0.363 (default_1to1) | 2026-11-26 | `eval-data/dataset.json`; `identify eval-data`; 58 known / 0 unknown; 57 rankable; FPIR simulation |
| LFW 1:1 (ungated) | 6,000 pairs (3,000 / 3,000) | 0.9003 | 0.7783 (underpowered) | 0.9821 | 0.275 (5.23%) | — | 2026-11-26 | `LFW` dataset; `pairs-face-engine.txt` |
| LFW 1:1 (gated) | 4,449 pairs (2,290 / 2,159) | 0.9031 | 0.7812 (underpowered) | 0.9837 | 0.275 (4.97%) | — | 2026-11-26 | same, `--gate`; 1,551 pairs / 1,053 images excluded |
| LFW 1:N open-set (1,000 gallery, 0.363 baseline) | 1,500 probes (500 known / 1,000 unknown); 1,000 gallery | — | — | — | — | rank-1 373/500 (74.6%); rank-5 407/500 (81.4%); DIR 369/500 (73.8%, CI 69.8–77.5%); FPIR 642/1,000 (64.2%, CI 61.2–67.1%) at 0.363 (`default_1to1`) | 2026-12-02 | `$LFW_ROOT/splits/1n-v1/split.json`; seed `lfw-1n-v1`; protocol `lfw_open_set_1n`; LFW research-use, local-only |
| LFW 1:N open-set (1,000 gallery, 0.40 pre-registered) | same 2,500 images | — | — | — | — | rank-1 373/500; rank-5 407/500; DIR 364/500 (72.8%, CI 68.7–76.5%); FPIR 325/1,000 (32.5%, CI 29.7–35.5%) at 0.40 (`explicit`) | 2026-12-02 | same split; pre-registered threshold; 131/1,000 gallery images would fail the gate |
| LFW 1:N open-set (1,000 gallery, `--fpir 0.01`, **in-sample**) | same 2,500 images | — | — | — | — | rank-1 373/500; rank-5 407/500; DIR 220/500 (44.0%, CI 39.7–48.4%); FPIR 9/1,000 (0.9%, CI 0.47–1.70%) at 0.573 (`target_fpir`; in-sample) | 2026-12-02 | same split; threshold selected on the same unknown probes; not an independent FPIR estimate |
| portrait-vs-candid 1:1 | 924 pairs (61 genuine / 863 impostor) | 0.8852 | 0.8525 (underpowered) | 0.9771 | 0.260 (4.79%) | — | 2026-11-26 | `eval-candid/cross/dataset.json`; 15 identities |
| portrait-vs-candid 1:1 (gated) | 504 pairs (35 / 469) | 0.9143 (underpowered) | 0.9143 (underpowered) | 0.9656 | 0.320 (4.39%) | — | 2026-11-26 | same, `--gate`; 420 pairs / 10 images excluded |
| candid-vs-candid 1:1 | 231 pairs (7 genuine / 224 impostor) | 1.0000 (underpowered) | 1.0000 (underpowered) | 1.0000 | 0.380 (0.0%) | — | 2026-11-30 | `eval-candid/candid/dataset.json`; `eval-candid/candid/pairs.txt` |
| candid 1:N (default, simulation) | 22 probes (14 closed-set, 8 skipped) | — | — | — | — | rank-1 14/14; rank-5 14/14; DIR 14/14; FPIR 4/22 (18.2%) at 0.363 (default_1to1) | 2026-11-26 | `eval-candid/candid/dataset.json`; 15 identities; 22 known / 0 unknown; 14 rankable; leave-one-identity-out FPIR |
| candid 1:N (gated gallery, simulation) | 22 probes (7 closed-set, 15 skipped) | — | — | — | — | rank-1 7/7; DIR 7/7; FPIR 2/22 (9.1%) at 0.363 (default_1to1) | 2026-11-26 | same, `--gate`; 22 known / 0 unknown; 7 rankable; simulation |
| candid 1:N (gated probes, simulation) | 12 probes (7 closed-set, 5 skipped) | — | — | — | — | rank-1 7/7; DIR 7/7; FPIR 2/12 (16.7%) at 0.363 (default_1to1) | 2026-11-26 | same, `--gate-probes`; 12 known / 0 unknown; 7 rankable; simulation |
| candid 1:N (disjoint, 10 gallery / 15 probe identities) | 22 probes (14 known / 8 unknown) | — | — | — | — | rank-1 13/14; DIR 13/14 (92.9%, CI 68.5–98.7%); FPIR 0/8 (0.0%, CI 0–32.4%) at 0.326 (`target_fpir` 0.01) | 2026-11-30 | local split; gallery portraits (10 ids), probes candid (15 ids); unknown = mike_pence, mitt_romney, nancy_pelosi, pete_buttigieg, ted_cruz; underpowered |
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
- The LFW 1:N split is the gallery-size check the 15-identity candid set could not provide.
  At the 0.363 1:1 default, a 1,000-identity gallery accepts a false identity for 642/1,000
  unknown probes (64.2%). The pre-registered 0.40 point halves it to 325/1,000 (32.5%) while
  DIR falls only from 73.8% to 72.8%. Achieving 1% FPIR requires 0.573 and costs DIR
  (220/500, 44.0%). The mechanism is gallery size: a per-pair FAR that looks small in 1:1 is
  multiplied by 1,000 gallery identities. The 0.363 default is a 1:1 threshold, not a 1:N
  operating point, and the candid 18.2% is a 15-identity simulation, not a comparable FPIR.
- The `--fpir 0.01` row is **in-sample**: 0.573 was selected on the same 1,000 unknown probes
  used to report FPIR, so 0.9% is optimistic. The 0.40 row is the pre-registered independent
  check. None of the three points is underpowered (the 1% target expects 10 false accepts),
  but none is a production watchlist claim; the 1,000-identity gallery is the relevant scale.
- The LFW 1:N rows are full-pipeline numbers (YuNet detection, alignment and SFace), not the
  SFace model card's 99.6% LFW accuracy. LFW images are pre-aligned and are re-detected by the
  engine. 131/1,000 gallery images would fail the enrollment gate (100 `off_pose`, 39 `blurry`,
  1 `low_detection_score`) but remain enrolled in these ungated rows; a gated variant is a
  follow-up. Each threshold point took about 180 s on this machine (2,500 images, single
  threaded). The split manifest checksum is
  `39efde44ad9855ef9f7b06672c1b995b5d353f1b97888066a68ed9cf1225fcec` and is unchanged by the runs.
- The candid set is an audited subset: 22 solo event photos across 15 of the 20 identities.
  Hillary Clinton had only a campaign poster; Kamala Harris, Condoleezza Rice, Colin Powell and
  Al Gore had no usable solo candid image. 61 downloaded images were excluded; they are in
  `eval-candid/candid-rejected/` and listed in `eval-candid/candid/excluded.txt`. In the
  self-gallery rows eight identities have one candid image and are skipped by closed-set 1:N; the
  disjoint row evaluates them against portrait galleries instead.
- The candid-vs-candid 1:1 set is the same-domain baseline for candid 1:N: 7 genuine / 224
  impostor, EER **0.380**, highest impostor **0.3789**. Two impostor pairs sit above the 0.363
  default: `barack_obama/0` vs `marco_rubio/1` (0.3789) and `donald_trump/0` vs `joe_biden/4`
  (0.3733). Probing both directions produces the four false matches behind the 18.2% simulation
  FPIR. On the same 22 probes, 0.380 gives DIR 14/14 and FPIR 0/22; 0.405 gives DIR 12/14 and
  FPIR 0/22. The 0.38–0.40 window is a candidate on 15 identities, not a production claim:
  0/22 has a 95% upper bound near 15%.
- The local-portraits and candid 1:N rows without `--gallery` are leave-one-identity-out
  simulations: each probe is ranked against a gallery with its own identity removed, so the value
  is a confusion rate, not FPIR over truly unknown identities. The disjoint row is the first real
  open-set measurement.
- The disjoint row uses a pre-registered split: gallery = portraits of the ten identities not in
  the unknown list; probes = all 15 candid identities. The 8 unknown probes (Pence, Romney,
  Pelosi, Buttigieg, Cruz) give FPIR 0/8 (CI 0–32.4%), which is underpowered. DIR is 13/14: the
  Elizabeth Warren candid probe ranks 7 with top match Obama at 0.238. `--fpir 0.01` selected
  0.326 because every unknown probe scored below it; treat that as this split's operating point,
  not a global threshold.
- The cross-set 1:1 numbers use curated solo speech photos, not crowds or heavy occlusion. The
  LFW row is the external generalization check; the candid rows are the domain-shift check.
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
face-engine eval eval-candid/candid/pairs.txt --json
face-engine identify eval-candid/candid --json
face-engine identify eval-candid/candid --gate --json
face-engine identify eval-candid/candid --gate-probes --json

# Disjoint 1:N split (local-only; gallery portraits of ten identities, probes all 15 candid
# identities). The unknown identities are mike_pence, mitt_romney, nancy_pelosi,
# pete_buttigieg and ted_cruz.
SPLIT=/tmp/opencode/identification-split
face-engine identify "$SPLIT/probes" --gallery "$SPLIT/gallery" --fpir 0.01 --json
```
