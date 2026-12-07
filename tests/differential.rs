mod common;

use common::{Mode, Outcome};
use Expected::{Failure, NoValue, Value};

#[derive(Debug)]
enum Expected {
    Value(&'static str),
    NoValue,
    Failure(&'static str),
}

impl Expected {
    fn matches(&self, outcome: &Outcome) -> bool {
        match (self, outcome) {
            (Value(text), Ok(Some(rendered))) => rendered == text,
            (NoValue, Ok(None)) => true,
            (Failure(fragment), Err(message)) => message.contains(fragment),
            _ => false,
        }
    }
}

fn assert_modes_agree(cases: &[(&str, Expected)]) {
    let mismatches: Vec<String> = cases
        .iter()
        .filter_map(|(program, expected)| {
            let interpreted = Mode::Interpreted.outcome(program);
            let compiled = Mode::Compiled.outcome(program);
            (interpreted != compiled || !expected.matches(&interpreted)).then(|| {
                format!(
                    "program: {program}\n  expected: {expected:?}\n  interpreted: {interpreted:?}\n  compiled: {compiled:?}"
                )
            })
        })
        .collect();
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n\n"));
}

#[test]
fn argument_passing() {
    assert_modes_agree(&[
        (
            r"inc := \ref v -> (v = v + 1;); x := 1; inc(x); x",
            Value("2"),
        ),
        (
            r"inc := \ref v -> (v = v + 1; v); x := 1; [inc(x + 0), x]",
            Value("[2, 1]"),
        ),
        (
            r"set := \v -> (v = 9; v); x := 1; [set(x), x]",
            Value("[9, 1]"),
        ),
        (
            r"inc := \ref v -> (v = v + 10;); f := \-> (y := 1; inc(y); y); f()",
            Value("11"),
        ),
        (
            r"x := 1; inc := \ref v -> (v = v + 1;); f := \-> inc(x); f(); f(); x",
            Value("3"),
        ),
        (r"f := \a, b -> a; x := 1; f(x, (x = 5))", Value("5")),
        (r"f := \ref a, b -> a; x := 1; f(x, (x = 5))", Value("5")),
        (r"x := 1; x + (x = 5)", Value("10")),
        (
            r"bump := \ref a, b -> (a = a + 1; b); x := 1; bump(x, x)",
            Value("2"),
        ),
        (
            r"inner := \ref b -> (b = 7;); outer := \ref a -> inner(a); x := 1; outer(x); x",
            Value("7"),
        ),
        (
            r"inner := \ref b -> (b = 7;); outer := \a -> (inner(a); a); x := 1; [outer(x), x]",
            Value("[7, 1]"),
        ),
        (
            r"mk := \ref v -> (\-> (v = v + 1; v)); x := 1; f := mk(x); f(); f(); x",
            Value("3"),
        ),
        (
            r"mk := \v -> (\-> (v = v + 1; v)); x := 1; f := mk(x); f(); [f(), x]",
            Value("[3, 1]"),
        ),
        (
            r"x := 1; add := \ref l, r -> (l = l + r;); x add 2; x",
            Value("3"),
        ),
        (
            r"l := [1, 2]; grow := \ref v -> (v = v append 3;); grow(l); l",
            Value("[1, 2, 3]"),
        ),
        (
            r"x := 1; inc := \ref v -> (v = v + 1;); [x] each inc; x",
            Value("1"),
        ),
    ]);
}

#[test]
fn evaluation_order() {
    assert_modes_agree(&[
        (
            r"log := []; t := \x -> (log = log append x; x); [t(1), t(2), t(3)]; log",
            Value("[1, 2, 3]"),
        ),
        (
            r"log := []; t := \x -> (log = log append x; x); pick := \a, b -> a; (t(pick))(t(1), t(2)); log",
            Value("[<lambda>, 1, 2]"),
        ),
        (
            r"log := []; t := \x -> (log = log append x; x); t(1) + t(2) * t(3); log",
            Value("[1, 2, 3]"),
        ),
        (
            r"log := []; t := \x -> (log = log append x; x); f := \-> 0; f(t(1), t(2)); log",
            Value("[1, 2]"),
        ),
        (
            r"log := []; t := \x -> (log = log append x; x); if (t(false)) (1) else if (t(true)) (2) else if (t(true)) (3); log",
            Value("[false, true]"),
        ),
        (
            r"log := []; t := \x -> (log = log append x; x); x := 0; x = (t(1); t(2)); [x, log]",
            Value("[2, [1, 2]]"),
        ),
    ]);
}

#[test]
fn scoping() {
    assert_modes_agree(&[
        (
            r"x := 1; f := \-> (x := x + 1; x); [f(), x]",
            Value("[2, 1]"),
        ),
        (
            r"x := 1; x := 2;",
            Failure("error:\n\tvariable 'x' already declared\nbacktrace:\n"),
        ),
        (
            r"(a := 1; a := 2; a)",
            Failure("error:\n\tvariable 'a' already declared\nbacktrace:\n"),
        ),
        (r"f := \-> (x := 1; x := 2; x); 0", Value("0")),
        (
            r"y = 1",
            Failure("error:\n\tassignment to undeclared variable 'y'\nbacktrace:\n"),
        ),
        (r"(y := 1; y = y + 1)", Value("2")),
        (r"x := 1; y := (x := 2; x); [x, y]", Value("[1, 2]")),
        (r"f := \x -> (x := x + 1; x); f(1)", Value("2")),
        (r"x := 1; if (true) (x := 2;); x", Value("1")),
        (r"x := 1; if (true) (x = 2;); x", Value("2")),
        (
            r"y := 1; f := \-> (g := \-> y; y := 5; g()); f()",
            Value("1"),
        ),
        (
            r"f := \-> (g := \-> y; y := 5; g()); f()",
            Failure("error:\n\tvariable 'y' not found\nbacktrace:\n\t#0: g(...)\n\t#1: f(...)"),
        ),
        (
            r"f := \-> (a := 1; g := \-> (h := \-> (a = a + 1; a); h()); g(); g(); a); f()",
            Value("3"),
        ),
        (
            r"f := \-> (loop := \n -> if (n == 0) (0) else (loop(n - 1)); loop(2)); f()",
            Failure(
                "error:\n\tvariable 'loop' not found\nbacktrace:\n\t#0: loop(...)\n\t#1: f(...)",
            ),
        ),
        (r"add := \a -> \b -> a + b; (add(2))(3)", Value("5")),
        (
            r"mk := \-> (c := 0; \-> (c = c + 1; c)); a := mk(); b := mk(); a(); a(); [a(), b()]",
            Value("[3, 1]"),
        ),
        (
            r"f := \-> (v := 1; g := \-> v; v = 2; g()); f()",
            Value("2"),
        ),
        (
            r"f := \x -> (g := \-> x; x := 5; [g(), x]); f(1)",
            Value("[1, 5]"),
        ),
        (r"x := 1; f := \-> x; (x := 2; f())", Value("1")),
    ]);
}

#[test]
fn globals() {
    assert_modes_agree(&[
        (r"f := \-> g(); g := \-> 1; f()", Value("1")),
        (r"g := \-> 1; f := \-> g(); g = \-> 2; f()", Value("2")),
        (r"f := \-> missing; 1", Value("1")),
        (
            r"f := \-> missing; f()",
            Failure("error:\n\tvariable 'missing' not found\nbacktrace:\n\t#0: f(...)"),
        ),
        (r"f := \-> (late = 3;); late := 1; f(); late", Value("3")),
        (
            r"len := 1;",
            Failure("error:\n\tvariable 'len' already declared\nbacktrace:\n"),
        ),
    ]);
}

#[test]
fn arity() {
    assert_modes_agree(&[
        (r"f := \a -> a; f(1, 2, 3)", Value("1")),
        (
            r"a := 'global'; f := \a -> a; f()",
            Failure("error:\n\texpected at least 1 arguments, got 0\nbacktrace:\n\t#0: f(...)"),
        ),
        (
            r"f := \p -> p; f()",
            Failure("error:\n\texpected at least 1 arguments, got 0\nbacktrace:\n\t#0: f(...)"),
        ),
        (
            r"f := \p -> (p = 1; p); f()",
            Failure("error:\n\texpected at least 1 arguments, got 0\nbacktrace:\n\t#0: f(...)"),
        ),
        (
            r"b := 'global b'; f := \a, b -> b; f(1)",
            Failure("error:\n\texpected at least 2 arguments, got 1\nbacktrace:\n\t#0: f(...)"),
        ),
        (
            r"append([1])",
            Failure(
                "error:\n\texpected 2 arguments, got 1\nbacktrace:\n\t#0: append<builtin>(...)",
            ),
        ),
    ]);
}

#[test]
fn indexing() {
    assert_modes_agree(&[
        (
            r"l := [10, 20, 30]; i := 1; [l(0), l(i), l(2)]",
            Value("[10, 20, 30]"),
        ),
        (r"l := [[1, 2], [3]]; (l(0))(1)", Value("2")),
        (
            r"l := [10, 20, 30]; l(3)",
            Failure("error:\n\tindex out of bounds: the len is 3 but the index is 3\nbacktrace:\n"),
        ),
        (
            r"l := [10, 20, 30]; l(-1)",
            Failure("error:\n\tindex must be positive, got -1\nbacktrace:\n"),
        ),
        (
            r"l := [10, 20, 30]; l('a')",
            Failure("error:\n\tindex must be a number\nbacktrace:\n"),
        ),
        (
            r"l := [10, 20, 30]; l()",
            Failure("error:\n\texpected exactly one argument to list indexing\nbacktrace:\n"),
        ),
        (
            r"l := [10, 20, 30]; l(0, 1)",
            Failure("error:\n\texpected exactly one argument to list indexing\nbacktrace:\n"),
        ),
    ]);
}

#[test]
fn conditions() {
    assert_modes_agree(&[
        (r"if (1) ('yes') else ('no')", Value("no")),
        (r"if ('true') (1) else (2)", Value("2")),
        (r"if (0) (1)", Value("nil")),
        (r"x := if (false) (1); [x, x == x]", Value("[nil, true]")),
        (r"if (true) (1;)", Value("nil")),
    ]);
}

#[test]
fn top_level() {
    assert_modes_agree(&[
        (r"x := 1;", NoValue),
        (r"", NoValue),
        (r"1;", NoValue),
        (r"(1;)", Value("nil")),
        (r"f := \-> (1;); f()", Value("nil")),
        (r"[1, 2] each \v -> v", Value("nil")),
    ]);
}

#[test]
fn values() {
    assert_modes_agree(&[
        (r"f := \-> 1; f == f", Value("false")),
        (r"print == print", Value("false")),
        (r"[1, [2, 'a']] == [1, [2, 'a']]", Value("true")),
        (r"1 == '1'", Value("false")),
        (
            r"[print, \-> 1, 'a', true]",
            Value("[<builtin>, <lambda>, a, true]"),
        ),
        (r"apply := \f, a, b -> f(a, b); apply(+, 1, 2)", Value("3")),
        (r"p := append; p([1], 2)", Value("[1, 2]")),
        (r"'it\'s'", Value("it's")),
        (r"7 / (0 - 2)", Value("-3")),
        (r"(0 - 7) mod 3", Value("-1")),
    ]);
}

#[test]
fn failures() {
    assert_modes_agree(&[
        (
            r"x := 5; x(1)",
            Failure("error:\n\texpected function or lambda\nbacktrace:\n"),
        ),
        (
            r"bar := \-> error('boom', 1); foo := \-> bar(); foo()",
            Failure("error:\n\tboom 1\nbacktrace:\n\t#0: error<builtin>(...)\n\t#1: bar(...)\n\t#2: foo(...)"),
        ),
        (
            r"[1] each \v -> error('in each', v)",
            Failure("error:\n\tin each 1\nbacktrace:\n\t#0: error<builtin>(...)\n\t#1: <each>(...)\n\t#2: each<builtin>(...)"),
        ),
        (
            r"f := \-> error('x'); (f)()",
            Failure("error:\n\tx\nbacktrace:\n\t#0: error<builtin>(...)\n\t#1: <unknown>(...)"),
        ),
        (
            r"g := error; g('x')",
            Failure("error:\n\tx\nbacktrace:\n\t#0: g<builtin>(...)"),
        ),
        (
            r"[1, 2] map \v -> error('m', v)",
            Failure("error:\n\tm 1\nbacktrace:\n\t#0: error<builtin>(...)\n\t#1: f(...)\n\t#2: then(...)\n\t#3: <each>(...)\n\t#4: each<builtin>(...)\n\t#5: map(...)"),
        ),
        (
            r"1 + 'a'",
            Failure("error:\n\texpected numbers\nbacktrace:\n\t#0: +<builtin>(...)"),
        ),
        (
            r"tail([])",
            Failure("error:\n\ttail of empty list\nbacktrace:\n\t#0: tail<builtin>(...)"),
        ),
        (
            r"'a' $ 1",
            Failure("error:\n\tright arg must be string\nbacktrace:\n\t#0: $<builtin>(...)"),
        ),
        (
            r"chars(1)",
            Failure("error:\n\targ must be a string\nbacktrace:\n\t#0: chars<builtin>(...)"),
        ),
        (
            r"f := \-> missing; g := \-> f(); g()",
            Failure("error:\n\tvariable 'missing' not found\nbacktrace:\n\t#0: f(...)\n\t#1: g(...)"),
        ),
        (
            r"f := \-> (1 = 2); 0",
            Value("0"),
        ),
        (
            r"1 = 2",
            Failure("error:\n\tassignment target must be a variable\nbacktrace:\n"),
        ),
        (
            r"read_file('does/not/exist')",
            Failure("error:\n\tcannot read file 'does/not/exist': No such file or directory (os error 2)\nbacktrace:\n\t#0: read_file<builtin>(...)"),
        ),
        (
            r"'a' search '('",
            Failure("error:\n\tinvalid regex: regex parse error:\n    (\n    ^\nerror: unclosed group\nbacktrace:\n\t#0: search<builtin>(...)"),
        ),
    ]);
}

#[test]
fn overflow() {
    assert_modes_agree(&[
        (
            r"9223372036854775807 + 1",
            Failure("error:\n\tinteger overflow\nbacktrace:\n\t#0: +<builtin>(...)"),
        ),
        (
            r"1 / 0",
            Failure("error:\n\tdivision by zero\nbacktrace:\n\t#0: /<builtin>(...)"),
        ),
        (
            r"(0 - 9223372036854775807 - 1) / (0 - 1)",
            Failure("error:\n\tinteger overflow\nbacktrace:\n\t#0: /<builtin>(...)"),
        ),
        (
            r"9223372036854775808",
            Failure("error:\n\tnumber literal out of range for i64\nbacktrace:\n"),
        ),
    ]);
}

#[test]
fn constants() {
    assert_modes_agree(&[
        (
            r"len = \l -> 42; len([1])",
            Failure("error:\n\tcannot assign to constant 'len'\nbacktrace:\n"),
        ),
        (
            r"+ = \a, b -> 7; 1 + 1",
            Failure("error:\n\tcannot assign to constant '+'\nbacktrace:\n"),
        ),
    ]);
}

#[test]
fn take() {
    assert_modes_agree(&[
        (r"[1, 2, 3, 4] take 2", Value("[1, 2]")),
        (r"[1, 2] take 5", Value("[1, 2]")),
        (r"[] take 1", Value("[]")),
        (r"take([1, 2, 3], 0)", Value("[]")),
    ]);
}

#[test]
fn source() {
    assert_modes_agree(&[
        (
            r"sourced_counter := 1; a := source('tests/fixtures/source/counter.fm'); [a, sourced_counter, sourced_value]",
            Value("[20, 2, from file]"),
        ),
        (
            r"sourced_counter := 1; f := \-> source('tests/fixtures/source/counter.fm'); f()",
            Value("20"),
        ),
        (
            r"sourced_counter := 1; source('tests/fixtures/source/counter.fm'); source('tests/fixtures/source/counter.fm')",
            Failure("error:\n\tvariable 'sourced_value' already declared\nbacktrace:\n\t#0: source<builtin>(...)"),
        ),
        (
            r"if (false) (source('tests/fixtures/source/missing.fm')); 1",
            Value("1"),
        ),
        (
            r"source('tests/fixtures/source/missing.fm')",
            Failure("error:\n\tcannot read file 'tests/fixtures/source/missing.fm': No such file or directory (os error 2)\nbacktrace:\n"),
        ),
        (
            r"p := 'tests/fixtures/source/counter.fm'; sourced_counter := 1; source(p)",
            Failure("error:\n\tsource needs a string literal path at the call site\nbacktrace:\n\t#0: source<builtin>(...)"),
        ),
        (
            r"load := source; sourced_counter := 1; load('tests/fixtures/source/counter.fm')",
            Failure("error:\n\tsource needs a string literal path at the call site\nbacktrace:\n\t#0: load<builtin>(...)"),
        ),
    ]);
}
