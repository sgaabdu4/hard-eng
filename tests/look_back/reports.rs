//! What helps every repository becomes a report for Hard Eng that names nothing private.

use super::super::Tested;
use super::super::support::write;
use super::super::ws::{git, program, text};
use super::lessons::{BEFORE, asked};
use super::{SLIP, World, slipped, world};
use serde_json::json;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

pub(super) const MADE: &str = "https://github.com/sgaabdu4/hard-eng/issues/7";
const WIDER: &str = "the check names a wrong field before the command runs";

/// A project with a remote whose base branch holds the setting, and a stand-in for `gh`.
pub(super) fn reporting(name: &str, landed: Option<bool>) -> Result<World, Box<dyn Error>> {
    let world = world(name)?;
    if let Some(is_on) = landed {
        set(&world, is_on)?;
        git(&world.root, &["add", "-A"])?;
        git(&world.root, &["commit", "-q", "-m", "settings"])?;
    }
    let bare = world.top.join("Clinic-Portal.git");
    let bare = bare.to_str().ok_or("no path")?;
    git(&world.top, &["init", "-q", "--bare", "-b", "main", bare])?;
    git(&world.root, &["remote", "add", "origin", bare])?;
    git(&world.root, &["push", "-q", "origin", "work:main"])?;
    git(&world.root, &["remote", "set-head", "origin", "main"])?;
    let gh = "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$GH_PLACE/calls\"\n[ ! -e \"$GH_PLACE/broken\" ] || exit 1\n[ ! -e \"$GH_PLACE/hung\" ] || exec sleep 60\n[ ! -e \"$GH_PLACE/slow\" ] || sleep 3\ncase \"$*\" in\n*POST*) echo '{\"number\":7,\"html_url\":\"MADE\"}' ;;\n*) cat \"$GH_PLACE/found\" ;;\nesac\n";
    write(&world.top, "bin/gh", &gh.replace("MADE", MADE))?;
    fs::set_permissions(world.top.join("bin/gh"), fs::Permissions::from_mode(0o755))?;
    write(&world.top, "found", "{\"items\":[]}")?;
    Ok(world)
}

fn set(world: &World, is_on: bool) -> Tested {
    let mut settings = json!({"schema_version": 1, "deploy_units": []});
    settings["report_to_hard_eng"] = json!(is_on);
    write(&world.root, "hard-eng.json", &settings.to_string())?;
    Ok(())
}

fn learner(world: &World, words: &[&str]) -> Result<Command, Box<dyn Error>> {
    let path = std::env::var("PATH")?;
    let bin = world.top.join("bin");
    let mut learner = program()?;
    learner
        .arg("learn")
        .args(words)
        .current_dir(&world.root)
        .env("XDG_DATA_HOME", &world.data)
        .env("GH_PLACE", &world.top)
        .env(
            "PATH",
            format!("{}:{path}", hard_eng::git::path_text(&bin)?),
        );
    Ok(learner)
}

pub(super) fn learn(
    world: &World,
    words: &[&str],
) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let out = learner(world, words)?.output()?;
    Ok((out.status.code(), text(&out.stdout) + &text(&out.stderr)))
}

fn idea(world: &World, words: &str) -> Result<(Option<i32>, String), Box<dyn Error>> {
    learn(world, &["--general", words, "--serves", "fast"])
}

pub(super) fn calls(world: &World) -> String {
    fs::read_to_string(world.top.join("calls")).unwrap_or_default()
}

fn question(world: &World) -> Result<(String, String), Box<dyn Error>> {
    slipped(world, &BEFORE)?;
    let (said, id) = asked(world, "three")?;
    Ok((said, id.ok_or("no id")?))
}

