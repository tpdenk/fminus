use crate::builtin::Builtin;
use crate::shared::Shared;
use crate::text::Text;
use crate::value::Value;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawValue {
    pub tag: u64,
    pub payload: u64,
}

pub const TAG_NIL: u64 = 0;
pub const TAG_NUMBER: u64 = 1;
pub const TAG_BOOLEAN: u64 = 2;
pub const TAG_STRING: u64 = 3;
pub const TAG_LIST: u64 = 4;
pub const TAG_BUILTIN: u64 = 5;
pub const TAG_LAMBDA: u64 = 6;

// ABI: for tags 3 and 4 the payload is the address of an allocation that starts with a `usize` reference count.
pub const REFERENCE_COUNT_OFFSET: usize = 0;

pub const FALSE_WORD: u64 = 0;
// ABI: the `bool` of `Value::Boolean` is the first payload byte in memory order.
pub const TRUE_WORD: u64 = u64::from_ne_bytes([1, 0, 0, 0, 0, 0, 0, 0]);

/// # Safety
/// `Self` is 8 bytes with alignment 8 and no padding. The bytes of a value in memory equal
/// `into_word(value).to_ne_bytes()`. `from_word` takes back the reference that `into_word` gave away.
pub unsafe trait LambdaWord: Clone {
    fn into_word(self) -> u64;

    /// # Safety
    /// `word` comes from `into_word` and its reference is not yet released.
    unsafe fn from_word(word: u64) -> Self;
}

// SAFETY: `Shared<T>` is `repr(transparent)` over one `NonZeroUsize` and `into_word` returns that word.
unsafe impl<T> LambdaWord for Shared<T> {
    fn into_word(self) -> u64 {
        Shared::into_word(self)
    }

    unsafe fn from_word(word: u64) -> Self {
        unsafe { Shared::from_word(word) }
    }
}

impl<L: LambdaWord> Value<L> {
    const LAYOUT_MATCHES_RAW: () = assert!(
        size_of::<Value<L>>() == size_of::<RawValue>()
            && align_of::<Value<L>>() == align_of::<RawValue>()
            && size_of::<L>() == 8
            && align_of::<L>() == 8
            && size_of::<usize>() == 8
    );

    pub fn into_raw(self) -> RawValue {
        let () = Self::LAYOUT_MATCHES_RAW;
        let (tag, payload) = match self {
            Value::Nil => (TAG_NIL, 0),
            Value::Number(v) => (TAG_NUMBER, v as u64),
            Value::Boolean(v) => (TAG_BOOLEAN, if v { TRUE_WORD } else { FALSE_WORD }),
            Value::String(v) => (TAG_STRING, v.into_word()),
            Value::List(v) => (TAG_LIST, v.into_word()),
            Value::Builtin(v) => (TAG_BUILTIN, v.id()),
            Value::Lambda(v) => (TAG_LAMBDA, v.into_word()),
        };
        RawValue { tag, payload }
    }

    /// # Safety
    /// `raw` follows the raw rules and the caller owns its reference.
    pub unsafe fn from_raw(raw: RawValue) -> Self {
        let () = Self::LAYOUT_MATCHES_RAW;
        // SAFETY: the caller owns the reference of `raw`, so `from_word` takes back exactly that reference.
        match raw.tag {
            TAG_NIL => Value::Nil,
            TAG_NUMBER => Value::Number(raw.payload as i64),
            TAG_BOOLEAN => Value::Boolean(raw.payload == TRUE_WORD),
            TAG_STRING => Value::String(unsafe { Text::from_word(raw.payload) }),
            TAG_LIST => Value::List(unsafe { Shared::from_word(raw.payload) }),
            TAG_BUILTIN => Value::Builtin(Builtin::from_id(raw.payload).expect("raw builtin id")),
            TAG_LAMBDA => Value::Lambda(unsafe { L::from_word(raw.payload) }),
            tag => unreachable!("raw tag {tag}"),
        }
    }

    /// # Safety
    /// `first` points to `len` raw values that follow the raw rules, stay live and unchanged for `'a`.
    pub unsafe fn slice_from_raw<'a>(first: *const RawValue, len: usize) -> &'a [Value<L>] {
        let () = Self::LAYOUT_MATCHES_RAW;
        if len == 0 {
            &[]
        } else {
            // SAFETY: `LAYOUT_MATCHES_RAW` and the raw rules make each raw value a valid `Value<L>`.
            unsafe { std::slice::from_raw_parts(first.cast::<Value<L>>(), len) }
        }
    }
}
