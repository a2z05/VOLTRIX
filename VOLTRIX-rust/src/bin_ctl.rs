fn main() { let args: Vec<String>=std::env::args().skip(1).collect(); if let Err(e)=voltrix::cli::run(&args) { eprintln!("voltrixctl: {e:#}"); std::process::exit(2); } }
