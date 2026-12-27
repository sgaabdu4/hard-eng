//! A project with files of other languages, for `check` with the real pinned programs.

use super::support::write;
use super::{command, scratch};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

pub struct Repo {
    pub root: PathBuf,
    pub records: PathBuf,
    pub data: PathBuf,
    pub base: String,
}

pub fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let who = [
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    let out = hard_eng::work::tool_command(Path::new("git"), root)
        .args(who)
        .args(args)
        .output()?;
    assert!(out.status.success(), "git {args:?}: {out:?}");
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

pub fn project(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let top = scratch::scratch(name)?;
    let mut repo = Repo {
        root: top.join("project"),
        records: top.join("records"),
        data: top.join("data"),
        base: String::new(),
    };
    fs::create_dir_all(&repo.root)?;
    command::link_tools(&repo.data.join("hard-eng/tools"))?;
    git(&repo.root, &["init", "-q"])?;
    write(&repo.root, "README.md", "# A project\n")?;
    for (file, content) in files {
        write(&repo.root, file, content)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(repo)
}

pub fn run(repo: &Repo, command: &str) -> Result<Output, Box<dyn Error>> {
    let mut program = command::program()?;
    program.args([command, "--base", &repo.base]);
    if command == "check" {
        program.arg("--records").arg(&repo.records);
    }
    program.env("XDG_DATA_HOME", &repo.data);
    Ok(program.current_dir(&repo.root).output()?)
}

pub fn said(repo: &Repo, command: &str, code: i32) -> Result<String, Box<dyn Error>> {
    let out = run(repo, command)?;
    let said = String::from_utf8([out.stdout, out.stderr].concat())?;
    assert_eq!(out.status.code(), Some(code), "{command}: {said}");
    Ok(said)
}

pub fn has(said: &str, parts: &[&str]) {
    for part in parts {
        assert!(said.contains(part), "no {part:?} in {said}");
    }
}

pub fn workflow(step: &str, runner: &str) -> String {
    format!(
        "name: tests\non: push\npermissions: {{}}\nconcurrency:\n  group: tests-${{{{ github.ref }}}}\n  cancel-in-progress: true\njobs:\n  tests:\n    name: tests\n    runs-on: {runner}\n    permissions:\n      contents: read # to read the code\n    steps:\n      - {step}\n    timeout-minutes: 10\n"
    )
}
