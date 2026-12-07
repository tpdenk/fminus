#![allow(dead_code)]

use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use fminus::Value;

pub type Outcome = Result<Option<String>, String>;

#[derive(Clone, Copy, Debug)]
pub enum Mode {
    Interpreted,
    Compiled,
}

impl Mode {
    pub fn run_str(self, program: &str) -> Option<Value> {
        match self {
            Mode::Interpreted => fminus::interpret_str(program),
            Mode::Compiled => fminus::compile_and_run_str(program),
        }
    }

    pub fn run_file(self, file: impl AsRef<Path>) -> Option<Value> {
        match self {
            Mode::Interpreted => fminus::interpret_file(file),
            Mode::Compiled => fminus::compile_and_run_file(file),
        }
    }

    pub fn eval(self, program: &str) -> String {
        self.run_str(program).expect("expected a value").to_string()
    }

    pub fn number(self, program: &str) -> i64 {
        self.run_str(program)
            .expect("expected a value")
            .number()
            .expect("expected a number")
    }

    pub fn boolean(self, program: &str) -> bool {
        self.run_str(program)
            .expect("expected a value")
            .boolean()
            .expect("expected a bool")
    }

    pub fn outcome(self, program: &str) -> Outcome {
        catch_unwind(AssertUnwindSafe(|| self.run_str(program)))
            .map(|value| value.map(|value| value.to_string()))
            .map_err(panic_message)
    }

    pub fn errs(self, program: &str) -> bool {
        self.outcome(program).is_err()
    }

    pub fn failure(self, program: &str) -> String {
        self.outcome(program).expect_err("program should panic")
    }
}

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|text| text.to_string()))
        .expect("panic payload should be a string")
}

#[allow(unused_macros)]
macro_rules! both_modes {
    ($($test:ident),+ $(,)?) => {
        mod interpreted {
            $(
                #[test]
                fn $test() {
                    super::$test($crate::common::Mode::Interpreted)
                }
            )+
        }

        mod compiled {
            $(
                #[test]
                fn $test() {
                    super::$test($crate::common::Mode::Compiled)
                }
            )+
        }
    };
}

#[allow(unused_imports)]
pub(crate) use both_modes;
