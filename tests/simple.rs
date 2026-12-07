#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(test_number, test_string, test_bool, test_list);

fn test_number(mode: Mode) {
    let res = mode
        .run_str("1")
        .expect("expected something")
        .number()
        .expect("expected a number");
    assert_eq!(res, 1);
}

fn test_string(mode: Mode) {
    let value = mode.run_str("'hello'").expect("expected something");
    assert_eq!(value.string().expect("expected a string"), "hello");
}

fn test_bool(mode: Mode) {
    let value = mode.run_str("true").expect("expected something");
    assert!(value.boolean().expect("expected a bool"));

    let value = mode.run_str("false").expect("expected something");
    assert!(!value.boolean().expect("expected a bool"));
}

fn test_list(mode: Mode) {
    let value = mode
        .run_str("[1, '2', [false, true]]")
        .expect("expected something");
    assert_eq!(format!("{}", value), "[1, 2, [false, true]]");
}
