mod scratch;
mod ws;

use hard_eng::record::{Evidence, Outcome};
use hard_eng::report::Location;
use hard_eng::rule_words;
use hard_eng::work::{LINE_BYTES, finding_line};
use std::error::Error;
use std::process::Output;
use ws::{Repo, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const LIST: &str = "packages/shared/src/list.ts";
const BAD: &str = "\nexport const   wide = 1;\nexport const loose: any = 1;\nexport const wrong: number = \"one\";\n";

fn place(file: &str, rule: Option<&str>, message: Option<&str>) -> Location {
    Location {
        file: file.into(),
        line: Some(7),
        rule: rule.map(str::to_owned),
        message: message.map(str::to_owned),
    }
}

fn say(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

#[test]
fn a_finding_line_holds_the_place_the_rule_the_message_and_the_job() {
    for (rule, message, wanted) in [
        (
            Some("r"),
            Some("It is old.\n  Use x."),
            "a.ts:7 r: It is old. Use x. (js-lint)",
        ),
        (Some("r"), None, "a.ts:7 r (js-lint)"),
        (None, Some("It is old."), "a.ts:7 It is old. (js-lint)"),
        (None, None, "a.ts:7 (js-lint)"),
        (
            Some("a sentence that says it all"),
            None,
            "a.ts:7 a sentence that says it all (js-lint)",
        ),
        (
            Some("fixed-waits-tests"),
            None,
            "a.ts:7 fixed-waits-tests: the test waits a fixed time. Wait for the event or the state that it needs (js-lint)",
        ),
        (
            Some("r"),
            Some("\u{1b}[31mred"),
            "a.ts:7 r: [31mred (js-lint)",
        ),
    ] {
        assert_eq!(
            finding_line("js-lint", &place("a.ts", rule, message)),
            wanted
        );
    }
    assert_eq!(
        finding_line("js-lint", &place("a  b\n.ts", None, None)),
        "a  b\\n.ts:7 (js-lint)"
    );
}

#[test]
fn a_finding_line_is_cut_at_its_limit_and_never_in_its_place() {
    for letter in ["x", "é", "🦀"] {
        for count in 60..620 {
            let message = letter.repeat(count);
            let line = finding_line("js-lint", &place("a.ts", Some("r"), Some(&message)));
            assert!(line.len() <= LINE_BYTES, "{line}");
            assert!(
                line.starts_with("a.ts:7 r: ") && line.ends_with(" (js-lint)"),
                "{line}"
            );
            let whole = "a.ts:7 r: ".len() + message.len() + " (js-lint)".len() <= LINE_BYTES;
            assert_eq!(line.contains(&message), whole, "{line}");
            assert_eq!(line.ends_with("... (js-lint)"), !whole, "{line}");
        }
    }
    let long = "a".repeat(700);
    let line = finding_line("js-lint", &place(&long, Some("rule"), Some("words")));
    assert_eq!(line, format!("{long}:7 (js-lint)"));
}

#[test]
fn a_path_of_any_length_that_fits_leaves_a_line_within_the_limit() {
    for length in 1..=588 {
        let file = "a".repeat(length);
        let line = finding_line("js-lint", &place(&file, Some("rule"), Some("words")));
        assert!(
            line.len() <= LINE_BYTES && line.starts_with(&file),
            "{line}"
        );
    }
}

#[test]
fn each_own_rule_has_words_that_fit_on_a_line() -> Fine {
    let ids = hard_eng::rules::Engine::embedded()?.ids();
    assert!(ids.len() > 30);
    for id in ids.iter().map(String::as_str).chain([
        "agent-text-size",
        "doc-link",
        "doc-not-named",
        "doc-removed-name",
        "events-not-named",
        "file-length",
        "functions-in-a-circle",
        "self-starting-function",
        "skill-form",
        "ui-faint-text",
        "ui-font-family",
        "switch-off",
        "unread-file",
        "unread-syntax",
        "unknown-changes",
    ]) {
        let words = rule_words::of(id).ok_or_else(|| format!("{id} has no words"))?;
        assert!(words.contains(". ") && words.len() < 150, "{id}: {words}");
    }
    assert_eq!(rule_words::of("no test reaches this line"), None);
    Ok(())
}

fn bad(name: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    repo.append(LIST, BAD)?;
    Ok(repo)
}

/// What a check puts into the conversation of an agent. A larger answer needs a reason, not a larger number.
#[test]
fn a_green_check_is_short_and_a_red_one_names_each_fault_once_and_whole() -> Fine {
    let repo = ready("short-size")?;
    repo.append(LIST, "\nexport const wide = 1;\n")?;
    let green = say(&repo.run("check")?);
    assert!(green.len() <= 700 && green.lines().count() <= 4, "{green}");
    repo.append(LIST, BAD.replace("wide", "tall").as_str())?;
    let red = repo.run("check")?;
    let said = say(&red);
    assert_eq!(red.status.code(), Some(1), "{said}");
    for fault in ["no-explicit-any", "TS2322: ", "not in the standard format"] {
        let lines = said.lines().filter(|line| line.contains(fault));
        assert_eq!(lines.count(), 1, "{fault}: {said}");
    }
    assert!(!said.contains("... ("), "a finding is cut: {said}");
    assert!(said.len() <= 1_500, "{} bytes: {said}", said.len());
    Ok(())
}

#[test]
fn a_failed_check_is_answered_again_with_the_same_text_and_no_tool_start() -> Fine {
    let repo = bad("short-repeat")?;
    let first = repo.run("check")?;
    assert_eq!(first.status.code(), Some(1), "{}", say(&first));
    let said = say(&first);
    for part in ["(js-format)", "(js-lint)", "(js-types)"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let told = ["memory booking", "disk walk", "result store"];
    assert!(!told.iter().any(|part| said.contains(part)), "{said}");
    let again = repo.run("check")?;
    assert_eq!((again.status.code(), say(&again)), (Some(1), said.clone()));
    assert!(ws::single_entry(&repo.records)?.is_some());
    let jobs = ["js-format", "js-lint", "js-types"];
    let records = repo.records(&jobs)?;
    for job in jobs {
        let record = &records[job];
        assert_eq!(record.result, Outcome::Failure, "{job}");
        assert!(
            matches!(record.evidence, Evidence::StoreHit { .. }),
            "{job}"
        );
    }
    let asked = repo.run_with_env("check", &[("HARD_ENG_STATS", "1")])?;
    let numbers = say(&asked);
    assert!(numbers.contains("disk walk: "), "{numbers}");
    assert!(
        !numbers.contains("memory booking: starts"),
        "a tool ran: {numbers}"
    );
    let rest: Vec<&str> = numbers
        .lines()
        .filter(|line| !told.iter().any(|part| line.contains(part)))
        .collect();
    assert_eq!(rest, said.lines().collect::<Vec<_>>());
    Ok(())
}

#[test]
fn a_kept_failure_ends_with_the_next_change_of_the_file() -> Fine {
    let repo = bad("short-repaired")?;
    assert_eq!(repo.run("check")?.status.code(), Some(1));
    repo.edit(LIST, |text| text.replace(BAD, "\nexport const wide = 1;\n"))?;
    let out = repo.run("check")?;
    assert!(out.status.success(), "{}", say(&out));
    repo.edit(LIST, |text| text.replace("\nexport const wide = 1;\n", BAD))?;
    assert_eq!(repo.run("check")?.status.code(), Some(1));
    Ok(())
}

#[test]
fn a_type_check_that_misses_a_file_runs_again() -> Fine {
    let repo = ready("short-missing")?;
    let numbers = [("HARD_ENG_STATS", "1")];
    for (line, code) in [
        ("export { gone } from \"./gone.ts\";", " TS2307: "),
        ("import \"./gone.ts\";", " TS2882: "),
        ("declare module \"./gone.ts\" {}", " TS2664: "),
    ] {
        repo.append(LIST, &format!("\n{line}\n"))?;
        for _ in 0..2 {
            let said = say(&repo.run_with_env("check", &numbers)?);
            assert!(said.contains(code), "{said}");
            if cfg!(target_os = "linux") {
                assert!(said.contains("memory booking: starts, js-types "), "{said}");
            }
        }
        repo.edit(LIST, |text| text.replace(&format!("\n{line}\n"), ""))?;
    }
    Ok(())
}

#[test]
fn a_failed_test_runs_again_because_its_result_can_change() -> Fine {
    let repo = ready("short-test")?;
    repo.edit("packages/shared/src/money.test.ts", |text| {
        text.replace("toBe(1234)", "toBe(1235)")
    })?;
    for _ in 0..2 {
        let out = repo.run_with_env("verify", &[("HARD_ENG_STATS", "1")])?;
        let said = say(&out);
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(said.contains("failed test: "), "{said}");
        if cfg!(target_os = "linux") {
            assert!(said.contains("memory booking: starts, js-test "), "{said}");
        }
    }
    Ok(())
}

#[test]
fn a_passed_verify_prints_the_same_text_from_the_store() -> Fine {
    let repo = ready("short-verify")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let first = repo.run("verify")?;
    assert!(first.status.success(), "{}", say(&first));
    assert_eq!(say(&first).lines().count(), 2, "{}", say(&first));
    assert_eq!(say(&repo.run("verify")?), say(&first));
    Ok(())
}

#[test]
fn a_store_that_cannot_be_written_is_told_without_a_request() -> Fine {
    let repo = ready("short-unwritable")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    repo.run("check")?;
    let store = repo.xdg.join("hard-eng/store");
    std::fs::remove_dir_all(&store)?;
    std::fs::write(&store, "no folder")?;
    let out = repo.run("verify")?;
    let said = say(&out);
    assert!(
        out.status.success() && said.contains("not stored ("),
        "{said}"
    );
    Ok(())
}
