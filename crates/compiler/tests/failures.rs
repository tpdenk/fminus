mod common;

use common::{assert_failure, bare, failure};

#[test]
fn variable_failures() {
    assert_failure(bare("x"), "variable 'x' not found", &[]);
    assert_failure(
        bare("x := 1; x := 2;"),
        "variable 'x' already declared",
        &[],
    );
    assert_failure(
        bare("append := 1;"),
        "variable 'append' already declared",
        &[],
    );
    assert_failure(bare("x = 1"), "assignment to undeclared variable 'x'", &[]);
    assert_failure(
        bare("(a := 1; a := 2; a)"),
        "variable 'a' already declared",
        &[],
    );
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
    assert_eq!(
        bare("if (false) (1 = 2) else (3)")
            .unwrap()
            .unwrap()
            .number(),
        Some(3)
    );
}

#[test]
fn call_failures() {
    assert_failure(bare("x := 5; x(1)"), "expected function or lambda", &[]);
    assert_failure(
        bare("l := [1, 2, 3]; l(9)"),
        "index out of bounds: the len is 3 but the index is 9",
        &[],
    );
    assert_failure(
        bare("l := [1, 2, 3]; l(0 - 1)"),
        "index must be positive, got -1",
        &[],
    );
    assert_failure(bare("l := [1]; l('a')"), "index must be a number", &[]);
    assert_failure(
        bare("l := [1]; l(1, 2)"),
        "expected exactly one argument to list indexing",
        &[],
    );
    assert_failure(
        bare("l := [1]; l(missing, 2)"),
        "expected exactly one argument to list indexing",
        &[],
    );
    assert_failure(
        bare("l := [1]; l()"),
        "expected exactly one argument to list indexing",
        &[],
    );
}

#[test]
fn builtin_failures_carry_the_builtin_label() {
    assert_failure(bare("1 + 'a'"), "expected numbers", &["+<builtin>"]);
    assert_failure(
        bare("append([1])"),
        "expected 2 arguments, got 1",
        &["append<builtin>"],
    );
    assert_failure(
        bare("[1] each error"),
        "1",
        &["<each><builtin>", "each<builtin>"],
    );
    assert_failure(
        bare("[1] each 5"),
        "expected function or lambda",
        &["each<builtin>"],
    );
    assert_failure(
        bare("[1] each [2]"),
        "expected function or lambda",
        &["each<builtin>"],
    );
    assert_failure(bare("f := error; f('boom')"), "boom", &["f<builtin>"]);
}

#[test]
fn arithmetic_failures() {
    assert_failure(
        bare("9223372036854775807 + 1"),
        "integer overflow",
        &["+<builtin>"],
    );
    assert_failure(bare("1 / 0"), "division by zero", &["/<builtin>"]);
    assert_failure(
        bare("(0 - 9223372036854775807 - 1) / (0 - 1)"),
        "integer overflow",
        &["/<builtin>"],
    );
}

#[test]
fn dynamic_source_reaches_the_builtin() {
    let dynamic = "source needs a string literal path at the call site";
    assert_failure(
        bare("p := 'x.fm'; source(p)"),
        dynamic,
        &["source<builtin>"],
    );
    assert_failure(
        bare("load := source; load('x.fm')"),
        dynamic,
        &["load<builtin>"],
    );
    assert_failure(bare("source(1)"), dynamic, &["source<builtin>"]);
    assert_failure(bare("source('a', 'b')"), dynamic, &["source<builtin>"]);
}

#[test]
fn lambda_failures_carry_the_call_labels() {
    assert_failure(
        bare("f := \\a -> a; f(missing)"),
        "variable 'missing' not found",
        &[],
    );
    assert_failure(
        bare("bar := \\-> error('bar'); foo := \\-> bar(); x := \\-> foo(); x()"),
        "bar",
        &["error<builtin>", "bar", "foo", "x"],
    );
    assert_failure(
        bare("f := \\-> error('x'); (f)()"),
        "x",
        &["error<builtin>", "<unknown>"],
    );
    assert_failure(
        bare("f := \\v -> error('boom'); [1] each f"),
        "boom",
        &["error<builtin>", "<each>", "each<builtin>"],
    );
}

#[test]
fn missing_arguments_fail_inside_the_callee() {
    assert_failure(
        bare("f := \\a, b -> a; f(1)"),
        "expected at least 2 arguments, got 1",
        &["f"],
    );
    assert_failure(
        bare("f := \\a -> a; [1] each \\-> f()"),
        "expected at least 1 arguments, got 0",
        &["f", "<each>", "each<builtin>"],
    );
    assert_failure(
        bare("f := \\ref a -> a; g := f; g()"),
        "expected at least 1 arguments, got 0",
        &["g"],
    );
}

#[test]
fn constant_assignment_fails_in_a_library_function() {
    assert_failure(
        compiler::run(&["f := \\-> (y = 1);", "y := 0;", "f(); y"]),
        "cannot assign to constant 'y'",
        &["f"],
    );
    assert_failure(
        compiler::run(&["y = 1;", "y := 0;", "0"]),
        "cannot assign to constant 'y'",
        &[],
    );
    assert_failure(
        compiler::run(&["k := 1;", "k = 2"]),
        "cannot assign to constant 'k'",
        &[],
    );
    assert_failure(
        compiler::run(&["k := 1;", "k := 2;"]),
        "variable 'k' already declared",
        &[],
    );
}

#[test]
fn missing_include_fails_without_a_label() {
    let (message, trace) = failure(bare("source('/nonexistent/x.fm')"));
    assert!(
        message.starts_with("cannot read file '/nonexistent/x.fm': "),
        "{message}"
    );
    assert!(trace.is_empty());
    assert_eq!(
        bare("if (false) (source('/nonexistent/x.fm')) else (1)")
            .unwrap()
            .unwrap()
            .number(),
        Some(1)
    );
}

#[test]
fn a_failed_run_leaves_the_thread_usable() {
    assert_failure(
        bare("x := [1, 2, 3]; y := 'abc'; z := \\-> x; error('stop')"),
        "stop",
        &["error<builtin>"],
    );
    assert_eq!(bare("1 + 1").unwrap().unwrap().number(), Some(2));
}

#[test]
fn inline_operator_failures_come_from_the_runtime() {
    assert_failure(bare("'a' < 1"), "expected numbers", &["<<builtin>"]);
    assert_failure(
        bare("3037000500 * 3037000500"),
        "integer overflow",
        &["*<builtin>"],
    );
    assert_failure(
        bare("(0 - 9223372036854775807) - 2"),
        "integer overflow",
        &["-<builtin>"],
    );
    assert_failure(bare("x := 0; 1 / x"), "division by zero", &["/<builtin>"]);
    assert_failure(
        bare("x := 1; x + missing"),
        "variable 'missing' not found",
        &[],
    );
    assert_failure(
        bare("push := append; push(missing, 1)"),
        "variable 'missing' not found",
        &[],
    );
}

#[test]
fn known_lambda_needs_its_declaration() {
    assert_failure(
        bare("f := \\-> g(); f(); g := \\-> 1;"),
        "variable 'g' not found",
        &["f"],
    );
    assert_failure(
        bare("g := \\a, b -> a; g(1)"),
        "expected at least 2 arguments, got 1",
        &["g"],
    );
    assert_failure(
        bare("inner := \\-> error('deep'); outer := \\-> inner(); outer()"),
        "deep",
        &["error<builtin>", "inner", "outer"],
    );
}
