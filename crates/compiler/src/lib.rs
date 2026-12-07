pub mod ir;
pub mod resolve;

mod abi;
mod engine;
mod helpers;
mod jit;
mod lower;

use parser::SourceFile;
use runtime::{Builtin, Error, Opaque, Value};

use crate::resolve::UnitKind;

pub use engine::Compiled;

pub fn compile(units: &[&str]) -> Result<Compiled, Error> {
    let sources: Vec<SourceFile> = units.iter().map(parser::parse).collect();
    let program = sources.len().saturating_sub(1);
    let units: Vec<(&SourceFile, UnitKind)> = sources
        .iter()
        .enumerate()
        .map(|(index, source)| {
            let kind = if index == program {
                UnitKind::Program
            } else {
                UnitKind::Library
            };
            (source, kind)
        })
        .collect();
    let names = Builtin::ALL.map(Builtin::name);
    let mut loader = |path: &str| {
        std::fs::read_to_string(path)
            .map(parser::parse)
            .map_err(|cause| Error::unreadable_file(path, &cause).message)
    };
    Compiled::new(resolve::resolve(&names, &units, &mut loader))
}

pub fn run(units: &[&str]) -> Result<Option<Value<Opaque>>, Error> {
    compile(units)?.run()
}
