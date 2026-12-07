use std::fmt::{Debug, Display, Formatter};

use im_rc::Vector;

use crate::builtin::Builtin;
use crate::shared::Shared;
use crate::text::Text;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opaque;

// ABI: the tag is a u64 at offset 0 and the payload starts at offset 8 (RFC 2195).
// The discriminants are the raw tags that native code writes.
#[repr(C, u64)]
#[derive(Clone, Default)]
pub enum Value<L> {
    #[default]
    Nil = 0,
    Number(i64) = 1,
    Boolean(bool) = 2,
    String(Text) = 3,
    List(Shared<Vector<Value<L>>>) = 4,
    Builtin(Builtin) = 5,
    Lambda(L) = 6,
}

impl<L> Value<L> {
    pub fn text(value: impl AsRef<str>) -> Self {
        Value::String(Text::new(value.as_ref()))
    }

    pub fn number(&self) -> Option<i64> {
        match self {
            Value::Number(v) => Some(*v),
            _ => None,
        }
    }

    pub fn string(&self) -> Option<&str> {
        match self {
            Value::String(v) => Some(v.as_str()),
            _ => None,
        }
    }

    pub fn boolean(&self) -> Option<bool> {
        match self {
            Value::Boolean(v) => Some(*v),
            _ => None,
        }
    }

    pub fn list(&self) -> Option<&Vector<Value<L>>> {
        match self {
            Value::List(v) => Some(v),
            _ => None,
        }
    }
}

impl<L: Clone> Value<L> {
    pub fn detach(&self) -> Value<Opaque> {
        match self {
            Value::Nil => Value::Nil,
            Value::Number(v) => Value::Number(*v),
            Value::Boolean(v) => Value::Boolean(*v),
            Value::String(v) => Value::String(v.clone()),
            Value::List(v) => v.iter().map(Value::detach).collect(),
            Value::Builtin(v) => Value::Builtin(*v),
            Value::Lambda(_) => Value::Lambda(Opaque),
        }
    }
}

impl<L> From<Vector<Value<L>>> for Value<L> {
    fn from(items: Vector<Value<L>>) -> Self {
        Value::List(Shared::new(items))
    }
}

impl<L: Clone> FromIterator<Value<L>> for Value<L> {
    fn from_iter<I: IntoIterator<Item = Value<L>>>(items: I) -> Self {
        Value::from(items.into_iter().collect::<Vector<_>>())
    }
}

impl<L: Clone> PartialEq for Value<L> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::Boolean(a), Value::Boolean(b)) => a == b,
            (Value::String(a), Value::String(b)) => Text::ptr_eq(a, b) || **a == **b,
            (Value::List(a), Value::List(b)) => **a == **b,
            _ => false,
        }
    }
}

impl<L: Clone> Display for Value<L> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Nil => write!(f, "nil"),
            Value::Number(v) => write!(f, "{}", v),
            Value::String(v) => f.write_str(v),
            Value::List(v) => {
                write!(f, "[")?;
                for (i, item) in v.iter().enumerate() {
                    if i != 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", item)?;
                }
                write!(f, "]")
            }
            Value::Boolean(v) => write!(f, "{}", v),
            Value::Builtin(_) => write!(f, "<builtin>"),
            Value::Lambda(_) => write!(f, "<lambda>"),
        }
    }
}

impl<L: Clone> Debug for Value<L> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Nil => f.write_str("Nil"),
            Value::Number(v) => f.debug_tuple("Number").field(v).finish(),
            Value::Boolean(v) => f.debug_tuple("Boolean").field(v).finish(),
            Value::String(v) => f.debug_tuple("String").field(&v.as_str()).finish(),
            Value::List(v) => f.debug_tuple("List").field(&**v).finish(),
            Value::Builtin(v) => f.debug_tuple("Builtin").field(v).finish(),
            Value::Lambda(_) => f.write_str("Lambda"),
        }
    }
}
