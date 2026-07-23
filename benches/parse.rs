// BASELINE (current interpreter, pre-refactor): parse 2000 statements, K=15: min=2.71ms median=2.74ms.

use std::time::{Duration, Instant};

const K: usize = 15;
const STATEMENTS: usize = 2000;

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn ident_suffix(mut i: usize) -> String {
    // identifiers cannot contain digits (grammar: [a-zA-Z_...]), so map to letters.
    let mut s = String::new();
    loop {
        s.insert(0, (b'a' + (i % 26) as u8) as char);
        i /= 26;
        if i == 0 {
            break;
        }
    }
    s
}

fn main() {
    let mut src = String::new();
    for i in 0..STATEMENTS {
        let name = ident_suffix(i);
        src.push_str(&format!("x{name} := {i} + {i};\n"));
    }

    let mut samples = Vec::with_capacity(K);
    for _ in 0..K {
        let start = Instant::now();
        let parsed = parser::parse(&src);
        samples.push(start.elapsed());
        std::hint::black_box(&parsed);
    }

    let min = samples.iter().copied().min().unwrap();
    let med = median(samples);
    println!("parse {STATEMENTS} statements, K={K}: min={min:?} median={med:?}");
}
