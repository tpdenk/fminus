use std::collections::HashSet;

use parser::{Block, ConditionAndBlock, Expression, Identifier, Lambda, Statement};

/// Identifiers referenced in `lam.body` that are bound neither by the lambda's
/// parameters nor by a declaration preceding their use. Returned deduplicated
/// in first-seen order. These are the bindings a closure must capture.
pub fn free_vars(lam: &Lambda) -> Vec<Identifier> {
    let bound: HashSet<Identifier> = lam.parameters.iter().cloned().collect();
    let mut out = vec![];
    let mut seen = HashSet::new();
    free_expr(&lam.body, &bound, &mut out, &mut seen);
    out
}

fn add_use(
    id: &Identifier,
    bound: &HashSet<Identifier>,
    out: &mut Vec<Identifier>,
    seen: &mut HashSet<Identifier>,
) {
    if !bound.contains(id) && seen.insert(id.clone()) {
        out.push(id.clone());
    }
}

fn free_expr(
    expr: &Expression,
    bound: &HashSet<Identifier>,
    out: &mut Vec<Identifier>,
    seen: &mut HashSet<Identifier>,
) {
    match expr {
        Expression::Identifier(id) => add_use(id, bound, out, seen),
        Expression::NumberLiteral(_)
        | Expression::StringLiteral(_)
        | Expression::BooleanLiteral(_) => {}
        Expression::ListLiteral(list) => {
            for element in &list.0 {
                free_expr(element, bound, out, seen);
            }
        }
        Expression::FunctionCall(call) => {
            free_expr(&call.function, bound, out, seen);
            for arg in &call.arguments {
                free_expr(arg, bound, out, seen);
            }
        }
        Expression::Block(block) => free_block(block, bound, out, seen),
        Expression::Lambda(inner) => {
            let mut inner_bound = bound.clone();
            inner_bound.extend(inner.parameters.iter().cloned());
            free_expr(&inner.body, &inner_bound, out, seen);
        }
        Expression::Assignment(assignment) => {
            if let Expression::Identifier(id) = &assignment.lvalue {
                add_use(id, bound, out, seen);
            } else {
                free_expr(&assignment.lvalue, bound, out, seen);
            }
            free_expr(&assignment.rvalue, bound, out, seen);
        }
        Expression::If(if_expr) => {
            free_cond(&if_expr.the_if, bound, out, seen);
            for cond in &if_expr.else_if {
                free_cond(cond, bound, out, seen);
            }
            if let Some(otherwise) = &if_expr.otherwise {
                free_block(otherwise, bound, out, seen);
            }
        }
    }
}

fn free_cond(
    cond: &ConditionAndBlock,
    bound: &HashSet<Identifier>,
    out: &mut Vec<Identifier>,
    seen: &mut HashSet<Identifier>,
) {
    free_expr(&cond.condition, bound, out, seen);
    free_block(&cond.then, bound, out, seen);
}

fn free_block(
    block: &Block,
    bound: &HashSet<Identifier>,
    out: &mut Vec<Identifier>,
    seen: &mut HashSet<Identifier>,
) {
    let mut local = bound.clone();
    for statement in &block.statements {
        match statement {
            Statement::Declaration(declaration) => {
                free_expr(&declaration.value, &local, out, seen);
                local.insert(declaration.name.clone());
            }
            Statement::Expression(expression) => free_expr(expression, &local, out, seen),
        }
    }
    if let Some(value) = &block.value {
        free_expr(value, &local, out, seen);
    }
}
