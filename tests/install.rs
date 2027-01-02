mod named;
mod scratch;
mod support;
mod ws;

use hard_eng::install::{START, marked_block};
use hard_eng::jobs;
use hard_eng::work::tool_command;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

type Tested = Result<(), Box<dyn Error>>;

const END: &str = "<!-- hard-eng:end -->";

fn owned(body: &str) -> String {
    let words: Vec<&str> = body.split_whitespace().collect();
    let digest: String = Sha256::digest(words.join(" ").as_bytes())
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{START}\n{body}<!-- hard-eng:end sha256:{digest} -->\n")
}

const RECORD: &str = "This codebase is yours: what it's for and how it's built are your call, and you'll keep building on it.";

fn usage_line() -> Result<String, Box<dyn Error>> {
    let [everyday, whole, ..] = hard_eng::cli::usages();
    Ok(format!("{everyday} | {whole}"))
}

fn required(form: &str) -> String {
    let mut depth = 0_u32;
    let kept: String = form
        .chars()
        .filter(|c| {
            match c {
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                _ => return depth == 0,
            }
            false
        })
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn usage_forms(usage: &str) -> BTreeSet<String> {
    let forms = usage
        .trim()
        .strip_prefix("usage: hard-eng ")
        .unwrap_or_default();
    forms
        .split(" | ")
        .map(required)
        .filter(|form| !form.starts_with('-'))
        .flat_map(|form| {
            let (words, rest) = form.split_once(' ').unwrap_or((form.as_str(), ""));
            words
                .split('|')
                .map(|word| format!("{word} {rest}").trim().to_owned())
                .collect::<Vec<_>>()
        })
        .collect()
}

fn block_forms(block: &str) -> BTreeSet<String> {
    block
        .split("`hard-eng ")
        .skip(1)
        .filter_map(|rest| rest.split_once('`'))
        .map(|(form, _)| required(form))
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

/// The block names what each change needs. `hard-eng help` names every command.
#[test]
fn the_block_names_only_commands_of_the_usage_and_the_everyday_ones_with_their_arguments() -> Tested
{
    let usage = usage_forms(&usage_line()?);
    let block = block_forms(&marked_block());
    for form in [
        "check --base <commit>",
        "verify --base <commit>",
        "format --base <commit>",
    ] {
        assert!(usage.contains(form) && block.contains(form), "{form}");
    }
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

/// The word of the texts for each part of `check`, with the jobs that it stands for.
const CHECK_WORDS: [(&str, &[&str]); 13] = [
    (
        "format",
        &[jobs::FORMAT, jobs::PY_FORMAT, jobs::DART_FORMAT],
    ),
    ("lint", &[jobs::LINT, jobs::PY_LINT, jobs::DART_LINT]),
    (
        "types",
        &[jobs::TYPES, jobs::PY_TYPES, jobs::DENO_TYPES, jobs::ANALYZE],
    ),
    ("switch-offs", &[jobs::SWITCH_OFFS]),
    ("rules", &[jobs::OWN_RULES, jobs::RISKY_CODE]),
    ("secrets", &[jobs::SECRETS]),
    ("packages", &[jobs::PACKAGES]),
    (
        "dead code",
        &[jobs::DEAD_CODE, jobs::DART_DEAD_CODE, jobs::PY_WHOLE],
    ),
    ("React", &[jobs::REACT]),
    ("design", &[jobs::DESIGN]),
    ("workflows", &[jobs::WORKFLOWS]),
    ("shell", &[jobs::SHELL]),
    ("styles", &[jobs::STYLES]),
];

#[test]
fn the_parts_of_check_that_the_block_lists_are_the_parts_that_it_has() -> Tested {
    let has: BTreeSet<&str> = jobs::ALL
        .into_iter()
        .filter(|job| jobs::host_job(job) == Some(jobs::CHECK_HOST))
        .collect();
    let of_words = CHECK_WORDS.iter().flat_map(|(_, of)| of.iter().copied());
    assert_eq!(of_words.collect::<BTreeSet<_>>(), has);
    let words: BTreeSet<&str> = CHECK_WORDS.iter().map(|(word, _)| *word).collect();
    let block = marked_block();
    let line = block
        .lines()
        .find(|line| line.contains("`hard-eng check "))
        .ok_or("check line")?;
    let (_, rest) = line.split_once("format, ").ok_or(line)?;
    let list = rest.split('.').next().unwrap_or_default();
    let list = list.split(", by the kind").next().unwrap_or_default();
    let listed: BTreeSet<&str> = ["format"].into_iter().chain(list.split(", ")).collect();
    assert_eq!(listed, words, "{line}");
    Ok(())
}

/// The two hook files with one form.
const HOOK_FILES: [&str; 2] = [".claude/settings.json", ".codex/hooks.json"];
const ANTIGRAVITY: &str = ".agents/hooks.json";

/// The tree without the hook files and the starter files, and without a folder that holds only one of them.
fn tree_beside_hooks(root: &Path) -> Result<BTreeMap<PathBuf, Entry>, Box<dyn Error>> {
    let mut found = tree(root)?;
    let written = [".codex/rules/hard-eng.rules", STYLE, ".worktreeinclude"]
        .into_iter()
        .chain(HOOK_FILES);
    for name in written.chain([ANTIGRAVITY]) {
        let path = Path::new(name);
        found.remove(path);
        let folder = path.parent().ok_or("a hook file has a folder")?;
        if !found.keys().any(|at| at.parent() == Some(folder)) {
            found.remove(folder);
        }
    }
    Ok(found)
}

fn install(root: &Path) -> Result<Output, Box<dyn Error>> {
    Ok(named::named(env!("CARGO_BIN_EXE_hard-eng"))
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

fn binary_path() -> Result<std::ffi::OsString, Box<dyn Error>> {
    let bin = Path::new(env!("CARGO_BIN_EXE_hard-eng"))
        .parent()
        .ok_or("binary folder")?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    Ok(std::env::join_paths(
        std::iter::once(bin.to_path_buf()).chain(std::env::split_paths(&path)),
    )?)
}

const FOLLOW_LIMIT: std::time::Duration = std::time::Duration::from_secs(120);

fn follow(said: &str, root: &Path) -> Result<String, Box<dyn Error>> {
    follow_within(said, root, FOLLOW_LIMIT)
}

fn follow_within(
    said: &str,
    root: &Path,
    limit: std::time::Duration,
) -> Result<String, Box<dyn Error>> {
    use std::os::unix::process::CommandExt;
    let command = printed_command(said)?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("root name")?;
    let mut held = Held {
        child: None,
        folder: scratch::scratch(&format!("{name}-elsewhere"))?,
    };
    let search = binary_path()?;
    held.child = Some(
        Command::new("sh")
            .args(["-c", command])
            .current_dir(&held.folder)
            .env("PATH", search)
            .process_group(0)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?,
    );
    let out = held.ended(limit, &format!("the printed command `{command}`"))?;
    let stderr = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(0), "{command}: {stderr}");
    assert!(tree(&held.folder)?.is_empty(), "{command} wrote elsewhere");
    Ok(String::from_utf8(out.stdout)?)
}

fn read(root: &Path, name: &str) -> Result<String, Box<dyn Error>> {
    Ok(fs::read_to_string(root.join(name))?)
}

fn override_block() -> String {
    owned("Read and follow [shared instructions](AGENTS.md) before repository work.\n")
        .replace('\n', "\n\n")
        .replace("-->\n\n", "-->\n")
        .replacen(START, &format!("{START}\n"), 1)
}

#[test]
fn install_names_the_settings_of_this_machine_that_turn_the_hooks_off() -> Tested {
    let root = scratch::scratch("install-silent")?;
    let git = |args: &[&str]| tool_command(Path::new("git"), &root).args(args).status();
    assert!(git(&["init", "-q"])?.success());
    let own = ".claude/settings.local.json";
    support::write(&root, own, "{ \"disableAllHooks\": false }")?;
    assert!(!installed(&root)?.contains(own));
    support::write(&root, own, "{ \"disableAllHooks\": true }")?;
    for _ in 0..2 {
        let said = installed(&root)?;
        assert!(said.contains(own), "{said}");
    }
    Ok(())
}

#[test]
fn install_creates_agents_md_as_the_marked_block_alone() -> Tested {
    let root = scratch::scratch("install-new")?;
    let said = installed(&root)?;
    assert_eq!(read(&root, "AGENTS.md")?, marked_block());
    assert_eq!(
        said,
        "hard-eng install: wrote AGENTS.md, .claude/settings.json, .codex/hooks.json, .codex/rules/hard-eng.rules, .agents/hooks.json, .claude/output-styles/plain-ste.md, .worktreeinclude\nCommit the files that it wrote, so that each clone and each worktree has them.\nCodex skips the new hooks until the person trusts them. Ask the person to open /hooks in Codex in this project.\n"
    );
    let here = scratch::scratch("install-new-here")?;
    let out = named::named(env!("CARGO_BIN_EXE_hard-eng"))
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
        &format!("{}{own}", owned("an older block body\nwith two lines\n")),
    )?;
    installed(&root)?;
    let after = read(&root, "AGENTS.md")?;
    assert_eq!(after, format!("{}{own}", marked_block()));
    assert_eq!(after.matches(START).count(), 1);
    assert_eq!(after.matches("<!-- hard-eng:end").count(), 1);
    assert_eq!(installed(&root)?.trim(), "hard-eng install: unchanged");
    Ok(())
}

/// The choices at each place of a pattern, and the decision.
type CodexRule = (Vec<Vec<String>>, String);

fn codex_rules(text: &str) -> Result<Vec<CodexRule>, Box<dyn Error>> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&tree_sitter_python::LANGUAGE.into())?;
    let tree = parser.parse(text, None).ok_or("no tree")?;
    assert!(!tree.root_node().has_error(), "{text}");
    let mut rules = Vec::new();
    for statement in tree.root_node().named_children(&mut tree.walk()) {
        let call = statement.named_child(0).ok_or("no call")?;
        let called = call.child_by_field_name("function").ok_or("no name")?;
        assert_eq!(called.utf8_text(text.as_bytes())?, "prefix_rule");
        let arguments = call.child_by_field_name("arguments").ok_or("no list")?;
        let mut pattern = Vec::new();
        let mut decision = String::new();
        for argument in arguments.named_children(&mut arguments.walk()) {
            let name = argument.child_by_field_name("name").ok_or("no key")?;
            let value = argument.child_by_field_name("value").ok_or("no value")?;
            let value: Value = serde_json::from_str(value.utf8_text(text.as_bytes())?)?;
            match name.utf8_text(text.as_bytes())? {
                "pattern" => {
                    for token in value.as_array().ok_or("pattern is no list")? {
                        let choices = token.as_array().cloned();
                        let choices = choices.unwrap_or_else(|| vec![token.clone()]);
                        let choices = choices.iter().map(|one| one.as_str().map(str::to_owned));
                        pattern.push(choices.collect::<Option<_>>().ok_or("no word")?);
                    }
                }
                "decision" => value.as_str().ok_or("no word")?.clone_into(&mut decision),
                _ => {}
            }
        }
        rules.push((pattern, decision));
    }
    Ok(rules)
}

#[test]
fn install_makes_codex_refuse_the_ways_around_before_its_hooks_are_trusted() -> Tested {
    let root = scratch::scratch("install-codex-rules")?;
    installed(&root)?;
    let written = fs::read_to_string(root.join(".codex/rules/hard-eng.rules"));
    assert!(written.is_ok(), "install wrote no Codex rules: {written:?}");
    let rules = codex_rules(&written?)?;
    for (command, is_refused) in [
        ("gh pr merge 12 --squash", true),
        ("git push --no-verify origin x", true),
        ("git commit --no-verify -m x", true),
        ("git commit -n -m x", true),
        ("git commit -nm x", true),
        ("git commit -anm x", true),
        ("git push origin --no-verify", true),
        ("git push -u origin --no-verify", true),
        ("git push --force-with-lease --no-verify", true),
        ("git push -f --no-verify", true),
        ("git commit --amend --no-verify", true),
        ("git commit -a -n -m x", true),
        ("git commit -nam x", true),
        ("git commit --amend -m x", false),
        ("git push -f origin x", false),
        ("git -c core.hooksPath=/dev/null push", true),
        ("git -c core.hooksPath= push", true),
        ("env git push --no-verify x", true),
        ("command gh pr merge 1", true),
        ("exec git commit -n -m x", true),
        ("xargs git -c core.hooksPath=/dev/null push", true),
        ("glab mr merge 3", true),
        ("env glab mr accept 3", true),
        ("env git push origin x", false),
        ("glab mr view 3", false),
        ("git push origin x", false),
        ("git push -n origin x", false),
        ("git commit -m x", false),
        ("git -c core.pager=cat log", false),
        ("gh pr view 12", false),
    ] {
        let words: Vec<&str> = command.split(' ').collect();
        let is_found = rules.iter().any(|(pattern, decision)| {
            decision == "forbidden"
                && pattern.len() <= words.len()
                && pattern
                    .iter()
                    .zip(&words)
                    .all(|(choices, word)| choices.iter().any(|one| one == word))
        });
        assert_eq!(is_found, is_refused, "{command}");
    }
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
fn install_changes_no_file_but_the_two_rule_files_and_the_hook_files() -> Tested {
    let root = scratch::scratch("install-nothing-else")?;
    for (name, text) in [
        ("AGENTS.md", "own line\n"),
        ("AGENTS.override.md", "own override line\n"),
        ("README.md", "readme\n"),
        ("src/main.rs", "fn main() {}\n"),
        (".claude/settings.json", "{}\n"),
        (".codex/config.toml", "\n"),
        (
            ".mcp.json",
            "{\"mcpServers\": {\"a\": {\"command\": \"npx\", \"args\": [\"-y\", \"b\"]}}}\n",
        ),
        (".agents/skills/own/SKILL.md", "own skill\n"),
        ("nested/AGENTS.md", "nested rules\n"),
    ] {
        support::write(&root, name, text)?;
    }
    let mut before = tree(&root)?;
    installed(&root)?;
    let mut after = tree(&root)?;
    for name in ["AGENTS.md", "AGENTS.override.md"]
        .iter()
        .chain(&HOOK_FILES)
        .chain([
            &ANTIGRAVITY,
            &".codex/rules/hard-eng.rules",
            &STYLE,
            &".worktreeinclude",
        ])
    {
        assert_ne!(
            before.remove(Path::new(name)),
            after.remove(Path::new(name))
        );
    }
    assert!(after.remove(Path::new(".codex/rules")).is_some());
    assert_eq!(
        after.remove(Path::new(".claude/output-styles")),
        Some(Entry::Folder)
    );
    assert_eq!(after, before);
    Ok(())
}

#[test]
fn a_reply_style_that_is_left_out_is_not_selected() -> Tested {
    for is_link in [true, false] {
        let root = scratch::scratch(&format!("install-style-left-{is_link}"))?;
        if is_link {
            support::write(&root, "shared/keep.md", "kept\n")?;
            fs::create_dir_all(root.join(".claude"))?;
            symlink("../shared", root.join(".claude/output-styles"))?;
        } else {
            support::write(&root, ".claude/output-styles", "own\n")?;
        }
        installed(&root)?;
        let settings = read(&root, ".claude/settings.json")?;
        assert!(!settings.contains("outputStyle"), "{settings}");
        let second = installed(&root)?;
        assert!(second.contains("unchanged"), "{second}");
    }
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
        format!("{}\n{own}", override_block())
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
    let mut after = tree_beside_hooks(&root)?;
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
    let out = named::named(env!("CARGO_BIN_EXE_hard-eng"))
        .arg("install")
        .current_dir(&root)
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(printed_command(&said)?, "hard-eng install");
    Ok(())
}

fn refused_then_followed(
    name: &str,
    planted: &str,
    edited: &str,
    case: &str,
) -> Result<String, Box<dyn Error>> {
    let root = scratch::scratch(&format!("install-advice-{}", case.replace(' ', "-")))?;
    support::write(&root, name, planted)?;
    let said = refused(&root, case)?;
    support::write(&root, name, edited)?;
    follow(&said, &root)?;
    let after = read(&root, name)?;
    assert_eq!(
        installed(&root)?.trim(),
        "hard-eng install: unchanged",
        "{case}"
    );
    Ok(after)
}

#[test]
fn an_old_block_with_crlf_marker_lines_is_replaced_and_the_bytes_after_it_stay() -> Tested {
    let root = scratch::scratch("install-crlf")?;
    let body = "old line\r\n";
    let old = owned(body).replace("\n", "\r\n").replace("\r\r\n", "\r\n");
    support::write(&root, "AGENTS.md", &format!("{old}\r\n# Own\r\nrule\r\n"))?;
    installed(&root)?;
    assert_eq!(
        read(&root, "AGENTS.md")?,
        format!("{}\r\n# Own\r\nrule\r\n", marked_block())
    );
    assert_eq!(installed(&root)?.trim(), "hard-eng install: unchanged");
    Ok(())
}

#[test]
fn a_replaced_block_gets_one_blank_line_before_the_project_text() -> Tested {
    for (name, block) in [
        ("AGENTS.md", marked_block()),
        ("AGENTS.override.md", override_block()),
    ] {
        let root = scratch::scratch("install-no-blank")?;
        support::write(&root, name, &format!("{}# Own\n", owned("old\n")))?;
        installed(&root)?;
        assert_eq!(read(&root, name)?, format!("{block}\n# Own\n"), "{name}");
        assert_eq!(installed(&root)?.trim(), "hard-eng install: unchanged");
    }
    Ok(())
}

/// Formatters set one blank line between a comment, a paragraph and a list.
#[test]
fn the_block_has_the_blank_lines_of_a_formatter_and_other_line_ends_do_not_stop_install() -> Tested
{
    for block in [marked_block(), override_block()] {
        let parts: Vec<&str> = block.trim_end().split("\n\n").collect();
        assert_eq!(parts.first(), Some(&START), "{block}");
        assert!(
            parts
                .last()
                .is_some_and(|last| last.starts_with("<!-- hard-eng:end sha256:")),
            "{block}"
        );
        for part in parts {
            let items = part.lines().filter(|line| line.starts_with("- ")).count();
            assert!([0, part.lines().count()].contains(&items), "{part}");
        }
    }
    let own = "\n# Own\n\n- mine\n";
    for (name, block) in [
        ("AGENTS.md", marked_block()),
        ("AGENTS.override.md", override_block()),
    ] {
        for other in [
            block.replace("\n\n", "\n"),
            block.replace('\n', "\n\n"),
            block
                .replace(" before ", "\nbefore ")
                .replace(" package.json ", "\n  package.json "),
        ] {
            let root = scratch::scratch("install-blank-lines")?;
            support::write(&root, name, &format!("{other}{own}"))?;
            installed(&root)?;
            assert_eq!(read(&root, name)?, format!("{other}{own}"));
            assert_eq!(installed(&root)?.trim(), "hard-eng install: unchanged");
        }
    }
    Ok(())
}

#[test]
fn a_block_that_install_did_not_write_or_that_changed_is_refused() -> Tested {
    let changed = owned("old line\n").replace("old line", "old lime");
    let cases = [
        ("one changed byte", changed),
        (
            "a plain end marker",
            format!("{START}\nold\n{END}\n\n# Own\n"),
        ),
        (
            "a far end marker with rules between",
            format!("{START}\n# Own rules\n- keep this\n- and this\n{END}\n"),
        ),
        (
            "an end marker in a fenced example",
            format!("{START}\n# Own\n```\n{END}\n```\nmore\n"),
        ),
        (
            "a wrong form",
            format!("{START}\nold\n<!-- hard-eng:end sha256:XYZ -->\n"),
        ),
    ];
    for name in ["AGENTS.md", "AGENTS.override.md"] {
        for (case, text) in &cases {
            let root = scratch::scratch("install-not-owned")?;
            support::write(&root, name, text)?;
            let said = refused(&root, case)?;
            assert!(said.contains("does not match the digest"), "{case}: {said}");
        }
    }
    Ok(())
}

#[test]
fn following_the_not_owned_advice_keeps_the_project_text() -> Tested {
    let after = refused_then_followed(
        "AGENTS.md",
        &format!("{START}\n# Own rules\n{END}\n\nmore\n"),
        "# Own rules\n\nmore\n",
        "not owned",
    )?;
    assert_eq!(after, format!("{}\n# Own rules\n\nmore\n", marked_block()));
    Ok(())
}

#[test]
fn following_the_below_line_one_advice_keeps_the_example() -> Tested {
    let after = refused_then_followed(
        "AGENTS.md",
        &format!("# Own\n\n```\n{START}\nexample\n{END}\n```\n"),
        &format!("# Own\n\n```\n{START} (example)\nexample\n{END} (example)\n```\n"),
        "below line one",
    )?;
    assert!(after.ends_with("\nexample\n<!-- hard-eng:end --> (example)\n```\n"));
    Ok(())
}

#[test]
fn following_the_marker_advice_installs_and_keeps_the_project_text() -> Tested {
    for (case, planted, edited) in [
        (
            "two blocks",
            format!("{}\n```\n{START}\n{END}\n```\nmine\n", marked_block()),
            format!("{}\n```\n```\nmine\n", marked_block()),
        ),
        (
            "a lone start",
            format!("{START}\nmine\n"),
            "mine\n".to_owned(),
        ),
        (
            "an end before a start",
            format!("{END}\nmine\n{START}\n"),
            "mine\n".to_owned(),
        ),
        (
            "other text beside the start marker",
            format!("{START} own words\nmine\n"),
            " own words\nmine\n".to_owned(),
        ),
    ] {
        let after = refused_then_followed("AGENTS.md", &planted, &edited, case)?;
        assert!(after.ends_with("mine\n"), "{case}: {after}");
    }
    Ok(())
}

#[test]
fn a_rule_file_with_a_byte_order_mark_is_refused_and_the_advice_works() -> Tested {
    for name in ["AGENTS.md", "AGENTS.override.md"] {
        let after = refused_then_followed(name, "\u{feff}# Own\n", "# Own\n", "a byte order mark")?;
        assert!(after.ends_with("\n# Own\n"), "{name}");
    }
    Ok(())
}

fn under_size_limit(root: &Path, signal_ignored: bool) -> Result<Output, Box<dyn Error>> {
    let trap = if signal_ignored { "trap '' XFSZ; " } else { "" };
    let script = format!("umask 022; {trap}ulimit -f 8; exec \"$0\" install --root \"$1\"");
    Ok(Command::new("sh")
        .args(["-c", &script, env!("CARGO_BIN_EXE_hard-eng")])
        .arg(root)
        .output()?)
}

fn two_private_rule_files(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    support::write(&root, "AGENTS.md", "own line\n")?;
    support::write(
        &root,
        "AGENTS.override.md",
        &"own override text\n".repeat(4096),
    )?;
    for file in ["AGENTS.md", "AGENTS.override.md"] {
        fs::set_permissions(root.join(file), fs::Permissions::from_mode(0o600))?;
    }
    Ok(root)
}

#[test]
fn a_failed_second_write_changes_no_file_and_names_the_fault() -> Tested {
    let root = two_private_rule_files("install-write-fails")?;
    let before = tree(&root)?;
    let out = under_size_limit(&root, true)?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert_eq!(
        tree(&root)?,
        before,
        "a failed write changed a file: {said}"
    );
    assert!(said.contains("File too large"), "{said}");
    assert!(said.contains("Next step: repair that fault"), "{said}");
    assert!(printed_command(&said)?.contains("--root"), "{said}");
    let override_text = read(&root, "AGENTS.override.md")?;
    follow(&said, &root)?;
    assert_eq!(
        read(&root, "AGENTS.md")?,
        format!("{}\nown line\n", marked_block())
    );
    assert!(read(&root, "AGENTS.override.md")?.ends_with(&format!("\n{override_text}")));
    Ok(())
}

#[test]
fn a_write_stopped_midway_leaves_the_rule_files_and_no_readable_copy() -> Tested {
    use std::os::unix::process::ExitStatusExt;
    let root = two_private_rule_files("install-write-killed")?;
    let mut before = tree(&root)?;
    let out = under_size_limit(&root, false)?;
    assert!(out.status.signal().is_some(), "{:?}", out.status);
    let mut after = tree(&root)?;
    for file in ["AGENTS.md", "AGENTS.override.md"] {
        assert_eq!(
            after.remove(Path::new(file)),
            before.remove(Path::new(file)),
            "{file}"
        );
    }
    assert!(
        !after.is_empty(),
        "the stopped write left no temporary file"
    );
    for left in after.keys() {
        let mode = fs::metadata(root.join(left))?.mode();
        assert_eq!(mode & 0o077, 0, "{left:?} has mode {mode:o}");
    }
    Ok(())
}

#[test]
fn a_new_agents_md_gets_the_default_mode_of_a_new_file() -> Tested {
    let root = scratch::scratch("install-new-mode")?;
    support::write(&root, "reference", "")?;
    installed(&root)?;
    assert_eq!(
        fs::metadata(root.join("AGENTS.md"))?.mode(),
        fs::metadata(root.join("reference"))?.mode()
    );
    Ok(())
}

#[test]
fn following_the_claude_local_advice_keeps_the_private_lines_private() -> Tested {
    let root = scratch::scratch("install-local-advice")?;
    let private = "# My sandbox\n- use the local test server\n";
    support::write(&root, "CLAUDE.local.md", private)?;
    let said = refused(&root, "CLAUDE.local.md without a pointer")?;
    assert!(!said.contains("into AGENTS.md"), "{said}");
    support::write(&root, "CLAUDE.local.md", &format!("@AGENTS.md\n{private}"))?;
    follow(&said, &root)?;
    assert!(!read(&root, "AGENTS.md")?.contains("local test server"));
    Ok(())
}

#[test]
fn following_the_claude_advice_moves_the_shared_rules_into_agents_md() -> Tested {
    let root = scratch::scratch("install-claude-advice")?;
    support::write(&root, "CLAUDE.md", "# Shared rules\n- keep tests green\n")?;
    let said = refused(&root, "CLAUDE.md with rules")?;
    support::write(&root, "AGENTS.md", "# Shared rules\n- keep tests green\n")?;
    support::write(&root, "CLAUDE.md", "@AGENTS.md\n")?;
    follow(&said, &root)?;
    assert!(read(&root, "AGENTS.md")?.ends_with("\n# Shared rules\n- keep tests green\n"));
    let nested = scratch::scratch("install-claude-nested-advice")?;
    support::write(&nested, ".claude/CLAUDE.md", "See @docs/rules.md\n")?;
    let said = refused(&nested, ".claude/CLAUDE.md with an import")?;
    assert!(said.contains("relative"), "{said}");
    Ok(())
}

#[test]
fn following_the_claude_link_advice_installs() -> Tested {
    for replace in [true, false] {
        let root = scratch::scratch("install-claude-link-advice")?;
        support::write(&root, "AGENTS.md", "own line\n")?;
        symlink("AGENTS.md", root.join("CLAUDE.md"))?;
        let said = refused(&root, "CLAUDE.md as a link")?;
        assert!(said.contains("move it away or remove it"), "{said}");
        fs::remove_file(root.join("CLAUDE.md"))?;
        if replace {
            support::write(&root, "CLAUDE.md", "@AGENTS.md\n")?;
        }
        follow(&said, &root)?;
        assert!(read(&root, "AGENTS.md")?.ends_with("\nown line\n"));
    }
    Ok(())
}

#[test]
fn a_root_reached_through_a_link_installs_into_the_real_folder() -> Tested {
    let base = scratch::scratch("install-linked-root")?;
    fs::create_dir_all(base.join("real/project"))?;
    symlink("real/project", base.join("direct"))?;
    symlink("real", base.join("above"))?;
    for given in ["direct", "above/project"] {
        fs::remove_file(base.join("real/project/AGENTS.md")).ok();
        installed(&base.join(given))?;
        assert_eq!(
            read(&base, "real/project/AGENTS.md")?,
            marked_block(),
            "{given}"
        );
        assert!(
            fs::symlink_metadata(base.join("direct"))?
                .file_type()
                .is_symlink()
        );
    }
    Ok(())
}

#[test]
fn a_linked_claude_folder_is_refused_and_its_file_stays() -> Tested {
    let base = scratch::scratch("install-linked-claude-folder")?;
    support::write(&base, "shared/CLAUDE.md", "@../AGENTS.md\n")?;
    fs::create_dir(base.join("project"))?;
    symlink("../shared", base.join("project/.claude"))?;
    let before = tree(&base)?;
    let said = refused(&base.join("project"), "a linked .claude folder")?;
    assert!(said.contains(".claude is a symbolic link."), "{said}");
    assert_eq!(tree(&base)?, before);
    let rule_link = scratch::scratch("install-rule-link-words")?;
    symlink("elsewhere.md", rule_link.join("AGENTS.md"))?;
    let said = refused(&rule_link, "a linked AGENTS.md")?;
    assert!(
        said.contains("never writes through a link and never reads a rule file through one"),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_shell_word_reads_back_as_the_same_bytes_in_sh_and_bash() -> Tested {
    for text in [
        "plain/path-1.md",
        "my dir",
        "it's",
        "cost $HOME",
        "back\\slash",
        "say \"hi\"",
        "caf\u{e9}",
        "HEAD~1",
        "",
    ] {
        let word = hard_eng::git::shell_word(Path::new(text));
        for shell in ["sh", "bash"] {
            let out = Command::new(shell)
                .args(["-c", &format!("printf %s {word}")])
                .output()?;
            assert_eq!(
                out.stdout,
                text.as_bytes(),
                "{shell} read {word} for {text:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn the_printed_retry_for_a_root_with_a_space_installs_there_through_sh() -> Tested {
    let base = scratch::scratch("install-space-root")?;
    let root = base.join("my dir");
    fs::create_dir_all(&root)?;
    fs::create_dir_all(base.join("$my dir"))?;
    fs::write(root.join("AGENTS.md"), b"own \xff line\n")?;
    let out = named::named(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["install", "--root", "my dir"])
        .current_dir(&base)
        .output()?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(printed_command(&said)?, "hard-eng install --root 'my dir'");
    fs::write(root.join("AGENTS.md"), "own line\n")?;
    let retry = Command::new("sh")
        .args(["-c", printed_command(&said)?])
        .current_dir(&base)
        .env("PATH", binary_path()?)
        .output()?;
    assert_eq!(retry.status.code(), Some(0));
    assert!(read(&root, "AGENTS.md")?.ends_with("\nown line\n"));
    assert!(tree(&base.join("$my dir"))?.is_empty());
    Ok(())
}

#[test]
fn a_root_that_is_not_a_folder_prints_the_root_as_given_in_the_retry() -> Tested {
    let base = scratch::scratch("install-root-retry")?;
    support::write(&base, "it's here", "a file\n")?;
    let out = named::named(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["install", "--root", "it's here"])
        .current_dir(&base)
        .output()?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(
        printed_command(&said)?,
        "hard-eng install --root 'it'\\''s here'"
    );
    Ok(())
}

#[test]
fn each_claude_file_passes_by_its_exact_bytes_only() -> Tested {
    let cases: [(&str, &[u8], bool); 24] = [
        ("CLAUDE.md", b"@AGENTS.md", true),
        ("CLAUDE.md", b"@AGENTS.md\n", true),
        ("CLAUDE.md", b"@AGENTS.md\r\n", true),
        ("CLAUDE.md", b"@./AGENTS.md\n", true),
        ("CLAUDE.md", b"@AGENTS.md\n\n", false),
        ("CLAUDE.md", b" @AGENTS.md\n", false),
        ("CLAUDE.md", b"@AGENTS.md \n", false),
        ("CLAUDE.md", b"\xef\xbb\xbf@AGENTS.md\n", false),
        ("CLAUDE.md", b"@../AGENTS.md\n", false),
        ("CLAUDE.md", b"", false),
        (".claude/CLAUDE.md", b"@../AGENTS.md\n", true),
        (".claude/CLAUDE.md", b"@../AGENTS.md\r\n", true),
        (".claude/CLAUDE.md", b"@AGENTS.md\n", false),
        (".claude/CLAUDE.md", b"@./AGENTS.md\n", false),
        ("CLAUDE.local.md", b"@AGENTS.md", true),
        ("CLAUDE.local.md", b"@AGENTS.md\n# private\n", true),
        ("CLAUDE.local.md", b"@./AGENTS.md\r\n# private\n", true),
        ("CLAUDE.local.md", b"@AGENTS.md\n\xff not UTF-8\n", true),
        ("CLAUDE.local.md", b"@AGENTS.md\n```\nfence\n", true),
        ("CLAUDE.local.md", b"# private\n@AGENTS.md\n", false),
        ("CLAUDE.local.md", b"\xef\xbb\xbf@AGENTS.md\n", false),
        ("CLAUDE.local.md", b"Example: `x\n@AGENTS.md\ny`\n", false),
        ("CLAUDE.local.md", b"@AGENTS.md trailing\n", false),
        ("CLAUDE.local.md", b"", false),
    ];
    for (name, bytes, passes) in cases {
        let root = scratch::scratch("install-claude-bytes")?;
        support::write(&root, name, "")?;
        fs::write(root.join(name), bytes)?;
        let case = format!("{name} with {:?}", bytes.escape_ascii().to_string());
        if passes {
            let out = install(&root)?;
            assert_eq!(out.status.code(), Some(0), "{case}: {:?}", out.stderr);
            assert_eq!(fs::read(root.join(name))?, bytes, "{case}");
        } else {
            let said = refused(&root, &case)?;
            assert!(said.contains(name), "{case}: {said}");
        }
    }
    Ok(())
}

#[test]
fn a_folder_or_a_link_at_a_claude_place_is_refused_with_move_it_away() -> Tested {
    for name in ["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"] {
        for kind in ["folder", "link", "dangling link"] {
            let root = scratch::scratch("install-claude-kind")?;
            support::write(&root, "target.md", "@AGENTS.md\n")?;
            fs::create_dir_all(root.join(".claude"))?;
            match kind {
                "folder" => fs::create_dir(root.join(name))?,
                "link" => symlink(root.join("target.md"), root.join(name))?,
                _ => symlink("missing.md", root.join(name))?,
            }
            let said = refused(&root, &format!("{name} as a {kind}"))?;
            let next = said.split_once("Next step: ").map_or("", |(_, next)| next);
            assert!(next.starts_with("move it away or remove it"), "{said}");
        }
    }
    Ok(())
}

type Step = fn(&Path) -> Tested;

const MARKER_REPAIR: &str = "keep your own text. Remove each whole Hard Eng marker comment, from <!-- hard-eng:start or <!-- hard-eng:end to the next --> on the same line, and keep the rest of that line. Where a line still holds <!-- hard-eng: with no --> after it, change that line so that it does not hold <!-- hard-eng: (the rest of the line is yours). Remove the old block text too if it is not yours";

fn plant(root: &Path, name: &str, bytes: &[u8]) -> Tested {
    if let Some(parent) = root.join(name).parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(root.join(name), bytes)?;
    Ok(())
}

fn without_comments(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    loop {
        let next = ["<!-- hard-eng:start", "<!-- hard-eng:end"]
            .iter()
            .filter_map(|mark| rest.find(mark))
            .min();
        let comment = next.and_then(|at| {
            let close = rest.get(at..)?.find("-->")?;
            Some((rest.get(..at)?, rest.get(at + close + 3..)?))
        });
        let Some((before, after)) = comment else {
            out.push_str(rest);
            return out;
        };
        out.push_str(before);
        rest = after;
    }
}

fn without_open_prefix(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("<!-- hard-eng:") {
        let after = rest.get(at + 4..).unwrap_or_default();
        out.push_str(rest.get(..at).unwrap_or_default());
        if after.contains("-->") {
            out.push_str("<!--");
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

fn without_markers(text: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| without_open_prefix(&without_comments(line)))
        .collect()
}

fn remove_markers(root: &Path, name: &str) -> Tested {
    let text = fs::read_to_string(root.join(name))?;
    fs::write(root.join(name), without_markers(&text))?;
    Ok(())
}

fn marker_rows() -> Vec<(&'static str, String)> {
    let changed = owned("old line\n").replace("old line", "old lime");
    vec![
        (
            "two start markers",
            format!("{START}\nmine\n{START}\nmore\n"),
        ),
        (
            "two blocks with plain ends",
            format!("{START}\nmine\n{END}\n{START}\nmore\n{END}\n"),
        ),
        ("two starts and no end", format!("{START}\n{START}\nmine\n")),
        ("a lone start", format!("{START}\nmine\n")),
        ("a lone end", format!("mine\n{END}\n")),
        ("an end before a start", format!("{END}\nmine\n{START}\n")),
        (
            "a block below line 1",
            format!("mine\n```\n{START}\nexample\n{END}\n```\n"),
        ),
        (
            "text beside the start marker",
            format!("{START} own words\nmine\n"),
        ),
        (
            "text beside the start and a lone end",
            format!("{START} own words\nmine\n{END}\n"),
        ),
        ("a plain end marker", format!("{START}\nmine\n{END}\n")),
        ("a changed byte", changed),
        (
            "a far end marker",
            format!("{START}\n# Own rules\n- mine\n{END}\n"),
        ),
        (
            "a marker prefix in a sentence",
            "Use the prefix `<!-- hard-eng:start` to find generated rules.\nmine\n".to_owned(),
        ),
    ]
}

fn next_step(said: &str) -> &str {
    said.split_once("Next step: ")
        .and_then(|(_, next)| next.split_once(", then run `"))
        .map_or("", |(next, _)| next)
}

fn follow_row(
    case: &str,
    root: &Path,
    given: &Path,
    repair: impl FnOnce() -> Tested,
) -> Result<String, Box<dyn Error>> {
    let said = refused_at(given, root, case)?;
    repair()?;
    let mut before = tree_beside_hooks(root)?;
    follow(&said, given)?;
    let mut after = tree_beside_hooks(root)?;
    for name in ["AGENTS.md", "AGENTS.override.md"] {
        let kept = before.remove(Path::new(name));
        let now = after.remove(Path::new(name));
        if let Some(Entry::File(kept)) = kept {
            let Some(Entry::File(now)) = now else {
                return Err(format!("{case}: {name} is gone").into());
            };
            assert!(now.ends_with(&kept), "{case}: {name} lost bytes");
        }
    }
    assert_eq!(after, before, "{case}: other bytes changed");
    Ok(said)
}

#[test]
fn every_marker_refusal_gives_one_repair_and_following_it_installs() -> Tested {
    for name in ["AGENTS.md", "AGENTS.override.md"] {
        for (case, text) in marker_rows() {
            let root = scratch::scratch("install-table-marker")?;
            plant(&root, name, text.as_bytes())?;
            let case = format!("{name}: {case}");
            let said = follow_row(&case, &root, &root, || remove_markers(&root, name))?;
            assert_eq!(next_step(&said), MARKER_REPAIR, "{case}");
            if case.contains("prefix in a sentence") {
                assert!(
                    read(&root, name)?.contains(
                        "Use the prefix ` hard-eng:start` to find generated rules.\nmine\n"
                    ),
                    "{case}: the person's sentence was not kept"
                );
            }
            assert!(
                read(&root, name)?.contains("mine") || case.contains("changed"),
                "{case}"
            );
        }
    }
    Ok(())
}

#[test]
fn every_other_refusal_of_install_is_followed_to_a_pass() -> Tested {
    let rows: Vec<(&str, Step, Step)> = vec![
        (
            "AGENTS.override.md as a dangling link",
            |root| Ok(symlink("missing.md", root.join("AGENTS.override.md"))?),
            |root| Ok(fs::remove_file(root.join("AGENTS.override.md"))?),
        ),
        (
            ".claude/CLAUDE.md with a relative import",
            |root| {
                plant(root, ".claude/docs/rules.md", b"- a nested rule\n")?;
                plant(root, ".claude/CLAUDE.md", b"See @docs/rules.md\n")
            },
            |root| {
                let rules = fs::read_to_string(root.join(".claude/CLAUDE.md"))?;
                plant(
                    root,
                    "AGENTS.md",
                    rules.replace("@docs/", "@.claude/docs/").as_bytes(),
                )?;
                plant(root, ".claude/CLAUDE.md", b"@../AGENTS.md\n")
            },
        ),
        (
            "CLAUDE.md as a folder",
            |root| plant(root, "CLAUDE.md/kept.md", b"own\n"),
            |root| Ok(fs::rename(root.join("CLAUDE.md"), root.join("moved-away"))?),
        ),
        (
            ".claude/CLAUDE.md as a live link",
            |root| {
                plant(root, "target.md", b"# rules\n")?;
                fs::create_dir_all(root.join(".claude"))?;
                Ok(symlink("../target.md", root.join(".claude/CLAUDE.md"))?)
            },
            |root| Ok(fs::remove_file(root.join(".claude/CLAUDE.md"))?),
        ),
        (
            "CLAUDE.local.md as a dangling link",
            |root| Ok(symlink("missing.md", root.join("CLAUDE.local.md"))?),
            |root| Ok(fs::remove_file(root.join("CLAUDE.local.md"))?),
        ),
        (
            ".claude/settings.json with a comment",
            |root| plant(root, ".claude/settings.json", b"{\n  // mine\n}\n"),
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json with a comma after the last item",
            |root| plant(root, ".claude/settings.json", b"{\"a\": 1,}"),
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json with one name twice",
            |root| plant(root, ".claude/settings.json", b"{\"a\": 1, \"a\": 2}"),
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json that is a list",
            |root| plant(root, ".claude/settings.json", b"[]"),
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json with only a space",
            |root| plant(root, ".claude/settings.json", b" "),
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json with a byte order mark",
            |root| plant(root, ".claude/settings.json", "\u{feff}{}".as_bytes()),
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json is not UTF-8",
            |root| plant(root, ".claude/settings.json", b"{\"a\": \"\xff\"}"),
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json with hooks as a list",
            |root| plant(root, ".claude/settings.json", b"{\"hooks\": []}"),
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json with an event as an object",
            |root| {
                plant(
                    root,
                    ".claude/settings.json",
                    b"{\"hooks\": {\"Stop\": {}}}",
                )
            },
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json with a group without handlers",
            |root| {
                plant(
                    root,
                    ".claude/settings.json",
                    b"{\"hooks\": {\"Start\": [{\"command\": \"x\"}]}}",
                )
            },
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json with a handler as text",
            |root| {
                plant(
                    root,
                    ".claude/settings.json",
                    b"{\"hooks\": {\"Stop\": [{\"hooks\": [\"x\"]}]}}",
                )
            },
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json that runs the older program",
            |root| {
                plant(root, ".claude/settings.json", br#"{"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "python3 \"$CLAUDE_PROJECT_DIR/.hooks/hard-eng.py\" stop claude"}]}]}}"#)
            },
            |root| plant(root, ".claude/settings.json", b"{}\n"),
        ),
        (
            ".claude/settings.json as a link",
            |root| {
                plant(root, "kept.json", b"{}")?;
                fs::create_dir_all(root.join(".claude"))?;
                Ok(symlink("../kept.json", root.join(".claude/settings.json"))?)
            },
            |root| Ok(fs::remove_file(root.join(".claude/settings.json"))?),
        ),
        (
            ".claude as a file",
            |root| plant(root, ".claude", b"own\n"),
            |root| Ok(fs::rename(root.join(".claude"), root.join("moved-away"))?),
        ),
        (
            ".claude as a dangling link",
            |root| Ok(symlink("missing", root.join(".claude"))?),
            |root| Ok(fs::remove_file(root.join(".claude"))?),
        ),
        (
            ".codex/hooks.json with a comment",
            |root| plant(root, ".codex/hooks.json", b"{\n  // mine\n}\n"),
            |root| plant(root, ".codex/hooks.json", b"{}\n"),
        ),
        (
            ".codex/hooks.json as a link",
            |root| {
                plant(root, "kept.json", b"{}")?;
                fs::create_dir_all(root.join(".codex"))?;
                Ok(symlink("../kept.json", root.join(".codex/hooks.json"))?)
            },
            |root| Ok(fs::remove_file(root.join(".codex/hooks.json"))?),
        ),
        (
            ".codex as a file",
            |root| plant(root, ".codex", b"own\n"),
            |root| Ok(fs::rename(root.join(".codex"), root.join("moved-away"))?),
        ),
        (
            ".codex as a dangling link",
            |root| Ok(symlink("missing", root.join(".codex"))?),
            |root| Ok(fs::remove_file(root.join(".codex"))?),
        ),
        (
            "disableAllHooks in .claude/settings.json",
            |root| {
                plant(
                    root,
                    ".claude/settings.json",
                    b"{\"disableAllHooks\": true}",
                )
            },
            |root| {
                plant(
                    root,
                    ".claude/settings.json",
                    b"{\"disableAllHooks\": false}",
                )
            },
        ),
    ];
    for (case, setup, repair) in rows {
        let root = scratch::scratch("install-table-other")?;
        setup(&root)?;
        follow_row(case, &root, &root, || repair(&root))?;
    }
    Ok(())
}

#[test]
fn the_unreadable_and_root_refusals_are_followed_to_a_pass() -> Tested {
    let root = scratch::scratch("install-table-unreadable")?;
    plant(&root, "AGENTS.md", b"own\n")?;
    fs::set_permissions(root.join("AGENTS.md"), fs::Permissions::from_mode(0o000))?;
    let out = install(&root)?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert_eq!(next_step(&said), "make AGENTS.md a readable file", "{said}");
    fs::set_permissions(root.join("AGENTS.md"), fs::Permissions::from_mode(0o644))?;
    follow(&said, &root)?;
    assert_eq!(
        read(&root, "AGENTS.md")?,
        format!("{}\nown\n", marked_block())
    );
    for (given, repair) in [("file", true), ("missing", false)] {
        let base = scratch::scratch(&format!("install-table-root-{given}"))?;
        if repair {
            plant(&base, given, b"a file\n")?;
        }
        let project = base.join(given);
        let said = refused_at(&project, &base, given)?;
        if repair {
            fs::rename(&project, base.join("moved-away"))?;
        }
        fs::create_dir(&project)?;
        follow(&said, &project)?;
        assert_eq!(read(&project, "AGENTS.md")?, marked_block());
        if repair {
            assert_eq!(read(&base, "moved-away")?, "a file\n");
        }
    }
    Ok(())
}

const TRIES: u32 = 6;

fn has_first_temp(root: &Path) -> Result<bool, Box<dyn Error>> {
    Ok(fs::read_dir(root)?.filter_map(Result::ok).any(|entry| {
        let name = entry.file_name();
        name.as_encoded_bytes().starts_with(b".AGENTS.md.hard-eng-")
    }))
}

/// Edits a file while install writes its temporary files. On a busy machine this test can wake up only after
/// install has ended. Then the edit was not made in time and says nothing, so a new project is tried.
fn edited_midway(
    case: &str,
    plant: impl Fn(&Path) -> Tested,
    edit: impl Fn(&Path) -> Tested,
) -> Result<(PathBuf, Output), Box<dyn Error>> {
    for turn in 0..TRIES {
        let root = scratch::scratch(&format!("{case}-{turn}"))?;
        plant(&root)?;
        let mut child = named::named(env!("CARGO_BIN_EXE_hard-eng"))
            .args(["install", "--root"])
            .arg(&root)
            .stderr(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()?;
        let mut is_seen = false;
        while !is_seen && child.try_wait()?.is_none() {
            is_seen = has_first_temp(&root)?;
        }
        let mut is_in_time = false;
        if is_seen {
            edit(&root)?;
            // Install moves this file into place first, so no file was moved before the edit.
            is_in_time = has_first_temp(&root)?;
        }
        let out = child.wait_with_output()?;
        if is_in_time {
            return Ok((root, out));
        }
    }
    Err(format!("{case}: no edit was in time in {TRIES} tries").into())
}

#[test]
fn an_edit_made_while_install_runs_is_kept_and_install_refuses() -> Tested {
    let large = "own override text\n".repeat(1 << 20);
    let (root, out) = edited_midway(
        "install-changed-midway",
        |root| {
            support::write(root, "AGENTS.md", "own line\n")?;
            support::write(root, "AGENTS.override.md", &large)?;
            Ok(())
        },
        |root| {
            let mut file = fs::OpenOptions::new()
                .append(true)
                .open(root.join("AGENTS.md"))?;
            std::io::Write::write_all(&mut file, b"appended during install\n")?;
            Ok(())
        },
    )?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        said.contains("AGENTS.md changed while install ran"),
        "{said}"
    );
    assert_eq!(
        read(&root, "AGENTS.md")?,
        "own line\nappended during install\n"
    );
    assert_eq!(read(&root, "AGENTS.override.md")?, large);
    let left: Vec<PathBuf> = tree(&root)?.into_keys().collect();
    assert_eq!(
        left,
        [
            PathBuf::from("AGENTS.md"),
            PathBuf::from("AGENTS.override.md")
        ]
    );
    follow(&said, &root)?;
    assert!(read(&root, "AGENTS.md")?.ends_with("\nown line\nappended during install\n"));
    Ok(())
}

const NEW_HOOKS: &str = r#"{
  "hooks": {
    "SessionStart": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "hard-eng hook",
            "timeout": 10
          }
        ]
      }
    ],
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "hard-eng hook",
            "timeout": 10
          }
        ]
      }
    ],
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {
            "type": "command",
            "command": "hard-eng hook",
            "timeout": 10
          }
        ]
      }
    ],
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "hard-eng hook",
            "timeout": 40
          }
        ]
      }
    ]
  }
}
"#;

