use std::collections::HashMap;

use compiler::ir::*;
use compiler::resolve::{resolve as resolve_all, Resolution, UnitKind};

const BUILTINS: [&str; 20] = [
    "append", "builtin", "chars", "each", "echo", "error", "print", "read_file", "search",
    "source", "tail", "+", "-", "*", "/", "$", "==", "..", "<", ">",
];

fn resolution(units: &[(&str, UnitKind)], files: &[(&str, &str)]) -> Resolution {
    let files: HashMap<&str, &str> = files.iter().copied().collect();
    let mut loader = |path: &str| {
        files
            .get(path)
            .map(parser::parse)
            .ok_or_else(|| format!("cannot read '{path}'"))
    };
    let sources: Vec<_> = units.iter().map(|(text, kind)| (parser::parse(text), *kind)).collect();
    let units: Vec<_> = sources.iter().map(|(source, kind)| (source, *kind)).collect();
    resolve_all(&BUILTINS, &units, &mut loader)
}

fn resolve_units(units: &[(&str, UnitKind)], files: &[(&str, &str)]) -> Program {
    resolution(units, files).program
}

fn resolve(text: &str) -> Program {
    resolve_units(&[(text, UnitKind::Program)], &[])
}

fn global(program: &Program, name: &str) -> GlobalId {
    let position = program
        .globals
        .iter()
        .position(|global| global.name == name)
        .unwrap_or_else(|| panic!("no global '{name}'"));
    GlobalId(position as u32)
}

fn global_var(program: &Program, name: &str) -> Expr {
    Expr::Var(VarRef::Global(global(program, name)))
}

fn local(id: u32) -> VarRef {
    VarRef::Local(LocalId(id))
}

fn lambda_of<'p>(program: &'p Program, name: &str) -> &'p Lambda {
    match program.global(global(program, name)).init {
        GlobalInit::Lambda(id) => program.lambda(id),
        other => panic!("global '{name}' has init {other:?}"),
    }
}

fn value_block(unit: &Unit) -> &Block {
    match unit.body.value.as_ref().expect("the unit has a value") {
        Expr::Block(block) => block,
        other => panic!("expected a block, got {other:?}"),
    }
}

fn call(expr: &Expr) -> &Call {
    match expr {
        Expr::Call(call) => call,
        other => panic!("expected a call, got {other:?}"),
    }
}

fn fail(failure: Failure) -> Expr {
    Expr::Fail(failure)
}

#[test]
fn top_level_declaration_is_a_global() {
    let program = resolve("x := 1; x");
    let x = global(&program, "x");
    let unit = &program.units[0];
    assert!(unit.locals.is_empty());
    assert_eq!(unit.body.statements, vec![Statement::DeclareGlobal { global: x, value: Expr::Number(1) }]);
    assert_eq!(unit.body.value, Some(Expr::Var(VarRef::Global(x))));
}

#[test]
fn builtins_get_the_first_global_ids() {
    let program = resolve("1");
    for (position, name) in BUILTINS.iter().enumerate() {
        let id = GlobalId(position as u32);
        assert_eq!(program.global(id).name, *name);
        assert_eq!(program.global(id).init, GlobalInit::Builtin(id));
        assert!(program.global(id).constant);
        assert_eq!(program.known_global(id), Some(KnownGlobal::Builtin(id)));
    }
}

#[test]
fn block_declaration_is_a_local() {
    let program = resolve("(x := 1; x)");
    let unit = &program.units[0];
    let block = value_block(unit);
    assert_eq!(block.statements, vec![Statement::DeclareLocal { local: LocalId(0), value: Expr::Number(1) }]);
    assert_eq!(block.value, Some(Expr::Var(local(0))));
    assert_eq!(unit.locals.len(), 1);
    assert_eq!(unit.locals[0], Local { name: "x".into(), kind: LocalKind::Declared, captured: false, assigned: false, passed_as_binding: false });
    assert!(program.globals.iter().all(|global| global.name != "x"));
}

#[test]
fn initializer_sees_the_outer_binding() {
    let program = resolve("x := 1; (x := x; x)");
    let block = value_block(&program.units[0]);
    assert_eq!(block.statements, vec![Statement::DeclareLocal { local: LocalId(0), value: global_var(&program, "x") }]);
    assert_eq!(block.value, Some(Expr::Var(local(0))));
}

