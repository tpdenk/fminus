#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(
    non_ref_leaves_caller_unchanged,
    ref_mutates_caller_binding,
    if_expression_else_if_chain,
    recursion_late_bound_self_reference,
);

fn non_ref_leaves_caller_unchanged(mode: Mode) {
    let src = "my_pop := \\l -> l then tail then first; x := [1, 2, 3]; my_pop(x); x";
    assert_eq!(
        mode.eval(src),
        "[1, 2, 3]",
        "non-ref call must not mutate the caller list"
    );
}

fn ref_mutates_caller_binding(mode: Mode) {
    let src = "my_pop_by_ref := \\ref l -> (l = l then tail then last;); x := [1, 2, 3]; my_pop_by_ref(x); x";
    assert_eq!(
        mode.eval(src),
        "[2, 3]",
        "ref call must mutate the caller binding"
    );
}

fn if_expression_else_if_chain(mode: Mode) {
    let g = "g := \\n -> if (n == 0) ('zero') else if (n == 1) ('one') else ('many'); ";
    assert_eq!(mode.eval(&format!("{g}g(1)")), "one", "g(1) should be one");
    assert_eq!(
        mode.eval(&format!("{g}g(5)")),
        "many",
        "g(5) should be many"
    );
}

fn recursion_late_bound_self_reference(mode: Mode) {
    let src = "fac := \\n -> if (n == 0) (1) else (n * fac(n - 1)); fac(5)";
    assert_eq!(mode.number(src), 120, "fac(5) should be 120");
}
