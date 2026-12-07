use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use parser::{Identifier, SourceFile, Statement};
use runtime::{Builtin, Opaque};

pub use runtime::Error;
pub use value::{LambdaObj, Slot, Value};

mod eval;
mod freevars;
mod host;
mod value;

type Frame = HashMap<Identifier, Rc<Slot>>;

pub struct Interpreter {
    globals: Frame,
    constants: HashSet<Identifier>,
    frames: Vec<Frame>,
}

impl Default for Interpreter {
    fn default() -> Self {
        let names = || {
            Builtin::ALL
                .into_iter()
                .map(|builtin| (builtin, Identifier(builtin.name().to_owned())))
        };
        Self {
            globals: names()
                .map(|(builtin, name)| (name, Slot::new(Value::Builtin(builtin))))
                .collect(),
            constants: names().map(|(_, name)| name).collect(),
            frames: vec![],
        }
    }
}

pub fn run(units: &[&str]) -> Result<Option<runtime::Value<Opaque>>, Error> {
    let mut interpreter = Interpreter::default();
    let mut result = None;
    if let Some((program, libraries)) = units.split_last() {
        for library in libraries {
            interpreter.eval_library(library)?;
        }
        result = interpreter.eval(program)?;
    }
    Ok(result.map(|value| value.detach()))
}

impl Interpreter {
    pub fn eval(&mut self, content: impl AsRef<str>) -> Result<Option<Value>, Error> {
        self.eval_unit(&parser::parse(content))
    }

    fn eval_library(&mut self, content: &str) -> Result<Option<Value>, Error> {
        let unit = parser::parse(content);
        self.constants
            .extend(
                unit.block
                    .statements
                    .iter()
                    .filter_map(|statement| match statement {
                        Statement::Declaration(declaration) => Some(declaration.name.clone()),
                        Statement::Expression(_) => None,
                    }),
            );
        self.eval_unit(&unit)
    }

    fn eval_unit(&mut self, unit: &SourceFile) -> Result<Option<Value>, Error> {
        self.eval_block(&unit.block, eval::SeparateScope::No)
    }

    fn resolve(&self, name: &Identifier) -> Option<Rc<Slot>> {
        self.resolve_local(name)
            .or_else(|| self.globals.get(name).cloned())
    }

    fn resolve_local(&self, name: &Identifier) -> Option<Rc<Slot>> {
        self.frames
            .iter()
            .rev()
            .find_map(|frame| frame.get(name).cloned())
    }

    fn is_constant(&self, name: &Identifier) -> bool {
        self.constants.contains(name) && self.resolve_local(name).is_none()
    }

    fn declare(&mut self, name: Identifier, value: Value) -> Result<(), Error> {
        let frame = self.frames.last_mut().unwrap_or(&mut self.globals);
        if frame.contains_key(&name) {
            return Err(Error::already_declared(&name.0));
        }
        frame.insert(name, Slot::new(value));
        Ok(())
    }
}
