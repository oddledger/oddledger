use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use oddledger_corpus::{Case, DECODE_LIMITS};
use stellar_xdr::WriteXdr;

/// Write the synthetic ledgers and expected output for Oddledger cases.
#[derive(Parser)]
#[command(name = "oddledger-gen", version, about)]
struct Cli {
    /// Directory that holds one sub-directory per case.
    #[arg(long, default_value = "corpus/cases")]
    cases: PathBuf,
    /// Only build these case ids. Builds every known case when empty.
    ids: Vec<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    for (id, build) in oddledger_gen::builders() {
        if !cli.ids.is_empty() && !cli.ids.iter().any(|i| i == id) {
            continue;
        }
        let dir = cli.cases.join(id);
        let case = match Case::load(&dir) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        };
        let lines: Vec<String> = build()
            .iter()
            .map(|l| l.to_xdr_base64(DECODE_LIMITS).expect("ledger encodes"))
            .collect();
        if let Err(e) = fs::write(case.ledger_path(), lines.join("\n") + "\n") {
            eprintln!("error: cannot write {}: {e}", case.ledger_path().display());
            return ExitCode::FAILURE;
        }
        let normalized = match case.normalized() {
            Ok(n) => n,
            Err(e) => {
                eprintln!("error: {id}: {e}");
                return ExitCode::FAILURE;
            }
        };
        let json = serde_json::to_string_pretty(&normalized).expect("serializable") + "\n";
        if let Err(e) = fs::write(case.expected_path(), json) {
            eprintln!(
                "error: cannot write {}: {e}",
                case.expected_path().display()
            );
            return ExitCode::FAILURE;
        }
        println!("wrote {id}: {} ledger(s)", lines.len());
    }
    ExitCode::SUCCESS
}
