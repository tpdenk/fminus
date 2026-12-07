use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{self as clif, InstBuilder};
use runtime::raw::{TAG_LAMBDA, TAG_LIST};
use runtime::Error;

use super::values::{Operand, Scratch, Tag};
use super::FunctionLowering;
use crate::abi::{CLOSURE_CODE_OFFSET, RAW_SIZE, TAG_CELL_ARGUMENT};
use crate::helpers::Helper;
use crate::ir::{Arg, Call};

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

impl FunctionLowering<'_, '_, '_> {
    pub(super) fn call(&mut self, call: &Call) -> Operand {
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
                let is_lambda =
                    self.builder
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
            &[self.context, tag, callee.payload, address, count, out, label],
        );
        self.exit_on_error(status);
    }
}
