use std::cell::RefCell;
use std::ptr::NonNull;

use cranelift_jit::JITModule;
use cranelift_module::FuncId;
use runtime::raw::TAG_NIL;
use runtime::{Builtin, Error, Host, Opaque, RawValue, Value};

use crate::abi::{ClosureRef, EntryPoint, NativeValue, VariableCell, STATUS_OK, TAG_UNDECLARED};
use crate::ir::{Program, UnitId};
use crate::jit::Jit;
use crate::lower::{self, Environment, Tables};
use crate::resolve::Resolution;

const NIL: RawValue = RawValue {
    tag: TAG_NIL,
    payload: 0,
};

const UNDECLARED: RawValue = RawValue {
    tag: TAG_UNDECLARED,
    payload: 0,
};

// Invariant: the address is stable and all access comes from the creating thread while native code can run.
pub(crate) struct Context {
    error: RefCell<Option<Error>>,
    globals: Vec<*mut VariableCell>,
    // Invariant: native code embeds these payload words; the engine owns one reference each until release_values.
    constants: Vec<RawValue>,
    labels: Vec<String>,
    failures: Vec<Error>,
    lambdas: Vec<LambdaEntry>,
    units: Vec<UnitEntry>,
}

pub(crate) struct LambdaEntry {
    pub(crate) code: EntryPoint,
    pub(crate) capture_count: usize,
}

struct UnitEntry {
    code: EntryPoint,
    yields_value: bool,
}

impl Context {
    pub(crate) fn new(program: &Program) -> Context {
        let globals = (0..program.globals.len())
            .map(|index| {
                VariableCell::allocate(match Builtin::ALL.get(index) {
                    Some(builtin) => NativeValue::Builtin(*builtin).into_raw(),
                    None => UNDECLARED,
                })
            })
            .collect();
        Context {
            error: RefCell::new(None),
            globals,
            constants: Vec::new(),
            labels: Vec::new(),
            failures: Vec::new(),
            lambdas: Vec::new(),
            units: Vec::new(),
        }
    }

    pub(crate) fn set_error(&self, error: Error) {
        *self.error.borrow_mut() = Some(error);
    }

    pub(crate) fn take_error(&self) -> Error {
        self.error
            .borrow_mut()
            .take()
            .expect("native code reports an error only after it stored one")
    }

    pub(crate) fn failure(&self, failure: u64) -> Error {
        self.failures[failure as usize].clone()
    }

    pub(crate) fn label(&self, label: u64) -> &str {
        &self.labels[label as usize]
    }

    pub(crate) fn push_label(&self, label: u64) {
        if let Some(error) = self.error.borrow_mut().as_mut() {
            error.trace.push(self.labels[label as usize].clone());
        }
    }

    pub(crate) fn lambda(&self, lambda: u64) -> &LambdaEntry {
        &self.lambdas[lambda as usize]
    }

    pub(crate) fn call_closure(
        &self,
        closure: &ClosureRef,
        arguments: &[NativeValue],
    ) -> Result<NativeValue, Error> {
        let mut inline = [NIL; 4];
        let mut spilled = Vec::new();
        let buffer: &mut [RawValue] = if arguments.len() <= inline.len() {
            &mut inline[..arguments.len()]
        } else {
            spilled.resize(arguments.len(), NIL);
            &mut spilled
        };
        for (entry, argument) in buffer.iter_mut().zip(arguments) {
            *entry = argument.clone().into_raw();
        }
        let header = closure.header();
        let mut out = NIL;
        // SAFETY: the entry is finalized code with the EntryPoint ABI, and the engine keeps the code mapped.
        let status = unsafe {
            ((*header).code)(
                self,
                header,
                buffer.as_mut_ptr(),
                arguments.len() as u64,
                &mut out,
            )
        };
        if status == STATUS_OK {
            Ok(unsafe { NativeValue::from_raw(out) })
        } else {
            Err(self.take_error())
        }
    }

    pub(crate) fn run_unit(&self, unit: UnitId) -> Result<NativeValue, Error> {
        let mut out = NIL;
        let code = self.units[unit.0 as usize].code;
        // SAFETY: the entry is finalized code with the EntryPoint ABI, and the engine keeps the code mapped.
        let status = unsafe {
            code(
                self,
                std::ptr::null(),
                NonNull::dangling().as_ptr(),
                0,
                &mut out,
            )
        };
        if status == STATUS_OK {
            Ok(unsafe { NativeValue::from_raw(out) })
        } else {
            Err(self.take_error())
        }
    }

