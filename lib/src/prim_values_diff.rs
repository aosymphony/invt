//! THE DIFFERENTIAL TEST of the duration move (class `duration`): the copy
//! this crate carried (module `legacy`, verbatim) against the reader on
//! `fndn_prim::value::Duration`, over `fndn_prim::fixtures::duration_inputs()`.
//! They may differ only by the expected divergences of op/fndn
//! `fixtures/expected-divergences.tsv` (class duration, copy `op/invt lib settings.rs parse_duration`).

#[allow(dead_code, clippy::all)]
mod legacy {

pub(super) fn parse_duration(v: &str) -> Option<u64> {
    let v = v.trim();
    if v.is_empty() {
        return None;
    }
    if let Ok(n) = v.parse::<u64>() {
        return (n > 0).then_some(n);
    }
    let (mut total, mut num) = (0u64, String::new());
    for c in v.chars() {
        if c.is_ascii_digit() {
            num.push(c);
            continue;
        }
        let unit = match c {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            'd' => 86_400,
            _ => return None,
        };
        let n: u64 = num.parse().ok()?;
        total = total.checked_add(n.checked_mul(unit)?)?;
        num.clear();
    }
    (num.is_empty() && total > 0).then_some(total)
}
}

#[test]
fn parse_duration_old_vs_new() {
    fndn_prim::fixtures::assert_duration_divergences(
        "op/invt lib settings.rs parse_duration",
        |s| legacy::parse_duration(s),
        |s| crate::settings::parse_duration(s),
        &[("week", "w is no unit"), ("blank", "a blank inside"), ("case", "upper-case unit"), ("fraction", "a fraction is refused"), ("millis", "ms is no unit")],
    );
}
