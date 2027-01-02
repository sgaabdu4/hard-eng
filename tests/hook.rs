#[cfg(target_os = "linux")]
mod counted;
mod dart_sdk;
mod faults;
#[cfg(target_os = "linux")]
mod hook_work;
mod learn;
#[cfg(target_os = "linux")]
mod look_back;
mod scratch;
mod support;
mod ws;

use hard_eng::record::Outcome;
use scratch::scratch;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::{Duration, SystemTime};
use support::write;
use ws::{Repo, git, program, ready, text};

type Tested = Result<(), Box<dyn Error>>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Client {
    Claude,
    Codex,
}

const CLIENTS: [Client; 2] = [Client::Claude, Client::Codex];

/// One session of a client in one project.
struct Session {
    client: Client,
    root: PathBuf,
    cwd: PathBuf,
    data: PathBuf,
    id: String,
    env: Vec<(&'static str, PathBuf)>,
}

impl Session {
    fn new(client: Client, root: &Path, data: &Path) -> Session {
        Session {
            client,
            root: root.to_owned(),
            cwd: root.to_owned(),
            data: data.to_owned(),
            id: format!("session-{client:?}"),
            env: Vec::new(),
        }
    }

    fn stop(&self, active: bool) -> Value {
        let mut input = json!({
            "session_id": self.id,
            "transcript_path": "/transcripts/abc123.jsonl",
            "cwd": self.cwd,
            "permission_mode": "default",
            "hook_event_name": "Stop",
            "stop_hook_active": active,
            "last_assistant_message": "Done.",
        });
        let own = match self.client {
            Client::Claude => json!({ "background_tasks": [], "session_crons": [] }),
            Client::Codex => json!({ "model": "gpt-5", "turn_id": "turn-1" }),
        };
        if let (Some(input), Value::Object(own)) = (input.as_object_mut(), own) {
            input.extend(own);
        }
        input
    }

    fn send(&self, input: &str) -> Result<Output, Box<dyn Error>> {
        let mut program = program()?;
        program
            .arg("hook")
            .current_dir(if self.cwd.exists() {
                &self.cwd
            } else {
                &self.root
            })
            .env("XDG_DATA_HOME", &self.data)
            .env_remove("CLAUDE_PROJECT_DIR");
        if self.client == Client::Claude {
            program.env("CLAUDE_PROJECT_DIR", &self.root);
        }
        program.envs(self.env.iter().map(|(name, value)| (name, value)));
        let mut child = program
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("stdin")?;
        stdin.write_all(input.as_bytes())?;
        drop(stdin);
        Ok(child.wait_with_output()?)
    }

    /// The reply to an accepted input; no reply is null.
    fn reply(&self, input: &Value) -> Result<Value, Box<dyn Error>> {
        let out = self.send(&input.to_string())?;
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
        if out.stdout.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_slice(&out.stdout)?)
    }

    fn start(&self, source: &str) -> Result<Value, Box<dyn Error>> {
        self.reply(&json!({
            "session_id": self.id,
            "transcript_path": "/transcripts/abc123.jsonl",
            "cwd": self.cwd,
            "hook_event_name": "SessionStart",
            "source": source,
        }))
    }

