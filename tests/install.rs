mod scratch;
mod support;

use hard_eng::install::{END, START, marked_block};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

type Tested = Result<(), Box<dyn Error>>;

const RECORD: &str = "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it.";

fn usage_words() -> Result<BTreeSet<String>, Box<dyn Error>> {
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng")).output()?;
    let usage = String::from_utf8(out.stderr)?;
    let forms = usage
        .trim()
        .strip_prefix("usage: hard-eng ")
        .ok_or("the binary printed no usage line")?;
    Ok(forms
        .split(" | ")
        .filter_map(|form| form.split(' ').next())
        .flat_map(|first| first.split('|'))
        .filter(|word| !word.starts_with('-'))
        .map(str::to_owned)
        .collect())
}

fn block_words() -> BTreeSet<String> {
    marked_block()
        .split("`hard-eng ")
        .skip(1)
        .filter_map(|rest| rest.split([' ', '`']).next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_marked_block_is_under_two_kilobytes() {
    let block = marked_block();
    assert!(block.len() < 2048, "{} bytes", block.len());
}

#[test]
fn the_record_sentence_and_its_three_actions_share_one_line() -> Tested {
    let block = marked_block();
    let line = block
        .lines()
        .find(|line| line.contains(RECORD))
        .ok_or("the block lacks the record sentence")?;
    for action in [
        "fix faults at their cause",
        "merge copies of that code",
        "move code to its owner",
        "one commit each",
    ] {
        assert!(line.contains(action), "the record line lacks {action:?}");
    }
    Ok(())
}

#[test]
fn the_block_names_each_command_of_the_usage_and_no_other() -> Tested {
    let usage = usage_words()?;
    assert!(usage.contains("check"), "usage words: {usage:?}");
    assert_eq!(block_words(), usage);
    Ok(())
}

#[derive(Debug, PartialEq)]
enum Entry {
    Folder,
    File(Vec<u8>),
    Link(PathBuf),
}

fn walk(root: &Path, at: &Path, tree: &mut BTreeMap<PathBuf, Entry>) -> Tested {
    for item in fs::read_dir(at)? {
        let path = item?.path();
        let kind = fs::symlink_metadata(&path)?.file_type();
        let entry = if kind.is_symlink() {
            Entry::Link(fs::read_link(&path)?)
        } else if kind.is_dir() {
            walk(root, &path, tree)?;
            Entry::Folder
        } else {
            Entry::File(fs::read(&path)?)
        };
        tree.insert(path.strip_prefix(root)?.to_path_buf(), entry);
    }
    Ok(())
}

fn tree(root: &Path) -> Result<BTreeMap<PathBuf, Entry>, Box<dyn Error>> {
    let mut found = BTreeMap::new();
    walk(root, root, &mut found)?;
    Ok(found)
}

fn install(root: &Path) -> Result<Output, Box<dyn Error>> {
    Ok(Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["install", "--root"])
        .arg(root)
        .output()?)
}

fn installed(root: &Path) -> Result<String, Box<dyn Error>> {
    let out = install(root)?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(0), "stderr: {said}");
    Ok(String::from_utf8(out.stdout)?)
}

fn refused(root: &Path, case: &str) -> Result<String, Box<dyn Error>> {
    refused_at(root, root, case)
}

fn refused_at(given: &Path, root: &Path, case: &str) -> Result<String, Box<dyn Error>> {
    let before = tree(root)?;
    let out = install(given)?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{case}: stderr: {said}");
    assert!(said.starts_with("hard-eng: "), "{case}: {said}");
    let next = said
        .split_once("Next step: ")
        .map(|(_, next)| next.trim())
        .ok_or_else(|| format!("{case}: no next step in {said:?}"))?;
    assert!(next.len() > 10, "{case}: {said}");
    assert!(out.stdout.is_empty(), "{case}");
    assert_eq!(tree(root)?, before, "{case}: a refusal changed a file");
    Ok(said)
}

fn printed_command(said: &str) -> Result<&str, Box<dyn Error>> {
    Ok(said
        .split_once("then run `")
        .and_then(|(_, rest)| rest.split_once("` again."))
        .map(|(command, _)| command)
        .ok_or_else(|| format!("no command to run again in {said:?}"))?)
}

