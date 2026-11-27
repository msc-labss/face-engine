#!/usr/bin/env bash
# Fetch the two Apache-2.0 ONNX models from OpenCV Zoo.
#
# The binaries are local-only and are not committed. URLs are pinned to an
# opencv_zoo commit and every download is checked against the SHA-256 values
# in src/integrity.rs, so a changed upstream file fails loudly instead of
# silently degrading accuracy. Re-running is safe: a file whose hash already
# matches is left alone.
set -euo pipefail

# opencv_zoo commit used for both models. Bump deliberately after re-running
# the benchmark suite.
ZOO_COMMIT="48b10fa505aeb51fbd127fc60a5c660040e823b7"
BASE_URL="https://media.githubusercontent.com/media/opencv/opencv_zoo/${ZOO_COMMIT}"

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
engine_dir="$(cd "${script_dir}/.." && pwd)"
integrity_file="${engine_dir}/src/integrity.rs"
models_dir="${engine_dir}/models"

command -v curl >/dev/null 2>&1 || {
    echo "error: curl is required to fetch the models" >&2
    exit 1
}
command -v sha256sum >/dev/null 2>&1 || {
    echo "error: sha256sum is required to verify the models" >&2
    exit 1
}

# Read the pinned hash from the Rust source so there is one source of truth.
expected_hash() {
    local constant="$1"
    local hash
    hash="$(sed -n "s/.*${constant}: &str = \"\([0-9a-f]\{64\}\)\".*/\1/p" "${integrity_file}")"
    if [ -z "${hash}" ]; then
        echo "error: could not read ${constant} from ${integrity_file}" >&2
        exit 1
    fi
    printf '%s' "${hash}"
}

fetch() {
    local name="$1"
    local url="$2"
    local constant="$3"
    local dest="${models_dir}/${name}"
    local expected actual tmp

    expected="$(expected_hash "${constant}")"

    if [ -f "${dest}" ]; then
        actual="$(sha256sum "${dest}" | cut -d' ' -f1)"
        if [ "${actual}" = "${expected}" ]; then
            echo "ok: ${name} already present (${expected})"
            return 0
        fi
        echo "warn: ${name} has the wrong hash; re-downloading" >&2
    fi

    mkdir -p "${models_dir}"
    tmp="$(mktemp "${models_dir}/.${name}.XXXXXX")"

    echo "fetching ${name} ..."
    if ! curl -fL --retry 3 --retry-delay 2 -o "${tmp}" "${url}"; then
        rm -f "${tmp}"
        echo "error: download failed: ${url}" >&2
        exit 1
    fi

    actual="$(sha256sum "${tmp}" | cut -d' ' -f1)"
    if [ "${actual}" != "${expected}" ]; then
        rm -f "${tmp}"
        echo "error: ${name} checksum mismatch" >&2
        echo "  expected ${expected}" >&2
        echo "  actual   ${actual}" >&2
        exit 1
    fi

    mv "${tmp}" "${dest}"
    echo "ok: ${name} (${expected})"
}

fetch "yunet.onnx" \
    "${BASE_URL}/models/face_detection_yunet/face_detection_yunet_2023mar.onnx" \
    YUNET_SHA256
fetch "sface.onnx" \
    "${BASE_URL}/models/face_recognition_sface/face_recognition_sface_2021dec.onnx" \
    SFACE_SHA256
