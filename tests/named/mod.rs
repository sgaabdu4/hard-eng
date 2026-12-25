use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

/// A start of the program by its name, as from the `PATH`. A start by a path puts that path into each printed command.
pub fn named(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(&program);
    if Path::new(&program).ends_with("hard-eng") {
        std::os::unix::process::CommandExt::arg0(&mut command, "hard-eng");
    }
    command
}
