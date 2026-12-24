fn main() { if let Err(e)=voltrix::daemon::run_daemon() { eprintln!("VOLTRIX daemon fatal: {e:#}"); std::process::exit(1); } }
