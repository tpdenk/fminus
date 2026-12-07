use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::InstBuilder;
use runtime::raw::TAG_LIST;
use runtime::Error;

use super::values::{Operand, Scratch, Tag};
use super::FunctionLowering;
use crate::abi::{RAW_SIZE, TAG_CELL_ARGUMENT};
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
        let result = self.call_through_helper(callee, arguments, label);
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

    fn call_through_helper(&mut self, callee: Operand, arguments: Arguments, label: u64) -> Operand {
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
        self.load_entry(arguments.out())
    }
}
