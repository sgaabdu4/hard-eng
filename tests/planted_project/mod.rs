//! A small Bun project of one package, made by a test.
use hard_eng::work::tool_command;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

#[path = "../scratch/mod.rs"]
mod scratch;

pub type Files = BTreeMap<String, Vec<u8>>;

pub struct Project {
    pub root: PathBuf,
    pub base: String,
}

pub fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let author = [
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    let out = tool_command(Path::new("git"), dir)
        .args(author)
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

impl Project {
    /// The base commit holds `files`, and a `package.json` when `files` has none.
    pub fn new(name: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
        let root = scratch::scratch(name)?.join("project");
        fs::create_dir_all(&root)?;
        let project = Project {
            root,
            base: String::new(),
        };
        project.write("package.json", r#"{"name":"one","private":true}"#)?;
        project.write(".gitignore", "node_modules\n")?;
        for (file, text) in files {
            project.write(file, text)?;
        }
        git(&project.root, &["init", "-q"])?;
        git(&project.root, &["add", "-A"])?;
        git(&project.root, &["commit", "-q", "-m", "base"])?;
        let base = git(&project.root, &["rev-parse", "HEAD"])?;
        Ok(Project { base, ..project })
    }

    pub fn write(&self, relative: &str, text: &str) -> Result<(), Box<dyn Error>> {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, text)?;
        Ok(())
    }

    pub fn remove(&self, relative: &str) -> Result<(), Box<dyn Error>> {
        Ok(fs::remove_file(self.root.join(relative))?)
    }

    /// The bytes of each file outside `.git`, the registered worktrees, and what Git says is changed.
    pub fn state(&self) -> Result<(Files, String), Box<dyn Error>> {
        let mut files = Files::new();
        let mut waiting = vec![self.root.clone()];
        while let Some(dir) = waiting.pop() {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                if entry.file_name() == ".git" {
                    continue;
                }
                if entry.file_type()?.is_dir() {
                    waiting.push(entry.path());
                } else {
                    let name = entry.path().strip_prefix(&self.root)?.to_owned();
                    let name = name.to_str().ok_or("a name that is not text")?.to_owned();
                    files.insert(name, fs::read(entry.path())?);
                }
            }
        }
        let listed = git(&self.root, &["worktree", "list", "--porcelain"])?;
        let status = git(&self.root, &["status", "--porcelain"])?;
        Ok((files, format!("{listed}\n{status}")))
    }
}
