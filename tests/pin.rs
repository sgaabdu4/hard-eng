mod command;
mod named;
mod scratch;
mod support;

use hard_eng::git::path_text;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const PROGRAM: &str = env!("CARGO_BIN_EXE_hard-eng");
const LOCK: &str = ".he/hard-eng.lock";
const LAUNCHER: &str = ".he/hard-eng";
const WORKFLOW: &str = ".github/workflows/ci.yml";
const PATH: &str = "/usr/bin:/bin";

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn said(out: &Output) -> String {
    let text =
        |bytes: &[u8]| String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| "no UTF-8".into());
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

/// A lock file whose two builds have the same program, so a test holds on each machine.
fn lock_of(archive: &str, program: &str) -> String {
    let line = |platform: &str| {
        format!("{platform} {archive} {program} https://example.invalid/{platform}.gz\n")
    };
    format!(
        "hard-eng-lock 1\n{}{}",
        line("darwin-arm64"),
        line("linux-x64")
    )
}

struct Project {
    dir: PathBuf,
    root: PathBuf,
}

impl Project {
    /// A repository whose remote names `develop` as its base, with the lock file of the program under test.
    fn new(name: &str) -> Result<Project, Box<dyn Error>> {
        let dir = scratch::scratch(name)?;
        let root = dir.join("project");
        fs::create_dir(&root)?;
        let project = Project { dir, root };
        project.git(&["init", "-q", "-b", "develop"])?;
        let program = sha256(&fs::read(PROGRAM)?);
        write(&project.root, LOCK, &lock_of(&"0".repeat(64), &program))?;
        write(&project.root, "package.json", "{\"name\": \"app\"}\n")?;
        project.git(&["add", "-A"])?;
        project.git(&["commit", "-q", "-m", "base"])?;
        project.git(&["update-ref", "refs/remotes/origin/develop", "HEAD"])?;
        project.git(&[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/develop",
        ])?;
        project.git(&["remote", "add", "origin", "https://example.invalid/app.git"])?;
        Ok(project)
    }

    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut command = named::named(program);
        command
            .current_dir(&self.root)
            .env("PATH", PATH)
            .env("XDG_DATA_HOME", self.dir.join("data"))
            .env_remove("GIT_DIR")
            .env_remove("CLAUDE_PROJECT_DIR");
        command
    }

    fn git(&self, words: &[&str]) -> Tested {
        let out = self
            .command("git")
            .args(["-c", "user.name=fixture"])
            .args(["-c", "user.email=fixture@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(words)
            .output()?;
        assert!(out.status.success(), "{words:?}: {}", said(&out));
        Ok(())
    }

    fn install(&self) -> Result<Output, Box<dyn Error>> {
        Ok(self.command(PROGRAM).arg("install").output()?)
    }

    fn installed(&self) -> Result<String, Box<dyn Error>> {
        let out = self.install()?;
        assert!(out.status.success(), "{}", said(&out));
        Ok(said(&out))
    }

    fn refused(&self, needle: &str) -> Tested {
        let before = self.files()?;
        let out = self.install()?;
        assert_eq!(out.status.code(), Some(1), "{}", said(&out));
        assert!(said(&out).contains(needle), "{}", said(&out));
        assert!(said(&out).contains("Next step: "), "{}", said(&out));
        assert_eq!(self.files()?, before);
        Ok(())
    }

    /// Each path with its size, without the folder of Git.
    fn files(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let out = self
            .command("find")
            .args([
                ".",
                "-name",
                ".git",
                "-prune",
                "-o",
                "-printf",
                "%p %s %m\n",
            ])
            .output()?;
        let mut lines: Vec<String> = said(&out).lines().map(str::to_owned).collect();
        lines.sort();
        Ok(lines)
    }

    fn read(&self, name: &str) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.root.join(name))?)
    }

    /// The place where the launcher looks for the program with this digest.
    fn place(&self, program: &str) -> PathBuf {
        let programs = self.dir.join("data/hard-eng/programs");
        programs.join(program).join("hard-eng")
    }

    fn start(&self, words: &[&str], cwd: &Path) -> Result<Output, Box<dyn Error>> {
        let mut command = self.command(self.root.join(LAUNCHER));
        let path = format!("{}:{PATH}", path_text(&self.dir.join("bin"))?);
        command.current_dir(cwd).env("PATH", path).args(words);
        Ok(command.output()?)
    }

    /// A stand-in for curl that hands out `archive` and counts its calls.
    fn serve(&self, archive: &[u8]) -> Tested {
        fs::write(self.dir.join("archive"), archive)?;
        let dir = path_text(&self.dir)?;
        let curl = format!(
            "#!/bin/sh\necho call >>'{dir}/calls'\nwhile [ $# -gt 0 ]; do if [ \"$1\" = --output ]; then cp '{dir}/archive' \"$2\"; fi; shift; done\n"
        );
        executable(&self.dir.join("bin/curl"), curl.as_bytes())
    }

    fn calls(&self) -> usize {
        let calls = fs::read_to_string(self.dir.join("calls"));
        calls.unwrap_or_default().lines().count()
    }
}

fn executable(path: &Path, bytes: &[u8]) -> Tested {
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    fs::write(path, bytes)?;
    Ok(fs::set_permissions(
        path,
        fs::Permissions::from_mode(0o755),
    )?)
}

