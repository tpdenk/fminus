mod common;

use common::STD;

const FACTORIAL: &str = "fac := \\n -> if (n == 0) (1) else (n * fac(n - 1)); fac(10)";

#[test]
fn compile_without_run() {
    let compiled = compiler::compile(&[STD, "1 + 1"]);
    assert!(compiled.is_ok());
    drop(compiled);
}

#[test]
fn compile_then_run_equals_run() {
    let compiled = compiler::compile(&[STD, FACTORIAL]).unwrap().run();
    assert_eq!(compiled, compiler::run(&[STD, FACTORIAL]));
    assert_eq!(compiled.unwrap().unwrap().number(), Some(3628800));
}

#[test]
fn repeated_runs() {
    for _ in 0..200 {
        let value = compiler::run(&[STD, FACTORIAL]).unwrap().unwrap();
        assert_eq!(value.number(), Some(3628800));
    }
}

#[test]
fn parallel_threads() {
    let threads: Vec<_> = (0..8)
        .map(|_| {
            std::thread::spawn(|| {
                for _ in 0..10 {
                    let value = compiler::run(&[STD, FACTORIAL]).unwrap().unwrap();
                    assert_eq!(value.number(), Some(3628800));
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}
