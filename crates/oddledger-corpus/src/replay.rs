//! Replay a case through an indexer's adapter and compare what it reports
//! with the case's `expected.json`.
//!
//! # Adapter protocol
//!
//! An adapter is any program that wraps an indexer. The harness:
//!
//! 1. starts it with `sh -c "<command>"`, with the environment variable
//!    `ODDLEDGER_NETWORK_PASSPHRASE` set to the case's network passphrase;
//! 2. writes the case's `ledger.xdr` to its stdin: one base64
//!    `LedgerCloseMeta` per line, then closes stdin;
//! 3. reads one JSON document from its stdout, in the normalized shape
//!    described in `docs/normalized-format.md`.
//!
//! An adapter that exits non-zero, prints something that isn't JSON, or runs
//! past its timeout is an adapter failure, which is reported apart from a
//! difference.

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::Case;

/// Environment variable that carries the network passphrase to an adapter.
pub const PASSPHRASE_ENV: &str = "ODDLEDGER_NETWORK_PASSPHRASE";

/// One place where the adapter's output and the expected output disagree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// JSON path, such as `ledgers[0].transactions[0].inner_hash`.
    pub path: String,
    /// `None` when the field is missing from the expected output.
    pub expected: Option<Value>,
    /// `None` when the adapter left the field out.
    pub actual: Option<Value>,
}

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let show = |v: &Option<Value>| match v {
            Some(v) => v.to_string(),
            None => "(missing)".to_string(),
        };
        write!(
            f,
            "{}: expected {}, got {}",
            self.path,
            show(&self.expected),
            show(&self.actual)
        )
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AdapterError {
    #[error("cannot start the adapter: {0}")]
    Spawn(std::io::Error),
    #[error("cannot write ledgers to the adapter: {0}")]
    Stdin(std::io::Error),
    #[error("the adapter exited with {status}: {stderr}")]
    Exit { status: String, stderr: String },
    #[error("the adapter's output is not JSON: {0}")]
    Json(serde_json::Error),
    #[error("cannot read the case: {0}")]
    Case(String),
    #[error("the adapter was still running after {} seconds and was stopped", .0.as_secs())]
    Timeout(Duration),
}

/// How long `oddledger replay` waits for an adapter by default.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

/// Run an adapter on a case's ledgers and return its JSON output, waiting at
/// most [`DEFAULT_TIMEOUT`].
pub fn run_adapter(command: &str, case: &Case) -> Result<Value, AdapterError> {
    run_adapter_with_timeout(command, case, DEFAULT_TIMEOUT)
}

/// Run an adapter on a case's ledgers and return its JSON output.
///
/// The ledgers are written to the adapter's stdin on a separate thread while
/// its stdout and stderr are read, so an adapter that prints before it has
/// read all its input can't deadlock the harness. An adapter still running
/// after `timeout` is killed, with every process it started.
pub fn run_adapter_with_timeout(
    command: &str,
    case: &Case,
    timeout: Duration,
) -> Result<Value, AdapterError> {
    let ledgers = std::fs::read_to_string(case.ledger_path())
        .map_err(|e| AdapterError::Case(format!("{}: {e}", case.ledger_path().display())))?;
    let mut cmd = Command::new("sh");
    cmd.arg("-c")
        .arg(command)
        .env(PASSPHRASE_ENV, case.manifest.network.passphrase())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Its own process group, so a timeout can stop everything it started.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().map_err(AdapterError::Spawn)?;

    let mut stdin = child.stdin.take().expect("stdin is piped");
    let writer = thread::spawn(move || {
        // An adapter may exit before reading everything; that shows up as a
        // non-zero exit, so a broken pipe here is not an error itself.
        match stdin.write_all(ledgers.as_bytes()) {
            Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e),
            _ => Ok(()),
        }
    });
    let stdout = read_all(child.stdout.take().expect("stdout is piped"));
    let stderr = read_all(child.stderr.take().expect("stderr is piped"));

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                kill(&mut child);
                // The reader threads end once the killed processes close
                // their pipes; there's no need to wait for them.
                return Err(AdapterError::Timeout(timeout));
            }
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(e) => {
                kill(&mut child);
                return Err(AdapterError::Spawn(e));
            }
        }
    };

    let stdout = stdout
        .join()
        .expect("reader thread")
        .map_err(AdapterError::Spawn)?;
    let stderr = stderr
        .join()
        .expect("reader thread")
        .map_err(AdapterError::Spawn)?;
    writer
        .join()
        .expect("writer thread")
        .map_err(AdapterError::Stdin)?;
    if !status.success() {
        return Err(AdapterError::Exit {
            status: status.to_string(),
            stderr: String::from_utf8_lossy(&stderr).trim().to_string(),
        });
    }
    serde_json::from_slice(&stdout).map_err(AdapterError::Json)
}

fn read_all(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<std::io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        pipe.read_to_end(&mut buf).map(|_| buf)
    })
}

