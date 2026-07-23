#[test]
fn test_number() {
    let res = fminus::interpret_str("1")
        .expect("expected something")
        .number()
        .expect("expected a number");
    assert_eq!(res, 1);
}

#[test]
fn test_string() {
    let value = fminus::interpret_str("'hello'").expect("expected something");
    assert_eq!(value.string().expect("expected a string"), "hello");
}

#[test]
fn test_bool() {
    let value = fminus::interpret_str("true").expect("expected something");
    assert_eq!(value.boolean().expect("expected a bool"), true);

    let value = fminus::interpret_str("false").expect("expected something");
    assert_eq!(value.boolean().expect("expected a bool"), false);
}

#[test]
fn test_list() {
    let value = fminus::interpret_str("[1, '2', [false, true]]").expect("expected something");
    assert_eq!(format!("{}", value), "[1, 2, [false, true]]");
}
