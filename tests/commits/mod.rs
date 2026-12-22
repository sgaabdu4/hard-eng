use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// These close the places of the machine that are a part of Git: its system settings, its system
/// attributes and its template folder.
const SEALED: [(&str, &str); 3] = [
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_ATTR_NOSYSTEM", "1"),
    ("GIT_TEMPLATE_DIR", ""),
];

/// Git in `root` for the test itself.
pub fn own_git(root: &Path) -> Command {
    let mut command = hard_eng::work::tool_command(Path::new("git"), root);
    command.envs(SEALED);
    command
}

/// One test of this file in a new process. Of the variables of the machine, it has only the folders
/// of the programs and of temporary files. Without a home folder, Git finds no file of a person.
/// `SEALED_TEST` names the test.
pub fn child(test: &str) -> Result<Command, Box<dyn Error>> {
    let mut command = Command::new(std::env::current_exe()?);
    command.args(["--exact", test]).env_clear().envs(SEALED);
    for name in ["PATH", "TMPDIR"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command.env("SEALED_TEST", test);
    Ok(command)
}

/// One file of a commit: its mode, its name and its bytes. The bytes of a submodule (`160000`) are a commit id.
pub type File<'a> = (&'a str, &'a [u8], &'a [u8]);

/// Commits from whole file lists, written by one Git start.
pub struct Commits {
    root: PathBuf,
    stream: Vec<u8>,
    count: usize,
}

impl Commits {
    pub fn new(root: &Path, object_format: &str) -> Result<Commits, Box<dyn Error>> {
        fs::create_dir_all(root)?;
        let made = own_git(root)
            .args(["init", "-q", "--object-format", object_format])
            .status()?;
        assert!(made.success());
        Ok(Commits {
            root: root.to_owned(),
            stream: vec![],
            count: 0,
        })
    }

    /// Gives the place of the commit in the list that `ids` returns; the parents are such places.
    pub fn add(&mut self, parents: &[usize], files: &[File]) -> usize {
        let mark = self.count + 1;
        let head = format!(
            "commit refs/heads/c{mark}\nmark :{mark}\ncommitter f <f@example.invalid> {mark} +0000\ndata 0\n"
        );
        self.stream.extend(head.bytes());
        for (index, parent) in parents.iter().enumerate() {
            let word = if index == 0 { "from" } else { "merge" };
            self.stream
                .extend(format!("{word} :{}\n", parent + 1).bytes());
        }
        self.stream.extend(b"deleteall\n");
        for (mode, path, bytes) in files {
            let name: String = path.iter().map(|byte| format!("\\{byte:03o}")).collect();
            if *mode == "160000" {
                self.stream.extend(format!("M {mode} ").bytes());
                self.stream.extend(*bytes);
                self.stream.extend(format!(" \"{name}\"\n").bytes());
            } else {
                let size = bytes.len();
                self.stream
                    .extend(format!("M {mode} inline \"{name}\"\ndata {size}\n").bytes());
                self.stream.extend(*bytes);
                self.stream.push(b'\n');
            }
        }
        self.count = mark;
        mark - 1
    }

    pub fn ids(self) -> Result<Vec<String>, Box<dyn Error>> {
        let marks = self.root.join(".git/marks");
        let mut child = own_git(&self.root)
            .args(["fast-import", "--quiet", "--export-marks=.git/marks"])
            .stdin(Stdio::piped())
            .spawn()?;
        let mut input = child.stdin.take().ok_or("no input")?;
        input.write_all(&self.stream)?;
        drop(input);
        assert!(child.wait()?.success());
        let mut ids = vec![String::new(); self.count];
        for line in fs::read_to_string(marks)?.lines() {
            let (mark, id) = line.split_once(' ').ok_or("a mark has no id")?;
            let place: usize = mark.trim_start_matches(':').parse()?;
            ids[place - 1] = id.to_owned();
        }
        Ok(ids)
    }
}

/// Only a child has the file open for writing. Else a start in a parallel test can hold it open, and
/// then the system does not start the program: "Text file busy".
pub fn program_file(file: &Path, script: &str) -> Result<(), Box<dyn Error>> {
    let write = "printf %s \"$2\" > \"$1\" && chmod 755 \"$1\"";
    let made = Command::new("sh")
        .args(["-c", write, "sh"])
        .arg(file)
        .arg(script)
        .status()?;
    assert!(made.success(), "{made}");
    Ok(())
}

/// Runs one test of this file again in a child process and gives the Git commands that it started.
pub fn git_starts(
    test: &str,
    dir: &Path,
    set: &[(&str, &str)],
) -> Result<Vec<String>, Box<dyn Error>> {
    let log = dir.join("starts");
    let wrapper = dir.join("git");
    let git = Command::new("sh").args(["-c", "command -v git"]).output()?;
    program_file(
        &wrapper,
        &format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
            hard_eng::git::shown(&log),
            String::from_utf8(git.stdout)?.trim()
        ),
    )?;
    let path = format!("{}:{}", hard_eng::git::shown(dir), std::env::var("PATH")?);
    let child = child(test)?
        .env("PATH", path)
        .envs(set.iter().copied())
        .output()?;
    assert!(child.status.success(), "{child:?}");
    Ok(fs::read_to_string(log)?
        .lines()
        .map(str::to_owned)
        .collect())
}
