mod own;
mod scratch;

use hard_eng::git::{TreeHasher, temp_dir};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;

fn copies() -> std::io::Result<Vec<String>> {
    let prefix = format!("hard-eng-index-{}-", std::process::id());
    let mut files = Vec::new();
    for entry in fs::read_dir(temp_dir())? {
        if let Ok(name) = entry?.file_name().into_string()
            && name.starts_with(&prefix)
        {
            files.push(name);
        }
    }
    Ok(files)
}

#[test]
fn each_hash_releases_its_index_before_the_next_job() -> Result<(), Box<dyn Error>> {
    if std::env::var_os("HASH_LIFETIME").is_none() {
        let out = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                &own::name(
                    module_path!(),
                    "each_hash_releases_its_index_before_the_next_job",
                ),
            ])
            .env("HASH_LIFETIME", "1")
            .output()?;
        let told = String::from_utf8(out.stdout)?;
        assert!(out.status.success() && told.contains("1 passed"), "{told}");
        return Ok(());
    }
    let root = scratch::scratch("hash-lifetime")?;
    let git = |args: &[&str]| {
        hard_eng::work::tool_command(Path::new("git"), &root)
            .args(args)
            .status()
    };
    assert!(git(&["init", "-q"])?.success());
    fs::write(root.join("file"), "staged")?;
    assert!(git(&["add", "file"])?.success());
    let hasher = TreeHasher::new(&root);
    hasher.hash()?;
    let success = copies()?;
    assert!(git(&["init", "-q", "nested"])?.success());
    let error = hasher.hash().err().ok_or("accepted an unborn repository")?;
    assert!(error.to_string().contains("nested"), "{error}");
    let failure = copies()?;
    assert!(
        success.is_empty() && failure.is_empty(),
        "{success:?} {failure:?}"
    );
    Ok(())
}

#[test]
fn interrupted_hash_removes_its_copy() -> Result<(), Box<dyn Error>> {
    if let Some(root) = std::env::var_os("HASH_TEST_ROOT") {
        TreeHasher::new(Path::new(&root)).hash()?;
        return Ok(());
    }
    for signal in ["TERM", "INT", "HUP"] {
        interrupt_hash(signal, false)?;
    }
    Ok(())
}

#[test]
fn next_hash_removes_dead_copies_only() -> Result<(), Box<dyn Error>> {
    interrupt_hash("KILL", false)
}

#[cfg(target_os = "linux")]
#[test]
fn inherited_ignored_signals_stay_ignored_during_a_hash() -> Result<(), Box<dyn Error>> {
    for signal in ["HUP", "INT"] {
        interrupt_hash(signal, true)?;
    }
    Ok(())
}

#[test]
fn a_locked_index_from_another_pid_namespace_survives_cleanup() -> Result<(), Box<dyn Error>> {
    let dir = scratch::scratch("foreign-index")?;
    let root = dir.join("repo");
    fs::create_dir(&root)?;
    assert!(
        hard_eng::work::tool_command(Path::new("git"), &root)
            .args(["init", "-q"])
            .status()?
            .success()
    );
    let index = dir.join("hard-eng-index-999999999-123");
    let pending = index.with_added_extension("lock");
    let guard = index.with_added_extension("guard");
    let owner = fs::File::create_new(&guard)?;
    owner.try_lock()?;
    // A child that another test thread starts holds such a copy until its exec.
    let _copy = owner.try_clone()?;
    fs::write(&index, "index")?;
    fs::write(&pending, "pending")?;
    let mut run = std::process::Command::new(std::env::current_exe()?);
    run.args([
        "--exact",
        &own::name(module_path!(), "interrupted_hash_removes_its_copy"),
    ])
    .env("HASH_TEST_ROOT", &root)
    .env("TMPDIR", &dir);
    assert!(run.output()?.status.success());
    assert!(
        index.exists() && pending.exists() && guard.exists(),
        "removed a locked copy"
    );
    owner.unlock()?;
    assert!(run.output()?.status.success());
    assert!(!index.exists() && !pending.exists() && !guard.exists());
    Ok(())
}

fn interrupt_hash(signal: &str, ignored: bool) -> Result<(), Box<dyn Error>> {
    let dir = scratch::scratch(&format!("hash-{signal}-{ignored}"))?;
    let root = dir.join("repo");
    fs::create_dir(&root)?;
    fs::write(root.join("file"), "content")?;
    for args in [["init", "-q"], ["add", "file"]] {
        assert!(
            hard_eng::work::tool_command(Path::new("git"), &root)
                .args(args)
                .status()?
                .success()
        );
    }
    let wrapper = dir.join("git");
    fs::write(
        &wrapper,
        format!(
            r#"#!/bin/sh
if test -f "$GIT_INDEX_FILE"; then
    echo "$GIT_INDEX_FILE" > ../seen
    if {ignored}; then
        kill -{signal} "$PPID"
        PATH=${{PATH#*:}} exec git "$@"
    fi
    : > "$GIT_INDEX_FILE.lock"
    kill -{signal} "$PPID"
    test "{signal}" = KILL && exit 1
    exec sleep 2
fi
PATH=${{PATH#*:}} exec git "$@"
"#
        ),
    )?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))?;
    let mut run = if ignored {
        let mut shell = std::process::Command::new("sh");
        shell
            .args(["-c", "trap '' HUP INT; exec \"$0\" \"$@\""])
            .arg(std::env::current_exe()?);
        shell
    } else {
        std::process::Command::new(std::env::current_exe()?)
    };
    run.args([
        "--exact",
        &own::name(module_path!(), "interrupted_hash_removes_its_copy"),
    ])
    .env("HASH_TEST_ROOT", &root)
    .env("TMPDIR", &dir);
    let path = std::env::var("PATH")?;
    let out = run
        .env("PATH", format!("{}:{path}", hard_eng::git::shown(&dir)))
        .output()?;
    if ignored {
        assert!(
            out.status.success(),
            "ignored {signal} interrupted the hash: {:?}",
            out.status
        );
    } else {
        assert!(out.status.signal().is_some(), "{out:?}");
    }
    let name = fs::read_to_string(dir.join("seen"))?;
    let index = Path::new(name.trim_end());
    let lock = index.with_added_extension("lock");
    if signal == "KILL" {
        assert!(index.exists() && lock.exists());
        let live = dir.join(format!("hard-eng-index-{}-123", std::process::id()));
        fs::write(&live, "live")?;
        let other = dir.join("hard-eng-index-999999999-unrelated");
        fs::write(&other, "other")?;
        let again = run.env("PATH", path).output()?;
        assert!(again.status.success(), "{again:?}");
        assert!(live.exists() && other.exists());
    }
    assert!(!index.exists() && !lock.exists(), "{signal} left {name}");
    Ok(())
}