fn gzip(bytes: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut child = Command::new("gzip")
        .args(["-n", "-c"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child.stdin.take().ok_or("no stdin")?.write_all(bytes)?;
    Ok(child.wait_with_output()?.stdout)
}

#[test]
fn a_project_with_a_lock_file_gets_the_files_that_start_its_program() -> Tested {
    let project = Project::new("pin-files")?;
    let said = project.installed()?;
    assert!(
        said.contains(".he/fetch.sh, .he/hard-eng, hard-eng.json, .github/workflows/ci.yml"),
        "{said}"
    );
    assert_eq!(
        project.read(".he/fetch.sh")?,
        fs::read_to_string("release/fetch.sh")?
    );
    let mode = fs::metadata(project.root.join(LAUNCHER))?.permissions();
    assert_eq!(mode.mode() & 0o111, 0o111);
    let settings: Value = serde_json::from_str(&project.read("hard-eng.json")?)?;
    assert_eq!(
        settings,
        serde_json::json!({"schema_version": 1, "base_branch": "develop"})
    );
    assert_eq!(project.installed()?, "hard-eng install: unchanged\n");
    fs::set_permissions(
        project.root.join(LAUNCHER),
        fs::Permissions::from_mode(0o644),
    )?;
    project.installed()?;
    let mode = fs::metadata(project.root.join(LAUNCHER))?.permissions();
    assert_eq!(mode.mode() & 0o111, 0o111);
    Ok(())
}

#[test]
fn a_project_without_a_lock_file_gets_none_of_them() -> Tested {
    let project = Project::new("pin-none")?;
    fs::remove_dir_all(project.root.join(".he"))?;
    project.installed()?;
    for name in [".he", ".github", "hard-eng.json"] {
        assert!(!project.root.join(name).exists(), "{name}");
    }
    let hooks = project.read(".claude/settings.json")?;
    assert!(hooks.contains("\"hard-eng hook\""), "{hooks}");
    Ok(())
}

#[test]
fn the_launcher_fetches_the_pinned_program_once_and_a_new_pin_starts_another() -> Tested {
    let project = Project::new("pin-launcher")?;
    project.installed()?;
    let below = project.root.join("src/deep");
    fs::create_dir_all(&below)?;
    let pin = |text: &str| -> Result<String, Box<dyn Error>> {
        let archive = gzip(text.as_bytes())?;
        let program = sha256(text.as_bytes());
        write(&project.root, LOCK, &lock_of(&sha256(&archive), &program))?;
        project.serve(&archive)?;
        Ok(program)
    };
    let first = pin("#!/bin/sh\necho \"first $1 $2\"\n")?;
    for _ in 0..2 {
        let out = project.start(&["check", "a b"], &below)?;
        assert!(out.status.success(), "{}", said(&out));
        assert_eq!(said(&out), "first check a b\n");
    }
    assert_eq!(project.calls(), 1);
    let second = pin("#!/bin/sh\necho second\nexit 7\n")?;
    write(&project.root, LOCK, project.read(LOCK)?.trim_end())?;
    let out = project.start(&[], &below)?;
    assert_eq!(
        (said(&out).as_str(), out.status.code()),
        ("second\n", Some(7))
    );
    assert!(project.place(&first).exists() && project.place(&second).exists());
    assert!(!project.place("none").exists());
    Ok(())
}

#[test]
fn the_launcher_starts_nothing_for_a_wrong_archive_or_a_broken_lock_file() -> Tested {
    let project = Project::new("pin-launcher-wrong")?;
    project.installed()?;
    let archive = gzip(b"#!/bin/sh\necho started\n")?;
    project.serve(&archive)?;
    let good = sha256(&archive);
    executable(&project.place("none"), b"#!/bin/sh\necho started\n")?;
    for (lock, reason) in [
        (
            lock_of(&"1".repeat(64), &"2".repeat(64)),
            "the archive has SHA-256",
        ),
        (
            lock_of(&good, &"2".repeat(64)),
            "the program in the archive has",
        ),
        (lock_of(&good, "../../../escape"), "a line of"),
        ("hard-eng-lock 1\n".to_owned(), "has no line for"),
        (String::new(), "the first line of"),
    ] {
        write(&project.root, LOCK, &lock)?;
        let out = project.start(&["check"], &project.root)?;
        assert_eq!(out.status.code(), Some(1), "{}", said(&out));
        assert!(said(&out).contains(reason), "{reason}: {}", said(&out));
        assert!(!said(&out).contains("started"), "{}", said(&out));
    }
    fs::remove_file(project.root.join(LOCK))?;
    let out = project.start(&["check"], &project.root)?;
    assert!(
        said(&out).contains("there is no lock file"),
        "{}",
        said(&out)
    );
    Ok(())
}

#[test]
fn each_client_starts_the_program_of_the_project_with_none_on_the_path() -> Tested {
    let project = Project::new("pin-hooks")?;
    project.installed()?;
    let own = sha256(&fs::read(PROGRAM)?);
    executable(&project.place(&own), b"#!/bin/sh\necho \"pinned $*\"\n")?;
    let below = project.root.join("src");
    fs::create_dir_all(&below)?;
    let command = |file: &str, place: &str| -> Result<String, Box<dyn Error>> {
        let value: Value = serde_json::from_str(&project.read(file)?)?;
        let command = value.pointer(place).and_then(Value::as_str);
        Ok(command.ok_or(format!("{file} has no {place}"))?.to_owned())
    };
    for (file, place) in [
        (".claude/settings.json", "/hooks/Stop/0/hooks/0/command"),
        (".codex/hooks.json", "/hooks/Stop/0/hooks/0/command"),
        (".agents/hooks.json", "/hard-eng/Stop/0/command"),
    ] {
        let out = project
            .command("sh")
            .args(["-c", &command(file, place)?])
            .env("CLAUDE_PROJECT_DIR", &project.root)
            .current_dir(&below)
            .output()?;
        assert_eq!(said(&out), "pinned hook\n", "{file}");
    }
    let push = project.root.join(".git/hooks/pre-push");
    let out = project
        .command(push)
        .args(["origin", "address"])
        .stdin(Stdio::null())
        .output()?;
    assert_eq!(said(&out), "pinned push origin address\n");
    Ok(())
}

#[test]
fn the_hooks_move_from_the_path_to_the_project_and_stay_one_group() -> Tested {
    let project = Project::new("pin-hooks-move")?;
    let lock = project.read(LOCK)?;
    fs::remove_file(project.root.join(LOCK))?;
    project.installed()?;
    write(&project.root, LOCK, &lock)?;
    project.installed()?;
    for file in [
        ".claude/settings.json",
        ".codex/hooks.json",
        ".agents/hooks.json",
    ] {
        let text = project.read(file)?;
        assert!(!text.contains("\"hard-eng hook\""), "{file}: {text}");
        assert_eq!(text.matches("\"Stop\"").count(), 1, "{file}: {text}");
        let events = text.matches("timeout").count();
        assert_eq!(text.matches(LAUNCHER).count(), events, "{file}: {text}");
    }
    let push = project.read(".git/hooks/pre-push")?;
    assert_eq!(push.lines().count(), 2, "{push}");
    Ok(())
}

#[test]
fn install_refuses_a_lock_file_that_names_another_program() -> Tested {
    let project = Project::new("pin-other")?;
    let own = sha256(&fs::read(PROGRAM)?);
    let good = project.read(LOCK)?;
    let another = lock_of(&"0".repeat(64), &"a".repeat(64));
    write(&project.root, LOCK, &another)?;
    project.refused("names another program")?;
    for bad in [
        good.replace("lock 1", "lock 2"),
        good.replace("https:", "http:"),
        good.replace(&own, "abc"),
        good.replace("darwin-arm64", "linux-x64"),
        format!("{good}{good}"),
    ] {
        write(&project.root, LOCK, &bad)?;
        project.refused("is not a lock file of Hard Eng")?;
    }
    Ok(())
}

#[test]
fn install_refuses_a_lock_file_that_git_ignores() -> Tested {
    let project = Project::new("pin-ignored")?;
    project.git(&["rm", "-q", "--cached", LOCK])?;
    write(&project.root, ".gitignore", ".he/\n")?;
    project.refused("Git ignores .he/hard-eng.lock")
}

#[test]
fn install_refuses_a_lock_file_that_fetch_refuses() -> Tested {
    let project = Project::new("pin-lock-form")?;
    let good = project.read(LOCK)?;
    for bad in [
        good.replace('\n', "\r\n"),
        good.replace("https://example", "https://exa\tmple"),
        good.replace("https://example.invalid/linux-x64.gz", "https://"),
        good.replace("\nlinux", "\n\nlinux"),
        format!("{good}\n"),
    ] {
        assert_ne!(bad, good);
        write(&project.root, LOCK, &bad)?;
        project.refused("is not a lock file of Hard Eng")?;
        let out = project
            .command("sh")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/release/fetch.sh"))
            .args([LOCK, "../never", "archive"])
            .output()?;
        assert!(said(&out).contains("fetch: "), "{}", said(&out));
        assert!(!said(&out).contains("archive has"), "{}", said(&out));
    }
    write(&project.root, LOCK, good.trim_end())?;
    project.installed()?;
    Ok(())
}

#[test]
fn a_workflow_of_the_project_is_never_overwritten() -> Tested {
    let project = Project::new("pin-workflow-own")?;
    write(&project.root, WORKFLOW, "name: mine\n")?;
    project.refused("is not the file that install wrote")?;
    fs::remove_file(project.root.join(WORKFLOW))?;
    project.installed()?;
    let written = project.read(WORKFLOW)?;
    let step = written.replace("  verify:\n", "  mine:\n    runs-on: x\n  verify:\n");
    write(&project.root, WORKFLOW, &step)?;
    project.refused("it was changed after that")?;
    project.refused("That change is not in a commit.")?;
    project.git(&["add", "-A"])?;
    project.git(&["commit", "-q", "-m", "own job"])?;
    project.refused(&format!("The commit that changed {WORKFLOW} last is "))?;
    project.git(&["reset", "-q", "--soft", "HEAD~1"])?;
    project.git(&["reset", "-q"])?;
    let group = "waiting run.\n  group:";
    assert!(written.contains(group));
    for other in [
        written.replace(group, "waiting run. group:"),
        written.replace("\n        run: ", "\nrun: "),
    ] {
        write(&project.root, WORKFLOW, &other)?;
        project.refused("it was changed after that")?;
    }
    write(&project.root, WORKFLOW, &written.replace("\n\n", "\n"))?;
    assert_eq!(project.installed()?, "hard-eng install: unchanged\n");
    let (_, body) = written.split_once('\n').ok_or("one line")?;
    let older = body.replace("timeout-minutes: 30", "timeout-minutes: 20");
    let said: serde_json::Value = yaml_serde::from_str(&older)?;
    let digest = sha256(said.to_string().as_bytes());
    let digest = digest.get(..16).ok_or("short")?;
    let first = format!(
        "# Written by `hard-eng install`, sha256:{digest}. Keep your own jobs in another file."
    );
    write(&project.root, WORKFLOW, &format!("{first}\n{older}"))?;
    project.installed()?;
    assert_eq!(project.read(WORKFLOW)?, written);
    Ok(())
}

#[test]
fn a_project_that_gets_no_workflow_is_told_why() -> Tested {
    let case = |name: &str, change: &dyn Fn(&Project) -> Tested, reason: &str| -> Tested {
        let project = Project::new(name)?;
        change(&project)?;
        for _ in 0..2 {
            let said = project.installed()?;
            assert!(said.contains(reason), "{reason}: {said}");
        }
        assert!(!project.root.join(WORKFLOW).exists(), "{name}");
        assert!(project.root.join(LAUNCHER).exists(), "{name}");
        Ok(())
    };
    case(
        "pin-no-base",
        &|project| project.git(&["symbolic-ref", "-d", "refs/remotes/origin/HEAD"]),
        "the base branch is not known. Next step: ",
    )?;
    for (name, ignored) in [("pin-github", ".github/"), ("pin-map", "hard-eng.json")] {
        case(
            name,
            &|project| write(&project.root, ".gitignore", &format!("{ignored}\n")),
            "no other clone would get it",
        )?;
    }
    case(
        "pin-gitlab",
        &|project| write(&project.root, ".gitlab-ci.yml", "a:\n"),
        "GitLab",
    )?;
    case(
        "pin-dart",
        &|project| {
            fs::remove_file(project.root.join("package.json"))?;
            write(&project.root, "pubspec.yaml", "name: app\n")
        },
        r#"name the version in hard-eng.json: "dart": "3.13.1""#,
    )
}

/// A new repository has no remote that could name the base branch.
#[test]
fn a_new_repository_gets_the_workflow_for_its_first_branch() -> Tested {
    let new = |name: &str, branch: &str| -> Result<Project, Box<dyn Error>> {
        let project = Project::new(name)?;
        fs::remove_dir_all(project.root.join(".git"))?;
        project.git(&["init", "-q", "-b", branch])?;
        Ok(project)
    };
    let project = new("pin-new", "main")?;
    project.installed()?;
    assert!(project.read(WORKFLOW)?.contains("branches: [\"main\"]"));
    assert!(project.read("hard-eng.json")?.contains("\"main\""));

    let unknown = "the base branch is not known";
    let project = new("pin-new-own", "main")?;
    write(&project.root, WORKFLOW, "on: push\n")?;
    assert!(project.installed()?.contains(unknown));
    assert_eq!(project.read(WORKFLOW)?, "on: push\n");
    let project = new("pin-new-task", "task")?;
    assert!(project.installed()?.contains(unknown));
    let project = new("pin-new-remote", "main")?;
    project.git(&["remote", "add", "origin", "https://example.invalid/app.git"])?;
    assert!(project.installed()?.contains(unknown));
    Ok(())
}

#[test]
fn the_printed_steps_for_a_missing_workflow_end_with_it() -> Tested {
    let project = Project::new("pin-workflow-later")?;
    project.git(&["symbolic-ref", "-d", "refs/remotes/origin/HEAD"])?;
    write(&project.root, ".gitignore", "node_modules/\n.github/\n")?;
    let told = project.installed()?;
    let named = told
        .split('`')
        .find(|part| part.starts_with("git check-ignore "));
    let words: Vec<&str> = named.ok_or(told.clone())?.split(' ').skip(1).collect();
    let out = project.command("git").args(words).output()?;
    let line = said(&out);
    let number: usize = line.split(':').nth(1).ok_or(line.clone())?.parse()?;
    let ignored = project.read(".gitignore")?;
    let kept = ignored
        .lines()
        .enumerate()
        .filter(|(at, _)| at + 1 != number);
    let kept: String = kept.map(|(_, line)| format!("{line}\n")).collect();
    write(&project.root, ".gitignore", &kept)?;

    let told = project.installed()?;
    let (_, settings) = told
        .split_once("name it in hard-eng.json: ")
        .ok_or(told.clone())?;
    let (settings, after) = settings
        .split_once(". Then run install again")
        .ok_or(told.clone())?;
    assert!(!after.contains("Next step"), "{told}");
    assert!(!project.root.join(WORKFLOW).exists());
    write(
        &project.root,
        "hard-eng.json",
        &settings.replace("<branch>", "develop"),
    )?;
    project.installed()?;
    assert!(project.read(WORKFLOW)?.contains("branches: [\"develop\"]"));
    Ok(())
}

#[test]
fn the_guard_of_claude_code_waits_for_the_fetch_and_refuses_when_it_fails() -> Tested {
    let project = Project::new("pin-guard")?;
    project.installed()?;
    let hooks: serde_json::Value = serde_json::from_str(&project.read(".claude/settings.json")?)?;
    let handler = |event: &str| hooks["hooks"][event][0]["hooks"][0].clone();
    let guard = handler("PreToolUse");
    assert_eq!(guard["timeout"], 120, "{guard}");
    assert_eq!(guard["onFailure"], "block", "{guard}");
    assert_eq!(handler("SessionStart")["timeout"], 10, "{hooks}");
    // The other clients document no such setting.
    for name in [".codex/hooks.json", ".agents/hooks.json"] {
        assert!(!project.read(name)?.contains("onFailure"), "{name}");
    }
    Ok(())
}

#[test]
fn a_project_below_the_top_starts_its_own_program_and_gets_no_workflow() -> Tested {
    let project = Project::new("pin-below")?;
    let app = project.root.join("apps/one");
    write(&app, LOCK, &project.read(LOCK)?)?;
    let install = |words: &[&str]| {
        let mut command = project.command(PROGRAM);
        command
            .current_dir(&app)
            .arg("install")
            .args(words)
            .output()
    };
    // Nobody named the folder, so it can be a wrong place in the outer project.
    let out = install(&[])?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(
        said(&out).contains("a folder inside the repository"),
        "{}",
        said(&out)
    );
    assert!(
        said(&out).contains("`hard-eng install --root .`"),
        "{}",
        said(&out)
    );
    assert!(!app.join("AGENTS.md").exists());
    assert!(!project.root.join(".git/hooks/pre-push").exists());

    let out = install(&["--root", "."])?;
    assert!(out.status.success(), "{}", said(&out));
    assert!(
        install(&[])?.status.success(),
        "it is a project of its own now"
    );
    assert!(
        said(&out).contains("not the top of its Git repository"),
        "{}",
        said(&out)
    );
    let codex = fs::read_to_string(app.join(".codex/hooks.json"))?;
    assert!(
        codex.contains("--show-toplevel)/apps/one/.he/hard-eng"),
        "{codex}"
    );
    let hook = project.read(".git/hooks/pre-push")?;
    assert!(hook.contains("hard_eng=apps/one/.he/hard-eng; "), "{hook}");
    assert!(!project.root.join(WORKFLOW).exists());
    Ok(())
}

#[test]
fn settings_of_the_project_stay_as_they_are() -> Tested {
    let project = Project::new("pin-own-settings")?;
    let own = "{\r\n\t\"schema_version\": 1,\r\n\t\"prepare\": [\"true\", \"true\"]\r\n}\r\n";
    write(&project.root, "hard-eng.json", own)?;
    for _ in 0..2 {
        project.installed()?;
        assert_eq!(project.read("hard-eng.json")?, own);
    }
    assert!(project.read(WORKFLOW)?.contains("branches: [\"develop\"]"));
    Ok(())
}

/// `delivered` of a release waits for the push run of the default branch.
#[test]
fn a_push_to_the_default_branch_starts_the_checks_too_when_work_lands_on_another_one() -> Tested {
    let project = Project::new("pin-release-push")?;
    let branches = |project: &Project| -> Result<Value, Box<dyn Error>> {
        let written: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
        Ok(written["on"]["push"]["branches"].clone())
    };
    project.installed()?;
    assert_eq!(branches(&project)?, serde_json::json!(["develop"]));
    let installed_before = project.read(WORKFLOW)?;
    project.git(&["add", "-A"])?;
    project.git(&["commit", "-q", "-m", "installed"])?;

    let default = "refs/remotes/origin/HEAD";
    let main = "refs/remotes/origin/main";
    project.git(&["update-ref", main, "HEAD"])?;
    project.git(&["symbolic-ref", default, main])?;
    project.installed()?;
    let both = serde_json::json!(["develop", "main"]);
    assert_eq!(branches(&project)?, both);
    let written: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
    let steps = written["jobs"]["stage"]["steps"].as_array().cloned();
    let judged = steps
        .into_iter()
        .flatten()
        .find(|step| step["id"] == "stage");
    let base = &judged.ok_or("no stage step")?["env"]["BASE_BRANCH"];
    assert_eq!(base, "${{ github.ref_name }}");

    // A clone whose default branch is an old one, or a hosted checkout with none, takes nothing away.
    project.git(&["symbolic-ref", default, "refs/remotes/origin/develop"])?;
    assert!(project.installed()?.contains("unchanged"));
    project.git(&["symbolic-ref", "-d", default])?;
    assert!(project.installed()?.contains("unchanged"));
    assert_eq!(branches(&project)?, both);
    let (_, said) = checked(&project)?;
    assert!(!said.contains(STRANGE), "{said}");

    // The file of an install before this one gets the second branch.
    project.git(&["symbolic-ref", default, main])?;
    write(&project.root, WORKFLOW, &installed_before)?;
    project.installed()?;
    assert_eq!(branches(&project)?, both);
    Ok(())
}

/// GitHub gives a request only the caches of its own branch and of the base branch.
#[test]
fn a_push_to_the_base_branch_fills_the_tool_cache_that_each_request_reads() -> Tested {
    let project = Project::new("pin-tool-cache")?;
    project.installed()?;
    let written: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
    let at = |place: &str| written.pointer(place).cloned().unwrap_or_default();
    let cache_of = |job: &str| -> Result<Value, Box<dyn Error>> {
        let steps = at(&format!("/jobs/{job}/steps"));
        let steps = steps.as_array().ok_or("no steps")?;
        let step = steps.iter().find(|step| {
            step.pointer("/with/key")
                .and_then(Value::as_str)
                .is_some_and(|key| key.starts_with("hard-eng-"))
        });
        Ok(step.ok_or("no cache step")?.clone())
    };
    let (mut filled, read) = (cache_of("tools")?, cache_of("check")?);
    let with = filled["with"].as_object_mut().ok_or("no words")?;
    // It only looks if the store is there, and still saves a new one.
    assert_eq!(with.remove("lookup-only"), Some(Value::from(true)));
    assert_eq!(filled["with"], read["with"]);
    assert_eq!(filled["uses"], read["uses"]);
    assert_eq!(at("/jobs/tools/if"), "github.event_name == 'push'");
    assert_eq!(at("/jobs/tools/continue-on-error"), true);
    let steps = at("/jobs/tools/steps");
    let steps = steps.as_array().ok_or("no steps")?;
    let install = steps
        .iter()
        .find(|step| step["run"] == ".he/hard-eng tools install")
        .ok_or("no install")?;
    assert_eq!(
        install["if"],
        "steps.tools.outputs.cache-hit != 'true' || steps.machine.outputs.tools != ''"
    );
    Ok(())
}

/// The list is large, so the first check of a request reads it from the base branch or from the machine.
#[test]
fn a_push_to_the_base_branch_fetches_the_fault_list_that_each_request_reads() -> Tested {
    let project = Project::new("pin-fault-list")?;
    project.installed()?;
    let written: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
    let step_of = |job: &str, is_it: &dyn Fn(&Value) -> bool| -> Result<Value, Box<dyn Error>> {
        let steps = written["jobs"][job]["steps"].as_array().ok_or("no steps")?;
        let step = steps.iter().find(|step| is_it(step));
        Ok(step.ok_or("no such step")?.clone())
    };
    let is_list = |step: &Value| {
        let key = step.pointer("/with/key").and_then(Value::as_str);
        key.is_some_and(|key| key.starts_with("advisories-"))
    };
    let (mut filled, read) = (step_of("tools", &is_list)?, step_of("check", &is_list)?);
    let with = filled["with"].as_object_mut().ok_or("no words")?;
    assert_eq!(with.remove("lookup-only"), Some(Value::from(true)));
    assert_eq!(filled["with"], read["with"]);
    assert_eq!(filled["if"], "steps.machine.outputs.tools == ''");
    assert_eq!(
        read["if"],
        "github.job == 'check' && steps.machine.outputs.tools == ''"
    );
    let is_day = |step: &Value| step["id"] == "day";
    assert_eq!(step_of("tools", &is_day)?, step_of("check", &is_day)?);
    let fetch = step_of("tools", &|step| {
        let run = step["run"].as_str().unwrap_or_default();
        run.contains("packages refresh --base HEAD")
    })?;
    assert_eq!(
        fetch["if"],
        "steps.machine.outputs.faults != 'kept' && (steps.faults.outputs.cache-hit != 'true' || steps.machine.outputs.tools != '')"
    );
    Ok(())
}

#[test]
fn the_written_workflow_is_the_one_that_the_program_reads() -> Tested {
    let project = Project::new("pin-workflow")?;
    write(
        &project.root,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"it's\"}\n",
    )?;
    project.installed()?;
    let text = project.read(WORKFLOW)?;
    assert!(
        !["@BASE@", "@PACKAGES@", "@SCRIPTS@", "@BROWSER"]
            .iter()
            .any(|left| text.contains(left))
    );
    // The night run is for a project that releases from a work branch, and this repository does not.
    let night = [
        "(github.event_name != 'schedule' || needs.night.outputs.head != '') && ",
        " || needs.night.outputs.head",
    ];
    let no_night = night
        .iter()
        .fold(text.clone(), |text, part| text.replace(part, ""));
    let written: Value = yaml_serde::from_str(&no_night)?;
    let ours: Value = yaml_serde::from_str(&fs::read_to_string(WORKFLOW)?)?;
    let branch = written.pointer("/on/push/branches/0");
    assert_eq!(branch, Some(&Value::from("it's")));
    let jobs = written.get("jobs").and_then(Value::as_object);
    for (name, job) in jobs.ok_or("no jobs")? {
        let own_machine = "${{ github.event.repository.private && vars.CI_RUNS_ON && fromJSON(vars.CI_RUNS_ON) || 'ubuntu-24.04' }}";
        assert_eq!(
            job.get("runs-on"),
            Some(&Value::from(own_machine)),
            "{name}"
        );
    }
    for job in ["stage", "check", "verify"] {
        for key in ["if", "outputs", "permissions"] {
            let place = format!("/jobs/{job}/{key}");
            if job == "stage" && key == "if" {
                continue;
            }
            assert_eq!(written.pointer(&place), ours.pointer(&place), "{place}");
        }
        let step = |file: &Value, action: &str| {
            let steps = file.pointer(&format!("/jobs/{job}/steps")).cloned();
            let steps = steps.and_then(|steps| steps.as_array().cloned());
            steps.unwrap_or_default().into_iter().find(|step| {
                let uses = step.get("uses").and_then(Value::as_str);
                uses.is_some_and(|uses| uses.starts_with(action))
            })
        };
        for action in ["actions/checkout@", "actions/upload-artifact@"] {
            let (mut own, mut there) = (step(&written, action), step(&ours, action));
            assert!(own.is_some(), "{job}: {action}");
            for side in [&mut own, &mut there].into_iter().flatten() {
                let side = side.as_object_mut().ok_or("no step")?;
                side.remove("timeout-minutes");
            }
            assert_eq!(own, there, "{job}: {action}");
        }
    }
    let steps = written
        .pointer("/jobs/check/steps")
        .and_then(Value::as_array);
    let skipped = steps.into_iter().flatten().filter(|step| {
        let condition = step.get("if").and_then(Value::as_str);
        condition.is_some_and(|condition| condition != "success()")
    });
    // Only the stores: of the tools, which the machine can keep, and of the fault list, which verify does not read.
    let skipped: Vec<&Value> = skipped.map(|step| &step["with"]["path"]).collect();
    let [tools, faults] = skipped[..] else {
        return Err(format!("{skipped:?}").into());
    };
    assert!(
        tools
            .as_str()
            .is_some_and(|path| path.ends_with("/secret-rules\n"))
    );
    assert_eq!(faults, "~/.local/share/hard-eng/advisories");
    Ok(())
}

#[test]
fn another_version_gives_the_command_to_the_pinned_one() -> Tested {
    let project = Project::new("pin-gives")?;
    let script = b"#!/bin/sh\necho \"pinned $*\"\n";
    let digest = sha256(script);
    write(&project.root, LOCK, &lock_of(&"0".repeat(64), &digest))?;
    let check = ["check", "--base", "HEAD", "--root", "."];
    let out = project.command(PROGRAM).args(check).output()?;
    assert!(
        !said(&out).contains("names another version"),
        "{}",
        said(&out)
    );
    executable(&project.root.join(LAUNCHER), b"")?;
    let out = project.command(PROGRAM).args(check).output()?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(
        said(&out).contains("names another version"),
        "{}",
        said(&out)
    );
    assert!(
        said(&out).contains("`.he/hard-eng check --base HEAD --root .`"),
        "{}",
        said(&out)
    );
    let program = format!("data/hard-eng/programs/{digest}/hard-eng");
    executable(&project.dir.join(&program), b"")?;
    let out = project.command(PROGRAM).args(check).output()?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    executable(&project.dir.join(&program), script)?;
    let out = project.command(PROGRAM).args(check).output()?;
    assert_eq!(said(&out), "pinned check --base HEAD --root .\n");
    let out = project.command(PROGRAM).arg("--version").output()?;
    assert!(said(&out).starts_with("hard-eng "), "{}", said(&out));
    Ok(())
}

#[test]
fn a_formatter_of_the_project_changes_no_file_of_install() -> Tested {
    let project = Project::new("pin-formatted")?;
    project.install()?;
    let read = |name: &str| fs::read_to_string(project.root.join(name));
    let written = read("AGENTS.md")?;
    let spaced = written.replacen("- `hard-eng verify", "\n- `hard-eng verify", 1);
    let block = spaced.replacen("runs tests the change", "runs tests\n  the change", 1);
    assert!(written != spaced && spaced != block, "{written}");
    write(&project.root, "AGENTS.md", &block)?;
    let flow = read(WORKFLOW)?.replace("\"develop\"", "'develop'");
    let (head, jobs) = flow.split_once("\njobs:\n").ok_or("no jobs")?;
    let jobs = jobs.replace("\n  ", "\n    ").replace("\n\n", "\n");
    let flow = format!("{head}\n\njobs:\n  {jobs}");
    write(&project.root, WORKFLOW, &flow)?;
    let out = project.command(PROGRAM).arg("install").output()?;
    assert!(said(&out).contains("unchanged"), "{}", said(&out));
    let other = block.replacen("the change reaches", "the change", 1);
    assert_ne!(other, block);
    write(&project.root, "AGENTS.md", &other)?;
    let out = project.command(PROGRAM).arg("install").output()?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    write(&project.root, "AGENTS.md", &block)?;
    write(
        &project.root,
        WORKFLOW,
        &flow.replace("cancelled()", "failure()"),
    )?;
    let out = project.command(PROGRAM).arg("install").output()?;
    assert!(said(&out).contains("`prepare`"), "{}", said(&out));
    Ok(())
}

#[test]
fn the_workflow_installs_python_packages_and_runs_what_the_project_names() -> Tested {
    let project = Project::new("pin-prepare")?;
    write(
        &project.root,
        "tools/pyproject.toml",
        "[project]\nname = \"tools\"\n",
    )?;
    write(&project.root, "tools/requirements.txt", "attrs==25.4.0\n")?;
    write(&project.root, "tools/one.py", "ONE = 1\n")?;
    let settings = |line: &str| {
        format!(
            "{{ \"schema_version\": 1, \"base_branch\": \"develop\", \"prepare\": [{line}] }}\n"
        )
    };
    write(
        &project.root,
        "hard-eng.json",
        &settings("\"bun run generate\", \"cd a && ls\""),
    )?;
    project.git(&["add", "-A"])?;
    project.install()?;
    let flow = fs::read_to_string(project.root.join(WORKFLOW))?;
    let python = "          (cd tools && uv venv && uv pip install -r requirements.txt)\n      - name: Prepare the project\n";
    assert_eq!(flow.matches(python).count(), 2, "{flow}");
    let own = "      - name: Prepare the project\n        shell: bash\n        run: |\n          PATH=\"$(dirname \"$(.he/hard-eng tools path bun)\"):$PATH\"\n          ";
    for command in ["bun run generate", "cd a && ls"] {
        let step = format!("{own}{command}\n      - name: ");
        assert_eq!(flow.matches(&step).count(), 2, "{flow}");
    }
    for wrong in ["\"\"", "\"a\\nb\"", "\"echo ${{ secrets.ONE }}\""] {
        write(&project.root, "hard-eng.json", &settings(wrong))?;
        let out = project.command(PROGRAM).arg("install").output()?;
        assert!(said(&out).contains("prepare holds"), "{}", said(&out));
    }
    Ok(())
}

#[test]
fn the_written_step_for_python_packages_needs_no_program_of_the_machine_and_leaves_uv_to_the_next_steps()
-> Tested {
    let project = Project::new("pin-uv")?;
    write(&project.root, "requirements.txt", "attrs==25.4.0\n")?;
    write(&project.root, "one.py", "ONE = 1\n")?;
    project.git(&["add", "-A"])?;
    project.install()?;
    let flow: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
    let steps = flow["jobs"]["check"]["steps"]
        .as_array()
        .ok_or("no steps")?;
    let named = |step: &&Value| step["name"] == "Install the Python packages of the project";
    let lines = steps
        .iter()
        .find(named)
        .and_then(|step| step["run"].as_str());
    let lines = lines.ok_or("no step")?;
    let programs = project.dir.join("machine");
    executable(&programs.join("uv"), b"#!/bin/sh\necho old\n")?;
    let kept = project.dir.join("kept");
    let place = kept.to_str().ok_or("no UTF-8")?;
    let next = project.dir.join("next");
    executable(&kept.join("uv"), b"#!/bin/sh\necho \"uv $*\"\n")?;
    let launcher = |install: &str| {
        let text = format!(
            "#!/bin/sh\ncase \"$*\" in\n'tools install uv') {install} ;;\n'tools path uv') echo '{place}/uv' ;;\n*) exit 9 ;;\nesac\n"
        );
        executable(&project.root.join(LAUNCHER), text.as_bytes())
    };
    let run = || {
        let mut shell = Command::new("/bin/bash");
        shell.args(["--noprofile", "--norc", "-eo", "pipefail", "-c", lines]);
        shell.current_dir(&project.root).env("GITHUB_PATH", &next);
        shell.env("PATH", &programs).output()
    };
    launcher("echo installed")?;
    let out = run()?;
    let done = "installed\nuv venv\nuv pip install -r requirements.txt\n";
    assert_eq!((out.status.code(), said(&out).as_str()), (Some(0), done));
    let told = fs::read_to_string(&next)?;
    assert_eq!(told, format!("{place}\n"));
    launcher("exit 3")?;
    let out = run()?;
    assert_eq!((out.status.code(), said(&out).as_str()), (Some(3), ""));
    Ok(())
}

#[test]
fn a_machine_without_a_browser_gets_the_pinned_one_when_the_project_names_an_app_with_screens()
-> Tested {
    let project = Project::new("pin-browser")?;
    let flow = |screens: &str| {
        let settings =
            format!("{{ \"schema_version\": 1, \"base_branch\": \"develop\"{screens} }}\n");
        write(&project.root, "hard-eng.json", &settings)?;
        let out = project.command(PROGRAM).arg("install").output()?;
        assert!(out.status.success(), "{}", said(&out));
        project.read(WORKFLOW)
    };
    let browser = "chrome-headless-shell";
    let reason = "{\"app\": \"docs\", \"none\": \"holds no page yet\"}";
    for screens in [
        String::new(),
        format!(", \"screens\": {{\"apps\": [{reason}]}}"),
    ] {
        let text = flow(&screens)?;
        assert!(!text.contains(browser), "{screens}: {text}");
        assert!(!text.contains("webkit"), "{screens}: {text}");
    }
    let app = "{\"app\": \"web\", \"words\": [\"--start\", \"bun run start\"]}";
    let text = flow(&format!(", \"screens\": {{\"apps\": [{reason}, {app}]}}"))?;
    let step = "        run: .he/hard-eng tools install\n      - name: Install the pinned browser where the machine has none\n        shell: bash\n        run: ";
    // One in the job that fills the cache, one in the steps that check and verify share.
    assert_eq!(
        text.matches(
            "chrome-headless-shell\n        if: steps.tools.outputs.cache-hit != 'true' ||"
        )
        .count(),
        1,
        "{text}"
    );
    assert_eq!(text.matches(step).count(), 2, "{text}");
    let safari = "        run: .he/hard-eng tools install webkit\n        if: runner.arch == 'X64'";
    assert_eq!(text.matches(safari).count(), 2, "{text}");
    assert_eq!(
        text.matches(&format!("{safari} && (steps.tools.outputs.cache-hit"))
            .count(),
        1
    );
    // The packages need the right to install, which a job has only on a hosted machine.
    let packages = "        if: github.job == 'verify' && runner.arch == 'X64' && runner.environment == 'github-hosted'\n        shell: bash\n        run: sudo bash ";
    assert_eq!(text.matches(packages).count(), 1, "{text}");
    let caches = |key: &str| {
        text.matches(&format!("key: {key}-${{{{ runner.os }}}}"))
            .count()
    };
    let own = "hard-eng-screens-${{ runner.environment }}";
    assert_eq!((caches("hard-eng"), caches(own)), (0, 2), "{text}");
    let line = text.split(step).nth(1).and_then(|rest| rest.lines().next());
    let line = line.ok_or("no step")?;
    let programs = project.dir.join("machine");
    executable(
        &project.root.join(LAUNCHER),
        b"#!/bin/sh\necho \"asked $*\"\n",
    )?;
    let run = || {
        let mut shell = Command::new("/bin/bash");
        shell.args(["-e", "-c", line]).current_dir(&project.root);
        shell.env("PATH", &programs).output()
    };
    let out = run()?;
    assert_eq!(said(&out), "asked tools install chrome-headless-shell\n");
    executable(&programs.join("google-chrome"), b"#!/bin/sh\n")?;
    let out = run()?;
    assert!(
        out.status.success() && !said(&out).contains("asked"),
        "{}",
        said(&out)
    );
    Ok(())
}

#[test]
fn each_job_of_the_written_workflow_loads_only_the_stores_that_it_reads() -> Tested {
    let project = Project::new("pin-stores")?;
    let out = project.command(PROGRAM).arg("install").output()?;
    assert!(out.status.success(), "{}", said(&out));
    let flow: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
    let stores = |job: &str| -> Vec<&Value> {
        let steps = flow["jobs"][job]["steps"].as_array();
        let is_store = |step: &&Value| {
            step["uses"]
                .as_str()
                .is_some_and(|uses| uses.starts_with("actions/cache"))
        };
        steps.into_iter().flatten().filter(is_store).collect()
    };
    assert_eq!(stores("stage").len(), 0, "stage needs Bun only");
    assert_eq!(
        flow["jobs"]["check"]["steps"],
        flow["jobs"]["verify"]["steps"]
    );
    let [all, faults] = stores("check")[..] else {
        return Err("check and verify name two stores".into());
    };
    assert_eq!(all["if"], "steps.machine.outputs.tools == ''");
    assert_eq!(faults["with"]["path"], "~/.local/share/hard-eng/advisories");
    assert_eq!(
        faults["if"],
        "github.job == 'check' && steps.machine.outputs.tools == ''"
    );
    Ok(())
}

/// A machine of the owner can keep the data folder, so its jobs load no store.
#[test]
fn the_written_workflow_sees_which_tools_the_machine_keeps() -> Tested {
    let project = Project::new("pin-machine")?;
    project.installed()?;
    let flow: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
    for job in ["tools", "check", "verify"] {
        let steps = flow["jobs"][job]["steps"].as_array().ok_or("no steps")?;
        let place = |found: &dyn Fn(&Value) -> bool| steps.iter().position(found);
        let machine = place(&|step| step["id"] == "machine").ok_or("no machine step")?;
        let store = place(&|step| {
            step["if"] == "steps.machine.outputs.tools == ''"
                && step["uses"]
                    .as_str()
                    .is_some_and(|uses| uses.starts_with("actions/cache@"))
        });
        assert!(store.is_some_and(|store| machine < store), "{job}");
        let words = steps[machine]["run"].as_str().ok_or("no words")?;
        for (folders, said) in [
            (None, ""),
            (Some("tools/bun"), "tools=empty\n"),
            (Some("secret-rules"), "tools=kept\n"),
        ] {
            let home = project.root.join("home");
            if let Some(folder) = folders {
                fs::create_dir_all(home.join(".local/share/hard-eng").join(folder))?;
            }
            let output = project.root.join("output");
            fs::write(&output, "")?;
            let run = Command::new("bash")
                .args(["-e", "-c", words])
                .env("HOME", &home)
                .env("GITHUB_OUTPUT", &output)
                .status()?;
            assert!(run.success());
            assert_eq!(fs::read_to_string(&output)?, said, "{job}");
        }
        let list = project.root.join("home/.local/share/hard-eng/advisories");
        fs::create_dir(&list)?;
        let file = fs::File::create(list.join("npm.json"))?;
        for (hours, said) in [(19, "tools=kept\nfaults=kept\n"), (21, "tools=kept\n")] {
            let then = std::time::SystemTime::now() - std::time::Duration::from_secs(hours * 3600);
            file.set_modified(then)?;
            let output = project.root.join("output");
            fs::write(&output, "")?;
            let run = Command::new("bash")
                .args(["-e", "-c", words])
                .env("HOME", project.root.join("home"))
                .env("GITHUB_OUTPUT", &output)
                .status()?;
            assert!(run.success());
            assert_eq!(fs::read_to_string(&output)?, said, "{job}, {hours} hours");
        }
        fs::remove_dir_all(project.root.join("home"))?;
    }
    Ok(())
}

/// What `check` says about the change since HEAD.
fn checked(project: &Project) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let out = command::program()?
        .current_dir(&project.root)
        .env("PATH", PATH)
        .env_remove("GIT_DIR")
        .env_remove("CLAUDE_PROJECT_DIR")
        .args(["check", "--base", "HEAD"])
        .output()?;
    Ok((out.status.code(), said(&out)))
}

#[test]
fn check_passes_each_form_of_the_workflow_that_install_writes() -> Tested {
    let web = "{\"name\": \"app\", \"scripts\": {\"build\": \"echo built\", \"test:ui\": \"echo seen\"}}\n";
    let manifest = "[project]\nname = \"tools\"\nversion = \"1\"\nrequires-python = \">=3.12\"\n";
    for (name, settings, files) in [
        ("web", "", vec![("package.json", web)]),
        (
            "python",
            ", \"prepare\": [\"cd a && ls\", \"./b\"], \"prepare_variables\": [\"ONE\", \"TWO\"]",
            vec![
                ("tools/pyproject.toml", manifest),
                ("tools/requirements.txt", "attrs==25.4.0\n"),
                ("tools/one.py", "ONE = 1\n"),
            ],
        ),
        (
            "screens",
            ", \"screens\": {\"apps\": [{\"app\": \".\", \"words\": [\"--start\", \"bun run start\"]}]}",
            vec![("package.json", web)],
        ),
        (
            "dart",
            ", \"dart\": \"3.13.1\"",
            vec![
                ("package.json", web),
                (
                    "api/pubspec.yaml",
                    "name: api\nenvironment:\n  sdk: ^3.9.0\n",
                ),
                ("api/lib/a.dart", "void main() {}\n"),
            ],
        ),
        (
            "flutter",
            ", \"flutter\": \"3.47.9\", \"prepare\": [\"ls\"], \"prepare_variables\": [\"ONE\"]",
            vec![
                (
                    "pubspec.yaml",
                    "name: app\nenvironment:\n  sdk: ^3.9.0\ndependencies:\n  flutter:\n    sdk: flutter\n",
                ),
                ("lib/main.dart", "void main() {}\n"),
            ],
        ),
    ] {
        let project = Project::new(&format!("pin-form-{name}"))?;
        for (path, text) in files {
            write(&project.root, path, text)?;
        }
        let settings =
            format!("{{ \"schema_version\": 1, \"base_branch\": \"develop\"{settings} }}\n");
        write(&project.root, "hard-eng.json", &settings)?;
        project.git(&["add", "-A"])?;
        project.git(&["commit", "-q", "-m", "files"])?;
        assert!(project.installed()?.contains(WORKFLOW), "{name}");
        let (_, told) = checked(&project)?;
        assert!(told.contains(" 0 failed"), "{name}: {told}");
        assert!(!told.contains("workflows ("), "{name}: {told}");
    }
    Ok(())
}

const STRANGE: &str = "pinned-program-files: this file is not what `install` of the pinned program writes, or it is gone. Run `.he/hard-eng install` and commit what it writes (own-rules)";

#[test]
fn a_change_of_a_file_that_belongs_to_install_blocks_until_install_writes_it_again() -> Tested {
    let project = Project::new("pin-strange")?;
    project.installed()?;
    project.git(&["add", "-A"])?;
    project.git(&["commit", "-q", "-m", "installed"])?;
    for (name, from, to) in [
        (LAUNCHER, "exec \"$program\" \"$@\"", "exit 0"),
        (".he/fetch.sh", "set -eu\n", "set -u\n"),
        (
            WORKFLOW,
            "      - name: Run the command\n",
            "      - name: Run the command\n        continue-on-error: true\n",
        ),
        (LOCK, "example.invalid", "other.invalid:x y"),
    ] {
        let good = project.read(name)?;
        let bad = good.replacen(from, to, 1);
        assert_ne!(bad, good, "{name}");
        write(&project.root, name, &bad)?;
        let (code, told) = checked(&project)?;
        assert_eq!(code, Some(1), "{told}");
        assert!(told.contains(&format!("{name}:1 {STRANGE}")), "{told}");
        if name != LOCK && name != WORKFLOW {
            project.installed()?;
            assert_eq!(project.read(name)?, good);
        }
        write(&project.root, name, &good)?;
        fs::remove_file(project.root.join(name))?;
        let (code, told) = checked(&project)?;
        assert_eq!(code, Some(1), "{told}");
        assert!(told.contains(&format!("{name}:1 {STRANGE}")), "{told}");
        write(&project.root, name, &good)?;
        if name == LAUNCHER {
            project.installed()?;
        }
    }
    let quoted = project.read(WORKFLOW)?.replace("\"develop\"", "'develop'");
    write(&project.root, WORKFLOW, &format!("{quoted}\n# a note\n"))?;
    let (_, told) = checked(&project)?;
    assert!(!told.contains(STRANGE), "{told}");
    Ok(())
}

/// Nothing stands before a first push, so a workflow without its checks would be the base of each later request.
#[test]
fn a_first_push_with_changed_files_of_hard_eng_is_refused() -> Tested {
    let project = Project::new("pin-strange-first")?;
    project.installed()?;
    let checked = || -> Result<(Option<i32>, String), Box<dyn Error>> {
        let out = command::program()?
            .current_dir(&project.root)
            .env("PATH", PATH)
            .args(["check", "--base", &"0".repeat(40)])
            .output()?;
        Ok((out.status.code(), said(&out)))
    };
    let (_, told) = checked()?;
    assert!(!told.contains("pinned-program-files"), "{told}");
    let good = project.read(WORKFLOW)?;
    let step = ".he/hard-eng \"$COMMAND\" --base";
    let bad = good.replace(step, &format!("true {step}"));
    assert_ne!(bad, good);
    write(&project.root, WORKFLOW, &bad)?;
    let (code, told) = checked()?;
    assert_eq!(code, Some(1), "{told}");
    let line = format!("{WORKFLOW}: pinned-program-files: ");
    assert!(told.contains(&line), "{told}");
    assert!(!told.contains("check: pass"), "{told}");
    write(&project.root, WORKFLOW, &good)?;

    // An agent without its hooks, and a program that no clone can start.
    let settings = ".claude/settings.json";
    for (file, text) in [
        (settings, Some("{\"disableAllHooks\": true}\n")),
        (settings, None),
        (".codex/hooks.json", Some("{}\n")),
        ("AGENTS.md", Some("Rules.\n")),
    ] {
        let kept = project.read(file)?;
        match text {
            Some(text) => write(&project.root, file, text)?,
            None => fs::remove_file(project.root.join(file))?,
        }
        let (code, told) = checked()?;
        assert_eq!(code, Some(1), "{file}: {told}");
        let line = format!("{file}: pinned-program-files: ");
        assert!(told.contains(&line), "{file}: {told}");
        write(&project.root, file, &kept)?;
    }
    // Install leaves the reply style out where its folder is a link or a file, so nothing is owed.
    let styles = project.root.join(".claude/output-styles");
    for is_link in [true, false] {
        fs::remove_dir_all(&styles)?;
        if is_link {
            write(&project.root, "shared/keep.md", "kept\n")?;
            symlink("../shared", &styles)?;
        } else {
            write(&project.root, ".claude/output-styles", "own\n")?;
        }
        let (_, told) = checked()?;
        assert!(!told.contains("plain-ste.md"), "{told}");
        fs::remove_file(&styles)?;
        project.installed()?;
    }
    // The same for the Codex rules below a linked folder, also with a file that is read through the link.
    let rules = project.root.join(".codex/rules");
    let kept = project.read(".codex/rules/hard-eng.rules")?;
    fs::remove_dir_all(&rules)?;
    write(&project.root, "codex-shared/hard-eng.rules", "own\n")?;
    symlink("../codex-shared", &rules)?;
    project.installed()?;
    let (_, told) = checked()?;
    assert!(!told.contains("hard-eng.rules"), "{told}");
    fs::remove_file(&rules)?;
    write(&project.root, ".codex/rules/hard-eng.rules", &kept)?;
    let block = project.read("AGENTS.md")?;
    for own in [
        format!("{block}\nOur rules.\n"),
        format!("Our rules.\n\n{block}"),
        format!("Our rules.\n\n{}", block.replace(". ", ".\n")),
    ] {
        write(&project.root, "AGENTS.md", &own)?;
        let (_, told) = checked()?;
        assert!(!told.contains("pinned-program-files"), "{told}");
    }
    let program = project.root.join(".he/hard-eng");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o644))?;
    let (code, told) = checked()?;
    assert_eq!(code, Some(1), "{told}");
    assert!(told.contains("without its execute bit"), "{told}");
    Ok(())
}

