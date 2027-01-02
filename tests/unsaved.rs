mod command;
mod scratch;

use hard_eng::git::shown;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type Tested = Result<(), Box<dyn Error>>;

fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), root)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    let said = out.stderr.escape_ascii();
    assert!(out.status.success(), "{args:?}: {said}");
    Ok(String::from_utf8(out.stdout)?)
}

fn said(cwd: &Path, data: &Path, input: &Value) -> Result<Option<Value>, Box<dyn Error>> {
    heard(command::program()?, cwd, data, input)
}

/// The program that may write no file above 100 KB, so a copy fails in its middle.
fn small_files() -> Result<Command, Box<dyn Error>> {
    let program = command::program()?;
    let mut limited = Command::new("sh");
    let script = "trap '' XFSZ; ulimit -f 200; exec \"$@\"";
    limited
        .args(["-c", script, "sh"])
        .arg(program.get_program());
    for (name, value) in program.get_envs() {
        match value {
            Some(value) => limited.env(name, value),
            None => limited.env_remove(name),
        };
    }
    Ok(limited)
}

fn heard(
    mut program: Command,
    cwd: &Path,
    data: &Path,
    input: &Value,
) -> Result<Option<Value>, Box<dyn Error>> {
    program.arg("hook").current_dir(cwd);
    program.env("XDG_DATA_HOME", data);
    program.env_remove("CLAUDE_PROJECT_DIR");
    let mut child = program
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or("stdin")?;
    stdin.write_all(input.to_string().as_bytes())?;
    drop(stdin);
    let out = child.wait_with_output()?;
    assert!(out.status.success(), "{input}");
    if out.stdout.is_empty() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_slice(&out.stdout)?))
}

fn claude(cwd: &Path, command: &str) -> Value {
    json!({
        "session_id": "s1",
        "hook_event_name": "PreToolUse",
        "cwd": cwd,
        "tool_name": "Bash",
        "tool_input": { "command": command }
    })
}

/// The folder of the copy that the line names.
fn kept(reply: Option<Value>) -> Result<Option<PathBuf>, Box<dyn Error>> {
    let Some(reply) = reply else { return Ok(None) };
    let output = &reply["hookSpecificOutput"];
    assert_eq!(output["permissionDecision"], Value::Null, "{reply}");
    let line = output["additionalContext"].as_str().ok_or("no line")?;
    let after = line.split_once(" copied to ").ok_or(line)?.1;
    let folder = after
        .split_once(". To take one back: cp -P ")
        .ok_or(line)?
        .0;
    Ok(Some(folder.into()))
}

fn files(folder: &Path, below: &Path, found: &mut Vec<String>) -> Tested {
    for entry in fs::read_dir(folder.join(below))? {
        let entry = entry?;
        let name = below.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            files(folder, &name, found)?;
            continue;
        }
        let text = if entry.file_type()?.is_symlink() {
            format!("->{}", shown(&fs::read_link(entry.path())?))
        } else {
            fs::read_to_string(entry.path())?.trim_end().to_owned()
        };
        found.push(format!("{}={text}", shown(&name)));
    }
    found.sort();
    Ok(())
}

fn project(root: &Path) -> Tested {
    fs::create_dir_all(root.join("dir"))?;
    git(root, &["init", "-q", "-b", "main"])?;
    for name in ["a", "b", "gone", "dir/c"] {
        fs::write(root.join(name), "old\n")?;
    }
    fs::write(root.join(".gitignore"), "ignored\n")?;
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-q", "-m", "base"])?;
    git(root, &["branch", "other"])?;
    Ok(())
}

/// What no copy may change.
fn state(root: &Path) -> Result<(Vec<u8>, String, String), Box<dyn Error>> {
    Ok((
        fs::read(root.join(".git/index"))?,
        git(root, &["stash", "list"])?,
        git(root, &["for-each-ref"])?,
    ))
}

