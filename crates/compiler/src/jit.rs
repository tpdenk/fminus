use std::collections::HashMap;

use cranelift_codegen::ir::types::I64;
use cranelift_codegen::ir::{AbiParam, FuncRef, Function, SigRef, Signature};
use cranelift_codegen::isa::TargetFrontendConfig;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{default_libcall_names, FuncId, Linkage, Module, ModuleError};
use runtime::Error;

use crate::abi::EntryPoint;
use crate::helpers::Helper;

pub(crate) struct Jit {
    module: JITModule,
    helpers: Vec<FuncId>,
    entry_signature: Signature,
    codegen_context: cranelift_codegen::Context,
    builder_context: FunctionBuilderContext,
}

pub(crate) struct Imports<'a> {
    module: &'a mut JITModule,
    helper_ids: &'a [FuncId],
    entry_signature: &'a Signature,
    helper_refs: Vec<Option<FuncRef>>,
    entry_signature_ref: Option<SigRef>,
    entry_refs: HashMap<FuncId, FuncRef>,
}

fn internal(error: ModuleError) -> Error {
    Error::new(format!("internal compiler error: {error}"))
}

fn word_signature(module: &JITModule, parameters: usize, returns_word: bool) -> Signature {
    let mut signature = module.make_signature();
    signature.params.resize(parameters, AbiParam::new(I64));
    if returns_word {
        signature.returns.push(AbiParam::new(I64));
    }
    signature
}

impl Jit {
    pub(crate) fn new() -> Result<Jit, Error> {
        let verifier = if cfg!(debug_assertions) {
            "true"
        } else {
            "false"
        };
        let mut builder = JITBuilder::with_flags(
            &[
                ("opt_level", "speed"),
                ("enable_verifier", verifier),
                ("enable_probestack", "true"),
                ("probestack_strategy", "inline"),
            ],
            default_libcall_names(),
        )
        .map_err(internal)?;
        for helper in Helper::ALL {
            builder.symbol(helper.symbol(), helper.address());
        }
        let mut module = JITModule::new(builder);
        if module.isa().pointer_bytes() != 8 {
            return Err(Error::new(
                "internal compiler error: the host does not use 64-bit pointers",
            ));
        }
        let helpers = Helper::ALL
            .iter()
            .map(|helper| {
                let signature =
                    word_signature(&module, helper.parameter_count(), helper.returns_word());
                module
                    .declare_function(helper.symbol(), Linkage::Import, &signature)
                    .map_err(internal)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let entry_signature = word_signature(&module, 5, true);
        Ok(Jit {
            module,
            helpers,
            entry_signature,
            codegen_context: cranelift_codegen::Context::new(),
            builder_context: FunctionBuilderContext::new(),
        })
    }

    pub(crate) fn declare_entry(&mut self) -> Result<FuncId, Error> {
        self.module
            .declare_anonymous_function(&self.entry_signature)
            .map_err(internal)
    }

    pub(crate) fn define(
        &mut self,
        function: FuncId,
        build: impl FnOnce(&mut Imports<'_>, FunctionBuilder<'_>),
    ) -> Result<(), Error> {
        self.module.clear_context(&mut self.codegen_context);
        self.codegen_context.func.signature = self.entry_signature.clone();
        let mut imports = Imports {
            module: &mut self.module,
            helper_ids: &self.helpers,
            entry_signature: &self.entry_signature,
            helper_refs: vec![None; Helper::ALL.len()],
            entry_signature_ref: None,
            entry_refs: HashMap::new(),
        };
        build(
            &mut imports,
            FunctionBuilder::new(&mut self.codegen_context.func, &mut self.builder_context),
        );
        self.module
            .define_function(function, &mut self.codegen_context)
            .map_err(internal)
    }

    pub(crate) fn finalize(&mut self) -> Result<(), Error> {
        self.module.finalize_definitions().map_err(internal)
    }

    pub(crate) fn entry_point(&self, function: FuncId) -> EntryPoint {
        let code = self.module.get_finalized_function(function);
        // SAFETY: the function was defined with the entry signature and is finalized.
        unsafe { std::mem::transmute::<*const u8, EntryPoint>(code) }
    }

    pub(crate) fn into_module(self) -> JITModule {
        self.module
    }
}

impl Imports<'_> {
    pub(crate) fn helper(&mut self, function: &mut Function, helper: Helper) -> FuncRef {
        let index = helper as usize;
        if let Some(reference) = self.helper_refs[index] {
            return reference;
        }
        let reference = self
            .module
            .declare_func_in_func(self.helper_ids[index], function);
        self.helper_refs[index] = Some(reference);
        reference
    }

    pub(crate) fn entry(&mut self, function: &mut Function, id: FuncId) -> FuncRef {
        *self
            .entry_refs
            .entry(id)
            .or_insert_with(|| self.module.declare_func_in_func(id, function))
    }

    pub(crate) fn entry_signature(&mut self, function: &mut Function) -> SigRef {
        *self
            .entry_signature_ref
            .get_or_insert_with(|| function.import_signature(self.entry_signature.clone()))
    }

    pub(crate) fn target_config(&self) -> TargetFrontendConfig {
        self.module.target_config()
    }
}
