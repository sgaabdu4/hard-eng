use super::ground::{Fine, Ground, ground, said};
use super::program::of;
use serde_json::json;
use std::error::Error;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime};

const TOLD: &str = "This project is on Hard Eng 1.1.0, and 1.2.0 is approved for all projects.";
const WAITS: &str = "waits on the branch hard-eng-1.2.0-into-main since";
const HOUR: u64 = 3600;

fn now() -> Result<u64, Box<dyn Error>> {
    Ok(SystemTime::UNIX_EPOCH.elapsed()?.as_secs())
}

/// Runs the program in the project, whose host names `latest` as its latest lock file.
fn run(ground: &Ground, words: &[&str], input: &str, at: u64) -> Result<String, Box<dyn Error>> {
    let versions = ground.command(&[], at)?;
    let mut asked = std::process::Command::new(versions.get_program());
    for (name, value) in versions.get_envs() {
        match value {
            Some(value) => asked.env(name, value),
            None => asked.env_remove(name),
        };
    }
    let mut child = asked
        .args(words)
        .env("CLAUDE_PROJECT_DIR", &ground.root)
        .env("HARD_ENG_TEST_APPROVED", latest(ground))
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
    let is_bad_answer = words == ["hook", "ask-approved"];
    assert_eq!(out.status.success(), !is_bad_answer, "{}", said(&out));
    Ok(said(&out))
}

fn latest(ground: &Ground) -> PathBuf {
    ground.tools.join("latest.lock")
}

fn copy(ground: &Ground) -> PathBuf {
    ground.xdg.join("hard-eng/approved/o/he/hard-eng.lock")
}

fn start(ground: &Ground, at: u64, helper: Option<&str>) -> Result<String, Box<dyn Error>> {
    let mut event = json!({
        "hook_event_name": "SessionStart",
        "session_id": "s",
        "source": "startup",
        "transcript_path": "/transcripts/s.jsonl",
        "cwd": ground.root,
    });
    if let Some(helper) = helper {
        event["agent_id"] = json!(helper);
    }
    let told = run(ground, &["hook"], &event.to_string(), at)?;
    assert!(told.contains("the base branch"), "{told}");
    Ok(told)
}

