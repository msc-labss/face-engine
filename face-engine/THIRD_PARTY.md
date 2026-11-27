# Third-party components

## Models

Both ONNX models come from the OpenCV Zoo and are licensed under the **Apache License 2.0**.

| File | Upstream | Licence |
|---|---|---|
| `models/yunet.onnx` | https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet | Apache-2.0 |
| `models/sface.onnx` | https://github.com/opencv/opencv_zoo/tree/main/models/face_recognition_sface | Apache-2.0 |

Pinned checksums (verified at load time, see `src/integrity.rs`):

```
8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4  models/yunet.onnx
0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79  models/sface.onnx
```

Apache-2.0 requires that the licence text and any NOTICE file from the upstream
distribution accompany redistribution. The models are redistributed here unmodified.
When shipping a product that includes them, include:
`https://www.apache.org/licenses/LICENSE-2.0` and the upstream NOTICE where one exists.

## Rust dependencies

| Crate | Licence |
|---|---|
| `tract-onnx` | MIT / Apache-2.0 |
| `image` | MIT / Apache-2.0 |
| `sha2` | MIT / Apache-2.0 |
| `anyhow` | MIT / Apache-2.0 |
| `serde_json` | MIT / Apache-2.0 |

No GPL or otherwise copyleft code is used.

## Sample images

`samples/` contains public-domain photographs of U.S. federal officials, downloaded from
Wikimedia Commons:

| File | Source |
|---|---|
| `obama_a.jpg`, `obama_b.jpg` | Official White House portraits of Barack Obama |
| `biden_a.jpg`, `biden_b.jpg` | Official portraits of Joe Biden (2021, 2013) |
| `trump_a.jpg`, `trump_b.jpg` | Official portraits of Donald Trump (2017, 2025) |
| `group.jpg` | Official 2011 White House family photograph |

Works of the U.S. federal government are not subject to copyright in the United States.
They are used here only as evaluation inputs; no endorsement is implied.

## Evaluation set (`eval-data/`)

A local-only dataset of Wikimedia Commons portraits, used to calibrate the matching
threshold. It is **not part of the distributed artifact**: each file's title, source URL and
licence is recorded in `eval-data/manifest.jsonl`, and `eval-data/README.md` documents how
the set is built and why it is not representative. Delete the directory if you do not need
to reproduce the measurements.