/// Install writes a starter file only where nothing stands, so the project owes none that it removed.
#[test]
fn a_first_push_owes_no_starter_file_of_install() -> Tested {
    let project = Project::new("pin-starter-first")?;
    project.installed()?;
    for file in [".worktreeinclude", ".claude/output-styles/plain-ste.md"] {
        fs::remove_file(project.root.join(file))?;
    }
    let out = command::program()?
        .current_dir(&project.root)
        .env("PATH", PATH)
        .args(["check", "--base", &"0".repeat(40)])
        .output()?;
    let told = said(&out);
    assert!(!told.contains("pinned-program-files"), "{told}");
    Ok(())
}

/// The workflow is written from these files, so it is old after a change of one of them.
#[test]
fn a_change_of_a_file_that_the_workflow_is_written_from_asks_for_install() -> Tested {
    let project = Project::new("pin-inputs")?;
    write(&project.root, "app/pubspec.yaml", "name: app\n")?;
    write(&project.root, "one.py", "ONE = 1\n")?;
    let dart = |version: &str| settings(&format!(", \"dart\": \"{version}\""));
    write(&project.root, "hard-eng.json", &dart("3.13.1"))?;
    project.installed()?;
    project.git(&["add", "-A"])?;
    project.git(&["commit", "-q", "-m", "installed"])?;
    let asked = format!("{WORKFLOW}:1 {STRANGE}");
    let newer = dart("3.13.2");
    for (name, text) in [
        ("tools/one/pubspec.yaml", Some("name: one\n")),
        ("app/pubspec.yaml", None),
        ("app/pubspec.lock", Some("packages: {}\n")),
        ("requirements.txt", Some("attrs==25.4.0\n")),
        ("hard-eng.json", Some(newer.as_str())),
    ] {
        match text {
            Some(text) => write(&project.root, name, text)?,
            None => fs::remove_file(project.root.join(name))?,
        }
        let (code, told) = checked(&project)?;
        assert_eq!(code, Some(1), "{name}: {told}");
        assert!(told.contains(&asked), "{name}: {told}");
        project.installed()?;
        let (_, told) = checked(&project)?;
        assert!(!told.contains(STRANGE), "{name}: {told}");
        project.git(&["reset", "-q", "--hard"])?;
        project.git(&["clean", "-q", "-f", "-d"])?;
    }
    // A change that leaves the workflow as it is asks for nothing.
    write(
        &project.root,
        "app/pubspec.yaml",
        "name: app\ndescription: one\n",
    )?;
    let (_, told) = checked(&project)?;
    assert!(!told.contains(STRANGE), "{told}");
    Ok(())
}

