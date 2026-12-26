//! The job `dart-lint` through the real `check`, with a stand-in that finds each line with a mark.

mod command;
mod dart_project;
mod dart_sdk;
mod scratch;
mod support;

use dart_project::{Files, Project};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;

type Fine = Result<(), Box<dyn Error>>;

const PUBSPEC: (&str, &str) = ("pubspec.yaml", "name: own\n");
const NAMED: (&str, &str) = (
    "analysis_options.yaml",
    "plugins:\n  flutter_skill_lints: ^0.17.0\n",
);
const OLD: (&str, &str) = ("lib/a.dart", "int first() => 1; // BAD avoid_null_bang\n");
const BASE: Files = &[PUBSPEC, NAMED, OLD];

/// Finds the rule behind each `BAD`, when the request names it. `HID` stands for a comment that hides it.
const STAND_IN: &str = r#"#!/usr/bin/python3
import json, os, re, sys
asked = json.load(sys.stdin)
with open("RUNS", "a") as runs:
    print(*(one.split("/project/")[-1].split("/tree/")[-1] for one in asked.get("files", ["whole"])), file=runs)
assert set(asked) <= {"roots", "sdk", "rules", "files"}, "a key that the program refuses"
assert os.path.isfile(asked["sdk"] + "/version"), "no SDK"
files, findings, ignored = [], [], []
for root in asked["roots"]:
    for folder, below, names in os.walk(root):
        below[:] = [one for one in below if not one.startswith(".")]
        for file in sorted(os.path.join(folder, name) for name in names if name.endswith(".dart")):
            text = open(file).read()
            if "GONE" in text:
                sys.exit(file + " names a missing file")
            if "MISSING" in text and not os.path.isfile(file[:-4] + "g.dart"):
                sys.exit(file + " needs a generated file")
            if file not in asked.get("files", [file]):
                continue
            files.append(file)
            for at, line in enumerate(text.splitlines(), 1):
                found = re.search(r"(BAD|HID) ([\w/]+)", line)
                if found and found[2] in asked["rules"]:
                    one = {"file": file, "line": at, "column": 1, "rule": found[2], "severity": "error", "message": "Repair " + file}
                    findings.append(one)
                    if found[1] == "HID":
                        ignored.append(one)
if os.path.isfile(asked["roots"][0] + "/lib/skip.dart"):
    files.pop()
print(json.dumps({"format": 1, "version": "VERSION", "analyzer": "1", "roots": asked["roots"], "files": files, "findings": findings, "ignored": ignored}))
"#;

fn project(name: &str, base: Files, edits: Files) -> Result<Project, Box<dyn Error>> {
    let project = Project::new(name, base)?;
    let program = project.root.with_file_name("stand-in");
    let text = STAND_IN.replace("VERSION", hard_eng::dart_lints::VERSION);
    let runs = project.root.with_file_name("runs");
    fs::write(
        &program,
        text.replace("RUNS", hard_eng::git::path_text(&runs)?),
    )?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
    project.tool("flutter_skill_lints", &program)?;
    let decimate = std::path::Path::new(command::SCANNERS.1).join("dart-decimate");
    project.tool("dart-decimate", &decimate)?;
    project.edit(edits)?;
    Ok(project)
}

/// The places that the job names, each with its rule.
fn places(all: &str) -> Vec<String> {
    let lines = all.lines().filter(|line| line.ends_with("(dart-lint)"));
    lines
        .filter_map(|line| line.split_once(": ").map(|(place, _)| place.to_owned()))
        .collect()
}

fn started(all: &str) -> bool {
    all.contains("memory booking: starts, dart-lint project")
}

#[test]
fn a_changed_file_that_breaks_a_rule_is_named_and_an_old_finding_is_counted() -> Fine {
    let new = "int second() => 2; // BAD avoid_null_bang\n";
    let moved = format!("\n\n{}", OLD.1);
    let project = project(
        "dart-lint-new",
        BASE,
        &[("lib/b.dart", new), ("lib/a.dart", &moved)],
    )?;
    let all = project.check()?;
    let wanted = ["lib/b.dart:1 flutter_skill_lints/avoid_null_bang"];
    assert_eq!(places(&all), wanted, "{all}");
    assert!(all.contains("Repair lib/b.dart"), "{all}");
    assert!(all.contains("dart-lint: 1 old finding"), "{all}");
    assert!(!started(&project.check()?), "the same state");
    Ok(())
}

