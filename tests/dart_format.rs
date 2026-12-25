mod scratch;
mod support;

use hard_eng::dart_format;
use hard_eng::report::{Location, Outcome};
use scratch::scratch;
use std::collections::BTreeMap;
use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output};
use support::write;

const GOOD: &str = r#"{"path":"lib/good.dart","source":"int a() => 1;\n","selection":{"offset":-1,"length":-1}}
"#;
const BAD: &str = r#"{"path":"lib/bad.dart","source":"int b() => 2;\n","selection":{"offset":-1,"length":-1}}
"#;
const CRLF: &str = r#"{"path":"lib/crlf.dart","source":"int d() => 4;\r\n","selection":{"offset":-1,"length":-1}}
"#;
const PARSE_ERROR: &str = "Could not format because the source could not be parsed:

line 1, column 8 of lib/bad.dart: Expected an identifier.
";

type Fine = Result<(), Box<dyn Error>>;

fn sources(files: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
    files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
        .collect()
}

fn unformatted(files: &[&str]) -> Outcome {
    Outcome::Findings {
        count: files.len(),
        locations: files
            .iter()
            .map(|file| Location {
                file: (*file).to_owned(),
                line: None,
                rule: Some("format".into()),
                message: Some("not in the standard format. Run `dart format` on it".into()),
            })
            .collect(),
    }
}

fn read(files: &[(&str, &str)], code: Option<i32>, stdout: &str, stderr: &str) -> Outcome {
    dart_format::read(&sources(files), code, stdout.as_bytes(), stderr.as_bytes())
}

fn invalid(outcome: Outcome) -> String {
    match outcome {
        Outcome::Invalid(why) => why,
        other => format!("not invalid: {other:?}"),
    }
}

#[test]
fn formatted_files_pass_with_their_line_ends_and_byte_order_mark() {
    let files = [
        ("lib/good.dart", "\u{feff}int a() => 1;\n"),
        ("lib/crlf.dart", "int d() => 4;\r\n"),
    ];
    let report = format!("{GOOD}{CRLF}");
    assert_eq!(read(&files, Some(0), &report, ""), Outcome::Pass);
}

#[test]
fn each_file_that_is_not_formatted_is_named() {
    let files = [
        ("lib/bad.dart", "int  b( ) =>  2 ;\n"),
        ("lib/crlf.dart", "int d() => 4;\r\n"),
        ("lib/good.dart", "int a() => 1;"),
    ];
    let report = format!("{BAD}{CRLF}{GOOD}");
    assert_eq!(
        read(&files, Some(0), &report, ""),
        unformatted(&["lib/bad.dart", "lib/good.dart"])
    );
}

#[test]
fn a_file_with_no_result_is_never_a_pass() {
    let files = [
        ("lib/bad.dart", "int b() => 2;\n"),
        ("lib/good.dart", "int a() => 1;\n"),
    ];
    assert_eq!(
        invalid(read(&files, Some(0), GOOD, "")),
        "dart format gave no result for lib/bad.dart"
    );
}

#[test]
fn a_report_that_names_another_file_or_one_file_twice_is_invalid() {
    let files = [("lib/good.dart", "int a() => 1;\n")];
    for report in [
        format!("{GOOD}{GOOD}"),
        format!("{GOOD}{BAD}"),
        format!("{GOOD}Formatted 1 file.\n"),
    ] {
        assert!(invalid(read(&files, Some(0), &report, "")).contains("cannot be read"));
    }
}

#[test]
fn a_file_that_cannot_be_parsed_or_a_run_with_no_exit_code_is_invalid() {
    let files = [("lib/bad.dart", "int c( => ;\n")];
    assert_eq!(
        invalid(read(&files, Some(65), "", PARSE_ERROR)),
        "dart format exited with code 65: Could not format because the source could not be parsed: line 1, column 8 of lib/bad.dart: Expected an identifier."
    );
    assert_eq!(
        invalid(read(&files, None, BAD, "")),
        "dart format ended with no exit code"
    );
}

#[test]
fn a_warning_about_the_settings_is_never_a_pass() {
    let files = [("lib/good.dart", "int a() => 1;\n")];
    let warning = "Warning: Package resolution error when reading \"analysis_options.yaml\"\n";
    assert!(
        invalid(read(&files, Some(0), GOOD, warning)).starts_with("dart format warned: Warning")
    );
}

fn project(case: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch(case)?;
    write(&root, ".dart_tool/package_config.json", "{}")?;
    write(&root, "lib/bad.dart", "int  b( ) =>  2 ;\n")?;
    Ok(root)
}

fn run(root: &Path, files: &[&str]) -> Result<(Outcome, Vec<String>), Box<dyn Error>> {
    let (outcome, started, _) = run_with(root, files, "")?;
    Ok((outcome, started))
}

type Heard = (Outcome, Vec<String>, Option<String>);

fn run_with(root: &Path, files: &[&str], stderr: &str) -> Result<Heard, Box<dyn Error>> {
    let files: Vec<String> = files.iter().map(|file| (*file).to_owned()).collect();
    let mut started = Vec::new();
    let (outcome, line) = dart_format::run(Path::new("/sdk/bin/dart"), root, &files, |command| {
        started = words(&command);
        Ok(Output {
            status: ExitStatus::from_raw(0),
            stdout: BAD.into(),
            stderr: stderr.into(),
        })
    })?;
    Ok((outcome, started, line))
}

