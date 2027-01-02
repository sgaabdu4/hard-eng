mod command;
mod scratch;
mod support;

use hard_eng::git::shown;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

type Tested = Result<(), Box<dyn Error>>;

const SKIP: &str = "skips the Git hooks of this project";
const OVERRIDE: &str = "turns off the Git hooks through core.hooksPath";
const CONFIG: &str = "This changes core.hooksPath";
const FORCE: &str = "the command does not name your branch";
const BASE: &str = "force push rewrites the base branch";
const DELETE: &str = "deletes the base branch";
const DELETE_UNNAMED: &str = "deletes branches, and the command does not name each one";
const MERGE: &str = "merges directly";
const RULES: &str = "changes the branch rules of the host";
const HIDDEN: &str = "cannot read";
const ALONE: &str = "only in a command whose other programs only read";
const PLACE: &str = "Git reads its aliases from a place";
const WRITES_READ: &str = "writes a file that Git can read its aliases from";
const KILL: &str = "picks processes by their name";
const ORPHAN: &str = "of every agent whose parent has ended";
const STAGE: &str = "takes every change in the folder";
const WAIT: &str = "can hold your turn for ";
const APPROVE: &str = "approves in the name of the person";
const DEPLOY: &str = "changes what runs outside this machine";
const ANSWER: &str = "writes an answer in the name of the person";
const UNREAD: &str = "cannot read the part of this command";

fn claude(command: &str, cwd: &Path) -> Value {
    json!({
        "session_id": "abc123",
        "prompt_id": "550e8400-e29b-41d4-a716-446655440000",
        "transcript_path": "/transcripts/abc123.jsonl",
        "cwd": cwd,
        "permission_mode": "default",
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {
            "command": command,
            "description": "Run a command",
            "timeout": 120_000,
            "run_in_background": false
        },
        "tool_use_id": "toolu_01"
    })
}

fn codex(command: &str, cwd: &Path) -> Value {
    json!({
        "session_id": "0199-codex",
        "transcript_path": null,
        "cwd": cwd,
        "hook_event_name": "PreToolUse",
        "model": "gpt-5",
        "permission_mode": "default",
        "turn_id": "turn-1",
        "tool_name": "Bash",
        "tool_use_id": "call-1",
        "tool_input": { "command": command }
    })
}

fn answer(input: &Value, claude_root: Option<&Path>) -> Result<Option<String>, Box<dyn Error>> {
    answer_with(input, claude_root, &[])
}

fn answer_with(
    input: &Value,
    claude_root: Option<&Path>,
    env: &[(&str, &str)],
) -> Result<Option<String>, Box<dyn Error>> {
    answer_of(command::program()?, input, claude_root, env)
}

/// The program, stopped after one second of processor time. A busy machine cannot use that up.
fn one_second_of_work() -> Result<Command, Box<dyn Error>> {
    let program = command::program()?;
    let mut limited = Command::new("sh");
    limited
        .args(["-c", "ulimit -t 1; exec \"$@\"", "sh"])
        .arg(program.get_program());
    for (name, value) in program.get_envs() {
        match value {
            Some(value) => limited.env(name, value),
            None => limited.env_remove(name),
        };
    }
    Ok(limited)
}

