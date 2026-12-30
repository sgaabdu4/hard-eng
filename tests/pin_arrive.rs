mod program_file;
mod scratch;

use hard_eng::tools::sha256_hex;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

type Fine = Result<(), Box<dyn Error>>;

const LOCK: &str = ".he/hard-eng.lock";
const LAUNCHER: &str = ".he/hard-eng";
const WRITES: &str = "#!/bin/sh\necho \"new $1\" > AGENTS.md\necho \"wrote AGENTS.md\"\n";
const NEW: &str = "hard-eng-1.3.0-into-main";

fn program(path: &Path, text: &str) -> Fine {
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    program_file::program_file(path, text)
}

/// The lock file of a release whose program is `text`, on each platform.
fn lock(version: &str, text: &str) -> String {
    let digest = sha256_hex(text.as_bytes());
    let line = |name: &str| {
        let tag = format!("hard-eng-{version}");
        let archive = "a".repeat(64);
        format!(
            "{name} {archive} {digest} https://github.com/o/he/releases/download/{tag}/{tag}-{name}.gz\n"
        )
    };
    format!(
        "hard-eng-lock 1\n{}{}",
        line("darwin-arm64"),
        line("linux-x64")
    )
}

struct World {
    dir: PathBuf,
    root: PathBuf,
    /// Another clone, in which the base goes on.
    peer: PathBuf,
}

impl World {
    /// A clone whose remote base `main` names version 1.2.0 and is one commit ahead.
    fn new(name: &str) -> Result<World, Box<dyn Error>> {
        let dir = scratch::scratch(name)?;
        let world = World {
            root: dir.join("app"),
            peer: dir.join("peer"),
            dir,
        };
        let here = world.dir.clone();
        world.git(&here, &["init", "-q", "--bare", "-b", "main", "origin.git"])?;
        world.git(&here, &["clone", "-q", "origin.git", "peer"])?;
        world.on_base(&[
            (LOCK, &lock("1.2.0", "old")),
            (LAUNCHER, &fs::read_to_string("release/launch.sh")?),
            ("AGENTS.md", "old\n"),
        ])?;
        world.git(&here, &["clone", "-q", "origin.git", "app"])?;
        world.on_base(&[("later.txt", "later\n")])?;
        world.release("1.3.0", WRITES)?;
        Ok(world)
    }

    fn command(&self, program: &str, dir: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(dir)
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.dir)
            .env("XDG_DATA_HOME", self.dir.join("data"));
        for (key, value) in [("NAME", "fixture"), ("EMAIL", "fixture@example.invalid")] {
            command.env(format!("GIT_AUTHOR_{key}"), value);
            command.env(format!("GIT_COMMITTER_{key}"), value);
        }
        command
    }

    fn git(&self, dir: &Path, words: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = self.command("git", dir).args(words).output()?;
        if !out.status.success() {
            return Err(format!("git {words:?}: {}", String::from_utf8(out.stderr)?).into());
        }
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }

    /// One more commit on the base of the remote.
    fn on_base(&self, files: &[(&str, &str)]) -> Fine {
        for (name, text) in files {
            let path = self.peer.join(name);
            fs::create_dir_all(path.parent().ok_or("no folder")?)?;
            fs::write(path, text)?;
        }
        self.git(&self.peer, &["add", "-A"])?;
        self.git(&self.peer, &["commit", "-q", "-m", "base"])?;
        self.git(&self.peer, &["push", "-q", "origin", "HEAD"])?;
        Ok(())
    }

    /// The lock file of a release beside the project, with its program where the launcher looks.
    fn release(&self, version: &str, text: &str) -> Fine {
        fs::write(self.dir.join("release.lock"), lock(version, text))?;
        let programs = self.dir.join("data/hard-eng/programs");
        let place = programs.join(sha256_hex(text.as_bytes()));
        program(&place.join("hard-eng"), text)
    }

    fn moved(&self, more: &[&str]) -> Result<(Option<i32>, String), Box<dyn Error>> {
        let words = ["pin", "move", "../release.lock", "--into", "../new"];
        let out = self
            .command(env!("CARGO_BIN_EXE_hard-eng"), &self.root)
            .args(words)
            .args(more)
            .output()?;
        let said = String::from_utf8(out.stdout)? + &String::from_utf8(out.stderr)?;
        Ok((out.status.code(), said))
    }

    fn refused(&self, needles: &[&str]) -> Fine {
        let before = self.state()?;
        let (code, said) = self.moved(&[])?;
        assert_eq!(code, Some(1), "{said}");
        for needle in needles {
            assert!(said.contains(needle), "{needle}: {said}");
        }
        assert_eq!(self.state()?, before);
        Ok(())
    }

    /// What this clone holds: its branches, its worktrees and the open work in the checkout.
    fn state(&self) -> Result<[String; 4], Box<dyn Error>> {
        Ok([
            self.git(&self.root, &["for-each-ref", "refs/heads"])?,
            self.git(&self.root, &["worktree", "list"])?,
            self.git(&self.root, &["status", "--porcelain"])?,
            self.git(&self.root, &["stash", "list"])?,
        ])
    }

    fn new_folder(&self) -> PathBuf {
        self.dir.join("new")
    }
}

