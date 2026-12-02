//! The name rule at its edges.

use super::TwinName;

#[test]
fn accepts_the_rule() {
    for ok in ["a", "0", "demo", "0-twin", &format!("a{}", "b-".repeat(31))] {
        assert!(TwinName::parse(ok).is_ok(), "{ok}");
    }
}

#[test]
fn refuses_outside_it() {
    for bad in ["", "Demo", "-a", "my_twin", "a.b", "twin!", &"a".repeat(64)] {
        assert!(TwinName::parse(bad).is_err(), "{bad}");
    }
}
