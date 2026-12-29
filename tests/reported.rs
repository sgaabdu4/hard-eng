//! The faults that others reported, each with the made-up project that showed it.

#[path = "command/mod.rs"]
mod command;

use hard_eng::fault_example::{Example, Outcome};
use std::fs;
use std::path::Path;

type Tested = Result<(), Box<dyn std::error::Error>>;

#[test]
fn no_reported_fault_comes_back() -> Tested {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reported");
    let command = command::program()?;
    let data = command
        .get_envs()
        .find_map(|(name, value)| value.filter(|_| name == "XDG_DATA_HOME"));
    let mut wrong = Vec::new();
    let mut count = 0;
    for entry in fs::read_dir(folder)? {
        let file = entry?.path();
        count += 1;
        let example = Example::read(&fs::read_to_string(&file)?)?;
        let name = hard_eng::git::shown(&file);
        match example.try_with(Path::new(command.get_program()), data)? {
            Outcome::Gone(_) => {}
            Outcome::Shown => wrong.push(format!("{name}: the fault is there")),
            Outcome::Broken(tail) => wrong.push(format!("{name}: it did not run:\n{tail}")),
        }
    }
    assert!(count > 0, "no example was read");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}
