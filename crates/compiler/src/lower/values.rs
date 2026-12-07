use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::I64;
use cranelift_codegen::ir::{
    self as clif, Function, InstBuilder, MemFlagsData, StackSlot, StackSlotData, StackSlotKind,
};
use cranelift_frontend::{FunctionBuilder, Variable};
use runtime::raw::{TAG_BUILTIN, TAG_NIL};
use runtime::{Builtin, Error};

use super::FunctionLowering;
use crate::abi::{
    is_counted, CELL_PAYLOAD_OFFSET, CELL_TAG_OFFSET, COUNTED_TAGS, RAW_PAYLOAD_OFFSET,
    RAW_TAG_OFFSET, REFERENCES_OFFSET, TAG_UNDECLARED,
};
use crate::helpers::Helper;
use crate::ir::{Expr, GlobalId, KnownGlobal, Local, LocalId, VarRef};

#[derive(Clone, Copy)]
pub(crate) enum Tag {
    Known(u64),
    Dynamic(clif::Value),
}

#[derive(Clone, Copy)]
pub(crate) struct Operand {
    pub(crate) tag: Tag,
    pub(crate) payload: clif::Value,
}

impl Operand {
    pub(crate) fn known(tag: u64, payload: clif::Value) -> Operand {
        Operand {
            tag: Tag::Known(tag),
            payload,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Storage {
    Value { tag: Variable, payload: Variable },
    Cell { pointer: Variable },
}

impl Storage {
    pub(crate) fn of(builder: &mut FunctionBuilder<'_>, local: &Local) -> Storage {
        if local.needs_cell() {
            Storage::Cell {
                pointer: builder.declare_var(I64),
            }
        } else {
            Storage::Value {
                tag: builder.declare_var(I64),
                payload: builder.declare_var(I64),
            }
        }
    }
}

// Invariant: the slot gets the size high_water before FunctionBuilder::finalize.
pub(crate) struct Scratch {
    slot: StackSlot,
    used: i32,
    high_water: i32,
}

impl Scratch {
    pub(crate) fn new(builder: &mut FunctionBuilder<'_>) -> Scratch {
        Scratch {
            slot: builder.create_sized_stack_slot(StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                0,
                3,
            )),
            used: 0,
            high_water: 0,
        }
    }

    pub(crate) fn allocate(&mut self, bytes: i32) -> i32 {
        let offset = self.used;
        self.used += bytes;
        self.high_water = self.high_water.max(self.used);
        offset
    }

    pub(crate) fn release(&mut self, bytes: i32) {
        self.used -= bytes;
    }

    pub(crate) fn apply(&self, function: &mut Function) {
        function.sized_stack_slots[self.slot].size = self.high_water as u32;
    }
}

impl<'p> FunctionLowering<'_, 'p, '_> {
    pub(super) fn word(&mut self, value: i64) -> clif::Value {
        self.builder.ins().iconst(I64, value)
    }

    pub(super) fn load(&mut self, address: clif::Value, offset: i32) -> clif::Value {
        self.builder
            .ins()
            .load(I64, MemFlagsData::trusted(), address, offset)
    }

    pub(super) fn store(&mut self, value: clif::Value, address: clif::Value, offset: i32) {
        self.builder
            .ins()
            .store(MemFlagsData::trusted(), value, address, offset);
    }

    pub(super) fn tag_value(&mut self, tag: Tag) -> clif::Value {
        match tag {
            Tag::Known(tag) => self.word(tag as i64),
            Tag::Dynamic(tag) => tag,
        }
    }

    pub(super) fn nil(&mut self) -> Operand {
        let payload = self.word(0);
        Operand::known(TAG_NIL, payload)
    }

    pub(super) fn call_void(&mut self, helper: Helper, arguments: &[clif::Value]) {
        let callee = self.imports.helper(self.builder.func, helper);
        self.builder.ins().call(callee, arguments);
    }

    pub(super) fn call_word(&mut self, helper: Helper, arguments: &[clif::Value]) -> clif::Value {
        let callee = self.imports.helper(self.builder.func, helper);
        let call = self.builder.ins().call(callee, arguments);
        self.builder.inst_results(call)[0]
    }

    pub(super) fn switch_sealed(&mut self, block: clif::Block) {
        self.builder.switch_to_block(block);
        self.builder.seal_block(block);
    }

    pub(super) fn guarded(&mut self, condition: clif::Value, body: impl FnOnce(&mut Self)) {
        let taken = self.builder.create_block();
        let next = self.builder.create_block();
        self.builder.ins().brif(condition, taken, &[], next, &[]);
        self.switch_sealed(taken);
        body(self);
        self.builder.ins().jump(next, &[]);
        self.switch_sealed(next);
    }

    pub(super) fn fail_if(&mut self, condition: clif::Value, error: Error) {
        let cold = self.builder.create_block();
        let next = self.builder.create_block();
        self.builder.set_cold_block(cold);
        self.builder.ins().brif(condition, cold, &[], next, &[]);
        self.switch_sealed(cold);
        let status = self.call_fail(error);
        self.builder.ins().return_(&[status]);
        self.switch_sealed(next);
    }

    pub(super) fn fail_now(&mut self, error: Error) {
        let status = self.call_fail(error);
        self.exit_on_error(status);
    }

    fn call_fail(&mut self, error: Error) -> clif::Value {
        let failure = self.environment.tables.failure(error);
        let failure = self.word(failure as i64);
        self.call_word(Helper::Fail, &[self.context, failure])
    }

    pub(super) fn exit_on_error(&mut self, status: clif::Value) {
        let next = self.builder.create_block();
        self.builder
            .ins()
            .brif(status, self.error_exit, &[], next, &[]);
        self.switch_sealed(next);
    }

    pub(super) fn retain(&mut self, operand: Operand) {
        match operand.tag {
            Tag::Known(tag) if is_counted(tag) => self.increment(operand.payload),
            Tag::Known(_) => {}
            Tag::Dynamic(tag) => {
                let counted = self.counted_bit(tag);
                self.guarded(counted, |this| this.increment(operand.payload));
            }
        }
    }

    pub(super) fn release(&mut self, operand: Operand) {
        match operand.tag {
            Tag::Known(tag) if is_counted(tag) => {
                let tag = self.word(tag as i64);
                self.drop_value(tag, operand.payload);
            }
            Tag::Known(_) => {}
            Tag::Dynamic(tag) => {
                let counted = self.counted_bit(tag);
                self.guarded(counted, |this| this.drop_value(tag, operand.payload));
            }
        }
    }

    pub(super) fn increment(&mut self, address: clif::Value) {
        let references = self.load(address, REFERENCES_OFFSET);
        let references = self.builder.ins().iadd_imm_s(references, 1);
        self.store(references, address, REFERENCES_OFFSET);
    }

    fn counted_bit(&mut self, tag: clif::Value) -> clif::Value {
        let tags = self.word(COUNTED_TAGS as i64);
        let shifted = self.builder.ins().ushr(tags, tag);
        self.builder.ins().band_imm_u(shifted, 1)
    }

    fn drop_value(&mut self, tag: clif::Value, payload: clif::Value) {
        self.decrement(payload, |this| {
            this.call_void(Helper::ValueDrop, &[tag, payload])
        });
    }

    pub(super) fn release_cell(&mut self, pointer: clif::Value) {
        self.decrement(pointer, |this| {
            this.call_void(Helper::CellRelease, &[pointer])
        });
    }

    fn decrement(&mut self, address: clif::Value, last: impl FnOnce(&mut Self)) {
        let references = self.load(address, REFERENCES_OFFSET);
        let shared = self
            .builder
            .ins()
            .icmp_imm_u(IntCC::UnsignedGreaterThan, references, 1);
        let decrement = self.builder.create_block();
        let release = self.builder.create_block();
        let next = self.builder.create_block();
        self.builder
            .ins()
            .brif(shared, decrement, &[], release, &[]);
        self.switch_sealed(decrement);
        let references = self.builder.ins().iadd_imm_s(references, -1);
        self.store(references, address, REFERENCES_OFFSET);
        self.builder.ins().jump(next, &[]);
        self.switch_sealed(release);
        last(self);
        self.builder.ins().jump(next, &[]);
        self.switch_sealed(next);
    }

    pub(super) fn scratch_address(&mut self, offset: i32) -> clif::Value {
        self.builder
            .ins()
            .stack_addr(I64, self.scratch.slot, offset)
    }

    pub(super) fn store_entry(&mut self, offset: i32, operand: Operand) {
        let tag = self.tag_value(operand.tag);
        let slot = self.scratch.slot;
        self.builder
            .ins()
            .stack_store(I64, tag, slot, offset + RAW_TAG_OFFSET);
        self.builder
            .ins()
            .stack_store(I64, operand.payload, slot, offset + RAW_PAYLOAD_OFFSET);
    }

    pub(super) fn load_entry(&mut self, offset: i32) -> Operand {
        let slot = self.scratch.slot;
        let tag = self
            .builder
            .ins()
            .stack_load(I64, I64, slot, offset + RAW_TAG_OFFSET);
        let payload = self
            .builder
            .ins()
            .stack_load(I64, I64, slot, offset + RAW_PAYLOAD_OFFSET);
        Operand {
            tag: Tag::Dynamic(tag),
            payload,
        }
    }

    fn global_name(&self, global: GlobalId) -> &'p str {
        let program = self.environment.program;
        &program.global(global).name
    }

    // Invariant: a global cell outlives all native code of its engine.
    fn global_address(&mut self, global: GlobalId) -> clif::Value {
        let cell = self.environment.globals[global.0 as usize];
        self.word(cell.expose_provenance() as i64)
    }

    fn fail_if_undeclared(&mut self, tag: clif::Value, global: GlobalId) {
        let undeclared = self
            .builder
            .ins()
            .icmp_imm_u(IntCC::Equal, tag, TAG_UNDECLARED as i64);
        self.fail_if(
            undeclared,
            Error::variable_not_found(self.global_name(global)),
        );
    }

    pub(super) fn check_declared(&mut self, var: VarRef) {
        if let VarRef::Global(global) = var {
            let cell = self.global_address(global);
            let tag = self.load(cell, CELL_TAG_OFFSET);
            self.fail_if_undeclared(tag, global);
        }
    }

    pub(super) fn cell_pointer(&mut self, var: VarRef) -> clif::Value {
        match var {
            VarRef::Local(local) => match self.storage[local.0 as usize] {
                Storage::Cell { pointer } => self.builder.use_var(pointer),
                Storage::Value { .. } => unreachable!("a local passed as binding has a cell"),
            },
            VarRef::Capture(index) => self.capture_cell(index),
            VarRef::Global(global) => self.global_address(global),
        }
    }

    pub(super) fn read(&mut self, var: VarRef) -> Operand {
        let value = self.read_raw(var, true);
        self.retain(value);
        value
    }

    pub(super) fn read_raw(&mut self, var: VarRef, check: bool) -> Operand {
        match var {
            VarRef::Local(local) => match self.storage[local.0 as usize] {
                Storage::Value { tag, payload } => Operand {
                    tag: Tag::Dynamic(self.builder.use_var(tag)),
                    payload: self.builder.use_var(payload),
                },
                Storage::Cell { pointer } => {
                    let cell = self.builder.use_var(pointer);
                    self.load_cell(cell)
                }
            },
            VarRef::Capture(index) => match self.capture_cells[index as usize] {
                Some(cell) => self.load_cell(cell),
                None => Operand {
                    tag: Tag::Dynamic(self.load_capture(index as usize, RAW_TAG_OFFSET)),
                    payload: self.load_capture(index as usize, RAW_PAYLOAD_OFFSET),
                },
            },
            VarRef::Global(global)
                if self.environment.program.known_global(global)
                    == Some(KnownGlobal::Builtin(global)) =>
            {
                let id = self.word(Builtin::ALL[global.0 as usize].id() as i64);
                Operand::known(TAG_BUILTIN, id)
            }
            VarRef::Global(global) => {
                let cell = self.global_address(global);
                let tag = self.load(cell, CELL_TAG_OFFSET);
                if check {
                    self.fail_if_undeclared(tag, global);
                }
                let payload = self.load(cell, CELL_PAYLOAD_OFFSET);
                Operand {
                    tag: Tag::Dynamic(tag),
                    payload,
                }
            }
        }
    }

    fn capture_cell(&mut self, index: u32) -> clif::Value {
        self.capture_cells[index as usize].expect("a capture that needs a cell is a cell entry")
    }

    pub(super) fn load_cell(&mut self, cell: clif::Value) -> Operand {
        let tag = self.load(cell, CELL_TAG_OFFSET);
        let payload = self.load(cell, CELL_PAYLOAD_OFFSET);
        Operand {
            tag: Tag::Dynamic(tag),
            payload,
        }
    }

    fn store_cell(&mut self, cell: clif::Value, value: Operand) {
        let tag = self.tag_value(value.tag);
        self.store(tag, cell, CELL_TAG_OFFSET);
        self.store(value.payload, cell, CELL_PAYLOAD_OFFSET);
    }

    pub(super) fn bind(&mut self, local: LocalId, value: Operand) {
        match self.storage[local.0 as usize] {
            Storage::Value { tag, payload } => {
                let tag_word = self.tag_value(value.tag);
                self.builder.def_var(tag, tag_word);
                self.builder.def_var(payload, value.payload);
            }
            Storage::Cell { .. } => {
                let tag = self.tag_value(value.tag);
                let cell = self.call_word(Helper::CellNew, &[tag, value.payload]);
                self.bind_cell(local, cell);
            }
        }
    }

    pub(super) fn bind_cell(&mut self, local: LocalId, cell: clif::Value) {
        match self.storage[local.0 as usize] {
            Storage::Cell { pointer } => self.builder.def_var(pointer, cell),
            Storage::Value { .. } => unreachable!("a reference parameter has a cell"),
        }
    }

    pub(super) fn release_local(&mut self, local: LocalId) {
        match self.storage[local.0 as usize] {
            Storage::Value { tag, payload } => {
                let value = Operand {
                    tag: Tag::Dynamic(self.builder.use_var(tag)),
                    payload: self.builder.use_var(payload),
                };
                self.release(value);
            }
            Storage::Cell { pointer } => {
                let cell = self.builder.use_var(pointer);
                self.release_cell(cell);
            }
        }
    }

    pub(super) fn declare_global(&mut self, global: GlobalId, value: Operand) {
        let cell = self.global_address(global);
        let old = self.load(cell, CELL_TAG_OFFSET);
        let declared = self
            .builder
            .ins()
            .icmp_imm_u(IntCC::NotEqual, old, TAG_UNDECLARED as i64);
        self.fail_if(declared, Error::already_declared(self.global_name(global)));
        self.store_cell(cell, value);
    }

    pub(super) fn assign(&mut self, target: VarRef, value: &Expr, needed: bool) -> Operand {
        let value = self.expr(value);
        if needed {
            self.retain(value);
        }
        let old = match target {
            VarRef::Local(local) => match self.storage[local.0 as usize] {
                Storage::Value { tag, payload } => {
                    let old = Operand {
                        tag: Tag::Dynamic(self.builder.use_var(tag)),
                        payload: self.builder.use_var(payload),
                    };
                    let tag_word = self.tag_value(value.tag);
                    self.builder.def_var(tag, tag_word);
                    self.builder.def_var(payload, value.payload);
                    old
                }
                Storage::Cell { pointer } => {
                    let cell = self.builder.use_var(pointer);
                    self.replace_cell(cell, value)
                }
            },
            VarRef::Capture(index) => {
                let cell = self.capture_cell(index);
                self.replace_cell(cell, value)
            }
            VarRef::Global(global) => {
                let cell = self.global_address(global);
                let tag = self.load(cell, CELL_TAG_OFFSET);
                let undeclared =
                    self.builder
                        .ins()
                        .icmp_imm_u(IntCC::Equal, tag, TAG_UNDECLARED as i64);
                self.fail_if(
                    undeclared,
                    Error::undeclared_assignment(self.global_name(global)),
                );
                self.replace_cell(cell, value)
            }
        };
        self.release(old);
        if needed {
            value
        } else {
            self.nil()
        }
    }

    fn replace_cell(&mut self, cell: clif::Value, value: Operand) -> Operand {
        let old = self.load_cell(cell);
        self.store_cell(cell, value);
        old
    }
}
