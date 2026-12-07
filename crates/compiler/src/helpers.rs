use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};

use runtime::{Error, RawValue};

use crate::abi::{assert_word, NativeValue, VariableCell, STATUS_ERROR, STATUS_OK};
use crate::engine::Context;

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
    // Contract: always returns STATUS_ERROR; native code branches on it.
    Fail = fn fail(context: *const Context, failure: u64) -> u64 {
        let context = &*context;
        guard(context, || Err(context.failure(failure)))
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
        assert!(error.message.starts_with("internal error:"), "{}", error.message);
        assert_eq!(error.message, "internal error: broken helper");
    }
}
