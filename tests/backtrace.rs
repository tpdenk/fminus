#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(backtrace_contains_call_chain);

fn backtrace_contains_call_chain(mode: Mode) {
    let src = "bar := \\-> error('bar'); foo := \\-> bar(); x := \\-> foo(); x()";
    let message = mode.failure(src);

    assert!(
        message.contains("bar"),
        "backtrace should mention bar, got: {message}"
    );
    assert!(
        message.contains("foo"),
        "backtrace should mention foo, got: {message}"
    );
}
