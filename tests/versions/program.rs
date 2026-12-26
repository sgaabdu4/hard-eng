use super::fake_host::{Reply, Seen, serve};
use super::ground::{DAY, Fine, Ground, MIDNIGHT, READ, ground, said, stamp, text};
use serde_json::json;
use std::error::Error;
use std::fs;
use std::io::Write as _;
use std::process::{Output, Stdio};

fn release(version: &str, age: u64) -> serde_json::Value {
    json!({ "tag_name": format!("hard-eng-{version}"), "draft": false, "prerelease": false, "published_at": stamp(MIDNIGHT - age * DAY) })
}

fn two(seen: &Seen, _: u16) -> Reply {
    match seen.target.as_str() {
        "/repos/o/he/releases/latest" => Reply::json(&release("1.2.0", 9)),
        "/repos/o/he/releases?per_page=100&page=1" => {
            Reply::json(&json!([release("1.2.0", 9), release("1.1.0", 40)]))
        }
        _ => Reply::missing(),
    }
}

/// The newest release is too young, and the one before it is not.
fn often(seen: &Seen, _: u16) -> Reply {
    match seen.target.as_str() {
        "/repos/o/he/releases/latest" => Reply::json(&release("1.3.0", 2)),
        "/repos/o/he/releases?per_page=100&page=1" => Reply::json(&json!([
            release("1.3.0", 2),
            release("1.2.0", 9),
            release("1.1.0", 40)
        ])),
        _ => Reply::missing(),
    }
}

/// As the host answers for a repository with a draft alone.
fn none(seen: &Seen, _: u16) -> Reply {
    match seen.target.as_str() {
        "/repos/o/he/releases?per_page=100&page=1" => {
            let mut draft = release("1.0.0", 1);
            draft["draft"] = json!(true);
            Reply::json(&json!([draft]))
        }
        _ => Reply::missing(),
    }
}

fn lock(linux: &str, mac: &str) -> String {
    let digest = "a".repeat(64);
    format!(
        "hard-eng-lock 1\nlinux-x64 {digest} {digest} {linux}\ndarwin-arm64 {digest} {digest} {mac}\n"
    )
}

fn of(version: &str) -> String {
    let at = |platform: &str| {
        format!(
            "https://github.com/o/he/releases/download/hard-eng-{version}/hard-eng-{version}-{platform}.gz"
        )
    };
    lock(&at("linux-x64"), &at("darwin-arm64"))
}

fn told(
    ground: &Ground,
    host: fn(&Seen, u16) -> Reply,
) -> Result<(Output, Output), Box<dyn Error>> {
    let host = serve(host)?;
    let refreshed = ground
        .command(&["refresh"], READ)?
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", host.address())
        .env("GITHUB_TOKEN", "test-token")
        .output()?;
    Ok((refreshed, ground.run(&[], READ)?))
}

#[test]
fn the_program_of_the_lock_is_judged_like_any_other_version() -> Fine {
    let ground = ground("program")?;
    ground.write(".he/hard-eng.lock", &of("1.1.0"))?;
    let (_, out) = told(&ground, two)?;
    let wanted = "\
overdue tool hard-eng in .he/hard-eng.lock: 1.1.0 -> 1.2.0, due since 2026-12-18
.he/hard-eng.lock names hard-eng 1.1.0 of 2026-11-14, and the newest release is 1.2.0 of 2026-12-15
hard-eng versions: by the copy of 2026-12-24: 1 overdue
";
    assert_eq!(text(&out.stdout), wanted, "{}", said(&out));
    assert_eq!(out.status.code(), Some(0), "the age stops nothing");

    ground.write(".he/hard-eng.lock", &of("1.2.0"))?;
    let out = ground.run(&[], READ)?;
    let wanted = "\
.he/hard-eng.lock names hard-eng 1.2.0 of 2026-12-15, and the newest release is 1.2.0 of 2026-12-15
hard-eng versions: by the copy of 2026-12-24: 1 newest
";
    assert_eq!(text(&out.stdout), wanted, "{}", said(&out));
    assert_eq!(out.status.code(), Some(0));
    Ok(())
}

#[test]
fn a_latest_release_that_is_older_or_unreadable_is_not_called_the_newest() -> Fine {
    fn odd(seen: &Seen, _: u16) -> Reply {
        match seen.target.as_str() {
            "/repos/o/he/releases/latest" => Reply::json(&release("1.3.0 \u{1b}[31m", 9)),
            _ => two(seen, 0),
        }
    }
    for (name, host, version) in [
        ("program-older", two as fn(&Seen, u16) -> Reply, "1.4.0"),
        ("program-odd", odd, "1.1.0"),
    ] {
        let ground = ground(name)?;
        ground.write(".he/hard-eng.lock", &of(version))?;
        let (_, out) = told(&ground, host)?;
        let said = said(&out);
        assert!(!said.contains("the newest release is"), "{said}");
        assert!(!said.contains('\u{1b}'), "{said}");
    }
    Ok(())
}

