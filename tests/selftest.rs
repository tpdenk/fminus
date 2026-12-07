#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(run_selftest);

fn run_selftest(mode: Mode) {
    let _ = mode.run_file("fmlib/selftest.fm");
}