#[test]
fn a_lesson_for_every_repository_becomes_one_issue_and_one_of_this_project_none() -> Tested {
    let world = reporting("report-lesson", Some(true))?;
    let (said, id) = question(&world)?;
    assert!(said.contains("--general <what each one gains"), "{said}");
    assert!(!said.contains("--only-here"), "{said}");
    write(&world.root, "tests/a.test.ts", "one\n")?;
    let by = ["--lesson", &id, "--by", "tests/a.test.ts"];
    let here = ["--only-here", "The rules of its price list."];
    let (code, said) = learn(&world, &[&by[..], &here].concat())?;
    assert!(code == Some(2) && said.contains("usage: "), "{said}");
    let (code, said) = learn(&world, &by)?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(calls(&world), "", "it asked GitHub");
    let refused = [
        "--general",
        "The clinic check is slow.",
        "--serves",
        "early",
    ];
    let (code, said) = learn(&world, &[&by[..], &refused].concat())?;
    assert_eq!(code, Some(2), "{said}");
    assert!(
        said.contains("Stored: ") && said.contains("may not: clinic."),
        "{said}"
    );
    let general = [&by[..], &["--general", WIDER, "--serves", "early"]].concat();
    let (code, said) = learn(&world, &general)?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains(MADE), "{said}");
    let sent = calls(&world);
    assert_eq!(sent.matches("--method POST").count(), 1, "{sent}");
    assert!(
        sent.contains("Serves: early") && sent.contains(WIDER),
        "{sent}"
    );
    let search = "api --hostname github.com --method GET search/issues -f q=repo:sgaabdu4/hard-eng is:issue \"";
    let digest = sent
        .strip_prefix(search)
        .and_then(|rest| rest.split_once("\"\n"));
    let digest = digest.ok_or_else(|| format!("another search: {sent}"))?.0;
    let create = format!(
        "\napi --hostname github.com --method POST repos/sgaabdu4/hard-eng/issues -f title={WIDER} -f body={WIDER}\n\nServes: early\n"
    );
    assert!(sent.contains(&create), "{sent}");
    assert!(sent.contains(&format!("\nReport: {digest}\n")), "{sent}");
    for private in ["Clinic", "Portal", "tests/a", "project/", &id] {
        assert!(!sent.contains(private), "{private}: {sent}");
    }
    let other = "The check names a wrong field at once.";
    let again = [&by[..], &["--general", other, "--serves", "early"]].concat();
    let (code, said) = learn(&world, &again)?;
    assert!(
        code == Some(0) && said.contains("an issue already"),
        "{said}"
    );
    assert_eq!(calls(&world), sent, "one lesson, two issues");
    let (_, told) = learn(&world, &[])?;
    assert!(told.contains(&format!("- {WIDER} ({MADE})")), "{told}");
    Ok(())
}

#[test]
fn nothing_is_asked_kept_or_sent_until_the_base_branch_allows_it_now() -> Tested {
    for (landed, is_own_base) in [
        (None, false),
        (Some(false), false),
        (Some(true), false),
        (Some(false), true),
    ] {
        let world = reporting(&format!("report-off-{landed:?}-{is_own_base}"), landed)?;
        if landed == Some(true) {
            // The base turned it off, and this branch is older.
            set(&world, false)?;
            git(&world.root, &["commit", "-q", "-am", "off"])?;
            git(&world.root, &["push", "-q", "origin", "work:main"])?;
            git(&world.root, &["reset", "-q", "--hard", "HEAD~1"])?;
        }
        set(&world, true)?;
        if is_own_base {
            // The change names its own branch as the base, and the host holds it.
            let own =
                json!({"schema_version": 1, "base_branch": "mine", "report_to_hard_eng": true});
            write(&world.root, "hard-eng.json", &own.to_string())?;
            git(&world.root, &["add", "-A"])?;
            git(&world.root, &["commit", "-q", "-m", "own base"])?;
            git(&world.root, &["push", "-q", "origin", "work:mine"])?;
        }
        let (said, _) = question(&world)?;
        assert!(!said.contains("--general"), "{said}");
        let (code, said) = idea(&world, "Start both checks at the same time.")?;
        assert_eq!(code, Some(0), "{said}");
        assert!(said.contains("No report for Hard Eng was made"), "{said}");
        assert_eq!(calls(&world), "", "it asked GitHub");
        assert!(!learn(&world, &[])?.1.contains("Reports for Hard Eng"));
    }
    Ok(())
}

#[test]
fn the_host_says_which_branch_is_the_default_one_and_not_the_note_in_this_clone() -> Tested {
    let world = reporting("report-default", Some(false))?;
    set(&world, true)?;
    git(&world.root, &["commit", "-q", "-am", "on"])?;
    git(&world.root, &["push", "-q", "origin", "work:mine"])?;
    git(&world.root, &["fetch", "-q", "origin"])?;
    git(&world.root, &["remote", "set-head", "origin", "mine"])?;
    let (code, said) = idea(&world, "Start both checks at the same time.")?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("No report for Hard Eng was made"), "{said}");
    assert_eq!(calls(&world), "", "it asked GitHub");
    Ok(())
}

