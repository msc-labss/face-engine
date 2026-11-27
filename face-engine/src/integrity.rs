//! Model file integrity checks.
//!
//! The ONNX files are binary blobs downloaded from a third party; verifying their
//! hashes at load time turns "the model is corrupt/replaced" into a clear error
//! instead of a confusing tensor error or silently degraded accuracy.

use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

pub const YUNET_SHA256: &str = "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4";
pub const SFACE_SHA256: &str = "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79";

/// Compute the file's SHA-256 without comparing it to a pinned value.
///
/// Reports use this to record the actual model checksum, including runs that
/// set `FACE_ENGINE_SKIP_HASH=1` for an experimental export.
pub fn digest(path: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let digest = Sha256::digest(&bytes);
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// Returns an error when the file's SHA-256 differs from `expected`.
///
/// Set `FACE_ENGINE_SKIP_HASH=1` to bypass (e.g. when deliberately trying a
/// different model export).
pub fn verify(path: &str, expected: &str) -> Result<(), String> {
    if std::env::var("FACE_ENGINE_SKIP_HASH").is_ok() {
        return Ok(());
    }
    let actual = digest(path)?;
    if actual != expected {
        return Err(format!(
            "{path}: checksum mismatch\n  expected {expected}\n  actual   {actual}\n\
             (set FACE_ENGINE_SKIP_HASH=1 to load it anyway)"
        ));
    }
    Ok(())
}

/// True when `path` looks like a file (used by tests to skip when models are absent).
pub fn present(path: &str) -> bool {
    Path::new(path).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_of_known_content() {
        let path = std::env::temp_dir().join(format!(
            "face-engine-digest-{}.txt",
            std::process::id()
        ));
        std::fs::write(&path, b"abc").expect("write fixture");
        let actual = digest(path.to_str().expect("utf-8 path")).expect("digest");
        assert_eq!(
            actual,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        std::fs::remove_file(&path).ok();
    }
}
