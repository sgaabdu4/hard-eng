//! Which versions fell behind, told from a dated copy of what the registries said. No job reads it.

mod packages;
mod refresh;
pub mod rule;
pub mod store;
mod tell;
mod tree;
mod unread;

use crate::git::shell_word;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::SystemTime;

const USAGE: &str =
    "usage: hard-eng versions [--base <commit>] [--root <dir>] | versions refresh [--root <dir>]";
const NOT_KNOWN: u8 = 2;

struct Asked {
    root: PathBuf,
    base: Option<String>,
}

impl Asked {
    fn parse(words: &[&str], may_name_base: bool) -> Option<Asked> {
        let (mut root, mut base) = (None, None);
        let (pairs, []) = words.as_chunks::<2>() else {
            return None;
        };
        for [flag, value] in pairs {
            let slot = match *flag {
                "--root" => &mut root,
                "--base" if may_name_base => &mut base,
                _ => return None,
            };
            if slot.replace(*value).is_some() {
                return None;
            }
        }
        Some(Asked {
            root: PathBuf::from(root.unwrap_or(".")),
            base: base.map(str::to_owned),
        })
    }

    fn repair(&self) -> String {
        let step = "Next step: hard-eng versions refresh";
        if self.root == Path::new(".") {
            step.to_owned()
        } else {
            format!("{step} --root {}", shell_word(&self.root))
        }
    }
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let done = match words {
        ["refresh", rest @ ..] => Asked::parse(rest, false).map(|asked| refresh::run(&asked.root)),
        rest => Asked::parse(rest, true).map(|asked| tell::run(&asked)),
    };
    match done {
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(NOT_KNOWN)
        }
        Some(Ok(said)) => {
            for line in said.lines {
                println!("{}", told(&line));
            }
            if said.is_late {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Some(Err(why)) => {
            eprintln!("hard-eng versions: {}", told(&why));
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
