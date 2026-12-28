//! What helps every repository becomes a report for Hard Eng that names nothing private.

use super::super::Tested;
use super::super::support::write;
use super::super::ws::{git, program, text};
use super::lessons::{BEFORE, asked};
use super::{World, slipped, world};
use serde_json::json;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;

const MADE: &str = "https://github.com/sgaabdu4/hard-eng/issues/7";
const WIDER: &str =
    "The check names a field that a command does not know, before the command runs.";

/// A project with a remote whose base branch holds the setting, and a stand-in for `gh`.
fn reporting(name: &str, landed: Option<bool>) -> Result<World, Box<dyn Error>> {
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
    let gh = "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$GH_PLACE/calls\"\n[ ! -e \"$GH_PLACE/broken\" ] || exit 1\ncase \"$*\" in\n*POST*) echo '{\"number\":7,\"html_url\":\"MADE\"}' ;;\n*) cat \"$GH_PLACE/found\" ;;\nesac\n";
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

fn learn(world: &World, words: &[&str]) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let path = std::env::var("PATH")?;
    let bin = world.top.join("bin");
    let out = program()?
        .arg("learn")
        .args(words)
        .current_dir(&world.root)
        .env("XDG_DATA_HOME", &world.data)
        .env("GH_PLACE", &world.top)
        .env(
            "PATH",
            format!("{}:{path}", hard_eng::git::path_text(&bin)?),
        )
        .output()?;
    Ok((out.status.code(), text(&out.stdout) + &text(&out.stderr)))
}

fn idea(world: &World, words: &str) -> Result<(Option<i32>, String), Box<dyn Error>> {
    learn(world, &["--general", words, "--serves", "fast"])
}

fn calls(world: &World) -> String {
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
    write(&world.root, "tests/a.test.ts", "one\n")?;
    let by = ["--lesson", &id, "--by", "tests/a.test.ts"];
    let here = ["--only-here", "The rules of its price list."];
    let (code, said) = learn(&world, &[&by[..], &here].concat())?;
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
    for landed in [None, Some(false), Some(true)] {
        let world = reporting(&format!("report-off-{landed:?}"), landed)?;
        if landed == Some(true) {
            // The base turned it off, and this branch is older.
            set(&world, false)?;
            git(&world.root, &["commit", "-q", "-am", "off"])?;
            git(&world.root, &["push", "-q", "origin", "work:main"])?;
            git(&world.root, &["reset", "-q", "--hard", "HEAD~1"])?;
        }
        set(&world, true)?;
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
            "hospital leeds login",
        ),
        ("The check is slow since sarah was removed.", "sarah"),
        (
            "The key is qwxzkvtrplmnbghjsdfw in the check.",
            "qwxzkvtrplmnbghjsdfw",
        ),
        (
            "The person to call is on 0151 234 56 789.",
            "more than 8 digits",
        ),
        ("The batch check runs two times.", "batch"),
        ("The check reads src/pay and is slow.", "src/pay"),
        ("The check calls loadStock and is slow.", "loadStock"),
        ("Ask @next about the slow check.", "@next"),
        ("The check says `total` two times.", "`total`"),
        ("The check of Zürich is slow.", "Zürich"),
        ("Read [the page](test) of the check.", "[the page](test)"),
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
        "Caching the type check saves 9 seconds, and Windows paths don't break it.",
        "TypeScript and Python checks can start together, because neither reads what the other writes.",
    ] {
        let (code, said) = idea(&world, words)?;
        assert!(code == Some(0) && said.contains(MADE), "{said}");
    }
    let sent = calls(&world);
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
