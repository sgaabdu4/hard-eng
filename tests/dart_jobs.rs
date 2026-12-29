//! `check` and `verify` with Dart packages, through the real command and a stand-in for the Dart SDK.

mod command;
mod dart_sdk;
mod scratch;
mod support;

use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use support::write;

type Fine = Result<(), Box<dyn Error>>;
type Named<'a> = &'a [(&'a str, &'a str)];

const CONFIG: &str =
    r#"{"configVersion":2,"packages":[{"name":"own","rootUri":"../","packageUri":"lib/"}]}"#;
const CODE: &str = "int a() {\n  return 1;\n}\n";
/// It can read any file, so each change starts it.
const TEST: &str = "import 'dart:io';\nvoid main() {}\n";
/// Each start of the analyzer or of the tests is written down with its folder.
const SDK: &str = r#"part=$(basename "$PWD")
case " $* " in *" test/performance/"*) part=$part.alone ;; esac
echo "$2 $part" >> "$HOME/starts"
echo "$*" > "$HOME/words.$part"
if [ "$2" = analyze ]; then
  cat "$HOME/answer"
  exit 0
fi
case "$1" in --packages=*)
  grep -q broken lib/i18n/en.i18n.json && { echo "File: lib/i18n/en.i18n.json" >&2; exit 255; }
  { echo "/// Built on $(date +%N)"; cat lib/i18n/*.i18n.json; } > lib/i18n/strings.g.dart
  # With this setting the tool formats, and the formatter asks for the language version around the file.
  grep -qs '^format:' slang.yaml && { grep -os '"languageVersion":"[^"]*"' .dart_tool/package_config.json || echo newest; } >> lib/i18n/strings.g.dart
  exit 0 ;;
esac
mkdir -p .dart_tool/test .dart_tool/pub/bin .dart_tool/hooks_runner/own
date +%N > .dart_tool/hooks_runner/own/.lock
date +%N > .dart_tool/test/incremental_kernel
date +%N > .dart_tool/pub/bin/stamp
for word in "$@"; do
  case "$word" in
    --file-reporter=json:*) cat "$HOME/report.$part" > "${word#*json:}" ;;
    --coverage-path=*) cat "$HOME/lcov.$part" > "${word#*=}" 2> /dev/null ;;
  esac
done
grep -q '"success":true' "$HOME/report.$part" || exit 1
"#;

struct Project {
    root: PathBuf,
    base: String,
}

fn text(out: &Output) -> Result<String, Box<dyn Error>> {
    let (said, told) = (out.stdout.clone(), out.stderr.clone());
    Ok(String::from_utf8(said)? + &String::from_utf8(told)?)
}

fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let own = ["-c", "user.name=fixture"];
    let mail = ["-c", "user.email=fixture@example.invalid"];
    let out = hard_eng::work::tool_command(Path::new("git"), root)
        .args(own)
        .args(mail)
        .args(args)
        .output()?;
    assert!(out.status.success(), "git {args:?}: {}", text(&out)?);
    Ok(text(&out)?.trim().to_owned())
}

impl Project {
    /// `base` is committed and `edits` are not. Each package gets a resolved package list.
    fn new(name: &str, base: Named, edits: Named) -> Result<Self, Box<dyn Error>> {
        let top = scratch::scratch(name)?;
        let mut project = Self {
            root: top.join("project"),
            base: String::new(),
        };
        let root = &project.root;
        fs::create_dir_all(root)?;
        git(root, &["init", "-q"])?;
        write(
            root,
            ".gitignore",
            ".dart_tool/\nios/.symlinks/\nios/Pods/\n",
        )?;
        for (file, content) in base {
            write(root, file, content)?;
        }
        git(root, &["add", "-A"])?;
        git(root, &["commit", "-q", "-m", "base"])?;
        project.base = git(root, &["rev-parse", "HEAD"])?;
        for (file, content) in edits {
            write(root, file, content)?;
        }
        for (file, _) in base.iter().chain(edits) {
            if let Some(dir) = file.strip_suffix("pubspec.yaml") {
                write(
                    root,
                    &format!("{dir}.dart_tool/package_config.json"),
                    CONFIG,
                )?;
            }
        }
        write(&top, "home/answer", r#"{"version":1,"diagnostics":[]}"#)?;
        write(&top, "home/starts", "")?;
        write(&top, "sdk/version", "3.14.1")?;
        dart_sdk::dart(&top.join("sdk/bin/dart"), SDK)?;
        Ok(project)
    }

    fn home(&self) -> std::path::PathBuf {
        self.root.with_file_name("home")
    }

    /// What the tests of the package in `folder` report. `files` holds the test files with a space between two.
    fn tests(&self, folder: &str, files: &str, is_pass: bool, lcov: &str) -> Fine {
        let result = if is_pass { "success" } else { "failure" };
        let files: Vec<&str> = files.split(' ').collect();
        let mut lines = vec![
            r#"{"protocolVersion":"0.1.2","runnerVersion":"1.34.0","pid":1,"type":"start","time":0}"#.to_owned(),
            format!(r#"{{"count":{},"time":1,"type":"allSuites"}}"#, files.len()),
        ];
        for (suite, file) in files.iter().enumerate() {
            let (group, test) = (100 + suite, 200 + suite);
            lines.push(format!(r#"{{"suite":{{"id":{suite},"platform":"vm","path":"{file}"}},"type":"suite","time":0}}"#));
            lines.push(format!(r#"{{"group":{{"id":{group},"suiteID":{suite},"parentID":null,"name":"","testCount":1,"line":null,"column":null,"url":null}},"type":"group","time":1}}"#));
            lines.push(format!(r#"{{"test":{{"id":{test},"name":"adds","suiteID":{suite},"groupIDs":[{group}],"line":1,"column":1,"url":null}},"type":"testStart","time":1}}"#));
            if !is_pass {
                lines.push(format!(r#"{{"testID":{test},"error":"Expected: 2","stackTrace":"","isFailure":true,"type":"error","time":2}}"#));
            }
            lines.push(format!(
                r#"{{"testID":{test},"result":"{result}","skipped":false,"hidden":false,"retried":false,"type":"testDone","time":2}}"#
            ));
        }
        lines.push(format!(r#"{{"success":{is_pass},"type":"done","time":3}}"#));
        let home = self.home();
        write(
            &home,
            &format!("report.{folder}"),
            &(lines.join("\n") + "\n"),
        )?;
        write(&home, &format!("lcov.{folder}"), lcov)
    }

    fn run(&self, command: &str, code: i32) -> Result<String, Box<dyn Error>> {
        let mut program = self.program()?;
        program.args([command, "--base", &self.base]);
        if command != "format" {
            let records = self.root.with_file_name("records");
            program.arg("--records").arg(records);
        }
        let out = program.output()?;
        let said = text(&out)?;
        assert_eq!(out.status.code(), Some(code), "{command}: {said}");
        Ok(said)
    }

    /// The program with the stand-in for the SDK, and a home and data folder of its own.
    fn program(&self) -> Result<Command, Box<dyn Error>> {
        let sdk = self.root.with_file_name("sdk");
        let home = self.home();
        let home = hard_eng::git::path_text(&home)?;
        let sdk = hard_eng::git::path_text(&sdk)?;
        let path = format!("{sdk}/bin:{home}/bin:/usr/bin:/bin");
        let xdg = self.root.with_file_name("xdg");
        if !xdg.exists() {
            command::link_tree(&command::bun_dir()?, &xdg.join("hard-eng/tools/bun"))?;
        }
        let mut program = command::program()?;
        program
            .env("PATH", path)
            .env("HOME", home)
            .env("XDG_DATA_HOME", xdg)
            .current_dir(&self.root);
        Ok(program)
    }

    /// What the pre-push hook says about `HEAD`, with the results in the data folder.
    fn push(&self) -> Result<(bool, String), Box<dyn Error>> {
        let head = git(&self.root, &["rev-parse", "HEAD"])?;
        let mut child = self
            .program()?
            .args(["push", "origin", "../origin.git"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let none = "0".repeat(40);
        let line = format!("HEAD {head} refs/heads/next {none}\n");
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        stdin.write_all(line.as_bytes())?;
        drop(stdin);
        let out = child.wait_with_output()?;
        Ok((out.status.success(), text(&out)?))
    }

    /// The starts since the last call.
    fn starts(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let place = self.home().join("starts");
        let said = fs::read_to_string(&place)?;
        fs::write(place, "")?;
        Ok(said.lines().map(str::to_owned).collect())
    }

    fn jobs(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let out = command::program()?
            .args(["jobs", "--base", &self.base])
            .current_dir(&self.root)
            .output()?;
        let value: serde_json::Value = serde_json::from_slice(&out.stdout)?;
        let all = value["jobs"].as_array().ok_or("jobs")?;
        let names = all.iter().filter_map(|item| item["job"].as_str());
        Ok(names
            .filter(|job| job.starts_with("dart-"))
            .map(str::to_owned)
            .collect())
    }
}

const ALL_JOBS: [&str; 5] = [
    "dart-analyze",
    "dart-format",
    "dart-dead-code",
    "dart-test",
    "dart-lines-covered",
];
const APP: Named = &[
    ("pubspec.yaml", "name: own\n"),
    ("lib/a.dart", "int a() => 0;\n"),
    ("test/a_test.dart", TEST),
];
const COVERED: &str = "SF:lib/a.dart\nDA:1,1\nDA:2,1\nend_of_record\n";

#[test]
fn a_failing_dart_test_stops_verify_and_a_pass_is_answered_again() -> Fine {
    let project = Project::new("dart-jobs-test", APP, &[("lib/a.dart", CODE)])?;
    assert_eq!(project.jobs()?, ALL_JOBS);
    project.tests("project", "test/a_test.dart", false, COVERED)?;
    for _ in 0..2 {
        let said = project.run("verify", 1)?;
        assert!(
            said.contains("test/a_test.dart")
                && said.contains("test failed: adds: Expected: 2 (dart-test)"),
            "{said}"
        );
        assert!(said.contains(" 1 failed: dart-test"), "{said}");
        assert_eq!(project.starts()?, ["test project"], "a failure runs again");
    }
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    let said = project.run("verify", 0)?;
    assert!(
        said.contains("(2 jobs, 1 test files, 1 packages)"),
        "{said}"
    );
    assert_eq!(project.starts()?, ["test project"]);
    project.run("verify", 0)?;
    assert!(
        project.starts()?.is_empty(),
        "the test tool wrote only its own files"
    );
    project.run("check", 0)?;
    assert_eq!(project.starts()?, ["analyze project"]);
    let said = project.run("verify", 0)?;
    assert!(said.contains(" 0 failed, 0 owed"), "{said}");
    write(&project.root, "assets/a.json", "{}")?;
    project.run("verify", 0)?;
    assert_eq!(
        project.starts()?,
        ["test project"],
        "a test can read any file"
    );
    Ok(())
}

#[test]
fn a_changed_dart_line_needs_a_test_that_reaches_it_and_a_generated_one_does_not() -> Fine {
    let made = "// GENERATED CODE - DO NOT MODIFY BY HAND\n\nint b() {\n  return 2;\n}\n";
    let edits = [("lib/a.dart", CODE), ("lib/b.g.dart", made)];
    let project = Project::new("dart-jobs-covered", APP, &edits)?;
    let missed = "SF:lib/a.dart\nDA:1,1\nDA:2,0\nend_of_record\n";
    project.tests("project", "test/a_test.dart", true, missed)?;
    let said = project.run("verify", 1)?;
    assert!(
        said.contains("lib/a.dart:2 no test reaches this line (dart-lines-covered)"),
        "{said}"
    );
    assert!(!said.contains("b.g.dart"), "{said}");
    project.run("verify", 1)?;
    assert_eq!(project.starts()?.len(), 1, "the passed tests are kept");
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    write(&project.root, "note.txt", "")?;
    project.run("verify", 0)?;
    Ok(())
}

#[test]
fn dart_beside_a_package_json_and_in_folders_is_analyzed_formatted_and_tested() -> Fine {
    let base = [
        ("package.json", "{\"private\": true}\n"),
        ("one/pubspec.yaml", "name: one\n"),
        ("two/pubspec.yaml", "name: two\n"),
        ("two/test/a_test.dart", TEST),
    ];
    let edits = [
        ("one/lib/a.dart", "int a = 1 ;\n"),
        ("two/lib/b.dart", CODE),
        ("loose/c.dart", CODE),
    ];
    let project = Project::new("dart-jobs-beside", &base, &edits)?;
    let said = project.run("check", 1)?;
    assert!(
        said.contains("one/lib/a.dart format: not in the standard format"),
        "{said}"
    );
    assert!(said.contains("The format findings are fixed by: hard-eng format"));
    assert!(
        said.contains("types or tests: Dart, 1 changed file, first loose/c.dart"),
        "{said}"
    );
    let mut starts = project.starts()?;
    starts.sort();
    assert_eq!(starts, ["analyze one", "analyze two"]);
    let finding = r#"{"version":1,"diagnostics":[{"code":"unused","location":{"file":"PLACE","range":{"start":{"offset":0,"line":1},"end":{"offset":1}}}}]}"#;
    let place = project.root.join("two/lib/b.dart");
    let place = hard_eng::git::path_text(&place)?;
    write(&project.home(), "answer", &finding.replace("PLACE", place))?;
    write(&project.root, "one/lib/a.dart", "int a = 1;\n")?;
    let said = project.run("check", 1)?;
    assert!(
        said.contains("two/lib/b.dart:1 unused (dart-analyze)"),
        "{said}"
    );
    Ok(())
}

#[test]
fn only_the_changed_dart_package_and_those_that_need_it_are_tested() -> Fine {
    let base = [
        ("core/pubspec.yaml", "name: core\n"),
        ("core/lib/a.dart", "int a() => 0;\n"),
        ("core/test/a_test.dart", TEST),
        (
            "app/pubspec.yaml",
            "name: app\ndependencies: {core: {path: ../core}}\n",
        ),
        ("app/test/a_test.dart", TEST),
        ("other/pubspec.yaml", "name: other\n"),
        ("other/test/a_test.dart", TEST),
        ("core/test/fixtures/bad/pubspec.yaml", ": not yaml ["),
        ("core/test/fixtures/bad/test/b_test.dart", "broken"),
    ];
    let project = Project::new("dart-jobs-picked", &base, &[("core/lib/a.dart", CODE)])?;
    project.tests("core", "test/a_test.dart", true, COVERED)?;
    project.tests("app", "test/a_test.dart", true, "")?;
    project.run("verify", 0)?;
    assert_eq!(project.starts()?, ["test app", "test core"]);
    write(&project.root, "analysis_options.yaml", "linter:\n")?;
    project.tests("other", "test/a_test.dart", true, "")?;
    project.run("verify", 0)?;
    assert_eq!(
        project.starts()?,
        ["test app", "test core", "test other"],
        "settings above count for all"
    );
    Ok(())
}

#[test]
fn a_dart_package_that_loses_its_tests_or_its_manifest_stops() -> Fine {
    let base = [
        ("one/pubspec.yaml", "name: one\n"),
        ("one/test/a_test.dart", TEST),
    ];
    let project = Project::new("dart-jobs-lost", &base, &[])?;
    let root = &project.root;
    fs::remove_file(root.join("one/test/a_test.dart"))?;
    let said = project.run("verify", 1)?;
    assert!(
        said.contains("one/pubspec.yaml this package had test files at the base and has none now"),
        "{said}"
    );
    write(root, "one/test/a_test.dart", TEST)?;
    fs::remove_file(root.join("one/pubspec.yaml"))?;
    for command in ["check", "verify"] {
        let said = project.run(command, 1)?;
        assert!(
            said.contains(
                "the folder one is no longer a Dart package, but one/test/a_test.dart remains"
            ),
            "{said}"
        );
    }
    Ok(())
}

#[test]
fn a_manifest_in_the_test_folder_hides_no_test() -> Fine {
    let edits = [("test/pubspec.yaml", "name: harness\n")];
    let project = Project::new("dart-jobs-harness", APP, &edits)?;
    project.tests("project", "test/a_test.dart", false, "")?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("test failed: adds"), "{said}");
    assert_eq!(project.starts()?, ["test project"]);
    let inner = [
        ("pubspec.yaml", "name: own\n"),
        ("test/a_test.dart", TEST),
        ("test/unit/b_test.dart", TEST),
    ];
    let edits = [("test/unit/pubspec.yaml", "name: harness\n")];
    let project = Project::new("dart-jobs-harness-inner", &inner, &edits)?;
    project.tests("project", "test/a_test.dart", true, "")?;
    let said = project.run("verify", 0)?;
    assert!(
        said.contains("not judged by tests: these Dart tests lie below test/ in a package of their own, which counts as data, 1 test file, first test/unit/b_test.dart"),
        "{said}"
    );
    fs::remove_file(project.root.join("test/a_test.dart"))?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("had test files at the base"), "{said}");
    Ok(())
}

#[test]
fn a_dart_test_for_a_device_or_a_browser_is_named_and_not_missed() -> Fine {
    let edits = [
        ("lib/a.dart", CODE),
        ("integration_test/flow_test.dart", TEST),
        (
            "test/page_test.dart",
            "@TestOn('browser')\nlibrary;\nvoid main() {}\n",
        ),
    ];
    let project = Project::new("dart-jobs-device", APP, &edits)?;
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    let said = project.run("verify", 0)?;
    assert!(
        said.contains("not judged by tests: a device or a browser runs these Dart files and no job starts it, 2 test files, first integration_test/flow_test.dart"),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_dart_test_for_another_system_is_named_and_stops_no_change() -> Fine {
    let noted = "@TestOn('ios || android')\nlibrary;\nvoid main() {}\n";
    let each = "void main() {\n  test('a', () {}, testOn: 'ios');\n}\n";
    let base = [
        APP,
        &[("test/b_test.dart", noted), ("test/c_test.dart", each)],
    ]
    .concat();
    let project = Project::new("dart-jobs-system", &base, &[("lib/a.dart", CODE)])?;
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    let said = project.run("verify", 0)?;
    assert!(
        said.contains("not judged by tests: another operating system runs these Dart tests and no job starts them, 2 test files, first test/b_test.dart"),
        "{said}"
    );
    let own = match std::env::consts::OS {
        "macos" => "mac-os",
        other => other,
    };
    write(
        &project.root,
        "test/b_test.dart",
        &noted.replace("ios", own),
    )?;
    let said = project.run("verify", 1)?;
    assert!(
        said.contains("test/b_test.dart has no test case in the report"),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_dart_package_with_no_resolved_packages_is_told_the_step() -> Fine {
    let project = Project::new("dart-jobs-unresolved", APP, &[("lib/a.dart", CODE)])?;
    fs::remove_dir_all(project.root.join(".dart_tool"))?;
    for (command, place) in [("check", "lib/a.dart"), ("verify", "the project root")] {
        let said = project.run(command, 1)?;
        let step = "has no resolved packages. Next step: run dart pub get or flutter pub get.";
        assert!(said.contains(&format!("{place} {step}")), "{said}");
    }
    let starts = project.starts()?;
    assert!(
        starts.is_empty(),
        "no tool gives a finding for each name: {starts:?}"
    );
    Ok(())
}

#[test]
fn a_package_below_with_no_resolved_packages_is_the_one_cause_that_is_told() -> Fine {
    let base = [APP, &[("tools/x/pubspec.yaml", "name: x\n")]].concat();
    let edits = &[("tools/x/lib/x.dart", "import 'package:dep/dep.dart';\n")];
    let project = Project::new("dart-jobs-below", &base, edits)?;
    let finding = r#"{"version":1,"diagnostics":[{"code":"uri_does_not_exist","severity":"ERROR","type":"COMPILE_TIME_ERROR","location":{"file":"tools/x/lib/x.dart","range":{"start":{"offset":0,"line":1,"column":1},"end":{"offset":1,"line":1,"column":2}}},"problemMessage":"gone"}]}"#;
    write(&project.home(), "answer", finding)?;
    let named = "tools/x/lib/x.dart:1 uri_does_not_exist";
    assert!(project.run("check", 1)?.contains(named));
    fs::remove_dir_all(project.root.join("tools/x/.dart_tool"))?;
    let said = project.run("check", 1)?;
    assert!(
        said.contains("tools/x has no resolved packages. Next step"),
        "{said}"
    );
    assert!(!said.contains(named), "{said}");
    let member = "name: x\nresolution: workspace\n";
    write(&project.root, "tools/x/pubspec.yaml", member)?;
    assert!(project.run("check", 1)?.contains(named));
    Ok(())
}

#[test]
fn a_helper_package_among_the_tests_that_a_package_names_starts_its_tests() -> Fine {
    let user = "name: own\ndev_dependencies:\n  help:\n    path: test/help\n";
    let test = "import 'package:help/help.dart';\nimport 'package:test/test.dart';\n";
    let base = &[
        ("pubspec.yaml", user),
        ("lib/a.dart", "int a() => 0;\n"),
        ("test/a_test.dart", test),
        ("test/help/pubspec.yaml", "name: help\n"),
        ("test/help/lib/help.dart", "int help() => 0;\n"),
    ];
    let edits = &[("test/help/lib/help.dart", "int help() => 1;\n")];
    let project = Project::new("dart-jobs-helper", base, edits)?;
    project.tests("project", "test/a_test.dart", false, "")?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("test/a_test.dart"), "{said}");
    project.tests("project", "test/a_test.dart", true, "")?;
    let said = project.run("verify", 0)?;
    assert!(!said.contains("dart-lines-covered)"), "{said}");
    Ok(())
}

#[test]
fn resolved_packages_that_do_not_fit_the_manifest_or_the_lock_stop_each_dart_job() -> Fine {
    let mut project = Project::new("dart-jobs-stale", APP, &[("lib/a.dart", CODE)])?;
    let root = &project.root.clone();
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    let stops = |project: &Project, why: &str| -> Fine {
        for (command, jobs) in [
            ("check", ["dart-analyze", "dart-format"]),
            ("verify", ["dart-test", "dart-lines-covered"]),
        ] {
            let said = project.run(command, 1)?;
            for job in jobs {
                let of_job = |line: &str| line.contains(job) && line.contains(why);
                assert!(said.lines().any(of_job), "{job}: {said}");
            }
            assert!(said.contains("Next step: run dart pub get"), "{said}");
        }
        assert!(project.starts()?.is_empty(), "no tool judges other code");
        Ok(())
    };
    let passes = |project: &Project| -> Fine {
        project.run("check", 0)?;
        project.run("verify", 0)?;
        project.starts().map(drop)
    };
    let refused = project.home().join("pub");
    fs::write(&refused, "Unable to satisfy.\n")?;
    passes(&project)?;
    let manifest = "name: own\ndependencies:\n  dep: any\n";
    write(root, "pubspec.yaml", manifest)?;
    stops(&project, "Unable to satisfy.")?;
    fs::remove_file(&refused)?;
    passes(&project)?;
    fs::write(&refused, "Asked again.\n")?;
    write(root, "lib/a.dart", "int a = 2;\n")?;
    passes(&project)?;
    write(root, "pubspec.yaml", &format!("{manifest}  more: any\n"))?;
    stops(&project, "Asked again.")?;
    write(root, "pubspec.yaml", manifest)?;
    fs::remove_file(&refused)?;
    let lock = |version: &str| {
        format!(
            "packages:\n  dep:\n    description: {{name: dep}}\n    source: hosted\n    version: \"{version}\"\n"
        )
    };
    fs::create_dir_all(root.with_file_name("cache").join("dep-1.0.0/lib"))?;
    let dep = r#"{"name":"dep","rootUri":"../../cache/dep-1.0.0","packageUri":"lib/"}"#;
    let list = CONFIG.replace("}]", &format!("}},{dep}]"));
    write(root, ".dart_tool/package_config.json", &list)?;
    write(root, "pubspec.lock", &lock("1.0.0"))?;
    // A new package asks for the list of known faults, so the base holds this one.
    git(root, &["add", "pubspec.yaml", "pubspec.lock"])?;
    git(root, &["commit", "-q", "-m", "packages"])?;
    project.base = git(root, &["rev-parse", "HEAD"])?;
    passes(&project)?;
    write(root, "pubspec.lock", &lock("2.0.0"))?;
    stops(
        &project,
        "pubspec.lock names dep 2.0.0, which is not resolved",
    )?;
    write(root, "pubspec.lock", "packages: {}\n")?;
    stops(
        &project,
        "dep is resolved, but pubspec.lock does not name it",
    )
}

#[test]
fn a_changed_file_with_tests_that_dart_never_starts_is_named() -> Fine {
    let head = "import 'package:test/test.dart';\n\n";
    let own = format!("{head}void main() {{\n  test('adds', () {{}});\n}}\n");
    let helper = format!("{head}void all() {{\n  test('adds', () {{}});\n}}\n");
    let edits = &[
        ("test/more_tests.dart", own.as_str()),
        ("test/helper.dart", &helper),
    ];
    let project = Project::new("dart-jobs-unnamed", APP, edits)?;
    project.tests("project", "test/a_test.dart", true, "")?;
    let said = project.run("verify", 1)?;
    assert!(
        said.contains("test/more_tests.dart this file holds tests that never run"),
        "{said}"
    );
    assert!(!said.contains("test/helper.dart"), "{said}");
    let user = format!("import 'more_tests.dart' as more;\n{own}");
    write(&project.root, "test/a_test.dart", &user)?;
    project.run("verify", 0)?;
    write(&project.root, "test/a_test.dart", &own)?;
    project.run("verify", 1)?;
    let user = "import '../test/more_tests.dart' as more;\nvoid main() => more.main();\n";
    write(&project.root, "integration_test/all_test.dart", user)?;
    project.run("verify", 0)?;
    fs::remove_file(project.root.join("integration_test/all_test.dart"))?;
    let named = "filename: '*_tests.dart'\n";
    write(&project.root, "dart_test.yaml", named)?;
    let said = project.run("verify", 0)?;
    assert!(!said.contains("never run"), "{said}");
    Ok(())
}

#[test]
fn an_exact_copy_of_a_package_is_judged_by_the_tests_of_the_original() -> Fine {
    const COPY: &str = "functions/x/vendor/flow/lib/a.dart";
    const NEWER: &str = "int a() {\n  return 2;\n}\n";
    let files = &[
        ("packages/flow/pubspec.yaml", "name: flow\n"),
        ("packages/flow/lib/a.dart", "int a() => 0;\n"),
        ("packages/flow/lib/b.dart", "int b() => 0;\n"),
        ("packages/flow/test/a_test.dart", TEST),
        ("functions/x/vendor/flow/pubspec.yaml", "name: flow\n"),
        (COPY, "int a() => 0;\n"),
        ("functions/x/vendor/flow/lib/b.dart", "int b() => 0;\n"),
    ];
    let edits = &[("packages/flow/lib/a.dart", CODE), (COPY, CODE)];
    let project = Project::new("dart-jobs-copy", files, edits)?;
    project.tests("flow", "test/a_test.dart", true, COVERED)?;
    project.run("verify", 0)?;

    project.tests(
        "flow",
        "test/a_test.dart",
        true,
        &COVERED.replace("DA:2,1", "DA:2,0"),
    )?;
    let open = NEWER.replace('2', "4");
    write(&project.root, "packages/flow/lib/a.dart", &open)?;
    write(&project.root, COPY, &open)?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("packages/flow/lib/a.dart:2 "), "{said}");
    project.tests("flow", "test/a_test.dart", true, COVERED)?;
    write(&project.root, "packages/flow/lib/a.dart", NEWER)?;

    write(&project.root, COPY, "int a() {\n  return 3;\n}\n")?;
    let said = project.run("verify", 1)?;
    assert!(said.contains(COPY), "{said}");
    write(&project.root, COPY, NEWER)?;
    project.run("verify", 0)?;
    let beside = "functions/x/vendor/flow/lib/b.dart";
    write(&project.root, beside, "int b() => 1;\n")?;
    let said = project.run("verify", 1)?;
    assert!(said.contains(COPY), "{said}");
    Ok(())
}

#[test]
fn a_copy_that_follows_its_original_later_starts_the_tests_of_the_original() -> Fine {
    let copy = "functions/x/vendor/flow/lib/a.dart";
    let files = &[
        ("packages/flow/pubspec.yaml", "name: flow\n"),
        ("packages/flow/lib/a.dart", CODE),
        ("packages/flow/test/a_test.dart", TEST),
        ("functions/x/vendor/flow/pubspec.yaml", "name: flow\n"),
        (copy, "int a() => 0;\n"),
    ];
    let project = Project::new("dart-jobs-later-copy", files, &[(copy, CODE)])?;
    project.tests("flow", "test/a_test.dart", false, COVERED)?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("1 failed"), "{said}");
    project.tests("flow", "test/a_test.dart", true, "")?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("packages/flow/lib/a.dart"), "{said}");
    project.tests("flow", "test/a_test.dart", true, COVERED)?;
    write(&project.root, copy, &format!("{CODE}\n"))?;
    project.run("verify", 1)?;
    write(&project.root, copy, CODE)?;
    write(&project.root, "README.md", "one\n")?;
    project.run("verify", 0)?;
    Ok(())
}

#[test]
fn a_file_that_only_groups_the_test_files_holds_no_lost_test() -> Fine {
    let gathers = "import 'package:test/test.dart';\nimport 'a_test.dart' as a;\n\nvoid main() {\n  group('a', a.main);\n}\n";
    let edits = &[("test/all_tests.dart", gathers)];
    let project = Project::new("dart-jobs-gathers", APP, edits)?;
    project.tests("project", "test/a_test.dart", true, "")?;
    project.run("verify", 0)?;
    let own = gathers.replace("a.main);", "a.main);\n  test('own', () {});");
    write(&project.root, "test/all_tests.dart", &own)?;
    let said = project.run("verify", 1)?;
    assert!(
        said.contains("test/all_tests.dart this file holds tests that never run"),
        "{said}"
    );
    Ok(())
}

#[test]
fn hard_eng_format_writes_dart_files_too() -> Fine {
    let project = Project::new("dart-jobs-format", APP, &[("lib/a.dart", "int a = 1 ;\n")])?;
    let said = project.run("format", 0)?;
    assert!(
        said.contains("1 Dart files changed (1 files judged)"),
        "{said}"
    );
    let file = fs::read_to_string(project.root.join("lib/a.dart"))?;
    assert_eq!(file, "int a = 1;\n");
    Ok(())
}

#[test]
fn the_links_of_the_flutter_tool_do_not_stop_a_check() -> Fine {
    let project = Project::new("dart-jobs-links", APP, &[("lib/a.dart", CODE)])?;
    let plugins = project.root.join("ios/.symlinks/plugins");
    fs::create_dir_all(&plugins)?;
    std::os::unix::fs::symlink("/usr/bin", plugins.join("camera"))?;
    let headers = project.root.join("ios/Pods/Headers/Public/camera");
    fs::create_dir_all(&headers)?;
    std::os::unix::fs::symlink("/usr/bin/env", headers.join("camera.h"))?;
    project.run("check", 0)?;
    std::os::unix::fs::symlink("/usr/bin", project.root.join("ios/programs"))?;
    let said = project.run("check", 1)?;
    assert!(
        said.contains("the link ios/programs points outside"),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_dart_test_that_writes_into_the_project_leaves_no_record() -> Fine {
    let project = Project::new("dart-jobs-writes", APP, &[("lib/a.dart", CODE)])?;
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    let dart = project.root.with_file_name("sdk/bin/dart");
    dart_sdk::dart(&dart, &format!("{SDK}\necho a >> golden.txt\n"))?;
    let said = project.run("verify", 1)?;
    assert!(
        said.contains(
            "dart-test: a file changed during the run, so no record was written: golden.txt"
        ),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_package_that_the_settings_above_leave_out_is_analyzed_by_itself() -> Fine {
    let list = |exclude: &str| format!("analyzer:\n  exclude: ['{exclude}']\n");
    let hidden = list("packages/**");
    let included = "include: more/lints.yaml\n";
    for (name, settings, own, wanted) in [
        ("folder", hidden.as_str(), "", &["project", "b"][..]),
        (
            "own",
            &list("packages/{b,c}/**"),
            "linter:\n",
            &["project", "b"],
        ),
        ("include", included, "", &["project", "b"]),
        ("files", &list("**/*.g.dart"), "", &["project"]),
    ] {
        let mut base = vec![
            APP[0],
            APP[1],
            ("analysis_options.yaml", settings),
            ("more/lints.yaml", &hidden),
            ("packages/b/pubspec.yaml", "name: b\n"),
            ("packages/b/example/pubspec.yaml", "name: example\n"),
            ("packages/b/example/lib/a.dart", "int a() => 0;\n"),
        ];
        if !own.is_empty() {
            base.push(("packages/b/analysis_options.yaml", own));
        }
        let edits = [
            ("packages/b/lib/a.dart", CODE),
            ("packages/b/example/lib/a.dart", CODE),
        ];
        let project = Project::new(&format!("dart-jobs-hidden-{name}"), &base, &edits)?;
        let said = project.run("check", 0)?;
        let starts: Vec<String> = wanted.iter().map(|one| format!("analyze {one}")).collect();
        assert_eq!(project.starts()?, starts, "{name}");
        assert!(!said.contains("leaves these Dart files out"), "{said}");
    }
    Ok(())
}