/// The group for a finished call: of an MCP tool, and in Claude Code also of the question tool.
const NEW_CALLS: &str = r#",
    "PostToolUse": [
      {
        "matcher": "AskUserQuestion|mcp__.*",
        "hooks": [
          {
            "type": "command",
            "command": "hard-eng hook",
            "timeout": 10
          }
        ]
      }
    ]
  }
}
"#;

/// Only Claude Code tells a failed call as an event of its own.
const NEW_FAILED_CALLS: &str = r#",
    "PostToolUseFailure": [
      {
        "matcher": "mcp__.*",
        "hooks": [
          {
            "type": "command",
            "command": "hard-eng hook",
            "timeout": 10
          }
        ]
      }
    ]
  }
}
"#;

/// The group for the tool of Codex that writes files.
const PATCHES: &str = r#"      {
        "matcher": "apply_patch",
        "hooks": [
          {
            "type": "command",
            "command": "hard-eng hook",
            "timeout": 10
          }
        ]
      }
"#;

/// The text with the groups that the client gets. Only Claude Code has the question tool and the tool that publishes pages.
fn for_client(name: &str, text: &str) -> String {
    if name != ".claude/settings.json" {
        let text = text.replace("\"AskUserQuestion|mcp__.*\"", "\"mcp__.*\"");
        return text.replace(
            "      }\n    ],\n    \"Stop\"",
            &format!("      }},\n{PATCHES}    ],\n    \"Stop\""),
        );
    }
    text.replace(
        "\"matcher\": \"Bash\",\n",
        "\"matcher\": \"Bash|Monitor|PowerShell|AskUserQuestion|Artifact|Write|Edit|NotebookEdit|mcp__github__create_pull_request|mcp__github__update_pull_request|mcp__github__merge_pull_request|mcp__plugin_github_github__create_pull_request|mcp__plugin_github_github__update_pull_request|mcp__plugin_github_github__merge_pull_request|mcp__github__issue_write|mcp__github__create_issue|mcp__plugin_github_github__issue_write|mcp__plugin_github_github__create_issue\",\n",
    )
}