#[test]
fn only_public_words_leave_and_a_refusal_names_the_others() -> Tested {
    let world = reporting("report-private", Some(true))?;
    git(&world.root, &["config", "user.name", "Grace Oduya"])?;
    write(
        &world.root,
        "package.json",
        "{\n  \"name\": \"@batch/web\"\n}\n",
    )?;
    git(&world.root, &["add", "-A"])?;
    git(&world.root, &["commit", "-q", "-m", "more"])?;
    for (words, named) in [
        (
            "The login check of a hospital in leeds is slow.",
            "hospital leeds",
        ),
        ("The check is slow since sarah was removed.", "sarah"),
        (
            "The key is qwxzkvtrplmnbghjsdfw in the check.",
            "qwxzkvtrplmnbghjsdfw",
        ),
        ("The batch check runs two times.", "batch"),
        ("The client check is slow.", "client"),
        ("The check of https://test is slow.", "https://test"),
        ("The check runs with cache=off each time.", "cache=off"),
        ("The check saves 9 seconds.", "9"),
        ("The check, the test and the cache.", "check,"),
        ("The check of s-h-o-p is slow.", "s-h-o-p"),
        ("The check of Zürich is slow.", "zürich"),
        ("1. Print the check.\n2. Send the check.", "1. 2. check."),
        (
            "The check and the test and the cache and the file and the command.",
            "more than 12 words",
        ),
        (
            "The check-and-test and the cache-and-file and the command and test.",
            "more than 12 words",
        ),
    ] {
        let (code, said) = idea(&world, words)?;
        assert_eq!(code, Some(2), "{words}: {said}");
        assert!(
            said.contains(&format!("may not: {named}. Next step: ")),
            "{words}: {said}"
        );
    }
    for (serves, words, why) in [
        (
            "nice",
            "Start both checks at the same time.",
            "fast, efficient",
        ),
        ("fast", "Start both.", "11 characters"),
    ] {
        let (code, said) = learn(&world, &["--general", words, "--serves", serves])?;
        assert!(code == Some(2) && said.contains(why), "{said}");
    }
    assert_eq!(calls(&world), "", "it asked GitHub");
    for words in [
        "  Start both   TypeScript checks\n at the same TIME ",
        "Read-only checks can start together",
    ] {
        let (code, said) = idea(&world, words)?;
        assert!(code == Some(0) && said.contains(MADE), "{said}");
    }
    let sent = calls(&world);
    assert!(
        sent.contains("title=start both typescript checks at the same time -f body="),
        "{sent}"
    );
    let own = ["--root", ".", "--general", WIDER, "--serves", "fast"];
    let (code, said) = learn(&world, &own)?;
    assert!(code == Some(2) && said.contains("usage: "), "{said}");
    let (code, said) = idea(&world, "Read each file one time in each check.")?;
    assert!(
        code == Some(0) && said.contains("gave 2 in the last 24 hours"),
        "{said}"
    );
    assert_eq!(calls(&world), sent);
    Ok(())
}

#[test]
fn a_report_with_no_answer_is_kept_and_an_issue_that_has_it_is_enough() -> Tested {
    let world = reporting("report-again", Some(true))?;
    let words = "Start both checks at the same time.";
    write(&world.top, "broken", "")?;
    let (code, said) = idea(&world, words)?;
    assert!(
        code == Some(0) && said.contains("is kept and not sent: "),
        "{said}"
    );
    assert!(learn(&world, &[])?.1.contains("(not sent yet)"));
    fs::remove_file(world.top.join("broken"))?;
    let known = MADE.replace("/7", "/3");
    write(
        &world.top,
        "found",
        &json!({"items": [{"number": 3, "html_url": known}]}).to_string(),
    )?;
    let (code, said) = idea(&world, words)?;
    assert!(code == Some(0) && said.contains(&known), "{said}");
    assert!(!calls(&world).contains("POST"), "a second issue");
    Ok(())
}

#[test]
fn a_bot_a_scheme_and_a_short_name_name_no_project_and_an_author_does() -> Tested {
    let world = reporting("report-names", Some(true))?;
    for author in ["lint[bot] <cache@check.invalid>", "To Repair <x@y.invalid>"] {
        let words = [
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "more",
            "--author",
            author,
        ];
        git(&world.root, &words)?;
    }
    let other = "https://git@host.invalid/x.git";
    git(&world.root, &["remote", "add", "other", other])?;
    let (code, said) = idea(&world, "The repair of the check is slow.")?;
    assert!(
        code == Some(2) && said.contains("may not: repair. "),
        "{said}"
    );
    let words = "A git check of https can lint the docs at login.";
    let (code, said) = idea(&world, words)?;
    assert!(code == Some(0) && said.contains(MADE), "{said}");
    Ok(())
}

/// The base branch of the host gets this setting, and this clone does not hear of it.
fn set_at_host(world: &World, is_on: bool) -> Tested {
    let known = git(&world.root, &["rev-parse", "refs/remotes/origin/main"])?;
    set(world, is_on)?;
    git(&world.root, &["commit", "-q", "-am", "switch"])?;
    git(&world.root, &["push", "-q", "origin", "work:main"])?;
    git(
        &world.root,
        &["update-ref", "refs/remotes/origin/main", &known],
    )?;
    Ok(())
}

fn bare(world: &World) -> PathBuf {
    world.top.join("Clinic-Portal.git")
}

const IDEA: &str = "Start both checks at the same time.";

