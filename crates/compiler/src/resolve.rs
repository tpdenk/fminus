use std::collections::HashMap;

use parser::{Expression, SourceFile};

use crate::ir::{
    Arg, Block, Branch, Call, Capture, Expr, Failure, Global, GlobalId, GlobalInit, If, Lambda,
    LambdaId, Local, LocalId, LocalKind, Program, Statement, Unit, UnitId, VarRef,
};

pub const INCLUDE_NAME: &str = "source";

pub type SourceLoader<'a> = dyn FnMut(&str) -> Result<SourceFile, String> + 'a;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitKind {
    Library,
    Program,
}

pub struct Resolution {
    pub program: Program,
    pub roots: Vec<UnitId>,
}

// Contract: GlobalId(i) names builtins[i] for every i < builtins.len().
pub fn resolve(
    builtins: &[&str],
    units: &[(&SourceFile, UnitKind)],
    loader: &mut SourceLoader<'_>,
) -> Resolution {
    let mut resolver = Resolver::new(builtins);
    for (source, kind) in units {
        if *kind == UnitKind::Library {
            resolver.mark_constants(source);
        }
    }
    let roots = units
        .iter()
        .map(|(source, _)| {
            let id = resolver.reserve_unit();
            resolver.resolve_unit(id, source, loader);
            id
        })
        .collect();
    Resolution {
        program: resolver.program,
        roots,
    }
}

struct Resolver {
    program: Program,
    global_ids: HashMap<String, GlobalId>,
    builtin_count: u32,
    included: HashMap<String, UnitId>,
}

impl Resolver {
    fn new(builtins: &[&str]) -> Self {
        let mut resolver = Self {
            program: Program::default(),
            global_ids: HashMap::new(),
            builtin_count: 0,
            included: HashMap::new(),
        };
        for name in builtins {
            let id = resolver.global_id(name);
            let global = &mut resolver.program.globals[index(id.0)];
            global.constant = true;
            global.init = GlobalInit::Builtin(id);
        }
        resolver.builtin_count = id_from(resolver.program.globals.len());
        resolver
    }

    fn mark_constants(&mut self, source: &SourceFile) {
        for statement in &source.block.statements {
            if let parser::Statement::Declaration(declaration) = statement {
                let global = self.global_id(&declaration.name.0);
                self.program.globals[index(global.0)].constant = true;
            }
        }
    }

    fn reserve_unit(&mut self) -> UnitId {
        let id = UnitId(id_from(self.program.units.len()));
        self.program.units.push(Unit::default());
        id
    }

    fn resolve_unit(&mut self, id: UnitId, source: &SourceFile, loader: &mut SourceLoader<'_>) {
        let mut unit = UnitResolver {
            resolver: self,
            loader,
            functions: vec![FunctionScope::default()],
        };
        let body = unit.block_contents(&source.block);
        let locals = unit.finish_function();
        self.program.units[index(id.0)] = Unit { locals, body };
    }

    fn global_id(&mut self, name: &str) -> GlobalId {
        if let Some(id) = self.global_ids.get(name) {
            return *id;
        }
        let id = GlobalId(id_from(self.program.globals.len()));
        self.program.globals.push(Global {
            name: name.to_owned(),
            constant: false,
            init: GlobalInit::Undeclared,
            assigned: false,
            passed_as_binding: false,
        });
        self.global_ids.insert(name.to_owned(), id);
        id
    }

    fn is_builtin(&self, id: GlobalId) -> bool {
        id.0 < self.builtin_count
    }

    fn record_global_declaration(&mut self, id: GlobalId, value: &Expr) {
        if self.is_builtin(id) {
            return;
        }
        let init = match value {
            Expr::Lambda(lambda) => GlobalInit::Lambda(*lambda),
            Expr::Var(VarRef::Global(source)) if self.is_builtin(*source) => {
                GlobalInit::Builtin(*source)
            }
            _ => GlobalInit::Unknown,
        };
        let global = &mut self.program.globals[index(id.0)];
        global.init = match global.init {
            GlobalInit::Undeclared => init,
            _ => GlobalInit::Unknown,
        };
    }
}

