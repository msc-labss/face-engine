//! End-to-end check of the shipped pipeline on the sample set.
//!
//! Skips (rather than fails) when the ONNX models are absent, so `cargo test`
//! works in a fresh checkout before `models/` is populated.

use std::path::Path;
use std::process::Command;

use face_engine::eval::evaluate;
use face_engine::integrity;
use face_engine::sface::Recognizer;
use face_engine::yunet::Detector;

const YUNET: &str = "models/yunet.onnx";
const SFACE: &str = "models/sface.onnx";

#[test]
fn models_match_pinned_hashes() {
    if !Path::new(YUNET).exists() || !Path::new(SFACE).exists() {
        eprintln!("skipping: models not present");
        return;
    }
    integrity::verify(YUNET, integrity::YUNET_SHA256).expect("yunet hash");
    integrity::verify(SFACE, integrity::SFACE_SHA256).expect("sface hash");
}

#[test]
fn checksum_mismatch_is_rejected() {
    std::env::remove_var("FACE_ENGINE_SKIP_HASH");
    let err = integrity::verify(
        YUNET,
        "0000000000000000000000000000000000000000000000000000000000000000",
    );
    assert!(err.is_err(), "a wrong hash must be rejected");
}

#[test]
fn sample_set_separates_genuine_from_impostor() {
    if !Path::new(YUNET).exists() || !Path::new(SFACE).exists() {
        eprintln!("skipping: models not present");
        return;
    }
    let detector = Detector::load(YUNET).expect("detector");
    let rec = Recognizer::load(SFACE).expect("recognizer");
    let (results, report, _) = evaluate(&detector, &rec, "samples/pairs.txt").expect("evaluate");

    assert_eq!(report.genuine.len(), 3, "expected 3 genuine pairs");
    assert_eq!(report.impostor.len(), 12, "expected 12 impostor pairs");
    assert!(
        report.missed.is_empty(),
        "pairs without a face: {:?}",
        report.missed
    );

    let worst_genuine = report.genuine.iter().copied().fold(f32::INFINITY, f32::min);
    let best_impostor = report
        .impostor
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        worst_genuine > best_impostor,
        "genuine min {worst_genuine:.3} must exceed impostor max {best_impostor:.3}"
    );
    assert!(report.auc() > 0.99, "AUC {:.3}", report.auc());

    // Regression guard for the documented behaviour: same photo ⇒ 1.0.
    let same = results.iter().find(|r| r.same).expect("a genuine pair");
    assert!(same.score > 0.36, "genuine pair scored {:.3}", same.score);
}

#[test]
fn eval_json_has_stable_schema() {
    if !Path::new(YUNET).exists() || !Path::new(SFACE).exists() {
        eprintln!("skipping: models not present");
        return;
    }
    let output = Command::new(env!("CARGO_BIN_EXE_face-engine"))
        .args(["eval", "samples/pairs.txt", "--json"])
        .output()
        .expect("run eval --json");
    assert!(
        output.status.success(),
        "eval --json failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("valid JSON on stdout");

    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["protocol"], "verification");
    for key in [
        "models",
        "threshold",
        "gate",
        "verification",
        "counts",
        "elapsed_s",
        "dataset",
    ] {
        assert!(value.get(key).is_some(), "missing top-level key {key}");
    }
    assert_eq!(value["dataset"]["labelled"], true);
    assert_eq!(value["dataset"]["name"], "samples");
    assert!(value["dataset"]["source"].as_str().is_some());
    assert!(value["dataset"]["licence"].as_str().is_some());
    assert_eq!(value["models"]["detector"]["matched"], true);
    assert_eq!(value["models"]["recognizer"]["matched"], true);

    let points = value["verification"]["operating_points"]
        .as_array()
        .expect("operating points");
    assert_eq!(points.len(), 2, "default FAR points");
    assert!(points[0].get("tar").is_some());
    assert!(points[0].get("underpowered").is_some());
    assert!(value["verification"]["bins"]["face_px"].is_array());
}

