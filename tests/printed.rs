//! The commands that the program prints, and its help.
mod command;
mod named;
mod scratch;
mod support;

use hard_eng::git::path_text;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const PROGRAM: &str = env!("CARGO_BIN_EXE_hard-eng");
const PINNED: &str = ".he/hard-eng";

fn said(out: &Output) -> String {
    let text =
        |bytes: &[u8]| String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| "no UTF-8".into());
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

/// Started by its path, as the launcher of a project does.
fn started(folder: &Path, data: &Path) -> Command {
    let mut command = Command::new(PROGRAM);
    command
        .current_dir(folder)
        .env("XDG_DATA_HOME", data)
        .env("PATH", "/usr/bin:/bin")
        .env_remove("CI")
        .env_remove("CLAUDE_PROJECT_DIR");
    command
}

fn hook(folder: &Path, data: &Path, input: &Value) -> Result<String, Box<dyn Error>> {
    let mut child = started(folder, data)
        .arg("hook")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or("stdin")?;
    stdin.write_all(input.to_string().as_bytes())?;
    drop(stdin);
    Ok(said(&child.wait_with_output()?))
}

/// A repository, with the launcher of a pinned program or without one.
fn project(name: &str, is_pinned: bool) -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let dir = scratch::scratch(name)?;
    let root = dir.join("my project");
    fs::create_dir_all(root.join("docs"))?;
    let git = |words: &[&str]| -> Tested {
        let mut command = hard_eng::work::tool_command(Path::new("git"), &root);
        let out = command.args(words).output()?;
        assert!(out.status.success(), "{}", said(&out));
        Ok(())
    };
    git(&["init", "-q", "-b", "main"])?;
    if is_pinned {
        write(&root, PINNED, "#!/bin/sh\n")?;
    }
    Ok((root, dir.join("data")))
}

/// The commands of a text that start with the bare name. The heading of a line (`hard-eng check: pass`) is none.
fn bare(text: &str, commands: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines() {
        for (at, _) in line.match_indices("hard-eng ") {
            let before = line.get(..at).and_then(|text| text.chars().next_back());
            let after = line.get(at + 9..).unwrap_or_default();
            let word: String = after
                .chars()
                .take_while(|letter| letter.is_ascii_alphanumeric() || *letter == '-')
                .collect();
            let is_start =
                before.is_some_and(|last| !last.is_alphanumeric() && !"/.-_".contains(last));
            if is_start && commands.contains(&word) {
                found.push(line.to_owned());
            }
        }
    }
    found
}

fn commands() -> Result<Vec<String>, Box<dyn Error>> {
    let out = Command::new(PROGRAM).arg("help").output()?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let text = String::from_utf8(out.stdout)?;
    let names: Vec<String> = text
        .lines()
        .filter_map(|line| {
            line.strip_prefix("  ")?
                .split(' ')
                .next()
                .map(str::to_owned)
        })
        .collect();
    assert!(names.len() > 30, "{text}");
    Ok(names)
}

#[test]
fn a_project_with_a_pinned_program_gets_only_commands_that_start_it() -> Tested {
    let (root, data) = project("printed-pinned", true)?;
    let names = commands()?;
    for (words, wanted) in [
        (&["tools", "path", "bun"][..], ".he/hard-eng tools install"),
        (&["check"], "usage: .he/hard-eng check --base"),
        (&["old"], "usage: .he/hard-eng old --base"),
        (&["learn", "--cause"], "usage: .he/hard-eng learn "),
        (&["merge"], "usage: .he/hard-eng merge --repo"),
        (
            &["read", "build"],
            "`.he/hard-eng check --base <commit> && .he/hard-eng verify",
        ),
        (&["help"], ".he/hard-eng help <command>"),
        (&["chekc"], "`.he/hard-eng check`"),
    ] {
        let text = said(&started(&root, &data).args(words).output()?);
        assert!(text.contains(wanted), "{words:?}: {text}");
        assert_eq!(bare(&text, &names), [""; 0], "{words:?}");
    }
    Ok(())
}