#[test]
fn name_is_invisible_before_its_declaration() {
    let program = resolve("(f := \\-> x; x := 1; f())");
    let lambda = &program.lambdas[0];
    assert!(lambda.captures.is_empty());
    assert_eq!(lambda.body, global_var(&program, "x"));
    let unit = &program.units[0];
    assert_eq!(unit.locals[1].name, "x");
    assert!(!unit.locals[1].captured);
}

#[test]
fn nested_block_shadows_and_restores() {
    let program = resolve("(x := 1; (x := 2; x); x)");
    let outer = value_block(&program.units[0]);
    let Statement::Expr(Expr::Block(inner)) = &outer.statements[1] else { panic!() };
    assert_eq!(inner.statements[0], Statement::DeclareLocal { local: LocalId(1), value: Expr::Number(2) });
    assert_eq!(inner.value, Some(Expr::Var(local(1))));
    assert_eq!(outer.value, Some(Expr::Var(local(0))));
}

#[test]
fn if_branches_are_scopes() {
    let program = resolve("(x := 1; if (true) (x := 2; x) else if (false) (3) else (x))");
    let outer = value_block(&program.units[0]);
    let Some(Expr::If(if_expression)) = &outer.value else { panic!() };
    assert_eq!(if_expression.branches.len(), 2);
    assert_eq!(if_expression.branches[0].condition, Expr::Boolean(true));
    assert_eq!(if_expression.branches[0].then.value, Some(Expr::Var(local(1))));
    assert_eq!(if_expression.otherwise.as_ref().unwrap().value, Some(Expr::Var(local(0))));
    let program = resolve("if (true) (1;)");
    let Some(Expr::If(if_expression)) = &program.units[0].body.value else { panic!() };
    assert_eq!(if_expression.otherwise, None);
    assert_eq!(if_expression.branches[0].then.value, None);
}

#[test]
fn body_block_may_shadow_a_parameter() {
    let program = resolve("f := \\x -> (x := x + 1; x);");
    let lambda = lambda_of(&program, "f");
    assert!(!lambda.by_reference);
    assert_eq!(lambda.params, vec![LocalId(0)]);
    assert_eq!(lambda.locals[0].kind, LocalKind::ValueParameter);
    assert_eq!(lambda.locals[1].kind, LocalKind::Declared);
    let Expr::Block(body) = &lambda.body else { panic!() };
    let Statement::DeclareLocal { local: declared, value } = &body.statements[0] else { panic!() };
    assert_eq!(*declared, LocalId(1));
    assert_eq!(call(value).args, vec![Arg::LateRead(local(0)), Arg::Value(Expr::Number(1))]);
    assert_eq!(body.value, Some(Expr::Var(local(1))));
    assert!(!lambda.locals[0].needs_cell());
}

#[test]
fn last_duplicate_parameter_wins() {
    let program = resolve("f := \\x, x -> x;");
    let lambda = lambda_of(&program, "f");
    assert_eq!(lambda.params, vec![LocalId(0), LocalId(1)]);
    assert_eq!(lambda.body, Expr::Var(local(1)));
}

#[test]
fn immutable_capture_is_by_value() {
    let program = resolve("(n := 0; \\-> n)");
    assert_eq!(program.lambdas[0].captures, vec![Capture { source: local(0), by_cell: false }]);
    assert_eq!(program.lambdas[0].body, Expr::Var(VarRef::Capture(0)));
    let n = &program.units[0].locals[0];
    assert!(n.captured && !n.assigned && !n.needs_cell());
}

#[test]
fn assigned_capture_is_by_cell() {
    let program = resolve("mk := \\start -> (c := start; \\-> (c = c + 1; c));");
    let outer = lambda_of(&program, "mk");
    assert!(outer.captures.is_empty());
    assert!(!outer.locals[0].needs_cell());
    assert!(outer.locals[1].captured && outer.locals[1].assigned && outer.locals[1].needs_cell());
    let inner = &program.lambdas[0];
    assert_eq!(inner.captures, vec![Capture { source: local(1), by_cell: true }]);
}

