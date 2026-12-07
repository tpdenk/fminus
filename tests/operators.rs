#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(
    arithmetic,
    unary_minus_desugaring,
    equality,
    inequality,
    logical_and,
    logical_or,
    logical_not,
    range_exclusive,
    range_inclusive,
    string_concat,
    comparisons,
);

fn arithmetic(mode: Mode) {
    assert_eq!(mode.number("1 + 2"), 3, "1 + 2 should be 3");
    assert_eq!(mode.number("3 - 1"), 2, "3 - 1 should be 2");
    assert_eq!(mode.number("2 * 3"), 6, "2 * 3 should be 6");
    assert_eq!(mode.number("6 / 3"), 2, "6 / 3 should be 2");
}

fn unary_minus_desugaring(mode: Mode) {
    assert_eq!(mode.number("0 - 1"), -1, "0 - 1 should be -1");
}

fn equality(mode: Mode) {
    assert!(mode.boolean("1 == 1"), "1 == 1 should be true");
    assert!(!mode.boolean("1 == 2"), "1 == 2 should be false");
}

fn inequality(mode: Mode) {
    assert!(mode.boolean("1 != 2"), "1 != 2 should be true");
    assert!(!mode.boolean("1 != 1"), "1 != 1 should be false");
}

fn logical_and(mode: Mode) {
    assert!(mode.boolean("true && true"), "true && true should be true");
    assert!(
        !mode.boolean("true && false"),
        "true && false should be false"
    );
}

fn logical_or(mode: Mode) {
    assert!(
        mode.boolean("true || false"),
        "true || false should be true"
    );
    assert!(
        !mode.boolean("false || false"),
        "false || false should be false"
    );
}

fn logical_not(mode: Mode) {
    assert!(!mode.boolean("! true"), "! true should be false");
    assert!(mode.boolean("!(1 == 2)"), "!(1 == 2) should be true");
}

fn range_exclusive(mode: Mode) {
    assert_eq!(
        mode.eval("1 .. 5"),
        "[1, 2, 3, 4]",
        "1 .. 5 should be [1, 2, 3, 4]"
    );
}

fn range_inclusive(mode: Mode) {
    assert_eq!(
        mode.eval("1 ..= 5"),
        "[1, 2, 3, 4, 5]",
        "1 ..= 5 should be [1, 2, 3, 4, 5]"
    );
}

fn string_concat(mode: Mode) {
    assert_eq!(mode.eval("'a' $ 'b'"), "ab", "'a' $ 'b' should be ab");
}

fn comparisons(mode: Mode) {
    assert!(mode.boolean("1 < 2"), "1 < 2 should be true");
    assert!(!mode.boolean("2 < 2"), "2 < 2 should be false");
    assert!(mode.boolean("3 > 2"), "3 > 2 should be true");
    assert!(!mode.boolean("2 > 2"), "2 > 2 should be false");
    assert!(mode.boolean("2 <= 2"), "2 <= 2 should be true");
    assert!(!mode.boolean("3 <= 2"), "3 <= 2 should be false");
    assert!(mode.boolean("2 >= 2"), "2 >= 2 should be true");
    assert!(!mode.boolean("1 >= 2"), "1 >= 2 should be false");
    assert!(mode.boolean("-1 < 0"), "-1 < 0 should be true");
}