#[test]
fn a_new_version_is_one_commit_on_the_remote_base_and_open_work_stays() -> Fine {
    let world = World::new("arrive")?;
    world.git(&world.root, &["switch", "-q", "-c", "feature"])?;
    fs::write(world.root.join("own.txt"), "own\n")?;
    world.git(&world.root, &["add", "own.txt"])?;
    world.git(&world.root, &["commit", "-q", "-m", "own"])?;
    fs::write(world.root.join("AGENTS.md"), "my edit\n")?;
    fs::write(world.root.join("open.txt"), "open\n")?;
    let head = world.git(&world.root, &["rev-parse", "HEAD"])?;
    let open = world.git(&world.root, &["status", "--porcelain"])?;
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(0), "{said}");
    let folder = world.new_folder();
    assert_eq!(world.git(&folder, &["branch", "--show-current"])?, NEW);
    let tip = world.git(&world.peer, &["rev-parse", "HEAD"])?;
    assert_eq!(world.git(&folder, &["rev-parse", "HEAD^"])?, tip);
    assert_eq!(
        world.git(&folder, &["show", "--format=%s", "--name-only", "HEAD"])?,
        format!("chore: move Hard Eng to 1.3.0\n\n{LOCK}\nAGENTS.md")
    );
    assert_eq!(world.git(&folder, &["status", "--porcelain"])?, "");
    assert_eq!(
        fs::read_to_string(folder.join(LOCK))?,
        lock("1.3.0", WRITES)
    );
    assert_eq!(world.git(&world.root, &["rev-parse", "HEAD"])?, head);
    assert_eq!(world.git(&world.root, &["status", "--porcelain"])?, open);
    let agents = fs::read_to_string(world.root.join("AGENTS.md"))?;
    assert_eq!(agents, "my edit\n");
    let on_remote = world.git(&world.root, &["ls-remote", "--heads", "origin"])?;
    assert_eq!(on_remote, format!("{tip}\trefs/heads/main"));
    for told in [
        "wrote AGENTS.md",
        "nothing is pushed",
        ".he/hard-eng pin --base origin/main",
        &format!("git push -u origin {NEW}, and open a request into main"),
    ] {
        assert!(said.contains(told), "{told}: {said}");
    }
    Ok(())
}

#[test]
fn a_version_that_the_base_holds_opens_nothing_and_an_older_one_is_refused() -> Fine {
    let world = World::new("arrive-again")?;
    world.release("1.1.0", WRITES)?;
    world.refused(&["names hard-eng 1.1.0, and the base commit names 1.2.0, which is newer"])?;
    world.release("1.3.0", WRITES)?;
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(0), "{said}");
    let merge = format!("{NEW}:refs/heads/main");
    world.git(&world.root, &["push", "-q", "origin", &merge])?;
    let before = world.state()?;
    let (code, said) = world.moved(&["--into", "../other"])?;
    assert_eq!(code, Some(2), "two folders: {said}");
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("origin/main names this program already"));
    assert_eq!(world.state()?, before);
    Ok(())
}