/// What the program says at a turn end of this session.
fn turn_end(project: &Project, session: &str) -> Result<String, Box<dyn Error>> {
    let input = serde_json::json!({
        "session_id": session,
        "cwd": project.root,
        "hook_event_name": "Stop",
        "stop_hook_active": false,
    });
    let file = project.root.with_file_name("input");
    fs::write(&file, input.to_string())?;
    let mut hook = project.program()?;
    let hook = hook.arg("hook").stdin(fs::File::open(&file)?);
    Ok(dart_project::said(&hook.output()?))
}

#[test]
fn a_turn_end_starts_no_slow_tool_and_uses_an_answer_that_is_there() -> Fine {
    let block = hard_eng::install::marked_block();
    let files = [PUBSPEC, NAMED, OLD, ("AGENTS.md", &block)];
    let fine = ("lib/b.dart", "int second() => first();\n");
    let project = project("dart-lint-turn-end", &files, &[fine])?;
    for args in [
        ["update-ref", "refs/remotes/origin/main", "HEAD"],
        [
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    ] {
        dart_project::git(&project.root, &args)?;
    }
    let kingfisher = project.root.with_file_name("scanners/kingfisher");
    let data = project.root.with_file_name("xdg/hard-eng");
    let rules = hard_eng::secrets::rules_folder(&data, &kingfisher);
    fs::create_dir_all(&rules)?;
    fs::write(rules.join("rules.vscdb"), "")?;
    command::link_tree(&command::bun_dir()?, &data.join("tools/bun"))?;
    let all = turn_end(&project, "one")?;
    assert!(!all.contains("not judged by"), "{all}");
    assert!(
        !started(&all) && !all.contains("starts, dart-dead-code"),
        "{all}"
    );
    assert!(
        all.contains("Still owed: dart-dead-code, dart-lint"),
        "{all}"
    );
    assert!(
        all.contains("Next step: run `hard-eng check --base "),
        "{all}"
    );

    let bad = ("lib/b.dart", "int second() => 2; // BAD avoid_null_bang\n");
    project.edit(&[bad])?;
    assert_eq!(places(&project.check()?).len(), 1);
    let all = turn_end(&project, "two")?;
    assert!(!started(&all) && all.contains("\"block\""), "{all}");
    assert!(all.contains("lib/b.dart:1 flutter_skill_lints/"), "{all}");
    Ok(())
}

#[test]
fn a_plugin_that_only_an_included_file_names_is_judged() -> Fine {
    let bad = "int one = 1; // BAD avoid_null_bang\nint two = 2; // BAD riverpod_lint/missing_provider_scope\n";
    let own = "lib/b.dart:1 flutter_skill_lints/avoid_null_bang";
    let scope = "lib/b.dart:2 riverpod_lint/missing_provider_scope";
    let river = "plugins:\n  riverpod_lint: ^3.1.9\n";
    let both = "plugins:\n  flutter_skill_lints: ^0.17.0\n  riverpod_lint: ^3.1.9\n";
    let off = "plugins:\n  riverpod_lint:\n    version: ^3.1.9\n    diagnostics:\n      missing_provider_scope: disable\n";
    let include = "include: rules/base.yaml\n";
    let with = |more: &str| format!("{include}{more}");
    for (name, top, base, now, wanted) in [
        ("only", include.to_owned(), both, both, &[own, scope][..]),
        ("half", with(NAMED.1), river, river, &[own, scope]),
        (
            "list",
            with(river).replace(": rules/base.yaml", ": [rules/base.yaml]"),
            NAMED.1,
            NAMED.1,
            &[own, scope],
        ),
        ("own-off", with(off), both, both, &[own]),
        ("own-on", with(river), off, off, &[scope]),
        ("cleared", with("plugins:\n"), both, both, &[]),
        (
            "taken-out",
            include.to_owned(),
            both,
            "linter:\n",
            &[own, scope],
        ),
        (
            "circle",
            include.to_owned(),
            &format!("include: ../analysis_options.yaml\n{both}"),
            both,
            &[own, scope],
        ),
    ] {
        let files = [
            PUBSPEC,
            ("analysis_options.yaml", &top),
            ("rules/base.yaml", base),
        ];
        let edits = [("rules/base.yaml", now), ("lib/b.dart", bad)];
        let all = project(&format!("dart-lint-in-{name}"), &files, &edits)?.check()?;
        assert_eq!(places(&all), wanted, "{name}: {all}");
        if !wanted.is_empty() && name != "own-off" {
            assert!(!all.contains("not judged by dart-analyze"), "{name}: {all}");
        }
    }
    Ok(())
}

#[test]
fn a_plugin_that_a_file_of_a_package_names_is_judged() -> Fine {
    let include = ("analysis_options.yaml", "include: package:own/rules.yaml\n");
    let files = [PUBSPEC, include, ("lib/rules.yaml", NAMED.1)];
    let bad = ("lib/b.dart", "int second() => 2; // BAD avoid_null_bang\n");
    let all = project("dart-lint-in-package", &files, &[bad])?.check()?;
    let wanted = ["lib/b.dart:1 flutter_skill_lints/avoid_null_bang"];
    assert_eq!(places(&all), wanted, "{all}");
    Ok(())
}

#[test]
fn a_new_package_may_leave_the_plugin_out_and_an_old_one_stays_judged() -> Fine {
    let bad = (
        "server/lib/b.dart",
        "int two() => 2; // BAD avoid_null_bang\n",
    );
    let manifest = ("server/pubspec.yaml", "name: server\n");
    let place = "server/lib/b.dart:1 flutter_skill_lints/avoid_null_bang";
    let named = [PUBSPEC, NAMED, OLD, manifest];
    for (name, text) in [("rules", "linter:\n"), ("empty", "plugins:\n")] {
        let settings = ("server/analysis_options.yaml", text);
        let new = project(
            &format!("dart-lint-new-{name}"),
            BASE,
            &[manifest, settings, bad],
        )?;
        let all = new.check()?;
        assert!(places(&all).is_empty(), "{all}");
        let old = project(&format!("dart-lint-old-{name}"), &named, &[settings, bad])?;
        let all = old.check()?;
        assert_eq!(places(&all), [place], "{all}");
    }
    let all = project("dart-lint-new-below", BASE, &[manifest, bad])?.check()?;
    assert_eq!(places(&all), [place], "{all}");
    Ok(())
}

#[test]
fn a_plugin_that_the_rules_cannot_run_is_told_as_not_judged() -> Fine {
    let other = format!("{}  another_lint: ^1.0.0\n", NAMED.1);
    let files = [PUBSPEC, ("analysis_options.yaml", other.as_str()), OLD];
    let new = ("lib/b.dart", "int second() => 2;\n");
    let all = project("dart-lint-other", &files, &[new])?.check()?;
    let told = "not judged by dart-analyze: the analyzer plugin another_lint,";
    assert!(all.contains(told), "{all}");
    Ok(())
}

#[test]
fn an_edit_judges_the_base_no_second_time_and_a_new_ignored_file_does() -> Fine {
    let ignored = (".gitignore", ".dart_tool/\n*.g.dart\n");
    let bad = ("lib/b.dart", "int second() => 2; // BAD avoid_null_bang\n");
    let project = project("dart-lint-base", &[PUBSPEC, NAMED, OLD, ignored], &[bad])?;
    let starts = || fs::read_to_string(project.root.with_file_name("runs"));
    project.check()?;
    project.edit(&[("lib/c.dart", "int c() => 1;\n")])?;
    project.check()?;
    let known = starts()?.lines().count();
    project.edit(&[("lib/c.dart", "int c() => 2;\n")])?;
    project.check()?;
    assert_eq!(
        starts()?.lines().count(),
        known + 1,
        "only the present files"
    );
    project.edit(&[("lib/new.g.dart", "int d() => 2;\n")])?;
    project.check()?;
    assert_eq!(starts()?.lines().count(), known + 3, "the base too");
    Ok(())
}

#[test]
fn a_project_that_does_not_name_the_plugin_starts_no_rule() -> Fine {
    let base = [PUBSPEC, OLD];
    let new = ("lib/b.dart", "int second() => 2; // BAD avoid_null_bang\n");
    let all = project("dart-lint-none", &base, &[new])?.check()?;
    assert!(!started(&all) && !all.contains(" dart-lint "), "{all}");
    Ok(())
}

#[test]
fn only_the_package_with_the_plugin_is_judged_and_the_settings_above_it_count() -> Fine {
    let bad = "int second() => 2; // BAD avoid_null_bang\n";
    let base = [
        ("app/analysis_options.yaml", NAMED.1),
        ("app/one/pubspec.yaml", "name: one\n"),
        ("kit/pubspec.yaml", "name: kit\n"),
    ];
    let edits = [("app/one/lib/b.dart", bad), ("kit/lib/b.dart", bad)];
    let all = project("dart-lint-one", &base, &edits)?.check()?;
    let wanted = ["app/one/lib/b.dart:1 flutter_skill_lints/avoid_null_bang"];
    assert_eq!(places(&all), wanted, "{all}");
    Ok(())
}

#[test]
fn a_rule_that_the_project_left_out_before_is_not_asked_and_a_new_one_is_a_switch_off() -> Fine {
    let off = format!(
        "{}\n",
        "plugins:\n  flutter_skill_lints:\n    version: ^0.17.0\n    diagnostics:\n      avoid_null_bang: false"
    );
    let base = [PUBSPEC, ("analysis_options.yaml", off.as_str())];
    let bad = "int one = 1; // BAD avoid_null_bang\nint two = 2; // BAD ad_hoc_intl_format\n";
    let more = format!("{off}      ad_hoc_intl_format: false\n");
    let project = project("dart-lint-off", &base, &[("lib/b.dart", bad)])?;
    let all = project.check()?;
    let wanted = ["lib/b.dart:2 flutter_skill_lints/ad_hoc_intl_format"];
    assert_eq!(places(&all), wanted, "{all}");
    project.edit(&[("analysis_options.yaml", &more)])?;
    let all = project.check()?;
    assert!(all.contains("analysis_options.yaml:6 switch-off"), "{all}");
    Ok(())
}

#[test]
fn a_change_that_takes_the_plugin_away_is_still_judged_by_it() -> Fine {
    let bad = ("lib/b.dart", "int second() => 2; // BAD avoid_null_bang\n");
    let edits = [("analysis_options.yaml", "linter:\n  rules: []\n"), bad];
    let all = project("dart-lint-gone", BASE, &edits)?.check()?;
    let wanted = ["lib/b.dart:1 flutter_skill_lints/avoid_null_bang"];
    assert_eq!(places(&all), wanted, "{all}");
    Ok(())
}

#[test]
fn the_rules_of_riverpod_lint_run_for_a_project_that_names_that_plugin() -> Fine {
    let bad = "int one = 1; // BAD avoid_null_bang\nint two = 2; // BAD riverpod_lint/missing_provider_scope\nint three = 3; // BAD riverpod_lint/notifier_build\n";
    let own = "lib/b.dart:1 flutter_skill_lints/avoid_null_bang";
    let scope = "lib/b.dart:2 riverpod_lint/missing_provider_scope";
    let build = "lib/b.dart:3 riverpod_lint/notifier_build";
    let both = "plugins:\n  flutter_skill_lints: ^0.17.0\n  riverpod_lint: ^3.1.9\n";
    let alone = "plugins:\n  riverpod_lint: ^3.1.9\n";
    let off = "plugins:\n  riverpod_lint:\n    version: ^3.1.9\n    diagnostics:\n      notifier_build: false\n";
    for (name, base, now, wanted) in [
        ("both", both, both, &[own, scope, build][..]),
        ("alone", alone, alone, &[scope, build]),
        ("off", off, off, &[scope]),
        ("own", NAMED.1, NAMED.1, &[own]),
        ("gone", both, NAMED.1, &[own, scope, build]),
        ("half-gone", off, NAMED.1, &[own, scope]),
    ] {
        let base = [PUBSPEC, ("analysis_options.yaml", base)];
        let edits = [("analysis_options.yaml", now), ("lib/b.dart", bad)];
        let all = project(&format!("dart-lint-river-{name}"), &base, &edits)?.check()?;
        assert_eq!(places(&all), wanted, "{name}: {all}");
        assert!(!all.contains("runs without plugins"), "{name}: {all}");
    }
    Ok(())
}

#[test]
fn a_hidden_finding_and_one_in_a_file_that_a_tool_wrote_are_not_named() -> Fine {
    let bad = "int second() => 2; // BAD avoid_null_bang\n";
    let hidden = "int third() => 3; // HID avoid_null_bang\n";
    let edits = [("lib/b.g.dart", bad), ("lib/c.dart", hidden)];
    let all = project("dart-lint-hidden", BASE, &edits)?.check()?;
    assert!(started(&all), "{all}");
    assert_eq!(places(&all), Vec::<String>::new(), "{all}");
    Ok(())
}

#[test]
fn a_generated_file_that_git_ignores_serves_the_base_too() -> Fine {
    let part = "// MISSING\nint one = 1; // BAD avoid_null_bang\n";
    let base = [
        PUBSPEC,
        NAMED,
        (".gitignore", ".dart_tool/\n*.g.dart\n"),
        ("lib/a.dart", part),
        ("lib/a.g.dart", "int made = 1;\n"),
    ];
    let more = format!("{part}int two = 2; // BAD ad_hoc_intl_format\n");
    let all = project("dart-lint-part", &base, &[("lib/a.dart", &more)])?.check()?;
    let wanted = ["lib/a.dart:3 flutter_skill_lints/ad_hoc_intl_format"];
    assert_eq!(places(&all), wanted, "{all}");
    Ok(())
}

#[test]
fn a_run_that_left_a_file_out_or_judged_nothing_is_no_pass() -> Fine {
    let short = project(
        "dart-lint-short",
        BASE,
        &[("lib/skip.dart", "int s = 1;\n")],
    )?;
    let all = short.check()?;
    assert!(
        all.contains("flutter_skill_lints did not judge lib/"),
        "{all}"
    );
    let missing = project("dart-lint-refused", BASE, &[("lib/b.dart", "// MISSING\n")])?;
    let all = missing.check()?;
    assert!(
        all.contains("flutter_skill_lints judged nothing: ")
            && all.contains("needs a generated file"),
        "{all}"
    );
    Ok(())
}

/// The files that each run was asked for.
fn asked(project: &Project) -> Result<Vec<String>, Box<dyn Error>> {
    let runs = fs::read_to_string(project.root.with_file_name("runs"))?;
    Ok(runs.lines().map(str::to_owned).collect())
}

/// An app in which `user` and `test/user_test.dart` reach `model`, and `other` and `kit/far` do not.
const APP: Files = &[
    PUBSPEC,
    NAMED,
    (".gitignore", ".dart_tool/\n*.g.dart\n"),
    ("lib/main.dart", "import 'package:own/other.dart';\n"),
    ("lib/model.dart", "class Model {} // BAD avoid_null_bang\n"),
    ("lib/user.dart", "export 'model.dart';\n"),
    (
        "lib/page.dart",
        "import 'package:own/user.dart';\npart 'page_part.dart';\n",
    ),
    (
        "lib/page_part.dart",
        "part of page;\n// BAD avoid_null_bang\n",
    ),
    (
        "lib/other.dart",
        "int other() => 1; // BAD avoid_null_bang\n",
    ),
    (
        "test/user_test.dart",
        "import 'package:own/user.dart';\nvoid main() {}\n",
    ),
    (
        "test/other_test.dart",
        "import '../lib/other.dart';\nvoid main() {}\n",
    ),
];

#[test]
fn only_the_files_that_an_edit_can_touch_are_judged_now_and_at_the_base() -> Fine {
    let edit = (
        "lib/model.dart",
        "class Model {} // BAD avoid_null_bang\n\nint a = 1;\n",
    );
    let project = project("dart-lint-touched", APP, &[edit])?;
    let all = project.check()?;
    assert_eq!(places(&all), Vec::<String>::new(), "{all}");
    let wanted = "lib/main.dart lib/model.dart lib/page.dart lib/page_part.dart lib/user.dart test/user_test.dart";
    assert_eq!(asked(&project)?, [wanted, wanted], "{all}");
    let told = "dart-lint: 2 old findings in the 6 files that this change can touch, the base has them too";
    assert!(all.contains(told), "{all}");
    Ok(())
}

#[test]
fn a_file_that_a_changed_file_no_longer_names_is_judged_with_all_that_it_names() -> Fine {
    let edit = ("test/user_test.dart", "void main() {}\n");
    let project = project("dart-lint-lost", APP, &[edit])?;
    let all = project.check()?;
    let wanted = "lib/main.dart lib/model.dart lib/user.dart test/user_test.dart";
    assert_eq!(
        asked(&project)?.first().map(String::as_str),
        Some(wanted),
        "{all}"
    );
    Ok(())
}

#[test]
fn a_deleted_test_makes_the_file_of_its_name_judged() -> Fine {
    let base = [
        PUBSPEC,
        NAMED,
        ("lib/a/one.dart", "int one = 1; // BAD avoid_null_bang\n"),
        ("lib/b.dart", "int b = 1;\n"),
        ("lib/main.dart", "int c = 1;\n"),
        ("test/a/one_test.dart", "void main() {}\n"),
        ("test/b_test.dart", "void main() {}\n"),
    ];
    let project = project("dart-lint-deleted", &base, &[])?;
    fs::remove_file(project.root.join("test/a/one_test.dart"))?;
    let all = project.check()?;
    let runs = asked(&project)?;
    let now = "lib/a/one.dart lib/main.dart";
    assert_eq!(runs, [now, &format!("{now} test/a/one_test.dart")], "{all}");
    Ok(())
}

#[test]
fn a_package_without_a_main_file_has_its_first_file_judged_in_and_outside_a_build_folder() -> Fine {
    let base = [
        PUBSPEC,
        NAMED,
        ("lib/build/a.dart", "int a = 1;\n"),
        ("lib/bundled.gen.dart", "int b = 1;\n"),
        ("lib/c.dart", "int c = 1;\n"),
        ("lib/d.dart", "int d = 1;\n"),
        ("lib/e.dart", "int e = 1;\n"),
    ];
    let edit = ("lib/e.dart", "int e = 2; // BAD avoid_null_bang\n");
    let project = project("dart-lint-first", &base, &[edit])?;
    let all = project.check()?;
    let wanted = "lib/build/a.dart lib/c.dart lib/e.dart";
    assert_eq!(
        asked(&project)?.first().map(String::as_str),
        Some(wanted),
        "{all}"
    );
    Ok(())
}

#[test]
fn a_change_that_can_touch_every_file_judges_all_of_them() -> Fine {
    let fine = (
        "lib/other.dart",
        "int other() => 2; // BAD avoid_null_bang\n",
    );
    let whole: [(&str, Files); 7] = [
        (
            "pubspec",
            &[("pubspec.yaml", "name: own\nversion: 1.0.0\n"), fine],
        ),
        ("settings", &[("build.yaml", "targets: {}\n"), fine]),
        ("unread", &[("lib/other.dart", "import 'a\n")]),
        (
            "missing",
            &[("lib/other.dart", "import 'none.dart'; // GONE\n")],
        ),
        (
            "scheme",
            &[("lib/other.dart", "import 'file:///a.dart';\n")],
        ),
        ("folder", &[("lib/new/a.dart", "int a = 1;\n")]),
        ("percent", &[("lib/other.dart", "import 'us%65r.dart';\n")]),
    ];
    for (name, edits) in whole {
        let project = project(&format!("dart-lint-whole-{name}"), APP, edits)?;
        let all = project.check()?;
        let runs = asked(&project)?;
        assert!(
            runs.iter().all(|run| run == "whole") && !runs.is_empty(),
            "{name}: {runs:?} {all}"
        );
        let is_refused = all.contains("names a missing file");
        assert_eq!(is_refused, name == "missing", "{name}: {all}");
    }
    Ok(())
}

#[test]
fn a_new_file_that_an_unchanged_file_already_names_judges_all_files() -> Fine {
    let base = [
        PUBSPEC,
        NAMED,
        ("lib/a.dart", "import 'late.dart';\n"),
        ("lib/b.dart", "int b = 1; // BAD avoid_null_bang\n"),
    ];
    let project = project(
        "dart-lint-late",
        &base,
        &[("lib/late.dart", "int l = 1;\n")],
    )?;
    let all = project.check()?;
    assert_eq!(asked(&project)?, ["whole", "whole"], "{all}");
    Ok(())
}

#[test]
fn a_link_in_the_way_of_an_import_judges_all_files() -> Fine {
    let project = project("dart-lint-link", APP, &[("shared/x.dart", "int x = 1;\n")])?;
    std::os::unix::fs::symlink("../shared", project.root.join("lib/shared"))?;
    project.edit(&[(
        "lib/other.dart",
        "import 'shared/x.dart'; // BAD avoid_null_bang\n",
    )])?;
    let all = project.check()?;
    assert!(asked(&project)?.iter().all(|run| run == "whole"), "{all}");
    Ok(())
}

#[test]
fn a_change_in_one_package_reaches_the_other_one_that_imports_it() -> Fine {
    let list = r#"{"configVersion":2,"packages":[{"name":"kit","rootUri":"../../kit","packageUri":"lib/"}]}"#;
    let base = [
        ("analysis_options.yaml", NAMED.1),
        (
            "app/pubspec.yaml",
            "name: app\ndependencies:\n  kit:\n    path: ../kit\n",
        ),
        ("app/.dart_tool/package_config.json", list),
        ("app/lib/a.dart", "import 'package:kit/k.dart';\n"),
        ("app/lib/b.dart", "int b = 1;\n"),
        ("app/lib/c.dart", "int c = 1;\n"),
        ("kit/pubspec.yaml", "name: kit\n"),
        ("kit/lib/k.dart", "int k = 1;\n"),
        ("kit/lib/z.dart", "int z = 1;\n"),
    ];
    let edit = ("kit/lib/k.dart", "int k = 2; // BAD avoid_null_bang\n");
    let project = project("dart-lint-two", &base, &[edit])?;
    let all = project.check()?;
    assert_eq!(
        places(&all),
        ["kit/lib/k.dart:1 flutter_skill_lints/avoid_null_bang"],
        "{all}"
    );
    let first = asked(&project)?.first().cloned().unwrap_or_default();
    assert_eq!(first, "app/lib/a.dart kit/lib/k.dart", "{all}");
    Ok(())
}

#[test]
fn a_known_answer_for_the_whole_base_serves_a_smaller_question() -> Fine {
    let project = project("dart-lint-known", APP, &[("build.yaml", "targets: {}\n")])?;
    project.check()?;
    project.edit(&[(
        "lib/model.dart",
        "class Model {} // BAD avoid_null_bang\nint a = 1;\n",
    )])?;
    project.check()?;
    fs::remove_file(project.root.join("build.yaml"))?;
    let all = project.check()?;
    let runs = asked(&project)?;
    let whole = runs.iter().filter(|run| *run == "whole").count();
    assert_eq!((runs.len(), whole), (3, 2), "{runs:?} {all}");
    assert_eq!(places(&all), Vec::<String>::new(), "{all}");
    Ok(())
}
