mod scratch;
mod support;

use std::error::Error;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use support::write;

type Fine = Result<(), Box<dyn Error>>;

const RECORD: &str = ".hooks/hard-eng-source.json";
const LAUNCHER: &str = "#!/usr/bin/env sh\nexec python3 \"$(git rev-parse --show-toplevel)/.hooks/hard-eng.py\" pre-push\n";
const OLD_BLOCK: &str = "<!-- hard-eng:start -->\n\n# Agent Rules\n\n- Rule: run `python3 .hooks/hard-eng.py`.\n\n<!-- hard-eng:end -->\n\n# Mine\n";
const SETTINGS: &str = r#"{
  "outputStyle": "Mine",
  "hooks": {
    "Stop": [
      { "hooks": [{ "type": "command", "command": "python3 \"$(git rev-parse --show-toplevel)/.hooks/hard-eng.py\" stop claude" }] },
      { "hooks": [{ "type": "command", "command": "sh mine.sh" }] }
    ],
    "PreToolUse": [
      { "matcher": "Artifact", "hooks": [{ "type": "command", "command": "python3 \"$CLAUDE_PROJECT_DIR/.hooks/previews.py\" 2>/dev/null || true" }] }
    ]
  }
}
"#;
const GATES: &str = r#"{
  "packages": [{ "path": "app", "checks": [
    { "name": "tests", "command": ["bun", "test", "--parallel"] },
    { "name": "own", "command": ["./run.sh"] },
    { "name": "deno", "command": ["deno", "task", "y"] },
    { "name": "borders", "command": ["bun", "run", "borders"] }
  ] }],
  "shared": [],
  "shipping": { "base": "develop", "checks": ["Gate"], "delivery": [] }
}
"#;
const PR_TEXT: &str = "on: pull_request\njobs:\n  pr-text:\n    runs-on: ubuntu-latest\n    steps:\n      - run: python3 .hooks/pr_text.py\n";
const DEPLOY: &str = "on: push\njobs:\n  gate:\n    runs-on: ubuntu-latest\n    steps:\n      - run: python3 .hooks/hard-eng.py check\n  deploy:\n    runs-on: ubuntu-latest\n    steps:\n      - run: sh deploy.sh\n";

fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), root)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    let said = String::from_utf8(out.stdout)?;
    if out.status.success() {
        return Ok(said.trim().to_owned());
    }
    Err(format!("git {args:?}: {}", String::from_utf8(out.stderr)?).into())
}

fn commit(root: &Path, words: &str) -> Fine {
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-q", "-m", words])?;
    Ok(())
}

fn install(root: &Path, more: &[&str]) -> Result<Output, Box<dyn Error>> {
    Ok(Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .arg("install")
        .args(more)
        .env("HARD_ENG_TEST_OLD_SOURCE", root.with_file_name("source"))
        .current_dir(root)
        .output()?)
}

fn said(out: &Output) -> Result<String, Box<dyn Error>> {
    let text = [out.stdout.as_slice(), out.stderr.as_slice()].concat();
    Ok(String::from_utf8(text)?)
}

