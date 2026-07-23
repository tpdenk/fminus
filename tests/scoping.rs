/// Under the new lexical scoping, a callee cannot see a caller's local it never
/// captured. The old dynamic-scope fallthrough returned 42 here. Now `g` has no
/// binding for `secret`, so the program must error.
const DYNAMIC_FALLTHROUGH: &str = "\
g := \\-> secret;
f := \\-> (secret := 42; g());
f()";

fn errs(src: &str) -> bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fminus::interpret_str(src))).is_err()
}

#[test]
fn dynamic_fallthrough_is_rejected() {
    assert!(
        errs(DYNAMIC_FALLTHROUGH),
        "callee must not resolve a caller local it never captured"
    );
}

#[test]
fn capture_is_lexical_not_dynamic() {
    let value = fminus::interpret_str("x := 10;\nf := \\-> x;\ng := \\-> (x := 99; f());\ng()")
        .expect("expected a value")
        .number()
        .expect("expected a number");
    assert_eq!(
        value, 10,
        "f must read the lexically-visible x, not the caller's shadowing local (dynamic scope would give 99)"
    );
}