const NO_LINES_OF_CLAUDE: &str = r#",
  "attribution": {
    "commit": "",
    "pr": "",
    "sessionUrl": false
  },
  "outputStyle": "Plain STE"
}
"#;

fn new_hooks(name: &str) -> String {
    let start = NEW_HOOKS.strip_suffix("\n  }\n}\n").unwrap_or_default();
    let mut text = format!("{start}{NEW_CALLS}");
    if name == ".claude/settings.json" {
        let start = text.strip_suffix("\n  }\n}\n").unwrap_or_default();
        text = format!("{start}{NEW_FAILED_CALLS}");
        let start = text.strip_suffix("\n}\n").unwrap_or_default();
        text = format!("{start}{NO_LINES_OF_CLAUDE}");
    }
    for_client(name, &text)
}

#[test]
fn install_writes_the_hooks_of_each_client_and_a_second_run_writes_nothing() -> Tested {
    let root = scratch::scratch("install-hooks-new")?;
    installed(&root)?;
    let mut first = Vec::new();
    for name in HOOK_FILES {
        assert_eq!(read(&root, name)?, new_hooks(name), "{name}");
        first.push(fs::metadata(root.join(name))?.ino());
    }
    assert_eq!(installed(&root)?, "hard-eng install: unchanged\n");
    for (name, before) in HOOK_FILES.iter().zip(first) {
        assert_eq!(fs::metadata(root.join(name))?.ino(), before, "{name}");
    }
    support::write(&root, ".codex/hooks.json", "")?;
    installed(&root)?;
    assert_eq!(
        read(&root, ".codex/hooks.json")?,
        new_hooks(".codex/hooks.json")
    );
    fs::remove_file(root.join(".claude/settings.json"))?;
    assert_eq!(
        installed(&root)?,
        "hard-eng install: wrote .claude/settings.json\nCommit the files that it wrote, so that each clone and each worktree has them.\n",
        "the words on Codex come only with its file"
    );
    Ok(())
}

