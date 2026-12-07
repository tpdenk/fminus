mod common;

use common::{assert_failure, assert_std_values, assert_values, bare, shown};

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
        (
            "c := false; if (c) ('a') else if (true) ('b') else ('c')",
            "b",
        ),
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

#[test]
fn lambdas() {
    assert_values(&[
        ("f := \\x -> x; f(4)", "4"),
        ("f := \\-> 7; f(1, 'extra')", "7"),
        ("(\\x -> x + 1)(2)", "3"),
        ("f := \\-> g(); g := \\-> 3; f()", "3"),
        (
            "fac := \\n -> if (n == 0) (1) else (n * fac(n - 1)); fac(10)",
            "3628800",
        ),
        ("f := \\a, a -> a; f(1, 2)", "2"),
        ("f := \\x -> (x := x + 1; x); f(1)", "2"),
    ]);
}

#[test]
fn callee_is_evaluated_before_the_arguments() {
    assert_values(&[("f := \\a -> 1; g := \\a -> 2; f((f = g))", "1")]);
}

#[test]
fn closure_replaces_its_own_global() {
    assert_values(&[("f := (c := 7; \\-> (f = 0; c = c + 1; c)); f()", "8")]);
}

#[test]
fn cells_and_captures() {
    assert_values(&[
        (
            "mk := \\start -> (c := start; \\-> (c = c + 1; c)); f := mk(10); f(); f()",
            "12",
        ),
        (
            "cell := (x := 0; [\\-> x, \\v -> x = v]); g := cell(0); s := cell(1); s('hello'); g()",
            "hello",
        ),
        ("mk := \\n -> (\\x -> x + n); add := mk(10); add(7)", "17"),
        (
            "a := (v := 1; \\-> (\\-> (v = v + 1; v))); b := a(); b(); b()",
            "3",
        ),
        ("(x := 1; f := \\-> x; x = 2; f())", "2"),
    ]);
}

#[test]
fn reference_parameters() {
    assert_values(&[
        ("f := \\ref a -> (a = 9); x := 1; f(x); x", "9"),
        ("f := \\a -> (a = 9); x := 1; f(x); x", "1"),
        ("f := \\ref a -> (a = 9; a); f(1)", "9"),
        (
            "mk := \\ref v -> (\\-> v = v + 1); x := 0; inc := mk(x); inc(); inc(); x",
            "2",
        ),
        (
            "fwd := \\ref v, f -> f(v); set := \\ref v -> (v = 5); x := 1; fwd(x, set); x",
            "5",
        ),
        (
            "x := 1; bump := \\-> (x = x + 1); f := \\ref v, g -> (g(); v); f(x, bump)",
            "2",
        ),
        ("(x := 1; f := \\ref v -> (v = v + 1); f(x); f(x); x)", "3"),
    ]);
}

#[test]
fn plain_parameters_read_cells_at_call_time() {
    assert_values(&[("f := \\a, b -> a + b; y := 1; f(y, (y = 5))", "10")]);
}

#[test]
fn arguments_run_left_to_right() {
    assert_values(&[(
        "log := []; f := \\a, b -> 0; f((log = log append 1), (log = log append 2)); log",
        "[1, 2]",
    )]);
}

#[test]
fn each_calls_back_into_native_code() {
    assert_values(&[
        ("acc := 0; [1, 2, 3] each \\v -> (acc = acc + v); acc", "6"),
        ("n := 0; [1, 2] each \\-> (n = n + 1); n", "2"),
        ("[[1], [2]] each tail; 0", "0"),
        (
            "(acc := []; [1, 2, 3, 4, 5] each \\a -> (acc = acc append [a, 1, 2, 3, 4]); acc(4))",
            "[5, 1, 2, 3, 4]",
        ),
    ]);
}

#[test]
fn local_shadows_a_builtin() {
    assert_values(&[
        ("(print := 1; print = 2; print)", "2"),
        ("(source := \\p -> p; source('x'))", "x"),
    ]);
}

#[test]
fn constants_span_every_library_unit() {
    assert_eq!(
        shown(compiler::run(&[
            "set := \\ref v -> (v = 2;); g := \\-> set(h);",
            "h := 1;",
            "g(); h",
        ])),
        "1"
    );
    assert_eq!(
        shown(compiler::run(&[
            "k := 1;",
            "f := \\ref v -> (v = 2;); f(k); k"
        ])),
        "1"
    );
    assert_eq!(shown(compiler::run(&["k := 1;", "x := 1; x = 2; x"])), "2");
}

const INCLUDED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/included.fm");

fn with_fixture(program: &str) -> String {
    program.replace("FIXTURE", INCLUDED)
}

#[test]
fn include_runs_the_file_in_the_global_scope() {
    assert_eq!(shown(bare(&with_fixture("source('FIXTURE')"))), "42");
    assert_eq!(shown(bare(&with_fixture("source 'FIXTURE'"))), "42");
    assert_eq!(
        shown(bare(&with_fixture(
            "f := \\-> (local := 1; source('FIXTURE')); [f(), x_from_file]"
        ))),
        "[42, 41]"
    );
}

#[test]
fn second_include_fails_inside_the_file() {
    assert_failure(
        bare(&with_fixture("source('FIXTURE'); source('FIXTURE')")),
        "variable 'x_from_file' already declared",
        &["source<builtin>"],
    );
}

#[test]
fn with_the_standard_library() {
    assert_std_values(&[
        ("[1, 2, 3] map \\x -> x * 2", "[2, 4, 6]"),
        ("[1, 2, 3] fold \\a, b -> a + b", "6"),
        ("'-42' then atoi", "-42"),
        ("7 mod 3", "1"),
        ("l := [1, 2, 3]; l push_back 4", "[1, 2, 3, 4]"),
        ("[1, 2, 3, 4] take 2", "[1, 2]"),
    ]);
}

#[test]
fn inline_operators_match_the_runtime() {
    assert_values(&[
        ("9223372036854775807 + 0", "9223372036854775807"),
        ("(0 - 9223372036854775807 - 1) / 1", "-9223372036854775808"),
        ("3037000500 * 3037000499", "9223372033963249500"),
        ("1 == true", "false"),
        ("[1] == [1]", "true"),
        ("true == true", "true"),
        ("'a' == 'b'", "false"),
        ("f := \\-> 0; f == f", "false"),
        (
            "x := 7; y := 0 - 2; [x + y, x - y, x * y, x / y, x < y, x > y, x == y]",
            "[5, 9, -14, -3, false, true, false]",
        ),
        ("x := 7; [x / (0 - 1), (0 - x) / 2, x / x]", "[-7, -3, 1]"),
        (
            "(a := 2; b := 3; c := a; [a == c, a == b, a < b, (a = 5) > b])",
            "[true, false, true, true]",
        ),
        ("x := true; y := false; [x == y, x == x]", "[false, true]"),
        ("x := 'p'; y := 'p'; x == y", "true"),
        ("push := append; push([1], 2)", "[1, 2]"),
    ]);
}

#[test]
fn known_lambdas_are_called_directly() {
    assert_values(&[
        ("g := \\a -> a; g(1)", "1"),
        ("g := \\a, b -> [b, a]; g(1, 2, 3)", "[2, 1]"),
        (
            "even := \\n -> if (n == 0) (true) else (odd(n - 1)); odd := \\n -> if (n == 0) (false) else (even(n - 1)); even(10)",
            "true",
        ),
        ("set := \\ref v -> (v = 3); x := 1; set(x); x", "3"),
    ]);
}