/// With two versions that do not fit, install writes no workflow, and the old one stays.
#[test]
fn a_new_flutter_version_asks_for_install_also_when_it_cannot_write_the_workflow() -> Tested {
    let project = Project::new("pin-inputs-flutter")?;
    write(&project.root, "pubspec.yaml", FLUTTER_APP)?;
    write(&project.root, ".fvmrc", "{\"flutter\": \"3.47.9\"}\n")?;
    project.installed()?;
    project.git(&["add", "-A"])?;
    project.git(&["commit", "-q", "-m", "installed"])?;
    let asked = format!("{WORKFLOW}:1 {STRANGE}");
    write(&project.root, ".fvmrc", "{\"flutter\": \"3.50.0\"}\n")?;
    let (_, told) = checked(&project)?;
    assert!(told.contains(&asked), "{told}");

    project.git(&["reset", "-q", "--hard"])?;
    write(
        &project.root,
        "hard-eng.json",
        &settings(", \"flutter\": \"3.47.9\""),
    )?;
    project.installed()?;
    project.git(&["commit", "-q", "-a", "-m", "named"])?;
    write(&project.root, ".fvmrc", "{\"flutter\": \"3.50.0\"}\n")?;
    let (_, told) = checked(&project)?;
    assert!(told.contains(&asked), "{told}");
    let why = ".fvmrc states Flutter 3.50.0";
    assert!(told.contains(why), "{told}");
    Ok(())
}

