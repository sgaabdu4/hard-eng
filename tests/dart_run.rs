mod own;
mod scratch;
mod support;

use hard_eng::dart_test::{self, Lines, Ran, Runner, Start};
use hard_eng::report::Outcome;
use scratch::scratch;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output};
use support::write;

const PASS: &str = include_str!("fixtures/dart/pass.jsonl");

type Fine = Result<(), Box<dyn Error>>;

struct Seen {
    words: Vec<String>,
    env: BTreeMap<String, String>,
    folder: Option<PathBuf>,
}

fn seen(command: &Command) -> Seen {
    let text = |value: &OsStr| value.to_str().unwrap_or("?").to_owned();
    Seen {
        words: std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(text)
            .collect(),
        env: command
            .get_envs()
            .filter_map(|(name, value)| Some((text(name), text(value?))))
            .collect(),
        folder: command.get_current_dir().map(Path::to_owned),
    }
}

fn done(code: i32, stdout: &str) -> Output {
    Output {
        status: ExitStatus::from_raw(code << 8),
        stdout: stdout.into(),
        stderr: b"said on stderr\n".to_vec(),
    }
}

fn package(case: &str) -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let root = scratch(case)?.canonicalize()?;
    write(&root, "app/.dart_tool/package_config.json", "{}")?;
    write(&root, "records/dart-test.report.jsonl", PASS)?;
    write(&root, "records/dart-test.lcov.info", "stale")?;
    Ok((root.join("app"), root.join("records")))
}

fn run(
    runner: Runner<'_>,
    package: &Path,
    out: &Path,
    tool: impl FnOnce(&Seen) -> io::Result<Output>,
) -> Result<Ran, hard_eng::work::CheckError> {
    let start = Start {
        runner,
        package,
        out,
        files: &[],
        workers: 3,
        coverage: true,
        together: false,
    };
    dart_test::run(&start, |command| tool(&seen(&command)))
}

fn outcome(ran: &Ran) -> Outcome {
    let root = Path::new("/work");
    dart_test::read(
        root,
        "app",
        (&ran.report, ran.lines),
        ran.code,
        &BTreeSet::new(),
    )
    .outcome
}

#[test]
fn dart_writes_the_report_and_the_coverage_to_the_records_folder() -> Fine {
    let (app, out) = package("dart-run-dart")?;
    let report = out.join("dart-test.report.jsonl");
    let lcov = out.join("dart-test.lcov.info");
    let mut started = None;
    let ran = run(Runner::Dart(Path::new("/sdk/dart")), &app, &out, |seen| {
        fs::write(&report, PASS)?;
        fs::write(&lcov, "SF:/work/app/lib/a.dart\n")?;
        started = Some((seen.words.clone(), seen.env.clone(), seen.folder.clone()));
        Ok(done(0, "All tests passed!\n"))
    })?;
    let (words, env, folder) = started.ok_or("not started")?;
    let path = |file: &Path| file.to_str().map(str::to_owned).ok_or("path");
    assert_eq!(
        words,
        [
            "/sdk/dart".to_owned(),
            "--suppress-analytics".into(),
            "test".into(),
            "--reporter=expanded".into(),
            format!("--file-reporter=json:{}", path(&report)?),
            "--branch-coverage".into(),
            format!("--coverage-path={}", path(&lcov)?),
            "--concurrency=3".into(),
        ]
    );
    assert_eq!(env.get("CI").map(String::as_str), Some("true"));
    assert_eq!(folder, Some(app));
    assert_eq!(outcome(&ran), Outcome::Pass);
    assert_eq!(ran.lines, Lines::Events);
    assert_eq!(
        ran.lcov.as_deref(),
        Some(b"SF:/work/app/lib/a.dart\n".as_slice())
    );
    assert_eq!(
        fs::read_to_string(out.join("dart-test.output.txt"))?,
        "All tests passed!\nsaid on stderr\n"
    );
    Ok(())
}

