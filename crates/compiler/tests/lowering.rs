mod common;

use common::{assert_values, bare};

#[test]
fn literals() {
    assert_values(&[
        ("1", "1"),
        ("'hello'", "hello"),
        ("true", "true"),
        ("[1, '2', [false, true]]", "[1, 2, [false, true]]"),
        ("[]", "[]"),
    ]);
    assert_eq!(bare("1;"), Ok(None));
    assert_eq!(bare(""), Ok(None));
    assert_eq!(compiler::run(&[]), Ok(None));
}

#[test]
fn globals() {
    assert_values(&[
        ("x := 5; x", "5"),
        ("x := 1; x = 2; x", "2"),
        ("x := 1; y := (x = 7); y", "7"),
        ("x := 'a'; x = 'b'; x", "b"),
    ]);
}

#[test]
fn blocks() {
    assert_values(&[
        ("(1; 2)", "2"),
        ("x := (1;); x", "nil"),
        ("x := 1; y := (x := 2; x); [x, y]", "[1, 2]"),
        ("(a := 'p'; (a = 'q'; b := a; [a, b]))", "[q, q]"),
    ]);
}

#[test]
fn if_takes_only_exactly_true() {
    assert_values(&[
        ("if (true) (1) else (2)", "1"),
        ("if (1) (1) else (2)", "2"),
        ("x := if (false) (1); x", "nil"),
        ("if ('s') (1) else (2)", "2"),
        ("c := false; if (c) ('a') else if (true) ('b') else ('c')", "b"),
    ]);
}
