mod command;
mod scratch;

use hard_eng::blocked::{Blocked, Cause, Done, Facts, Kind, Known, Left};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;

struct Told {
    code: Option<i32>,
    out: String,
    err: String,
}

fn told(words: &[&Path]) -> Result<Told, Box<dyn Error>> {
    let out = command::program()?.arg("blocked").args(words).output()?;
    Ok(Told {
        code: out.status.code(),
        out: String::from_utf8(out.stdout)?,
        err: String::from_utf8(out.stderr)?,
    })
}

fn record(
    causes: Vec<Cause>,
    left: &[(&str, bool)],
    done: &[&str],
) -> Result<String, Box<dyn Error>> {
    let names = |names: &[&str]| {
        names
            .iter()
            .map(|name| String::from(*name))
            .collect::<Vec<_>>()
    };
    let facts = Facts {
        causes,
        tree: "1".repeat(40),
        base: "2".repeat(40),
        settings: "3".repeat(64),
        done: done
            .iter()
            .map(|job| Done {
                job: String::from(*job),
                inputs: "4".repeat(64),
            })
            .collect(),
        left: left
            .iter()
            .map(|(job, needs_blocked)| Left {
                job: String::from(*job),
                needs_blocked: *needs_blocked,
            })
            .collect(),
    };
    let known = Known {
        approved: &names(&["one", "two"]),
        jobs: &names(&["lint", "types", "test", "review", "docs"]),
    };
    Ok(Blocked::new(facts, &known)?.to_json()?)
}

fn saved(name: &str, text: &str) -> Result<PathBuf, Box<dyn Error>> {
    let file = scratch::scratch(name)?.join("record.json");
    fs::write(&file, text)?;
    Ok(file)
}

fn model(provider: &str, kind: Kind) -> Cause {
    Cause::Model {
        job: "review".into(),
        provider: provider.into(),
        kind,
    }
}

#[test]
fn a_stopped_run_is_told_with_its_cause_and_next_action() -> Tested {
    let text = record(
        vec![model("one", Kind::Quota)],
        &[("review", true), ("docs", false)],
        &["lint", "types"],
    )?;
    let told = told(&[&saved("tell-quota", &text)?])?;
    assert_eq!(told.code, Some(1), "{}", told.err);
    assert_eq!(
        told.out,
        "blocked: review: provider one has no quota left\n\
         done: lint, types\n\
         can run now: docs\n\
         waits: review\n\
         next: run the jobs that can run now\n\
         next: the agent app waits, or chooses another approved provider\n"
    );
    Ok(())
}

#[test]
fn each_cause_names_its_own_step_and_the_step_of_a_person_stands_first() -> Tested {
    let text = record(
        vec![
            Cause::RunnerStopped { job: "test".into() },
            model("one", Kind::SignIn),
        ],
        &[("review", true), ("test", true)],
        &[],
    )?;
    let told = told(&[&saved("tell-two", &text)?])?;
    assert_eq!(told.code, Some(1), "{}", told.err);
    assert_eq!(
        told.out,
        "blocked: test: its runner stopped\n\
         blocked: review: provider one is not signed in\n\
         waits: review, test\n\
         next: a person starts the runner\n\
         next: a person signs in to provider one\n"
    );
    Ok(())
}

#[test]
fn a_step_to_sign_in_names_each_provider_that_needs_it() -> Tested {
    let text = record(
        vec![model("one", Kind::SignIn), model("two", Kind::SignIn)],
        &[("review", true)],
        &[],
    )?;
    let told = told(&[&saved("tell-sign-in", &text)?])?;
    assert!(
        told.out
            .ends_with("next: a person signs in to provider one, two\n"),
        "{}",
        told.out
    );
    Ok(())
}

#[test]
fn each_kind_of_model_stop_has_its_own_words() -> Tested {
    for (name, kind, words) in [
        ("tell-kind-a", Kind::Quota, "has no quota left"),
        ("tell-kind-b", Kind::SignIn, "is not signed in"),
        ("tell-kind-c", Kind::Connection, "cannot be reached"),
        (
            "tell-kind-d",
            Kind::TimeOut,
            "took longer than its time limit",
        ),
        ("tell-kind-e", Kind::Silence, "gave no answer"),
    ] {
        let text = record(vec![model("two", kind)], &[("review", true)], &[])?;
        let told = told(&[&saved(name, &text)?])?;
        assert_eq!(
            told.out.lines().next(),
            Some(format!("blocked: review: provider two {words}").as_str())
        );
    }
    Ok(())
}

#[test]
fn a_full_output_ends_with_the_promised_code_and_no_panic() -> Tested {
    let text = record(vec![model("one", Kind::Quota)], &[("review", true)], &[])?;
    let out = command::program()?
        .arg("blocked")
        .arg(saved("tell-full", &text)?)
        .stdout(fs::OpenOptions::new().write(true).open("/dev/full")?)
        .output()?;
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(String::from_utf8(out.stderr)?, "");
    Ok(())
}

#[test]
fn a_file_that_is_no_regular_file_or_is_too_large_is_refused() -> Tested {
    let folder = scratch::scratch("tell-kinds")?;
    let large = folder.join("large.json");
    fs::File::create(&large)?.set_len(17 * 1024 * 1024)?;
    for (file, words) in [
        (Path::new("/dev/zero"), "is not a regular file"),
        (large.as_path(), "is larger than 16 MiB"),
    ] {
        let told = told(&[file])?;
        assert_eq!(told.code, Some(2), "{}", told.out);
        assert!(told.err.contains(words), "{}", told.err);
    }
    Ok(())
}

#[test]
fn a_record_that_cannot_be_trusted_is_refused_and_tells_no_step() -> Tested {
    let good = record(vec![model("one", Kind::Quota)], &[("review", true)], &[])?;
    let other_step = good
        .replace("wait_or_choose", "start_runner")
        .replace("agent_app", "person");
    let planted = [
        ("tell-other-step", other_step, "`next`"),
        ("tell-empty", String::new(), "not one JSON object"),
        (
            "tell-extra",
            good.replacen('{', "{\"note\":\"x\",", 1),
            "unknown field",
        ),
        ("tell-cut", good.replace(&"1".repeat(40), "1"), "`tree`"),
    ];
    for (name, text, words) in planted {
        let told = told(&[&saved(name, &text)?])?;
        assert_eq!(told.code, Some(2), "{name}: {}", told.out);
        assert_eq!(told.out, "", "{name}");
        assert!(told.err.contains(words), "{name}: {}", told.err);
        assert!(told.err.contains("record.json"), "{name}: {}", told.err);
    }
    Ok(())
}

#[test]
fn a_missing_file_and_wrong_words_tell_what_to_type() -> Tested {
    let none = scratch::scratch("tell-none")?.join("none.json");
    let missing = told(&[&none])?;
    assert_eq!(missing.code, Some(2));
    assert!(missing.err.contains("none.json"), "{}", missing.err);
    let odd = told(&[&none.with_file_name("a\u{1b}[31m\nblocked: b")])?;
    assert_eq!(odd.err.lines().count(), 1, "{:?}", odd.err);
    assert!(!odd.err.contains('\u{1b}'), "{:?}", odd.err);
    for words in [
        &[none.as_path(), none.as_path()][..],
        &[Path::new("--all")][..],
    ] {
        let told = told(words)?;
        assert_eq!(told.code, Some(2));
        let usage = "usage: hard-eng blocked <record file> | blocked ";
        assert!(told.err.starts_with(usage), "{}", told.err);
    }
    Ok(())
}
