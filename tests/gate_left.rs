//! #2180: a process that a test starts and leaves running fails the gate, also one in a session of its own, and is ended.

mod scratch;

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

type Tested = Result<(), Box<dyn Error>>;

/// Names the fake program of the library tests, as cargo does.
const CARGO: &str = r#"#!/bin/sh
printf '{"reason":"compiler-artifact","profile":{"test":true},"executable":"%s"}\n' "$(dirname "$0")/library"
"#;

/// The library tests: one leaves a `sleep` in a session of its own, as the stand-in agent of the evals did.
const LIBRARY: &str = r#"#!/bin/sh
[ -z "${LEAVE:-}" ] && exit 0
python3 -c 'import os; os.setsid(); os.execvp("sleep", ["sleep", "60"])' </dev/null >/dev/null 2>&1 &
echo $! > "$LEAVE"
"#;

fn gate(dir: &Path, leave: Option<&Path>) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let path = std::env::var_os("PATH").ok_or("missing PATH")?;
    let dirs = std::iter::once(dir.to_path_buf()).chain(std::env::split_paths(&path));
    let mut command = Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("gate.sh"));
    command
        .arg("library")
        .env("PATH", std::env::join_paths(dirs)?)
        .env("CARGO_TARGET_DIR", dir);
    if let Some(file) = leave {
        command.env("LEAVE", file);
    }
    let out = command.output()?;
    Ok((out.status.code(), String::from_utf8(out.stderr)?))
}

/// Whether the process runs. One that ended but that no parent has reaped yet does not.
fn lives(pid: &str) -> Result<bool, Box<dyn Error>> {
    let out = Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()?;
    Ok(out.status.success() && !String::from_utf8(out.stdout)?.trim_start().starts_with('Z'))
}

#[test]
fn a_test_that_leaves_a_process_in_a_session_of_its_own_fails_the_gate_and_it_is_ended() -> Tested {
    let dir = scratch::scratch("gate-left")?;
    for (name, text) in [("cargo", CARGO), ("library", LIBRARY)] {
        fs::write(dir.join(name), text)?;
        fs::set_permissions(dir.join(name), fs::Permissions::from_mode(0o755))?;
    }
    let (code, err) = gate(&dir, None)?;
    assert_eq!(code, Some(0), "{err}");
    let note = dir.join("left");
    let (code, err) = gate(&dir, Some(&note))?;
    let pid = fs::read_to_string(&note)?.trim().to_owned();
    let until = Instant::now() + Duration::from_secs(10);
    while lives(&pid)? && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    let ended = !lives(&pid)?;
    if !ended {
        Command::new("kill").args(["-KILL", &pid]).status()?;
    }
    assert_eq!(code, Some(1), "{err}");
    assert!(
        err.contains(&format!("gate: still running: {pid} sleep 60")),
        "{err}"
    );
    assert!(ended, "process {pid} still runs after the gate");
    Ok(())
}