fn index(id: u32) -> usize {
    id as usize
}

fn id_from(length: usize) -> u32 {
    u32::try_from(length).expect("the program has more than u32::MAX entities of one kind")
}

#[derive(Clone, Copy)]
struct Origin {
    depth: usize,
    local: LocalId,
}

struct CaptureDraft {
    name: String,
    source: VarRef,
    origin: Origin,
}

struct CaptureSite {
    lambda: LambdaId,
    capture: usize,
    local: LocalId,
}

#[derive(Default)]
struct FunctionScope {
    locals: Vec<Local>,
    blocks: Vec<HashMap<String, LocalId>>,
    captures: Vec<CaptureDraft>,
    capture_sites: Vec<CaptureSite>,
}

impl FunctionScope {
    fn add_local(&mut self, name: &str, kind: LocalKind) -> LocalId {
        let id = LocalId(id_from(self.locals.len()));
        self.locals.push(Local {
            name: name.to_owned(),
            kind,
            captured: false,
            assigned: false,
            passed_as_binding: false,
        });
        id
    }
}

#[derive(Clone, Copy)]
enum Variable {
    Global(GlobalId),
    Local { var: VarRef, origin: Origin },
}

impl Variable {
    fn var(self) -> VarRef {
        match self {
            Variable::Global(id) => VarRef::Global(id),
            Variable::Local { var, .. } => var,
        }
    }
}

struct UnitResolver<'r, 'l> {
    resolver: &'r mut Resolver,
    loader: &'r mut SourceLoader<'l>,
    functions: Vec<FunctionScope>,
}

impl UnitResolver<'_, '_> {
    fn current(&mut self) -> &mut FunctionScope {
        self.functions.last_mut().expect("a function scope is open")
    }

    fn finish_function(&mut self) -> Vec<Local> {
        let function = self.functions.pop().expect("a function scope is open");
        for site in &function.capture_sites {
            let lambda = &mut self.resolver.program.lambdas[index(site.lambda.0)];
            lambda.captures[site.capture].by_cell = function.locals[index(site.local.0)].needs_cell();
        }
        function.locals
    }

    fn variable(&mut self, name: &str) -> Variable {
        match self.find_local(self.functions.len() - 1, name) {
            Some((var, origin)) => Variable::Local { var, origin },
            None => Variable::Global(self.resolver.global_id(name)),
        }
    }

    fn find_local(&mut self, depth: usize, name: &str) -> Option<(VarRef, Origin)> {
        let function = &self.functions[depth];
        let declared = function
            .blocks
            .iter()
            .rev()
            .find_map(|block| block.get(name).copied());
        if let Some(local) = declared {
            return Some((VarRef::Local(local), Origin { depth, local }));
        }
        if depth == 0 {
            return None;
        }
        if let Some(position) = function.captures.iter().position(|capture| capture.name == name) {
            return Some((VarRef::Capture(id_from(position)), function.captures[position].origin));
        }
        let (source, origin) = self.find_local(depth - 1, name)?;
        self.functions[origin.depth].locals[index(origin.local.0)].captured = true;
        let captures = &mut self.functions[depth].captures;
        captures.push(CaptureDraft {
            name: name.to_owned(),
            source,
            origin,
        });
        Some((VarRef::Capture(id_from(captures.len() - 1)), origin))
    }

    fn mark_assigned(&mut self, variable: Variable) {
        match variable {
            Variable::Global(id) => self.resolver.program.globals[index(id.0)].assigned = true,
            Variable::Local { origin, .. } => {
                self.functions[origin.depth].locals[index(origin.local.0)].assigned = true
            }
        }
    }