#[test]
fn a_hook_file_of_the_earlier_form_gets_the_new_events_and_keeps_the_rest() -> Tested {
    let root = scratch::scratch("install-hooks-upgrade")?;
    for name in HOOK_FILES {
        let mut old: Value = serde_json::from_str(NEW_HOOKS)?;
        let hooks = old["hooks"].as_object_mut().ok_or("no hooks")?;
        hooks.remove("UserPromptSubmit").ok_or("no event")?;
        support::write(&root, name, &format!("{old:#}\n"))?;
    }
    assert_ne!(installed(&root)?, "hard-eng install: unchanged\n");
    for name in HOOK_FILES {
        let now: Value = serde_json::from_str(&read(&root, name)?)?;
        let wanted: Value = serde_json::from_str(&new_hooks(name))?;
        assert_eq!(now, wanted, "{name}");
    }
    assert_eq!(installed(&root)?, "hard-eng install: unchanged\n");
    Ok(())
}

#[test]
fn the_group_for_patches_leaves_the_trusted_group_for_commands_as_it_is() -> Tested {
    let root = scratch::scratch("install-hooks-patch")?;
    let name = ".codex/hooks.json";
    installed(&root)?;
    let now = read(&root, name)?;
    let earlier = now.replace(&format!("      }},\n{PATCHES}"), "      }\n");
    assert_ne!(earlier, now);
    support::write(&root, name, &earlier)?;
    installed(&root)?;
    assert_eq!(read(&root, name)?, now);

    let wrapper = json!([{ "matcher": "apply_patch", "hooks": [{ "type": "command", "command": "env hard-eng hook" }] }]);
    support::write(
        &root,
        name,
        &json!({ "hooks": { "PreToolUse": wrapper } }).to_string(),
    )?;
    installed(&root)?;
    let now: Value = serde_json::from_str(&read(&root, name)?)?;
    let matchers: Vec<&Value> = now["hooks"]["PreToolUse"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|group| &group["matcher"])
        .collect();
    assert_eq!(matchers, ["apply_patch", "Bash"], "{now}");
    Ok(())
}

const STYLE: &str = ".claude/output-styles/plain-ste.md";

#[test]
fn install_sets_plain_replies_for_each_client_and_keeps_the_choice_of_the_project() -> Tested {
    let root = scratch::scratch("install-plain")?;
    installed(&root)?;
    let settings: Value = serde_json::from_str(&read(&root, ".claude/settings.json")?)?;
    assert_eq!(settings["outputStyle"], "Plain STE");
    assert_eq!(read(&root, STYLE)?, include_str!("../text/plain-ste.md"));
    let plain = "Replies: result first, plain words";
    assert!(read(&root, "AGENTS.md")?.contains(plain));

    let own = scratch::scratch("install-plain-own")?;
    support::write(
        &own,
        ".claude/settings.json",
        "{\"outputStyle\": \"Concise\"}\n",
    )?;
    support::write(&own, STYLE, "own style\n")?;
    installed(&own)?;
    let settings: Value = serde_json::from_str(&read(&own, ".claude/settings.json")?)?;
    assert_eq!(settings["outputStyle"], "Concise");
    assert_eq!(read(&own, STYLE)?, "own style\n");

    let linked = scratch::scratch("install-plain-linked")?;
    support::write(&linked, "shared/keep.md", "kept\n")?;
    support::write(&linked, ".claude/settings.json", "{}\n")?;
    symlink("../shared", linked.join(".claude/output-styles"))?;
    installed(&linked)?;
    assert_eq!(read(&linked, "shared/keep.md")?, "kept\n");
    assert!(!linked.join("shared/plain-ste.md").exists());
    let found = fs::symlink_metadata(linked.join(".claude/output-styles"))?;
    assert!(found.file_type().is_symlink());
    Ok(())
}

#[test]
fn install_in_a_repository_leaves_out_a_file_below_a_linked_folder_and_passes() -> Tested {
    for (folder, name) in [
        (".claude/output-styles", STYLE),
        (".codex/rules", ".codex/rules/hard-eng.rules"),
    ] {
        for to_file in [false, true] {
            let root = scratch::scratch("install-linked-repository")?;
            let git = hard_eng::work::tool_command(Path::new("git"), &root)
                .args(["init", "--quiet"])
                .status()?;
            assert!(git.success());
            support::write(&root, "shared/keep.md", "kept\n")?;
            let (parent, _) = folder.rsplit_once('/').ok_or("a folder in a folder")?;
            fs::create_dir_all(root.join(parent))?;
            let target = if to_file {
                "../shared/keep.md"
            } else {
                "../shared"
            };
            symlink(target, root.join(folder))?;
            let said = installed(&root)?;
            let case = format!("{folder} -> {target}: {said}");
            assert!(said.contains("AGENTS.md"), "{case}");
            assert!(!said.contains(name), "{case}");
            assert!(
                fs::symlink_metadata(root.join(folder))?.is_symlink(),
                "{case}"
            );
            assert_eq!(read(&root, "shared/keep.md")?, "kept\n", "{case}");
            assert_eq!(fs::read_dir(root.join("shared"))?.count(), 1, "{case}");
        }
    }
    Ok(())
}

#[test]
fn install_gives_new_worktrees_the_env_files_and_keeps_a_list_of_the_project() -> Tested {
    let root = scratch::scratch("install-worktree-files")?;
    installed(&root)?;
    let written = fs::read_to_string(root.join(".worktreeinclude"));
    assert!(
        written.is_ok(),
        "install wrote no .worktreeinclude: {written:?}"
    );
    assert_eq!(written?, ".env\n.env.*\n");
    let own = scratch::scratch("install-worktree-files-own")?;
    support::write(&own, "shared.txt", "local.json\n")?;
    symlink("shared.txt", own.join(".worktreeinclude"))?;
    installed(&own)?;
    assert_eq!(read(&own, ".worktreeinclude")?, "local.json\n");
    assert_eq!(installed(&own)?, "hard-eng install: unchanged\n");
    Ok(())
}

#[test]
fn install_keeps_a_text_of_the_project_for_its_commits() -> Tested {
    let root = scratch::scratch("install-attribution")?;
    let own = "{\n  \"attribution\": {\n    \"commit\": \"By the team\"\n  }\n}\n";
    support::write(&root, ".claude/settings.json", own)?;
    installed(&root)?;
    let now: Value = serde_json::from_str(&read(&root, ".claude/settings.json")?)?;
    assert_eq!(now["attribution"], json!({"commit": "By the team"}));
    Ok(())
}

#[test]
fn an_installed_matcher_that_lacks_a_tool_is_updated() -> Tested {
    let root = scratch::scratch("install-hooks-pages")?;
    installed(&root)?;
    let name = ".claude/settings.json";
    let now = read(&root, name)?;
    for without in [
        "|Artifact|Write|Edit|NotebookEdit|mcp__github__create_pull_request|mcp__github__update_pull_request|mcp__github__merge_pull_request|mcp__plugin_github_github__create_pull_request|mcp__plugin_github_github__update_pull_request|mcp__plugin_github_github__merge_pull_request|mcp__github__issue_write|mcp__github__create_issue|mcp__plugin_github_github__issue_write|mcp__plugin_github_github__create_issue",
        "|Write|Edit|NotebookEdit|mcp__github__create_pull_request|mcp__github__update_pull_request|mcp__github__merge_pull_request|mcp__plugin_github_github__create_pull_request|mcp__plugin_github_github__update_pull_request|mcp__plugin_github_github__merge_pull_request|mcp__github__issue_write|mcp__github__create_issue|mcp__plugin_github_github__issue_write|mcp__plugin_github_github__create_issue",
    ] {
        let earlier = now.replace(&format!("{without}\""), "\"");
        assert_ne!(earlier, now);
        support::write(&root, name, &earlier)?;
        assert_eq!(
            installed(&root)?,
            "hard-eng install: wrote .claude/settings.json\nCommit the files that it wrote, so that each clone and each worktree has them.\n"
        );
        assert_eq!(read(&root, name)?, now);
    }
    Ok(())
}

