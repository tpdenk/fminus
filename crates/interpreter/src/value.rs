use std::cell::Cell;
use std::rc::Rc;

use parser::{Expression, Identifier};

pub type Value = runtime::Value<Rc<LambdaObj>>;

pub struct LambdaObj {
    pub by_reference: bool,
    pub parameters: Vec<Identifier>,
    pub body: Expression,
    pub captured: Vec<(Identifier, Rc<Slot>)>,
}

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
