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
    let is_bad_answer = words == ["hook", "ask-newest"];
    assert_eq!(out.status.success(), !is_bad_answer, "{}", said(&out));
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

#[test]
fn the_host_is_asked_one_time_a_day_and_a_bad_answer_changes_nothing() -> Fine {
    let ground = project("newest-day")?;
    let own = of("1.1.0");
    keep(&ground, &own)?;
    age(&copy(&ground), 2 * HOUR)?;
    start(&ground, "", None)?;
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(fs::read_to_string(copy(&ground))?, own, "the copy is young");
    age(&copy(&ground), 25 * HOUR)?;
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
    // An older branch, after the move is on the base.
    keep(&ground, &of("1.2.0"))?;
    ground.write(".he/hard-eng.lock", &of("1.2.0"))?;
    ground.commit("move")?;
    ground.git(&["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    ground.write(".he/hard-eng.lock", &of("1.1.0"))?;
    let told = start(&ground, "", None)?;
    assert!(!told.contains("on Hard Eng"), "{told}");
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
