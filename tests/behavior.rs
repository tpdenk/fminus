/// Runs the fminus behavioral suite. Any failed `assert_eq` inside the script
/// aborts with a panic, which fails this test.
#[test]
fn run_behavior() {
    let _ = fminus::interpret_file("fmlib/behavior.fm");
}
