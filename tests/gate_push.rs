//! A push runs the quick checks. The host runs the whole gate before a merge.
mod scratch;

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;

type Tested = Result<(), Box<dyn Error>>;

const CARGO: &str = "#!/bin/sh\necho \"$*\" >> \"$CALLS\"\n[ \"$1\" != \"${FAULT:-}\" ]\n";
const QUICK: [&str; 2] = [
    "fmt --all --check",
    "clippy --locked --all-targets -- -D warnings",
];

struct World {
    top: PathBuf,
    root: PathBuf,
}

impl World {
    fn new(name: &str) -> Result<World, Box<dyn Error>> {
        let top = scratch::scratch(name)?;
        let world = World {
            root: top.join("project"),
            top,
        };
        for file in ["gate.sh", "gate-steps.sh", ".githooks/pre-push"] {
            let from = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
            // While part 1 runs the scripts of the last public version, that version may have no file of steps.
            if file == "gate-steps.sh" && !from.exists() {
                continue;
            }
            let to = world.root.join(file);
            fs::create_dir_all(to.parent().ok_or("no folder")?)?;
            fs::copy(from, to)?;
        }
        let cargo = world.top.join("bin/cargo");
        fs::create_dir(world.top.join("bin"))?;
        fs::write(&cargo, CARGO)?;
        fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755))?;
        fs::write(world.root.join("lib.rs"), "pub fn one() {}\n")?;
        for words in [
            &["init", "-q", "-b", "work"][..],
            &["config", "core.hooksPath", ".githooks"],
            &["init", "-q", "--bare", "../host"],
            &["remote", "add", "origin", "../host"],
            &["add", "-A"],
            &["commit", "-qm", "one"],
        ] {
            let (out, _) = world.git(words, "")?;
            assert!(out.status.success(), "{words:?}: {}", said(&out));
        }
        Ok(world)
    }

    /// Runs Git and tells what the hook asked of cargo.
    fn git(&self, words: &[&str], fault: &str) -> Result<(Output, Vec<String>), Box<dyn Error>> {
        let calls = self.top.join("calls");
        fs::write(&calls, "")?;
        let path = std::env::var_os("PATH").ok_or("missing PATH")?;
        let dirs = std::iter::once(self.top.join("bin")).chain(std::env::split_paths(&path));
        let out = hard_eng::work::tool_command(Path::new("git"), &self.root)
            .env("PATH", std::env::join_paths(dirs)?)
            .env("CALLS", &calls)
            .env("FAULT", fault)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args(["-c", "user.name=fixture"])
            .args(["-c", "user.email=fixture@example.invalid"])
            .args(words)
            .output()?;
        let calls = fs::read_to_string(calls)?;
        Ok((out, calls.lines().map(str::to_owned).collect()))
    }
}

fn said(out: &Output) -> String {
    out.stderr.escape_ascii().to_string()
}

#[test]
fn a_push_runs_the_quick_checks_and_a_fault_there_stops_it() -> Tested {
    let world = World::new("push-quick")?;
    for fault in ["fmt", "clippy"] {
        let (out, _) = world.git(&["push", "-q", "origin", "work"], fault)?;
        assert!(!out.status.success(), "{fault}");
    }
    let (there, _) = world.git(&["ls-remote", "origin"], "")?;
    assert_eq!(there.stdout, b"", "a refused push brings nothing");
    let (out, calls) = world.git(&["push", "-q", "origin", "work", "work:other"], "")?;
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(calls, QUICK);
    let (out, calls) = world.git(&["push", "-q", "origin", ":other", "+work~0:work"], "")?;
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(calls, Vec::<String>::new(), "only a deletion");
    Ok(())
}
