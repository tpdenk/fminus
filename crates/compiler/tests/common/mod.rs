#![allow(dead_code)]

use runtime::{Error, Opaque, Value};

pub const STD: &str = include_str!("../../../../fmlib/std.fm");

pub type Outcome = Result<Option<Value<Opaque>>, Error>;

pub fn bare(program: &str) -> Outcome {
    compiler::run(&[program])
}

pub fn with_std(program: &str) -> Outcome {
    compiler::run(&[STD, program])
}

pub fn shown(outcome: Outcome) -> String {
    match outcome {
        Ok(Some(value)) => value.to_string(),
        Ok(None) => panic!("the program yields no value"),
        Err(error) => panic!("the program fails:\n{error}"),
    }
}

pub fn failure(outcome: Outcome) -> (String, Vec<String>) {
    match outcome {
        Err(error) => (error.message, error.trace),
        Ok(value) => panic!("the program succeeds with {value:?}"),
    }
}

pub fn assert_values(cases: &[(&str, &str)]) {
    for (program, expected) in cases {
        assert_eq!(shown(bare(program)), *expected, "{program}");
    }
}

pub fn assert_std_values(cases: &[(&str, &str)]) {
    for (program, expected) in cases {
        assert_eq!(shown(with_std(program)), *expected, "{program}");
    }
}

pub fn assert_failure(outcome: Outcome, message: &str, trace: &[&str]) {
    let (actual_message, actual_trace) = failure(outcome);
    assert_eq!(actual_message, message);
    assert_eq!(actual_trace, trace, "{message}");
}
