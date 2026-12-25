//! A Dart project with a base and stand-ins for the tools beside its job.

use super::{command, dart_sdk, scratch, support::write};
use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

type Fine = Result<(), Box<dyn Error>>;
pub type Files<'a> = &'a [(&'a str, &'a str)];

pub struct Project {
    pub root: PathBuf,
    pub base: String,
}

pub fn said(out: &Output) -> String {
    let bytes = [&out.stdout[..], &out.stderr].concat();
    String::from_utf8(bytes).unwrap_or_else(|_| "text that is not UTF-8".to_owned())
}

pub fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let who = ["-c", "user.name=fixture"];
    let mail = ["-c", "user.email=fixture@example.invalid"];
    let out = hard_eng::work::tool_command(Path::new("git"), root)
        .args(who)
        .args(mail)
        .args(args)
        .output()?;
    assert!(out.status.success(), "git {args:?}: {}", said(&out));
    Ok(said(&out).trim().to_owned())
}

impl Project {
    pub fn new(name: &str, files: Files) -> Result<Self, Box<dyn Error>> {
        let top = scratch::scratch(name)?;
        let root = top.join("project");
        write(&root, ".gitignore", ".dart_tool/\n")?;
        git(&root, &["init", "-q"])?;
        let sdk = "cat \"$HOME/answer\"\n";
        dart_sdk::dart(&top.join("sdk/bin/dart"), sdk)?;
        write(&top, "sdk/version", "3.14.1")?;
        write(&top, "home/answer", r#"{"version":1,"diagnostics":[]}"#)?;
        let tools = top.join("scanners");
        fs::create_dir_all(&tools)?;
        for tool in ["bun", "fallow", "kingfisher", "osv-scanner"] {
            symlink(Path::new(command::SCANNERS.1).join(tool), tools.join(tool))?;
        }
        let mut project = Self {
            root,
            base: String::new(),
        };
        project.edit(files)?;
        project.commit()?;
        Ok(project)
    }

    /// Each package gets a resolved package list.
    pub fn edit(&self, files: Files) -> Fine {
        for (file, text) in files {
            write(&self.root, file, text)?;
            if let Some(dir) = file.strip_suffix("pubspec.yaml") {
                let list = r#"{"configVersion":2,"packages":[{"name":"own","rootUri":"../","packageUri":"lib/"}]}"#;
                write(
                    &self.root,
                    &format!("{dir}.dart_tool/package_config.json"),
                    list,
                )?;
            }
        }
        Ok(())
    }

    /// Makes the present files the base.
    pub fn commit(&mut self) -> Fine {
        git(&self.root, &["add", "-A"])?;
        git(&self.root, &["commit", "-qm", "base"])?;
        self.base = git(&self.root, &["rev-parse", "HEAD"])?;
        Ok(())
    }

    /// The program that `check` starts under this name.
    pub fn tool(&self, name: &str, program: &Path) -> Fine {
        symlink(program, self.root.with_file_name("scanners").join(name))?;
        Ok(())
    }

    pub fn check(&self) -> Result<String, Box<dyn Error>> {
        let records = self.root.with_file_name("records");
        let mut check = self.program()?;
        check.args(["check", "--base", &self.base, "--records"]);
        Ok(said(&check.arg(records).output()?))
    }

    /// The program with the stand-ins of this project.
    pub fn program(&self) -> Result<Command, Box<dyn Error>> {
        let place = |name| self.root.with_file_name(name);
        let path = format!(
            "{}/bin:/usr/bin:/bin",
            hard_eng::git::path_text(&place("sdk"))?
        );
        let xdg = place("xdg");
        if !xdg.exists() {
            command::link_tree(&command::bun_dir()?, &xdg.join("hard-eng/tools/bun"))?;
        }
        let mut program = command::program()?;
        program
            .env("PATH", path)
            .env("HOME", place("home"))
            .env("XDG_DATA_HOME", xdg)
            .env("HARD_ENG_STATS", "1")
            .env(command::SCANNERS.0, place("scanners"))
            .current_dir(&self.root);
        Ok(program)
    }
}
