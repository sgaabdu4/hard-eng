use std::error::Error;
use std::fs;
use std::process::Command;

pub fn ran_in_child() -> Result<bool, Box<dyn Error>> {
    ran_in_child_with(&[])
}

/// The same with more variables for the child, which the library reads from its environment.
pub fn ran_in_child_with(env: &[(&str, &str)]) -> Result<bool, Box<dyn Error>> {
    let thread = std::thread::current();
    let name = thread.name().ok_or("test has no name")?;
    let folder = format!("library-{}", name.replace("::", "-"));
    let data = super::scratch::path(&folder);
    if std::env::var_os("XDG_DATA_HOME").as_deref() == Some(data.as_os_str()) {
        fs::write(data.join("ran"), "")?;
        return Ok(false);
    }
    let data = super::scratch::scratch(&folder)?;
    super::ws::command::link_tools(&data.join("hard-eng/tools"))?;
    let child = Command::new(std::env::current_exe()?)
        .args(["--exact", name])
        .env("XDG_DATA_HOME", &data)
        .envs(env.iter().copied())
        .env(
            super::ws::command::SCANNERS.0,
            super::ws::command::SCANNERS.1,
        )
        .output()?;
    assert!(
        child.status.success(),
        "{}{}",
        super::ws::text(&child.stdout),
        super::ws::text(&child.stderr)
    );
    assert!(data.join("ran").exists());
    Ok(true)
}
