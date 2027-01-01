mod command;
mod scratch;

use std::error::Error;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;

#[test]
fn tools_install_leaves_a_bunx_beside_bun_that_runs_bun_x() -> Result<(), Box<dyn Error>> {
    let top = scratch::scratch("bunx-beside-bun")?;
    let data = top.join("data");
    let tools = data.join("hard-eng/tools/bun");
    command::link_tree(&command::bun_dir()?, &tools)?;
    for version in fs::read_dir(&tools)? {
        match fs::remove_file(version?.path().join("bunx")) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    let ask = |words: &[&str]| {
        let mut program = command::program()?;
        program.args(words).env("XDG_DATA_HOME", &data).output()
    };
    let installed = ask(&["tools", "install", "bun"])?;
    assert!(installed.status.success(), "{installed:?}");
    let bun = String::from_utf8(ask(&["tools", "path", "bun"])?.stdout)?;
    let bunx = std::path::Path::new(bun.trim()).with_file_name("bunx");
    assert!(bunx.is_file(), "there is no {bunx:?}");
    assert_ne!(fs::metadata(&bunx)?.permissions().mode() & 0o111, 0);

    let program = top.join("project/node_modules/.bin/hello");
    fs::create_dir_all(top.join("project/node_modules/.bin"))?;
    fs::write(top.join("project/package.json"), "{}\n")?;
    fs::write(&program, "#!/bin/sh\necho \"ran $1\"\n")?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
    let ran = std::process::Command::new(&bunx)
        .args(["--no-install", "hello", "one"])
        .current_dir(top.join("project"))
        .output()?;
    assert_eq!(ran.stdout, b"ran one\n", "{ran:?}");
    Ok(())
}
