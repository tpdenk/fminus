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

#[test]
fn arithmetic_in_blocks_and_conditions() {
    assert_values(&[
        ("x := 1; y := (x := 2; x); x + y", "3"),
        (
            "n := 1; if (n == 0) ('zero') else if (n == 1) ('one') else ('many')",
            "one",
        ),
    ]);
}

#[test]
fn builtin_calls() {
    assert_values(&[
        ("1 + 2", "3"),
        ("+(1, 2)", "3"),
        ("0 - 1", "-1"),
        ("7 / 2", "3"),
        ("1 < 2", "true"),
        ("'a' == 'a'", "true"),
        ("'a' $ 'b'", "ab"),
        ("1 .. 4", "[1, 2, 3]"),
        ("p := append; p([1], 2)", "[1, 2]"),
        ("echo('a', 1, [true])", "a 1 [true]"),
        ("builtin(source)", "nil"),
    ]);
}

#[test]
fn late_read_of_builtin_arguments() {
    assert_values(&[
        ("x := 1; x + (x = 5)", "10"),
        ("(x := 1; x + (x = 5))", "10"),
    ]);
}

#[test]
fn list_indexing() {
    assert_values(&[
        ("l := [10, 20, 30]; l(2)", "30"),
        ("i := 1; l := [10, 20]; l(i)", "20"),
        ("([1, 2])(0)", "1"),
        ("(i := 0; l := ['a']; l(i))", "a"),
    ]);
}

#[test]
fn each_with_a_builtin() {
    assert_values(&[("[[1], [2]] each tail; 0", "0")]);
}