/// A project as the older version left it: its files in one commit, and then the work of the project.
fn old_project(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let top = scratch::scratch(name)?;
    let (root, source) = (top.join("project"), top.join("source"));
    for folder in [&root, &source] {
        fs::create_dir(folder)?;
        git(folder, &["init", "-q", "-b", "develop"])?;
        write(folder, ".hooks/hard-eng.py", "print('old')\n")?;
        write(folder, ".hooks/edited.py", "print('old')\n")?;
        let guide = "Run `python3 .hooks/hard-eng.py`.\n";
        write(folder, ".agents/skills/he/SKILL.md", guide)?;
        write(folder, ".agents/skills/e2e/SKILL.md", guide)?;
        write(folder, "AGENTS.md", OLD_BLOCK)?;
        write(folder, ".github/workflows/pr-text.yml", PR_TEXT)?;
    }
    commit(&source, "The older version")?;
    git(
        &source,
        &["config", "uploadpack.allowAnySHA1InWant", "true"],
    )?;
    let revision = git(&source, &["rev-parse", "HEAD"])?;
    write(
        &root,
        RECORD,
        &format!(
            "{{\"revision\": \"{revision}\", \"skills\": [\"he\", \"e2e\", \"appwrite-backend\"]}}\n"
        ),
    )?;
    write(&root, ".agents/skills/appwrite-backend/SKILL.md", "Rows.\n")?;
    fs::create_dir_all(root.join(".claude/skills"))?;
    for skill in ["he", "e2e"] {
        let link = root.join(".claude/skills").join(skill);
        symlink(Path::new("../../.agents/skills").join(skill), link)?;
    }
    write(&root, "hard-eng.gates.json", GATES)?;
    write(&root, ".claude/settings.json", SETTINGS)?;
    write(&root, ".githooks/post-merge", LAUNCHER)?;
    commit(&root, "Install the older version")?;
    write(&root, ".github/workflows/deploy.yml", DEPLOY)?;
    write(&root, ".agents/skills/mine/SKILL.md", "Mine.\n")?;
    write(&root, ".hooks/edited.py", "print('mine')\n")?;
    write(&root, ".agents/skills/he/mine.md", "Mine.\n")?;
    write(
        &root,
        "README.md",
        "# App\n\nRun `python3 .hooks/hard-eng.py check`.\n",
    )?;
    write(&root, "features/x/PLAN.md", "`.hooks/hard-eng.py`\n")?;
    commit(&root, "Work")?;
    for hook in ["pre-push", "post-merge"] {
        write(&root, &format!(".git/hooks/{hook}"), LAUNCHER)?;
        fs::set_permissions(
            root.join(".git/hooks").join(hook),
            fs::Permissions::from_mode(0o755),
        )?;
    }
    write(&root, ".git/hooks/post-merge.project", "#!/bin/sh\n")?;
    Ok(root)
}

#[test]
fn an_older_version_is_refused_once_with_each_piece_of_it() -> Fine {
    let root = old_project("refused")?;
    let out = install(&root, &[])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(1), "{told}");
    for piece in [
        "- .hooks: 3 files",
        "- .agents/skills/he: 2 files",
        "- .claude/skills: 2 files",
        "- hard-eng.gates.json",
        "- .github/workflows/pr-text.yml",
        "- AGENTS.md: ",
        "- .claude/settings.json: ",
        "- .git/hooks/pre-push",
        "- .git/hooks/post-merge",
        "hard-eng install --replace-old",
    ] {
        assert!(told.contains(piece), "{piece} in: {told}");
    }
    assert_eq!(git(&root, &["status", "--porcelain"])?, "");
    assert!(root.join(".git/hooks/post-merge.project").exists());
    Ok(())
}

#[test]
fn one_command_takes_the_older_version_out_and_keeps_what_is_the_projects() -> Fine {
    let root = old_project("replaced")?;
    let old_tree = git(&root, &["rev-parse", "HEAD^{tree}"])?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(0), "{told}");
    for gone in [
        RECORD,
        ".hooks/hard-eng.py",
        ".agents/skills/he/SKILL.md",
        "hard-eng.gates.json",
        ".github/workflows/pr-text.yml",
        ".git/hooks/post-merge.project",
        ".githooks",
    ] {
        assert!(!root.join(gone).exists(), "{gone} is there: {told}");
    }
    assert!(fs::symlink_metadata(root.join(".claude/skills/he")).is_err());
    for (kept, text) in [
        (".hooks/edited.py", "print('mine')\n"),
        (".agents/skills/mine/SKILL.md", "Mine.\n"),
        (".agents/skills/he/mine.md", "Mine.\n"),
        (".agents/skills/appwrite-backend/SKILL.md", "Rows.\n"),
        (".git/hooks/post-merge", "#!/bin/sh\n"),
        (".github/workflows/deploy.yml", DEPLOY),
    ] {
        assert_eq!(fs::read_to_string(root.join(kept))?, text, "{kept}");
    }
    let settings = fs::read_to_string(root.join(".claude/settings.json"))?;
    assert!(
        settings.contains("sh mine.sh") && settings.contains("\"outputStyle\": \"Mine\""),
        "{settings}"
    );
    assert!(!settings.contains(".hooks/"), "{settings}");
    let guide = fs::read_to_string(root.join("AGENTS.md"))?;
    assert!(
        guide.ends_with("# Mine\n") && !guide.contains("hard-eng.py"),
        "{guide}"
    );
    let push = fs::read_to_string(root.join(".git/hooks/pre-push"))?;
    assert!(push.contains("hard-eng") && !push.contains("rev-parse"));
    let project: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("hard-eng.json"))?)?;
    assert_eq!(project["base_branch"], "develop");
    for line in [
        "- .hooks: 2 files",
        "- .hooks/edited.py: this project changed or added it",
        "- .agents/skills/he/mine.md: this project changed or added it",
        "- .github/workflows/deploy.yml: line 6",
        "- README.md: line 3",
        "- app: bun run borders",
        "Gate",
    ] {
        assert!(told.contains(line), "{line} in: {told}");
    }
    for silent in [
        "features/x",
        "bun test",
        "after a merge",
        ".githooks/post-merge: ",
    ] {
        assert!(!told.contains(silent), "{silent} in: {told}");
    }
    commit(&root, "Move")?;
    let again = install(&root, &[])?;
    assert!(said(&again)?.contains("unchanged"), "{}", said(&again)?);
    git(&root, &["revert", "--no-edit", "HEAD"])?;
    assert_eq!(git(&root, &["rev-parse", "HEAD^{tree}"])?, old_tree);
    Ok(())
}