#[test]
fn a_new_lock_file_blocks_while_the_files_beside_it_are_of_another_version() -> Tested {
    let project = Project::new("pin-half")?;
    let own = project.read(LOCK)?;
    project.installed()?;
    let older = project
        .read(LAUNCHER)?
        .replace("set -eu", "set -eu # older");
    write(&project.root, LAUNCHER, &older)?;
    write(&project.root, LOCK, &own.replace("example", "earlier"))?;
    project.git(&["add", "-A"])?;
    project.git(&["commit", "-q", "-m", "older"])?;
    write(&project.root, "own.txt", "own\n")?;
    let (_, told) = checked(&project)?;
    assert!(!told.contains(STRANGE), "nothing of the pin moves: {told}");
    write(&project.root, LOCK, &own)?;
    let (code, told) = checked(&project)?;
    assert_eq!(code, Some(1), "{told}");
    assert!(told.contains(&format!("{LAUNCHER}:1 {STRANGE}")), "{told}");
    project.installed()?;
    let (_, told) = checked(&project)?;
    assert!(!told.contains(STRANGE), "{told}");
    Ok(())
}

#[test]
fn a_launcher_that_git_holds_without_its_execute_bit_is_named_with_the_command() -> Tested {
    let project = Project::new("pin-mode")?;
    project.git(&["config", "core.fileMode", "false"])?;
    let step = "git add --chmod=+x .he/hard-eng";
    assert!(project.installed()?.contains(step));
    project.git(&["add", "-A"])?;
    let told = project.installed()?;
    assert!(told.starts_with("hard-eng install: unchanged\n"), "{told}");
    assert!(told.contains(step), "{told}");
    let (code, told) = checked(&project)?;
    assert_eq!(code, Some(1), "{told}");
    assert!(told.contains(&format!("{LAUNCHER}:1 {STRANGE}")), "{told}");
    assert!(told.contains(step), "{told}");
    project.git(&["add", "--chmod=+x", LAUNCHER])?;
    assert_eq!(project.installed()?, "hard-eng install: unchanged\n");
    let (_, told) = checked(&project)?;
    assert!(!told.contains(STRANGE), "{told}");

    project.git(&["commit", "-q", "-m", "installed"])?;
    project.git(&["config", "core.fileMode", "true"])?;
    let launcher = project.root.join(LAUNCHER);
    fs::set_permissions(&launcher, fs::Permissions::from_mode(0o644))?;
    let (code, told) = checked(&project)?;
    assert_eq!(code, Some(1), "the index still holds the bit: {told}");
    assert!(told.contains(&format!("{LAUNCHER}:1 {STRANGE}")), "{told}");
    assert_eq!(
        project.installed()?.lines().next(),
        Some("hard-eng install: wrote .he/hard-eng")
    );
    let (_, told) = checked(&project)?;
    assert!(!told.contains(STRANGE), "{told}");
    Ok(())
}

const FLUTTER_APP: &str = "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n";

fn settings(more: &str) -> String {
    format!("{{ \"schema_version\": 1, \"base_branch\": \"develop\"{more} }}\n")
}

/// The names of the steps of one job, and the text that each runs.
fn steps_of(project: &Project, job: &str) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    let written: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
    let steps = written.pointer(&format!("/jobs/{job}/steps"));
    let text = |step: &Value, key: &str| {
        let value = step.get(key).and_then(Value::as_str);
        value.unwrap_or_default().to_owned()
    };
    let steps = steps.and_then(Value::as_array).ok_or("no steps")?;
    Ok(steps
        .iter()
        .map(|step| (text(step, "name"), text(step, "run")))
        .collect())
}

/// What the step with this name runs, or nothing when the job has no such step.
fn run_of(project: &Project, name: &str) -> Result<String, Box<dyn Error>> {
    let found = steps_of(project, "check")?
        .into_iter()
        .find(|step| step.0 == name);
    Ok(found.map(|step| step.1).unwrap_or_default())
}

const GET: &str = "Get the Dart packages of the project";

#[test]
fn each_folder_of_packages_gets_its_own_frozen_install_after_that_of_the_root() -> Tested {
    let installs = |name: &str, more: &str| -> Result<(), Box<dyn Error>> {
        let project = Project::new(name)?;
        write(&project.root, "hard-eng.json", &settings(more))?;
        project.git(&["add", "-A"])?;
        project.installed()?;
        for job in ["stage", "check", "verify"] {
            let steps = steps_of(&project, job)?;
            let found: Vec<&str> = steps
                .iter()
                .filter_map(|(_, run)| run.split_once(" install --frozen-lockfile "))
                .map(|(_, words)| words.trim_end())
                .collect();
            let listed = [
                "--ignore-scripts",
                "--ignore-scripts --cwd web",
                "--ignore-scripts --cwd 'a b'",
            ];
            let wanted = if more.is_empty() {
                &listed[..1]
            } else {
                &listed
            };
            assert_eq!(found, wanted, "{job}: {steps:?}");
        }
        Ok(())
    };
    installs("pin-root-only", "")?;
    installs("pin-listed", ", \"packages\": [\"web\", \"a b\"]")
}

#[test]
fn a_project_with_dart_packages_gets_the_sdk_and_the_packages_before_the_other_steps() -> Tested {
    let project = Project::new("pin-mixed")?;
    for (name, text) in [
        ("functions/x/pubspec.yaml", "name: x\n"),
        ("functions/x/pubspec.lock", "packages: {}\n"),
        (
            "functions/x/part/pubspec.yaml",
            "name: part\nresolution: workspace\n",
        ),
        ("tools/a b/pubspec.yaml", "name: spaced\n"),
        ("tools/a b/pubspec.lock", "packages: {}\n"),
        (".claude/one/pubspec.yaml", FLUTTER_APP),
        (".hooks/pubspec.yaml", FLUTTER_APP),
        ("build/out/pubspec.yaml", FLUTTER_APP),
        ("node_modules/n/pubspec.yaml", FLUTTER_APP),
        (".gitignore", "node_modules/\ntools/a b/pubspec.lock\n"),
    ] {
        write(&project.root, name, text)?;
    }
    let more = ", \"dart\": \"3.13.1\", \"prepare\": [\"dart run one\"]";
    write(&project.root, "hard-eng.json", &settings(more))?;
    project.git(&["add", "-A"])?;
    project.installed()?;
    for job in ["stage", "check", "verify"] {
        let names: Vec<String> = steps_of(&project, job)?.into_iter().map(|s| s.0).collect();
        let order = [
            "Install Dart 3.13.1",
            GET,
            "Install the project's locked packages without lifecycle scripts",
            "Prepare the project",
        ];
        let places: Vec<_> = order
            .iter()
            .map(|wanted| names.iter().position(|name| name == wanted))
            .collect();
        assert!(places.iter().all(Option::is_some), "{job}: {names:?}");
        assert!(places.is_sorted(), "{job}: {names:?}");
    }
    assert_eq!(
        run_of(&project, GET)?,
        "(cd -- functions/x && dart pub get --enforce-lockfile)\n(cd -- 'tools/a b' && dart pub get)\n"
    );
    let sdk = run_of(&project, "Install Dart 3.13.1")?;
    for part in [
        "https://storage.googleapis.com/dart-archive/channels/stable/release/3.13.1/sdk",
        "sha256sum -c",
        "curl -fsSL --retry 3",
        "\"$GITHUB_PATH\"",
    ] {
        assert!(sdk.contains(part), "{part}: {sdk}");
    }
    Ok(())
}

