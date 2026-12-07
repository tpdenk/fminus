use interpreter::{run, Interpreter};

fn message(source: &str) -> String {
    run(&[source]).expect_err("program should fail").message
}

#[test]
fn units_share_globals_and_last_value_wins() {
    let value = run(&["x := 1;", "x + 1"]).unwrap().unwrap();
    assert_eq!(value.number(), Some(2));
    assert!(run(&["x := 1; x", "y := 2;"]).unwrap().is_none());
    assert!(run(&[]).unwrap().is_none());
}

#[test]
fn result_is_detached() {
    assert_eq!(
        run(&["[\\x -> x, print, 'a']"])
            .unwrap()
            .unwrap()
            .to_string(),
        "[<lambda>, <builtin>, a]"
    );
}

#[test]
fn trace_lists_innermost_call_first() {
    let error = run(&["bar := \\-> error('boom', 1); foo := \\-> bar(); foo()"]).unwrap_err();
    assert_eq!(error.message, "boom 1");
    assert_eq!(error.trace, ["error<builtin>", "bar", "foo"]);
    assert_eq!(
        error.to_string(),
        "error:\n\tboom 1\nbacktrace:\n\t#0: error<builtin>(...)\n\t#1: bar(...)\n\t#2: foo(...)"
    );
}

#[test]
fn each_and_anonymous_callees_have_fixed_labels() {
    let error = run(&["each([1], \\v -> error('x'))"]).unwrap_err();
    assert_eq!(error.trace, ["error<builtin>", "<each>", "each<builtin>"]);
    let error = run(&["(\\-> error('x'))()"]).unwrap_err();
    assert_eq!(error.trace, ["error<builtin>", "<unknown>"]);
    let error = run(&["each([1], error)"]).unwrap_err();
    assert_eq!(error.trace, ["<each><builtin>", "each<builtin>"]);
    let error = run(&["each([1], [5])"]).unwrap_err();
    assert_eq!(
        (error.message.as_str(), error.trace),
        (
            "expected function or lambda",
            vec!["each<builtin>".to_owned()]
        )
    );
}