fn follow(said: &str, root: &Path) -> Result<String, Box<dyn Error>> {
    let command = printed_command(said)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("root name")?;
    let elsewhere = scratch::scratch(&format!("{name}-elsewhere"))?;
    let bin = Path::new(env!("CARGO_BIN_EXE_hard-eng"))
        .parent()
        .ok_or("binary folder")?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let search = std::env::join_paths(
        std::iter::once(bin.to_path_buf()).chain(std::env::split_paths(&path)),
    )?;
    let out = Command::new("sh")
        .args(["-c", command])
        .current_dir(&elsewhere)
        .env("PATH", search)
        .output()?;
    let stderr = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(0), "{command}: {stderr}");
    assert!(tree(&elsewhere)?.is_empty(), "{command} wrote elsewhere");
    Ok(String::from_utf8(out.stdout)?)
}

fn read(root: &Path, name: &str) -> Result<String, Box<dyn Error>> {
    Ok(fs::read_to_string(root.join(name))?)
}

const OVERRIDE_BLOCK: &str = "<!-- hard-eng:start -->\nRead and follow [shared instructions](AGENTS.md) before repository work.\n<!-- hard-eng:end -->\n";

#[test]
fn install_creates_agents_md_as_the_marked_block_alone() -> Tested {
    let root = scratch::scratch("install-new")?;
    let said = installed(&root)?;
    assert_eq!(read(&root, "AGENTS.md")?, marked_block());
    assert_eq!(said.trim(), "hard-eng install: wrote AGENTS.md");
    let here = scratch::scratch("install-new-here")?;
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .arg("install")
        .current_dir(&here)
        .output()?;
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(read(&here, "AGENTS.md")?, marked_block());
    Ok(())
}

#[test]
fn install_puts_the_block_above_the_project_lines_and_keeps_their_bytes() -> Tested {
    let root = scratch::scratch("install-own-lines")?;
    let own = "# Project rules\r\n\r\n- keep this line\n\n\nlast line with no end";
    support::write(&root, "AGENTS.md", own)?;
    installed(&root)?;
    assert_eq!(
        read(&root, "AGENTS.md")?,
        format!("{}\n{own}", marked_block())
    );
    Ok(())
}

#[test]
fn install_replaces_an_old_block_in_place_and_keeps_the_project_lines() -> Tested {
    let root = scratch::scratch("install-old-block")?;
    let own = "\n# Project rules\n- keep this line\n";
    support::write(
        &root,
        "AGENTS.md",
        &format!("{START}\nan older block body\nwith two lines\n{END}\n{own}"),
    )?;
    installed(&root)?;
    let after = read(&root, "AGENTS.md")?;
    assert_eq!(after, format!("{}{own}", marked_block()));
    assert_eq!(after.matches(START).count(), 1);
    assert_eq!(after.matches(END).count(), 1);
    Ok(())
}

#[test]
fn a_second_install_writes_nothing() -> Tested {
    let root = scratch::scratch("install-twice")?;
    support::write(&root, "AGENTS.md", "own line\n")?;
    support::write(&root, "AGENTS.override.md", "own override line\n")?;
    installed(&root)?;
    let first: Vec<_> = ["AGENTS.md", "AGENTS.override.md"]
        .iter()
        .map(|name| fs::metadata(root.join(name)))
        .collect::<Result<_, _>>()?;
    let said = installed(&root)?;
    assert_eq!(said.trim(), "hard-eng install: unchanged");
    for (name, before) in ["AGENTS.md", "AGENTS.override.md"].iter().zip(first) {
        let after = fs::metadata(root.join(name))?;
        assert_eq!(after.ino(), before.ino(), "{name}");
        assert_eq!(after.modified()?, before.modified()?, "{name}");
    }
    Ok(())
}

#[test]
fn install_changes_no_file_but_the_two_rule_files() -> Tested {
    let root = scratch::scratch("install-nothing-else")?;
    for (name, text) in [
        ("AGENTS.md", "own line\n"),
        ("AGENTS.override.md", "own override line\n"),
        ("README.md", "readme\n"),
        ("src/main.rs", "fn main() {}\n"),
        (".claude/settings.json", "{}\n"),
        (".codex/config.toml", "\n"),
        (".agents/skills/own/SKILL.md", "own skill\n"),
        ("nested/AGENTS.md", "nested rules\n"),
    ] {
        support::write(&root, name, text)?;
    }
    let mut before = tree(&root)?;
    installed(&root)?;
    let mut after = tree(&root)?;
    for name in ["AGENTS.md", "AGENTS.override.md"] {
        assert_ne!(
            before.remove(Path::new(name)),
            after.remove(Path::new(name))
        );
    }
    assert_eq!(after, before);
    Ok(())
}

