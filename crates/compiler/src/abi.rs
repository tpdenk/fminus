use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use std::cell::Cell;
use std::marker::PhantomData;
use std::mem::{offset_of, size_of, ManuallyDrop};
use std::num::NonZeroUsize;

use runtime::raw::{TAG_BUILTIN, TAG_LAMBDA, TAG_LIST, TAG_STRING};
use runtime::{LambdaWord, RawValue, Value};

use crate::engine::Context;

pub(crate) const TAG_CELL_ARGUMENT: u64 = 16;
pub(crate) const TAG_UNDECLARED: u64 = 17;
pub(crate) const COUNTED_TAGS: u64 = 1 << TAG_STRING | 1 << TAG_LIST | 1 << TAG_LAMBDA;

pub(crate) const STATUS_OK: u64 = 0;
pub(crate) const STATUS_ERROR: u64 = 1;

// SAFETY: an implementor is exactly 64 bits wide, and the platform C ABI passes it as one integer word.
#[allow(clippy::missing_safety_doc)]
pub(crate) unsafe trait AbiWord {}
unsafe impl AbiWord for u64 {}
unsafe impl<T> AbiWord for *const T {}
unsafe impl<T> AbiWord for *mut T {}
pub(crate) const fn assert_word<T: AbiWord>() {}

// ABI: native code reads and writes these fields at REFERENCES_OFFSET, CELL_TAG_OFFSET and CELL_PAYLOAD_OFFSET. The cell owns one reference to its value.
#[repr(C)]
pub(crate) struct VariableCell {
    pub(crate) references: Cell<u64>,
    pub(crate) value: Cell<RawValue>,
}

// ABI: the callee consumes each value entry of arguments and borrows each cell entry. On STATUS_OK out holds one owned value. On STATUS_ERROR the context holds the error and out is not valid. out does not overlap arguments.
pub(crate) type EntryPoint = unsafe extern "C" fn(
    context: *const Context,
    closure: *const ClosureHeader,
    arguments: *mut RawValue,
    argument_count: u64,
    out: *mut RawValue,
) -> u64;

// ABI: capture_count raw entries follow the header at CLOSURE_CAPTURES_OFFSET. A cell entry owns one cell reference, a value entry owns one value reference. The entries never change after creation.
#[repr(C)]
pub(crate) struct ClosureHeader {
    pub(crate) references: Cell<u64>,
    pub(crate) code: EntryPoint,
    pub(crate) capture_count: u64,
}

#[repr(transparent)]
pub(crate) struct ClosureRef {
    address: NonZeroUsize,
    owner: PhantomData<*const ClosureHeader>,
}

pub(crate) type NativeValue = Value<ClosureRef>;

pub(crate) const RAW_SIZE: i32 = size_of::<RawValue>() as i32;
pub(crate) const RAW_TAG_OFFSET: i32 = offset_of!(RawValue, tag) as i32;
pub(crate) const RAW_PAYLOAD_OFFSET: i32 = offset_of!(RawValue, payload) as i32;
pub(crate) const REFERENCES_OFFSET: i32 = runtime::raw::REFERENCE_COUNT_OFFSET as i32;
pub(crate) const CELL_TAG_OFFSET: i32 =
    (offset_of!(VariableCell, value) + offset_of!(RawValue, tag)) as i32;
pub(crate) const CELL_PAYLOAD_OFFSET: i32 =
    (offset_of!(VariableCell, value) + offset_of!(RawValue, payload)) as i32;
pub(crate) const CLOSURE_CODE_OFFSET: i32 = offset_of!(ClosureHeader, code) as i32;
pub(crate) const CLOSURE_CAPTURES_OFFSET: i32 = size_of::<ClosureHeader>() as i32;

const _: () = assert!(size_of::<usize>() == 8 && size_of::<EntryPoint>() == 8);
const _: () = assert!(RAW_SIZE == 16 && RAW_TAG_OFFSET == 0 && RAW_PAYLOAD_OFFSET == 8);
const _: () =
    assert!(offset_of!(VariableCell, references) == runtime::raw::REFERENCE_COUNT_OFFSET);
const _: () =
    assert!(offset_of!(ClosureHeader, references) == runtime::raw::REFERENCE_COUNT_OFFSET);
const _: () = assert!(CLOSURE_CAPTURES_OFFSET == 24 && TAG_BUILTIN < 16 && COUNTED_TAGS == 0x58);

pub(crate) fn is_counted(tag: u64) -> bool {
    tag < u64::BITS as u64 && (COUNTED_TAGS >> tag) & 1 == 1
}

pub(crate) fn cell_at(word: u64) -> *mut VariableCell {
    std::ptr::with_exposed_provenance_mut(word as usize)
}

pub(crate) unsafe fn retained(raw: RawValue) -> RawValue {
    let value = ManuallyDrop::new(NativeValue::from_raw(raw));
    NativeValue::clone(&value).into_raw()
}

fn closure_layout(capture_count: usize) -> Layout {
    Layout::from_size_align(
        CLOSURE_CAPTURES_OFFSET as usize + size_of::<RawValue>() * capture_count,
        align_of::<ClosureHeader>(),
    )
    .expect("a closure layout fits the address space")
}

unsafe fn capture_slots(header: *mut ClosureHeader) -> *mut RawValue {
    header.add(1).cast::<RawValue>()
}

impl VariableCell {
    pub(crate) fn allocate(value: RawValue) -> *mut VariableCell {
        let cell = Box::into_raw(Box::new(VariableCell {
            references: Cell::new(1),
            value: Cell::new(value),
        }));
        std::ptr::with_exposed_provenance_mut(cell.expose_provenance())
    }

