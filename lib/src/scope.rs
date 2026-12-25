//! THE ORGANISATION SCOPE OF THE LISTINGS — with estm.scope.listings `organisation`
//! an account sees the rows of its own organisation (usrm's organisation of
//! the account: the lab scope per organisation), the estate's accounts
//! (estm.scope.estate-accounts) every row.
//!
//! | row | visible to |
//! |---|---|
//! | class infra | the estate's accounts only |
//! | its label `organisation=<org>` | the accounts of that organisation |
//! | else its owner (a lab's, a label's, the overlay's) | the owner, and the accounts of the owner's organisation |
//! | neither | the estate's accounts only |
//!
//! The tables of the nodes (platforms, capacity, security) are the
//! estate's: an account of an organisation sees none of them. A view, not a
//! wall: who reads the store's files reads every row; the commands on a row
//! stay gated by the families' rights.

use serde_json::Value;

/// Who is looking, and how organisations are known.
pub struct Scope<'a> {
    /// off: every row
    pub on: bool,
    /// an estate account: every row
    pub estate: bool,
    pub account: String,
    /// the account's organisation (empty: an individual)
    pub organisation: String,
    /// the organisation of another account (an owner)
    pub org_of: &'a dyn Fn(&str) -> String,
}

impl Scope<'_> {
    /// Does every row show?
    pub fn all(&self) -> bool {
        !self.on || self.estate
    }

    /// May the account see this row (a listing's VM or container row)?
    pub fn sees(&self, row: &Value) -> bool {
        if self.all() {
            return true;
        }
        if row["class"] == "infra" {
            return false;
        }
        if let Some(o) = row["labels"]["organisation"].as_str().filter(|o| !o.is_empty()) {
            return !self.organisation.is_empty() && o == self.organisation;
        }
        match row["owner"].as_str().filter(|o| !o.is_empty()) {
            Some(owner) if owner == self.account => true,
            Some(owner) => !self.organisation.is_empty() && (self.org_of)(owner) == self.organisation,
            None => false,
        }
    }

    /// Keep the rows the account may see; how many were left out.
    pub fn keep(&self, rows: &mut Vec<Value>) -> usize {
        let before = rows.len();
        rows.retain(|r| self.sees(r));
        before - rows.len()
    }

    /// What a scoped listing says of itself.
    pub fn note(&self) -> Value {
        serde_json::json!({ "scoped": !self.all(), "account": self.account, "organisation": self.organisation })
    }
}

/// usrm's organisation of an account (empty: an individual, or no account plane).
pub fn usrm_org(user: &str) -> String {
    usrl_lib::Auth::new().organisation_of(user)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn orgs(a: &str) -> String {
        match a {
            "anna" | "ben" => "nokuma".into(),
            "carl" => "other".into(),
            _ => String::new(),
        }
    }

    // tests: list vms
    #[test]
    fn an_account_sees_its_organisations_rows_and_the_estate_every_row() {
        let rows = vec![
            json!({ "name": "a", "owner": "anna", "class": "lab", "labels": {} }),
            json!({ "name": "b", "owner": "carl", "class": "lab", "labels": {} }),
            json!({ "name": "c", "owner": "", "class": "service", "labels": { "organisation": "nokuma" } }),
            json!({ "name": "d", "owner": "", "class": "service", "labels": {} }),
            json!({ "name": "e", "owner": "ben", "class": "infra", "labels": {} }),
            json!({ "name": "f", "owner": "dora", "class": "lab", "labels": {} }),
        ];
        let f = |a: &str| orgs(a);
        let ben = Scope { on: true, estate: false, account: "ben".into(), organisation: "nokuma".into(), org_of: &f };
        let mut r = rows.clone();
        assert_eq!(ben.keep(&mut r), 4);
        assert_eq!(r.iter().map(|x| x["name"].as_str().unwrap()).collect::<Vec<_>>(), ["a", "c"]);
        let dora = Scope { on: true, estate: false, account: "dora".into(), organisation: String::new(), org_of: &f };
        let mut r = rows.clone();
        dora.keep(&mut r);
        assert_eq!(r.len(), 1, "an individual sees its own rows");
        let admin = Scope { on: true, estate: true, account: "aoadm".into(), organisation: String::new(), org_of: &f };
        let off = Scope { on: false, estate: false, account: "ben".into(), organisation: "nokuma".into(), org_of: &f };
        for s in [admin, off] {
            let mut r = rows.clone();
            assert_eq!(s.keep(&mut r), 0);
        }
    }
}
