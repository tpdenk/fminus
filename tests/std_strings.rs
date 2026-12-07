#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(chars, echo, join, split, split_fn, split_list, lines, atoi);

fn chars(mode: Mode) {
    assert_eq!(
        mode.eval("'abc' then chars"),
        "[a, b, c]",
        "chars splits into single-char strings"
    );
}

fn echo(mode: Mode) {
    assert_eq!(
        mode.eval("echo('a', 'b', 'c')"),
        "a b c",
        "echo joins with single spaces"
    );
}

fn join(mode: Mode) {
    assert_eq!(
        mode.eval("l := ['a','b','c']; l join '-'"),
        "a-b-c",
        "join with separator"
    );
    assert_eq!(
        mode.eval("l := []; join(l, '-')"),
        "",
        "join of empty list is empty string"
    );
}

fn split(mode: Mode) {
    assert_eq!(
        mode.eval("'hello world' split ' '"),
        "[hello, world]",
        "split on space"
    );
}

fn split_fn(mode: Mode) {
    assert_eq!(
        mode.eval("'a1b1c' split_fn \\x -> x == '1'"),
        "[a, b, c]",
        "split_fn on predicate"
    );
}

fn split_list(mode: Mode) {
    assert_eq!(
        mode.eval("'a1b1c' split_list '1'"),
        "[a, b, c]",
        "split_list on separator"
    );
}

fn lines(mode: Mode) {
    assert_eq!(
        mode.eval("s := 'a\nb'; lines(s)"),
        "[a, b]",
        "lines splits on newline"
    );
}

fn atoi(mode: Mode) {
    assert_eq!(mode.number("'123' then atoi"), 123, "atoi positive");
    assert_eq!(mode.number("'-42' then atoi"), -42, "atoi negative");
}