#[test]
fn the_place_of_the_program_fits_the_folder_that_the_command_is_typed_in() -> Tested {
    let (root, data) = project("printed-places", true)?;
    let below = said(&started(&root.join("docs"), &data).arg("check").output()?);
    assert!(below.contains("usage: ../.he/hard-eng check"), "{below}");
    let named = started(Path::new("/"), &data)
        .args(["old", "--root"])
        .arg(&root)
        .output()?;
    let place = format!("usage: '{}/.he/hard-eng' old ", path_text(&root)?);
    assert!(said(&named).contains(&place), "{}", said(&named));

    // With no launcher the words are those that started this run.
    let (root, data) = project("printed-unpinned", false)?;
    let typed = said(&started(&root, &data).arg("check").output()?);
    assert!(
        typed.contains(&format!("usage: {PROGRAM} check ")),
        "{typed}"
    );
    let by_name = named::named(PROGRAM)
        .arg("check")
        .current_dir(&root)
        .env("XDG_DATA_HOME", &data)
        .output()?;
    assert!(said(&by_name).contains("usage: hard-eng check "));
    Ok(())
}

#[test]
fn a_hook_answers_with_commands_that_start_the_program_of_the_project() -> Tested {
    let (root, data) = project("printed-hook", true)?;
    let names = commands()?;
    let input = |folder: &Path, event: &str| {
        json!({
            "session_id": "a", "transcript_path": "/none.jsonl", "cwd": folder,
            "hook_event_name": event, "source": "startup", "tool_name": "Bash",
            "tool_input": { "command": "gh pr merge 5 --squash" },
        })
    };
    for (folder, wanted) in [
        (root.clone(), "`.he/hard-eng merge --repo".to_owned()),
        (
            root.join("docs"),
            format!("`'{}/.he/hard-eng' merge --repo", path_text(&root)?),
        ),
    ] {
        write(&root, "AGENTS.md", "<!-- hard-eng:start -->\n")?;
        let text = hook(&folder, &data, &input(&folder, "PreToolUse"))?;
        let reply: Value = serde_json::from_str(&text)?;
        let reason = &reply["hookSpecificOutput"]["permissionDecisionReason"];
        let reason = reason.as_str().ok_or("no reason")?;
        assert!(reason.contains(&wanted), "{reason}");
        assert_eq!(bare(reason, &names), [""; 0]);
    }
    Ok(())
}

/// The files of a folder below this repository, with their texts.
fn texts(folder: &str) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    let mut found = Vec::new();
    let mut left = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join(folder)];
    while let Some(folder) = left.pop() {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                left.push(path);
            } else if path
                .extension()
                .is_some_and(|end| end == "rs" || end == "md")
            {
                found.push((path_text(&path)?.to_owned(), fs::read_to_string(&path)?));
            }
        }
    }
    assert!(!found.is_empty());
    Ok(found)
}

#[test]
fn no_text_leaves_the_program_past_the_one_place_that_writes_its_commands() -> Tested {
    for (name, text) in texts("src")? {
        for line in text.lines() {
            let is_raw = ["io::stdout()", "io::stderr()", "std::print", "std::eprint"]
                .iter()
                .any(|word| line.contains(word));
            // The macros themselves, the prints of a diff or a file, the output of a started script, and a writer
            // whose next line calls `told`.
            let is_known = name.ends_with("/lib.rs") && line.contains("start::told(")
                || name.ends_with("/lib.rs") && line.contains("() => ")
                || name.ends_with("/start.rs")
                || name.ends_with("/service_run.rs")
                || text.contains("write_all(crate::start::told(");
            assert!(!is_raw || is_known, "{name}: {line}");
        }
    }
    Ok(())
}

