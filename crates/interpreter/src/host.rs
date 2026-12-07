use std::rc::Rc;

use runtime::{Error, Host};

use crate::value::{LambdaObj, Slot, Value};
use crate::Interpreter;

impl Host for Interpreter {
    type Lambda = Rc<LambdaObj>;

    fn call(&mut self, callee: &Value, args: &[Value]) -> Result<Value, Error> {
        let arg_slots = args.iter().cloned().map(Slot::new).collect();
        self.call_value("<each>", callee, arg_slots)
    }
}
