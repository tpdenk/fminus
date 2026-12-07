mod common;

use common::STD;

#[test]
fn standard_library_alone_yields_no_value() {
    assert_eq!(compiler::run(&[STD]), Ok(None));
}

#[test]
fn behavior_suite_passes() {
    let result = compiler::run(&[STD, include_str!("../../../fmlib/behavior.fm")]);
    assert!(result.is_ok(), "{}", result.unwrap_err());
}

#[test]
fn selftest_suite_passes() {
    let result = compiler::run(&[STD, include_str!("../../../fmlib/selftest.fm")]);
    assert!(result.is_ok(), "{}", result.unwrap_err());
}