    fn mark_passed_as_binding(&mut self, variable: Variable) {
        match variable {
            Variable::Global(id) => {
                self.resolver.program.globals[index(id.0)].passed_as_binding = true
            }
            Variable::Local { origin, .. } => {
                self.functions[origin.depth].locals[index(origin.local.0)].passed_as_binding = true
            }
        }
    }

    fn scoped_block(&mut self, block: &parser::Block) -> Block {
        self.current().blocks.push(HashMap::new());
        let resolved = self.block_contents(block);
        self.current().blocks.pop();
        resolved
    }

    fn block_contents(&mut self, block: &parser::Block) -> Block {
        let mut statements = Vec::with_capacity(block.statements.len());
        for statement in &block.statements {
            match statement {
                parser::Statement::Expression(expression) => {
                    statements.push(Statement::Expr(self.expression(expression)))
                }
                parser::Statement::Declaration(declaration) => {
                    self.declaration(declaration, &mut statements)
                }
            }
        }
        let value = block.value.as_ref().map(|value| self.expression(value));
        Block { statements, value }
    }

    fn declaration(&mut self, declaration: &parser::Declaration, statements: &mut Vec<Statement>) {
        let name = &declaration.name.0;
        let value = self.expression(&declaration.value);
        let function = self.functions.last_mut().expect("a function scope is open");
        let Some(block) = function.blocks.last() else {
            let global = self.resolver.global_id(name);
            self.resolver.record_global_declaration(global, &value);
            statements.push(Statement::DeclareGlobal { global, value });
            return;
        };
        if block.contains_key(name) {
            statements.push(Statement::Expr(value));
            statements.push(Statement::Expr(Expr::Fail(Failure::AlreadyDeclared(name.clone()))));
            return;
        }
        let local = function.add_local(name, LocalKind::Declared);
        function
            .blocks
            .last_mut()
            .expect("a block scope is open")
            .insert(name.clone(), local);
        statements.push(Statement::DeclareLocal { local, value });
    }

    fn expression(&mut self, expression: &Expression) -> Expr {
        match expression {
            Expression::Identifier(identifier) => Expr::Var(self.variable(&identifier.0).var()),
            Expression::NumberLiteral(literal) => match i64::try_from(literal.0) {
                Ok(number) => Expr::Number(number),
                Err(_) => Expr::Fail(Failure::NumberLiteralOutOfRange),
            },
            Expression::StringLiteral(literal) => Expr::String(literal.0.clone()),
            Expression::ListLiteral(literal) => {
                Expr::List(literal.0.iter().map(|element| self.expression(element)).collect())
            }
            Expression::BooleanLiteral(literal) => Expr::Boolean(literal.0),
            Expression::FunctionCall(call) => self.call(call),
            Expression::Block(block) => Expr::Block(Box::new(self.scoped_block(block))),
            Expression::Lambda(lambda) => self.lambda(lambda),
            Expression::Assignment(assignment) => self.assignment(assignment),
            Expression::If(if_expression) => self.if_expression(if_expression),
        }
    }

    fn assignment(&mut self, assignment: &parser::Assignment) -> Expr {
        let Expression::Identifier(identifier) = &assignment.lvalue else {
            return Expr::Fail(Failure::InvalidAssignmentTarget);
        };
        let target = self.variable(&identifier.0);
        if let Variable::Global(id) = target {
            if self.resolver.program.globals[index(id.0)].constant {
                return Expr::Fail(Failure::ConstantAssignment(identifier.0.clone()));
            }
        }
        let value = Box::new(self.expression(&assignment.rvalue));
        self.mark_assigned(target);
        Expr::Assign {
            target: target.var(),
            value,
        }
    }