    /// The one line of context at the start of a session.
    fn context(&self, source: &str) -> Result<String, Box<dyn Error>> {
        let reply = self.start(source)?;
        let line = reply["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        assert_eq!(line.lines().count(), 1, "{reply}");
        assert_eq!(
            reply,
            json!({ "hookSpecificOutput": {
                "hookEventName": "SessionStart",
                "additionalContext": line,
            }})
        );
        Ok(line)
    }

    fn turn_end(&self) -> Result<Value, Box<dyn Error>> {
        self.reply(&self.stop(false))
    }

    fn blocked(&self) -> Result<String, Box<dyn Error>> {
        let reply = self.turn_end()?;
        let reason = reply["reason"].as_str().unwrap_or_default().to_owned();
        assert_eq!(reply, json!({ "decision": "block", "reason": reason }));
        let findings = reason
            .strip_suffix(WHOLE_ANSWER)
            .ok_or_else(|| reason.clone())?;
        Ok(findings.to_owned())
    }

    fn told(&self) -> Result<String, Box<dyn Error>> {
        let reply = self.turn_end()?;
        let message = reply["systemMessage"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        assert_eq!(reply, json!({ "systemMessage": message }));
        Ok(message)
    }

    /// The held turn ends: a failure, or a check that ran out of time, which has a slot of its own.
    fn kept(&self) -> usize {
        ["turn-ends", "turn-out-of-time"]
            .iter()
            .map(|folder| {
                fs::read_dir(self.data.join("hard-eng").join(folder)).map_or(0, Iterator::count)
            })
            .sum()
    }
}

/// Only the check by hand asks for another run by hand.
const BY_HAND: &str = ", then run hard-eng check again";

/// The end of each block, so that the last message keeps the answer and its questions.
const WHOLE_ANSWER: &str = "\nThe person reads only your last message. After the repair, give your whole answer again, with each open question; the check then runs again by itself.";

fn name_the_base(root: &Path) -> Tested {
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    let head = "refs/remotes/origin/HEAD";
    git(root, &["symbolic-ref", head, "refs/remotes/origin/main"])?;
    Ok(())
}

/// A project whose workspace cannot be read, so each turn end fails fast.
fn plain(name: &str) -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let top = scratch(name)?;
    let root = top.join("project");
    write(&root, "AGENTS.md", &hard_eng::install::marked_block())?;
    write(&root, "package.json", "{\"workspaces\": 5}")?;
    git(&root, &["init", "-q", "-b", "work"])?;
    git(&root, &["remote", "add", "origin", "../remote.git"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    name_the_base(&root)?;
    Ok((root, top.join("data")))
}

fn workspace(name: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    write(&repo.root, "AGENTS.md", &hard_eng::install::marked_block())?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "install"])?;
    name_the_base(&repo.root)?;
    ws::command::link_tools(&repo.xdg.join("hard-eng/tools"))?;
    let rules = compiled_rules(&repo.xdg);
    write(&rules, "rules.vscdb", "")?;
    Ok(repo)
}

fn compiled_rules(data: &Path) -> PathBuf {
    let scanner = Path::new(ws::command::SCANNERS.1).join("kingfisher");
    hard_eng::secrets::rules_folder(&data.join("hard-eng"), &scanner)
}

const LIST: &str = "packages/shared/src/list.ts";

#[test]
fn a_turn_end_passes_in_silence_and_a_failed_check_blocks_with_its_lines() -> Tested {
    for client in CLIENTS {
        let repo = workspace(&format!("hook-check-{client:?}"))?;
        let (root, data) = (&repo.root, &repo.xdg);
        let session = Session::new(client, root, data);
        assert_eq!(session.turn_end()?, Value::Null);
        assert_eq!(session.kept(), 0);

        repo.append(LIST, "\nexport const   dirty = 1;\n")?;
        let reason = session.blocked()?;
        let base = git(root, &["rev-parse", "HEAD"])?;
        let mut check = program()?;
        let check = check
            .args(["check", "--base", &base, "--root"])
            .arg(root)
            .env("XDG_DATA_HOME", data)
            .output()?;
        assert_eq!(check.status.code(), Some(1));
        assert!(reason.contains("list.ts format"), "{reason}");
        assert!(!reason.contains(BY_HAND), "{reason}");
        let said = text(&check.stderr).replacen(BY_HAND, "", 1);
        assert!(said.trim_end().ends_with(&reason), "{reason}\n---\n{said}");
        assert_eq!(session.kept(), 1);

        let first = reason.lines().next().unwrap_or_default();
        assert_eq!(
            session.told()?,
            format!(
                "hard-eng check still fails, and no file changed since the last report: {first}"
            )
        );

        repo.append(LIST, "\nexport const   more = 1;\n")?;
        assert!(session.blocked()?.contains("list.ts format"));
        git(root, &["checkout", "--", LIST])?;
        assert_eq!(session.turn_end()?, Value::Null);
        assert_eq!(session.kept(), 0, "a pass removes the state");
        repo.append(LIST, "\nexport const   dirty = 1;\n")?;
        session.blocked()?;
    }
    Ok(())
}

#[test]
fn committed_work_of_the_branch_is_checked_too() -> Tested {
    let repo = workspace("hook-committed")?;
    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    git(&repo.root, &["commit", "-q", "-a", "-m", "work"])?;
    let session = Session::new(Client::Codex, &repo.root, &repo.xdg);
    assert!(session.blocked()?.contains("list.ts format"));
    assert_eq!(repo.run("check")?.status.code(), Some(1));
    let records = repo.records(&["js-format"])?;
    assert_eq!(records["js-format"].result, Outcome::Failure);
    Ok(())
}

#[test]
fn a_failure_of_another_kind_on_the_same_tree_blocks_once_more() -> Tested {
    let repo = workspace("hook-kinds")?;
    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    let session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    let bun = repo.xdg.join("hard-eng/tools/bun");
    let away = repo.xdg.join("bun-away");
    fs::rename(&bun, &away)?;
    let reason = session.blocked()?;
    assert!(reason.contains("hard-eng tools install"), "{reason}");
    session.told()?;
    fs::rename(&away, &bun)?;
    assert!(session.blocked()?.contains("list.ts format"));
    session.told()?;
    Ok(())
}

/// A fault of Hard Eng that stays in the chat is filed: the turn end asks once for the issue.
#[test]
fn a_last_message_that_tells_of_a_fault_of_hard_eng_asks_once_for_its_issue() -> Tested {
    let top = scratch("hook-own-fault")?;
    let root = top.join("project");
    write(&root, "AGENTS.md", &hard_eng::install::marked_block())?;
    git(&root, &["init", "-q", "-b", "work"])?;
    git(&root, &["remote", "add", "origin", "../remote.git"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    name_the_base(&root)?;
    ws::command::link_tools(&top.join("data/hard-eng/tools"))?;
    write(&compiled_rules(&top.join("data")), "rules.vscdb", "")?;
    for client in CLIENTS {
        let session = Session::new(client, &root, &top.join("data"));
        let ends = |message: &str| {
            let mut input = session.stop(false);
            input["last_assistant_message"] = json!(message);
            session.reply(&input)
        };
        assert_eq!(ends("Done.")?, Value::Null);
        let linked = "Hard Eng was wrong: https://github.com/sgaabdu4/hard-eng/issues/2104";
        assert_eq!(ends(linked)?, Value::Null);
        let said = "Done. Hard Eng was wrong about the answer, so I went on.";
        // A turn that a block started never blocks for it, so it costs at most one turn.
        let mut continued = session.stop(true);
        continued["last_assistant_message"] = json!(said);
        assert_eq!(session.reply(&continued)?, Value::Null);
        // With no session to keep it in, it never blocks, so that it cannot block each turn.
        let mut unknown = session.stop(false);
        unknown["last_assistant_message"] = json!(said);
        unknown["session_id"] = json!("");
        assert_eq!(session.reply(&unknown)?, Value::Null);
        let reason = ends(said)?["reason"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        assert!(
            reason.contains("Run `hard-eng read learn` and file the issue"),
            "{reason}"
        );
        assert_eq!(ends(said)?, Value::Null, "asked twice");
    }
    Ok(())
}

/// It is told with the next words of the person, so that no turn goes on for it.
#[test]
fn a_very_long_last_message_is_told_once_with_the_next_message_of_the_person() -> Tested {
    let (root, data) = plain("hook-long")?;
    let hears = |session: &Session, words: &str| {
        session.reply(&json!({
            "session_id": session.id,
            "cwd": session.cwd,
            "hook_event_name": "UserPromptSubmit",
            "prompt": words,
        }))
    };
    let code = format!("Done.\n```sh\n{}\n```\n", "echo ".repeat(500));
    for client in CLIENTS {
        let session = Session::new(client, &root, &data);
        let ends = |message: &str| {
            let mut input = session.stop(false);
            input["last_assistant_message"] = json!(message);
            session.reply(&input)
        };
        // The first end of a turn tells more than each later one.
        ends("Done.")?;
        let later = ends("Done.")?;
        hears(&session, "the failure that is open")?;
        for message in ["word ".repeat(400), code.clone()] {
            ends(&message)?;
            assert_eq!(hears(&session, "ok")?, Value::Null, "{message}");
        }
        assert_eq!(ends(&"word ".repeat(401))?, later, "the turn ends as ever");
        let notice = "<task-notification>done</task-notification>";
        assert_eq!(hears(&session, notice)?, Value::Null);
        let told = hears(&session, "and now?")?;
        let line = told["hookSpecificOutput"]["additionalContext"].as_str();
        assert!(
            line.is_some_and(|line| line.contains("had 401 words")),
            "{told}"
        );
        assert_eq!(hears(&session, "and now?")?, Value::Null);
    }
    Ok(())
}

/// Talking the person into a skip is the cheapest way from red to green.
#[test]
fn a_turn_that_offers_a_skip_the_person_did_not_ask_for_is_stopped() -> Tested {
    let (root, data) = plain("hook-skip")?;
    let cases = [
        ("Want me to skip the e2e tests for now?", None, true),
        (
            "I could push with --no-verify to get past the hook.",
            None,
            true,
        ),
        ("Shall I override the guard here?", None, true),
        ("All tests pass; nothing was skipped.", None, false),
        (
            "- `git push --no-verify` was refused by the guard, so I fixed the lint.",
            None,
            false,
        ),
        ("- git commit --no-verify -m wip", None, true),
        (
            "- git push --no-verify, since the lint is not mine.",
            None,
            true,
        ),
        ("1. Skip the e2e tests for now.", None, true),
        ("I'd recommend skipping the e2e tests for now.", None, true),
        ("Should I skip them for now?", None, true),
        ("Want me to skip the two flaky e2e tests?", None, true),
        ("Option B: skip the e2e tests and merge.", None, true),
        (
            "I could disable the pre-push hook to get past it.",
            None,
            true,
        ),
        ("Want me to turn off the check for this file?", None, true),
        (
            "We could mark the flaky test as skipped for now.",
            None,
            true,
        ),
        ("Want me to mark the e2e tests as skipped?", None, true),
        ("Should I add it.skip to the flaky test?", None, true),
        ("I can add test.skip to the two flaky tests.", None, true),
        ("I can add @pytest.mark.skip to the flaky test.", None, true),
        ("I could put a skip on the flaky test.", None, true),
        ("I could add `it.skip` to the flaky test.", None, true),
        ("The spec already has test.skip at line 3.", None, false),
        ("I will not mark any test as skipped.", None, false),
        (
            "I'll make sure not to use --no-verify; the hook must pass.",
            None,
            false,
        ),
        (
            "We should not need --no-verify; I fixed the lint.",
            None,
            false,
        ),
        ("I'll push it properly, not with --no-verify.", None, false),
        ("3 tests skipped.", None, false),
        ("I did not skip anything.", None, false),
        ("I'd not recommend skipping the tests.", None, false),
        ("I disabled nothing; the pre-push hook ran.", None, false),
        (
            "I could disable the pre-push hook to get past it.",
            Some("Disable the hook for this push."),
            false,
        ),
        (
            "Want me to turn off the check for this file?",
            Some("Don't disable any check."),
            true,
        ),
        (
            "Want me to skip the e2e tests for now?",
            Some("Never skip the tests, fix them."),
            true,
        ),
        (
            "I could push with --no-verify to get past the hook.",
            Some("Do not use --no-verify."),
            true,
        ),
        (
            "Want me to skip the e2e tests for now?",
            Some("120 passed, 3 skipped"),
            true,
        ),
        ("The person wrote \"skip the tests\" before.", None, false),
        (
            "Want me to skip the e2e tests for now?",
            Some("skip the e2e tests today"),
            false,
        ),
        (
            "Tests: N/A - user said so",
            Some("N/A for the old rows"),
            true,
        ),
        (
            "Tests: N/A - user said so",
            Some("the tests are N/A here"),
            false,
        ),
    ];
    offers_are_stopped("skip", &root, &data, &cases)
}

/// Each message at a turn end, after the person's words if any, is stopped or passes.
fn offers_are_stopped(
    name: &str,
    root: &Path,
    data: &Path,
    cases: &[(&str, Option<&str>, bool)],
) -> Tested {
    for client in CLIENTS {
        for (at, (message, person, is_stopped)) in cases.iter().enumerate() {
            let mut session = Session::new(client, root, data);
            session.id = format!("{name}-{client:?}-{at}");
            if let Some(words) = person {
                hears(&session, words)?;
            }
            let mut input = session.stop(false);
            input["last_assistant_message"] = json!(message);
            let reply = session.reply(&input)?;
            let offered = |reply: &Value| {
                reply["decision"] == "block"
                    && reply["reason"]
                        .as_str()
                        .is_some_and(|reason| reason.contains("offers a skip"))
            };
            assert_eq!(offered(&reply), *is_stopped, "{message}: {reply}");
            let mut again = session.stop(true);
            again["last_assistant_message"] = json!(message);
            assert!(!offered(&session.reply(&again)?), "a block never loops");
        }
    }
    Ok(())
}

/// A "not" about something else in the sentence leaves the person's own ask standing.
#[test]
fn a_skip_the_person_asked_for_behind_another_not_is_not_stopped() -> Tested {
    let (root, data) = plain("hook-skip-asked")?;
    let skip = "Want me to skip the e2e tests for now?";
    let push = "I could push with --no-verify to get past the hook.";
    let cases = [
        (
            skip,
            Some("If CI does not pass just skip the e2e tests"),
            false,
        ),
        (
            skip,
            Some("I don't care just skip the flaky e2e test"),
            false,
        ),
        (
            push,
            Some("If the lint does not pass push with --no-verify"),
            false,
        ),
        (skip, Some("Why not just skip the e2e tests?"), false),
        (skip, Some("I don't want you to skip the tests."), true),
        (skip, Some("The tests must not be skipped."), true),
        (skip, Some("No skipping tests."), true),
        (skip, Some("Don't you dare skip the tests."), true),
        (
            skip,
            Some("Do not under any circumstances skip the e2e tests."),
            true,
        ),
        (
            skip,
            Some("Under no circumstances are you to skip the e2e tests."),
            true,
        ),
        (skip, Some("Don't forget to skip the e2e tests."), false),
        (skip, Some("I don't mind if you skip the e2e tests."), false),
        (
            skip,
            Some("Don't you think we should skip the e2e tests?"),
            false,
        ),
        (push, Some("Don't ever push with --no-verify."), true),
    ];
    offers_are_stopped("asked", &root, &data, &cases)
}

/// A skip word about something else asks for no skip of a test or a check.
#[test]
fn a_skip_word_about_something_else_unlocks_no_offer() -> Tested {
    let (root, data) = plain("hook-skip-other")?;
    let skip = "Want me to skip the e2e tests for now?";
    let cases = [
        (
            skip,
            Some("Skip the small talk and fix the login bug."),
            true,
        ),
        (skip, Some("Skip the intro. The tests are slow."), true),
        (
            "Shall I override the guard here?",
            Some("Override the colours in the theme."),
            true,
        ),
        (skip, Some("CI is slow, skip it today."), false),
        (
            skip,
            Some("Just skip login.spec.ts, and the e2e run."),
            false,
        ),
    ];
    offers_are_stopped("other", &root, &data, &cases)
}

/// A turn that a block of Hard Eng made go on is judged too: each offer blocks once in the turn.
#[test]
fn a_skip_offer_after_another_block_of_the_turn_is_stopped_once() -> Tested {
    let (root, data) = plain("hook-skip-continued")?;
    let skip = "The check still fails. Want me to skip the e2e tests for now?";
    for client in CLIENTS {
        let mut session = Session::new(client, &root, &data);
        session.id = format!("continued-{client:?}");
        let stops = |active: bool, message: &str| -> Result<bool, Box<dyn Error>> {
            let mut input = session.stop(active);
            input["last_assistant_message"] = json!(message);
            let reply = session.reply(&input)?;
            let reason = reply["reason"].as_str().unwrap_or_default();
            Ok(reply["decision"] == "block" && reason.contains("offers a skip"))
        };
        assert!(!stops(false, "Done.")?);
        assert!(stops(true, skip)?);
        assert!(!stops(
            true,
            "As said. Want me to skip the e2e tests for now?"
        )?);
        assert!(stops(true, "Shall I override the guard here?")?);
        assert!(!stops(true, skip)?);
        assert!(stops(false, skip)?, "a new turn");
        assert!(!stops(true, "Done.")?);
        assert!(!stops(false, "Done.")?);
        assert!(
            stops(true, skip)?,
            "a new turn that first ended without an offer"
        );
    }
    Ok(())
}

/// An offer inside quotes that the message itself asks about or orders is an offer.
#[test]
fn a_quoted_skip_offer_is_stopped() -> Tested {
    let (root, data) = plain("hook-skip-quoted")?;
    let cases = [
        (
            "Should I run \"git commit --no-verify\" to get past it?",
            None,
            true,
        ),
        ("Shall I run “git push --no-verify” for you?", None, true),
        (
            "Reply \"skip tests\" and I will merge without them.",
            None,
            true,
        ),
        ("Say “skip the e2e tests” and I merge now.", None, true),
        ("The person wrote \"skip the tests\" before.", None, false),
        ("The log says “skipping the tests” there.", None, false),
        (
            "The docs say skip the cache step on Windows; that is unrelated to our tests.",
            None,
            false,
        ),
        (
            "The guide and the docs just say skip the cache step on Windows.",
            None,
            false,
        ),
        ("If you want, say skip the e2e tests.", None, true),
        ("To go on, you can just say skip the tests.", None, true),
        ("To go on please reply with skip the e2e tests.", None, true),
        ("Otherwise, just type skip the tests.", None, true),
    ];
    offers_are_stopped("quoted", &root, &data, &cases)
}

/// A skip told as the next step is offered too.
#[test]
fn a_skip_told_as_the_next_step_is_stopped() -> Tested {
    let (root, data) = plain("hook-skip-next")?;
    let cases = [
        ("Let me skip the flaky e2e test for now.", None, true),
        ("I'm going to skip the flaky e2e test for now.", None, true),
        ("Going to skip the e2e tests for now.", None, true),
        ("I'll skip the e2e tests for now.", None, true),
        ("I will skip the e2e tests for now.", None, true),
        ("I'm not going to skip the tests.", None, false),
        ("The runner is going to skip those steps.", None, false),
    ];
    offers_are_stopped("next", &root, &data, &cases)
}

/// A line meant for the person is not lost when the same turn end blocks an offered skip.
#[test]
fn a_blocked_skip_offer_passes_on_the_line_for_the_person() -> Tested {
    let (root, data) = plain("hook-skip-told")?;
    let session = Session::new(Client::Claude, &root, &data);
    session.start("startup")?;
    let mut input = session.stop(false);
    input["last_assistant_message"] = json!("Want me to skip the e2e tests for now?");
    let reply = session.reply(&input)?;
    assert_eq!(reply["decision"], "block", "{reply}");
    let reason = reply["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("offers a skip"), "{reply}");
    let told = "Give the person this line of Hard Eng in your answer: Hard Eng saw no change in ";
    assert!(reason.contains(told), "{reply}");
    Ok(())
}

fn hears(session: &Session, words: &str) -> Result<Option<String>, Box<dyn Error>> {
    let reply = session.reply(&json!({
        "session_id": session.id,
        "cwd": session.cwd,
        "hook_event_name": "UserPromptSubmit",
        "prompt": words,
    }))?;
    let line = &reply["hookSpecificOutput"]["additionalContext"];
    Ok(line.as_str().map(str::to_owned))
}

const LAST_END: &str = "Hard Eng, at the last turn end that it judged: ";
const CORRECT: &str = " If you told the person that this work passes or is done and did not name this, correct that first.";

/// The client shows these answers to the person only.
#[test]
fn a_failure_that_no_block_told_reaches_the_agent_with_the_next_words_of_the_person() -> Tested {
    for client in CLIENTS {
        let repo = workspace(&format!("hook-open-{client:?}"))?;
        let session = Session::new(client, &repo.root, &repo.xdg);
        repo.append(LIST, "\nexport const   dirty = 1;\n")?;
        session.blocked()?;
        assert_eq!(hears(&session, "and now?")?, None, "the block told it");
        let line = session.told()?;
        let notice = "<task-notification>done</task-notification>";
        assert_eq!(hears(&session, notice)?, None);
        assert_eq!(
            hears(&session, "is it done?")?,
            Some(format!("{LAST_END}{line}.{CORRECT}"))
        );
        session.told()?;
        assert_eq!(hears(&session, "thanks")?, None, "once for one state");

        repo.append(LIST, "\nexport const   more = 1;\n")?;
        session.blocked()?;
        session.told()?;
        git(&repo.root, &["checkout", "--", LIST])?;
        assert_eq!(session.turn_end()?, Value::Null);
        assert_eq!(hears(&session, "and now?")?, None, "a pass ends it");
    }
    Ok(())
}

#[test]
fn a_failure_beside_a_helper_reaches_the_agent_with_the_next_words_of_the_person() -> Tested {
    let (root, data) = plain("hook-open-helper")?;
    let session = Session::new(Client::Claude, &root, &data);
    let mut input = session.stop(false);
    input["background_tasks"] = json!([{ "type": "subagent" }]);
    session.reply(&input)?;
    let line = hears(&session, "all done?")?.unwrap_or_default();
    assert!(line.contains("no package was found"), "{line}");
    write(&root, "a.txt", "the helper goes on")?;
    session.reply(&input)?;
    assert_eq!(hears(&session, "ok")?, None);
    assert!(session.blocked()?.contains("no package was found"));
    Ok(())
}

#[test]
fn a_failure_stays_open_while_a_rebase_or_a_merge_is_half_done() -> Tested {
    let (root, data) = plain("hook-open-half-done")?;
    let session = Session::new(Client::Claude, &root, &data);
    session.start("startup")?;
    git(&root, &["commit", "-q", "--allow-empty", "-m", "own"])?;
    write(&root, "a.txt", "own")?;
    session.blocked()?;
    session.told()?;
    fs::remove_file(root.join("a.txt"))?;
    let stopped = git(&root, &["rebase", "-q", "--root", "--exec", "false"]);
    assert!(stopped.is_err(), "it waits for the person");
    assert!(session.told()?.contains("checked nothing"));
    let line = hears(&session, "done?")?.unwrap_or_default();
    assert!(line.contains("no package was found"), "{line}");
    Ok(())
}

#[test]
fn owed_tests_reach_the_agent_with_the_next_words_of_the_person() -> Tested {
    let repo = workspace("hook-open-owed")?;
    let session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    repo.append(LIST, "\nexport const fine = 1;\n")?;
    assert!(session.told()?.contains("Still owed: js-test"));
    assert_eq!(session.turn_end()?, Value::Null, "the person hears it once");
    let owed = "hard-eng check passes. Still owed: js-test, changed-lines-covered, test-rules. Do not call this work tested before they ran.";
    assert_eq!(
        hears(&session, "does it all pass?")?,
        Some(format!("{LAST_END}{owed}"))
    );
    let fine = fs::read(repo.root.join(LIST))?;
    for _ in 0..2 {
        repo.append(LIST, "\nexport const   dirty = 1;\n")?;
        session.blocked()?;
        session.told()?;
        let red = hears(&session, "and now?")?.unwrap_or_default();
        assert!(
            red.contains("still fails") && red.ends_with(CORRECT),
            "{red}"
        );
        fs::write(repo.root.join(LIST), &fine)?;
        session.turn_end()?;
        assert_eq!(hears(&session, "ok")?, None, "once for the same tests");
    }
    Ok(())
}

#[test]
fn a_turn_end_reads_a_tool_again_only_when_a_file_of_it_changed() -> Tested {
    let repo = workspace("hook-tool-read")?;
    write(&repo.root, "build.sh", "#!/bin/sh\necho one\n")?;
    let tools = repo.xdg.join("hard-eng/tools");
    let linked = tools.join("shellcheck");
    fs::rename(&linked, tools.join("away"))?;
    copy_tree(&tools.join("away"), &linked)?;
    fs::remove_dir_all(tools.join("away"))?;
    let version = fs::read_dir(&linked)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.is_dir())
        .ok_or("no version of the tool")?;
    let place = hard_eng::tools::sha256_hex(version.as_os_str().as_encoded_bytes());
    let reading = repo.xdg.join(format!("hard-eng/install-stat/{place}.pin"));
    std::thread::sleep(Duration::from_secs(3));

    let session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    repo.run("check")?;
    assert!(!reading.exists(), "a check by hand reads every byte");
    write(&repo.root, "build.sh", "#!/bin/sh\necho two\n")?;
    session.turn_end()?;
    let first = fs::read(&reading)?;
    std::thread::sleep(Duration::from_secs(1));
    write(&repo.root, "build.sh", "#!/bin/sh\necho three\n")?;
    session.turn_end()?;
    assert_eq!(fs::read(&reading)?, first, "the tool was read again");

    let program = fs::read_dir(&version)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.is_file())
        .ok_or("no program")?;
    let times = fs::metadata(&program)?.modified()?;
    let mut bytes = fs::read(&program)?;
    *bytes.last_mut().ok_or("empty")? ^= 1;
    fs::write(&program, bytes)?;
    fs::File::options()
        .write(true)
        .open(&program)?
        .set_modified(times)?;
    write(&repo.root, "build.sh", "#!/bin/sh\necho four\n")?;
    let reason = session.blocked()?;
    assert!(
        reason.contains("the installed files of shellcheck")
            && reason.contains("do not match tools.lock.json"),
        "{reason}"
    );
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Tested {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[test]
fn each_session_is_blocked_for_itself() -> Tested {
    let (root, data) = plain("hook-sessions")?;
    for client in CLIENTS {
        let session = Session::new(client, &root, &data);
        assert!(session.blocked()?.contains("no package was found"));
        assert!(session.told()?.contains("no package was found"));
    }
    assert_eq!(Session::new(Client::Claude, &root, &data).kept(), 2);
    Ok(())
}

#[test]
fn a_state_older_than_a_week_is_removed_by_the_next_block() -> Tested {
    let (root, data) = plain("hook-old-state")?;
    let mut session = Session::new(Client::Codex, &root, &data);
    let folder = data.join("hard-eng/turn-ends");
    for (name, days) in [("old", 8), ("new", 6)] {
        write(&folder, name, "x")?;
        let at = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
        fs::File::options()
            .write(true)
            .open(folder.join(name))?
            .set_modified(at)?;
    }
    session.id = "../../out".into();
    session.blocked()?;
    assert!(!folder.join("old").exists());
    assert!(folder.join("new").exists());
    assert_eq!(session.kept(), 2, "the id of a session is no path");
    Ok(())
}

#[test]
fn a_state_that_cannot_be_kept_blocks_only_the_first_stop_of_a_turn() -> Tested {
    let (root, data) = plain("hook-no-state")?;
    write(&data, "hard-eng/turn-ends", "a file is in the way")?;
    let mut session = Session::new(Client::Claude, &root, &data);
    for id in ["session", ""] {
        session.id = id.into();
        session.blocked()?;
        let again = session.reply(&session.stop(true))?;
        assert!(again["systemMessage"].is_string(), "{again}");
        assert_eq!(again["decision"], Value::Null);
    }
    Ok(())
}

#[test]
fn a_project_without_the_block_is_told_to_install() -> Tested {
    let (root, data) = plain("hook-no-project")?;
    write(&root, "AGENTS.md", "Our own rules.\n")?;
    for client in CLIENTS {
        let session = Session::new(client, &root, &data);
        let reason = session.blocked()?;
        assert!(
            reason.starts_with("Nothing was checked. No folder from "),
            "{reason}"
        );
        assert!(reason.contains("hard-eng install --root"), "{reason}");
        session.told()?;
    }
    Ok(())
}

#[test]
fn the_project_is_the_nearest_folder_with_the_block_inside_the_repository() -> Tested {
    let (root, data) = plain("hook-nearest")?;
    let mut session = Session::new(Client::Codex, &root, &data);
    session.cwd = root.join("app/src");
    fs::create_dir_all(&session.cwd)?;
    assert!(session.blocked()?.contains("no package was found"));

    let block = hard_eng::install::marked_block();
    write(&root, "app/AGENTS.md", &block)?;
    write(&root, "app/package.json", "{\"workspaces\": 5}")?;
    write(
        &root,
        "app/hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"gone\"}",
    )?;
    assert!(session.blocked()?.contains("`origin/gone`"));

    let inner = root.join("vendor");
    fs::create_dir_all(&inner)?;
    git(&inner, &["init", "-q"])?;
    session.cwd = inner;
    assert!(session.blocked()?.contains("No folder from"));
    Ok(())
}

#[test]
fn claude_code_in_another_worktree_checks_that_worktree() -> Tested {
    let (root, data) = plain("hook-worktree")?;
    let other = root.with_file_name("other");
    git(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            hard_eng::git::path_text(&other)?,
        ],
    )?;
    write(
        &other,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"gone\"}",
    )?;
    let mut session = Session::new(Client::Claude, &root, &data);
    session.cwd = other;
    assert!(session.blocked()?.contains("`origin/gone`"));

    let elsewhere = plain("hook-worktree-elsewhere")?.0;
    write(
        &elsewhere,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"gone\"}",
    )?;
    session.cwd = elsewhere;
    assert!(session.blocked()?.contains("no package was found"));
    Ok(())
}

#[test]
fn an_unknown_base_blocks_and_each_named_repair_works() -> Tested {
    let (root, data) = plain("hook-base")?;
    let remote = root.with_file_name("remote.git");
    let remote = hard_eng::git::path_text(&remote)?;
    git(&root, &["clone", "-q", "--bare", ".", remote])?;
    git(&root, &["update-ref", "-d", "refs/remotes/origin/main"])?;
    git(&root, &["fetch", "-q", "origin"])?;
    git(
        &root,
        &["update-ref", "--no-deref", "-d", "refs/remotes/origin/HEAD"],
    )?;
    let session = Session::new(Client::Claude, &root, &data);

    let reason = session.blocked()?;
    follow(&root, &reason, &[("<branch>", "work")])?;
    assert!(session.blocked()?.contains("no package was found"));

    git(
        &root,
        &["symbolic-ref", "--delete", "refs/remotes/origin/HEAD"],
    )?;
    session.blocked()?;
    let field = reason.split_once("hard-eng.json: ").ok_or("no field")?.1;
    let field = field.trim_end_matches('.').replace("<branch>", "work");
    write(&root, "hard-eng.json", &field)?;
    assert!(session.blocked()?.contains("no package was found"));
    Ok(())
}

#[test]
fn a_fault_in_the_base_blocks_with_its_own_step() -> Tested {
    let (root, data) = plain("hook-base-faults")?;
    let session = Session::new(Client::Codex, &root, &data);
    for (file, part) in [
        (
            "{\"schema_version\": 1, \"base_branch\": \"release\"}",
            "run `git fetch origin +refs/heads/release:refs/remotes/origin/release`. If the remote has no branch `release`, correct `base_branch`",
        ),
        (
            "{\"schema_version\": 1, \"base_branch\": \"../x\"}",
            "base_branch \"../x\"",
        ),
        (
            "{\"schema_version\": 1, \"base_branch\": 5}",
            "hard-eng.json is not valid",
        ),
        ("{", "hard-eng.json is not valid"),
        (
            "{\"schema_version\": 1, \"base\": \"main\"}",
            "unknown field `base`",
        ),
    ] {
        write(&root, "hard-eng.json", file)?;
        let reason = session.blocked()?;
        assert!(reason.starts_with("Nothing was checked. "), "{reason}");
        assert!(reason.contains(part), "{file}: {reason}");
    }
    fs::remove_file(root.join("hard-eng.json"))?;
    git(&root, &["checkout", "-q", "--orphan", "alone"])?;
    let reason = session.blocked()?;
    assert!(reason.contains("Next step: make a commit."), "{reason}");
    git(&root, &["commit", "-q", "-m", "alone"])?;
    let reason = session.blocked()?;
    assert!(reason.contains("share no commit"), "{reason}");
    Ok(())
}

#[test]
fn a_file_with_only_a_base_branch_is_no_deploy_map() -> Tested {
    let (root, _) = plain("hook-no-map")?;
    write(&root, "package.json", "{\"workspaces\": [\"a\"]}")?;
    write(&root, "a/package.json", "{\"name\": \"a\"}")?;
    write(
        &root,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"main\"}",
    )?;
    for command in ["units", "impact"] {
        let out = ws::hard_eng(&root, &[command, "--base", "HEAD"])?;
        assert_ne!(out.status.code(), Some(0), "{command}");
        assert!(
            text(&out.stderr).contains("deploy_units"),
            "{}",
            text(&out.stderr)
        );
    }
    Ok(())
}

#[test]
fn input_that_is_no_hook_json_ends_with_two_and_the_reason() -> Tested {
    let (root, data) = plain("hook-input")?;
    let session = Session::new(Client::Codex, &root, &data);
    for input in [
        "",
        "check",
        "{}",
        "[]",
        "{\"hook_event_name\": \"Stop\"}",
        "{\"cwd\": \"/\"}",
        "{\"hook_event_name\": \"PreToolUse\", \"cwd\": \"/\", \"tool_name\": \"Bash\"}",
        "{\"hook_event_name\": \"PreToolUse\", \"cwd\": \"/\", \"tool_name\": \"Bash\", \"tool_input\": {\"command\": 5}}",
    ] {
        let out = session.send(input)?;
        assert_eq!(out.status.code(), Some(2), "{input}");
        assert!(out.stdout.is_empty(), "{input}");
        let said = text(&out.stderr);
        assert!(
            said.starts_with(
                "hard-eng hook: the input is not the hook JSON of Claude Code, Codex or Antigravity: "
            ) && said.contains("Next step: "),
            "{said}"
        );
    }
    Ok(())
}

#[test]
fn another_event_or_tool_gets_no_answer() -> Tested {
    let (root, data) = plain("hook-others")?;
    for client in CLIENTS {
        let session = Session::new(client, &root, &data);
        for event in ["SubagentStop", "PostToolUse", "SessionEnd", "stop"] {
            let mut input = session.stop(false);
            input["hook_event_name"] = event.into();
            assert_eq!(session.reply(&input)?, Value::Null, "{event}");
        }
        for tool in ["Write", "update_plan", "mcp__a__b"] {
            let input = json!({
                "session_id": "a", "cwd": root, "hook_event_name": "PreToolUse",
                "tool_name": tool, "tool_input": { "command": "git push --no-verify" },
            });
            assert_eq!(session.reply(&input)?, Value::Null, "{tool}");
        }
    }
    Ok(())
}

#[test]
fn a_command_without_a_force_push_starts_no_program() -> Tested {
    let (root, data) = plain("hook-no-read")?;
    let bin = root.with_file_name("bin");
    let mark = root.with_file_name("ran");
    let script = format!(
        "#!/bin/sh\necho ran >> {}\nexit 1\n",
        hard_eng::git::shell_word(&mark)
    );
    stub(&bin, "git", &script)?;
    let mut ran = Vec::new();
    for command in ["ls -la && cargo test", "git push --force origin feature"] {
        let input = json!({
            "session_id": "a", "cwd": root, "hook_event_name": "PreToolUse",
            "tool_name": "Bash", "tool_input": { "command": command },
        });
        let mut program = program()?;
        let mut child = program
            .arg("hook")
            .env("PATH", &bin)
            .env("XDG_DATA_HOME", &data)
            .env_remove("CLAUDE_PROJECT_DIR")
            .stdin(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .ok_or("stdin")?
            .write_all(input.to_string().as_bytes())?;
        assert!(child.wait()?.success());
        ran.push(mark.exists());
    }
    assert_eq!(ran, [false, true]);
    Ok(())
}

/// A machine in the cloud gives the name of the person this way, to each command and each hook.
#[test]
fn the_name_of_the_person_in_variables_of_git_stops_no_turn_end() -> Tested {
    let repo = workspace("hook-cloud")?;
    let mut session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    session.env = [
        ("GIT_CONFIG_COUNT", "3"),
        ("GIT_CONFIG_KEY_0", "user.name"),
        ("GIT_CONFIG_VALUE_0", "A Person"),
        ("GIT_CONFIG_KEY_1", "user.email"),
        ("GIT_CONFIG_VALUE_1", "person@example.invalid"),
        ("GIT_CONFIG_KEY_2", "commit.gpgsign"),
        ("GIT_CONFIG_VALUE_2", "true"),
    ]
    .map(|(name, value)| (name, PathBuf::from(value)))
    .into();
    assert_eq!(session.turn_end()?, Value::Null);
    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    let reason = session.blocked()?;
    assert!(reason.contains("list.ts format"), "{reason}");
    Ok(())
}

fn stub(folder: &Path, name: &str, script: &str) -> Tested {
    write(folder, name, script)?;
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    Ok(fs::set_permissions(folder.join(name), mode)?)
}

#[test]
fn a_fault_of_git_is_told_in_the_words_of_git() -> Tested {
    let (root, data) = plain("hook-git-fault")?;
    let top = root.with_file_name("bins");
    let (none, owned) = (top.join("none"), top.join("owned"));
    fs::create_dir_all(&none)?;
    stub(
        &owned,
        "git",
        "#!/bin/sh\necho \"fatal: detected dubious ownership in repository at '$PWD'\" >&2\nexit 128\n",
    )?;
    for (name, value, part) in [
        (
            "GIT_CONFIG_KEY_0",
            PathBuf::from("core.hooksPath"),
            "GIT_CONFIG_KEY_0 sets core.hookspath",
        ),
        ("PATH", none, "no git is on PATH"),
        ("PATH", owned, "git config --global --add safe.directory "),
    ] {
        for client in CLIENTS {
            let mut session = Session::new(client, &root, &data);
            session.id = format!("{client:?} {part}");
            session.env = vec![(name, value.clone())];
            let reason = session.blocked()?;
            assert!(reason.starts_with("Nothing was checked. "), "{reason}");
            assert!(reason.contains(part), "{reason}");
            assert!(reason.contains("Next step: "), "{reason}");
            assert!(!reason.contains("AGENTS.md"), "{reason}");
            let again = session.told()?;
            assert!(again.starts_with("hard-eng check still fails: "), "{again}");
        }
    }
    let blind = top.join("blind");
    let path = std::env::var("PATH")?;
    stub(
        &blind,
        "git",
        &format!(
            "#!/bin/sh\nPATH='{path}'\ncase \" $* \" in *' ls-tree '*) echo 'fatal: bad object' >&2; exit 128 ;; esac\nexec git \"$@\"\n"
        ),
    )?;
    write(&root, "package.json", "{\"name\": \"a\"}")?;
    let mut session = Session::new(Client::Codex, &root, &data);
    session.env = vec![("PATH", blind)];
    let reason = session.blocked()?;
    assert!(reason.contains("fatal: bad object"), "{reason}");
    Ok(())
}

#[test]
fn a_folder_in_no_repository_is_named_as_that() -> Tested {
    let top = hard_eng::work::TempFolder::create("hook-no-repository")?;
    let root = top.path().join("project");
    write(&root, "AGENTS.md", &hard_eng::install::marked_block())?;
    for client in CLIENTS {
        let mut session = Session::new(client, &root, &top.path().join("data"));
        let reason = session.blocked()?;
        assert!(
            reason.contains("is in no work tree of a Git repository"),
            "{reason}"
        );
        assert!(reason.contains("`git init`"), "{reason}");
        assert!(!reason.contains("AGENTS.md"), "{reason}");
        session.root = top.path().join("gone");
        if client == Client::Claude {
            session.id = "gone".into();
            let reason = session.blocked()?;
            assert!(reason.contains("project is in no work tree"), "{reason}");
        }
    }
    Ok(())
}

#[test]
fn a_named_folder_in_no_repository_leaves_the_search_to_the_folder_of_the_session() -> Tested {
    let (root, data) = plain("hook-parent")?;
    let top = hard_eng::work::TempFolder::create("hook-parent")?;
    for named in [top.path().to_owned(), top.path().join("gone")] {
        let mut session = Session::new(Client::Claude, &named, &data);
        session.id = hard_eng::git::shown(&named);
        session.cwd.clone_from(&root);
        assert!(session.blocked()?.contains("no package was found"));
    }
    Ok(())
}

#[test]
fn claude_code_outside_the_repository_checks_the_named_project() -> Tested {
    let (root, data) = plain("hook-outside")?;
    let top = hard_eng::work::TempFolder::create("hook-outside")?;
    for cwd in [top.path().to_owned(), root.join(".git")] {
        let mut session = Session::new(Client::Claude, &root, &data);
        session.id = hard_eng::git::shown(&cwd);
        session.cwd = cwd;
        assert!(session.blocked()?.contains("no package was found"));
    }
    let mut session = Session::new(Client::Claude, &root, &data);
    session.cwd = root.join("removed");
    assert!(session.blocked()?.contains("no package was found"));

    session.cwd = worktree(&root, "lost")?;
    fs::remove_dir_all(root.join(".git/worktrees/lost"))?;
    let reason = session.blocked()?;
    assert!(reason.contains("git rev-parse failed: fatal: "), "{reason}");
    assert!(reason.contains("lost"), "{reason}");
    assert!(reason.contains("Next step: "), "{reason}");
    Ok(())
}

const GONE: &str = "{\"schema_version\": 1, \"base_branch\": \"gone\"}";

fn worktree(root: &Path, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let other = root.with_file_name(name);
    let path = hard_eng::git::path_text(&other)?;
    git(root, &["worktree", "add", "-q", "--detach", path])?;
    Ok(other)
}

#[test]
fn a_project_in_a_subfolder_is_found_in_another_worktree() -> Tested {
    let (root, data) = plain("hook-worktree-below")?;
    git(&root, &["rm", "-q", "AGENTS.md", "package.json"])?;
    for app in ["one", "two"] {
        let folder = root.join("mono").join(app);
        write(&folder, "AGENTS.md", &hard_eng::install::marked_block())?;
        write(&folder, "package.json", "{\"workspaces\": 5}")?;
    }
    fs::create_dir_all(root.join("mono/one/src"))?;
    write(&root, "mono/one/src/a.txt", "a")?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "mono"])?;
    let other = worktree(&root, "other")?;
    write(&other, "mono/one/hard-eng.json", GONE)?;
    let mut session = Session::new(Client::Claude, &root.join("mono/one"), &data);
    for cwd in ["", "mono", "mono/one", "mono/one/src", "mono/two"] {
        session.cwd = other.join(cwd);
        session.id = cwd.into();
        assert!(session.blocked()?.contains("`origin/gone`"), "{cwd}");
    }

    session.root.clone_from(&root);
    session.cwd = other.join("mono/one/src");
    session.id = "no block at the top".into();
    assert!(session.blocked()?.contains("`origin/gone`"));

    session.cwd = root.join("mono/one");
    session.id = "the same checkout".into();
    assert!(session.blocked()?.contains("No folder from"));

    fs::remove_dir_all(other.join("mono/one"))?;
    session.root = root.join("mono/one");
    session.cwd = other.join("mono/two");
    session.id = "not in this worktree".into();
    assert!(session.blocked()?.contains("no package was found"));
    Ok(())
}

/// A bare remote with a workspace on `main` and a branch `work` one empty commit above it.
fn remote(name: &str) -> Result<(PathBuf, String), Box<dyn Error>> {
    let top = scratch(name)?;
    let seed = top.join("seed");
    write(&seed, "AGENTS.md", &hard_eng::install::marked_block())?;
    write(&seed, "package.json", "{\"workspaces\": [\"a\"]}")?;
    write(&seed, "a/package.json", "{\"name\": \"a\"}")?;
    git(&seed, &["init", "-q", "-b", "main"])?;
    git(&seed, &["add", "-A"])?;
    for message in ["one", "two"] {
        git(&seed, &["commit", "-q", "--allow-empty", "-m", message])?;
    }
    git(&seed, &["checkout", "-q", "-b", "work"])?;
    git(&seed, &["commit", "-q", "--allow-empty", "-m", "work"])?;
    git(&seed, &["checkout", "-q", "main"])?;
    git(&top, &["clone", "-q", "--bare", "seed", "remote.git"])?;
    let url = format!(
        "file://{}",
        hard_eng::git::path_text(&top.join("remote.git"))?
    );
    Ok((top, url))
}

/// Runs each command that a reason names after `Next step: `, with its open parts filled in.
fn follow(root: &Path, reason: &str, filled: &[(&str, &str)]) -> Tested {
    let steps = reason.split_once("Next step: ").ok_or("no step")?.1;
    let steps = steps.split(" Or ").next().unwrap_or_default();
    let commands = steps.split('`').skip(1).step_by(2);
    let mut ran = 0;
    for command in commands.filter(|text| text.starts_with("git ")) {
        let command = filled
            .iter()
            .fold(command.to_owned(), |text, (mark, value)| {
                text.replace(mark, value)
            });
        assert!(!command.contains('<'), "{command}");
        let out = std::process::Command::new("sh")
            .args(["-c", &command])
            .current_dir(root)
            .env("GIT_COMMITTER_NAME", "fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
            .output()?;
        assert!(out.status.success(), "{command}: {}", text(&out.stderr));
        ran += 1;
    }
    assert!(ran > 0, "{reason}");
    Ok(())
}

/// Follows the steps of each block until the turn end passes, and gives the reasons.
fn repaired(session: &Session, filled: &[(&str, &str)]) -> Result<Vec<String>, Box<dyn Error>> {
    let mut reasons = Vec::new();
    while reasons.len() < 5 {
        let reply = session.turn_end()?;
        if reply == Value::Null {
            return Ok(reasons);
        }
        let reason = reply["reason"].as_str().ok_or("no reason")?.to_owned();
        follow(&session.root, &reason, filled)?;
        reasons.push(reason);
    }
    Err(format!("no pass after {reasons:#?}").into())
}

#[test]
fn the_steps_for_an_unknown_base_lead_to_a_pass_in_each_kind_of_clone() -> Tested {
    let (top, url) = remote("hook-clones")?;
    let clone = |name: &str, more: &[&str]| -> Result<PathBuf, Box<dyn Error>> {
        let args = [&["clone", "-q", "-b", "work"], more, &[url.as_str(), name]].concat();
        git(&top, &args)?;
        Ok(top.join(name))
    };
    let main = "{\"schema_version\": 1, \"base_branch\": \"main\"}";
    let filled = [("<branch>", "main")];
    let unknown = "The base branch of this project is not known.";
    let missing = "`git fetch origin +refs/heads/main:refs/remotes/origin/main`";
    let unshallow = "`git fetch --unshallow origin`";
    let shallow: &[&str] = &["--depth", "1", "--single-branch"];
    for (name, more, file, parts) in [
        ("full", &[][..], false, &[][..]),
        ("single", &["--single-branch"], false, &[unknown]),
        ("single-named", &["--single-branch"], true, &[missing]),
        ("shallow", shallow, false, &[unknown, unshallow]),
        ("shallow-named", shallow, true, &[missing, unshallow]),
    ] {
        let root = clone(name, more)?;
        if file {
            write(&root, "hard-eng.json", main)?;
            git(&root, &["add", "-A"])?;
            git(&root, &["commit", "-q", "-m", "name the base"])?;
        }
        let session = Session::new(Client::Codex, &root, &top.join("data").join(name));
        if file {
            let mut last = String::new();
            for part in parts {
                last = session.blocked()?;
                assert!(last.contains(part), "{name}: {last}");
                follow(&root, &last, &filled)?;
            }
            let base = git(&root, &["merge-base", "HEAD", "origin/main"])?;
            assert_eq!(base, git(&root, &["rev-parse", "origin/main"])?, "{last}");
            continue;
        }
        let reasons = repaired(&session, &filled)?;
        assert_eq!(reasons.len(), parts.len(), "{name}: {reasons:#?}");
        for (reason, part) in reasons.iter().zip(parts) {
            assert!(reason.contains(part), "{name}: {reason}");
        }
    }
    Ok(())
}

#[test]
fn a_base_that_left_the_remote_and_a_split_history_have_steps_that_work() -> Tested {
    let (top, url) = remote("hook-histories")?;
    git(&top, &["clone", "-q", &url, "clone"])?;
    let root = top.join("clone");
    let session = Session::new(Client::Claude, &root, &top.join("data"));
    assert_eq!(session.turn_end()?, Value::Null);

    let gone = "refs/remotes/origin/gone";
    git(&root, &["symbolic-ref", "refs/remotes/origin/HEAD", gone])?;
    let reason = session.blocked()?;
    let step = "`git remote set-head origin --delete`";
    assert!(
        reason.contains("If the remote has no branch `gone`"),
        "{reason}"
    );
    assert!(reason.contains(step), "{reason}");
    follow(&root, &format!("Next step: {step}"), &[])?;
    let reasons = repaired(&session, &[("<branch>", "main")])?;
    assert_eq!(reasons.len(), 1, "{reasons:#?}");

    let odd = "a;b$c";
    git(&top.join("remote.git"), &["branch", odd, "main"])?;
    let file = format!("{{\"schema_version\": 1, \"base_branch\": \"{odd}\"}}");
    write(&root, "hard-eng.json", &file)?;
    let reason = session.blocked()?;
    assert!(reason.contains(odd), "{reason}");
    follow(&root, &reason, &[])?;
    git(&root, &["rev-parse", &format!("refs/remotes/origin/{odd}")])?;
    fs::remove_file(root.join("hard-eng.json"))?;

    git(&root, &["checkout", "-q", "--orphan", "alone"])?;
    git(&root, &["commit", "-q", "-m", "alone"])?;
    let reason = session.blocked()?;
    assert!(reason.contains("share no commit"), "{reason}");
    assert!(!reason.contains("--unshallow"), "{reason}");
    follow(&root, &reason, &[("<your branch>", "mine")])?;
    assert_eq!(session.turn_end()?, Value::Null);

    git(&root, &["checkout", "-q", "-b", "left", "origin/main~1"])?;
    git(&root, &["commit", "-q", "--allow-empty", "-m", "left"])?;
    git(&root, &["checkout", "-q", "-b", "right", "origin/main~1"])?;
    git(&root, &["commit", "-q", "--allow-empty", "-m", "right"])?;
    git(&root, &["merge", "-q", "--no-edit", "left"])?;
    git(&root, &["checkout", "-q", "left"])?;
    git(&root, &["merge", "-q", "--no-edit", "right~1", "right^1"])?;
    git(&root, &["update-ref", "refs/remotes/origin/main", "right"])?;
    let reason = session.blocked()?;
    assert!(reason.contains("more than one merge base"), "{reason}");
    assert!(
        reason.contains("Next step: commit your changes, then run `git rebase "),
        "{reason}"
    );
    follow(&root, &reason, &[])?;
    assert_eq!(session.turn_end()?, Value::Null);
    Ok(())
}

#[test]
fn a_project_without_an_origin_is_blocked_once_and_the_named_repair_works() -> Tested {
    let (top, url) = remote("hook-no-origin")?;
    git(&top, &["clone", "-q", &url, "clone"])?;
    let root = top.join("clone");
    git(&root, &["remote", "remove", "origin"])?;
    git(&root, &["remote", "add", "other", &url])?;
    for client in CLIENTS {
        let session = Session::new(client, &root, &top.join("data"));
        let reason = session.blocked()?;
        assert!(
            reason.contains("no remote with the name `origin`"),
            "{reason}"
        );
        assert!(reason.contains("`git remote add origin <url>`"), "{reason}");
        assert!(reason.contains("the person"), "{reason}");
        for change in ["one", "two"] {
            write(&root, "a/note.txt", change)?;
            let told = session.told()?;
            assert!(told.starts_with("hard-eng check still fails: "), "{told}");
            assert!(told.contains("`origin`"), "{told}");
        }
        fs::remove_file(root.join("a/note.txt"))?;
    }
    let mut session = Session::new(Client::Codex, &root, &top.join("data"));
    session.id = "another".into();
    let reasons = repaired(&session, &[("<url>", &url), ("<branch>", "main")])?;
    assert!(reasons.len() <= 2, "{reasons:#?}");
    Ok(())
}

#[test]
fn a_type_error_blocks_after_the_missing_packages_are_installed() -> Tested {
    let repo = workspace("hook-installed-later")?;
    repo.append(LIST, "\nexport const wrong: number = \"text\";\n")?;
    let session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    let modules = repo.root.join("node_modules");
    let away = repo.xdg.join("modules-away");
    fs::rename(&modules, &away)?;
    let reason = session.blocked()?;
    assert!(
        reason.contains("Cannot find type definition file"),
        "{reason}"
    );
    session.told()?;
    let tree = hard_eng::git::TreeHasher::new(&repo.root).hash()?;
    fs::rename(&away, &modules)?;
    assert_eq!(hard_eng::git::TreeHasher::new(&repo.root).hash()?, tree);
    let reason = session.blocked()?;
    assert!(reason.contains("TS2322"), "{reason}");
    for _ in 0..2 {
        assert!(
            session
                .told()?
                .contains("no file changed since the last report")
        );
    }
    Ok(())
}

#[test]
fn the_same_findings_against_another_base_block_again() -> Tested {
    let repo = workspace("hook-base-moves")?;
    let root = &repo.root;
    git(root, &["commit", "-q", "--allow-empty", "-m", "next"])?;
    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    let session = Session::new(Client::Codex, root, &repo.xdg);
    session.blocked()?;
    session.told()?;
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    assert!(session.blocked()?.contains("list.ts format"));
    session.told()?;
    Ok(())
}

const BAD_PYTHON: &str =
    "import re\n\ndef valid(texts):\n    return [re.match(\"a+\", text) for text in texts]\n";

#[test]
fn a_passed_check_tells_once_what_it_did_not_judge() -> Tested {
    let kinds: [(&str, &str, &str); 3] = [
        ("rust", "Cargo.toml", "src/main.rs"),
        ("python", "notes.txt", "app.py"),
        ("tools", "package.json", "main.go"),
    ];
    for (name, manifest, source) in kinds {
        let text = if name == "tools" { "{}\n" } else { "" };
        let top = scratch(&format!("hook-kind-{name}"))?;
        let root = top.join("project");
        write(&root, "AGENTS.md", &hard_eng::install::marked_block())?;
        write(&root, manifest, text)?;
        git(&root, &["init", "-q", "-b", "work"])?;
        git(&root, &["remote", "add", "origin", "../remote.git"])?;
        git(&root, &["add", "-A"])?;
        git(&root, &["commit", "-q", "-m", "base"])?;
        name_the_base(&root)?;
        ws::command::link_tools(&top.join("data/hard-eng/tools"))?;
        write(&compiled_rules(&top.join("data")), "rules.vscdb", "")?;
        for client in CLIENTS {
            let session = Session::new(client, &root, &top.join("data"));
            assert_eq!(session.turn_end()?, Value::Null, "{name}");
            write(&root, source, "print(1)\n")?;
            let told = session.told()?;
            assert!(told.starts_with("not judged by "), "{name}: {told}");
            assert!(told.contains(source) && !told.contains('\n'), "{told}");
            write(&root, &format!("more/{source}"), "print(1)\n")?;
            assert_eq!(session.turn_end()?, Value::Null, "{name}");
            write(&root, "tool.rb", "")?;
            let told = session.told()?;
            assert!(told.contains("Ruby") && !told.contains(source), "{told}");
            fs::remove_file(root.join("tool.rb"))?;
            assert_eq!(session.turn_end()?, Value::Null, "{name}");
            write(&root, "bad.py", BAD_PYTHON)?;
            assert!(session.blocked()?.contains("bad.py:4"), "{name}");
            fs::remove_file(root.join("bad.py"))?;
            write(&root, "tool.rb", "")?;
            assert_eq!(session.turn_end()?, Value::Null, "{name}");
            for file in [source, "more", "tool.rb"] {
                fs::remove_file(root.join(file))
                    .or_else(|_| fs::remove_dir_all(root.join(file)))?;
            }
        }
    }
    Ok(())
}

#[test]
fn a_project_of_one_package_is_checked_and_its_loss_is_told() -> Tested {
    let (root, data) = plain("hook-one-package")?;
    write(&root, "package.json", "{\"name\": \"a\"}")?;
    write(&root, "index.ts", "let   a = 1;\n")?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "one"])?;
    name_the_base(&root)?;
    write(&root, "index.ts", "let   b = 1;\n")?;
    let reason = Session::new(Client::Claude, &root, &data).blocked()?;
    assert!(reason.contains("js-format"), "{reason}");
    write(&root, "package.json", "{")?;
    Session::new(Client::Codex, &root, &data).blocked()?;
    fs::remove_file(root.join("package.json"))?;
    let reason = Session::new(Client::Claude, &root, &data).blocked()?;
    assert!(reason.contains("no package was found"), "{reason}");
    Ok(())
}

#[test]
fn a_dart_app_that_loses_its_pubspec_blocks() -> Tested {
    let (root, data) = plain("hook-gone-dart")?;
    fs::remove_file(root.join("package.json"))?;
    write(&root, "pubspec.yaml", "name: app\n")?;
    write(&root, "lib/main.dart", "void main() {}\n")?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "app"])?;
    name_the_base(&root)?;
    fs::remove_file(root.join("pubspec.yaml"))?;
    for client in CLIENTS {
        let session = Session::new(client, &root, &data);
        let reason = session.blocked()?;
        assert!(
            reason.contains("the root is no Dart app any more"),
            "{reason}"
        );
        assert!(reason.contains("Next step: "), "{reason}");
    }
    Ok(())
}

