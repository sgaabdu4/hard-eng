mod command;
mod scratch;

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;

#[test]
fn tools_install_leaves_a_bunx_beside_bun_that_runs_bun_x() -> Result<(), Box<dyn Error>> {
    let top = scratch::scratch("bunx-beside-bun")?;
    let data = top.join("data");
    let tools = data.join("hard-eng/tools/bun");
    command::link_tree(&command::bun_dir()?, &tools)?;
    for entry in fs::read_dir(&tools)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_str().is_some_and(|name| name.starts_with("bin-")) {
            fs::remove_dir_all(entry.path())?;
        }
    }
    let ask = |words: &[&str]| {
        let mut program = command::program()?;
        program.args(words).env("XDG_DATA_HOME", &data).output()
    };
    // A restored cache can bring other files into the folder that goes on PATH.
    let pin = hard_eng::tools::embedded_lock()?;
    let pin = &pin.tools.get("bun").ok_or("no pin")?.version;
    let beside = tools.join(format!("bin-{pin}"));
    fs::create_dir_all(beside.join("deeper"))?;
    fs::write(beside.join("git"), "#!/bin/sh\n")?;
    fs::write(beside.join("deeper/node"), "#!/bin/sh\n")?;
    fs::write(beside.join("bunx"), "#!/bin/sh\n")?;
    let installed = ask(&["tools", "install", "bun"])?;
    assert!(installed.status.success(), "{installed:?}");
    let bun = String::from_utf8(ask(&["tools", "path", "bun"])?.stdout)?;
    let version = std::path::Path::new(bun.trim())
        .parent()
        .ok_or("no folder")?;
    let name = version.file_name().and_then(|name| name.to_str());
    let name = name.ok_or("no name")?;
    // The version folder keeps only what an earlier release hashes.
    assert!(!version.join("bunx").exists());
    let bunx = version.with_file_name(format!("bin-{name}")).join("bunx");
    assert!(bunx.is_file(), "there is no {bunx:?}");
    assert_eq!(fs::metadata(&bunx)?.permissions().mode() & 0o777, 0o755);
    let mut held = Vec::new();
    for entry in fs::read_dir(&beside)? {
        held.push(entry?.file_name());
    }
    assert_eq!(held, ["bunx"]);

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
