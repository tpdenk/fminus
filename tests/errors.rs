fn errs(src: &str) -> bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fminus::interpret_str(src))).is_err()
}

#[test]
fn wrong_builtin_arg_count() {
    assert!(errs("l := [1]; append(l)"), "append with one arg should panic");
}

#[test]
fn type_mismatch() {
    assert!(errs("1 + 'a'"), "adding a number and a string should panic");
}

#[test]
fn atoi_empty() {
    assert!(errs("atoi('')"), "atoi of empty string should panic");
}

#[test]
fn negative_index() {
    assert!(errs("l := [1,2,3]; l(-1)"), "negative index should panic");
}

#[test]
fn out_of_range_index() {
    assert!(errs("l := [1,2,3]; l(9)"), "out-of-range index should panic");
}

#[test]
fn call_non_function() {
    assert!(errs("x := 5; x(1)"), "calling a non-function should panic");
}

#[test]
fn lambda_minus_number() {
    assert!(errs("f := \\x -> x; f - 1"), "lambda minus number should panic");
}
