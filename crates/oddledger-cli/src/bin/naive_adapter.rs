//! A deliberately wrong adapter, for demos and for testing the harness.
//!
//! It decodes ledgers correctly and then makes two mistakes that real
//! indexers make: it takes participants from the envelope (transaction
//! source and operation destinations) instead of the meta, so a fee-bump
//! payer goes missing, and it drops the inner hash of fee bumps.
//!
//! `oddledger replay --adapter oddledger-naive-adapter` should report both.

use std::io::Read;
use std::process::ExitCode;

use oddledger_corpus::normalize::normalize;
use oddledger_corpus::replay::PASSPHRASE_ENV;
use oddledger_corpus::DECODE_LIMITS;
use stellar_xdr::{LedgerCloseMeta, ReadXdr};

fn main() -> ExitCode {
    let Ok(passphrase) = std::env::var(PASSPHRASE_ENV) else {
        eprintln!("error: ${PASSPHRASE_ENV} is not set");
        return ExitCode::from(2);
    };
    let mut text = String::new();
    if std::io::stdin().read_to_string(&mut text).is_err() {
        return ExitCode::from(2);
    }
    let ledgers: Vec<LedgerCloseMeta> = match text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| LedgerCloseMeta::from_xdr_base64(l.trim(), DECODE_LIMITS))
        .collect()
    {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut n = match normalize(&ledgers, &passphrase) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    for ledger in &mut n.ledgers {
        for tx in &mut ledger.transactions {
            // Mistake 1: forget the inner transaction of a fee bump.
            tx.inner_hash = None;
            // Mistake 2: participants from the envelope, not the meta.
            let mut from_envelope = vec![tx.source.clone()];
            from_envelope.extend(tx.operations.iter().filter_map(|op| op.destination.clone()));
            from_envelope.sort();
            from_envelope.dedup();
            tx.participants = from_envelope;
        }
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&n).expect("serializable")
    );
    ExitCode::SUCCESS
}