#[test]
fn a_wrapper_of_the_person_for_an_answer_event_leaves_no_own_group_beside_it() -> Tested {
    let root = scratch::scratch("install-hooks-answers")?;
    let name = ".claude/settings.json";
    let wrapper = |matcher: &str| serde_json::json!([{ "matcher": matcher, "hooks": [{ "type": "command", "command": "env hard-eng hook" }] }]);
    for (matcher, own) in [
        ("AskUserQuestion", Some("mcp__.*")),
        ("Edit|AskUserQuestion", Some("mcp__.*")),
        ("mcp__.*", Some("AskUserQuestion")),
        ("AskUserQuestion|mcp__.*", None),
        ("", None),
        ("Edit", Some("AskUserQuestion|mcp__.*")),
    ] {
        let text = serde_json::json!({ "hooks": {
            "UserPromptSubmit": wrapper("x"), "PostToolUse": wrapper(matcher),
        }});
        support::write(&root, name, &text.to_string())?;
        installed(&root)?;
        let now: Value = serde_json::from_str(&read(&root, name)?)?;
        let groups = |event: &str| now["hooks"][event].as_array().map(Vec::len);
        assert_eq!(groups("UserPromptSubmit"), Some(1), "{now}");
        let count = 1 + usize::from(own.is_some());
        assert_eq!(groups("PostToolUse"), Some(count), "{matcher}: {now}");
        assert_eq!(
            now["hooks"]["PostToolUse"][1]["matcher"].as_str(),
            own,
            "{matcher}: {now}"
        );
    }
    for (matcher, count) in [("mcp__.*", 1), ("", 1), ("Edit", 2)] {
        let text = serde_json::json!({ "hooks": { "PostToolUseFailure": wrapper(matcher) } });
        support::write(&root, name, &text.to_string())?;
        installed(&root)?;
        let now: Value = serde_json::from_str(&read(&root, name)?)?;
        let groups = now["hooks"]["PostToolUseFailure"].as_array().map(Vec::len);
        assert_eq!(groups, Some(count), "{matcher}: {now}");
    }
    Ok(())
}

const OWN_GUARD: &str = r#"            {
                "matcher": "Bash",
                "hooks": [
                    {
                        "type": "command",
                        "command": "hard-eng hook",
                        "timeout": 10
                    }
                ]
            }"#;
const OWN_PATCH: &str = r#"            {
                "matcher": "apply_patch",
                "hooks": [
                    {
                        "type": "command",
                        "command": "hard-eng hook",
                        "timeout": 10
                    }
                ]
            }"#;
const OWN_START: &str = r#"            {
                "hooks": [
                    {
                        "type": "command",
                        "command": "hard-eng hook",
                        "timeout": 10
                    }
                ]
            }"#;
const OWN_CALLS: &str = r#"            {
                "matcher": "AskUserQuestion|mcp__.*",
                "hooks": [
                    {
                        "type": "command",
                        "command": "hard-eng hook",
                        "timeout": 10
                    }
                ]
            }"#;
const OWN_FAILED_CALLS: &str = r#"            {
                "matcher": "mcp__.*",
                "hooks": [
                    {
                        "type": "command",
                        "command": "hard-eng hook",
                        "timeout": 10
                    }
                ]
            }"#;
const OWN_STOP: &str = r#"            {
                "hooks": [
                    {
                        "type": "command",
                        "command": "hard-eng hook",
                        "timeout": 40
                    }
                ]
            }"#;

const NO_LINES: &str = ",\n    \"attribution\": {\n        \"commit\": \"\",\n        \"pr\": \"\",\n        \"sessionUrl\": false\n    },\n    \"outputStyle\": \"Plain STE\"\n}";

fn settings(guards: &[&str], stops: &[&str]) -> String {
    format!(
        "{{\n    \"permissions\": {{ \"allow\": [\"Bash(ls:*)\"],   \"deny\": [] }},\n    \"hooks\": {{\n        \"PreToolUse\": [\n{}\n        ],\n        \"Stop\": [\n{}\n        ],\n        \"SessionStart\": [\n{OWN_START}\n        ],\n        \"UserPromptSubmit\": [\n{OWN_START}\n        ],\n        \"PostToolUse\": [\n            {{\"hooks\": []}},\n{OWN_CALLS}\n        ],\n        \"PostToolUseFailure\": [\n{OWN_FAILED_CALLS}\n        ]\n    }},\n    \"limit\": 1.50{NO_LINES}",
        guards.join(",\n"),
        stops.join(",\n"),
    )
}

#[test]
fn install_keeps_each_other_byte_of_a_hook_file_and_leaves_one_group_of_its_own() -> Tested {
    let mine = r#"            {"matcher": "Write|Bash", "hooks": [{"type": "command",  "command": "./mine.sh"}]}"#;
    let other = r#"            {"hooks": [{"type": "command", "command": "echo hard-eng hook"}]}"#;
    let path = r#"            {"matcher": "Bash", "hooks": [{"type": "command", "command": "/opt/tools/hard-eng hook"}]}"#;
    let quoted = r#"            {"matcher": "*", "hooks": [{"type": "command", "command": "\"hard-eng\" hook"}]}"#;
    let old = r#"            {"hooks": [{"type": "command", "command": "hard-eng hook", "timeout": 600}]}"#;
    let spaced = r#"            {"hooks": [{"type": "command", "command": "\"/opt/my tools/hard-eng\" hook"}]}"#;
    let single = r#"            {"hooks": [{"type": "command", "command": "'/opt/my tools/hard-eng' 'hook'"}]}"#;
    let built =
        r#"            {"hooks": [{"type": "command", "command": "\"$HOME/bin/hard-eng\" hook"}]}"#;
    let escaped = r#"            {"hooks": [{"type": "command", "command": "/opt/my\\ tools/hard-eng hook"}]}"#;
    let exec =
        r#"            {"hooks": [{"type": "command", "command": "hard-eng", "args": ["hook"]}]}"#;
    let exec_path = r#"            {"hooks": [{"type": "command", "command": "/opt/my tools/hard-eng", "args": ["hook"]}]}"#;
    let empty =
        r#"            {"hooks": [{"type": "command", "command": "hard-eng hook", "args": []}]}"#;
    let check = r#"            {"hooks": [{"type": "command", "command": "hard-eng", "args": ["check", "hook"]}]}"#;
    let other_exec = r#"            {"hooks": [{"type": "command", "command": "echo", "args": ["hard-eng", "hook"]}]}"#;
    let mixed = r#"            {"matcher": "Bash", "hooks": [{"type": "command", "command": "./mine.sh"}, {"type": "command", "command": "hard-eng hook"}]}"#;
    let left = r#"            {"matcher": "Bash", "hooks": [{"type": "command", "command": "./mine.sh"}]}"#;
    let wrapped: Vec<[String; 2]> = [
        "command -v hard-eng >/dev/null || exit 0; hard-eng hook",
        "env FOO=1 hard-eng hook",
        "FOO=1 hard-eng hook",
        "timeout 60 /opt/tools/hard-eng hook",
        "sh -c 'hard-eng hook'",
        "hard-eng hook || true",
        r#"export PATH="$HOME/.cargo/bin:$PATH"; hard-eng hook"#,
        r#"PATH="$HOME/bin:$PATH"; hard-eng hook"#,
        r#"[ -x "$HOME/bin/hard-eng" ] && "$HOME/bin/hard-eng" hook"#,
        r#"[[ -n "$SKIP" ]] || hard-eng hook"#,
        "unset GIT_DIR; hard-eng hook",
        "hard-eng hook 2>>/tmp/log",
        "! hard-eng hook",
        "(hard-eng hook)",
        "hard-eng hook &",
        "hard-eng hook --quiet",
        r#""$(dirname "$0")/hard-eng" hook"#,
        "hard-eng hook <<< x",
    ]
    .iter()
    .map(|command| serde_json::json!(command).to_string())
    .chain([
        r#""env", "args": ["hard-eng", "hook"]"#.to_owned(),
        r#""bash", "args": ["-c", "hard-eng hook || true"]"#.to_owned(),
    ])
    .map(|command| {
        [
            format!(r#"            {{"matcher": "Edit|Bash", "hooks": [{{"type": "command", "command": {command}}}, {{"type": "command", "command": "./mine.sh"}}]}}"#),
            format!(r#"            {{"hooks": [{{"type": "command", "command": {command}}}]}}"#),
        ]
    })
    .collect();
    let edits = r#"            {"matcher": "Edit", "hooks": [{"type": "command", "command": "env hard-eng hook"}]}"#;
    let any = r#"            {"matcher": ".*", "hooks": [{"type": "command", "command": "env hard-eng hook"}]}"#;
    let stop = r#"            {"matcher": "x", "hooks": [{"type": "command", "command": "env hard-eng hook"}]}"#;
    let named =
        r#"            {"hooks": [{"type": "command", "command": "command -v hard-eng hook"}]}"#;
    let bare_guard =
        r#"            {"hooks": [{"type": "command", "command": "exec hard-eng hook"}]}"#;
    let bare_stop = r#"            {"matcher": "", "hooks": [{"type": "command", "command": "nice hard-eng hook"}]}"#;
    let rows = [
        (
            "no group",
            vec![mine],
            vec![other],
            vec![mine, OWN_GUARD],
            vec![other, OWN_STOP],
        ),
        (
            "an old group",
            vec![path, mine],
            vec![old, other],
            vec![OWN_GUARD, mine],
            vec![OWN_STOP, other],
        ),
        (
            "two groups",
            vec![mine, path, quoted],
            vec![old, old],
            vec![mine, OWN_GUARD],
            vec![OWN_STOP],
        ),
        (
            "an old one and the present one",
            vec![path, mine, OWN_GUARD],
            vec![OWN_STOP, old],
            vec![mine, OWN_GUARD],
            vec![OWN_STOP],
        ),
        (
            "each spelling of the command",
            vec![spaced, single, check, built, escaped],
            vec![exec, other_exec, exec_path, empty],
            vec![OWN_GUARD, check],
            vec![OWN_STOP, other_exec],
        ),
        (
            "a shared group",
            vec![mixed],
            vec![other, OWN_STOP],
            vec![left, OWN_GUARD],
            vec![other, OWN_STOP],
        ),
        (
            "a wrapper beside an own group",
            vec![path, bare_guard],
            vec![old, bare_stop],
            vec![bare_guard],
            vec![bare_stop],
        ),
        (
            "a wrapper for every tool, and one with a matcher that Stop does not use",
            vec![any],
            vec![stop],
            vec![any],
            vec![stop],
        ),
        (
            "a wrapper that no shell command reaches, and one that runs nothing",
            vec![edits],
            vec![named],
            vec![edits, OWN_GUARD],
            vec![named, OWN_STOP],
        ),
    ];
    let kept = wrapped.iter().map(|[guard, stop]| {
        let (guard, stop) = (vec![guard.as_str()], vec![stop.as_str()]);
        ("a wrapper", guard.clone(), stop.clone(), guard, stop)
    });
    let rows = rows.into_iter().chain(kept);
    let root = scratch::scratch("install-hooks-kept")?;
    for (case, guards, stops, wanted_guards, wanted_stops) in rows {
        for (name, line) in HOOK_FILES.iter().zip(["\n", "\r\n"]) {
            let mut text = for_client(name, &settings(&guards, &stops));
            if case == "no group" {
                text = text.replace(NO_LINES, "\n}");
            }
            support::write(&root, name, &text.replace('\n', line))?;
        }
        installed(&root)?;
        let is_for_all =
            |group: &&str| *group == any || *group != check && !group.contains("\"matcher\"");
        let is_covered = wanted_guards.iter().any(is_for_all);
        for (name, line) in HOOK_FILES.iter().zip(["\n", "\r\n"]) {
            let mut guards = wanted_guards.clone();
            guards.extend((*name == HOOK_FILES[1] && !is_covered).then_some(OWN_PATCH));
            let mut wanted = for_client(name, &settings(&guards, &wanted_stops));
            if case == "no group" && name != &".claude/settings.json" {
                wanted = wanted.replace(NO_LINES, "\n}");
            }
            assert_eq!(
                read(&root, name)?,
                wanted.replace('\n', line),
                "{case}: {name}"
            );
        }
        assert_eq!(installed(&root)?, "hard-eng install: unchanged\n", "{case}");
    }
    Ok(())
}

#[test]
fn install_keeps_the_tabs_line_ends_and_short_lists_of_each_json_file() -> Tested {
    let root = scratch::scratch("install-json-form")?;
    let group = r#"{"hooks": [{"type": "command", "command": "./mine.sh", "args": ["x", "y"]}]}"#;
    let end = "\r\n}\r\n";
    // Each file as what stands before the first place that install adds to, and what ends it.
    let files = [
        (
            HOOK_FILES[0],
            "{\r\n\t\"permissions\": {\"allow\": [\"Read\", \"Edit\"], \"deny\": []},\r\n\t\"env\": {\"A\": \"1\"}".to_owned(),
            "",
        ),
        (
            HOOK_FILES[1],
            format!("{{\r\n\t\"note\": [\"a\", \"b\"],\r\n\t\"hooks\": {{\r\n\t\t\"Stop\": [{group}"),
            "]\r\n\t}",
        ),
        (
            ANTIGRAVITY,
            format!("{{\r\n\t\"mine\": {{\"Stop\": [{group}]}}"),
            "",
        ),
    ];
    for (name, head, close) in &files {
        support::write(&root, name, &format!("{head}{close}{end}"))?;
    }
    let servers = "{\r\n\t\"mcpServers\": {\"a\": {\"command\": \"npx\", \"args\": [\"-y\", \"b\"]}}\r\n}\r\n";
    support::write(&root, ".mcp.json", servers)?;
    installed(&root)?;
    let mut written = Vec::new();
    for (name, head, close) in &files {
        let now = read(&root, name)?;
        assert!(now.starts_with(head.as_str()), "{name}: {now:?}");
        let tail = if close.is_empty() {
            end.to_owned()
        } else {
            format!("\r\n\t}}{end}")
        };
        assert!(now.ends_with(&tail), "{name}: {now:?}");
        assert!(now.contains("hard-eng hook"), "{name}: {now:?}");
        assert!(
            !now.replace("\r\n", "").contains(['\r', '\n']),
            "{name}: {now:?}"
        );
        let spaced = now.split("\r\n").any(|line| line.starts_with(' '));
        assert!(!spaced, "{name}: {now:?}");
        written.push(now);
    }
    assert_eq!(installed(&root)?, "hard-eng install: unchanged\n");
    for ((name, ..), first) in files.iter().zip(written) {
        assert_eq!(read(&root, name)?, first, "{name}");
    }
    assert_eq!(read(&root, ".mcp.json")?, servers);
    Ok(())
}

#[test]
fn a_hook_file_with_a_byte_order_mark_is_refused_with_that_word() -> Tested {
    for name in HOOK_FILES {
        let root = scratch::scratch("install-hooks-mark")?;
        support::write(&root, name, "\u{feff}{}")?;
        assert!(refused(&root, name)?.contains(&format!("{name} starts with a byte order mark.")));
    }
    Ok(())
}

#[test]
fn a_hook_of_the_person_in_a_hooks_folder_is_not_the_older_program() -> Tested {
    let root = scratch::scratch("install-hooks-near")?;
    support::write(&root, ".hooks/format.sh", "#!/bin/sh\n")?;
    for (key, value) in [
        ("command", serde_json::json!("echo .hooks")),
        ("command", serde_json::json!(".hooks/format.sh")),
        (
            "command",
            serde_json::json!("sh \"$CLAUDE_PROJECT_DIR/.hooks/format.sh\""),
        ),
        (
            "command",
            serde_json::json!("python3 .hooks/my-hard-eng.py"),
        ),
        ("command", serde_json::json!("python3 my.hooks/hard-eng.py")),
        (
            "command",
            serde_json::json!("python3 .hooks/hard-eng.py.txt"),
        ),
        ("command", serde_json::json!("ls .hooks-old/")),
        ("command", serde_json::json!(".githooks/pre-push")),
        ("args", serde_json::json!([".hooks/format.sh", "stop"])),
        (
            "prompt",
            serde_json::json!("Never run python3 .hooks/hard-eng.py stop claude"),
        ),
        ("statusMessage", serde_json::json!(".hooks/polling.py")),
    ] {
        let mut handler = serde_json::json!({ "type": "command", "command": "sh" });
        handler[key] = value.clone();
        let text = serde_json::json!({ "note": ".hooks/hard-eng.py", "hooks": {
            "SessionStart": [{ "hooks": [handler] }]
        }});
        support::write(&root, ".claude/settings.json", &text.to_string())?;
        installed(&root)?;
        let kept: serde_json::Value = serde_json::from_str(&read(&root, ".claude/settings.json")?)?;
        assert_eq!(
            kept.pointer("/hooks/SessionStart/0"),
            text.pointer("/hooks/SessionStart/0")
        );
    }
    Ok(())
}

const NEW_ANTIGRAVITY: &str = r#"{
  "hard-eng": {
    "SessionStart": [
      {
        "type": "command",
        "command": "hard-eng hook",
        "timeout": 10
      }
    ],
    "PreToolUse": [
      {
        "matcher": "run_command|write_file|edit_file",
        "hooks": [
          {
            "type": "command",
            "command": "hard-eng hook",
            "timeout": 10
          }
        ]
      }
    ],
    "Stop": [
      {
        "type": "command",
        "command": "hard-eng hook",
        "timeout": 40
      }
    ]
  }
}
"#;

#[test]
fn install_writes_the_hooks_of_antigravity_in_its_own_form() -> Tested {
    let root = scratch::scratch("install-antigravity")?;
    installed(&root)?;
    assert_eq!(read(&root, ANTIGRAVITY)?, NEW_ANTIGRAVITY);
    let ino = fs::metadata(root.join(ANTIGRAVITY))?.ino();
    installed(&root)?;
    assert_eq!(fs::metadata(root.join(ANTIGRAVITY))?.ino(), ino);

    let theirs = r#"  "lint": { "enabled": false, "PostToolUse": [{ "matcher": "run_command",   "hooks": [{ "command": "./lint.sh" }] }],
    "Stop": [{ "command": "echo hard-eng hook" }] }"#;
    let own = NEW_ANTIGRAVITY.trim_start_matches("{\n");
    let both = format!("{{\n{theirs},\n{own}");
    support::write(&root, ANTIGRAVITY, &format!("{{\n{theirs}\n}}\n"))?;
    installed(&root)?;
    assert_eq!(read(&root, ANTIGRAVITY)?, both);
    let older = both.replace("\"timeout\": 40", "\"timeout\": 600");
    let older = older.replace(
        "\"run_command|write_file|edit_file\",\n",
        "\"run_command\",\n",
    );
    assert_ne!(older, both);
    support::write(&root, ANTIGRAVITY, &older)?;
    installed(&root)?;
    assert_eq!(read(&root, ANTIGRAVITY)?, both);
    assert_eq!(installed(&root)?, "hard-eng install: unchanged\n");
    Ok(())
}

