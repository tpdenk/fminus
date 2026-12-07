use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub message: String,
    pub trace: Vec<String>,
}

impl Error {
    pub fn new(message: impl Into<String>) -> Error {
        Error {
            message: message.into(),
            trace: Vec::new(),
        }
    }

    pub fn traced(mut self, label: impl Into<String>) -> Error {
        self.trace.push(label.into());
        self
    }

    pub fn variable_not_found(name: &str) -> Error {
        Error::new(format!("variable '{name}' not found"))
    }

    pub fn already_declared(name: &str) -> Error {
        Error::new(format!("variable '{name}' already declared"))
    }

    pub fn undeclared_assignment(name: &str) -> Error {
        Error::new(format!("assignment to undeclared variable '{name}'"))
    }

    pub fn invalid_assignment_target() -> Error {
        Error::new("assignment target must be a variable")
    }

    pub fn number_literal_out_of_range() -> Error {
        Error::new("number literal out of range for i64")
    }

    pub fn not_callable() -> Error {
        Error::new("expected function or lambda")
    }

    pub fn index_argument_count() -> Error {
        Error::new("expected exactly one argument to list indexing")
    }

    pub fn missing_arguments(parameters: usize, arguments: usize) -> Error {
        Error::new(format!(
            "expected at least {parameters} arguments, got {arguments}"
        ))
    }

    pub fn unreadable_file(path: impl Display, cause: &std::io::Error) -> Error {
        Error::new(format!("cannot read file '{path}': {cause}"))
    }

    pub fn dynamic_source() -> Error {
        Error::new("source needs a string literal path at the call site")
    }

    pub fn constant_assignment(name: &str) -> Error {
        Error::new(format!("cannot assign to constant '{name}'"))
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "error:\n\t{}\nbacktrace:\n", self.message)?;
        for (depth, label) in self.trace.iter().enumerate() {
            if depth != 0 {
                writeln!(f)?;
            }
            write!(f, "\t#{depth}: {label}(...)")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}
