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
  "shipping": { "base": "develop", "environments": ["local", "staging"], "checks": ["Gate"], "delivery": [{ "name": "live", "command": ["sh", "look.sh"] }] }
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
        write(folder, ".agents/skills/e2e/run.py", "print('run')\n")?;
        write(folder, "AGENTS.md", OLD_BLOCK)?;
        write(folder, ".codex/rules/hard-eng.rules", "# older\n")?;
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
    let rules = fs::read_to_string(root.join(".codex/rules/hard-eng.rules"))?;
    assert!(
        rules.contains(r#"["gh","pr","merge"]"#) && !rules.contains("# older"),
        "{rules}"
    );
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
    assert_eq!(
        project["environments"],
        serde_json::json!(["local", "staging"])
    );
    let look = serde_json::json!([{"name": "live", "command": ["sh", "look.sh"]}]);
    assert_eq!(project["delivery"], look);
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
fn a_skill_whose_guide_the_project_changed_stays_whole() -> Fine {
    let root = old_project("skill-kept")?;
    write(&root, ".agents/skills/e2e/SKILL.md", "Mine now.\n")?;
    commit(&root, "Own the skill")?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(0), "{told}");
    assert_eq!(
        fs::read_to_string(root.join(".agents/skills/e2e/run.py"))?,
        "print('run')\n",
        "{told}"
    );
    assert!(root.join(".claude/skills/e2e/run.py").exists(), "{told}");
    assert!(!root.join(".agents/skills/he/SKILL.md").exists(), "{told}");
    Ok(())
}

/// The move of a project whose older version ran this command at its top.
fn told_of(name: &str, command: &str) -> Result<String, Box<dyn Error>> {
    let root = old_project(name)?;
    let words: Vec<&str> = command.split(' ').collect();
    let gates = serde_json::json!({
        "packages": [],
        "shared": [{ "name": "vulnerabilities", "command": words }],
    });
    write(&root, "hard-eng.gates.json", &gates.to_string())?;
    commit(&root, "Gates")?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(0), "{told}");
    Ok(told)
}

#[test]
fn a_command_that_checks_licences_is_named_whole_as_not_replaced() -> Fine {
    let scan = "osv-scanner scan source --lockfile=bun.lock --all-packages";
    let list = "MIT,Apache-2.0,BSD-2-Clause,BSD-3-Clause,ISC,0BSD,CC0-1.0,MPL-2.0,Unlicense";
    for (name, flag) in [
        ("licences-joined", "--licenses="),
        ("licences-apart", "--licenses "),
        ("licences-older", "--experimental-licenses="),
    ] {
        let command = format!("{scan} {flag}{list}");
        let told = told_of(name, &command)?;
        for part in [
            "This version does not: a package with a licence that you do not allow would pass.",
            "Known holes are still checked.",
            "Next step: ",
            &format!("- .: {command}\n"),
        ] {
            assert!(format!("{told}\n").contains(part), "{part} in: {told}");
        }
    }
    Ok(())
}

#[test]
fn a_scan_with_no_list_of_licences_is_replaced_with_no_word() -> Fine {
    let told = told_of(
        "no-licences",
        "osv-scanner scan source --lockfile=licenses/bun.lock",
    )?;
    assert!(!told.contains("osv-scanner"), "{told}");
    assert!(!told.contains("licences"), "{told}");
    Ok(())
}

#[test]
fn a_look_at_the_live_version_is_named_when_the_settings_are_kept() -> Fine {
    let root = old_project("kept-settings")?;
    let own = "{\"schema_version\": 1, \"base_branch\": \"develop\"}\n";
    write(&root, "hard-eng.json", own)?;
    commit(&root, "Settings")?;
    let told = said(&install(&root, &["--replace-old"])?)?;
    assert!(
        told.contains("after a merge: [{") && told.contains("look.sh"),
        "{told}"
    );
    assert_eq!(fs::read_to_string(root.join("hard-eng.json"))?, own);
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
        ".github/workflows/hard-eng.yml: it differs from the older version, first at `sh deploy.sh`",
        "first `- Never call the bank.`",
        "- app: ./run.sh",
        "- app: deno task y",
    ] {
        assert!(told.contains(word), "{word} in: {told}");
    }
    assert!(!root.join(".github/workflows/pr-text.yml").exists());
    Ok(())
}

