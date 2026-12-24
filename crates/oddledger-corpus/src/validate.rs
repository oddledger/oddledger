use std::fs;

use stellar_xdr::{LedgerCloseMeta, Limits, ReadXdr};

use crate::{Case, CaseStatus, Network};

/// Decoding limits for corpus ledgers. Real ledgers sit far below these; the
/// caps exist so a malformed or hostile file fails fast instead of exhausting
/// memory or the stack, which is the same rule we ask of indexers.
pub const DECODE_LIMITS: Limits = Limits {
    depth: 500,
    len: 64 * 1024 * 1024,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Warning,
    Error,
}

/// One thing wrong with a case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub case_id: String,
    pub severity: Severity,
    pub message: String,
}

impl Problem {
    pub fn error(case_id: &str, message: impl Into<String>) -> Self {
        Problem {
            case_id: case_id.to_string(),
            severity: Severity::Error,
            message: message.into(),
        }
    }

    pub fn warning(case_id: &str, message: impl Into<String>) -> Self {
        Problem {
            case_id: case_id.to_string(),
            severity: Severity::Warning,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let level = match self.severity {
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
        write!(f, "{level}: {}: {}", self.case_id, self.message)
    }
}

fn is_kebab_case(s: &str) -> bool {
    !s.is_empty()
        && s.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// `CAP-15`, `CAP-0067`, or a sub-CAP such as `CAP-46-12`.
fn is_cap_ref(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("CAP-") else {
        return false;
    };
    let mut parts = rest.split('-');
    let digits =
        |p: &str, max: usize| (1..=max).contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit());
    let major_ok = parts.next().is_some_and(|p| digits(p, 4));
    let minor_ok = parts.next().is_none_or(|p| digits(p, 2));
    major_ok && minor_ok && parts.next().is_none()
}

/// Check one case against the rules in `docs/case-format.md`.
pub fn validate_case(case: &Case) -> Vec<Problem> {
    let m = &case.manifest;
    let id = m.id.as_str();
    let mut out = Vec::new();

    if !is_kebab_case(id) {
        out.push(Problem::error(
            id,
            "id must be kebab-case (a-z, 0-9 and single dashes)",
        ));
    }
    if case.dir_name() != Some(id) {
        out.push(Problem::error(
            id,
            format!(
                "directory name {:?} must equal the id",
                case.dir_name().unwrap_or("")
            ),
        ));
    }
    let title = m.title.trim();
    if title.is_empty() {
        out.push(Problem::error(id, "title is empty"));
    } else if title.chars().count() > 100 {
        out.push(Problem::warning(id, "title is longer than 100 characters"));
    }
    if m.caps.is_empty() {
        out.push(Problem::error(id, "caps must name at least one CAP"));
    }
    for cap in &m.caps {
        if !is_cap_ref(cap) {
            out.push(Problem::error(
                id,
                format!("{cap:?} is not a CAP reference like \"CAP-15\" or \"CAP-46-12\""),
            ));
        }
    }
    if m.min_protocol == 0 {
        out.push(Problem::error(id, "min_protocol must be 1 or more"));
    }
    if m.description.trim().is_empty() {
        out.push(Problem::error(id, "description is empty"));
    }
    if m.must.iter().all(|line| line.trim().is_empty()) {
        out.push(Problem::error(id, "must needs at least one check"));
    }

    let ledger_path = case.ledger_path();
    let has_ledger = ledger_path.is_file();
    let has_expected = case.expected_path().is_file();

    if m.status >= CaseStatus::Captured {
        if !has_ledger {
            out.push(Problem::error(
                id,
                format!("status {} needs a ledger.xdr file", m.status.as_str()),
            ));
        }
        if m.network != Network::Synthetic && m.ledgers.is_empty() {
            out.push(Problem::error(
                id,
                "a case taken from a network must list its ledger sequence numbers",
            ));
        }
    } else if has_ledger {
        out.push(Problem::warning(
            id,
            "ledger.xdr is present but status is still planned",
        ));
    }

    if has_ledger {
        match fs::read_to_string(&ledger_path) {
            Ok(text) => out.extend(check_ledger_text(id, &text)),
            Err(e) => out.push(Problem::error(id, format!("cannot read ledger.xdr: {e}"))),
        }
    }

    if m.status == CaseStatus::Verified {
        if !has_expected {
            out.push(Problem::error(
                id,
                "status verified needs an expected.json file",
            ));
        }
    } else if has_expected && m.status == CaseStatus::Planned {
        out.push(Problem::warning(
            id,
            "expected.json is present but the case has no ledger data yet",
        ));
    }
    if has_expected {
        match fs::read_to_string(case.expected_path()) {
            Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(serde_json::Value::Object(_)) => {}
                Ok(_) => out.push(Problem::error(id, "expected.json must hold a JSON object")),
                Err(e) => out.push(Problem::error(
                    id,
                    format!("expected.json is not valid JSON: {e}"),
                )),
            },
            Err(e) => out.push(Problem::error(
                id,
                format!("cannot read expected.json: {e}"),
            )),
        }
    }

    out
}

/// Every non-blank line of a `ledger.xdr` file must be one base64
/// `LedgerCloseMeta`.
pub fn check_ledger_text(id: &str, text: &str) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut count = 0;
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        count += 1;
        if let Err(e) = LedgerCloseMeta::from_xdr_base64(line, DECODE_LIMITS) {
            out.push(Problem::error(
                id,
                format!("ledger.xdr line {} is not a LedgerCloseMeta: {e}", n + 1),
            ));
        }
    }
    if count == 0 {
        out.push(Problem::error(id, "ledger.xdr holds no ledgers"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kebab_case() {
        assert!(is_kebab_case("fee-bump-basic"));
        assert!(is_kebab_case("cap67-events"));
        assert!(!is_kebab_case("Fee-bump"));
        assert!(!is_kebab_case("fee--bump"));
        assert!(!is_kebab_case("-fee"));
        assert!(!is_kebab_case(""));
    }

    #[test]
    fn cap_refs() {
        assert!(is_cap_ref("CAP-15"));
        assert!(is_cap_ref("CAP-0067"));
        assert!(is_cap_ref("CAP-46-12"));
        assert!(!is_cap_ref("CAP-46-123"));
        assert!(!is_cap_ref("CAP-46-1-2"));
        assert!(!is_cap_ref("CAP15"));
        assert!(!is_cap_ref("cap-15"));
        assert!(!is_cap_ref("CAP-12345"));
        assert!(!is_cap_ref("CAP-"));
    }

    #[test]
    fn garbage_ledger_line_is_rejected() {
        let problems = check_ledger_text("x", "bm90IHhkcg==\n");
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].severity, Severity::Error);
    }

    #[test]
    fn empty_ledger_file_is_rejected() {
        let problems = check_ledger_text("x", "\n  \n");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].message.contains("no ledgers"));
    }
}
