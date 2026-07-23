use std::cell::Cell;
use std::fmt::{Display, Formatter};
use std::rc::Rc;

use im::Vector;
use parser::{Expression, Identifier};

use crate::Interpreter;

pub type BuiltinFn = dyn Fn(&mut Interpreter, Vec<Value>) -> Option<Value>;

#[derive(Clone, Default)]
pub enum Value {
    #[default]
    Nil,
    Number(i64),
    Boolean(bool),
    String(Rc<str>),
    List(Vector<Value>),
    Builtin(Rc<BuiltinFn>),
    Lambda(Rc<LambdaObj>),
}

pub struct LambdaObj {
    pub by_reference: bool,
    pub parameters: Vec<Identifier>,
    pub body: Expression,
    pub captured: Vec<(Identifier, Rc<Slot>)>,
}

impl Value {
    pub fn text(value: impl Into<Rc<str>>) -> Self {
        Value::String(value.into())
    }

    pub fn number(&self) -> Option<i64> {
        match self {
            Value::Number(v) => Some(*v),
            _ => None,
        }
    }

    pub fn string(&self) -> Option<&str> {
        match self {
            Value::String(v) => Some(v),
            _ => None,
        }
    }

    pub fn boolean(&self) -> Option<bool> {
        match self {
            Value::Boolean(v) => Some(*v),
            _ => None,
        }
    }

    pub fn list(&self) -> Option<&Vector<Value>> {
        match self {
            Value::List(v) => Some(v),
            _ => None,
        }
    }

    pub fn builtin_fn(&self) -> Option<&Rc<BuiltinFn>> {
        match self {
            Value::Builtin(v) => Some(v),
            _ => None,
        }
    }

    pub fn lambda_obj(&self) -> Option<&Rc<LambdaObj>> {
        match self {
            Value::Lambda(v) => Some(v),
            _ => None,
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::Boolean(a), Value::Boolean(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::List(a), Value::List(b)) => a == b,
            _ => false,
        }
    }
}

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Nil => write!(f, "nil"),
            Value::Number(v) => write!(f, "{}", v),
            Value::String(v) => write!(f, "{}", v),
            Value::List(v) => {
                write!(f, "[")?;
                for (i, item) in v.iter().enumerate() {
                    if i != 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", item)?;
                }
                write!(f, "]")
            }
            Value::Boolean(v) => write!(f, "{}", v),
            Value::Builtin(_) => write!(f, "<builtin>"),
            Value::Lambda(_) => write!(f, "<lambda>"),
        }
    }
}

/// A mutable binding slot holding an immutable [`Value`].
///
/// Uses [`Cell`] rather than `RefCell`. Reads move the value out and put a
/// cheap clone back, which is free because `Value: Clone` is O(1). Closures
/// share a binding by capturing its `Rc<Slot>`, so mutation propagates without
/// interior-mutability borrow panics.
pub struct Slot(Cell<Value>);

impl Slot {
    pub fn new(value: Value) -> Rc<Slot> {
        Rc::new(Slot(Cell::new(value)))
    }

    pub fn get(&self) -> Value {
        let value = self.0.take();
        self.0.set(value.clone());
        value
    }

    pub fn set(&self, value: Value) {
        self.0.set(value);
    }
}