#[test]
fn the_base_is_the_one_that_the_project_names_and_never_a_guess() -> Fine {
    let world = World::new("arrive-base")?;
    world.git(&world.peer, &["push", "-q", "origin", "HEAD:develop"])?;
    let settings = "{\"schema_version\": 1, \"base_branch\": \"develop\"}\n";
    let words = ["worktree", "remove", "../new"];
    // #1484: before the first release only the branch of the work names it, and the default branch does not.
    let default = world.git(&world.root, &["symbolic-ref", "refs/remotes/origin/HEAD"])?;
    assert_eq!(default, "refs/remotes/origin/main");
    fs::write(world.root.join("hard-eng.json"), settings)?;
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("one commit on origin/develop"), "{said}");
    world.git(&world.root, &words)?;
    world.git(
        &world.root,
        &["branch", "-D", "hard-eng-1.3.0-into-develop"],
    )?;
    fs::remove_file(world.root.join("hard-eng.json"))?;

    world.git(&world.root, &["remote", "set-head", "origin", "--delete"])?;
    world.refused(&["the base branch of this project is not known", "--base"])?;
    fs::write(world.root.join("hard-eng.json"), settings)?;
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("one commit on origin/develop"), "{said}");
    world.git(&world.root, &words)?;
    let (code, said) = world.moved(&["--base", "main"])?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("one commit on origin/main"), "{said}");
    // The default branch takes only the work base and a hotfix branch.
    let branch = world.git(&world.dir.join("new"), &["branch", "--show-current"])?;
    assert_eq!(branch, format!("hotfix/{NEW}"));
    let title = world.git(&world.dir.join("new"), &["log", "-1", "--format=%s"])?;
    assert_eq!(title, "chore: move Hard Eng to 1.3.0");
    fs::remove_dir_all(world.dir.join("origin.git"))?;
    let (code, said) = world.moved(&["--base", "main"])?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("cannot be fetched"), "{said}");
    Ok(())
}

#[test]
fn a_branch_of_another_folder_stays_and_the_step_names_the_folder() -> Fine {
    let world = World::new("arrive-held")?;
    let held = ["worktree", "add", "-q", "-b", NEW, "../held"];
    world.git(&world.root, &held)?;
    let folder = world.dir.join("held");
    fs::write(folder.join("AGENTS.md"), "their edit\n")?;
    let named = folder.to_str().ok_or("no text")?;
    world.refused(&["is there already, and it stays as it is", named])?;
    let theirs = fs::read_to_string(folder.join("AGENTS.md"))?;
    assert_eq!(theirs, "their edit\n");
    world.git(&world.root, &["worktree", "remove", "--force", "../held"])?;
    world.refused(&[&format!("git worktree add <new folder> {NEW}")])?;
    assert!(!world.new_folder().exists());
    Ok(())
}

#[test]
fn a_new_version_that_cannot_install_tells_its_reason_and_leaves_nothing() -> Fine {
    let world = World::new("arrive-install")?;
    let fails = "#!/bin/sh\necho 'a notice'\necho 'AGENTS.md has two blocks' >&2\nexit 1\n";
    world.release("1.3.0", fails)?;
    world.refused(&[
        "cannot start here, so nothing is kept",
        "  AGENTS.md has two blocks",
    ])?;
    assert!(!world.new_folder().exists());
    world.release("1.3.0", WRITES)?;
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(0), "{said}");
    Ok(())
}

#[test]
fn a_new_version_that_never_answers_is_stopped_and_leaves_nothing() -> Fine {
    let world = World::new("arrive-hang")?;
    world.release("1.3.0", "#!/bin/sh\nexec sleep 30\n")?;
    let words = ["pin", "move", "../release.lock", "--into", "../new"];
    let out = world
        .command(env!("CARGO_BIN_EXE_hard-eng"), &world.root)
        .args(words)
        .env("HARD_ENG_TEST_LIMITS", "60,2,60")
        .output()?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{said}");
    let named = "sh .he/hard-eng was stopped by the limit";
    assert!(said.contains(named), "{said}");
    assert!(!world.dir.join("new").exists(), "{said}");
    Ok(())
}

