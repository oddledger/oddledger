use std::fs;
use std::path::Path;

use oddledger_corpus::{Corpus, Severity};
use stellar_xdr::{LedgerCloseMeta, LedgerCloseMetaV2, Limits, WriteXdr};

fn write_case(root: &Path, dir: &str, manifest: &str) {
    let d = root.join(dir);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("case.toml"), manifest).unwrap();
}

fn manifest(id: &str, status: &str, network: &str, extra: &str) -> String {
    format!(
        r#"id = "{id}"
title = "A test case"
caps = ["CAP-15"]
min_protocol = 13
network = "{network}"
status = "{status}"
description = "Used by the test suite."
must = ["record something"]
{extra}
"#
    )
}

fn errors(corpus: &Corpus) -> Vec<String> {
    corpus
        .validate()
        .into_iter()
        .filter(|p| p.severity == Severity::Error)
        .map(|p| p.to_string())
        .collect()
}

#[test]
fn planned_case_is_valid() {
    let tmp = tempfile::tempdir().unwrap();
    write_case(
        tmp.path(),
        "fee-bump",
        &manifest("fee-bump", "planned", "testnet", ""),
    );
    let corpus = Corpus::load(tmp.path()).unwrap();
    assert_eq!(corpus.cases.len(), 1);
    assert!(corpus.validate().is_empty(), "{:?}", corpus.validate());
}

#[test]
fn captured_synthetic_case_with_real_xdr_is_valid() {
    let tmp = tempfile::tempdir().unwrap();
    write_case(
        tmp.path(),
        "empty-v2",
        &manifest("empty-v2", "captured", "synthetic", ""),
    );
    let meta = LedgerCloseMeta::V2(LedgerCloseMetaV2::default());
    let b64 = meta.to_xdr_base64(Limits::none()).unwrap();
    fs::write(tmp.path().join("empty-v2/ledger.xdr"), format!("{b64}\n")).unwrap();
    let corpus = Corpus::load(tmp.path()).unwrap();
    assert!(errors(&corpus).is_empty(), "{:?}", errors(&corpus));
}

#[test]
fn captured_case_needs_ledger_file_and_sequence() {
    let tmp = tempfile::tempdir().unwrap();
    write_case(
        tmp.path(),
        "no-data",
        &manifest("no-data", "captured", "testnet", ""),
    );
    let corpus = Corpus::load(tmp.path()).unwrap();
    let errs = errors(&corpus);
    assert!(
        errs.iter().any(|e| e.contains("needs a ledger.xdr")),
        "{errs:?}"
    );
    assert!(
        errs.iter().any(|e| e.contains("ledger sequence")),
        "{errs:?}"
    );
}

#[test]
fn verified_case_needs_expected_json_object() {
    let tmp = tempfile::tempdir().unwrap();
    write_case(tmp.path(), "v", &manifest("v", "verified", "synthetic", ""));
    let meta = LedgerCloseMeta::V2(LedgerCloseMetaV2::default());
    fs::write(
        tmp.path().join("v/ledger.xdr"),
        meta.to_xdr_base64(Limits::none()).unwrap(),
    )
    .unwrap();
    let corpus = Corpus::load(tmp.path()).unwrap();
    assert!(errors(&corpus).iter().any(|e| e.contains("expected.json")));

    fs::write(tmp.path().join("v/expected.json"), "[1, 2]").unwrap();
    let corpus = Corpus::load(tmp.path()).unwrap();
    assert!(errors(&corpus).iter().any(|e| e.contains("JSON object")));

    fs::write(
        tmp.path().join("v/expected.json"),
        r#"{"transactions": []}"#,
    )
    .unwrap();
    let corpus = Corpus::load(tmp.path()).unwrap();
    assert!(errors(&corpus).is_empty(), "{:?}", errors(&corpus));
}

#[test]
fn id_must_match_directory_and_caps_must_be_well_formed() {
    let tmp = tempfile::tempdir().unwrap();
    let m = manifest("other-name", "planned", "testnet", "").replace("CAP-15", "cap15");
    write_case(tmp.path(), "dir-name", &m);
    let corpus = Corpus::load(tmp.path()).unwrap();
    let errs = errors(&corpus);
    assert!(
        errs.iter().any(|e| e.contains("directory name")),
        "{errs:?}"
    );
    assert!(
        errs.iter().any(|e| e.contains("not a CAP reference")),
        "{errs:?}"
    );
}

#[test]
fn unknown_manifest_field_is_a_load_error() {
    let tmp = tempfile::tempdir().unwrap();
    write_case(
        tmp.path(),
        "x",
        &manifest("x", "planned", "testnet", "colour = \"blue\""),
    );
    assert!(Corpus::load(tmp.path()).is_err());
}

#[test]
fn coverage_groups_by_cap_number() {
    let tmp = tempfile::tempdir().unwrap();
    write_case(tmp.path(), "a", &manifest("a", "planned", "testnet", ""));
    let b = manifest("b", "planned", "testnet", "")
        .replace(r#"["CAP-15"]"#, r#"["CAP-0015", "CAP-46-12"]"#);
    write_case(tmp.path(), "b", &b);
    let cov = Corpus::load(tmp.path()).unwrap().coverage();
    assert_eq!(cov.by_cap.len(), 2);
    let (label, c15) = &cov.by_cap[&(15, 0)];
    assert_eq!(label, "CAP-15");
    assert_eq!(c15.planned, 2);
    assert_eq!(c15.cases, vec!["a", "b"]);
    assert!(cov.to_markdown().contains("| CAP-46-12 | 0 | 0 | 1 | b |"));
}

#[test]
fn repository_corpus_is_valid() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/cases");
    let corpus = Corpus::load(&root).unwrap();
    assert!(!corpus.cases.is_empty());
    let problems = corpus.validate();
    assert!(problems.is_empty(), "{problems:#?}");
}
