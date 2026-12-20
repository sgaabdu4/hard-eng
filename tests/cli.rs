mod scratch;

use std::error::Error;
use std::process::Command;

#[test]
fn verify_refuses_a_separate_store_path() -> Result<(), Box<dyn Error>> {
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng"))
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
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .arg("--version")
        .output()?;
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout)?.trim(),
        concat!("hard-eng ", env!("CARGO_PKG_VERSION"))
    );
    Ok(())
}

#[test]
fn unknown_argument_exits_with_the_usage_code() -> Result<(), Box<dyn Error>> {
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .arg("--no-such-flag")
        .output()?;
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8(out.stderr)?.starts_with("usage: "));
    Ok(())
}

#[test]
fn tools_path_of_a_tool_that_is_not_installed_names_the_install_command()
-> Result<(), Box<dyn Error>> {
    let data = scratch::scratch("cli-tools-path")?;
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng"))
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
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["tools", "path", "no-such-tool"])
        .env("XDG_DATA_HOME", &data)
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8(out.stderr)?.contains("tools.lock.json"));
    Ok(())
}
