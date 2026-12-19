mod scratch;
mod ws;

use hard_eng::record::Writer;
use std::error::Error;
use std::path::Path;
use ws::{ready, repo, text};

const GOOD: [(&str, &str); 6] = [
    ("GITHUB_ACTIONS", "true"),
    (
        "GITHUB_WORKFLOW_REF",
        "owner/name/.github/workflows/ci.yml@refs/pull/7/merge",
    ),
    ("GITHUB_RUN_ID", "9001"),
    ("GITHUB_RUN_ATTEMPT", "3"),
    ("GITHUB_SHA", "0123456789abcdef0123456789abcdef01234567"),
    ("GITHUB_REPOSITORY", "owner/name"),
];

fn with(name: &str, value: Option<&str>) -> Vec<(String, String)> {
    GOOD.iter()
        .filter(|(key, _)| *key != name)
        .map(|(key, text)| ((*key).to_owned(), (*text).to_owned()))
        .chain(value.map(|text| (name.to_owned(), text.to_owned())))
        .collect()
}

fn refused_naming(name: &str, value: Option<&str>) -> Result<(), Box<dyn Error>> {
    let repo = repo(
        &format!("origin-{name}-{}", value.unwrap_or("missing")),
        false,
    )?;
    let pairs = with(name, value);
    let borrowed: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(key, text)| (key.as_str(), text.as_str()))
        .collect();
    let out = repo.run_with_env("check", &borrowed)?;
    assert_eq!(out.status.code(), Some(1), "{name} {value:?}");
    let errors = text(&out.stderr);
    assert!(errors.contains(name), "{name} {value:?}: {errors}");
    assert!(
        !repo.records.exists() || std::fs::read_dir(&repo.records)?.next().is_none(),
        "{name} {value:?}: a record was written"
    );
    Ok(())
}

#[test]
fn a_run_in_github_actions_writes_the_workflow_run_and_attempt() -> Result<(), Box<dyn Error>> {
    let repo = ready("origin-actions")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport function negateCents(value: Cents): Cents {\n  return -value as Cents;\n}\n",
    )?;
    let out = repo.run_with_env("check", &GOOD)?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let records = repo.records(&["js-format", "js-lint", "switch-offs-added", "js-types"])?;
    assert_eq!(records.len(), 4);
    for record in records.values() {
        assert_eq!(
            record.writer,
            Writer::CiRun {
                workflow: ".github/workflows/ci.yml".into(),
                run_id: "9001".into(),
                attempt: 3,
            }
        );
    }
    Ok(())
}

#[test]
fn a_run_outside_github_actions_writes_the_developer_machine() -> Result<(), Box<dyn Error>> {
    let repo = ready("origin-developer")?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport function negateCents(value: Cents): Cents {\n  return -value as Cents;\n}\n",
    )?;
    let out = repo.run("check")?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let again = repo.run_with_env(
        "check",
        &[("GITHUB_ACTIONS", "false"), ("GITHUB_RUN_ID", "5")],
    )?;
    assert!(again.status.success(), "{}", text(&again.stderr));
    let records = repo.records(&["js-types"])?;
    assert_eq!(
        records.get("js-types").map(|record| &record.writer),
        Some(&Writer::DeveloperMachine {})
    );
    Ok(())
}

#[test]
fn a_missing_workflow_ref_is_refused_by_name() -> Result<(), Box<dyn Error>> {
    refused_naming("GITHUB_WORKFLOW_REF", None)
}

#[test]
fn a_workflow_ref_that_is_not_a_workflow_file_is_refused_by_name() -> Result<(), Box<dyn Error>> {
    for value in [
        "",
        "owner/name/ci.yml@refs/heads/main",
        "owner/name/.github/workflows/ci.yml",
        "owner/name/.github/workflows/@refs/heads/main",
        "owner/name/.github/workflows/../x.yml@refs/heads/main",
        "owner/.github/workflows/ci.yml@refs/heads/main",
    ] {
        refused_naming("GITHUB_WORKFLOW_REF", Some(value))?;
    }
    Ok(())
}

#[test]
fn a_run_id_that_is_missing_empty_or_not_digits_is_refused_by_name() -> Result<(), Box<dyn Error>> {
    for value in [None, Some(""), Some("12a"), Some("-1"), Some(" 7")] {
        refused_naming("GITHUB_RUN_ID", value)?;
    }
    Ok(())
}

#[test]
fn an_attempt_that_is_missing_zero_or_not_digits_is_refused_by_name() -> Result<(), Box<dyn Error>>
{
    for value in [
        None,
        Some(""),
        Some("0"),
        Some("00"),
        Some("x"),
        Some("1.5"),
    ] {
        refused_naming("GITHUB_RUN_ATTEMPT", value)?;
    }
    Ok(())
}

#[test]
fn a_commit_that_is_missing_or_malformed_is_refused_by_name() -> Result<(), Box<dyn Error>> {
    for value in [
        None,
        Some(""),
        Some("abc"),
        Some("ZZZZ456789abcdef0123456789abcdef01234567"),
    ] {
        refused_naming("GITHUB_SHA", value)?;
    }
    Ok(())
}

#[test]
fn a_value_of_the_actions_flag_that_is_neither_true_nor_false_is_refused_by_name()
-> Result<(), Box<dyn Error>> {
    refused_naming("GITHUB_ACTIONS", Some("1"))
}

#[test]
fn a_started_tool_sees_no_variable_of_the_host() {
    let command = hard_eng::work::tool_command(Path::new("/bin/true"), Path::new("."));
    let leaked: Vec<String> = command
        .get_envs()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .filter(|name| name.starts_with("GITHUB_") || name.starts_with("RUNNER_"))
        .collect();
    assert!(leaked.is_empty(), "{leaked:?}");
}