    pub(crate) unsafe fn retain(cell: *mut VariableCell) {
        let references = &(*cell).references;
        references.set(references.get() + 1);
    }

    pub(crate) unsafe fn release(cell: *mut VariableCell) {
        let references = &(*cell).references;
        let remaining = references.get() - 1;
        if remaining > 0 {
            references.set(remaining);
            return;
        }
        let value = (*cell).value.get();
        // SAFETY: the count is zero, so no other owner can reach this allocation.
        drop(Box::from_raw(cell));
        if value.tag != TAG_UNDECLARED {
            drop(NativeValue::from_raw(value));
        }
    }
}

impl ClosureRef {
    pub(crate) unsafe fn allocate(
        code: EntryPoint,
        captures: *const RawValue,
        capture_count: usize,
    ) -> ClosureRef {
        let layout = closure_layout(capture_count);
        let Some(address) = NonZeroUsize::new(alloc(layout).expose_provenance()) else {
            handle_alloc_error(layout)
        };
        let header: *mut ClosureHeader = std::ptr::with_exposed_provenance_mut(address.get());
        header.write(ClosureHeader {
            references: Cell::new(1),
            code,
            capture_count: capture_count as u64,
        });
        let slots = capture_slots(header);
        for index in 0..capture_count {
            let entry = captures.add(index).read();
            if entry.tag == TAG_CELL_ARGUMENT {
                VariableCell::retain(cell_at(entry.payload));
            }
            slots.add(index).write(entry);
        }
        ClosureRef {
            address,
            owner: PhantomData,
        }
    }

    pub(crate) fn header(&self) -> *mut ClosureHeader {
        std::ptr::with_exposed_provenance_mut(self.address.get())
    }
}

impl Clone for ClosureRef {
    fn clone(&self) -> Self {
        let references = unsafe { &(*self.header()).references };
        references.set(references.get() + 1);
        ClosureRef {
            address: self.address,
            owner: PhantomData,
        }
    }
}

impl Drop for ClosureRef {
    fn drop(&mut self) {
        let header = self.header();
        unsafe {
            let references = &(*header).references;
            let remaining = references.get() - 1;
            if remaining > 0 {
                references.set(remaining);
                return;
            }
            let capture_count = (*header).capture_count as usize;
            let slots = capture_slots(header);
            for index in 0..capture_count {
                let entry = slots.add(index).read();
                if entry.tag == TAG_CELL_ARGUMENT {
                    VariableCell::release(cell_at(entry.payload));
                } else {
                    drop(NativeValue::from_raw(entry));
                }
            }
            // SAFETY: the count is zero, so no other owner can reach this allocation.
            dealloc(header.cast::<u8>(), closure_layout(capture_count));
        }
    }
}

// SAFETY: ClosureRef is one address word, and from_word takes back the reference that into_word gave away.
unsafe impl LambdaWord for ClosureRef {
    fn into_word(self) -> u64 {
        ManuallyDrop::new(self).address.get() as u64
    }

    unsafe fn from_word(word: u64) -> Self {
        ClosureRef {
            address: NonZeroUsize::new_unchecked(word as usize),
            owner: PhantomData,
        }
    }
}

#[cfg(test)]
mod tests {
    use runtime::raw::{TAG_BOOLEAN, TAG_NIL, TAG_NUMBER};
    use runtime::{Builtin, Vector};

    use super::*;

    unsafe extern "C" fn never_called(
        _: *const Context,
        _: *const ClosureHeader,
        _: *mut RawValue,
        _: u64,
        _: *mut RawValue,
    ) -> u64 {
        STATUS_ERROR
    }

    fn tag_of(value: NativeValue) -> u64 {
        let raw = value.into_raw();
        drop(unsafe { NativeValue::from_raw(raw) });
        raw.tag
    }

    #[test]
    fn runtime_tags_match_the_imported_constants() {
        assert_eq!(tag_of(NativeValue::Nil), TAG_NIL);
        assert_eq!(tag_of(NativeValue::Number(-1)), TAG_NUMBER);
        assert_eq!(tag_of(NativeValue::Boolean(true)), TAG_BOOLEAN);
        assert_eq!(tag_of(NativeValue::text("t")), TAG_STRING);
        assert_eq!(tag_of(NativeValue::from(Vector::new())), TAG_LIST);
        assert_eq!(tag_of(NativeValue::Builtin(Builtin::Each)), TAG_BUILTIN);
        let closure = unsafe { ClosureRef::allocate(never_called, std::ptr::null(), 0) };
        assert_eq!(tag_of(NativeValue::Lambda(closure)), TAG_LAMBDA);
    }

    #[test]
    fn closure_slots_retain_cells_and_own_values() {
        let cell = VariableCell::allocate(NativeValue::text("cell").into_raw());
        let captures = [
            RawValue {
                tag: TAG_CELL_ARGUMENT,
                payload: cell.expose_provenance() as u64,
            },
            NativeValue::text("value").into_raw(),
        ];
        let closure = unsafe { ClosureRef::allocate(never_called, captures.as_ptr(), 2) };
        let copy = closure.clone();
        unsafe {
            assert_eq!((*closure.header()).references.get(), 2);
            assert_eq!((*cell).references.get(), 2);
        }
        drop(closure);
        drop(copy);
        unsafe {
            assert_eq!((*cell).references.get(), 1);
            VariableCell::release(cell);
        }
    }
}
