#[test]
fn backtrace_contains_call_chain() {
    let src = "bar := \\-> error('bar'); foo := \\-> bar(); x := \\-> foo(); x()";
    let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        fminus::interpret_str(src)
    }))
    .err()
    .expect("program should panic");

    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .expect("panic payload should be a string");

    assert!(message.contains("bar"), "backtrace should mention bar, got: {message}");
    assert!(message.contains("foo"), "backtrace should mention foo, got: {message}");
}
