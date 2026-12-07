use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::I64;
use cranelift_codegen::ir::{self as clif, BlockArg, InstBuilder};
use runtime::raw::{
    FALSE_WORD, TAG_BOOLEAN, TAG_BUILTIN, TAG_LAMBDA, TAG_LIST, TAG_NUMBER, TRUE_WORD,
};
use runtime::{Builtin, Error};

use super::values::{Operand, Scratch, Tag};
use super::FunctionLowering;
use crate::abi::{CLOSURE_CODE_OFFSET, RAW_SIZE, TAG_CELL_ARGUMENT};
use crate::helpers::Helper;
use crate::ir::{Arg, Call, Expr, GlobalId, KnownGlobal, LambdaId, VarRef};

#[derive(Clone, Copy)]
struct Arguments {
    base: i32,
    count: usize,
}

impl Arguments {
    fn allocate(scratch: &mut Scratch, count: usize) -> Arguments {
        let base = scratch.allocate(Self::bytes_for(count));
        Arguments { base, count }
    }

    fn bytes_for(count: usize) -> i32 {
        RAW_SIZE * (count as i32 + 1)
    }

    fn entry(self, index: usize) -> i32 {
        self.base + RAW_SIZE * index as i32
    }

    fn out(self) -> i32 {
        self.entry(self.count)
    }

    fn release(self, scratch: &mut Scratch) {
        scratch.release(Self::bytes_for(self.count));
    }
}

#[derive(Clone, Copy)]
enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Less,
    Greater,
    Equals,
}

impl Operator {
    fn of(builtin: Builtin) -> Option<Operator> {
        match builtin {
            Builtin::Add => Some(Operator::Add),
            Builtin::Subtract => Some(Operator::Subtract),
            Builtin::Multiply => Some(Operator::Multiply),
            Builtin::Divide => Some(Operator::Divide),
            Builtin::Less => Some(Operator::Less),
            Builtin::Greater => Some(Operator::Greater),
            Builtin::Equals => Some(Operator::Equals),
            _ => None,
        }
    }

    fn is_arithmetic(self) -> bool {
        matches!(
            self,
            Operator::Add | Operator::Subtract | Operator::Multiply | Operator::Divide
        )
    }

    fn result_tag(self) -> u64 {
        if self.is_arithmetic() {
            TAG_NUMBER
        } else {
            TAG_BOOLEAN
        }
    }
}

#[derive(Clone, Copy)]
enum Fast {
    Always,
    Never,
    When(clif::Value),
}

#[derive(Clone, Copy)]
enum Pending {
    Owned(Operand),
    Borrowed(VarRef),
}

fn is_immediate(tag: u64) -> bool {
    tag == TAG_NUMBER || tag == TAG_BOOLEAN
}