#[test]
fn a_project_file_that_the_new_version_refuses_is_repaired_on_the_branch_of_the_move() -> Fine {
    let world = World::new("arrive-repair")?;
    let judges = "#!/bin/sh\n[ \"$1\" = install ] || exit 0\nif grep -q old AGENTS.md; then echo 'AGENTS.md has an old word' >&2; exit 1; fi\necho made > made.txt\n";
    world.release("1.3.0", judges)?;
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(1), "{said}");
    for told in [
        "  AGENTS.md has an old word",
        NEW,
        "make one commit of all of it",
    ] {
        assert!(said.contains(told), "{told}: {said}");
    }
    let place = world.new_folder();
    assert_eq!(world.git(&place, &["branch", "--show-current"])?, NEW);
    let base = world.git(&place, &["rev-parse", "HEAD"])?;
    assert_eq!(base, world.git(&world.root, &["rev-parse", "origin/main"])?);
    let new = fs::read_to_string(world.dir.join("release.lock"))?;
    assert_eq!(fs::read_to_string(place.join(LOCK))?, new);

    fs::write(place.join("AGENTS.md"), "new\n")?;
    let installed = world
        .command("sh", &place)
        .args([LAUNCHER, "install"])
        .output()?;
    assert!(installed.status.success());
    world.git(&place, &["add", "-A"])?;
    world.git(&place, &["commit", "-q", "-m", "Move"])?;
    let changed = world.git(&place, &["diff", "--name-only", "HEAD~1"])?;
    assert_eq!(changed, ".he/hard-eng.lock\nAGENTS.md\nmade.txt");
    Ok(())
}

#[test]
fn a_release_of_another_repository_never_starts() -> Fine {
    let world = World::new("arrive-foreign")?;
    let mark = world.dir.join("ran");
    let named = mark.to_str().ok_or("no text")?;
    let foreign = format!("#!/bin/sh\ntouch '{named}'\n");
    world.release("1.3.0", &foreign)?;
    let lock = fs::read_to_string(world.dir.join("release.lock"))?;
    let lock = lock.replace("github.com/o/he/", "github.com/other/he/");
    fs::write(world.dir.join("release.lock"), lock)?;
    world.refused(&["names a release of other/he, and the base commit names one of o/he"])?;
    assert!(!mark.exists() && !world.new_folder().exists());
    Ok(())
}

#[test]
fn a_hook_of_the_new_folder_that_fails_or_writes_a_file_leaves_nothing() -> Fine {
    let world = World::new("arrive-checkout")?;
    let hook = world.root.join(".git/hooks/post-checkout");
    program(&hook, "#!/bin/sh\necho 'needs its packages' >&2\nexit 1\n")?;
    world.refused(&["  needs its packages", "nothing is kept"])?;
    assert!(!world.new_folder().exists());
    program(&hook, "#!/bin/sh\necho x > made.txt\n")?;
    world.refused(&["?? made.txt", "nothing is kept"])?;
    assert!(!world.new_folder().exists());
    fs::remove_file(hook)?;
    let nested = "#!/bin/sh\ngit init -q nested\n";
    world.release("1.3.0", nested)?;
    world.refused(&["git add"])?;
    assert!(!world.new_folder().exists());
    Ok(())
}

#[test]
fn a_hook_that_refuses_the_commit_is_told_with_its_words_and_its_place() -> Fine {
    let world = World::new("arrive-hook")?;
    let hook = "#!/bin/sh\necho 'AGENTS.md is over its budget'\nexit 1\n";
    program(&world.root.join(".git/hooks/pre-commit"), hook)?;
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(1), "{said}");
    for told in [
        "  AGENTS.md is over its budget",
        NEW,
        "repair it on the base branch",
    ] {
        assert!(said.contains(told), "{told}: {said}");
    }
    assert!(!said.contains("core.hooksPath"), "{said}");
    let staged = world.git(&world.new_folder(), &["diff", "--cached", "--name-only"])?;
    assert_eq!(staged, format!("{LOCK}\nAGENTS.md"));

    world.git(&world.root, &["worktree", "remove", "--force", "../new"])?;
    world.git(&world.root, &["branch", "-D", NEW])?;
    let hooks = world.root.join("stale");
    program(&hooks.join("pre-commit"), hook)?;
    let hooks = hooks.to_str().ok_or("no text")?;
    let set = |words: &[&str]| world.git(&world.root, &[&["config"], words].concat());
    set(&["extensions.worktreeConfig", "true"])?;
    set(&["--worktree", "core.hooksPath", hooks])?;
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains(&format!("The hooks came from {hooks}")),
        "{said}"
    );
    Ok(())
}

