use std::any::Any;
use std::mem::ManuallyDrop;
use std::panic::{catch_unwind, AssertUnwindSafe};

use runtime::{Error, LambdaWord, RawValue, Value};

use crate::abi::{
    assert_word, cell_at, retained, ClosureRef, NativeValue, VariableCell, STATUS_ERROR, STATUS_OK,
    TAG_CELL_ARGUMENT,
};
use crate::engine::Context;
use crate::ir::{UnitId, INCLUDE_TRACE_LABEL};

macro_rules! helpers {
    ($( $variant:ident = fn $name:ident($($argument:ident: $kind:ty),*) $(-> $result:ty)? $body:block )*) => {
        $( unsafe extern "C" fn $name($($argument: $kind),*) $(-> $result)? $body )*

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Helper { $($variant),* }

        impl Helper {
            pub(crate) const ALL: &'static [Helper] = &[$(Helper::$variant),*];

            pub(crate) fn symbol(self) -> &'static str {
                match self { $(Helper::$variant => concat!("fminus_", stringify!($name))),* }
            }

            pub(crate) fn address(self) -> *const u8 {
                match self { $(Helper::$variant => $name as *const u8),* }
            }

            pub(crate) fn parameter_count(self) -> usize {
                match self { $(Helper::$variant => <[&str]>::len(&[$(stringify!($argument)),*])),* }
            }

            pub(crate) fn returns_word(self) -> bool {
                match self { $(Helper::$variant => <[&str]>::len(&[$(stringify!($result))?]) == 1),* }
            }
        }

        $( const _: () = { $(assert_word::<$kind>();)* $(assert_word::<$result>();)? }; )*
    };
}

helpers! {
    // Ownership: Consumes one reference.
    ValueDrop = fn value_drop(tag: u64, payload: u64) {
        drop(NativeValue::from_raw(RawValue { tag, payload }));
    }
    // Ownership: Consumes the value. The caller owns the cell reference.
    CellNew = fn cell_new(tag: u64, payload: u64) -> *mut VariableCell {
        VariableCell::allocate(RawValue { tag, payload })
    }
    // Ownership: Consumes one cell reference.
    CellRelease = fn cell_release(cell: *mut VariableCell) {
        VariableCell::release(cell);
    }
    // Ownership: Consumes the entries. Returns one owned list.
    ListNew = fn list_new(elements: *mut RawValue, count: u64) -> u64 {
        let list: NativeValue = (0..count as usize)
            .map(|index| NativeValue::from_raw(elements.add(index).read()))
            .collect();
        list.into_raw().payload
    }
    // Ownership: Consumes the value entries. Borrows the cells. Returns one owned closure.
    ClosureNew = fn closure_new(context: *const Context, lambda: u64, captures: *mut RawValue) -> u64 {
        let entry = (*context).lambda(lambda);
        ClosureRef::allocate(entry.code, captures, entry.capture_count).into_word()
    }
    // Ownership: Consumes the entries.
    DropArguments = fn drop_arguments(arguments: *mut RawValue, count: u64) {
        drop_entries(arguments, count as usize);
    }
    // Ownership: Borrows the callee. Consumes the arguments. Writes one owned value to out on success.
    Call = fn call(context: *const Context, callee_tag: u64, callee_payload: u64, arguments: *mut RawValue, count: u64, out: *mut RawValue, label: u64) -> u64 {
        let context = &*context;
        let callee = RawValue { tag: callee_tag, payload: callee_payload };
        guard(context, || dispatch(context, callee, arguments, count as usize, out, label))
    }
    // Ownership: Writes one owned value to out on success.
    Include = fn include(context: *const Context, unit: u64, out: *mut RawValue) -> u64 {
        let context = &*context;
        guard(context, || {
            let value = context
                .run_unit(UnitId(unit as u32))
                .map_err(|error| error.traced(INCLUDE_TRACE_LABEL))?;
            out.write(value.into_raw());
            Ok(())
        })
    }
    // Contract: always returns STATUS_ERROR; native code branches on it.
    Fail = fn fail(context: *const Context, failure: u64) -> u64 {
        let context = &*context;
        guard(context, || Err(context.failure(failure)))
    }
    // Contract: always returns STATUS_ERROR; native code branches on it.
    FailArity = fn fail_arity(context: *const Context, parameters: u64, arguments: u64) -> u64 {
        guard(&*context, || Err(Error::missing_arguments(parameters as usize, arguments as usize)))
    }
    // Ownership: None.
    TracePush = fn trace_push(context: *const Context, label: u64) {
        (*context).push_label(label);
    }
}

unsafe fn dispatch(
    context: &Context,
    callee: RawValue,
    arguments: *mut RawValue,
    count: usize,
    out: *mut RawValue,
    label: u64,
) -> Result<(), Error> {
    let callee = ManuallyDrop::new(NativeValue::from_raw(callee));
    match &*callee {
        Value::Lambda(closure) => {
            let header = closure.header();
            if ((*header).code)(context, header, arguments, count as u64, out) != STATUS_OK {
                return Err(context.take_error().traced(context.label(label)));
            }
        }
        Value::Builtin(builtin) => {
            read_cells(arguments, count);
            // SAFETY: each entry is a value entry now, and the suspended native caller does not change the array.
            let values = NativeValue::slice_from_raw(arguments, count);
            let result = runtime::call_builtin(&mut &*context, *builtin, values);
            drop_entries(arguments, count);
            let value = result
                .map_err(|error| error.traced(format!("{}<builtin>", context.label(label))))?;
            out.write(value.into_raw());
        }
        Value::List(list) => {
            if count != 1 {
                drop_entries(arguments, count);
                return Err(Error::index_argument_count());
            }
            read_cells(arguments, count);
            let index = NativeValue::from_raw(arguments.read());
            out.write(runtime::ops::index(list, &index)?.into_raw());
        }
        _ => {
            drop_entries(arguments, count);
            return Err(Error::not_callable());
        }
    }
    Ok(())
}

unsafe fn read_cells(entries: *mut RawValue, count: usize) {
    for index in 0..count {
        let entry = entries.add(index);
        if (*entry).tag == TAG_CELL_ARGUMENT {
            *entry = retained((*cell_at((*entry).payload)).value.get());
        }
    }
}

unsafe fn drop_entries(entries: *mut RawValue, count: usize) {
    for index in 0..count {
        let entry = entries.add(index).read();
        if entry.tag != TAG_CELL_ARGUMENT {
            drop(NativeValue::from_raw(entry));
        }
    }
}

// Contract: no panic leaves this function; a panic becomes the error of the context.
fn guard(context: &Context, body: impl FnOnce() -> Result<(), Error>) -> u64 {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(Ok(())) => STATUS_OK,
        Ok(Err(error)) => {
            context.set_error(error);
            STATUS_ERROR
        }
        Err(payload) => {
            context.set_error(Error::new(format!(
                "internal error: {}",
                panic_text(payload.as_ref())
            )));
            STATUS_ERROR
        }
    }
}

fn panic_text(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("panic without a message")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::Program;

    #[test]
    fn guard_turns_a_panic_into_an_internal_error() {
        let context = Context::new(&Program::default());
        let status = guard(&context, || panic!("broken helper"));
        assert_eq!(status, STATUS_ERROR);
        let error = context.take_error();
        assert!(
            error.message.starts_with("internal error:"),
            "{}",
            error.message
        );
        assert_eq!(error.message, "internal error: broken helper");
    }
}
