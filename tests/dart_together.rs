//! `verify` with a Flutter package whose tests run in one process, through the real command and a stand-in for Flutter.

mod command;
mod dart_sdk;
mod scratch;
mod support;

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use support::write;

type Fine = Result<(), Box<dyn Error>>;

const COMMAND: &str = "flutter/packages/flutter_tools/lib/src/commands/test.dart";
const SPEC: &str = "name: own\ndependencies:\n  flutter:\n    sdk: flutter\n";
const CONFIG: &str =
    r#"{"configVersion":2,"packages":[{"name":"own","rootUri":"../","packageUri":"lib/"}]}"#;
const CODE: &str = "int a() {\n  return 1;\n}\n";
/// The words in a test file say what its test does. `TOGETHER` is empty when each file has a process of its own.
const FLUTTER: &str = r#"#!/bin/sh
TOGETHER= LCOV= FILES=
for word in "$@"; do
  case "$word" in
    --experimental-faster-testing) TOGETHER=yes ;;
    --coverage-path=*) LCOV="${word#*=}" ;;
    test/*) FILES="$FILES $word" ;;
  esac
done
echo "${TOGETHER:+together }${LCOV:+measured }${FILES:- all}" >> "$HOME/starts"
[ -n "$FILES" ] || FILES=$(find test -name '*_test.dart' | sort)
[ -z "$TOGETHER" ] || [ -d build ] || exit 9
[ -z "$TOGETHER" ] || mkdir -p build/isolate_spawning_tester
[ -z "$TOGETHER" ] || date +%N > build/isolate_spawning_tester/root.dill
if [ -n "$LCOV" ] && grep -q '// has no report' $FILES; then exit 1; fi
echo '{"protocolVersion":"0.1.1","runnerVersion":null,"pid":1,"type":"start","time":0}'
set -- $FILES
echo "{\"count\":$#,\"time\":1,\"type\":\"allSuites\"}"
[ -z "$LCOV" ] || : > "$LCOV"
if [ -n "$LCOV" ] && grep -q '// is stopped' $FILES; then
  kill -INT $PPID
  sleep 20
fi
if [ -n "$LCOV" ] && grep -q '// waits for the others' $FILES; then
  mkdir -p build/test_cache/build
  echo compiled > build/test_cache/build/own.dill
  for try in $(seq 200); do
    grep -q '^together' "$HOME/starts" && echo met >> "$HOME/starts" && break
    sleep 0.1
  done
fi
success=true number=0
for file in $FILES; do
  number=$((number + 1))
  id=$((number * 10))
  result=success skipped=false
  grep -q '// fails$' $file && result=failure
  [ -n "$TOGETHER" ] && grep -q '// needs a process' $file && result=error
  grep -q '// skipped' $file && skipped=true
  [ -n "$TOGETHER" ] && grep -q '// exits' $file && exit 0
  [ -n "$TOGETHER" ] && grep -q '// late' $file && late=yes || late=
  echo "{\"suite\":{\"id\":$id,\"platform\":\"vm\",\"path\":\"$PWD/$file\"},\"type\":\"suite\",\"time\":0}"
  if grep -q '// broken' $file; then
    if [ -n "$TOGETHER" ]; then
      echo "lib/a.dart:9:9: Error: Undefined name 'b'."
    else
      echo "{\"test\":{\"id\":$((id + 2)),\"name\":\"loading $file\",\"suiteID\":$id,\"groupIDs\":[],\"line\":null,\"column\":null,\"url\":null},\"type\":\"testStart\",\"time\":1}"
      echo "{\"testID\":$((id + 2)),\"error\":\"Compilation failed\",\"stackTrace\":\"\",\"isFailure\":false,\"type\":\"error\",\"time\":2}"
      echo "{\"testID\":$((id + 2)),\"result\":\"error\",\"skipped\":false,\"hidden\":false,\"type\":\"testDone\",\"time\":2}"
      success=false
      continue
    fi
  fi
  if [ -n "$TOGETHER" ] && grep -q '// is lost' $file; then continue; fi
  echo "{\"group\":{\"id\":$((id + 1)),\"suiteID\":$id,\"parentID\":null,\"name\":\"\",\"testCount\":1,\"line\":null,\"column\":null,\"url\":null},\"type\":\"group\",\"time\":1}"
  echo "{\"test\":{\"id\":$((id + 2)),\"name\":\"adds\",\"suiteID\":$id,\"groupIDs\":[$((id + 1))],\"line\":7,\"column\":1,\"url\":\"file://$PWD/$file\"},\"type\":\"testStart\",\"time\":1}"
  if [ $result != success ]; then
    success=false
    echo "{\"testID\":$((id + 2)),\"error\":\"Expected: 2 ${TOGETHER:-alone}\",\"stackTrace\":\"\",\"isFailure\":true,\"type\":\"error\",\"time\":2}"
  fi
  echo "{\"testID\":$((id + 2)),\"result\":\"$result\",\"skipped\":$skipped,\"hidden\":false,\"type\":\"testDone\",\"time\":2}"
  if [ -n "$late" ]; then
    success=false
    echo "{\"testID\":$((id + 2)),\"error\":\"Bad state: late\",\"stackTrace\":\"\",\"isFailure\":false,\"type\":\"error\",\"time\":2}"
  fi
  if [ -n "$LCOV" ]; then
    sed -n 's|^// hits \(.*\):\(.*\)$|SF:\1\nDA:\2,1\nend_of_record|p; s|^// misses \(.*\):\(.*\)$|SF:\1\nDA:\2,0\nend_of_record|p' $file >> "$LCOV"
  fi
done
echo "{\"success\":$success,\"type\":\"done\",\"time\":3}"
$success
"#;

struct Project {
    root: PathBuf,
    base: String,
}

fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), root)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    assert!(out.status.success(), "git {args:?}");
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

/// Fourteen tests that pass and load nothing, and those of the case.
fn files(tests: &[(&str, &str)]) -> Vec<(String, String)> {
    let empty = (10..24).map(|number| (format!("test/m{number}_test.dart"), "\n".to_owned()));
    let own = tests.iter().map(|(name, text)| {
        let words = text.replace("; ", "\n");
        (format!("test/{name}_test.dart"), format!("{words}\n"))
    });
    empty.chain(own).collect()
}

impl Project {
    fn new(name: &str, tests: &[(&str, &str)]) -> Result<Self, Box<dyn Error>> {
        let top = scratch::scratch(name)?;
        let root = top.join("project");
        write(&root, ".gitignore", ".dart_tool/\nbuild/\n")?;
        write(&root, "pubspec.yaml", SPEC)?;
        write(&root, "lib/a.dart", CODE)?;
        for (file, text) in files(tests) {
            write(&root, &file, &text)?;
        }
        git(&root, &["init", "-q"])?;
        git(&root, &["add", "-A"])?;
        git(&root, &["commit", "-qm", "base"])?;
        let base = git(&root, &["rev-parse", "HEAD"])?;
        write(&root, ".dart_tool/package_config.json", CONFIG)?;
        let sdk = top.join("flutter/bin/cache/dart-sdk");
        write(&sdk, "version", "3.14.4")?;
        write(&top, "flutter/bin/cache/flutter_tools.snapshot", "tool")?;
        write(&top, "flutter/bin/cache/engine.stamp", "engine")?;
        dart_sdk::dart(&sdk.join("bin/dart"), "")?;
        let flutter = top.join("flutter/bin/flutter");
        fs::write(&flutter, FLUTTER)?;
        fs::set_permissions(&flutter, fs::Permissions::from_mode(0o755))?;
        write(
            &top,
            COMMAND,
            "  ..addFlag(\n    'experimental-faster-testing',\n",
        )?;
        fs::create_dir_all(top.join("home"))?;
        Ok(Self { root, base })
    }

    /// Two other packages with one name.
    fn twins(mut self) -> Result<Self, Box<dyn Error>> {
        for dir in ["one", "two"] {
            write(&self.root, &format!("{dir}/pubspec.yaml"), "name: twin\n")?;
            write(
                &self.root,
                &format!("{dir}/.dart_tool/package_config.json"),
                CONFIG,
            )?;
        }
        write(
            &self.root,
            "two/lib/font.dart",
            "final it = FontLoader('x');\n",
        )?;
        git(&self.root, &["add", "-A"])?;
        git(&self.root, &["commit", "-qm", "twins"])?;
        self.base = git(&self.root, &["rev-parse", "HEAD"])?;
        Ok(self)
    }

    /// A change that starts all tests and owes none.
    fn settings(self) -> Result<Self, Box<dyn Error>> {
        write(
            &self.root,
            "pubspec.yaml",
            &format!("{SPEC}version: 1.0.1\n"),
        )?;
        Ok(self)
    }

    /// The same with a changed line of code.
    fn edited(self) -> Result<Self, Box<dyn Error>> {
        write(&self.root, "lib/a.dart", &CODE.replace('1', "2"))?;
        self.settings()
    }

    fn verify(&self, code: i32) -> Result<String, Box<dyn Error>> {
        let place = |name: &str| self.root.with_file_name(name);
        let bin = place("flutter/bin");
        let xdg = place("xdg");
        if !xdg.exists() {
            command::link_tree(&command::bun_dir()?, &xdg.join("hard-eng/tools/bun"))?;
        }
        let out = command::program()?
            .args(["verify", "--base", &self.base, "--records"])
            .arg(place("records"))
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", hard_eng::git::path_text(&bin)?),
            )
            .env("HOME", place("home"))
            .env("XDG_DATA_HOME", xdg)
            .env("HARD_ENG_STATS", "1")
            .current_dir(&self.root)
            .output()?;
        let said = String::from_utf8([out.stdout, out.stderr].concat())?;
        assert_eq!(out.status.code(), Some(code), "{said}");
        Ok(said)
    }

    /// The starts since the last call, with `m` for the fourteen tests that load nothing.
    fn starts(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let place = self.root.with_file_name("home/starts");
        let said = fs::read_to_string(&place).unwrap_or_default();
        fs::write(place, "")?;
        let many: Vec<String> = (10..24)
            .map(|number| format!("test/m{number}_test.dart"))
            .collect();
        let short = |line: &str| {
            let line = line.replace(&many.join(" "), "m");
            line.replace("test/", "").replace("_test.dart", "")
        };
        Ok(said.lines().map(short).collect())
    }
}

#[test]
fn many_flutter_tests_share_one_process_and_the_pass_is_kept() -> Fine {
    let project = Project::new("together-pass", &[])?.settings()?;
    project.verify(0)?;
    assert_eq!(project.starts()?, ["together  m"]);
    let said = project.verify(0)?;
    assert!(project.starts()?.is_empty(), "the pass is stored: {said}");
    Ok(())
}

#[test]
fn a_flutter_that_does_not_know_the_way_runs_each_file_in_its_own_process() -> Fine {
    let project = Project::new("together-old", &[])?.settings()?;
    write(
        &project.root.with_file_name(""),
        COMMAND,
        "  ..addFlag('coverage')\n",
    )?;
    project.verify(0)?;
    assert_eq!(project.starts()?, ["measured  all"]);
    Ok(())
}

#[test]
fn a_file_that_does_not_pass_beside_the_others_counts_only_as_it_ends_alone() -> Fine {
    let tests = [
        ("a", "// needs a process"),
        ("b", "// late"),
        ("c", "// is lost"),
    ];
    let project = Project::new("together-alone", &tests)?.settings()?;
    project.verify(0)?;
    assert_eq!(project.starts()?, ["together  a b c m", " a b c"]);
    project.verify(0)?;
    assert!(project.starts()?.is_empty(), "both starts are stored");

    let tests = [
        ("a", "// needs a process"),
        ("b", "// fails"),
        ("c", "// skipped"),
    ];
    let project = Project::new("together-fault", &tests)?.settings()?;
    let said = project.verify(1)?;
    assert_eq!(project.starts()?, ["together  a b c m", " a b c"]);
    assert!(
        said.contains("test/b_test.dart:7 test failed: adds"),
        "{said}"
    );
    assert!(
        said.contains("test/c_test.dart:7 test skipped: adds"),
        "{said}"
    );
    assert!(
        !said.contains("a_test.dart") && !said.contains("yes"),
        "{said}"
    );
    Ok(())
}

#[test]
fn two_packages_with_one_name_do_not_take_the_way_from_the_others() -> Fine {
    let tests = [("a", "import 'package:twin/font.dart';")];
    let project = Project::new("together-twins", &tests)?
        .twins()?
        .settings()?;
    project.verify(0)?;
    assert_eq!(project.starts()?, ["together  m", " a"]);
    Ok(())
}

#[test]
fn a_cut_report_and_code_that_does_not_compile_send_all_files_back_to_their_own_process() -> Fine {
    let project = Project::new("together-cut", &[("z", "// exits")])?.settings()?;
    project.verify(0)?;
    assert_eq!(project.starts()?, ["together  m z", "measured  all"]);

    let project = Project::new("together-broken", &[("z", "// broken")])?.settings()?;
    let said = project.verify(1)?;
    assert_eq!(project.starts()?, ["together  m z", "measured  all"]);
    assert!(said.contains("test/z_test.dart cannot be loaded"), "{said}");
    Ok(())
}

#[test]
fn files_with_one_name_or_with_an_effect_on_the_whole_process_stay_out_of_the_shared_process()
-> Fine {
    let tests = [
        ("a/b", "// fails"),
        ("a_b", ""),
        ("c", "void main() { Directory.current = 'x'; }"),
        ("d", "import 'e_test.dart';"),
        ("e", "final fonts = FontLoader('own');"),
        ("f", "expect(page, matchesGoldenFile('page.png'));"),
        ("g", "bool is = Directory.current == x;"),
        ("h", "IsolateNameServer.registerPortWithName(port, 'x');"),
        ("i", "library.lookupFunction<A, B>('setenv');"),
    ];
    let project = Project::new("together-names", &tests)?.settings()?;
    let said = project.verify(1)?;
    assert_eq!(project.starts()?, ["together  g m", " a/b a_b c d e f h i"]);
    assert!(said.contains("test/a/b_test.dart:7 test failed"), "{said}");
    Ok(())
}

#[test]
fn the_nearest_tests_of_a_changed_line_run_with_coverage_and_the_others_together() -> Fine {
    let near = "import 'package:own/a.dart';; // hits lib/a.dart:2";
    let far = "import 'a_test.dart';; // misses lib/a.dart:2";
    let tests = [
        ("a", near),
        ("b", far),
        ("c", far),
        ("d", far),
        ("e", far),
        ("f", far),
        ("g", far),
    ];
    let project = Project::new("together-near", &tests)?.edited()?;
    project.verify(0)?;
    assert_eq!(
        project.starts()?,
        ["measured  a b c d e f", "together  g m"]
    );
    Ok(())
}

/// Whether `verify` runs two starts at the same time here: 4 processors and 11 GiB.
fn is_large() -> Result<bool, Box<dyn Error>> {
    let memory = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let total = memory
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"));
    let total = total.and_then(|text| text.split_whitespace().next());
    let total: u64 = total.unwrap_or("0").parse()?;
    Ok(total >= 11 * 1024 * 1024 && std::thread::available_parallelism()?.get() >= 4)
}

#[test]
fn a_large_machine_runs_the_measured_tests_beside_the_others_and_a_fault_in_each_part_is_named()
-> Fine {
    if !is_large()? {
        return Ok(());
    }
    let near = "import 'package:own/a.dart';; // waits for the others; // hits lib/a.dart:2";
    let project = Project::new("together-beside", &[("a", near)])?.edited()?;
    project.verify(0)?;
    assert_eq!(project.starts()?, ["measured  a", "together  m", "met"]);
    project.verify(0)?;
    assert!(project.starts()?.is_empty(), "both starts are stored");

    let red = format!("{near}; // fails");
    let tests = [("a", red.as_str()), ("b", "// fails"), ("c", "// late")];
    let project = Project::new("together-beside-red", &tests)?.edited()?;
    let said = project.verify(1)?;
    let found = ["measured  a", "together  b c m", "met", " b c"];
    assert_eq!(project.starts()?, found);
    for file in ["a", "b"] {
        let line = format!("test/{file}_test.dart:7 test failed: adds");
        assert!(said.contains(&line), "{said}");
    }
    assert!(!said.contains("c_test.dart"), "{said}");
    Ok(())
}

#[test]
fn a_stop_during_the_first_start_begins_no_second_one() -> Fine {
    let near = "import 'package:own/a.dart';; // is stopped; // hits lib/a.dart:2";
    let project = Project::new("together-stopped", &[("a", near)])?.edited()?;
    let said = project.verify(1)?;
    assert_eq!(project.starts()?, ["measured  a"], "{said}");
    Ok(())
}

#[test]
fn a_first_start_without_a_report_begins_no_second_one_and_is_told() -> Fine {
    let near = "import 'package:own/a.dart';; // has no report; // hits lib/a.dart:2";
    let project = Project::new("together-no-report", &[("a", near)])?.edited()?;
    let said = project.verify(1)?;
    assert_eq!(project.starts()?, ["measured  a"], "{said}");
    assert!(said.contains("the report holds no start event"), "{said}");
    Ok(())
}

#[test]
fn a_line_that_the_nearest_tests_miss_is_looked_for_in_all_tests_that_load_it() -> Fine {
    let missed = "import 'package:own/a.dart';; // misses lib/a.dart:2";
    let far = "import 'a_test.dart';; // hits lib/a.dart:2";
    let mut tests = vec![("g", far)];
    tests.extend(["a", "b", "c", "d", "e", "f"].map(|name| (name, missed)));
    let project = Project::new("together-wide", &tests)?.edited()?;
    project.verify(0)?;
    let one_by_one = ["measured  a b c d e f", "measured  g", "together  m"];
    let beside = ["measured  a b c d e f", "together  g m", "measured  g"];
    let starts = project.starts()?;
    assert!(starts == one_by_one || starts == beside, "{starts:?}");

    write(&project.root, "test/g_test.dart", "// hits lib/b.dart:2\n")?;
    let said = project.verify(1)?;
    assert_eq!(
        project.starts()?,
        ["measured  a b c d e f", "together  g m"]
    );
    assert!(said.contains("lib/a.dart:2"), "{said}");
    Ok(())
}

#[test]
fn a_stored_pass_without_the_coverage_of_a_later_base_runs_only_what_the_line_needs() -> Fine {
    let near = "import 'package:own/a.dart';; // hits lib/a.dart:2";
    let mut project = Project::new("together-base", &[("a", near)])?.edited()?;
    let first = project.base.clone();
    git(&project.root, &["commit", "-qam", "code"])?;
    project.base = git(&project.root, &["rev-parse", "HEAD"])?;
    git(
        &project.root,
        &["commit", "-q", "--allow-empty", "-m", "same"],
    )?;
    write(
        &project.root,
        "pubspec.yaml",
        &format!("{SPEC}version: 1.0.2\n"),
    )?;
    git(&project.root, &["commit", "-qam", "version"])?;
    project.verify(0)?;
    assert_eq!(project.starts()?, ["together  a m"]);
    project.base = first;
    project.verify(0)?;
    assert_eq!(project.starts()?, ["measured  a"]);
    project.verify(0)?;
    assert!(
        project.starts()?.is_empty(),
        "now the coverage is stored too"
    );
    Ok(())
}