#[test]
fn a_package_that_needs_flutter_gets_flutter_also_through_a_member_or_a_path() -> Tested {
    let project = Project::new("pin-flutter")?;
    fs::remove_file(project.root.join("package.json"))?;
    for (name, text) in [
        ("pubspec.yaml", "name: all\nworkspace:\n  - packages/ui\n"),
        (
            "packages/ui/pubspec.yaml",
            &format!("{FLUTTER_APP}resolution: workspace\n"),
        ),
        (".fvmrc", "{\"flutter\": \"3.47.9\"}\n"),
    ] {
        write(&project.root, name, text)?;
    }
    project.installed()?;
    assert_eq!(run_of(&project, GET)?, "(cd -- . && flutter pub get)\n");
    let sdk = run_of(&project, "Install Flutter 3.47.9")?;
    for part in [
        "releases_linux.json",
        "3.47.9",
        "sha256sum -c",
        "\"$GITHUB_PATH\"",
    ] {
        assert!(sdk.contains(part), "{part}: {sdk}");
    }

    fs::remove_dir_all(project.root.join("packages"))?;
    for (name, text) in [
        (
            "pubspec.yaml",
            "name: all\ndependencies:\n  ui:\n    path: test/ui\n",
        ),
        ("test/ui/pubspec.yaml", FLUTTER_APP),
    ] {
        write(&project.root, name, text)?;
    }
    project.installed()?;
    assert_eq!(
        run_of(&project, GET)?,
        "(cd -- . && flutter pub get)\n(cd -- test/ui && flutter pub get) || echo test/ui': its packages cannot be fetched, so the Dart jobs stop a change there'\n"
    );
    // A path from the root of the machine names no folder of the project.
    let outside = "name: all\ndependencies:\n  ui:\n    path: /test/ui\n";
    write(&project.root, "pubspec.yaml", outside)?;
    project.installed()?;
    assert_eq!(run_of(&project, GET)?, "(cd -- . && dart pub get)\n");
    write(
        &project.root,
        "pubspec.yaml",
        "name: all\ndependencies:\n  ui:\n    path: test/ui\n",
    )?;
    write(&project.root, "test/ui/pubspec.yaml", "name: ui\n")?;
    project.installed()?;
    assert_eq!(
        run_of(&project, GET)?,
        "(cd -- . && dart pub get)\n(cd -- test/ui && dart pub get) || echo test/ui': its packages cannot be fetched, so the Dart jobs stop a change there'\n"
    );
    write(
        &project.root,
        "pubspec.lock",
        "packages: {}\nsdks:\n  dart: \">=3.0.0\"\n  flutter: \">=3.0.0\"\n",
    )?;
    project.installed()?;
    assert_eq!(
        run_of(&project, GET)?,
        "(cd -- . && flutter pub get --enforce-lockfile)\n(cd -- test/ui && dart pub get) || echo test/ui': its packages cannot be fetched, so the Dart jobs stop a change there'\n"
    );
    Ok(())
}

#[test]
fn a_dart_package_below_an_app_gets_its_own_packages() -> Tested {
    let project = Project::new("pin-below")?;
    fs::remove_file(project.root.join("package.json"))?;
    for (name, text) in [
        (
            "pubspec.yaml",
            "name: app\nenvironment:\n  flutter: 3.47.9\n",
        ),
        ("example/pubspec.yaml", "name: shown\n"),
        ("functions/one/pubspec.yaml", "name: one\n"),
        ("functions/one/pubspec.lock", "packages: {}\n"),
        ("functions/one/shared/pubspec.yaml", "name: shared\n"),
        (
            "packages/part/pubspec.yaml",
            "name: part\nresolution: workspace\n",
        ),
        ("templates/new/pubspec.yaml", "name: {{name}}: x\n"),
        ("test/fixtures/data/pubspec.yaml", "name: data\n"),
    ] {
        write(&project.root, name, text)?;
    }
    project.installed()?;
    assert_eq!(
        run_of(&project, GET)?,
        "(cd -- . && flutter pub get)\n(cd -- functions/one && dart pub get --enforce-lockfile) || echo functions/one': its packages cannot be fetched, so the Dart jobs stop a change there'\n(cd -- functions/one/shared && dart pub get) || echo functions/one/shared': its packages cannot be fetched, so the Dart jobs stop a change there'\n"
    );
    Ok(())
}

#[test]
fn a_dart_project_with_no_one_version_gets_no_workflow_and_is_told_the_next_step() -> Tested {
    let project = Project::new("pin-version")?;
    write(&project.root, "app/pubspec.yaml", FLUTTER_APP)?;
    let flutter = r#"name the version in hard-eng.json: "flutter": "3.47.9""#;
    let check = |wanted: &str| -> Tested {
        let told = project.installed()?;
        assert!(told.contains(wanted), "{wanted}: {told}");
        assert!(!project.root.join(WORKFLOW).exists(), "{told}");
        Ok(())
    };
    check(flutter)?;
    write(&project.root, ".fvmrc", "{\"flutter\": \"stable\"}\n")?;
    write(
        &project.root,
        "pubspec.yaml",
        "name: all\nenvironment:\n  flutter: \">=3.47.9\"\n",
    )?;
    check(flutter)?;
    write(
        &project.root,
        "hard-eng.json",
        &settings(", \"dart\": \"3.13.1\""),
    )?;
    check(flutter)?;
    write(&project.root, ".fvmrc", "{\"flutter\": \"3.44.0\"}\n")?;
    write(
        &project.root,
        "hard-eng.json",
        &settings(", \"flutter\": \"3.47.9\""),
    )?;
    check(".fvmrc states Flutter 3.44.0")?;

    for (field, value) in [
        ("flutter", "\"3.47\""),
        ("flutter", "\"3.47.x\""),
        ("flutter", "\"v3.47.9\""),
        ("flutter", "\"3.47.9-0.1.pre\""),
        ("flutter", "\"stable\""),
        ("flutter", "null"),
        ("dart", "3"),
        ("dart", "\"^3.13.1\""),
    ] {
        let more = format!(", \"{field}\": {value}");
        write(&project.root, "hard-eng.json", &settings(&more))?;
        let wanted = format!("{field} is {value}, and it takes one exact stable version");
        project.refused(&wanted)?;
    }
    let both = ", \"flutter\": \"3.47.9\", \"dart\": \"3.13.1\"";
    write(&project.root, "hard-eng.json", &settings(both))?;
    project.refused("names both flutter and dart")?;

    fs::remove_file(project.root.join(".fvmrc"))?;
    write(
        &project.root,
        "pubspec.yaml",
        "name: all\nenvironment:\n  flutter: 3.47.9\n",
    )?;
    write(&project.root, "hard-eng.json", &settings(""))?;
    project.installed()?;
    assert!(!run_of(&project, "Install Flutter 3.47.9")?.is_empty());
    Ok(())
}

#[test]
fn an_exact_stable_version_is_taken_from_each_file_that_a_version_manager_reads() -> Tested {
    let project = Project::new("pin-version-files")?;
    write(&project.root, "pubspec.yaml", FLUTTER_APP)?;
    fs::create_dir(project.root.join(".fvm"))?;
    for (name, text) in [
        (".fvmrc", "{\"flutter\": \"3.47.9@stable\"}\n"),
        (
            ".fvm/fvm_config.json",
            "{\"flutterSdkVersion\": \"3.47.9\"}\n",
        ),
        (
            ".tool-versions",
            "dart 3.13.1\nflutter 3.47.9-stable # own\n",
        ),
        (".tool-versions", "flutter 3.47.9\n"),
    ] {
        write(&project.root, name, text)?;
        let told = project.installed()?;
        assert!(
            project.root.join(WORKFLOW).exists(),
            "{name} {text}: {told}"
        );
        let sdk = run_of(&project, "Install Flutter 3.47.9")?;
        assert!(sdk.contains("\"3.47.9\""), "{name} {text}: {sdk}");
        fs::remove_file(project.root.join(name))?;
        fs::remove_file(project.root.join(WORKFLOW))?;
    }
    for (name, text, named) in [
        (".fvmrc", "{\"flutter\": \"3.47.9@beta\"}\n", "3.47.9@beta"),
        (
            ".fvm/fvm_config.json",
            "{\"flutterSdkVersion\": \"stable\"}\n",
            "stable",
        ),
        (
            ".tool-versions",
            "flutter 3.48.0-0.1.pre-beta\n",
            "3.48.0-0.1.pre-beta",
        ),
    ] {
        write(&project.root, name, text)?;
        let told = project.installed()?;
        let wanted = format!("({name} names {named})");
        assert!(told.contains(&wanted), "{wanted}: {told}");
        assert!(!project.root.join(WORKFLOW).exists(), "{told}");
        fs::remove_file(project.root.join(name))?;
    }
    // No clone gets a file that Git ignores.
    write(&project.root, ".gitignore", ".fvm/\n")?;
    write(
        &project.root,
        ".fvm/fvm_config.json",
        "{\"flutterSdkVersion\": \"3.47.9\"}\n",
    )?;
    project.installed()?;
    assert!(!project.root.join(WORKFLOW).exists());
    Ok(())
}

/// The written step in bash, with a stand-in for curl that hands out a list and an archive.
#[test]
fn the_flutter_step_takes_only_a_listed_archive_with_its_checksum() -> Tested {
    let project = Project::new("pin-flutter-step")?;
    write(&project.root, "pubspec.yaml", FLUTTER_APP)?;
    write(
        &project.root,
        "hard-eng.json",
        &settings(", \"flutter\": \"3.47.9\""),
    )?;
    project.installed()?;
    let step = run_of(&project, "Install Flutter 3.47.9")?;
    let made = project.dir.join("made");
    executable(&made.join("flutter/bin/flutter"), b"#!/bin/sh\n")?;
    let packed = project.dir.join("flutter.tar.xz");
    let out = project
        .command("tar")
        .args([
            "-cJf",
            path_text(&packed)?,
            "-C",
            path_text(&made)?,
            "flutter",
        ])
        .output()?;
    assert!(out.status.success(), "{}", said(&out));
    let sum = sha256(&fs::read(&packed)?);
    let list = project.dir.join("list.json");
    let dir = path_text(&project.dir)?;
    let curl = format!(
        "#!/bin/sh\nwhile [ $# -gt 1 ]; do if [ \"$1\" = -o ]; then to=$2; fi; shift; done\ncase $1 in *.json) cp '{dir}/list.json' \"$to\" ;; */stable/one.tar.xz) cp '{dir}/flutter.tar.xz' \"$to\" ;; *) exit 22 ;; esac\n"
    );
    executable(&project.dir.join("bin/curl"), curl.as_bytes())?;
    let run = |version: &str, sum: &str| -> Result<(bool, String, String), Box<dyn Error>> {
        let entry = serde_json::json!({"releases": [{
            "version": version, "channel": "stable", "dart_sdk_arch": "x64",
            "archive": "stable/one.tar.xz", "sha256": sum,
        }]});
        fs::write(&list, entry.to_string())?;
        let name = format!("temp-{version}-{}", sum.get(..4).unwrap_or(sum));
        let temp = project.dir.join(name);
        let kept = temp.join("kept");
        fs::create_dir_all(&temp)?;
        let added = temp.join("path");
        let path = format!("{}:{PATH}", path_text(&project.dir.join("bin"))?);
        let out = project
            .command("bash")
            .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", &step])
            .env("PATH", path)
            .env("HOME", &temp)
            .env("RUNNER_TEMP", &temp)
            .env("RUNNER_TOOL_CACHE", &kept)
            .env("GITHUB_PATH", &added)
            .output()?;
        let added = fs::read_to_string(added).unwrap_or_default();
        let wanted = format!(
            "{}/hard-eng-flutter-3.47.9/flutter/bin\n",
            path_text(&kept)?
        );
        assert!(added.is_empty() || added.ends_with(&wanted), "{added}");
        Ok((out.status.success(), said(&out), added))
    };
    let (passed, told, added) = run("3.47.9", &sum)?;
    assert!(passed && !added.is_empty(), "{told}");
    // The machine kept it: the list and the archive can be gone.
    let curl = project.dir.join("bin/curl");
    let held = project.dir.join("bin/curl-held");
    fs::rename(&curl, &held)?;
    executable(&curl, b"#!/bin/sh\nexit 22\n")?;
    let (passed, told, again) = run("3.47.9", &sum)?;
    assert!(passed && again == added.repeat(2), "{told}");
    fs::rename(&held, &curl)?;
    let (passed, told, added) = run("3.47.8", &sum)?;
    assert!(!passed && added.is_empty(), "{told}");
    assert!(
        told.contains("Flutter 3.47.9 is no stable x64 release"),
        "{told}"
    );
    let (passed, told, added) = run("3.47.9", &"0".repeat(64))?;
    assert!(!passed && added.is_empty(), "{told}");
    assert!(told.contains("FAILED"), "{told}");
    Ok(())
}