#[test]
fn a_command_that_throws_work_away_keeps_the_unsaved_files_first() -> Tested {
    let top = fs::canonicalize(scratch::scratch("kept")?)?;
    let (root, away) = (top.join("project"), top.join("away"));
    let (data, tree) = (top.join("data"), top.join("tree"));
    project(&root)?;
    fs::create_dir_all(&away)?;
    let tree_name = tree.to_str().ok_or("text")?;
    git(&root, &["worktree", "add", "-q", "--detach", tree_name])?;
    fs::write(tree.join("a"), "of the tree\n")?;
    fs::write(root.join("a"), "unstaged\n")?;
    fs::write(root.join("b"), "staged\n")?;
    git(&root, &["add", "b"])?;
    fs::write(root.join("b"), "working\n")?;
    fs::write(root.join("dir/new"), "untracked\n")?;
    fs::write(root.join("ignored"), "ignored\n")?;
    fs::remove_file(root.join("gone"))?;
    symlink("/nowhere", root.join("link"))?;
    // A program of the checkout that leaves a mark when it runs.
    let mark = top.join("ran");
    let script = root.join(".git/hooks/post-index-change");
    fs::write(&script, format!("#!/bin/sh\ntouch {}\n", shown(&mark)))?;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755))?;
    let script = script.to_str().ok_or("text")?;
    git(&root, &["config", "core.fsmonitor", script])?;
    let before = state(&root)?;
    let _ = fs::remove_file(&mark);

    let own = [
        "a=unstaged",
        "b=working",
        "dir/new=untracked",
        "link=->/nowhere",
    ];
    let of_tree = ["a=of the tree"];
    let name = shown(&root);
    let rows: [(&str, &Path, &[&str]); 23] = [
        ("git checkout -- a", &root, &own),
        ("git checkout a", &root, &own),
        ("git checkout -f other", &root, &own),
        ("git checkout -fb new", &root, &own),
        ("git checkout -b new --force", &root, &own),
        ("git checkout other a", &root, &own),
        ("git checkout '*.rs'", &root, &own),
        ("git checkout :/", &root, &own),
        ("git rm -rf dir", &root, &own),
        ("git restore a", &root.join("dir"), &own),
        ("git restore --staged --worktree a", &root, &own),
        ("git reset --hard", &root, &own),
        ("git reset -q --keep HEAD", &root, &own),
        ("git clean -fd", &root, &own),
        ("git merge --abort", &root, &own),
        ("git rebase --skip", &root, &own),
        ("git switch -f other", &root, &own),
        ("git switch --discard-changes other", &root, &own),
        (&format!("git -C {name} checkout ."), &away, &own),
        (&format!("cd {name} && git restore ."), &away, &own),
        ("cd \"$FOLDER\"; git reset --hard", &root, &own),
        ("bash -c 'git reset --hard'", &root, &own),
        (
            &format!("git worktree remove --force {tree_name}"),
            &root,
            &of_tree,
        ),
    ];
    let mut wrong = Vec::new();
    for (command, cwd, wanted) in rows {
        let mut found = Vec::new();
        if let Some(folder) = kept(said(cwd, &data, &claude(cwd, command))?)? {
            assert!(folder.starts_with(data.join("hard-eng/unsaved")));
            let mode = fs::metadata(&folder)?.permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "{command}");
            files(&folder, Path::new(""), &mut found)?;
        }
        if found != wanted {
            wrong.push(format!("{command}: {found:?}"));
        }
    }
    assert_eq!(wrong, Vec::<String>::new());

    let silent = [
        "git status",
        "git checkout -b new",
        "git checkout --orphan new",
        "git checkout other",
        "git checkout -q other",
        "git rm a",
        "git rm --cached a",
        "git restore --staged a",
        "git reset HEAD a",
        "git merge other",
        "git clean -n -d",
        "git clean -fdn",
        "git switch other",
        "git worktree list",
        "git reset --hard && git commit --no-verify -m x",
    ];
    let count = || fs::read_dir(data.join("hard-eng/unsaved")).map(Iterator::count);
    let folders = count()?;
    for command in silent {
        let reply = said(&root, &data, &claude(&root, command))?;
        let line = reply.and_then(|reply| {
            let line = &reply["hookSpecificOutput"]["additionalContext"];
            line.as_str().map(str::to_owned)
        });
        assert_eq!(line, None, "{command}");
    }
    assert_eq!(count()?, folders);
    let other = json!({
        "hookEventName": "PreToolUse",
        "cwd": root,
        "conversationId": "c1",
        "toolCall": { "name": "run_command", "args": { "CommandLine": "git reset --hard" } }
    });
    assert_eq!(said(&root, &data, &other)?, None);
    assert_eq!(
        count()?,
        folders + 1,
        "a client with no note keeps the copy too"
    );
    assert!(!mark.exists(), "a program of the checkout ran");
    assert_eq!(state(&root)?, before);

    let clean = top.join("clean");
    project(&clean)?;
    let reply = said(&clean, &data, &claude(&clean, "git clean -fd"))?;
    assert_eq!(reply, None);
    fs::write(clean.join("new"), "untracked\n")?;
    let folder = kept(said(&clean, &data, &claude(&clean, "git clean -f"))?)?;
    assert_eq!(
        fs::read_to_string(folder.ok_or("none")?.join("new"))?,
        "untracked\n"
    );
    Ok(())
}