#[test]
fn each_command_that_a_message_names_exists() -> Tested {
    let names = commands()?;
    for (name, text) in [texts("src")?, texts("text")?].concat() {
        for (_, after) in text
            .match_indices("`hard-eng ")
            .map(|(at, start)| (at, text.get(at + start.len()..).unwrap_or_default()))
        {
            let word: String = after
                .chars()
                .take_while(|letter| letter.is_ascii_lowercase() || *letter == '-')
                .collect();
            let is_known = word.is_empty() || word == "help" || names.contains(&word);
            assert!(is_known, "{name}: `hard-eng {word}` is no command");
        }
    }
    Ok(())
}

#[test]
fn the_help_is_a_list_and_ends_with_success() -> Tested {
    for words in [&["help"][..], &["--help"], &["-h"]] {
        let out = command::program()?.args(words).output()?;
        assert_eq!(out.status.code(), Some(0), "{words:?}");
        assert!(out.stderr.is_empty(), "{}", said(&out));
        let text = String::from_utf8(out.stdout)?;
        assert!(text.lines().all(|line| line.len() <= 90), "{text}");
        for name in [
            "check", "old", "versions", "pin", "screen", "blocked", "stage",
        ] {
            let is_named = |line: &str| line.trim_start().starts_with(&format!("{name} "));
            assert!(text.lines().any(is_named), "no {name} in:\n{text}");
        }
    }
    let out = command::program()?.output()?;
    assert_eq!(out.status.code(), Some(2));
    assert!(said(&out).contains("\n  check "), "{}", said(&out));
    Ok(())
}

#[test]
fn the_help_of_each_command_shows_its_words_and_ends_with_success() -> Tested {
    for name in commands()? {
        for words in [["help", &name], [&name, "--help"]] {
            let out = command::program()?.args(words).output()?;
            assert_eq!(out.status.code(), Some(0), "{words:?}: {}", said(&out));
            let text = String::from_utf8(out.stdout)?;
            assert!(text.starts_with(&format!("{name}: ")), "{text}");
            assert!(
                text.contains(&format!("  hard-eng {name}")) || text.contains(&format!("|{name}")),
                "{text}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_mistyped_command_is_named_with_the_nearest_one() -> Tested {
    for (word, nearest) in [
        ("chekc", "The nearest one is `hard-eng check`."),
        ("verfy", "The nearest one is `hard-eng verify`."),
        ("zzzzzzz", "Next step: `hard-eng help` lists the commands."),
    ] {
        let out = command::program()?.args([word, "--base", "a"]).output()?;
        let text = said(&out);
        assert_eq!(out.status.code(), Some(2), "{text}");
        assert!(
            text.contains(&format!("there is no command {word}.")),
            "{text}"
        );
        assert!(text.contains(nearest), "{text}");
        assert!(text.len() < 300, "{text}");
    }
    let out = command::program()?.args(["tools", "list"]).output()?;
    assert_eq!(out.status.code(), Some(2));
    assert!(
        said(&out).starts_with("usage: hard-eng tools install"),
        "{}",
        said(&out)
    );
    Ok(())
}

#[test]
fn a_diff_and_a_file_are_shown_with_their_own_words() -> Tested {
    let (root, data) = project("printed-diff", true)?;
    let git = |words: &[&str]| -> Tested {
        let mut command = hard_eng::work::tool_command(Path::new("git"), &root);
        let out = command
            .args(["-c", "user.name=a", "-c", "user.email=a@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(words)
            .output()?;
        assert!(out.status.success(), "{}", said(&out));
        Ok(())
    };
    git(&["add", "-A"])?;
    git(&["commit", "-q", "-m", "a"])?;
    git(&["switch", "-q", "-c", "work"])?;
    write(&root, "run.sh", "echo `hard-eng check --base a`\n")?;
    git(&["add", "-A"])?;
    git(&["commit", "-q", "-m", "b"])?;
    let out = started(&root, &data)
        .args(["review", "--base", "main"])
        .output()?;
    let brief = said(&out);
    assert!(brief.contains("+echo `hard-eng check --base a`"), "{brief}");
    assert!(
        brief.contains("runs `.he/hard-eng review --base main --reply"),
        "{brief}"
    );
    assert!(
        brief.contains("`.he/hard-eng blocked --base main"),
        "{brief}"
    );
    Ok(())
}