#[test]
fn assignment_after_the_lambda_still_forces_a_cell() {
    let program = resolve("(a := 1; f := \\-> a; a = 2; f)");
    assert_eq!(program.lambdas[0].captures, vec![Capture { source: local(0), by_cell: true }]);
}

#[test]
fn capture_passes_through_intermediate_lambdas() {
    let program = resolve("(a := 1; \\-> \\-> a)");
    let inner = &program.lambdas[0];
    let outer = &program.lambdas[1];
    assert_eq!(outer.captures, vec![Capture { source: local(0), by_cell: false }]);
    assert_eq!(inner.captures, vec![Capture { source: VarRef::Capture(0), by_cell: false }]);
    assert_eq!(outer.body, Expr::Lambda(LambdaId(0)));

    let program = resolve("(a := 1; \\-> \\-> (a = 2))");
    assert!(program.lambdas[0].captures[0].by_cell && program.lambdas[1].captures[0].by_cell);
    assert!(program.units[0].locals[0].assigned);
}

#[test]
fn capture_resolves_at_the_lambda_position_not_at_the_use() {
    let program = resolve("(w := 1; h := \\-> (i := \\-> w; w := 5; [i(), w]); h())");
    let inner = &program.lambdas[0];
    let outer = &program.lambdas[1];
    assert_eq!(outer.captures, vec![Capture { source: local(0), by_cell: false }]);
    assert_eq!(inner.captures, vec![Capture { source: VarRef::Capture(0), by_cell: false }]);
    let Expr::Block(body) = &outer.body else { panic!() };
    let Some(Expr::List(elements)) = &body.value else { panic!() };
    assert_eq!(elements[1], Expr::Var(local(1)));
    assert_eq!(outer.locals[1].name, "w");
}

#[test]
fn inner_parameter_shadows_the_outer_variable() {
    let program = resolve("(c := 1; \\c -> c)");
    assert!(program.lambdas[0].captures.is_empty());
    assert!(!program.units[0].locals[0].captured);
}

#[test]
fn globals_are_never_captured() {
    let program = resolve("x := 1; f := \\-> x;");
    let lambda = lambda_of(&program, "f");
    assert!(lambda.captures.is_empty());
    assert_eq!(lambda.body, global_var(&program, "x"));
}

#[test]
fn global_ids_are_stable_across_units() {
    let program = resolve_units(&[("f := \\-> g();", UnitKind::Program), ("g := \\-> 1; f()", UnitKind::Program)], &[]);
    let g = global(&program, "g");
    assert_eq!(call(&lambda_of(&program, "f").body).callee, Expr::Var(VarRef::Global(g)));
    assert!(matches!(program.units[1].body.statements[0], Statement::DeclareGlobal { global, .. } if global == g));
    assert_eq!(program.known_global(g), Some(KnownGlobal::Lambda(LambdaId(1))));
}

#[test]
fn bare_identifier_argument_of_an_unknown_callee_is_a_binding() {
    let program = resolve("(x := [1]; f := \\ref l -> (l = l append 1); f(x); x)");
    let block = value_block(&program.units[0]);
    let Statement::Expr(expr) = &block.statements[2] else { panic!() };
    assert_eq!(call(expr).args, vec![Arg::Binding(local(0))]);
    assert_eq!(call(expr).callee, Expr::Var(local(1)));
    assert!(program.units[0].locals[0].passed_as_binding && program.units[0].locals[0].needs_cell());
    let lambda = &program.lambdas[0];
    assert!(lambda.by_reference);
    assert_eq!(lambda.locals[0].kind, LocalKind::ReferenceParameter);
    assert!(lambda.locals[0].assigned && lambda.locals[0].needs_cell());
    let Expr::Block(body) = &lambda.body else { panic!() };
    let Some(Expr::Assign { target, value }) = &body.value else { panic!() };
    assert_eq!(*target, local(0));
    assert_eq!(call(value).args, vec![Arg::LateRead(local(0)), Arg::Value(Expr::Number(1))]);
}