#[test]
fn a_copy_stops_at_its_bound_and_at_a_fault_and_says_so() -> Tested {
    let top = fs::canonicalize(scratch::scratch("bounds")?)?;
    let (root, data) = (top.join("project"), top.join("data"));
    project(&root)?;
    fs::write(root.join("small"), "small\n")?;
    fs::File::create(root.join("large"))?.set_len(100_000_001)?;
    let line = |command: &str| -> Result<String, Box<dyn Error>> {
        let reply = said(&root, &data, &claude(&root, command))?.ok_or("silent")?;
        assert_eq!(
            reply["hookSpecificOutput"]["permissionDecision"],
            Value::Null
        );
        let line = &reply["hookSpecificOutput"]["additionalContext"];
        Ok(line.as_str().ok_or("no line")?.to_owned())
    };
    let said = line("git clean -f")?;
    assert!(
        said.starts_with("Before this command, 1 unsaved file was copied to "),
        "{said}"
    );
    let place = shown(&data.join("hard-eng/unsaved"));
    assert!(said.contains(&format!("cp -P {place}/")), "{said}");
    let back = format!(
        "/. {} takes all back and writes over newer work in these files. ",
        shown(&root)
    );
    assert!(said.contains(&back), "{said}");
    assert!(said.ends_with(" Not kept: large."), "{said}");
    fs::remove_file(root.join("small"))?;
    let said = line("git clean -f")?;
    assert_eq!(said, format!("{NOT}large: over the bounds{STASH}"));
    fs::remove_dir_all(data.join("hard-eng/unsaved"))?;
    fs::write(data.join("hard-eng/unsaved"), "no folder")?;
    let said = line("git clean -f")?;
    assert!(said.starts_with(NOT), "{said}");
    Ok(())
}

const NOT: &str = "The unsaved files were not copied: ";
const STASH: &str =
    ". The command was not stopped. Before the next one run git stash push -u -- <paths>.";