fn push(ground: &Ground) -> Result<String, Box<dyn Error>> {
    let told = run(ground, &["push", "origin", "../origin.git"], "", now()?)?;
    assert!(told.contains("nothing was judged"), "{told}");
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

fn approved(ground: &Ground, content: &str) -> Fine {
    fs::create_dir_all(copy(ground).parent().ok_or("no folder")?)?;
    Ok(fs::write(copy(ground), content)?)
}

#[test]
fn a_session_learns_of_the_approved_version_without_waiting_for_the_host() -> Fine {
    let ground = project("approved-start")?;
    // A host that does not answer yet: a read of this pipe waits for its writer.
    fs::remove_file(latest(&ground))?;
    let made = std::process::Command::new("mkfifo")
        .arg(latest(&ground))
        .status()?;
    assert!(made.success());
    let first = start(&ground, now()?, None)?;
    assert!(!first.contains("Hard Eng 1.1.0"), "{first}");
    assert!(!first.contains("versions refresh"), "{first}");
    answers(&latest(&ground), &of("1.2.0"))?;
    comes(&copy(&ground), &of("1.2.0"))?;
    let next = start(&ground, now()?, None)?;
    assert!(next.contains(TOLD), "{next}");
    let step = format!(
        "hard-eng pin move {} --into",
        hard_eng::git::shown(&copy(&ground))
    );
    assert!(next.contains(&step), "{next}");
    let helper = start(&ground, now()?, Some("helper-1"))?;
    assert!(!helper.contains("Hard Eng 1.1.0"), "{helper}");
    Ok(())
}

#[test]
fn the_host_is_asked_one_time_a_day_and_a_bad_answer_changes_nothing() -> Fine {
    let ground = project("approved-day")?;
    let own = of("1.1.0");
    approved(&ground, &own)?;
    age(&copy(&ground), 2 * HOUR)?;
    start(&ground, now()?, None)?;
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(fs::read_to_string(copy(&ground))?, own, "the copy is young");
    age(&copy(&ground), 25 * HOUR)?;
    for bad in ["<html>", &of("1.2.0").replace("/o/he/", "/other/he/")] {
        fs::write(latest(&ground), bad)?;
        let told = run(&ground, &["hook", "ask-approved"], "", now()?)?;
        assert!(told.contains("the answer names"), "{told}");
        assert_eq!(fs::read_to_string(copy(&ground))?, own);
    }
    fs::write(latest(&ground), of("1.2.0"))?;
    start(&ground, now()?, None)?;
    comes(&copy(&ground), &of("1.2.0"))
}

#[test]
fn nothing_is_told_where_the_project_or_its_base_has_the_version() -> Fine {
    let ground = project("approved-there")?;
    for (approved_version, own) in [
        ("1.2.0", "1.2.0"),
        ("1.2.0", "1.3.0"),
        ("1.2.0-rc.1", "1.1.0"),
    ] {
        approved(&ground, &of(approved_version))?;
        ground.write(".he/hard-eng.lock", &of(own))?;
        let told = start(&ground, now()?, None)?;
        assert!(!told.contains("on Hard Eng"), "{own}: {told}");
    }
    // An older branch, after the move is on the base.
    approved(&ground, &of("1.2.0"))?;
    ground.write(".he/hard-eng.lock", &of("1.2.0"))?;
    ground.commit("move")?;
    ground.git(&["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    ground.write(".he/hard-eng.lock", &of("1.1.0"))?;
    let told = start(&ground, now()?, None)?;
    assert!(!told.contains("on Hard Eng"), "{told}");
    Ok(())
}

#[test]
fn an_open_move_is_told_again_only_when_it_waits_for_days() -> Fine {
    let ground = project("approved-open")?;
    approved(&ground, &of("1.2.0"))?;
    let branch = "refs/remotes/origin/hard-eng-1.2.0-into-main";
    ground.git(&["update-ref", branch, "HEAD"])?;
    let other = start(&ground, now()?, None)?;
    assert!(
        other.contains(TOLD),
        "the branch moves another project: {other}"
    );
    ground.write(".he/hard-eng.lock", &of("1.2.0"))?;
    ground.commit("move")?;
    ground.git(&["update-ref", branch, "HEAD"])?;
    ground.git(&["reset", "-q", "--hard", "HEAD~1"])?;
    let young = start(&ground, now()?, None)?;
    assert!(!young.contains("1.2.0"), "{young}");
    let old = start(&ground, now()? + 49 * HOUR, None)?;
    assert!(old.contains(WAITS), "{old}");
    assert!(!old.contains("pin move"), "{old}");
    Ok(())
}

#[test]
fn a_push_tells_a_long_thread_one_time_a_day_and_stops_nothing() -> Fine {
    let ground = project("approved-push")?;
    assert!(!push(&ground)?.contains(TOLD));
    comes(&copy(&ground), &of("1.2.0"))?;
    assert!(push(&ground)?.contains(TOLD));
    let again = push(&ground)?;
    assert!(!again.contains(TOLD), "{again}");
    for entry in fs::read_dir(copy(&ground).parent().ok_or("no folder")?)? {
        age(&entry?.path(), 25 * HOUR)?;
    }
    assert!(push(&ground)?.contains(TOLD));
    Ok(())
}

#[test]
fn each_project_of_a_repository_is_told_with_its_own_folder() -> Fine {
    let ground = project("approved-many")?;
    approved(&ground, &of("1.2.0"))?;
    ground.git(&["rm", "-q", "-r", "--cached", ".he"])?;
    fs::remove_dir_all(ground.root.join(".he"))?;
    for name in ["a", "b"] {
        ground.write(&format!("apps/{name}/.he/hard-eng.lock"), &of("1.1.0"))?;
        let settings = r#"{"schema_version": 1, "base_branch": "main"}"#;
        ground.write(&format!("apps/{name}/hard-eng.json"), settings)?;
    }
    ground.commit("two")?;
    ground.git(&["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    for name in ["apps/a", "apps/b"] {
        let words = ["push", "--root", name, "origin", "../origin.git"];
        let told = run(&ground, &words, "", now()?)?;
        let step = format!("--into <new folder> --root {name}`");
        assert!(told.contains(&step), "{told}");
        let again = run(&ground, &words, "", now()?)?;
        assert!(!again.contains(TOLD), "{again}");
    }
    Ok(())
}