#[test]
fn a_program_with_no_published_release_is_not_known_and_stops_nothing() -> Fine {
    let ground = ground("program-none")?;
    ground.write(".he/hard-eng.lock", &of("1.0.0"))?;
    // One name that is known, so that a copy is stored.
    ground.holds(&[("a", "1.0.0")])?;
    ground.answers("a", "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    let (refreshed, out) = told(&ground, none)?;
    assert!(
        said(&refreshed).contains("not known: tool hard-eng: no release is known"),
        "{}",
        said(&refreshed)
    );
    assert!(
        said(&out).contains("not known tool hard-eng in .he/hard-eng.lock: no release is known\n"),
        "{}",
        said(&out)
    );
    Ok(())
}

#[test]
fn a_lock_that_names_no_single_release_is_named_and_not_read() -> Fine {
    let ground = ground("program-unread")?;
    ground.holds(&[("a", "1.0.0")])?;
    ground.answers("a", "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    told(&ground, none)?;
    let (one, other) = (of("1.0.0"), of("1.1.0"));
    let line = |text: &str, number: usize| text.lines().nth(number).map(str::to_owned);
    let mixed = [line(&one, 0), line(&one, 1), line(&other, 2)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n");
    let far = "https://far.test/hard-eng-1.0.0-linux-x64.gz";
    for (content, why) in [
        (mixed, "its lines name more than one release"),
        (
            lock(far, far),
            "the program comes from https://far.test/hard-eng-1.0.0-linux-x64.gz, and no list of its releases is known",
        ),
        (
            of("1.0.0").replace(".gz", ".zip"),
            "the program comes from https://github.com/o/he/releases/download/hard-eng-1.0.0/hard-eng-1.0.0-darwin-arm64.zip, and no list of its releases is known",
        ),
        (
            "hard-eng-lock 2\n".to_owned(),
            "the first line is not 'hard-eng-lock 1'",
        ),
    ] {
        ground.write(".he/hard-eng.lock", &content)?;
        let out = ground.run(&[], READ)?;
        let line = format!("not read .he/hard-eng.lock: {why}\n");
        assert!(text(&out.stdout).contains(&line), "{line}{}", said(&out));
    }
    fs::remove_file(ground.root.join(".he/hard-eng.lock"))?;
    ground.write("node_modules/a/.he/hard-eng.lock", "other\n")?;
    ground.git(&["add", "-f", "node_modules/a/.he/hard-eng.lock"])?;
    let out = ground.run(&[], READ)?;
    assert!(!said(&out).contains("hard-eng.lock"), "{}", said(&out));
    Ok(())
}

#[test]
fn a_session_start_names_a_newer_release_that_is_out_for_a_week() -> Fine {
    let ground = ground("program-start")?;
    ground.write(".he/hard-eng.lock", &of("1.1.0"))?;
    let settings = r#"{"schema_version": 1, "base_branch": "main"}"#;
    ground.write("hard-eng.json", settings)?;
    ground.write("AGENTS.md", "<!-- hard-eng:start -->\n")?;
    let asked_by = |now: u64, helper: Option<&str>| -> Result<String, Box<dyn Error>> {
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
        let mut hook = ground.command(&[], now)?;
        // The hook takes the place of the command `versions`.
        let program = hook.get_program().to_owned();
        let mut asked = std::process::Command::new(program);
        for (name, value) in hook.get_envs() {
            match value {
                Some(value) => asked.env(name, value),
                None => asked.env_remove(name),
            };
        }
        hook = asked;
        let mut child = hook
            .arg("hook")
            .env("CLAUDE_PROJECT_DIR", &ground.root)
            .current_dir(&ground.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("no input")?;
        stdin.write_all(event.to_string().as_bytes())?;
        drop(stdin);
        Ok(said(&child.wait_with_output()?))
    };
    let start = |now: u64| asked_by(now, None);
    let line = "This project is on Hard Eng 1.1.0, and 1.2.0 is out since 2026-12-15. ";
    let before = start(READ)?;
    assert!(before.contains("the base branch"), "{before}");
    assert!(!before.contains("This project is on"), "{before}");
    let step = "hard-eng versions refresh`.";
    assert!(before.contains(step), "{before}");
    told(&ground, two)?;
    let late = start(READ)?;
    assert!(late.contains(line), "{late}");
    // The version moves by a decision, and a session that did not get it only reports.
    let who = "Moving it is a request of its own, which the person or the main session decides: a helper, or a session that did not start the work, only reports this. Next step: tell the person.";
    assert!(late.contains(who), "{late}");
    let helper = asked_by(READ, Some("helper-1"))?;
    assert!(helper.contains("the base branch"), "{helper}");
    assert!(!helper.contains("This project is on"), "{helper}");
    assert!(!helper.contains("pin move"), "{helper}");
    told(&ground, often)?;
    let late = start(READ)?;
    assert!(late.contains(line), "{late}");
    let young = start(MIDNIGHT - 3 * DAY)?;
    assert!(!young.contains("This project is on"), "{young}");
    ground.write(".he/hard-eng.lock", &of("1.2.0"))?;
    let newest = start(READ)?;
    assert!(!newest.contains("This project is on"), "{newest}");
    assert!(!newest.contains(step), "{newest}");
    ground.write(".he/hard-eng.lock", &of("1.3.0"))?;
    let later = start(READ + 31 * DAY)?;
    assert!(later.contains(step), "{later}");
    Ok(())
}