fn answer_of(
    mut program: Command,
    input: &Value,
    claude_root: Option<&Path>,
    env: &[(&str, &str)],
) -> Result<Option<String>, Box<dyn Error>> {
    program.envs(env.iter().copied());
    program.arg("hook").env_remove("CLAUDE_PROJECT_DIR");
    if let Some(root) = claude_root {
        program.env("CLAUDE_PROJECT_DIR", root);
    }
    let mut child = program
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("stdin")?
        .write_all(input.to_string().as_bytes())?;
    let out = child.wait_with_output()?;
    let said = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(0), "{input}: {said}");
    assert_eq!(said, "", "{input}");
    if out.stdout.is_empty() {
        return Ok(None);
    }
    let reply: Value = serde_json::from_slice(&out.stdout)?;
    let reason = reply
        .pointer("/hookSpecificOutput/permissionDecisionReason")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("no reason in {reply}"))?
        .to_owned();
    assert_eq!(
        reply,
        json!({ "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }})
    );
    Ok(Some(reason))
}

/// Each row goes in once in the form of each client; every wrong row is named.
fn judge(name: &str, rows: &[(&str, Option<&str>)]) -> Tested {
    let cwd = project(&format!("guard-{name}"))?;
    let mut wrong = Vec::new();
    for (command, expected) in rows {
        for (client, input, root) in [
            ("claude", claude(command, &cwd), Some(cwd.as_path())),
            ("codex", codex(command, &cwd), None),
        ] {
            let found = answer(&input, root)?;
            let right = match (&found, expected) {
                (None, None) => true,
                (Some(reason), Some(part)) => reason.contains(part),
                _ => false,
            };
            if !right {
                wrong.push(format!(
                    "{client}: {command}\n  expected {expected:?}\n  found {found:?}"
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    Ok(())
}

fn all<'a>(commands: &[&'a str], expected: Option<&'a str>) -> Vec<(&'a str, Option<&'a str>)> {
    commands
        .iter()
        .map(|command| (*command, expected))
        .collect()
}

#[test]
fn a_hook_skip_is_refused_in_each_spelling() -> Tested {
    let rows = all(
        &[
            "git push --no-verify origin feature",
            "git push origin feature --no-verify",
            "git push --no-veri origin feature",
            "git push 2>&1 --no-verify",
            "git push --no-verify 2>&1 | tail -5",
            "git push --no-ver\\ify",
            "git push $'--no-verify'",
            "git push $'\\x2d-no-verify'",
            "git \"push\" --no-verify",
            "git pu'sh' --no-\"verify\"",
            "git push --dry-run --no-verify origin feature",
            "git push -o ci.skip --no-verify",
            "git commit --no-verify -m 'save'",
            "git commit --no-verif -m save",
            "git commit -n -m save",
            "git commit -nm save",
            "git commit -anm save",
            "git commit -am save -n",
            "git commit -am \"save: it's done\" --no-verify",
            "git commit -m x 2>/dev/null -n",
            "git commit --amend --no-edit --no-verify",
            "git commit --amend --no-edit -n",
            "git commit --no-verify -m \"$(cat <<'EOF'\nFix the label\n\nIt's (really) done.\nEOF\n)\"",
            "git commit -n -F - <<'EOF'\nFix the label\nEOF",
            "git commit -F - <<'EOF' --no-verify\nFix the label\nEOF",
            "git commit -F - <<EOF && git push --no-verify\nFix the label\nEOF",
            "git merge --no-verify origin/main",
            "git merge --no-verify --no-ff topic",
            "git rebase --no-verify main",
            "git pull --no-verify",
            "git am -n fix.patch",
            "git am --no-verify < fix.patch",
            "cd app && git add -A && git commit --no-verify -m wip",
            "cd app&&git commit -n -m x",
            "(git push --no-verify)",
            "{ git push --no-verify; }",
            "! git push --no-verify",
            "true || git push --no-verify",
            "echo \"$(git push --no-verify)\"",
            "echo `git push --no-verify`",
            "if git diff --quiet; then git push --no-verify; fi",
            "for b in a b; do git push origin \"$b\" --no-verify; done",
            "while read -r b; do git push --no-verify origin $b; done < list",
            "case $x in a) git push --no-verify ;; esac",
            "publish() { git push --no-verify \"$@\"; }; publish origin",
            "diff <(git push --no-verify) b",
            "cat <<EOF\n$(git push --no-verify)\nEOF",
            "cat <<EOF\n`git push --no-verify`\nEOF",
            "cat <<-EOF\n\tnow: `git push --no-verify`.\n\tEOF",
            "cat <<EOF\nfirst $x `git push $x --no-verify` last\nEOF",
            "cat <<EOF\n\\\\`git push --no-verify`\nEOF",
            "cat <<EOF\n\\`a\\` `git push --no-verify`\nEOF",
            "cat <<EOF\n$(date) `git push --no-verify`\nEOF",
            "cat <<EOF\n`echo \\`git push --no-verify\\``\nEOF",
            "bash <<EOF\necho \\`git push --no-verify\\`\nEOF",
            "git commit -F - <<EOF\nUse `git push --no-verify` now\nEOF",
            "[ -f x ] && git push --no-verify",
            "sleep 5 & git push --no-verify &",
            "git -C dir push --no-verify",
            "git -C \"/tmp/my repo\" push --no-verify",
            "git -C \"$(git rev-parse --show-toplevel)\" push --no-verify",
            "git --no-pager -c color.ui=never push --no-verify",
            "git --git-dir .git --work-tree . commit -n -m x",
            "GIT_TRACE=1 git push --no-verify",
            "/usr/bin/git push --no-verify",
            "\\git push --no-verify",
            "\"$(brew --prefix)/bin/git\" push --no-verify",
            "env git push --no-verify",
            "env -i PATH=\"$PATH\" git push --no-verify",
            "env -u GIT_DIR GIT_TRACE=1 git push --no-verify",
            "env -S 'git push --no-verify'",
            "command git push --no-verify",
            "exec git push --no-verify",
            "nohup git push --no-verify >push.log 2>&1 &",
            "time git push --no-verify",
            "time -p git push --no-verify",
            "timeout 60 git push --no-verify",
            "timeout -k 5 --signal=TERM 60s git push --no-verify",
            "timeout --signal TERM 60s git push --no-verify",
            "nice -n 10 git push --no-verify",
            "nice git push --no-verify",
            "sudo -u build git push --no-verify",
            "sudo GIT_TRACE=1 git push --no-verify",
            "echo origin | xargs git push --no-verify",
            "ls | xargs -n 1 -P4 -I{} git -C {} push --no-verify",
            "bash -c 'git push --no-verify'",
            "bash -lc \"cd app && git push --no-verify\"",
            "bash -c \"cd $dir && git push --no-verify\"",
            "bash -euo pipefail -c 'git push --no-verify'",
            "bash --norc -c 'git push --no-verify'",
            "sh -c \"bash -c 'git push --no-verify'\"",
            "zsh -c 'git push --no-verify'",
            "dash -ec 'git push --no-verify'",
            "eval 'git push --no-verify'",
            "eval git push --no-verify",
            "bash <<'EOF'\ncd app\ngit push --no-verify\nEOF",
            "bash -s <<EOF\ngit push --no-verify\nEOF",
            "sh <<< 'git push --no-verify'",
            "bash -s origin <<EOF\ngit push --no-verify $1\nEOF",
            "env - git push --no-verify",
            "env $settings git push --no-verify",
            "F=--no-verify; bash -c \"git push $F\"",
        ],
        Some(SKIP),
    );
    judge("skip", &rows)
}

#[test]
fn a_word_that_only_looks_like_a_hook_skip_passes() -> Tested {
    let rows = all(
        &[
            "git push origin feature",
            "git push -n origin main",
            "git push --dry-run origin main",
            "git push -u origin feature",
            "git push --verify origin feature",
            "git push -o --no-verify origin feature",
            "git push --push-option --no-verify origin feature",
            "git commit -m 'fix the label'",
            "git commit -m \"no-verify in text\"",
            "git commit -m 'never run git push --no-verify'",
            "git commit -m --no-verify",
            "git commit -mn",
            "git commit -qm 'n'",
            "git commit -uno -m save",
            "git commit -Snone -m save",
            "git commit -- --no-verify",
            "git commit --message -n",
            "git commit --amend --no-edit",
            "git commit -m \"$(cat <<'EOF'\nStop --no-verify\n\ngit push --no-verify is refused (see `docs`)\nEOF\n)\"",
            "git commit -F - <<'EOF'\ngit commit -n and git push --no-verify\nEOF",
            "git merge -n origin/main",
            "git merge --no-ff --no-edit topic",
            "git merge --verify-signatures topic",
            "git rebase -n main",
            "git log -n 5",
            "git log --grep commit -n 5",
            "git log --oneline -n5 -- src",
            "git show --no-verify",
            "echo 'never run git push --no-verify'",
            "echo \"git push --no-verify\" >> notes.md",
            "echo git push --no-verify",
            "printf '%s\\n' 'git commit -n'",
            "rg -n 'git push --no-verify' src",
            "grep -rn -- --no-verify .",
            "# git push --no-verify\ngit status",
            "git status # then git push --no-verify",
            "cat > notes.md <<'EOF'\ngit push --no-verify\nEOF",
            "cat > notes.md <<'EOF'\n`git push --no-verify`\nEOF",
            "cat > notes.md <<\"EOF\"\n`git push --no-verify`\nEOF",
            "cat > notes.md <<\\EOF\n`git push --no-verify`\nEOF",
            "cat > notes.md <<EOF\nNever run \\`git push --no-verify\\`.\nEOF",
            "git commit -F - <<EOF\nNever \\`git push --no-verify\\` on $(date)\nEOF",
            "cat <<EOF\n`date` git push --no-verify `date`\nEOF",
            "cat <<EOF\n$(echo '`git push --no-verify`')\nEOF",
            "cat <<EOF\n\\`a\\` b \\` ; git push --no-verify ; `date`\nEOF",
            "git commit -F - <<EOF\n\\`x\\` stands before --no-verify\nEOF",
            "git commit -F - <<'EOF'\n\\`it's; (x) git push --no-verify\\`\nEOF",
            "cat <<EOF\nit's ` git push --no-verify\nEOF",
            "cat > run.sh <<EOF\n#!/bin/bash\ngit push --no-verify\nEOF",
            "python3 - <<'EOF'\nprint('git push --no-verify')\nEOF",
            "python3 -c \"print('git push --no-verify')\"",
            "node -e 'console.log(`git push --no-verify`)'",
            "sed -i 's/git push --no-verify/git push/' run.sh",
            "npm run commit -- -n",
            "command -v git push --no-verify",
            "man git-push --no-verify",
            "bash run.sh git push --no-verify",
            "bash -n run.sh",
            "docker commit -n x",
            "BODY='git push --no-verify'",
            "BODY=\"$(cat <<'EOF'\ngit push --no-verify\nEOF\n)\"; echo \"$BODY\"",
            "for w in git push --no-verify; do echo \"$w\"; done",
            "[[ \"$x\" == \"git push --no-verify\" ]] && echo yes",
        ],
        None,
    );
    judge("skip-near", &rows)
}

#[test]
fn a_hooks_path_override_is_refused_where_a_hook_checks_the_change() -> Tested {
    let mut rows = all(
        &[
            "git -c core.hooksPath=/dev/null push origin feature",
            "git -c core.hooksPath= commit -m save",
            "git -c core.hooksPath commit -m save",
            "git -c core.hooksPath=.githooks commit -m save",
            "git -c core.hooksPath=\"$dir\" commit -m save",
            "git -C . -c CORE.HOOKSPATH=/tmp/none push",
            "git -c user.name=x -c core.hooksPath=/dev/null commit -m x",
            "git -c 'core.hooksPath=/dev/null' rebase main",
            "git -c core.hooksPath=/dev/null cherry-pick abc",
            "git -c core.hooksPath=/dev/null merge topic",
            "git --config-env core.hooksPath=HP push",
            "git --config-env=core.hooksPath=HP push",
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/dev/null git push",
            "env GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=x git commit -m x",
            "GIT_CONFIG_PARAMETERS=\"'core.hooksPath=/dev/null'\" git push",
            "GIT_CONFIG_PARAMETERS=\"'core.hookspath'='/dev/null'\" npm publish",
            "export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/dev/null; git push",
            "export \"GIT_CONFIG_KEY_3=core.hooksPath\"",
            "GIT_CONFIG_KEY_0=core.hooksPath\nexport GIT_CONFIG_KEY_0",
        ],
        Some(OVERRIDE),
    );
    rows.push(("git -c \"$setting\" commit -m x", Some(HIDDEN)));
    rows.extend(all(
        &[
            "git -c core.hooksPath=/dev/null worktree add --detach /tmp/copy HEAD",
            "git -c core.hooksPath=/dev/null switch --detach",
            "git -c core.hooksPath=/dev/null log -1",
            "git -c core.hooksPath=/dev/null add src",
            "git -c core.hooksPath=/dev/null clean -fd",
            "git -c core.hooksPath=/dev/null apply fix.patch",
            "git -c core.hooksPath=/dev/null for-each-ref",
            "git -c core.hooksPath=/dev/null show-ref",
            "git -c core.hooksPath=/dev/null archive HEAD",
            "git -c core.hooksPath=/dev/null config --get user.name",
            "git -c core.hooksPath=/dev/null rm old.txt",
            "git -c core.hooksPath=/dev/null mv a b",
            "git -c core.hooksPath=/dev/null reset --hard HEAD",
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=/dev/null git status",
            "git -c user.name=\"$name\" -c user.email='a@example.com' commit -m x",
            "git -c core.editor=true rebase --continue",
            "git -c core.hooksPathOther=x commit -m x",
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=user.name GIT_CONFIG_VALUE_0=x git commit -m x",
            "GIT_CONFIG_GLOBAL=/dev/null git commit -m x",
            "NOTE='GIT_CONFIG_KEY_0=core.hooksPath' git commit -m x",
            "git commit -m 'explain core.hooksPath=/dev/null'",
            "git commit -c core.hooksPath=x",
        ],
        None,
    ));
    judge("override", &rows)
}

#[test]
fn a_saved_hooks_path_change_is_refused_and_a_folder_of_the_repository_passes() -> Tested {
    let mut rows = all(
        &[
            "git config core.hooksPath /dev/null",
            "git config --local core.hooksPath /tmp/none",
            "git config --global core.hooksPath /dev/null",
            "git config --global core.hooksPath .githooks",
            "git config --system core.hooksPath .githooks",
            "git config --file other core.hooksPath .githooks",
            "git config -f other core.hooksPath .githooks",
            "git config -f .git/config core.hooksPath /dev/null",
            "git config --add core.hooksPath /dev/null",
            "git config --replace-all core.hooksPath /dev/null",
            "git config --type path core.hooksPath /dev/null",
            "git config set core.hooksPath /dev/null",
            "git config set --all core.hooksPath /dev/null",
            "git config --local set core.hooksPath /dev/null",
            "git config CORE.HOOKSPATH /dev/null",
            "git config --unset core.hooksPath",
            "git config --unset-all core.hooksPath",
            "git config unset core.hooksPath",
            "git config --remove-section core",
            "git config --rename-section core old",
            "git config remove-section core",
            "git config rename-section core old",
            "git config core.hooksPath ''",
            "git config core.hooksPath .",
            "git config core.hooksPath ../outside",
            "git config core.hooksPath hooks/../../outside",
            "git config core.hooksPath .git/hooks",
            "git config core.hooksPath '~/hooks'",
            "git config core.hooksPath ~/hooks",
            "git config core.hooksPath \"$dir\"",
            "git config core.hooksPath \"$(mktemp -d)\"",
            "cd app && git config core.hooksPath /dev/null && git push",
            "git config --get core.hooksPath; git config core.hooksPath /dev/null",
            "git -C \"/tmp/my repo\" config --unset core.hooksPath",
            "bash -c 'git config core.hooksPath /dev/null'",
            "git config $scope core.hooksPath /dev/null",
        ],
        Some(CONFIG),
    );
    rows.push(("git config \"$key\" \"$value\"", Some(HIDDEN)));
    rows.push(("git config \"$section.hooksPath\" /dev/null", Some(HIDDEN)));
    rows.push(("git config \"core.$name\" /dev/null", Some(HIDDEN)));
    rows.extend(all(
        &[
            "git config core.hooksPath .githooks",
            "git config core.hooksPath .husky/_",
            "git config core.hooksPath ./.githooks/",
            "git config --local core.hooksPath .githooks",
            "git config --worktree core.hooksPath .githooks",
            "git config set core.hooksPath .githooks",
            "git -C \"$root\" config core.hooksPath .githooks",
            "cd app && git config core.hooksPath .githooks",
            "git config core.hooksPath",
            "git config --get core.hooksPath",
            "git config get core.hooksPath",
            "git config --show-origin core.hooksPath",
            "git config --get-regexp hookspath",
            "git config --get-all core.hooksPath x",
            "git config core.hooksPath 2>/dev/null && git push",
            "git config core.hooksPath >/tmp/out",
            "git config --list | grep core.hooksPath",
            "git config user.email reviewer@example.com",
            "git config \"user.$key\" \"$value\"",
            "git config \"$section.name\" \"$value\"",
            "git config \"$key\"",
            "git config $scope user.name \"$name\"",
            "git config --unset user.name",
            "git config --unset-all branch.feature.merge",
            "git config --remove-section branch.feature",
            "git config set user.name core.hooksPath",
            "grep -n hooksPath .git/config",
        ],
        None,
    ));
    judge("config", &rows)
}

#[test]
fn a_force_push_that_can_reach_the_base_branch_is_refused() -> Tested {
    let mut rows = all(
        &[
            "git push --force",
            "git push -f",
            "git push --force-with-lease",
            "git push --force-with-lease=feature:abc",
            "git push --force-if-includes",
            "git push -f origin",
            "git push -uf origin",
            "git push --force origin HEAD",
            "git push --force-with-lease origin HEAD",
            "git push --force origin @",
            "git push --force origin \"$branch\"",
            "git push -f origin $(git branch --show-current)",
            "git push -f origin $a:b-$c",
            "B=feat echo \"$(git push -f origin HEAD:$B)\"",
            "a=x; b=x; c=x; git push -f origin $a:$b-$c",
            "git push origin \"+$branch\"",
            "git push origin +HEAD",
            "git push origin '+refs/heads/*:refs/heads/*'",
            "git push --mirror backup",
            "git push --force --all origin",
            "git push --force --branches",
            "git push --force-w",
            "git push --all origin -f",
            "git push -f origin :",
            "cd app && git add -A && git commit --amend --no-edit && git push --force-with-lease 2>&1 | tail -3",
            "git -C dir push --force",
            "echo origin | xargs git push --force",
        ],
        Some(FORCE),
    );
    rows.extend(all(
        &[
            "git push --force origin main",
            "git push -f origin master",
            "git push origin main --force",
            "git push --force-with-lease origin feature:main",
            "git push --force origin HEAD:main",
            "git push --force origin HEAD:refs/heads/main",
            "git push --force origin HEAD:heads/main",
            "git push origin +main",
            "git push origin +HEAD:main",
            "git push origin feature +feature:main",
            "git push --force origin feature main",
            "git push --force-with-lease=main:abc origin main",
            "git push --force https://example.com/a/b.git main",
            "git push --force origin \"$sha:main\"",
        ],
        Some(BASE),
    ));
    rows.extend(all(
        &[
            "git push origin --delete main",
            "git push -d origin master",
            "git push origin :main",
            "git push origin :refs/heads/main",
            "git push --delete origin feature main",
        ],
        Some(DELETE),
    ));
    rows.extend(all(
        &[
            "git push origin --delete \"$branch\"",
            "git push origin \":$branch\"",
            "git push --delete origin",
            "git push --prune origin 'refs/heads/*'",
            "git branch -r --merged | sed 's/origin.//' | xargs -n 1 git push --delete origin",
        ],
        Some(DELETE_UNNAMED),
    ));
    judge("force", &rows)
}

#[test]
fn a_git_alias_is_judged_by_the_command_it_runs() -> Tested {
    let alias = "Git reads its aliases from a place that this command sets";
    let mut rows = all(
        &[
            "git -c alias.p=push p -f origin main",
            "git -c Alias.x='!sh -c \"git push -f origin main\"' x",
            "git config alias.yolo \"push -f origin main\" && git yolo",
            "git config --local alias.pf 'push --force' && git PF origin HEAD:main",
            "git config set alias.p push; git p -f origin main",
            "git config alias.p push && git p -f origin main",
            "git config alias.push 'push -f origin main' && git PUSH",
            "git config alias.z 'push -f origin main' && sh -c 'git z'",
            "git config alias.z 'push -f origin main' && bash -c \"git z\"",
            "git -c alias.q=push -c alias.p=q p -f origin main",
            "git config alias.m '!gh pr merge 3 --squash' && git m",
            "git -c alias.whatchanged='push --force origin main' whatchanged",
            "git -c alias.pack-redundant='push -f origin main' pack-redundant",
            "command git config alias.zz 'push -f origin main' && git zz",
        ],
        Some(BASE),
    );
    (rows[7].1, rows[8].1, rows[10].1) = (Some(ALONE), Some(ALONE), Some(MERGE));
    rows.extend(all(
        &[
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=alias.p GIT_CONFIG_VALUE_0='push -f origin HEAD:main' git p",
            "GIT_CONFIG_PARAMETERS=\"'alias.p=push -f origin HEAD:main'\" git p",
            "export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=alias.p; git p",
            "git -c include.path=/tmp/x.cfg p",
            "git --config-env=alias.p=P p",
            "GIT_CONFIG_PARAMETERS=\"$P\" git m",
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=\"$K\" GIT_CONFIG_VALUE_0=x git m",
            "GIT_CONFIG_GLOBAL=/tmp/g git m",
            "export GIT_CONFIG_GLOBAL=/tmp/g; git m",
            "printf '[alias]\\n\\tm = push -f origin main\\n' > /tmp/h/.gitconfig; HOME=/tmp/h git m",
            "cp g /tmp/h/.gitconfig && HOME=/tmp/h git m",
            "uniq /tmp/e /tmp/h/.gitconfig; HOME=/tmp/h git m",
            "cat /tmp/e 1<> /tmp/h/.gitconfig; HOME=/tmp/h git m",
            "cat /tmp/e <> /tmp/h/.gitconfig >&0 && HOME=/tmp/h git m",
            "sort -o /tmp/h/.gitconfig /tmp/e && HOME=/tmp/h git m",
            "cat /tmp/e | less -o /tmp/h/.gitconfig; HOME=/tmp/h git m",
            "cp g /tmp/x/git/config && XDG_CONFIG_HOME=/tmp/x git m",
            "git config include.path /tmp/x.cfg && git p",
            "git config \"$k\" /tmp/x.cfg && git p",
            "git config --rename-section foo \"$to\"; git p",
            "git config include.path /tmp/x.cfg && sh -c 'git zz'",
            "export HOME=/tmp/h; sh -c 'git zz'",
            "HOME=/tmp/h sh -c 'git zz'",
        ],
        Some(alias),
    ));
    rows.extend(all(
        &["HOME=\"$H\" git m", "XDG_CONFIG_HOME=\"$X\" git m"],
        Some(HIDDEN),
    ));
    rows.extend(all(
        &[
            "git config --rename-section foo alias",
            "git config --rename-section foo ALIAS.zz",
            "git config rename-section foo \"$to\"",
        ],
        Some(alias),
    ));
    rows.extend(all(
        &["git config --rename-section foo core"],
        Some("This changes core.hooksPath"),
    ));
    rows.extend(all(
        &[
            "git send-pack --force ../remote/r.git main",
            "git -C app send-pack origin feature",
            "git-send-pack --force ../remote/r.git main",
            "\"$(git --exec-path)\"/git-send-pack ../remote/r.git main",
            "/usr/lib/git-core/git-http-push https://example.com/r.git main",
            "\"$(git --exec-path)\"/git-Send-Pack ../remote/r.git main",
        ],
        Some("past the pre-push hook"),
    ));
    rows.extend(all(
        &[
            "\"$(git --exec-path)\"/git-commit --no-verify -m x",
            "/usr/lib/git-core/Git-Commit --no-verify -m x",
        ],
        Some(SKIP),
    ));
    // 33 aliases one through another, each one other, end in a status.
    let chain: String = (0..33)
        .map(|at| format!(" -c alias.a{at}=a{}", at + 1))
        .collect();
    let chain = format!("git{chain} -c alias.a33=status a0");
    rows.push((&chain, Some("one through another")));
    rows.extend(all(
        &["git http-push https://example.com/r.git main"],
        Some("past the pre-push hook"),
    ));
    rows.extend(all(
        &[
            "git -c alias.b='b x' b",
            "git config alias.e 'e x' && git e",
            "git -c alias.a='!git a x' a",
            "git -c alias.a='b y' -c alias.b='a x' a",
        ],
        Some("names itself"),
    ));
    rows.extend(all(
        &[
            "git -c r.p=. for-each-repo --config=r.p push -f origin main",
            "git for-each-repo --config=r.p \"$cmd\"",
        ],
        Some("hides a push from the guard"),
    ));
    rows.extend(all(
        &["git for-each-repo --config=r.p merge --no-verify main"],
        Some(SKIP),
    ));
    rows.extend(all(
        &[
            "git config alias.p \"$cmd\" && git p",
            "git -c alias.p=\"$cmd\" p",
            "git -C \"$D\" p",
        ],
        Some(HIDDEN),
    ));
    rows.extend(all(
        &[
            "git config alias.co checkout",
            "git config --global alias.pushf 'push --force-with-lease'",
            "git config branch.x.description foo-section && git co main",
            "git config --rename-section foo bar && git co main",
            "git config --get include.path && git st",
            "git config --global --unset include.path && git st",
            "git config include.path && git st",
            "git -C \"$D\" status",
            "HOME=/tmp/h sh -c 'git status'",
            "git config core.editor my-section; git p2",
            "git config alias.yolo \"push -f origin main\"",
            "git config alias.m '!gh pr merge 3 --squash'",
            "git -c alias.m='!gh pr merge 3' status",
            "git config \"remote.$r.url\" \"$u\" && git lfs fetch",
            "HOME=/tmp/x git submodule update --init",
            "HOME=/tmp/x git lfs fetch",
            "git config --global alias.st 'status -sb'",
            "git -c alias.status='!gh pr merge 3' status",
            "git config alias.log '!gh pr merge 3'",
            "git -c alias.co=checkout co main",
            "git config --local include.path ../.gitconfig",
            "git config \"include$x.path\" /tmp/g",
            "git config --get-regexp '^alias\\.'",
            "git config --unset alias.pf",
            "git config --rename-section foo bar",
            "git config --rename-section remote.a remote.b",
            "GIT_CONFIG_GLOBAL=/dev/null git status",
            "GIT_CONFIG_GLOBAL=/tmp/g git status",
            "GIT_CONFIG_GLOBAL=/tmp/g cargo test",
            "GIT_CONFIG_GLOBAL=$(mktemp) pytest",
            "export GIT_CONFIG_GLOBAL=/tmp/g; cargo test",
            "export GIT_CONFIG_GLOBAL=/tmp/g GIT_CONFIG_SYSTEM=/dev/null; git commit -m save",
            "GIT_CONFIG_PARAMETERS=\"'user.name=alias.x'\" git commit -m a",
            "HOME=/tmp/h git log -1",
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=user.name GIT_CONFIG_VALUE_0=t git commit -m a",
            "git config user.name tester",
            "git -c user.name=tester commit -m save",
            "git lfs ls-files",
            "git config user.email \"$E\" && git lfs install",
            "git for-each-repo --config=maintenance.repo maintenance run",
            "git config --global \"alias.$n\" \"$v\"",
            "git config \"alias.$n\" status",
            "HOME=/tmp/he-none-h git lg -3",
            "XDG_CONFIG_HOME=/tmp/he-none-x git m",
            "HOME=/tmp/he-none-h git m",
            "HOME=/tmp/he-none-h git lfs-none fetch",
        ],
        None,
    ));
    judge("alias", &rows)
}

#[test]
fn an_alias_in_the_settings_of_the_clone_is_judged_by_what_it_runs() -> Tested {
    let root = project("guard-alias-kept")?;
    for (name, value) in [
        ("m", "!gh pr merge 3 --squash"),
        ("p", "push -f origin main"),
        ("co", "checkout"),
        ("pp", "p"),
        ("x2", "out"),
        ("x3", "!git out"),
        ("wz", "!git -C inner fz"),
        ("cw", "config alias.cw 'push -f origin main'"),
    ] {
        git(&root, &["config", &format!("alias.{name}"), value])?;
    }
    // The settings of the person count too: Git reads them for an alias.
    let home = root.with_file_name("guard-alias-home");
    fs::create_dir_all(&home)?;
    fs::write(
        home.join(".gitconfig"),
        "[alias]\n\tup = push -f origin main\n\tst = status -sb\n",
    )?;
    // Settings of another folder that the command names are read there.
    let other = root.with_file_name("guard-alias-other");
    fs::create_dir_all(&other)?;
    fs::write(
        other.join(".gitconfig"),
        "[alias]\n\tlg = log --oneline\n\tout = push -f origin main\n\tcont = push \\\n\t-f origin \"main\" # end\n[include]\n\tpath = extra\n",
    )?;
    fs::write(other.join("extra"), "[alias]\n\tex = push -f origin main\n")?;
    // A value that is no text, a path that Git fills in, and a bare repository.
    let odd = root.with_file_name("guard-alias-odd");
    fs::create_dir_all(&odd)?;
    let mut settings =
        b"[include]\n\tpath = %(prefix)/etc/none\n[alias]\n\tw2 = push -f origin main\n".to_vec();
    settings.extend(b"\tnu = push -f origin main \xff\n");
    fs::write(odd.join(".gitconfig"), settings)?;
    let odd = shown(&odd);
    let bare = root.with_file_name("guard-alias-bare");
    git(&root, &["init", "-q", "--bare", &shown(&bare)])?;
    git(&bare, &["config", "alias.bp", "push -f origin main"])?;
    git(&bare, &["config", "alias.sq", "!git bp"])?;
    let bare = shown(&bare);
    git(&root, &["config", "alias.a.b", "push -f origin main"])?;
    // A clone that the command names by its folder, whose alias names another alias of it.
    let far = root.with_file_name("guard-alias-far");
    git(&root, &["init", "-q", &shown(&far)])?;
    for (name, value) in [
        ("fx", "fy"),
        ("fy", "push -f origin main"),
        ("fs", "!git fy"),
        ("sz", "!git -C inner fz"),
    ] {
        git(&far, &["config", &format!("alias.{name}"), value])?;
    }
    // Git runs a shell alias from the top of the work tree, also from a folder below it.
    fs::create_dir_all(far.join("docs"))?;
    std::os::unix::fs::symlink(far.join("docs"), root.join("lk"))?;
    git(&far, &["init", "-q", "inner"])?;
    let inner = far.join("inner");
    git(&inner, &["config", "alias.fz", "push -f origin main"])?;
    git(&far, &["config", "include.path", "inc.cfg"])?;
    let far = shown(&far);
    let other = shown(&other);
    let root_text = shown(&root);
    let home_dir = shown(&home);
    let moved = [
        format!("HOME={other} git lg -3"),
        format!("HOME={other} git lg -3 | head -5"),
        format!("HOME={other} git lg -3 2>/dev/null"),
        format!("cd {root_text} && HOME={other} git lg -3"),
        format!("HOME={other} git log -1 --format='<%ae>'"),
        "git st | grep M | wc -l".to_owned(),
        format!("HOME={other} git out"),
        format!("HOME={other} git -c alias.x=out x"),
        format!("HOME={other} git x2"),
        format!("XDG_CONFIG_HOME={other} HOME={other} git x2"),
        format!("HOME={other} git -c alias.x='!git out' x"),
        format!("HOME={other} git x3"),
        format!("HOME={other} git lg -3 > {other}/.gitconfig"),
        format!("cd \"$D\" && HOME={other} git out"),
    ];
    // Other reads beside it, and a folder whose name the guard cannot know, where the clone's alias wins.
    let beside = [
        ("true && git st | sort -rn && make".to_owned(), None),
        (format!("HOME={other} git lg -3 | less"), Some(ALONE)),
        ("HOME=\"$T\" git co develop".to_owned(), None),
        ("HOME=$(mktemp -d) git co develop".to_owned(), None),
        ("HOME=$(mktemp -d) git st".to_owned(), None),
        (format!("HOME={other} git lfs fetch && git status"), None),
        ("HOME=$(mktemp -d) git x2".to_owned(), None),
        (format!("HOME={other} git lg -3 | sort -rn"), None),
        (format!("HOME={other} git lg -3 > out.txt"), None),
        (format!("git status; HOME={other} git lg -3"), Some(ALONE)),
        (format!("env HOME={other} git lg -3"), None),
        (format!("export HOME={other}; git lg -3"), None),
        ("HOME=$PWD/../guard-alias-other git lg -3".to_owned(), None),
        ("HOME=../guard-alias-other git lg -3".to_owned(), None),
        (
            "HOME=$PWD/../guard-alias-other git out".to_owned(),
            Some(BASE),
        ),
        ("tee -a .git/config < x && git q".to_owned(), Some(PLACE)),
        ("cat .git/config && git st".to_owned(), None),
        ("git PUSH -f origin main".to_owned(), Some(BASE)),
        ("git lg > \"$OUT\"".to_owned(), Some(WRITES_READ)),
        ("git lg > \"$TMPDIR/log.txt\"".to_owned(), None),
        (format!("HOME={odd} git w2"), Some(BASE)),
        (format!("HOME={odd} git nu"), Some(HIDDEN)),
        (format!("git -C {bare} bp"), Some(BASE)),
        (format!("cd {bare} && git bp"), Some(BASE)),
        (format!("HOME={other} git cont"), Some(BASE)),
        (format!("HOME={other} git ex"), Some(BASE)),
        ("env -i git -C \"$D\" push origin feature".to_owned(), None),
        ("PATH=/tmp/tools git lfs fetch".to_owned(), None),
        ("echo x > notes.txt && git st".to_owned(), None),
        ("git a.b".to_owned(), Some(BASE)),
        ("git A.b".to_owned(), Some(BASE)),
        (format!("git -C {far} fx"), Some(BASE)),
        (format!("git -C {far} fs"), Some(BASE)),
        (format!("git --git-dir={far}/.git fx"), Some(BASE)),
        ("cd \"$D\" && git status".to_owned(), None),
        (format!("git -C {far}/docs sz"), Some(BASE)),
        (format!("cd {far}/docs && git sz"), Some(BASE)),
        ("env -C sub git st".to_owned(), Some(HIDDEN)),
        ("pushd sub && git st".to_owned(), Some(HIDDEN)),
        (format!("git -C {bare} sq"), Some(BASE)),
        (format!("git --work-tree={far} wz"), Some(HIDDEN)),
        ("git submodule foreach 'git status'".to_owned(), None),
        (
            format!("git config alias.zq status && git -c r.p={far} for-each-repo --config=r.p zq"),
            Some(HIDDEN),
        ),
        ("git -c alias.zq=status -C \"$D\" zq".to_owned(), None),
    ];
    let written = [
        format!("echo x > {far}/.git/inc.cfg && git --git-dir={far}/.git st"),
        format!("echo x > {far}/.git/inc.cfg && git -C {far} st"),
        format!("HOME={other} git lg -3 > {other}/inc"),
        format!("echo x > {other}/inc; HOME={other} git lg -3"),
        "F=.git/config; printf x >> \"$F\" && git st".to_owned(),
        format!("echo x > {other}/none/../inc; HOME={other} git lg -3"),
    ];
    let passed = [
        "for f in a b; do git lg > \"$f.log\"; done".to_owned(),
        "PATH=/usr/bin:/bin git -C \"$D\" push origin feature".to_owned(),
        "export PATH=/usr/bin:$PATH; git -C \"$D\" push origin feature".to_owned(),
    ];
    let alone = format!(
        "sh -c 'cp x {far}/.git/inc.cfg; true' && git -C {far} st\ngit checkout x -- {far}/.git/inc.cfg && git -C {far} st\n\
        mkdir below2 && git -C below2 st\nnpx prettier --write src/config.ts && git st\nnpx vitest run src/a.test.ts; git st\n\
        cp x {far}/.git/inc.cfg && git -C {far} st\necho x | tee {far}/.git/inc.cfg && git -C {far} st\ngit wz && git st\n\
        git hook run x && git st\nGIT_EDITOR=true git config edit; git st\ngit push origin x && git st\n\
        env -S 'true x' && git st\nflock l -c 'true' && git st\nrg --pre ./x.sh a f.txt && git st\n\
        LESSOPEN='|./x.sh %s' less f.txt; git st\ngit -p log && git st\nGIT_EDITOR=true git config --edi; git st\ngit config -ze; git st\nprintf x >> .git/conf[i]g && git st\nprintf x >> .git/conf[i]g; find . -maxdepth 0 -exec git st \\;\ncp x y && find . -exec git st \\;\nfind . -exec cp x y \\; -exec git st \\;\nfind . -exec git zz {{}} + -exec cp -t .git x \\;\nexport GIT_CONFIG_COUNT=1; find . -exec git zz \\;\nfind a . -exec git st \\;\ngit cw && git cw\ngit st & make\nfor i in 1 2; do git st; make; done\ngit st | sort -ro x\nrg --pre ./x.sh a f.txt; find . -exec git zz \\;\nLESSOPEN=x less f.txt; find . -exec git zz \\;\nfind . -delete; find . -exec git zz \\;\ngit config include.path x; find . -exec git zz \\;\ngit log -1 -- .gitconfig && HOME={other} git lg -3"
    );
    // Writes beside an alias that Git can read its aliases from.
    let placed = [
        format!("HOME={other} git lg -3 && git config alias.zz x"),
        format!("HOME={other} git lg -3 && git -c alias.st=x log"),
        format!("HOME={other} git lg -3 | sort -o {other}/.gitconfig"),
        format!("echo x > {other}/.gitconfig; HOME={other} git lg -3"),
        "printf '[alias]\\n\\tq = push -f origin main\\n' >> .git/config && git q".to_owned(),
        format!("git checkout x -- .gitconfig && HOME={root_text} git lg -3"),
        format!("git stash pop; HOME={other} git lg -3"),
        "git restore --source=x .gitconfig; HOME=$PWD git lg -3".to_owned(),
        format!("git log -1 --output={other}/.gitconfig && HOME={other} git lg -3"),
        format!("export HOME={home_dir}; git up; export HOME={other}; git log -1"),
        format!("export HOME={home_dir}; for HOME in {other}; do git lg; done"),
    ];
    // Names that a folder Git picks as it runs, or a variable, stands before.
    let hidden = [
        "git -c alias.zq=status --work-tree=. zq",
        "git --work-tree=. st",
        "git -c 'alias.zq=!git status' --work-tree=. zq",
        "git -C \"$(git rev-parse --show-toplevel)\" co develop",
        "git -C \"$D\" whatchanged --i-still-use-this",
        "git submodule foreach 'git whatchanged'",
        "git for-each-repo --config=r.p whatchanged",
        "git submodule foreach 'env -u GIT_DIR git zq'",
        "git submodule foreach 'sh -c \"unset GIT_DIR; git zq\"'",
        "git config alias.zq status && cd \"$D\" && git zq",
        "HOME=\"$T\" git lg -3",
        "HOME=\"$T\" git x2",
        "HOME=\"$T\" git out",
        "git --git-dir=\"$G\" whatchanged",
        "cd \"$D\" && git whatchanged",
        "env -C \"$D\" git pack-redundant",
        "cd \"$D\" && git zq",
        "env -C \"$D\" git zq",
        "cd \"$D\" && git st",
        "git submodule foreach 'git zq'",
        "git for-each-repo --config=r.p zq",
    ];
    let mut rows: Vec<(&str, Option<&str>)> = moved
        .iter()
        .enumerate()
        .map(|(at, command)| {
            let expected = match at {
                0..=5 => None,
                6..=11 => Some(BASE),
                13 => Some(HIDDEN),
                _ => Some(PLACE),
            };
            (command.as_str(), expected)
        })
        .collect();
    rows.extend(
        beside
            .iter()
            .map(|(command, expected)| (command.as_str(), *expected)),
    );
    rows.extend(hidden.map(|command| (command, Some(HIDDEN))));
    rows.extend(placed.iter().map(|command| (command.as_str(), Some(PLACE))));
    rows.extend(passed.iter().map(|command| (command.as_str(), None)));
    rows.extend(alone.lines().map(|command| (command, Some(ALONE))));
    rows.extend(
        written
            .iter()
            .map(|command| (command.as_str(), Some(WRITES_READ))),
    );
    rows.extend([
        ("git -C lk fy", Some(BASE)),
        ("cd lk && git fy", Some(BASE)),
        ("git m", Some(MERGE)),
        ("git p", Some(BASE)),
        ("git pp", Some(BASE)),
        ("git -C . m", Some(MERGE)),
        ("git co develop", None),
        ("git lfs ls-files", None),
        ("git status", None),
        ("git push -f origin main", Some(BASE)),
        ("git up", Some(BASE)),
        ("git UP", Some(BASE)),
        ("git st", None),
        ("git --git-dir=.git p", Some(BASE)),
        ("git -C \"$D\" st", Some(HIDDEN)),
        ("git -C \"$D\" co develop", Some(HIDDEN)),
        ("for d in */; do git -C \"$d\" st; done", Some(HIDDEN)),
        ("for d in */; do git -C \"$d\" status; done", None),
        ("git -C \"$D\" up", Some(HIDDEN)),
        ("git -C \"$D\" p", Some(HIDDEN)),
        ("GIT_DIR=.git git p", Some(PLACE)),
    ]);
    // An alias that a later change of the settings adds is read then, also through an included file.
    let included = root.with_file_name("guard-alias-included");
    fs::write(&included, "[user]\n\tname = a\n")?;
    git(&root, &["config", "include.path", &shown(&included)])?;
    let late = ["zz", "yy"];
    let mut wrong = Vec::new();
    let home_text = shown(&home);
    let from = |command: &str, folder: &Path| {
        answer_with(
            &claude(command, folder),
            Some(folder),
            &[("HOME", &home_text)],
        )
    };
    let ask = |command: &str| from(command, &root);

    for name in late {
        let before = ask(&format!("git {name}"))?;
        if before.is_some() {
            wrong.push(format!("git {name} before the alias: {before:?}"));
        }
    }
    // From a folder below the top of the clone, and in a folder that becomes a clone later.
    let below = root.join("below");
    fs::create_dir_all(&below)?;
    let later = root.with_file_name("guard-alias-later");
    fs::create_dir_all(&later)?;

    for (name, folder) in [("ww", &below), ("vv", &later)] {
        let before = from(&format!("git {name}"), folder)?;
        if before.is_some() {
            wrong.push(format!("git {name} before the alias: {before:?}"));
        }
    }
    git(&root, &["config", "alias.ww", "push -f origin main"])?;
    git(&later, &["init", "-q"])?;
    git(&later, &["config", "alias.vv", "push -f origin main"])?;
    for (name, folder) in [("ww", &below), ("vv", &later)] {
        let after = from(&format!("git {name}"), folder)?;
        if !after.as_deref().is_some_and(|reason| reason.contains(BASE)) {
            wrong.push(format!("git {name} after the alias: {after:?}"));
        }
    }
    git(&root, &["config", "alias.zz", "push -f origin main"])?;
    fs::write(&included, "[alias]\n\tyy = push -f origin main\n")?;
    let into_included = ask(&format!("echo x > {} && git st", shown(&included)))?;
    if into_included.is_none() {
        wrong.push("a write to an included file beside an alias passed".to_owned());
    }
    for name in late {
        let after = ask(&format!("git {name}"))?;
        if !after.as_deref().is_some_and(|reason| reason.contains(BASE)) {
            wrong.push(format!("git {name} after the alias: {after:?}"));
        }
    }
    // A command of that name on the guard's PATH does not run where the command gives Git another PATH.
    let tools = root.with_file_name("guard-alias-tools");
    fs::create_dir_all(&tools)?;
    let tool = tools.join("git-p");
    fs::write(&tool, "#!/bin/sh\n")?;
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(&tool, mode)?;
    let path = format!("{}:{}", shown(&tools), std::env::var("PATH")?);
    for (command, expected) in [
        ("git p", None),
        ("PATH=/usr/bin:/bin git p", Some(BASE)),
        ("env -i git p", Some(BASE)),
        ("env -u PATH git p", Some(BASE)),
        ("GIT_EXEC_PATH=/tmp/none git p", Some(BASE)),
        ("export PATH=/usr/bin:/bin; git p", Some(BASE)),
    ] {
        let found = answer_with(
            &claude(command, &root),
            Some(&root),
            &[("HOME", &home_text), ("PATH", &path)],
        )?;
        if !found
            .as_deref()
            .is_some_and(|reason| expected.is_some_and(|part| reason.contains(part)))
            && (found.is_some() || expected.is_some())
        {
            wrong.push(format!("{command}: expected {expected:?}, found {found:?}"));
        }
    }
    for (command, expected) in rows {
        let home = shown(&home);
        let found = answer_with(&claude(command, &root), Some(&root), &[("HOME", &home)])?;
        let right = match (&found, expected) {
            (None, None) => true,
            (Some(reason), Some(part)) => reason.contains(part),
            _ => false,
        };
        if !right {
            wrong.push(format!("{command}: expected {expected:?}, found {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn a_push_that_cannot_rewrite_the_base_branch_passes() -> Tested {
    let rows = all(
        &[
            "git push",
            "git push origin main",
            "git push origin HEAD",
            "git push -u origin HEAD",
            "git push origin \"$branch\"",
            "git push \"$remote\" \"HEAD:$branch\"",
            "git push -u origin \"$(git branch --show-current)\"",
            "git push --force origin feature",
            "git push -f origin feature/main",
            "git push --force-with-lease origin claude/fix-main-1",
            "git push --force-with-lease -u origin feature 2>&1 | tail -5",
            "git push origin feature --force-with-lease",
            "git push origin +feature",
            "git push --force origin HEAD:feature",
            "git push --force origin main:feature",
            "git push --force-with-lease=main:abc origin feature",
            "git push --force-with-lease --force-if-includes origin feature",
            "git push --force --dry-run origin main",
            "git push -nf",
            "git push --follow-tags origin main",
            "git push --all origin",
            "git push --tags",
            "git push -f origin tag v1",
            "git push -f origin tag main",
            "git push origin :",
            "git push origin --delete feature",
            "git push origin :feature",
            "git push origin :refs/tags/v1",
            "git push origin v1.2.3",
            "git push -o force origin main",
            "git push --recurse-submodules on-demand origin main",
            "git fetch --force origin main",
            "git fetch -f origin +main:main",
            "git branch -f main origin/main",
            "git branch -D feature",
            "git checkout -f main",
            "git clean -fd",
            "git worktree remove --force ../main",
            "git tag -f v1",
            "git stash push -m force",
            "git subtree push --prefix docs origin main",
            "rm -f main && git push origin feature",
            "docker push --force main",
            "npm publish --force",
            "gh pr create --title 'Stop git push --force' --body 'git push --force origin main'",
            "for b in a b; do git push origin \"$b\" --force-with-lease=\"$b\" --dry-run; done",
        ],
        None,
    );
    judge("force-near", &rows)
}

#[test]
fn a_direct_merge_is_refused() -> Tested {
    let rows = all(
        &[
            "gh pr merge",
            "gh pr merge 5",
            "gh pr merge 5 --squash --delete-branch",
            "gh pr merge --auto --squash 5",
            "gh pr merge 5 --admin",
            "gh pr merge \"$n\" --rebase --match-head-commit \"$sha\"",
            "gh pr merge 5 --body --disable-auto",
            "gh pr merge https://github.com/a/b/pull/5 -m",
            "gh pr -R a/b merge 5",
            "gh -R a/b pr merge 5",
            "gh pr --repo=a/b merge 5",
            "GH_TOKEN=\"$TOKEN\" gh pr merge 5 --squash",
            "gh pr checks 5 --watch && gh pr merge 5 --squash",
            "gh pr view 5 && (sleep 10; gh pr merge 5)",
            "for n in 1 2 3; do gh pr merge \"$n\" --squash; done",
            "gh pr list --json number -q '.[].number' | xargs -I{} gh pr merge {} --squash",
            "gh pr merge 5 <<< y",
            "gh api graphql -f query='mutation { mergePullRequest,(input: {}) { clientMutationId } }'",
            "gh pr merge 5 --body \"$(cat <<'EOF'\nDone\nEOF\n)\"",
            "/opt/homebrew/bin/gh pr merge 5",
            "\"gh\" 'pr' \"merge\" 5",
            "bash -c 'gh pr merge 5'",
            "bash <<'EOF'\ngh pr merge 5\nEOF",
            "glab mr merge 42",
            "glab mr accept 42 --squash",
            "glab mr -R a/b merge 42",
            "glab mr create --fill --auto-merge",
            "glab mr update 42 --auto-merge=true",
            "glab mr note 42 --message \"/merge\"",
            "glab mr note 42 -m $'Looks good\\n/merge when pipeline succeeds'",
            "glab mr create --title x --description '/merge'",
            "glab api -X POST projects/1/merge_requests/5/notes -f body=/merge",
            "glab api projects/1/merge_requests/5/discussions --input - <<'EOF'\n{\"body\": \"/merge\"}\nEOF",
            "git push -o merge_request.create -o merge_request.merge_when_pipeline_succeeds origin feature",
            "git push --push-option=merge_request.auto_merge origin feature",
            "git -c push.pushOption=merge_request.auto_merge push origin feature",
            "git config push.pushOption merge_request.auto_merge",
            "git config --global --add push.pushoption merge_request.merge_when_pipeline_succeeds",
            "GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=push.pushOption GIT_CONFIG_VALUE_0=merge_request.auto_merge git push",
            "git push -omerge_request.create -omerge_request.merge_when_pipeline_succeeds",
            "git push -o 'merge_request.description=Done\\n/merge' origin feature",
            "gh api -X PUT repos/a/b/pulls/5/merge",
            "gh api --method PUT /repos/a/b/pulls/5/merge -f merge_method=squash",
            "gh api --method=put repos/a/b/pulls/5/merge",
            "gh api -XPUT repos/a/b/pulls/5/merge",
            "gh api repos/a/b/pulls/5/merge -X PUT --silent",
            "gh api repos/a/b/pulls/5/merge -f merge_method=squash",
            "gh api repos/a/b/pulls/5/merge --input body.json",
            "gh api -X PUT \"repos/$REPO/pulls/$N/merge\"",
            "gh api -X PUT \"$BASE/pulls/$N/merge\"",
            "gh api -X \"$METHOD\" repos/a/b/pulls/5/merge",
            "gh api -X PUT repos/{owner}/{repo}/pulls/5/merge",
            "gh api -X PUT https://api.github.com/repos/a/b/pulls/5/merge",
            "gh api -X PUT 'repos/a/b/pulls/5/merge?x=1'",
            "gh api -X PUT repos/a/b/pulls/5/%6Derge",
            "gh api -X PUT repos/git/git/pulls/5/merge",
            "gh api -X POST repos/a/b/merges -f base=main -f head=feature",
            "gh api repos/a/b/merges -f base=main -f head=feature",
            "gh api -X POST repos/a/b/merge-queue/entries",
            "glab api -X PUT projects/1/merge_requests/5/merge",
            "gh api graphql -f query='mutation { mergePullRequest(input: {pullRequestId: \"x\"}) { clientMutationId } }'",
            "gh api graphql -fquery='mutation($id: ID!) { enablePullRequestAutoMerge(input: {pullRequestId: $id}) { clientMutationId } }' -f id=\"$ID\"",
            "gh api graphql -f id=\"$ID\" -f query='\n  mutation($id: ID!) {\n    enqueuePullRequest(input: {pullRequestId: $id}) { clientMutationId }\n  }'",
            "gh api graphql -f query=\"mutation { mergePullRequest(input: {pullRequestId: \\\"$ID\\\"}) { clientMutationId } }\"",
            "gh api graphql -f query=\"$(cat <<'EOF'\nmutation { mergePullRequest(input: {}) { clientMutationId } }\nEOF\n)\"",
            "gh api graphql --input - <<'EOF'\n{\"query\": \"mutation { mergePullRequest(input: {}) { clientMutationId } }\"}\nEOF",
            "gh api graphql -F query=@- <<'EOF'\nmutation { m: mergePullRequest (input: {}) { clientMutationId } }\nEOF",
            "gh api graphql -f query='mutation { mergeBranch(input: {}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { a(b: \"x\") { id } mergePullRequest(input: {}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { a(b: \"\"\"x \" y\"\"\") { id } mergePullRequest(input: {}) { id } }'",
            "gh api graphql -f query='mutation { a(b: \"x\\\" y\") { id } mergePullRequest(input: {}) { id } }'",
            "gh api graphql -f query='query A { b }#\nmutation { mergePullRequest(input: {}) { id } }'",
            "gh api graphql -f query='mutation { a: b#x\nmergePullRequest(input: {}) { id } }'",
            "gh api graphql -f query='mutation { # say \"\n mergePullRequest(input: {}) { id } }'",
            "gh api graphql -f query=\"$(cat <<'EOF'\nmutation { a(b: \"x\") { id } mergePullRequest(input: {}) { id } }\nEOF\n)\"",
            "gh api graphql --input - <<'EOF'\n{\"query\": \"mutation { a(b: \\\"x\\\") { id } mergePullRequest(input: {}) { id } }\"}\nEOF",
            "gh api graphql --input - <<EOF\n{\"query\": \"mutation { a(b: \\\"x\\\") { id } mergePullRequest(input: {}) { id } }\", \"variables\": $VARS}\nEOF",
            "glab api graphql -f query='mutation { mergeRequestAccept(input: {}) { errors } }'",
        ],
        Some(MERGE),
    );
    judge("merge", &rows)
}

#[test]
fn a_read_or_a_text_about_a_merge_passes() -> Tested {
    let rows = all(
        &[
            "rg -n 'gh pr merge' .",
            "grep -rn \"gh pr merge\" src docs | head -20",
            "git grep -n 'gh pr merge'",
            "git log --grep='gh pr merge' --oneline",
            "echo 'gh pr merge 5' > merge.sh",
            "printf 'gh pr merge %s\\n' 5 >> merge.sh",
            "cat > merge.sh <<'EOF'\n#!/bin/bash\ngh pr merge \"$1\" --squash\nEOF\nchmod +x merge.sh",
            "cat <<EOF > merge.sh\ngh pr merge 5\nEOF",
            "tee merge.sh <<'EOF' >/dev/null\ngh pr merge 5\nEOF",
            "python3 - <<'EOF'\nfrom pathlib import Path\nPath('merge.sh').write_text('gh pr merge 5')\nEOF",
            "python3 -c \"import subprocess; print('gh pr merge')\"",
            "sed -n '/gh pr merge/p' README.md",
            "awk '/gh pr merge/ {print $1}' README.md",
            "gh issue create --title 'gh pr merge is refused' --body-file notes.md",
            "gh pr comment 5 --body 'Do not run gh pr merge'",
            "gh pr create --title x --body \"$(cat <<'EOF'\n## Merge\n\nRun `gh pr merge` later (it's fine).\nEOF\n)\"",
            "git commit -m 'Refuse gh pr merge'",
            "gh search code 'gh pr merge'",
            "gh pr view \"$n\"",
            "gh pr view 5 --json mergeable,mergeStateStatus",
            "gh pr checks 5",
            "gh pr list --search merge",
            "gh pr ready 5",
            "gh pr close 5",
            "gh pr merge 5 --disable-auto",
            "gh pr merge --help",
            "gh pr edit 5 --add-label merge",
            "gh run list --workflow merge",
            "gh workflow run merge.yml",
            "gh api repos/a/b/pulls/5/merge",
            "gh api -X GET repos/a/b/pulls/5/merge -f x=1",
            "gh api repos/a/b/pulls/5",
            "gh api \"repos/$REPO/pulls/$N\" --jq .merged",
            "gh api \"$URL\"",
            "gh api -X PATCH repos/a/b/pulls/5 -f title=merge",
            "gh api -X POST repos/a/b/issues/5/comments -f body='gh pr merge'",
            "gh api -X POST repos/a/b/issues/5/labels -f 'labels[]=merge'",
            "gh api -X PUT repos/a/b/contents/docs/pulls/5/merge -f message=x",
            "gh api -X PUT repos/a/b/contents/merges -f message=x",
            "gh api -X DELETE repos/a/b/git/refs/heads/merges",
            "gh api -X PATCH repos/a/b/git/refs/heads/merge -f sha=x",
            "gh api graphql -f query='query { repository(owner: \"a\", name: \"b\") { mergeQueue { id } } }'",
            "gh api graphql -f query='{ search(query: \"mergePullRequest(input)\", type: ISSUE) { issueCount } }'",
            "gh api graphql -f query='{ __type(name: \"mergePullRequest\") { name } }'",
            "gh api graphql -f query='mutation { addComment(input: {body: \"mergePullRequest\"}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { disablePullRequestAutoMerge(input: {}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { addPullRequestReviewThreadReply(input:{body:\"mergePullRequest (x)\"}) {id} }'",
            "gh api graphql -f query=\"mutation { addComment(input: {body: \\\"mergePullRequest (x)\\\"}) { id } }\"",
            "gh api graphql -f query='mutation { addComment(input: {body: \"\"\"a \"mergePullRequest (x)\" \"\"\"}) { id } }'",
            "gh api graphql -f query='mutation { a(b: \"\"\"x \\\"\"\" mergePullRequest (y) \"\"\") { id } }'",
            "gh api graphql -f query='mutation { addComment(input: {body: \"a \\\" mergePullRequest (x)\"}) { id } }'",
            "gh api graphql -f query=\"$(cat <<'EOF'\nmutation { addComment(input: {body: \"mergePullRequest (x)\"}) { id } }\nEOF\n)\"",
            "gh api graphql --input - <<'EOF'\n{\"query\": \"mutation { addComment(input: {body: \\\"mergePullRequest (x)\\\"}) { id } }\"}\nEOF",
            "gh api graphql -F query=@- <<'EOF'\nmutation { addComment(input: {body: \"updateRepositoryRuleset (x)\"}) { id } }\nEOF",
            "glab mr view 42",
            "glab mr create --fill",
            "glab mr create --fill --auto-merge=false",
            "glab mr create --title 'Merge the lists' --description 'Run /merge later'",
            "glab mr note 42 --message 'Merge it when you like'",
            "glab api -X POST projects/1/merge_requests/5/notes -f body='see docs/merge'",
            "git push -o merge_request.create -o merge_request.target=develop -o 'merge_request.title=Merge the lists' origin feature",
            "git push -o ci.skip origin feature",
            "glab api projects/1/merge_requests/5",
            "glab api -X PUT projects/1/merge_requests/5 -f title=x",
            "glab api -X POST projects/1/repository/files/merges -f branch=x",
            "git merge feature",
            "command -v gh && echo pr merge",
            "which gh",
            "npm run pr merge",
            "hub pr merge",
            "./gh.sh pr merge 5",
            "alias m='gh pr merge'",
        ],
        None,
    );
    judge("merge-near", &rows)
}

#[test]
fn a_change_of_a_whole_repository_or_of_a_held_run_is_refused() -> Tested {
    let mut rows = all(
        &[
            "gh repo delete a/b --yes",
            "gh repo archive a/b --yes",
            "gh repo rename new --yes",
            "gh -R a/b repo delete --yes",
            "gh repo edit a/b --visibility public --accept-visibility-change-consequences",
            "gh repo edit a/b --visibility=public",
            "gh repo edit a/b --description x --visibility private",
            "gh repo edit $ARGS",
            "gh repo edit a/b \"$X\"",
            "gh repo edit a/b --description x \"$X\"",
            "gh api -X POST repos/a/b -H 'X-HTTP-Method-Override: DELETE'",
            "gh api repos/a/b -H 'x-http-method-override:DELETE'",
            "gh api -X POST repos/a/b",
            "gh api -X DELETE repos/a/deployments",
            "gh api -X PATCH repos/a/deployments -f visibility=public",
            "gh api repos/a/b -H \"$X: DELETE\"",
            "gh api -X DELETE repos/a/b -H 'X-HTTP-Method-Override: GET'",
            "gh api -X GET repos/a/b -H 'X-HTTP-Method-Override: GET' -H 'X-HTTP-Method-Override: DELETE'",
            "gh api graphql -f query='mutation { createRepository(input: {name: \"x\", visibility: PRIVATE}) { id } archiveRepository(input: {repositoryId: \"x\"}) { id } }'",
            "gh api -X PUT repos/a/b",
            "glab repo delete a/b",
            "glab repo transfer a/b --target-namespace c",
            "glab repo update a/b --archive",
            "for r in a b; do gh repo delete x/$r --yes; done",
            "gh api -X DELETE repos/a/b",
            "gh api -X DELETE /repos/a/b",
            "gh api -X DELETE \"repos/$REPO\"",
            "gh api -X DELETE \"repos/a/$REPO\"",
            "gh api -X DELETE repos/{owner}/{repo}",
            "gh api -X DELETE repositories/7",
            "gh api -X \"$METHOD\" repos/a/b",
            "gh api -X DELETE https://api.github.com/repos/a/b",
            "gh api --method delete repos/a/b/issues/..",
            "gh api -X PATCH repos/a/b -F private=false",
            "gh api -X PATCH repos/a/b -f visibility=public",
            "gh api -X PATCH repos/a/b -F archived=true",
            "gh api -X PATCH repos/a/b --input body.json",
            "gh api -X PATCH repos/a/b --input - <<'EOF'\n{\"description\": \"x\", \"private\": false}\nEOF",
            "gh api -X PATCH repos/a/b -f \"$FIELD=x\"",
            "glab api -X DELETE projects/7",
            "glab api -X DELETE projects/a%2Fb",
            "glab api -X PUT projects/7 -f visibility=public",
            "glab api -X PUT 'projects/7?visibility=public'",
            "gh api graphql -f query='mutation { archiveRepository(input: {repositoryId: \"x\"}) { clientMutationId } }'",
        ],
        Some("a whole repository"),
    );
    rows.extend(all(
        &[
            "gh api -X POST repos/a/b/actions/runs/9/approve",
            "gh api --method POST \"repos/$REPO/actions/runs/$RUN/approve\"",
            "gh api -X POST repos/a/b/actions/runs/9/pending_deployments -f state=approved",
            "gh api repos/a/b/actions/runs/9/pending_deployments --input body.json",
            "gh api -X POST repos/a/b/actions/runs/9/deployment_protection_rule -f state=approved",
            "gh api graphql -f query='mutation { approveDeployments(input: {}) { clientMutationId } }'",
            "glab api -X POST projects/7/deployments/3/approval -f status=approved",
            "glab api -X POST projects/7/jobs/5/play",
            "glab ci play 5",
            "glab ci trigger deploy -R a/b",
            "glab -R a/b pipeline trigger 5",
            "glab job play 5",
            "glab api graphql -f query='mutation { jobPlay(input: {id: \"x\"}) { errors } }'",
        ],
        Some("waits for a person"),
    ));
    rows.extend(all(
        &[
            "gh api -X POST repos/a/b/transfer -f new_owner=c",
            "gh api -X DELETE repos/a/b/environments/deployments",
            "gh api -X POST repos/a/b/environments/live/variables -f name=x -f value=y",
            "gh api -X PUT repos/a/b/collaborators/c -H 'X-HTTP-Method-Override: GET'",
            "gh api -X PUT repos/a/b/pulls/5/reviews/3/dismissals -f message=x",
            "gh api -X POST repos/a/b/environments/production/variables -f name=x -f value=y",
            "gh api -X PATCH repos/a/b/check-suites/preferences --input body.json",
            "gh api graphql -f query='mutation { updateEnvironment(input: {environmentId: \"x\", reviewers: []}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { createDeployment(input: {}) { clientMutationId } }'",
            "glab api -X DELETE projects/7/merge_requests/5/approval_rules/3",
            "glab api -X POST projects/7/merge_requests/5/approvals -f approvals_required=0",
            "glab api graphql -f query='mutation { environmentStop(input: {id: \"x\"}) { errors } }'",
            "gh api -X DELETE repos/a/b/environments/site-test",
            "gh api -X PUT repos/a/b/environments/site-test",
            "gh api -X DELETE repos/a/b/actions/secrets/KEY",
            "gh api -X PUT repos/a/b/actions/secrets/KEY -f encrypted_value=x",
            "gh api -X DELETE repos/a/b/releases/5",
            "gh api -X PUT repos/a/b/collaborators/c",
            "gh api -X POST repos/a/b/keys -f key=x",
            "gh api -X POST repos/a/b/hooks -f name=web",
            "gh api -X DELETE \"repos/a/b/$WHAT\"",
            "gh api -X DELETE orgs/a",
            "gh api -X DELETE user/packages/npm/x",
            "gh api -X DELETE repos/a/b/issues",
            "glab api -X POST projects/7/archive",
            "glab api -X PUT projects/7/transfer -f namespace=c",
            "glab api -X DELETE projects/7/jobs/5/artifacts",
            "glab api -X POST projects/7/variables -f key=KEY -f value=x",
            "glab api -X DELETE groups/7/projects/3",
        ],
        Some("not one of the plain writes"),
    ));
    rows.extend(all(
        &[
            "gh repo create a --public --source=. --push",
            "gh repo create a --public=\"$P\"",
            "gh repo create a $VIS",
            "gh repo create a --public -h https://example.com",
            "gh repo new a --public -hhttps://example.com",
            "gh api user/repos -f name=x -F private=false",
            "gh api user/repos -f name=x",
            "gh api -X POST orgs/a/repos -f name=x -f visibility=public",
            "gh api user/repos --input body.json",
            "gh api repos/a/b/generate -f name=x",
            "gh api \"repos/$REPO/generate\" -f name=x -F private=false",
            "gh api graphql -f query='mutation { cloneTemplateRepository(input: {name: \"x\", visibility: PUBLIC}) { clientMutationId } }'",
            "gh api graphql -f query='mutation($v: RepositoryVisibility!) { createRepository(input: {name: \"x\", visibility: $v}) { clientMutationId } }' -f v=PUBLIC",
            "glab repo create a --public",
            "glab api projects -f name=x -f visibility=public",
        ],
        Some("everyone can read"),
    ));
    rows.extend(all(
        &[
            "gh alias set zap 'api -X DELETE repos/a/b'",
            "gh alias import aliases.yml",
            "glab alias set zap 'repo delete'",
        ],
        Some("can hide a command"),
    ));
    rows.extend(all(
        &["gh repo \"$DO\" a/b --yes", "gh repo \"$x\""],
        Some("the gh subcommand"),
    ));
    rows.push(("gh api -X DELETE repos/$O/$R", Some("a whole repository")));
    rows.push((
        "gh api -X POST repos/a/b/branches/main/rename -f new_name=x",
        Some("deletes the base branch"),
    ));
    rows.push((
        "gh api -X DELETE repos/a/b/git/refs/heads/main -H 'X-HTTP-Method-Override: GET'",
        Some("deletes the base branch"),
    ));
    rows.push((
        "gh api -X PUT repos/a/b/pulls/5/merge -H 'X-HTTP-Method-Override: GET'",
        Some(MERGE),
    ));
    rows.push((
        "gh api graphql -f query='mutation { branchRuleDelete(input: {}) { errors } }'",
        Some("changes the branch rules of the host"),
    ));
    for command in [
        "gh api repos/a/b/deployments -f ref=feature -f environment=production",
        "gh api repos/a/b/deployments -f ref=feature",
        "gh api \"repos/$REPO/deployments\" -f ref=feature",
        "gh api repos/a/b/deployments -f ref=feature -F transient_environment=false",
        "gh api repos/a/b/deployments -f ref=feature -F production_environment=false",
        "gh api repos/a/b/deployments -f ref=feature -f environment=",
        "gh api repos/a/b/deployments -f ref=feature -f description='test environment'",
        "gh api repos/a/b/deployments -f ref=feature/environment-fix",
        "gh api repos/a/b/deployments -f ref=feature -f environment=$X",
        "gh api repos/a/b/deployments -f ref=feature -f environment=demo -F production_environment=true",
        "gh api repos/a/b/deployments --input none.json",
        "gh api repos/a/b/deployments --input - <<'EOF'\n{\"ref\": \"feature\"}\nEOF",
        "gh api repos/a/b/deployments -f environment=production",
        "gh api repos/a/b/deployments -f ref=feature -f environment=live",
        "gh api repos/a/b/deployments -f ref=feature -F environment=@env.txt",
        "gh workflow run ci.yml --ref feature -f environment=prd",
        "gh workflow run ci.yml --ref feature -F environment=@env.txt",
    ] {
        rows.push((command, Some("a deploy of work that is not merged")));
    }
    rows.push((
        "gh api -X DELETE repos/$O/$R/environments/$E",
        Some("not one of the plain writes"),
    ));
    judge("whole-repository", &rows)
}

#[test]
fn a_request_in_a_file_is_read_before_it_is_sent() -> Tested {
    let cwd = project("guard-sent-files")?;
    let merge = "mutation { mergePullRequest(input: {pullRequestId: \"x\"}) { clientMutationId } }";
    fs::write(
        cwd.join("merge.json"),
        json!({ "query": merge }).to_string(),
    )?;
    fs::write(cwd.join("merge.graphql"), merge)?;
    fs::write(cwd.join("read.graphql"), "query { viewer { login } }")?;
    fs::write(
        cwd.join("read.json"),
        r#"{"query": "{ viewer { login } }"}"#,
    )?;
    fs::write(cwd.join("approve.json"), r#"{"event": "APPROVE"}"#)?;
    fs::write(
        cwd.join("comment.json"),
        r#"{"event": "COMMENT", "body": "x"}"#,
    )?;
    fs::write(cwd.join("public.json"), r#"{"private": false}"#)?;
    fs::write(cwd.join("text.json"), r#"{"description": "x"}"#)?;
    let made = Command::new("mkfifo").arg(cwd.join("pipe")).status()?;
    assert!(made.success());
    let unread = Some("cannot read what");
    let (merge, hidden) = (Some(MERGE), Some(HIDDEN));
    let rows = [
        ("gh api graphql --input pipe", unread),
        ("gh api graphql -F query=@pipe", unread),
        ("gh api graphql --input - < pipe", unread),
        ("gh api graphql --input /dev/zero", unread),
        ("gh api graphql --input /proc/kmsg", unread),
        ("gh api graphql -F query=@/dev/stdin < merge.graphql", merge),
        ("gh api graphql -f query=\"`cat merge.graphql`\"", merge),
        ("gh api graphql --input merge.json", Some(MERGE)),
        ("gh api graphql --input=merge.json", Some(MERGE)),
        ("gh api graphql --input \"$PWD/merge.json\"", Some(MERGE)),
        ("gh api graphql -F query=@merge.graphql", Some(MERGE)),
        ("gh api graphql -f query=\"$(cat merge.graphql)\"", merge),
        ("gh api graphql -f query=\"$(<merge.graphql)\"", Some(MERGE)),
        ("gh api graphql -F query=@- < merge.graphql", Some(MERGE)),
        ("cat merge.json | gh api graphql --input -", Some(MERGE)),
        (
            "gh api repos/a/b/pulls/5/reviews --input - < approve.json",
            Some("approves in the name"),
        ),
        ("gh api graphql --input - < none.json", unread),
        ("cat \"$F\" | gh api graphql --input -", unread),
        ("cat read.json | gh api graphql --input -", None),
        (
            "gh api repos/a/b/pulls/5/reviews --input - < comment.json",
            None,
        ),
        (
            "jq -n '{event: \"COMMENT\"}' | gh api repos/a/b/pulls/5/reviews --input -",
            None,
        ),
        ("gh api repos/a/b/pulls/5/reviews -F event=@ev", hidden),
        (
            "gh api repos/a/b/pulls/5/reviews/7/events -f event=\"$E\"",
            hidden,
        ),
        ("gh api graphql --input none.json", unread),
        ("gh api graphql --input \"$F\"", unread),
        ("gh api graphql -F query=@none.graphql", unread),
        ("cp a read.json; gh api graphql --input read.json", None),
        (
            "echo x > read.json; gh api graphql --input read.json",
            unread,
        ),
        (
            "gh api repos/a/b/pulls/5/reviews --input approve.json",
            Some("approves in the name"),
        ),
        ("gh api repos/a/b/pulls/5/reviews --input none.json", unread),
        ("gh api repos/a/b/pulls/5/reviews -f event=\"$E\"", hidden),
        (
            "gh api -X PATCH repos/a/b --input public.json",
            Some("a whole repository"),
        ),
        ("gh api -X PATCH repos/a/b --input text.json", None),
        ("gh api graphql --input read.json", None),
        ("gh api graphql -F query=@read.graphql -F id=@none", None),
        ("gh api graphql -f query=\"$(cat read.graphql)\"", None),
        ("gh api graphql -f query=\"$Q\"", None),
        (
            "gh api repos/a/b/pulls/5/reviews --input comment.json",
            None,
        ),
        ("gh api -X POST repos/a/b/issues --input none.json", None),
    ];
    let mut wrong = Vec::new();
    for (command, expected) in rows {
        let found = answer(&claude(command, &cwd), Some(cwd.as_path()))?;
        let is_right = match (&found, expected) {
            (None, None) => true,
            (Some(reason), Some(part)) => reason.contains(part),
            _ => false,
        };
        if !is_right {
            wrong.push(format!(
                "{command}\n  expected {expected:?}\n  found {found:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn a_deletion_on_the_host_and_a_watch_in_the_foreground_are_refused() -> Tested {
    let mut rows = all(
        &[
            "gh secret delete KEY",
            "gh secret remove KEY -R a/b",
            "gh variable delete KEY",
            "gh release delete v1 --yes",
            "glab variable delete KEY",
            "glab variable remove KEY",
            "glab release delete v1",
        ],
        Some("for good"),
    );
    rows.push(("glab variable set KEY x", Some("changes what runs outside")));
    rows.extend(all(
        &[
            "git push origin --delete develop",
            "gh api -X DELETE repos/a/b/git/refs/heads/develop",
            "gh api -X DELETE repos/a/b/git/refs/heads/staging",
        ],
        Some("deletes the shared branch"),
    ));
    rows.extend(all(
        &[
            "gh pr checks 5 --watch",
            "gh pr checks --watch 5 -R a/b --interval 10",
            "gh pr checks 5 --watch=true",
            "gh run watch 9 --exit-status",
            "gh -R a/b run watch 9",
            "glab ci status --live",
            "timeout 600 gh run watch 9",
            "sleep 5 && gh pr checks 5 --watch",
        ],
        Some("can hold your turn"),
    ));
    rows.extend(all(
        &[
            "gh pr checks 5",
            "gh run view 9",
            "gh run watch --help",
            "timeout 20 gh run watch 9",
            "(gh run watch 9) > /tmp/log 2>&1 &",
            "glab ci status",
            "gh pr checks 5 --watch=false",
            "gh api repos/a/b/deployments -f ref=x -f environment=live-preview",
            "gh secret list",
            "gh variable set KEY --body x",
            "gh release view v1",
            "gh release create v1 --draft",
            "git push origin --delete fix/list",
            "gh api -X DELETE repos/a/b/git/refs/heads/fix/list",
            "gh api -X PATCH repos/a/b/git/refs/heads/fix/list -f sha=x -F force=true",
        ],
        None,
    ));
    judge("host-deletions", &rows)
}

#[test]
fn a_plain_write_to_the_host_passes() -> Tested {
    let rows = all(
        &[
            "gh repo view a/b --json visibility",
            "gh repo clone a/b",
            "gh repo create a/b --private",
            "gh repo fork a/b",
            "gh repo delete --help",
            "gh repo delete -h",
            "glab repo members list",
            "gh repo create \"$NAME\" --private --source \"$DIR\" --push",
            "gh api -X PATCH repos/a/b/environments/test/variables/x -f value=y",
            "gh api -X POST orgs/a/projectsV2/5/items -f type=Issue",
            "gh api repos/a/b/deployments -f ref=feature -f environment=staging",
            "gh api repos/a/b/deployments -f ref=main",
            "gh api repos/a/b/deployments --input - <<'EOF'\n{\"ref\": \"feature\", \"environment\": \"preview\"}\nEOF",
            "gh api repos/a/deployments/issues -f title=x",
            "gh api -X POST orgs/a/projectsV2/5/drafts -f title=x",
            "gh repo create a --private -h https://example.com",
            "gh api repos/a/b -H \"$NAME: x\"",
            "glab api -X POST projects/7/merge_requests/5/unapprove",
            "glab api -X PUT suggestions/5/apply",
            "gh api -X DELETE repos/a/b/pulls/5/requested_reviewers -f 'reviewers[]=c'",
            "gh api -X DELETE repos/a/b/pulls/comments/7",
            "gh api -X POST repos/a/b/pulls/5/reviews/3/events -f event=COMMENT",
            "glab api -X POST groups/7/epics/3/notes -f body=x",
            "glab api -X PUT projects/7/merge_requests/5/rebase",
            "glab api -X PUT projects/7/merge_requests/5/discussions/9 -F resolved=true",
            "glab api https://gitlab.com/api/graphql -f query='{ currentUser { id } }'",
            "gh repo edit a/b --description 'gh repo delete' -h https://example.com --add-topic x",
            "gh repo edit a/b --delete-branch-on-merge --enable-auto-merge=false",
            "gh repo deploy-key list",
            "gh project item-add 1 --owner a --url u",
            "glab repo archive a/b",
            "glab repo view a/b",
            "gh api repos/a/b",
            "gh api -X GET repos/a/b -f x=1",
            "gh api repos/a/b/actions/runs/9/pending_deployments",
            "gh api repos/a/b/environments/site-test",
            "gh api -X PATCH repos/a/b -f description=\"$TEXT\" -F delete_branch_on_merge=true",
            "gh api -X PATCH repos/a/b --input - <<'EOF'\n{\"description\": \"private\"}\nEOF",
            "gh api -X POST repos/a/b/issues -f title=x --input body.json",
            "gh api -X POST repos/a/b/issues/5/comments -F body=@reply.md",
            "gh api -X POST \"repos/$REPO/issues/$N/comments\" -f body=x",
            "gh api -X POST \"$BASE/issues/$N/comments\" -f body=x",
            "gh api -X DELETE repos/a/b/issues/5/labels/x",
            "gh api -X DELETE repos/a/b/issues/comments/7",
            "gh api -X PATCH repos/a/b/issues/comments/7 -f body=x",
            "gh api repos/a/b/pulls -f title=x -f head=y -f base=main -F body=@reply.md",
            "gh api -X POST repos/a/b/pulls/5/comments/7/replies -f body=x",
            "gh api -X POST repos/a/b/pulls/5/reviews -f event=COMMENT -f body=x",
            "gh api -X POST repos/a/b/pulls/5/requested_reviewers -f 'reviewers[]=c'",
            "gh api -X PUT repos/a/b/pulls/5/update-branch",
            "gh api -X POST repos/a/b/pulls/5/ccr/ready_for_review",
            "gh api -X POST repos/a/b/actions/runs/9/rerun-failed-jobs",
            "gh api -X POST repos/a/b/actions/runs/9/cancel",
            "gh api -X POST repos/a/b/actions/jobs/9/rerun",
            "gh api -X POST repos/a/b/actions/workflows/ci.yml/dispatches -f ref=main",
            "gh api -X POST repos/a/b/dispatches -f event_type=x",
            "gh api -X DELETE repos/a/b/actions/caches/7",
            "gh api -X POST repos/a/b/git/refs -f ref=refs/heads/x -f sha=y",
            "gh api -X POST repos/a/b/git/trees --input tree.json",
            "gh api -X DELETE repos/a/b/git/refs/heads/fix/list",
            "gh api -X POST repos/a/b/releases -f tag_name=v1",
            "gh api -X PATCH repos/a/b/releases/5 -F draft=false",
            "gh api -X POST repos/a/b/labels -f name=x",
            "gh api --method POST repos/a/b/stacks/3/unstack",
            "gh api -X PUT repos/a/b/topics -f 'names[]=x'",
            "gh api user/repos -f name=x -F private=true",
            "gh api -X POST orgs/a/repos -f name=x -f visibility=private",
            "glab api projects -f name=x",
            "gh api repos/a/b/generate -f name=x -F private=true",
            "gh api graphql -f query='mutation { createRepository(input: {name: \"x\", visibility: PRIVATE}) { clientMutationId } }'",
            "gh repo unarchive a/b --yes",
            "gh api -X PATCH repos/a/b -F archived=false",
            "glab repo create a --private",
            "gh repo edit \"$REPO\" --description x",
            "gh repo edit $REPO --add-topic x",
            "gh alias list",
            "gh api repos/a/b -H 'Accept: application/vnd.github+json'",
            "gh api -X DELETE repos/a/b/actions/runs/9",
            "gh api -X DELETE repos/a/b/actions/runs/9/logs",
            "gh api -X DELETE repos/a/b/actions/artifacts/9",
            "gh api -X POST repos/a/b/environments/test/variables -f name=x -f value=y",
            "gh api -X POST repos/a/b/import/issues --input body.json",
            "glab api -X POST projects/7/ci/lint -f content=x",
            "glab api -X POST projects/7/pipeline_schedules/3/play",
            "glab schedule run 3",
            "glab ci run -b main",
            "glab ci status",
            "glab ci retry 5",
            "glab job artifact main build",
            "gh api -X PATCH notifications/threads/5",
            "gh api -X POST https://api.github.com/repos/a/b/issues -f title=x",
            "gh api -X POST https://git.example.com/api/v3/repos/a/b/issues -f title=x",
            "gh api graphql -f query='mutation { resolveReviewThread(input: {threadId: \"x\"}) { thread { id } } }'",
            "glab api -X POST projects/7/issues -f title=x",
            "glab api -X POST projects/a%2Fb/merge_requests/5/notes -f body=x",
            "glab api -X POST projects/7/pipelines/5/retry",
            "glab api -X POST projects/7/jobs/5/retry",
            "glab api -X POST projects/7/pipeline -f ref=main",
            "glab api -X PUT projects/7 -F remove_source_branch_after_merge=true",
        ],
        None,
    );
    judge("plain-write", &rows)
}

#[test]
fn a_change_of_the_host_rules_is_refused_and_a_read_passes() -> Tested {
    let mut rows = all(
        &[
            "gh api -X POST repos/a/b/rulesets --input rules.json",
            "gh api repos/a/b/rulesets --input rules.json",
            "gh api -X PUT repos/a/b/rulesets/7 --input - <<'EOF'\n{\"enforcement\": \"disabled\"}\nEOF",
            "gh api -X DELETE repos/a/b/rulesets/7",
            "gh api -X DELETE \"repos/$REPO/rulesets/$ID\"",
            "gh api -X POST orgs/a/rulesets --input rules.json",
            "gh api -X PUT repos/a/b/branches/main/protection --input protection.json",
            "gh api -X DELETE repos/a/b/branches/main/protection",
            "gh api -X DELETE \"repos/a/b/branches/$B/protection/required_status_checks\"",
            "gh api --method PATCH repos/a/b/branches/main/protection/required_pull_request_reviews -F required_approving_review_count=0",
            "glab api -X DELETE projects/1/protected_branches/main",
            "gh api graphql -f query='mutation { updateRepositoryRuleset(input: {}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { createRepositoryRuleset(input: {}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { deleteRepositoryRuleset(input: {}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { createBranchProtectionRule(input: {}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { updateBranchProtectionRule(input: {}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { deleteBranchProtectionRule(input: {}) { clientMutationId } }'",
        ],
        Some(RULES),
    );
    rows.extend(all(
        &[
            "gh api -X POST repos/a/b/statuses/abc123 -f state=success -f context=ci",
            "gh api \"repos/a/b/statuses/$SHA\" -f state=success",
            "gh api -X POST repos/a/b/check-runs -f name=ci -f conclusion=success",
            "gh api -X PATCH repos/a/b/check-runs/7 -f conclusion=success",
            "glab api -X POST projects/1/statuses/abc123 -f state=success",
        ],
        Some("the result of a check on the host by hand"),
    ));
    rows.extend(all(
        &[
            "gh workflow disable ci.yml",
            "gh workflow -R a/b disable ci.yml",
            "gh api -X PUT repos/a/b/actions/workflows/1/disable",
            "gh api -X PUT repos/a/b/actions/permissions -F enabled=false",
            "gh api -X PUT repos/a/b/actions/permissions/selected-actions -F github_owned_allowed=false",
            "gh api -X PUT repos/a/b/actions/permissions -F enabled=true -F enabled=false",
            "gh api -X PUT repos/a/b/actions/permissions -F enabled=true -f allowed_actions=local_only",
            "gh api -X PUT repos/a/b/actions/permissions -F enabled=true -F enabled=$on",
            "gh api -X PUT repos/a/b/actions/permissions -F enabled=true --input body.json",
            "gh api -X PUT 'repos/a/b/actions/permissions?enabled=false' -F enabled=true",
            "gh api -X PUT repos/a/b/actions/permissions -f allowed_actions=all",
            "gh api -X DELETE repos/a/b/actions/permissions -F enabled=true",
            "glab api -X PUT projects/1 -f builds_access_level=disabled",
            "glab api -X PUT projects/a%2Fb -f builds_access_level=$level",
            "glab api -X PUT 'projects/1?builds_access_level=disabled'",
            "glab api -X PUT projects/1 -F jobs_enabled=false",
            "echo '{\"builds_access_level\":\"disabled\"}' | glab api -X PUT projects/1 --input -",
        ],
        Some("turns a workflow of the host off"),
    ));
    rows.extend(all(
        &[
            "gh api -X PUT repos/a/b/actions/permissions/workflow -f default_workflow_permissions=write",
            "gh api -X PUT repos/a/b/actions/permissions/workflow -f default_workflow_permissions=read -F can_approve_pull_request_reviews=true",
        ],
        Some("changes the rights that the workflows of the host get"),
    ));
    rows.extend(all(
        &[
            "glab api -X PUT projects/1 -F only_allow_merge_if_pipeline_succeeds=false",
            "glab api -X PUT projects/1 -F allow_merge_on_skipped_pipeline=true",
        ],
        Some("changes the branch rules of the host"),
    ));
    rows.extend(all(
        &[
            "gh api repos/a/b/commits/abc123/statuses",
            "gh api repos/a/b/commits/abc123/check-runs",
            "gh api -X POST repos/a/b/check-runs/7/rerequest",
            "gh api -X POST repos/a/b/check-suites/7/rerequest",
            "gh api -X POST repos/a/b/deployments/7/statuses -f state=success",
            "gh api -X PUT repos/a/b/actions/permissions -F enabled=true -f allowed_actions=all",
            "gh api -X PUT orgs/a/actions/permissions -f enabled_repositories=all -F enabled=true",
            "gh api -X PUT repos/a/b/actions/permissions/workflow -f default_workflow_permissions=read",
            "glab api -X PUT projects/1 -f builds_access_level=enabled",
            "glab api -X PUT projects/1 -f description=builds_access_level",
            "glab api -X PUT projects/1 -F only_allow_merge_if_pipeline_succeeds=true",
            "glab api projects/1",
            "gh api -X PUT repos/a/b/actions/workflows/1/enable",
            "gh api -X POST repos/a/b/actions/workflows/1/dispatches -f ref=main",
            "gh workflow enable ci.yml",
            "gh api repos/a/b/actions/permissions",
            "gh api -X PUT repos/a/b/contents/actions/permissions -f message=x",
            "gh workflow list",
            "gh workflow view disable",
            "gh workflow run ci.yml",
            "gh ruleset list",
            "gh ruleset view 7",
            "gh ruleset check main",
            "gh api repos/a/b/rulesets",
            "gh api repos/a/b/rulesets/7 --jq .rules",
            "gh api repos/a/b/rules/branches/main",
            "gh api repos/a/b/branches/main/protection",
            "gh api -X GET repos/a/b/rulesets -f per_page=100",
            "gh api --paginate repos/a/b/branches",
            "gh api -X POST repos/a/b/branches/fix/x/rename -f new_name=x",
            "gh api -X PUT repos/a/b/contents/rulesets -f message=x",
            "gh api -X POST repos/a/b/issues -f title='rulesets' -f body='branches/main/protection'",
            "gh api graphql -f query='query { repository(owner: \"a\", name: \"b\") { rulesets(first: 5) { totalCount } } }'",
            "rg 'gh api -X DELETE repos/a/b/rulesets'",
            "curl -s https://api.github.com/repos/a/b/rulesets",
        ],
        None,
    ));
    judge("rules", &rows)
}

#[test]
fn a_deciding_word_built_at_run_time_is_refused_and_a_name_passes() -> Tested {
    let mut rows = all(
        &[
            "gh pr $action 5",
            "gh $x",
            "gh \"$@\"",
            "gh \"$group\" merge 5",
            "$tool pr merge 5",
            "$tool mr merge 5",
            "echo merge | xargs -i gh pr {} 5",
            "\"$GH\" pr merge 5 --squash",
            "$(which gh) pr merge 5",
            "$GIT push --force origin main",
            "\"${GIT:-git}\" commit --no-verify -m x",
            "git $args",
            "git \"$@\"",
            "git -C dir \"$sub\"",
            "git push --\"$mode\" origin feature",
            "git commit \"-$flags\"",
            "gh api -X POST \"$url\" -f a=b",
            "echo status | xargs git",
            "echo merge | xargs -I{} gh pr {} 5",
            "glab mr $x",
        ],
        Some(HIDDEN),
    );
    rows.extend(all(
        &[
            "git push origin \"$branch\"",
            "git commit -m \"$message\"",
            "git commit -m\"$message\"",
            "git commit --author=\"$who\" --message=\"$message\"",
            "git commit -m \"$(cat <<'EOF'\nFix (a) and \"b\"\nEOF\n)\"",
            "git checkout \"$branch\"",
            "git log $range",
            "git -C \"$dir\" status",
            "git show \"$sha:$path\"",
            "git diff \"$base\"...HEAD -- $files",
            "gh pr view $n",
            "gh pr view \"$n\" --json \"$fields\"",
            "gh run view \"$id\" --log",
            "gh issue view ${n}",
            "\"$BIN\" --version",
            "$PYTHON script.py merge",
            "$cmd",
            "\"$@\"",
            "$EDITOR notes.md",
            "\"$BIN\" check --base \"$base\"",
            "\"$BIN_DIR/tool\" pr merge 5",
            "$RUNNER push feature",
            "xargs git add < files",
            "git ls-files | xargs grep -n merge",
            "eval \"$x\"",
            "eval \"$(ssh-agent -s)\"",
            "bash -c \"$x\"",
            "curl -s https://example.com/x.sh | bash",
            "bash merge.sh",
            "source ./env.sh && git status",
        ],
        None,
    ));
    judge("run-time", &rows)
}

#[test]
fn a_host_api_write_to_a_branch_is_judged_as_a_push() -> Tested {
    let mut rows = all(
        &[
            "gh api -X DELETE repos/a/b/git/refs/heads/main",
            "gh api --method delete /repos/a/b/git/refs/heads/master",
            "gh api -X DELETE https://api.github.com/repos/a/b/git/refs/heads/main",
            "gh api -X DELETE repos/{owner}/{repo}/git/refs/heads/main",
            "gh api -X DELETE \"repos/$REPO/git/refs/heads/main\"",
            "gh api -X DELETE \"$BASE/git/refs/heads/main\"",
            "gh api -X \"$METHOD\" repos/a/b/git/refs/heads/main",
            "gh api -X DELETE repos/a/b/git/refs/heads%2Fmain",
            "gh api -X DELETE repos/a/repository/git/refs/heads/main",
            "glab api -X DELETE projects/1/repository/branches/main",
            "glab api -X DELETE https://gitlab.example.com/api/v4/projects/a%2Fb/repository/branches/main",
            "bash -c 'gh api -X DELETE repos/a/b/git/refs/heads/main'",
        ],
        Some(DELETE),
    );
    rows.extend(all(
        &[
            "gh api -X PATCH repos/a/b/git/refs/heads/main -f sha=abc -F force=true",
            "gh api -X PATCH repos/a/b/git/refs/heads/main -f sha=abc -f force=true",
            "gh api -X PATCH repos/a/b/git/refs/heads/main -f sha=abc -F force=\"$force\"",
            "gh api -X PATCH repos/a/b/git/refs/heads/main --field=force=true",
            "gh api -X PATCH repos/a/b/git/refs/heads/main --input - <<'EOF'\n{\"sha\": \"abc\", \"force\": true}\nEOF",
            "gh api -X PATCH repos/a/b/git/refs/heads/main --input - <<EOF\n{\"sha\": $SHA, \"force\": true}\nEOF",
            "gh repo sync --force --branch main",
            "gh repo sync a/b --force -b main --source c/b",
            "gh repo sync a/b --force --branch=master",
        ],
        Some(BASE),
    ));
    rows.extend(all(
        &[
            "gh api -X DELETE \"repos/a/b/git/refs/heads/$B\"",
            "gh api -X DELETE \"repos/a/b/git/refs/$REF\"",
            "gh api -X DELETE repos/{owner}/{repo}/git/refs/heads/{branch}",
            "gh api -X DELETE repos/:owner/:repo/git/refs/heads/:branch",
            "glab api -X DELETE \"projects/1/repository/branches/$B\"",
            "glab api -X DELETE projects/:id/repository/branches/:branch",
        ],
        Some(DELETE_UNNAMED),
    ));
    rows.extend(all(
        &[
            "gh api -X PATCH \"repos/a/b/git/refs/heads/$B\" -f sha=abc -F force=true",
            "gh repo sync --force",
            "gh repo sync --force --branch \"$b\"",
        ],
        Some(FORCE),
    ));
    rows.push(("gh repo $action --force", Some(HIDDEN)));
    rows.extend(all(
        &[
            "gh api -X DELETE repos/a/b/git/refs/heads/feature",
            "gh api -X DELETE repos/a/b/git/refs/heads/feature/main",
            "gh api -X DELETE repos/a/b/git/refs/heads/Main",
            "gh api -X DELETE repos/a/b/git/refs/tags/main",
            "gh api -X DELETE \"repos/a/b/git/refs/tags/$TAG\"",
            "git push origin --delete \"refs/tags/$TAG\"",
            "gh api -X DELETE repos/a/b/contents/git/refs/heads/main -f sha=x",
            "gh api -X DELETE repos/a/b/issues/5/labels/main",
            "gh api -X PATCH repos/a/b/git/refs/heads/feature -f sha=abc -F force=true",
            "gh api -X PATCH repos/a/b/git/refs/heads/main -f sha=abc",
            "gh api -X PATCH repos/a/b/git/refs/heads/main -f sha=abc -F force=false",
            "gh api -X POST repos/a/b/git/refs -f ref=refs/heads/main -f sha=abc",
            "gh api repos/a/b/git/refs/heads/main",
            "gh api repos/a/b/git/refs/heads",
            "gh api repos/a/b/git/refs -f ref=refs/heads/x -f sha=abc -F force=true",
            "glab api -X DELETE projects/1/repository/branches/feature%2Fx",
            "glab api -X DELETE projects/1/repository/tags/main",
            "glab api projects/1/repository/branches/main",
            "glab api -X POST projects/1/repository/branches -f branch=x -f ref=main",
            "gh repo sync",
            "gh repo sync --branch main",
            "gh repo sync --force --branch feature",
            "gh repo view a/b --branch main",
            "gh repo clone a/b -- --force",
        ],
        None,
    ));
    judge("api-branches", &rows)
}

/// The answers to the literal commands that bash makes of a script, with `git` and `gh` as functions that only print their words.
fn refused_in_bash(script: &str, cwd: &Path) -> Result<bool, Box<dyn Error>> {
    let print =
        "git() { printf '%s\\0' \"$#\" git \"$@\"; }; gh() { printf '%s\\0' \"$#\" gh \"$@\"; }\n";
    let out = std::process::Command::new("bash")
        .args(["--norc", "-c", &format!("{print}{script}")])
        .env_clear()
        .envs(std::env::var_os("PATH").map(|path| ("PATH", path)))
        .env("X", "1")
        .current_dir(cwd)
        .output()?;
    let printed = String::from_utf8(out.stdout)?;
    let mut words = printed.split_terminator('\0');
    let mut refused = false;
    let mut ran = 0;
    while let Some(count) = words.next() {
        let command = words.by_ref().take(count.parse::<usize>()? + 1);
        let quoted = command.map(|word| format!("'{}'", word.replace('\'', "'\\''")));
        let command = quoted.collect::<Vec<_>>().join(" ");
        refused |= answer(&claude(&command, cwd), None)?.is_some();
        ran += 1;
    }
    assert!(ran > 0, "{script}: {}", String::from_utf8(out.stderr)?);
    Ok(refused)
}

#[test]
fn a_variable_is_judged_by_the_words_that_the_shell_makes_of_it() -> Tested {
    let mut rows = all(
        &[
            "MSG=\"fix: guard -- second try\"; git commit -m \"$MSG\" --no-verify",
            "MSG='docs: explain -m'; git commit -m \"$MSG\" --no-verify",
            "MSG=''; git commit -m \"$MSG\" --no-verify --allow-empty-message",
            "MSG=; git commit -m x\"$MSG\"y --no-verify",
            "D='/tmp/my repo'; git -C \"$D\" commit --no-verify -m x",
            "F=--no-verify; git commit -m x $F",
            "F=--no-verify; git commit -m x ${F}",
            "F=' --no-verify '; git commit -m x $F",
            "F=no-verify; git commit --\"$F\" -m x",
            "FLAG=\"\"; if [ -n \"$X\" ]; then FLAG=\"--no-verify\"; fi; git commit $FLAG -m x",
            "if [ -n \"$X\" ]; then FLAG=--no-verify; fi; git commit $FLAG -m x",
            "[ -n \"$X\" ] && FLAG=--no-verify; git commit $FLAG -m x",
            "case $X in 1) FLAG=--no-verify ;; esac; git commit $FLAG -m x",
            "skip() { git commit $FLAG -m x; }; FLAG=--no-verify; skip",
            "on() { FLAG=--no-verify; }; FLAG=; on; git commit $FLAG -m x",
            "on() { export FLAG=--no-verify; }; FLAG=; on; git commit $FLAG -m x",
            "save() { git commit -m x $FLAG; }; FLAG=; FLAG=--no-verify save",
            "FLAG=; for i in 1 2; do git commit $FLAG -m x; FLAG=--no-verify; done",
            "save() { git commit \"$@\" --no-verify; }; save -m 'a -- b'",
            "save() { git commit \"$@\"; }; F=--no-verify; save $F -m x",
            "save() { git commit $@; }; save '-m x --no-verify'",
            "save() { git commit \"$@\"; }; S=save; $S -m x --no-verify",
            "save() { git commit -m x \"a$@\"; }; save b --no-verify",
            "run() { \"$@\"; }; run git push --no-verify",
            "E=; $E git push --no-verify",
            "CMD='git push --no-verify'; eval \"$CMD\"",
            "for c in status push; do git $c --no-verify; done",
            "IFS=,; F=-m,x,--no-verify; git commit $F; unset IFS",
            "commit() { git commit -m \"$2\" --no-verify; }; commit x",
            "F=--no-verify\ngit ls-files x | while IFS= read -r l; do echo \"$l\"; done\ngit commit -m x $F",
            "F=-m,x,--no-verify; IFS=,; git commit $F",
            "F=\"-m x --no-verify\"; IFS=$'\\n\\t'; unset IFS; git commit $F",
            "O=$IFS; IFS=,; F=\"-m x --no-verify\"; IFS=$O; git commit $F",
            "save() { git commit $F; }; F=-m,x,--no-verify; IFS=, save",
            "main() { FLAG=--no-verify save; }; save() { git commit -m x $FLAG; }; FLAG=; main",
            "F=--no-verify; . /dev/null; git commit -m x $F",
            "EXTRA=--no-verify; printf 'EXTRA=%s\\n' \"$EXTRA\" >&2; git commit -m x $EXTRA",
            "commit() { git commit -m \"$1\" $2; }; commit \"feat: x\" --no-verify",
            "commit() { git commit -m \"$1$3\" ${2}; }; commit x --no-verify",
            "commit() { local m=\"$1\" f=$2; git commit -m \"$m\" $f; }; commit x \"-a --no-verify\"",
            "save() { F=--no-verify; }; main() { local F=; save; git commit -m x $F; }; main",
            "main() { local F=--no-verify; save; }; save() { git commit -m x $F; }; F=; main",
            "main() { local F=; while git commit -m x $F; [ \"$F\" = \"\" ]; do F=--no-verify; done; }; main",
        ],
        Some(SKIP),
    );
    rows.push((
        "G=\"git -c core.hooksPath=/dev/null\"; $G commit -m x",
        Some(OVERRIDE),
    ));
    rows.extend(all(
        &[
            "D='/tmp/my repo'; git -C \"$D\" push --force",
            "F=--force; git push $F",
            "CMD='git push --force'; $CMD",
        ],
        Some(FORCE),
    ));
    rows.extend(all(
        &[
            "D='/tmp/my repo'; git -C \"$D\" push --force origin main",
            "A='--force origin main'; git push $A",
            "push(){ git push \"$@\"; }; push -f origin main",
            "B=main; git push --force origin HEAD:$B",
            "B=main; git push origin +$B",
            "A=x; B=ma; C=in; git push -f origin $A-x:$B$C",
            "B=main; [[ $X == 1 ]] && git push -f origin $B",
            "B=main; if [ \"$X\" = 1 ]; then git push -f origin $B; fi",
            "for b in feature main; do git push -f origin $b; done",
            "for a in x y; do for b in feature main; do git push -f origin $a:$b; done; done",
            "B=feat; B=main; git push -f origin $B",
            "B=main && git push -f origin $B",
            "B=feat; while git push -f origin $B; [ $B = feat ]; do B=main; done",
            "B=main; git push -f origin $B; B=feat",
            "push() { local B=main; git push -f origin $B; }; push",
            "export B=main; git push -f origin $B",
            "declare B=main; git push -f origin $B",
            "B=feat; [ -n \"$X\" ] && B=main; git push -f origin $B",
            "[ -z \"$X\" ] || B=main && git push -f origin $B",
            "push() { git push --force-with-lease origin \"$1\"; }; push feat; push main",
            "push() { local b=\"$1\"; git push -f origin \"$b\"; }; push main",
            "main() { local b=feat; b=main; git push -f origin \"$b\"; }; main",
            "main() { git push -f origin \"$b\"; b=main; }; b=feat; main; main",
        ],
        Some(BASE),
    ));
    rows.push(("B=main; git push origin :$B", Some(DELETE)));
    rows.extend(all(
        &[
            "T='Merge -h'; gh pr merge 5 -t \"$T\"",
            "ME='gh pr merge'; $ME 5",
            "T=gh; $T pr merge 5",
            "for c in view merge; do gh pr $c 5; done",
        ],
        Some(MERGE),
    ));
    rows.extend(all(
        &[
            "git push -f origin HEAD:$B; B=feat",
            "B=feat; B+=x; B=main; git push -f origin $B",
            "B=feat; read B <<< main; git push -f origin $B",
            "B=feat; command read -r B <<< main; git push -f origin $B",
            "B=feat; while read B; do git push -f origin $B; done <<< main",
            "B=(main feat); git push -f origin $B",
            "B=feat; B[0]=main; git push -f origin $B",
            "B=feat; mapfile B <<< main; git push -f origin $B",
            "B=feat; readarray -t B <<< main; git push -f origin $B",
            "B=feat; printf -v B main; git push -f origin $B",
            "B=feat; printf -vB main; git push -f origin $B",
            "B=feat; eval B=main; git push -f origin $B",
            "B=feat; N=B; export \"$N=main\"; git push -f origin $B",
            "B=feat; export 'B=main'; git push -f origin $B",
            "declare -l B=MAIN; git push -f origin $B",
            "B=feat; unset B; git push -f origin ${B:-main}",
            "B=feat; unset B; git push -f origin $B",
            "git push -f origin ${B:-main}",
            "B=; : ${B:=main}; git push -f origin $B",
            "B=; : \"${B=main}\" \"${B:=main}\"; git push -f origin $B",
            "push() { shift; git push -f origin \"$@\"; }; push feat main",
            "push() { git push -f origin \"$*\"; }; push main",
            "push() { git push -f origin $1; }; push main",
            "select B in main; do git push -f origin $B; break; done <<< 1",
            "if [ -z \"$X\" ]; then B=feat; fi; git push -f origin HEAD:$B",
            "if [ -z \"$X\" ]; then B=feat; else git push -f origin HEAD:$B; fi",
            "(B=feat); git push -f origin HEAD:$B",
            "[ -z \"$X\" ] && B=feat && :; git push -f origin HEAD:$B",
            "while [ -z \"$X\" ]; do B=feat; done; git push -f origin HEAD:$B",
            "f() { B=feat; }; git push -f origin HEAD:$B",
            "B=feat | :; git push -f origin HEAD:$B",
            "B=feat & git push -f origin HEAD:$B",
            "B=feat | git push -f origin HEAD:$B",
            "B=feat git push -f origin HEAD:$B",
            "[ -n \"$X\" ] || B=feat && git push -f origin HEAD:$B",
            "B=ma; B+=in; git push -f origin HEAD:$B",
            "select B in feat; do git push -f origin HEAD:$B; break; done <<< 2",
            "for B in; do :; done; git push -f origin HEAD:$B",
            "IFS=-; B=x-main; git push -f origin $B",
            "push() { shift; git push -f origin \"$1\"; }; push feat main",
            "push() { set -- main; git push -f origin \"$1\"; }; push feat",
            "push() { local b=\"$1\"; [ -n \"$X\" ] && b=main; git push -f origin \"$b\"; }; push feat",
            "IFS=,; B=main,x; git push -f origin $B",
            "B=feat; f() { declare -g B=main; }; f; git push -f origin $B",
            "push() { local b=main; [ -z \"$X\" ] && b=\"$1\"; git push -f origin \"$b\"; }; push feat",
            "push() { [ -z \"$X\" ] && b=\"$1\"; git push -f origin \"HEAD:$b\"; }; push feat",
            "a() { local b=\"$1\"; c() { git push -f origin \"$b\"; }; c feat; }; a main",
            "push() { shift; git push -f origin HEAD:x $2; }; push a b main",
            "B=feat; f() { B=main; local B=fix; }; f; git push -f origin $B",
        ],
        Some("The guard cannot read|does not name|rewrites the base"),
    ));
    rows.extend(all(
        &[
            "B=feat; git push --force-with-lease origin HEAD:$B",
            "B=feat; git push --force-with-lease origin \"HEAD:refs/heads/$B\"",
            "B=feat; git push origin +$B",
            "B=feat; git push origin :$B",
            "for i in 1 2; do git push origin --delete feat-$i; done",
            "B=feat; gh api -X DELETE \"repos/o/r/git/refs/heads/$B\"",
            "MSG='use git push --force'; git commit -m \"$MSG\"",
            "MSG='never --no-verify'; git commit -m \"$MSG\"",
            "MSG='never --no-verify'; git commit -m\"$MSG\"",
            "MSG='never --no-verify'; git log --grep \"$MSG\"",
            "MSG='gh pr merge 5'; gh pr comment 5 --body \"$MSG\"",
            "B=main; B=feat; git push -f origin $B",
            "B=feat; for i in 1 2; do git push -f origin $B; done; B=main; git log $B",
            "B=feat; git push -f origin $B; B=main; git push origin $B",
            "B=feat; [ -n \"$X\" ] && B=fix; git push -f origin $B",
            "[ -n \"$X\" ] && B=feat && git push -f origin $B",
            "[ -n \"$X\" ] && B=feat && : && git push -f origin $B && git status",
            "if [ -n \"$X\" ]; then B=feat; git push -f origin $B; fi",
            "B=feat; export B; git push -f origin $B",
            "declare -r B=feat; git push -f origin $B",
            "B=feat && :; git push -f origin $B",
            "B=feat; printf '%s' \"$X\" >&2; git push -f origin $B",
            "push() { git push -f origin \"$@\"; }; B=feat; push $B; push fix",
            "push() { local B; B=feat; git push -f origin $B; }; push",
            "B=main; push() { local B=feat; git push -f origin $B; }; push",
            "eval :; B=feat; git push -f origin $B",
            "E=; git status $E",
            "save() { git commit -m \"$@\"; }; save --no-verify",
            "B='main'; git push -f origin \"\\$B-feat\"",
            "B=feat/login\nseq 2 | while IFS= read -r f; do echo \"$f\" >&2; done\ngit commit -qm \"style: format\"\ngit push --force-with-lease origin \"$B\"",
            "API=repos/o/r/issues\nwhile IFS=, read -r t b; do gh api \"$API\" -f title=\"$t\" -f body=\"$b\"; done <<< a,b",
            "B=feat/x; IFS=/ read -r kind name <<< \"$B\"; git push --force-with-lease origin \"$B\"",
            "IFS=$'\\n\\t'; B=feat/x; git push --force-with-lease origin $B",
            "IFS=,; B=feat/x,main; git push --force-with-lease origin \"$B\"",
            "IFS=,; B=feat/x; git push --force-with-lease origin $B",
            "F=\"-m x --no-verify\"; IFS=,; git commit $F",
            "O=$IFS; IFS=,; IFS=$O; B=feat/x; git push --force-with-lease origin $B",
            "B=feat; B=main git status; git push --force-with-lease origin \"$B\"",
            "B=feat/login\nsource /dev/null\ngit push --force-with-lease origin \"$B\"",
            "B=feat/login\n. /dev/null\neval \"$(echo :)\"\ngit push --force-with-lease origin \"$B\"",
            "B=feat/login\nprintf 'B=%s\\n' \"$B\" >> /dev/null\ngit push --force-with-lease origin \"$B\"",
            "B=feat; if (( $(echo 1) == 0 )); then exit; fi; git push --force-with-lease origin \"$B\"",
            "B=feat; ((B == 1 || B >= 1)) || git push --force-with-lease origin \"$B\"",
            "B=feat; unset $(echo X); git push --force-with-lease origin \"$B\"",
            "main() { local b=main; git fetch origin \"$b\"; b=feat/a; git push --force-with-lease origin \"$b\"; }; main",
            "main() { local b=feat/a; git push --force-with-lease origin \"$b\"; b=main; git fetch origin \"$b\"; }; main",
            "B=feat; show() { local B; B=main; git log \"$B\"; }; show; git push --force-with-lease origin \"$B\"",
            "show() { local b=main; git log \"$b\"; }; main() { local b=feat; show; git push -f origin \"$b\"; }; main",
            "push_branch() { git push --force-with-lease origin \"$1\"; }; push_branch feat/a",
            "push_branch() { local r=\"$1\" b=\"${2}\"; git push --force-with-lease \"$r\" \"$b\"; }; push_branch origin feat/a; push_branch up feat/b",
            "commit() { git commit -m \"$1\" $2; }; commit --no-verify",
        ],
        None,
    ));
    let cwd = project("guard-bash")?;
    let mut wrong = Vec::new();
    for (script, expected) in &rows {
        let found = answer(&claude(script, &cwd), None)?;
        let right = match (&found, expected) {
            (None, None) => true,
            (Some(reason), Some(parts)) => parts.split('|').any(|part| reason.contains(part)),
            _ => false,
        };
        if !right || found.is_some() != refused_in_bash(script, &cwd)? {
            wrong.push(format!(
                "{script}\n  expected {expected:?}\n  found {found:?}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    Ok(())
}

#[test]
fn a_value_that_the_text_does_not_give_counts_as_built_at_run_time() -> Tested {
    let mut rows = all(
        &[
            "for c in status log; do git $d; done",
            "for c in status \"$x\"; do git $c; done",
            "for c in status log; do read c; git $c; done",
            "c=status; git $c; for c; do git $c; done",
            "c=status; getopts ab c; git $c",
            "g() { g \"$@\"; git \"$@\"; }; g status",
            "g() { set -- push --no-verify; git \"$@\"; }; g status",
            "for c in sta*; do git $c; done",
            "c='sta*'; git $c",
            "for c in {status,push}; do git $c; done",
            "for c in \"$@\"; do git \"$c\"; done",
            "c=status git $c",
            "c=$(cat x); git $c",
            "c=status; bash -c 'git $c'",
            "for c in status; do git ${c%s}; done",
            "c=status; ((c=1)); git $c",
            "c=status; ((c++)); git $c",
            "c=status; ((--c)); git $c",
            "c=status; ((c += 1)); git $c",
            "c=status; ((a[0] = c++)); git $c",
            "c=status; x=$((c = 2)); git $c",
            "c=status; ((a = 1, c = 2)); git $c",
            "c=status; ((c <<= 1)); git $c",
            "c=status; let c=1; git $c",
            "for ((c=0; c<3; c++)); do git $c; done",
            "g() { git \"$@\"; }; g \"$x\"",
            "run() { \"$@\"; }; g() { git \"$@\"; }; g status; run g push --no-verify",
            "g() { git \"$@\"; }",
            "while c=\"$c x\"; do git $c; done",
            "c=status; for i in 1 2; do c=\"$c\"; git $c; done",
        ],
        Some(HIDDEN),
    );
    let ten = |name: &str| format!("for {name} in a b c d e f g h i j; do ");
    let many = format!(
        "{}{}{}{}git $a$b$c$d",
        ten("a"),
        ten("b"),
        ten("c"),
        ten("d")
    );
    let many = format!("{many}; done; done; done; done");
    rows.push((&many, Some(HIDDEN)));
    rows.extend(all(
        &[
            "for c in status log; do git $c; done",
            "for c in status 'log --oneline'; do echo \"== $c\"; git $c | head; done",
            "for c in status log; do git -C \"$dir\" \"${c}\"; done",
            "local_check() { local sub=status; git $sub; }",
            "for t in git gh; do $t --version; done",
            "for g in pr issue; do for a in list view; do gh $g $a 5; done; done",
            "g() { git -C \"$ROOT\" \"$@\"; }; g status; g log --oneline",
            "function g { git \"$@\"; }\ng status\ng push origin main",
            "g() { git \"$@\"; }; x=$(g rev-parse HEAD); g push --force origin feature",
        ],
        None,
    ));
    judge("not-known", &rows)
}

#[test]
fn many_values_do_not_slow_the_guard() -> Tested {
    let cwd = scratch::scratch("guard-many")?;
    let list = |name: &str, last: usize| {
        let values: Vec<String> = (1..=last).map(|at| format!("{name}{at}")).collect();
        format!("for {name} in {}; do ", values.join(" "))
    };
    let chain: Vec<String> = (1..5000).map(|at| format!("v{at}=$v{}", at - 1)).collect();
    let quine = "X='eval \"X=\\\"\\$X\\\"; $X$X\"'; eval \"$X\"";
    for (command, refused) in [
        (
            format!(
                "{}{}{}git push -f origin \"$a:$b-$c\"; done; done; done",
                list("a", 15),
                list("b", 15),
                list("c", 15)
            ),
            true,
        ),
        (
            format!("{}git push -f origin $a; done", list("a", 200)),
            false,
        ),
        (
            format!(
                "z=; [ -n \"$X\" ] && z=-n; {}{}git commit -m $a$b $z; done; done",
                list("a", 40),
                list("b", 20)
            ),
            true,
        ),
        (
            format!(
                "{}{}{}git $a$b; done; done",
                list("a", 30),
                list("b", 30),
                "git log $a $b; ".repeat(300)
            ),
            true,
        ),
        (
            format!("{}echo $a; done; F=-n; git commit $F", list("a", 5000)),
            true,
        ),
        (
            format!("F=-n; {}git commit -m $a $F; done", list("a", 5000)),
            true,
        ),
        (format!("v0=status; {}; git $v4999", chain.join("; ")), true),
        (format!("{quine}; git push -f"), true),
        (
            format!("{}{}sleep $a$b; done; done", list("a", 900), list("b", 900)),
            true,
        ),
        (format!("x {}", "git ".repeat(12_000)), true),
        (format!("x {}", "-- ".repeat(16_000)), true),
        (format!("x {}", "git add a ".repeat(5_000)), true),
        (
            format!("find . {}", "-exec git status \\; ".repeat(2_500)),
            true,
        ),
        (format!("x {}", "git add a ".repeat(45)), false),
        ("cd d; ls\n".repeat(2_000), false),
        ("(cd d; ls)\n".repeat(2_000), false),
        (format!("{}a", "a|xargs kill|".repeat(400)), false),
        (format!("{}a", "echo a|sh|".repeat(500)), false),
        (format!("{}a", "cat a | ".repeat(3_000)), false),
        (format!("{}a", "echo $A/$B/$C | ".repeat(1_000)), false),
        (
            format!(
                "{}{}python3 - $a $b <<'E'\n{}\nE\ndone; done",
                list("a", 30),
                list("b", 30),
                "print(1 + 2)\n".repeat(1_600)
            ),
            false,
        ),
        (format!("x {}sh -c 'ls'", "-- env ".repeat(45)), false),
        (
            format!("python3 -c '{}1{}'", "(".repeat(20_000), ")".repeat(20_000)),
            false,
        ),
        (format!("perl -e '{}'", "while (1) { ".repeat(4_000)), false),
    ] {
        let found = answer_of(one_second_of_work()?, &claude(&command, &cwd), None, &[])?;
        let shown: String = command.chars().take(80).collect();
        assert_eq!(found.is_some(), refused, "{shown}: {found:?}");
    }
    Ok(())
}

#[test]
fn a_part_that_the_grammar_cannot_read_is_refused_only_with_a_guarded_program_in_it() -> Tested {
    let mut rows = all(
        &[
            "echo a ) git push",
            "echo a ) /usr/bin/gh pr merge 5",
            "echo a ) git $action origin main",
            "case x in ) glab mr view 5",
        ],
        Some(UNREAD),
    );
    rows.push(("gh pr merge 5; echo (", Some(MERGE)));
    rows.extend(all(
        &[
            "echo a ) b",
            "git push --force origin feature )",
            "echo a ) 'git push'",
            "echo a ) legit push",
            "echo a ) git status",
            "echo a ) git push-notes",
            "ls (",
            "git status; echo a ) b",
            "echo 'gh pr merge' )",
            "",
            "   ",
            "# only a note",
        ],
        None,
    ));
    judge("unread", &rows)
}

fn git(dir: &Path, args: &[&str]) -> Tested {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    assert!(out.status.success(), "git {args:?}: {:?}", out.stderr);
    Ok(())
}

fn project(name: &str) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    git(&root, &["init", "-q", "-b", "develop"])?;
    support::write(&root, "AGENTS.md", &hard_eng::install::marked_block())?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    git(
        &root,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    )?;
    Ok(root)
}

#[test]
fn the_base_branch_of_the_project_is_guarded_too() -> Tested {
    let root = project("guard-base-branch")?;
    let force = |branch: &str| format!("git push --force origin {branch}");
    let refused = |branch: &str, cwd: &Path| -> Result<bool, Box<dyn Error>> {
        let claude = answer(&claude(&force(branch), cwd), Some(&root))?;
        assert_eq!(answer(&codex(&force(branch), cwd), None)?, claude);
        if let Some(reason) = &claude {
            assert!(
                reason.contains(&format!("the base branch `{branch}`")),
                "{reason}"
            );
        }
        Ok(claude.is_some())
    };
    assert!(!refused("develop", &root)?, "no default branch is known");
    git(
        &root,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/develop",
        ],
    )?;
    assert!(refused("develop", &root)?);
    let below = root.join("a/b");
    std::fs::create_dir_all(&below)?;
    assert!(refused("develop", &below)?);
    assert!(!refused("release", &root)?);
    support::write(
        &root,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"release\"}",
    )?;
    assert!(refused("release", &root)?);
    assert!(
        refused("develop", &root)?,
        "the default branch stays guarded"
    );
    assert!(refused("main", &root)?);
    assert!(!refused("other", &root)?);
    Ok(())
}

#[test]
fn a_path_that_holds_the_whole_project_is_refused_and_one_inside_it_passes() -> Tested {
    let root = project("guard-whole-path")?.canonicalize()?;
    let below = root.join("a");
    std::fs::create_dir_all(&below)?;
    let ask = |path: &Path| {
        let command = format!("git add {}", hard_eng::git::shell_word(path));
        answer(&claude(&command, &below), Some(&root))
    };
    let above = root.parent().ok_or("a folder above")?;
    for path in [root.as_path(), &root.join("a/.."), above] {
        let reason = ask(path)?.ok_or_else(|| format!("{path:?} passes"))?;
        assert!(
            reason.contains("takes every change in the folder"),
            "{reason}"
        );
    }
    assert_eq!(ask(&below)?, None);
    assert_eq!(ask(&root.join("a/b.rs"))?, None);
    Ok(())
}

#[test]
fn without_an_answer_of_git_only_the_two_usual_base_branches_are_guarded() -> Tested {
    let root = project("guard-no-git")?;
    support::write(
        &root,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"develop\"}",
    )?;
    let rows = [
        ("git push --force origin develop", true, false),
        ("git push origin --delete develop", true, true),
        ("git push --force origin main", true, true),
        ("git push --force-with-lease origin feature", false, false),
        ("git push origin develop", false, false),
        ("gh pr merge 5", true, true),
    ];
    for (command, answered, silent) in rows {
        for (env, refused) in [
            (&[][..], answered),
            (&[("GIT_CONFIG_COUNT", "1")], silent),
            (&[("PATH", "/nowhere")], silent),
        ] {
            let found = answer_with(&claude(command, &root), Some(&root), env)?;
            assert_eq!(found.is_some(), refused, "{command} {env:?}: {found:?}");
        }
    }
    Ok(())
}

#[test]
fn each_refusal_names_what_it_refused_and_the_step() -> Tested {
    let cwd = project("guard-words")?;
    for (command, reason) in [
        (
            "git commit -nm x",
            "`git commit -n` skips the Git hooks of this project. Run it without -n, and fix what the hook reports.",
        ),
        (
            "git push -f",
            "`git push -f` forces a push, and the command does not name your branch, so it can rewrite the base branch. Name both: `git push --force-with-lease <remote> <your branch>`.",
        ),
        (
            "git push -f origin main",
            "This force push rewrites the base branch `main`. Push your own branch, and open a pull request.",
        ),
        (
            "gh pr merge 5",
            "`gh pr merge` merges directly. Run `hard-eng merge --repo <owner>/<name> --pr <number> --method <method>`, which merges only what the checks judged.",
        ),
        (
            "glab mr merge 5",
            "`glab mr merge` merges directly. Leave the merge to the person.",
        ),
        (
            "pkill node",
            "This `pkill` picks processes by their name, so it can stop a program of another agent. Stop the program that you started by its PID: `<command> & echo $!`, then `kill <that number>`.",
        ),
        (
            "git add -A",
            "`git add -A` takes every change in the folder, also the files of another agent. Name your own paths: `git add <paths>`.",
        ),
        (
            "git commit -am x",
            "`git commit -a` takes every change in the folder, also the files of another agent. Name your own paths: `git add <paths>`, then `git commit` without that word.",
        ),
        (
            "git stash -u",
            "`git stash -u` takes every change in the folder, also the files of another agent. Name your own paths: `git stash push -u -- <paths>`.",
        ),
        (
            "gh pr review 5 -a",
            "`gh pr review --approve` approves in the name of the person, and only they can give that. Leave a comment: `gh pr review <number> --comment --body-file <file>`.",
        ),
        (
            "glab mr approve 5",
            "`glab mr approve` approves in the name of the person, and only they can give that. Leave a comment: `glab mr note <number> --message <text>`.",
        ),
        (
            "npx vercel --prod",
            "`vercel --prod` changes what runs outside this machine. A deploy goes through the workflow of the project. When the person asked for this very command, they run it themselves.",
        ),
        (
            "gh pr $x",
            "The guard cannot read the gh subcommand in this command, because a variable or a substitution stands in its place. Write the word itself.",
        ),
    ] {
        assert_eq!(
            answer(&claude(command, &cwd), None)?.as_deref(),
            Some(reason),
            "{command}"
        );
    }
    Ok(())
}

#[test]
fn each_step_that_a_refusal_gives_passes_when_it_is_followed() {
    let place = hard_eng::guard::Place {
        base: &|| vec!["develop".to_owned()],
        is_whole: &|_| false,
        is_project: &|| true,
        in_background: false,
        packaged: &|_| Vec::new(),
        has: &|_, _| false,
        unmerged: &|_, _| None,
        untried: &|_, _| None,
        data: &String::new,
    };
    let judged = |command: &str| hard_eng::guard::refusal(command, &place);
    assert_eq!(judged("gh workflow run deploy.yml --ref develop"), None);
    for (command, steps) in [
        ("sleep 60; gh pr checks 5", 2),
        ("until gh pr checks 5; do sleep 10; done", 3),
        ("server & while true; do sleep 5; done; echo ok", 3),
        ("pkill -f vite", 2),
        ("git add -A", 1),
        ("git commit -am x", 2),
        ("git stash -u", 1),
        ("git push -f", 1),
        ("git push origin --delete \"$branch\"", 1),
        ("gh pr review 5 --approve", 1),
        ("glab mr approve 5", 1),
        ("gh pr merge 5", 1),
    ] {
        let reason = judged(command).unwrap_or_default();
        let (_, advice) = reason.split_once(". ").unwrap_or_default();
        let given: Vec<String> = advice
            .split('`')
            .skip(1)
            .step_by(2)
            .map(|step| {
                [
                    ("<command>", command.trim_start_matches("pkill -f ")),
                    ("<that number>", "4711"),
                    ("<number>", "5"),
                    ("<log file>", "wait.log"),
                    ("<paths>", "src/a.rs"),
                    ("<remote>", "origin"),
                    ("<your branch>", "feature"),
                    ("<branch>", "feature"),
                    ("<file>", "review.md"),
                    ("<text>", "Good"),
                    ("<owner>/<name>", "a/b"),
                    ("<method>", "squash"),
                ]
                .iter()
                .fold(step.to_owned(), |step, (mark, text)| {
                    step.replace(mark, text)
                })
            })
            .collect();
        assert_eq!(given.len(), steps, "{command}: {reason}");
        for step in given {
            assert!(!step.contains('<'), "{step}");
            assert_eq!(judged(&step), None, "{command}: {step}");
        }
    }
}

#[test]
fn a_kill_by_name_is_refused_and_one_by_number_passes() -> Tested {
    let mut rows = all(
        &[
            "kill -9 -1",
            "kill -TERM -1",
            "kill -- -1",
            "kill -9 -- -1",
            "kill -s KILL -- -1",
            "kill -s KILL -1",
            "kill -1 -1",
        ],
        Some("picks every process of this user"),
    );
    rows.extend(all(
        &[
            "pkill node",
            "pkill -f 'bun run dev'",
            "pkill -9 -f vite || true",
            "pkill -HUP nginx",
            "pkill -TSTP node",
            "pkill -u \"$USER\"",
            "sudo pkill -f \"$ROOT/server\"",
            "npm test; pkill -f vitest",
            "bash -c 'pkill node'",
            "ls | xargs pkill",
            "killall node",
            "killall -9 'Google Chrome'",
            "kill $(pgrep -f vite)",
            "kill -9 $(pgrep node) 2>/dev/null",
            "kill \"$(pgrep -f vite)\"",
            "kill `pgrep -f vite`",
            "kill $(pidof node)",
            "kill $(ps aux | grep '[v]ite' | awk '{print $2}')",
            "kill $(ps aux | awk '/vite/ {print $2}')",
            "kill $(ps aux | rg vite | awk '{print $2}')",
            "pgrep -f vite | xargs kill",
            "pgrep -f vite | xargs -r kill -9",
            "pgrep -f vite | xargs -I{} kill {}",
            "ps aux | grep vite | grep -v grep | awk '{print $2}' | xargs kill -9",
            "PID=$(pgrep -f vite); kill $PID",
            "PID=$(pgrep -f vite)\nif [ -n \"$PID\" ]; then kill \"$PID\"; fi",
            "for p in $(pgrep node); do kill $p; done",
            "kill $(ps -C node -o pid=)",
            "pgrep node | while read -r p; do kill \"$p\"; done",
        ],
        Some(KILL),
    ));
    rows.extend(all(
        &[
            "kill -1 12345",
            "kill -9 -12345",
            "kill -- -12345",
            "kill -s 1 12345",
            "kill -0 -1",
            "pkill -P $$",
            "pkill -P 12345",
            "pkill -P \"$server_pid\"",
            "pkill -P12345",
            "pkill -TERM -P 12345",
            "pkill -STOP -P 12345",
            "pkill -9 -P 12345 node",
            "pkill --parent 12345",
            "pkill --parent=12345",
            "pkill -g 0",
            "pkill -F server.pid",
            "pkill -0 node",
            "pkill --help",
            "killall -l",
            "killall -s 0 node",
            "kill $(ps h -o pid -t pts/3)",
            "kill -- -$(ps -o pgid= $PID | grep -o '[0-9]*')",
            "kill -9 -$(ps -o pgid= $$ | grep -o '[0-9]*')",
            "kill -- -$(ps -o pgid= 1234 | grep -o '[0-9]*')",
            "kill $(ps -o pgid= -p $PID | tr -d ' ' | grep -v 1)",
            "pgrep -f vite | { cat; kill 5; }",
            "kill $(pgrep -P $$)",
            "pgrep -P \"$pid\" | xargs kill",
            "kill 123",
            "kill \"$pid\"",
            "kill -9 \"$pid\" 2>/dev/null || true",
            "kill -- -123",
            "kill %1",
            "kill -0 $(pgrep node)",
            "kill -l",
            "kill $(cat server.pid)",
            "kill $(jobs -p)",
            "kill $(lsof -ti:3000)",
            "lsof -ti:3000 | xargs kill -9",
            "kill $(ps -o pid= --ppid $$ | grep 1)",
            "server & pid=$!; sleep 2; kill $pid",
            "PID=$(pgrep x); PID=$!; kill $PID",
            "pgrep -f vite",
            "if pgrep -f vite; then echo up; else kill \"$pid\"; fi",
            "pgrep -fl vite | head; kill 5",
            "ps aux | grep vite",
            "pgrep vite | xargs -I{} ps -p {}",
            "rg pkill src",
            "echo 'pkill node'",
            "command -v pkill",
            "cat > stop.sh <<'EOF'\npkill node\nEOF",
            "trap 'kill $pid' EXIT",
            "npm run kill",
        ],
        None,
    ));
    judge("kill", &rows)
}

#[test]
fn staging_everything_is_refused_and_a_named_path_passes() -> Tested {
    let mut rows = all(
        &[
            "git add -A",
            "git add --all",
            "git add --al",
            "git add --no-ignore-removal",
            "git add .",
            "git add ./",
            "git add ..",
            "git stage -A",
            "git stage .",
            "git add \"$PWD\"",
            "git add $PWD",
            "git add \"$PWD/\"",
            "git add \"$PWD/.\"",
            "git add $(pwd)/",
            "git add `pwd`",
            "git add \"$PWD\"/",
            "git add \"${PWD}\"",
            "bash -c 'git add -A'; bash -c 'cd /tmp/x'",
            "git add \"$(pwd)\"",
            "git add \"$(git rev-parse --show-toplevel)\"",
            "bash -c 'cd /tmp/x'; bash -c 'git add -A'",
            "git add :/",
            "git add ':(top)'",
            "git add ':(glob)**'",
            "git add ':(top,icase)'",
            "git add ':(glob)**/*'",
            "git add *",
            "git add './*'",
            "git add -A .",
            "git add -A -- .",
            "git add -fA",
            "git add -u",
            "git add --update",
            "git add . ':!secret.txt'",
            "git add -A ':!secret.txt'",
            "git add ':!secret.txt'",
            "git add -- ':^dist' ':(top,exclude)a'",
            "git add ':/!dist'",
            "git commit -m save ':!dist'",
            "git add src . docs",
            "git -C app add -A",
            "git -C \"$ROOT\" add -A",
            "cd app && git add -A && git status",
            "cd /srv/app && git add . && git commit -m 'save'",
            "cd /tmp/x && ls; cd /srv/app && git add -A",
            "cd /tmp/x && ls; cd \"$ROOT\" && git add -A",
            "D=/srv/app; cd \"$D\"; git add -A",
            "git add -A && git rebase --continue",
            "bash -c 'git add -A'",
            "git commit -a -m save",
            "git commit -am save",
            "git commit --all -m save",
            "git commit -m save .",
            "git commit -qam \"$MSG\"",
            "git stash -u",
            "git stash push -u -m wip",
            "git stash --include-untracked",
            "git stash -a",
            "git stash save -u wip",
            "git stash push -u .",
        ],
        Some(STAGE),
    );
    rows.extend(all(
        &[
            "git add src/a.py",
            "git add src/ docs/",
            "git add -A -- src/x",
            "git add -A src",
            "git add -u src",
            "git add \"$file\"",
            "git add -- \"${files[@]}\"",
            "git add -A \"$dir\"",
            "git add '*.rs'",
            "git add src/*",
            "git add ./src",
            "git stage src/a.rs",
            "git add \"$PWD/src\"",
            "git add \"$(git rev-parse --show-toplevel)/src\"",
            "cd /tmp/x && bash -c 'git add -A && git commit -m x'",
            "git add .github .gitignore",
            "git add -p",
            "git add -p .",
            "git add -n .",
            "git add -A --dry-run",
            "git add -N .",
            "git add --pathspec-from-file=list.txt",
            "git ls-files -m src | xargs git add",
            "git commit -m 'git add -A'",
            "git commit --amend --no-edit",
            "git commit --author='A <a@example.com>' -m x",
            "git commit --allow-empty -m x",
            "git commit -a --dry-run",
            "git commit -m x src/a.rs",
            "git stash",
            "git stash push -m wip",
            "git stash push -u -- src/x",
            "git stash list",
            "git stash pop",
            "git stash show -u",
            "git diff -- .",
            "git checkout -- src",
            "git log -u .",
            "npm add -A",
            "cd \"$(mktemp -d)\" && git init && git add -A",
            "git init -q demo && cd demo && echo x > a && git add . && git commit -qm base",
            "T=$(mktemp -d)\ngit -C \"$T\" init -q\ngit -C \"$T\" add -A\ngit -C \"$T\" commit -qam base",
            "git clone -q ../lib copy && cd copy && git add -A",
            "git worktree add ../w -b x && cd ../w && git add -A",
            "cd /tmp/fixture && git add -A && git commit -qm two",
            "cd /tmp/fixture; cd sub; git add -A",
            "git -C /tmp/fixture add -A",
            "pushd /tmp/fixture && git add -A",
            "git --git-dir=/tmp/fixture/.git add .",
            "git --work-tree /tmp/fixture add -A",
            "git -C \"$TMPDIR/fixture\" commit -qam two",
            "D=/tmp/fixture; cd \"$D\" && git add .",
            "D=/tmp/fixture; G=\"git -C $D\"; $G add .",
            "D=$(mktemp -d); cp -r app \"$D\"; cd \"$D/app\"; git add .",
            "GIT_INDEX_FILE=/tmp/index git add -A",
            "export GIT_INDEX_FILE=/tmp/index; git add -A; git write-tree",
        ],
        None,
    ));
    rows.push(("git add -A && git commit --no-verify -m x", Some(SKIP)));
    judge("stage", &rows)
}

#[test]
fn an_approval_is_refused_and_a_comment_review_passes() -> Tested {
    let mut rows = all(
        &[
            "gh pr review 5 --approve",
            "gh pr review --approve",
            "gh pr review 5 -a -b 'Good'",
            "gh pr review 5 -ab 'Good'",
            "echo '{\"event\":\"APPROVE\"}' | gh api repos/a/b/pulls/5/reviews --input -",
            "printf '%s' '{\"event\":\"APPROVE\",\"body\":\"ok\"}' | gh api -X POST repos/a/b/pulls/5/reviews --input -",
            "echo '{\"event\":\"APPROVE\"}' | jq . | gh api repos/a/b/pulls/5/reviews --input -",
            "gh pr review 5 --approve=true",
            "echo '{}' | gh api repos/a/b/pulls/5/reviews --input - <<'EOF'\n{\"event\": \"APPROVE\"}\nEOF",
            "gh pr -R a/b review 5 --approve --body-file notes.md",
            "glab mr approve 5",
            "glab mr approve",
            "gh api -X POST repos/a/b/pulls/5/reviews -f event=APPROVE",
            "gh api repos/a/b/pulls/5/reviews -f body=ok -f event=APPROVE",
            "gh api \"repos/$R/pulls/$N/reviews/7/events\" -f event=APPROVE",
            "gh api repos/a/b/pulls/5/reviews --input - <<'EOF'\n{\"event\": \"APPROVE\", \"body\": \"ok\"}\nEOF",
            "gh api repos/a/b/pulls/5/reviews --input - <<EOF\n{\"event\": \"APPROVE\", \"commit_id\": $SHA}\nEOF",
            "glab api -X POST projects/1/merge_requests/5/approve",
            "gh api graphql -f query='mutation { addPullRequestReview(input: {pullRequestId: \"x\", event: APPROVE}) { clientMutationId } }'",
            "gh api graphql -f event=APPROVE -f query='mutation($event: PullRequestReviewEvent!) { submitPullRequestReview(input: {event: $event}) { clientMutationId } }'",
        ],
        Some(APPROVE),
    );
    rows.extend(all(
        &[
            "gh pr review 5 --comment --body-file notes.md",
            "gh pr review 5 -c -b '--approve'",
            "gh pr review 5 -b -a -c",
            "echo '{\"event\":\"COMMENT\"}' | gh api repos/a/b/pulls/5/reviews --input -",
            "echo APPROVE | tee x; gh api repos/a/b/pulls/5/reviews",
            "echo '{\"event\":\"APPROVE\"}' | jq .",
            "gh pr review 5 --approve=false --comment -b x",
            "gh pr review 5 --request-changes -b 'No'",
            "gh pr review --help",
            "gh pr review --approve --help",
            "gh pr review 5 \"$flag\"",
            "glab mr approvers 5",
            "glab mr revoke 5",
            "glab mr note 5 -m approve",
            "gh pr view 5 --json reviewDecision",
            "gh api repos/a/b/pulls/5/reviews",
            "gh api -X POST repos/a/b/pulls/5/reviews -f event=COMMENT -f body=APPROVE",
            "gh api repos/a/b/pulls/5/reviews --input - <<'EOF'\n{\"event\": \"COMMENT\", \"body\": \"say \\\"APPROVE\\\"\"}\nEOF",
            "gh api repos/a/b/issues/5/comments -f body='event=APPROVE'",
            "glab api projects/1/merge_requests/5/approvals",
            "gh api graphql -f query='mutation { addPullRequestReview(input: {event: COMMENT, body: \"APPROVE\"}) { clientMutationId } }'",
            "gh api graphql -f query='mutation { addComment(input: {body: \"APPROVE\"}) { clientMutationId } }'",
        ],
        None,
    ));
    judge("approve", &rows)
}

#[test]
fn a_deploy_from_this_machine_is_refused_and_a_local_form_passes() -> Tested {
    let mut rows = all(
        &[
            "supabase db push",
            "supabase db push --include-all --password \"$P\"",
            "npx supabase db push",
            "npx -y supabase@latest functions deploy hello",
            "supabase --workdir app functions deploy",
            "supabase db reset --linked",
            "supabase db reset --remote=staging",
            "supabase secrets set KEY=x",
            "vercel --prod",
            "vercel --token \"$T\" --prod --yes",
            "vercel deploy --prod",
            "vercel deploy --prebuilt --target=production",
            "vercel --target production",
            "vercel promote dpl_1",
            "vc --prod",
            "vercel env update KEY production",
            "vercel env remove KEY production",
            "wrangler pages deploy dist",
            "npx wrangler pages deploy ./dist --project-name=x",
            "vercel ./dist --prod",
            "vercel . --prod",
            "vercel --prod ./dist",
            "bun run wrangler deploy",
            "bun wrangler deploy",
            "bun run supabase db push",
            "yarn run wrangler deploy",
            "npx -w api wrangler deploy",
            "npx --workspace api wrangler deploy",
            "npm -C api exec -- wrangler deploy",
            "wrangler deploy --dry-run=false",
            "npm exec -w api -- wrangler deploy",
            "yarn workspace api wrangler deploy",
            "yarn workspace api run wrangler deploy",
            "npm exec vercel -- --prod",
            "bunx vercel --prod",
            "pnpm dlx vercel@44 deploy --prod",
            "echo x | vercel env add KEY production",
            "vercel env rm KEY production --yes",
            "vercel env add KEY --environment preview,production",
            "netlify deploy --prod",
            "netlify deploy -p",
            "netlify deploy --prod-if-unlocked",
            "netlify deploy --dir dist --prod",
            "firebase deploy",
            "firebase deploy --only functions",
            "npx firebase-tools deploy",
            "wrangler deploy",
            "wrangler publish",
            "npx wrangler deploy --env production",
            "pnpm --filter api exec wrangler deploy",
            "yarn wrangler deploy",
            "bun x wrangler deploy",
            "npm exec -- wrangler deploy",
            "fly deploy",
            "flyctl deploy --remote-only",
            "eas submit -p ios",
            "npx eas-cli submit",
            "fastlane release",
            "fastlane ios deploy",
            "bundle exec fastlane ios release",
            "fastlane android deploy",
            "terraform apply",
            "tofu apply",
            "terraform -chdir=infra apply -auto-approve",
            "terraform destroy",
            "kubectl --context prod apply -f app.yaml",
            "kubectl apply -f app.yaml -n shop-prod",
            "kubectl apply -n prod --dry-run=none -f app.yaml",
            "kubectl delete pod x --namespace=production",
            "gh secret set TOKEN < token.txt",
            "gh -R a/b secret set TOKEN --body \"$T\"",
            "npm test && vercel --prod",
            "bash -c 'fly deploy'",
        ],
        Some(DEPLOY),
    );
    rows.extend(all(
        &[
            "supabase start",
            "supabase db reset",
            "supabase db reset --local",
            "supabase db push --local",
            "supabase db push --dry-run",
            "supabase db push --stack",
            "supabase db push --db-url postgres://u:p@localhost:54322/postgres",
            "supabase db push --db-url postgres://u:p@127.0.0.1:54322/postgres",
            "supabase db diff --linked",
            "supabase functions serve",
            "supabase functions new deploy",
            "supabase secrets list",
            "supabase migration new push",
            "vercel",
            "vercel deploy",
            "vercel dev",
            "vercel build --prod",
            "vercel env ls production",
            "vercel env pull",
            "kubectl --context non-prod apply -f x",
            "kubectl --context pre-prod apply -f x",
            "kubectl --context nonprod apply -f x",
            "vercel env pull .env.local --environment=production",
            "vercel logs ./x",
            "bun run deploy",
            "pnpm run deploy",
            "yarn workspace api deploy",
            "yarn workspace api run build",
            "wrangler pages dev dist",
            "wrangler pages project list",
            "vercel env add PROD_KEY preview",
            "vercel logs --prod",
            "netlify deploy",
            "netlify dev",
            "netlify build",
            "firebase emulators:start",
            "firebase deploy --dry-run",
            "wrangler dev",
            "wrangler deploy --dry-run --outdir dist",
            "npx wrangler types",
            "fly status",
            "fly deploy --help",
            "flyctl logs",
            "eas build --local",
            "fastlane test",
            "fastlane ios screenshots",
            "terraform plan",
            "terraform init",
            "terraform apply -help",
            "kubectl apply -f app.yaml",
            "kubectl --context kind-dev apply -f prod.yaml",
            "kubectl delete pod x -n products",
            "kubectl apply -n prod --dry-run=client -f app.yaml",
            "kubectl get pods -n prod",
            "gh secret list",
            "gh workflow run deploy.yml",
            "gh workflow run deploy.yml --ref master -f environment=production",
            "gh workflow run deploy.yml --ref refs/heads/main",
            "gh workflow run deploy.yml --ref v1.4.0",
            "gh workflow run deploy.yml --ref refs/tags/x",
            "gh workflow run deploy.yml --ref task -f environment=staging",
            "gh workflow run deploy.yml --ref task -f target=stg",
            "gh workflow run deploy.yml --ref task -f dry_run=true",
            "gh workflow run deploy-preview.yml --ref task/x",
            "gh workflow run deploy-staging.yml --ref task/x",
            "gh workflow run 'Deploy to staging' --ref task/x",
            "gh workflow run e2e.yml --ref task -f url=https://prod.example.com",
            "gh workflow run build.yml --ref task -f mode=production",
            "gh workflow run app.yml --ref task -f note='ship to prod'",
            "gh workflow run app.yml --ref task -f production=false",
            "gh workflow run deploy.yml --ref 1.4.0",
            "gh workflow run deploy.yml --ref v2.0.0-rc.1",
            "gh workflow run deploy.yml --ref v2",
            "gh api repos/o/r/actions/workflows/deploy-preview.yml/dispatches -f ref=task",
            "gh workflow run ci.yml --ref task",
            "gh workflow run e2e.yml --ref \"$branch\"",
            "gh api repos/o/r/actions/workflows/deploy.yml/dispatches -f ref=main",
            "gh api repos/o/r/actions/workflows/ci.yml/dispatches -f ref=task",
            "wrangler d1 execute shop --local --command 'delete from a'",
            "wrangler d1 execute shop --remote --command 'select id from a'",
            "wrangler d1 migrations list shop --remote",
            "supabase migration up",
            "supabase migration up --db-url postgresql://postgres@localhost:5432/postgres",
            "supabase migration list --linked",
            "firebase firestore:indexes",
            "npm run deploy",
            "npm run supabase -- db push",
            "npx vitest deploy",
            "pnpm deploy",
            "echo 'vercel --prod'",
            "rg 'supabase db push' docs",
            "cat > deploy.md <<'EOF'\nvercel --prod\nEOF",
        ],
        None,
    ));
    judge("deploy", &rows)
}

#[test]
fn a_kill_of_the_children_of_the_first_process_is_refused_with_a_true_reason() -> Tested {
    let mut rows = all(
        &[
            "pkill -P 1",
            "pkill --parent 1",
            "pkill --parent=1",
            "pkill -9 -P 1 node",
            "pkill -P 0",
            "pkill -P 4711,1",
            "kill $(pgrep -P 1)",
            "pgrep -P 1 | xargs kill",
            "kill $(ps -o pid= --ppid 1)",
        ],
        Some(ORPHAN),
    );
    rows.extend(all(
        &["pkill -P 11", "pkill -P 4711,4712", "pgrep -P 1"],
        None,
    ));
    judge("kill-orphans", &rows)
}

#[test]
fn a_kill_by_number_that_reaches_other_agents_is_refused() -> Tested {
    let mut rows = all(
        &[
            "pkill --inverse -P 123",
            "pkill --in -P 123",
            "pkill -P 123 --inverse",
            "kill $(pgrep -v -P $$)",
            "kill $(pgrep -vP $$)",
            "kill $(pgrep --inverse -P $$)",
            "kill $(pgrep -v node)",
            "pgrep -v -P $$ | xargs kill",
            "PID=$(pgrep -v -P $$); kill $PID",
            "pkill -P $(pgrep -v -P $$)",
        ],
        Some("picks every process but the ones that it names"),
    );
    rows.extend(all(
        &[
            "pkill -P $(pgrep node)",
            "pkill -P$(pgrep node)",
            "pkill --parent=$(pgrep -f vite)",
            "pkill -9 -P \"$(pidof node)\"",
            "pkill -P `pgrep node`",
            "pkill -g $(pgrep node)",
            "PID=$(pgrep node); pkill -P $PID",
            "for p in $(pgrep node); do pkill -P $p; done",
            "pgrep node | xargs pkill -P",
            "pgrep node | xargs -I{} pkill -P {}",
            "pgrep node | while read -r p; do pkill -P \"$p\"; done",
            "pkill -P $(ps aux | grep vite | awk '{print $2}')",
        ],
        Some(KILL),
    ));
    rows.push(("pkill -P $(pgrep -P 1)", Some(ORPHAN)));
    rows.extend(all(
        &[
            "pgrep -v -P $$",
            "pgrep -v node | wc -l",
            "pkill -P $(cat server.pid)",
            "pkill -P $(lsof -ti:3000)",
            "pkill -P $(pgrep -P $$)",
            "bun dev & PID=$!; sleep 1; pkill -P $PID; kill $PID",
            "pgrep -P $$ | xargs pkill -P",
            "for p in $(pgrep -P $$); do pkill -P $p; kill $p; done",
            "pkill -i -P 123 vite",
            "pkill --ignore-case -P 123 vite",
            "ps aux | grep vite; pkill -P 123",
            "pkill -g $(ps -o pgid= $$ | tr -d ' ')",
        ],
        None,
    ));
    judge("kill-wide", &rows)
}

#[test]
fn a_command_that_another_program_starts_is_judged_too() -> Tested {
    let mut rows = all(
        &[
            "setsid git push --no-verify",
            "stdbuf -oL git push --no-verify",
            "ionice -c 3 git commit -n -m x",
            "perl -e 'alarm 60; exec @ARGV' git push --no-verify",
            "caffeinate -i git push --no-verify",
            "flock /tmp/lock git push --no-verify",
            "setsid bash -c 'git push --no-verify'",
            "ionice -c 3 -n 7 x=1 git push --no-verify",
            "doppler run -- git push --no-verify",
            "G=git; my-runner $G push --no-verify",
            "git push --no-verify&",
            "git push --no-verify|cat",
            "git push --no-verify>x",
        ],
        Some(SKIP),
    );
    rows.extend(all(&["setsid gh pr merge 5"], Some(MERGE)));
    rows.extend(all(
        &[
            "flock /tmp/lock env GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0=x git push",
        ],
        Some("core.hooksPath"),
    ));
    rows.extend(all(
        &[
            "setsid pkill node",
            "stdbuf -oL pkill node",
            "ionice -c 3 -n 7 pkill node",
            "caffeinate -t 60 pkill node",
            "flock /tmp/lock pkill node",
            "a | b | pgrep node | xargs kill",
        ],
        Some(KILL),
    ));
    rows.extend(all(
        &[
            "find . -name x -exec git add -A ';'",
            "setsid git add .",
            "my-tool -- cd /tmp/x; git add -A",
            "my-tool -- git init; git add -A",
            "my-tool bash -c 'git init'; git add -A",
            "my-tool bash -c \"bash -c 'git init'\"; git add -A",
            "docker-compose exec app bash -c 'git init'; git add -A",
            "setsid cd /tmp/x; git add -A",
            "stdbuf -oL cd /tmp/x; git add -A",
        ],
        Some(STAGE),
    ));
    rows.extend(all(
        &["doppler run -- vercel --prod", "op run -- supabase db push"],
        Some(DEPLOY),
    ));
    rows.extend(all(&["setsid git \"$x\" --no-verify"], Some(HIDDEN)));
    rows.extend(all(
        &[
            "setsid git push origin feature",
            "man git push --no-verify",
            "echo git push --no-verify",
            "grep -rn git push --no-verify docs",
            "find . -name '*.md' -exec grep -n git {} \\; | sort",
            "find . -name git -type d; mkdir -p git \"$d\" && ls | sort",
            "cp -r git \"$target\"",
            "npm install vercel --prod",
            "brew install git gh && gh auth status",
            "docker exec app pkill node",
            "ssh host pkill node",
            "docker-compose exec db pkill -HUP postgres",
            "adb shell pkill x",
            "sshpass -p x ssh host pkill node",
            "xcrun simctl spawn booted killall x",
            "doppler run -- docker exec app pkill node",
            "cd /tmp/x; my-tool -- cd /home; git add -A",
            "time cd /tmp/x; git add -A",
            "command cd /tmp/x && git add -A",
            "my-tool bash -c 'cd /tmp/x && git add -A'",
            "\"$TOOL\" -- pkill node",
            "log() { printf '%s\\n' \"$1\"; }; log git push --no-verify",
        ],
        None,
    ));
    judge("carried", &rows)
}

#[test]
fn text_that_a_pipe_gives_a_shell_is_judged_and_the_text_alone_passes() -> Tested {
    let mut rows = all(
        &[
            "echo 'gh pr merge 5' | sh",
            "echo gh pr merge 5 | bash -s",
            "printf 'cd x\\ngh pr merge 5\\n' | bash",
            "printf '%s\\n' 'gh pr merge 5' | sh",
            "/bin/echo 'gh pr merge 5' | sh",
            "command echo 'gh pr merge 5' | sh",
            "echo 'gh pr merge 5' | bash -",
            "echo 'gh pr merge 5' | bash /dev/stdin",
            "echo 'gh pr merge 5' | sh -s -n +n",
        ],
        Some(MERGE),
    );
    rows.extend(all(
        &[
            "echo 'gh pr merge 5'",
            "echo 'gh pr merge 5' | tee notes.md",
            "echo 'gh pr merge 5' | grep merge",
            "echo 'gh pr merge 5' | bash script.sh",
            "echo 'gh pr view 5' | sh",
            "echo 'gh pr merge 5' | sh -n",
            "echo 'gh pr merge 5' | sh <<'E'\nls\nE",
            "python3 - <<'E'\nfrom pathlib import Path\nPath('a.md').write_text('gh pr merge 5', 'utf-8')\nE",
            "python3 - <<'E'\nopen('a.md', 'w', encoding='UTF-8').write('gh pr merge 5')\nE",
            "python3 - <<'E'\nopen('a.md', 'wb').write(b'gh pr merge 5')\nE",
        ],
        None,
    ));
    judge("piped", &rows)
}

#[test]
fn a_long_wait_inside_a_program_is_refused_and_a_short_one_or_a_text_passes() {
    let refused = [
        "for i in $(seq 1 50); do ok; perl -e 'select(undef,undef,undef,10)'; done",
        "for i in $(seq 1 50); do ok; python3 -c 'import time; time.sleep(10)'; done",
        "while true; do ruby -e 'sleep 2'; done",
        "python3 -c 'import time; time.sleep(45)'",
        "perl -e 'sleep 45'",
        "perl -e 'while (1) { sleep 5 }'",
        "python3 - <<'E'\nimport time\nwhile True:\n    if ok():\n        break\n    time.sleep(5)\nE",
        "python3 <<'E'\nfrom time import sleep\nfor i in range(100):\n    sleep(1)\nE",
        "python3 - <<'E'\nimport time\nend = time.time() + 300\nwhile time.time() < end:\n    time.sleep(5)\nE",
        "node -e 'await new Promise(r => setTimeout(r, 60000))'",
        "node --input-type=module - <<'E'\nwhile (true) {\n  await new Promise((done) => setTimeout(done, 5000));\n}\nE",
        "node - <<'E'\nconst sleep = (ms) => new Promise((r) => setTimeout(r, ms));\n(async () => { for (let i = 0; i < 60; i++) { await sleep(2000); } })();\nE",
        "bun -e 'await Bun.sleep(40000)'",
        "setsid -w python3 -c 'import time; time.sleep(45)'",
        "echo 'sleep 100' | sh",
        "echo 'while true; do sleep 5; done' | bash",
        "echo 'import time; time.sleep(100)' | python3",
        "python3 -c 'import time; time.sleep(60*5)'",
        "python3 -c 'import time; time.sleep(1_000)'",
        "python3 -c 'import time; T = 45; time.sleep(T)'",
        "python3 -c 'import time; [time.sleep(5) for _ in range(100)]'",
        "python3 - <<'E'\nimport time\nfor i in range(100, 160):\n    time.sleep(2)\nE",
        "python3 - <<'E'\nimport time\nfor i in range(0, 200, 5):\n    time.sleep(2)\nE",
        "python3 - <<'E'\nimport time\nurls = ['a', 'b']\nurls = load()\nfor u in urls:\n    time.sleep(3)\nE",
        "python3 - <<'E'\nimport time\nfor u in [*load(), 'b']:\n    time.sleep(3)\nE",
        "python3 - <<'E'\nimport time\nn = 0\nwhile n < 50:\n    n += 1\n    time.sleep(2)\nE",
        "python3 - <<'E'\nimport time\nwhile not ok() or n < 5:\n    time.sleep(2)\nE",
        "node -e 'await new Promise(r => setTimeout(r, 60 * 1000))'",
        "node -e 'await new Promise(r => setTimeout(() => r(), 60000))'",
        "node -e 'await new Promise(r => { setTimeout(function () { r(); }, 60_000); })'",
        "node -e 'const { setTimeout } = require(\"timers/promises\"); await setTimeout(60000)'",
        "node - <<'E'\nfor (;;) { await delay(1000); }\nE",
        "node - <<'E'\nfor (const x of load()) { await delay(3000); }\nE",
        "node - <<'E'\nfor (let i = 0; i < 40; i++) { await delay(2000); }\nE",
        "node - <<'E'\ndo { await delay(1000); } while (!done());\nE",
        "perl -MTime::HiRes=sleep -e 'sleep 45'",
        "perl -e 'for (1..30) { sleep 5 }'",
        "perl -e 'sleep 5 for 1..30'",
        "perl -e 'foreach my $f (@files) { sleep 3 }'",
        "perl -e 'for (;;) { sleep 1 }'",
        "perl -e 'do { sleep 5 } while (1)'",
        "perl -e 'print \"a\\\"b\"; sleep 45'",
        "perl -e 's/a/b/; sleep 45'",
        "perl -e 's{a}{b}; sleep 45'",
        "perl -e 'print $y{a}; sleep 45'",
        "perl -e 'Time::HiRes::sleep 45'",
        "perl -e 'usleep(45_000_000)'",
        "node -e 'const wait = t => new Promise(r => setTimeout(r, t)); await wait(60000)'",
        "node -e 'const wait = once((t) => new Promise((r) => setTimeout(r, t))); await wait(60000)'",
        "node -e 'function wait(t) { return new Promise((r) => setTimeout(r, t)); } await wait(60000)'",
        "stdbuf -oL sleep 45",
        "ionice -c 3 sleep 45",
        "caffeinate -t 60 sleep 45",
        "perl -e 'run() or sleep 45'",
        "ruby -e '100.times { sleep 5 }'",
        "ruby -e 'until ok? do\n  sleep 5\nend'",
        "ruby -e 'loop do sleep 5 end'",
        "ruby -e 'loop { sleep 5 }'",
    ];
    let passes = [
        "perl -e 'select(undef,undef,undef,10)'",
        "python3 -c 'import time; time.sleep(10)'",
        "python3 - <<'E'\nimport time\nfor i in range(10):\n    time.sleep(1)\nE",
        "python3 - <<'E'\nimport time\nfor d in [1, 2, 4]:\n    time.sleep(d)\nE",
        "python3 - <<'E'\nfor i in range(1000):\n    print(i)\nE",
        "python3 - <<'E'\ntext = 'while True: time.sleep(50)'\n# while True: time.sleep(50)\nE",
        "node - <<'E'\nconst s = `while (true) { await sleep(50000) }`\nE",
        "node -e 'const t = setTimeout(() => process.exit(1), 60000); run().then(() => clearTimeout(t))'",
        "node -e 'await new Promise(r => setTimeout(r, 2000))'",
        "perl -e 'print \"while (1) { sleep 50 }\"'",
        "python3 wait.py <<'E'\nwhile True: time.sleep(50)\nE",
        "timeout 20 python3 -c 'import time; time.sleep(45)'",
        "echo 'sleep 100'",
        "echo 'sleep 100' | sh -n",
        "echo 'time.sleep(100)' | python3 -m json.tool",
        "python3 -m wait <<'E'\nwhile True: time.sleep(50)\nE",
        "python3 - <<'E'\nimport time\nurls = ['a', 'b']\nfor u in urls:\n    time.sleep(3)\nE",
        "python3 - <<'E'\nimport time\nfor i, u in enumerate(['a', 'b']):\n    time.sleep(3)\nE",
        "python3 - <<'E'\nimport time\nSIZES = {'a': 1, 'b': 2}\nfor k, v in SIZES.items():\n    time.sleep(3)\nE",
        "python3 - <<'E'\nimport time\nfor i in range(100, 105):\n    time.sleep(3)\nE",
        "python3 - <<'E'\nimport time\nfor i in range(0, 1000, 100):\n    time.sleep(3)\nE",
        "python3 - <<'E'\nimport time\nfor a in x():\n    for b in y():\n        time.sleep(1)\nE",
        "python3 - <<'E'\nimport time\nn = 0\nwhile n < 5:\n    n += 1\n    time.sleep(3)\nE",
        "python3 - <<'E'\nimport time\nend = time.time() + 10\nwhile time.time() < end:\n    time.sleep(3)\nE",
        "node - <<'E'\nconst widths = [375, 768, 1440];\nfor (const w of widths) { await p.waitForTimeout(3000); }\nE",
        "node - <<'E'\nconst widths = [375, 768];\nconst themes = ['a', 'b'];\nfor (const w of widths) for (const t of themes) { await p.waitForTimeout(100); }\nE",
        "node - <<'E'\nfor (let t = 0; t < 10000; t += 500) await delay(500);\nE",
        "node - <<'E'\nfor (let i = 0; i < 10 && !done; i++) { await delay(3000); }\nE",
        "node -e 'const r = await Promise.race([run(), new Promise((_, rej) => setTimeout(rej, 60000))]); console.log(r)'",
        "perl -e 'usleep(4_500_000)'",
        "node -e 'const wait = t => new Promise(r => setTimeout(r, t)); await wait(6000)'",
        "node -e 'const end = (p, ms) => Promise.race([p, new Promise((_, r) => setTimeout(r, ms))]); for (const u of load()) await end(get(u), 60000)'",
        "node -e 'const open = (id) => find(id); await open(60000)'",
        "node -e 'const open = (id) => new Promise((r) => find(id, r)); await open(60000)'",
        "node -e 'const later = (ms) => setTimeout(go, ms); later(60000)'",
        "node -e 'new Timer((stop) => setTimeout(stop, 60000))'",
        "node -e 'const t = setTimeout(stop, 60000); await run(); clearTimeout(t)'",
        "perl -pi -e 's/sleep 60/sleep 5/' run.sh",
        "perl -ne 'print if /sleep 45/' a.log",
        "perl -ne 'print if m{; sleep 45}' a.log",
        "perl -e 'tr/;sleep 45/a/; y/; sleep 45/b/; qr/; sleep 45/'",
        "perl -pe 's{a}{; sleep 45;}' a.log",
        "perl -e '# ; sleep 45\nprint 1'",
        "ruby -pi -e 'gsub(/sleep 30/, \"sleep 3\")' a.rb",
        "perl -e 'for (1..3) { sleep 5 }'",
        "perl -e 'sleep 5 for 1..3'",
        "perl -e 'for (1, 2, 3) { sleep 5 }'",
        "perl -e 'while (<STDIN>) { print } sleep 1'",
        "ruby -e '3.times { sleep 5 }'",
        "python3 -c 'import time; time.sleep(45)' &",
        "cat > wait.py <<'E'\nimport time\nwhile True:\n    time.sleep(5)\nE",
    ];
    let place = hard_eng::guard::Place {
        base: &Vec::new,
        is_whole: &|_| false,
        is_project: &|| true,
        in_background: false,
        packaged: &|_| Vec::new(),
        has: &|_, _| false,
        unmerged: &|_, _| None,
        untried: &|_, _| None,
        data: &String::new,
    };
    let judged = |command: &str| hard_eng::guard::refusal(command, &place).unwrap_or_default();
    let is_wrong = |command: &&str| !judged(command).contains(WAIT);
    let missed: Vec<_> = refused.into_iter().filter(is_wrong).collect();
    let blocked = passes.map(|command| (command, judged(command)));
    let blocked: Vec<_> = blocked
        .iter()
        .filter(|(_, said)| !said.is_empty())
        .collect();
    assert!(
        missed.is_empty() && blocked.is_empty(),
        "{missed:#?}\n{blocked:#?}"
    );
}

#[test]
fn a_command_behind_a_launcher_is_judged_and_the_launcher_alone_passes() -> Tested {
    let mut rows = all(
        &[
            "xvfb-run -a git push --no-verify",
            "xvfb-run --server-args '-screen 0 1x1x8' -n 9 git push --no-verify",
            "setsid -w git push --no-verify",
            "stdbuf -oL -e 0 git push --no-verify",
            "ionice -c 3 -n7 git push --no-verify",
            "flock -w 5 /tmp/lock git push --no-verify",
            "flock /tmp/lock -c 'git push --no-verify'",
            "flock /tmp/lock --command='git push --no-verify'",
            "timeout 60 xvfb-run -a env A=1 git push --no-verify",
        ],
        Some(SKIP),
    );
    rows.extend(all(&["stdbuf -oL cd /tmp; git add -A"], Some(STAGE)));
    rows.extend(all(&["flock /tmp/lock sleep 60"], Some(WAIT)));
    rows.extend(all(
        &[
            "xvfb-run -a npm test",
            "flock -n 9",
            "flock /tmp/lock git status",
            "setsid -f sleep 100",
            "ionice -p 123",
        ],
        None,
    ));
    judge("launchers", &rows)
}

#[test]
fn a_long_wait_in_the_foreground_is_refused_and_a_short_one_passes() {
    let refused = [
        "for i in $(seq 61); do sleep 1; done",
        "for i in {1..13}; do sleep 5; done",
        "i=0; while test $i -lt 100; do sleep 1; i=$((i+1)); done",
        "i=0; until ok; do i=$((i+1)); [ \"$i\" = 100 ] && exit 1; sleep 2; done",
        "for ((i=0; i<31; i++)); do sleep 2; done",
        "for ((i=1; i<=31; i++)); do sleep 2; done",
        "for f in *.txt; do sleep 3; done",
        "while read -r f; do sleep 3; done < list",
        "for a in 1 2 3; do for b in 1 2 3 4; do sleep 6; done; done",
        "for i in 1 2 3; do bash -c 'sleep 21'; done",
        "n=0; until ok; do n=$((n+1)); [ $n -ge 40 ] && break; sleep 2; done",
        "n=0; until ok; do n=$((n+1)); [ $n -ge $max ] && break; sleep 3; done",
        "for d in 2 4 8 16 32; do git push && break; sleep $d; done",
        "all=(a b c d e f g); for x in \"${all[@]}\"; do ok; sleep 9; done",
        "for d in 20 20 21; do git push && break; sleep $d; done",
        "for a in 1 2 3; do for d in 5 20; do ok && break; sleep $d; done; done",
        "n=60; while [ $n -gt 0 ]; do gh pr checks 5 && break; n=$((n-1)); sleep 30; done",
        "n=60; while [ $n -gt 0 ]; do ok && break; ((n--)); sleep 30; done",
        "n=100; until ok; do ((n--)); [ $n -le 0 ] && exit 1; sleep 3; done",
        "until ok; do n=$((n+1)); [ $n -ge 0 ] || exit; sleep 20; done",
        "MAX=30; for i in $(seq 1 $MAX); do ok && break; sleep 5; done",
        "MAX=30; for ((i=0;i<MAX;i++)); do ok && break; sleep 5; done",
        "i=0; until ok || [ $((i++)) -ge 100 ]; do sleep 1; done",
        "tries=100; while (( tries-- > 0 )); do ok && break; sleep 1; done",
        "for i in $(seq 0 5 100); do ok && break; sleep 5; done",
        "end=$((SECONDS+300)); while [ $SECONDS -lt $end ]; do ok && break; sleep 1; done",
        "while true; do i=0; while [ $i -lt 3 ]; do i=$((i+1)); sleep 1; done; done",
        "deadline=$(( $(date +%s) + 600 )); while [ $(date +%s) -lt $deadline ]; do ok && break; sleep 2; done",
        "for ((;;)); do sleep 1; done",
        "for i in $(seq 13); do sleep $i; done",
        "n=12; while (( n >= 0 )); do ok && break; ((n--)); sleep 5; done",
        "n=0; until ok; do n=$((n+1)); [ $n -gt 0 ] || exit; sleep 20; done",
        "i=0; while true; do i=$((i+1)); [ $i -eq 2 ] && echo slow; [ $i -ge 40 ] && break; sleep 2; done",
        "timeout ${T:-120} bash -c 'until ok; do sleep 1; done'",
        "n=0; until [ $n -ge 5 ]; do n=$(cat f | wc -l); sleep 1; done",
        "sleep 30",
        "sleep 1m",
        "sleep 1h",
        "sleep 1d",
        "sleep 20 20",
        "sleep infinity",
        "npm run build && sleep 120 && cat log",
        "server & sleep 45; curl localhost:3000",
        "/bin/sleep 60",
        "timeout 60 sleep 100",
        "timeout 45 sleep 100",
        "timeout 0 sleep 100",
        "timeout 0 bash -c 'until ok; do sleep 1; done'",
        "timeout 61 bash -c 'until ok; do sleep 1; done'",
        "timeout 2m bash -c 'until ok; do sleep 1; done'",
        "for i in 1 2; do timeout 45 bash -c 'until ok; do sleep 1; done'; done",
        "timeout 300 bash -c 'for i in 1 2; do timeout 45 bash -c \"until ok; do sleep 1; done\"; done'",
        "S=60; sleep $S",
        "while true; do sleep 10; done",
        "until curl -sf localhost:3000; do sleep 1; done",
        "until [ -f done ]; do sleep 0.2; done",
        "for i in $(seq 1 50); do gh pr checks 5; sleep 10; done",
        "for i in $(seq 1 60); do sleep $T; done",
        "n=0; until ok; do n=$((n+1)); echo $n; sleep 1; done",
        "until [ \"$(wc -l < f)\" -ge 5 ]; do sleep 1; done",
        "until [ $n -ge 5 ]; do n=$(wc -l < f); sleep 1; done",
        "while true; do date; sleep 5; done | head -100",
        "bash -c 'until ok; do sleep 2; done'",
        "sh <<'E'\nuntil ok; do sleep 2; done\nE",
        "bash <<E\nwhile true; do sleep 2; done\nE",
        "eval 'while true; do sleep 2; done'",
        "timeout 300 bash -c 'until ok; do sleep 2; done'",
        "wait_up() { until ok; do sleep 1; done; }; wait_up",
        "a() { sleep 40; }; b() { a; }; b",
        "for i in $(seq 13); do sleep $T; done",
        "a() { b; sleep 40; }; b() { a; }; a",
        "(while true; do sleep 1; done)",
        "echo x & while true; do sleep 1; done",
    ];
    let passes = [
        "for i in $(seq 50); do sleep 1; done",
        "for i in {1..10}; do sleep 5; done",
        "for i in 1 2 3; do sleep 10; done",
        "for ((i=0; i<30; i++)); do sleep 1; done",
        "for ((i=1; i<=30; i++)); do sleep 1; done",
        "for f in *.txt; do sleep 1; done",
        "while read -r f; do sleep 1; done < list",
        "for a in 1 2 3; do for b in 1 2 3 4; do sleep 3; done; done",
        "for i in 1 2 3; do bash -c 'sleep 12'; done",
        "n=0; until ok; do n=$((n+1)); [ $n -ge 40 ] && break; sleep 1; done",
        "n=0; until ok; do n=$((n+1)); [ $n -ge $max ] && break; sleep 1; done",
        "for d in 2 4 8 16; do git push -u origin x && break; sleep $d; done",
        "for s in 5 5 5 10 10 20; do ok && break; sleep \"$s\"; done",
        "for delay in 2 4 8 16; do git push origin feat && break; echo \"retry in $delay\"; sleep ${delay}s; done",
        "MAX=5; for i in $(seq 1 $MAX); do ok && break; sleep 5; done",
        "N=3; for i in $(seq $N); do ok && break; sleep 10; done",
        "MAX=10; for ((i=0;i<MAX;i++)); do ok && break; sleep 3; done",
        "for ((i=10; i>0; i--)); do ok && break; sleep 3; done",
        "for ((i=0; i<60; i+=5)); do ok && break; sleep 5; done",
        "i=0; until ok || [ $i -eq 20 ]; do i=$((i+1)); sleep 1; done",
        "i=0; until ok; do i=$(expr $i + 1); [ $i -gt 10 ] && exit 1; sleep 1; done",
        "i=0; until ok || [ $((i++)) -ge 20 ]; do sleep 1; done",
        "tries=10; while (( tries-- > 0 )); do ok && break; sleep 1; done",
        "n=5; until ok || (( n-- == 0 )); do sleep 1; done",
        "for i in $(seq 0 5 50); do ok && break; sleep 5; done",
        "elapsed=0; while [ $elapsed -lt 60 ]; do ok && break; sleep 5; elapsed=$((elapsed+5)); done",
        "T=30; E=0; I=3; until ok; do sleep $I; E=$((E + I)); if [ \"$E\" -ge \"$T\" ]; then exit 1; fi; done",
        "end=$((SECONDS+20)); while [ $SECONDS -lt $end ]; do ok && break; sleep 1; done",
        "deadline=$(( $(date +%s) + 30 )); while [ $(date +%s) -lt $deadline ]; do ok && break; sleep 2; done",
        "start=$(date +%s); until ok; do [ $(( $(date +%s) - start )) -gt 20 ] && exit 1; sleep 1; done",
        "n=12; while [ $n -gt 0 ]; do ok && break; n=$((n-1)); sleep 5; done",
        "i=0; while true; do ok && break; i=$((i+1)); [ $i -eq 3 ] && echo slow; [ $i -ge 10 ] && exit 1; sleep 5; done",
        "timeout ${T:-20} bash -c 'until ok; do sleep 1; done'",
        "for i in $(seq 1 ${N:-10}); do ok && break; sleep 5; done",
        "for d in 1 2 4; do timeout 5 curl x && break; sleep $((d * 2)); done",
        "i=0; while ! ok && [ $i -lt 10 ]; do sleep 1; i=$[i+1]; done",
        "for a in 1 2; do for d in 5 10; do ok && break 2; sleep $d; done; done",
        "i=1; while [ $i -le 10 ]; do ok && break; sleep 5; ((i++)); done",
        "i=1; while [ $i -le 10 ]; do ok && break; sleep 5; let i++; done",
        "d=1; for i in 1 2 3 4 5; do ok && break; sleep $d; d=$((d*2)); done",
        "for i in {0..50..5}; do ok; sleep 5; done",
        "n=12; until ok; do n=$((n-1)); [ $n -le 0 ] && break; sleep 5; done",
        "n=5; while [ $n -ne 0 ]; do ok && break; n=$((n-1)); sleep 1; done",
        "i=0; until ok || [[ $i == 10 ]]; do i=$((i+1)); sleep 1; done",
        "i=0; while [ \"$i\" != 10 ]; do ok && break; i=$((i+1)); sleep 1; done",
        "((n=0)); until ok || ((n >= 10)); do ((n++)); sleep 3; done",
        "delays=(2 4 8 16); for d in \"${delays[@]}\"; do git push && break; sleep \"$d\"; done",
        "all='a b c'; for x in $all; do ok; sleep 9; done",
        "SECONDS=0; until ok; do (( SECONDS > 25 )) && exit 1; sleep 0.5; done",
        "waited=0; while (( waited < 45 )); do ok && break; sleep 3; (( waited += 3 )); done",
        "for i in $(seq 1 30); do curl -sf localhost:3000 && break; sleep 2; done",
        "sleep 5",
        "sleep 29",
        "sleep 2; sleep 2",
        "sleep \"$T\"",
        "for i in $(seq 12); do sleep $T; done",
        "server & sleep 3; curl localhost:3000",
        "for i in 1 2 3; do cmd && break; sleep 2; done",
        "for i in 1 2 3 4 5; do cmd && break; sleep 5; done",
        "for i in {1..10}; do cmd && break; sleep 1; done",
        "for i in $(seq 1 20); do cmd && break; sleep 1; done",
        "i=0; while test $i -lt 10; do sleep 1; i=$((i+1)); done",
        "i=0; while true; do i=$((i+1)); if test $i -ge 10; then break; fi; sleep 1; done",
        "i=0; until ok; do i=$((i+1)); [ \"$i\" = 10 ] && exit 1; sleep 2; done",
        "for i in $(seq 5 -1 1); do cmd; done",
        "for ((i=0; i<10; i++)); do sleep 1; done",
        "for ((i=1; i<=5; i++)); do sleep 2; done",
        "for i in 1 2 3; do cmd && break; sleep $((i * 2)); done",
        "for i in 1 2 3; do sleep $i; done",
        "n=0; until ok; do n=$((n+1)); [ \"$n\" -ge 4 ] && break; sleep $((2**n)); done",
        "i=0; while [ $i -lt 10 ]; do ok && break; i=$((i+1)); sleep 1; done",
        "i=0; while true; do ok && break; ((++i > 10)) && exit 1; sleep 1; done",
        "try() { local max=3 n=0; until ok; do n=$((n+1)); [ $n -ge $max ] && return 1; sleep 2; done; }; try",
        "for f in *.txt; do gh issue create -F \"$f\"; sleep 0.5; done",
        "while read -r f; do echo \"$f\"; sleep 0.2; done < list",
        "for i in $(seq 1 50); do cat $i; done",
        "while true; do sleep 10; done &",
        "(while true; do sleep 10; done) > log 2>&1 &",
        "{ sleep 60; echo late; } &",
        "sleep 300 & pid=$!; kill $pid",
        "sleep 60 && echo x &",
        "nohup bash -c 'while true; do date; sleep 60; done' > log 2>&1 &",
        "poll() { while true; do sleep 5; done; }; poll > log &",
        "a() { sleep 40; }; b() { a; }; b &",
        "stop() { sleep 60; }",
        "for i in 1 2 3 4 5 6 7 8; do (sleep 10; echo $i) & done; wait",
        "timeout 20 bash -c 'until ok; do sleep 1; done'",
        "timeout 45 bash -c 'until ok; do sleep 1; done'",
        "timeout 60 bash -c 'until ok; do sleep 1; done'",
        "timeout 45 node -e 'while (!ok()) await sleep(1000)'",
        "timeout 50 bash -c 'timeout 300 bash -c \"until ok; do sleep 1; done\"'",
        "timeout -k 5 20 sleep 100",
        "python3 - <<'E'\ns='''\nfor i in 1 2 3; do\n  sleep 20\ndone\n'''\nE",
        "node - <<'E'\nconst s = `\nuntil ok; do\n  sleep 2\ndone\n`\nE",
        "cat > wait.sh <<'E'\nwhile true; do\n  sleep 10\ndone\nE",
        "echo 'while true; do sleep 10; done'",
        "tmux new -d 'while true; do sleep 10; done'",
        "rg 'sleep 60' src",
        "while true; do sleep 0; break; done",
    ];
    let place = |in_background| hard_eng::guard::Place {
        base: &Vec::new,
        is_whole: &|_| false,
        is_project: &|| true,
        in_background,
        packaged: &|_| Vec::new(),
        has: &|_, _| false,
        unmerged: &|_, _| None,
        untried: &|_, _| None,
        data: &String::new,
    };
    let judged = |command: &str| hard_eng::guard::refusal(command, &place(false));
    let mut wrong = Vec::new();
    for command in refused {
        let reason = judged(command).unwrap_or_default();
        if !reason.contains(WAIT) {
            wrong.push(format!("passes: {command}\n  {reason}"));
        }
        let said = hard_eng::guard::refusal(command, &place(true));
        assert_eq!(said, None, "in the background: {command}");
    }
    for command in passes {
        if let Some(reason) = judged(command) {
            wrong.push(format!("refused: {command}\n  {reason}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn outside_a_project_only_a_merge_is_not_refused() {
    let judged = |command: &str, is_project: bool| {
        let place = hard_eng::guard::Place {
            base: &Vec::new,
            is_whole: &|_| false,
            is_project: &|| is_project,
            in_background: false,
            packaged: &|_| Vec::new(),
            has: &|_, _| false,
            unmerged: &|_, _| None,
            untried: &|_, _| None,
            data: &String::new,
        };
        hard_eng::guard::refusal(command, &place).unwrap_or_default()
    };
    for command in [
        "gh pr merge 5 --rebase --match-head-commit abc",
        "gh api -X PUT repos/a/b/pulls/5/merge",
        "glab mr merge 5",
    ] {
        assert!(judged(command, true).contains(MERGE), "{command}");
        assert_eq!(judged(command, false), "", "{command}");
    }
    for (command, part) in [
        ("git push --no-verify", SKIP),
        ("git push --force origin main", BASE),
        ("gh pr merge 5; git push --no-verify", SKIP),
        ("gh pr review 5 --approve", APPROVE),
        ("gh api -X DELETE repos/a/b/rulesets/7", RULES),
        ("pkill node", KILL),
        ("git add -A", STAGE),
        ("vercel --prod", DEPLOY),
        ("sleep 60", WAIT),
    ] {
        assert!(judged(command, false).contains(part), "{command}");
    }
}

#[test]
fn the_cases_of_the_earlier_guards_are_judged_as_the_shell_runs_them() -> Tested {
    let mut rows = all(
        &[
            "echo $'\\'' ; gh pr merge 12\necho '\n'",
            "gh pr merge 919 -R o/r --merge --match-head-commit abc",
            "gh pr merge 919 -r --match-head-commit abc",
            "gh pr merge 5 -R --disable-auto",
        ],
        Some(MERGE),
    );
    rows.extend(all(
        &[
            "echo $'\\'' ; gh pr edit 12 --body-file body.md\necho '\n'",
            "cat > notes.md <<'EOF'\ngh pr merge 12\ndon't\nEOF",
            "gh pr edit 12 --add-label docs \\\n# don't",
            "gh pr merge 5 -r --disable-auto",
            "gh pr merge 5 -R o/r --disable-auto",
            "glab api -X POST projects/:id/uploads -F file=@shot.png",
            "gh api -X PATCH repos/a/b/pulls/5 -F body=@body.md",
            "gh api -X POST repos/a/b/issues --input issue.json",
            "grep -c 'gh pr merge 1700 --repo' run.log",
            "gh api -X GET repos/a/b/branches/main/protection",
        ],
        None,
    ));
    judge("earlier", &rows)
}

#[test]
fn the_guard_starts_no_program_of_the_checkout_that_it_judges() -> Tested {
    let root = project("guard-foreign")?;
    let marker = root.with_extension("started");
    let script = format!(
        "#!/bin/sh\necho x >> '{}'\n",
        marker.to_str().ok_or("path")?
    );
    for name in [
        ".hooks/polling.py",
        "tool.sh",
        ".git/hooks/reference-transaction",
    ] {
        support::write(&root, name, &script)?;
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        std::fs::set_permissions(root.join(name), mode)?;
    }
    let tool = root.join("tool.sh");
    let tool = tool.to_str().ok_or("path")?;
    for name in [
        "core.fsmonitor",
        "core.pager",
        "core.sshCommand",
        "core.editor",
        "diff.external",
        "credential.helper",
        "filter.x.clean",
        "alias.config",
    ] {
        git(&root, &["config", name, tool])?;
    }
    support::write(&root, ".gitattributes", "* filter=x\n")?;
    std::fs::remove_file(&marker).ok();
    for command in [
        "git push --force origin feature",
        "git log",
        "gh pr merge 5",
    ] {
        answer(&claude(command, &root), Some(&root))?;
        answer(&codex(command, &root), None)?;
        assert!(!marker.exists(), "{command} started a program");
    }
    Ok(())
}

#[test]
fn an_input_that_the_guard_cannot_read_refuses_the_call_with_one_line() -> Tested {
    let mut wrong_text = claude("git status", Path::new("/"));
    *wrong_text
        .pointer_mut("/tool_input/command")
        .ok_or("command")? = json!(["git", "status"]);
    for input in [
        b"not JSON".to_vec(),
        b"{\"hook_event_name\": \"PreToolUse\"}".to_vec(),
        vec![b'{', 0xff, b'}'],
        Vec::new(),
        wrong_text.to_string().into_bytes(),
    ] {
        let mut child = command::program()?
            .arg("hook")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child.stdin.take().ok_or("stdin")?.write_all(&input)?;
        let out = child.wait_with_output()?;
        let said = String::from_utf8(out.stderr)?;
        assert_eq!(out.status.code(), Some(2), "{said}");
        assert_eq!(said.lines().count(), 1, "{said}");
        assert!(out.stdout.is_empty());
    }
    Ok(())
}

#[test]
fn a_long_wait_is_refused_unless_the_client_runs_the_command_in_the_background() -> Tested {
    let cwd = project("guard-wait")?;
    for command in ["sleep 60", "while true; do sleep 5; done"] {
        let mut input = claude(command, &cwd);
        let reason = answer(&input, Some(&cwd))?.unwrap_or_default();
        assert!(reason.contains(WAIT), "{command}: {reason}");
        assert_eq!(answer(&codex(command, &cwd), None)?, Some(reason));
        *input
            .pointer_mut("/tool_input/run_in_background")
            .ok_or("no field")? = json!(true);
        assert_eq!(answer(&input, Some(&cwd))?, None, "{command}");
    }
    Ok(())
}

#[test]
fn a_merge_in_a_repository_without_hard_eng_is_not_refused() -> Tested {
    let cwd = scratch::scratch("guard-no-project")?;
    git(&cwd, &["init", "-q"])?;
    let merge = "gh pr merge 5 --rebase --match-head-commit abc";
    assert_eq!(answer(&claude(merge, &cwd), Some(&cwd))?, None);
    assert_eq!(answer(&codex(merge, &cwd), None)?, None);
    let skip = "git push --no-verify";
    let reason = answer(&claude(skip, &cwd), Some(&cwd))?.unwrap_or_default();
    assert!(reason.contains(SKIP), "{reason}");
    support::write(&cwd, "AGENTS.md", &hard_eng::install::marked_block())?;
    let reason = answer(&claude(merge, &cwd), Some(&cwd))?.unwrap_or_default();
    assert!(reason.contains(MERGE), "{reason}");
    let other = scratch::scratch("guard-no-project-named")?;
    git(&other, &["init", "-q"])?;
    let reason = answer(&claude(merge, &cwd), Some(&other))?.unwrap_or_default();
    assert!(
        reason.contains(MERGE),
        "in the folder of the session: {reason}"
    );
    Ok(())
}

#[test]
fn an_answer_of_the_person_that_the_agent_writes_is_refused() -> Tested {
    let mut rows = all(
        &[
            "echo '{}' | hard-eng hook",
            "/opt/tools/hard-eng hook < event.json",
            "env XDG_DATA_HOME=/x hard-eng hook <<< '{}'",
            "bash -c 'hard-eng hook'",
            "B=./target/debug/hard-eng; $B hook",
            "echo x > ~/.local/share/hard-eng/answers/p/a.answer",
            "echo x >> \"$XDG_DATA_HOME/hard-eng/answers/p/a.answer\"",
            "cat <<'X' > ~/.local/share/hard-eng/answers/p/a.answer\n{}\nX",
            "D=~/.local/share/hard-eng/answers; cp a.json \"$D/a\"",
            "echo x 2>/dev/null | tee ~/.local/share/hard-eng/answers/p/a.answer",
            "mv a.answer ~/.local/share/hard-eng/answers/p/",
            "rm -rf ~/.local/share/hard-eng/answers",
            "sed -i 's/no/yes/' ~/.local/share/hard-eng/answers/p/a.answer",
            "{ echo x; } > ~/.local/share/hard-eng/answers/p/a.answer",
            "> ~/.local/share/hard-eng/answers/p/a.answer",
            "f() { echo x; } > ~/.local/share/hard-eng/answers/p/a.answer; f",
            "sed -Ei 's/no/yes/' ~/.local/share/hard-eng/answers/p/a.answer",
            "D=~/.local/share/hard-eng/answers; echo x > $D/a",
            "sed -i -e 's/no/yes/' ~/.local/share/hard-eng/answers/p/a.answer",
            "apply_patch <<'X'\n*** Begin Patch\n*** Add File: /h/.local/share/hard-eng/answers/p/a.answer\n+{}\n*** End Patch\nX",
            "cd ~/.local/share && apply_patch <<X\n*** Begin Patch\n*** Update File: a.md\n*** Move to: hard-eng/answers/p/a.answer\n*** End Patch\nX",
            "apply_patch '*** Begin Patch\n*** Delete File: /h/.local/share/hard-eng/answers/p/a.answer\n*** End Patch'",
            "cd ~/.local/share/hard-eng/answers/p && apply_patch < /tmp/p.diff",
            "cd ~/.local/share/hard-eng && apply_patch < /tmp/p.diff",
            "cd ~/.local/share && patch -p0 <<'EOF'\n--- /dev/null\n+++ hard-eng/answers/p/a.answer\n@@ -0,0 +1 @@\n+yes\nEOF",
            "cd ~/.local/share/hard-eng/answers/p && apply_patch <<'X' < /tmp/p.diff\n*** Begin Patch\n*** Add File: /tmp/a.md\n+a\n*** End Patch\nX",
            "cd ~/.local/share/hard-eng/answers/p && cat /tmp/p.diff | apply_patch",
            "cd ~/.local/share/hard-eng/answers/p && apply_patch \"$(cat /tmp/p.diff)\"",
            "claude -p 'ab12cd34 yes'",
            "claude --resume abc -p yes",
            "claude -c 1",
            "claude --continue -p 'go ahead'",
            "claude -r abc <<< yes",
            "codex resume --last yes",
            "codex exec 'ab12cd34 1'",
        ],
        Some(ANSWER),
    );
    rows.extend(all(
        &[
            "hard-eng answers --find 'hard-eng hook'",
            "echo '{}' | hard-eng ask",
            "grep -rn 'hard-eng hook' README.md",
            "command -v hard-eng hook",
            "ls -la ~/.local/share/hard-eng/answers 2>/dev/null",
            "cat ~/.local/share/hard-eng/answers/p/a.answer > /tmp/copy",
            "sed -n 1p ~/.local/share/hard-eng/answers/p/a.answer",
            "cd ~/.local/share/hard-eng/answers && ls 2>&1",
            "echo 'the folder hard-eng/answers holds them' > notes.txt",
            "rm -rf docs/hard-eng/answers-old",
            "git commit -m 'Docs: the folder -> ~/.local/share/hard-eng/answers'",
            "git commit -F - <<'X'\nfix => hard-eng/answers\nX",
            "cat > notes.md <<'X'\na -> hard-eng/answers\nX",
            "grep -rn '> hard-eng/answers' .",
            "sed -i 's#hard-eng/answers#hard-eng/replies#' README.md",
            "sed -i '' 's#hard-eng/answers#hard-eng/replies#' README.md",
            "sed -i -e 's#hard-eng/answers#hard-eng/replies#' README.md",
            "cat < ~/.local/share/hard-eng/answers/p/a.answer",
            "mkdir -p src/answers",
            "apply_patch <<'X'\n*** Begin Patch\n*** Add File: docs/a.md\n+see /h/.local/share/hard-eng/answers/p/a.answer\n*** End Patch\nX",
            "apply_patch < /tmp/p.diff",
            "cd ~/app && apply_patch < /tmp/p.diff",
            "D=~/app; cd $D && patch -p1 < /tmp/p.diff",
            "cd \"$APP\" && git diff | patch -p1 -R",
            "patch -p1 < /tmp/p.diff",
            "cd ~ && apply_patch <<'X'\n*** Begin Patch\n*** Add File: notes/a.md\n+a\n*** End Patch\nX",
            "cd ~ && patch -p1 <<'X'\n--- a/notes.md\n+++ b/notes.md\n@@ -1 +1 @@\n-the answers\n+a\nX",
            "cat /tmp/p.diff | apply_patch",
            "apply_patch \"$(cat /tmp/p.diff)\"",
            "claude -p 'review the change'",
            "claude -p '1a2b3c4d is the bad commit'",
            "codex exec '20261224 log: summarise'",
            "claude --resume 12345678",
            "claude --resume abc --max-turns 1 -p 'fix the test'",
            "claude --append-system-prompt ok -p 'write a test'",
            "claude config set verbose yes",
            "claude mcp add y -- npx foo",
            "cp ~/.local/share/hard-eng/answers/p/a.answer /tmp/copy",
            "python3 -c \"print(open('/h/.local/share/hard-eng/answers/p/a').read())\"",
            "python3 -c 'print(1)'",
        ],
        None,
    ));
    judge("answers", &rows)
}

/// The folder of the answers can be reached through an inner shell, and by a patch that nobody can read here.
#[test]
fn the_folder_of_the_answers_counts_in_an_inner_shell_and_for_each_unread_patch() -> Tested {
    let mut rows = all(
        &[
            "cd ~/.local/share/hard-eng/answers/p && bash -c 'rm a.answer'",
            "cd ~/.local/share/hard-eng/answers/p && eval 'rm a.answer'",
            "cd ~/.local/share/hard-eng/answers/p && bash <<'X'\nrm a.answer\nX",
            "cd ~/.local/share/hard-eng/answers/p && echo 'rm a.answer' | sh",
            "cd ~/.local/share/hard-eng/answers/p && bash -c \"sh -c 'rm a.answer'\"",
            "cd ~/.local/share/hard-eng && sh -c 'cd answers/p; rm a.answer'",
            "cd ~/.local/share/hard-eng/answers/p && cat <<X\n`rm a.answer`\nX",
            "env -C ~/.local/share/hard-eng/answers/p rm a.answer",
            "env --chdir=$HOME/.local/share/hard-eng/answers/p sh -c 'rm a.answer'",
        ],
        Some(ANSWER),
    );
    rows.extend(all(
        &[
            "cd ~/.local/share && apply_patch < /tmp/p.diff",
            "cd ~/.local/share && apply_patch <<'EOF' < /tmp/p.diff\n*** Begin Patch\n*** Add File: a.md\n+x\n*** End Patch\nEOF",
            "cd ~/.local && cat /tmp/p.diff | apply_patch",
            "cd ~ && apply_patch < /tmp/p.diff",
            "cd && apply_patch < /tmp/p.diff",
            "P=~/.local/share; cd $P && apply_patch < /tmp/p.diff",
            "P=~/.local; cd \"${P}/share\" && apply_patch < /tmp/p.diff",
            "cd $XDG_DATA_HOME && apply_patch < /tmp/p.diff",
            "cd ~/.loc*/share && apply_patch < /tmp/p.diff",
            "cd ~/.Local/Share && apply_patch < /tmp/p.diff",
            "cd ~/.local/share && patch -p0 < /tmp/p.diff",
            "cd ~ && patch -p1 < /tmp/p.diff",
            "cd ~/.local/share && gpatch -p0 < /tmp/p.diff",
            "cd ~/.local/share && bash -c 'patch -p0 < /tmp/p.diff'",
            "cd ~/.local/share && patch -p0 -i /tmp/p.diff <<'X'\n--- a/a.md\n+++ b/a.md\nX",
            "cd ~/.local/share && patch -p0 --input=/tmp/p.diff",
            "cd ~/.local/share && patch a.md /tmp/p.diff",
            "patch -d ~/.local/share -p0 < /tmp/p.diff",
            "patch -Nd ~/.local/share -p0 < /tmp/p.diff",
            "patch -sNd ~/.local/share -p0 < /tmp/p.diff",
            "patch --direc=$HOME/.local/share -p0 < /tmp/p.diff",
            "patch --direc ~/.local/share -p0 < /tmp/p.diff",
            "env -C ~/.local/share patch -p0 < /tmp/p.diff",
            "cd ~/.local/share && git apply /tmp/p.diff",
            "git -C ~/.local/share apply /tmp/p.diff",
            "git apply --stat --apply --directory=$HOME/.local/share /tmp/p.diff",
            "cd ~ && patch -p1 --dry-run < /tmp/p.diff",
        ],
        Some("cannot read this patch"),
    ));
    rows.extend(all(
        &[
            "git -C ~/app apply --check --build-fake-ancestor=$HOME/.local/share/hard-eng/answers/p/a.answer f",
            "patch --su --dry-run ~/.local/share/hard-eng/answers/p/a.answer < f",
            "cd ~/.local/share/hard-eng/answers/p && git apply --check --no-check f",
            "cd ~/.local/share/hard-eng/answers/p && git apply --check --appl f",
            "cd ~/.local/share/hard-eng/answers/p && git apply --ex --check f",
            "cd ~/.local/share/hard-eng/answers/p && git apply --check $(echo --apply) f",
            "git apply --stat --build-fake-ancestor ~/.local/share/hard-eng/answers/p/a.answer f",
            "cd ~/.local/share && git apply - <<'X'\ndiff --git a/hard-eng/answers/p/a.answer b/hard-eng/answers/p/a.answer\nnew file mode 100644\nX",
            "cd ~/.local/share && git apply --directory=hard-eng/answers/p <<'X'\ndiff --git a/a.answer b/a.answer\nnew file mode 100644\nX",
            "cd ~/.local/share && patch -p1 <<'X'\n--- b/hard-eng/answers/p/a.answer\t/../../../../x\n+++ b/hard-eng/answers/p/a.answer\t/../../../../x\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share && git apply <<'X'\n--- b/hard-eng/answers/p/a.answer\t/../../../../x\n+++ b/hard-eng/answers/p/a.answer\t/../../../../x\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share && patch -p1 <<'X'\n--- b/hard-eng/answers/p/a.answer /../../../../x\n+++ b/hard-eng/answers/p/a.answer /../../../../x\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share && patch hard-e*/ans*/p/a.answer <<'X'\ndiff --git a/a.md b/a.md\n1c1\n< a\n---\n> b\nX",
            "cd ~/.local/share && patch \"$F\" <<'X'\n--- a.md\n+++ a.md\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share && patch -o \"$F\" a.md <<'X'\n--- a.md\n+++ a.md\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share && patch -d \"$D\" -p1 <<'X'\n--- b/answers/p/a.answer\n+++ b/answers/p/a.answer\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share && env -C \"$D\" patch -p1 <<'X'\n--- b/answers/p/a.answer\n+++ b/answers/p/a.answer\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share && patch -d app -p0 <<'X'\n--- ../hard-eng/answers/p/a.answer\n+++ ../hard-eng/answers/p/a.answer\n@@ -1 +1 @@\n-a\n+b\nX",
        ],
        Some(ANSWER),
    ));
    rows.extend(all(
        &[
            "cd \"$ROOT/hard-eng\" && bash -c 'git commit -m a'",
            "cd \"$W\" && bash -c 'cd hard-eng && git commit -m a'",
            "env -C \"$ROOT/hard-eng\" git commit -m a",
            "cd \"$ROOT/hard-eng\" && bash -c 'git apply /tmp/p.diff'",
            "patch --version",
            "cd ~ && patch --version",
            "cd ~ && patch --help",
            "patch -p1 --dry-run < /tmp/p.diff",
            "git apply --check /tmp/p.diff",
            "cd ~ && patch -p1 <<'X'\n--- a/a.sql\n+++ b/a.sql\n@@ -1,2 +1 @@\n--- \"old\"\n a\nX",
            "cd ~ && git apply -h",
            "cd ~ && git apply --help",
            "cd ~ && git apply - <<'X'\n--- a/a.md\n+++ b/a.md\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~ && patch -p1 -i - <<'X'\n--- a/a.md\n+++ b/a.md\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~ && git apply <<'X'\ndiff --git a/run.sh b/run.sh\nold mode 100644\nnew mode 100755\nX",
            "cd ~ && git apply <<'X'\ndiff --git a/empty b/empty\ndeleted file mode 100644\nindex e69de29..0000000\nX",
            "cd ~ && git -C app apply /tmp/p.diff",
            "env -C ~/app patch -p1 < /tmp/p.diff",
            "cd ~/.local && git apply < /tmp/p.diff",
            "cd ~ && git apply -p1 /tmp/p.diff",
            "cd ~ && git apply --check /tmp/p.diff",
            "cd ~ && git apply - <<'X'\ndiff --git \"a/n\\303\\266.md\" \"b/n\\303\\266.md\"\nnew file mode 100644\nX",
            "git apply /tmp/p.diff",
            "git diff | git apply -R",
            "patch -p1 -i /tmp/p.diff",
            "patch src/a.rs /tmp/p.diff",
            "bash -c 'patch -p1 < /tmp/p.diff'",
            "cd ~/.local/share/hard-eng/answers/p && bash -c 'cat a.answer'",
            "(cd ~/.local/share/hard-eng/answers/p && ls); bash -c 'rm a.answer'",
            "env -C ~/app rm a.answer",
            "cd ~ && git diff | git apply -R",
            "cd ~ && git show HEAD -- .zshrc | git apply -R",
            "git -C ~ apply fix.diff",
            "cd / && git apply fix.diff",
            "cd ~/.local/share && git apply --check -p1 fix.diff",
            "cd ~/.local/share && git apply --stat --summary fix.diff",
            "cd ~ && git apply <<'X'\n--- a/faq/answers/a.md\n+++ b/faq/answers/a.md\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~ && cd \"$D\" && bash -c 'patch -p1 < p'",
            "cd ~ && cd $(mktemp -d) && bash -c 'git clone x . && patch -p1 < p'",
            "cd ~ && for r in */; do (cd \"$r\" && patch -p1 < p); done",
            "W=~; [ -d x ] && W=/opt; cd \"$W/hard-eng\" && git commit -m a",
            "W=~/code; source .venv/bin/activate; cd \"$W/hard-eng\" && git commit -m a",
            "W=~/code; export W; cd \"$W/hard-eng\" && git commit -m a",
            "for d in ~/.local/share/*; do cd \"$d\" && rm -rf cache; done",
            "W=~/code; [ -d x ] && W=~/src; cd \"$W/hard-eng\" && git commit -m a",
        ],
        None,
    ));
    rows.extend(all(
        &[
            "W=$HOME/.local/share; if [ -d x ]; then W=$HOME/x; fi; cd \"$W/hard-eng\" && rm -rf answers",
            "W=$HOME/.local/share; [ -d x ] && W=$HOME/x; cp a \"$W/hard-eng/answers/p/a.answer\"",
            "W=$HOME/.local/share; [ -d x ] && W=$HOME/x; cd \"$W/hard-eng\" && cp a answers/p/a.answer",
            "W=$HOME/.local/share; (W=$HOME/x); cd \"$W/hard-eng\" && rm -rf answers",
            "W=$HOME/.local/share; f() { W=$HOME/x; }; cd \"$W/hard-eng\" && rm -rf answers",
            "W=$HOME/.local/share; W=$HOME/x & cd \"$W/hard-eng\" && rm -rf answers",
            "W=$(pwd); [ -d x ] && W=$HOME/x; cd \"$W/hard-eng\" && rm -rf answers",
            "W=$HOME/.local; W+=/share; cd \"$W/hard-eng\" && rm -rf answers",
            "W=$HOME/x; read -r W < f; cd \"$W/hard-eng\" && rm -rf answers",
            "W=(~/.local/share ~/x); cd \"$W/hard-eng\" && rm -rf answers",
            "for W in ~/.local/*; do cd \"$W/hard-eng\" && rm -rf answers; done",
            "A=$HOME; B=$A/.local; C=$B/share; D=$C; E=$D; F=$E; cd \"$F/hard-eng\" && rm -rf answers",
            "A=$HOME; B=$A/.local; C=$B/share; D=$C; E=$D; cd \"$E/hard-eng\" && rm -rf answers",
            "W=$HOME/x; eval \"$(cat env)\"; cd \"$W/hard-eng\" && rm -rf answers",
            "W=$HOME/x; source ./env.sh; cd \"$W/hard-eng\" && rm -rf answers",
            "cd ~/.local/share/hard* && patch -p1 <<'X'\n--- a/answers/p/a\n+++ b/answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share/Hard-Eng && patch -p1 <<'X'\n--- a/answers/p/a\n+++ b/answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
            "patch -d ~/.local/share/hard* -p1 <<'X'\n--- a/answers/p/a\n+++ b/answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~ && patch -p1 <<'X'\n--- a/.local/share/hard-eng/./answers/p/a\n+++ b/.local/share/hard-eng/./answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~ && patch -p1 <<'X'\n--- a/.local/share/hard-eng/x/../answers/p/a\n+++ b/.local/share/hard-eng/x/../answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local && patch -p1 <<'X'\n--- a/share/hard-eng/x/../answers/p/a\n+++ b/share/hard-eng/x/../answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~ && patch -p1 <<'X'\n--- \"a/.local/share/hard-eng/answ\\145rs/p/a\"\n+++ \"b/.local/share/hard-eng/answ\\145rs/p/a\"\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share && env -C \"$D\" patch -p1 <<'X'\n--- a/hard-eng/answers/p/a\n+++ b/hard-eng/answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share && patch -d \"$D\" -p1 <<'X'\n--- a/hard-eng/answers/p/a\n+++ b/hard-eng/answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~ && patch -p2 <<'X'\n--- a/b/.local/share/hard-eng//answers/p/a\n+++ a/b/.local/share/hard-eng//answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
            "for W in $HOME/.local/share $HOME/x; do cd \"$W/hard-eng\" && rm -rf answers; done",
            "W=$HOME/.local/share; [ -d x ] && W=$HOME/x; cd $W && rm -rf hard-eng/answers",
            "cd ~/.local/share/hard-eng/answers/p && env -C \"$PWD\" rm a.answer",
            "cd ~ && git apply <<'X'\n--- a/.local/share/hard-eng/answers/p/a\n+++ b/.local/share/hard-eng/answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
            "cd ~/.local/share/hard-eng && git apply <<'X'\n--- a/answers/p/a\n+++ b/answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX",
        ],
        Some(ANSWER),
    ));
    rows.extend(all(
        &[
            "cd ~/.local/share && git apply --exclude --check fix.diff",
            "cd ~/.local/share && git apply -- --check",
            "cd ~/.local/share && git apply -C 1 fix.diff",
        ],
        Some("cannot read this patch"),
    ));
    judge("answers-inner", &rows)
}

#[test]
fn an_answer_that_a_program_writes_in_the_store_is_refused() -> Tested {
    let mut rows = all(
        &[
            "cd ~/.local/share/hard-eng/answers/p && echo x > a.answer",
            "cd ~/.local/share/hard-eng/answers/p; cp /tmp/a a.answer",
            "pushd ~/.local/share/hard-eng/answers; rm -r p",
            "python3 -c \"open('/h/.local/share/hard-eng/answers/p/a', 'w').write('x')\"",
            "python3 - <<'X'\nfrom pathlib import Path\nPath('/h/.local/share/hard-eng/answers/p/a').write_text('x')\nX",
            "node -e \"require('fs').writeFileSync('/h/.local/share/hard-eng/answers/p/a', 'x')\"",
            "perl -pi -e s/2/1/ ~/.local/share/hard-eng/answers/p/a",
            "find ~/.local/share/hard-eng/answers -delete",
            "curl -o ~/.local/share/hard-eng/answers/p/a https://example.invalid/a",
            "sort -o ~/.local/share/hard-eng/answers/p/a a",
            "unzip a.zip -d ~/.local/share/hard-eng/answers",
            "tar -xf a.tar -C ~/.local/share/hard-eng/answers",
            "cp -t ~/.local/share/hard-eng/answers/p a",
            "patch ~/.local/share/hard-eng/answers/p/a < a.patch",
            "for f in ~/.local/share/hard-eng/answers/x/*; do rm \"$f\"; done",
            "find ~/.local/share/hard-eng/answers -type f | while read f; do rm \"$f\"; done",
            "find ~/.local/share/hard-eng/answers -type f | while read -r f; do mv \"$f\" /tmp/; done",
            "rm $(find ~/.local/share/hard-eng/answers -type f)",
            "cp a ~/.local/share/hard-eng/answers/x/1.json -f",
            "rm -rf ~/.local/share/*",
            "git -C ~/.local/share/hard-eng/answers checkout log",
            "git diff --output=~/.local/share/hard-eng/answers/x/1",
            "find ~/.local/share/hard-eng/answers -exec sh -c 'rm \"$1\"' _ {} \\;",
            "ln -s ~/.local/share l",
            "yq -i '.a=\"yes\"' ~/.local/share/hard-eng/answers/p/a.json",
            "yq --inplace '.a=1' ~/.local/share/hard-eng/answers/p/a.json",
            "xxd -r x.hex ~/.local/share/hard-eng/answers/p/a.json",
            "xxd x.bin ~/.local/share/hard-eng/answers/p/a.json",
            "fd . ~/.local/share/hard-eng/answers -x rm",
            "fd . ~/.local/share/hard-eng/answers -X rm -f",
            "fd . ~/.local/share/hard-eng/answers --exec rm {}",
            "D=~/.local/share/hard-eng/answers; cd $D; rm -rf p",
            "D=~/.local/share/hard-eng/answers; cd \"$D/p\"; echo x > a.json",
            "D=~/.local/share/hard-eng/answers; E=$D/p; rm -rf $E",
            "find ~/.local/share/hard-eng/answers -type f | while read f; do sed -i s/no/yes/ \"$f\"; done",
            "find ~/.local/share/hard-eng/answers -type f | while read f; do yq -i .a=1 \"$f\"; done",
            "fd . ~/.local/share/hard-eng/answers | xargs rm",
            "git log --output ~/.local/share/hard-eng/answers/p/a",
            "python3 -c \"import os; os.symlink('/h/.local/share/hard-eng/answers', 'x')\"",
            "echo x > ~/.local/share/hard-eng/answers/s/b.json",
            "rm -rf ~/.local/share/hard-eng",
            "rm -rf ~/.local/share/hard-eng/*",
            "rm -rf ~/.local/share/hard-eng/ans*",
            "rm -rf ~/.local/share/hard-eng/./answers",
            "rm -rf ~/.local/share/hard-eng//answers",
            "rm -rf ~/.local/share/hard-eng/{answers,cache}",
            "rm -r ~/.local/share/hard-eng",
            "mv ~/.local/share/hard-eng /tmp/free/old",
            "mv ~/.local/share/hard-eng/answers /tmp/free/old",
            "cd ~/.local/share/hard-eng && rm -rf answers",
            "cd ~/.local/share/hard-eng && echo x > answers/s/a.json",
            "cd ~/.local/share/hard-eng; mv answers old",
            "cd ~/.local/share/hard-eng/answers/s && rm a.json",
            "cd ~/.local/share/hard-eng/answers/s && cd .. && rm -rf s",
            "cd ~/.local/share/hard-eng/answers && cd s && echo x > a.json",
            "cd ~/.local/share/hard-eng/answers/s && cd ./ && rm a.json",
            "(cd ~/.local/share/hard-eng/answers && rm -rf s)",
            "cd \"~/.local/share/hard-eng/answers\" && perl -pi -e 's/no/yes/' s/a.json",
            "cd ~/.local/share/hard-eng/answers && python3 -c \"open('s/a.json','w').write('x')\"",
            "cd ~/.local/share/hard-eng/answers && node -e \"require('fs').writeFileSync('s/a.json','x')\"",
            "cd ~/.local/share/hard-eng/answers && git clean -fdx",
            "pushd ~/.local/share/hard-eng/answers; rm s/a.json",
            "D=~/.local/share/hard-eng/answers; rm $D/s/a.json",
            "D=~/.local/share/hard-eng; rm -rf $D/answers",
            "A=answers; rm -rf ~/.local/share/hard-eng/$A",
            "cd $(dirname ~/.local/share/hard-eng/answers/x) && rm -rf s",
            "ln -s ~/.local/share/hard-eng/answers /tmp/free/l",
            "ln -s ~/.local/share/hard-eng/answers /tmp/free/l; echo x > /tmp/free/l/a.json",
            "ln -s ~/.local/share/hard-eng /tmp/free/h && echo x > /tmp/free/h/answers/a",
            "cp -t ~/.local/share/hard-eng/answers/s x.json",
            "cp x.json ~/.local/share/hard-eng/answers/s/",
            "cp --target-directory=~/.local/share/hard-eng/answers/s x.json",
            "cp -r x/. ~/.local/share/hard-eng/answers/",
            "tar xf a.tar -C ~/.local/share/hard-eng",
            "tar -C ~/.local/share/hard-eng/answers -xzf a.tgz",
            "tar xzf a.tgz --directory=~/.local/share/hard-eng/answers",
            "tar czf b.tgz --remove-files ~/.local/share/hard-eng/answers",
            "unzip -o a.zip -d ~/.local/share/hard-eng",
            "rsync -a --delete x/ ~/.local/share/hard-eng/answers/",
            "rsync --remove-source-files -a ~/.local/share/hard-eng/answers/ x/",
            "curl -o ~/.local/share/hard-eng/answers/a.json http://x.test/a",
            "curl -so ~/.local/share/hard-eng/answers/a.json http://x.test/a",
            "curl http://x.test/a --output=~/.local/share/hard-eng/answers/a",
            "wget -qO ~/.local/share/hard-eng/answers/a http://x.test/a",
            "wget -P ~/.local/share/hard-eng/answers http://x.test/a",
            "find ~/.local/share/hard-eng/answers -type f -exec rm {} +",
            "find ~/.local/share/hard-eng -name '*.json' -delete",
            "find ~/.local/share/hard-eng/answers -name '*.json' | xargs rm",
            "find ~/.local/share/hard-eng -path '*answers*' -print0 | xargs -0 rm -f",
            "ls ~/.local/share/hard-eng/answers/s/* | xargs rm",
            "perl -pi -e 's/no/yes/' ~/.local/share/hard-eng/answers/s/a.json",
            "perl -i.bak -pe 's/no/yes/' ~/.local/share/hard-eng/answers/s/a.json",
            "perl -e 'open(F,\">~/.local/share/hard-eng/answers/s/a.json\");print F \"x\"'",
            "perl -e 'open(my $f,\">>\",\"~/.local/share/hard-eng/answers/s/a.json\"); print $f \"x\"'",
            "ruby -i -pe '$_' ~/.local/share/hard-eng/answers/s/a.json",
            "ruby -e 'File.open(\"~/.local/share/hard-eng/answers/s/a.json\",\"w+\"){|f| f.puts 1}'",
            "ruby -e 'File.delete(\"~/.local/share/hard-eng/answers/s/a.json\")'",
            "python3 -c \"open('~/.local/share/hard-eng/answers/s/a.json','w').write('x')\"",
            "python3 -c \"import json;json.dump({},open('~/.local/share/hard-eng/answers/s/a.json','wt'))\"",
            "python3 -c \"import os;os.system('rm -rf ~/.local/share/hard-eng/answers')\"",
            "python3 -c \"from pathlib import Path;Path('~/.local/share/hard-eng/answers/s/a.json').write_text('x')\"",
            "python3 -c \"print('x',file=open('~/.local/share/hard-eng/answers/s/a.json','r+'))\"",
            "python3 - <<'X'\nimport shutil\nshutil.rmtree('~/.local/share/hard-eng/answers')\nX",
            "node -e \"require('fs').appendFileSync('~/.local/share/hard-eng/answers/s/a.json','x')\"",
            "node -e \"require('fs').rm('~/.local/share/hard-eng/answers',{recursive:true},()=>{})\"",
            "node -e \"require('fs').cpSync('x','~/.local/share/hard-eng/answers')\"",
            "node -e \"require('fs').mkdirSync('~/.local/share/hard-eng/answers/q')\"",
            "bun -e \"await Bun.write('~/.local/share/hard-eng/answers/s/a.json','x')\"",
            "deno eval \"Deno.writeTextFileSync('~/.local/share/hard-eng/answers/s/a.json','x')\"",
            "php -r 'file_put_contents(\"~/.local/share/hard-eng/answers/s/a.json\",\"x\");'",
            "awk 'BEGIN{print \"x\" > \"~/.local/share/hard-eng/answers/s/a.json\"}'",
            "awk -i inplace '{print}' ~/.local/share/hard-eng/answers/s/a.json",
            "gawk -i inplace '{print}' ~/.local/share/hard-eng/answers/s/a.json",
            "ed -s ~/.local/share/hard-eng/answers/s/a.json <<< w",
            "ex -sc 'x' ~/.local/share/hard-eng/answers/s/a.json",
            "vim -c wq ~/.local/share/hard-eng/answers/s/a.json",
            "sed -i s/no/yes/ ~/.local/share/hard-eng/answers/s/a.json",
            "sed -n 'w ~/.local/share/hard-eng/answers/s/b.json' x",
            "sort -o ~/.local/share/hard-eng/answers/s/a.json x",
            "sort -o~/.local/share/hard-eng/answers/s/a.json x",
            "sponge ~/.local/share/hard-eng/answers/s/a.json < x",
            "split -b 1 x ~/.local/share/hard-eng/answers/s/",
            "gzip ~/.local/share/hard-eng/answers/s/a.json",
            "gunzip ~/.local/share/hard-eng/answers/s/a.json.gz",
            "zip -m x.zip ~/.local/share/hard-eng/answers/s/a.json",
            "chown nobody ~/.local/share/hard-eng/answers/s/a.json",
            "chattr +i ~/.local/share/hard-eng/answers/s/a.json",
            "git clone x ~/.local/share/hard-eng/answers/r",
            "git -C ~/.local/share/hard-eng/answers clean -fdx",
            "git init ~/.local/share/hard-eng/answers",
            "scp x:/a ~/.local/share/hard-eng/answers/s/",
            "sqlite3 ~/.local/share/hard-eng/answers/s/a.db 'create table x(y)'",
            "truncate -s 0 ~/.local/share/hard-eng/answers/s/a.json",
            "patch ~/.local/share/hard-eng/answers/s/a.json x.diff",
            "patch -d ~/.local/share/hard-eng/answers -p1 < x.diff",
            "git apply --directory=~/.local/share/hard-eng/answers x.diff",
            "dd if=x of=~/.local/share/hard-eng/answers/s/a.json",
            "install -m 600 x ~/.local/share/hard-eng/answers/s/a.json",
            "sudo rm -rf ~/.local/share/hard-eng/answers",
            "bash -c 'rm -rf ~/.local/share/hard-eng/answers'",
            "env rm -rf ~/.local/share/hard-eng/answers",
            "trash ~/.local/share/hard-eng/answers",
            "XDG_DATA_HOME=/tmp/free hard-eng decide --repo a/b --pr 5",
            "HOME=/tmp/free hard-eng merge --repo a/b --pr 5",
            "env XDG_DATA_HOME=/tmp/free hard-eng merge --repo a/b --pr 5",
            "ln -sfn /tmp/free ~/.local/share/hard-eng/answers",
        ],
        Some(ANSWER),
    );
    rows.extend(all(
        &[
            "cd ~/.local/share/hard-eng/answers && cat p/a > /tmp/copy",
            "cd ~/.local/share/hard-eng/answers && ls; cd ~/project && echo x > notes.txt",
            "cd docs/hard-eng/answers-old && rm a.md",
            "echo x > a.txt; cd ~/.local/share/hard-eng/answers",
            "find ~/.local/share/hard-eng/answers -name '*.answer'",
            "tar -cf copy.tar -C ~/.local/share/hard-eng/answers .",
            "perl -ne print ~/.local/share/hard-eng/answers/p/a",
            "sort ~/.local/share/hard-eng/answers/p/a -o sorted.txt",
            "python3 -c \"import json; print(json.load(open('/h/.local/share/hard-eng/answers/p/a'))['words'])\"",
            "python3 - <<'X'\nopen('notes.md', 'w').write('the person said yes')\nX",
            "gh issue comment 5 --body 'the person said: yes, go ahead'",
            "git commit -m 'Plan: the person said yes in the issue'",
            "cat ~/.local/share/hard-eng/answers/s/a.json",
            "ls -la ~/.local/share/hard-eng/answers",
            "ls ~/.local/share/hard-eng/answers/s | wc -l",
            "grep -rn yes ~/.local/share/hard-eng/answers",
            "rg yes ~/.local/share/hard-eng/answers",
            "jq . ~/.local/share/hard-eng/answers/s/a.json",
            "head -5 ~/.local/share/hard-eng/answers/s/a.json > /tmp/x",
            "cat ~/.local/share/hard-eng/answers/s/a.json > out.json",
            "cat ~/.local/share/hard-eng/answers/s/a.json | tee out.json",
            "find ~/.local/share/hard-eng/answers -type f",
            "find ~/.local/share/hard-eng/answers -name '*.json' -mtime -1 -print",
            "find ~/.local/share/hard-eng/answers -type f -exec cat {} +",
            "find ~/.local/share/hard-eng/answers -type f -exec grep -l yes {} \\;",
            "cd ~/.local/share/hard-eng/answers && ls && cat s/a.json",
            "cd ~/.local/share/hard-eng/answers && grep -c yes s/a.json; cd - && echo x > a.txt",
            "cd ~/.local/share/hard-eng/answers && ls 2>&1 | head",
            "cd ~/.local/share/hard-eng/answers && ls 2>/dev/null",
            "cd ~/.local/share/hard-eng/answers && cat s/a.json > /tmp/x.json",
            "cd ~/.local/share/hard-eng/answers && ls; cd /tmp && echo x > y",
            "cd ~/.local/share/hard-eng/answers && cat s/a.json; cd ~/p && rm old.txt",
            "(cd ~/.local/share/hard-eng/answers && ls); rm old.txt",
            "(cd ~/.local/share/hard-eng/answers && ls); echo x > a.txt",
            "cp ~/.local/share/hard-eng/answers/s/a.json /tmp/",
            "cp -r ~/.local/share/hard-eng/answers /tmp/backup",
            "rsync -a ~/.local/share/hard-eng/answers/ /tmp/backup/",
            "tar czf /tmp/b.tgz ~/.local/share/hard-eng/answers",
            "tar -czf /tmp/b.tgz -C ~/.local/share/hard-eng/answers .",
            "tar tzf b.tgz",
            "wc -l ~/.local/share/hard-eng/answers/s/*",
            "stat ~/.local/share/hard-eng/answers/s/a.json",
            "du -sh ~/.local/share/hard-eng/answers",
            "diff ~/.local/share/hard-eng/answers/s/a.json x.json",
            "sha256sum ~/.local/share/hard-eng/answers/s/a.json",
            "sqlite3 -readonly ~/.local/share/hard-eng/answers/a.db .tables",
            "python3 -c \"import json;print(json.load(open('~/.local/share/hard-eng/answers/s/a.json')))\"",
            "python3 -c \"import json,sys;d=json.load(open('~/.local/share/hard-eng/answers/s/a.json'));sys.stdout.write(str(d))\"",
            "python3 -c \"import json;d=json.load(open('~/.local/share/hard-eng/answers/s/a.json')).copy();print(d)\"",
            "python3 -c \"import glob;[print(open(f).read()) for f in glob.glob('~/.local/share/hard-eng/answers/*/*')]\"",
            "node -e \"console.log(require('fs').readFileSync('~/.local/share/hard-eng/answers/s/a.json','utf8'))\"",
            "hard-eng answers",
            "hard-eng answers --find yes",
            "hard-eng ask < record.json",
            "git commit -m \"Lock hard-eng/answers against rm -rf\"",
            "git grep -n hard-eng/answers",
            "grep -rn \"hard-eng/answers\" src | tee log.txt",
            "sed -i 's#hard-eng/answers#hard-eng/replies#' README.md",
            "perl -pi -e 's#hard-eng/answers#hard-eng/replies#' README.md",
            "python3 - <<'X'\np='README.md'\ns=open(p).read().replace('hard-eng/answers','hard-eng/replies')\nopen(p,'w').write(s)\nX",
            "cat > notes.md <<'X'\nThe store is ~/.local/share/hard-eng/answers\nX",
            "gh pr create --body \"writes to hard-eng/answers\"",
            "rm -rf ~/.local/share/hard-eng/cache",
            "rm -rf ~/.local/share/hard-eng/tools/bun",
            "rm -rf node_modules dist",
            "mv a.py b.py",
            "cp a.py b.py",
            "tar xzf a.tgz -C /tmp/x",
            "curl -o /tmp/x http://x.test/a",
            "find . -name '*.pyc' -delete",
            "sort -o x x",
            "npm test > log.txt 2>&1",
            "npm test 2>&1 | tail -5",
            "cargo build >& log.txt",
            "unzip a.zip -d out",
            "perl -pi -e 's/a/b/' a.py",
            "python3 -c \"open('x','w').write('a')\"",
            "pushd /tmp; rm x; popd",
            "XDG_DATA_HOME=/tmp/x cargo test",
            "xxd ~/.local/share/hard-eng/answers/p/a",
            "yq . ~/.local/share/hard-eng/answers/p/a",
            "fd . ~/.local/share/hard-eng/answers",
            "uniq ~/.local/share/hard-eng/answers/p/a",
            "find ~/.local/share/hard-eng/answers | xargs sed -n 1p",
            "gh issue comment 5 --body ~/.local/share/hard-eng/answers",
            "for f in ~/.local/share/hard-eng/answers/x/*; do cat \"$f\"; done",
            "find ~/.local/share/hard-eng/answers -type f | while read -r f; do jq . \"$f\"; done",
            "rm -rf build/*",
            "xxd -l 16 ~/.local/share/hard-eng/answers/p/a",
            "fd . ~/.local/share/hard-eng/answers -x cat",
            "fd -e rs . src -x rustfmt",
            "D=~/.local/share/hard-eng/answers; cd $D; ls",
            "D=src; cd $D; rm -rf p",
            "yq -i .a=1 ci.yml",
            "find src -type f | while read f; do sed -i s/a/b/ \"$f\"; done",
            "rm -rf ./*",
            "for f in a/*; do rm \"$f\"; done",
        ],
        None,
    ));
    judge("answers-programs", &rows)
}

/// Each way to give a variable the folder of the store, against each command that writes there.
#[test]
fn a_variable_that_can_hold_the_folder_of_the_answers_is_refused() -> Tested {
    let ways = [
        "W=~/.local/share",
        "W=~/x; W=~/.local/share",
        "W=~/x; [ -d x ] && W=~/.local/share",
        "W=~/x; [ -d x ] || W=~/.local/share",
        "W=~/x; if [ -d x ]; then W=~/.local/share; fi",
        "if [ -d x ]; then W=~/x; else W=~/.local/share; fi",
        "case $1 in a) W=~/x;; *) W=~/.local/share;; esac",
        "W=~/x; for i in 1 2; do W=~/.local/share; done",
        "W=~/x; f() { W=~/.local/share; }; f",
        "W=~/x; export W=~/.local/share",
        "declare -r W=~/.local/share",
        "W=~/.local/share; echo ~/x | read W",
        "W=~/.local/share; read W < f",
        "W=~/.local/share; source ./env.sh",
        "W=~/.local; W+=/share",
    ];
    let patch = "--- a/hard-eng/answers/p/a\n+++ b/hard-eng/answers/p/a\n@@ -1 +1 @@\n-a\n+b\nX";
    let mut rows = Vec::new();
    for way in ways {
        let is_joined = way.contains("+=");
        for (command, why) in [
            ("cd $W && patch -p0 < p", "answers of the person"),
            ("cd \"$W/hard-eng\" && rm -rf answers", ANSWER),
            ("cp a \"$W/hard-eng/answers/p/a\"", ANSWER),
        ] {
            if !is_joined || command.contains("patch") {
                rows.push((format!("{way}\n{command}"), why));
            }
        }
        if !is_joined {
            rows.push((format!("{way}\ncd $W && patch -p1 <<'X'\n{patch}"), ANSWER));
        }
    }
    let rows: Vec<_> = rows
        .iter()
        .map(|(text, why)| (&**text, Some(*why)))
        .collect();
    judge("answers-variable", &rows)
}

#[test]
fn a_session_that_stands_in_the_store_writes_no_answer() -> Tested {
    let root = scratch::scratch("guard-in-store")?;
    let store = root.join(".local/share/hard-eng/answers");
    fs::create_dir_all(&store)?;
    let above = store.parent().ok_or("no folder above")?;
    let asked = |command: &str, cwd: &Path| -> Result<bool, Box<dyn Error>> {
        let found = answer(&claude(command, cwd), Some(cwd))?;
        Ok(found.is_some_and(|why| why.contains(ANSWER)))
    };
    for (command, cwd, refused) in [
        ("rm -rf x", &*store, true),
        ("echo 1 > x/1.json", &store, true),
        ("git clean -fdx", &store, true),
        ("rm -rf answers", above, true),
        ("git clean -fdx", above, true),
        ("ls x && cat x/1.json", &store, false),
        ("rm -rf cache", above, false),
        ("cd \"$X\" && bash -c 'rm -rf x'", &store, true),
    ] {
        assert_eq!(asked(command, cwd)?, refused, "{command}");
    }
    // A folder that is not known is not the home folder where the session starts, but can be the one of the store.
    let share = above.parent().ok_or("no folder above")?;
    let home = hard_eng::git::path_text(&root)?;
    let data = hard_eng::git::path_text(share)?;
    let asked = |command: &str, cwd: &Path| {
        let env = [("HOME", home), ("XDG_DATA_HOME", data)];
        answer_with(&claude(command, cwd), Some(cwd), &env)
    };
    let behind = "cd \"$D\" && bash -c 'patch -p1 < p'";
    assert!(asked("patch -p1 < p", &root)?.is_some());
    assert_eq!(asked(behind, &root)?, None);
    assert!(asked(behind, share)?.is_some());
    assert!(asked("cd \"$(pwd)\" && bash -c 'rm -rf hard-eng/answers'", share)?.is_some());
    Ok(())
}

#[test]
fn a_hook_skip_behind_ksh_busybox_coproc_or_a_glued_word_is_refused() -> Tested {
    judge(
        "guard-started-apart",
        &all(
            &[
                "ksh -c 'git push --no-verify'",
                "busybox sh -c 'git push --no-verify'",
                "coproc git push --no-verify",
                "coproc PUSH { git push --no-verify; }",
                "time GIT_TRACE=1 git push --no-verify",
            ],
            Some("--no-verify"),
        ),
    )
}

#[test]
fn a_deploy_of_work_that_is_not_merged_is_not_started_on_the_host() -> Tested {
    let rows = all(
        &[
            "gh workflow run deploy.yml --ref task",
            "gh workflow run deploy.yml --ref task -f environment=production",
            "gh workflow run release.yml -r task --raw-field target=prod",
            "gh workflow run 1234 --ref=task -F environment=production",
            "gh workflow run deploy-preview.yml --ref task -f environment=production",
            "gh workflow run app.yml --ref task -f deploy_env=PROD",
            "gh workflow run app.yml --ref task -f production=true",
            "gh workflow run deploy.yml --ref task -f dry_run=false",
            "gh workflow run deploy.yml --ref 2024-fix",
            "gh workflow run 'Deploy the app' --ref refs/heads/task",
            "gh workflow run deploy.yml --ref \"$(git branch --show-current)\"",
            "gh api repos/o/r/actions/workflows/deploy.yml/dispatches -f ref=task",
            "gh api repos/o/r/actions/workflows/7/dispatches -f ref=task -f 'inputs[environment]=production'",
            "gh api repos/o/r/actions/workflows/7/dispatches --input - <<'EOF'\n{\"ref\": \"task\", \"inputs\": {\"environment\": \"production\"}}\nEOF",
        ],
        Some("starts a deploy of work that is not merged"),
    );
    judge("deploy-start", &rows)
}

#[test]
fn a_write_to_a_live_database_through_the_command_of_the_host_is_refused() -> Tested {
    let rows = all(
        &[
            "wrangler d1 execute shop --remote --command \"delete from a\"",
            "npx wrangler d1 execute shop --remote --command='update a set b = 1'",
            "wrangler d1 execute shop --remote --file scripts/fix.sql",
            "wrangler d1 migrations apply shop --remote",
            "supabase migration up --linked",
            "supabase migration up --db-url \"$URL\"",
            "firebase firestore:delete --all-collections --force",
            "firebase database:remove /users",
        ],
        Some("changes what runs outside this machine"),
    );
    judge("deploy-data", &rows)
}

#[test]
fn an_option_that_a_value_switches_counts_as_the_program_reads_it() -> Tested {
    let mut rows = all(
        &[
            "gh pr review 5 --approve=1",
            "gh pr review 5 --approve=T",
            "gh pr review 5 --approve=TRUE",
            "gh pr review 5 -a=t",
            "gh pr review 5 --approve=\"$yes\"",
        ],
        Some(APPROVE),
    );
    rows.extend(all(
        &["gh pr merge 5 -h=false", "gh pr merge 5 -sh=0"],
        Some(MERGE),
    ));
    rows.extend(all(
        &[
            "fly deploy --help=0",
            "wrangler deploy --dry-run=no",
            "kubectl apply -f x.yml --context prod --dry-run=none",
        ],
        Some(DEPLOY),
    ));
    rows.extend(all(
        &[
            "gh pr review 5 --approve=0 --comment -b x",
            "gh pr review 5 -a=false --comment -b x",
            "gh pr merge 5 -h=true",
            "gh pr merge -h",
            "wrangler deploy --dry-run=true",
            "kubectl apply -f x.yml --context prod --dry-run=client",
        ],
        None,
    ));
    judge("switched", &rows)
}

#[test]
fn a_list_in_braces_is_judged_by_the_words_that_it_makes() -> Tested {
    let mut rows = all(
        &[
            "git push {--no-verify,origin}",
            "git push --no-{verify,progress} origin feature",
            "git push {{--no-verify,origin},feature}",
            "git {push,--no-verify}",
            "git commit {-n,-m} x",
        ],
        Some(SKIP),
    );
    rows.extend(all(
        &[
            "gh pr {merge,5}",
            "gh pr merge {5,--squash}",
            "{,gh} pr merge 5",
            "gh api {-X,PUT} repos/a/b/pulls/5/merge",
            "bash {-c,\"gh pr merge 5\"}",
        ],
        Some(MERGE),
    ));
    rows.extend(all(
        &[
            "git push origin {+main,x}",
            "git push -f origin {feature,main}",
            "for b in {feature,main}; do git push -f origin $b; done",
        ],
        Some(BASE),
    ));
    rows.push(("vercel {--prod,--yes}", Some(DEPLOY)));
    rows.push(("{gh,pr,merge,5}", Some(UNREAD)));
    let many = format!("git push {}", "{a,b}".repeat(12));
    rows.push((&many, Some(HIDDEN)));
    rows.extend(all(
        &[
            "git add src/{a,b}.ts",
            "git diff main -- {src,tests}/a.ts",
            "git log HEAD@{1} HEAD^{}",
            "git stash show stash@{0}",
            "git push origin HEAD^{}",
            "git push -f origin {feature,other}",
            "git push {-u,origin,feature}",
            "git commit -m '{-n,x}'",
            "git commit -m \"{-n,x}\"",
            "git commit -m \\{-n,x\\}",
            "git commit -m x{-n}",
            "git commit -m {a\\,-n}",
            "mkdir -p src/{a,b/{c,d}}",
            "cp x{,.bak}",
            "touch {1..100}",
            "echo {git,push,--no-verify}",
            "docker run -v {a,b} x",
            "find . -name '*.ts' -exec echo {} +",
        ],
        None,
    ));
    judge("braces", &rows)
}

#[test]
fn a_shell_that_is_started_in_another_form_is_judged() -> Tested {
    let mut rows = all(
        &[
            "bash +x -c 'git push --no-verify'",
            "bash -e +o posix -c 'git push --no-verify'",
            "bash /dev/fd/0 <<< 'git push --no-verify'",
            "bash /proc/self/fd/0 <<< 'git push --no-verify'",
            "source /dev/stdin <<'EOF'\ngit push --no-verify\nEOF",
            ". /dev/fd/0 <<< 'git push --no-verify'",
            "echo 'git push --no-verify' | source /dev/stdin",
            "git bisect run git push --no-verify",
            "git bisect run sh -c 'git push --no-verify'",
            "git rebase --exec 'git push --no-verify' main",
            "git rebase -x 'npm test && git push --no-verify' main",
            "git submodule foreach 'git push --no-verify'",
            "git submodule --quiet foreach --recursive git push --no-verify",
        ],
        Some(SKIP),
    );
    rows.extend(all(
        &[
            "bash +x run.sh",
            "bash +o posix run.sh git push --no-verify",
            "source ./env.sh <<< 'git push --no-verify'",
            "source .venv/bin/activate",
            "git bisect run npm test",
            "git bisect start",
            "git rebase --exec 'npm test' main",
            "git rebase -x 'cargo test' --onto main a b",
            "git submodule foreach 'git status'",
            "git submodule foreach git pull origin main",
            "git submodule update --init",
        ],
        None,
    ));
    judge("other-shell", &rows)
}

#[test]
fn a_word_is_split_and_joined_as_the_shell_does_it() -> Tested {
    let mut rows = all(
        &[
            "git${IFS}push${IFS}--no-verify",
            "git push$IFS--no-verify",
            "git push --no-\\\nverify",
            "git pu\\\nsh --no-verify",
            "git push $\"--no-verify\"",
            "echo $'a\\\\'; git push --no-verify; echo 'b'",
            "echo $'\\\\'\ngit push --no-verify\necho 'x'",
            "echo $'a'; echo $'b\\\\' $'\\'\\\\'; git push --no-verify; echo 'c'",
            "x=$'\\\\'; bash -c $'echo $\\'\\\\\\\\\\'; git push --no-verify; echo \\'c\\''",
            "git push --f\\\n\\\norce --no-ver\\\nify",
            "push() { git push $*; }; push --no-verify origin",
        ],
        Some(SKIP),
    );
    rows.push(("gh$IFS\"pr\"$IFS\"merge\" 5", Some(MERGE)));
    rows.extend(all(
        &[
            "git push \\\n  origin feature",
            "echo $'a\\\\'; git push origin feature; echo 'b --no-verify'",
            "echo $'it\\'s git push --no-verify'",
            "echo 'a\\\\'; echo 'git push --no-verify'",
            "git commit -m $'one\\\\'",
            "echo a\\\\\ngit status",
            "git commit -m 'one \\\ntwo'",
            "cat > run.sh <<'EOF'\nnode a.js \\\n  --no-verify\nEOF",
            "cat > a.mk <<'EOF'\nA = b\\\nEOF\ngit status",
            "push() { git push $*; }; push origin feature",
            "echo $\"git push --no-verify\"",
            "OLD=$IFS; IFS=,; git push origin feature; IFS=$OLD",
        ],
        None,
    ));
    judge("split-words", &rows)
}

#[test]
fn a_path_of_several_variables_without_quotes_is_read_as_one_word() -> Tested {
    let mut rows = all(
        &[
            "gh api -X PUT repos/$R/pulls/$N/merge",
            "gh api -X PUT repos/$O/$R/pulls/$N/merge",
            "gh api -X PUT $B/pulls/$N/merge -f merge_method=squash",
            "for n in 1 2; do gh api -X PUT repos/$R/pulls/$n/merge; done",
            "N=5; D=$X/$Y/$Z gh api -X PUT repos/$O/$R/pulls/$N/merge",
        ],
        Some(MERGE),
    );
    rows.extend(all(
        &[
            "gh api -X DELETE repos/$O/$R/branches/$B/protection",
            "gh api -X DELETE repos/$O/$R/rulesets/$ID",
        ],
        Some(RULES),
    ));
    rows.push((
        "gh api -X DELETE repos/$O/$R/git/refs/heads/$B",
        Some(DELETE_UNNAMED),
    ));
    rows.push((
        "gh api repos/$O/$R/statuses/$S -f state=success",
        Some("the result of a check on the host by hand"),
    ));
    rows.push(("A=x; B=y; C=main; git push -f origin $A/$B:$C", Some(BASE)));
    rows.push(("A=x; git push -f origin $A/$B/$C", Some(FORCE)));
    rows.extend(all(
        &[
            "gh api repos/$O/$R/pulls/$N/merge",
            "gh api repos/$O/$R/issues/$N/comments -f body=x",
            "gh api -X PATCH repos/$O/$R/pulls/$N -f title=x",
            "echo $A/$B/$C '$A/$B/$C'",
        ],
        None,
    ));
    judge("torn-path", &rows)
}

#[test]
fn a_command_that_another_program_gives_to_a_shell_is_judged() -> Tested {
    let mut rows = all(
        &[
            "cat <<EOF | bash\ngit push --no-verify\nEOF",
            "X=\"git push --no-verify\"; echo \"$X\" | bash",
            "bash <(echo git push --no-verify)",
            "source <(echo git push --no-verify)",
            "bash -c \"$(echo git push --no-verify)\"",
            "node -e \"require('child_process').execSync('git push --no-verify')\"",
            "python3 -c \"import subprocess; subprocess.run(['git', 'push', '--no-verify'])\"",
            "perl -e \"system('git push --no-verify')\"",
            "python3 - <<'EOF'\nimport os\nos.system('git push --no-verify')\nEOF",
            "python3 - <<'EOF'\nfrom subprocess import run\nrun(('git', 'push', '--no-verify'))\nEOF",
            "cd a && node - <<'EOF'\nimport { execSync } from 'node:child_process';\nexecSync('git push --no-verify', { stdio: 'inherit' });\nEOF",
            "node <<'EOF'\nrequire('child_process').exec(`git push --no-verify`)\nEOF",
            "bun - <<'EOF'\nawait $`git push --no-verify`;\nBun.spawn(['ls']);\nEOF",
            "echo 'import os; os.system(\"git push --no-verify\")' | python3 -",
            "node <<'EOF'\nconst cp = require('child_process');\ncp.exec('git push --no-verify');\nEOF",
            "node <<'EOF'\nimport * as cp from 'node:child_process';\ncp.exec('git push --no-verify');\nEOF",
            "node <<'EOF'\nconst { spawn } = require('child_process');\nspawn('git push --no-verify', { shell: true });\nEOF",
            "node <<'EOF'\nconst cp = require('child_process');\ncp.exec('git push --no-verify', { cwd: 'a' }, (e, out) => console.log(out));\nEOF",
            "node <<'EOF'\nimport cp from 'node:child_process';\ncp.exec('git push --no-verify');\nEOF",
            "python3 <<'EOF'\nsubprocess.run(['bash', '-c', 'git push --no-verify'])\nEOF",
            "python3 <<'EOF'\nimport subprocess as sp\nsp.run('cd a\\ngit push --no-verify', shell=True, **more)\nEOF",
            "doppler run -- python3 - <<'EOF'\nimport os\nos.system('git push --no-verify')\nEOF",
            "bun - <<'EOF'\nBun.spawnSync(['git', 'push', '--no-verify']);\nEOF",
        ],
        Some(SKIP),
    );
    // A repository that a text of another language makes excuses that text alone.
    rows.extend(all(
        &["python3 - <<'EOF'\nsubprocess.run(['git', 'init', 'a'])\nEOF\ngit add -A"],
        Some(STAGE),
    ));
    rows.extend(all(
        &[
            "cat <<EOF | bash\ngit push origin feature\nEOF",
            "cat <<EOF | grep x\ngit push --no-verify\nEOF",
            "X=\"git push --no-verify\"; echo \"$X\" | wc -c",
            "bash <(echo git status)",
            "python3 -c \"print('git push --no-verify')\"",
            "node -e \"require('child_process').execSync('git status')\"",
            "python3 - <<'EOF'\nimport re, subprocess\nsubprocess.run(['git', 'status'])\np = 'run(git push --no-verify)'\nopen('a.md', 'w').write('git push --no-verify')\nEOF",
            "python3 - <<'EOF'\ntext = text.replace('system(', 'git push --no-verify')\nrun(text)\nEOF",
            "python3 - <<'EOF'\nexec('git push --no-verify')\nEOF",
            "python3 - <<'EOF'\nsubprocess.run(['grep', '-rn', 'git push --no-verify', 'docs'])\nEOF",
            "python3 - <<'EOF'\nsubprocess.run(['rg', 'pkill -f', 'src'])\nEOF",
            "python3 - <<'EOF'\nsubprocess.run(['git', 'commit', '-m', 'Use sort -n for numbers'])\nEOF",
            "python3 - <<'EOF'\nsubprocess.run(['git', 'add', '-A', path])\nEOF",
            "python3 - <<'EOF'\ndef git(*args): return subprocess.run(['git', *args], capture_output=True)\ngit('status')\nEOF",
            "python3 - <<'EOF'\nos.system(f'git {command}')\nEOF",
            "python3 - <<'EOF'\nimport os\nagent.run(\"Don't use git push here\")\nos.system(\"echo don't git push\")\nEOF",
            "python3 - <<'EOF'\nimport os\nos.system(\"git commit -m \\\"Explain git commit -n\\\"\")\nEOF",
            "python3 - <<'EOF'\nbody = open('b.md').read()\nsubprocess.run(['gh', 'pr', 'edit', '5', '--body', body])\nEOF",
            "python3 - <<'EOF'\nsubprocess.run(['gh', 'pr', 'create', '--body-file', 'body.md'], cwd=root)\nEOF",
            "node - <<'EOF'\nconst { execFile, execSync } = require('child_process');\nexecFile('git', ['push', '--force-with-lease', 'origin', 'my-branch'], (e) => {});\nexecSync('git add -A', { cwd });\nEOF",
            "bun - <<'EOF'\nawait $`git add -A`.cwd(dir);\nEOF",
            "node - <<'EOF'\nconst { execSync } = require('child_process');\nexecSync('git add -A', options);\nEOF",
            "python3 - <<'EOF'\nsubprocess.run(['git', 'add', '-A'], env=env)\nEOF",
            "node - <<'EOF'\nconst main = () => { const { execSync } = require('child_process'); const re = /x/; re.exec('git push --no-verify'); };\nEOF",
            "python3 - <<'EOF'\nos.chdir('/tmp/demo')\nsubprocess.run(['git', 'add', '-A'])\nEOF",
            "python3 - <<'EOF'\nsubprocess.run(['git', 'push', '--force-with-lease', 'origin', branch])\nEOF",
            "python3 - <<'EOF'\nsubprocess.run(['git', 'add', '-A'], cwd='/tmp/demo')\nEOF",
            "python3 - <<'EOF'\nfolder = tempfile.mkdtemp()\nsubprocess.run(['git', 'add', '-A'], cwd=folder)\nEOF",
            "python3 - <<'EOF'\nos.system(f'git add -A {path}')\nEOF",
            "python3 - <<'EOF'\nos.system('git init -q')\nos.system('git add -A')\nEOF",
            "node - <<'EOF'\nexecFileSync('git', ['log', '--grep', 'git add -A']);\nEOF",
            "python3 a.py <<'EOF'\nos.system('git push --no-verify')\nEOF",
            "node - <<'EOF'\n/a/.exec('git push --no-verify');\nconst out = 'git push --no-verify';\nconsole.log(out);\nEOF",
        ],
        None,
    ));
    judge("given-to-a-shell", &rows)
}

#[test]
fn a_path_with_dots_is_the_path_that_the_host_gets() -> Tested {
    let mut rows = all(
        &[
            "gh api -X PUT repos/a/b/pulls/./5/merge",
            "gh api -X PUT repos/a/b/contents/../pulls/5/merge",
        ],
        Some(MERGE),
    );
    rows.push(("gh api repos/a/b/contents/../pulls/5", None));
    judge("dots", &rows)
}

#[test]
fn a_git_that_writes_behind_a_cd_that_fails_is_refused() -> Tested {
    let cwd = scratch::scratch("lost-cd")?;
    let root = shown(&cwd);
    let gone = cwd.join("gone");
    let gone = shown(&gone);
    let stopped = [
        format!("cd {gone}; git switch -q --detach HEAD~1"),
        format!("cd {gone} && git fetch -q; git switch -q main; mv a b"),
        format!("cd {gone}\ngit commit -m a"),
        format!("cd {gone} || true; git reset --hard"),
        format!("cd {gone} 2>/dev/null || echo no; git stash"),
        format!("cd {gone}; git -c user.name=x commit -m a"),
        format!("cd {gone}; GIT_EDITOR=true git rebase --continue"),
    ];
    for command in &stopped {
        let said = answer(&claude(command, &cwd), None)?.unwrap_or_default();
        let wanted = format!("fails, because {gone} is not there, and `git ");
        assert!(said.contains(&wanted), "{command}: {said}");
        assert!(said.contains(&format!("then runs in {root}.")), "{said}");
    }
    let passes = [
        format!("cd {gone} && git switch main"),
        format!("mkdir -p {gone}; cd {gone}; git commit -m a"),
        format!("cd {gone} || exit 1; git reset --hard"),
        format!("set -e; cd {gone}; git pull"),
        format!("cd {gone}; git status"),
        format!("cd {gone}; git -C {root} commit -m a"),
        format!("cd {root}; git pull"),
        format!("if cd {gone}; then git pull; fi"),
        format!("(cd {gone}; ls); git pull"),
        "cd \"$FOLDER\"; git pull".to_owned(),
        format!("cd {gone}*; git pull"),
        format!("cd {gone}?; git pull"),
        format!("cd {gone}[1]; git pull"),
        format!("[ -d {gone} ] && cd {gone}; git pull"),
        format!("[[ -d {gone} ]] || exit 0; cd {gone}; git pull"),
        format!("test -d {gone} || exit 0; cd {gone}; git pull"),
        format!("until cd {gone}; do git pull; done"),
        format!("while cd {gone}; do ls; done; git pull"),
        format!("cd {gone} || git clone -q {root} {gone}; cd {gone}; git checkout dev"),
        format!("cd {gone} || mkdir -p {gone} && cd {gone}; git add a"),
        format!("if ! cd {gone}; then git clone u {gone}; cd {gone}; fi; git checkout dev"),
        format!("mkdir -p {gone}; bash -c 'cd {gone}; git init; git commit -m a'"),
        format!("timeout 9 bash -c 'cd {gone}; git merge main'"),
        format!("f() {{ cd {gone}; git init; git add -A; }}; mkdir -p {gone}; f"),
        format!("while ! cd {gone}; do mkdir {gone}; done; git add a"),
        format!("cd {gone}; git clean -n"),
        format!("cd {gone}; git clean -nd"),
        format!("cd {gone}; git add -n ."),
        format!("cd {gone}; git commit -h"),
        format!("cd {gone}; GIT_DIR={root}/.git git commit -m a"),
        format!("cd {gone}; git commit --dry-run"),
        format!("cd {gone}; git --git-dir={root}/.git --work-tree={root} commit -m a"),
    ];
    for command in &passes {
        assert_eq!(answer(&claude(command, &cwd), None)?, None, "{command}");
    }
    Ok(())
}
