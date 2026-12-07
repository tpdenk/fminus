mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use common::STD;

struct Counting;

thread_local! {
    static LIVE: Cell<isize> = const { Cell::new(0) };
}

fn adjust(bytes: isize) {
    let _ = LIVE.try_with(|live| live.set(live.get() + bytes));
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = System.alloc(layout);
        if !pointer.is_null() {
            adjust(layout.size() as isize);
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer = System.alloc_zeroed(layout);
        if !pointer.is_null() {
            adjust(layout.size() as isize);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        System.dealloc(pointer, layout);
        adjust(-(layout.size() as isize));
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let moved = System.realloc(pointer, layout, new_size);
        if !moved.is_null() {
            adjust(new_size as isize - layout.size() as isize);
        }
        moved
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn live_bytes() -> isize {
    LIVE.with(Cell::get)
}

fn run_ok(units: &[&str]) {
    let result = compiler::run(units);
    assert!(result.is_ok(), "{units:?}: {}", result.unwrap_err());
}

fn assert_balanced(units: &[&str]) {
    run_ok(units);
    run_ok(units);
    let before = live_bytes();
    for _ in 0..3 {
        run_ok(units);
    }
    assert_eq!(live_bytes(), before, "{units:?}");
}

#[test]
fn strings_and_lists_in_globals() {
    assert_balanced(&["s := 'a' $ 'b'; l := [s, [s]]; 0"]);
}

#[test]
fn unused_statement_values() {
    assert_balanced(&["'x' $ 'y'; [1, [2]]; 0"]);
}

#[test]
fn assignments_with_and_without_a_used_result() {
    assert_balanced(&["x := 'a'; y := (x = 'b' $ 'c'); x = 'd' $ 'e'; 0"]);
}

#[test]
fn if_with_a_counted_condition() {
    assert_balanced(&["if ('s' $ 't') (1) else (2)"]);
}

#[test]
fn locals_in_both_storages() {
    assert_balanced(&["r := (a := 'p' $ 'q'; b := [a]; f := \\-> b; g := \\-> (a = 'z'); f()); r"]);
}

#[test]
fn closures_and_captured_cells() {
    assert_balanced(&["mk := \\start -> (c := start; \\-> (c = c + 1; c)); f := mk(10); f(); f()"]);
    assert_balanced(&[
        "cell := (x := 0; [\\-> x, \\v -> x = v]); g := cell(0); s := cell(1); s('hello'); g()",
    ]);
}

#[test]
fn reference_parameters_with_values_and_variables() {
    assert_balanced(&["f := \\ref a -> (a = a $ '!'); x := 'x'; f(x); f('y' $ 'z'); x"]);
}

#[test]
fn value_parameter_from_a_cell_entry() {
    assert_balanced(&["f := \\a -> a $ a; x := 'x' $ 'y'; f(x)"]);
}

#[test]
fn extra_arguments() {
    assert_balanced(&["f := \\-> 0; f('a' $ 'b', ['c'])"]);
}

#[test]
fn each_with_a_capturing_callback() {
    assert_balanced(&["acc := []; ['a', 'b'] each \\v -> (acc = acc append (v $ v)); acc"]);
}

#[test]
fn callee_changes_during_the_arguments() {
    assert_balanced(&["f := \\a -> 'one'; g := \\a -> 'two'; f((f = g))"]);
}

#[test]
fn list_of_closures() {
    assert_balanced(&["l := [\\-> 'a', \\x -> x]; (l(1))('b' $ 'c')"]);
}

#[test]
fn late_reads_and_list_indexing() {
    assert_balanced(&["x := 'a'; y := x $ (x = 'b'); l := [x, y]; i := 1; l(i)"]);
}

#[test]
fn standard_library_programs() {
    assert_balanced(&[STD, "[1, 2, 3] map \\x -> [x, 'v'] then reverse"]);
    assert_balanced(&[STD, "'a,b,c' split ','"]);
}

#[test]
fn failing_program() {
    let units = ["x := ['a' $ 'b']; error('stop')"];
    for _ in 0..5 {
        assert!(compiler::run(&units).is_err());
    }
    assert_eq!(
        compiler::run(&["1 + 1"]).unwrap().unwrap().number(),
        Some(2)
    );
}