#[test]
fn an_existing_override_gets_the_one_line_block_and_keeps_its_lines() -> Tested {
    let root = scratch::scratch("install-override")?;
    let own = "# Local override\n- own rule\n";
    support::write(&root, "AGENTS.override.md", own)?;
    installed(&root)?;
    assert_eq!(
        read(&root, "AGENTS.override.md")?,
        format!("{OVERRIDE_BLOCK}\n{own}")
    );
    Ok(())
}

#[test]
fn install_creates_no_override_file() -> Tested {
    let root = scratch::scratch("install-no-override")?;
    installed(&root)?;
    assert!(!root.join("AGENTS.override.md").exists());
    Ok(())
}

fn planted_texts() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "two start markers",
            format!("{START}\nbody\n{END}\n\n{START}\nmore\n").into_bytes(),
        ),
        (
            "two end markers",
            format!("{START}\nbody\n{END}\n\n{END}\n").into_bytes(),
        ),
        (
            "a start marker with no end marker",
            format!("{START}\nbody\n\nown line\n").into_bytes(),
        ),
        (
            "an end marker with no start marker",
            format!("own line\n{END}\n").into_bytes(),
        ),
        (
            "an end marker before the start marker",
            format!("{END}\nown line\n{START}\n").into_bytes(),
        ),
        (
            "a marker pair below line 1",
            format!("# Own\n\n{START}\nbody\n{END}\n").into_bytes(),
        ),
        (
            "other text on the start marker line",
            format!("{START} own words\nbody\n{END}\n").into_bytes(),
        ),
        (
            "other text on the end marker line",
            format!("{START}\nbody {END}\nown line\n").into_bytes(),
        ),
        ("text that is not UTF-8", b"own \xff\xfe line\n".to_vec()),
    ]
}

#[test]
fn each_planted_agents_md_is_refused_with_a_next_step() -> Tested {
    for (case, bytes) in planted_texts() {
        let root = scratch::scratch("install-planted-agents")?;
        support::write(&root, "AGENTS.override.md", "own override line\n")?;
        fs::write(root.join("AGENTS.md"), bytes)?;
        refused(&root, case)?;
    }
    Ok(())
}

#[test]
fn each_planted_override_is_refused_before_agents_md_is_written() -> Tested {
    for (case, bytes) in planted_texts() {
        let root = scratch::scratch("install-planted-override")?;
        fs::write(root.join("AGENTS.override.md"), bytes)?;
        refused(&root, case)?;
    }
    Ok(())
}

#[test]
fn a_root_that_is_not_a_folder_is_refused() -> Tested {
    let root = scratch::scratch("install-root-file")?;
    support::write(&root, "file", "text\n")?;
    refused_at(&root.join("file"), &root, "a file as the root")?;
    refused_at(&root.join("missing"), &root, "a missing root")?;
    Ok(())
}

#[test]
fn a_rule_file_that_is_a_folder_is_refused() -> Tested {
    for name in ["AGENTS.md", "AGENTS.override.md"] {
        let root = scratch::scratch("install-folder")?;
        fs::create_dir(root.join(name))?;
        refused(&root, &format!("{name} as a folder"))?;
    }
    Ok(())
}

#[test]
fn a_linked_rule_file_is_refused_and_the_link_stays() -> Tested {
    for name in ["AGENTS.md", "AGENTS.override.md"] {
        for (case, target) in [
            ("a live link", "elsewhere.md"),
            ("a dangling link", "missing.md"),
        ] {
            let root = scratch::scratch("install-linked")?;
            support::write(&root, "elsewhere.md", "own lines\n")?;
            symlink(target, root.join(name))?;
            let said = refused(&root, &format!("{name} as {case}"))?;
            assert!(said.contains(name), "{said}");
        }
    }
    Ok(())
}

