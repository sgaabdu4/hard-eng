//! A test file with no measured time still adds work to its part.
mod scratch;

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// The program of all tests: it lists the four of them, and writes down the names that it is started with.
const ALL: &str = r#"#!/bin/sh
case "$*" in
    *--list*) printf '%s: test\n' a::works b::works c::works long::works ;;
    *) echo "$*" >> "$CALLS" ;;
esac
"#;

#[test]
fn files_of_no_measured_time_are_spread_over_the_parts() -> Result<(), Box<dyn Error>> {
    let root = scratch::scratch("gate-spread")?;
    fs::create_dir_all(root.join("tests"))?;
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("gate.sh"),
        root.join("gate.sh"),
    )?;
    let all = root.join("all");
    fs::write(&all, ALL)?;
    fs::set_permissions(&all, fs::Permissions::from_mode(0o755))?;
    for (times, wanted) in [
        ("0 a\n0 b\n0 c\n0 long\n", ["a", "b", "c", "long"]),
        ("9 long\n0 a\n0 b\n0 c\n", ["long", "a", "b", "c"]),
    ] {
        fs::write(root.join("tests/seconds.txt"), times)?;
        for (part, file) in (1..).zip(wanted) {
            let calls = root.join("calls");
            fs::write(&calls, "")?;
            let out = Command::new(root.join("gate.sh"))
                .args([
                    "tests",
                    &format!("{part}/4"),
                    hard_eng::git::path_text(&root)?,
                ])
                .current_dir(&root)
                .env("CALLS", &calls)
                .env_remove("GITHUB_ACTIONS")
                .output()?;
            assert!(
                out.status.success(),
                "{times}: {}",
                out.stderr.escape_ascii()
            );
            let run = fs::read_to_string(&calls)?;
            assert_eq!(
                run,
                format!("--exact {file}::works\n"),
                "{times}: part {part}"
            );
        }
    }
    Ok(())
}
