#![deny(dead_code)]

mod common;

use common::{both_modes, Mode};

both_modes!(run_behavior);

fn run_behavior(mode: Mode) {
    let _ = mode.run_file("fmlib/behavior.fm");
}