#[test]
fn the_package_cache_folder_of_the_machine_reaches_the_test_run() -> Fine {
    const CACHE: &str = "/caches/pub";
    if std::env::var_os("PUB_CACHE").as_deref() != Some(OsStr::new(CACHE)) {
        let name = "the_package_cache_folder_of_the_machine_reaches_the_test_run";
        let run = Command::new(std::env::current_exe()?)
            .args(["--exact", &own::name(module_path!(), name)])
            .env("PUB_CACHE", CACHE)
            .output()?;
        let text = String::from_utf8(run.stdout)?;
        assert!(text.contains("1 passed; 0 failed"), "{text}");
        return Ok(());
    }
    let (app, out) = package("dart-run-cache")?;
    let mut cache = None;
    run(Runner::Dart(Path::new("dart")), &app, &out, |seen| {
        cache = seen.env.get("PUB_CACHE").cloned();
        Ok(done(0, ""))
    })?;
    assert_eq!(cache.as_deref(), Some(CACHE));
    Ok(())
}

#[test]
fn a_report_of_an_earlier_run_is_never_read() -> Fine {
    let (app, out) = package("dart-run-stale")?;
    let ran = run(Runner::Dart(Path::new("dart")), &app, &out, |_| {
        Ok(done(0, ""))
    })?;
    assert!(ran.lcov.is_none());
    assert!(matches!(outcome(&ran), Outcome::Invalid(_)));
    Ok(())
}

#[test]
fn flutter_prints_the_report_and_is_started_without_a_package_fetch() -> Fine {
    let (app, out) = package("dart-run-flutter")?;
    let mut words = Vec::new();
    let ran = run(Runner::Flutter(Path::new("flutter")), &app, &out, |seen| {
        words = seen.words.clone();
        Ok(done(0, PASS))
    })?;
    let lcov = out.join("dart-test.lcov.info");
    assert_eq!(
        words,
        [
            "flutter".to_owned(),
            "--suppress-analytics".into(),
            "--no-version-check".into(),
            "test".into(),
            "--no-pub".into(),
            "--machine".into(),
            "--coverage".into(),
            "--branch-coverage".into(),
            format!("--coverage-path={}", lcov.to_str().ok_or("path")?),
            "--concurrency=3".into(),
        ]
    );
    assert_eq!(outcome(&ran), Outcome::Pass);
    assert_eq!(ran.lines, Lines::EventsAndText);
    Ok(())
}

#[test]
fn a_package_with_no_resolved_packages_or_a_tool_that_cannot_start_is_refused() -> Fine {
    let (app, out) = package("dart-run-refused")?;
    let gone = run(Runner::Dart(Path::new("dart")), &app, &out, |_| {
        Err(io::Error::from(io::ErrorKind::NotFound))
    });
    assert!(
        gone.err()
            .ok_or("accepted")?
            .0
            .starts_with("dart test cannot start")
    );
    fs::remove_dir_all(app.join(".dart_tool"))?;
    let mut started = false;
    let unresolved = run(Runner::Dart(Path::new("dart")), &app, &out, |_| {
        started = true;
        Ok(done(0, ""))
    });
    assert!(unresolved.err().ok_or("accepted")?.0.contains("pub get"));
    assert!(!started);
    Ok(())
}

#[test]
fn a_flutter_package_is_told_apart_from_a_dart_package() -> Fine {
    let root = scratch("dart-run-pubspec")?;
    let check = |text: &str| -> Result<_, Box<dyn Error>> {
        write(&root, "pubspec.yaml", text)?;
        Ok(dart_test::uses_flutter(&root))
    };
    for flutter in [
        "name: a\ndependencies:\n  flutter:\n    sdk: flutter\n",
        "name: a\ndev_dependencies:\n  flutter_test:\n    sdk: flutter\n",
    ] {
        assert!(check(flutter)??, "{flutter}");
    }
    for dart in [
        "name: a\n",
        "name: a\ndependencies:\n  flutter_lints: any\ndev_dependencies:\n  test: any\n",
    ] {
        assert!(!check(dart)??, "{dart}");
    }
    assert!(check("name: [\n")?.is_err());
    fs::remove_file(root.join("pubspec.yaml"))?;
    assert!(dart_test::uses_flutter(&root).is_err());
    Ok(())
}