#[test]
fn a_wrapper_or_another_place_in_the_file_of_antigravity_leaves_no_second_hook() -> Tested {
    let root = scratch::scratch("install-antigravity-wrapped")?;
    let read_back = || -> Result<serde_json::Value, Box<dyn Error>> {
        Ok(serde_json::from_str(&read(&root, ANTIGRAVITY)?)?)
    };
    let wrapped = serde_json::json!({ "command": "env hard-eng hook" });
    let mine = serde_json::json!({ "command": "./mine.sh" });
    for (matcher, is_wrapped) in [
        ("run_command", true),
        ("*", true),
        ("write_file", false),
        ("Bash", false),
    ] {
        let text = serde_json::json!({ "mine": {
            "PreToolUse": [{ "matcher": matcher, "hooks": [wrapped] }],
            "Stop": [{ "command": "/opt/hard-eng hook" }, mine],
            "SessionStart": [wrapped],
        }});
        support::write(&root, ANTIGRAVITY, &text.to_string())?;
        installed(&root)?;
        let now = read_back()?;
        let guard = now.pointer("/hard-eng/PreToolUse");
        assert_eq!(guard.is_none(), is_wrapped, "{matcher}: {now}");
        assert_eq!(now.pointer("/hard-eng/SessionStart"), None, "{now}");
        assert_eq!(now["mine"]["Stop"], serde_json::json!([mine]), "{now}");
        assert_eq!(now["hard-eng"]["Stop"][0]["timeout"], 40, "{now}");
        assert_eq!(now["mine"]["PreToolUse"], text["mine"]["PreToolUse"]);
        assert_eq!(installed(&root)?, "hard-eng install: unchanged\n");
    }
    let mut off = serde_json::json!({ "mine": { "enabled": false, "Stop": [wrapped] } });
    support::write(&root, ANTIGRAVITY, &off.to_string())?;
    installed(&root)?;
    assert_eq!(read_back()?["hard-eng"]["Stop"][0]["timeout"], 40);
    off["mine"]["enabled"] = true.into();
    support::write(&root, ANTIGRAVITY, &off.to_string())?;
    installed(&root)?;
    assert_eq!(read_back()?["hard-eng"]["Stop"], serde_json::Value::Null);
    Ok(())
}

#[test]
fn a_file_of_antigravity_that_cannot_work_is_refused() -> Tested {
    let root = scratch::scratch("install-antigravity-refused")?;
    for (text, part) in [
        (r#"{"mine": []}"#, "mine in .agents/hooks.json has a shape"),
        (
            r#"{"mine": {"Stop": {}}}"#,
            "mine.Stop in .agents/hooks.json has a shape",
        ),
        (
            r#"{"mine": {"Stop": ["a"]}}"#,
            "mine.Stop in .agents/hooks.json has a shape",
        ),
        (
            r#"{"mine": {"PreToolUse": [{"command": "a"}]}}"#,
            "mine.PreToolUse in .agents/hooks.json has a shape",
        ),
        (
            r#"{"hard-eng": {"enabled": false}}"#,
            "turns the hooks of Hard Eng off",
        ),
        (
            r#"{"old": {"Stop": [{"command": "python3 .hooks/hard-eng.py stop agy"}]}}"#,
            "which is an older Hard Eng",
        ),
        ("{ // mine\n}", "is not one strict JSON object"),
    ] {
        support::write(&root, ANTIGRAVITY, text)?;
        let said = refused(&root, text)?;
        assert!(said.contains(part), "{text}: {said}");
    }
    Ok(())
}

#[test]
fn a_hook_of_the_project_stays_in_each_spelling_of_its_folder() -> Tested {
    let root = scratch::scratch("install-hooks-spelled")?;
    support::write(&root, "scripts/hook.sh", "#!/bin/sh\n")?;
    symlink("scripts", root.join("linked"))?;
    let outside = scratch::scratch("install-hooks-spelled-link")?;
    symlink(&root, outside.join("project"))?;
    let real = hard_eng::git::shown(&root.join("scripts/hook.sh"));
    let through = hard_eng::git::shown(&outside.join("project/scripts/hook.sh"));
    let spelled = [
        "scripts/hook.sh",
        "./scripts/./hook.sh",
        "scripts/../scripts/hook.sh",
        "linked/hook.sh",
        "\"$CLAUDE_PROJECT_DIR\"/linked/hook.sh",
        &real,
        &through,
    ];
    let handlers = spelled.map(|command| serde_json::json!({ "command": command }));
    let group = serde_json::json!({ "matcher": "Bash", "hooks": handlers });
    let text = serde_json::json!({ "hooks": { "PreToolUse": [group], "Stop": [group] } });
    for name in HOOK_FILES {
        support::write(&root, name, &text.to_string())?;
    }
    let text = serde_json::json!({ "mine": { "PreToolUse": [group], "Stop": handlers } });
    support::write(&root, ANTIGRAVITY, &text.to_string())?;
    installed(&root)?;
    for name in HOOK_FILES {
        let now: serde_json::Value = serde_json::from_str(&read(&root, name)?)?;
        for event in ["PreToolUse", "Stop"] {
            let groups = now["hooks"][event].as_array().ok_or("no list")?;
            assert_eq!(groups.first(), Some(&group), "{name} {event}");
            let has_patches = name == ".codex/hooks.json" && event == "PreToolUse";
            let count = 2 + usize::from(has_patches);
            assert_eq!(groups.len(), count, "{name} {event}");
        }
    }
    let now: serde_json::Value = serde_json::from_str(&read(&root, ANTIGRAVITY)?)?;
    assert_eq!(now["mine"], text["mine"]);
    assert_eq!(installed(&root)?, "hard-eng install: unchanged\n");
    Ok(())
}

#[test]
fn each_hook_of_the_older_program_is_refused() -> Tested {
    let root = scratch::scratch("install-hooks-older")?;
    let shell = |command: &str| serde_json::json!({ "type": "command", "command": command });
    for handler in [
        shell("python3 \"$(git rev-parse --show-toplevel)/.hooks/hard-eng.py\" session claude"),
        shell("python3 \"$CLAUDE_PROJECT_DIR/.hooks/failures.py\" 2>/dev/null || true"),
        shell("python3 '.hooks/polling.py'"),
        shell("cd x && ./.hooks/previews.py"),
        serde_json::json!({ "command": "python3", "args": ["${CLAUDE_PROJECT_DIR}/.hooks/hard-eng.py", "stop"] }),
        serde_json::json!({ "command": "/a b/.hooks/hard-eng.py", "args": ["stop"] }),
    ] {
        for name in HOOK_FILES {
            let text = serde_json::json!({ "hooks": { "Stop": [{ "hooks": [handler] }] } });
            support::write(&root, name, &text.to_string())?;
            let said = refused(&root, name)?;
            assert!(
                said.contains("which is an older Hard Eng"),
                "{handler}: {said}"
            );
            fs::remove_file(root.join(name))?;
        }
    }
    Ok(())
}

#[test]
fn a_rewritten_hook_file_keeps_its_mode_and_a_failed_write_removes_a_new_folder() -> Tested {
    let root = scratch::scratch("install-hooks-fails")?;
    let large = format!("{{\"note\": \"{}\"}}\n", "x".repeat(1 << 20));
    support::write(&root, ".codex/hooks.json", &large)?;
    let codex = root.join(".codex/hooks.json");
    fs::set_permissions(&codex, fs::Permissions::from_mode(0o600))?;
    let before = tree(&root)?;
    let out = under_size_limit(&root, true)?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains("cannot write .codex/hooks.json"), "{said}");
    assert_eq!(tree(&root)?, before, "{said}");
    follow(&said, &root)?;
    assert_eq!(fs::metadata(&codex)?.mode() & 0o777, 0o600);
    Ok(())
}

#[test]
fn an_edit_to_a_hook_file_while_install_runs_is_kept_and_install_refuses() -> Tested {
    let large = "own text\n".repeat(1 << 21);
    let (root, out) = edited_midway(
        "install-hooks-changed-midway",
        |root| {
            support::write(root, "AGENTS.override.md", &large)?;
            support::write(root, ".claude/settings.json", "{}\n")?;
            Ok(())
        },
        |root| {
            support::write(root, ".claude/settings.json", "{\"model\": \"own\"}\n")?;
            Ok(())
        },
    )?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        said.contains(".claude/settings.json changed while install ran, so install did not write it. AGENTS.md, AGENTS.override.md is already written"),
        "{said}"
    );
    assert_eq!(
        read(&root, ".claude/settings.json")?,
        "{\"model\": \"own\"}\n"
    );
    let left: Vec<PathBuf> = tree(&root)?.into_keys().collect();
    let wanted = [
        ".claude",
        ".claude/settings.json",
        "AGENTS.md",
        "AGENTS.override.md",
    ];
    assert_eq!(left, wanted.map(PathBuf::from));
    follow(&said, &root)?;
    assert!(read(&root, ".claude/settings.json")?.contains("\"model\": \"own\""));
    Ok(())
}

struct Kind {
    name: &'static str,
    root: PathBuf,
    base: String,
    workspace: bool,
    modules: bool,
    map: bool,
    tsconfig: bool,
    repo: Option<ws::Repo>,
}

fn plain_kind(name: &'static str, files: &[(&str, &str)]) -> Result<Kind, Box<dyn Error>> {
    let root = scratch::scratch(&format!("install-truth-{name}"))?;
    ws::git(&root, &["init", "-q"])?;
    for (path, text) in files {
        support::write(&root, path, text)?;
        ws::git(&root, &["add", "--", path])?;
    }
    ws::git(&root, &["commit", "-q", "--allow-empty", "-m", "base"])?;
    let base = ws::git(&root, &["rev-parse", "HEAD"])?;
    support::write(&root, "notes.txt", "a change\n")?;
    Ok(Kind {
        name,
        root,
        base,
        workspace: false,
        modules: false,
        map: false,
        tsconfig: false,
        repo: None,
    })
}

fn fixture_kind(
    name: &'static str,
    modules: bool,
    removed: &[&str],
) -> Result<Kind, Box<dyn Error>> {
    let mut repo = if modules {
        ws::ready(&format!("install-truth-{name}"))?
    } else {
        ws::repo(&format!("install-truth-{name}"), false)?
    };
    for path in removed {
        ws::git(&repo.root, &["rm", "-q", "--", path])?;
        ws::git(&repo.root, &["commit", "-q", "-m", "remove a file"])?;
        repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
    }
    repo.append(
        "packages/shared/src/list.ts",
        "\nexport const truthLine = 1;\n",
    )?;
    Ok(Kind {
        name,
        root: repo.root.clone(),
        base: repo.base.clone(),
        workspace: true,
        modules,
        map: !removed.contains(&"hard-eng.json"),
        tsconfig: !removed.contains(&"packages/shared/tsconfig.json"),
        repo: Some(repo),
    })
}

fn run_line(kind: &Kind, command: &str) -> Result<Output, Box<dyn Error>> {
    match (&kind.repo, command) {
        (Some(repo), "check" | "verify") => repo.run(command),
        _ => ws::hard_eng(&kind.root, &[command, "--base", &kind.base]),
    }
}

/// Each command with a base, and if it needs installed packages, a deploy map and a tsconfig.json in each package.
const NEEDS: [(&str, bool, bool, bool); 8] = [
    ("check", true, false, true),
    // `check` ran before, and its failed job fails `verify` on the same tree.
    ("verify", true, false, true),
    ("faults", false, false, false),
    ("scripts", false, false, false),
    ("format", false, false, false),
    ("jobs", false, false, false),
    ("units", false, true, false),
    ("impact", false, true, false),
];

