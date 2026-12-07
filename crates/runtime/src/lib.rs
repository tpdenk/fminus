#![deny(unsafe_op_in_unsafe_fn)]

mod builtin;
mod error;
mod host;
pub mod ops;
pub mod raw;
mod shared;
mod text;
mod value;

pub use builtin::Builtin;
pub use error::Error;
pub use host::{call_builtin, Host};
pub use im_rc::Vector;
pub use raw::{LambdaWord, RawValue};
pub use shared::Shared;
pub use text::Text;
pub use value::{Opaque, Value};
