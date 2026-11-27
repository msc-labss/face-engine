# Evaluation set (local only — not redistributed)

Built by `tools/fetch_eval.py`, filtered by `face-engine scan`, and laid out by
`tools/build_pairs.py`. Every image is a Wikimedia Commons file; licences are recorded
per file in `manifest.jsonl`.

## Current set

| | |
|---|---|
| People | 20 public figures |
| Metadata | `dataset.json` (name, version, source, licence) |
| Files / images used | 58 files; 57 usable (single detectable face, ≥ 80 px) |
| Excluded from pairs | `barack_obama/0.jpg` (45 px) |
| Single-image identities | 1 (`mike_pence`), skipped by closed-set identification |
| Genuine pairs | 55 |
| Impostor pairs | 1,541 |

`dataset.json` records the dataset name, version, source and licence. `eval` and `identify`
print it; a missing file is reported as unlabeled and a malformed file is an error.

`pairs.txt` is generated, not hand-written; regenerate it after any change. The scan TSV
now has quality columns, and `build_pairs.py` reads it by header, so extra columns are
ignored:

```bash
face-engine scan eval-data > scan.tsv
python3 tools/build_pairs.py scan.tsv eval-data/pairs.txt
face-engine eval eval-data/pairs.txt
face-engine eval eval-data/pairs.txt --gate
face-engine identify eval-data
face-engine identify eval-data --gate-probes
```

## Result (2026-11-26)

```
genuine       : n=55    mean=0.8133  std=0.1721  min=0.3851  max=0.9800
impostor      : n=1541  mean=0.0735  std=0.0880  min=-0.2218 max=0.3567
AUC           : 1.0000
EER thresh    : 0.360 (0% error on this set)
TAR@FAR 0.01  : 1.0000 at threshold 0.2868 (15/1541 impostors accepted)
TAR@FAR 0.001 : 1.0000 at threshold 0.3567 (1/1541; underpowered, 1.5 expected false accepts)
```

The default threshold 0.363 sits between the worst genuine (0.385) and the best impostor
(0.357), with ~0.022 of margin on each side — close to the measured optimum (0.360). The
0.001 operating point is underpowered on this set; treat it as a direction, not a precise
FAR claim.

`face-engine eval eval-data/pairs.txt --gate` reports no exclusions because `pairs.txt`
already filtered out the 45 px image. The gate's enrollment effect is visible in `identify`
and in `gallery`/`stream`.

All 57 usable images pass the default gate. Observed on that subset: Laplacian-variance
blur 270–7,760 and pose offset 0.000–0.151, well inside the provisional defaults
(blur ≥ 50, pose ≤ 0.25). The only rejection is the 45 px Obama image. Blur and pose
thresholds still need deployment-camera calibration; the local set is too clean to set
them.

## 1:N identification (2026-11-26)

`face-engine identify eval-data` treats each subdirectory as an identity. It reports 58
probes (57 closed-set, 1 skipped because Mike Pence has one image), rank-1 57/57, rank-5
57/57, DIR 56/57 and FPIR 0/58 at the default threshold. The single DIR miss is the 45 px
Obama portrait: it ranks its identity first but its score is below 0.363, and it is the
image the quality gate rejects. `identify eval-data --gate-probes` removes it and DIR
becomes 56/56; FPIR is 0/57. The 45 px image is also why the `<64 px` quality bin has one
probe in the default run.

None of this is a production claim: 20 identities, official portraits, and FPIR 0/58 has a
95% Wilson upper bound of about 6.3%.

## Candid and cross-set (2026-11-26)

Candid and cross-set live in the sibling `../eval-candid/` root, not inside `eval-data/`, so
`identify eval-data` remains the 20-identity portrait benchmark. `../eval-candid/candid/` is
the audited candid set; `../eval-candid/cross/` is the portrait-vs-candid 1:1 set.

`../eval-candid/candid/` is an audited local-only subset of event/speech photos:

- 22 solo images across 15 of the 20 identities; 61 rejected images are in
  `../eval-candid/candid-rejected/` and listed in `../eval-candid/candid/excluded.txt`.
- 231 pairs (7 genuine / 224 impostor).
- `identify ../eval-candid/candid`: 22 probes (14 closed-set, 8 skipped), rank-1 14/14,
  DIR 14/14, FPIR 4/22 (18.2%, 95% CI 7.3–38.5%). This is the open-set warning. `--gate`
  reduces FPIR to 2/22 but leaves only seven closed probes; `--gate-probes` gives 12 probes,
  7 closed and FPIR 2/12.
- Missing candid coverage: Hillary Clinton (poster only), Kamala Harris, Condoleezza Rice,
  Colin Powell and Al Gore.

`../eval-candid/cross/` is the portrait-vs-candid 1:1 set:

- 924 pairs (61 genuine / 863 impostor) across 15 identities.
- AUC 0.977, EER 4.8%, TAR@FAR=0.01 0.885, TAR@FAR=0.001 0.853 (underpowered).
- `--gate`: 504 pairs (35 / 469), AUC 0.966, EER 4.4%, TAR 0.914 (underpowered); 420 pairs
  and 10 images excluded.

```bash
# Run these from the face-engine repository root.
face-engine scan eval-candid/candid > /tmp/candid-scan.tsv
python3 tools/build_pairs.py /tmp/candid-scan.tsv eval-candid/candid/pairs.txt \
  --root eval-candid/candid --min-px 60 --exclude eval-candid/candid/excluded.txt
python3 tools/build_cross_pairs.py /tmp/scan.tsv /tmp/candid-scan.tsv \
  eval-candid/cross/pairs.txt --portrait-root eval-data \
  --candid-root eval-candid/candid
face-engine eval eval-candid/cross/pairs.txt --gate --json
face-engine identify eval-candid/candid --json
```

LFW lives outside this directory; `../BENCHMARKS.md` records the 6,000-pair external result.

## Known weaknesses of this set

- **All subjects are public figures with official portraits**: formal attire, studio or
  event lighting, mostly frontal, mostly older, heavily skewed demographically. It is a
  convenient set, not a representative one.
- **The local FPIR 0/58 is a ceiling effect.** LFW TAR@FAR=0.01 is 0.900, and the candid
  1:N FPIR is 4/22 (18.2%). Use the matrix in `../BENCHMARKS.md`, not the local portrait
  result, for external and open-set claims.
- **Candid coverage is 15/20 identities and 22 solo images.** The set excludes crowds and
  heavy occlusion by design; it is a domain-shift check, not a general candid benchmark.
- **Two or three images per person, except one with a single image** (`mike_pence`), so
  within-person variation (age, weight, glasses, beard) is barely represented and that one
  identity cannot contribute a closed-set probe.
- **The only low-quality image is the 45 px Obama portrait.** It is excluded from `pairs.txt`
  by the 80 px filter, but `identify` includes it unless `--gate-probes` is set; that is
  intentional and is what the quality columns are for.
- **Manual audit required.** The first run contained a spouse with the same surname
  (`Karen Pence` filed under `Mike Pence`), which produced two failing genuine pairs and
  dragged the AUC to 0.984. The fetcher now requires the given name too, and any new batch
  should be re-audited before its numbers are trusted.
- **Not shipped.** These files are evaluation input only; see `../THIRD_PARTY.md`.
