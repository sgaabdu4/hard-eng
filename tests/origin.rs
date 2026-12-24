mod own;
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
        "\nexport function negateCents(value: Cents): Cents {\n  return -value;\n}\n",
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
        "\nexport function negateCents(value: Cents): Cents {\n  return -value;\n}\n",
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
        "owner/name/.github/workflows/ci.yml@",
        "owner/name/.github/workflows/ci.yaml@refs/heads/main",
        "owner/name/.github/workflows/other.yml@refs/heads/main",
        "owner/name/x/.github/workflows/ci.yml@refs/heads/main",
    ] {
        refused_naming("GITHUB_WORKFLOW_REF", Some(value))?;
    }
    Ok(())
}

#[test]
fn a_run_id_that_is_missing_empty_or_not_digits_is_refused_by_name() -> Result<(), Box<dyn Error>> {
    for value in [
        None,
        Some(""),
        Some("12a"),
        Some("-1"),
        Some(" 7"),
        Some("007"),
        Some("+7"),
    ] {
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
fn a_started_tool_sees_no_variable_of_the_host() -> Result<(), Box<dyn Error>> {
    if std::env::var_os("HARD_ENG_ENV_PROBE").is_some() {
        for (name, _) in std::env::vars_os() {
            println!("self:{}", name.as_encoded_bytes().escape_ascii());
        }
        let out =
            hard_eng::work::tool_command(Path::new("/usr/bin/env"), Path::new(".")).output()?;
        for line in out.stdout.split(|byte| *byte == b'\n') {
            let name = line.split(|byte| *byte == b'=').next().unwrap_or(&[]);
            println!("tool:{}", name.escape_ascii());
        }
        return Ok(());
    }
    let root = scratch::scratch("origin-git-env")?;
    let git_vars = [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
    ];
    let out = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            &own::name(
                module_path!(),
                "a_started_tool_sees_no_variable_of_the_host",
            ),
            "--nocapture",
            "--test-threads=1",
        ])
        .env("HARD_ENG_ENV_PROBE", "1")
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_TOKEN", "secret")
        .env("RUNNER_OS", "Linux")
        .envs(git_vars.map(|name| (name, &root)))
        .output()?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let report = text(&out.stdout);
    let lines: Vec<&str> = report.lines().collect();
    assert!(lines.contains(&"self:GITHUB_ACTIONS"), "{report}");
    assert!(lines.contains(&"self:GITHUB_TOKEN"), "{report}");
    for name in git_vars {
        assert!(report.contains(&format!("self:{name}\n")), "{report}");
    }
    assert!(lines.contains(&"tool:PATH"), "{report}");
    let leaked: Vec<&&str> = lines
        .iter()
        .filter(|line| {
            line.starts_with("tool:GITHUB_")
                || line.starts_with("tool:RUNNER_")
                || line.starts_with("tool:GIT_")
        })
        .collect();
    assert!(leaked.is_empty(), "{leaked:?}");
    Ok(())
}

#[test]
fn a_variable_that_is_not_valid_utf8_is_refused_by_name() -> Result<(), Box<dyn Error>> {
    use std::os::unix::ffi::OsStrExt;
    let repo = repo("origin-not-utf8", false)?;
    let bad = std::ffi::OsStr::from_bytes(b"12\xff");
    for name in ["GITHUB_RUN_ID", "GITHUB_WORKFLOW_REF", "GITHUB_ACTIONS"] {
        let mut command = ws::program()?;
        for (key, value) in GOOD {
            command.env(key, value);
        }
        let out = command
            .env(name, bad)
            .args(["check", "--base", &repo.base])
            .current_dir(&repo.root)
            .output()?;
        assert_eq!(out.status.code(), Some(1), "{name}");
        let errors = text(&out.stderr);
        assert!(errors.contains(name), "{name}: {errors}");
        assert!(errors.contains("not valid UTF-8"), "{name}: {errors}");
        assert!(errors.contains("\\xff"), "{name}: {errors}");
    }
    Ok(())
}

#[test]
fn a_workflow_ref_with_a_multi_byte_character_is_refused_by_name_with_no_panic_and_no_records()
-> Result<(), Box<dyn Error>> {
    let repo = repo("origin-multi-byte", false)?;
    for (number, value) in [
        "a/ré/.github/workflows/a.yml@refs/heads/main",
        "a/b/.github/workflows/cí.yml@refs/heads/main",
        "é/b/.github/workflows/ci.yml@refs/heads/main",
    ]
    .into_iter()
    .enumerate()
    {
        let records = repo
            .root
            .join(format!("../origin-multi-byte-records-{number}"));
        let mut command = ws::program()?;
        for (key, text) in GOOD {
            command.env(key, text);
        }
        let out = command
            .env("GITHUB_WORKFLOW_REF", value)
            .args(["check", "--base", &repo.base, "--records"])
            .arg(&records)
            .current_dir(&repo.root)
            .output()?;
        let errors = text(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{value}: {errors}");
        assert!(!errors.contains("panicked"), "{value}: {errors}");
        assert!(errors.contains("GITHUB_WORKFLOW_REF"), "{value}: {errors}");
        assert!(!records.exists(), "{value}");
    }
    Ok(())
}

#[test]
fn each_fixture_test_names_the_setup_step_when_bun_is_missing() -> Result<(), Box<dyn Error>> {
    let empty = scratch::scratch("origin-no-bun")?;
    let out = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            &own::name(
                module_path!(),
                "a_run_in_github_actions_writes_the_workflow_run_and_attempt",
            ),
            &own::name(
                module_path!(),
                "a_run_outside_github_actions_writes_the_developer_machine",
            ),
        ])
        .env("HARD_ENG_TEST_DATA_HOME", &empty)
        .output()?;
    let said = text(&out.stdout);
    assert_eq!(out.status.code(), Some(101), "{said}");
    assert!(said.contains("0 passed; 2 failed"), "{said}");
    let step = "Error: \"bun is not installed: run `hard-eng tools install`, then `bun install --frozen-lockfile` in tests/fixtures/ts-workspace\"";
    assert_eq!(said.matches(step).count(), 2, "{said}");
    Ok(())
}