#[test]
fn identify_json_has_stable_schema() {
    if !Path::new(YUNET).exists() || !Path::new(SFACE).exists() {
        eprintln!("skipping: models not present");
        return;
    }
    let root = std::env::temp_dir().join(format!("face-engine-identify-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("alice")).expect("create alice");
    std::fs::create_dir_all(root.join("bob")).expect("create bob");
    for (src, dst) in [
        ("samples/obama_a.jpg", "alice/0.jpg"),
        ("samples/obama_b.jpg", "alice/1.jpg"),
        ("samples/biden_a.jpg", "bob/0.jpg"),
        ("samples/biden_b.jpg", "bob/1.jpg"),
    ] {
        std::fs::copy(src, root.join(dst)).expect("copy fixture");
    }
    std::fs::write(
        root.join("dataset.json"),
        r#"{"name":"temp-two-identities","version":"1","source":"fixture","licence":"test-only","notes":"two identities"}"#,
    )
    .expect("write dataset metadata");

    let output = Command::new(env!("CARGO_BIN_EXE_face-engine"))
        .args(["identify", root.to_str().expect("utf-8 temp dir"), "--json"])
        .env_remove("FACE_ENGINE_THRESHOLD")
        .output()
        .expect("run identify --json");
    assert!(
        output.status.success(),
        "identify --json failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("valid JSON on stdout");

    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["protocol"], "identification");
    for key in [
        "models",
        "threshold",
        "gate",
        "identification",
        "counts",
        "elapsed_s",
        "dataset",
    ] {
        assert!(value.get(key).is_some(), "missing top-level key {key}");
    }
    assert_eq!(value["dataset"]["labelled"], true);
    assert_eq!(value["dataset"]["name"], "temp-two-identities");
    assert_eq!(value["dataset"]["source"], "fixture");
    let ungated = &value["identification"]["ungated"];
    assert_eq!(ungated["probes"], 4);
    assert_eq!(ungated["closed_probes"], 4);
    assert_eq!(ungated["rank1"]["n"], 4);
    assert_eq!(ungated["protocol"], "self_gallery");
    assert_eq!(ungated["fpir_simulated"], true);
    assert_eq!(ungated["known_probes"], 4);
    assert_eq!(ungated["unknown_probes"], 0);
    assert_eq!(ungated["threshold_source"], "default_1to1");
    assert!(ungated["operating_point"].is_object());
    assert!(ungated["sweep"].as_array().expect("sweep array").len() >= 21);
    assert_eq!(ungated["fpir"]["denominator"], 4);
    assert!(ungated["per_identity"].is_array());
    let records = ungated["probe_records"].as_array().expect("probe records");
    assert_eq!(records.len(), 4);
    for key in [
        "known",
        "dir_accepted",
        "open_false",
        "open_identity",
        "open_score",
        "iod_px",
        "blur",
        "pose_offset",
    ] {
        assert!(records[0].get(key).is_some(), "missing probe field {key}");
    }
    assert!(ungated["bins"]["detection_score"].is_array());
    assert!(value["identification"]["gated"].is_null());
    assert!(value["gate"]["excluded"].is_array());

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn eval_unlabeled_dataset_reports_fallback() {
    if !Path::new(YUNET).exists() || !Path::new(SFACE).exists() {
        eprintln!("skipping: models not present");
        return;
    }
    let root = std::env::temp_dir().join(format!("face-engine-unlabeled-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create temp root");
    let a = std::fs::canonicalize("samples/obama_a.jpg").expect("canonical a");
    let b = std::fs::canonicalize("samples/obama_b.jpg").expect("canonical b");
    let pairs = root.join("pairs.txt");
    std::fs::write(&pairs, format!("same {} {}\n", a.display(), b.display())).expect("write pairs");

    let output = Command::new(env!("CARGO_BIN_EXE_face-engine"))
        .args(["eval", pairs.to_str().expect("utf-8 pairs"), "--json"])
        .output()
        .expect("run eval --json");
    assert!(
        output.status.success(),
        "eval failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
    assert_eq!(value["dataset"]["labelled"], false);
    assert_eq!(value["dataset"]["name"], "unlabeled local pairs");
    assert!(value["dataset"]["notes"]
        .as_str()
        .expect("notes")
        .contains("dataset.json"));
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn eval_malformed_dataset_fails() {
    if !Path::new(YUNET).exists() || !Path::new(SFACE).exists() {
        eprintln!("skipping: models not present");
        return;
    }
    let root = std::env::temp_dir().join(format!("face-engine-malformed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create temp root");
    std::fs::write(root.join("dataset.json"), "{").expect("write malformed metadata");
    let pairs = root.join("pairs.txt");
    std::fs::write(&pairs, "same a.jpg b.jpg\n").expect("write pairs");

    let output = Command::new(env!("CARGO_BIN_EXE_face-engine"))
        .args(["eval", pairs.to_str().expect("utf-8 pairs"), "--json"])
        .output()
        .expect("run eval --json");
    assert!(!output.status.success(), "malformed metadata must fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("dataset.json"), "stderr: {stderr}");
    std::fs::remove_dir_all(&root).ok();
}