#[test]
fn builtin_callee_reads_bare_identifiers_late() {
    let program = resolve("(a := 1; a + a)");
    let block = value_block(&program.units[0]);
    assert_eq!(call(block.value.as_ref().unwrap()).args, vec![Arg::LateRead(local(0)), Arg::LateRead(local(0))]);
    assert!(!program.units[0].locals[0].needs_cell());

    let program = resolve("g := 1; g + g");
    let g = VarRef::Global(global(&program, "g"));
    assert_eq!(call(program.units[0].body.value.as_ref().unwrap()).args, vec![Arg::LateRead(g), Arg::LateRead(g)]);
    assert!(!program.global(global(&program, "g")).passed_as_binding);
}

#[test]
fn constant_global_argument_is_passed_by_value() {
    let program = resolve("(l := [1]; f := \\ref x -> x; f(print); l each print)");
    let block = value_block(&program.units[0]);
    let Statement::Expr(expr) = &block.statements[2] else { panic!() };
    assert_eq!(call(expr).args, vec![Arg::Value(global_var(&program, "print"))]);
    assert_eq!(call(block.value.as_ref().unwrap()).args, vec![Arg::LateRead(local(0)), Arg::Value(global_var(&program, "print"))]);
    assert!(!program.global(global(&program, "print")).passed_as_binding);
}

#[test]
fn mutable_global_argument_of_an_unknown_callee_is_a_binding() {
    let program = resolve("f := \\ref l -> l; x := 1; f(x)");
    let x = global(&program, "x");
    assert_eq!(call(program.units[0].body.value.as_ref().unwrap()).args, vec![Arg::Binding(VarRef::Global(x))]);
    assert!(program.global(x).passed_as_binding);
    assert_eq!(program.known_global(x), None);
}

#[test]
fn call_labels() {
    let label = |text: &str| call(resolve(text).units[0].body.value.as_ref().unwrap()).label.clone();
    assert_eq!(label("f(1)"), "f");
    assert_eq!(label("(f)(1)"), "<unknown>");
    assert_eq!(label("(\\-> 1)()"), "<unknown>");
    assert_eq!(label("1 + 2"), "+");
    assert_eq!(label("l map f"), "map");
    let program = resolve("- 1");
    let negation = call(program.units[0].body.value.as_ref().unwrap());
    assert_eq!(negation.label, "-");
    assert_eq!(negation.args, vec![Arg::Value(Expr::Number(0)), Arg::Value(Expr::Number(1))]);
}

#[test]
fn local_redeclaration_fails_after_the_value() {
    let program = resolve("(x := 1; x := x + 1; x)");
    let block = value_block(&program.units[0]);
    assert_eq!(block.statements.len(), 3);
    assert!(matches!(block.statements[0], Statement::DeclareLocal { local: LocalId(0), .. }));
    let Statement::Expr(value) = &block.statements[1] else { panic!() };
    assert_eq!(call(value).args[0], Arg::LateRead(local(0)));
    assert_eq!(block.statements[2], Statement::Expr(fail(Failure::AlreadyDeclared("x".to_owned()))));
    assert_eq!(block.value, Some(Expr::Var(local(0))));
    assert_eq!(program.units[0].locals.len(), 1);
}

#[test]
fn global_redeclaration_stays_a_run_time_check() {
    let program = resolve("x := 1; x := 2; print := 3;");
    let x = global(&program, "x");
    let print = global(&program, "print");
    assert_eq!(program.units[0].body.statements, vec![
        Statement::DeclareGlobal { global: x, value: Expr::Number(1) },
        Statement::DeclareGlobal { global: x, value: Expr::Number(2) },
        Statement::DeclareGlobal { global: print, value: Expr::Number(3) },
    ]);
    assert_eq!(program.global(x).init, GlobalInit::Unknown);
    assert_eq!(program.global(print).init, GlobalInit::Builtin(print));
}

#[test]
fn non_identifier_assignment_target_fails_before_the_value() {
    let program = resolve("1 = (\\-> 1)");
    assert_eq!(program.units[0].body.value, Some(fail(Failure::InvalidAssignmentTarget)));
    assert!(program.lambdas.is_empty());
    let program = resolve("(x := 1; (x) = 2)");
    assert_eq!(value_block(&program.units[0]).value, Some(fail(Failure::InvalidAssignmentTarget)));
}

