fn eval(src: &str) -> String {
    format!("{}", fminus::interpret_str(src).expect("expected a value"))
}

fn number(src: &str) -> i64 {
    fminus::interpret_str(src)
        .expect("expected a value")
        .number()
        .expect("expected a number")
}

fn boolean(src: &str) -> bool {
    fminus::interpret_str(src)
        .expect("expected a value")
        .boolean()
        .expect("expected a bool")
}

#[test]
fn arithmetic() {
    assert_eq!(number("1 + 2"), 3, "1 + 2 should be 3");
    assert_eq!(number("3 - 1"), 2, "3 - 1 should be 2");
    assert_eq!(number("2 * 3"), 6, "2 * 3 should be 6");
    assert_eq!(number("6 / 3"), 2, "6 / 3 should be 2");
}

#[test]
fn unary_minus_desugaring() {
    assert_eq!(number("0 - 1"), -1, "0 - 1 should be -1");
}

#[test]
fn equality() {
    assert!(boolean("1 == 1"), "1 == 1 should be true");
    assert!(!boolean("1 == 2"), "1 == 2 should be false");
}

#[test]
fn inequality() {
    assert!(boolean("1 != 2"), "1 != 2 should be true");
    assert!(!boolean("1 != 1"), "1 != 1 should be false");
}

#[test]
fn logical_and() {
    assert!(boolean("true && true"), "true && true should be true");
    assert!(!boolean("true && false"), "true && false should be false");
}

#[test]
fn logical_or() {
    assert!(boolean("true || false"), "true || false should be true");
    assert!(!boolean("false || false"), "false || false should be false");
}

#[test]
fn logical_not() {
    assert!(!boolean("! true"), "! true should be false");
    assert!(boolean("!(1 == 2)"), "!(1 == 2) should be true");
}

#[test]
fn range_exclusive() {
    assert_eq!(eval("1 .. 5"), "[1, 2, 3, 4]", "1 .. 5 should be [1, 2, 3, 4]");
}

#[test]
fn range_inclusive() {
    assert_eq!(eval("1 ..= 5"), "[1, 2, 3, 4, 5]", "1 ..= 5 should be [1, 2, 3, 4, 5]");
}

#[test]
fn string_concat() {
    assert_eq!(eval("'a' $ 'b'"), "ab", "'a' $ 'b' should be ab");
}

#[test]
fn comparisons() {
    assert!(boolean("1 < 2"), "1 < 2 should be true");
    assert!(!boolean("2 < 2"), "2 < 2 should be false");
    assert!(boolean("3 > 2"), "3 > 2 should be true");
    assert!(!boolean("2 > 2"), "2 > 2 should be false");
    assert!(boolean("2 <= 2"), "2 <= 2 should be true");
    assert!(!boolean("3 <= 2"), "3 <= 2 should be false");
    assert!(boolean("2 >= 2"), "2 >= 2 should be true");
    assert!(!boolean("1 >= 2"), "1 >= 2 should be false");
    assert!(boolean("-1 < 0"), "-1 < 0 should be true");
}
