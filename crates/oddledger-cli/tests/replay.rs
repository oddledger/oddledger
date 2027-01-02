//! End-to-end checks of `oddledger replay` against the repository corpus.

use std::path::PathBuf;
use std::process::Command;

fn cases_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus/cases")
}

fn replay(adapter: &str, extra: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_oddledger"))
        .arg("--cases")
        .arg(cases_dir())
        .args(["replay", "--adapter", adapter])
        .args(extra)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

#[test]
fn reference_adapter_matches_every_case() {
    let adapter = format!("{} decode --stdin", env!("CARGO_BIN_EXE_oddledger"));
    let (code, out) = replay(&adapter, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("0 differed, 0 adapter failures"), "{out}");
}

#[test]
fn naive_adapter_is_caught_on_fee_bumps() {
    let (code, out) = replay(
        env!("CARGO_BIN_EXE_oddledger-naive-adapter"),
        &["--case", "fee-bump-payment"],
    );
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("DIFF  fee-bump-payment"), "{out}");
    assert!(out.contains("transactions[0].inner_hash"), "{out}");
    assert!(out.contains("transactions[0].participants"), "{out}");
}

#[test]
fn naive_adapter_happens_to_pass_the_muxed_case() {
    // Every account the meta changes there is also named in the envelope,
    // which is why one case is never enough.
    let (code, out) = replay(
        env!("CARGO_BIN_EXE_oddledger-naive-adapter"),
        &["--case", "muxed-account-payment"],
    );
    assert_eq!(code, 0, "{out}");
}

#[test]
fn failing_adapter_exits_2() {
    let (code, out) = replay("exit 3", &["--case", "fee-bump-payment"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("FAIL  fee-bump-payment"), "{out}");
}

#[test]
fn non_json_output_is_an_adapter_failure() {
    let (code, out) = replay(
        "cat > /dev/null; echo hello",
        &["--case", "fee-bump-payment"],
    );
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("not JSON"), "{out}");
}

#[test]
fn unknown_case_exits_2() {
    let (code, _) = replay("true", &["--case", "no-such-case"]);
    assert_eq!(code, 2);
}

#[test]
fn partial_mode_accepts_an_adapter_that_fills_only_some_fields() {
    // Keep only each transaction's hash: correct, but most fields are missing.
    let adapter = format!(
        "{} decode --stdin | python3 -c \"import json,sys; d=json.load(sys.stdin); \
         d['ledgers']=[dict(l, transactions=[{{'hash': t['hash']}} for t in l['transactions']]) for l in d['ledgers']]; \
         print(json.dumps(d))\"",
        env!("CARGO_BIN_EXE_oddledger")
    );
    let (full, _) = replay(&adapter, &["--case", "fee-bump-payment"]);
    assert_eq!(
        full, 1,
        "without --partial the missing fields are differences"
    );
    let (partial, out) = replay(&adapter, &["--case", "fee-bump-payment", "--partial"]);
    assert_eq!(partial, 0, "{out}");
}

#[test]
fn stuck_adapter_times_out_and_exits_2() {
    let (code, out) = replay(
        "cat > /dev/null; sleep 30",
        &["--case", "fee-bump-payment", "--timeout", "1"],
    );
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("still running after 1 seconds"), "{out}");
}

fn replay_stderr(cases: &std::path::Path, extra: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_oddledger"))
        .arg("--cases")
        .arg(cases)
        .args(["replay", "--adapter", "false"])
        .args(extra)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

#[test]
fn replaying_only_a_planned_case_compares_nothing_and_exits_2() {
    let (code, err) = replay_stderr(&cases_dir(), &["--case", "archived-entry-restored"]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("nothing was compared"), "{err}");
}

#[test]
fn replaying_an_empty_cases_directory_exits_2() {
    let empty = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("empty-cases");
    std::fs::create_dir_all(&empty).unwrap();
    let (code, err) = replay_stderr(&empty, &[]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("nothing was compared"), "{err}");
}