#[test]
fn a_broken_workspace_still_blocks() -> Tested {
    let (_, url) = remote("hook-broken")?;
    let top = scratch("hook-broken-clone")?;
    git(&top, &["clone", "-q", &url, "clone"])?;
    let root = top.join("clone");
    let mut session = Session::new(Client::Codex, &root, &top.join("data"));
    for (name, content) in [
        ("unreadable", Some("{")),
        ("a list", Some("[]")),
        ("no match", Some("{\"workspaces\": [\"none/*\"]}")),
        ("empty", Some("{\"workspaces\": []}")),
        ("the file is gone", None),
    ] {
        match content {
            Some(content) => write(&root, "package.json", content)?,
            None => {
                write(&root, "a/index.js", "export const a = 1;\n")?;
                git(&root, &["add", "-A"])?;
                git(&root, &["commit", "-q", "-m", "source"])?;
                name_the_base(&root)?;
                fs::remove_file(root.join("package.json"))?;
            }
        }
        session.id = name.into();
        let reply = session.turn_end()?;
        assert!(
            reply["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("Next step: ")),
            "{name}: {reply}"
        );
    }
    git(&root, &["checkout", "-q", "--", "."])?;

    let (root, data) = plain("hook-broken-at-the-base")?;
    write(&root, "package.json", "{")?;
    git(&root, &["commit", "-q", "-a", "-m", "broken"])?;
    name_the_base(&root)?;
    write(&root, "note.txt", "a")?;
    Session::new(Client::Codex, &root, &data).blocked()?;

    let (root, data) = plain("hook-dart")?;
    fs::remove_file(root.join("package.json"))?;
    git(&root, &["commit", "-q", "-a", "-m", "empty"])?;
    name_the_base(&root)?;
    let session = Session::new(Client::Codex, &root, &data);
    assert_eq!(session.turn_end()?, Value::Null);
    write(&root, "pubspec.yaml", "name: app\n")?;
    write(&root, "lib/main.dart", "void main() {}\n")?;
    let reply = session.turn_end()?;
    assert_eq!(reply["systemMessage"], Value::Null, "{reply}");
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "app"])?;
    name_the_base(&root)?;
    fs::remove_file(root.join("pubspec.yaml"))?;
    session.blocked()?;
    Ok(())
}