#[test]
fn a_changed_dart_file_that_the_settings_leave_out_is_named() -> Fine {
    let settings = "analyzer:\n  exclude:\n    - lib/old/**\n    - packages/b/**\n";
    let base = [
        APP,
        &[
            ("analysis_options.yaml", settings),
            ("packages/b/pubspec.yaml", "name: b\n"),
        ],
    ]
    .concat();
    let edits = [
        ("lib/a.dart", CODE),
        ("lib/old/b.dart", CODE),
        ("packages/b/lib/c.dart", CODE),
    ];
    let project = Project::new("dart-jobs-left-out", &base, &edits)?;
    let said = project.run("check", 0)?;
    assert!(
        said.contains("not judged by dart-analyze: exclude in analysis_options.yaml leaves these Dart files out, 2 changed files, first lib/old/b.dart"),
        "{said}"
    );
    Ok(())
}

#[test]
fn lints_that_a_change_takes_away_are_named() -> Fine {
    let include = "include: package:lints/recommended.yaml\n";
    let strict = "analyzer:\n  language:\n    strict-casts: true\n";
    let rules = "linter:\n  rules:\n    - camel_case_types\n";
    let all = format!("{include}{strict}{rules}");
    let named = "package:lints/recommended.yaml";
    let shared = "include: more/lints.yaml\n";
    let own = "lib/src/analysis_options.yaml";
    let root = "analysis_options.yaml";
    let cases: [(&str, &str, &str, Named, &str); 9] = [
        (
            "include",
            root,
            &all,
            &[(root, &format!("{strict}{rules}"))],
            named,
        ),
        (
            "strict",
            root,
            &all,
            &[(root, &format!("{include}{rules}"))],
            "strict-casts",
        ),
        (
            "rules",
            root,
            &all,
            &[(root, &format!("{include}{strict}linter:\n"))],
            "the rules under linter",
        ),
        (
            "below",
            own,
            &all,
            &[(own, "")],
            &format!("{named}, strict-casts, the rules under linter"),
        ),
        (
            "shared",
            root,
            shared,
            &[("more/lints.yaml", strict)],
            named,
        ),
        (
            "moved",
            root,
            &all,
            &[(root, shared), ("more/lints.yaml", &all)],
            "",
        ),
        (
            "above",
            own,
            &all,
            &[(own, "include: ../../analysis_options.yaml\n")],
            "",
        ),
        (
            "other",
            root,
            &all,
            &[(root, &format!("{all}    - avoid_print\n"))],
            "",
        ),
        (
            "empty",
            "docs/analysis_options.yaml",
            &all,
            &[("docs/analysis_options.yaml", "")],
            "",
        ),
    ];
    for (name, file, settings, edits, lost) in cases {
        let base = [
            APP,
            &[
                (root, settings),
                ("more/lints.yaml", include),
                ("lib/src/b.dart", "int b() => 0;\n"),
            ],
        ]
        .concat();
        let project = Project::new(&format!("dart-jobs-lints-{name}"), &base, edits)?;
        let said = project.run("check", 0)?;
        let start = "not judged by dart-analyze: the change takes lints away";
        let line = said.lines().find(|line| line.contains(start));
        let wanted = format!("{start}: {lost}, 1 settings file, first {file}");
        let wanted = (!lost.is_empty()).then_some(wanted.as_str());
        assert_eq!(line, wanted, "{name}: {said}");
    }
    Ok(())
}