#[test]
fn the_host_is_asked_just_before_a_report_leaves() -> Tested {
    let world = reporting("report-fresh", Some(true))?;
    set_at_host(&world, false)?;
    let (code, said) = idea(&world, IDEA)?;
    assert!(
        code == Some(0) && said.contains("No report for Hard Eng was made"),
        "{said}"
    );
    assert_eq!(calls(&world), "", "it asked GitHub");

    let world = reporting("report-no-host", Some(true))?;
    fs::rename(bare(&world), world.top.join("away.git"))?;
    let (code, said) = idea(&world, IDEA)?;
    assert!(
        code == Some(0) && said.contains("is kept and not sent: "),
        "{said}"
    );
    assert_eq!(calls(&world), "", "it asked GitHub");
    assert!(learn(&world, &[])?.1.contains("(not sent yet)"));
    fs::rename(world.top.join("away.git"), bare(&world))?;

    let slow = "sleep 40; git-upload-pack";
    git(&world.root, &["config", "remote.origin.uploadpack", slow])?;
    let start = Instant::now();
    let (code, said) = idea(&world, IDEA)?;
    assert!(
        code == Some(0) && said.contains("is kept and not sent: "),
        "{said}"
    );
    assert!(
        start.elapsed() < Duration::from_secs(20),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(calls(&world), "", "it asked GitHub");
    Ok(())
}

#[test]
fn the_switch_counts_on_the_base_that_the_default_branch_of_the_host_names() -> Tested {
    let world = reporting("report-develop", None)?;
    set(&world, true)?;
    git(&world.root, &["add", "-A"])?;
    git(&world.root, &["commit", "-q", "-m", "on"])?;
    git(&world.root, &["push", "-q", "origin", "work:develop"])?;
    let named = json!({"schema_version": 1, "base_branch": "develop"});
    write(&world.root, "hard-eng.json", &named.to_string())?;
    git(&world.root, &["commit", "-q", "-am", "base"])?;
    git(&world.root, &["push", "-q", "origin", "work:main"])?;
    let (code, said) = idea(&world, IDEA)?;
    assert!(code == Some(0) && said.contains(MADE), "{said}");
    Ok(())
}

#[test]
fn two_commands_at_the_same_time_make_one_issue() -> Tested {
    let world = reporting("report-two", Some(true))?;
    write(&world.top, "slow", "")?;
    let words = ["--general", IDEA, "--serves", "fast"];
    let first = learner(&world, &words)?
        .stdout(std::process::Stdio::null())
        .spawn()?;
    let start = Instant::now();
    while calls(&world).is_empty() && start.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let (code, said) = learn(&world, &words)?;
    assert!(code == Some(0) && said.contains("is on its way"), "{said}");
    assert!(first.wait_with_output()?.status.success());
    let sent = calls(&world);
    assert_eq!(sent.matches("--method POST").count(), 1, "{sent}");
    Ok(())
}

#[test]
fn github_gets_20_seconds_and_the_report_is_kept() -> Tested {
    let world = reporting("report-hung", Some(true))?;
    write(&world.top, "hung", "")?;
    let start = Instant::now();
    let (code, said) = idea(&world, IDEA)?;
    let why = "is kept and not sent: GitHub gave no answer in 20 seconds.";
    assert!(code == Some(0) && said.contains(why), "{said}");
    assert!(
        start.elapsed() < Duration::from_secs(50),
        "{:?}",
        start.elapsed()
    );
    assert!(learn(&world, &[])?.1.contains("(not sent yet)"));
    Ok(())
}

#[test]
fn a_turn_end_asks_git_for_the_switch_only_with_a_question() -> Tested {
    let world = reporting("report-cost", Some(true))?;
    let read = "show refs/remotes/origin/main:./hard-eng.json";
    let mut quiet = world.thread("quiet");
    quiet.fails(SLIP.0, SLIP.1)?;
    let cost = quiet.ends()?;
    assert!(
        !cost.git.iter().any(|call| call.ends_with(read)),
        "{:?}",
        cost.git
    );
    slipped(&world, &BEFORE)?;
    let mut thread = world.thread("three");
    thread.fails(SLIP.0, SLIP.1)?;
    thread.call("git push", "done", 0)?;
    let cost = thread.ends()?;
    assert!(cost.out.contains("--general"), "{}", cost.out);
    assert!(
        cost.git.iter().any(|call| call.ends_with(read)),
        "{:?}",
        cost.git
    );
    Ok(())
}

#[test]
fn the_15_questions_stand_in_the_rules_of_hard_eng_in_the_same_words() -> Tested {
    let rules = fs::read_to_string("RULES.md")?;
    let question = |line: &'_ str| {
        let (number, rest) = line.split_once(". ")?;
        number.parse::<u8>().ok()?;
        Some(rest.split_once(": ")?.0.to_owned())
    };
    let named: Vec<String> = rules.lines().filter_map(question).collect();
    assert_eq!(named, hard_eng::raised::QUALITIES);
    Ok(())
}
