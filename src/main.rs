use std::process::ExitCode;

fn main() -> ExitCode {
    let mut words = std::env::args();
    let typed = words.next();
    let args: Vec<String> = words.collect();
    hard_eng::cli::run(typed.as_deref(), &args)
}
