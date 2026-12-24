use std::collections::BTreeMap;

use crate::{Case, CaseStatus};

/// Case counts for one CAP.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapCoverage {
    pub planned: usize,
    pub captured: usize,
    pub verified: usize,
    /// Ids of the cases tagged with this CAP.
    pub cases: Vec<String>,
}

impl CapCoverage {
    pub fn total(&self) -> usize {
        self.planned + self.captured + self.verified
    }
}

/// Sort key for a CAP: its number and, for a sub-CAP like `CAP-46-12`, the
/// sub-number. `CAP-0015` and `CAP-15` share a key.
pub type CapKey = (u32, u32);

/// Per-CAP coverage of a corpus, ordered by CAP number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Coverage {
    pub by_cap: BTreeMap<CapKey, (String, CapCoverage)>,
}

fn cap_key(cap: &str) -> CapKey {
    let mut parts = cap.trim_start_matches("CAP-").split('-');
    let major = parts
        .next()
        .and_then(|p| p.parse().ok())
        .unwrap_or(u32::MAX);
    let minor = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    (major, minor)
}

fn cap_label((major, minor): CapKey) -> String {
    if minor == 0 {
        format!("CAP-{major}")
    } else {
        format!("CAP-{major}-{minor:02}")
    }
}

pub fn coverage(cases: &[Case]) -> Coverage {
    let mut by_cap: BTreeMap<CapKey, (String, CapCoverage)> = BTreeMap::new();
    for case in cases {
        for cap in &case.manifest.caps {
            let key = cap_key(cap);
            let entry = by_cap
                .entry(key)
                .or_insert_with(|| (cap_label(key), CapCoverage::default()));
            match case.manifest.status {
                CaseStatus::Planned => entry.1.planned += 1,
                CaseStatus::Captured => entry.1.captured += 1,
                CaseStatus::Verified => entry.1.verified += 1,
            }
            entry.1.cases.push(case.manifest.id.clone());
        }
    }
    Coverage { by_cap }
}

impl Coverage {
    /// A Markdown table, one row per CAP.
    pub fn to_markdown(&self) -> String {
        let mut s = String::from(
            "| CAP | Verified | Captured | Planned | Cases |\n| --- | ---: | ---: | ---: | --- |\n",
        );
        for (label, c) in self.by_cap.values() {
            s.push_str(&format!(
                "| {label} | {} | {} | {} | {} |\n",
                c.verified,
                c.captured,
                c.planned,
                c.cases.join(", ")
            ));
        }
        s
    }
}
