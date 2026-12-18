use crate::check;
use crate::tools::{self, Https};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: hard-eng --version | tools install | tools path <name> | check --base <commit> [--root <dir>] [--records <dir>]";

pub fn run(args: &[String]) -> ExitCode {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["--version"] => {
            println!("hard-eng {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["tools", "install"] => finish(tools_install()),
        ["tools", "path", name] => finish(tools_path(name)),
        ["check", rest @ ..] => match parse_check(rest) {
            Some(parsed) => run_check(parsed),
            None => {
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn finish(result: Result<(), tools::ToolsError>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hard-eng: {error}");
            ExitCode::FAILURE
        }
    }
}

fn current_platform() -> Result<&'static str, tools::ToolsError> {
    tools::platform().ok_or_else(|| tools::ToolsError::NoPlatform {
        tool: "every tool".into(),
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
    })
}

fn tools_install() -> Result<(), tools::ToolsError> {
    let lock = tools::embedded_lock()?;
    let data = tools::data_dir_from_env()?;
    for (name, done) in tools::install_all(&lock, current_platform()?, &data, &Https)? {
        let state = if done.fresh {
            "installed"
        } else {
            "already installed"
        };
        println!("{name} {} {state}: {}", done.version, done.path.display());
    }
    Ok(())
}

fn tools_path(name: &str) -> Result<(), tools::ToolsError> {
    let lock = tools::embedded_lock()?;
    let data = tools::data_dir_from_env()?;
    let path = tools::binary_path(&lock, name, current_platform()?, &data)?;
    println!("{}", path.display());
    Ok(())
}

struct CheckArgs {
    root: PathBuf,
    base: String,
    records: Option<PathBuf>,
}

fn parse_check(words: &[&str]) -> Option<CheckArgs> {
    let mut root = None;
    let mut base = None;
    let mut records = None;
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        let value = rest.next()?;
        let slot = match *flag {
            "--root" => &mut root,
            "--base" => &mut base,
            "--records" => &mut records,
            _ => return None,
        };
        if slot.replace((*value).to_owned()).is_some() {
            return None;
        }
    }
    Some(CheckArgs {
        root: PathBuf::from(root.unwrap_or_else(|| ".".into())),
        base: base?,
        records: records.map(PathBuf::from),
    })
}

fn run_check(args: CheckArgs) -> ExitCode {
    match prepare_check(args)
        .and_then(|options| check::run(&options).map_err(|error| error.to_string()))
    {
        Ok(summary) => {
            for line in &summary.lines {
                if summary.passed {
                    println!("{line}");
                } else {
                    eprintln!("{line}");
                }
            }
            if summary.passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(message) => {
            eprintln!("hard-eng: {message}");
            ExitCode::FAILURE
        }
    }
}

fn prepare_check(args: CheckArgs) -> Result<check::Options, String> {
    let lock = tools::embedded_lock().map_err(|error| error.to_string())?;
    let data = tools::data_dir_from_env().map_err(|error| error.to_string())?;
    let platform = current_platform().map_err(|error| error.to_string())?;
    let bun = tools::binary_path(&lock, "bun", platform, &data).map_err(|error| {
        format!("{error} Then run bun install --frozen-lockfile in the project.")
    })?;
    Ok(check::Options {
        root: args.root,
        base: args.base,
        records: args.records.unwrap_or_else(|| data.join("records")),
        bun,
    })
}
