#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(
    cells_share_mutable_state,
    cells_hold_strings,
    captured_counter,
    closure_returned_from_if,
);

fn cells_share_mutable_state(mode: Mode) {
    let src = "cell := (x := 0; [\\-> x, \\v -> x = v]); g := cell(0); s := cell(1); s(7); g()";
    assert_eq!(mode.number(src), 7, "getter observes the setter's write");
}

fn cells_hold_strings(mode: Mode) {
    let src =
        "cell := (x := 0; [\\-> x, \\v -> x = v]); g := cell(0); s := cell(1); s('hello'); g()";
    assert_eq!(mode.eval(src), "hello", "cell can hold a string value");
}

fn captured_counter(mode: Mode) {
    let src = "mk := \\start -> (c := start; \\-> (c = c + 1; c)); f := mk(10); f(); f()";
    assert_eq!(mode.number(src), 12, "counter increments across calls");
}

fn closure_returned_from_if(mode: Mode) {
    let src = "f := if (true) (\\-> 42) else (\\-> 0); f()";
    assert_eq!(mode.number(src), 42, "if returns a callable closure");
}