fn words(command: &Command) -> Vec<String> {
    std::iter::once(command.get_program())
        .chain(command.get_args())
        .chain(command.get_current_dir().map(Path::as_os_str))
        .filter_map(OsStr::to_str)
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_start_asks_for_a_report_and_writes_no_file() -> Fine {
    let root = project("dart-format-run")?;
    let (outcome, started) = run(&root, &["lib/bad.dart"])?;
    assert_eq!(outcome, unformatted(&["lib/bad.dart"]));
    assert_eq!(
        started,
        [
            "/sdk/bin/dart",
            "--suppress-analytics",
            "format",
            "--output=json",
            "--",
            "lib/bad.dart",
            root.to_str().ok_or("path")?
        ]
    );
    assert_eq!(
        fs::read_to_string(root.join("lib/bad.dart"))?,
        "int  b( ) =>  2 ;\n"
    );
    Ok(())
}

#[test]
fn a_file_given_twice_is_formatted_and_named_once() -> Fine {
    let root = project("dart-format-twice")?;
    let once = run(&root, &["lib/bad.dart"])?;
    assert_eq!(once.0, unformatted(&["lib/bad.dart"]));
    assert_eq!(run(&root, &["lib/bad.dart", "lib/bad.dart"])?, once);
    Ok(())
}

#[test]
fn no_file_starts_nothing() -> Fine {
    let (outcome, started) = run(&project("dart-format-none")?, &[])?;
    assert_eq!(outcome, Outcome::Pass);
    assert!(started.is_empty());
    Ok(())
}

#[test]
fn a_file_that_is_not_there_or_has_no_resolved_packages_is_refused_by_name() -> Fine {
    let root = project("dart-format-refused")?;
    let missing = run(&root, &["lib/gone.dart"]).err().ok_or("accepted")?;
    assert!(missing.to_string().contains("lib/gone.dart"));
    fs::remove_dir_all(root.join(".dart_tool"))?;
    let unresolved = run(&root, &["lib/bad.dart"]).err().ok_or("accepted")?;
    assert!(unresolved.to_string().contains("dart pub get"));
    Ok(())
}

#[test]
fn an_include_that_a_package_cannot_resolve_stops_only_a_project_with_its_own_format() -> Fine {
    let root = scratch("dart-format-include")?;
    let made = hard_eng::work::tool_command(Path::new("git"), &root)
        .args(["init", "-q"])
        .arg(&root)
        .status()?;
    assert!(made.success());
    let list = r#"{"configVersion":2,"packages":[{"name":"top","rootUri":"../","packageUri":"lib/"},{"name":"kit","rootUri":"../kit","packageUri":"lib/"}]}"#;
    write(&root, "pubspec.yaml", "name: top\n")?;
    write(&root, ".dart_tool/package_config.json", list)?;
    write(&root, "lib/bad.dart", "int b() => 2;\n")?;
    let warning = "Warning: Package resolution error when reading \"analysis_options.yaml\" file for \"lib/bad.dart\":\nFailed to resolve package URI \"package:kit/a.yaml\" in include at \"/x/analysis_options.yaml\".\n";
    let run = |stderr: &str| run_with(&root, &["lib/bad.dart"], stderr);
    let include = "include: package:kit/a.yaml\n";
    write(&root, "analysis_options.yaml", include)?;
    write(&root, "kit/lib/a.yaml", "include: b.yaml\n")?;
    write(&root, "kit/lib/b.yaml", "linter:\n")?;
    let (outcome, _, line) = run(warning)?;
    assert_eq!(
        (outcome, line),
        (Outcome::Pass, None),
        "the settings are known"
    );
    let own = "formatter:\n  page_width: 100\n";
    write(&root, "kit/lib/b.yaml", own)?;
    let why = invalid(run(warning)?.0);
    assert!(
        why.contains("kit/lib/b.yaml has settings for the formatter"),
        "{why}"
    );
    write(&root, "kit/lib/b.yaml", "linter:\n")?;
    write(&root, "analysis_options.yaml", &format!("{include}{own}"))?;
    let why = invalid(run(warning)?.0);
    assert!(
        why.contains("analysis_options.yaml has settings for the formatter"),
        "{why}"
    );
    let other = include.replace("kit", "gone");
    write(&root, "analysis_options.yaml", &other)?;
    let (outcome, _, line) = run(warning)?;
    assert_eq!(outcome, Outcome::Pass);
    assert_eq!(
        line.ok_or("no line")?,
        "not judged by dart-format: settings for the formatter in package:gone/a.yaml, which cannot be resolved, so the standard format counts"
    );
    for more in [
        format!("{warning}Warning: other\n"),
        warning.replace("lib/bad", "lib/other"),
        warning.replace("Failed", "Then"),
    ] {
        let why = invalid(run(&more)?.0);
        assert!(why.starts_with("dart format warned: "), "{why}");
    }
    Ok(())
}