#[test]
fn each_command_with_a_base_passes_in_each_kind_of_project_that_has_what_it_needs() -> Tested {
    let kinds = [
        plain_kind("plain", &[])?,
        plain_kind(
            "empty-workspace",
            &[(
                "package.json",
                "{\"name\":\"root\",\"private\":true,\"workspaces\":[\"packages/*\"]}\n",
            )],
        )?,
        fixture_kind("workspace", true, &[])?,
        fixture_kind("not-installed", false, &[])?,
        fixture_kind("no-deploy-map", true, &["hard-eng.json"])?,
        fixture_kind("no-tsconfig", true, &["packages/shared/tsconfig.json"])?,
    ];
    let named: BTreeSet<&str> = NEEDS.iter().map(|(command, ..)| *command).collect();
    let usage = usage_forms(&usage_line()?);
    let with_a_base: BTreeSet<&str> = usage
        .iter()
        .filter_map(|form| form.strip_suffix(" --base <commit>"))
        .filter(|command| !["review", "look"].contains(command))
        .collect();
    assert_eq!(with_a_base, named);
    for (command, needs_modules, needs_map, needs_tsconfig) in NEEDS {
        for kind in &kinds {
            let is_other = kind.name == "plain" && !needs_map;
            let expected = is_other
                || kind.workspace
                    && (kind.modules || !needs_modules)
                    && (kind.map || !needs_map)
                    && (kind.tsconfig || !needs_tsconfig);
            let out = run_line(kind, command)?;
            let said = ws::text(&out.stderr);
            assert_eq!(
                out.status.code() == Some(0),
                expected,
                "{command} in {}: {said}",
                kind.name
            );
            if !expected && kind.name == "empty-workspace" {
                assert!(
                    said.contains("no package was found"),
                    "{command} in {}: {said}",
                    kind.name
                );
            }
        }
    }
    let workspace = kinds
        .get(2)
        .and_then(|kind| kind.repo.as_ref())
        .ok_or("workspace kind")?;
    let records = workspace.records(&["js-format", "js-lint", "js-types", "switch-offs-added"])?;
    assert_eq!(records.len(), 4, "{:?}", records.keys());
    for kind in &kinds {
        let dirty = run_line(kind, "review")?;
        assert!(
            ws::text(&dirty.stderr).contains("in no commit"),
            "{dirty:?}"
        );
        ws::git(&kind.root, &["add", "-A"])?;
        ws::git(&kind.root, &["commit", "-q", "-m", "change"])?;
        let brief = ws::text(&run_line(kind, "review")?.stdout);
        assert!(brief.starts_with("Review brief: round 1 "), "{}", kind.name);
        if kind.name != "empty-workspace" {
            let looked = run_line(kind, "look")?;
            assert_eq!(looked.status.code(), Some(0), "{}: {looked:?}", kind.name);
        }
    }
    Ok(())
}

#[test]
fn python_and_dart_projects_get_their_own_jobs() -> Tested {
    let python = plain_kind(
        "python",
        &[
            ("pyproject.toml", "[project]\nname = \"shop\"\n"),
            ("app/main.py", "ONE = 1\n"),
            (
                "tests/test_main.py",
                "def test_one() -> None:\n    assert True\n",
            ),
        ],
    )?;
    let dart = plain_kind(
        "dart",
        &[
            ("pubspec.yaml", "name: shop\n"),
            ("lib/main.dart", "int one() => 1;\n"),
            ("test/main_test.dart", "void main() {}\n"),
        ],
    )?;
    for (kind, language, changed, wanted) in [
        (
            &python,
            "Python",
            "app/main.py",
            &[
                jobs::PY_FORMAT,
                jobs::PY_LINT,
                jobs::PY_TYPES,
                jobs::PY_WHOLE,
                jobs::PY_TEST,
                jobs::PY_COVERED,
            ][..],
        ),
        (
            &dart,
            "Dart",
            "lib/main.dart",
            &[
                jobs::DART_FORMAT,
                jobs::DART_DEAD_CODE,
                jobs::ANALYZE,
                jobs::DART_TEST,
                jobs::DART_COVERED,
            ],
        ),
    ] {
        support::write(&kind.root, changed, "TWO  =  2\n")?;
        let out = run_line(kind, "jobs")?;
        assert_eq!(out.status.code(), Some(0), "{}", ws::text(&out.stderr));
        let said: Value = serde_json::from_slice(&out.stdout)?;
        let listed: Vec<&str> = said["jobs"]
            .as_array()
            .ok_or("no jobs")?
            .iter()
            .filter_map(|job| job["job"].as_str())
            .collect();
        for job in wanted {
            assert!(listed.contains(job), "{language}: {job}: {listed:?}");
        }
    }
    // A job of another language stays away, also when the packages change.
    for (kind, lock, excepted) in [
        (
            &python,
            "uv.lock",
            &[jobs::DEAD_CODE, jobs::DART_DEAD_CODE][..],
        ),
        (&dart, "pubspec.lock", &[]),
    ] {
        support::write(&kind.root, lock, "version = 1\n")?;
        let out = run_line(kind, "jobs")?;
        let said: Value = serde_json::from_slice(&out.stdout)?;
        let listed = said["jobs"].as_array().ok_or("no jobs")?;
        let has_packages = listed.iter().any(|job| job["job"] == *jobs::PACKAGES);
        assert!(has_packages, "{lock}: {listed:?}");
        for job in excepted {
            assert!(
                listed.iter().all(|other| other["job"] != **job),
                "{lock}: {job}"
            );
        }
        fs::remove_file(kind.root.join(lock))?;
    }
    let out = run_line(&python, "format")?;
    assert_eq!(out.status.code(), Some(0), "{}", ws::text(&out.stderr));
    assert_eq!(
        fs::read_to_string(python.root.join("app/main.py"))?,
        "TWO = 2\n"
    );
    Ok(())
}
#[cfg(target_os = "linux")]
const ATTEMPTS: usize = 20;

const PAUSE: std::time::Duration = std::time::Duration::from_micros(200);

#[cfg(target_os = "linux")]
const OVERRIDE: &str = "AGENTS.override.md";

#[cfg(target_os = "linux")]
const LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

#[cfg(target_os = "linux")]
#[derive(Default)]
struct Seen {
    opens: usize,
    closes: usize,
    moved: Vec<std::ffi::OsString>,
}

#[cfg(target_os = "linux")]
impl Seen {
    fn take(&mut self, watch: &nix::sys::inotify::Inotify) -> Tested {
        use nix::sys::inotify::AddWatchFlags;
        loop {
            let events = match watch.read_events() {
                Ok(events) => events,
                Err(nix::errno::Errno::EAGAIN) => return Ok(()),
                Err(error) => return Err(error.into()),
            };
            for event in events {
                let ours = event.name.as_deref() == Some(std::ffi::OsStr::new(OVERRIDE));
                if event.mask.contains(AddWatchFlags::IN_MOVED_TO) {
                    self.moved.extend(event.name);
                } else if ours && event.mask.contains(AddWatchFlags::IN_OPEN) {
                    self.opens += 1;
                } else if ours && event.mask.contains(AddWatchFlags::IN_CLOSE_NOWRITE) {
                    self.closes += 1;
                }
            }
        }
    }

    fn moved(&self, name: &str) -> bool {
        self.moved.iter().any(|moved| moved == name)
    }
}

struct Held {
    child: Option<std::process::Child>,
    folder: PathBuf,
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child
            && matches!(child.try_wait(), Ok(None))
        {
            if let Ok(id) = i32::try_from(child.id()) {
                nix::sys::signal::killpg(
                    nix::unistd::Pid::from_raw(id),
                    nix::sys::signal::Signal::SIGKILL,
                )
                .ok();
            }
            child.kill().ok();
            child.wait().ok();
        }
        fs::remove_dir_all(&self.folder).ok();
    }
}

impl Held {
    fn ended(&mut self, limit: std::time::Duration, what: &str) -> Result<Output, Box<dyn Error>> {
        let child = self.child.as_mut().ok_or("no child")?;
        drop(child.stdin.take());
        let deadline = std::time::Instant::now() + limit;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if std::time::Instant::now() > deadline {
                return Err(format!("{what} did not end in {} seconds", limit.as_secs()).into());
            }
            std::thread::sleep(PAUSE);
        };
        let mut stdout = Vec::new();
        if let Some(mut pipe) = child.stdout.take() {
            std::io::Read::read_to_end(&mut pipe, &mut stdout)?;
        }
        let mut stderr = Vec::new();
        if let Some(mut pipe) = child.stderr.take() {
            std::io::Read::read_to_end(&mut pipe, &mut stderr)?;
        }
        Ok(Output {
            status,
            stdout,
            stderr,
        })
    }
}

#[cfg(target_os = "linux")]
struct Caught {
    held: Held,
    large: String,
    out: Output,
}

#[cfg(target_os = "linux")]
fn large_override(root: &Path) -> Result<String, Box<dyn Error>> {
    support::write(root, "AGENTS.md", "own line\n")?;
    let large = "own override text\n".repeat(1 << 20);
    support::write(root, OVERRIDE, &large)?;
    Ok(large)
}

#[cfg(target_os = "linux")]
fn spawn_install(root: &Path) -> Result<std::process::Child, Box<dyn Error>> {
    Ok(named::named(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["install", "--root"])
        .arg(root)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?)
}

#[cfg(target_os = "linux")]
fn stopped(pid: u32) -> Result<bool, Box<dyn Error>> {
    let stat = format!("/proc/{pid}/stat");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < deadline {
        let text = fs::read_to_string(&stat)?;
        match text
            .rsplit_once(") ")
            .and_then(|(_, rest)| rest.chars().next())
        {
            Some('T' | 't') => return Ok(true),
            Some('Z' | 'X') => return Ok(false),
            _ => std::thread::sleep(PAUSE),
        }
    }
    Err(format!("install {pid} neither stopped nor ended in 30 seconds").into())
}

#[cfg(target_os = "linux")]
fn holds_override(pid: u32, root: &Path) -> Result<Option<u64>, Box<dyn Error>> {
    let file = fs::canonicalize(root.join(OVERRIDE))?;
    for entry in fs::read_dir(format!("/proc/{pid}/fd"))? {
        let entry = entry?;
        if fs::read_link(entry.path()).is_ok_and(|target| target == file) {
            return Ok(Some(entry.file_name().to_str().ok_or("fd name")?.parse()?));
        }
    }
    Ok(None)
}

#[cfg(target_os = "linux")]
fn stopped_after_the_whole_read(pid: u32, root: &Path) -> Result<bool, Box<dyn Error>> {
    let Some(fd) = holds_override(pid, root)? else {
        return Ok(false);
    };
    let size = fs::metadata(root.join(OVERRIDE))?.len();
    let info = fs::read_to_string(format!("/proc/{pid}/fdinfo/{fd}"))?;
    let pos: u64 = info
        .lines()
        .find_map(|line| line.strip_prefix("pos:"))
        .ok_or("fdinfo pos")?
        .trim()
        .parse()?;
    let call = fs::read_to_string(format!("/proc/{pid}/syscall"))?;
    let args: Vec<u64> = call
        .split_whitespace()
        .skip(1)
        .take(3)
        .map(|arg| u64::from_str_radix(arg.trim_start_matches("0x"), 16))
        .collect::<Result<_, _>>()?;
    Ok(pos == size && matches!(args[..], [call_fd, _, asked] if call_fd == fd && asked >= size))
}

#[cfg(target_os = "linux")]
fn inside_the_reread(seen: &Seen, pid: u32, root: &Path) -> Result<bool, Box<dyn Error>> {
    Ok(seen.opens >= 2
        && seen.closes < 2
        && !seen.moved(OVERRIDE)
        && holds_override(pid, root)?.is_some())
}

#[cfg(target_os = "linux")]
fn append(root: &Path, name: &str) -> Tested {
    let mut file = fs::OpenOptions::new().append(true).open(root.join(name))?;
    Ok(std::io::Write::write_all(
        &mut file,
        b"appended during install\n",
    )?)
}

#[cfg(target_os = "linux")]
fn installed_without_the_edit(root: &Path, large: &str, out: &Output) -> Tested {
    let said = String::from_utf8(out.stderr.clone())?;
    let fault = format!(
        "a run without the edit ended with {:?}: {said}",
        out.status.code()
    );
    if out.status.code() != Some(0) || !said.is_empty() {
        return Err(fault.into());
    }
    let left: Vec<PathBuf> = tree_beside_hooks(root)?.into_keys().collect();
    let right = out.stdout.starts_with(b"hard-eng install: wrote AGENTS.md, AGENTS.override.md, .claude/settings.json, .codex/hooks.json, .codex/rules/hard-eng.rules, .agents/hooks.json, .claude/output-styles/plain-ste.md, .worktreeinclude\n")
        && read(root, "AGENTS.md")? == format!("{}\nown line\n", marked_block())
        && read(root, OVERRIDE)? == format!("{}\n{large}", override_block())
        && left == [PathBuf::from("AGENTS.md"), PathBuf::from(OVERRIDE)];
    if right {
        Ok(())
    } else {
        Err(format!("{fault}, and the files or the output are wrong").into())
    }
}

#[cfg(target_os = "linux")]
fn catch_window(
    name: &str,
    start: impl Fn(&Path) -> Result<std::process::Child, Box<dyn Error>>,
    reached: impl Fn(&Seen) -> bool,
    inside: impl Fn(&Seen, u32, &Path) -> Result<bool, Box<dyn Error>>,
    edit: &str,
) -> Result<Caught, Box<dyn Error>> {
    use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
    use nix::sys::signal::{Signal, kill};
    for attempt in 1..=ATTEMPTS {
        let root = scratch::scratch(&format!("{name}-{attempt}"))?;
        let mut held = Held {
            child: None,
            folder: root.clone(),
        };
        let large = large_override(&root)?;
        let watch = Inotify::init(InitFlags::IN_NONBLOCK | InitFlags::IN_CLOEXEC)?;
        watch.add_watch(
            root.as_path(),
            AddWatchFlags::IN_OPEN | AddWatchFlags::IN_CLOSE_NOWRITE | AddWatchFlags::IN_MOVED_TO,
        )?;
        let child = held.child.insert(start(&root)?);
        let pid = nix::unistd::Pid::from_raw(i32::try_from(child.id())?);
        let mut seen = Seen::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let hit = loop {
            seen.take(&watch)?;
            if reached(&seen) {
                kill(pid, Signal::SIGSTOP)?;
                if !stopped(child.id())? {
                    break false;
                }
                let decided = seen.take(&watch).and_then(|()| {
                    let hit = inside(&seen, child.id(), &root)?;
                    if hit {
                        append(&root, edit)?;
                    }
                    Ok(hit)
                });
                kill(pid, Signal::SIGCONT)?;
                break decided?;
            }
            if child.try_wait()?.is_some() {
                seen.take(&watch)?;
                if reached(&seen) {
                    break false;
                }
                let out = held.ended(LIMIT, "install")?;
                return Err(format!(
                    "install ended with {:?} before the window opened: {}",
                    out.status.code(),
                    String::from_utf8(out.stderr)?
                )
                .into());
            }
            if std::time::Instant::now() > deadline {
                return Err(format!(
                    "install {} neither reached the window nor ended in 60 seconds",
                    child.id()
                )
                .into());
            }
            std::thread::sleep(PAUSE);
        };
        let out = held.ended(LIMIT, "install")?;
        if hit {
            println!("attempts {attempt}");
            return Ok(Caught { held, large, out });
        }
        installed_without_the_edit(&root, &large, &out)?;
    }
    Err(format!(
        "all {ATTEMPTS} attempts missed the window: install never stopped where the edit is caught, so check that it still reads each rule file again right before that file's rename"
    )
    .into())
}

#[test]
#[cfg(target_os = "linux")]
fn an_edit_to_agents_md_while_the_override_is_read_again_is_kept() -> Tested {
    let Caught { held, large, out } = catch_window(
        "install-edit-during-second-read",
        spawn_install,
        |seen| seen.opens >= 2,
        inside_the_reread,
        "AGENTS.md",
    )?;
    let root = &held.folder;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert_eq!(
        read(root, "AGENTS.md")?,
        format!("{}\nown line\nappended during install\n", marked_block()),
        "the edit to AGENTS.md was lost"
    );
    assert!(read(root, OVERRIDE)?.ends_with(&format!("\n{large}")));
    Ok(())
}

