#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(
    append_and_push_back,
    tail,
    len,
    map,
    flat_map,
    fold,
    filter,
    reverse,
    push_front,
    enumerate,
    positional_accessors,
    remove_first_and_last,
    concat_lists,
    cartesian_product,
    peek,
    indexing,
);

fn append_and_push_back(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2,3]; l push_back 4"),
        "[1, 2, 3, 4]",
        "push_back appends"
    );
    assert_eq!(
        mode.eval("l := [1,2,3]; l append 4"),
        "[1, 2, 3, 4]",
        "append appends"
    );
}

fn tail(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2,3]; tail(l)"),
        "[1, [2, 3]]",
        "tail splits head from rest"
    );
}

fn len(mode: Mode) {
    assert_eq!(mode.number("l := [1,2,3]; len(l)"), 3, "len should be 3");
}

fn map(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2,3]; l map \\x -> x * 2"),
        "[2, 4, 6]",
        "map doubles"
    );
}

fn flat_map(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2,3]; l flat_map \\x -> [x, x]"),
        "[1, 1, 2, 2, 3, 3]",
        "flat_map duplicates and flattens"
    );
}

fn fold(mode: Mode) {
    assert_eq!(
        mode.number("l := [1,2,3]; l fold \\a, b -> a + b"),
        6,
        "fold sums"
    );
}

fn filter(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2,3]; l filter \\x -> x != 2"),
        "[1, 3]",
        "filter drops 2"
    );
}

fn reverse(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2,3]; reverse(l)"),
        "[3, 2, 1]",
        "reverse flips"
    );
}

fn push_front(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2,3]; l push_front 0"),
        "[0, 1, 2, 3]",
        "push_front prepends"
    );
}

fn enumerate(mode: Mode) {
    assert_eq!(
        mode.eval("l := [5,4,3]; enumerate(l)"),
        "[[0, 5], [1, 4], [2, 3]]",
        "enumerate pairs index with element"
    );
}

fn positional_accessors(mode: Mode) {
    assert_eq!(
        mode.number("l := [1,2,3]; first(l)"),
        1,
        "first should be 1"
    );
    assert_eq!(
        mode.number("l := [1,2,3]; second(l)"),
        2,
        "second should be 2"
    );
    assert_eq!(
        mode.number("l := [1,2,3]; third(l)"),
        3,
        "third should be 3"
    );
    assert_eq!(mode.number("l := [1,2,3]; last(l)"), 3, "last should be 3");
}

fn remove_first_and_last(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2,3]; remove_first(l)"),
        "[2, 3]",
        "remove_first drops head"
    );
    assert_eq!(
        mode.eval("l := [1,2,3]; remove_last(l)"),
        "[1, 2]",
        "remove_last drops tail"
    );
}

fn concat_lists(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2]; r := [3,4]; l ++ r"),
        "[1, 2, 3, 4]",
        "++ concatenates lists"
    );
}

fn cartesian_product(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2]; r := [3,4]; l ** r"),
        "[[1, 3], [1, 4], [2, 3], [2, 4]]",
        "** builds the cartesian product"
    );
}

fn peek(mode: Mode) {
    assert_eq!(
        mode.eval("l := [1,2,3]; peek(l, \\x -> x)"),
        "[1, 2, 3]",
        "peek returns the list unchanged"
    );
}

fn indexing(mode: Mode) {
    assert_eq!(
        mode.number("l := [10,20,30]; l(2)"),
        30,
        "l(2) should be 30"
    );
}
