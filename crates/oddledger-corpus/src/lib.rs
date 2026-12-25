//! Oddledger corpus: rare but valid Stellar ledger cases, each described by a
//! `case.toml` manifest and, once captured, the ledger data itself.
//!
//! A case lives in its own directory under `corpus/cases/<id>/`:
//!
//! - `case.toml`: what the case is, which CAP introduced the pattern, and what
//!   an indexer has to get right (see [`CaseManifest`]).
//! - `ledger.xdr`: one or more base64 `LedgerCloseMeta` values, one per line.
//!   Required once the case is `captured`.
//! - `expected.json`: the normalized output an indexer should produce.
//!   Required once the case is `verified`.

mod case;
mod coverage;
pub mod normalize;
pub mod replay;
mod validate;

pub use case::{Case, CaseManifest, CaseStatus, Network, SYNTHETIC_PASSPHRASE};
pub use coverage::{coverage, CapCoverage, CapKey, Coverage};
pub use normalize::{normalize, Normalized};
pub use validate::{validate_case, Problem, Severity, DECODE_LIMITS};

use std::fs;
use std::path::{Path, PathBuf};

/// File name of a case manifest.
pub const MANIFEST_FILE: &str = "case.toml";
/// File name of a case's captured ledger data.
pub const LEDGER_FILE: &str = "ledger.xdr";
/// File name of a case's expected indexer output.
pub const EXPECTED_FILE: &str = "expected.json";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot parse {path}: {source}")]
    Manifest {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("cannot decode {path}: {source}")]
    Xdr {
        path: PathBuf,
        #[source]
        source: stellar_xdr::Error,
    },
    #[error(transparent)]
    Normalize(#[from] normalize::NormalizeError),
}

/// A loaded corpus: every case found under a `cases` directory, sorted by id.
#[derive(Debug, Clone)]
pub struct Corpus {
    pub root: PathBuf,
    pub cases: Vec<Case>,
}

impl Corpus {
    /// Load every case directory under `root` (the directory that holds one
    /// sub-directory per case). Directories without a `case.toml` are skipped.
    pub fn load(root: impl AsRef<Path>) -> Result<Self, Error> {
        let root = root.as_ref().to_path_buf();
        let entries = fs::read_dir(&root).map_err(|source| Error::Io {
            path: root.clone(),
            source,
        })?;
        let mut cases = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|source| Error::Io {
                path: root.clone(),
                source,
            })?;
            let dir = entry.path();
            if dir.is_dir() && dir.join(MANIFEST_FILE).is_file() {
                cases.push(Case::load(&dir)?);
            }
        }
        cases.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        Ok(Corpus { root, cases })
    }

    /// Validate every case, plus checks that span cases (duplicate ids).
    pub fn validate(&self) -> Vec<Problem> {
        let mut problems: Vec<Problem> = self.cases.iter().flat_map(validate_case).collect();
        for pair in self.cases.windows(2) {
            if pair[0].manifest.id == pair[1].manifest.id {
                problems.push(Problem::error(
                    &pair[1].manifest.id,
                    format!("duplicate case id, also used in {}", pair[0].dir.display()),
                ));
            }
        }
        problems
    }

    /// Find a case by id.
    pub fn case(&self, id: &str) -> Option<&Case> {
        self.cases.iter().find(|c| c.manifest.id == id)
    }

    pub fn coverage(&self) -> Coverage {
        coverage(&self.cases)
    }
}