/// A step is not the only thing that a project adds to a workflow of the older version.
#[test]
fn a_workflow_of_the_older_version_with_an_own_setting_stays_and_is_named() -> Fine {
    let root = old_project("own-settings")?;
    let job = |more: &str| PR_TEXT.replace("    steps:", &format!("{more}    steps:"));
    let step = |more: &str| format!("{PR_TEXT}        {more}\n");
    let on = |more: &str| PR_TEXT.replace("on: pull_request", more);
    let stays = [
        (
            "env",
            job("    env:\n      DATABASE_URL: db\n"),
            "DATABASE_URL: db",
        ),
        (
            "with",
            step("with:\n          lfs: true"),
            "steps.with.lfs: true",
        ),
        (
            "on",
            on("on:\n  schedule:\n    - cron: 0 1 * * *"),
            "on.schedule.cron: 0 1 * * *",
        ),
        (
            "services",
            job("    services:\n      db:\n        image: postgres:17\n"),
            "services.db.image: postgres:17",
        ),
    ];
    // The older version wrote these two for each project.
    let goes = [
        ("tools", job("    env:\n      EXTRA_SDK_TOOLS: dart@3\n")),
        ("branches", on("on:\n  push:\n    branches: [trunk]")),
    ];
    let place = |name: &str| format!(".github/workflows/{name}.yml");
    let all = stays.iter().map(|(name, text, _)| (name, text));
    for (name, text) in all.chain(goes.iter().map(|(name, text)| (name, text))) {
        write(&root, &place(name), text)?;
    }
    commit(&root, "Own settings")?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(0), "{told}");
    for (name, text, first) in &stays {
        let left = fs::read_to_string(root.join(place(name)));
        assert_eq!(left.ok().as_ref(), Some(text), "{name}: {told}");
        assert!(told.contains(first), "{first} in: {told}");
    }
    for (name, _) in &goes {
        assert!(!root.join(place(name)).exists(), "{name}: {told}");
    }
    Ok(())
}

/// The older version once put its own launcher aside too, as if it were a hook of the project.
#[test]
fn a_launcher_that_stands_beside_a_launcher_goes_with_it() -> Fine {
    let root = old_project("launcher-beside")?;
    let hooks = root.join(".git/hooks");
    std::os::unix::fs::symlink("../../.hooks/hard-eng.py", hooks.join("post-checkout"))?;
    std::os::unix::fs::symlink(
        "../../.hooks/hard-eng.py",
        hooks.join("post-checkout.project"),
    )?;
    write(&root, ".git/hooks/pre-push.project", LAUNCHER)?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(0), "{told}");
    for gone in ["post-checkout", "post-checkout.project", "pre-push.project"] {
        assert!(fs::symlink_metadata(hooks.join(gone)).is_err(), "{gone}");
    }
    let push = fs::read_to_string(hooks.join("pre-push"))?;
    assert!(push.contains("# hard-eng pre-push"), "{push}");
    let kept = fs::read_to_string(hooks.join("post-merge"))?;
    assert_eq!(kept, "#!/bin/sh\n", "the own hook of the project is back");
    Ok(())
}

/// The older version is back then, so its launcher stands where the own hook was.
#[test]
fn the_step_for_an_own_push_hook_names_the_file_that_holds_it() -> Fine {
    let root = old_project("own-push")?;
    let own = root.join(".git/hooks/pre-push.project");
    fs::write(&own, "#!/bin/sh\ntrue\n")?;
    fs::set_permissions(&own, fs::Permissions::from_mode(0o755))?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(1), "{told}");
    let (_, step) = told
        .split_once("the second line of .git/hooks/pre-push.project:\n")
        .ok_or_else(|| told.clone())?;
    let line = step.lines().next().unwrap_or_default();
    let with_line = format!("#!/bin/sh\n{line}\ntrue\n");
    fs::write(&own, &with_line)?;
    let out = install(&root, &["--replace-old"])?;
    let told = said(&out)?;
    assert_eq!(out.status.code(), Some(0), "{told}");
    let push = fs::read_to_string(root.join(".git/hooks/pre-push"))?;
    assert_eq!(push, with_line, "{told}");
    assert!(!own.exists(), "{told}");
    Ok(())
}

#[test]
fn the_older_version_is_back_when_this_one_cannot_be_installed() -> Fine {
    let root = old_project("way-back")?;
    write(&root, "CLAUDE.md", "My own rules.\n")?;
    write(&root, ".gitignore", "/.claude/settings.json\n")?;
    git(&root, &["rm", "-q", "--cached", ".claude/settings.json"])?;
    commit(&root, "Own rules")?;
    // Git is told to look away from this file, so its open work is seen by nobody.
    git(&root, &["update-index", "--assume-unchanged", "README.md"])?;
    write(&root, "README.md", "Half a text\n")?;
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
    for (name, text) in [
        ("README.md", "Half a text\n"),
        (".claude/settings.json", SETTINGS),
    ] {
        assert_eq!(fs::read_to_string(root.join(name))?, text, "{name}");
    }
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
