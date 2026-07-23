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
fn append_and_push_back() {
    assert_eq!(eval("l := [1,2,3]; l push_back 4"), "[1, 2, 3, 4]", "push_back appends");
    assert_eq!(eval("l := [1,2,3]; l append 4"), "[1, 2, 3, 4]", "append appends");
}

#[test]
fn tail() {
    assert_eq!(eval("l := [1,2,3]; tail(l)"), "[1, [2, 3]]", "tail splits head from rest");
}

#[test]
fn len() {
    assert_eq!(number("l := [1,2,3]; len(l)"), 3, "len should be 3");
}

#[test]
fn map() {
    assert_eq!(eval("l := [1,2,3]; l map \\x -> x * 2"), "[2, 4, 6]", "map doubles");
}

#[test]
fn flat_map() {
    assert_eq!(
        eval("l := [1,2,3]; l flat_map \\x -> [x, x]"),
        "[1, 1, 2, 2, 3, 3]",
        "flat_map duplicates and flattens"
    );
}

#[test]
fn fold() {
    assert_eq!(number("l := [1,2,3]; l fold \\a, b -> a + b"), 6, "fold sums");
}

#[test]
fn filter() {
    assert_eq!(eval("l := [1,2,3]; l filter \\x -> x != 2"), "[1, 3]", "filter drops 2");
}

#[test]
fn reverse() {
    assert_eq!(eval("l := [1,2,3]; reverse(l)"), "[3, 2, 1]", "reverse flips");
}

#[test]
fn push_front() {
    assert_eq!(eval("l := [1,2,3]; l push_front 0"), "[0, 1, 2, 3]", "push_front prepends");
}

#[test]
fn enumerate() {
    assert_eq!(
        eval("l := [5,4,3]; enumerate(l)"),
        "[[0, 5], [1, 4], [2, 3]]",
        "enumerate pairs index with element"
    );
}

#[test]
fn positional_accessors() {
    assert_eq!(number("l := [1,2,3]; first(l)"), 1, "first should be 1");
    assert_eq!(number("l := [1,2,3]; second(l)"), 2, "second should be 2");
    assert_eq!(number("l := [1,2,3]; third(l)"), 3, "third should be 3");
    assert_eq!(number("l := [1,2,3]; last(l)"), 3, "last should be 3");
}

#[test]
fn remove_first_and_last() {
    assert_eq!(eval("l := [1,2,3]; remove_first(l)"), "[2, 3]", "remove_first drops head");
    assert_eq!(eval("l := [1,2,3]; remove_last(l)"), "[1, 2]", "remove_last drops tail");
}

#[test]
fn concat_lists() {
    assert_eq!(
        eval("l := [1,2]; r := [3,4]; l ++ r"),
        "[1, 2, 3, 4]",
        "++ concatenates lists"
    );
}

#[test]
fn cartesian_product() {
    assert_eq!(
        eval("l := [1,2]; r := [3,4]; l ** r"),
        "[[1, 3], [1, 4], [2, 3], [2, 4]]",
        "** builds the cartesian product"
    );
}

#[test]
fn peek() {
    assert_eq!(eval("l := [1,2,3]; peek(l, \\x -> x)"), "[1, 2, 3]", "peek returns the list unchanged");
}

#[test]
fn indexing() {
    assert_eq!(number("l := [10,20,30]; l(2)"), 30, "l(2) should be 30");
}
