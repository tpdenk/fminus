fn eval(src: &str) -> String {
    format!("{}", fminus::interpret_str(src).expect("expected a value"))
}

fn number(src: &str) -> i64 {
    fminus::interpret_str(src)
        .expect("expected a value")
        .number()
        .expect("expected a number")
}

#[test]
fn cells_share_mutable_state() {
    let src = "cell := (x := 0; [\\-> x, \\v -> x = v]); g := cell(0); s := cell(1); s(7); g()";
    assert_eq!(number(src), 7, "getter observes the setter's write");
}

#[test]
fn cells_hold_strings() {
    let src = "cell := (x := 0; [\\-> x, \\v -> x = v]); g := cell(0); s := cell(1); s('hello'); g()";
    assert_eq!(eval(src), "hello", "cell can hold a string value");
}

#[test]
fn captured_counter() {
    let src = "mk := \\start -> (c := start; \\-> (c = c + 1; c)); f := mk(10); f(); f()";
    assert_eq!(number(src), 12, "counter increments across calls");
}

#[test]
fn closure_returned_from_if() {
    let src = "f := if (true) (\\-> 42) else (\\-> 0); f()";
    assert_eq!(number(src), 42, "if returns a callable closure");
}
