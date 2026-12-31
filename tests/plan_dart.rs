//! `hard-eng plan` with Dart tests. A stand-in for the SDK writes the events that Dart 3.14.5 and Flutter 3.50.4 wrote.

#[path = "command/mod.rs"]
mod command;
mod scratch;

use scratch::scratch;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;

const CRITERIA: &str = "features/total/criteria.json";
const BROKEN: &str = "int sum(int a, int b) => a - b;\n";
const FIXED: &str = "int sum(int a, int b) => a + b;\n";
const TEST: &str = "import 'package:own/sum.dart';\nimport 'package:test/test.dart';\n\nvoid main() {\n  group('sum', () {\n    test('keeps the total', () {\n      expect(sum(2, 3), 5);\n    });\n  });\n}\n";
const NAME: &str = "sum > keeps the total";

/// It writes down each start. A test loads when each file that `lib/sum.dart` names is there, fails by its check while
/// the code holds `a - b`, and stops on an error while it holds `throw`.
const SDK: &str = r#"#!/bin/sh
lock=none; [ -f pubspec.lock ] && lock=$(cat pubspec.lock)
printf '%s | %s\n' "$*" "$lock" >> "$HOME/starts"
case "$*" in
  *"pub get"*)
    case "$*" in *--offline*) [ ! -e "$HOME/online" ] || exit 69;; esac
    [ ! -e "$HOME/pub" ] || { cat "$HOME/pub" >&2; exit 65; }
    mkdir -p .dart_tool; echo '{}' > .dart_tool/package_config.json
    exit 0;;
  *"run build_runner build"*)
    [ ! -e "$HOME/no-build" ] || { echo "no builder" >&2; exit 78; }
    for made in lib/*.g.dart test/*.g.dart; do
      [ -e "$made" ] || continue
      echo "// made" > "$made"
      if grep -q "extra" lib/sum.dart; then echo "int more() => extra();" >> "$made"; fi
    done
    exit 0;;
esac
report=/dev/stdout
for file in "$@"; do
  case "$file" in --file-reporter=json:*) report=${file#--file-reporter=json:};; esac
done
say() { printf '%s\n' "$1" >> "$report"; }
end() { say '{"testID":4,"result":"'"$1"'","skipped":false,"hidden":false,"retried":false,"type":"testDone","time":4}'; say '{"success":'"$2"',"type":"done","time":5}'; exit "$3"; }
say '{"protocolVersion":"0.1.2","runnerVersion":"1.34.0","pid":1,"type":"start","time":0}'
say '{"suite":{"id":0,"platform":"vm","path":"'"$file"'"},"type":"suite","time":0}'
say '{"count":1,"time":0,"type":"allSuites"}'
for name in $(sed -n -e "s/^import '\(.*\)';/\1/p" -e "s/^part '\(.*\)';/\1/p" lib/sum.dart); do
  if [ ! -f "lib/$name" ]; then
    say '{"test":{"id":4,"name":"loading '"$file"'","suiteID":0,"groupIDs":[],"line":null,"url":null},"type":"testStart","time":1}'
    say '{"testID":4,"error":"Failed to load","stackTrace":"","isFailure":false,"type":"error","time":3}'
    end error false 1
  fi
done
say '{"group":{"id":2,"suiteID":0,"parentID":null,"name":"","testCount":1,"line":null,"url":null},"type":"group","time":1}'
say '{"group":{"id":3,"suiteID":0,"parentID":2,"name":"sum","testCount":1,"line":5,"url":null},"type":"group","time":1}'
variant=
if [ -e "$HOME/variants" ]; then
  first=' (variant: TargetPlatform.android)'; [ ! -e "$HOME/bare" ] || first=
  say '{"test":{"id":5,"name":"sum keeps the total'"$first"'","suiteID":0,"groupIDs":[2,3],"line":6,"url":null},"type":"testStart","time":1}'
  say '{"testID":5,"result":"success","skipped":false,"hidden":false,"retried":false,"type":"testDone","time":1}'
  variant=' (variant: TargetPlatform.iOS)'
fi
say '{"test":{"id":4,"name":"sum keeps the total'"$variant"'","suiteID":0,"groupIDs":[2,3],"line":6,"url":null},"type":"testStart","time":1}'
if grep -qs "hides" lib/*.g.dart; then end success true 0; fi
if grep -qs "extra()" lib/*.g.dart test/*.g.dart && ! grep -q "extra" lib/sum.dart; then
  say '{"testID":4,"error":"Failed to load: Method not found: extra","stackTrace":"","isFailure":false,"type":"error","time":3}'
  end error false 1
fi
if grep -q "a - b" lib/sum.dart; then
  if [ -e "$HOME/widget" ]; then
    say '{"testID":4,"messageType":"print","message":"══╡ EXCEPTION CAUGHT BY FLUTTER TEST FRAMEWORK ╞══\nThe following '"$(cat "$HOME/widget")"' was thrown running a test:\nx","type":"print","time":2}'
    say '{"testID":4,"error":"Test failed. See exception logs above.","stackTrace":"","isFailure":false,"type":"error","time":3}'
    end error false 1
  fi
  say '{"testID":4,"error":"Expected: <5>\n  Actual: <-1>\n","stackTrace":"","isFailure":true,"type":"error","time":3}'
  end failure false 1
fi
if grep -q "throw" lib/sum.dart; then
  say '{"testID":4,"error":"Bad state: x","stackTrace":"","isFailure":false,"type":"error","time":3}'
  end error false 1
fi
end success true 0
"#;

struct Project {
    /// The folder of the package.
    root: PathBuf,
    top: PathBuf,
    base: String,
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn write(root: &Path, files: &[(&str, &str)]) -> Tested {
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().ok_or("a file has a folder")?)?;
        fs::write(path, text)?;
    }
    Ok(())
}

fn criteria(kind: &str, file: &str, name: &str) -> String {
    let more = if kind == "regression" {
        r#","fixes":["lib/sum.dart"],"same_cause":["other"]"#
    } else {
        ""
    };
    format!(
        r#"{{"schema_version":1,"outcome":"The total is right","scope":"sum","undo":"revert","flow":"The same way","criteria":[{{"id":"total","text":"The total is the sum","proof":{{"kind":"{kind}","file":"{file}","test":"{name}"{more}}}}}]}}"#
    )
}

fn row() -> String {
    criteria("regression", "test/sum_test.dart", NAME)
}

impl Project {
    fn new(name: &str, folder: &str, manifest: &str) -> Result<Project, Box<dyn Error>> {
        let top = scratch(name)?;
        let sdk = top.join("flutter/bin/cache/dart-sdk");
        write(&sdk, &[("version", "3.14.5\n"), ("bin/dart", SDK)])?;
        write(&top, &[("flutter/bin/flutter", SDK), ("home/none", "")])?;
        for program in ["cache/dart-sdk/bin/dart", "flutter"] {
            let place = top.join("flutter/bin").join(program);
            fs::set_permissions(place, fs::Permissions::from_mode(0o755))?;
        }
        let mut project = Project {
            root: top.join("repo").join(folder),
            top,
            base: String::new(),
        };
        fs::create_dir_all(&project.root)?;
        git(&project.top.join("repo"), &["init", "-q", "-b", "main"])?;
        project.base = project.commit(&[
            (".gitignore", ".dart_tool\noptions.dart\n"),
            ("pubspec.yaml", manifest),
            ("pubspec.lock", "packages: {}\n"),
            ("lib/sum.dart", BROKEN),
        ])?;
        Ok(project)
    }

    fn commit(&self, files: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
        write(&self.root, files)?;
        git(&self.root, &["add", "-A"])?;
        git(
            &self.root,
            &["commit", "-q", "--allow-empty", "-m", "change"],
        )?;
        git(&self.root, &["rev-parse", "HEAD"])
    }

    fn plan(&self, moment: &str) -> Result<(Option<i32>, String), Box<dyn Error>> {
        let bin = self.top.join("flutter/bin");
        let path = format!("{}:/usr/bin:/bin", hard_eng::git::path_text(&bin)?);
        let out = command::program()?
            .args(["plan", "--base", &self.base, "--file", CRITERIA])
            .args(["--moment", moment])
            .env("PATH", path)
            .env("HOME", self.top.join("home"))
            .current_dir(&self.root)
            .output()?;
        let said = String::from_utf8([out.stdout, out.stderr].concat())?;
        Ok((out.status.code(), said))
    }

    /// The test comes first, and the fix behind it.
    fn proved(&self, fix: &str) -> Result<(Option<i32>, String), Box<dyn Error>> {
        self.commit(&[(CRITERIA, &row()), ("test/sum_test.dart", TEST)])?;
        self.commit(&[("lib/sum.dart", fix)])?;
        self.plan("verify")
    }

    fn starts(&self) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.top.join("home/starts"))?)
    }
}

fn says((code, said): &(Option<i32>, String), wanted: i32, texts: &[&str]) {
    assert_eq!(*code, Some(wanted), "{said}");
    for text in texts {
        assert!(said.contains(text), "no {text:?} in:\n{said}");
    }
}

const DART: &str = "name: own\ndev_dependencies:\n  test: any\n";
const FLUTTER: &str = "name: own\ndev_dependencies:\n  flutter_test:\n    sdk: flutter\n";

#[test]
fn a_dart_test_that_fails_on_the_old_code_and_passes_on_the_head_is_proved() -> Tested {
    let project = Project::new("dart-proved", "", DART)?;
    let told = project.proved(FIXED)?;
    says(
        &told,
        0,
        &[
            "row 1 (total): proved; the test of test/sum_test.dart fails on the old code",
            "pass for 1 rows",
        ],
    );
    let starts = project.starts()?;
    let tests: Vec<&str> = starts
        .lines()
        .filter(|one| one.contains(" test "))
        .collect();
    // The old code runs two times, and the head one time.
    assert_eq!(tests.len(), 3, "{starts}");
    assert!(!starts.contains("coverage"), "{starts}");
    assert!(starts.contains("--enforce-lockfile"), "{starts}");
    let inside = Project::new("dart-proved-inside", "apps/own app", DART)?;
    says(&inside.proved(FIXED)?, 0, &["row 1 (total): proved"]);
    let joined = Project::new("dart-one-commit", "", DART)?;
    joined.commit(&[
        (CRITERIA, &row()),
        ("test/sum_test.dart", TEST),
        ("lib/sum.dart", FIXED),
    ])?;
    let line =
        "row 1 (total): proved; the test of test/sum_test.dart fails with its text of the head";
    says(&joined.plan("verify")?, 0, &[line]);
    Ok(())
}

#[test]
fn each_other_end_of_a_dart_test_on_the_old_code_is_told_and_proves_nothing() -> Tested {
    let project = Project::new("dart-ends", "", DART)?;
    project.commit(&[("lib/sum.dart", "int sum(int a, int b) => throw 'x';\n")])?;
    says(
        &project.proved(FIXED)?,
        1,
        &[
            "row 1 (total): ",
            "the test stops on an error before its own check fails",
        ],
    );
    let project = Project::new("dart-passes", "", DART)?;
    project.commit(&[("lib/sum.dart", FIXED)])?;
    let told = project.proved("int sum(int a, int b) => b + a;\n")?;
    says(&told, 1, &["the test passes"]);
    let project = Project::new("dart-head-fails", "", DART)?;
    let told = project.proved("int sum(int a, int b) => a - b - 0;\n")?;
    says(&told, 1, &["on the head", "the test fails, "]);
    Ok(())
}

#[test]
fn a_widget_test_fails_by_its_check_only_when_flutter_says_so() -> Tested {
    let project = Project::new("flutter-check", "", FLUTTER)?;
    write(&project.top, &[("home/widget", "TestFailure")])?;
    says(&project.proved(FIXED)?, 0, &["row 1 (total): proved"]);
    let starts = project.starts()?;
    assert!(starts.contains("test --no-pub"), "{starts}");
    let project = Project::new("flutter-error", "", FLUTTER)?;
    write(&project.top, &[("home/widget", "StateError")])?;
    let told = project.proved(FIXED)?;
    says(&told, 1, &["stops on an error before its own check fails"]);
    Ok(())
}

/// #2044: Flutter runs a test once for each variant and adds that one to its title.
#[test]
fn a_test_with_variants_is_proved_by_the_one_that_fails_on_the_old_code() -> Tested {
    let project = Project::new("flutter-variants", "", FLUTTER)?;
    write(&project.top, &[("home/variants", "")])?;
    says(&project.proved(FIXED)?, 0, &["fails on the old code"]);
    let project = Project::new("flutter-variant-fails", "", FLUTTER)?;
    write(&project.top, &[("home/variants", "")])?;
    let still = "int sum(int a, int b) => a - b + 0;\n";
    says(&project.proved(still)?, 1, &["the test fails"]);
    // Flutter adds nothing for a variant that describes itself with no text.
    let bare = Project::new("flutter-variant-bare", "", FLUTTER)?;
    write(&bare.top, &[("home/variants", ""), ("home/bare", "")])?;
    says(&bare.proved(still)?, 1, &["the test fails"]);
    Ok(())
}

#[test]
fn a_dart_test_gets_a_copy_of_an_ignored_source_file_on_both_sides() -> Tested {
    let project = Project::new("dart-ignored", "", DART)?;
    let with = |code: &str| format!("import 'options.dart';\n{code}");
    write(&project.root, &[("lib/options.dart", "const key = 1;\n")])?;
    project.commit(&[("lib/sum.dart", &with(BROKEN))])?;
    says(
        &project.proved(&with(FIXED))?,
        0,
        &[
            "row 1 (total): proved",
            "Both runs had a copy of 1 file that Git ignores: lib/options.dart",
        ],
    );
    fs::remove_file(project.root.join("lib/options.dart"))?;
    says(&project.plan("verify")?, 1, &["stops on an error"]);
    Ok(())
}

/// A start of Flutter takes half a minute in a large app, and without the made part no test of it compiles.
#[test]
fn a_dart_file_whose_part_is_made_and_ignored_costs_no_run_without_it() -> Tested {
    let project = Project::new("dart-parts", "", DART)?;
    let with = |code: &str| format!("part 'sum.g.dart';\n{code}");
    project.commit(&[
        (".gitignore", ".dart_tool\noptions.dart\n*.g.dart\n"),
        ("lib/sum.dart", &with(BROKEN)),
    ])?;
    let made = "// GENERATED\n\npart of 'sum.dart';\n\nconst key = 1;\n";
    write(&project.root, &[("lib/sum.g.dart", made)])?;
    let copied = "Both runs had a copy of 1 file that Git ignores: lib/sum.g.dart";
    says(
        &project.proved(&with(FIXED))?,
        0,
        &["row 1 (total): proved", copied],
    );
    let starts = project.starts()?;
    let tests = starts
        .lines()
        .filter(|line| line.contains("test/sum_test.dart"));
    assert_eq!(tests.count(), 3, "{starts}");
    Ok(())
}

/// #2043: the made part of the new code names a function that the old code lacks.
#[test]
fn a_made_dart_part_that_does_not_fit_the_old_code_is_made_again_there() -> Tested {
    let with = |code: &str| format!("part 'sum.g.dart';\n{code}");
    let made = "part of 'sum.dart';\nint more() => extra();\n";
    let project = |name: &str, manifest: &str| -> Result<Project, Box<dyn Error>> {
        let project = Project::new(name, "", manifest)?;
        project.commit(&[
            (".gitignore", ".dart_tool\n*.g.dart\n"),
            ("lib/sum.dart", &with(BROKEN)),
        ])?;
        write(&project.root, &[("lib/sum.g.dart", made)])?;
        Ok(project)
    };
    let builder = "name: own\ndev_dependencies:\n  build_runner: any\n  test: any\n";
    let fix = with(&format!("{FIXED}int extra() => 1;\n"));
    let fits = project("dart-part-again", builder)?;
    says(&fits.proved(&fix)?, 0, &["row 1 (total): proved"]);
    let starts = fits.starts()?;
    assert_eq!(starts.matches("build_runner build").count(), 1, "{starts}");
    assert_eq!(fs::read_to_string(fits.root.join("lib/sum.g.dart"))?, made);

    // The part belongs to an unchanged file that takes the changed one.
    let far = project("dart-part-far", builder)?;
    fs::remove_file(far.root.join("lib/sum.g.dart"))?;
    far.commit(&[
        ("lib/sum.dart", BROKEN),
        (
            "lib/model.dart",
            "import 'package:own/sum.dart';\npart 'model.g.dart';\n",
        ),
    ])?;
    write(&far.root, &[("lib/model.g.dart", made)])?;
    let again = "For the old code build_runner made lib/model.g.dart again";
    let fix = format!("{FIXED}int extra() => 1;\n");
    says(&far.proved(&fix)?, 0, &["row 1 (total): proved", again]);
    // The package of the file counts, for a made file outside of `lib` and below a folder with `lib` in its name too.
    for (place, source) in [
        ("shop", "test/model.dart"),
        ("common_lib", "lib/model.dart"),
    ] {
        let project = Project::new(&format!("dart-part-{place}"), "", builder)?;
        let at = |file: &str| format!("packages/{place}/{file}");
        let (test, sum) = (at("test/sum_test.dart"), at("lib/sum.dart"));
        let row =
            criteria("regression", &test, NAME).replace("[\"lib/", &format!("[\"{}lib/", at("")));
        let model = "import 'package:own/sum.dart';\npart 'model.g.dart';\n";
        project.commit(&[
            (".gitignore", ".dart_tool\n*.g.dart\n"),
            (&at("pubspec.yaml"), builder),
            (&at("pubspec.lock"), "packages: {}\n"),
            (&at(source), model),
            (&sum, BROKEN),
        ])?;
        let part = at(&source.replace(".dart", ".g.dart"));
        write(&project.root, &[(&part, made)])?;
        project.commit(&[(CRITERIA, &row), (&test, TEST)])?;
        project.commit(&[(&sum, &format!("{FIXED}int extra() => 1;\n"))])?;
        let again = format!("For the old code build_runner made {part} again");
        says(
            &project.plan("verify")?,
            0,
            &["row 1 (total): proved", &again],
        );
    }
    // The new part compiles with the old code and hides its fault.
    let hidden = project("dart-part-hides", builder)?;
    write(&hidden.root, &[("lib/sum.g.dart", "// hides\n")])?;
    says(&hidden.proved(&with(FIXED))?, 0, &["row 1 (total): proved"]);

    let fix = with(&fix);
    let begin = "lib/sum.g.dart is a copy that was made with another lib/sum.dart";
    let broken = project("dart-part-broken", builder)?;
    write(&broken.top, &[("home/no-build", "")])?;
    says(&broken.proved(&fix)?, 1, &[begin, "no builder"]);
    let other = project("dart-part-other", DART)?;
    says(&other.proved(&fix)?, 1, &[begin, "names no build_runner"]);
    Ok(())
}

#[test]
fn the_packages_of_a_dart_commit_come_from_its_lock_or_from_the_ignored_one() -> Tested {
    let project = Project::new("dart-lock", "", DART)?;
    git(&project.root, &["rm", "-q", "--cached", "pubspec.lock"])?;
    write(&project.root, &[("pubspec.lock", "own: lock\n")])?;
    project.commit(&[(".gitignore", ".dart_tool\npubspec.lock\n")])?;
    write(&project.top, &[("home/online", "")])?;
    says(&project.proved(FIXED)?, 0, &["row 1 (total): proved"]);
    let starts = project.starts()?;
    assert!(!starts.contains("--enforce-lockfile"), "{starts}");
    assert!(!starts.contains("| none"), "{starts}");
    write(&project.top, &[("home/pub", "version solving failed.\n")])?;
    project.commit(&[("lib/more.dart", "int one = 1;\n")])?;
    says(
        &project.plan("verify")?,
        1,
        &["cannot be resolved: version solving failed.", "Next step: "],
    );
    Ok(())
}

#[test]
fn a_plan_reads_dart_tests_and_tells_the_ones_that_need_a_device() -> Tested {
    let project = Project::new("dart-plan", "", DART)?;
    write(&project.root, &[(CRITERIA, &row())])?;
    let waits = "row 1: waiting: proof.file names test/sum_test.dart";
    says(&project.plan("plan")?, 0, &[waits]);
    let several = TEST.replace("  });\n}\n", "  });\n  test('raw $x', () {});\n}\n");
    write(&project.root, &[("test/sum_test.dart", &several)])?;
    says(&project.plan("plan")?, 0, &["0 wait"]);
    let other = criteria("test", "test/sum_test.dart", "raw $x");
    write(&project.root, &[(CRITERIA, &other)])?;
    says(&project.plan("plan")?, 0, &["holds no test of this name"]);

    let device = "integration_test/app_test.dart";
    let journey = "import 'package:flutter_test/flutter_test.dart';\n\nvoid main() {\n  testWidgets('a person adds', (tester) async {});\n}\n";
    let files = [
        (CRITERIA, &*criteria("journey", device, "a person adds")),
        (device, journey),
    ];
    project.commit(&files)?;
    let told = project.plan("verify")?;
    says(
        &told,
        0,
        &["not run: integration_test/app_test.dart needs a device"],
    );
    write(
        &project.root,
        &[(
            CRITERIA,
            &criteria("regression", device, "a person removes"),
        )],
    )?;
    let told = project.plan("plan")?;
    says(&told, 1, &["integration_test/app_test.dart needs a device"]);

    let fix = row().replace("lib/sum.dart", "test/help_test.dart");
    write(&project.root, &[(CRITERIA, &fix)])?;
    let told = project.plan("plan")?;
    says(&told, 1, &["names the test file test/help_test.dart"]);
    Ok(())
}
