use super::scratch::scratch;
use hard_eng::record::Record;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ts-workspace");
const SETUP: &str = "run `hard-eng tools install`, then `bun install --frozen-lockfile` in tests/fixtures/ts-workspace";

pub fn program() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hard-eng"));
    command.env_remove("CI");
    for (name, _) in std::env::vars_os() {
        let bytes = name.as_encoded_bytes();
        if bytes.starts_with(b"GITHUB_") || bytes.starts_with(b"RUNNER_") {
            command.env_remove(&name);
        }
    }
    command
}

pub fn hard_eng(dir: &Path, args: &[&str]) -> Result<Output, Box<dyn Error>> {
    Ok(program().args(args).current_dir(dir).output()?)
}

pub fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", text(&out.stderr)).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.escape_ascii().to_string())
}

fn require_tools() -> Result<(), Box<dyn Error>> {
    let found = hard_eng(Path::new(FIXTURE), &["tools", "path", "bun"])?;
    if !found.status.success() {
        return Err(format!("bun is not installed: {SETUP}").into());
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path, with_modules: bool) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let target = to.join(&name);
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(entry.path())?, &target)?;
        } else if kind.is_dir() {
            if name == "node_modules" && !with_modules {
                continue;
            } else {
                copy_tree(&entry.path(), &target, with_modules)?;
            }
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

pub fn link_tree(from: &Path, to: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            link_tree(&entry.path(), &target)?;
        } else if fs::hard_link(entry.path(), &target).is_err() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

pub struct Repo {
    pub root: PathBuf,
    pub records: PathBuf,
    pub xdg: PathBuf,
    pub base: String,
}

pub fn repo(name: &str, with_modules: bool) -> Result<Repo, Box<dyn Error>> {
    let top = scratch(name)?;
    let root = top.join("ws");
    copy_tree(Path::new(FIXTURE), &root, with_modules)?;
    git(&root, &["init", "-q"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    let base = git(&root, &["rev-parse", "HEAD"])?;
    Ok(Repo {
        root,
        records: top.join("records"),
        xdg: top.join("xdg"),
        base,
    })
}

pub fn ready(name: &str) -> Result<Repo, Box<dyn Error>> {
    require_tools()?;
    repo(name, true)
}

pub fn single_entry(dir: &Path) -> Result<Option<PathBuf>, Box<dyn Error>> {
    let mut entries = fs::read_dir(dir)?;
    let first = entries.next().transpose()?;
    if entries.next().is_some() {
        return Err(format!("more than one entry in {}", hard_eng::git::shown(dir)).into());
    }
    Ok(first.map(|entry| entry.path()))
}

impl Repo {
    pub fn edit(
        &self,
        relative: &str,
        change: impl FnOnce(String) -> String,
    ) -> Result<(), Box<dyn Error>> {
        let path = self.root.join(relative);
        let text = fs::read_to_string(&path)?;
        fs::write(path, change(text))?;
        Ok(())
    }

    pub fn append(&self, relative: &str, extra: &str) -> Result<(), Box<dyn Error>> {
        let extra = extra.to_owned();
        self.edit(relative, move |text| text + &extra)
    }

    pub fn run(&self, command: &str) -> Result<Output, Box<dyn Error>> {
        self.run_with_env(command, &[])
    }

    pub fn run_with_env(
        &self,
        command: &str,
        env: &[(&str, &str)],
    ) -> Result<Output, Box<dyn Error>> {
        let mut program = program();
        program.args([
            command,
            "--base",
            &self.base,
            "--records",
            hard_eng::git::path_text(&self.records)?,
        ]);
        if matches!(command, "verify" | "check") {
            if !self.xdg.exists() && !env.iter().any(|(key, _)| *key == "XDG_DATA_HOME") {
                link_tree(
                    &hard_eng::tools::data_dir_from_env()?.join("tools/bun"),
                    &self.xdg.join("hard-eng/tools/bun"),
                )?;
            }
            program.env("XDG_DATA_HOME", &self.xdg);
        }
        Ok(program
            .envs(env.iter().copied())
            .current_dir(&self.root)
            .output()?)
    }

    pub fn records(&self, jobs: &[&str]) -> Result<BTreeMap<String, Record>, Box<dyn Error>> {
        let mut found = BTreeMap::new();
        if let Some(tree) = single_entry(&self.records)? {
            for file in fs::read_dir(tree)? {
                let path = file?.path();
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_owned();
                if jobs.iter().any(|job| name == format!("{job}.json")) {
                    found.insert(
                        name.trim_end_matches(".json").to_owned(),
                        Record::from_json(&fs::read_to_string(&path)?)?,
                    );
                }
            }
        }
        Ok(found)
    }
}
