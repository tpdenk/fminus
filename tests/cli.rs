#![deny(dead_code)]

mod common;

use std::process::{Command, Output};

use common::{both_modes, Mode};

both_modes!(
    example_prints_quoted_lines,
    trailing_value_prints_after_output,
    failure_keeps_earlier_output,
);

fn run_cli(mode: Mode, file: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fminus"));
    command.current_dir(env!("CARGO_MANIFEST_DIR"));
    if let Mode::Interpreted = mode {
        command.arg("--interpret");
    }
    command
        .arg(file)
        .output()
        .expect("the fminus binary should start")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be UTF-8")
}

fn example_prints_quoted_lines(mode: Mode) {
    let output = run_cli(mode, "example.fm");
    assert!(
        output.status.success(),
        "example.fm should succeed: {output:?}"
    );
    assert_eq!(
        stdout(&output),
        "\"read_file('example.fm')\"\n\"    then lines\"\n\"    map (\\l -> '\"' $ l $ '\"')\"\n\"    each print;\"\n"
    );
}

fn trailing_value_prints_after_output(mode: Mode) {
    let output = run_cli(mode, "tests/fixtures/trailing_value.fm");
    assert!(
        output.status.success(),
        "trailing_value.fm should succeed: {output:?}"
    );
    assert_eq!(stdout(&output), "side effect\n> 3\n");
}

fn failure_keeps_earlier_output(mode: Mode) {
    let output = run_cli(mode, "tests/fixtures/print_then_fail.fm");
    assert_eq!(
        output.status.code(),
        Some(101),
        "a failure should exit with 101"
    );
    assert_eq!(stdout(&output), "before\n");
    let stderr = String::from_utf8(output.stderr).expect("stderr should be UTF-8");
    assert!(
        stderr.contains("error:\n\tboom\nbacktrace:\n\t#0: error<builtin>(...)\n\t#1: fail(...)"),
        "stderr should hold the error, got: {stderr}"
    );
}
