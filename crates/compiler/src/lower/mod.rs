mod calls;
mod values;

use std::collections::HashMap;

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::{I64, I8};
use cranelift_codegen::ir::{self as clif, BlockArg, InstBuilder};
use cranelift_frontend::FunctionBuilder;
use runtime::raw::{FALSE_WORD, TAG_BOOLEAN, TAG_LIST, TAG_NUMBER, TAG_STRING, TRUE_WORD};
use runtime::{Error, RawValue, Vector};

use crate::abi::{
    NativeValue, VariableCell, RAW_PAYLOAD_OFFSET, RAW_SIZE, RAW_TAG_OFFSET, STATUS_ERROR,
    STATUS_OK,
};
use crate::helpers::Helper;
use crate::ir::{self, Expr, Failure, Local, LocalId, Program, Statement, Unit};
use crate::jit::Imports;

use values::{Operand, Scratch, Storage, Tag};

#[derive(Default)]
pub(crate) struct Tables {
    pub(crate) constants: Vec<RawValue>,
    pub(crate) labels: Vec<String>,
    pub(crate) failures: Vec<Error>,
    label_ids: HashMap<String, u64>,
    failure_ids: HashMap<String, u64>,
    text_payloads: HashMap<String, u64>,
    empty_list: Option<u64>,
}

impl Tables {
    fn label(&mut self, label: &str) -> u64 {
        if let Some(&id) = self.label_ids.get(label) {
            return id;
        }
        let id = self.labels.len() as u64;
        self.label_ids.insert(label.to_owned(), id);
        self.labels.push(label.to_owned());
        id
    }

    fn failure(&mut self, error: Error) -> u64 {
        if let Some(&id) = self.failure_ids.get(&error.message) {
            return id;
        }
        let id = self.failures.len() as u64;
        self.failure_ids.insert(error.message.clone(), id);
        self.failures.push(error);
        id
    }

    fn text(&mut self, text: &str) -> u64 {
        if let Some(&payload) = self.text_payloads.get(text) {
            return payload;
        }
        let raw = NativeValue::text(text).into_raw();
        self.constants.push(raw);
        self.text_payloads.insert(text.to_owned(), raw.payload);
        raw.payload
    }

    fn empty_list(&mut self) -> u64 {
        *self.empty_list.get_or_insert_with(|| {
            let raw = NativeValue::from(Vector::new()).into_raw();
            self.constants.push(raw);
            raw.payload
        })
    }
}

pub(crate) struct Environment<'a> {
    pub(crate) program: &'a Program,
    pub(crate) globals: &'a [*mut VariableCell],
    pub(crate) tables: &'a mut Tables,
}

struct FunctionLowering<'l, 'p, 'j> {
    environment: &'l mut Environment<'p>,
    imports: &'l mut Imports<'j>,
    builder: FunctionBuilder<'l>,
    context: clif::Value,
    out: clif::Value,
    storage: Vec<Storage>,
    scratch: Scratch,
    error_exit: clif::Block,
}

pub(crate) fn lower_unit(
    environment: &mut Environment<'_>,
    imports: &mut Imports<'_>,
    builder: FunctionBuilder<'_>,
    unit: &Unit,
) {
    let mut lowering = FunctionLowering::new(environment, imports, builder, &unit.locals);
    let result = lowering.block(&unit.body);
    lowering.finish(result);
}

fn failure_error(failure: &Failure) -> Error {
    match failure {
        Failure::AlreadyDeclared(name) => Error::already_declared(name),
        Failure::InvalidAssignmentTarget => Error::invalid_assignment_target(),
        Failure::NumberLiteralOutOfRange => Error::number_literal_out_of_range(),
        Failure::ConstantAssignment(name) => Error::constant_assignment(name),
        Failure::Include(message) => Error::new(message.clone()),
    }
}

impl<'l, 'p, 'j> FunctionLowering<'l, 'p, 'j> {
    fn new(
        environment: &'l mut Environment<'p>,
        imports: &'l mut Imports<'j>,
        mut builder: FunctionBuilder<'l>,
        locals: &[Local],
    ) -> Self {
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        builder.seal_block(entry);
        let context = builder.block_params(entry)[0];
        let out = builder.block_params(entry)[4];
        let error_exit = builder.create_block();
        builder.set_cold_block(error_exit);
        let storage = locals
            .iter()
            .map(|local| Storage::of(&mut builder, local))
            .collect();
        let scratch = Scratch::new(&mut builder);
        FunctionLowering {
            environment,
            imports,
            builder,
            context,
            out,
            storage,
            scratch,
            error_exit,
        }
    }

    fn finish(mut self, result: Operand) {
        let tag = self.tag_value(result.tag);
        self.store(tag, self.out, RAW_TAG_OFFSET);
        self.store(result.payload, self.out, RAW_PAYLOAD_OFFSET);
        let status = self.word(STATUS_OK as i64);
        self.builder.ins().return_(&[status]);
        self.switch_sealed(self.error_exit);
        let status = self.word(STATUS_ERROR as i64);
        self.builder.ins().return_(&[status]);
        self.scratch.apply(self.builder.func);
        let config = self.imports.target_config();
        self.builder.finalize(config);
    }