#[test]
#[cfg(target_os = "linux")]
fn an_edit_to_the_override_after_the_first_rename_is_kept_and_install_refuses() -> Tested {
    let Caught { held, large, out } = catch_window(
        "install-edit-after-first-rename",
        spawn_install,
        |seen| seen.moved("AGENTS.md"),
        |seen, pid, root| {
            Ok(!seen.moved(OVERRIDE)
                && seen.closes < 2
                && (seen.opens < 2 || stopped_after_the_whole_read(pid, root)?))
        },
        OVERRIDE,
    )?;
    let root = &held.folder;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        said.contains("AGENTS.override.md changed while install ran, so install did not write it. AGENTS.md is already written, and the next run writes the rest."),
        "{said}"
    );
    assert_eq!(
        read(root, "AGENTS.md")?,
        format!("{}\nown line\n", marked_block())
    );
    assert_eq!(
        read(root, "AGENTS.override.md")?,
        format!("{large}appended during install\n"),
        "the edit to the override was lost"
    );
    let left: Vec<PathBuf> = tree(root)?.into_keys().collect();
    assert_eq!(
        left,
        [
            PathBuf::from("AGENTS.md"),
            PathBuf::from("AGENTS.override.md")
        ]
    );
    follow(&said, root)?;
    assert!(read(root, "AGENTS.override.md")?.ends_with("appended during install\n"));
    Ok(())
}

#[cfg(target_os = "linux")]
fn stand_in(script: &'static str) -> impl Fn(&Path) -> Result<std::process::Child, Box<dyn Error>> {
    move |root| {
        Ok(Command::new("sh")
            .args(["-c", script])
            .current_dir(root)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?)
    }
}

#[cfg(target_os = "linux")]
fn process_state(pid: u32) -> Option<char> {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()?
        .rsplit_once(") ")?
        .1
        .chars()
        .next()
}

#[cfg(target_os = "linux")]
fn end_by_pid(pid: u32) {
    if let Ok(pid) = i32::try_from(pid) {
        nix::sys::signal::kill(
            nix::unistd::Pid::from_raw(pid),
            nix::sys::signal::Signal::SIGKILL,
        )
        .ok();
    }
}

fn scratch_path(name: &str) -> PathBuf {
    scratch::path(name)
}

#[test]
#[cfg(target_os = "linux")]
fn the_window_helper_leaves_no_scratch_folder_and_no_stopped_child() -> Tested {
    let pass = catch_window(
        "race-guard-pass",
        stand_in("read line"),
        |_| true,
        |_, _, _| Ok(true),
        "AGENTS.md",
    )?;
    let held_while_alive = pass.held.folder.exists();
    drop(pass);
    let child_pid = std::cell::Cell::new(0);
    let error = catch_window(
        "race-guard-error",
        stand_in("exec sleep 30"),
        |_| true,
        |_, child, _| {
            child_pid.set(child);
            Err("a forced error while the child is stopped".into())
        },
        "AGENTS.md",
    );
    let child = child_pid.get();
    let child_state = process_state(child);
    if child_state.is_some() {
        end_by_pid(child);
    }
    let stopped_pid = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let seen_pid = std::sync::Arc::clone(&stopped_pid);
    let failed = std::thread::spawn(move || {
        catch_window(
            "race-guard-assert",
            stand_in("exec sleep 30"),
            |_| true,
            move |_, pid, _| {
                seen_pid.store(pid, std::sync::atomic::Ordering::SeqCst);
                assert_eq!(pid, 0, "a forced failed assertion inside an attempt");
                Ok(true)
            },
            "AGENTS.md",
        )
        .map(|_| ())
        .map_err(|error| error.to_string())
    })
    .join();
    let pid = stopped_pid.load(std::sync::atomic::Ordering::SeqCst);
    let state = process_state(pid);
    if state.is_some() {
        end_by_pid(pid);
    }
    let left: Vec<PathBuf> = [
        "race-guard-pass-1",
        "race-guard-error-1",
        "race-guard-assert-1",
    ]
    .into_iter()
    .map(scratch_path)
    .filter(|folder| folder.exists())
    .collect();
    for folder in &left {
        fs::remove_dir_all(folder).ok();
    }
    assert!(held_while_alive);
    assert!(error.is_err());
    assert!(failed.is_err());
    assert!(left.is_empty(), "left behind: {left:?}");
    assert_eq!(state, None, "process {pid} is left in state {state:?}");
    assert_ne!(child, 0, "the helper never stopped a child");
    assert_eq!(
        child_state, None,
        "process {child} is left in state {child_state:?}"
    );
    Ok(())
}

#[cfg(target_os = "linux")]
fn stopped_stand_in(name: &str, script: &'static str) -> Result<Held, Box<dyn Error>> {
    let mut held = Held {
        child: None,
        folder: scratch::scratch(name)?,
    };
    support::write(&held.folder, OVERRIDE, "own override text\n")?;
    let child = held.child.insert(stand_in(script)(&held.folder)?);
    let pid = child.id();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let call = fs::read_to_string(format!("/proc/{pid}/syscall"))?;
        if process_state(pid) == Some('S') && call.split_whitespace().nth(1) == Some("0x0") {
            break;
        }
        if std::time::Instant::now() > deadline {
            return Err(format!(
                "stand-in {pid} did not block on its standard input in 30 seconds: {call}"
            )
            .into());
        }
        std::thread::sleep(PAUSE);
    }
    nix::sys::signal::kill(
        nix::unistd::Pid::from_raw(i32::try_from(pid)?),
        nix::sys::signal::Signal::SIGSTOP,
    )?;
    if !stopped(pid)? {
        return Err(format!("stand-in {pid} ended before it stopped").into());
    }
    Ok(held)
}

#[test]
#[cfg(target_os = "linux")]
fn the_reread_window_holds_a_stop_with_the_override_open_and_not_one_after_its_close() -> Tested {
    let reading = Seen {
        opens: 2,
        closes: 1,
        moved: Vec::new(),
    };
    let closed = Seen {
        opens: 2,
        closes: 2,
        moved: Vec::new(),
    };
    let open = stopped_stand_in("race-window-open", "exec 3< AGENTS.override.md; read line")?;
    let open_pid = open.child.as_ref().ok_or("no child")?.id();
    let after_close = stopped_stand_in(
        "race-window-after-close",
        "exec 3< AGENTS.override.md; exec 3<&-; read line",
    )?;
    let after_close_pid = after_close.child.as_ref().ok_or("no child")?.id();
    assert!(
        inside_the_reread(&reading, open_pid, &open.folder)?,
        "a stop with the override open is inside the window"
    );
    assert!(
        !inside_the_reread(&reading, after_close_pid, &after_close.folder)?,
        "a stop after the override was closed is not inside the window"
    );
    assert!(
        !inside_the_reread(&closed, open_pid, &open.folder)?,
        "a stop after the second close event is not inside the window"
    );
    Ok(())
}

#[test]
fn a_printed_command_that_never_ends_fails_within_its_limit() -> Tested {
    let root = scratch::scratch("race-follow-limit")?;
    let started = std::time::Instant::now();
    let result = follow_within(
        "then run `sleep 600; :` again.",
        &root,
        std::time::Duration::from_secs(2),
    );
    let took = started.elapsed();
    let elsewhere = scratch_path("race-follow-limit-elsewhere");
    let elsewhere_left = elsewhere.exists();
    fs::remove_dir_all(&root).ok();
    fs::remove_dir_all(&elsewhere).ok();
    let error = result
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(
        error.contains("the printed command `sleep 600; :` did not end in 2 seconds"),
        "{error:?} after {took:?}"
    );
    assert!(!elsewhere_left, "the -elsewhere folder is left");
    Ok(())
}

#[test]
fn an_empty_root_is_refused_without_a_retry_of_the_same_command() -> Tested {
    let here = scratch::scratch("install-empty-root")?;
    let out = named::named(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["install", "--root", ""])
        .current_dir(&here)
        .output()?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert_eq!(
        said,
        "hard-eng: The root is empty. Next step: run `hard-eng install --root <project folder>` with the path of the project folder.\n"
    );
    assert!(!said.contains("--root ''"), "{said}");
    assert!(tree(&here)?.is_empty());
    Ok(())
}

type ClaudePlace = (
    &'static str,
    &'static [&'static str],
    &'static [&'static [u8]],
);

#[test]
fn each_claude_reason_holds_for_every_refused_file_and_names_every_accepted_spelling() -> Tested {
    let places: [ClaudePlace; 3] = [
        (
            "CLAUDE.md",
            &["@AGENTS.md", "@./AGENTS.md"],
            &[b"", b"@AGENTS.md\n\n", b" @AGENTS.md\n", b"# rules\n"],
        ),
        (
            ".claude/CLAUDE.md",
            &["@../AGENTS.md"],
            &[b"", b"@AGENTS.md\n", b"@../AGENTS.md\n- more\n"],
        ),
        (
            "CLAUDE.local.md",
            &["@AGENTS.md", "@./AGENTS.md"],
            &[b"", b"# private\n@AGENTS.md\n", b"@AGENTS.md trailing\n"],
        ),
    ];
    for (name, accepted, refused_cases) in places {
        for spelling in accepted {
            for end in ["", "\n", "\r\n"] {
                let root = scratch::scratch("install-claude-reason-pass")?;
                support::write(&root, name, &format!("{spelling}{end}"))?;
                let out = install(&root)?;
                assert_eq!(
                    out.status.code(),
                    Some(0),
                    "{name} with {spelling:?}{end:?}"
                );
            }
        }
        for bytes in refused_cases {
            let root = scratch::scratch("install-claude-reason-refused")?;
            support::write(&root, name, "")?;
            fs::write(root.join(name), bytes)?;
            let case = format!("{name} with {:?}", bytes.escape_ascii().to_string());
            let said = refused(&root, &case)?;
            let reason = said
                .split_once(" Next step: ")
                .map_or("", |(reason, _)| reason);
            assert!(!reason.contains("exactly"), "{case}: {reason}");
            assert!(reason.contains(" not "), "{case}: {reason}");
            for spelling in accepted {
                assert!(
                    reason.contains(spelling),
                    "{case}: {reason} lacks {spelling}"
                );
            }
        }
    }
    Ok(())
}

const DATED: &str = "2020-03-04T10:00:00Z";

fn git_in(root: &Path, words: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = tool_command(Path::new("git"), root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_DATE", DATED)
        .env("GIT_COMMITTER_DATE", DATED)
        // Its work in the background would write beside the files that a test compares.
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        .args(["-c", "user.name=Some Author", "-c"])
        .args(["user.email=a@b.invalid", "-c", "commit.gpgsign=false"])
        .args(words)
        .output()?;
    let said = String::from_utf8(out.stderr)?;
    assert!(out.status.success(), "{words:?}: {said}");
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn commit_all(root: &Path, message: &str) -> Result<String, Box<dyn Error>> {
    git_in(root, &["add", "-A"])?;
    git_in(root, &["commit", "-q", "-m", message])?;
    git_in(root, &["log", "-1", "--format=%h"])
}

/// A repository with the installed block, committed.
fn committed(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    git_in(&root, &["init", "-q", "-b", "main"])?;
    installed(&root)?;
    commit_all(&root, "installed")?;
    Ok(root)
}

fn change_block(root: &Path, name: &str) -> Tested {
    let text = read(root, name)?;
    let changed = text.replacen("This codebase is yours", "This codebase is ours", 1);
    assert_ne!(changed, text);
    support::write(root, name, &changed)
}

const NOT_COMMITTED: &str = "That change is not in a commit.";

#[test]
fn a_changed_block_names_the_commit_that_changed_it_and_the_base_when_it_is_there() -> Tested {
    let root = committed("install-changed-by")?;
    let origin = scratch::scratch("install-changed-by-origin")?;
    git_in(&origin, &["init", "-q", "--bare", "-b", "main"])?;
    let address = origin.to_str().ok_or("origin path")?;
    git_in(&root, &["remote", "add", "origin", address])?;
    change_block(&root, "AGENTS.md")?;
    let said = refused(&root, "not committed")?;
    assert!(said.contains(NOT_COMMITTED), "{said}");
    assert!(!said.contains("commit that changed"), "{said}");

    let bad = commit_all(&root, "edit")?;
    let named = format!("The commit that changed AGENTS.md last is {bad} of 2020-03-04.");
    let said = refused(&root, "committed, not pushed")?;
    assert!(said.contains(&named), "{said}");
    assert!(!said.contains("base branch"), "{said}");
    assert!(!said.contains("Some Author"), "{said}");
    // A checkout with other line ends is no change of its own.
    git_in(&root, &["config", "core.autocrlf", "true"])?;
    fs::remove_file(root.join("AGENTS.md"))?;
    git_in(&root, &["checkout", "--", "AGENTS.md"])?;
    assert!(read(&root, "AGENTS.md")?.contains("\r\n"));
    let said = refused(&root, "other line ends")?;
    assert!(said.contains(&named), "{said}");
    assert!(!said.contains("not in a commit"), "{said}");
    git_in(&root, &["config", "core.autocrlf", "false"])?;
    fs::remove_file(root.join("AGENTS.md"))?;
    git_in(&root, &["checkout", "--", "AGENTS.md"])?;

    // The hook of the push would ask for a program on the PATH.
    git_in(&root, &["push", "-q", "--no-verify", "origin", "main"])?;
    git_in(&root, &["remote", "set-head", "origin", "main"])?;
    support::write(&root, "other.txt", "1\n")?;
    commit_all(&root, "later, of another file")?;
    let said = refused(&root, "on the base")?;
    let on_base = format!("{named} It is on the base branch `main` already.");
    assert!(said.contains(&on_base), "{said}");

    // An edit on top of the commit: both are told.
    support::write(&root, "AGENTS.md", &(read(&root, "AGENTS.md")? + "own\n"))?;
    let said = refused(&root, "edit on top")?;
    let both = format!("{on_base} AGENTS.md has changes after it that are not in a commit.");
    assert!(said.contains(&both), "{said}");
    Ok(())
}

#[test]
fn a_changed_block_that_git_does_not_hold_is_said_to_be_in_no_commit() -> Tested {
    let root = committed("install-changed-untracked")?;
    git_in(&root, &["rm", "-q", "--cached", "AGENTS.md"])?;
    git_in(&root, &["commit", "-q", "-m", "without the block"])?;
    change_block(&root, "AGENTS.md")?;
    let said = refused(&root, "untracked")?;
    assert!(said.contains(NOT_COMMITTED), "{said}");
    assert!(!said.contains("commit that changed"), "{said}");
    Ok(())
}

#[test]
fn a_shallow_clone_names_no_commit_that_its_history_does_not_reach() -> Tested {
    let whole = committed("install-changed-shallow")?;
    change_block(&whole, "AGENTS.md")?;
    let bad = commit_all(&whole, "edit")?;
    support::write(&whole, "other.txt", "1\n")?;
    let tip = commit_all(&whole, "later")?;
    let from = format!("file://{}", whole.to_str().ok_or("path")?);
    for (depth, reaches) in [("1", false), ("2", false), ("3", true)] {
        let under = scratch::scratch("install-changed-clone")?;
        git_in(&under, &["clone", "-q", "--depth", depth, &from, "c"])?;
        let said = refused(&under.join("c"), depth)?;
        assert!(!said.contains(&tip), "{depth}: {said}");
        let named = format!("last is {bad} of 2020-03-04.");
        assert_eq!(said.contains(&named), reaches, "{depth}: {said}");
        let fetch = said.contains("`git fetch --unshallow`");
        assert_eq!(fetch, !reaches, "{depth}: {said}");
    }
    Ok(())
}
