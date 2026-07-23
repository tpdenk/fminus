// BASELINE (current interpreter, pre-refactor), K=15:
//   N=1000: min=7.28ms  median=7.42ms
//   N=2000: min=16.87ms median=17.19ms
//   ratio median(2000)/median(1000) = 2.32x
//
// POST-REFACTOR (immutable Value + im::Vector, O(1) append), K=15:
//   N=1000: min=1.46ms median=2.25ms
//   N=2000: min=2.48ms median=2.57ms
//   ratio median(2000)/median(1000) = 1.15x (quadratic term eliminated)
//
// Program executed (per N), list-rebuild is quadratic on the current interpreter:
//   acc := [];
//   1..N each \i -> (acc = acc append i);
//   acc fold \a, b -> a + b

use std::time::{Duration, Instant};

const K: usize = 15;

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn program(n: usize) -> String {
    format!(
        "acc := [];\n1..{n} each \\i -> (acc = acc append i);\nacc fold \\a, b -> a + b\n"
    )
}

fn bench(n: usize) -> (Duration, Duration) {
    let src = program(n);
    let mut samples = Vec::with_capacity(K);
    for _ in 0..K {
        let start = Instant::now();
        let result = fminus::interpret_str(&src);
        samples.push(start.elapsed());
        std::hint::black_box(&result);
    }
    let min = samples.iter().copied().min().unwrap();
    (min, median(samples))
}

fn main() {
    let (min1, med1) = bench(1000);
    let (min2, med2) = bench(2000);
    let ratio = med2.as_secs_f64() / med1.as_secs_f64();
    println!("execute N=1000, K={K}: min={min1:?} median={med1:?}");
    println!("execute N=2000, K={K}: min={min2:?} median={med2:?}");
    println!("ratio median(2000)/median(1000) = {ratio:.2}x");
}