#[test]
fn a_new_package_without_strict_types_or_rules_is_refused() -> Fine {
    let pubspec = "name: tool_box\nenvironment:\n  sdk: ^3.5.0\n";
    let code = ("tools/box/lib/a.dart", "int a() => 0;\n");
    let strict = "analyzer:\n  language:\n    strict-casts: true\n";
    let include = "include: package:lints/recommended.yaml\n";
    let own = "tools/box/analysis_options.yaml";
    let rows = [
        (
            "none",
            vec![],
            "`strict-casts: true` below `analyzer: language:`, and an `include:`",
        ),
        (
            "rules",
            vec![(own, include.to_owned())],
            "`strict-casts: true` below",
        ),
        (
            "strict",
            vec![(own, strict.to_owned())],
            "analysis_options.yaml: an `include:`",
        ),
        ("both", vec![(own, format!("{include}{strict}"))], ""),
        // What a package holds that is not here is not known.
        (
            "unread",
            vec![(
                own,
                "include: package:very_good_analysis/a.yaml\n".to_owned(),
            )],
            "",
        ),
        (
            "own",
            vec![
                (own, "include: package:house/a.yaml\n".to_owned()),
                ("house/pubspec.yaml", "name: house\n".to_owned()),
                ("house/lib/a.yaml", "include: b.yaml\n".to_owned()),
                ("house/lib/b.yaml", strict.to_owned()),
            ],
            "",
        ),
        (
            "own-loose",
            vec![
                (own, "include: package:house/a.yaml\n".to_owned()),
                ("house/pubspec.yaml", "name: house\n".to_owned()),
                ("house/lib/a.yaml", include.to_owned()),
            ],
            "`strict-casts: true` below",
        ),
    ];
    for (name, settings, wanted) in rows {
        let mut edits = vec![("tools/box/pubspec.yaml", pubspec), code];
        edits.extend(settings.iter().map(|(file, text)| (*file, text.as_str())));
        let project = Project::new(&format!("dart-jobs-loose-{name}"), APP, &edits)?;
        let said = project.run("check", i32::from(!wanted.is_empty()))?;
        let line = said
            .lines()
            .find(|line| line.contains("loose-dart-package"));
        assert_eq!(line.is_some(), !wanted.is_empty(), "{name}: {said}");
        assert!(line.unwrap_or_default().contains(wanted), "{name}: {said}");
    }
    Ok(())
}

#[test]
fn only_the_new_place_of_a_moved_package_is_no_new_package() -> Fine {
    let base = [
        APP,
        &[
            ("old/box/pubspec.yaml", "name: old_box\n"),
            ("old/box/lib/a.dart", "int a() => 0;\n"),
        ],
    ]
    .concat();
    for (name, code) in [("old_box", 0), ("other", 1)] {
        let pubspec = format!("name: {name}\nenvironment:\n  sdk: ^3.5.0\n");
        let edits = [
            ("extra/two/pubspec.yaml", pubspec.as_str()),
            ("extra/two/lib/a.dart", "int a() => 0;\n"),
        ];
        let project = Project::new(&format!("dart-jobs-moved-{name}"), &base, &edits)?;
        fs::remove_dir_all(project.root.join("old"))?;
        let said = project.run("check", code)?;
        assert_eq!(said.contains("loose-dart-package"), code == 1, "{said}");
    }
    Ok(())
}

#[test]
fn an_added_rule_that_the_analyzer_ignores_is_refused() -> Fine {
    let old = "analyzer:\n  errors:\n    dead_code: ignore\n";
    let base = [APP, &[("analysis_options.yaml", old)]].concat();
    let new = format!(
        "{old}    unused_import: ignore # later\n    todo: warning\n    unused_field: false\n    unused_label:\n      ignore\n    unused_import_prefix: IGNORE\n    unused_shown_name: \"False\"\nformat:\n  mode: ignore\nlinter:\n  rules:\n    avoid_print: false\n"
    );
    let shared = "analyzer:\n  errors:\n    unused_catch: ignore\n";
    let edits = [
        ("analysis_options.yaml", new.as_str()),
        ("tool/shared.yaml", shared),
        ("tool/other.yaml", "errors:\n  unused_catch: ignore\n"),
    ];
    let project = Project::new("dart-jobs-rule", &base, &edits)?;
    let said = project.run("check", 1)?;
    let lines = said
        .lines()
        .filter(|line| line.ends_with("(switch-offs-added)"));
    let places: Vec<_> = lines.filter_map(|line| line.split(' ').next()).collect();
    let wanted = [
        "analysis_options.yaml:4",
        "analysis_options.yaml:6",
        "analysis_options.yaml:7",
        "analysis_options.yaml:9",
        "analysis_options.yaml:10",
        "tool/shared.yaml:3",
    ];
    assert_eq!(places, wanted, "{said}");
    Ok(())
}

