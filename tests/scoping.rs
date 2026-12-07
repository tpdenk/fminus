#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(
    dynamic_fallthrough_is_rejected,
    capture_is_lexical_not_dynamic
);

const DYNAMIC_FALLTHROUGH: &str = "\
g := \\-> secret;
f := \\-> (secret := 42; g());
f()";

fn dynamic_fallthrough_is_rejected(mode: Mode) {
    assert!(
        mode.errs(DYNAMIC_FALLTHROUGH),
        "callee must not resolve a caller local it never captured"
    );
}

fn capture_is_lexical_not_dynamic(mode: Mode) {
    let value = mode
        .run_str("x := 10;\nf := \\-> x;\ng := \\-> (x := 99; f());\ng()")
        .expect("expected a value")
        .number()
        .expect("expected a number");
    assert_eq!(
        value, 10,
        "f must read the lexically-visible x, not the caller's shadowing local (dynamic scope would give 99)"
    );
}
