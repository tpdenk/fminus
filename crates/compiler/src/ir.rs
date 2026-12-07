#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GlobalId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LambdaId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnitId(pub u32);

pub const INCLUDE_TRACE_LABEL: &str = "source<builtin>";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    pub units: Vec<Unit>,
    pub lambdas: Vec<Lambda>,
    pub globals: Vec<Global>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unit {
    pub locals: Vec<Local>,
    pub body: Block,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lambda {
    pub by_reference: bool,
    pub params: Vec<LocalId>,
    pub captures: Vec<Capture>,
    pub locals: Vec<Local>,
    pub body: Expr,
}

// Invariant: by_cell equals Local::needs_cell() of the local at which the capture chain starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capture {
    pub source: VarRef,
    pub by_cell: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    pub name: String,
    pub kind: LocalKind,
    pub captured: bool,
    pub assigned: bool,
    pub passed_as_binding: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalKind {
    Declared,
    ValueParameter,
    ReferenceParameter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Global {
    pub name: String,
    pub constant: bool,
    pub init: GlobalInit,
    pub assigned: bool,
    pub passed_as_binding: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalInit {
    Undeclared,
    Builtin(GlobalId),
    Lambda(LambdaId),
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnownGlobal {
    Builtin(GlobalId),
    Lambda(LambdaId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VarRef {
    Global(GlobalId),
    Local(LocalId),
    Capture(u32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub value: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    DeclareLocal { local: LocalId, value: Expr },
    DeclareGlobal { global: GlobalId, value: Expr },
    Expr(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Number(i64),
    String(String),
    Boolean(bool),
    List(Vec<Expr>),
    Var(VarRef),
    Assign { target: VarRef, value: Box<Expr> },
    Call(Box<Call>),
    Block(Box<Block>),
    If(Box<If>),
    Lambda(LambdaId),
    Include(UnitId),
    Fail(Failure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    AlreadyDeclared(String),
    InvalidAssignmentTarget,
    NumberLiteralOutOfRange,
    ConstantAssignment(String),
    Include(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub callee: Expr,
    pub args: Vec<Arg>,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Value(Expr),
    Binding(VarRef),
    LateRead(VarRef),
}

#[derive(Clone, Debug, PartialEq)]
pub struct If {
    pub branches: Vec<Branch>,
    pub otherwise: Option<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    pub condition: Expr,
    pub then: Block,
}

impl Local {
    pub fn needs_cell(&self) -> bool {
        self.kind == LocalKind::ReferenceParameter
            || self.passed_as_binding
            || (self.captured && self.assigned)
    }
}

impl Global {
    pub fn is_stable(&self) -> bool {
        !self.assigned && !self.passed_as_binding
    }
}

impl Program {
    pub fn global(&self, id: GlobalId) -> &Global {
        &self.globals[id.0 as usize]
    }

    pub fn lambda(&self, id: LambdaId) -> &Lambda {
        &self.lambdas[id.0 as usize]
    }

    pub fn unit(&self, id: UnitId) -> &Unit {
        &self.units[id.0 as usize]
    }

    // Contract: the result is final only after the last Resolver::add_unit call of the program.
    pub fn known_global(&self, id: GlobalId) -> Option<KnownGlobal> {
        let global = self.global(id);
        if !global.is_stable() {
            return None;
        }
        match global.init {
            GlobalInit::Builtin(builtin) if self.global(builtin).is_stable() => {
                Some(KnownGlobal::Builtin(builtin))
            }
            GlobalInit::Lambda(lambda) => Some(KnownGlobal::Lambda(lambda)),
            _ => None,
        }
    }
}
