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
fn chars() {
    assert_eq!(eval("'abc' then chars"), "[a, b, c]", "chars splits into single-char strings");
}

#[test]
fn echo() {
    assert_eq!(eval("echo('a', 'b', 'c')"), "a b c", "echo joins with single spaces");
}

#[test]
fn join() {
    assert_eq!(eval("l := ['a','b','c']; l join '-'"), "a-b-c", "join with separator");
    assert_eq!(eval("l := []; join(l, '-')"), "", "join of empty list is empty string");
}

#[test]
fn split() {
    assert_eq!(eval("'hello world' split ' '"), "[hello, world]", "split on space");
}

#[test]
fn split_fn() {
    assert_eq!(eval("'a1b1c' split_fn \\x -> x == '1'"), "[a, b, c]", "split_fn on predicate");
}

#[test]
fn split_list() {
    assert_eq!(eval("'a1b1c' split_list '1'"), "[a, b, c]", "split_list on separator");
}

#[test]
fn lines() {
    assert_eq!(eval("s := 'a\nb'; lines(s)"), "[a, b]", "lines splits on newline");
}

#[test]
fn atoi() {
    assert_eq!(number("'123' then atoi"), 123, "atoi positive");
    assert_eq!(number("'-42' then atoi"), -42, "atoi negative");
}