#[test]
fn number_literal_range() {
    assert_eq!(resolve("9223372036854775807").units[0].body.value, Some(Expr::Number(i64::MAX)));
    assert_eq!(resolve("9223372036854775808").units[0].body.value, Some(fail(Failure::NumberLiteralOutOfRange)));
    let program = resolve("[1, 9223372036854775808]");
    assert_eq!(program.units[0].body.value, Some(Expr::List(vec![Expr::Number(1), fail(Failure::NumberLiteralOutOfRange)])));
}

#[test]
fn assignment_resolves_local_capture_and_global() {
    let program = resolve("g := 0; (a := 1; a = 2; \\-> (a = 3; g = 4))");
    let g = global(&program, "g");
    let block = value_block(&program.units[0]);
    assert_eq!(block.statements[1], Statement::Expr(Expr::Assign { target: local(0), value: Box::new(Expr::Number(2)) }));
    let Expr::Block(body) = &program.lambdas[0].body else { panic!() };
    assert_eq!(body.statements[0], Statement::Expr(Expr::Assign { target: VarRef::Capture(0), value: Box::new(Expr::Number(3)) }));
    assert_eq!(body.value, Some(Expr::Assign { target: VarRef::Global(g), value: Box::new(Expr::Number(4)) }));
    assert!(program.global(g).assigned);
    assert_eq!(program.known_global(g), None);
}

#[test]
fn assignment_to_a_constant_fails() {
    assert_eq!(resolve("print = 1").units[0].body.value, Some(fail(Failure::ConstantAssignment("print".to_owned()))));
    let program = resolve_units(&[("len := \\ref l -> 0;", UnitKind::Library), ("len = (\\-> 1)", UnitKind::Program)], &[]);
    assert_eq!(program.units[1].body.value, Some(fail(Failure::ConstantAssignment("len".to_owned()))));
    assert_eq!(program.lambdas.len(), 1);
    let program = resolve("(print := 1; print = 2)");
    assert_eq!(value_block(&program.units[0]).value, Some(Expr::Assign { target: local(0), value: Box::new(Expr::Number(2)) }));
}

#[test]
fn library_declarations_are_constant_before_their_declaration() {
    let program = resolve_units(&[("user := \\f -> f(later); later := 1;", UnitKind::Library)], &[]);
    let later = global(&program, "later");
    assert!(program.global(later).constant);
    assert_eq!(call(&lambda_of(&program, "user").body).args, vec![Arg::Value(Expr::Var(VarRef::Global(later)))]);
    assert!(!program.global(later).passed_as_binding);
    let program = resolve("user := \\f -> f(later); later := 1;");
    assert!(program.global(global(&program, "later")).passed_as_binding);
}

#[test]
fn global_initializers() {
    let program = resolve("f := \\-> 1; alias := print; number := 1; wrapped := (\\-> 1); f = 2; missing");
    assert_eq!(program.global(global(&program, "f")).init, GlobalInit::Lambda(LambdaId(0)));
    assert_eq!(program.known_global(global(&program, "f")), None);
    let print = global(&program, "print");
    assert_eq!(program.known_global(global(&program, "alias")), Some(KnownGlobal::Builtin(print)));
    assert_eq!(program.global(global(&program, "number")).init, GlobalInit::Unknown);
    assert_eq!(program.global(global(&program, "wrapped")).init, GlobalInit::Unknown);
    assert_eq!(program.global(global(&program, "missing")).init, GlobalInit::Undeclared);
    let program = resolve("f := \\-> 1;");
    assert_eq!(program.known_global(global(&program, "f")), Some(KnownGlobal::Lambda(LambdaId(0))));
}

#[test]
fn unit_value_is_optional() {
    assert_eq!(resolve("x := 1;").units[0].body.value, None);
    assert_eq!(resolve("1").units[0].body.value, Some(Expr::Number(1)));
    assert_eq!(resolve("").units[0].body, Block::default());
}