    fn if_expression(&mut self, if_expression: &parser::If) -> Expr {
        let branches = std::iter::once(&if_expression.the_if)
            .chain(&if_expression.else_if)
            .map(|branch| Branch {
                condition: self.expression(&branch.condition),
                then: self.scoped_block(&branch.then),
            })
            .collect();
        let otherwise = if_expression
            .otherwise
            .as_ref()
            .map(|block| self.scoped_block(block));
        Expr::If(Box::new(If { branches, otherwise }))
    }

    fn lambda(&mut self, lambda: &parser::Lambda) -> Expr {
        let kind = if lambda.by_reference {
            LocalKind::ReferenceParameter
        } else {
            LocalKind::ValueParameter
        };
        let mut function = FunctionScope::default();
        let mut parameters = HashMap::new();
        let mut params = Vec::with_capacity(lambda.parameters.len());
        for parameter in &lambda.parameters {
            let local = function.add_local(&parameter.0, kind);
            parameters.insert(parameter.0.clone(), local);
            params.push(local);
        }
        function.blocks.push(parameters);
        self.functions.push(function);
        let body = self.expression(&lambda.body);
        let drafts = std::mem::take(&mut self.current().captures);
        let locals = self.finish_function();
        let id = LambdaId(id_from(self.resolver.program.lambdas.len()));
        let mut captures = Vec::with_capacity(drafts.len());
        for (position, draft) in drafts.into_iter().enumerate() {
            self.functions[draft.origin.depth].capture_sites.push(CaptureSite {
                lambda: id,
                capture: position,
                local: draft.origin.local,
            });
            captures.push(Capture {
                source: draft.source,
                by_cell: false,
            });
        }
        self.resolver.program.lambdas.push(Lambda {
            by_reference: lambda.by_reference,
            params,
            captures,
            locals,
            body,
        });
        Expr::Lambda(id)
    }

    fn call(&mut self, call: &parser::FunctionCall) -> Expr {
        let label = match &call.function {
            Expression::Identifier(identifier) => identifier.0.clone(),
            _ => "<unknown>".to_owned(),
        };
        let callee = self.expression(&call.function);
        if let Some(include) = self.include(&callee, call) {
            return include;
        }
        let callee_is_builtin =
            matches!(callee, Expr::Var(VarRef::Global(id)) if self.resolver.is_builtin(id));
        let args = call
            .arguments
            .iter()
            .map(|argument| self.argument(argument, callee_is_builtin))
            .collect();
        Expr::Call(Box::new(Call { callee, args, label }))
    }

    fn argument(&mut self, argument: &Expression, callee_is_builtin: bool) -> Arg {
        let Expression::Identifier(identifier) = argument else {
            return Arg::Value(self.expression(argument));
        };
        let variable = self.variable(&identifier.0);
        if let Variable::Global(id) = variable {
            if self.resolver.program.globals[index(id.0)].constant {
                return Arg::Value(Expr::Var(VarRef::Global(id)));
            }
        }
        if callee_is_builtin {
            return Arg::LateRead(variable.var());
        }
        self.mark_passed_as_binding(variable);
        Arg::Binding(variable.var())
    }

    fn include(&mut self, callee: &Expr, call: &parser::FunctionCall) -> Option<Expr> {
        let Expression::Identifier(identifier) = &call.function else {
            return None;
        };
        if identifier.0 != INCLUDE_NAME || !matches!(callee, Expr::Var(VarRef::Global(_))) {
            return None;
        }
        let [Expression::StringLiteral(path)] = call.arguments.as_slice() else {
            return None;
        };
        if let Some(unit) = self.resolver.included.get(&path.0) {
            return Some(Expr::Include(*unit));
        }
        let source = match (self.loader)(&path.0) {
            Ok(source) => source,
            Err(message) => return Some(Expr::Fail(Failure::Include(message))),
        };
        let id = self.resolver.reserve_unit();
        self.resolver.included.insert(path.0.clone(), id);
        self.resolver.resolve_unit(id, &source, &mut *self.loader);
        Some(Expr::Include(id))
    }
}
