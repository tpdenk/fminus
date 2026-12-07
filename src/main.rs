use std::path::PathBuf;

use clap::Parser;
use clap_derive::Parser;

#[derive(Parser)]
struct Args {
    #[arg(index = 1)]
    file: PathBuf,
    #[arg(
        long,
        help = "Run the file with the tree-walking interpreter instead of compiling it to native code"
    )]
    interpret: bool,
}

fn main() {
    let args = Args::parse();
    let result = if args.interpret {
        fminus::interpret_file(&args.file)
    } else {
        fminus::compile_and_run_file(&args.file)
    };
    if let Some(value) = result {
        println!("> {value}");
    }
}