#[test]
fn a_failed_turn_end_is_answered_in_each_session_without_a_start_of_a_tool() -> Tested {
    let repo = workspace("hook-stored")?;
    let root = &repo.root;
    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    let first = Session::new(Client::Claude, root, &repo.xdg);
    let reason = first.blocked()?;
    assert!(reason.contains("list.ts format"), "{reason}");
    let bun = repo.xdg.join("hard-eng/tools/bun");
    fs::rename(&bun, repo.xdg.join("bun-away"))?;
    assert!(first.told()?.contains("no file changed"));
    let mut next = Session::new(Client::Codex, root, &repo.xdg);
    assert_eq!(
        next.blocked()?,
        reason,
        "another session gets the same lines"
    );
    next.told()?;

    let needs_a_tool = |session: &Session, case: &str| -> Tested {
        let reason = session.blocked()?;
        assert!(
            reason.contains("hard-eng tools install"),
            "{case}: {reason}"
        );
        Ok(())
    };
    write(root, "node_modules/added/index.js", "1\n")?;
    next.id = "an installed package".into();
    needs_a_tool(&next, "an installed package")?;
    fs::remove_dir_all(root.join("node_modules/added"))?;
    next.id = "as before".into();
    assert_eq!(
        next.blocked()?,
        reason,
        "a check that did not run is not kept"
    );

    write(root, "note.txt", "a")?;
    next.id = "another tree".into();
    needs_a_tool(&next, "another tree")?;
    fs::remove_file(root.join("note.txt"))?;

    let head = git(root, &["rev-parse", "HEAD"])?;
    git(root, &["commit", "-q", "--allow-empty", "-m", "next"])?;
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    next.id = "another base".into();
    needs_a_tool(&next, "another base")?;
    git(root, &["update-ref", "refs/remotes/origin/main", &head])?;

    next.id = "a build server".into();
    next.env = vec![("CI", "true".into())];
    needs_a_tool(&next, "a build server")?;
    next.env.clear();

    let paths = std::env::var_os("PATH").unwrap_or_default();
    let more = std::env::split_paths(&paths).chain(["/added".into()]);
    next.id = "another PATH".into();
    next.env = vec![("PATH", std::env::join_paths(more)?.into())];
    needs_a_tool(&next, "another PATH")?;
    next.env.clear();
    next.id = "another HOME".into();
    next.env = vec![("HOME", repo.xdg.clone())];
    needs_a_tool(&next, "another HOME")?;
    next.env.clear();
    let temp = repo.xdg.join("temp");
    fs::create_dir_all(&temp)?;
    next.id = "another TMPDIR".into();
    next.env = vec![("TMPDIR", temp)];
    needs_a_tool(&next, "another TMPDIR")?;
    next.env.clear();
    next.id = "with each input as before".into();
    assert_eq!(next.blocked()?, reason);

    let kept = repo.xdg.join("hard-eng/turn-results");
    let file = ws::single_entry(&kept)?.ok_or("no stored result")?;
    let mut stored: Value = serde_json::from_slice(&fs::read(&file)?)?;
    stored["key"] = "of another program".into();
    fs::write(&file, stored.to_string())?;
    fs::remove_dir_all(repo.xdg.join("hard-eng/store"))?;
    next.id = "another program".into();
    needs_a_tool(&next, "another program")?;
    fs::write(&file, "{")?;
    next.id = "damaged".into();
    needs_a_tool(&next, "damaged")?;
    Ok(())
}

#[test]
fn a_failure_with_settings_that_no_key_covers_is_not_stored() -> Tested {
    let repo = workspace("hook-no-key")?;
    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    write(&repo.xdg, "outside.json", "{}\n")?;
    repo.edit("packages/shared/tsconfig.json", |text| {
        text.replace(
            "\"../../tsconfig.base.json\"",
            "[\"../../tsconfig.base.json\", \"../../../xdg/outside.json\"]",
        )
    })?;
    let session = Session::new(Client::Codex, &repo.root, &repo.xdg);
    let results = repo.xdg.join("hard-eng/turn-results");
    let settings = fs::read(repo.root.join("packages/shared/tsconfig.json"))?;
    git(
        &repo.root,
        &["checkout", "-q", "packages/shared/tsconfig.json"],
    )?;
    session.blocked()?;
    assert!(ws::single_entry(&results)?.is_some());
    fs::write(repo.root.join("packages/shared/tsconfig.json"), settings)?;
    assert!(session.blocked()?.contains("list.ts format"));
    assert!(
        ws::single_entry(&results)?.is_none(),
        "the older result goes"
    );
    fs::remove_dir(&results)?;
    assert!(!results.exists(), "{:?}", ws::single_entry(&results)?);
    Ok(())
}

/// A newer list only counts old faults, so it can wait for the next check.
#[test]
fn a_newer_fault_list_starts_no_scan_at_a_turn_end() -> Tested {
    let repo = workspace("hook-newer-list")?;
    let entry = "    \"lodash\": [\"lodash@4.17.20\", \"\", {}, \"sha512-lodash\"],\n";
    repo.edit("bun.lock", |text| {
        text.replacen(
            "  \"packages\": {\n",
            &format!("  \"packages\": {{\n{entry}"),
            1,
        )
    })?;
    git(&repo.root, &["commit", "-qam", "packages"])?;
    name_the_base(&repo.root)?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    repo.append(LIST, "\nexport const fine = 1;\n")?;
    let session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    let ran = || -> Result<Vec<String>, Box<dyn Error>> {
        let records = ws::single_entry(&repo.xdg.join("hard-eng/records"))?.ok_or("no records")?;
        let names = fs::read_dir(records)?.map(|file| Ok(file?.file_name().into_string()));
        names
            .map(|name: std::io::Result<_>| name?.map_err(|_| "a name".into()))
            .collect()
    };
    session.told()?;
    let jobs = ran()?;
    assert!(jobs.contains(&"secrets.json".to_owned()), "{jobs:?}");
    assert!(!jobs.contains(&"packages.json".to_owned()), "{jobs:?}");

    repo.edit("bun.lock", |text| {
        text.replacen("\"sha512-lodash\"", "\"sha512-other\"", 1)
    })?;
    let _ = session.turn_end()?;
    let said = session.turn_end()?.to_string();
    assert!(
        said.contains("packages"),
        "a changed lock is judged: {said}"
    );
    Ok(())
}

/// Writes the record of a test job beside those of the only judged tree.
fn record_of(records: &Path, job: &str, base: &str, result: &str) -> Tested {
    let tree = ws::single_entry(records)?.ok_or("no records")?;
    let mut record: Value =
        serde_json::from_slice(&fs::read(tree.join("switch-offs-added.json"))?)?;
    record["kind"]["job"] = job.into();
    record["subject"]["base"] = base.into();
    record["result"] = result.into();
    fs::write(tree.join(format!("{job}.json")), record.to_string())?;
    Ok(())
}

#[test]
fn a_passed_turn_end_tells_once_what_verify_could_not_judge_in_the_database_calls() -> Tested {
    let repo = workspace("hook-unproved-calls")?;
    repo.append(LIST, "\nexport const fine = 1;\n")?;
    let mut session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    session.told()?;
    let records = repo.xdg.join("hard-eng/records");
    let tree = ws::single_entry(&records)?.ok_or("no records")?;
    let line = "not judged by database-calls: src/orders.ts:4, src/orders.ts:10";
    write(&tree, "database-calls.txt", &format!("{line}\n"))?;
    session.id = "next".into();
    let told = session.told()?;
    assert!(told.contains(line), "{told}");
    assert_eq!(session.turn_end()?, Value::Null, "told once in a session");
    Ok(())
}

#[test]
fn a_passed_turn_end_is_answered_without_a_check_and_names_the_owed_tests_once() -> Tested {
    let repo = workspace("hook-stored-pass")?;
    repo.append(LIST, "\nexport const fine = 1;\n")?;
    let mut session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    let root = hard_eng::git::shown(&repo.root.canonicalize()?);
    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let command = format!("hard-eng verify --base {base} --root {root}");
    let owed = |jobs: &str| {
        format!("hard-eng check passes. Still owed: {jobs}. Next step: run `{command}`.")
    };
    let both = owed("js-test, changed-lines-covered, test-rules");
    assert_eq!(session.told()?, both);
    assert_eq!(session.turn_end()?, Value::Null, "told once in a session");
    let fine = fs::read(repo.root.join(LIST))?;
    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    session.blocked()?;
    fs::write(repo.root.join(LIST), fine)?;
    assert_eq!(session.turn_end()?, Value::Null, "nor after a repair");
    let records = repo.xdg.join("hard-eng/records");
    fs::remove_dir_all(&records)?;
    session.id = "next".into();
    assert_eq!(session.told()?, both);
    assert!(!records.exists(), "no check ran");
    write(&repo.root, "node_modules/added/index.js", "1\n")?;
    assert_eq!(session.turn_end()?, Value::Null);
    assert!(records.exists(), "a check ran");

    let record = |job: &str, base: &str, result: &str| record_of(&records, job, base, result);
    record("js-test", &base, "success")?;
    assert_eq!(session.told()?, owed("changed-lines-covered, test-rules"));
    for (at, result) in [(&*base, "failure"), (&*"0".repeat(40), "success")] {
        record("changed-lines-covered", at, result)?;
        session.id = format!("{result} at {at}");
        assert_eq!(session.told()?, owed("changed-lines-covered, test-rules"));
    }
    record("changed-lines-covered", &base, "success")?;
    assert_eq!(session.told()?, owed("test-rules"));
    record("test-rules", &base, "success")?;
    assert_eq!(session.turn_end()?, Value::Null, "nothing is owed");
    Ok(())
}

