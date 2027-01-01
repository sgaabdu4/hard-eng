use super::ground::{Fine, Ground, ground, said};
use super::program::of;
use serde_json::json;
use std::error::Error;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime};

const TOLD: &str = "This project is on Hard Eng 1.1.0, and 1.2.0 is out.";
const HOUR: u64 = 3600;

fn now() -> Result<u64, Box<dyn Error>> {
    Ok(SystemTime::UNIX_EPOCH.elapsed()?.as_secs())
}

/// Runs the program in the project, whose host names `latest` as its latest lock file.
fn run(
    ground: &Ground,
    words: &[&str],
    input: &str,
    folder: &str,
) -> Result<String, Box<dyn Error>> {
    let versions = ground.command(&[], now()?)?;
    let mut asked = std::process::Command::new(versions.get_program());
    for (name, value) in versions.get_envs() {
        match value {
            Some(value) => asked.env(name, value),
            None => asked.env_remove(name),
        };
    }
    let mut child = asked
        .args(words)
        .env("CLAUDE_PROJECT_DIR", ground.root.join(folder))
        .env("HARD_ENG_TEST_NEWEST", latest(ground))
        .env_remove("GIT_EXEC_PATH")
        .current_dir(&ground.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or("no input")?;
    stdin.write_all(input.as_bytes())?;
    drop(stdin);
    let out = child.wait_with_output()?;
    // The run beside a session says why an answer was refused; its callers judge that.
    if words != ["hook", "ask-newest"] {
        assert!(out.status.success(), "{}", said(&out));
    }
    Ok(said(&out))
}

fn latest(ground: &Ground) -> PathBuf {
    ground.tools.join("latest.lock")
}

fn copy(ground: &Ground) -> PathBuf {
    ground.xdg.join("hard-eng/newest/o/he/hard-eng.lock")
}

fn start(ground: &Ground, folder: &str, helper: Option<&str>) -> Result<String, Box<dyn Error>> {
    let mut event = json!({
        "hook_event_name": "SessionStart",
        "session_id": "s",
        "source": "startup",
        "transcript_path": "/transcripts/s.jsonl",
        "cwd": ground.root.join(folder),
    });
    if let Some(helper) = helper {
        event["agent_id"] = json!(helper);
    }
    let told = run(ground, &["hook"], &event.to_string(), folder)?;
    assert!(told.contains("the base branch"), "{told}");
    Ok(told)
}

/// Writes into the pipe as soon as the run beside the session reads it.
fn answers(pipe: &Path, content: &str) -> Fine {
    use std::os::unix::fs::OpenOptionsExt;
    let begun = Instant::now();
    loop {
        let mut open = fs::File::options();
        match open
            .write(true)
            .custom_flags(nix::libc::O_NONBLOCK)
            .open(pipe)
        {
            Ok(mut pipe) => return Ok(pipe.write_all(content.as_bytes())?),
            Err(why) if begun.elapsed() > Duration::from_secs(30) => return Err(why.into()),
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// Waits for the run that a session or a push left behind.
fn comes(file: &Path, content: &str) -> Fine {
    let begun = Instant::now();
    while fs::read_to_string(file).ok().as_deref() != Some(content) {
        if begun.elapsed() > Duration::from_secs(30) {
            return Err(format!("{} never held the answer", hard_eng::git::shown(file)).into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

fn age(file: &Path, seconds: u64) -> Fine {
    let at = SystemTime::now() - Duration::from_secs(seconds);
    Ok(fs::File::options()
        .write(true)
        .open(file)?
        .set_modified(at)?)
}

/// A project on 1.1.0 with that lock file on the base branch of origin.
fn project(name: &str) -> Result<Ground, Box<dyn Error>> {
    let ground = ground(name)?;
    ground.write(".he/hard-eng.lock", &of("1.1.0"))?;
    ground.write(
        "hard-eng.json",
        r#"{"schema_version": 1, "base_branch": "main"}"#,
    )?;
    ground.write("AGENTS.md", "<!-- hard-eng:start -->\n")?;
    ground.commit("base")?;
    ground.git(&["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    fs::write(latest(&ground), of("1.2.0"))?;
    Ok(ground)
}

fn keep(ground: &Ground, content: &str) -> Fine {
    fs::create_dir_all(copy(ground).parent().ok_or("no folder")?)?;
    Ok(fs::write(copy(ground), content)?)
}

#[test]
fn a_session_learns_of_the_newest_version_without_waiting_for_the_host() -> Fine {
    let ground = project("newest-start")?;
    // A host that does not answer yet: a read of this pipe waits for its writer.
    fs::remove_file(latest(&ground))?;
    let made = std::process::Command::new("mkfifo")
        .arg(latest(&ground))
        .status()?;
    assert!(made.success());
    let first = start(&ground, "", None)?;
    assert!(!first.contains("Hard Eng 1.1.0"), "{first}");
    assert!(!first.contains("versions refresh"), "{first}");
    answers(&latest(&ground), &of("1.2.0"))?;
    comes(&copy(&ground), &of("1.2.0"))?;
    let next = start(&ground, "", None)?;
    assert!(next.contains(TOLD), "{next}");
    let step = format!(
        "hard-eng pin move {} --into",
        hard_eng::git::shown(&copy(&ground))
    );
    assert!(next.contains(&step), "{next}");
    let helper = start(&ground, "", Some("helper-1"))?;
    assert!(!helper.contains("Hard Eng 1.1.0"), "{helper}");
    Ok(())
}

/// A message of the person to the session.
fn says(ground: &Ground, helper: Option<&str>) -> Result<String, Box<dyn Error>> {
    let mut event = json!({
        "hook_event_name": "UserPromptSubmit",
        "session_id": "s",
        "transcript_path": "/transcripts/s.jsonl",
        "cwd": ground.root,
        "prompt": "go on",
    });
    if let Some(helper) = helper {
        event["agent_id"] = json!(helper);
    }
    run(ground, &["hook"], &event.to_string(), "")
}

#[test]
fn a_session_on_a_new_machine_hears_of_the_newest_version_at_the_next_message() -> Fine {
    let ground = project("newest-message")?;
    // A cloud machine: no copy yet, so the start cannot know, and the run beside it brings the answer later.
    fs::remove_file(latest(&ground))?;
    let made = std::process::Command::new("mkfifo")
        .arg(latest(&ground))
        .status()?;
    assert!(made.success());
    let first = start(&ground, "", None)?;
    assert!(!first.contains(TOLD), "{first}");
    assert!(!says(&ground, None)?.contains(TOLD));
    answers(&latest(&ground), &of("1.2.0"))?;
    comes(&copy(&ground), &of("1.2.0"))?;
    assert!(!says(&ground, Some("helper-1"))?.contains(TOLD));
    let told = says(&ground, None)?;
    assert!(told.contains(TOLD), "{told}");
    assert!(told.contains("hard-eng pin move "), "{told}");
    let again = says(&ground, None)?;
    assert!(!again.contains(TOLD), "one time a version: {again}");
    keep(&ground, &of("1.3.0"))?;
    let newer = says(&ground, None)?;
    assert!(newer.contains("and 1.3.0 is out"), "{newer}");
    // What the start said already is not said again at the message.
    let other = project("newest-message-start")?;
    keep(&other, &of("1.2.0"))?;
    assert!(start(&other, "", None)?.contains(TOLD));
    assert!(!says(&other, None)?.contains(TOLD));
    Ok(())
}

/// Lets the reader of the copy take `read`, and puts `after` in place of the copy before the reader is done.
fn written_while_read(ground: &Ground, read: &str, after: &str) -> Fine {
    use std::os::unix::fs::OpenOptionsExt;
    let begun = Instant::now();
    let mut pipe = loop {
        let mut open = fs::File::options();
        match open
            .write(true)
            .custom_flags(nix::libc::O_NONBLOCK)
            .open(copy(ground))
        {
            Ok(pipe) => break pipe,
            Err(why) if begun.elapsed() > Duration::from_secs(30) => return Err(why.into()),
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    pipe.write_all(read.as_bytes())?;
    let next = copy(ground).with_file_name("next");
    fs::write(&next, after)?;
    fs::rename(&next, copy(ground))?;
    drop(pipe);
    Ok(())
}

fn pipe_as_copy(ground: &Ground) -> Fine {
    let _ = fs::remove_file(copy(ground));
    let made = std::process::Command::new("mkfifo")
        .arg(copy(ground))
        .status()?;
    assert!(made.success());
    Ok(())
}

#[test]
fn a_copy_written_while_it_is_read_is_told_at_the_next_message() -> Fine {
    // At the start.
    let ground = project("newest-race-start")?;
    keep(&ground, "")?;
    pipe_as_copy(&ground)?;
    let first = std::thread::scope(|scope| {
        let first = scope.spawn(|| start(&ground, "", None).map_err(|why| why.to_string()));
        written_while_read(&ground, &of("1.1.0"), &of("1.2.0"))?;
        first
            .join()
            .map_err(|_| "the start panicked")?
            .map_err(Into::into)
    });
    let first: String = first.map_err(|why: Box<dyn Error>| why)?;
    assert!(!first.contains(TOLD), "{first}");
    let told = says(&ground, None)?;
    assert!(told.contains(TOLD), "at the start: {told}");
    // At a message whose copy changed.
    let ground = project("newest-race-message")?;
    keep(&ground, &of("1.1.0"))?;
    assert!(!start(&ground, "", None)?.contains(TOLD));
    std::thread::sleep(Duration::from_millis(20));
    pipe_as_copy(&ground)?;
    let first = std::thread::scope(|scope| {
        let first = scope.spawn(|| says(&ground, None).map_err(|why| why.to_string()));
        written_while_read(&ground, &of("1.1.0"), &of("1.2.0"))?;
        first
            .join()
            .map_err(|_| "the message panicked")?
            .map_err(Into::into)
    });
    let first: String = first.map_err(|why: Box<dyn Error>| why)?;
    assert!(!first.contains(TOLD), "{first}");
    let told = says(&ground, None)?;
    assert!(told.contains(TOLD), "at a message: {told}");
    Ok(())
}

/// A message reads no project folder: it tells the news from the project of the session's start.
#[test]
fn a_message_tells_from_the_project_of_its_start_without_looking_for_one() -> Fine {
    let ground = project("newest-no-lookup")?;
    keep(&ground, &of("1.1.0"))?;
    assert!(!start(&ground, "", None)?.contains(TOLD));
    // Without the block no folder counts as a project: a message that looked for one would do nothing.
    ground.write("AGENTS.md", "")?;
    std::thread::sleep(Duration::from_millis(20));
    keep(&ground, &of("1.2.0"))?;
    let told = says(&ground, None)?;
    assert!(told.contains(TOLD), "{told}");
    Ok(())
}

/// The message hook asks nothing and writes nothing: the question goes out at a session start only.
#[test]
fn a_message_starts_no_question_and_a_start_keeps_no_file_of_its_own_for_the_news() -> Fine {
    let ground = project("newest-quiet")?;
    keep(&ground, &of("1.1.0"))?;
    assert!(!start(&ground, "", None)?.contains(TOLD));
    let data = copy(&ground)
        .ancestors()
        .nth(4)
        .ok_or("no data folder")?
        .to_owned();
    assert!(!data.join("turn-newest").exists(), "a slot of its own");
    age(&copy(&ground), 2 * HOUR)?;
    says(&ground, None)?;
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        !copy(&ground).with_file_name("asked").exists(),
        "a message asked"
    );
    assert_eq!(fs::read_to_string(copy(&ground))?, of("1.1.0"));
    Ok(())
}

/// Old slots go when any session starts, so a message keeps the record of a long session in time, once a day at most.
#[test]
fn a_session_that_runs_for_more_than_a_week_still_hears_at_a_message() -> Fine {
    let ground = project("newest-week")?;
    keep(&ground, &of("1.1.0"))?;
    assert!(!start(&ground, "", None)?.contains(TOLD));
    let data = copy(&ground)
        .ancestors()
        .nth(4)
        .ok_or("no data folder")?
        .to_owned();
    for slot in fs::read_dir(data.join("turn-greeted"))? {
        age(&slot?.path(), 8 * 24 * HOUR)?;
    }
    assert!(!says(&ground, None)?.contains(TOLD));
    let other = json!({
        "hook_event_name": "SessionStart",
        "session_id": "other",
        "source": "startup",
        "transcript_path": "/transcripts/other.jsonl",
        "cwd": ground.root,
    });
    run(&ground, &["hook"], &other.to_string(), "")?;
    std::thread::sleep(Duration::from_millis(20));
    keep(&ground, &of("1.2.0"))?;
    let told = says(&ground, None)?;
    assert!(told.contains(TOLD), "{told}");
    Ok(())
}

/// The hourly answer names the same version most times: it leaves the copy, so no message reads it again, and it
/// still counts as an answer for the line on 30 days without one.
#[test]
fn the_same_answer_leaves_the_copy_and_still_counts_as_an_answer() -> Fine {
    let ground = project("newest-same")?;
    keep(&ground, &of("1.2.0"))?;
    age(&copy(&ground), 31 * 24 * HOUR)?;
    let before = fs::metadata(copy(&ground))?.modified()?;
    for _ in 0..2 {
        let said = run(&ground, &["hook", "ask-newest"], "", "")?;
        assert!(said.is_empty(), "{said}");
    }
    assert_eq!(
        fs::metadata(copy(&ground))?.modified()?,
        before,
        "the copy moved"
    );
    let told = start(&ground, "", None)?;
    assert!(!told.contains("got no answer"), "{told}");
    Ok(())
}

#[test]
fn the_host_is_asked_one_time_an_hour_and_a_bad_answer_changes_nothing() -> Fine {
    let ground = project("newest-hour")?;
    let own = of("1.1.0");
    keep(&ground, &own)?;
    age(&copy(&ground), HOUR / 2)?;
    start(&ground, "", None)?;
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(fs::read_to_string(copy(&ground))?, own, "the copy is young");
    age(&copy(&ground), 2 * HOUR)?;
    for bad in ["<html>", &of("1.2.0").replace("/o/he/", "/other/he/")] {
        fs::write(latest(&ground), bad)?;
        let told = run(&ground, &["hook", "ask-newest"], "", "")?;
        assert!(told.contains("the answer names"), "{told}");
        assert_eq!(fs::read_to_string(copy(&ground))?, own);
    }
    fs::write(latest(&ground), of("1.2.0"))?;
    // No session asks again soon after an answer that did not come.
    let asked = copy(&ground).with_file_name("asked");
    fs::write(&asked, "")?;
    start(&ground, "", None)?;
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(fs::read_to_string(copy(&ground))?, own);
    age(&asked, 2 * HOUR)?;
    start(&ground, "", None)?;
    comes(&copy(&ground), &of("1.2.0"))
}

#[test]
fn nothing_is_told_where_the_project_or_its_base_has_the_version() -> Fine {
    let ground = project("newest-there")?;
    for (newest, own) in [
        ("1.2.0", "1.2.0"),
        ("1.2.0", "1.3.0"),
        ("1.2.0-rc.1", "1.1.0"),
    ] {
        keep(&ground, &of(newest))?;
        ground.write(".he/hard-eng.lock", &of(own))?;
        let told = start(&ground, "", None)?;
        assert!(!told.contains("on Hard Eng"), "{own}: {told}");
    }
    Ok(())
}

#[test]
fn an_older_branch_is_told_to_merge_the_base_a_helper_to_tell_the_main_session() -> Fine {
    let ground = project("newest-drift")?;
    keep(&ground, &of("1.2.0"))?;
    ground.write(".he/hard-eng.lock", &of("1.2.0"))?;
    ground.commit("move")?;
    ground.git(&["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    ground.write(".he/hard-eng.lock", &of("1.1.0"))?;
    let told = start(&ground, "", None)?;
    let drift = "This branch is on Hard Eng 1.1.0, and the base branch origin/main is on 1.2.0. Next step: ";
    assert!(
        told.contains(&format!("{drift}merge origin/main into this branch")),
        "{told}"
    );
    assert!(!told.contains("is out"), "{told}");
    let helper = start(&ground, "", Some("helper"))?;
    assert!(
        helper.contains(&format!("{drift}tell the main session")),
        "{helper}"
    );
    keep(&ground, &of("1.3.0"))?;
    let both = start(&ground, "", None)?;
    assert!(
        both.contains(drift) && both.contains("and 1.3.0 is out"),
        "{both}"
    );
    // A reader's detached checkout merges nothing.
    ground.git(&["checkout", "-q", "--detach"])?;
    assert!(!start(&ground, "", None)?.contains(drift));
    Ok(())
}

#[test]
fn an_issue_names_the_branch_that_has_the_newest_version() -> Fine {
    let ground = project("newest-step")?;
    keep(&ground, &of("1.2.0"))?;
    ground.write(".he/hard-eng.lock", &of("1.2.0"))?;
    ground.commit("move")?;
    let moved = "hard-eng-1.2.0-into-main";
    ground.git(&["branch", moved])?;
    ground.git(&["reset", "-q", "--hard", "HEAD~1"])?;
    let event = json!({
        "hook_event_name": "PreToolUse",
        "session_id": "s",
        "transcript_path": "/transcripts/s.jsonl",
        "cwd": ground.root,
        "tool_name": "Bash",
        "tool_input": { "command": "gh issue create -R sgaabdu4/hard-eng -t x -b slow" },
    });
    let names = |there: &str| -> Fine {
        let said = run(&ground, &["hook"], &event.to_string(), "")?;
        let step = format!("git worktree add --detach <new folder> {there}`");
        assert!(said.contains(&step), "{said}");
        assert!(!said.contains("pin move"), "{said}");
        let new = ground.root.with_file_name(there.replace('/', "-"));
        let new = hard_eng::git::shown(&new);
        ground.git(&["worktree", "add", "-q", "--detach", &new, there])?;
        Ok(())
    };
    names(moved)?;
    let told = start(&ground, "", None)?;
    assert!(
        told.contains(&format!("the request of the branch {moved}")),
        "{told}"
    );
    ground.git(&["update-ref", &format!("refs/remotes/origin/{moved}"), moved])?;
    names(&format!("origin/{moved}"))?;
    ground.git(&["update-ref", "refs/remotes/origin/main", moved])?;
    names("origin/main")
}

#[test]
fn a_session_says_when_no_answer_came_for_30_days() -> Fine {
    let ground = project("newest-silent")?;
    fs::write(latest(&ground), "<html>")?;
    let line = "got no answer on newer versions of Hard Eng for 30 days";
    let says = |wanted: bool| -> Fine {
        let told = start(&ground, "", None)?;
        assert_eq!(told.contains(line), wanted, "{told}");
        Ok(())
    };
    let asked = copy(&ground).with_file_name("asked");
    // A machine that never got an answer: each later question keeps the time of the first one.
    says(false)?;
    let first = fs::read_to_string(&asked)?;
    assert!(first.parse::<u64>()? <= now()?, "{first}");
    let long_ago = (now()? - 30 * 24 * HOUR).to_string();
    fs::write(&asked, &long_ago)?;
    age(&asked, 2 * HOUR)?;
    says(true)?;
    assert_eq!(fs::read_to_string(&asked)?, long_ago);
    let helper = start(&ground, "", Some("helper-1"))?;
    assert!(!helper.contains(line), "{helper}");
    // A machine whose last answer is old.
    keep(&ground, &of("1.1.0"))?;
    says(false)?;
    age(&copy(&ground), 31 * 24 * HOUR)?;
    says(true)
}

#[test]
fn an_open_move_is_named_with_its_branch_and_each_project_with_its_folder() -> Fine {
    let ground = project("newest-open")?;
    keep(&ground, &of("1.2.0"))?;
    ground.write(".he/hard-eng.lock", &of("1.2.0"))?;
    ground.commit("move")?;
    let branch = "refs/remotes/origin/hard-eng-1.2.0-into-main";
    ground.git(&["update-ref", branch, "HEAD"])?;
    ground.git(&["reset", "-q", "--hard", "HEAD~1"])?;
    let told = start(&ground, "", None)?;
    assert!(told.contains(TOLD), "{told}");
    assert!(
        told.contains("finish the request of the branch hard-eng-1.2.0-into-main"),
        "{told}"
    );
    assert!(!told.contains("pin move"), "{told}");
    for (file, text) in [
        (".he/hard-eng.lock", of("1.1.0")),
        ("AGENTS.md", "<!-- hard-eng:start -->\n".to_owned()),
        (
            "hard-eng.json",
            r#"{"schema_version": 1, "base_branch": "main"}"#.to_owned(),
        ),
    ] {
        ground.write(&format!("apps/a/{file}"), &text)?;
    }
    let told = start(&ground, "apps/a", None)?;
    assert!(told.contains("--into <new folder> --root "), "{told}");
    Ok(())
}

#[test]
fn an_issue_of_hard_eng_waits_for_a_try_on_the_newest_version() -> Fine {
    let ground = project("newest-issue")?;
    keep(&ground, &of("1.2.0"))?;
    ground.write("old.md", "The check hangs on 1.1.0 and 1.2.01.\n")?;
    ground.write("tried.md", "The check hangs, seen on 1.2.0.\n")?;
    ground.write("old.json", r#"{"title": "x", "body": "slow"}"#)?;
    let judged = |tool: &str, input: serde_json::Value| -> Result<bool, Box<dyn Error>> {
        let event = json!({
            "hook_event_name": "PreToolUse",
            "session_id": "s",
            "transcript_path": "/transcripts/s.jsonl",
            "cwd": ground.root,
            "tool_name": tool,
            "tool_input": input,
        });
        let said = run(&ground, &["hook"], &event.to_string(), "")?;
        let is_told = said.contains("on Hard Eng 1.1.0, and 1.2.0 is out")
            && said.contains("hard-eng pin move ")
            && said.contains("seen on 1.2.0");
        assert_eq!(is_told, said.contains("deny"), "{said}");
        Ok(is_told)
    };
    let to = "gh issue create -R sgaabdu4/hard-eng -t x";
    let api = "gh api repos/sgaabdu4/hard-eng/issues";
    for (command, waits) in [
        (format!("{to} -F old.md"), true),
        (format!("{to} -b 'The check hangs.'"), true),
        (format!("{to} --web"), true),
        (format!("{to} -F none.md"), false),
        (format!("{to} -F - <<'E'\nIt hangs.\nE"), true),
        (format!("{to} -F - < old.md"), true),
        (
            format!("{to} -F - <<'E'\nIt hangs, seen on 1.2.0.\nE"),
            false,
        ),
        (format!("{to} -F - < tried.md"), false),
        (format!("cat tried.md | {to} -F -"), false),
        (
            format!("{api} --input - <<'E'\n{{\"body\": \"seen on 1.2.0\"}}\nE"),
            false,
        ),
        (format!("{to} -F - < \"$FILE\""), false),
        (format!("echo \"$BODY\" | {to} -F -"), false),
        (format!("printf '%s' \"$BODY\" | {to} -F -"), false),
        (format!("{to} -F - <<E\nIt hangs, seen on $V.\nE"), false),
        (format!("{{ cat tried.md; echo more; }} | {to} -F -"), false),
        (
            format!("{{ sed s/a/b/ tried.md; echo more; }} | {to} -F -"),
            false,
        ),
        (
            format!("{{ sed s/a/b/ tried.md; cat old.md; }} | {to} -F -"),
            false,
        ),
        (format!("{api} -f title=x -f body=slow"), true),
        (format!("{api} --input old.json"), true),
        (format!("{to} -F tried.md"), false),
        (format!("{to} -b 'Seen on v1.2.0'"), false),
        (format!("{api} -f title=x -F body=@tried.md"), false),
        (api.to_owned(), false),
        (format!("{api}/5/comments -f body=slow"), false),
        ("gh issue list -R sgaabdu4/hard-eng".to_owned(), false),
        (
            "gh issue create -R other/place -t x -F old.md".to_owned(),
            false,
        ),
        ("gh issue create -t x -F old.md".to_owned(), false),
    ] {
        assert_eq!(
            judged("Bash", json!({ "command": command }))?,
            waits,
            "{command}"
        );
    }
    for (tool, method, body, waits) in [
        ("mcp__github__issue_write", "create", "slow", true),
        ("mcp__github__create_issue", "", "slow", true),
        ("mcp__github__issue_write", "create", "seen on 1.2.0", false),
        ("mcp__github__issue_write", "update", "slow", false),
    ] {
        let input = json!({ "method": method, "owner": "sgaabdu4", "repo": "hard-eng", "title": "x", "body": body });
        assert_eq!(judged(tool, input)?, waits, "{tool} {method} {body}");
    }
    ground.write(".he/hard-eng.lock", &of("1.2.0"))?;
    assert!(!judged(
        "Bash",
        json!({ "command": format!("{to} -F old.md") })
    )?);
    Ok(())
}

#[test]
fn an_issue_of_hard_eng_names_no_project() -> Fine {
    let mut ground = project("newest-names")?;
    let folder = ground.root.with_file_name("green-finch");
    fs::rename(&ground.root, &folder)?;
    ground.root = folder;
    ground.write(".he/hard-eng.lock", &of("1.2.0"))?;
    ground.write("named.md", "It hangs in /home/me/blue-heron/src.\n")?;
    ground.write(
        "clean.md",
        "It hangs in a web app, see sgaabdu4/hard-eng.\n",
    )?;
    ground.write(
        "named.json",
        r#"{"title": "Blue-Heron hangs", "body": "slow"}"#,
    )?;
    let lines = r#"{"title": "It hangs", "body": "Seen in:\nblue-heron\n"}"#;
    ground.write("lines.json", lines)?;
    let field = r#"{"title": "x", "body": "slow", "at": "blue-heron"}"#;
    ground.write("field.json", field)?;
    ground.write("report.json", r#"{"command": "check", "at": "blue-heron"}"#)?;
    let judged = |command: &str| -> Result<bool, Box<dyn Error>> {
        let event = json!({
            "hook_event_name": "PreToolUse",
            "session_id": "s",
            "transcript_path": "/transcripts/s.jsonl",
            "cwd": ground.root,
            "tool_name": "Bash",
            "tool_input": { "command": command },
        });
        let said = run(&ground, &["hook"], &event.to_string(), "")?;
        let is_told = said.contains("Next step: say it with another word")
            || said.contains("cannot see whether this one names your project");
        assert_eq!(is_told, said.contains("deny"), "{said}");
        Ok(is_told)
    };
    let to = "gh issue create -R sgaabdu4/hard-eng";
    let api = "gh api repos/sgaabdu4/hard-eng/issues";
    assert!(judged(&format!("{to} -t x -b 'It hangs in Green-Finch.'"))?);
    ground.git(&[
        "remote",
        "add",
        "origin",
        "git@github.com:acme-inc/blue-heron.git",
    ])?;
    ground.git(&["remote", "add", "shared", "https://github.com/sgaabdu4/web"])?;
    for (name, address) in [
        ("group", "https://gitlab.com/big-corp/team/service"),
        ("alias", "github-work:red-kite/hard-eng.git"),
        ("part", "git@github.com:acme-inc/eng.git"),
        ("notes", "git@github.com:acme-inc/notes.git"),
        ("server", "https://git.example.com/scm/grey-owl/web.git"),
        (
            "below",
            "https://git.example.com/bitbucket/scm/plum-tree/web.git",
        ),
        ("middle", "https://gitlab.com/tall-oak/scm/orders-api.git"),
        ("azure", "git@ssh.dev.azure.com:v3/snow-hare/shop/web"),
        ("home", "git@github.com:acme-inc/home.git"),
        ("check", "git@github.com:acme-inc/check.git"),
    ] {
        ground.git(&["remote", "add", name, address])?;
    }
    for (command, waits) in [
        (format!("{to} -t x -F named.md"), true),
        (format!("{to} -t 'BLUE-HERON hangs' -F clean.md"), true),
        (format!("{to} -t x -b 'It hangs for acme-inc.'"), true),
        (format!("{to} -t \"$T\" -F clean.md"), true),
        (format!("{api} -f title=blue-heron -f body=slow"), true),
        (format!("{api} --input named.json"), true),
        (format!("{api} --input lines.json"), true),
        (format!("{api} --input - <<'E'\n{lines}\nE"), true),
        (format!("{api} -F title=@named.md -f body=slow"), true),
        (format!("{to} -t x -b 'It hangs for big-corp.'"), true),
        (format!("{to} -t x -b 'It hangs for red-kite.'"), true),
        (format!("{to} -t 'hard-eng check hangs' -F clean.md"), false),
        (format!("{to} -t 'An eng app hangs' -F clean.md"), true),
        (
            format!("{to} -t 'The check of my notes hangs' -b 'In my home folder.'"),
            false,
        ),
        (format!("{to} -t x -F report.json"), true),
        (format!("{to} -t x -F field.json"), true),
        (format!("{api} --input field.json"), false),
        (format!("{to} -t x -b 'It hangs for grey-owl.'"), true),
        (format!("{to} -t x -b 'It hangs for snow-hare.'"), true),
        (format!("{to} -t x -b 'It hangs for plum-tree.'"), true),
        (format!("{to} -t x -b 'It hangs for tall-oak.'"), true),
        (
            format!("{to} -t x -F - <<'E'\nIt hangs in blue-heron.\nE"),
            true,
        ),
        (format!("{to} -t x -F - < named.md"), true),
        (format!("{to} -t x -F - < \"$FILE\""), true),
        (
            format!("{to} -t x -F - <<'E'\nIt hangs in a web app.\nE"),
            false,
        ),
        (format!("{to} -t x -F - < clean.md"), false),
        (format!("{to} -t x -b \"$(cat clean.md)\""), false),
        (format!("{to} -t x -F clean.md"), false),
        (format!("{to} -t x -b 'It hangs in blue-herons.'"), false),
        (format!("{to} -t x --web"), false),
        ("gh issue create -t x -F named.md".to_owned(), false),
    ] {
        assert_eq!(judged(&command)?, waits, "{command}");
    }
    let own = "https://github.com/sgaabdu4/hard-eng.git";
    ground.git(&["remote", "set-url", "shared", own])?;
    assert!(!judged(&format!("{to} -t x -F named.md"))?);
    Ok(())
}