#[test]
fn a_stored_pass_of_the_dart_tests_ends_with_each_file_that_they_can_read() -> Fine {
    let project = Project::new("dart-jobs-inputs", APP, &[("lib/a.dart", CODE)])?;
    let root = &project.root;
    let outside = root.with_file_name("dep");
    write(&outside, "lib/dep.dart", "int dep = 1;\n")?;
    let own = r#"{"name":"own","rootUri":"../","packageUri":"lib/"}"#;
    let dep = r#"{"name":"dep","rootUri":"../../dep","packageUri":"lib/"}"#;
    let list = format!(r#"{{"configVersion":2,"packages":[{own},{dep}]}}"#);
    write(root, ".dart_tool/package_config.json", &list)?;
    write(root, ".git/info/exclude", "local.env\n")?;
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    let run = |why: &str, starts: usize| -> Fine {
        project.run("verify", 0)?;
        assert_eq!(project.starts()?.len(), starts, "{why}");
        Ok(())
    };
    run("the first", 1)?;
    run("the same", 0)?;
    write(root, "local.env", "A=1\n")?;
    run("a file that Git ignores", 1)?;
    run("the same again", 0)?;
    write(&outside, "lib/dep.dart", "int dep = 2;\n")?;
    run("a package outside the repository", 1)?;
    write(&project.home(), "bin/node", "one")?;
    let node = project.home().join("bin/node");
    fs::set_permissions(node, fs::Permissions::from_mode(0o755))?;
    run("a first node", 1)?;
    run("the same node", 0)?;
    write(&project.home(), "bin/node", "two")?;
    run("another node at the same path", 1)?;
    let dart = root.with_file_name("sdk/bin/dart");
    dart_sdk::dart(&dart, &format!("{SDK}\ndate +%N >> local.env\n"))?;
    run("a test that writes an ignored file", 1)?;
    run("such a pass is not kept", 1)
}

#[test]
fn a_record_of_a_dart_job_ends_with_a_package_outside_the_repository() -> Fine {
    let project = Project::new("dart-jobs-outside", APP, &[("lib/a.dart", CODE)])?;
    let root = &project.root;
    let outside = root.with_file_name("dep");
    write(&outside, "lib/dep.dart", "int dep = 1;\n")?;
    let dep = r#"{"name":"dep","rootUri":"../../dep","packageUri":"lib/"}"#;
    let list = CONFIG.replace("}]", &format!("}},{dep}]"));
    write(root, ".dart_tool/package_config.json", &list)?;
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    project.run("check", 0)?;
    let said = project.run("verify", 0)?;
    assert!(said.contains(" 0 failed, 0 owed"), "{said}");
    write(&outside, "lib/dep.dart", "int dep = 2;\n")?;
    let said = project.run("verify", 0)?;
    assert!(
        said.contains(" 2 owed: dart-analyze (other-inputs), dart-format (other-inputs)"),
        "{said}"
    );
    project.run("check", 0)?;
    let said = project.run("verify", 0)?;
    assert!(said.contains(" 0 failed, 0 owed"), "{said}");
    Ok(())
}

/// Writes a Flutter whose analyzer says `mark` when it starts.
fn flutter(root: &Path, version: &str, mark: &str) -> Fine {
    write(root, "bin/flutter", "#!/bin/sh\nexit 2\n")?;
    fs::set_permissions(root.join("bin/flutter"), fs::Permissions::from_mode(0o755))?;
    let named = format!(r#"{{"frameworkVersion":"{version}"}}"#);
    write(root, "bin/cache/flutter.version.json", &named)?;
    write(root, "bin/cache/dart-sdk/version", "3.14.4")?;
    let script = format!("echo {mark} >> \"$HOME/starts\"\n{SDK}");
    dart_sdk::dart(&root.join("bin/cache/dart-sdk/bin/dart"), &script)
}

#[test]
fn the_flutter_version_that_the_project_states_is_used_or_the_dart_jobs_stop() -> Fine {
    let edits = &[("lib/a.dart", CODE)];
    for (name, file, content, is_other) in [
        ("fvm", ".fvmrc", r#"{"flutter": "3.47.9"}"#, true),
        (
            "asdf",
            ".tool-versions",
            "nodejs 24.1.0\nflutter 3.47.9-stable\n",
            true,
        ),
        (
            "ci",
            ".github/workflows/ci.yml",
            "jobs:\n  a:\n    steps:\n      - uses: subosito/flutter-action@v2\n        with:\n          flutter-version: 3.47.x\n",
            true,
        ),
        (
            "env",
            ".github/workflows/ci.yml",
            "env:\n  OF_FLUTTER: 3.47.9\njobs:\n  a:\n    steps:\n      - with:\n          flutter-version: ${{ env.OF_FLUTTER }}\n",
            true,
        ),
        (
            "unknown",
            ".github/workflows/ci.yml",
            "env:\n  OF_FLUTTER: ${{ vars.X }}\na:\n  - flutter-version: ${{ env.OF_FLUTTER }}\n",
            false,
        ),
        ("same", ".fvmrc", r#"{"flutter": "3.50.4"}"#, false),
        ("channel", ".fvmrc", r#"{"flutter": "stable"}"#, false),
        (
            "two",
            ".github/workflows/ci.yml",
            "a:\n  - flutter-version: 3.47.9\n  - flutter-version: 3.50.4\n",
            false,
        ),
    ] {
        let base = [APP, &[(file, content)]].concat();
        let project = Project::new(&format!("dart-jobs-flutter-{name}"), &base, edits)?;
        flutter(&project.root.with_file_name("sdk"), "3.50.4", "path")?;
        if is_other {
            let said = project.run("check", 1)?;
            for part in [
                file,
                "states Flutter 3.47",
                "flutter on PATH is 3.50.4",
                "dart-analyze (no-tool), dart-format (no-tool)",
            ] {
                assert!(said.contains(part), "{part}: {said}");
            }
            assert_eq!(project.starts()?, [""; 0], "{name}");
            let kept = project.home().join("fvm/versions");
            flutter(&kept.join("3.47.9"), "3.47.9", "kept")?;
            if content.contains("3.47.x") {
                flutter(&kept.join("3.47.10"), "3.47.10", "newest")?;
            }
        }
        project.run("check", 0)?;
        let mark = match is_other {
            true if content.contains("3.47.x") => "newest",
            true => "kept",
            false => "path",
        };
        assert!(project.starts()?.contains(&mark.to_owned()), "{name}");
    }
    Ok(())
}

#[test]
fn the_dart_version_that_the_project_names_judges_before_the_dart_of_a_flutter() -> Fine {
    let names = r#"{ "schema_version": 1, "dart": "3.13.2" }"#;
    let base = [APP, &[("hard-eng.json", names)]].concat();
    let project = Project::new("dart-jobs-named", &base, &[("lib/a.dart", CODE)])?;
    let sdk = project.root.with_file_name("sdk");
    flutter(&sdk, "3.50.4", "flutter")?;
    let line = "not judged by Dart 3.13.2: hard-eng.json names it, but it is not on PATH, so Dart 3.14.4 of ";
    let said = project.run("check", 0)?;
    assert!(said.contains(line), "{said}");
    assert!(project.starts()?.contains(&"flutter".to_owned()));
    fs::remove_file(project.home().join("starts"))?;
    write(&sdk, "version", "3.13.2\n")?;
    let dart = format!("echo named >> \"$HOME/starts\"\n{SDK}");
    dart_sdk::dart(&sdk.join("bin/dart"), &dart)?;
    let said = project.run("check", 0)?;
    assert!(!said.contains("not judged by Dart"), "{said}");
    let starts = project.starts()?;
    assert!(starts.contains(&"named".to_owned()), "{starts:?}");
    assert!(!starts.contains(&"flutter".to_owned()), "{starts:?}");
    // A package that needs Flutter takes the Dart of the Flutter.
    fs::remove_file(project.home().join("starts"))?;
    let app = "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n";
    write(&project.root, "pubspec.yaml", app)?;
    let said = project.run("check", 0)?;
    let step = "Name 3.14.4 there, or the Flutter version alone";
    assert!(
        said.contains("a package needs Flutter") && said.contains(step),
        "{said}"
    );
    let starts = project.starts()?;
    assert!(starts.contains(&"flutter".to_owned()), "{starts:?}");
    assert!(!starts.contains(&"named".to_owned()), "{starts:?}");
    Ok(())
}

#[test]
fn a_statement_of_the_flutter_version_that_cannot_be_read_is_named() -> Fine {
    let base = [APP, &[(".fvmrc", "{")]].concat();
    let project = Project::new("dart-jobs-flutter-unread", &base, &[("lib/a.dart", CODE)])?;
    flutter(&project.root.with_file_name("sdk"), "3.50.4", "path")?;
    let said = project.run("check", 1)?;
    assert!(said.contains(".fvmrc cannot be read"), "{said}");
    Ok(())
}

#[test]
fn a_dart_switch_off_in_a_text_of_more_lines_is_no_finding_and_a_real_one_beside_it_is() -> Fine {
    let mut texts = String::new();
    for (at, open) in ["'''", "\"\"\"", "r'''", "r\"\"\""].iter().enumerate() {
        let shut = open.trim_start_matches('r');
        texts += &format!(
            "const text{at} = {open}\n// ignore: x\n// ignore_for_file: x\nit's a // ignore: x\n@Skip('x') test('a', solo: true);\n{shut};\n"
        );
    }
    let edits = &[
        ("test/texts.dart", texts.as_str()),
        ("test/one_line.dart", "final a = '\\n${b}// ignore: x';\n"),
        ("test/after.dart", "const a = '''\nb\n'''; // ignore: x\n"),
        ("test/raw.dart", "const a = r'''\nb\\'''; // ignore: x\n"),
        (
            "test/inside.dart",
            "final a = '''\n// ignore: x\n${[\n  // ignore: x\n  b,\n]}\n// ignore: x\n''';\n",
        ),
        (
            "test/both.dart",
            "const a = '''\n// ignore: x '''; // ignore: x\n",
        ),
        ("test/broken.dart", "const a = = '''\n// ignore: x\n''';\n"),
    ];
    let project = Project::new("dart-jobs-switch-off-texts", &APP[..1], edits)?;
    let said = project.run("check", 1)?;
    let found: Vec<&str> = said
        .lines()
        .filter_map(|line| line.trim().split_once(" switch-off:"))
        .map(|(place, _)| place)
        .collect();
    assert_eq!(
        found,
        [
            "test/after.dart:3",
            "test/both.dart:2",
            "test/broken.dart:2",
            "test/inside.dart:4",
            "test/raw.dart:2",
        ],
        "{said}"
    );
    Ok(())
}

#[test]
fn an_added_dart_switch_off_is_refused_and_an_old_or_generated_one_is_not() -> Fine {
    let old = "// ignore: old_rule\nint a() => 0;\n";
    let base = [&APP[..1], &[("lib/a.dart", old)]].concat();
    let edits = &[
        (
            "lib/a.dart",
            "// ignore: old_rule\nint a() => 1; // ignore: new_rule\n",
        ),
        (
            "lib/b.dart",
            "// ignore_for_file: x\n/// See https://ignore:1 here.\nint b = 1;\n",
        ),
        (
            "lib/c.dart",
            "//ignore:x\n// dart format off\n// coverage:ignore-line\nint c = 1;\n",
        ),
        (
            "lib/d.g.dart",
            "// GENERATED CODE - DO NOT MODIFY BY HAND\n// ignore_for_file: x\nint d = 1;\n",
        ),
        (
            "lib/e.dart",
            "const text = 'ignore: this';\n// We ignore: nothing.\nconst head = '// ignore_for_file: x';\nfinal one = lead(solo: true);\n",
        ),
        ("test/helper.dart", "@Skip('later')\nlibrary;\n"),
        ("test/lib/two_test.dart", "final a = [\n  solo: true,\n];\n"),
        (
            "test/one.dart",
            "void one() => test('a', () {}, solo: true);\nconst two = 'a'; // ignore: x\nconst three = \"it's\"; // ignore: x\nconst four = 4; /* it's */ // ignore: x\nfinal five = '${m[\"it's\"]}'; // ignore: x\n",
        ),
    ];
    let project = Project::new("dart-jobs-switch-offs", &base, edits)?;
    let said = project.run("check", 1)?;
    for place in [
        "lib/a.dart:2",
        "lib/b.dart:1",
        "lib/c.dart:1",
        "lib/c.dart:2",
        "lib/c.dart:3",
        "test/helper.dart:1",
        "test/one.dart:1",
        "test/one.dart:2",
        "test/one.dart:3",
        "test/one.dart:4",
        "test/lib/two_test.dart:2",
        "test/one.dart:5",
    ] {
        assert!(
            said.contains(&format!("{place} switch-off")),
            "{place}: {said}"
        );
    }
    for place in [
        "lib/a.dart:1 ",
        "lib/b.dart:2 ",
        "lib/d.g.dart:",
        "lib/e.dart",
    ] {
        assert!(!said.contains(place), "{place}: {said}");
    }
    Ok(())
}

#[test]
fn a_dart_source_that_only_a_browser_loads_is_named_and_asks_for_no_test() -> Fine {
    let edits = &[
        (
            "lib/page.dart",
            "import 'dart:js_interop';\nint page() {\n  return 2;\n}\n",
        ),
        (
            "lib/blob.dart",
            "import 'package:web/web.dart' as web;\nint blob() => 3;\n",
        ),
    ];
    let project = Project::new("dart-jobs-web", APP, edits)?;
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    let said = project.run("verify", 0)?;
    let line = "not judged by tests: only a browser loads these Dart files, so no line of them needs a test, 2 changed files, first lib/blob.dart";
    assert!(said.contains(line), "{said}");
    write(
        &project.root,
        "lib/blob.dart",
        "import 'stub.dart' if (dart.library.js_interop) 'dart:js_interop';\nint blob() => 3;\n",
    )?;
    let said = project.run("verify", 1)?;
    assert!(
        said.contains("lib/blob.dart:"),
        "a file with a stand-in: {said}"
    );
    Ok(())
}

#[test]
fn a_push_of_a_dart_app_takes_the_stored_results_of_check_and_verify() -> Fine {
    let project = Project::new("dart-jobs-push", APP, &[("lib/a.dart", CODE)])?;
    let main = ["update-ref", "refs/remotes/origin/main", &project.base];
    git(&project.root, &["remote", "add", "origin", "../origin.git"])?;
    git(&project.root, &main)?;
    git(&project.root, &["remote", "set-head", "origin", "main"])?;
    git(&project.root, &["commit", "-qam", "change"])?;
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    let (is_free, said) = project.push()?;
    assert!(!is_free && said.contains("dart-test"), "{said}");
    for command in ["check", "verify"] {
        let base = ["--base", &project.base];
        let out = project.program()?.arg(command).args(base).output()?;
        assert!(out.status.success(), "{command}: {}", text(&out)?);
    }
    project.starts()?;
    let (is_free, said) = project.push()?;
    assert!(is_free, "{said}");
    assert!(project.starts()?.is_empty(), "a push starts no test");
    write(&project.root, "lib/a.dart", &CODE.replace('1', "2"))?;
    git(&project.root, &["commit", "-qam", "more"])?;
    let (is_free, said) = project.push()?;
    assert!(!is_free && said.contains("hard-eng verify"), "{said}");
    Ok(())
}

#[test]
fn a_test_that_measures_time_runs_alone_after_the_tests_of_all_packages() -> Fine {
    let slow = "test/performance/scroll_test.dart";
    let base = [
        ("app/pubspec.yaml", "name: app\n"),
        ("app/lib/a.dart", CODE),
        ("app/test/a_test.dart", TEST),
        ("app/test/performance/scroll_test.dart", TEST),
        ("own/pubspec.yaml", "name: own\n"),
        ("own/lib/b.dart", CODE),
        ("own/test/b_test.dart", TEST),
    ];
    let edited = CODE.replace('1', "2");
    let edits = [("app/lib/a.dart", &*edited), ("own/lib/b.dart", &*edited)];
    let project = Project::new("dart-jobs-alone", &base, &edits)?;
    let missed = "SF:lib/a.dart\nDA:2,0\nend_of_record\n";
    let reached = missed.replace("2,0", "2,1");
    project.tests("app", "test/a_test.dart", true, missed)?;
    project.tests("app.alone", slow, true, &reached)?;
    project.tests(
        "own",
        "test/b_test.dart",
        true,
        &reached.replace("a.dart", "b.dart"),
    )?;
    project.run("verify", 0)?;
    assert_eq!(
        project.starts()?,
        ["test app", "test own", "test app.alone"]
    );
    let words = |part: &str| fs::read_to_string(project.home().join(format!("words.{part}")));
    let all = words("app")?;
    assert!(all.ends_with(" test/a_test.dart\n"), "{all}");
    let alone = words("app.alone")?;
    assert!(
        alone.contains(&format!("--concurrency=1 {slow}\n")),
        "{alone}"
    );
    assert!(
        words("own")?
            .trim_end()
            .rsplit(' ')
            .next()
            .is_some_and(|word| word.starts_with("--concurrency="))
    );

    project.run("verify", 0)?;
    assert!(project.starts()?.is_empty(), "both starts are stored");

    project.tests("app.alone", slow, false, &reached)?;
    write(&project.root, "app/lib/a.dart", &CODE.replace('1', "3"))?;
    let said = project.run("verify", 1)?;
    assert!(said.contains(&format!("app/{slow} test failed")), "{said}");
    Ok(())
}

#[test]
fn a_package_with_only_tests_that_measure_time_starts_one_time() -> Fine {
    let base = [
        ("pubspec.yaml", "name: own\n"),
        ("lib/a.dart", CODE),
        ("test/speed_benchmark_test.dart", TEST),
    ];
    let edits = [("lib/a.dart", &*CODE.replace('1', "2"))];
    let project = Project::new("dart-jobs-only-alone", &base, &edits)?;
    let reached = "SF:lib/a.dart\nDA:2,1\nend_of_record\n";
    project.tests("project", "test/speed_benchmark_test.dart", true, reached)?;
    project.run("verify", 0)?;
    assert_eq!(project.starts()?, ["test project"]);
    let words = fs::read_to_string(project.home().join("words.project"))?;
    assert!(words.contains("--concurrency=1"), "{words}");
    Ok(())
}

#[test]
fn a_run_that_starts_no_test_says_what_the_tool_wrote() -> Fine {
    let project = Project::new("dart-jobs-said", APP, &[("lib/a.dart", CODE)])?;
    let dart = project.root.with_file_name("sdk/bin/dart");
    let words = "echo Noise; echo Noise; echo Noise; echo 'Building native assets failed. See the logs for more details.'";
    dart_sdk::dart(&dart, &format!("{words}\nexit 1\n"))?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("Building native assets failed."), "{said}");
    write(&project.home(), "report.project", "no report\n")?;
    dart_sdk::dart(&dart, &format!("{words}\n{SDK}"))?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("Building native assets failed."), "{said}");
    Ok(())
}

#[test]
fn a_test_process_that_dart_loses_is_started_again_one_time() -> Fine {
    let project = Project::new("dart-jobs-lost", APP, &[("lib/a.dart", CODE)])?;
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    let dart = project.root.with_file_name("sdk/bin/dart");
    let lost = |error: &str, times: &str| {
        let report = [
            r#"{"protocolVersion":"0.1.2","runnerVersion":"1.34.0","pid":1,"type":"start","time":0}"#,
            r#"{"count":1,"time":1,"type":"allSuites"}"#,
            r#"{"suite":{"id":1,"platform":"vm","path":"test/a_test.dart"},"type":"suite","time":0}"#,
            r#"{"test":{"id":2,"name":"loading test/a_test.dart","suiteID":1,"groupIDs":[],"line":null,"column":null,"url":null},"type":"testStart","time":0}"#,
            &format!(
                r#"{{"testID":2,"error":"Failed to load \"test/a_test.dart\": {error}","stackTrace":"","isFailure":false,"type":"error","time":2}}"#
            ),
            r#"{"testID":2,"result":"error","skipped":false,"hidden":false,"retried":false,"type":"testDone","time":2}"#,
            r#"{"success":false,"type":"done","time":3}"#,
        ];
        write(&project.home(), "lost", &(report.join("\n") + "\n"))?;
        let script = format!(
            r#"if [ "$2" = test ] && {times}; then
  echo lost >> "$HOME/starts"
  for word in "$@"; do case "$word" in --file-reporter=json:*) cat "$HOME/lost" > "${{word#*json:}}" ;; esac; done
  exit 1
fi
"#
        );
        dart_sdk::dart(&dart, &(script + SDK))
    };
    let gone =
        "Connection closed before full header was received, uri = http://127.0.0.1:39159/a=/ws";
    lost(gone, "true")?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("test/a_test.dart cannot be loaded"), "{said}");
    assert_eq!(project.starts()?, ["lost", "lost"]);
    lost("Compilation failed", "true")?;
    project.run("verify", 1)?;
    assert_eq!(project.starts()?, ["lost"]);
    lost(gone, "mkdir \"$HOME/first\" 2> /dev/null")?;
    project.run("verify", 0)?;
    assert_eq!(project.starts()?, ["lost", "test project"]);
    Ok(())
}

const REACHED: &str = "SF:lib/a.dart\nDA:1,1\nDA:2,1\nend_of_record\nSF:lib/b.dart\nDA:3,1\nend_of_record\nSF:lib/lonely.dart\nDA:1,1\nDA:2,1\nend_of_record\n";
/// `a_test` names `a.dart` through two files, `b_test` has nothing to do with it, and `io_test` can read any file.
const LINKED: Named = &[
    ("pubspec.yaml", "name: own\n"),
    ("lib/a.dart", "int a() => 0;\n"),
    ("lib/b.dart", "import 'dart:io';\nint b() => 0;\n"),
    ("lib/lonely.dart", "int c() => 0;\n"),
    (
        "lib/page.dart",
        "export 'src/deep.dart' if (dart.library.io) 'b.dart';\n",
    ),
    (
        "lib/src/deep.dart",
        "part 'deep.g.dart';\nimport 'package:own/a.dart';\n",
    ),
    ("lib/src/deep.g.dart", "part of 'deep.dart';\n"),
    ("assets/a.json", "{}\n"),
    (
        "test/a_test.dart",
        "import 'helper.dart';\nvoid main() {}\n",
    ),
    (
        "test/b_test.dart",
        "import 'package:own/b.dart';\nimport 'package:test/test.dart';\nvoid main() {}\n",
    ),
    (
        "test/deep/c_test.dart",
        "import '../../lib/b.dart';\nvoid main() {}\n",
    ),
    ("test/helper.dart", "import 'package:own/page.dart';\n"),
    ("test/io_test.dart", "import 'dart:io';\nvoid main() {}\n"),
    ("test/data/sample.dart", "int sample = 0;\n"),
];
const EACH: &str = "test/a_test.dart test/b_test.dart test/deep/c_test.dart test/io_test.dart";

/// The test files that `verify` names for these edits, or an empty text for all of them.
fn started(
    name: &str,
    edits: Named,
    gone: &[&str],
    reports: &str,
) -> Result<String, Box<dyn Error>> {
    let project = Project::new(&format!("dart-reach-{name}"), LINKED, edits)?;
    for file in gone {
        fs::remove_file(project.root.join(file))?;
    }
    project.tests("project", reports, true, REACHED)?;
    project.run("verify", 0)?;
    let words = fs::read_to_string(project.home().join("words.project"))?;
    let names = words
        .split_whitespace()
        .filter(|word| word.starts_with("test/"));
    Ok(names.collect::<Vec<_>>().join(" "))
}

#[test]
fn only_the_tests_that_a_dart_change_can_reach_are_started() -> Fine {
    let both = "test/a_test.dart test/io_test.dart";
    assert_eq!(started("lib", &[("lib/a.dart", CODE)], &[], both)?, both);
    let part = [("lib/src/deep.g.dart", "part of 'deep.dart';\n\n")];
    assert_eq!(started("part", &part, &[], both)?, both);
    let other = [("lib/b.dart", "import 'dart:io';\n\nint b() => 0;\n")];
    assert_eq!(started("condition", &other, &[], EACH)?, "", "all four");
    let own = [("test/b_test.dart", "void main() {}\n\n")];
    let two = "test/b_test.dart test/io_test.dart";
    assert_eq!(started("test", &own, &[], two)?, two);
    let config = [(
        "test/deep/flutter_test_config.dart",
        "import 'package:own/a.dart';\n",
    )];
    let two = "test/deep/c_test.dart test/io_test.dart";
    assert_eq!(started("config", &config, &[], two)?, two);
    Ok(())
}

#[test]
fn each_test_starts_when_a_change_can_reach_it_with_no_import() -> Fine {
    let cases: [(&str, Named, &[&str]); 8] = [
        (
            "hidden",
            &[("lib/a.dart", CODE), (".shared/s/lib/s.dart", CODE)],
            &[],
        ),
        (
            "folder",
            &[
                ("lib/a.dart", CODE),
                ("fixtures/x/pubspec.yaml", "name: x\n"),
                ("fixtures/x/a.txt", "a\n"),
            ],
            &[],
        ),
        (
            "hook",
            &[
                ("lib/a.dart", CODE),
                ("hook/build.dart", "void main() {}\n"),
            ],
            &[],
        ),
        ("asset", &[("assets/a.json", "[]\n")], &[]),
        ("settings", &[("dart_test.yaml", "retry: 0\n")], &[]),
        (
            "sample",
            &[("test/data/sample.dart", "int sample = 1;\n")],
            &[],
        ),
        ("gone", &[("lib/a.dart", CODE)], &["lib/lonely.dart"]),
        (
            "name",
            &[("lib/a.dart", CODE), ("other/pubspec.yaml", "name: own\n")],
            &[],
        ),
    ];
    for (name, edits, gone) in cases {
        assert_eq!(started(name, edits, gone, EACH)?, "", "{name}");
    }
    let broken = [
        ("lib/a.dart", CODE),
        ("test/b_test.dart", "import 'gone.dart';\nvoid main() {}\n"),
    ];
    let three = "test/a_test.dart test/b_test.dart test/io_test.dart";
    assert_eq!(started("missing", &broken, &[], three)?, three);
    let strange = [
        ("lib/lonely.dart", CODE),
        ("test/b_test.dart", "import 'x%20y.dart';\nvoid main() {}\n"),
    ];
    let two = "test/b_test.dart test/io_test.dart";
    assert_eq!(started("strange", &strange, &[], two)?, two);
    Ok(())
}

#[test]
fn a_test_for_a_browser_is_known_by_its_annotation_and_not_by_a_comment() -> Fine {
    let test = "/*\n@TestOn('browser')\n*/\nimport 'package:own/a.dart';\nvoid main() {}\n";
    let noted =
        "// A page.\n@Tags(['a'])\n@TestOn('chrome || firefox')\nlibrary;\nvoid main() {}\n";
    let edits = [
        ("lib/a.dart", CODE),
        ("test/a_test.dart", test),
        ("test/page_test.dart", noted),
    ];
    let project = Project::new("dart-jobs-annotation", APP, &edits)?;
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    let said = project.run("verify", 0)?;
    assert!(said.contains("1 test files"), "{said}");
    assert!(said.contains("first test/page_test.dart"), "{said}");
    Ok(())
}

#[test]
fn a_package_that_only_a_local_override_names_is_tested_with_its_user() -> Fine {
    let user = "import 'package:one/a.dart';\nvoid main() {}\n";
    let base = [
        ("one/pubspec.yaml", "name: one\n"),
        ("one/lib/a.dart", "int a() => 0;\n"),
        ("two/pubspec.yaml", "name: two\n"),
        (
            "two/pubspec_overrides.yaml",
            "dependency_overrides:\n  one:\n    path: ../one\n",
        ),
        ("two/test/a_test.dart", user),
    ];
    let project = Project::new("dart-jobs-override", &base, &[("one/lib/a.dart", CODE)])?;
    project.tests("two", "test/a_test.dart", false, "")?;
    project.run("verify", 1)?;
    assert_eq!(project.starts()?, ["test two"]);
    Ok(())
}

#[test]
fn a_package_that_uses_another_one_with_no_word_in_its_manifest_is_tested() -> Fine {
    let base = [
        ("a/pubspec.yaml", "name: a\n"),
        ("a/lib/a.dart", "int a() => 0;\n"),
        ("a/test/fakes.dart", "int fake() => 0;\n"),
        ("b/pubspec.yaml", "name: b\n"),
        ("b/lib/b.dart", "import 'package:a/a.dart';\n"),
        (
            "b/test/b_test.dart",
            "import 'package:b/b.dart';\nvoid main() {}\n",
        ),
        ("c/pubspec.yaml", "name: c\n"),
        (
            "c/test/c_test.dart",
            "import '../../a/test/fakes.dart';\nvoid main() {}\n",
        ),
        ("d/pubspec.yaml", "name: d\n"),
        ("d/test/d_test.dart", TEST),
    ];
    for (name, file, wanted) in [
        ("import", "a/lib/a.dart", "test b"),
        ("path", "a/test/fakes.dart", "test c"),
    ] {
        let project = Project::new(&format!("dart-jobs-uses-{name}"), &base, &[(file, CODE)])?;
        project.tests("b", "test/b_test.dart", true, "")?;
        project.tests("c", "test/c_test.dart", true, COVERED)?;
        let said = project.run("verify", i32::from(name == "import"))?;
        assert!(!said.contains("cannot be trusted"), "{said}");
        assert_eq!(project.starts()?, [wanted], "{name}");
    }
    Ok(())
}

#[test]
fn a_package_that_uses_a_changed_one_through_a_package_outside_is_tested() -> Fine {
    let base = [
        ("a/pubspec.yaml", "name: a\n"),
        ("a/lib/a.dart", "int a() => 0;\n"),
        ("b/pubspec.yaml", "name: b\ndependencies: {mid: any}\n"),
        ("b/lib/b.dart", "import 'package:mid/mid.dart';\n"),
        (
            "b/test/b_test.dart",
            "import 'package:b/b.dart';\nvoid main() {}\n",
        ),
    ];
    let project = Project::new("dart-jobs-uses-mid", &base, &[("a/lib/a.dart", CODE)])?;
    let outside = project.root.with_file_name("cache");
    let mid = "name: mid\ndependencies:\n  deep: any\n";
    write(&outside, "mid/pubspec.yaml", mid)?;
    let deep = "name: deep\ndependencies:\n  a: any\n";
    write(&outside, "deep/pubspec.yaml", deep)?;
    let own = r#"{"name":"b","rootUri":"../","packageUri":"lib/"}"#;
    let others = ["mid", "deep"].map(|name| {
        format!(r#"{{"name":"{name}","rootUri":"../../../cache/{name}","packageUri":"lib/"}}"#)
    });
    let list = format!(
        r#"{{"configVersion":2,"packages":[{own},{}]}}"#,
        others.join(",")
    );
    write(&project.root, "b/.dart_tool/package_config.json", &list)?;
    project.tests("b", "test/b_test.dart", false, "")?;
    project.run("verify", 1)?;
    assert_eq!(project.starts()?, ["test b"]);
    Ok(())
}

#[test]
fn a_change_that_needs_no_dart_test_says_so() -> Fine {
    let edits = [(
        "test/page_test.dart",
        "@TestOn('browser')\nlibrary;\nvoid main() {}\n",
    )];
    let project = Project::new("dart-jobs-none", &APP[..2], &edits)?;
    let said = project.run("verify", 0)?;
    let line = "no test ran, because the change needs no test that this command starts";
    assert!(said.contains(line), "{said}");
    Ok(())
}

#[test]
fn a_kept_flutter_with_no_dart_sdk_yet_stops_the_dart_jobs() -> Fine {
    let base = [APP, &[(".fvmrc", r#"{"flutter": "3.47.9"}"#)]].concat();
    let project = Project::new("dart-jobs-flutter-new", &base, &[("lib/a.dart", CODE)])?;
    let kept = project.home().join("fvm/versions/3.47.9");
    flutter(&kept, "3.47.9", "kept")?;
    fs::remove_dir_all(kept.join("bin/cache/dart-sdk"))?;
    let said = project.run("check", 1)?;
    assert!(
        said.contains("has no Dart SDK yet. Next step: run flutter --version"),
        "{said}"
    );
    assert!(project.starts()?.is_empty(), "{said}");
    Ok(())
}

#[test]
fn a_broken_pubspec_stops_only_a_change_in_its_own_folder() -> Fine {
    let base = [
        APP,
        &[
            ("testdata/broken/pubspec.yaml", "name: ["),
            ("testdata/broken/test/b_test.dart", TEST),
        ],
    ]
    .concat();
    let project = Project::new("dart-jobs-broken", &base, &[("lib/a.dart", CODE)])?;
    project.tests("project", "test/a_test.dart", true, COVERED)?;
    for command in ["check", "verify"] {
        let said = project.run(command, 0)?;
        assert!(
            said.contains("not judged by any job: a folder with a pubspec.yaml that cannot be read counts as no Dart package, 1 package file, first testdata/broken/pubspec.yaml"),
            "{said}"
        );
    }
    write(&project.root, "testdata/broken/lib/b.dart", CODE)?;
    let said = project.run("check", 1)?;
    assert!(
        said.contains("testdata/broken/pubspec.yaml cannot be read"),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_package_that_goes_away_starts_the_tests_of_all_others() -> Fine {
    let base = [
        ("one/pubspec.yaml", "name: one\n"),
        ("one/test/a_test.dart", TEST),
        ("two/pubspec.yaml", "name: two\n"),
        ("two/lib/b.dart", CODE),
    ];
    let project = Project::new("dart-jobs-away", &base, &[])?;
    fs::remove_dir_all(project.root.join("two"))?;
    project.tests("one", "test/a_test.dart", false, "")?;
    project.run("verify", 1)?;
    assert_eq!(project.starts()?, ["test one"]);
    Ok(())
}

#[test]
fn a_package_that_loses_its_pubspec_is_refused_while_its_files_stay() -> Fine {
    let base = [
        ("pubspec.yaml", "name: top\n"),
        ("one/pubspec.yaml", "name: one\n"),
        ("one/test/a_test.dart", TEST),
    ];
    let project = Project::new("dart-jobs-lost", &base, &[])?;
    fs::remove_file(project.root.join("one/pubspec.yaml"))?;
    let said = project.run("check", 1)?;
    assert!(
        said.contains("one/test/a_test.dart"),
        "tests that stay: {said}"
    );
    write(&project.root, ".git/info/exclude", "one/\n")?;
    let said = project.run("check", 1)?;
    assert!(
        said.contains("one/test/a_test.dart"),
        "and that Git ignores: {said}"
    );
    Ok(())
}

#[test]
fn data_of_a_test_and_a_package_of_scripts_ask_for_no_dart_test() -> Fine {
    let base = [
        ("pubspec.yaml", "name: own\n"),
        ("fixtures/one/pubspec.yaml", "name: one\n"),
        ("web/package.json", "{\"private\": true}\n"),
        ("test/a_test.dart", "void main() {}\n"),
    ];
    let edits = [("web/note.txt", "a\n")];
    let project = Project::new("dart-jobs-data", &base, &edits)?;
    project.run("verify", 0)?;
    assert!(
        project.starts()?.is_empty(),
        "a file of the inner package.json"
    );
    write(&project.root, "fixtures/one/lib/a.dart", CODE)?;
    project.tests("project", "test/a_test.dart", true, "")?;
    project.run("verify", 0)?;
    assert_eq!(
        project.starts()?,
        ["test project"],
        "its lines need no test"
    );
    Ok(())
}

#[test]
fn a_test_with_a_package_that_can_start_a_program_or_read_a_file_always_starts() -> Fine {
    let runner = "import 'package:test_process/test_process.dart';\nvoid main() {}\n";
    let kit = "import 'dart:io';\nimport 'package:test/test.dart';\n";
    let edits = [
        ("lib/a.dart", CODE),
        ("lib/kit.dart", kit),
        ("test/b_test.dart", runner),
        (
            "test/deep/c_test.dart",
            "import 'package:own/kit.dart';\nvoid main() {}\n",
        ),
        (
            "test/deep/d_test.dart",
            "import 'package:mocktail/mocktail.dart';\nvoid main() {}\n",
        ),
    ];
    let project = Project::new("dart-reach-packages", LINKED, &edits)?;
    git(&project.root, &["add", "-A"])?;
    git(&project.root, &["commit", "-q", "-m", "more"])?;
    let project = Project {
        base: git(&project.root, &["rev-parse", "HEAD"])?,
        ..project
    };
    write(&project.root, "lib/a.dart", "int a() => 5;\n")?;
    let four = "test/a_test.dart test/b_test.dart test/deep/c_test.dart test/io_test.dart";
    project.tests("project", four, true, REACHED)?;
    project.run("verify", 0)?;
    let words = fs::read_to_string(project.home().join("words.project"))?;
    assert!(words.trim_end().ends_with(four), "{words}");
    Ok(())
}

const SLANG_APP: Named = &[
    ("pubspec.yaml", "name: own\ndependencies:\n  slang: any\n"),
    (".gitignore", ".dart_tool/\n*.g.dart\n"),
    ("lib/a.dart", "int a() => 0;\n"),
    ("lib/i18n/en.i18n.json", "{\"portal\": 1}\n"),
];
const STRINGS: &str = "lib/i18n/strings.g.dart";

fn translated(name: &str, edits: Named) -> Result<Project, Box<dyn Error>> {
    let project = Project::new(name, SLANG_APP, edits)?;
    let slang = r#"{"name":"slang","rootUri":"../../slang","packageUri":"lib/"},{"name":"own""#;
    let list = CONFIG.replace(r#"{"name":"own""#, slang);
    write(&project.root, ".dart_tool/package_config.json", &list)?;
    fs::create_dir_all(project.root.with_file_name("slang"))?;
    Ok(project)
}

fn runs_slang(project: &Project) -> Result<usize, Box<dyn Error>> {
    let starts = project.starts()?;
    Ok(starts
        .iter()
        .filter(|line| line.contains("slang.dart"))
        .count())
}

#[test]
fn a_translation_that_the_generated_file_does_not_hold_stops_check() -> Fine {
    let edits = [
        ("lib/i18n/en.i18n.json", "{\"other\": 1}\n"),
        (STRINGS, "/// Built on 1\n{\"portal\": 1}\n"),
    ];
    let project = translated("dart-jobs-slang-old", &edits)?;
    let said = project.run("check", 1)?;
    assert!(said.contains(STRINGS), "{said}");
    assert!(said.contains("Run `dart run slang` in"), "{said}");
    let kept = fs::read_to_string(project.root.join(STRINGS))?;
    assert_eq!(
        kept, "/// Built on 1\n{\"portal\": 1}\n",
        "check writes nothing"
    );

    write(&project.root, STRINGS, "/// Built on 2\n{\"other\": 1}\n")?;
    project.starts()?;
    project.run("check", 0)?;
    assert_eq!(runs_slang(&project)?, 1);
    write(&project.root, "lib/a.dart", "int a() => 2;\n")?;
    write(&project.root, STRINGS, "/// Built on 3\n{\"other\": 1}\n")?;
    project.run("check", 0)?;
    assert_eq!(runs_slang(&project)?, 0, "the pass is known");
    write(&project.root, STRINGS, "/// Built on 3\n{\"portal\": 1}\n")?;
    project.run("check", 1)?;
    Ok(())
}

#[test]
fn a_formatted_translation_file_fits_and_a_missing_one_is_left_to_the_analyzer() -> Fine {
    let edits = [
        ("lib/a.dart", "int a() => 1;\n"),
        ("lib/i18n/en.i18n.json", "{\"portal\": 1;}\n"),
        (STRINGS, "/// Built on 1\n{\"portal\": 1 ;}\n"),
    ];
    let project = translated("dart-jobs-slang-format", &edits)?;
    project.run("check", 0)?;
    let edits = [("lib/a.dart", "int a() => 1;\n")];
    translated("dart-jobs-slang-missing", &edits)?.run("check", 0)?;
    Ok(())
}

#[test]
fn a_changed_text_or_name_of_texts_ends_a_known_pass() -> Fine {
    let edits = [(STRINGS, "/// Built on 1\n{\"portal\": 1}\n")];
    let project = translated("dart-jobs-slang-known", &edits)?;
    write(&project.root, "lib/a.dart", "int a() => 1;\n")?;
    project.run("check", 0)?;
    write(&project.root, "lib/i18n/en.i18n.json", "{\"later\": 1}\n")?;
    let said = project.run("check", 1)?;
    assert!(said.contains("old-translations"), "{said}");
    Ok(())
}

#[test]
fn a_written_file_that_stays_after_a_new_output_name_stops_check() -> Fine {
    let edits = [
        ("slang.yaml", "output_file_name: other.g.dart\n"),
        ("lib/i18n/en.i18n.json", "{\"later\": 1}\n"),
        (
            "lib/i18n/older.g.dart",
            "/// Generated file. Do not edit.\n/// To regenerate, run: `dart run slang`\n",
        ),
    ];
    let project = translated("dart-jobs-slang-renamed", &edits)?;
    let said = project.run("check", 1)?;
    assert!(said.contains("lib/i18n/older.g.dart"), "{said}");
    Ok(())
}

#[test]
fn a_package_with_slang_and_no_texts_of_its_own_is_not_judged() -> Fine {
    let edits = [
        ("lib/a.dart", "int a() => 1;\n"),
        ("lib/i18n/en.i18n.json", ""),
        ("inner/pubspec.yaml", "name: inner\n"),
        ("inner/lib/en.i18n.json", "{\"portal\": 1}\n"),
    ];
    let project = translated("dart-jobs-slang-inner", &edits)?;
    fs::remove_file(project.root.join("lib/i18n/en.i18n.json"))?;
    project.run("check", 0)?;
    assert_eq!(runs_slang(&project)?, 0);
    Ok(())
}

#[test]
fn texts_that_the_tool_formats_are_formatted_in_the_language_of_the_package() -> Fine {
    let edits = [
        ("lib/a.dart", "int a() => 1;\n"),
        ("slang.yaml", "format:\n  enabled: true\n"),
        (STRINGS, "{\"portal\": 1}\n\"languageVersion\":\"3.5\"\n"),
    ];
    let project = translated("dart-jobs-slang-language", &edits)?;
    let list = ".dart_tool/package_config.json";
    let old = fs::read_to_string(project.root.join(list))?;
    let named = "{\"name\":\"own\",\"languageVersion\":\"3.5\"";
    write(
        &project.root,
        list,
        &old.replace("{\"name\":\"own\"", named),
    )?;
    project.run("check", 0)?;
    assert_eq!(runs_slang(&project)?, 1);
    Ok(())
}

#[test]
fn texts_with_random_names_are_told_and_not_judged() -> Fine {
    let settings = "obfuscation:\n  enabled: true\n";
    let edits = [
        ("slang.yaml", settings),
        ("lib/i18n/en.i18n.json", "{\"later\": 1}\n"),
        (STRINGS, "{\"portal\": 1}\n"),
    ];
    let project = translated("dart-jobs-slang-random", &edits)?;
    let said = project.run("check", 0)?;
    assert!(
        said.contains("not judged by dart-analyze: the translations"),
        "{said}"
    );
    write(
        &project.root,
        "slang.yaml",
        &format!("{settings}  secret: abc\n"),
    )?;
    let said = project.run("check", 1)?;
    assert!(said.contains("old-translations"), "{said}");
    Ok(())
}

#[test]
fn translations_that_slang_cannot_read_stop_check_with_its_words() -> Fine {
    let edits = [("lib/i18n/en.i18n.json", "{broken\n"), (STRINGS, "{}\n")];
    let project = translated("dart-jobs-slang-broken", &edits)?;
    let said = project.run("check", 1)?;
    assert!(said.contains("File: lib/i18n/en.i18n.json"), "{said}");
    Ok(())
}

const LOOSE: &str = "int first(int a, int b) { return a + b; }\n\nString never(String name,\n    int count) {\n  if (count > 1) { return name; }\n      return \"x$name\";\n}\n";
const TIDY: &str = "int first(int a, int b) {\n  return b + a;\n}\n\nString never(String name, int count) {\n  if (count > 1) {\n    return name;\n  }\n  return \"x$name\";\n}\n";

#[test]
fn a_dart_line_that_only_the_format_moved_owes_no_test_and_a_changed_one_does() -> Fine {
    let base = [APP, &[("lib/old.dart", LOOSE)]].concat();
    let project = Project::new("dart-jobs-moved", &base, &[("lib/old.dart", TIDY)])?;
    let lcov = "SF:lib/old.dart\nDA:1,1\nDA:2,1\nDA:5,0\nDA:6,0\nDA:7,0\nDA:9,0\nend_of_record\n";
    project.tests("project", "test/a_test.dart", true, lcov)?;
    project.run("verify", 0)?;
    for (from, to) in [
        ("\"x$name\"", "\"x $name\""),
        ("\"x$name", "\" x$name"),
        ("count > 1", "count > 2"),
    ] {
        write(&project.root, "lib/old.dart", &TIDY.replace(from, to))?;
        let said = project.run("verify", 1)?;
        assert!(
            said.contains("no test reaches this line (dart-lines-covered)"),
            "{to}: {said}"
        );
    }
    Ok(())
}

const USER: &str = "int age = 3;\n\nint older(int by) {\n  return age + by;\n}\n\nint younger(int by) => age - by;\n";
const HOME: &str =
    "import 'package:own/user.dart';\n\nString home() {\n  return 'Hello ${older(1)}';\n}\n";

fn untested(name: &str) -> Result<Project, Box<dyn Error>> {
    let more = [("lib/user.dart", USER), ("lib/home.dart", HOME)];
    let project = Project::new(name, &[APP, &more].concat(), &[])?;
    let lcov = "SF:lib/user.dart\nDA:3,1\nDA:4,1\nDA:7,1\nend_of_record\nSF:lib/person.dart\nDA:3,1\nDA:4,1\nDA:7,1\nend_of_record\n";
    project.tests("project", "test/a_test.dart", true, lcov)?;
    Ok(project)
}

#[test]
fn an_untested_dart_file_owes_nothing_for_directives_comments_annotations_and_renames() -> Fine {
    let project = untested("dart-jobs-quiet")?;
    let root = &project.root;
    let home = |from: &str, to: &str| write(root, "lib/home.dart", &HOME.replace(from, to));
    for (from, to) in [
        (
            "\nString",
            "\n/// The greeting.\n@pragma('vm:entry-point')\nString",
        ),
        (
            "\n\nString",
            "\nimport 'dart:math';\nexport 'user.dart';\n\nString",
        ),
    ] {
        home(from, to)?;
        project.run("verify", 0)?;
    }
    let part = "part of 'user.dart';\n\n/* A greeting. */\n";
    write(root, "lib/piece.dart", part)?;
    home("\n\nString", "\npart 'piece.dart';\n\nString")?;
    write(root, "lib/named.dart", "library;\n\nexport 'user.dart';\n")?;
    project.run("verify", 0)?;
    fs::remove_file(root.join("lib/piece.dart"))?;
    fs::remove_file(root.join("lib/named.dart"))?;
    home("", "")?;
    fs::rename(root.join("lib/home.dart"), root.join("lib/start.dart"))?;
    project.run("verify", 0)?;
    fs::rename(root.join("lib/start.dart"), root.join("lib/home.dart"))?;
    fs::remove_file(root.join("lib/user.dart"))?;
    write(root, "lib/person.dart", &USER.replace("older", "aged"))?;
    let moved = HOME.replace("user.dart", "person.dart");
    write(root, "lib/home.dart", &moved.replace("older", "aged"))?;
    project.run("verify", 0)?;
    Ok(())
}

#[test]
fn an_untested_dart_file_owes_a_test_for_a_changed_value_or_another_call() -> Fine {
    let project = untested("dart-jobs-real")?;
    let root = &project.root;
    for (from, to) in [
        ("Hello", "Hello "),
        ("older(1)", "older(2)"),
        ("older(1)", "younger(1)"),
        ("older(1)", "-older(1)"),
        ("older(1)", "other(1)"),
    ] {
        write(root, "lib/home.dart", &HOME.replace(from, to))?;
        let said = project.run("verify", 1)?;
        assert!(said.contains("lib/home.dart"), "{to}: {said}");
    }
    write(root, "lib/home.dart", &HOME.replace("older", "younger"))?;
    let gone = USER.replace("int older(int by) {\n  return age + by;\n}\n\n", "");
    write(root, "lib/user.dart", &gone)?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("lib/home.dart"), "a swap: {said}");
    Ok(())
}

const LOADED: Named = &[
    ("pubspec.yaml", "name: own\n"),
    (
        "lib/close.dart",
        "enum Kind { near, far }\n\nabstract class Page {\n  int shut();\n}\n\nint close(int by) {\n  return by - 1;\n}\n",
    ),
    (
        "lib/screen.dart",
        "import 'close.dart';\n\nclass Screen extends Page {\n  @override\n  int shut() {\n    return 1;\n  }\n\n  @override\n  String toString() {\n    return Kind.near.name;\n  }\n\n  int back(int by) {\n    return close(by) + shut();\n  }\n}\n",
    ),
    ("test/a_test.dart", TEST),
];

/// Changes both files of `LOADED`, which a test loads, and runs no line of them.
fn renamed(name: &str, words: &[(&str, &str)]) -> Result<(bool, String), Box<dyn Error>> {
    let project = Project::new(&format!("dart-renamed-{name}"), LOADED, &[])?;
    let mut lcov = String::new();
    for (file, text) in LOADED.iter().filter(|(file, _)| file.starts_with("lib/")) {
        let mut text = (*text).to_owned();
        for (from, to) in words {
            text = text.replace(from, to);
        }
        write(&project.root, file, &text)?;
        let lines = (1..=text.lines().count()).map(|line| format!("DA:{line},0\n"));
        lcov += &format!(
            "SF:{file}\nDA:1,1\n{}end_of_record\n",
            lines.collect::<String>()
        );
    }
    project.tests("project", "test/a_test.dart", true, &lcov)?;
    let mut program = project.program()?;
    let records = project.root.with_file_name("records");
    program.args(["verify", "--base", &project.base, "--records"]);
    let out = program.arg(records).output()?;
    Ok((out.status.success(), text(&out)?))
}

#[test]
fn a_pure_rename_owes_no_dart_test_in_a_file_that_a_test_loads() -> Fine {
    for (name, words) in [
        ("function", &[("close(", "closeOne(")][..]),
        ("method", &[("shut(", "shutAll(")]),
        ("class", &[("Screen", "Window")]),
    ] {
        let (is_fine, said) = renamed(name, words)?;
        assert!(is_fine, "{name}: {said}");
    }
    Ok(())
}

#[test]
fn a_rename_that_changes_what_the_code_does_owes_a_dart_test() -> Fine {
    for (name, words, line) in [
        (
            "act",
            &[("close(by) +", "close(by) -")][..],
            "lib/screen.dart:15 ",
        ),
        (
            "both",
            &[("close(", "closeOne("), ("+ shut", "- shut")],
            "lib/screen.dart:15 ",
        ),
        ("value", &[("near", "beside")], "lib/screen.dart:11 "),
        (
            "framework",
            &[("toString", "asText")],
            "lib/screen.dart:10 ",
        ),
        ("taken", &[("close(", "back(")], "lib/screen.dart:15 "),
        (
            "call",
            &[("return close(", "return open(")],
            "lib/screen.dart:15 ",
        ),
    ] {
        let (is_fine, said) = renamed(name, words)?;
        assert!(!is_fine && said.contains(line), "{name}: {said}");
    }
    Ok(())
}

/// Changes `lib/a.dart` in a project whose other Dart file is `lib/b.dart`, and runs no line of either.
fn owes_after(name: &str, (old, new): (&str, &str), beside: &str) -> Result<bool, Box<dyn Error>> {
    let files = [
        ("pubspec.yaml", "name: own\n"),
        ("lib/a.dart", old),
        ("lib/b.dart", beside),
        ("test/a_test.dart", TEST),
    ];
    let project = Project::new(&format!("dart-name-{name}"), &files, &[])?;
    write(&project.root, "lib/a.dart", new)?;
    let lines = (1..=new.lines().count()).map(|line| format!("DA:{line},0\n"));
    let lcov = format!(
        "SF:lib/a.dart\n{}end_of_record\n",
        lines.collect::<String>()
    );
    project.tests("project", "test/a_test.dart", true, &lcov)?;
    let mut program = project.program()?;
    let records = project.root.with_file_name("records");
    program.args(["verify", "--base", &project.base, "--records"]);
    let out = program.arg(records).output()?;
    let said = text(&out)?;
    let is_owed = said.contains("lib/a.dart:");
    assert_eq!(is_owed, !out.status.success(), "{name}: {said}");
    Ok(is_owed)
}

/// Each name with the old and the new text of a file, and the text of the file beside it.
type Renaming = (&'static str, (&'static str, &'static str), &'static str);

fn check_renames(cases: &[Renaming], is_owed: bool) -> Fine {
    let mut wrong = Vec::new();
    for (name, texts, beside) in cases {
        if owes_after(name, *texts, beside)? != is_owed {
            wrong.push(*name);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    Ok(())
}

#[test]
fn a_rename_that_leaves_the_old_name_to_another_declaration_owes_a_dart_test() -> Fine {
    let cases: &[Renaming] = &[
        (
            "parameter",
            (
                "const rate = 5;\nint f(int rate) => rate * 2;\n",
                "const rate = 5;\nint f(int own) => rate * 2;\n",
            ),
            "",
        ),
        (
            "local",
            (
                "const rate = 5;\nint f(int by) {\n  final rate = by;\n  print(by);\n  return rate;\n}\n",
                "const rate = 5;\nint f(int by) {\n  final own = by;\n  print(by);\n  return rate;\n}\n",
            ),
            "",
        ),
        (
            "forgotten",
            (
                "const rate = 5;\nint f(int by) {\n  final rate = by;\n  print(rate);\n  return rate;\n}\n",
                "const rate = 5;\nint f(int by) {\n  final own = by;\n  print(own);\n  return rate;\n}\n",
            ),
            "",
        ),
        (
            "hidden-field",
            (
                "import 'b.dart';\n\nclass B extends A {\n  int size = 2;\n  int area() => size;\n}\n",
                "import 'b.dart';\n\nclass B extends A {\n  int own = 2;\n  int area() => size;\n}\n",
            ),
            "class A {\n  int size = 1;\n}\n",
        ),
        (
            "own-field",
            (
                "import 'b.dart';\n\nclass B extends A {\n  int size = 2;\n  int area() => this.size;\n}\n",
                "import 'b.dart';\n\nclass B extends A {\n  int own = 2;\n  int area() => this.size;\n}\n",
            ),
            "class A {\n  int size = 1;\n}\n",
        ),
        (
            "child",
            (
                "class A {\n  int size() => 1;\n}\n\nint f(A a) => a.size();\n",
                "class A {\n  int own() => 1;\n}\n\nint f(A a) => a.own();\n",
            ),
            "import 'a.dart';\n\nclass B extends A {\n  int size() => 2;\n}\n",
        ),
        (
            "mixin",
            (
                "mixin M {\n  int size() => 2;\n}\n",
                "mixin M {\n  int own() => 2;\n}\n",
            ),
            "import 'a.dart';\n\nclass A {\n  int size() => 1;\n}\n\nclass B extends A with M {}\n\nint f(B b) => b.size();\n",
        ),
        (
            "beside-mixin",
            (
                "class A {\n  int size() => 1;\n}\n\nint f(A a) => a.size();\n",
                "class A {\n  int own() => 1;\n}\n\nint f(A a) => a.own();\n",
            ),
            "import 'a.dart';\n\nmixin M {\n  int size() => 2;\n}\n\nclass B extends A with M {}\n",
        ),
        (
            "other-file",
            (
                "class A {\n  int size() => 1;\n}\n",
                "class A {\n  int own() => 1;\n}\n",
            ),
            "import 'a.dart';\nimport 'package:c/c.dart';\n\nclass B extends A {\n  int f() => size();\n}\n",
        ),
    ];
    check_renames(cases, true)
}

#[test]
fn a_new_name_for_what_other_code_calls_unseen_owes_a_dart_test() -> Fine {
    let cases: &[Renaming] = &[
        (
            "json",
            (
                "class A {\n  Map toJson() => {};\n}\n",
                "class A {\n  Map asMap() => {};\n}\n",
            ),
            "",
        ),
        (
            "text",
            (
                "class A {\n  String toString() => 'a';\n}\n",
                "class A {\n  String asText() => 'a';\n}\n",
            ),
            "",
        ),
        (
            "main",
            ("void main() => print(1);\n", "void start() => print(1);\n"),
            "",
        ),
        (
            "parent",
            (
                "class A extends m.State<B> {\n  void begin() => print(1);\n}\n",
                "class A extends m.State<B> {\n  void dispose() => print(1);\n}\n",
            ),
            "",
        ),
        (
            "far-parent",
            (
                "class A extends Own {\n  void begin() => print(1);\n}\n",
                "class A extends Own {\n  void dispose() => print(1);\n}\n",
            ),
            "abstract class Own with ChangeNotifier {}\n",
        ),
        (
            "column",
            (
                "class Users extends Table {\n  IntColumn get age => integer()();\n}\n",
                "class Users extends Table {\n  IntColumn get years => integer()();\n}\n",
            ),
            "",
        ),
        (
            "extension",
            (
                "extension X on String {\n  bool get isBlank => true;\n}\n\nbool f(String a) => a.isBlank;\n",
                "extension X on String {\n  bool get isEmpty => true;\n}\n\nbool f(String a) => a.isEmpty;\n",
            ),
            "",
        ),
        (
            "pattern",
            (
                "double f(Size a) {\n  final Size(:width) = a;\n  return width;\n}\n",
                "double f(Size a) {\n  final Size(:height) = a;\n  return height;\n}\n",
            ),
            "",
        ),
    ];
    check_renames(cases, true)
}

#[test]
fn a_whole_rename_owes_no_dart_test_when_the_old_name_lives_on_elsewhere() -> Fine {
    let cases: &[Renaming] = &[
        (
            "own-parameter",
            (
                "int f(int rate) => rate * 2;\nint g(int rate) => rate * 3;\n",
                "int f(int own) => own * 2;\nint g(int rate) => rate * 3;\n",
            ),
            "",
        ),
        (
            "field",
            (
                "class A extends Base {\n  final int _size = 1;\n  int size() => _size;\n}\n",
                "class A extends Base {\n  final int _own = 1;\n  int size() => _own;\n}\n",
            ),
            "abstract class Base {}\n\nclass C extends Far {\n  final int _size = 2;\n  int f() => _size;\n}\n",
        ),
        (
            "member",
            (
                "class A extends Base {\n  int size() => 1;\n}\n\nint f(A a) => a.size();\n",
                "class A extends Base {\n  int own() => 1;\n}\n\nint f(A a) => a.own();\n",
            ),
            "abstract class Base {}\n\nint g(int size) => size + 1;\n",
        ),
        (
            "override",
            (
                "class A extends Far {\n  @override\n  int f(int by) {\n    final rate = by;\n    return rate;\n  }\n}\n",
                "class A extends Far {\n  @override\n  int f(int to) {\n    final own = to;\n    return own;\n  }\n}\n",
            ),
            "",
        ),
        (
            "static",
            (
                "class A extends Far {\n  static int size() => 1;\n}\n\nint f() => A.size();\n",
                "class A extends Far {\n  static int own() => 1;\n}\n\nint f() => A.own();\n",
            ),
            "",
        ),
    ];
    check_renames(cases, false)
}

#[test]
fn a_rename_in_a_long_chain_of_conditions_is_judged_in_time() -> Fine {
    let chain = |name: &str| {
        let arms: Vec<String> = (0..300)
            .map(|at| format!("if ({name} == {at}) {{\n    print({name});\n  }}"))
            .collect();
        format!("void f(int {name}) {{\n  {}\n}}\n", arms.join(" else "))
    };
    let start = std::time::Instant::now();
    assert!(!owes_after("chain", (&chain("rate"), &chain("own")), "")?);
    let took = start.elapsed();
    assert!(took.as_secs() < 8, "{took:?}");
    Ok(())
}

/// `feed` holds tests that read files of the web package, of a folder with no package and of another Dart package.
const READING: Named = &[
    ("web/package.json", "{\"name\":\"web\"}\n"),
    ("web/src/options.ts", "export const kinds = ['a'];\n"),
    ("web/src/other.ts", "export const other = 1;\n"),
    ("web/src/calls/one.ts", "export const one = 1;\n"),
    ("scripts/ids.json", "{}\n"),
    ("scripts/near.json", "{}\n"),
    ("apps/kit/pubspec.yaml", "name: kit\n"),
    ("apps/kit/lib/k.dart", "int k() => 0;\n"),
    ("apps/kit/test/k_test.dart", "void main() {}\n"),
    ("apps/feed/pubspec.yaml", "name: feed\n"),
    ("apps/feed/lib/f.dart", "int f() => 0;\n"),
    (
        "apps/feed/test/options_test.dart",
        "import 'dart:io';\nfinal text = File('../../web/src/options.ts').readAsStringSync();\nvoid main() {}\n",
    ),
    (
        "apps/feed/test/calls_test.dart",
        "import 'dart:io';\nconst calls = '../../web/src/calls';\nfinal text = File('$calls/one.ts').readAsStringSync();\nvoid main() {}\n",
    ),
    (
        "apps/feed/test/support/ids.dart",
        "import 'dart:io';\nString ids(String name) => File('../../scripts/$name.json').readAsStringSync();\n",
    ),
    (
        "apps/feed/test/ids_test.dart",
        "import 'support/ids.dart';\nvoid main() {}\n",
    ),
    (
        "apps/feed/test/kit_test.dart",
        "import 'dart:io';\nfinal text = File('../kit/lib/k.dart').readAsStringSync();\nvoid main() {}\n",
    ),
    (
        "apps/feed/test/plain_test.dart",
        "import 'dart:io';\nfinal text = File('test/plain.txt');\nfinal bad = '../x';\nvoid main() {}\n",
    ),
];

/// The test files of `feed` that a change of `edited` starts, which all pass.
fn read_by(base: Named, edited: &str) -> Result<String, Box<dyn Error>> {
    let name = edited.replace(['/', '.'], "-");
    let project = Project::new(&format!("dart-reads-{name}"), base, &[])?;
    write(&project.root, edited, "// Another text.\n")?;
    let files = base.iter().map(|(file, _)| *file);
    let files = files.filter_map(|file| file.strip_prefix("apps/feed/"));
    let tests: Vec<&str> = files.filter(|file| file.ends_with("_test.dart")).collect();
    project.tests("feed", &tests.join(" "), true, "")?;
    project.tests("kit", "test/k_test.dart", true, "")?;
    let mut program = project.program()?;
    let records = project.root.with_file_name("records");
    program.args(["verify", "--base", &project.base, "--records"]);
    text(&program.arg(records).output()?)?;
    let words = project.home().join("words.feed");
    let words = fs::read_to_string(words).unwrap_or_default();
    let names = words.split_whitespace();
    let names = names.filter_map(|word| word.strip_prefix("test/"));
    Ok(names.collect::<Vec<_>>().join(" "))
}

#[test]
fn a_changed_file_starts_the_dart_tests_of_another_package_that_name_its_path() -> Fine {
    for (edited, wanted) in [
        ("web/src/options.ts", "options_test.dart"),
        ("web/src/calls/one.ts", "calls_test.dart"),
        ("web/src/other.ts", ""),
        ("scripts/ids.json", "ids_test.dart"),
        ("apps/kit/lib/k.dart", "kit_test.dart"),
        ("apps/kit/test/k_test.dart", ""),
        ("notes.txt", ""),
    ] {
        assert_eq!(read_by(READING, edited)?, wanted, "{edited}");
    }
    Ok(())
}

#[test]
fn a_dart_test_that_fails_after_a_change_in_another_language_stops_verify() -> Fine {
    let edits = [("web/src/options.ts", "export const kinds = ['b'];\n")];
    let project = Project::new("dart-reads-stop", READING, &edits)?;
    project.tests("feed", "test/options_test.dart", false, "")?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("apps/feed/test/options_test.dart"), "{said}");
    assert!(said.contains("(dart-test)"), "{said}");
    assert_eq!(project.jobs()?, ["dart-test"]);
    Ok(())
}

#[test]
fn a_dart_test_that_puts_the_path_together_is_started_by_the_first_folder_or_by_a_walk() -> Fine {
    let with = |text: &'static str| -> Vec<(&'static str, &'static str)> {
        let kept = READING
            .iter()
            .filter(|(file, _)| !file.contains("/feed/test/"));
        let kept = kept.copied();
        kept.chain([
            ("apps/feed/test/built_test.dart", text),
            ("apps/feed/test/z_test.dart", "void main() {}\n"),
        ])
        .collect()
    };
    let parted = with(
        "import 'dart:io';\nfinal root = Directory('../..');\nfinal text = File([root.path, 'web', 'src', 'other.ts'].join('/'));\nvoid main() {}\n",
    );
    assert_eq!(read_by(&parted, "web/src/other.ts")?, "built_test.dart");
    assert_eq!(read_by(&parted, "scripts/ids.json")?, "");
    let walked = with(
        "import 'dart:io';\nfinal all = Directory.current.parent.parent.listSync(recursive: true);\nvoid main() {}\n",
    );
    assert_eq!(read_by(&walked, "scripts/near.json")?, "built_test.dart");
    let word = with("import 'dart:io';\nfinal kind = 'web';\nvoid main() {}\n");
    assert_eq!(read_by(&word, "web/src/other.ts")?, "");
    let started = with(
        "import 'dart:io';\nfinal run = Process.run('bun', ['../../web/src/options.ts']);\nvoid main() {}\n",
    );
    assert_eq!(read_by(&started, "web/src/other.ts")?, "built_test.dart");
    let env = with(
        "import 'dart:io';\nfinal text = File('${home()}/web/src/other.ts');\nvoid main() {}\n",
    );
    assert_eq!(read_by(&env, "web/src/other.ts")?, "built_test.dart");
    Ok(())
}

/// The text of the one file with this name below a folder.
fn scratch_file(folder: &Path, name: &str) -> Result<String, Box<dyn Error>> {
    let mut open = vec![folder.to_path_buf()];
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                open.push(path);
            } else if path.ends_with(name) {
                return Ok(fs::read_to_string(path)?);
            }
        }
    }
    Err(format!("no {name}").into())
}

const ORDERS: &str = "import 'store.dart';

Future<String?> ownerOf(Store store, String id) async {
  return (await store.get('orders', id))?.owner;
}
";
const ORDERS_TWICE: &str = "import 'store.dart';

Future<String?> ownerOf(Store store, String id) async {
  if (await store.get('orders', id) == null) return null;
  return nameOf(store, id);
}

Future<String?> nameOf(Store store, String id) async =>
    (await store.get('orders', id))?.owner;
";
/// It answers as the counter would: the code that asks twice does so in a request, and the other code does not.
const COUNTING: &str = r#"if [ "$2" = test ] && [ -n "$HARD_ENG_COUNT" ]; then
  cat lib/orders.dart test/orders_test.dart >> "$HOME/ran"
  cat lib/hard_eng_counter.dart > /dev/null || exit 1
  grep -q nameOf lib/orders.dart && cat "$HOME/calls" > "$HARD_ENG_COUNT/log/1.jsonl"
fi
"#;
const CALLS: &str = r#"{"n":1,"e":1,"t":"test/orders_test.dart:5","s":1,"a":["=\"orders\"","=\"o1\""]}
{"k":1,"v":[]}
{"n":2,"e":1,"t":"test/orders_test.dart:5","s":0,"a":["=\"orders\"","=\"o1\""],"w":"test/orders_test.dart","f":["lib/orders.dart:9","lib/orders.dart:5"],"g":["lib/orders.dart:4"]}
{"k":2,"v":[]}
"#;

/// A change that asks twice, with a stand-in for the counter.
fn counted(name: &str, counting: &str) -> Result<Project, Box<dyn Error>> {
    let edits = [("lib/orders.dart", ORDERS_TWICE)];
    let project = Project::new(
        name,
        &[
            ("pubspec.yaml", "name: own\n"),
            (
                "lib/store.dart",
                "class Order {\n  Order(this.owner);\n  final String owner;\n}\n\nabstract class Store {\n  Future<Order?> get(String table, String id);\n}\n",
            ),
            (
                "lib/remote.dart",
                "import 'package:dart_appwrite/dart_appwrite.dart';\nimport 'store.dart';\n\nclass RemoteStore implements Store {\n  @override\n  Future<Order?> get(String table, String id) async => null;\n}\n",
            ),
            ("lib/orders.dart", ORDERS),
            (
                "test/orders_test.dart",
                "import 'package:own/orders.dart';\nimport 'package:test/test.dart';\n\nvoid main() {\n  test('an order has an owner', () async {\n    await ownerOf(store, 'o1');\n  });\n  test('one line', () async => await ownerOf(store, 'o2'));\n}\n",
            ),
        ],
        &edits,
    )?;
    dart_sdk::dart(
        &project.root.with_file_name("sdk/bin/dart"),
        &[counting, SDK].concat(),
    )?;
    // The counter is no code of the project, though Dart covers it too.
    let lcov = "SF:lib/orders.dart\nDA:4,1\nDA:5,1\nDA:9,1\nend_of_record\nSF:lib/hard_eng_counter.dart\nDA:1,0\nend_of_record\n";
    project.tests("tree", "test/orders_test.dart", true, lcov)?;
    fs::write(project.home().join("calls"), CALLS)?;
    Ok(project)
}

#[test]
fn a_dart_test_that_reads_the_code_is_believed_only_in_the_project() -> Fine {
    const READS: &str = r#"[ -z "$HARD_ENG_COUNT" ] ||
  echo '["test/orders_test.dart","lib/orders.dart"]' > "$HARD_ENG_COUNT/read/1.jsonl"
"#;
    let project = counted("db-calls-reads", &[COUNTING, READS].concat())?;
    project.tests("project", "test/orders_test.dart", false, "")?;
    let said = project.run("verify", 1)?;
    assert!(said.contains("Expected: 2"), "{said}");
    let starts = fs::read_to_string(project.home().join("starts"))?;
    assert!(starts.starts_with("test tree\ntest project\n"), "{starts}");
    Ok(())
}

#[test]
fn dart_code_is_counted_in_a_copy_and_the_project_stays_as_it_is() -> Fine {
    let project = counted("db-calls-dart", COUNTING)?;
    let home = project.home();
    let said = project.run("verify", 1)?;
    let line = "lib/orders.dart:9 database-asked-twice: `get(\"orders\", ...)` was already asked in ownerOf (line 4). Pass that on, or name this one fresh... to read again";
    assert!(said.contains(line), "{said}");
    let ran = fs::read_to_string(home.join("ran"))?;
    let starts = fs::read_to_string(home.join("starts"))?;
    assert_eq!(
        starts, "test tree\ntest tree\n",
        "the change, then the base"
    );
    let records = project.root.with_file_name("records");
    let coverage = scratch_file(&records, "dart-test.lcov.info")?;
    assert!(!coverage.contains("hard_eng"), "{coverage}");
    for part in [
        "import 'package:own/hard_eng_counter.dart'; import 'store.dart';",
        "await (~(heCall(0,'get',2,{0:('','orders'),1:('',id)}),heOn(0,store).get('orders', id)))",
        "void main() {setUp(heStart('test/orders_test.dart'));",
        "heStep('test/orders_test.dart:6');await ownerOf",
        "() async => heIs('test/orders_test.dart:8') ? (await ownerOf(store, 'o2')) : throw 0);",
    ] {
        assert!(ran.contains(part), "no {part:?} in {ran}");
    }
    assert_eq!(
        fs::read_to_string(project.root.join("lib/orders.dart"))?,
        ORDERS_TWICE
    );
    assert!(!project.root.join("lib/hard_eng_counter.dart").exists());
    Ok(())
}
