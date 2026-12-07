use std::path::Path;

use runtime::Error;

pub type Value = runtime::Value<runtime::Opaque>;

const STDLIB: &str = include_str!("../fmlib/std.fm");

pub fn interpret_str(program: &str) -> Option<Value> {
    value_or_panic(interpreter::run(&[STDLIB, program]))
}

pub fn interpret_file(file: impl AsRef<Path>) -> Option<Value> {
    interpret_str(&read_program(file.as_ref()))
}

pub fn compile_and_run_str(program: &str) -> Option<Value> {
    value_or_panic(compiler::run(&[STDLIB, program]))
}

pub fn compile_and_run_file(file: impl AsRef<Path>) -> Option<Value> {
    compile_and_run_str(&read_program(file.as_ref()))
}

fn read_program(file: &Path) -> String {
    std::fs::read_to_string(file)
        .unwrap_or_else(|cause| panic!("{}", Error::unreadable_file(file.display(), &cause)))
}

fn value_or_panic(outcome: Result<Option<Value>, Error>) -> Option<Value> {
    outcome.unwrap_or_else(|error| panic!("{error}"))
}
