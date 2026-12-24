use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use oddledger_corpus::{Corpus, Severity};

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
        /// The case id, such as fee-bump-payment.
        case: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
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
        Command::Decode { case } => {
            let Some(c) = corpus.case(&case) else {
                eprintln!("error: no case called {case:?} in {}", cli.cases.display());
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
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&n).expect("serializable")
                    );
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
