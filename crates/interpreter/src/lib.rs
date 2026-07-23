use std::collections::HashMap;
use std::fs::read_to_string;
use std::path::Path;
use std::rc::Rc;

use parser::Identifier;

pub use value::*;

mod builtin;
mod eval;
mod freevars;
mod value;

type Frame = HashMap<Identifier, Rc<Slot>>;

pub struct Interpreter {
    globals: Frame,
    /// The current lexical activation, innermost frame last. This is NOT the
    /// caller chain. A lambda call replaces it with the closure's own frames
    /// (see `call_lambda`), so name resolution stays lexical.
    frames: Vec<Frame>,
    /// Dynamic call chain, kept independent of `frames` so backtraces survive
    /// the frame swap a lambda call performs.
    call_names: Vec<String>,
}

impl Default for Interpreter {
    fn default() -> Self {
        let mut res = Self {
            globals: HashMap::new(),
            frames: vec![],
            call_names: vec![],
        };
        res.register_builtins();
        res
    }
}

impl Interpreter {
    pub fn eval_file(&mut self, p: impl AsRef<Path>) -> Option<Value> {
        let content = read_to_string(p).unwrap();
        self.eval(content)
    }

    pub fn eval(&mut self, content: impl AsRef<str>) -> Option<Value> {
        self.eval_source_file(&parser::parse(content))
    }

    /// Resolve a binding, searching lexical frames innermost-first, then the
    /// late-bound global table.
    pub fn resolve(&self, name: &Identifier) -> Option<Rc<Slot>> {
        self.frames
            .iter()
            .rev()
            .find_map(|frame| frame.get(name).cloned())
            .or_else(|| self.globals.get(name).cloned())
    }

    /// Resolve a binding in the lexical frames only, excluding globals. Used by
    /// free-variable capture so globals stay late-bound.
    pub fn resolve_local(&self, name: &Identifier) -> Option<Rc<Slot>> {
        self.frames
            .iter()
            .rev()
            .find_map(|frame| frame.get(name).cloned())
    }

    /// Declare a new binding. Top level (no frames) lands in `globals`,
    /// otherwise in the innermost frame.
    pub fn declare(&mut self, name: Identifier, value: Value) {
        let frame = if let Some(frame) = self.frames.last_mut() {
            frame
        } else {
            &mut self.globals
        };
        if frame.contains_key(&name) {
            panic!("variable '{}' already declared", name.0);
        }
        frame.insert(name, Slot::new(value));
    }

    pub fn error(&mut self, msg: &str) -> ! {
        panic!(
            "error:\n\t{}\nbacktrace:\n{}",
            msg,
            self.call_names
                .iter()
                .rev()
                .enumerate()
                .map(|(i, name)| format!("\t#{i}: {}(...)", name))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}
