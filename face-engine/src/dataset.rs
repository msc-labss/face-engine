//! Dataset metadata sidecar (`dataset.json`) and its unlabeled fallback.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatasetMeta {
    pub labelled: bool,
    pub name: String,
    pub version: String,
    pub source: String,
    pub licence: String,
    pub notes: String,
    pub root: PathBuf,
}

impl DatasetMeta {
    /// Load `<root>/dataset.json`.
    ///
    /// A missing file is the unlabeled local-pair case, not an error. A malformed
    /// file or a missing required field is an error so a broken dataset is not
    /// silently reported as anonymous.
    pub fn load(root: &Path) -> Result<Self, String> {
        let path = root.join("dataset.json");
        if !path.exists() {
            return Ok(Self::unlabeled(root.to_path_buf()));
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let required = |field: &str| -> Result<String, String> {
            value
                .get(field)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| {
                    format!(
                        "{}: missing or non-string required field `{field}`",
                        path.display()
                    )
                })
        };
        Ok(Self {
            labelled: true,
            name: required("name")?,
            version: required("version")?,
            source: required("source")?,
            licence: required("licence")?,
            notes: value
                .get("notes")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            root: root.to_path_buf(),
        })
    }

    pub fn unlabeled(root: PathBuf) -> Self {
        let label = root_label(&root);
        Self {
            labelled: false,
            name: "unlabeled local pairs".to_string(),
            version: String::new(),
            source: String::new(),
            licence: String::new(),
            notes: format!("No dataset.json at {label}"),
            root,
        }
    }

    pub fn root_label(&self) -> String {
        root_label(&self.root)
    }

    pub fn json(&self) -> Value {
        json!({
            "labelled": self.labelled,
            "name": self.name,
            "version": self.version,
            "source": self.source,
            "licence": self.licence,
            "notes": self.notes,
            "root": self.root_label(),
        })
    }
}

fn root_label(root: &Path) -> String {
    if root.as_os_str().is_empty() {
        ".".to_string()
    } else {
        root.display().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "face-engine-dataset-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create fixture directory");
        root
    }

    fn write_meta(root: &Path, body: &str) {
        std::fs::write(root.join("dataset.json"), body).expect("write dataset.json");
    }

    #[test]
    fn valid_metadata_loads() {
        let root = temp_root("valid");
        write_meta(
            &root,
            r#"{
                "name": "unit-set",
                "version": "1",
                "source": "fixture",
                "licence": "test-only",
                "notes": "two identities"
            }"#,
        );
        let meta = DatasetMeta::load(&root).expect("load");
        assert!(meta.labelled);
        assert_eq!(meta.name, "unit-set");
        assert_eq!(meta.version, "1");
        assert_eq!(meta.source, "fixture");
        assert_eq!(meta.licence, "test-only");
        assert_eq!(meta.notes, "two identities");
        let value = meta.json();
        assert_eq!(value["labelled"], true);
        assert_eq!(value["name"], "unit-set");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn missing_metadata_is_unlabeled() {
        let root = temp_root("missing");
        let meta = DatasetMeta::load(&root).expect("load");
        assert!(!meta.labelled);
        assert_eq!(meta.name, "unlabeled local pairs");
        assert!(meta.source.is_empty());
        assert!(meta.licence.is_empty());
        assert!(meta.notes.contains("dataset.json"), "{}", meta.notes);
        let value = meta.json();
        assert_eq!(value["labelled"], false);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn malformed_metadata_errors() {
        let root = temp_root("malformed");
        write_meta(&root, "{");
        let error = DatasetMeta::load(&root).expect_err("malformed metadata");
        assert!(error.contains("dataset.json"), "{error}");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn missing_required_field_errors() {
        let root = temp_root("missing-field");
        write_meta(
            &root,
            r#"{"name":"x","version":"1","source":"s"}"#,
        );
        let error = DatasetMeta::load(&root).expect_err("missing licence");
        assert!(error.contains("licence"), "{error}");
        std::fs::remove_dir_all(&root).ok();
    }
}