#[test]
fn static_include() {
    let files = [("a.fm", "y := 2; y"), ("b.fm", "source('c.fm')"), ("c.fm", "source('b.fm'); 1")];
    let program = resolve_units(&[("source('a.fm'); source 'a.fm'", UnitKind::Program)], &files);
    assert_eq!(program.units.len(), 2);
    assert_eq!(program.units[0].body.statements, vec![Statement::Expr(Expr::Include(UnitId(1)))]);
    assert_eq!(program.units[0].body.value, Some(Expr::Include(UnitId(1))));
    assert!(matches!(program.units[1].body.statements[0], Statement::DeclareGlobal { .. }));

    let program = resolve_units(&[("source('b.fm')", UnitKind::Program)], &files);
    assert_eq!(program.units.len(), 3);
    assert_eq!(program.units[1].body.value, Some(Expr::Include(UnitId(2))));
    assert_eq!(program.units[2].body.statements, vec![Statement::Expr(Expr::Include(UnitId(1)))]);

    let program = resolve_units(&[("source('missing.fm')", UnitKind::Program)], &files);
    assert_eq!(program.units[0].body.value, Some(fail(Failure::Include("cannot read 'missing.fm'".to_owned()))));
    assert_eq!(program.units.len(), 1);
}

#[test]
fn other_uses_of_source_are_ordinary() {
    let files = [("a.fm", "1")];
    let program = resolve_units(&[("p := 'a.fm'; source(p)", UnitKind::Program)], &files);
    let dynamic = call(program.units[0].body.value.as_ref().unwrap());
    assert_eq!(dynamic.label, "source");
    assert_eq!(dynamic.args, vec![Arg::LateRead(VarRef::Global(global(&program, "p")))]);
    assert_eq!(program.units.len(), 1);

    let program = resolve_units(&[("(source := \\p -> p; source('a.fm'))", UnitKind::Program)], &files);
    assert_eq!(program.units.len(), 1);
    assert_eq!(call(value_block(&program.units[0]).value.as_ref().unwrap()).callee, Expr::Var(local(0)));

    let program = resolve_units(&[("source('a.fm', 'a.fm')", UnitKind::Program)], &files);
    assert_eq!(program.units.len(), 1);
}

struct Checker<'p> {
    program: &'p Program,
}

impl Checker<'_> {
    fn function(&self, locals: &[Local], captures: &[Capture], body: &Expr) {
        self.expr(locals, captures, body);
    }

    fn var(&self, locals: &[Local], captures: &[Capture], var: VarRef) {
        match var {
            VarRef::Global(id) => assert!((id.0 as usize) < self.program.globals.len()),
            VarRef::Local(id) => assert!((id.0 as usize) < locals.len()),
            VarRef::Capture(position) => assert!((position as usize) < captures.len()),
        }
    }

    fn writable(&self, locals: &[Local], captures: &[Capture], var: VarRef) {
        match var {
            VarRef::Global(id) => assert!(!self.program.global(id).constant),
            VarRef::Local(id) => assert!(locals[id.0 as usize].needs_cell() || !locals[id.0 as usize].captured),
            VarRef::Capture(position) => assert!(captures[position as usize].by_cell),
        }
    }

    fn block(&self, locals: &[Local], captures: &[Capture], block: &Block) {
        for statement in &block.statements {
            match statement {
                Statement::DeclareLocal { local, value } => {
                    assert_eq!(locals[local.0 as usize].kind, LocalKind::Declared);
                    self.expr(locals, captures, value);
                }
                Statement::DeclareGlobal { global, value } => {
                    self.var(locals, captures, VarRef::Global(*global));
                    self.expr(locals, captures, value);
                }
                Statement::Expr(expr) => self.expr(locals, captures, expr),
            }
        }
        if let Some(value) = &block.value {
            self.expr(locals, captures, value);
        }
    }

    fn expr(&self, locals: &[Local], captures: &[Capture], expr: &Expr) {
        match expr {
            Expr::Number(_) | Expr::String(_) | Expr::Boolean(_) | Expr::Fail(_) => {}
            Expr::List(elements) => elements.iter().for_each(|element| self.expr(locals, captures, element)),
            Expr::Var(var) => self.var(locals, captures, *var),
            Expr::Assign { target, value } => {
                self.var(locals, captures, *target);
                self.writable(locals, captures, *target);
                self.expr(locals, captures, value);
            }
            Expr::Call(call) => {
                self.expr(locals, captures, &call.callee);
                for arg in &call.args {
                    match arg {
                        Arg::Value(value) => self.expr(locals, captures, value),
                        Arg::LateRead(var) => self.var(locals, captures, *var),
                        Arg::Binding(var) => {
                            self.var(locals, captures, *var);
                            match *var {
                                VarRef::Global(id) => assert!(self.program.global(id).passed_as_binding && !self.program.global(id).constant),
                                VarRef::Local(id) => assert!(locals[id.0 as usize].needs_cell()),
                                VarRef::Capture(position) => assert!(captures[position as usize].by_cell),
                            }
                        }
                    }
                }
            }
            Expr::Block(block) => self.block(locals, captures, block),
            Expr::If(if_expression) => {
                assert!(!if_expression.branches.is_empty());
                for branch in &if_expression.branches {
                    self.expr(locals, captures, &branch.condition);
                    self.block(locals, captures, &branch.then);
                }
                if let Some(otherwise) = &if_expression.otherwise {
                    self.block(locals, captures, otherwise);
                }
            }
            Expr::Lambda(id) => {
                let lambda = self.program.lambda(*id);
                for capture in &lambda.captures {
                    match capture.source {
                        VarRef::Global(_) => panic!("a capture never names a global"),
                        VarRef::Local(local) => {
                            assert!(locals[local.0 as usize].captured);
                            assert_eq!(capture.by_cell, locals[local.0 as usize].needs_cell());
                        }
                        VarRef::Capture(position) => assert_eq!(capture.by_cell, captures[position as usize].by_cell),
                    }
                }
            }
            Expr::Include(id) => assert!((id.0 as usize) < self.program.units.len()),
        }
    }
}

