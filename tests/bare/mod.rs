//! A small project with no package, to run `check` on.
use super::command;
use super::scratch::scratch;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

pub type Tested = Result<(), Box<dyn Error>>;

pub struct Project {
    pub root: PathBuf,
    records: PathBuf,
    base: String,
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

impl Project {
    /// The files are on the base branch.
    pub fn new(name: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
        let top = scratch(name)?;
        let mut project = Project {
            root: top.join("repo"),
            records: top.join("records"),
            base: String::new(),
        };
        fs::create_dir_all(&project.root)?;
        git(&project.root, &["init", "-q"])?;
        project.write("README.md", "A project.\n")?;
        for (path, text) in files {
            project.write(path, text)?;
        }
        project.commit()?;
        Ok(project)
    }

    pub fn commit(&mut self) -> Tested {
        git(&self.root, &["add", "-A"])?;
        git(&self.root, &["commit", "-q", "-m", "base"])?;
        self.base = git(&self.root, &["rev-parse", "HEAD"])?;
        Ok(())
    }

    /// Back to the base.
    pub fn clean(&self) -> Tested {
        git(&self.root, &["reset", "-q", "--hard", &self.base])?;
        git(&self.root, &["clean", "-qfd"])?;
        Ok(())
    }

    pub fn write(&self, path: &str, text: &str) -> Tested {
        let file = self.root.join(path);
        fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        fs::write(file, text)?;
        Ok(())
    }

    pub fn check(&self) -> Result<String, Box<dyn Error>> {
        let said = self.said()?;
        assert!(self.records.exists(), "check judged nothing:\n{said}");
        Ok(said)
    }

    /// What check says, also when it judged nothing; the caller checks it.
    pub fn said(&self) -> Result<String, Box<dyn Error>> {
        if self.records.exists() {
            fs::remove_dir_all(&self.records)?;
        }
        let out = command::program()?
            .args(["check", "--base", &self.base, "--records"])
            .arg(&self.records)
            .current_dir(&self.root)
            .output()?;
        let mut said = String::from_utf8(out.stdout)?;
        said.push_str(&String::from_utf8(out.stderr)?);
        Ok(said)
    }
}
