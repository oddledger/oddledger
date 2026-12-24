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

/// Per-CAP coverage of a corpus, ordered by CAP number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Coverage {
    pub by_cap: BTreeMap<u32, (String, CapCoverage)>,
}

fn cap_number(cap: &str) -> u32 {
    cap.trim_start_matches("CAP-").parse().unwrap_or(u32::MAX)
}

pub fn coverage(cases: &[Case]) -> Coverage {
    let mut by_cap: BTreeMap<u32, (String, CapCoverage)> = BTreeMap::new();
    for case in cases {
        for cap in &case.manifest.caps {
            let n = cap_number(cap);
            let label = format!("CAP-{n}");
            let entry = by_cap.entry(n).or_insert_with(|| (label, CapCoverage::default()));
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
        let mut s = String::from("| CAP | Verified | Captured | Planned | Cases |\n| --- | ---: | ---: | ---: | --- |\n");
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