impl FunctionLowering<'_, '_, '_> {
    pub(super) fn call(&mut self, call: &Call) -> Operand {
        if let Expr::Var(VarRef::Global(global)) = call.callee {
            match self.environment.program.known_global(global) {
                Some(KnownGlobal::Builtin(builtin)) => {
                    return self.builtin_call(call, global, builtin)
                }
                Some(KnownGlobal::Lambda(lambda)) => return self.lambda_call(call, global, lambda),
                None => {}
            }
        }
        self.dynamic_call(call)
    }

    fn dynamic_call(&mut self, call: &Call) -> Operand {
        let callee = self.expr(&call.callee);
        if call.args.len() != 1 {
            self.reject_list_callee(callee.tag);
        }
        let arguments = self.arguments(&call.args);
        let label = self.environment.tables.label(&call.label);
        self.dispatch(callee, arguments, label);
        let result = self.load_entry(arguments.out());
        self.release(callee);
        arguments.release(&mut self.scratch);
        result
    }

    fn lambda_call(&mut self, call: &Call, global: GlobalId, lambda: LambdaId) -> Operand {
        self.check_declared(VarRef::Global(global));
        let arguments = self.arguments(&call.args);
        let label = self.environment.tables.label(&call.label);
        let function = self.environment.lambda_functions[lambda.0 as usize];
        let callee = self.imports.entry(self.builder.func, function);
        let closure = self.word(0);
        let address = self.scratch_address(arguments.base);
        let count = self.word(arguments.count as i64);
        let out = self.scratch_address(arguments.out());
        let call = self
            .builder
            .ins()
            .call(callee, &[self.context, closure, address, count, out]);
        let status = self.builder.inst_results(call)[0];
        self.trace_on_error(status, label);
        let result = self.load_entry(arguments.out());
        arguments.release(&mut self.scratch);
        result
    }

    fn builtin_call(&mut self, call: &Call, global: GlobalId, builtin: GlobalId) -> Operand {
        if global != builtin {
            self.check_declared(VarRef::Global(global));
        }
        let builtin = Builtin::ALL[builtin.0 as usize];
        if let (Some(operator), [left, right]) = (Operator::of(builtin), call.args.as_slice()) {
            return self.operator_call(operator, builtin, [left, right], &call.label);
        }
        let arguments = self.arguments(&call.args);
        let result = self.call_builtin_through_helper(builtin, arguments, &call.label);
        arguments.release(&mut self.scratch);
        result
    }

    fn call_builtin_through_helper(
        &mut self,
        builtin: Builtin,
        arguments: Arguments,
        label: &str,
    ) -> Operand {
        let id = self.word(builtin.id() as i64);
        let label = self.environment.tables.label(label);
        self.call_through_helper(Operand::known(TAG_BUILTIN, id), arguments, label);
        self.load_entry(arguments.out())
    }

    fn operator_call(
        &mut self,
        operator: Operator,
        builtin: Builtin,
        args: [&Arg; 2],
        label: &str,
    ) -> Operand {
        let pending = args.map(|arg| match arg {
            Arg::Value(value) => Pending::Owned(self.expr(value)),
            Arg::Binding(var) | Arg::LateRead(var) => {
                self.check_declared(*var);
                Pending::Borrowed(*var)
            }
        });
        let operands = pending.map(|operand| match operand {
            Pending::Owned(value) => value,
            Pending::Borrowed(var) => self.read_raw(var, false),
        });
        let [left, right] = operands;
        let fast = self.fast_condition(operator, left.tag, right.tag);
        let joined = self.builder.create_block();
        let result = self.builder.append_block_param(joined, I64);
        let slow = self.builder.create_block();
        match fast {
            Fast::Always => {}
            Fast::Never => {
                self.builder.ins().jump(slow, &[]);
            }
            Fast::When(condition) => {
                let inline = self.builder.create_block();
                self.builder.ins().brif(condition, inline, &[], slow, &[]);
                self.switch_sealed(inline);
            }
        }
        if !matches!(fast, Fast::Never) {
            self.inline_operator(operator, left.payload, right.payload, slow, joined);
        }
        if operator.is_arithmetic() || !matches!(fast, Fast::Always) {
            self.switch_sealed(slow);
            let arguments = Arguments::allocate(&mut self.scratch, 2);
            for (index, (operand, pending)) in operands.into_iter().zip(pending).enumerate() {
                if let Pending::Borrowed(_) = pending {
                    self.retain(operand);
                }
                self.store_entry(arguments.entry(index), operand);
            }
            let value = self.call_builtin_through_helper(builtin, arguments, label);
            arguments.release(&mut self.scratch);
            self.builder
                .ins()
                .jump(joined, &[BlockArg::Value(value.payload)]);
        }
        self.switch_sealed(joined);
        Operand::known(operator.result_tag(), result)
    }

    fn fast_condition(&mut self, operator: Operator, left: Tag, right: Tag) -> Fast {
        if let Operator::Equals = operator {
            return match (left, right) {
                (Tag::Known(left), Tag::Known(right)) if left == right && is_immediate(left) => {
                    Fast::Always
                }
                (Tag::Known(_), Tag::Known(_)) => Fast::Never,
                (Tag::Known(known), Tag::Dynamic(tag)) | (Tag::Dynamic(tag), Tag::Known(known)) => {
                    if is_immediate(known) {
                        Fast::When(
                            self.builder
                                .ins()
                                .icmp_imm_u(IntCC::Equal, tag, known as i64),
                        )
                    } else {
                        Fast::Never
                    }
                }
                (Tag::Dynamic(left), Tag::Dynamic(right)) => {
                    let same = self.builder.ins().icmp(IntCC::Equal, left, right);
                    let shifted = self.builder.ins().iadd_imm_s(left, -(TAG_NUMBER as i64));
                    let immediate =
                        self.builder
                            .ins()
                            .icmp_imm_u(IntCC::UnsignedLessThan, shifted, 2);
                    Fast::When(self.builder.ins().band(same, immediate))
                }
            };
        }
        let left = self.is_number(left);
        let right = self.is_number(right);
        match (left, right) {
            (Fast::Never, _) | (_, Fast::Never) => Fast::Never,
            (Fast::Always, other) | (other, Fast::Always) => other,
            (Fast::When(left), Fast::When(right)) => {
                Fast::When(self.builder.ins().band(left, right))
            }
        }
    }

    fn is_number(&mut self, tag: Tag) -> Fast {
        match tag {
            Tag::Known(TAG_NUMBER) => Fast::Always,
            Tag::Known(_) => Fast::Never,
            Tag::Dynamic(tag) => Fast::When(self.builder.ins().icmp_imm_u(
                IntCC::Equal,
                tag,
                TAG_NUMBER as i64,
            )),
        }
    }

    fn inline_operator(
        &mut self,
        operator: Operator,
        left: clif::Value,
        right: clif::Value,
        slow: clif::Block,
        joined: clif::Block,
    ) {
        match operator {
            Operator::Add => {
                let sum = self.builder.ins().iadd(left, right);
                let left_sign = self.builder.ins().bxor(left, sum);
                let right_sign = self.builder.ins().bxor(right, sum);
                let both = self.builder.ins().band(left_sign, right_sign);
                let overflow = self
                    .builder
                    .ins()
                    .icmp_imm_s(IntCC::SignedLessThan, both, 0);
                self.join_unless(overflow, slow, joined, sum);
            }
            Operator::Subtract => {
                let difference = self.builder.ins().isub(left, right);
                let operands = self.builder.ins().bxor(left, right);
                let result = self.builder.ins().bxor(left, difference);
                let both = self.builder.ins().band(operands, result);
                let overflow = self
                    .builder
                    .ins()
                    .icmp_imm_s(IntCC::SignedLessThan, both, 0);
                self.join_unless(overflow, slow, joined, difference);
            }
            Operator::Multiply => {
                let low = self.builder.ins().imul(left, right);
                let high = self.builder.ins().smulhi(left, right);
                let sign = self.builder.ins().sshr_imm_u(low, 63);
                let overflow = self.builder.ins().icmp(IntCC::NotEqual, high, sign);
                self.join_unless(overflow, slow, joined, low);
            }
            Operator::Divide => {
                let zero = self.builder.ins().icmp_imm_u(IntCC::Equal, right, 0);
                let minus_one = self.builder.ins().icmp_imm_s(IntCC::Equal, right, -1);
                let special = self.builder.ins().bor(zero, minus_one);
                let divide = self.builder.create_block();
                self.builder.ins().brif(special, slow, &[], divide, &[]);
                self.switch_sealed(divide);
                let quotient = self.builder.ins().sdiv(left, right);
                self.builder
                    .ins()
                    .jump(joined, &[BlockArg::Value(quotient)]);
            }
            Operator::Less | Operator::Greater | Operator::Equals => {
                let condition = match operator {
                    Operator::Less => IntCC::SignedLessThan,
                    Operator::Greater => IntCC::SignedGreaterThan,
                    _ => IntCC::Equal,
                };
                let holds = self.builder.ins().icmp(condition, left, right);
                let true_word = self.word(TRUE_WORD as i64);
                let false_word = self.word(FALSE_WORD as i64);
                let value = self.builder.ins().select(holds, true_word, false_word);
                self.builder.ins().jump(joined, &[BlockArg::Value(value)]);
            }
        }
    }

    fn join_unless(
        &mut self,
        overflow: clif::Value,
        slow: clif::Block,
        joined: clif::Block,
        value: clif::Value,
    ) {
        self.builder
            .ins()
            .brif(overflow, slow, &[], joined, &[BlockArg::Value(value)]);
    }

    fn reject_list_callee(&mut self, tag: Tag) {
        match tag {
            Tag::Known(TAG_LIST) => self.fail_now(Error::index_argument_count()),
            Tag::Known(_) => {}
            Tag::Dynamic(tag) => {
                let is_list = self
                    .builder
                    .ins()
                    .icmp_imm_u(IntCC::Equal, tag, TAG_LIST as i64);
                self.fail_if(is_list, Error::index_argument_count());
            }
        }
    }

    fn arguments(&mut self, args: &[Arg]) -> Arguments {
        let arguments = Arguments::allocate(&mut self.scratch, args.len());
        for (index, arg) in args.iter().enumerate() {
            match arg {
                Arg::Value(value) => {
                    let value = self.expr(value);
                    self.store_entry(arguments.entry(index), value);
                }
                Arg::Binding(var) => {
                    self.check_declared(*var);
                    let cell = self.cell_pointer(*var);
                    self.store_entry(
                        arguments.entry(index),
                        Operand::known(TAG_CELL_ARGUMENT, cell),
                    );
                }
                Arg::LateRead(var) => self.check_declared(*var),
            }
        }
        for (index, arg) in args.iter().enumerate() {
            if let Arg::LateRead(var) = arg {
                let value = self.read_raw(*var, false);
                self.retain(value);
                self.store_entry(arguments.entry(index), value);
            }
        }
        arguments
    }

    fn dispatch(&mut self, callee: Operand, arguments: Arguments, label: u64) {
        match callee.tag {
            Tag::Known(TAG_LAMBDA) => self.call_closure(callee.payload, arguments, label),
            Tag::Known(_) => self.call_through_helper(callee, arguments, label),
            Tag::Dynamic(tag) => {
                let is_lambda = self
                    .builder
                    .ins()
                    .icmp_imm_u(IntCC::Equal, tag, TAG_LAMBDA as i64);
                let direct = self.builder.create_block();
                let slow = self.builder.create_block();
                let joined = self.builder.create_block();
                self.builder.ins().brif(is_lambda, direct, &[], slow, &[]);
                self.switch_sealed(direct);
                self.call_closure(callee.payload, arguments, label);
                self.builder.ins().jump(joined, &[]);
                self.switch_sealed(slow);
                self.call_through_helper(callee, arguments, label);
                self.builder.ins().jump(joined, &[]);
                self.switch_sealed(joined);
            }
        }
    }

    fn call_closure(&mut self, closure: clif::Value, arguments: Arguments, label: u64) {
        let code = self.load(closure, CLOSURE_CODE_OFFSET);
        let signature = self.imports.entry_signature(self.builder.func);
        let address = self.scratch_address(arguments.base);
        let count = self.word(arguments.count as i64);
        let out = self.scratch_address(arguments.out());
        let call = self.builder.ins().call_indirect(
            signature,
            code,
            &[self.context, closure, address, count, out],
        );
        let status = self.builder.inst_results(call)[0];
        self.trace_on_error(status, label);
    }

    fn trace_on_error(&mut self, status: clif::Value, label: u64) {
        let failed = self.builder.create_block();
        let next = self.builder.create_block();
        self.builder.set_cold_block(failed);
        self.builder.ins().brif(status, failed, &[], next, &[]);
        self.switch_sealed(failed);
        let label = self.word(label as i64);
        self.call_void(Helper::TracePush, &[self.context, label]);
        self.builder.ins().jump(self.error_exit, &[]);
        self.switch_sealed(next);
    }

    fn call_through_helper(&mut self, callee: Operand, arguments: Arguments, label: u64) {
        let tag = self.tag_value(callee.tag);
        let address = self.scratch_address(arguments.base);
        let count = self.word(arguments.count as i64);
        let out = self.scratch_address(arguments.out());
        let label = self.word(label as i64);
        let status = self.call_word(
            Helper::Call,
            &[
                self.context,
                tag,
                callee.payload,
                address,
                count,
                out,
                label,
            ],
        );
        self.exit_on_error(status);
    }
}
