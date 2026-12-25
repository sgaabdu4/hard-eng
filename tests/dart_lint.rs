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
    print("run", file=runs)
assert os.path.isfile(asked["sdk"] + "/version"), "no SDK"
files, findings, ignored = [], [], []
for root in asked["roots"]:
    for folder, below, names in os.walk(root):
        below[:] = [one for one in below if not one.startswith(".")]
        for file in sorted(os.path.join(folder, name) for name in names if name.endswith(".dart")):
            text = open(file).read()
            if "MISSING" in text and not os.path.isfile(file[:-4] + "g.dart"):
                sys.exit(file + " needs a generated file")
            files.append(file)
            for at, line in enumerate(text.splitlines(), 1):
                found = re.search(r"(BAD|HID) (\w+)", line)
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
fn a_plugin_that_only_an_included_file_names_is_told_as_not_judged() -> Fine {
    let told = "not judged by dart-analyze: the analyzer plugin flutter_skill_lints";
    let new = ("lib/b.dart", "int second() => 2;\n");
    let own = project("dart-lint-own", BASE, &[new])?.check()?;
    assert!(!own.contains(told), "{own}");
    let include = ("analysis_options.yaml", "include: base.yaml\n");
    let files = [PUBSPEC, include, ("base.yaml", NAMED.1), OLD];
    let all = project("dart-lint-include", &files, &[new])?.check()?;
    assert!(!started(&all) && all.contains(told), "{all}");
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