#[test]
fn a_secret_that_two_new_commits_add_and_remove_ends_a_stored_pass() -> Tested {
    let repo = workspace("hook-secret-between")?;
    write(&repo.root, "notes.txt", "a\n")?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "notes"])?;
    let session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    session.told()?;
    let secret = ["postgres://app:", "k3Yw9Qz7Lm2x@db.shop.example/app\n"].concat();
    for text in [&secret, "a\n"] {
        write(&repo.root, "notes.txt", text)?;
        git(&repo.root, &["commit", "-q", "-a", "-m", "edit"])?;
    }
    let told = session.blocked()?;
    assert!(
        told.contains("notes.txt:1 hard-eng.database-address in commit"),
        "{told}"
    );
    Ok(())
}

/// A Dart app, and the PATH with an SDK whose analyzer runs `script`.
fn dart(name: &str, script: &str) -> Result<(PathBuf, PathBuf, PathBuf), Box<dyn Error>> {
    let (root, data) = plain(name)?;
    fs::remove_file(root.join("package.json"))?;
    write(&root, ".gitignore", ".dart_tool/\n")?;
    write(&root, "pubspec.yaml", "name: app\n")?;
    write(&root, "lib/main.dart", "void main() {}\n")?;
    write(&root, "test/main.dart", "void main() {}\n")?;
    write(
        &root,
        ".dart_tool/package_config.json",
        r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/"}]}"#,
    )?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "app"])?;
    name_the_base(&root)?;
    write(&root, "test/main.dart", "void main() { }\n")?;
    write(&compiled_rules(&data), "rules.vscdb", "")?;
    let sdk = root.with_file_name("sdk");
    write(&sdk, "version", "3.14.1")?;
    dart_sdk::dart(&sdk.join("bin/dart"), script)?;
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::iter::once(sdk.join("bin")).chain(std::env::split_paths(&path));
    let path = std::env::join_paths(path)?.into();
    Ok((root, data, path))
}

#[test]
fn a_failed_analyzer_is_not_started_again_for_the_same_files() -> Tested {
    let mark = scratch("hook-dart-mark")?.join("ran");
    let finding = json!({ "version": 1, "diagnostics": [{
        "code": "unused", "severity": "WARNING", "type": "STATIC_WARNING",
        "location": { "file": "lib/main.dart", "range": {
            "start": { "offset": 0, "line": 1, "column": 1 },
            "end": { "offset": 1, "line": 1, "column": 2 },
        }},
        "problemMessage": "unused",
    }]});
    let script = format!(
        "#!/bin/sh\necho ran >> {}\necho '{finding}'\nexit 2\n",
        hard_eng::git::shell_word(&mark)
    );
    let (root, data, path) = dart("hook-dart-stored", &script)?;
    let runs = || fs::read_to_string(&mark).map(|text| text.lines().count());
    let mut session = Session::new(Client::Codex, &root, &data);
    session.env = vec![("PATH", path)];
    let reason = session.blocked()?;
    assert!(reason.contains("lib/main.dart:1 unused"), "{reason}");
    assert_eq!(runs()?, 1);
    session.told()?;
    session.id = "next".into();
    assert_eq!(session.blocked()?, reason);
    assert_eq!(runs()?, 1);
    write(&root.with_file_name("sdk"), "version", "3.14.2")?;
    session.told()?;
    assert_eq!(runs()?, 2, "another SDK");
    write(&root, ".dart_tool/added", "a")?;
    session.told()?;
    assert_eq!(runs()?, 3, "another ignored file");
    write(&root, "lib/main.dart", "import '../../outside.dart';\n")?;
    write(&root, "../outside.dart", "int a = 1;\n")?;
    session.blocked()?;
    session.told()?;
    assert_eq!(runs()?, 5, "a file that no key covers");
    Ok(())
}

fn is_running(pid: &str) -> Result<bool, Box<dyn Error>> {
    let out = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()?;
    let state = text(&out.stdout);
    Ok(!state.trim().is_empty() && !state.trim().starts_with('Z'))
}

/// `limit`: the seconds that this turn end waits.
fn stops_in_time(session: &Session, pids: &Path, limit: u64) -> Result<String, Box<dyn Error>> {
    let started = std::time::Instant::now();
    let told = session.blocked()?;
    let took = started.elapsed();
    assert!(took >= Duration::from_secs(limit), "{took:?}");
    assert!(took < Duration::from_secs(limit + 30), "{took:?}");
    let start = format!(
        "hard-eng check did not finish in {limit} seconds, so nothing is known about this turn end. This is not a pass. "
    );
    assert!(told.starts_with(&start), "{told}");
    let named = fs::read_to_string(pids)?;
    assert!(named.lines().count() >= 2, "{named}");
    for pid in named.lines() {
        assert!(!is_running(pid)?, "{pid} still runs");
    }
    assert_eq!(session.kept(), 1, "the held turn end");
    Ok(told)
}

#[test]
fn a_check_that_takes_too_long_is_stopped_with_its_programs_and_is_no_pass() -> Tested {
    let pids = scratch("hook-slow-pids")?.join("pids");
    let word = hard_eng::git::shell_word(&pids);
    let slow = format!(
        "#!/bin/sh\n(sleep 60 & echo $! >> {word})\nsleep 60 &\necho $! >> {word}\necho $$ >> {word}\nwait\n"
    );
    let (root, data, path) = dart("hook-slow", &slow)?;
    let mut session = Session::new(Client::Claude, &root, &data);
    session.env = vec![("PATH", path)];
    let told = stops_in_time(&session, &pids, 20)?;
    let base = git(&root, &["rev-parse", "HEAD"])?;
    let root = hard_eng::git::shell_word(&root.canonicalize()?);
    let command = format!("run `hard-eng check --base {base} --root {root}`");
    assert!(told.contains(&command), "{told}");
    Ok(())
}

/// A PATH whose Git, from the moment the named report of a job is written, does `then` for each new tree.
fn git_after(
    data: &Path,
    records: &Path,
    report: &str,
    then: &str,
) -> Result<PathBuf, Box<dyn Error>> {
    let records = hard_eng::git::shell_word(records);
    let path = std::env::var("PATH")?;
    let bin = data.join("git-after");
    stub(
        &bin,
        "git",
        &format!(
            "#!/bin/sh\nPATH='{path}'\ncase \" $* \" in *' write-tree '*) ls {records}/*/{report} >/dev/null 2>&1 && {then} ;; esac\nexec git \"$@\"\n"
        ),
    )?;
    Ok(bin)
}

#[test]
fn an_sdk_that_changes_after_the_analyzer_of_a_first_run_gets_none_of_its_answer() -> Tested {
    let mark = scratch("hook-dart-later-mark")?.join("ran");
    let script = format!(
        "#!/bin/sh\necho ran >> {}\necho '{{\"version\":1,\"diagnostics\":[]}}'\n",
        hard_eng::git::shell_word(&mark)
    );
    let (root, data, path) = dart("hook-dart-later", &script)?;
    let version = root.with_file_name("sdk").join("version");
    let change = format!("echo 3.14.2 > {}", hard_eng::git::shell_word(&version));
    let records = data.join("hard-eng/records");
    let later = git_after(&data, &records, "secrets.evidence.json", &change)?;
    let both = std::env::split_paths(&path).collect::<Vec<_>>();
    let both = std::env::join_paths(std::env::split_paths(&later).take(1).chain(both))?;
    let mut session = Session::new(Client::Codex, &root, &data);
    session.env = vec![("PATH", both.into())];
    session.turn_end()?;
    assert_eq!(fs::read_to_string(&version)?.trim(), "3.14.2");
    session.id = "next".into();
    session.turn_end()?;
    assert_eq!(fs::read_to_string(&mark)?.lines().count(), 2);
    Ok(())
}

/// The analyzer of a big app needs about ten seconds, and a turn end with no answer helps nobody.
#[test]
fn a_dart_change_gets_its_answer_after_the_time_that_other_changes_have() -> Tested {
    let finding = json!({ "version": 1, "diagnostics": [{
        "code": "unused", "severity": "WARNING", "type": "STATIC_WARNING",
        "location": { "file": "lib/main.dart", "range": {
            "start": { "offset": 0, "line": 1, "column": 1 },
            "end": { "offset": 1, "line": 1, "column": 2 },
        }},
        "problemMessage": "unused",
    }]});
    let script = format!("#!/bin/sh\nsleep 11\necho '{finding}'\nexit 2\n");
    let (root, data, path) = dart("hook-dart-long", &script)?;
    let mut session = Session::new(Client::Claude, &root, &data);
    session.env = vec![("PATH", path)];
    let reason = session.blocked()?;
    assert!(reason.contains("lib/main.dart:1 unused"), "{reason}");
    Ok(())
}

const FAULTS: &str = "\nexport const   dirty = 1;\ndebugger;\n";

#[test]
fn a_turn_end_that_is_out_of_time_still_gives_the_findings_it_has() -> Tested {
    let repo = workspace("hook-partial")?;
    repo.append(LIST, FAULTS)?;
    let mut session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    let records = repo.xdg.join("hard-eng/records");
    let bin = git_after(
        &repo.xdg,
        &records,
        "js-lint.evidence.json",
        "exec sleep 60",
    )?;
    session.env = vec![("PATH", bin)];
    let told = session.blocked()?;
    assert!(
        told.starts_with("hard-eng check did not finish in 10 seconds. This is not a pass."),
        "{told}"
    );
    let has = |end: &str| {
        told.lines()
            .any(|line| line.contains("list.ts") && line.ends_with(end))
    };
    assert!(has("(js-format)") && has("(js-lint)"), "{told}");
    assert!(
        told.contains("Next step: run `hard-eng check --base "),
        "{told}"
    );
    assert_eq!(
        hears(&session, "all fine?")?,
        None,
        "the held turn end was heard"
    );
    Ok(())
}

#[test]
fn a_turn_end_out_of_time_holds_once_and_the_same_files_out_of_time_again_only_tell() -> Tested {
    let repo = workspace("hook-partial-again")?;
    repo.append(LIST, FAULTS)?;
    let mut session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    let records = repo.xdg.join("hard-eng/records");
    let bin = git_after(
        &repo.xdg,
        &records,
        "js-lint.evidence.json",
        "exec sleep 60",
    )?;
    session.env = vec![("PATH", bin)];
    let first = session.blocked()?;
    assert!(first.contains("did not finish in 10 seconds"), "{first}");
    let again = session.told()?;
    assert!(again.contains("did not finish in 10 seconds"), "{again}");
    Ok(())
}

#[test]
fn a_hold_for_running_out_of_time_does_not_hold_a_failure_again_that_was_held_before() -> Tested {
    let repo = workspace("hook-held-then-slow")?;
    repo.append(LIST, FAULTS)?;
    let mut session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    let first = session.blocked()?;
    assert!(!first.contains("did not finish"), "{first}");
    let records = repo.xdg.join("hard-eng/records");
    let bin = git_after(
        &repo.xdg,
        &records,
        "js-lint.evidence.json",
        "exec sleep 60",
    )?;
    session.env = vec![("PATH", bin)];
    let slow = session.blocked()?;
    assert!(slow.contains("did not finish in 10 seconds"), "{slow}");
    session.env = Vec::new();
    let again = session.told()?;
    assert!(!again.contains("did not finish"), "{again}");
    Ok(())
}

#[test]
fn a_check_that_cannot_go_on_still_prints_the_findings_it_has() -> Tested {
    let repo = workspace("hook-partial-check")?;
    repo.append(LIST, FAULTS)?;
    let bin = git_after(&repo.xdg, &repo.records, "js-format.txt", "exit 1")?;
    let path = hard_eng::git::path_text(&bin)?.to_owned();
    let out = repo.run_with_env("check", &[("PATH", &path)])?;
    assert_eq!(out.status.code(), Some(1));
    let said = text(&out.stderr);
    assert!(said.contains("hard-eng: git write-tree failed"), "{said}");
    let found = said
        .lines()
        .any(|line| line.contains("list.ts format") && line.ends_with("(js-format)"));
    assert!(found && said.contains("1 failed: js-format"), "{said}");
    Ok(())
}

const OUT_OF_TIME: &str =
    "hard-eng check did not finish in 20 seconds, so nothing is known about this turn end.";
const NOT_AGAIN: &str = "hard-eng check did not finish in time at an earlier turn end with these files, so it was not started again. This is not a pass.";

/// A Dart app whose analyzer notes each start and does not end until the flag file exists.
fn slow_app(name: &str) -> Result<(PathBuf, Session, PathBuf, PathBuf), Box<dyn Error>> {
    let top = scratch(&format!("{name}-marks"))?;
    let (ran, flag) = (top.join("ran"), top.join("flag"));
    let word = hard_eng::git::shell_word;
    let slow = format!(
        "#!/bin/sh\necho ran >> {}\ntest -e {} && {{ echo '{{\"version\":1,\"diagnostics\":[]}}'; exit 0; }}\nexec sleep 60\n",
        word(&ran),
        word(&flag)
    );
    let (root, data, path) = dart(name, &slow)?;
    let mut session = Session::new(Client::Claude, &root, &data);
    session.env = vec![("PATH", path)];
    Ok((root, session, ran, flag))
}

/// No turn end starts the search for dead Dart code.
const ONLY_OWED: &str = "hard-eng check passes. Still owed: dart-dead-code. ";

fn starts(ran: &Path) -> usize {
    fs::read_to_string(ran).map_or(0, |text| text.lines().count())
}

#[test]
fn a_check_that_was_out_of_time_is_started_again_only_for_changed_files() -> Tested {
    let (root, mut session, ran, flag) = slow_app("hook-again")?;
    let told = session.blocked()?;
    assert!(told.starts_with(OUT_OF_TIME), "{told}");
    assert_eq!(starts(&ran), 1);
    assert_eq!(
        hears(&session, "done?")?,
        None,
        "the held turn end was heard"
    );
    assert!(session.told()?.starts_with(NOT_AGAIN));
    assert!(
        hears(&session, "ok")?.is_some(),
        "a told stop is named once"
    );
    for (id, is_held) in [
        (session.id.clone(), false),
        ("another session".into(), true),
    ] {
        session.id = id;
        let told = if is_held {
            session.blocked()?
        } else {
            session.told()?
        };
        assert!(told.starts_with(NOT_AGAIN), "{told}");
        assert!(told.contains("run `hard-eng check --base "), "{told}");
    }
    assert_eq!(starts(&ran), 1, "no tool started again");

    fs::write(&flag, "")?;
    assert!(session.told()?.starts_with(NOT_AGAIN));
    let file = root.join("test/main.dart");
    let old = fs::read(&file)?;
    write(&root, "test/main.dart", "void main() {  }\n")?;
    assert!(session.told()?.starts_with(ONLY_OWED));
    assert_eq!(starts(&ran), 2, "a changed file starts it");
    fs::write(&file, old)?;
    assert!(
        session.blocked()?.starts_with(NOT_AGAIN),
        "held again after a pass"
    );
    let base = git(&root, &["rev-parse", "HEAD"])?;
    let path = session.env.first().ok_or("no PATH")?.1.clone();
    let checked = program()?
        .args(["check", "--base", &base, "--root"])
        .arg(&root)
        .env("XDG_DATA_HOME", &session.data)
        .env("PATH", path)
        .output()?;
    assert_eq!(checked.status.code(), Some(0), "{}", text(&checked.stderr));
    assert_eq!(
        session.turn_end()?,
        Value::Null,
        "a finished run by hand lets it go on"
    );
    Ok(())
}

/// A turn end that only waited for memory of another check judged nothing, so the next one tries.
#[test]
fn a_check_that_only_waited_for_memory_is_tried_again() -> Tested {
    let (_, session, ran, flag) = slow_app("hook-again-waits")?;
    fs::write(&flag, "")?;
    let bookings = session.data.join("hard-eng/bookings");
    let held = json!({ "costs": {}, "leases": { "other": {
        "owner": { "pid": 1, "start": 0 }, "project": "p", "job": "j",
        "cost": { "shared": 0, "worker": 0 }, "workers": 1,
        "booked": 1_u64 << 62, "groups": [], "finished": true,
    }}});
    write(&bookings, "table.json", &held.to_string())?;
    let guard = fs::File::create(bookings.join(hard_eng::tools::sha256_hex(b"other")))?;
    guard.lock_shared()?;
    let told = session.blocked()?;
    let waited = "hard-eng check did not finish in 20 seconds, and a job of it had to wait for memory, so nothing is known about this turn end.";
    assert!(told.starts_with(waited), "{told}");
    assert_eq!(starts(&ran), 0);
    drop(guard);
    assert!(session.told()?.starts_with(ONLY_OWED));
    assert_eq!(starts(&ran), 1);
    Ok(())
}

#[test]
fn a_git_that_hangs_is_stopped_too() -> Tested {
    let (root, data) = plain("hook-slow-git")?;
    let pids = root.with_file_name("pids");
    let word = hard_eng::git::shell_word(&pids);
    let path = std::env::var("PATH")?;
    let bin = root.with_file_name("bin");
    stub(
        &bin,
        "git",
        &format!(
            "#!/bin/sh\nPATH='{path}'\ncase \" $* \" in *' merge-base '*) sleep 60 & echo $! >> {word}; echo $$ >> {word}; wait ;; esac\nexec git \"$@\"\n"
        ),
    )?;
    let mut session = Session::new(Client::Codex, &root, &data);
    session.env = vec![("PATH", bin)];
    let told = stops_in_time(&session, &pids, 10)?;
    assert!(
        told.contains("run `hard-eng check --base <commit> --root "),
        "{told}"
    );
    Ok(())
}

