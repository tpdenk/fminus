mod common;

use common::{assert_failure, bare};

#[test]
fn variable_failures() {
    assert_failure(bare("x"), "variable 'x' not found", &[]);
    assert_failure(bare("x := 1; x := 2;"), "variable 'x' already declared", &[]);
    assert_failure(bare("append := 1;"), "variable 'append' already declared", &[]);
    assert_failure(bare("x = 1"), "assignment to undeclared variable 'x'", &[]);
    assert_failure(bare("(a := 1; a := 2; a)"), "variable 'a' already declared", &[]);
}

#[test]
fn static_failures_happen_at_their_execution_point() {
    assert_failure(bare("+ = 1"), "cannot assign to constant '+'", &[]);
    assert_failure(
        bare("[1, (1 = 2), 3]"),
        "assignment target must be a variable",
        &[],
    );
    assert_failure(
        bare("x := 1; y := 9223372036854775808; x"),
        "number literal out of range for i64",
        &[],
    );
    assert_eq!(bare("if (false) (1 = 2) else (3)").unwrap().unwrap().number(), Some(3));
}
