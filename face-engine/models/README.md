# Models

The two ONNX files in this directory are **local-only** and are not committed. From `face-engine/`:

```bash
./tools/fetch_models.sh
```

The script pins the OpenCV Zoo commit, downloads through the Git LFS media endpoint, and verifies
each file against the SHA-256 constants in `src/integrity.rs`. Re-running is safe; a file whose
hash already matches is left alone.

| Role | File | Size | SHA-256 |
|---|---|---|---|
| Detection + 5 landmarks | `yunet.onnx` | 227 KB | `8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4` |
| Recognition (128-D) | `sface.onnx` | 37 MB | `0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79` |

## Source

Both files come from [OpenCV Zoo](https://github.com/opencv/opencv_zoo), pinned at commit
`48b10fa505aeb51fbd127fc60a5c660040e823b7`:

- `models/face_detection_yunet/face_detection_yunet_2023mar.onnx`
- `models/face_recognition_sface/face_recognition_sface_2021dec.onnx`

The repository stores them with Git LFS, so the fetch uses
`media.githubusercontent.com/media/...` rather than `raw.githubusercontent.com`, which would
return the LFS pointer file instead of the model.

Licence: Apache-2.0, as recorded in `THIRD_PARTY.md`.

## Integrity checks

At load time the engine verifies the same hashes and refuses a mismatched file. For a deliberate
experiment with a different export, set `FACE_ENGINE_SKIP_HASH=1`; reports still record the actual
checksum and mark the run as non-standard.