    fn generate(&mut self, jit: &mut Jit, program: &Program) -> Result<(), Error> {
        let unit_functions = declare_entries(jit, program.units.len())?;
        let lambda_functions = declare_entries(jit, program.lambdas.len())?;
        let mut tables = Tables::default();
        let defined = define_entries(
            jit,
            &mut Environment {
                program,
                globals: &self.globals,
                lambda_functions: &lambda_functions,
                tables: &mut tables,
            },
            &unit_functions,
        );
        self.constants = tables.constants;
        self.labels = tables.labels;
        self.failures = tables.failures;
        defined?;
        jit.finalize()?;
        self.lambdas = program
            .lambdas
            .iter()
            .zip(&lambda_functions)
            .map(|(lambda, function)| LambdaEntry {
                code: jit.entry_point(*function),
                capture_count: lambda.captures.len(),
            })
            .collect();
        self.units = program
            .units
            .iter()
            .zip(&unit_functions)
            .map(|(unit, function)| UnitEntry {
                code: jit.entry_point(*function),
                yields_value: unit.body.value.is_some(),
            })
            .collect();
        Ok(())
    }

    fn release_values(&mut self) {
        for &cell in &self.globals {
            let old = unsafe { (*cell).value.replace(UNDECLARED) };
            if old.tag != TAG_UNDECLARED {
                drop(unsafe { NativeValue::from_raw(old) });
            }
        }
        for cell in self.globals.drain(..) {
            unsafe { VariableCell::release(cell) };
        }
        for raw in self.constants.drain(..) {
            drop(unsafe { NativeValue::from_raw(raw) });
        }
    }
}

impl Host for &Context {
    type Lambda = ClosureRef;

    fn call(
        &mut self,
        callee: &NativeValue,
        arguments: &[NativeValue],
    ) -> Result<NativeValue, Error> {
        match callee {
            Value::Lambda(closure) => self
                .call_closure(closure, arguments)
                .map_err(|error| error.traced("<each>")),
            Value::Builtin(builtin) => runtime::call_builtin(self, *builtin, arguments)
                .map_err(|error| error.traced("<each><builtin>")),
            _ => Err(Error::not_callable()),
        }
    }
}

fn declare_entries(jit: &mut Jit, count: usize) -> Result<Vec<FuncId>, Error> {
    (0..count).map(|_| jit.declare_entry()).collect()
}

fn define_entries(
    jit: &mut Jit,
    environment: &mut Environment<'_>,
    unit_functions: &[FuncId],
) -> Result<(), Error> {
    let program = environment.program;
    let lambda_functions = environment.lambda_functions;
    for (lambda, &function) in program.lambdas.iter().zip(lambda_functions) {
        jit.define(function, |imports, builder| {
            lower::lower_lambda(environment, imports, builder, lambda)
        })?;
    }
    for (unit, &function) in program.units.iter().zip(unit_functions) {
        jit.define(function, |imports, builder| {
            lower::lower_unit(environment, imports, builder, unit)
        })?;
    }
    Ok(())
}

struct Engine {
    context: Box<Context>,
    module: Option<JITModule>,
    roots: Vec<UnitId>,
}

impl Engine {
    fn new(Resolution { program, roots }: Resolution) -> Result<Engine, Error> {
        let mut jit = Jit::new()?;
        let mut engine = Engine {
            context: Box::new(Context::new(&program)),
            module: None,
            roots,
        };
        let generated = engine.context.generate(&mut jit, &program);
        engine.module = Some(jit.into_module());
        generated.map(|()| engine)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.context.release_values();
        if let Some(module) = self.module.take() {
            // SAFETY: no native frame is active, and no entry point is called after this line.
            unsafe { module.free_memory() };
        }
    }
}

pub struct Compiled {
    engine: Engine,
}

impl Compiled {
    pub(crate) fn new(resolution: Resolution) -> Result<Compiled, Error> {
        Engine::new(resolution).map(|engine| Compiled { engine })
    }

    pub fn run(self) -> Result<Option<Value<Opaque>>, Error> {
        let context = &self.engine.context;
        let mut result = None;
        for &unit in &self.engine.roots {
            let value = context.run_unit(unit)?;
            result = context.units[unit.0 as usize]
                .yields_value
                .then(|| value.detach());
        }
        Ok(result)
    }
}