fn check(program: &Program) {
    let checker = Checker { program };
    for unit in &program.units {
        checker.block(&unit.locals, &[], &unit.body);
    }
    for lambda in &program.lambdas {
        let parameter_kind = if lambda.by_reference { LocalKind::ReferenceParameter } else { LocalKind::ValueParameter };
        for (position, param) in lambda.params.iter().enumerate() {
            assert_eq!(param.0 as usize, position);
            assert_eq!(lambda.locals[position].kind, parameter_kind);
        }
        for local in &lambda.locals[lambda.params.len()..] {
            assert_eq!(local.kind, LocalKind::Declared);
        }
        checker.function(&lambda.locals, &lambda.captures, &lambda.body);
    }
    for (position, global) in program.globals.iter().enumerate() {
        if let GlobalInit::Lambda(id) = global.init {
            assert!(program.lambda(id).captures.is_empty(), "global '{}'", global.name);
        }
        if global.constant {
            assert!(global.is_stable(), "global '{}' at {position}", global.name);
        }
    }
}

#[test]
fn roots_name_the_given_units_in_order() {
    let resolution = resolution(&[("source('a.fm')", UnitKind::Program), ("2", UnitKind::Program)], &[("a.fm", "1")]);
    assert_eq!(resolution.roots, vec![UnitId(0), UnitId(2)]);
    assert_eq!(resolution.program.units.len(), 3);
    assert_eq!(resolution.program.units[1].body.value, Some(Expr::Number(1)));
}

#[test]
fn later_library_assignment_target_is_constant_in_an_earlier_library() {
    let program = resolve_units(
        &[("f := \\-> (y = 1);", UnitKind::Library), ("y := 0;", UnitKind::Library), ("f(); y", UnitKind::Program)],
        &[],
    );
    check(&program);
    let y = program.global(global(&program, "y"));
    assert!(y.constant && !y.assigned);
    let failure = fail(Failure::ConstantAssignment("y".to_owned()));
    assert_eq!(lambda_of(&program, "f").body, Expr::Block(Box::new(Block { statements: vec![], value: Some(failure) })));
}