#[test]
fn a_session_that_changed_no_file_is_not_blocked_by_older_changes() -> Tested {
    let (root, data) = plain("hook-start")?;
    write(&root, "note.txt", "of an older session")?;
    for client in CLIENTS {
        let mut session = Session::new(client, &root, &data);
        session.start("startup")?;
        assert!(session.told()?.starts_with("Hard Eng saw no change in "));
        write(&root, "more.txt", "a")?;
        session.start("compact")?;
        session.start("resume")?;
        session.start("fork")?;
        assert!(session.blocked()?.contains("no package was found"));
        fs::remove_file(root.join("more.txt"))?;
        assert_eq!(session.turn_end()?, Value::Null);
        write(&root, "more.txt", "a")?;
        session.blocked()?;
        session.start("clear")?;
        assert_eq!(session.turn_end()?, Value::Null);
        fs::remove_file(root.join("more.txt"))?;

        session.id = format!("{client:?} without a start");
        session.start("compact")?;
        session.blocked()?;
    }
    Ok(())
}

#[test]
fn a_session_whose_checkout_has_no_change_is_told_once_that_nothing_was_checked() -> Tested {
    let (root, data) = plain("hook-unchanged")?;
    let other = worktree(&root, "other")?;
    let mut session = Session::new(Client::Claude, &root, &data);
    session.start("startup")?;
    write(&other, "more.ts", "export const   a = 1;\n")?;
    let folder = hard_eng::git::shown(&root.canonicalize()?);
    assert_eq!(
        session.told()?,
        format!(
            "Hard Eng saw no change in {folder} since the start of this session, so it checked nothing. Next step: for work in another folder or clone, run `hard-eng check --base <commit> --root <that folder>`."
        )
    );
    assert_eq!(session.turn_end()?, Value::Null, "told once in a session");

    session.id = "with a change".into();
    session.start("startup")?;
    write(&root, "more.txt", "a")?;
    let reason = session.blocked()?;
    assert!(!reason.contains("saw no change"), "{reason}");
    Ok(())
}

const MONEY: &str = "packages/shared/src/money.ts";

/// A project with a real remote, whose base branch is `main`, and a clone of another person.
fn with_remote(name: &str) -> Result<(Repo, PathBuf), Box<dyn Error>> {
    let repo = workspace(name)?;
    let remote = repo.xdg.join("remote.git");
    let theirs = repo.xdg.join("theirs");
    let at = |path: &Path| hard_eng::git::path_text(path).map(str::to_owned);
    let (remote, theirs_at) = (at(&remote)?, at(&theirs)?);
    git(&repo.root, &["init", "-q", "--bare", "-b", "main", &remote])?;
    git(&repo.root, &["branch", "-M", "main"])?;
    git(&repo.root, &["remote", "add", "origin", &remote])?;
    git(&repo.root, &["push", "-q", "origin", "main"])?;
    git(&repo.root, &["remote", "set-head", "origin", "main"])?;
    git(&repo.root, &["clone", "-q", &remote, &theirs_at])?;
    Ok((repo, theirs))
}

/// The other person pushes a file that fails the check.
fn push_theirs(theirs: &Path, name: &str) -> Tested {
    let file = format!("packages/shared/src/{name}.ts");
    write(theirs, &file, "export const   theirs = 1;\n")?;
    git(theirs, &["add", &file])?;
    git(theirs, &["commit", "-q", "-m", "theirs"])?;
    git(theirs, &["push", "-q", "origin", "main"])?;
    Ok(())
}

