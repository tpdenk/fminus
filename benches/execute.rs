use std::time::{Duration, Instant};

const SAMPLES: usize = 15;
const STDLIB: &str = include_str!("../fmlib/std.fm");

struct Timing {
    min: Duration,
    median: Duration,
}

fn timing(mut samples: Vec<Duration>) -> Timing {
    samples.sort_unstable();
    Timing {
        min: samples[0],
        median: samples[samples.len() / 2],
    }
}

fn list_rebuild_program(n: usize) -> String {
    format!("acc := [];\n1..{n} each \\i -> (acc = acc append i);\nacc fold \\a, b -> a + b\n")
}

fn recursion_program(n: usize) -> String {
    format!("fib := \\n -> if (n < 2) (n) else (fib(n - 1) + fib(n - 2));\nfib({n})\n")
}

fn total(run: impl Fn(&str) -> Option<fminus::Value>, program: &str) -> Timing {
    timing(
        (0..SAMPLES)
            .map(|_| {
                let start = Instant::now();
                let result = run(program);
                let elapsed = start.elapsed();
                std::hint::black_box(&result);
                elapsed
            })
            .collect(),
    )
}

fn compile_then_run(program: &str) -> (Timing, Timing) {
    let mut compile_samples = Vec::with_capacity(SAMPLES);
    let mut run_samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let start = Instant::now();
        let compiled =
            compiler::compile(&[STDLIB, program]).unwrap_or_else(|error| panic!("{error}"));
        compile_samples.push(start.elapsed());
        let start = Instant::now();
        let result = compiled.run();
        run_samples.push(start.elapsed());
        std::hint::black_box(&result);
    }
    (timing(compile_samples), timing(run_samples))
}

fn report(workload: &str, phase: &str, timing: &Timing) {
    println!(
        "execute {workload} {phase}: min={:?} median={:?}",
        timing.min, timing.median
    );
}

fn bench(workload: &str, program: &str) -> (Timing, Timing) {
    let interpreted = total(fminus::interpret_str, program);
    let compiled = total(fminus::compile_and_run_str, program);
    let (compile, run) = compile_then_run(program);
    report(workload, "interpreted total", &interpreted);
    report(workload, "compiled total", &compiled);
    report(workload, "compiled compile", &compile);
    report(workload, "compiled run", &run);
    (interpreted, compiled)
}

fn growth(small: &Timing, large: &Timing) -> f64 {
    large.median.as_secs_f64() / small.median.as_secs_f64()
}

fn main() {
    let (interpreted_small, compiled_small) =
        bench("list_rebuild(500)", &list_rebuild_program(500));
    let (interpreted_large, compiled_large) =
        bench("list_rebuild(1000)", &list_rebuild_program(1000));
    println!(
        "list_rebuild median(1000)/median(500): interpreted={:.2}x compiled={:.2}x",
        growth(&interpreted_small, &interpreted_large),
        growth(&compiled_small, &compiled_large)
    );
    bench("fib(22)", &recursion_program(22));
}