#[test]
fn later_library_argument_is_a_value_in_an_earlier_library() {
    let program = resolve_units(
        &[
            ("set := \\ref v -> (v = 2;); g := \\-> set(h);", UnitKind::Library),
            ("h := 1;", UnitKind::Library),
            ("g(); h", UnitKind::Program),
        ],
        &[],
    );
    check(&program);
    let h = global(&program, "h");
    assert!(program.global(h).constant && !program.global(h).passed_as_binding);
    assert_eq!(call(&lambda_of(&program, "g").body).args, vec![Arg::Value(Expr::Var(VarRef::Global(h)))]);
}

const STD: &str = include_str!("../../../fmlib/std.fm");

#[test]
fn library_files_resolve() {
    for text in [include_str!("../../../fmlib/behavior.fm"), include_str!("../../../fmlib/selftest.fm"), "1"] {
        let program = resolve_units(&[(STD, UnitKind::Library), (text, UnitKind::Program)], &[]);
        check(&program);
        assert_eq!(program.units.len(), 2);
        for name in ["len", "map", "fold", "then", "!=", "atoi"] {
            assert!(matches!(program.known_global(global(&program, name)), Some(KnownGlobal::Lambda(_))), "{name}");
        }
        let append = global(&program, "append");
        assert_eq!(program.known_global(global(&program, "push_back")), Some(KnownGlobal::Builtin(append)));
        assert_eq!(program.known_global(global(&program, "+")), Some(KnownGlobal::Builtin(global(&program, "+"))));
    }
}

#[test]
fn resolution_is_deterministic() {
    let once = resolve_units(&[(STD, UnitKind::Library)], &[]);
    let twice = resolve_units(&[(STD, UnitKind::Library)], &[]);
    assert_eq!(once, twice);
}

#[test]
fn facts_reach_the_declaring_local_through_captures() {
    let program = resolve("(a := 1; f := \\x -> x; \\-> f(a))");
    let unit = &program.units[0];
    assert!(unit.locals[0].passed_as_binding && unit.locals[0].captured && unit.locals[0].needs_cell());
    assert!(unit.locals[1].captured && !unit.locals[1].needs_cell());
    let closure = &program.lambdas[1];
    assert_eq!(closure.captures, vec![
        Capture { source: local(1), by_cell: false },
        Capture { source: local(0), by_cell: true },
    ]);
    assert_eq!(call(&closure.body).callee, Expr::Var(VarRef::Capture(0)));
    assert_eq!(call(&closure.body).args, vec![Arg::Binding(VarRef::Capture(1))]);
}

#[test]
fn captured_reference_parameter_is_by_cell() {
    let program = resolve("f := \\ref p -> \\-> p;");
    assert_eq!(program.lambdas[0].captures, vec![Capture { source: local(0), by_cell: true }]);
    let program = resolve("f := \\p -> \\-> p;");
    assert_eq!(program.lambdas[0].captures, vec![Capture { source: local(0), by_cell: false }]);
}

#[test]
fn index_argument_of_a_local_callee_is_a_binding() {
    let program = resolve("(l := [1]; i := 0; l(i))");
    let block = value_block(&program.units[0]);
    assert_eq!(call(block.value.as_ref().unwrap()).args, vec![Arg::Binding(local(1))]);
    assert_eq!(call(block.value.as_ref().unwrap()).label, "l");
}

#[test]
fn std_facts() {
    let program = resolve_units(&[(STD, UnitKind::Library)], &[]);
    let len = lambda_of(&program, "len");
    assert!(len.by_reference);
    assert_eq!(len.locals.iter().map(|local| local.name.as_str()).collect::<Vec<_>>(), ["l", "res"]);
    assert!(len.locals[1].captured && len.locals[1].assigned && len.locals[1].needs_cell());
    let not_equal = lambda_of(&program, "!=");
    let outer = call(&not_equal.body);
    assert_eq!(outer.label, "!");
    let Arg::Value(inner) = &outer.args[0] else { panic!() };
    assert_eq!(call(inner).label, "==");
    assert_eq!(call(inner).args, vec![Arg::LateRead(local(0)), Arg::LateRead(local(1))]);
    let then = lambda_of(&program, "then");
    assert_eq!(call(&then.body).args, vec![Arg::Binding(local(0))]);
    assert_eq!(call(&then.body).callee, Expr::Var(local(1)));
    assert!(program.globals.iter().all(|global| global.constant));
    assert_eq!(program.lambdas.len(), 54);
}
