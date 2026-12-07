use std::collections::HashMap;
use std::fs::read_to_string;
use std::iter::once;
use std::rc::Rc;

use parser::{Assignment, Block, Declaration, Expression, FunctionCall, If, Lambda, Statement};
use runtime::{call_builtin, ops, Builtin, Error};

use crate::freevars::free_vars;
use crate::value::{LambdaObj, Slot, Value};
use crate::Interpreter;

#[derive(Eq, PartialEq, Copy, Clone)]
pub(crate) enum SeparateScope {
    Yes,
    No,
}

impl Interpreter {
    pub(crate) fn eval_block(
        &mut self,
        block: &Block,
        separate_scope: SeparateScope,
    ) -> Result<Option<Value>, Error> {
        if separate_scope == SeparateScope::Yes {
            self.frames.push(HashMap::new());
        }
        let result = self.eval_block_in_current_frame(block);
        if separate_scope == SeparateScope::Yes {
            self.frames.pop();
        }
        result
    }

    fn eval_block_in_current_frame(&mut self, block: &Block) -> Result<Option<Value>, Error> {
        for statement in &block.statements {
            self.eval_statement(statement)?;
        }
        block
            .value
            .as_ref()
            .map(|expression| self.eval_expression(expression))
            .transpose()
    }

    fn eval_scoped_block(&mut self, block: &Block) -> Result<Value, Error> {
        Ok(self
            .eval_block(block, SeparateScope::Yes)?
            .unwrap_or(Value::Nil))
    }

    fn eval_expression(&mut self, expression: &Expression) -> Result<Value, Error> {
        match expression {
            Expression::Identifier(id) => self
                .resolve(id)
                .map(|slot| slot.get())
                .ok_or_else(|| Error::variable_not_found(&id.0)),
            Expression::NumberLiteral(v) => i64::try_from(v.0)
                .map(Value::Number)
                .map_err(|_| Error::number_literal_out_of_range()),
            Expression::StringLiteral(v) => Ok(Value::text(&v.0)),
            Expression::ListLiteral(v) => v.0.iter().map(|e| self.eval_expression(e)).collect(),
            Expression::BooleanLiteral(v) => Ok(Value::Boolean(v.0)),
            Expression::FunctionCall(v) => self.eval_function_call(v),
            Expression::Block(b) => self.eval_scoped_block(b),
            Expression::Lambda(v) => Ok(self.eval_lambda(v)),
            Expression::Assignment(v) => self.eval_assignment(v),
            Expression::If(v) => self.eval_if(v),
        }
    }

    fn eval_lambda(&mut self, lambda: &Lambda) -> Value {
        let captured = free_vars(lambda)
            .into_iter()
            .filter_map(|name| self.resolve_local(&name).map(|slot| (name, slot)))
            .collect();
        Value::Lambda(Rc::new(LambdaObj {
            by_reference: lambda.by_reference,
            parameters: lambda.parameters.clone(),
            body: lambda.body.clone(),
            captured,
        }))
    }

    fn eval_function_call(&mut self, function_call: &FunctionCall) -> Result<Value, Error> {
        if let Some(path) = self.include_path(function_call) {
            return self.include(path);
        }
        let function = self.eval_expression(&function_call.function)?;

        if let Value::List(list) = &function {
            let [index] = function_call.arguments.as_slice() else {
                return Err(Error::index_argument_count());
            };
            let index = self.eval_expression(index)?;
            return ops::index(list, &index);
        }

        let label = match &function_call.function {
            Expression::Identifier(id) => id.0.as_str(),
            _ => "<unknown>",
        };
        let arg_slots = function_call
            .arguments
            .iter()
            .map(|arg| self.eval_arg_slot(arg))
            .collect::<Result<_, _>>()?;
        self.call_value(label, &function, arg_slots)
    }

    fn eval_arg_slot(&mut self, arg: &Expression) -> Result<Rc<Slot>, Error> {
        if let Expression::Identifier(id) = arg {
            let slot = self
                .resolve(id)
                .ok_or_else(|| Error::variable_not_found(&id.0))?;
            return Ok(if self.is_constant(id) {
                Slot::new(slot.get())
            } else {
                slot
            });
        }
        Ok(Slot::new(self.eval_expression(arg)?))
    }

