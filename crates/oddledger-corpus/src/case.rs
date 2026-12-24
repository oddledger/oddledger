use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use stellar_xdr::{LedgerCloseMeta, ReadXdr};

use crate::normalize::{normalize, Normalized};
use crate::{Error, DECODE_LIMITS, EXPECTED_FILE, LEDGER_FILE, MANIFEST_FILE};

/// How far along a case is. Each step adds a file the case must carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaseStatus {
    /// Described, but no ledger data yet.
    Planned,
    /// Ledger data is in `ledger.xdr`.
    Captured,
    /// `expected.json` has been written and reviewed.
    Verified,
}

impl CaseStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            CaseStatus::Planned => "planned",
            CaseStatus::Captured => "captured",
            CaseStatus::Verified => "verified",
        }
    }
}

/// Where the ledger data comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    Pubnet,
    Testnet,
    /// A local `stellar/quickstart` network driven by a scenario script.
    Quickstart,
    /// Built in code from XDR types, for cases no live network can produce on demand.
    Synthetic,
}

impl Network {
    /// The network passphrase that transaction hashes are computed with.
    pub fn passphrase(self) -> &'static str {
        match self {
            Network::Pubnet => "Public Global Stellar Network ; September 2015",
            Network::Testnet => "Test SDF Network ; September 2015",
            Network::Quickstart => "Standalone Network ; February 2017",
            Network::Synthetic => SYNTHETIC_PASSPHRASE,
        }
    }
}

/// Passphrase for ledgers built in code. No real network uses it, so a
/// synthetic transaction can never be replayed on one.
pub const SYNTHETIC_PASSPHRASE: &str = "Oddledger Synthetic Network ; December 2026";

/// The contents of a `case.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseManifest {
    /// Kebab-case id; must match the case's directory name.
    pub id: String,
    /// One line that says what the case is.
    pub title: String,
    /// The CAPs that introduced the pattern, written like `CAP-15`.
    pub caps: Vec<String>,
    /// First protocol version the case is valid on.
    pub min_protocol: u32,
    pub network: Network,
    pub status: CaseStatus,
    /// Free-form tags for filtering, such as `soroban` or `fee-bump`.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Ledger sequence numbers the data was taken from, when it came from a network.
    #[serde(default)]
    pub ledgers: Vec<u32>,
    /// Why the case is rare and how indexers tend to get it wrong.
    pub description: String,
    /// What a correct indexer must record. Each line becomes a check.
    pub must: Vec<String>,
}

/// One case on disk.
#[derive(Debug, Clone)]
pub struct Case {
    pub dir: PathBuf,
    pub manifest: CaseManifest,
}

impl Case {
    pub fn load(dir: impl AsRef<Path>) -> Result<Self, Error> {
        let dir = dir.as_ref().to_path_buf();
        let path = dir.join(MANIFEST_FILE);
        let text = fs::read_to_string(&path).map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
        let manifest = toml::from_str(&text).map_err(|source| Error::Manifest { path, source })?;
        Ok(Case { dir, manifest })
    }

    pub fn ledger_path(&self) -> PathBuf {
        self.dir.join(LEDGER_FILE)
    }

    pub fn expected_path(&self) -> PathBuf {
        self.dir.join(EXPECTED_FILE)
    }

    /// Decode every ledger in `ledger.xdr`, with the corpus decode limits.
    pub fn ledgers(&self) -> Result<Vec<LedgerCloseMeta>, Error> {
        let path = self.ledger_path();
        let text = fs::read_to_string(&path).map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| {
                LedgerCloseMeta::from_xdr_base64(l, DECODE_LIMITS).map_err(|source| Error::Xdr {
                    path: path.clone(),
                    source,
                })
            })
            .collect()
    }

    /// Decode and normalize this case's ledgers.
    pub fn normalized(&self) -> Result<Normalized, Error> {
        let ledgers = self.ledgers()?;
        Ok(normalize(&ledgers, self.manifest.network.passphrase())?)
    }

    /// The directory name, which must equal the manifest id.
    pub fn dir_name(&self) -> Option<&str> {
        self.dir.file_name().and_then(|n| n.to_str())
    }
}
