use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use oddledger_corpus::normalize::normalize;
use oddledger_corpus::replay::{diff, diff_partial, run_adapter_with_timeout};
use oddledger_corpus::{CaseStatus, Corpus, Severity, DECODE_LIMITS};
use stellar_xdr::{LedgerCloseMeta, ReadXdr};

/// Work with the Oddledger corpus of rare Stellar ledger cases.
#[derive(Parser)]
#[command(name = "oddledger", version, about)]
struct Cli {
    /// Directory that holds one sub-directory per case.
    #[arg(long, global = true, default_value = "corpus/cases")]
    cases: PathBuf,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List every case with its status and CAPs.
    List {
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// Check every case against the case format. Exits non-zero on errors.
    Validate {
        /// Treat warnings as errors.
        #[arg(long)]
        strict: bool,
    },
    /// Show how many cases cover each CAP, as a Markdown table.
    Coverage,
    /// Print the normalized JSON for a captured case: what a correct indexer records.
    Decode {
        /// The case id, such as fee-bump-payment. Leave out with --stdin.
        #[arg(required_unless_present = "stdin")]
        case: Option<String>,
        /// Read base64 LedgerCloseMeta lines from stdin instead of a case.
        /// This makes `oddledger decode --stdin` a reference adapter for replay.
        #[arg(long, conflicts_with = "case")]
        stdin: bool,
        /// Network passphrase for --stdin. Defaults to $ODDLEDGER_NETWORK_PASSPHRASE.
        #[arg(long, env = "ODDLEDGER_NETWORK_PASSPHRASE")]
        passphrase: Option<String>,
    },
    /// Run an indexer's adapter on each captured case and compare its output
    /// with expected.json. Exits 0 when everything matches, 1 on any
    /// difference, 2 when the adapter fails.
    Replay {
        /// Shell command that starts the adapter. See docs/adapters.md.
        #[arg(long)]
        adapter: String,
        /// Only replay this case.
        #[arg(long = "case")]
        case_id: Option<String>,
        /// Only compare the fields the adapter produces; fields it leaves
        /// out are not differences. For SDK runners and partial indexers.
        #[arg(long)]
        partial: bool,
        /// Seconds to wait for the adapter on each case before stopping it.
        #[arg(long, default_value_t = 120)]
        timeout: u64,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    // `decode --stdin` needs no corpus, so it works from any directory.
    if let Command::Decode {
        stdin: true,
        passphrase,
        ..
    } = &cli.command
    {
        return decode_stdin(passphrase.as_deref());
    }
    let corpus = match Corpus::load(&cli.cases) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    match cli.command {
        Command::List { json } => {
            if json {
                let rows: Vec<_> = corpus
                    .cases
                    .iter()
                    .map(|c| {
                        serde_json::json!({
                            "id": c.manifest.id,
                            "title": c.manifest.title,
                            "status": c.manifest.status.as_str(),
                            "caps": c.manifest.caps,
                            "tags": c.manifest.tags,
                        })
                    })
                    .collect();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&rows).expect("serializable")
                );
            } else {
                for c in &corpus.cases {
                    println!(
                        "{:<32} {:<9} {:<18} {}",
                        c.manifest.id,
                        c.manifest.status.as_str(),
                        c.manifest.caps.join(","),
                        c.manifest.title
                    );
                }
            }
            ExitCode::SUCCESS
        }
        Command::Validate { strict } => {
            let problems = corpus.validate();
            for p in &problems {
                eprintln!("{p}");
            }
            let errors = problems
                .iter()
                .filter(|p| p.severity == Severity::Error)
                .count();
            let warnings = problems.len() - errors;
            println!(
                "{} cases checked, {errors} errors, {warnings} warnings",
                corpus.cases.len()
            );
            if errors > 0 || (strict && warnings > 0) {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Command::Coverage => {
            print!("{}", corpus.coverage().to_markdown());
            ExitCode::SUCCESS
        }
        Command::Decode { case, .. } => decode(&corpus, &cli.cases, case),
        Command::Replay {
            adapter,
            case_id,
            partial,
            timeout,
        } => replay(
            &corpus,
            &adapter,
            case_id.as_deref(),
            partial,
            Duration::from_secs(timeout),
        ),
    }
}

fn print_json(v: &impl serde::Serialize) {
    println!("{}", serde_json::to_string_pretty(v).expect("serializable"));
}

fn decode(corpus: &Corpus, cases: &Path, case: Option<String>) -> ExitCode {
    let case = case.expect("clap requires a case without --stdin");
    let Some(c) = corpus.case(&case) else {
        eprintln!("error: no case called {case:?} in {}", cases.display());
        return ExitCode::from(2);
    };
    if !c.ledger_path().is_file() {
        eprintln!(
            "error: {case} has no ledger.xdr yet (status {})",
            c.manifest.status.as_str()
        );
        return ExitCode::from(2);
    }
    match c.normalized() {
        Ok(n) => {
            print_json(&n);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn decode_stdin(passphrase: Option<&str>) -> ExitCode {
    let Some(passphrase) = passphrase else {
        eprintln!("error: --stdin needs --passphrase or $ODDLEDGER_NETWORK_PASSPHRASE");
        return ExitCode::from(2);
    };
    let mut text = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut text) {
        eprintln!("error: cannot read stdin: {e}");
        return ExitCode::from(2);
    }
    let ledgers: Result<Vec<_>, _> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| LedgerCloseMeta::from_xdr_base64(l, DECODE_LIMITS))
        .collect();
    let ledgers = match ledgers {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: stdin holds a line that is not a LedgerCloseMeta: {e}");
            return ExitCode::FAILURE;
        }
    };
    match normalize(&ledgers, passphrase) {
        Ok(n) => {
            print_json(&n);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn replay(
    corpus: &Corpus,
    adapter: &str,
    only: Option<&str>,
    partial: bool,
    timeout: Duration,
) -> ExitCode {
    let cases: Vec<_> = corpus
        .cases
        .iter()
        .filter(|c| only.is_none_or(|id| c.manifest.id == id))
        .collect();
    if let Some(id) = only {
        if cases.is_empty() {
            eprintln!("error: no case called {id:?}");
            return ExitCode::from(2);
        }
    }
    let (mut matched, mut differed, mut failed, mut skipped) = (0, 0, 0, 0);
    for case in cases {
        let id = &case.manifest.id;
        if case.manifest.status < CaseStatus::Captured || !case.expected_path().is_file() {
            skipped += 1;
            continue;
        }
        let expected: serde_json::Value = match std::fs::read_to_string(case.expected_path())
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
        {
            Ok(v) => v,
            Err(e) => {
                println!("FAIL  {id}: cannot read expected.json: {e}");
                failed += 1;
                continue;
            }
        };
        match run_adapter_with_timeout(adapter, case, timeout) {
            Err(e) => {
                println!("FAIL  {id}: {e}");
                failed += 1;
            }
            Ok(actual) => {
                let d = if partial {
                    diff_partial(&expected, &actual)
                } else {
                    diff(&expected, &actual)
                };
                if d.is_empty() {
                    println!("ok    {id}");
                    matched += 1;
                } else {
                    println!("DIFF  {id}: {} difference(s)", d.len());
                    for one in &d {
                        println!("      {one}");
                    }
                    differed += 1;
                }
            }
        }
    }
    println!(
        "{matched} matched, {differed} differed, {failed} adapter failures, {skipped} without ledger data"
    );
    if matched + differed + failed == 0 {
        // Passing here would let a CI job go green without checking anything.
        eprintln!("error: no case had ledger data to replay, so nothing was compared");
        return ExitCode::from(2);
    }
    if failed > 0 {
        ExitCode::from(2)
    } else if differed > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
