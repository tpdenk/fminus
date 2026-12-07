use std::mem::{align_of, size_of, ManuallyDrop};

use runtime::raw::*;
use runtime::*;

type Handle = Shared<u32>;
type V = Value<Handle>;

struct NoHost;
impl Host for NoHost {
    type Lambda = Handle;
    fn call(&mut self, _callee: &V, args: &[V]) -> Result<V, Error> {
        Ok(args[0].clone())
    }
}

#[test]
fn sizes() {
    assert_eq!(size_of::<V>(), 16);
    assert_eq!(align_of::<V>(), 8);
    assert_eq!(size_of::<Value<Opaque>>(), 16);
    assert_eq!(size_of::<Option<V>>(), 16);
    assert_eq!(size_of::<Option<Value<Opaque>>>(), 16);
    assert_eq!(size_of::<Text>(), 8);
    assert_eq!(size_of::<Option<Text>>(), 8);
    assert_eq!(size_of::<Shared<Vector<V>>>(), 8);
    assert_eq!(size_of::<Builtin>(), 8);
    println!("Result<V, Error> = {}", size_of::<Result<V, Error>>());
    println!("im_rc::Vector<V> = {}", size_of::<Vector<V>>());
}

fn bytes(value: &V) -> [u8; 16] {
    let mut out = [0u8; 16];
    unsafe {
        std::ptr::copy_nonoverlapping((value as *const V).cast::<u8>(), out.as_mut_ptr(), 16)
    };
    out
}

#[test]
fn in_memory_bytes_equal_raw_words() {
    let number = V::Number(0x1122334455667788);
    let b = bytes(&number);
    assert_eq!(u64::from_ne_bytes(b[0..8].try_into().unwrap()), TAG_NUMBER);
    assert_eq!(
        u64::from_ne_bytes(b[8..16].try_into().unwrap()),
        0x1122334455667788
    );

    let builtin = V::Builtin(Builtin::Greater);
    let b = bytes(&builtin);
    assert_eq!(u64::from_ne_bytes(b[0..8].try_into().unwrap()), TAG_BUILTIN);
    assert_eq!(u64::from_ne_bytes(b[8..16].try_into().unwrap()), 19);

    let text = V::text("abc");
    let b = bytes(&text);
    assert_eq!(u64::from_ne_bytes(b[0..8].try_into().unwrap()), TAG_STRING);
    let word = u64::from_ne_bytes(b[8..16].try_into().unwrap());
    let raw = text.clone().into_raw();
    assert_eq!(
        raw,
        RawValue {
            tag: TAG_STRING,
            payload: word
        }
    );
    let count = unsafe { *(word as usize as *const usize) };
    assert_eq!(count, 2);
    drop(unsafe { V::from_raw(raw) });
    let count = unsafe { *(word as usize as *const usize) };
    assert_eq!(count, 1);

    let truth = V::Boolean(true);
    let tag_and_first = unsafe { std::slice::from_raw_parts((&truth as *const V).cast::<u8>(), 9) };
    assert_eq!(
        u64::from_ne_bytes(tag_and_first[0..8].try_into().unwrap()),
        TAG_BOOLEAN
    );
    assert_eq!(tag_and_first[8], 1);
    assert_eq!(TRUE_WORD.to_ne_bytes()[0], 1);
}

#[test]
fn raw_round_trip_and_view() {
    let handle = Shared::new(7u32);
    let values: Vec<V> = vec![
        V::Nil,
        V::Number(-5),
        V::Boolean(true),
        V::Boolean(false),
        V::text("hello"),
        [V::Number(1), V::text("x")].into_iter().collect(),
        V::Builtin(Builtin::Add),
        V::Lambda(handle.clone()),
    ];
    let raws: Vec<RawValue> = values.iter().cloned().map(V::into_raw).collect();
    assert_eq!(raws[0], RawValue { tag: 0, payload: 0 });
    assert_eq!(
        raws[1],
        RawValue {
            tag: 1,
            payload: (-5i64) as u64
        }
    );
    assert_eq!(
        raws[2],
        RawValue {
            tag: 2,
            payload: TRUE_WORD
        }
    );
    assert_eq!(raws[3], RawValue { tag: 2, payload: 0 });
    assert_eq!(
        raws[6],
        RawValue {
            tag: 5,
            payload: 11
        }
    );
    {
        let view = unsafe { V::slice_from_raw(raws.as_ptr(), raws.len()) };
        assert_eq!(view.len(), 8);
        assert_eq!(format!("{}", view[5]), "[1, x]");
        assert_eq!(view[4].string(), Some("hello"));
        assert_eq!(view[2].boolean(), Some(true));
        assert_eq!(view[3].boolean(), Some(false));
        assert_eq!(view[1].number(), Some(-5));
        assert!(matches!(&view[7], Value::Lambda(h) if **h == 7));
        assert!(matches!(view[6], Value::Builtin(Builtin::Add)));
        assert!(matches!(view[0], Value::Nil));
        let appended = call_builtin(&mut NoHost, Builtin::Append, &view[5..7]).unwrap();
        assert_eq!(format!("{appended}"), "[1, x, <builtin>]");
    }
    let empty = unsafe { V::slice_from_raw(std::ptr::null(), 0) };
    assert!(empty.is_empty());
    for raw in raws {
        let borrowed = ManuallyDrop::new(unsafe { V::from_raw(raw) });
        let _ = format!("{}", *borrowed);
        drop(unsafe { V::from_raw(raw) });
    }
    drop(values);
    drop(handle);
}

#[test]
fn functions_never_equal() {
    let handle = Shared::new(1u32);
    let lambda = V::Lambda(handle);
    assert!(lambda != lambda.clone());
    let list: V = [lambda].into_iter().collect();
    assert!(list != list.clone());
    assert!(V::Builtin(Builtin::Add) != V::Builtin(Builtin::Add));
    let numbers: V = [V::Number(1)].into_iter().collect();
    assert!(numbers == numbers.clone());
}

#[test]
fn error_rendering() {
    let error = Error::new("bar")
        .traced("error<builtin>")
        .traced("bar")
        .traced("foo");
    assert_eq!(
        error.to_string(),
        "error:\n\tbar\nbacktrace:\n\t#0: error<builtin>(...)\n\t#1: bar(...)\n\t#2: foo(...)"
    );
    assert_eq!(Error::new("m").to_string(), "error:\n\tm\nbacktrace:\n");
}

#[test]
fn detach_drops_functions() {
    let value: V = [
        V::Lambda(Shared::new(1)),
        V::text("a"),
        V::Builtin(Builtin::Each),
    ]
    .into_iter()
    .collect();
    let detached: Value<Opaque> = value.detach();
    drop(value);
    assert_eq!(detached.to_string(), "[<lambda>, a, <builtin>]");
}

#[test]
fn text_edges() {
    let empty = Text::new("");
    assert_eq!(empty.as_str(), "");
    let joined = Text::concat("aé", "z");
    let copy = joined.clone();
    drop(joined);
    assert_eq!(&*copy, "aéz");
    assert_eq!(copy.len(), 4);
    assert!(V::text("x") == V::text("x"));
    assert!(V::text("x") != V::text("y"));
    assert_eq!(
        call_builtin(&mut NoHost, Builtin::Concat, &[V::text("a"), V::text("b")])
            .unwrap()
            .string(),
        Some("ab")
    );
}