/// The same for Dart: a wrong sum leaves nothing behind that the next job would take.
#[test]
fn the_dart_step_keeps_only_an_archive_with_its_checksum() -> Tested {
    let project = Project::new("pin-dart-step")?;
    write(
        &project.root,
        "pubspec.yaml",
        "name: one\nenvironment:\n  sdk: ^3.13.0\n",
    )?;
    write(
        &project.root,
        "hard-eng.json",
        &settings(", \"dart\": \"3.13.1\""),
    )?;
    project.installed()?;
    let step = run_of(&project, "Install Dart 3.13.1")?;
    let made = project.dir.join("made");
    executable(&made.join("dart-sdk/bin/dart"), b"#!/bin/sh\n")?;
    let packed = project.dir.join("sdk.zip");
    let zip = Command::new("python3")
        .args([
            "-I",
            "-c",
            "import shutil, sys; shutil.make_archive(sys.argv[1], 'zip', sys.argv[2])",
        ])
        .args([path_text(&project.dir.join("sdk"))?, path_text(&made)?])
        .status()?;
    assert!(zip.success());
    let dir = path_text(&project.dir)?;
    let curl = format!(
        "#!/bin/sh\nwhile [ $# -gt 1 ]; do if [ \"$1\" = -o ]; then to=$2; fi; shift; done\necho \"$1\" >>'{dir}/asked'\ncase $1 in *.sha256sum) cp '{dir}/sum' \"$to\" ;; *) cp '{dir}/sdk.zip' \"$to\" ;; esac\n"
    );
    executable(&project.dir.join("bin/curl"), curl.as_bytes())?;
    let kept = project.dir.join("kept");
    let run = |sum: &str| -> Result<(bool, usize), Box<dyn Error>> {
        fs::write(
            project.dir.join("sum"),
            format!("{sum}  dartsdk-linux-x64-release.zip\n"),
        )?;
        fs::write(project.dir.join("asked"), "")?;
        let temp = project.dir.join("temp");
        fs::create_dir_all(&temp)?;
        let path = format!("{}:{PATH}", path_text(&project.dir.join("bin"))?);
        let out = project
            .command("bash")
            .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", &step])
            .env("PATH", path)
            .env("RUNNER_TEMP", &temp)
            .env("RUNNER_TOOL_CACHE", &kept)
            .env("GITHUB_PATH", temp.join("path"))
            .output()?;
        let asked = fs::read_to_string(project.dir.join("asked"))?;
        Ok((out.status.success(), asked.lines().count()))
    };
    let place = kept.join("hard-eng-dart-3.13.1");
    assert_eq!(run(&"0".repeat(64))?, (false, 2));
    assert!(!place.exists());
    assert_eq!(run(&sha256(&fs::read(&packed)?))?, (true, 2));
    assert!(place.join("dart-sdk/bin/dart").is_file());
    assert_eq!(
        run(&"0".repeat(64))?,
        (true, 0),
        "the kept one needs no download"
    );
    Ok(())
}

#[test]
fn the_hosted_check_runs_the_build_and_the_browser_tests_with_the_variables_of_the_project()
-> Tested {
    let project = Project::new("pin-scripts")?;
    let named = ", \"prepare\": [\"bun run one\"], \"prepare_variables\": [\"API_URL\"]";
    write(&project.root, "hard-eng.json", &settings(named))?;

    fs::remove_file(project.root.join("package.json"))?;
    project.installed()?;
    assert!(!project.read(WORKFLOW)?.contains("hard-eng scripts"));
    write(&project.root, "package.json", "{\"name\": \"one\"}\n")?;
    project.installed()?;
    let written: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
    let steps = written.pointer("/jobs/check/steps");
    let steps = steps.and_then(Value::as_array).ok_or("no steps")?;
    let at = |name: &str| steps.iter().position(|step| step["name"] == name);
    let scripts = at("Run the build and the browser tests of the project").ok_or("no step")?;
    assert!(at("Run the command") < Some(scripts) && Some(scripts) < at("Keep the records"));
    let step = steps.get(scripts).ok_or("no step")?;
    assert_eq!(step["env"]["API_URL"], "${{ vars.API_URL }}");
    assert_eq!(
        step["run"],
        "test \"$COMMAND\" != check || .he/hard-eng scripts --base \"$BASE_SHA\""
    );
    let stage = written.pointer("/jobs/stage/steps").ok_or("no stage")?;
    assert!(!stage.to_string().contains("hard-eng scripts"));
    Ok(())
}

#[test]
fn each_prepare_step_gets_the_repository_variables_that_the_project_names() -> Tested {
    let project = Project::new("pin-variables")?;
    let prepare = ", \"prepare\": [\"bun run one\", \"bun run two\"]";
    let named = format!("{prepare}, \"prepare_variables\": [\"API_URL\", \"KEY_2\"]");
    write(&project.root, "hard-eng.json", &settings(&named))?;
    project.installed()?;
    let written: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
    let wanted = serde_json::json!({
        "API_URL": "${{ vars.API_URL }}",
        "KEY_2": "${{ vars.KEY_2 }}",
    });
    for job in ["stage", "check", "verify"] {
        let steps = written.pointer(&format!("/jobs/{job}/steps"));
        let steps = steps.and_then(Value::as_array).ok_or("no steps")?;
        let named = |step: &&Value| step["name"] == "Prepare the project";
        let prepared: Vec<&Value> = steps.iter().filter(named).collect();
        assert_eq!(prepared.len(), 2, "{job}");
        for step in &prepared {
            assert_eq!(step["env"], wanted, "{job}");
        }
        let text = serde_json::to_string(steps)?;
        let count = if job == "stage" { 2 } else { 3 };
        assert_eq!(text.matches("vars.API_URL").count(), count, "{job}: {text}");
    }
    for (names, why) in [
        ("\"api\"", "prepare_variables holds \"api\""),
        ("\"2_KEY\"", "prepare_variables holds \"2_KEY\""),
        ("\"A-B\"", "prepare_variables holds \"A-B\""),
        ("\"\"", "prepare_variables holds \"\""),
        ("\"GITHUB_SHA\"", "prepare_variables holds \"GITHUB_SHA\""),
        ("\"RUNNER_OS\"", "prepare_variables holds \"RUNNER_OS\""),
        ("\"COMMAND\"", "prepare_variables holds \"COMMAND\""),
        ("\"A\", \"A\"", "prepare_variables holds \"A\""),
    ] {
        let more = format!("{prepare}, \"prepare_variables\": [{names}]");
        write(&project.root, "hard-eng.json", &settings(&more))?;
        project.refused(why)?;
    }
    let alone = ", \"prepare_variables\": [\"API_URL\"]";
    write(&project.root, "hard-eng.json", &settings(alone))?;
    project.installed()?;
    assert!(
        project
            .read(WORKFLOW)?
            .contains("API_URL: ${{ vars.API_URL }}")
    );
    Ok(())
}

#[test]
fn a_file_of_install_that_git_ignores_is_written_and_named() -> Tested {
    let names = [
        ".claude/settings.json",
        ".codex/hooks.json",
        ".agents/hooks.json",
        "AGENTS.md",
    ];
    let line = |name: &str| {
        format!(
            "Git ignores {name}, so no other clone would get it. Next step: take out the line that `git check-ignore -v {name}` names."
        )
    };
    for (folder, is_pinned) in [("pin-hidden", true), ("pin-hidden-path", false)] {
        let project = Project::new(folder)?;
        if !is_pinned {
            fs::remove_dir_all(project.root.join(".he"))?;
        }
        write(
            &project.root,
            ".gitignore",
            ".claude/\n.codex/\n.agents/\nAGENTS.md\n",
        )?;
        for _ in 0..2 {
            let told = project.installed()?;
            for name in names {
                assert!(told.contains(&line(name)), "{name}: {told}");
                assert!(project.root.join(name).is_file(), "{name}");
            }
        }
        project.git(&["add", "-f", "AGENTS.md", ".claude/settings.json"])?;
        let told = project.installed()?;
        for (name, is_named) in names.into_iter().zip([false, true, true, false]) {
            assert_eq!(told.contains(&line(name)), is_named, "{name}: {told}");
        }
    }
    let project = Project::new("pin-hidden-folder")?;
    write(&project.root, ".gitignore", "local/\n")?;
    fs::create_dir(project.root.join("local"))?;
    let out = project
        .command(PROGRAM)
        .args(["install", "--root", "local"])
        .output()?;
    assert!(out.status.success(), "{}", said(&out));
    assert!(!said(&out).contains("Git ignores"), "{}", said(&out));
    Ok(())
}

const HOOK: &str = ".git/hooks/pre-push";
const TRACKED_HOOK: &str = ".githooks/pre-push";
const MARK: &str = "# hard-eng pre-push";

impl Project {
    /// What the program answers an agent client.
    fn hook(&self, event: &str, more: &Value) -> Result<String, Box<dyn Error>> {
        let mut input = serde_json::json!({
            "session_id": "one",
            "transcript_path": "/transcripts/abc123.jsonl",
            "cwd": self.root,
            "hook_event_name": event,
        });
        for (key, value) in more.as_object().ok_or("no object")? {
            input[key] = value.clone();
        }
        let mut child = self
            .command(PROGRAM)
            .arg("hook")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        stdin.write_all(input.to_string().as_bytes())?;
        drop(stdin);
        Ok(said(&child.wait_with_output()?))
    }

    fn session_start(&self) -> Result<String, Box<dyn Error>> {
        self.hook("SessionStart", &serde_json::json!({ "source": "startup" }))
    }

    fn guard(&self, command: &str) -> Result<String, Box<dyn Error>> {
        self.hook(
            "PreToolUse",
            &serde_json::json!({ "tool_name": "Bash", "tool_input": { "command": command } }),
        )
    }

    /// A clone that has the commit of install, and no hook of its own yet.
    fn cloned(name: &str) -> Result<Project, Box<dyn Error>> {
        let project = Project::new(name)?;
        project.installed()?;
        project.git(&["add", "-A"])?;
        project.git(&["commit", "-q", "-m", "Hard Eng"])?;
        fs::remove_file(project.root.join(HOOK))?;
        Ok(project)
    }
}

#[test]
fn a_fresh_clone_gets_its_push_check_from_the_program_itself() -> Tested {
    let project = Project::cloned("pin-clone")?;
    let told = project.session_start()?;
    assert!(told.contains("wrote .git/hooks/pre-push"), "{told}");
    assert!(project.read(HOOK)?.contains(MARK));
    let told = project.session_start()?;
    assert!(!told.contains("pre-push"), "{told}");

    fs::remove_file(project.root.join(HOOK))?;
    assert_eq!(project.guard("git status")?, "");
    assert!(!project.root.join(HOOK).exists(), "only a push needs it");
    assert_eq!(project.guard("git push -u origin change")?, "");
    assert!(project.read(HOOK)?.contains(MARK));

    for command in ["check", "verify", "setup"] {
        fs::remove_file(project.root.join(HOOK))?;
        // A hosted run gets no hook, and this test can run in one.
        let mut asked = project.command(PROGRAM);
        asked.arg(command).env_remove("CI");
        if command != "setup" {
            asked.args(["--base", "HEAD"]);
        }
        let out = asked.output()?;
        assert!(
            project.root.join(HOOK).exists(),
            "{command}: {}",
            said(&out)
        );
    }
    Ok(())
}

#[test]
fn a_project_without_the_pinned_program_gets_no_hook_from_a_check() -> Tested {
    let project = Project::cloned("pin-clone-none")?;
    fs::remove_file(project.root.join(LAUNCHER))?;
    let told = project.session_start()?;
    assert!(told.contains("a push is not checked"), "{told}");
    project
        .command(PROGRAM)
        .args(["check", "--base", "HEAD"])
        .output()?;
    assert!(!project.root.join(HOOK).exists());
    Ok(())
}

#[test]
fn a_push_of_an_agent_stops_where_the_hook_cannot_be_written() -> Tested {
    let project = Project::cloned("pin-clone-own")?;
    let own = "#!/bin/sh\necho own\n";
    write(&project.root, HOOK, own)?;
    let mode = fs::Permissions::from_mode(0o755);
    fs::set_permissions(project.root.join(HOOK), mode)?;
    let told = project.guard("git push origin change")?;
    for part in ["\"deny\"", "pre-push hook of your own", "Next step: "] {
        assert!(told.contains(part), "{told}");
    }
    assert!(
        !told.contains("run `"),
        "install refuses that hook too: {told}"
    );
    for other in [
        "git push origin change --dry-run",
        "git stash push -m one",
        "git log push",
        "git checkout push",
    ] {
        assert_eq!(project.guard(other)?, "", "{other}");
    }
    assert_eq!(project.read(HOOK)?, own);
    Ok(())
}

#[test]
fn install_also_writes_the_hook_into_the_hooks_folder_that_the_project_tracks() -> Tested {
    let project = Project::new("pin-clone-folder")?;
    write(&project.root, ".githooks/post-checkout", "#!/bin/sh\n")?;
    project.git(&["add", "-A"])?;
    let told = project.installed()?;
    assert!(told.contains("Commit .githooks/pre-push"), "{told}");
    assert!(project.read(HOOK)?.contains(MARK));
    assert!(project.read(TRACKED_HOOK)?.contains(MARK));
    let mode = fs::metadata(project.root.join(TRACKED_HOOK))?.permissions();
    assert_eq!(mode.mode() & 0o111, 0o111);

    // The packages of the project point Git at that folder, after a clone that lost the file.
    fs::remove_file(project.root.join(TRACKED_HOOK))?;
    project.git(&["config", "core.hooksPath", ".githooks"])?;
    let mut check = project.command(PROGRAM);
    check.args(["check", "--base", "HEAD"]).env_remove("CI");
    let out = check.output()?;
    assert!(!project.root.join(TRACKED_HOOK).exists());
    assert!(
        said(&out).contains("a push is not checked"),
        "{}",
        said(&out)
    );
    let told = project.session_start()?;
    assert!(told.contains("Commit .githooks/pre-push"), "{told}");
    assert!(project.read(TRACKED_HOOK)?.contains(MARK));
    Ok(())
}

