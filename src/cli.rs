use crate::tools::{self, Https};
use std::process::ExitCode;

const USAGE: &str = "usage: hard-eng --version | tools install | tools path <name>";

pub fn run(args: &[String]) -> ExitCode {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["--version"] => {
            println!("hard-eng {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["tools", "install"] => finish(tools_install()),
        ["tools", "path", name] => finish(tools_path(name)),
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
