//! Which versions fell behind, told from a dated copy of what the registries said. No job reads it.

mod packages;
mod refresh;
pub mod rule;
pub mod store;
mod tree;
mod unread;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::SystemTime;

const USAGE: &str = "usage: hard-eng versions refresh [--root <dir>]";
const NOT_KNOWN: u8 = 2;

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let done = match words {
        ["refresh"] => refresh::run(&PathBuf::from(".")),
        ["refresh", "--root", root] => refresh::run(&PathBuf::from(root)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(NOT_KNOWN);
        }
    };
    match done {
        Ok(lines) => {
            for line in lines {
                println!("hard-eng versions refresh: {}", told(&line));
            }
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("hard-eng versions refresh: {}", told(&why));
            ExitCode::from(NOT_KNOWN)
        }
    }
}

const WIDTH: usize = 400;

/// Text of a registry is data: one line with no control character, and not without an end.
fn told(line: &str) -> String {
    let line = crate::plain::one_line(line);
    if line.chars().count() <= WIDTH {
        return line;
    }
    let cut: String = line.chars().take(WIDTH).collect();
    format!("{cut}...")
}

/// The second in Unix time. A test gives its own.
fn now() -> Result<u64, String> {
    #[cfg(debug_assertions)]
    if let Ok(given) = std::env::var("HARD_ENG_TEST_NOW") {
        return given
            .parse()
            .map_err(|_| "HARD_ENG_TEST_NOW is no number".to_owned());
    }
    crate::packages::seconds(SystemTime::now())
}