    fn include_path<'a>(&self, function_call: &'a FunctionCall) -> Option<&'a str> {
        let Expression::Identifier(callee) = &function_call.function else {
            return None;
        };
        let [Expression::StringLiteral(path)] = function_call.arguments.as_slice() else {
            return None;
        };
        (callee.0 == Builtin::Source.name() && self.resolve_local(callee).is_none())
            .then_some(path.0.as_str())
    }

    fn include(&mut self, path: &str) -> Result<Value, Error> {
        let content = read_to_string(path).map_err(|cause| Error::unreadable_file(path, &cause))?;
        let unit = parser::parse(content);
        let caller_frames = std::mem::take(&mut self.frames);
        let result = self.eval_block(&unit.block, SeparateScope::No);
        self.frames = caller_frames;
        result
            .map(|value| value.unwrap_or(Value::Nil))
            .map_err(|error| error.traced(format!("{}<builtin>", Builtin::Source.name())))
    }

    pub(crate) fn call_value(
        &mut self,
        label: &str,
        function: &Value,
        arg_slots: Vec<Rc<Slot>>,
    ) -> Result<Value, Error> {
        match function {
            Value::Builtin(builtin) => {
                let args: Vec<Value> = arg_slots.iter().map(|slot| slot.get()).collect();
                call_builtin(self, *builtin, &args)
                    .map_err(|error| error.traced(format!("{label}<builtin>")))
            }
            Value::Lambda(lambda) => self
                .call_lambda(lambda, arg_slots)
                .map_err(|error| error.traced(label)),
            _ => Err(Error::not_callable()),
        }
    }

    fn call_lambda(
        &mut self,
        lambda: &LambdaObj,
        arg_slots: Vec<Rc<Slot>>,
    ) -> Result<Value, Error> {
        if arg_slots.len() < lambda.parameters.len() {
            return Err(Error::missing_arguments(
                lambda.parameters.len(),
                arg_slots.len(),
            ));
        }
        let mut base: HashMap<_, _> = lambda.captured.iter().cloned().collect();
        for (param, slot) in lambda.parameters.iter().zip(arg_slots) {
            let bound = if lambda.by_reference {
                slot
            } else {
                Slot::new(slot.get())
            };
            base.insert(param.clone(), bound);
        }
        let caller_frames = std::mem::replace(&mut self.frames, vec![base]);
        let result = self.eval_expression(&lambda.body);
        self.frames = caller_frames;
        result
    }

    fn eval_if(&mut self, if_expression: &If) -> Result<Value, Error> {
        for cond_and_block in once(&if_expression.the_if).chain(if_expression.else_if.iter()) {
            if self.eval_expression(&cond_and_block.condition)?.boolean() == Some(true) {
                return self.eval_scoped_block(&cond_and_block.then);
            }
        }
        match &if_expression.otherwise {
            Some(otherwise) => self.eval_scoped_block(otherwise),
            None => Ok(Value::Nil),
        }
    }

    fn eval_assignment(&mut self, assignment: &Assignment) -> Result<Value, Error> {
        let Expression::Identifier(id) = &assignment.lvalue else {
            return Err(Error::invalid_assignment_target());
        };
        if self.is_constant(id) {
            return Err(Error::constant_assignment(&id.0));
        }
        let value = self.eval_expression(&assignment.rvalue)?;
        self.resolve(id)
            .ok_or_else(|| Error::undeclared_assignment(&id.0))?
            .set(value.clone());
        Ok(value)
    }

    fn eval_statement(&mut self, statement: &Statement) -> Result<(), Error> {
        match statement {
            Statement::Declaration(v) => self.eval_declaration(v),
            Statement::Expression(v) => self.eval_expression(v).map(drop),
        }
    }

    fn eval_declaration(&mut self, declaration: &Declaration) -> Result<(), Error> {
        let value = self.eval_expression(&declaration.value)?;
        self.declare(declaration.name.clone(), value)
    }
}