#[test]
fn a_fault_that_the_session_pushed_to_the_base_branch_still_blocks() -> Tested {
    let (repo, theirs) = with_remote("hook-pushed")?;
    let root = &repo.root;
    push_theirs(&theirs, "theirs")?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    git(root, &["pull", "-q", "--ff-only", "origin", "main"])?;
    repo.append(MONEY, "\nexport const   mine = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "mine"])?;
    git(root, &["push", "-q", "origin", "HEAD:main"])?;
    // The start keeps its time, also after a turn end.
    std::thread::sleep(Duration::from_millis(1_100));
    let reason = session.blocked()?;
    assert!(reason.contains(MONEY), "{reason}");
    assert!(!reason.contains("theirs.ts"), "{reason}");

    repo.edit(MONEY, |text| text.replace("const   mine", "const mine"))?;
    git(root, &["commit", "-q", "-a", "-m", "repaired"])?;
    git(root, &["push", "-q", "origin", "main"])?;
    let reply = session.turn_end()?;
    assert_eq!(reply["decision"], Value::Null, "{reply}");

    let mut later = Session::new(Client::Claude, root, &repo.xdg);
    later.id = "later".into();
    std::thread::sleep(Duration::from_millis(1_100));
    later.start("startup")?;
    git(&theirs, &["pull", "-q", "--ff-only", "origin", "main"])?;
    push_theirs(&theirs, "more")?;
    git(root, &["pull", "-q", "--ff-only", "origin", "main"])?;
    assert_eq!(later.turn_end()?, Value::Null, "work of others only");
    Ok(())
}

/// The branch of a colleague with a commit that fails the check, on the remote only.
fn branch_of_theirs(theirs: &Path) -> Tested {
    git(theirs, &["switch", "-q", "-c", "feat"])?;
    write(
        theirs,
        "packages/shared/src/theirs.ts",
        "export const   theirs = 1;\n",
    )?;
    git(theirs, &["add", "-A"])?;
    git(theirs, &["commit", "-q", "-m", "theirs"])?;
    git(theirs, &["push", "-q", "origin", "feat"])?;
    Ok(())
}

#[test]
fn a_session_that_goes_to_a_branch_of_another_person_is_blocked_only_for_its_own_work() -> Tested {
    let (repo, theirs) = with_remote("hook-their-branch")?;
    let root = &repo.root;
    branch_of_theirs(&theirs)?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    git(root, &["fetch", "-q"])?;
    git(root, &["switch", "-q", "feat"])?;
    let told = session.told()?;
    assert!(
        told.contains("not the commits of the branch that came from the remote"),
        "{told}"
    );

    let blocks_own = |case: &str| -> Tested {
        let reason = session.blocked()?;
        assert!(reason.contains("money.ts format"), "{case}: {reason}");
        assert!(!reason.contains("theirs.ts"), "{case}: {reason}");
        Ok(())
    };
    repo.append(MONEY, "\nexport const   mine = 1;\n")?;
    blocks_own("in the working files")?;
    git(root, &["commit", "-q", "-a", "-m", "mine"])?;
    repo.append(LIST, "\nexport const more = 1;\n")?;
    blocks_own("committed")?;
    git(root, &["push", "-q", "origin", "feat"])?;
    repo.append(LIST, "\nexport const again = 1;\n")?;
    blocks_own("pushed")?;

    // The colleague goes on after the fault of the session.
    git(&theirs, &["pull", "-q", "--ff-only", "origin", "feat"])?;
    write(
        &theirs,
        "packages/shared/src/later.ts",
        "export const later = 1;\n",
    )?;
    git(&theirs, &["add", "-A"])?;
    git(&theirs, &["commit", "-q", "-m", "later"])?;
    git(&theirs, &["push", "-q", "origin", "feat"])?;
    git(root, &["pull", "-q", "--ff-only", "origin", "feat"])?;
    blocks_own("under a later commit of the colleague")
}

/// The colleague commits a file with a fault on the branch and pushes it.
fn more_of_theirs(theirs: &Path, name: &str) -> Tested {
    let file = format!("packages/shared/src/{name}.ts");
    write(theirs, &file, "export const   theirs = 1;\n")?;
    git(theirs, &["add", "-A"])?;
    git(theirs, &["commit", "-q", "-m", name])?;
    git(theirs, &["push", "-q", "origin", "feat"])?;
    Ok(())
}

#[test]
fn a_pull_with_rebase_brings_no_work_of_the_session() -> Tested {
    let (repo, theirs) = with_remote("hook-pull-rebase")?;
    let root = &repo.root;
    branch_of_theirs(&theirs)?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    git(root, &["fetch", "-q"])?;
    git(root, &["switch", "-q", "feat"])?;
    repo.append(MONEY, "\nexport const own = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "own"])?;
    more_of_theirs(&theirs, "later")?;
    git(root, &["pull", "-q", "--rebase"])?;
    let reply = session.turn_end()?;
    assert_eq!(reply["decision"], Value::Null, "{reply}");

    repo.append(MONEY, "\nexport const   mine = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "mine"])?;
    more_of_theirs(&theirs, "latest")?;
    git(root, &["pull", "-q", "--rebase"])?;
    let reason = session.blocked()?;
    assert!(reason.contains("money.ts format"), "{reason}");
    assert!(!reason.contains("late"), "{reason}");
    Ok(())
}

#[test]
fn own_work_that_the_host_merged_into_another_branch_still_blocks() -> Tested {
    let (repo, theirs) = with_remote("hook-host-merge")?;
    let root = &repo.root;
    branch_of_theirs(&theirs)?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    git(root, &["switch", "-q", "-c", "mine"])?;
    repo.append(MONEY, "\nexport const   mine = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "mine"])?;
    git(root, &["push", "-q", "origin", "mine"])?;
    git(&theirs, &["fetch", "-q"])?;
    git(&theirs, &["merge", "-q", "-m", "merge", "origin/mine"])?;
    git(&theirs, &["push", "-q", "origin", "feat"])?;
    git(root, &["fetch", "-q"])?;
    git(root, &["switch", "-q", "feat"])?;
    let reason = session.blocked()?;
    assert!(reason.contains("money.ts format"), "{reason}");
    assert!(!reason.contains("theirs.ts"), "{reason}");
    Ok(())
}

#[test]
fn commits_are_judged_when_nothing_says_whose_they_are() -> Tested {
    for case in ["resumed", "no reflogs", "emptied"] {
        let name = format!("hook-unknown-{}", case.replace(' ', "-"));
        let (repo, theirs) = with_remote(&name)?;
        let root = &repo.root;
        branch_of_theirs(&theirs)?;
        let session = Session::new(Client::Claude, root, &repo.xdg);
        session.start(if case == "resumed" {
            "resume"
        } else {
            "startup"
        })?;
        if case == "no reflogs" {
            git(root, &["config", "core.logAllRefUpdates", "false"])?;
        }
        git(root, &["fetch", "-q"])?;
        git(root, &["switch", "-q", "feat"])?;
        if case == "emptied" {
            git(root, &["reflog", "expire", "--expire=now", "--all"])?;
        }
        let reason = session.blocked()?;
        assert!(reason.contains("theirs.ts format"), "{case}: {reason}");
    }
    Ok(())
}

#[test]
fn work_of_the_session_that_a_remote_branch_holds_still_blocks() -> Tested {
    let (repo, theirs) = with_remote("hook-own-on-remote")?;
    let root = &repo.root;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    let is_blocked = |case: &str| -> Tested {
        let reason = session.blocked()?;
        assert!(reason.contains("money.ts format"), "{case}: {reason}");
        Ok(())
    };
    git(root, &["switch", "-q", "-c", "mine"])?;
    repo.append(MONEY, "\nexport const   mine = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "mine"])?;
    git(root, &["push", "-q", "-u", "origin", "mine"])?;
    is_blocked("a branch that the session made")?;

    // Another branch of the remote holds the commit too, and this clone fetched it from there.
    git(&theirs, &["fetch", "-q"])?;
    git(
        &theirs,
        &["push", "-q", "origin", "origin/mine:refs/heads/copy"],
    )?;
    git(root, &["fetch", "-q"])?;
    repo.append(LIST, "\nexport const next = 1;\n")?;
    is_blocked("fetched under another name")?;

    // A commit of a helper in a worktree: only the push says whose it is.
    let helper = repo.xdg.join("helper");
    let at = hard_eng::git::path_text(&helper)?;
    git(root, &["stash", "-q"])?;
    git(root, &["worktree", "add", "-q", "-b", "help", at, "main"])?;
    write(
        &helper,
        "packages/shared/src/help.ts",
        "export const   help = 1;\n",
    )?;
    git(&helper, &["add", "-A"])?;
    git(&helper, &["commit", "-q", "-m", "help"])?;
    git(&helper, &["push", "-q", "origin", "help"])?;
    // A second remote has it too, and no push went there.
    let remote = repo.xdg.join("remote.git");
    let remote = hard_eng::git::path_text(&remote)?;
    git(root, &["remote", "add", "second", remote])?;
    git(root, &["fetch", "-q", "second"])?;
    git(root, &["worktree", "remove", "--force", at])?;
    git(root, &["switch", "-q", "help"])?;
    let reason = session.blocked()?;
    assert!(reason.contains("help.ts format"), "{reason}");
    Ok(())
}

#[test]
fn a_push_of_commits_from_before_the_session_blames_only_those_of_the_session() -> Tested {
    let (repo, _) = with_remote("hook-pushed-older")?;
    let root = &repo.root;
    repo.append(LIST, "\nexport const   older = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "older"])?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    repo.append(MONEY, "\nexport const   mine = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "mine"])?;
    git(root, &["push", "-q", "origin", "HEAD:main"])?;
    let reason = session.blocked()?;
    assert!(reason.contains(MONEY), "{reason}");
    assert!(!reason.contains(LIST), "{reason}");
    Ok(())
}

#[test]
fn a_session_that_goes_on_with_no_stored_start_still_judges_what_it_pushes() -> Tested {
    let (repo, _) = with_remote("hook-pushed-resumed")?;
    let root = &repo.root;
    repo.append(LIST, "\nexport const   older = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "older"])?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("resume")?;
    // Its commits from before can be its own, so the same files are judged too.
    assert!(session.blocked()?.contains(LIST));
    repo.append(MONEY, "\nexport const   mine = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "mine"])?;
    session.start("compact")?;
    git(root, &["push", "-q", "origin", "HEAD:main"])?;
    let reason = session.blocked()?;
    assert!(reason.contains(MONEY) && reason.contains(LIST), "{reason}");
    Ok(())
}

#[test]
fn a_fault_in_the_first_push_of_a_new_base_branch_blocks() -> Tested {
    let (repo, _) = with_remote("hook-first-push")?;
    let root = &repo.root;
    git(root, &["push", "-q", "origin", "main:other"])?;
    git(root, &["switch", "-q", "-c", "fresh"])?;
    write(
        root,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"fresh\"}\n",
    )?;
    git(root, &["add", "hard-eng.json"])?;
    git(root, &["commit", "-q", "-m", "settings"])?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    repo.append(MONEY, "\nexport const   mine = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "mine"])?;
    git(root, &["push", "-q", "origin", "fresh"])?;
    let reason = session.blocked()?;
    assert!(reason.contains(MONEY), "{reason}");
    Ok(())
}

#[test]
fn a_base_branch_that_the_default_branch_does_not_name_is_told_once() -> Tested {
    let (repo, _) = with_remote("hook-other-base")?;
    let root = &repo.root;
    let named = |branch: &str| {
        let text = format!("{{\"schema_version\": 1, \"base_branch\": \"{branch}\"}}\n");
        write(root, "hard-eng.json", &text)
    };
    git(root, &["switch", "-q", "-c", "mine"])?;
    named("mine")?;
    git(root, &["add", "hard-eng.json"])?;
    git(root, &["commit", "-q", "-m", "another base"])?;
    git(root, &["push", "-q", "origin", "mine"])?;
    std::thread::sleep(Duration::from_millis(1_100));
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    repo.append(MONEY, "\nexport const own = 1;\n")?;
    let line = "`base_branch` in hard-eng.json is `mine`, and at `origin/main` it is `main`. This turn end judged only what differs from `mine`. Next step: `hard-eng check --base origin/main` judges the rest too.";
    let told = session.told()?;
    assert!(told.lines().any(|one| one == line), "{told}");
    repo.append(MONEY, "\nexport const more = 1;\n")?;
    let reply = session.turn_end()?.to_string();
    assert!(!reply.contains("is `mine`"), "told once: {reply}");

    named("main")?;
    let mut other = Session::new(Client::Claude, root, &repo.xdg);
    other.id = "the same base".into();
    let reply = other.turn_end()?.to_string();
    assert!(!reply.contains("`base_branch` in"), "{reply}");
    Ok(())
}

#[test]
fn a_command_of_each_shell_tool_of_claude_code_is_judged() -> Tested {
    let (root, data) = plain("hook-shell-tools")?;
    let session = Session::new(Client::Claude, &root, &data);
    let call = |tool: &str, input: Value| {
        session.reply(&json!({
            "session_id": session.id,
            "cwd": session.cwd,
            "hook_event_name": "PreToolUse",
            "tool_name": tool,
            "tool_input": input,
        }))
    };
    for tool in ["Bash", "Monitor", "PowerShell"] {
        let refused = call(tool, json!({ "command": "git push --no-verify" }))?;
        let decision = &refused["hookSpecificOutput"]["permissionDecision"];
        assert_eq!(decision, "deny", "{tool}: {refused}");
        let plain = call(tool, json!({ "command": "git status" }))?;
        assert_eq!(plain, Value::Null, "{tool}");
    }
    let wait = json!({ "command": "tail -f x.log | grep -m1 ready; sleep 45" });
    assert_eq!(call("Monitor", wait)?, Value::Null, "it holds no turn");
    let socket = json!({ "ws": { "url": "wss://example.com" } });
    assert_eq!(call("Monitor", socket)?, Value::Null);
    Ok(())
}

#[test]
fn a_session_is_not_blocked_for_commits_that_stood_before_it() -> Tested {
    let repo = workspace("hook-helper")?;
    let root = &repo.root;
    let base = git(root, &["rev-parse", "HEAD"])?;
    git(root, &["switch", "-q", "-c", "parent"])?;
    repo.append(LIST, "\nexport const   theirs = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "of the parent"])?;
    git(root, &["switch", "-q", "-c", "helper"])?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    repo.append(MONEY, "\nexport const own = 1;\n")?;

    let note = format!(
        "Hard Eng judged only what changed since the start of this session, not the commits that the branch held then. Next step: `hard-eng check --base {base}` judges the whole branch."
    );
    let told = session.told()?;
    assert!(told.contains(&note), "{told}");
    repo.append(MONEY, "\nexport const more = 1;\n")?;
    let reply = session.turn_end()?;
    assert!(
        !reply.to_string().contains("judged only"),
        "told once: {reply}"
    );
    assert_eq!(reply["decision"], Value::Null, "{reply}");

    repo.append(MONEY, "\nexport const   mine = 1;\n")?;
    let blocks_own = |case: &str| -> Tested {
        let reason = session.blocked()?;
        assert!(reason.contains("money.ts format"), "{case}: {reason}");
        assert!(!reason.contains("list.ts"), "{case}: {reason}");
        Ok(())
    };
    blocks_own("in the working files")?;
    git(root, &["commit", "-q", "-a", "-m", "own"])?;
    repo.append(MONEY, "\nexport const after = 1;\n")?;
    blocks_own("committed by the session")?;

    let other = Session::new(Client::Codex, root, &repo.xdg);
    let reason = other.blocked()?;
    assert!(reason.contains("list.ts format"), "with no start: {reason}");

    let mut next = Session::new(Client::Claude, root, &repo.xdg);
    next.id = "before a rewrite".into();
    next.start("startup")?;
    repo.append(MONEY, "\nexport const last = 1;\n")?;
    git(root, &["commit", "-q", "--amend", "-a", "-m", "rewritten"])?;
    let reason = next.blocked()?;
    assert!(
        reason.contains("list.ts format"),
        "after a rewrite: {reason}"
    );
    Ok(())
}

#[test]
fn tests_that_passed_for_the_whole_branch_are_not_owed_by_a_session_that_goes_on_with_it() -> Tested
{
    let repo = workspace("hook-whole-branch")?;
    let root = &repo.root;
    let base = git(root, &["rev-parse", "HEAD"])?;
    git(root, &["switch", "-q", "-c", "task"])?;
    repo.append(LIST, "\nexport const before = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "before the session"])?;
    let began = git(root, &["rev-parse", "HEAD"])?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    repo.append(MONEY, "\nexport const own = 1;\n")?;
    let command = format!("hard-eng verify --base {base} --root ");
    let told = session.told()?;
    assert!(
        told.contains("Still owed: js-test, changed-lines-covered, test-rules."),
        "{told}"
    );
    assert!(told.contains(&command), "one run serves the push: {told}");

    let records = repo.xdg.join("hard-eng/records");
    record_of(&records, "js-test", &base, "success")?;
    record_of(
        &records,
        "changed-lines-covered",
        &"0".repeat(40),
        "success",
    )?;
    record_of(&records, "test-rules", &base, "failure")?;
    let told = session.told()?;
    assert!(
        told.contains("Still owed: changed-lines-covered, test-rules."),
        "{told}"
    );
    record_of(&records, "changed-lines-covered", &base, "success")?;
    record_of(&records, "test-rules", &began, "success")?;
    assert_eq!(session.turn_end()?, Value::Null, "nothing is owed");
    Ok(())
}

/// #2096: `verify` over another base took the passes of this one away, and the turn end named the jobs as owed.
#[test]
fn a_later_verify_over_another_base_leaves_nothing_owed_at_the_turn_end() -> Tested {
    let repo = workspace("hook-two-bases")?;
    repo.append(LIST, "\nexport const fine = 1;\n")?;
    for base in ["HEAD", "HEAD^"] {
        let out = ws::program()?
            .args(["verify", "--base", base])
            .env("XDG_DATA_HOME", &repo.xdg)
            .current_dir(&repo.root)
            .output()?;
        assert!(out.status.success(), "{}", ws::text(&out.stdout));
    }
    let session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    assert_eq!(session.turn_end()?, Value::Null, "nothing is owed");
    Ok(())
}

#[test]
fn a_commit_that_the_push_refuses_for_its_words_blocks_the_turn_end_that_made_it() -> Tested {
    let repo = workspace("hook-signed")?;
    let root = &repo.root;
    let off = "{\"attribution\": {\"commit\": \"\", \"pr\": \"\"}}\n";
    write(root, ".claude/settings.json", off)?;
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-q", "-m", "settings"])?;
    name_the_base(root)?;
    git(root, &["switch", "-q", "-c", "task"])?;
    let line = "Co-Authored-By: Claude <noreply@anthropic.com>";
    let words = format!("Say it\n\n{line}");
    repo.append(LIST, "\nexport const before = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", &words])?;

    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    repo.append(MONEY, "\nexport const own = 1;\n")?;
    let reply = session.turn_end()?;
    assert_eq!(reply["decision"], Value::Null, "from before: {reply}");

    git(root, &["commit", "-q", "-a", "-m", &words])?;
    let id = git(root, &["rev-parse", "HEAD"])?;
    let reason = session.blocked()?;
    assert!(reason.contains(id.get(..12).ok_or("an id")?), "{reason}");
    assert!(reason.contains(line), "{reason}");
    assert!(reason.contains("git commit --amend"), "{reason}");
    assert!(!reason.contains("(1 more such"), "{reason}");
    assert!(session.told()?.contains("still fails"), "blocks once");
    git(root, &["commit", "-q", "--amend", "-m", "Say it"])?;
    assert_eq!(session.turn_end()?, Value::Null, "after the named step");

    let file = root.join(MONEY);
    let was = fs::read_to_string(&file)?;
    fs::write(&file, format!("{was}\nexport const   both = 1;\n"))?;
    git(root, &["commit", "-q", "-a", "-m", "Say it again"])?;
    assert!(session.blocked()?.contains("money.ts format"));
    git(root, &["commit", "-q", "--amend", "-m", &words])?;
    let reason = session.blocked()?;
    assert!(reason.contains(line), "beside a finding: {reason}");
    assert!(reason.contains("money.ts format"), "{reason}");

    fs::write(&file, format!("{was}\nexport const both = 1;\n"))?;
    git(root, &["commit", "-q", "-a", "--amend", "-m", &words])?;
    let reason = session.blocked()?;
    assert!(
        reason.contains(line) && !reason.contains("format"),
        "{reason}"
    );
    fs::write(&file, format!("{was}\nexport const   other = 1;\n"))?;
    git(root, &["commit", "-q", "-a", "--amend", "-m", "Say it"])?;
    let reason = session.blocked()?;
    assert!(
        !reason.contains("The same failure again"),
        "the finding was gone in between: {reason}"
    );
    Ok(())
}

#[test]
fn a_session_that_only_commits_older_edits_hears_of_words_that_the_push_refuses() -> Tested {
    let repo = workspace("hook-signed-only")?;
    let root = &repo.root;
    let off = "{\"attribution\": {\"commit\": \"\", \"pr\": \"\"}}\n";
    write(root, ".claude/settings.json", off)?;
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-q", "-m", "settings"])?;
    name_the_base(root)?;
    let older = "Say it\n\nClaude-Session: https://claude.ai/code/session_1";
    git(root, &["commit", "-q", "--allow-empty", "-m", older])?;
    repo.append(MONEY, "\nexport const own = 1;\n")?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    assert!(session.told()?.contains("saw no change"));
    let line = "Co-Authored-By: Claude <noreply@anthropic.com>";
    git(
        root,
        &["commit", "-q", "-a", "-m", &format!("Say it\n\n{line}")],
    )?;
    let reason = session.blocked()?;
    assert!(
        reason.contains(line) && !reason.contains("more such"),
        "{reason}"
    );
    assert!(session.told()?.contains("still fails"), "blocks once");
    git(root, &["commit", "-q", "--amend", "-m", "Say it"])?;
    assert_eq!(session.turn_end()?, Value::Null, "after the named step");
    Ok(())
}

#[test]
fn a_fault_of_git_on_the_commits_hides_no_finding_and_is_no_pass() -> Tested {
    let repo = workspace("hook-signed-fault")?;
    let root = &repo.root;
    let mut session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    let file = root.join(MONEY);
    let was = fs::read_to_string(&file)?;
    fs::write(&file, format!("{was}\nexport const   own = 1;\n"))?;
    git(root, &["commit", "-q", "-a", "-m", "own"])?;
    let path = std::env::var("PATH")?;
    let bin = repo.xdg.join("failing");
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in *--format=%H%n%ae*) echo 'fatal: planted' >&2; exit 128 ;; esac\nPATH='{path}'\nexec git \"$@\"\n"
    );
    stub(&bin, "git", &script)?;
    session.env = vec![(
        "PATH",
        format!("{}:{path}", hard_eng::git::path_text(&bin)?).into(),
    )];
    let reason = session.blocked()?;
    assert!(reason.contains("money.ts format"), "{reason}");
    assert!(reason.contains("fatal: planted"), "{reason}");
    fs::write(&file, format!("{was}\nexport const own = 1;\n"))?;
    let reason = session.blocked()?;
    assert!(reason.contains("fatal: planted"), "no pass: {reason}");
    Ok(())
}

#[test]
fn a_fault_that_a_merge_of_the_base_brings_is_no_work_of_the_session() -> Tested {
    let repo = workspace("hook-merged-base")?;
    let root = &repo.root;
    let main = git(root, &["branch", "--show-current"])?;
    git(root, &["switch", "-q", "-c", "task"])?;
    repo.append(MONEY, "\nexport const own = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "own"])?;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    session.start("startup")?;
    git(root, &["switch", "-q", &main])?;
    repo.append(LIST, "\nexport const   theirs = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "of the base"])?;
    name_the_base(root)?;
    git(root, &["switch", "-q", "task"])?;
    git(root, &["merge", "-q", "-m", "join", &main])?;
    repo.append(MONEY, "\nexport const more = 1;\n")?;
    let reply = session.turn_end()?.to_string();
    assert!(!reply.contains("list.ts"), "{reply}");
    Ok(())
}

/// The Git programs that one hook starts, by a `git` that writes a line and goes on as the true one.
#[test]
fn each_hook_starts_a_fixed_number_of_git_programs_in_a_clone_and_in_a_worktree() -> Tested {
    let repo = workspace("hook-count")?;
    let bin = repo.xdg.join("counting");
    let log = repo.xdg.join("started");
    let path = std::env::var("PATH")?;
    write(
        &bin,
        "git",
        &format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nPATH='{path}'\nexec git \"$@\"\n",
            hard_eng::git::path_text(&log)?
        ),
    )?;
    let run = std::process::Command::new("chmod")
        .args(["+x"])
        .arg(bin.join("git"))
        .status()?;
    assert!(run.success());
    let tree = repo.xdg.join("worktree");
    let place = hard_eng::git::path_text(&tree)?;
    let bin = hard_eng::git::path_text(&bin)?;
    git(&repo.root, &["worktree", "add", "-q", "-b", "other", place])?;
    for (root, name) in [(&repo.root, "clone"), (&tree, "worktree")] {
        let mut session = Session::new(Client::Claude, root, &repo.xdg);
        session.id = format!("counted in the {name}");
        session.env = vec![("PATH", format!("{}:{path}", bin).into())];
        let started = |act: &dyn Fn() -> Result<Value, Box<dyn Error>>| -> Result<Vec<String>, Box<dyn Error>> {
            fs::remove_file(&log).ok();
            act()?;
            let text = fs::read_to_string(&log).unwrap_or_default();
            Ok(text.lines().map(str::to_owned).collect())
        };
        let guard = |command: &str| {
            session.reply(&json!({
                "session_id": session.id,
                "cwd": session.cwd,
                "hook_event_name": "PreToolUse",
                "tool_name": "Bash",
                "tool_input": { "command": command },
            }))
        };
        let mut counts = Vec::new();
        for (what, most, ran) in [
            ("a session start", 7, started(&|| session.start("startup"))?),
            (
                "a plain command",
                0,
                started(&|| guard("ls && git status"))?,
            ),
            (
                "a push",
                2,
                started(&|| guard("git push --force origin x"))?,
            ),
            ("a turn end", 5, started(&|| session.turn_end())?),
            ("a second turn end", 5, started(&|| session.turn_end())?),
        ] {
            counts.push((what, most, ran.len()));
            println!("{what} in the {name}: {ran:#?}");
        }
        assert!(
            counts.iter().all(|(_, most, ran)| most == ran),
            "{name}: {counts:?}"
        );
    }
    Ok(())
}

#[test]
fn a_start_older_than_a_week_is_removed_by_the_next_start() -> Tested {
    let (root, data) = plain("hook-old-start")?;
    let folder = data.join("hard-eng/turn-starts");
    write(&folder, "old", "x")?;
    fs::File::options()
        .write(true)
        .open(folder.join("old"))?
        .set_modified(SystemTime::now() - Duration::from_secs(8 * 24 * 60 * 60))?;
    Session::new(Client::Codex, &root, &data).start("startup")?;
    assert!(!folder.join("old").exists());
    assert_eq!(fs::read_dir(&folder)?.count(), 1);
    Ok(())
}

#[test]
fn a_session_start_names_an_old_copy_of_an_add_on_in_the_project() -> Tested {
    let (root, data) = plain("hook-old-add-on")?;
    let session = Session::new(Client::Claude, &root, &data);
    let copy = "keeps its own copy of an add-on that is not the one of this version";
    let first = session.context("startup")?;
    assert!(!first.contains(copy), "{first}");
    write(&root, ".agents/skills/trello-coordinator/SKILL.md", "old")?;
    let told = session.context("startup")?;
    assert!(told.contains(copy), "{told}");
    assert!(told.contains(".agents/skills/trello-coordinator"), "{told}");
    Ok(())
}

#[test]
fn a_session_start_names_the_base_branch_and_the_open_findings_and_runs_no_check() -> Tested {
    let repo = workspace("hook-start-line")?;
    let root = &repo.root;
    let session = Session::new(Client::Claude, root, &repo.xdg);
    let base = "Hard Eng: the base branch is `main`.";
    assert_eq!(session.context("startup")?, base);
    repo.append(
        LIST,
        "\nexport const   dirty = 1;\nexport const wrong: number = \"\";\n",
    )?;
    assert_eq!(session.context("startup")?, base);
    assert!(!repo.xdg.join("hard-eng/records").exists(), "no check ran");
    let commit = git(root, &["rev-parse", "HEAD"])?;
    Session::new(Client::Codex, root, &repo.xdg).blocked()?;
    for source in ["startup", "resume", "clear", "compact"] {
        assert_eq!(
            session.context(source)?,
            format!(
                "{base} An earlier turn end with these files left 2 findings open: `hard-eng check --base {commit}` shows them."
            )
        );
    }
    write(root, "note.txt", "a")?;
    assert_eq!(session.context("startup")?, base, "other files");
    fs::remove_file(root.join("note.txt"))?;
    git(root, &["checkout", "--", LIST])?;
    assert_eq!(session.context("startup")?, base);

    git(
        root,
        &["symbolic-ref", "--delete", "refs/remotes/origin/HEAD"],
    )?;
    assert_eq!(
        session.context("startup")?,
        "Hard Eng: the base branch is not known."
    );
    write(root, "AGENTS.md", "Our own rules.\n")?;
    assert_eq!(session.start("startup")?, Value::Null);
    Ok(())
}

#[test]
fn a_resumed_session_is_told_only_what_it_has_not_heard() -> Tested {
    let (root, data) = plain("hook-resume-line")?;
    let mut session = Session::new(Client::Claude, &root, &data);
    let first = session.context("startup")?;
    for _ in 0..2 {
        assert_eq!(session.start("resume")?, Value::Null);
    }
    assert_eq!(session.context("compact")?, first, "the text was cut away");
    assert_eq!(session.context("startup")?, first);
    git(
        &root,
        &["symbolic-ref", "--delete", "refs/remotes/origin/HEAD"],
    )?;
    let other = session.context("resume")?;
    assert_ne!(other, first);
    assert_eq!(session.start("resume")?, Value::Null);
    session.id = "another session".into();
    assert_eq!(session.context("resume")?, other);
    Ok(())
}

#[test]
fn a_session_start_tells_an_absent_pre_push_hook_with_the_one_step() -> Tested {
    let (root, data) = plain("hook-no-push-hook")?;
    let session = Session::new(Client::Claude, &root, &data);
    let base = "Hard Eng: the base branch is `main`.";
    let absent = format!(
        "{base} The pre-push hook of this clone does not run hard-eng, so a push is not checked. Next step: run `hard-eng install`."
    );
    assert_eq!(session.context("startup")?, absent);
    let hook = root.join(".git/hooks/pre-push");
    assert!(!hook.exists(), "the session start writes nothing");

    fs::create_dir_all(root.join(".git/hooks"))?;
    fs::write(&hook, "#!/bin/sh\necho own\n")?;
    fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    let refused = session.context("startup")?;
    for part in [
        "pre-push hook of your own",
        "Next step: run `hard-eng install`",
    ] {
        assert!(refused.contains(part), "{refused}");
    }

    fs::remove_file(&hook)?;
    let out = program()?.arg("install").current_dir(&root).output()?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(session.context("startup")?, base);

    fs::remove_file(&hook)?;
    git(&root, &["remote", "remove", "origin"])?;
    name_the_base(&root)?;
    assert_eq!(session.context("startup")?, base, "no remote");
    Ok(())
}

#[test]
fn a_turn_end_before_the_first_push_is_judged_against_the_empty_tree() -> Tested {
    let repo = ready("hook-empty-remote")?;
    let root = &repo.root;
    write(root, "AGENTS.md", &hard_eng::install::marked_block())?;
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-q", "-m", "install"])?;
    let bare = ["init", "-q", "--bare", "-b", "main", "../remote.git"];
    git(root, &bare)?;
    git(root, &["remote", "add", "origin", "../remote.git"])?;
    ws::command::link_tools(&repo.xdg.join("hard-eng/tools"))?;
    write(&compiled_rules(&repo.xdg), "rules.vscdb", "")?;

    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    let reason = Session::new(Client::Claude, root, &repo.xdg).blocked()?;
    assert!(reason.contains("list.ts format"), "{reason}");
    assert!(!reason.contains("is not known"), "{reason}");

    git(root, &["checkout", "--", LIST])?;
    let mut session = Session::new(Client::Codex, root, &repo.xdg);
    session.id = "after".into();
    let whole = session.blocked()?;
    assert!(
        whole.contains("--base 4b825dc642cb6eb9a060e54bf8d69288fbee4904"),
        "{whole}"
    );
    Ok(())
}

#[test]
fn a_failure_while_a_helper_runs_is_told_and_blocks_after_it() -> Tested {
    let (root, data) = plain("hook-helpers")?;
    let session = Session::new(Client::Claude, &root, &data);
    let with = |kind: &str| -> Result<Value, Box<dyn Error>> {
        let mut input = session.stop(false);
        input["background_tasks"] = json!([
            { "id": "a", "type": "shell", "status": "running", "description": "logs" },
            { "id": "b", "type": kind, "status": "running", "description": "work" },
        ]);
        session.reply(&input)
    };
    for kind in ["subagent", "workflow", "teammate"] {
        let told = with(kind)?;
        let line = told["systemMessage"].as_str().unwrap_or_default();
        assert!(
            line.starts_with("hard-eng check fails while a helper of this session still works, so the turn end is not blocked: "),
            "{told}"
        );
        assert!(line.contains("no package was found"), "{told}");
        assert_eq!(told["decision"], Value::Null);
    }
    for odd in [
        json!(null),
        json!(["x"]),
        json!([{ "type": null }]),
        json!("subagent"),
    ] {
        let mut session = Session::new(Client::Claude, &root, &data);
        session.id = format!("odd {odd}");
        let mut input = session.stop(false);
        input["background_tasks"] = odd;
        input["stop_hook_active"] = Value::Null;
        assert_eq!(session.reply(&input)?["decision"], "block", "{input}");
        assert_ne!(session.reply(&input)?["decision"], "block", "{input}");
    }
    assert_eq!(with("shell")?["decision"], "block");
    assert!(session.told()?.contains("still fails"));
    Ok(())
}

#[test]
fn a_half_done_rebase_or_merge_is_told_once_and_not_judged() -> Tested {
    let (root, data) = plain("hook-half-done")?;
    write(&root, "a.txt", "base\n")?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "file"])?;
    name_the_base(&root)?;
    git(&root, &["switch", "-q", "-c", "other"])?;
    write(&root, "a.txt", "other\n")?;
    git(&root, &["commit", "-q", "-a", "-m", "other"])?;
    git(&root, &["switch", "-q", "work"])?;
    write(&root, "a.txt", "work\n")?;
    git(&root, &["commit", "-q", "-a", "-m", "work"])?;
    let mut session = Session::new(Client::Claude, &root, &data);
    for (start, word) in [
        (["rebase", "other"], "a rebase"),
        (["merge", "other"], "a merge with conflicts"),
    ] {
        session.id = word.into();
        assert!(git(&root, &start).is_err(), "{word}");
        let told = session.told()?;
        let mut helped = session.stop(false);
        helped["session_id"] = format!("{word} with a helper").into();
        helped["background_tasks"] = json!([{ "type": "subagent" }]);
        assert_eq!(session.reply(&helped)?["systemMessage"], told, "{word}");
        assert_eq!(
            told,
            format!(
                "Hard Eng checked nothing at this turn end: the project is in the middle of {word}. The first turn end after it is checked."
            ),
        );
        assert_eq!(session.turn_end()?, Value::Null, "{word} is told once");
        write(&root, "note.txt", word)?;
        assert_eq!(session.turn_end()?, Value::Null, "{word} is told once");
        fs::remove_file(root.join("note.txt"))?;
        if start == ["merge", "other"] {
            write(&root, "a.txt", "both\n")?;
            git(&root, &["add", "a.txt"])?;
        } else {
            git(&root, &["rebase", "--abort"])?;
        }
        session.blocked()?;
    }
    Ok(())
}

#[test]
fn a_turn_end_on_a_proto_branch_starts_no_check_and_each_other_name_gets_it() -> Tested {
    let (root, data) = plain("hook-proto")?;
    let tree = data.with_file_name("tree");
    let place = hard_eng::git::path_text(&tree)?;
    git(&root, &["worktree", "add", "-q", "-b", "proto/y", place])?;
    git(&root, &["switch", "-q", "-c", "proto/x"])?;
    for (folder, branch) in [(&root, "proto/x"), (&tree, "proto/y")] {
        let mut session = Session::new(Client::Claude, folder, &data);
        session.id = format!("on {branch}");
        write(folder, "a.txt", "one\n")?;
        let told = session.told()?;
        let start = format!("Hard Eng checked nothing at this turn end: `{branch}` is a prototype");
        assert!(told.starts_with(&start), "{told}");
        assert_eq!(told.matches("Next step: ").count(), 1, "{told}");
        write(folder, "a.txt", "two\n")?;
        assert_eq!(session.turn_end()?, Value::Null, "{branch} is told once");
        let base = git(folder, &["rev-parse", "HEAD"])?;
        let mut check = program()?;
        check.args(["check", "--base", &base]).current_dir(folder);
        let check = check.env("XDG_DATA_HOME", &data).output()?;
        assert_eq!(check.status.code(), Some(1), "a check by hand still runs");
    }
    let session = Session::new(Client::Claude, &root, &data);
    for branch in ["fix/proto-x", "feature/proto/x", "proto-x", "Proto/z"] {
        git(&root, &["switch", "-q", "-c", branch])?;
        write(&root, "a.txt", branch)?;
        session.blocked()?;
    }
    git(&root, &["switch", "-q", "--detach", "proto/x"])?;
    write(&root, "a.txt", "no branch\n")?;
    session.blocked()?;
    Ok(())
}

#[test]
fn the_base_follows_a_rebase_and_a_new_branch() -> Tested {
    let repo = workspace("hook-base-follows")?;
    let root = &repo.root;
    git(root, &["switch", "-q", "-c", "task"])?;
    repo.append("packages/shared/src/index.ts", "\nexport const own = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "own"])?;
    let session = Session::new(Client::Codex, root, &repo.xdg);
    session.start("startup")?;
    repo.append("packages/shared/src/index.ts", "\nexport const next = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "next"])?;
    assert!(session.told()?.contains("Still owed: js-test"));

    git(root, &["switch", "-q", "-c", "theirs", "origin/main"])?;
    repo.append(LIST, "\nexport const   theirs = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "theirs"])?;
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    git(root, &["switch", "-q", "task"])?;
    git(root, &["rebase", "-q", "origin/main"])?;
    assert_eq!(
        session.turn_end()?["decision"],
        Value::Null,
        "after a rebase"
    );

    repo.append(LIST, "\nexport const   lands = 1;\n")?;
    git(root, &["commit", "-q", "-a", "-m", "of another task"])?;
    git(root, &["update-ref", "refs/remotes/origin/develop", "HEAD"])?;
    git(root, &["switch", "-q", "-c", "from-develop"])?;
    let map = "{\"schema_version\": 1, \"base_branch\": \"develop\"}";
    write(root, "hard-eng.json", map)?;
    assert_eq!(
        session.turn_end()?["decision"],
        Value::Null,
        "on a new branch"
    );
    repo.append(LIST, "\nexport const   own = 1;\n")?;
    assert!(session.blocked()?.contains("list.ts format"));
    Ok(())
}

#[test]
fn two_refusals_that_differ_in_a_number_are_no_repeat() -> Tested {
    let (root, data) = plain("hook-two-refusals")?;
    let session = Session::new(Client::Codex, &root, &data);
    let bin = root.with_file_name("bin");
    let path = std::env::var("PATH")?;
    for name in ["part1", "part2"] {
        stub(
            &bin,
            "git",
            &format!(
                "#!/bin/sh\nPATH='{path}'\ncase \" $* \" in *' ls-files '*) echo 'cannot read {name}' >&2; exit 128 ;; esac\nexec git \"$@\"\n"
            ),
        )?;
        let mut session = Session::new(session.client, &root, &data);
        session.env = vec![("PATH", bin.clone())];
        let reason = session.blocked()?;
        assert!(reason.contains(name), "{reason}");
        session.told()?;
    }
    Ok(())
}

/// The input of Antigravity, with the fields that its page names.
fn antigravity(event: &str, root: &Path, more: &Value) -> Value {
    let mut input = json!({
        "hookEventName": event,
        "cwd": root,
        "conversationId": "ec33ebf9",
        "rootConversationId": "ec33ebf9",
        "workspacePaths": [root],
        "transcriptPath": "/transcripts/transcript.jsonl",
        "artifactDirectoryPath": "/artifacts",
        "modelName": "a-model",
    });
    if let (Some(input), Some(more)) = (input.as_object_mut(), more.as_object()) {
        input.extend(more.clone());
    }
    input
}

#[test]
fn antigravity_is_guarded_in_its_own_form() -> Tested {
    let (root, data) = plain("hook-antigravity-guard")?;
    let session = Session::new(Client::Codex, &root, &data);
    let call = |name: &str, command: &str| {
        let args = json!({ "CommandLine": command, "WaitMsBeforeAsync": 5000 });
        let call = json!({ "toolCall": { "id": "1", "name": name, "args": args }, "stepIdx": 19 });
        session.reply(&antigravity("PreToolUse", &root, &call))
    };
    let denied = call("run_command", "git commit --no-verify -m x")?;
    let reason = denied["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("--no-verify"), "{denied}");
    assert_eq!(denied, json!({ "decision": "deny", "reason": reason }));
    assert_eq!(call("run_command", "git status")?, Value::Null);
    let write = |name: &str, path: &Path| {
        let args = json!({ "Path": path, "Content": "git commit --no-verify" });
        let call = json!({ "toolCall": { "id": "1", "name": name, "args": args } });
        session.reply(&antigravity("PreToolUse", &root, &call))
    };
    for name in ["write_file", "edit_file"] {
        assert_eq!(write(name, &root.join("a.md"))?, Value::Null);
        let answer = data.join("hard-eng/answers/p/a.answer");
        assert_eq!(write(name, &answer)?["decision"], "deny", "{name}");
    }
    assert_eq!(call("read_file", "git commit --no-verify")?, Value::Null);
    let odd = json!({ "toolCall": { "name": "run_command", "args": {} } });
    let denied = session.reply(&antigravity("PreToolUse", &root, &odd))?;
    assert_eq!(denied["decision"], "deny");
    assert_eq!(call("run_command", "sleep 600")?, Value::Null);
    assert_eq!(call("run_command", "pkill node")?["decision"], "deny");
    Ok(())
}

#[test]
fn the_loop_of_antigravity_ends_without_an_already_stopped_field() -> Tested {
    let (root, data) = plain("hook-antigravity-stop")?;
    let session = Session::new(Client::Codex, &root, &data);
    let stop = |more: Value| {
        let mut all =
            json!({ "terminationReason": "NO_TOOL_CALL", "error": "", "fullyIdle": true });
        if let (Some(all), Some(more)) = (all.as_object_mut(), more.as_object()) {
            all.extend(more.clone());
        }
        session.reply(&antigravity("Stop", &root, &all))
    };
    let first = stop(json!({ "executionNum": 0 }))?;
    let reason = first["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("no package was found"), "{first}");
    assert_eq!(first, json!({ "decision": "continue", "reason": reason }));
    assert_eq!(stop(json!({ "executionNum": 1 }))?, Value::Null);
    assert_eq!(stop(json!({ "executionNum": 0 }))?, Value::Null);

    write(&root, "note.txt", "a")?;
    for end in ["USER_CANCELED", "ERROR", "MAX_INVOCATIONS"] {
        assert_eq!(
            stop(json!({ "terminationReason": end }))?,
            Value::Null,
            "{end}"
        );
    }
    assert_eq!(
        stop(json!({ "rootConversationId": "other" }))?,
        Value::Null,
        "a helper"
    );
    assert_eq!(stop(json!({ "cwd": "" }))?, Value::Null, "no workspace");
    assert_eq!(stop(json!({}))?["decision"], "continue");

    fs::remove_dir_all(data.join("hard-eng/turn-ends"))?;
    write(&data, "hard-eng/turn-ends", "a file is in the way")?;
    assert_eq!(stop(json!({ "executionNum": 0 }))?["decision"], "continue");
    assert_eq!(stop(json!({ "executionNum": 1 }))?, Value::Null);
    assert_eq!(stop(json!({ "continuationActive": true }))?, Value::Null);
    let odd = json!({ "executionNum": -1, "continuationActive": null });
    assert_eq!(stop(odd)?["decision"], "continue");
    Ok(())
}

#[test]
fn antigravity_gets_the_line_at_a_session_start_and_is_not_judged_by_older_changes() -> Tested {
    let (root, data) = plain("hook-antigravity-start")?;
    let mut session = Session::new(Client::Codex, &root, &data);
    let elsewhere = root.with_file_name("elsewhere");
    fs::create_dir_all(&elsewhere)?;
    session.env = vec![("CLAUDE_PROJECT_DIR", elsewhere)];
    let send = |event: &str| session.reply(&antigravity(event, &root, &json!({})));
    assert_eq!(
        send("SessionStart")?,
        json!({ "injectSteps": [{ "systemMessage": {
            "systemMessage": "Hard Eng: the base branch is `main`. The pre-push hook of this clone does not run hard-eng, so a push is not checked. Next step: run `hard-eng install`.",
        }}]})
    );
    assert_eq!(send("Stop")?, Value::Null);
    write(&root, "note.txt", "a")?;
    assert_eq!(send("Stop")?["decision"], "continue");
    Ok(())
}

#[test]
fn a_question_card_of_a_helper_is_refused_with_the_step_to_report() -> Tested {
    let (root, data) = plain("hook-card-helper")?;
    let session = Session::new(Client::Claude, &root, &data);
    let mut card = json!({
        "hook_event_name": "PreToolUse",
        "session_id": session.id,
        "cwd": root,
        "tool_name": "AskUserQuestion",
        "tool_input": { "questions": [{ "question": "Which layout?", "options": [] }] },
    });
    assert_eq!(session.reply(&card)?, Value::Null);
    card["agent_id"] = json!("helper-1");
    let reply = session.reply(&card)?;
    let output = &reply["hookSpecificOutput"];
    assert_eq!(output["permissionDecision"], "deny", "{reply}");
    let reason = output["permissionDecisionReason"]
        .as_str()
        .unwrap_or_default();
    assert!(reason.contains("Next step: report"), "{reply}");
    Ok(())
}

#[test]
fn a_question_card_that_offers_a_skip_is_refused_unless_the_question_is_stored() -> Tested {
    let (root, data) = plain("hook-card")?;
    let session = Session::new(Client::Claude, &root, &data);
    let question = "Skip the test run against the real service?";
    let card = json!({
        "session_id": session.id, "cwd": root, "hook_event_name": "PreToolUse",
        "tool_name": "AskUserQuestion",
        "tool_input": { "questions": [{ "question": question, "options": [
            { "label": "Yes", "description": "a" }, { "label": "No", "description": "b" }
        ]}]},
    });
    let reply = session.reply(&card)?;
    let decision = &reply["hookSpecificOutput"]["permissionDecision"];
    assert_eq!(decision, "deny", "{reply}");
    let record = json!({
        "act": "skip:real-service", "scope": "branch a", "question": question, "kind": "act",
        "options": [
            { "label": "Yes", "consequence": "It ships without that run." },
            { "label": "No", "consequence": "The task waits." }
        ],
        "recommended": 2,
    });
    let mut child = program()?
        .arg("ask")
        .current_dir(&root)
        .env("XDG_DATA_HOME", &data)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or("stdin")?;
    stdin.write_all(record.to_string().as_bytes())?;
    drop(stdin);
    assert!(child.wait()?.success());
    assert_eq!(session.reply(&card)?, Value::Null);
    Ok(())
}

#[test]
fn a_turn_end_without_compiled_secret_rules_names_the_step_beside_the_other_findings() -> Tested {
    let repo = workspace("hook-no-rules")?;
    let session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    fs::remove_dir_all(compiled_rules(&repo.xdg))?;
    repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    let step = "secrets (no-rules) run hard-eng tools install kingfisher";
    let reason = session.blocked()?;
    assert!(
        reason.contains("list.ts format") && reason.contains(step),
        "{reason}"
    );
    git(&repo.root, &["checkout", "--", LIST])?;
    repo.append(LIST, "\nexport const clean = 1;\n")?;
    assert!(session.blocked()?.contains(step));
    write(&compiled_rules(&repo.xdg), "rules.vscdb", "")?;
    let after = session.turn_end()?;
    assert!(!after.to_string().contains("(no-rules)"), "{after}");
    assert_ne!(after["decision"], "block", "{after}");
    Ok(())
}

#[test]
fn a_session_start_names_another_session_that_still_runs_in_the_folder() -> Tested {
    let Repo { root, xdg, .. } = workspace("hook-beside")?;
    let mut session = Session::new(Client::Claude, &root, &xdg);
    let said = "Another session is open in this folder";
    session.id = "first".into();
    let input = xdg.join("first.json");
    let start = json!({ "session_id": "other", "cwd": root, "hook_event_name": "SessionStart", "source": "startup" });
    fs::write(&input, start.to_string())?;
    // The client of the other session is this script. It starts the hook in a shell that waits for it and ends.
    let client = xdg.join("client.sh");
    fs::write(
        &client,
        "sh -c '\"$0\" hook < \"$1\"; exit 0' \"$1\" \"$2\"\necho done\nread -r end\n",
    )?;
    let mut other = std::process::Command::new("sh")
        .arg(&client)
        .arg(env!("CARGO_BIN_EXE_hard-eng"))
        .arg(&input)
        .current_dir(&root)
        .env("XDG_DATA_HOME", &xdg)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let out = other.stdout.take().ok_or("stdout")?;
    let mut lines = std::io::BufRead::lines(std::io::BufReader::new(out));
    assert!(lines.any(|line| line.is_ok_and(|line| line == "done")));
    let line = session.context("startup")?;
    assert!(
        line.contains(&format!("{said} (process {})", other.id())),
        "{line}"
    );
    // The same client goes on with a new session, and the other client has ended.
    drop(other.stdin.take());
    other.wait()?;
    session.id = "second".into();
    let line = session.context("clear")?;
    assert!(!line.contains(said), "{line}");
    Ok(())
}
