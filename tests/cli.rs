use std::error::Error;
use std::process::Command;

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
