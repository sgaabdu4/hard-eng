mod command;
mod own;
mod scratch;

use std::error::Error;

#[test]
fn tool_children_cannot_fall_back_to_the_callers_data() -> Result<(), Box<dyn Error>> {
    use std::path::Path;
    if let Some(dir) = std::env::var_os("CHILD_GUARD_PROBE") {
        let guard = Path::new(&dir);
        for root in [None, Some(guard.join("caller"))] {
            let mut child =
                hard_eng::work::tool_command(Path::new(env!("CARGO_BIN_EXE_hard-eng")), guard);
            if let Some(root) = root {
                child.env("XDG_DATA_HOME", root);
            }
            let out = child.args(["tools", "path", "bun"]).output()?;
            assert!(!out.status.success());
            assert!(
                String::from_utf8(out.stderr)?.contains("test used the caller's data folder"),
                "a tool child lost the data guard"
            );
            std::fs::remove_file(guard.join("accessed"))?;
        }
        return Ok(());
    }
    let guard = scratch::scratch("child-guard")?;
    let out = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            &own::name(
                module_path!(),
                "tool_children_cannot_fall_back_to_the_callers_data",
            ),
        ])
        .env("HOME", &guard)
        .env("CHILD_GUARD_PROBE", &guard)
        .env("HARD_ENG_TEST_GUARD", &guard)
        .env("HARD_ENG_TEST_DATA_HOME", guard.join("caller"))
        .output()?;
    let told = String::from_utf8(out.stdout)?;
    assert!(out.status.success() && told.contains("1 passed"), "{told}");
    Ok(())
}

#[test]
fn the_gate_refuses_even_a_read_from_the_callers_data_folder() -> Result<(), Box<dyn Error>> {
    let guard = scratch::scratch("caller-data")?;
    let caller = guard.join("caller");
    let check = |root: &std::path::Path| {
        command::program()?
            .args(["tools", "path", "bun"])
            .env("HARD_ENG_TEST_GUARD", &guard)
            .env("HARD_ENG_TEST_DATA_HOME", &caller)
            .env("XDG_DATA_HOME", root)
            .output()
    };
    let marker = guard.join("accessed");
    let private = check(&guard.join("private"))?;
    assert!(String::from_utf8(private.stderr)?.contains("hard-eng tools install"));
    assert!(!marker.exists());
    for root in [guard.as_path(), &caller, std::path::Path::new("")] {
        let inherited = check(root)?;
        assert!(!inherited.status.success());
        assert!(
            String::from_utf8(inherited.stderr)?.contains("test used the caller's data folder"),
            "a read from the caller's data folder went undetected"
        );
    }
    assert_eq!(
        std::fs::read_to_string(marker)?,
        "hard-eng tools path bun\n".repeat(3),
        "the marker must identify every refused command"
    );
    Ok(())
}

#[test]
fn the_gate_reports_shared_entries_and_preserves_clean_test_status() -> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch::scratch("gate-status")?;
    let program = dir.join("all");
    std::fs::write(
        &program,
        r#"#!/bin/sh
case "$*" in
    *--list*) echo 'sample: test' ;;
    '--exact '*)
        case "$PROBE" in
            entries) mkdir "$XDG_DATA_HOME/cache"; touch "$XDG_DATA_HOME/.hidden" ;;
            lookup) "$PROGRAM" tools path "$XDG_DATA_HOME/bun" 2>/dev/null ;;
        esac
        exit "$RESULT" ;;
esac
"#,
    )?;
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))?;
    let left = scratch::scratch("gate-status-left")?;
    let run = |probe: &str, result: &str| {
        std::process::Command::new("./gate.sh")
            .args(["tests", "1/1"])
            .arg(&dir)
            .env("PROGRAM", env!("CARGO_BIN_EXE_hard-eng"))
            .env("TMPDIR", &left)
            .env("PROBE", probe)
            .env("RESULT", result)
            .output()
    };
    assert!(run("empty", "0")?.status.success());
    assert_eq!(run("empty", "101")?.status.code(), Some(101));
    let written = run("entries", "101")?;
    assert_eq!(written.status.code(), Some(1), "unreported shared entries");
    let message = String::from_utf8(written.stderr)?;
    assert!(
        message.contains("cache") && message.contains(".hidden"),
        "{message}"
    );
    assert_eq!(message.lines().count(), 1);
    let lookup = run("lookup", "0")?;
    assert_eq!(lookup.status.code(), Some(1));
    let message = String::from_utf8(lookup.stderr)?;
    assert!(
        message.contains("accessed") && message.contains("hard-eng tools path bun"),
        "{message}"
    );
    assert!(!message.contains('/'), "{message}");
    assert_eq!(std::fs::read_dir(&left)?.count(), 0);
    Ok(())
}

