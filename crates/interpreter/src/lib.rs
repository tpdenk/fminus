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
    let units: Vec<SourceFile> = units.iter().map(parser::parse).collect();
    let Some((program, libraries)) = units.split_last() else {
        return Ok(None);
    };
    let mut interpreter = Interpreter::default();
    interpreter.constants.extend(
        libraries
            .iter()
            .flat_map(|unit| &unit.block.statements)
            .filter_map(|statement| match statement {
                Statement::Declaration(declaration) => Some(declaration.name.clone()),
                Statement::Expression(_) => None,
            }),
    );
    for library in libraries {
        interpreter.eval_unit(library)?;
    }
    Ok(interpreter.eval_unit(program)?.map(|value| value.detach()))
}

impl Interpreter {
    pub fn eval(&mut self, content: impl AsRef<str>) -> Result<Option<Value>, Error> {
        self.eval_unit(&parser::parse(content))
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
