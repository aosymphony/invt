//! THE REPORTS — a saved query's rows as CSV, written into the store and
//! announced through the notifier: `aoex estm send report --query <name>`,
//! by hand or on the schedule estm-report (the card `report`).
//!
//! | what | where |
//! |---|---|
//! | the CSV | `estm/reports/<query>/<time>.csv`, written whole; the newest `estm.report.keep` kept |
//! | the notice | event `estm.report`, severity info, through ntfr (`estm.events.enabled` off: none) |
//!
//! The rows are the listing's the query was saved for (`set query
//! --command 'list vms'`), else `list workloads`, with the query applied —
//! the same rows and columns `--output csv` of that listing gives.

use std::path::PathBuf;

use fndn_prim::call::ntfr;

use crate::store::Store;

/// The listings a report may run (the words after `aoex estm`).
pub const LISTINGS: [&str; 8] = ["list vms", "list containers", "list workloads", "list platforms", "list capacity", "list security", "list coverage", "list changes"];

/// The listing of a saved query: its own, else `list workloads`; one that is
/// not a listing is refused with the listings.
pub fn listing(saved_for: &str) -> Result<&'static str, String> {
    let w = saved_for.split_whitespace().collect::<Vec<_>>().join(" ");
    let w = w.strip_prefix("aoex estm ").unwrap_or(&w).to_string();
    if w.is_empty() {
        return Ok("list workloads");
    }
    LISTINGS.iter().find(|l| **l == w).copied().ok_or_else(|| format!("`{w}` is not a listing — one of: {}", LISTINGS.join(", ")))
}

/// How many data rows a CSV holds (its header not counted; a quoted cell
/// may hold a line break).
pub fn csv_rows(csv: &str) -> usize {
    let mut n = 0;
    let mut quoted = false;
    let mut any = false;
    for ch in csv.chars() {
        match ch {
            '"' => quoted = !quoted,
            '\n' if !quoted => {
                n += 1;
                any = false;
                continue;
            }
            _ => {}
        }
        any = true;
    }
    (n + usize::from(any)).saturating_sub(1)
}

impl Store {
    /// A query's reports.
    pub fn reports_dir(&self, query: &str) -> PathBuf {
        self.dir.join("reports").join(query)
    }

    /// Write one report whole and keep the newest `keep` of the query
    /// (0 = all); its file.
    pub fn write_report(&self, query: &str, at: &str, csv: &str, keep: usize) -> Result<PathBuf, String> {
        let dir = self.reports_dir(query);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let file = dir.join(format!("{}.csv", at.replace(':', "")));
        crate::store::write_atomic(&file, csv)?;
        if keep > 0 {
            let mut all: Vec<PathBuf> = std::fs::read_dir(&dir)
                .map_err(|e| format!("{}: {e}", dir.display()))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "csv"))
                .collect();
            all.sort();
            let over = all.len().saturating_sub(keep);
            for old in &all[..over] {
                let _ = std::fs::remove_file(old);
            }
        }
        Ok(file)
    }
}

/// The notice of a report.
pub fn notice(query: &str, listing: &str, rows: usize, file: &str, at: &str) -> ntfr::Notice {
    ntfr::Notice::new("estm.report", "info", format!("report {query}: {rows} row(s)"))
        .text(format!("aoex estm {listing} --query {query}: {rows} row(s) — {file}"))
        .label("query", query)
        .field("listing", listing)
        .field("rows", rows.to_string())
        .field("file", file)
        .field("at", at)
        .dedup(format!("estm:report:{query}:{at}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests: send report
    #[test]
    fn a_report_runs_its_querys_listing_and_counts_its_rows() {
        assert_eq!(listing("").unwrap(), "list workloads");
        assert_eq!(listing("aoex estm list  vms").unwrap(), "list vms");
        assert!(listing("set owner").unwrap_err().contains("not a listing"));
        assert_eq!(csv_rows("name,state\na,running\n\"b\nc\",off\n"), 2);
        assert_eq!(csv_rows("name,state\n"), 0);
        assert_eq!(csv_rows(""), 0);
    }

    // tests: send report
    #[test]
    fn the_newest_reports_are_kept() {
        let d = tempfile::tempdir().unwrap();
        let s = Store { estate: None, dir: d.path().join("estm"), legacy: Default::default() };
        for t in ["2026-12-01T07:00:00Z", "2026-12-02T07:00:00Z", "2026-12-03T07:00:00Z"] {
            s.write_report("svc", t, "a\n1\n", 2).unwrap();
        }
        let mut left: Vec<String> = std::fs::read_dir(s.reports_dir("svc")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["2026-12-02T070000Z.csv", "2026-12-03T070000Z.csv"]);
    }
}
