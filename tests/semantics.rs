fn eval(src: &str) -> String {
    format!("{}", fminus::interpret_str(src).expect("expected a value"))
}

fn number(src: &str) -> i64 {
    fminus::interpret_str(src)
        .expect("expected a value")
        .number()
        .expect("expected a number")
}

#[test]
fn non_ref_leaves_caller_unchanged() {
    let src = "my_pop := \\l -> l then tail then first; x := [1, 2, 3]; my_pop(x); x";
    assert_eq!(eval(src), "[1, 2, 3]", "non-ref call must not mutate the caller list");
}

#[test]
fn ref_mutates_caller_binding() {
    let src = "my_pop_by_ref := \\ref l -> (l = l then tail then last;); x := [1, 2, 3]; my_pop_by_ref(x); x";
    assert_eq!(eval(src), "[2, 3]", "ref call must mutate the caller binding");
}

#[test]
fn if_expression_else_if_chain() {
    let g = "g := \\n -> if (n == 0) ('zero') else if (n == 1) ('one') else ('many'); ";
    assert_eq!(eval(&format!("{g}g(1)")), "one", "g(1) should be one");
    assert_eq!(eval(&format!("{g}g(5)")), "many", "g(5) should be many");
}

#[test]
fn recursion_late_bound_self_reference() {
    let src = "fac := \\n -> if (n == 0) (1) else (n * fac(n - 1)); fac(5)";
    assert_eq!(number(src), 120, "fac(5) should be 120");
}