#[test]
fn work_that_is_in_no_commit_stops_the_removal() -> Fine {
    let root = old_project("dirty")?;
    write(&root, "README.md", "# Half\n")?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(1), "{told}");
    assert!(
        told.contains("README.md") && told.contains("Next step: commit"),
        "{told}"
    );
    assert!(root.join(RECORD).exists());
    Ok(())
}

#[test]
fn nothing_goes_while_the_files_of_the_older_version_are_not_known() -> Fine {
    let root = old_project("offline")?;
    fs::remove_dir_all(root.with_file_name("source"))?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(1), "{told}");
    assert!(told.contains("cannot be read"), "{told}");
    assert_eq!(git(&root, &["status", "--porcelain"])?, "");
    assert!(root.join(".git/hooks/post-merge.project").exists());
    Ok(())
}

#[test]
fn another_clone_loses_the_older_git_hooks_with_a_plain_install() -> Fine {
    let root = old_project("clone")?;
    let out = install(&root, &["--replace-old"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out)?);
    fs::remove_dir_all(root.join(".hooks"))?;
    fs::remove_dir_all(root.join(".agents/skills/he"))?;
    commit(&root, "Move")?;
    write(&root, ".git/hooks/pre-push", LAUNCHER)?;
    write(&root, ".git/hooks/post-merge", LAUNCHER)?;
    let out = install(&root, &[])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(0), "{told}");
    assert!(told.contains("- .git/hooks/post-merge"), "{told}");
    assert!(!root.join(".git/hooks/post-merge").exists());
    let push = fs::read_to_string(root.join(".git/hooks/pre-push"))?;
    assert_ne!(push, LAUNCHER);
    assert_eq!(git(&root, &["status", "--porcelain"])?, "");
    Ok(())
}

#[test]
fn a_push_from_a_branch_with_the_older_version_starts_that_version() -> Fine {
    let root = old_project("both")?;
    let judge = "import sys\nprint('old', sys.argv[1:], sys.stdin.read())\nsys.exit('stop' in open('README.md').read())\n";
    write(&root, ".hooks/hard-eng.py", judge)?;
    commit(&root, "The older version answers")?;
    git(&root, &["branch", "earlier"])?;
    let remote = root.with_file_name("remote.git");
    fs::create_dir(&remote)?;
    git(&remote, &["init", "-q", "--bare"])?;
    git(
        &root,
        &[
            "remote",
            "add",
            "origin",
            hard_eng::git::path_text(&remote)?,
        ],
    )?;
    let out = install(&root, &["--replace-old"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out)?);
    commit(&root, "Move")?;
    git(&root, &["checkout", "-q", "earlier"])?;
    let push = || {
        hard_eng::work::tool_command(Path::new("git"), &root)
            .args(["push", "origin", "earlier"])
            .output()
    };
    let out = push()?;
    let told = said(&out)?;
    assert!(out.status.success(), "{told}");
    assert!(
        told.contains("old ['pre-push'] refs/heads/earlier"),
        "{told}"
    );
    write(&root, "README.md", "stop\n")?;
    commit(&root, "Bad")?;
    let out = push()?;
    let told = said(&out)?;
    assert!(!out.status.success(), "{told}");
    assert!(told.contains("old ['pre-push']"), "{told}");
    // With the lock file of this version there, a left script of the older one judges nothing.
    write(&root, ".he/hard-eng.lock", "one\n")?;
    let told = said(&push()?)?;
    assert!(!told.contains("old ["), "{told}");
    Ok(())
}

