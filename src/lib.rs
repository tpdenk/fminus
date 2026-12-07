use std::path::Path;

use runtime::Error;

pub type Value = runtime::Value<runtime::Opaque>;

const STDLIB: &str = include_str!("../fmlib/std.fm");

pub fn compile_and_run_file(file: impl AsRef<Path>) -> Option<Value> {
    todo!("compile and run '{}'", file.as_ref().display())
}

pub fn interpret_file(file: impl AsRef<Path>) -> Option<Value> {
    let path = file.as_ref();
    match std::fs::read_to_string(path) {
        Ok(program) => interpret_str(&program),
        Err(cause) => panic!("{}", Error::unreadable_file(path.display(), &cause)),
    }
}

pub fn interpret_str(program: &str) -> Option<Value> {
    interpreter::run(&[STDLIB, program]).unwrap_or_else(|error| panic!("{error}"))
}