#[test]
fn every_failure_is_an_error() {
    let cases = [
        ("x", "variable 'x' not found"),
        ("print(x)", "variable 'x' not found"),
        ("x := 1; x := 2;", "variable 'x' already declared"),
        ("x = 1", "assignment to undeclared variable 'x'"),
        ("(1) = 2", "assignment target must be a variable"),
        ("9223372036854775808", "number literal out of range for i64"),
        (
            "l := [1]; l()",
            "expected exactly one argument to list indexing",
        ),
        ("l := [1]; l('a')", "index must be a number"),
        ("l := [1]; l(0 - 1)", "index must be positive, got -1"),
        (
            "l := [1]; l(5)",
            "index out of bounds: the len is 1 but the index is 5",
        ),
        ("x := 5; x(1)", "expected function or lambda"),
        ("1 + 'a'", "expected numbers"),
        ("1 < 'a'", "expected numbers"),
        ("1 .. 'a'", "expected numbers"),
        ("append([1])", "expected 2 arguments, got 1"),
        ("append(1, 1)", "left arg must be list"),
        ("1 / 0", "division by zero"),
        ("9223372036854775807 + 1", "integer overflow"),
        (
            "(0 - 9223372036854775807 - 1) / (0 - 1)",
            "integer overflow",
        ),
        ("tail([])", "tail of empty list"),
        ("tail(1)", "arg must be list"),
        ("chars(1)", "arg must be a string"),
        ("'a' $ 1", "right arg must be string"),
        ("1 $ 'a'", "left arg must be string"),
        ("builtin(1)", "expected builtin"),
        ("each(1, print)", "left arg must be list"),
        ("read_file(1)", "arg must be string"),
        (
            "source(1)",
            "source needs a string literal path at the call site",
        ),
        ("search(1, 'a')", "left arg must be string"),
        (
            "f := \\a, b -> a; f(1)",
            "expected at least 2 arguments, got 1",
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(message(source), expected, "{source}");
    }
    assert!(
        message("read_file('/nonexistent/x')").starts_with("cannot read file '/nonexistent/x': ")
    );
    assert!(message("source('/nonexistent/x')").starts_with("cannot read file '/nonexistent/x': "));
    assert!(message("search('a', '(')").starts_with("invalid regex: "));
}

#[test]
fn interpreter_stays_usable_after_an_error() {
    let mut interpreter = Interpreter::default();
    assert!(interpreter
        .eval("f := \\-> (y := 1; error('x')); f()")
        .is_err());
    assert_eq!(
        interpreter.eval("y := 2; y").unwrap().unwrap().number(),
        Some(2)
    );
    assert!(interpreter.eval("(z := 1; error('x'))").is_err());
    assert_eq!(
        interpreter.eval("z := 3; z").unwrap().unwrap().number(),
        Some(3)
    );
}

#[test]
fn list_index_checks_argument_count_before_arguments() {
    assert_eq!(
        message("l := [1]; l(error('first'), 2)"),
        "expected exactly one argument to list indexing"
    );
}

#[test]
fn functions_are_never_equal() {
    assert_eq!(
        run(&["l := [print]; l == l"]).unwrap().unwrap().boolean(),
        Some(false)
    );
    assert_eq!(
        run(&["f := \\-> 1; f == f"]).unwrap().unwrap().boolean(),
        Some(false)
    );
}

const SOURCED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/sourced.fm");

fn with_fixture(program: &str) -> String {
    program.replace("FIXTURE", SOURCED)
}

#[test]
fn include_runs_in_the_global_scope() {
    let program = with_fixture("f := \\-> (local := 1; source('FIXTURE')); [f(), sourced]");
    assert_eq!(run(&[&program]).unwrap().unwrap().to_string(), "[42, 41]");
    let program = with_fixture("source 'FIXTURE'");
    assert_eq!(run(&[&program]).unwrap().unwrap().number(), Some(42));
}

#[test]
fn second_include_fails_inside_the_file() {
    let error = run(&[&with_fixture("source('FIXTURE'); source('FIXTURE')")]).unwrap_err();
    assert_eq!(error.message, "variable 'sourced' already declared");
    assert_eq!(error.trace, ["source<builtin>"]);
}

#[test]
fn missing_include_fails_without_a_label() {
    let error = run(&["source('/nonexistent/x')"]).unwrap_err();
    assert!(error
        .message
        .starts_with("cannot read file '/nonexistent/x': "));
    assert!(error.trace.is_empty());
}

#[test]
fn dynamic_source_fails() {
    let dynamic = "source needs a string literal path at the call site";
    let error = run(&[&with_fixture("p := 'FIXTURE'; source(p)")]).unwrap_err();
    assert_eq!(error.message, dynamic);
    assert_eq!(error.trace, ["source<builtin>"]);
    let error = run(&[&with_fixture("load := source; load('FIXTURE')")]).unwrap_err();
    assert_eq!(error.message, dynamic);
    assert_eq!(error.trace, ["load<builtin>"]);
    assert_eq!(
        run(&["builtin(source)"]).unwrap().unwrap().to_string(),
        "nil"
    );
}

#[test]
fn local_source_is_an_ordinary_call() {
    assert_eq!(
        run(&["(source := \\p -> p; source('x'))"])
            .unwrap()
            .unwrap()
            .string(),
        Some("x")
    );
}

#[test]
fn constants_reject_assignment() {
    let error = run(&["print = error('right side')"]).unwrap_err();
    assert_eq!(error.message, "cannot assign to constant 'print'");
    assert!(error.trace.is_empty());
    let error = run(&["k := 1;", "k = 2"]).unwrap_err();
    assert_eq!(error.message, "cannot assign to constant 'k'");
    assert!(error.trace.is_empty());
    let error = run(&["k := 1;", "k := 2;"]).unwrap_err();
    assert_eq!(error.message, "variable 'k' already declared");
}

#[test]
fn constant_arguments_pass_a_fresh_slot() {
    let value = run(&["k := 1;", "f := \\ref v -> (v = 2;); f(k); k"]).unwrap();
    assert_eq!(value.unwrap().number(), Some(1));
    let error = run(&["f := \\ref v -> v; f(k); k := 1;", ""]).unwrap_err();
    assert_eq!(error.message, "variable 'k' not found");
}

#[test]
fn locals_and_program_globals_stay_assignable() {
    assert_eq!(
        run(&["(print := 1; print = 2; print)"])
            .unwrap()
            .unwrap()
            .number(),
        Some(2)
    );
    let value = run(&["k := 1;", "x := 1; x = 2; x"]).unwrap();
    assert_eq!(value.unwrap().number(), Some(2));
}

#[test]
fn constants_cover_every_library_unit() {
    let error = run(&["f := \\-> (y = 1);", "y := 0;", "f(); y"]).unwrap_err();
    assert_eq!(error.message, "cannot assign to constant 'y'");
    assert_eq!(error.trace, ["f"]);
    let value = run(&[
        "set := \\ref v -> (v = 2;); g := \\-> set(h);",
        "h := 1;",
        "g(); h",
    ])
    .unwrap();
    assert_eq!(value.unwrap().number(), Some(1));
    let error = run(&["y = 1;", "y := 0;", "0"]).unwrap_err();
    assert_eq!(error.message, "cannot assign to constant 'y'");
    assert!(error.trace.is_empty());
}
