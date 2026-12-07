#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(
    wrong_builtin_arg_count,
    type_mismatch,
    atoi_empty,
    negative_index,
    out_of_range_index,
    call_non_function,
    lambda_minus_number,
);

fn wrong_builtin_arg_count(mode: Mode) {
    assert!(
        mode.errs("l := [1]; append(l)"),
        "append with one arg should panic"
    );
}

fn type_mismatch(mode: Mode) {
    assert!(
        mode.errs("1 + 'a'"),
        "adding a number and a string should panic"
    );
}

fn atoi_empty(mode: Mode) {
    assert!(mode.errs("atoi('')"), "atoi of empty string should panic");
}

fn negative_index(mode: Mode) {
    assert!(
        mode.errs("l := [1,2,3]; l(-1)"),
        "negative index should panic"
    );
}

fn out_of_range_index(mode: Mode) {
    assert!(
        mode.errs("l := [1,2,3]; l(9)"),
        "out-of-range index should panic"
    );
}

fn call_non_function(mode: Mode) {
    assert!(
        mode.errs("x := 5; x(1)"),
        "calling a non-function should panic"
    );
}

fn lambda_minus_number(mode: Mode) {
    assert!(
        mode.errs("f := \\x -> x; f - 1"),
        "lambda minus number should panic"
    );
}