/// Everything that the older version may not take with it: what the project wrote into a piece of it.
#[test]
fn what_the_project_wrote_into_a_piece_of_the_older_version_stays_and_is_named() -> Fine {
    let root = old_project("own-parts")?;
    let own_step = format!("{PR_TEXT}      - run: |\n          sh deploy.sh\n");
    write(&root, ".github/workflows/hard-eng.yml", &own_step)?;
    let own_job =
        format!("{PR_TEXT}  mine:\n    runs-on: x\n    steps:\n      - run: sh mine.sh\n");
    write(&root, ".github/workflows/mine.yml", &own_job)?;
    let rule = "- Never call the bank.\n";
    let block = OLD_BLOCK.replace(
        "\n\n<!-- hard-eng:end",
        &format!("\n{rule}\n<!-- hard-eng:end"),
    );
    write(&root, "AGENTS.md", &block)?;
    let scan = "# replace Semgrep's default test exclusions\nmine/\n";
    write(&root, ".semgrepignore", scan)?;
    let both = SETTINGS.replace(
        "\"command\": \"python3 \\\"$(git",
        "\"command\": \"sh first.sh\" }, { \"type\": \"command\", \"command\": \"python3 \\\"$(git",
    );
    assert_ne!(both, SETTINGS);
    write(&root, ".claude/settings.json", &both)?;
    fs::remove_file(root.join(".claude/skills/he"))?;
    symlink("../../.agents/skills/mine", root.join(".claude/skills/he"))?;
    write(&root, ".agents/skills/e2e/SKILL.md", "Mine too.\n")?;
    commit(&root, "Own parts")?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(0), "{told}");
    for (kept, text) in [
        (".github/workflows/hard-eng.yml", own_step.as_str()),
        (".github/workflows/mine.yml", &own_job),
        (".semgrepignore", scan),
        (".claude/skills/he/SKILL.md", "Mine.\n"),
        (".claude/skills/e2e/SKILL.md", "Mine too.\n"),
    ] {
        assert_eq!(fs::read_to_string(root.join(kept))?, text, "{kept}: {told}");
    }
    let settings = fs::read_to_string(root.join(".claude/settings.json"))?;
    assert!(
        settings.contains("sh first.sh") && !settings.contains(".hooks/"),
        "{settings}"
    );
    let rules = fs::read_to_string(root.join("AGENTS.md"))?;
    assert!(
        rules.contains(rule) && !rules.contains("python3"),
        "{rules}"
    );
    for word in [
        ".github/workflows/hard-eng.yml: this project wrote into it: `sh deploy.sh`",
        "first `- Never call the bank.`",
        "- app: ./run.sh",
        "- app: deno task y",
    ] {
        assert!(told.contains(word), "{word} in: {told}");
    }
    assert!(!root.join(".github/workflows/pr-text.yml").exists());
    Ok(())
}

#[test]
fn the_older_version_is_back_when_this_one_cannot_be_installed() -> Fine {
    let root = old_project("way-back")?;
    write(&root, "CLAUDE.md", "My own rules.\n")?;
    commit(&root, "Own rules")?;
    let hooks = || -> Result<Vec<(PathBuf, String)>, Box<dyn Error>> {
        let mut all = Vec::new();
        for entry in fs::read_dir(root.join(".git/hooks"))? {
            let path = entry?.path();
            let text = fs::read_to_string(&path)?;
            all.push((path, text));
        }
        all.sort();
        Ok(all)
    };
    let before = hooks()?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(1), "{told}");
    assert!(
        told.contains("CLAUDE.md") && told.contains("Nothing is changed"),
        "{told}"
    );
    assert_eq!(git(&root, &["status", "--porcelain"])?, "", "{told}");
    assert_eq!(hooks()?, before);
    Ok(())
}

#[test]
fn an_install_in_a_folder_below_leaves_the_older_version_at_the_top() -> Fine {
    let root = old_project("below")?;
    fs::create_dir(root.join("app"))?;
    let out = install(&root, &["--root", "app"])?;
    let told = said(&out)?;
    assert!(!told.contains("took out"), "{told}");
    assert_eq!(
        fs::read_to_string(root.join(".git/hooks/post-merge"))?,
        LAUNCHER
    );
    Ok(())
}

#[test]
fn a_record_that_names_no_commit_is_refused() -> Fine {
    let root = old_project("no-commit")?;
    write(
        &root,
        RECORD,
        "{\"revision\": \"develop\", \"skills\": [\"he\"]}\n",
    )?;
    commit(&root, "Another record")?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(1), "{told}");
    assert!(told.contains("it is no commit"), "{told}");
    assert_eq!(git(&root, &["status", "--porcelain"])?, "");
    Ok(())
}