/// The line, and the files of the copy that it names.
fn after(reply: Option<Value>) -> Result<(String, Vec<String>), Box<dyn Error>> {
    let line = reply.as_ref().ok_or("silent")?["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .ok_or("no line")?
        .to_owned();
    let mut found = Vec::new();
    if !line.starts_with(NOT) {
        let folder = kept(reply)?.ok_or("none")?;
        files(&folder, Path::new(""), &mut found)?;
    }
    Ok((line, found))
}

#[test]
fn only_files_and_links_of_the_project_are_copied() -> Tested {
    let top = fs::canonicalize(scratch::scratch("kinds")?)?;
    let root = top.join("project");
    project(&root)?;
    let data = root.join("data");
    fs::create_dir_all(data.join("hard-eng"))?;
    fs::write(data.join("hard-eng/own"), "of the data folder\n")?;
    let inner = root.join("inner");
    project(&inner)?;
    fs::remove_file(root.join("a"))?;
    let made = Command::new("mkfifo").arg(root.join("a")).status()?;
    assert!(made.success());
    fs::write(root.join("b"), "working\n")?;
    let (line, found) = after(said(&root, &data, &claude(&root, "git clean -f"))?)?;
    assert_eq!(found, ["b=working"], "{line}");
    assert!(line.ends_with(" Not kept: a, inner/."), "{line}");
    let copies = ["status", "--porcelain", "-uall", "data/hard-eng/unsaved"];
    assert_eq!(git(&root, &copies)?, "");
    Ok(())
}

#[test]
fn a_changed_file_is_kept_before_new_ones_that_are_smaller() -> Tested {
    let top = fs::canonicalize(scratch::scratch("order")?)?;
    let (root, data) = (top.join("project"), top.join("data"));
    project(&root)?;
    fs::File::create(root.join("new"))?.set_len(40_000_000)?;
    fs::write(root.join("small"), "small\n")?;
    fs::File::create(root.join("b"))?.set_len(70_000_000)?;
    let reply = said(&root, &data, &claude(&root, "git reset --hard"))?;
    let folder = kept(reply)?.ok_or("none")?;
    assert!(folder.join("b").exists() && !folder.join("new").exists());
    assert!(
        folder.join("small").exists(),
        "a large file stops the others"
    );

    let days = std::time::Duration::from_secs(15 * 24 * 60 * 60);
    fs::File::open(&folder)?.set_modified(std::time::SystemTime::now() - days)?;
    let reply = said(&root, &data, &claude(&root, "git reset --hard"))?;
    let newer = kept(reply)?.ok_or("none")?;
    assert!(newer.exists() && !folder.exists(), "an old copy stays");
    Ok(())
}

#[test]
fn a_copy_that_fails_in_its_middle_is_removed() -> Tested {
    let top = fs::canonicalize(scratch::scratch("half")?)?;
    let (root, data) = (top.join("project"), top.join("data"));
    project(&root)?;
    fs::write(root.join("small"), "small\n")?;
    fs::File::create(root.join("middle"))?.set_len(1_000_000)?;
    let input = claude(&root, "git clean -f");
    let (line, found) = after(heard(small_files()?, &root, &data, &input)?)?;
    assert_eq!(found, ["small=small"], "{line}");
    Ok(())
}

#[test]
fn a_slow_git_status_has_its_own_limit_and_a_line() -> Tested {
    let top = fs::canonicalize(scratch::scratch("slow")?)?;
    let (root, data) = (top.join("project"), top.join("data"));
    project(&root)?;
    fs::write(root.join(".git/info/attributes"), "b filter=slow\n")?;
    // The same size as in the index, so only the filter can tell that it has changed.
    fs::write(root.join("b"), "new\n")?;
    // A time that is not the one of the index, so Git reads the file once.
    let past = std::time::SystemTime::UNIX_EPOCH;
    fs::File::options()
        .write(true)
        .open(root.join("b"))?
        .set_modified(past)?;
    fs::write(root.join("new"), "untracked\n")?;
    let input = claude(&root, "git reset --hard");
    git(&root, &["config", "filter.slow.clean", "sleep 1.4; cat"])?;
    let (line, found) = after(said(&root, &data, &input)?)?;
    assert_eq!(found, ["b=new", "new=untracked"], "{line}");
    git(&root, &["config", "filter.slow.clean", "sleep 20; cat"])?;
    let (line, _) = after(said(&root, &data, &input)?)?;
    assert!(line.starts_with(NOT) && line.ends_with(STASH), "{line}");
    Ok(())
}

#[test]
fn keys_and_data_that_git_does_not_ignore_are_kept_apart_for_a_day_and_named() -> Tested {
    let top = fs::canonicalize(scratch::scratch("secret")?)?;
    let (root, data) = (top.join("project"), top.join("data"));
    project(&root)?;
    // A loose folder of all copies, as an older program or a hand made it.
    let all = data.join("hard-eng/unsaved");
    fs::create_dir_all(&all)?;
    fs::set_permissions(&all, fs::Permissions::from_mode(0o755))?;
    fs::write(root.join(".env"), "KEY=1\n")?;
    fs::write(root.join(".env.example"), "KEY=\n")?;
    // Code that reads the settings holds no value.
    fs::write(root.join(".env.ts"), "KEY\n")?;
    fs::write(root.join("a"), "tracked and changed\n")?;
    let reply = said(&root, &data, &claude(&root, "git clean -fd"))?.ok_or("silent")?;
    let line = reply["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .ok_or("no line")?;
    let folder = kept(Some(reply.clone()))?.ok_or("no folder")?;
    let secret = PathBuf::from(format!("{}-secret", shown(&folder)));
    let apart = shown(&secret);
    let end = format!(
        " Not ignored by Git, kept 1 day in {apart} (cp -RP {apart}/. {} takes them back): .env. Add them to .gitignore.",
        shown(&root)
    );
    assert!(line.ends_with(&end), "{line}");
    assert!(
        line.starts_with("Before this command, 3 unsaved files were copied to "),
        "{line}"
    );
    let (mut plain, mut apart) = (Vec::new(), Vec::new());
    files(&folder, Path::new(""), &mut plain)?;
    files(&secret, Path::new(""), &mut apart)?;
    assert_eq!(
        plain,
        [".env.example=KEY=", ".env.ts=KEY", "a=tracked and changed"]
    );
    assert_eq!(apart, [".env=KEY=1"]);
    assert_eq!(fs::metadata(&all)?.permissions().mode() & 0o777, 0o700);
    Ok(())
}

#[test]
fn a_link_in_place_of_the_folder_of_copies_gets_no_copy() -> Tested {
    let top = fs::canonicalize(scratch::scratch("linked")?)?;
    let (root, data, elsewhere) = (top.join("project"), top.join("data"), top.join("elsewhere"));
    project(&root)?;
    fs::create_dir_all(data.join("hard-eng"))?;
    fs::create_dir_all(&elsewhere)?;
    symlink(&elsewhere, data.join("hard-eng/unsaved"))?;
    fs::write(root.join("a"), "work\n")?;
    let reply = said(&root, &data, &claude(&root, "git reset --hard"))?.ok_or("silent")?;
    let line = reply["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .ok_or("no line")?;
    assert!(
        line.starts_with("The unsaved files were not copied: "),
        "{line}"
    );
    assert_eq!(fs::read_dir(&elsewhere)?.count(), 0);
    Ok(())
}

#[test]
fn a_copy_of_keys_alone_names_its_own_folder_and_a_data_folder_open_to_all_gets_none() -> Tested {
    let top = fs::canonicalize(scratch::scratch("keys-alone")?)?;
    let (root, data) = (top.join("project"), top.join("data"));
    project(&root)?;
    fs::write(root.join("id_rsa"), "private\n")?;
    let reply = said(&root, &data, &claude(&root, "git clean -fd"))?.ok_or("silent")?;
    let line = reply["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .ok_or("no line")?
        .to_owned();
    let folder = kept(Some(reply))?.ok_or("no folder")?;
    assert!(shown(&folder).ends_with("-secret"), "{line}");
    assert!(
        line.starts_with("Before this command, 1 unsaved file was copied to "),
        "{line}"
    );
    assert!(
        line.ends_with(" Not ignored by Git, kept 1 day: id_rsa. Add them to .gitignore."),
        "{line}"
    );
    let mut found = Vec::new();
    files(&folder, Path::new(""), &mut found)?;
    assert_eq!(found, ["id_rsa=private"]);
    // A data folder that is a link to another disk still gets copies.
    let own = data.join("hard-eng");
    let disk = top.join("disk");
    fs::rename(&own, &disk)?;
    symlink(&disk, &own)?;
    let reply = said(&root, &data, &claude(&root, "git clean -fd"))?.ok_or("silent")?;
    let line = reply["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .ok_or("no line")?
        .to_owned();
    assert!(
        line.starts_with("Before this command, 1 unsaved file was copied to "),
        "{line}"
    );
    fs::set_permissions(&disk, fs::Permissions::from_mode(0o777))?;
    let reply = said(&root, &data, &claude(&root, "git clean -fd"))?.ok_or("silent")?;
    let line = reply["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .ok_or("no line")?;
    assert!(
        line.starts_with("The unsaved files were not copied: others may write "),
        "{line}"
    );
    Ok(())
}
