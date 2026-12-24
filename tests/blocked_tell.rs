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
         next: a person signs in to the provider\n"
    );
    Ok(())
}

#[test]
fn each_kind_of_model_stop_has_its_own_words() -> Tested {
    let mut seen = Vec::new();
    for (name, kind) in [
        ("tell-kind-a", Kind::Quota),
        ("tell-kind-b", Kind::SignIn),
        ("tell-kind-c", Kind::Connection),
        ("tell-kind-d", Kind::TimeOut),
        ("tell-kind-e", Kind::Silence),
    ] {
        let text = record(vec![model("two", kind)], &[("review", true)], &[])?;
        let told = told(&[&saved(name, &text)?])?;
        let first = told.out.lines().next().unwrap_or_default().to_owned();
        assert!(
            first.starts_with("blocked: review: provider two "),
            "{first}"
        );
        assert!(!seen.contains(&first), "{first} is said twice");
        seen.push(first);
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
    }
    Ok(())
}

#[test]
fn a_missing_file_and_wrong_words_tell_what_to_type() -> Tested {
    let none = scratch::scratch("tell-none")?.join("none.json");
    let missing = told(&[&none])?;
    assert_eq!(missing.code, Some(2));
    assert!(missing.err.contains("none.json"), "{}", missing.err);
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