fn kill(child: &mut Child) {
    #[cfg(unix)]
    {
        // The adapter runs in its own process group; stop the whole group.
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Every difference between two JSON values, in document order.
pub fn diff(expected: &Value, actual: &Value) -> Vec<Difference> {
    let mut out = Vec::new();
    walk("", Some(expected), Some(actual), false, &mut out);
    out
}

/// Like [`diff`], but a field the adapter leaves out of an object is not a
/// difference. For adapters that only produce some fields, such as an SDK
/// runner or an indexer that stores a subset. Array lengths still count.
pub fn diff_partial(expected: &Value, actual: &Value) -> Vec<Difference> {
    let mut out = Vec::new();
    walk("", Some(expected), Some(actual), true, &mut out);
    out
}

fn walk(
    path: &str,
    expected: Option<&Value>,
    actual: Option<&Value>,
    partial: bool,
    out: &mut Vec<Difference>,
) {
    match (expected, actual) {
        (Some(Value::Object(e)), Some(Value::Object(a))) => {
            for (k, ev) in e {
                if partial && !a.contains_key(k) {
                    continue;
                }
                walk(&join(path, k), Some(ev), a.get(k), partial, out);
            }
            for (k, av) in a {
                if !e.contains_key(k) {
                    walk(&join(path, k), None, Some(av), partial, out);
                }
            }
        }
        (Some(Value::Array(e)), Some(Value::Array(a))) => {
            for i in 0..e.len().max(a.len()) {
                walk(&format!("{path}[{i}]"), e.get(i), a.get(i), partial, out);
            }
        }
        (e, a) if e == a => {}
        (e, a) => out.push(Difference {
            path: if path.is_empty() {
                "(root)".into()
            } else {
                path.to_string()
            },
            expected: e.cloned(),
            actual: a.cloned(),
        }),
    }
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_string()
    } else {
        format!("{path}.{key}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A case whose ledger.xdr is `size` bytes. run_adapter doesn't decode it.
    fn case_with_ledger_text(size: usize) -> (tempfile::TempDir, Case) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("big");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("case.toml"),
            r#"id = "big"
title = "t"
caps = ["CAP-15"]
min_protocol = 13
network = "synthetic"
status = "captured"
description = "d"
must = ["m"]
"#,
        )
        .unwrap();
        std::fs::write(dir.join("ledger.xdr"), "A".repeat(size)).unwrap();
        let case = Case::load(&dir).unwrap();
        (tmp, case)
    }

    #[test]
    fn adapter_that_prints_before_reading_does_not_deadlock() {
        // 1 MB in each direction is far past any pipe buffer. Before stdin had
        // its own thread, this hung forever.
        let (_tmp, case) = case_with_ledger_text(1 << 20);
        let adapter = "python3 -c \"import sys; sys.stdout.write('[' + '1,' * 500000 + '1]'); \
                       sys.stdout.flush(); sys.stdin.read()\"";
        let v = run_adapter_with_timeout(adapter, &case, Duration::from_secs(30)).unwrap();
        assert_eq!(v.as_array().unwrap().len(), 500_001);
    }

    #[test]
    fn adapter_past_its_timeout_is_stopped() {
        let (_tmp, case) = case_with_ledger_text(10);
        let started = Instant::now();
        let err = run_adapter_with_timeout(
            "cat > /dev/null; sleep 30",
            &case,
            Duration::from_millis(300),
        )
        .unwrap_err();
        assert!(matches!(err, AdapterError::Timeout(_)), "{err}");
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the adapter was not stopped in time"
        );
    }

    #[test]
    fn equal_values_have_no_differences() {
        let v = json!({"a": [1, {"b": null}], "c": "x"});
        assert!(diff(&v, &v).is_empty());
    }

    #[test]
    fn reports_changed_missing_and_extra_fields_with_paths() {
        let expected = json!({"ledgers": [{"transactions": [{"hash": "aa", "inner_hash": "bb"}]}]});
        let actual = json!({"ledgers": [{"transactions": [{"hash": "aa", "extra": 1}]}]});
        let d = diff(&expected, &actual);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].path, "ledgers[0].transactions[0].inner_hash");
        assert_eq!(d[0].actual, None);
        assert_eq!(d[1].path, "ledgers[0].transactions[0].extra");
        assert_eq!(d[1].expected, None);
    }

    #[test]
    fn partial_ignores_fields_the_adapter_left_out() {
        let expected = json!({"txs": [{"hash": "aa", "events": [], "fee": 1}]});
        let actual = json!({"txs": [{"hash": "aa", "fee": 2}]});
        let d = diff_partial(&expected, &actual);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].path, "txs[0].fee");
        // Array lengths still count in partial mode.
        assert_eq!(
            diff_partial(&json!({"txs": [1, 2]}), &json!({"txs": [1]})).len(),
            1
        );
    }

    #[test]
    fn reports_array_length_differences() {
        let d = diff(&json!([1, 2, 3]), &json!([1, 2]));
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].path, "[2]");
        assert_eq!(d[0].to_string(), "[2]: expected 3, got (missing)");
    }
}