#[test]
fn verify_refuses_a_separate_store_path() -> Result<(), Box<dyn Error>> {
    let out = command::program()?
        .args(["verify", "--base", "missing", "--store", "other"])
        .output()?;
    assert_eq!(out.status.code(), Some(2));
    let usage = String::from_utf8(out.stderr)?;
    assert!(usage.starts_with("usage: "));
    assert!(!usage.contains("--store"));
    Ok(())
}

#[test]
fn version_prints_the_package_version() -> Result<(), Box<dyn Error>> {
    let out = command::program()?.arg("--version").output()?;
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout)?.trim(),
        concat!("hard-eng ", env!("CARGO_PKG_VERSION"))
    );
    Ok(())
}

#[test]
fn unknown_argument_exits_with_the_usage_code() -> Result<(), Box<dyn Error>> {
    let out = command::program()?.arg("--no-such-flag").output()?;
    assert_eq!(out.status.code(), Some(2));
    let text = String::from_utf8(out.stderr)?;
    assert!(
        text.starts_with("hard-eng: there is no command --no-such-flag."),
        "{text}"
    );
    Ok(())
}

#[test]
fn the_usage_names_the_commands_for_a_whole_project() -> Result<(), Box<dyn Error>> {
    for name in ["whole", "setup"] {
        let out = command::program()?.args(["help", name]).output()?;
        let usage = String::from_utf8(out.stdout)?;
        let form = format!("  hard-eng {name} [--root <dir>] [--records <dir>]");
        assert!(usage.contains(&form), "{usage}");
    }
    Ok(())
}

#[test]
fn tools_path_of_a_tool_that_is_not_installed_names_the_install_command()
-> Result<(), Box<dyn Error>> {
    let data = scratch::scratch("cli-tools-path")?;
    let out = command::program()?
        .args(["tools", "path", "bun"])
        .env("XDG_DATA_HOME", &data)
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8(out.stderr)?.contains("hard-eng tools install"));
    Ok(())
}

#[test]
fn tools_path_of_an_unknown_tool_fails() -> Result<(), Box<dyn Error>> {
    let data = scratch::scratch("cli-tools-unknown")?;
    let out = command::program()?
        .args(["tools", "path", "no-such-tool"])
        .env("XDG_DATA_HOME", &data)
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8(out.stderr)?.contains("tools.lock.json"));
    Ok(())
}

#[test]
fn a_job_command_with_wrong_words_prints_its_own_form_only() -> Result<(), Box<dyn Error>> {
    for name in ["check", "verify", "format"] {
        let out = command::program()?.arg(name).output()?;
        assert_eq!(out.status.code(), Some(2));
        let text = String::from_utf8(out.stderr)?;
        let line = text.lines().next().unwrap_or_default();
        let form = format!("usage: hard-eng {name} --base <commit> [--root <dir>]");
        assert!(line.starts_with(&form), "{line}");
        assert!(!line.contains(" | "), "{line}");
    }
    Ok(())
}

#[test]
fn a_flag_without_its_value_ends_with_the_usage_and_makes_no_folder() -> Result<(), Box<dyn Error>>
{
    let folder = scratch::scratch("flag-value")?;
    let ways: [&[&str]; 5] = [
        &["check", "--base", "HEAD", "--records", "--help"],
        &["verify", "--base", "HEAD", "--records", "--root"],
        &["whole", "--records", "--help"],
        &["review", "--base", "HEAD", "--root", "--reply"],
        &[
            "stage",
            "--base",
            "HEAD",
            "--base-branch",
            "main",
            "--root",
            "--keep",
        ],
    ];
    for words in ways {
        let out = command::program()?
            .args(words)
            .current_dir(&folder)
            .output()?;
        assert_eq!(out.status.code(), Some(2), "{words:?}");
        assert!(String::from_utf8(out.stderr)?.contains("usage: hard-eng "));
        assert_eq!(std::fs::read_dir(&folder)?.count(), 0, "{words:?}");
    }
    Ok(())
}

#[test]
fn a_missing_tool_is_named_and_the_command_still_asks_for_each_other_one()
-> Result<(), Box<dyn Error>> {
    let mut command = command::program()?;
    for name in ["ALL_PROXY", "all_proxy", "HTTPS_PROXY", "https_proxy"] {
        command.env(name, "http://127.0.0.1:1");
    }
    command.env("NO_PROXY", "").env("no_proxy", "");
    let out = command.args(["tools", "install"]).output()?;
    assert_eq!(out.status.code(), Some(1));
    let done = String::from_utf8(out.stdout)?;
    assert!(
        done.contains("bun ") && done.contains("already installed"),
        "{done}"
    );
    let text = String::from_utf8(out.stderr)?;
    for tool in ["agent-browser", "kingfisher"] {
        let start = format!("{tool} is not installed: the download of ");
        assert!(text.contains(&start), "{text}");
    }
    let end = "Missing: agent-browser, kingfisher, osv-scanner. Fix each line above, then run hard-eng tools install again.";
    assert_eq!(text.lines().last(), Some(end));
    Ok(())
}