#[test]
fn a_rewritten_rule_file_keeps_its_mode() -> Tested {
    let root = scratch::scratch("install-mode")?;
    for name in ["AGENTS.md", "AGENTS.override.md"] {
        support::write(&root, name, "own line\n")?;
        fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o640))?;
    }
    installed(&root)?;
    for name in ["AGENTS.md", "AGENTS.override.md"] {
        assert_eq!(
            fs::metadata(root.join(name))?.mode() & 0o777,
            0o640,
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn a_claude_pointer_file_passes_and_stays() -> Tested {
    let root = scratch::scratch("install-claude-pointer")?;
    support::write(&root, "CLAUDE.md", "@AGENTS.md\n")?;
    support::write(&root, "CLAUDE.local.md", "@AGENTS.md")?;
    support::write(&root, ".claude/CLAUDE.md", "@../AGENTS.md\n")?;
    let before = tree(&root)?;
    installed(&root)?;
    let mut after = tree(&root)?;
    assert!(after.remove(Path::new("AGENTS.md")).is_some());
    assert_eq!(after, before);
    Ok(())
}

#[test]
fn a_claude_file_with_other_text_is_refused() -> Tested {
    for (name, text) in [
        ("CLAUDE.md", "# Own rules\n- keep tests green\n"),
        (".claude/CLAUDE.md", "# Own rules\n"),
        ("CLAUDE.local.md", "# Own rules\n"),
        ("CLAUDE.md", ""),
        ("CLAUDE.md", "@AGENTS.md\n- one more rule\n"),
        (".claude/CLAUDE.md", "@AGENTS.md\n"),
    ] {
        let root = scratch::scratch("install-claude-text")?;
        support::write(&root, "AGENTS.md", "own line\n")?;
        support::write(&root, name, text)?;
        let said = refused(&root, &format!("{name} with {text:?}"))?;
        assert!(said.contains(name), "{said}");
    }
    Ok(())
}

#[test]
fn a_linked_claude_file_is_refused() -> Tested {
    let root = scratch::scratch("install-claude-link")?;
    support::write(&root, "AGENTS.md", "own line\n")?;
    symlink("AGENTS.md", root.join("CLAUDE.md"))?;
    refused(&root, "CLAUDE.md as a link")?;
    Ok(())
}

#[test]
fn following_the_utf8_advice_and_the_printed_command_installs() -> Tested {
    let root = scratch::scratch("install-follow-utf8")?;
    fs::write(root.join("AGENTS.md"), b"own \xff line\n")?;
    let said = refused(&root, "text that is not UTF-8")?;
    assert!(
        printed_command(&said)?.contains("--root"),
        "the retry drops --root: {said}"
    );
    support::write(&root, "AGENTS.md", "own line\n")?;
    follow(&said, &root)?;
    assert_eq!(
        read(&root, "AGENTS.md")?,
        format!("{}\nown line\n", marked_block())
    );
    Ok(())
}

#[test]
fn following_the_folder_advice_and_the_printed_command_installs() -> Tested {
    let root = scratch::scratch("install-follow-folder")?;
    support::write(&root, "AGENTS.md/kept.md", "own file\n")?;
    let said = refused(&root, "AGENTS.md as a folder")?;
    fs::rename(root.join("AGENTS.md"), root.join("rules"))?;
    follow(&said, &root)?;
    assert_eq!(read(&root, "AGENTS.md")?, marked_block());
    assert_eq!(read(&root, "rules/kept.md")?, "own file\n");
    Ok(())
}

#[test]
fn following_the_link_advice_and_the_printed_command_installs() -> Tested {
    for name in ["AGENTS.md", "AGENTS.override.md"] {
        let root = scratch::scratch("install-follow-link")?;
        support::write(&root, "shared.md", "own lines\n")?;
        symlink("shared.md", root.join(name))?;
        let said = refused(&root, &format!("{name} as a link"))?;
        fs::remove_file(root.join(name))?;
        fs::copy(root.join("shared.md"), root.join(name))?;
        follow(&said, &root)?;
        assert!(read(&root, name)?.ends_with("\nown lines\n"), "{name}");
        assert_eq!(read(&root, "shared.md")?, "own lines\n");
    }
    Ok(())
}

#[test]
fn a_refusal_without_a_root_prints_the_plain_command() -> Tested {
    let root = scratch::scratch("install-plain-retry")?;
    fs::write(root.join("AGENTS.md"), b"own \xff line\n")?;
    let out = Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .arg("install")
        .current_dir(&root)
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(printed_command(&said)?, "hard-eng install");
    Ok(())
}