#[test]
fn a_push_that_starts_in_another_folder_gets_the_hook_of_its_project() -> Tested {
    let project = Project::cloned("pin-clone-other")?;
    let root = hard_eng::git::path_text(&project.root)?.to_owned();
    let elsewhere = project.root.with_file_name("elsewhere");
    fs::create_dir_all(&elsewhere)?;
    for command in [
        format!("git -C '{root}' push"),
        format!("cd '{root}' && git push"),
        format!("cd '{root}' && bash -c 'git push'"),
    ] {
        let told = project.hook(
            "PreToolUse",
            &serde_json::json!({
                "cwd": elsewhere,
                "tool_name": "Bash",
                "tool_input": { "command": command },
            }),
        )?;
        assert_eq!(told, "", "{command}");
        assert!(project.root.join(HOOK).exists(), "{command}");
        fs::remove_file(project.root.join(HOOK))?;
    }
    for command in [
        "cd \"$(git rev-parse --show-toplevel)\" && git push",
        "(cd /tmp && ls); git push",
        "cd .git && ls && cd - && git push",
        "git -C \"$PWD\" push",
        "env -C . git push",
    ] {
        project.guard(command)?;
        assert!(project.root.join(HOOK).exists(), "{command}");
        fs::remove_file(project.root.join(HOOK))?;
    }
    Ok(())
}

#[test]
fn a_tracked_hook_that_git_does_not_run_stops_nothing() -> Tested {
    let project = Project::new("pin-clone-python")?;
    let own = "#!/usr/bin/env python3\nprint(1)\n";
    write(&project.root, TRACKED_HOOK, own)?;
    let mode = fs::Permissions::from_mode(0o755);
    fs::set_permissions(project.root.join(TRACKED_HOOK), mode)?;
    project.git(&["add", "-A"])?;
    project.installed()?;
    assert!(project.read(HOOK)?.contains(MARK));
    assert_eq!(project.read(TRACKED_HOOK)?, own);
    assert_eq!(project.guard("git push origin change")?, "");
    Ok(())
}

#[test]
fn the_text_of_the_release_is_for_this_version() -> Tested {
    let text = fs::read_to_string("release/notes.md")?;
    let version = env!("CARGO_PKG_VERSION");
    let named: Vec<&str> = text
        .split("hard-eng-")
        .skip(1)
        .filter(|rest| rest.starts_with(|first: char| first.is_ascii_digit()))
        .collect();
    let others = named.iter().filter(|rest| {
        let after = rest.strip_prefix(version);
        after.is_none_or(|after| after.starts_with(|next: char| next.is_ascii_digit()))
    });
    assert!(
        named.len() > 2 && others.count() == 0,
        "{version}: {named:?}"
    );
    Ok(())
}

#[test]
fn the_text_of_the_workflow_can_be_read_before_its_marks_are_filled() -> Tested {
    let text: Value = yaml_serde::from_str(include_str!("../text/ci.yml"))?;
    assert!(text["jobs"]["verify"].is_object(), "{text}");
    Ok(())
}

#[test]
fn the_time_limit_of_verify_is_a_setting_and_a_hand_edit_names_it() -> Tested {
    let project = Project::new("pin-minutes")?;
    let minutes = |text: &str, job: &str| -> Result<Value, Box<dyn Error>> {
        let written: Value = yaml_serde::from_str(text)?;
        Ok(written[&"jobs"][job]["timeout-minutes"].clone())
    };
    write(&project.root, "hard-eng.json", &settings(""))?;
    project.installed()?;
    let plain = project.read(WORKFLOW)?;
    assert_eq!(minutes(&plain, "verify")?, 30);
    write(
        &project.root,
        "hard-eng.json",
        &settings(", \"verify_minutes\": 90"),
    )?;
    project.installed()?;
    let longer = project.read(WORKFLOW)?;
    assert_eq!(minutes(&longer, "verify")?, 90);
    assert_eq!(minutes(&longer, "check")?, 30);
    for wrong in ["29", "361"] {
        write(
            &project.root,
            "hard-eng.json",
            &settings(&format!(", \"verify_minutes\": {wrong}")),
        )?;
        project.refused("verify_minutes")?;
    }
    write(
        &project.root,
        "hard-eng.json",
        &settings(", \"verify_minutes\": \"60\""),
    )?;
    project.refused("hard-eng.json is not valid")?;
    for wrong in ["0", "59"] {
        write(
            &project.root,
            "hard-eng.json",
            &settings(&format!(", \"ci_seconds\": {wrong}")),
        )?;
        project.refused("ci_seconds")?;
    }
    write(
        &project.root,
        "hard-eng.json",
        &settings(", \"ci_seconds\": 60"),
    )?;
    project.installed()?;
    write(&project.root, "hard-eng.json", &settings(""))?;
    write(
        &project.root,
        WORKFLOW,
        &longer.replace("timeout-minutes: 90", "timeout-minutes: 120"),
    )?;
    project.refused("`verify_minutes` of hard-eng.json")?;
    Ok(())
}

#[test]
fn a_listed_folder_that_the_written_jobs_cannot_hold_is_refused() -> Tested {
    for (at, name) in ["x: y", "a\\nb", "web #1"].iter().enumerate() {
        let project = Project::new(&format!("pin-unheld-{at}"))?;
        let more = format!(", \"packages\": [\"{name}\"]");
        write(&project.root, "hard-eng.json", &settings(&more))?;
        project.git(&["add", "-A"])?;
        project.refused("packages holds")?;
    }
    Ok(())
}

/// A job that GitHub cancels at its limit ends with no word. Hard Eng ends it first, red, with the part that took the time.
#[test]
fn each_job_of_the_workflow_tells_hard_eng_its_end_three_minutes_before_the_limit() -> Tested {
    let project = Project::new("pin-job-end")?;
    for setting in ["", ", \"verify_minutes\": 90"] {
        write(&project.root, "hard-eng.json", &settings(setting))?;
        project.installed()?;
        let written: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
        let jobs = written["jobs"].as_object().ok_or("no jobs")?;
        let mut told = 0;
        for (name, job) in jobs {
            let steps = job["steps"].as_array().cloned().unwrap_or_default();
            let starts = |step: &Value| {
                let run = step["run"].as_str().unwrap_or_default();
                run.contains(".he/hard-eng")
            };
            let Some(step) = steps
                .iter()
                .find(|step| step["name"] == "Set the end of the job")
            else {
                assert!(!steps.iter().any(starts), "{name} sets no end");
                continue;
            };
            let limit = job["timeout-minutes"].as_u64().ok_or("no limit")?;
            // A job of its own has a number. The shared steps read `github.job == 'verify' && <verify> || <other>`.
            let minutes = match step["env"]["MINUTES"].as_u64() {
                Some(minutes) => minutes,
                None => {
                    let given = step["env"]["MINUTES"].as_str().ok_or("no minutes")?;
                    let words: Vec<&str> = given
                        .trim_start_matches("${{")
                        .trim_end_matches("}}")
                        .split_whitespace()
                        .collect();
                    let ["github.job", "==", "'verify'", "&&", verify, "||", other] =
                        words.as_slice()
                    else {
                        return Err(format!("unread: {given}").into());
                    };
                    let minutes = if name == "verify" { verify } else { other };
                    minutes.parse()?
                }
            };
            assert_eq!(minutes, limit, "{name} {setting}");
            let env = project.root.join(format!("env-{name}"));
            let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
            let ran = Command::new("bash")
                .args([
                    "-eo",
                    "pipefail",
                    "-c",
                    step["run"].as_str().ok_or("no run")?,
                ])
                .env("GITHUB_ENV", &env)
                .env("MINUTES", minutes.to_string())
                .output()?;
            assert!(ran.status.success(), "{name}: {}", said(&ran));
            let line = fs::read_to_string(&env)?;
            fs::remove_file(&env)?;
            let until: u64 = line
                .trim()
                .strip_prefix("HARD_ENG_UNTIL=")
                .ok_or("no end")?
                .parse()?;
            let left = until.saturating_sub(before.as_secs());
            assert!(
                (limit - 3) * 60 <= left && left <= (limit - 3) * 60 + 2,
                "{name}: {left} s left of {limit} minutes"
            );
            told += 1;
        }
        for job in ["check", "verify"] {
            assert!(jobs.contains_key(job), "{job}");
        }
        assert!(told >= 2, "{told} jobs tell their end");
    }
    Ok(())
}

const NIGHT_HEAD: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// A fault that only a run against the release branch shows is red the night before, on the work branch, and a quiet night costs no run.
#[test]
fn each_night_with_a_new_commit_judges_the_work_branch_against_the_release_branch() -> Tested {
    let project = Project::new("pin-night")?;
    project.installed()?;
    let written: Value = yaml_serde::from_str(&project.read(WORKFLOW)?)?;
    assert!(
        written.pointer("/on/schedule/0/cron").is_some(),
        "no schedule"
    );
    let night = written.pointer("/jobs/night").ok_or("no night")?;
    let condition = night["if"].as_str().ok_or("no if")?;
    assert!(
        condition.contains("default_branch != 'develop'"),
        "{condition}"
    );
    let steps = night["steps"].as_array().ok_or("no steps")?;
    assert_eq!(steps[0]["with"]["ref"], "develop");
    let due = steps
        .iter()
        .find(|step| step["id"] == "due")
        .ok_or("no due")?;
    let script = due["run"].as_str().ok_or("no run")?;
    for job in ["check", "verify"] {
        let needs = written.pointer(&format!("/jobs/{job}/needs")).cloned();
        assert!(
            needs.is_some_and(|needs| needs.to_string().contains("night")),
            "{job}"
        );
        let ran = written
            .pointer(&format!("/jobs/{job}/if"))
            .and_then(Value::as_str);
        assert!(
            ran.is_some_and(|ran| ran.contains("needs.night.outputs.head != ''")),
            "{job}"
        );
        let base = written.pointer(&format!("/jobs/{job}/env/BASE_SHA"));
        let base = base.or_else(|| written.pointer("/jobs/check/env/BASE_SHA"));
        let base = base.and_then(Value::as_str).unwrap_or_default();
        assert!(
            base.contains("github.event.repository.default_branch"),
            "{job}: {base}"
        );
    }
    // Each head is judged once, whatever the date of its commits or the start of the night.
    let judged = steps
        .iter()
        .find(|step| step["id"] == "judged")
        .ok_or("no mark of judged heads")?;
    assert_eq!(judged["with"]["key"], "night-${{ steps.head.outputs.sha }}");
    let uses = |step: &Value| step["uses"].as_str().unwrap_or_default().to_owned();
    assert!(
        uses(judged).starts_with("actions/cache/restore@"),
        "{judged}"
    );
    // The mark is saved only after check and verify both passed on that head.
    let done = written.pointer("/jobs/night-done").ok_or("no night-done")?;
    assert_eq!(
        done["needs"],
        serde_json::json!(["night", "check", "verify"])
    );
    let when = done["if"].as_str().unwrap_or_default();
    // Without a status word GitHub asks every job above to pass, and stage is skipped at night.
    assert!(when.starts_with("${{ !cancelled() && "), "{when}");
    // A path in the runner's own folder differs between two private runners, and the cache with it.
    assert_eq!(judged["with"]["path"], ".hard-eng-night");
    for part in [
        "needs.night.outputs.head != ''",
        "needs.check.result == 'success'",
        "needs.verify.result == 'success'",
    ] {
        assert!(when.contains(part), "{when}");
    }
    let saves = done["steps"].as_array().ok_or("no steps")?;
    let save = saves
        .iter()
        .find(|step| uses(step).starts_with("actions/cache/save@"))
        .ok_or("no save")?;
    assert_eq!(save["with"]["key"], "night-${{ needs.night.outputs.head }}");
    assert_eq!(save["with"]["path"], judged["with"]["path"]);
    let output = |age: &str, hit: &str, attempt: &str| -> Result<String, Box<dyn Error>> {
        let repo = project.root.join(format!("night-{age}-{hit}-{attempt}"));
        fs::create_dir_all(&repo)?;
        let git = |args: &[&str]| {
            project
                .command("git")
                .args(args)
                .current_dir(&repo)
                .env("GIT_AUTHOR_DATE", age)
                .env("GIT_COMMITTER_DATE", age)
                .output()
        };
        git(&["init", "-q"])?;
        git(&[
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@a",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "a",
        ])?;
        let out = repo.join("out");
        let ran = Command::new("bash")
            .args(["-eo", "pipefail", "-c", script])
            .current_dir(&repo)
            .env("GITHUB_OUTPUT", &out)
            .env("HEAD_SHA", NIGHT_HEAD)
            .env("JUDGED", hit)
            .env("ATTEMPT", attempt)
            .output()?;
        assert!(ran.status.success(), "{}", said(&ran));
        Ok(fs::read_to_string(&out).unwrap_or_default())
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    for age in [now - 3600, now - 3 * 86_400] {
        let age = format!("@{age} +0000");
        assert_eq!(
            output(&age, "", "1")?,
            format!("head={NIGHT_HEAD}\n"),
            "{age}"
        );
        assert_eq!(output(&age, "true", "1")?, "", "{age}");
        // A run started again by hand judges again.
        assert_eq!(
            output(&age, "true", "2")?,
            format!("head={NIGHT_HEAD}\n"),
            "{age}"
        );
    }
    Ok(())
}