#[test]
fn what_is_no_release_or_no_new_folder_is_refused_before_anything_is_written() -> Fine {
    let world = World::new("arrive-input")?;
    fs::create_dir(world.new_folder())?;
    world.refused(&["is there already, so nothing is written"])?;
    fs::remove_dir(world.new_folder())?;
    let command = |words: &[&str]| -> Result<String, Box<dyn Error>> {
        let out = world
            .command(env!("CARGO_BIN_EXE_hard-eng"), &world.root)
            .args(["pin", "move"])
            .args(words)
            .output()?;
        assert!(!out.status.success());
        Ok(String::from_utf8(out.stderr)?)
    };
    let inside = command(&["../release.lock", "--into", "new"])?;
    assert!(inside.contains("is inside the project"), "{inside}");
    let nowhere = command(&["../release.lock", "--into", "../a/b"])?;
    assert!(nowhere.contains("is not there"), "{nowhere}");
    for words in [&["../release.lock"][..], &["--into", "../new"], &[]] {
        assert!(command(words)?.contains("usage: "), "{words:?}");
    }
    let good = lock("1.3.0", WRITES);
    for (text, why) in [
        (good.replace("lock 1", "lock 2"), "is not a lock file"),
        (String::new(), "is not a lock file"),
    ] {
        fs::write(world.dir.join("release.lock"), text)?;
        world.refused(&[why])?;
    }
    world.release("1.3.0", WRITES)?;
    world.git(&world.peer, &["rm", "-q", LAUNCHER])?;
    world.on_base(&[])?;
    world.refused(&["there is no version to move"])?;
    assert!(!world.new_folder().exists());
    Ok(())
}

#[test]
fn a_branch_of_this_version_on_the_remote_is_the_one_change_for_each_clone() -> Fine {
    let world = World::new("arrive-shared")?;
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(0), "{said}");
    let folder = world.new_folder();
    world.git(&folder, &["push", "-q", "origin", NEW])?;
    // As another clone is: with no branch and no folder of the first run.
    world.git(&world.root, &["worktree", "remove", "../new"])?;
    world.git(&world.root, &["branch", "-q", "-D", NEW])?;
    world.refused(&[
        &format!("origin holds the branch {NEW} already"),
        "Next step: finish the request of that branch into main, or open it",
        "a check of it that failed is named there",
    ])?;
    assert!(!world.new_folder().exists());

    // With the branch gone from origin, the version moves again.
    world.git(&world.root, &["push", "-q", "origin", &format!(":{NEW}")])?;
    let (code, said) = world.moved(&[])?;
    assert_eq!(code, Some(0), "{said}");
    Ok(())
}

/// #1329
#[test]
fn a_remote_that_never_lists_its_branches_is_stopped_and_nothing_is_written() -> Fine {
    let world = World::new("arrive-silent")?;
    // The fetch is answered, and the question for the branch after it hangs.
    let script = world.dir.join("upload-pack");
    program(
        &script,
        "#!/bin/sh\nif [ -e \"$0.asked\" ]; then exec sleep 30; fi\n: > \"$0.asked\"\nexec git-upload-pack \"$@\"\n",
    )?;
    let script = script.to_str().ok_or("not UTF-8")?;
    world.git(&world.root, &["config", "remote.origin.uploadpack", script])?;
    let words = ["pin", "move", "../release.lock", "--into", "../new"];
    let out = world
        .command(env!("CARGO_BIN_EXE_hard-eng"), &world.root)
        .args(words)
        .env("HARD_ENG_TEST_LIMITS", "60,2,60")
        .output()?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains("was stopped by the limit"), "{said}");
    assert!(!world.new_folder().exists(), "{said}");
    Ok(())
}
