use std::collections::HashMap;
use std::iter::once;
use std::rc::Rc;

use parser::{
    Assignment, Block, Declaration, Expression, FunctionCall, If, Lambda, SourceFile, Statement,
};

use crate::freevars::free_vars;
use crate::value::{LambdaObj, Slot, Value};
use crate::Interpreter;

#[derive(Eq, PartialEq, Copy, Clone)]
pub enum SeparateScope {
    Yes,
    No,
}

impl Interpreter {
    pub fn eval_source_file(&mut self, source_file: &SourceFile) -> Option<Value> {
        self.eval_block(&source_file.block, SeparateScope::No)
    }

    pub fn eval_block(&mut self, block: &Block, separate_scope: SeparateScope) -> Option<Value> {
        if separate_scope == SeparateScope::Yes {
            self.frames.push(HashMap::new());
        }
        for statement in &block.statements {
            self.eval_statement(statement);
        }
        let res = block
            .value
            .as_ref()
            .map(|expression| self.eval_expression(expression));
        if separate_scope == SeparateScope::Yes {
            self.frames.pop();
        }
        res
    }

    pub fn eval_expression(&mut self, expression: &Expression) -> Value {
        match expression {
            Expression::Identifier(id) => self
                .resolve(id)
                .unwrap_or_else(|| panic!("variable '{}' not found", id.0))
                .get(),
            Expression::NumberLiteral(v) => Value::Number(
                i64::try_from(v.0).expect("number literal out of range for i64"),
            ),
            Expression::StringLiteral(v) => Value::text(v.0.as_str()),
            Expression::ListLiteral(v) => {
                Value::List(v.0.iter().map(|e| self.eval_expression(e)).collect())
            }
            Expression::BooleanLiteral(v) => Value::Boolean(v.0),
            Expression::FunctionCall(v) => self.eval_function_call(v),
            Expression::Block(b) => self.eval_block(b, SeparateScope::Yes).unwrap_or(Value::Nil),
            Expression::Lambda(v) => self.eval_lambda(v),
            Expression::Assignment(v) => self.eval_assignment(v),
            Expression::If(v) => self.eval_if(v),
        }
    }

    pub fn eval_lambda(&mut self, lambda: &Lambda) -> Value {
        let mut captured = vec![];
        for name in free_vars(lambda) {
            if let Some(slot) = self.resolve_local(&name) {
                captured.push((name, slot));
            }
        }
        Value::Lambda(Rc::new(LambdaObj {
            by_reference: lambda.by_reference,
            parameters: lambda.parameters.clone(),
            body: lambda.body.clone(),
            captured,
        }))
    }

    pub fn eval_function_call(&mut self, function_call: &FunctionCall) -> Value {
        let name = match &function_call.function {
            Expression::Identifier(id) => id.0.clone(),
            Expression::Lambda(_) => "<lambda>".to_owned(),
            _ => "<unknown>".to_owned(),
        };
        let function = self.eval_expression(&function_call.function);

        if let Value::List(list) = &function {
            if function_call.arguments.len() != 1 {
                panic!("expected exactly one argument to list indexing");
            }
            let index = self
                .eval_expression(&function_call.arguments[0])
                .number()
                .expect("index must be a number");
            if index < 0 {
                panic!("index must be positive, got {}", index);
            }
            return list.get(index as usize).cloned().unwrap_or_else(|| {
                panic!(
                    "index out of bounds: the len is {} but the index is {}",
                    list.len(),
                    index
                )
            });
        }

        let arg_slots = function_call
            .arguments
            .iter()
            .map(|arg| self.eval_arg_slot(arg))
            .collect();
        self.call_value(&name, &function, arg_slots)
    }

    /// Resolve an argument to a slot. A bare identifier yields its shared slot
    /// so `ref` parameters can mutate the caller binding. Anything else is a
    /// fresh slot holding the evaluated value.
    fn eval_arg_slot(&mut self, arg: &Expression) -> Rc<Slot> {
        if let Expression::Identifier(id) = arg {
            return self
                .resolve(id)
                .unwrap_or_else(|| panic!("variable '{}' not found", id.0));
        }
        Slot::new(self.eval_expression(arg))
    }

    /// Shared call dispatch used by function-call syntax and by `each`.
    pub fn call_value(&mut self, name: &str, function: &Value, arg_slots: Vec<Rc<Slot>>) -> Value {
        match function {
            Value::Builtin(f) => {
                let f = f.clone();
                let args = arg_slots.iter().map(|slot| slot.get()).collect();
                self.call_names.push(format!("{}<builtin>", name));
                let res = f(self, args);
                self.call_names.pop();
                res.unwrap_or(Value::Nil)
            }
            Value::Lambda(lambda) => {
                let lambda = lambda.clone();
                self.call_names.push(name.to_owned());
                let res = self.call_lambda(&lambda, arg_slots);
                self.call_names.pop();
                res
            }
            _ => self.error("expected function or lambda"),
        }
    }

    fn call_lambda(&mut self, lambda: &Rc<LambdaObj>, arg_slots: Vec<Rc<Slot>>) -> Value {
        let saved = std::mem::take(&mut self.frames);
        let mut base: HashMap<_, _> = lambda.captured.iter().cloned().collect();
        for (param, slot) in lambda.parameters.iter().zip(arg_slots) {
            let bound = if lambda.by_reference {
                slot
            } else {
                Slot::new(slot.get())
            };
            base.insert(param.clone(), bound);
        }
        self.frames = vec![base];
        let res = self.eval_expression(&lambda.body);
        self.frames = saved;
        res
    }

    pub fn eval_if(&mut self, if_expression: &If) -> Value {
        for cond_and_block in once(&if_expression.the_if).chain(if_expression.else_if.iter()) {
            if self.eval_expression(&cond_and_block.condition).boolean() == Some(true) {
                return self
                    .eval_block(&cond_and_block.then, SeparateScope::Yes)
                    .unwrap_or(Value::Nil);
            }
        }
        if_expression
            .otherwise
            .as_ref()
            .and_then(|otherwise| self.eval_block(otherwise, SeparateScope::Yes))
            .unwrap_or(Value::Nil)
    }

    pub fn eval_assignment(&mut self, assignment: &Assignment) -> Value {
        let Expression::Identifier(id) = &assignment.lvalue else {
            panic!("assignment target must be a variable");
        };
        let value = self.eval_expression(&assignment.rvalue);
        self.resolve(id)
            .unwrap_or_else(|| panic!("assignment to undeclared variable '{}'", id.0))
            .set(value.clone());
        value
    }

    pub fn eval_statement(&mut self, statement: &Statement) {
        match statement {
            Statement::Declaration(v) => self.eval_declaration(v),
            Statement::Expression(v) => {
                self.eval_expression(v);
            }
        }
    }

    pub fn eval_declaration(&mut self, declaration: &Declaration) {
        let value = self.eval_expression(&declaration.value);
        self.declare(declaration.name.clone(), value);
    }
}