    fn block(&mut self, block: &ir::Block) -> Operand {
        let mut declared = Vec::new();
        for statement in &block.statements {
            self.statement(statement, &mut declared);
        }
        let result = match &block.value {
            Some(value) => self.expr(value),
            None => self.nil(),
        };
        for &local in declared.iter().rev() {
            self.release_local(local);
        }
        result
    }

    fn statement(&mut self, statement: &Statement, declared: &mut Vec<LocalId>) {
        match statement {
            Statement::DeclareLocal { local, value } => {
                let value = self.expr(value);
                self.bind(*local, value);
                declared.push(*local);
            }
            Statement::DeclareGlobal { global, value } => {
                let value = self.expr(value);
                self.declare_global(*global, value);
            }
            Statement::Expr(Expr::Assign { target, value }) => {
                self.assign(*target, value, false);
            }
            Statement::Expr(expr) => {
                let value = self.expr(expr);
                self.release(value);
            }
        }
    }

    fn expr(&mut self, expr: &Expr) -> Operand {
        match expr {
            Expr::Number(number) => {
                let payload = self.word(*number);
                Operand::known(TAG_NUMBER, payload)
            }
            Expr::Boolean(value) => {
                let word = if *value { TRUE_WORD } else { FALSE_WORD };
                let payload = self.word(word as i64);
                Operand::known(TAG_BOOLEAN, payload)
            }
            Expr::String(text) => {
                let payload = self.environment.tables.text(text);
                self.constant(TAG_STRING, payload)
            }
            Expr::List(elements) if elements.is_empty() => {
                let payload = self.environment.tables.empty_list();
                self.constant(TAG_LIST, payload)
            }
            Expr::List(elements) => self.list(elements),
            Expr::Var(var) => self.read(*var),
            Expr::Assign { target, value } => self.assign(*target, value, true),
            Expr::Block(block) => self.block(block),
            Expr::If(expression) => self.if_expression(expression),
            Expr::Fail(failure) => {
                self.fail_now(failure_error(failure));
                self.nil()
            }
            Expr::Call(call) => self.call(call),
            Expr::Lambda(_) => self.unsupported("lambda"),
            Expr::Include(_) => self.unsupported("include"),
        }
    }

    fn unsupported(&mut self, node: &str) -> Operand {
        self.fail_now(Error::new(format!(
            "internal compiler error: no lowering for {node} yet"
        )));
        self.nil()
    }

    fn constant(&mut self, tag: u64, payload: u64) -> Operand {
        let payload = self.word(payload as i64);
        let operand = Operand::known(tag, payload);
        self.retain(operand);
        operand
    }

    fn list(&mut self, elements: &[Expr]) -> Operand {
        let bytes = RAW_SIZE * elements.len() as i32;
        let base = self.scratch.allocate(bytes);
        for (index, element) in elements.iter().enumerate() {
            let value = self.expr(element);
            self.store_entry(base + RAW_SIZE * index as i32, value);
        }
        let address = self.scratch_address(base);
        let count = self.word(elements.len() as i64);
        let payload = self.call_word(Helper::ListNew, &[address, count]);
        self.scratch.release(bytes);
        Operand::known(TAG_LIST, payload)
    }

    fn if_expression(&mut self, expression: &ir::If) -> Operand {
        let merge = self.builder.create_block();
        let tag = self.builder.append_block_param(merge, I64);
        let payload = self.builder.append_block_param(merge, I64);
        for branch in &expression.branches {
            let condition = self.expr(&branch.condition);
            let taken = self.is_true(condition);
            self.release(condition);
            let then = self.builder.create_block();
            let next = self.builder.create_block();
            self.builder.ins().brif(taken, then, &[], next, &[]);
            self.switch_sealed(then);
            let value = self.block(&branch.then);
            self.jump_with(merge, value);
            self.switch_sealed(next);
        }
        let value = match &expression.otherwise {
            Some(block) => self.block(block),
            None => self.nil(),
        };
        self.jump_with(merge, value);
        self.switch_sealed(merge);
        Operand {
            tag: Tag::Dynamic(tag),
            payload,
        }
    }

    fn is_true(&mut self, operand: Operand) -> clif::Value {
        match operand.tag {
            Tag::Known(TAG_BOOLEAN) => self.builder.ins().icmp_imm_u(
                IntCC::Equal,
                operand.payload,
                TRUE_WORD as i64,
            ),
            Tag::Known(_) => self.builder.ins().iconst(I8, 0),
            Tag::Dynamic(tag) => {
                let boolean = self
                    .builder
                    .ins()
                    .icmp_imm_u(IntCC::Equal, tag, TAG_BOOLEAN as i64);
                let truth =
                    self.builder
                        .ins()
                        .icmp_imm_u(IntCC::Equal, operand.payload, TRUE_WORD as i64);
                self.builder.ins().band(boolean, truth)
            }
        }
    }

    fn jump_with(&mut self, block: clif::Block, value: Operand) {
        let tag = self.tag_value(value.tag);
        self.builder.ins().jump(
            block,
            &[BlockArg::Value(tag), BlockArg::Value(value.payload)],
        );
    }
}
