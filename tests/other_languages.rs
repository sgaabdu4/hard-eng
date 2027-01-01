//! A project with no JavaScript package, and a package with no compiler settings. What no job judges is named.

mod dart_sdk;
mod locks;
mod scratch;
mod support;
mod ws;

use hard_eng::record::Outcome;
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use support::write;
use ws::{Repo, git, text};

type Tested = Result<(), Box<dyn Error>>;

fn project(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let top = scratch::scratch(name)?;
    let mut repo = Repo {
        root: top.join("project"),
        records: top.join("records"),
        xdg: top.join("xdg"),
        base: String::new(),
    };
    fs::create_dir_all(&repo.root)?;
    git(&repo.root, &["init", "-q"])?;
    for (file, content) in files {
        write(&repo.root, file, content)?;
    }
    commit(&mut repo)?;
    Ok(repo)
}

fn commit(repo: &mut Repo) -> Tested {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "--allow-empty", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn said(repo: &Repo, command: &str, code: i32) -> Result<String, Box<dyn Error>> {
    let out = repo.run(command)?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(code), "{command}: {said}");
    Ok(said)
}

fn jobs(repo: &Repo) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let out = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    let value: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    let all = value["jobs"].as_array().ok_or("jobs")?;
    let names = all.iter().filter_map(|item| item["job"].as_str());
    Ok(names.map(str::to_owned).collect())
}

fn join(dir: &str, file: &str) -> String {
    format!("{dir}/{file}")
}

fn names<const N: usize>(all: [&str; N]) -> BTreeSet<String> {
    all.map(str::to_owned).into()
}

const BAD: &str =
    "import re\n\ndef valid(texts):\n    return [re.match(\"a+\", text) for text in texts]\n";
const GOOD: &str = "def valid(text: str) -> bool:\n    return bool(text)\n\n\nvalid(\"\")\n";

#[test]
fn the_rules_judge_a_project_with_no_package_and_each_language_is_named() -> Tested {
    let repo = project("other-python", &[])?;
    write(&repo.root, "app.py", BAD)?;
    let heard = said(&repo, "check", 1)?;
    assert!(
        heard.contains("app.py:4 hot-path-regex-in-function"),
        "{heard}"
    );
    assert!(
        heard.contains("not judged by tests: Python, 1 changed file, first app.py"),
        "{heard}"
    );
    write(&repo.root, "app.py", GOOD)?;
    write(&repo.root, "lib/more.py", GOOD)?;
    write(&repo.root, "src/main.rs", "fn main() {}\n")?;
    write(&repo.root, "Sources/App.swift", "let size = 1\n")?;
    write(&repo.root, "main.go", "package main\n")?;
    write(&repo.root, "node_modules/a/a.rb", "")?;
    write(&repo.root, ".hooks/hard-eng.py", GOOD)?;
    write(&repo.root, ".hooks/own.py", GOOD)?;
    let owed = said(&repo, "verify", 1)?;
    assert!(owed.contains("no test ran, because the project has no JavaScript package"));
    assert!(
        owed.starts_with("hard-eng verify: fail, Go, Rust, Swift changed"),
        "{owed}"
    );
    assert!(
        owed.contains("secrets (no-record), py-format (no-record), py-lint (no-record), py-types (no-record), py-whole (no-record), risky-code (no-record) run hard-eng check"),
        "{owed}"
    );
    let heard = said(&repo, "check", 1)?;
    assert!(
        heard.starts_with("hard-eng check: fail (")
            && heard.contains("\nGo, Rust, Swift changed, and no job of Hard Eng builds or tests it. Next step: name in hard-eng.json what does"),
        "{heard}"
    );
    let named = r#"{"schema_version": 1, "not_judged": {"Rust": "cargo test in CI", "Swift": "xcodebuild test in CI"}}"#;
    write(&repo.root, "hard-eng.json", named)?;
    let heard = said(&repo, "check", 1)?;
    assert!(heard.contains("\nGo changed, and no job"), "{heard}");
    assert!(
        heard.contains(
            "not judged by Hard Eng, newly named in hard-eng.json: Rust, judged by cargo test in CI"
        ),
        "{heard}"
    );
    let named = named.replace("}}", r#", "Go": "go test in CI"}}"#);
    write(&repo.root, "hard-eng.json", &named)?;
    let heard = said(&repo, "check", 0)?;
    for line in [
        "tests: Python, 2 changed files, first app.py",
        "types or tests: Rust, 1 changed file, first src/main.rs",
        "types or tests: Swift, 1 changed file, first Sources/App.swift",
        "any job: Go, 1 changed file, first main.go",
        "any job: the older Hard Eng, 2 changed files, first .hooks/hard-eng.py",
    ] {
        assert!(
            heard.contains(&format!("\nnot judged by {line}\n")),
            "{heard}"
        );
    }
    assert!(!heard.contains("Ruby") && !heard.contains("JavaScript"));
    fs::remove_file(repo.root.join(".hooks/hard-eng.py"))?;
    let heard = said(&repo, "check", 0)?;
    for line in [
        "tests: Python, 2 changed files, first app.py",
        "any job for its language: Python, 1 changed file, first .hooks/own.py",
    ] {
        assert!(heard.contains(line), "{heard}");
    }
    let owed = said(&repo, "verify", 0)?;
    assert!(
        owed.contains("\n8 passed here, 0 failed, 0 owed\n"),
        "{owed}"
    );
    assert_eq!(
        jobs(&repo)?,
        names([
            "own-rules",
            "py-format",
            "py-lint",
            "py-types",
            "py-whole",
            "risky-code",
            "secrets",
            "switch-offs-added"
        ])
    );
    fs::remove_dir_all(&repo.records)?;
    said(&repo, "check", 0)?;
    let records = repo.records(&["own-rules", "js-types", "js-test"])?;
    let kept: Vec<_> = records
        .iter()
        .map(|(job, one)| (job, &one.result))
        .collect();
    assert_eq!(kept, [(&"own-rules".to_owned(), &Outcome::Success)]);

    write(
        &repo.root,
        "hard-eng.json",
        "{\"schema_version\": 1, \"deploy_units\": [{\"name\": \"api\", \"path\": \"api\"}]}",
    )?;
    let units = ws::hard_eng(&repo.root, &["units", "--base", &repo.base])?;
    assert!(text(&units.stdout).contains("\"api\""), "{units:?}");
    Ok(())
}

#[test]
fn a_language_that_nothing_judges_is_named_only_with_what_judges_it() -> Tested {
    let read = |named: &str| {
        let text =
            format!("{{\"schema_version\": 1, \"deploy_units\": [], \"not_judged\": {{{named}}}}}");
        hard_eng::project::Project::from_json(&text).map_err(|why| why.to_string())
    };
    let kept = read(r#""Rust": "cargo test in CI""#)?;
    assert_eq!(kept.not_judged["Rust"], "cargo test in CI");
    for named in [
        r#""Rust": " ""#,
        r#""Python": "pytest""#,
        r#""rust": "cargo""#,
    ] {
        let refused = read(named).err().ok_or(named)?;
        assert!(refused.contains("not_judged names "), "{refused}");
    }
    Ok(())
}

#[test]
fn a_deleted_vendored_or_tool_written_program_stops_nothing() -> Tested {
    let repo = project("other-written", &[("old/main.go", "package main\n")])?;
    fs::remove_file(repo.root.join("old/main.go"))?;
    write(&repo.root, "app.py", GOOD)?;
    write(&repo.root, "vendor/lib/lib.go", "package lib\n")?;
    let marked = "// Code generated by protoc-gen-go. DO NOT EDIT.\n\npackage api\n";
    write(&repo.root, "api/feed.pb.go", marked)?;
    write(
        &repo.root,
        "macos/Flutter/GeneratedPluginRegistrant.swift",
        "import FlutterMacOS\n",
    )?;
    write(
        &repo.root,
        "linux/runner/window.cc",
        "// Code generated by a tool. DO NOT EDIT.\nint a;\n",
    )?;
    write(&repo.root, "android/app/build.gradle.kts", "plugins {}\n")?;
    said(&repo, "check", 0)?;
    write(&repo.root, "cmd/main.go", "package main\n")?;
    // A check or verify that fails keeps no job of it as a pass that a push or a later step can count.
    let marks = || -> Result<Vec<std::path::PathBuf>, Box<dyn Error>> {
        let mut marks = Vec::new();
        let mut folders = vec![repo.records.clone()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(&folder)? {
                let path = entry?.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|end| end == "build") {
                    marks.push(path);
                }
            }
        }
        Ok(marks)
    };
    write(
        &repo.root,
        "test_app.py",
        "def test_one() -> None:\n    assert 1 + 1 == 2\n",
    )?;
    for command in ["check", "verify"] {
        fs::remove_dir_all(&repo.records)?;
        let heard = said(&repo, command, 1)?;
        assert!(heard.contains("Go changed, and no job"), "{heard}");
        let marks = marks()?;
        assert!(marks.is_empty(), "{command}: {marks:?}");
    }
    Ok(())
}

#[test]
fn the_platform_files_of_a_flutter_app_stop_nothing_and_those_of_a_plugin_do() -> Tested {
    let app = "name: app\ndependencies:\n  flutter:\n    sdk: flutter\nflutter:\n  uses-material-design: true\n";
    let repo = project("other-flutter", &[("mobile/pubspec.yaml", app)])?;
    for (path, text) in [
        (
            "mobile/ios/Runner/AppDelegate.swift",
            "import Flutter\n@main class AppDelegate {}\n",
        ),
        (
            "mobile/macos/Runner/MainFlutterWindow.swift",
            "import FlutterMacOS\n",
        ),
        (
            "mobile/android/app/src/main/kotlin/com/example/app/MainActivity.kt",
            "class MainActivity\n",
        ),
        (
            "mobile/android/app/src/main/java/com/example/app/Bridge.java",
            "class Bridge {}\n",
        ),
        ("mobile/linux/runner/my_application.cc", "int a;\n"),
        (
            "mobile/windows/runner/main.cpp",
            "int main() { return 0; }\n",
        ),
    ] {
        write(&repo.root, path, text)?;
    }
    let out = repo.run("check")?;
    let heard = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(!heard.contains("changed, and no job"), "{heard}");
    let quoted = app.replace("sdk: flutter", "sdk: \"flutter\"  # the SDK");
    write(&repo.root, "mobile/pubspec.yaml", &quoted)?;
    let out = repo.run("check")?;
    let heard = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(!heard.contains("changed, and no job"), "{heard}");
    let flow = app.replace(
        "flutter:\n  uses-material-design: true\n",
        "flutter: {plugin: {platforms: {ios: {pluginClass: P}}}}\n",
    );
    write(&repo.root, "mobile/pubspec.yaml", &flow)?;
    let out = repo.run("check")?;
    let heard = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(heard.contains("changed, and no job"), "{heard}");
    let plugin = app.replace(
        "uses-material-design: true",
        "plugin:\n    platforms:\n      ios:\n        pluginClass: P",
    );
    write(&repo.root, "mobile/pubspec.yaml", &plugin)?;
    let out = repo.run("check")?;
    let heard = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(heard.contains("changed, and no job"), "{heard}");
    Ok(())
}

#[test]
fn a_check_that_fails_already_names_no_unjudged_language_until_the_rest_passes() -> Tested {
    let repo = project(
        "other-quiet",
        &[
            ("web/package.json", "{}\n"),
            ("web/bunfig.toml", "[test]\n"),
        ],
    )?;
    write(&repo.root, "cmd/main.go", "package main\n")?;
    write(&repo.root, "web/app.js", "export const   a = 1;\n")?;
    let heard = said(&repo, "check", 1)?;
    assert!(heard.contains("web/app.js format"), "{heard}");
    assert!(!heard.contains("Go changed, and no job"), "{heard}");
    write(&repo.root, "web/app.js", "export const a = 1;\n")?;
    let heard = said(&repo, "check", 1)?;
    assert!(heard.contains("\nGo changed, and no job"), "{heard}");
    Ok(())
}

#[test]
fn a_deleted_file_is_named_too() -> Tested {
    let repo = project("other-deleted", &[("test_app.py", GOOD)])?;
    fs::remove_file(repo.root.join("test_app.py"))?;
    let heard = said(&repo, "check", 0)?;
    assert!(
        heard.contains("Python, 1 changed file, first test_app.py"),
        "{heard}"
    );
    Ok(())
}

#[test]
fn script_with_no_package_gets_format_and_lint_and_is_named() -> Tested {
    let repo = project(
        "other-script",
        &[
            ("web/package.json", "{}\n"),
            ("web/bunfig.toml", "[test]\n"),
        ],
    )?;
    write(&repo.root, "web/app.js", "export const   a = 1;\n")?;
    let heard = said(&repo, "check", 1)?;
    assert!(heard.contains("web/app.js format"), "{heard}");
    write(&repo.root, "web/app.js", "export const a = 1;\n")?;
    let heard = said(&repo, "check", 0)?;
    assert!(
        heard.contains("not judged by types or tests: JavaScript and TypeScript in no package, 1 changed file, first web/app.js"),
        "{heard}"
    );
    assert!(
        heard.contains("\nnot read: web/bunfig.toml, 0 more, because a bunfig.toml counts only")
    );
    let wanted = names([
        "js-format",
        "js-lint",
        "own-rules",
        "risky-code",
        "secrets",
        "switch-offs-added",
    ]);
    assert_eq!(jobs(&repo)?, wanted);
    Ok(())
}

#[test]
fn a_package_that_goes_away_leaves_no_source_behind() -> Tested {
    let start = [
        ("package.json", "{\"name\": \"a\"}\n"),
        ("src/a.js", "export const a = 1;\n"),
        ("src/a.test.js", "export {};\n"),
        ("main.py", GOOD),
    ];
    let repo = project("other-gone", &start)?;
    fs::remove_file(repo.root.join("package.json"))?;
    for command in ["check", "verify"] {
        assert!(said(&repo, command, 1)?.contains("no package was found"));
    }
    write(&repo.root, ".gitignore", "src\n")?;
    git(&repo.root, &["rm", "-r", "-q", "--cached", "src"])?;
    assert!(said(&repo, "check", 1)?.contains("no package was found"));
    fs::remove_dir_all(repo.root.join("src"))?;
    assert!(said(&repo, "check", 0)?.contains("0 packages"));
    said(&repo, "verify", 0)?;

    let broken = project(
        "other-broken",
        &[("package.json", "{\"workspaces\": [\"none/*\"]}\n")],
    )?;
    write(&broken.root, "main.py", GOOD)?;
    assert!(said(&broken, "check", 1)?.contains("no package was found"));
    Ok(())
}

const LOST_APP: &str = "the root is no Dart app any more";

fn dart_app(name: &str) -> Result<Repo, Box<dyn Error>> {
    let app = [
        ("pubspec.yaml", "name: a\n"),
        ("lib/a.dart", "void a() {}\n"),
    ];
    project(name, &app)
}

fn check_with_dart(repo: &Repo, code: i32) -> Result<String, Box<dyn Error>> {
    let sdk = repo.root.with_file_name("sdk");
    write(&sdk, "version", "3.14.1")?;
    let clean = "echo '{\"version\":1,\"diagnostics\":[]}'\n";
    dart_sdk::dart(&sdk.join("bin/dart"), clean)?;
    let packages = "{\"configVersion\":2,\"packages\":[]}";
    write(&repo.root, ".dart_tool/package_config.json", packages)?;
    write(&repo.root, ".git/info/exclude", ".dart_tool/\n")?;
    let path = format!("{}/bin:/usr/bin:/bin", hard_eng::git::path_text(&sdk)?);
    let out = repo.run_with_env("check", &[("PATH", &path)])?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(code), "{said}");
    Ok(said)
}

#[test]
fn a_dart_app_does_not_lose_its_analyzer() -> Tested {
    let repo = dart_app("other-dart")?;
    write(&repo.root, "package.json", "{\"private\": true}\n")?;
    check_with_dart(&repo, 0)?;
    assert!(jobs(&repo)?.contains("dart-analyze"), "beside a package");
    fs::remove_file(repo.root.join("package.json"))?;
    fs::remove_file(repo.root.join("pubspec.yaml"))?;
    assert!(said(&repo, "check", 1)?.contains(LOST_APP));
    fs::remove_dir_all(repo.root.join("lib"))?;
    write(&repo.root, "main.py", GOOD)?;
    let heard = said(&repo, "check", 0)?;
    assert!(
        heard.contains("Dart, 1 changed file, first lib/a.dart"),
        "{heard}"
    );
    Ok(())
}

#[test]
fn a_dart_app_may_become_a_package_when_no_dart_file_stays_and_may_live_beside_one() -> Tested {
    let repo = dart_app("other-dart-leaves")?;
    write(&repo.root, "package.json", "{\"private\": true}\n")?;
    fs::remove_dir_all(repo.root.join("lib"))?;
    said(&repo, "check", 0)?;

    let mut both = project("other-dart-beside", &[("package.json", "{}\n")])?;
    write(&both.root, "pubspec.yaml", "name: a\n")?;
    write(
        &both.root,
        "analysis_options.yaml",
        include_str!("data/strict_dart.yaml"),
    )?;
    write(&both.root, "lib/a.dart", "void a() {}\n")?;
    let heard = check_with_dart(&both, 0)?;
    assert!(!heard.contains(": Dart"), "{heard}");
    commit(&mut both)?;
    write(&both.root, "lib/a.dart", "void c() {}\n")?;
    let heard = check_with_dart(&both, 0)?;
    assert!(!heard.contains(": Dart"), "{heard}");
    write(&both.root, "tool.js", "export const a = 1;\n")?;
    commit(&mut both)?;
    write(&both.root, "lib/a.dart", "void b() {}\n")?;
    assert!(jobs(&both)?.contains("own-rules"));
    fs::remove_file(both.root.join("tool.js"))?;
    fs::remove_file(both.root.join("package.json"))?;
    let wanted = names([
        "dart-analyze",
        "dart-dead-code",
        "dart-format",
        "dart-lines-covered",
        "own-rules",
        "packages",
        "secrets",
        "switch-offs-added",
    ]);
    assert_eq!(jobs(&both)?, wanted);
    Ok(())
}

#[test]
fn a_refused_digest_ends_a_run_with_no_package_as_failed() -> Tested {
    let repo = project("other-refused", &[("app.py", GOOD)])?;
    write(&repo.root, "more.py", GOOD)?;
    std::os::unix::fs::symlink("/usr/bin", repo.root.join("programs"))?;
    for command in ["check", "verify"] {
        let heard = said(&repo, command, 1)?;
        assert!(
            heard.contains(&format!("hard-eng {command}: fail, the jobs ran"))
                && heard.contains("the link programs points outside"),
            "{heard}"
        );
    }
    Ok(())
}

#[test]
fn a_healthy_dart_app_names_the_languages_that_its_analyzer_does_not_read() -> Tested {
    let repo = dart_app("other-dart-names")?;
    write(&repo.root, "lib/a.dart", "int a() => 1;\n")?;
    assert!(!check_with_dart(&repo, 0)?.contains("not judged"));
    write(&repo.root, "tool/a.py", GOOD)?;
    write(&repo.root, "web/a.js", "export const a = 1;\n")?;
    let heard = check_with_dart(&repo, 0)?;
    for line in [
        "tests: Python, 1 changed file, first tool/a.py",
        "types or tests: JavaScript and TypeScript in no package, 1 changed file, first web/a.js",
    ] {
        assert!(
            heard.contains(&format!("\nnot judged by {line}\n")),
            "{heard}"
        );
    }
    assert!(!heard.contains(": Dart"), "{heard}");
    let heard = said(&repo, "verify", 1)?;
    assert!(
        heard.contains("lib/a.dart:1 the coverage report does not list this file"),
        "{heard}"
    );
    Ok(())
}

#[test]
fn a_package_that_turns_into_a_dart_app_must_take_its_source_with_it() -> Tested {
    let start = [
        ("package.json", "{\"name\": \"a\"}\n"),
        ("src/a.js", "export const a = 1;\n"),
    ];
    let repo = project("other-swapped", &start)?;
    fs::remove_file(repo.root.join("package.json"))?;
    write(&repo.root, "pubspec.yaml", "name: a\n")?;
    write(
        &repo.root,
        "analysis_options.yaml",
        include_str!("data/strict_dart.yaml"),
    )?;
    write(&repo.root, "lib/a.dart", "void a() {}\n")?;
    assert!(check_with_dart(&repo, 1)?.contains("no package was found"));
    let listed = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    assert!(text(&listed.stderr).contains("no package was found"));
    fs::remove_dir_all(repo.root.join("src"))?;
    check_with_dart(&repo, 0)?;
    assert!(jobs(&repo)?.contains("dart-analyze"));
    Ok(())
}

#[test]
fn a_changed_file_that_no_package_of_a_workspace_owns_is_named() -> Tested {
    let repo = ws::ready("other-unowned")?;
    write(&repo.root, "tools/one.js", "export const one = 1;\n")?;
    write(&repo.root, "app/main.dart", "void main() {}\n")?;
    let heard = said(&repo, "check", 0)?;
    for line in [
        "types or tests: JavaScript and TypeScript in no package, 1 changed file, first tools/one.js",
        "types or tests: Dart, 1 changed file, first app/main.dart",
    ] {
        assert!(
            heard.contains(&format!("\nnot judged by {line}\n")),
            "{heard}"
        );
    }
    Ok(())
}

const A_TEST: &str = "import { expect, test } from \"bun:test\";\nimport { a } from \"./a\";\n\ntest(\"a\", () => {\n  expect(a).toBe(1);\n});\n";
const UNTYPED: &str = "has no tsconfig.json and no TypeScript file";

#[test]
fn a_package_of_javascript_with_no_compiler_settings_is_named_and_the_others_are_typed() -> Tested {
    let mut repo = ws::ready("other-untyped")?;
    let old = "packages/shared";
    let dir = "packages/app-two";
    for file in git(&repo.root, &["ls-files", dir])?.lines() {
        if !file.ends_with("package.json") {
            fs::remove_file(repo.root.join(file))?;
        }
    }
    commit(&mut repo)?;
    write(&repo.root, &join(dir, "a.js"), "export const a = 1;\n")?;
    write(&repo.root, &join(dir, "a.test.js"), A_TEST)?;
    write(&repo.root, &join(dir, "b.js"), "export const b = 1;\n")?;
    let named =
        format!("not judged by types: {dir} {UNTYPED}, 3 JavaScript files, first {dir}/a.js");
    assert!(said(&repo, "check", 0)?.contains(&named));
    assert!(!jobs(&repo)?.contains("js-types"));
    assert!(said(&repo, "verify", 1)?.contains(&format!("{dir}/b.js")));

    repo.append(
        &join(old, "src/list.ts"),
        "\nexport const wrong: number = \"\";\n",
    )?;
    let heard = said(&repo, "check", 1)?;
    assert!(
        heard.contains(&named) && heard.contains("TS2322"),
        "{heard}"
    );
    repo.edit(&join(old, "src/list.ts"), |text| text.replace("\"\"", "1"))?;
    for _ in 0..2 {
        assert!(said(&repo, "check", 0)?.contains(&named));
    }
    assert!(jobs(&repo)?.contains("js-types"));
    let the_test = repo.root.join(dir).join("a.test.js");
    fs::remove_file(&the_test)?;
    let alone = said(&repo, "check", 1)?;
    assert!(
        alone.contains("hard-eng check: fail, the jobs ran and found nothing")
            && alone.contains(&format!("because {dir}/a.js is outside"))
            && alone.contains("Add a test file to the package"),
        "{alone}"
    );
    fs::write(the_test, A_TEST)?;

    let fault = format!("{dir}/tsconfig.json this package has no tsconfig.json");
    for (file, content, code) in [
        ("c.ts", "export const c = 1;\n", 1),
        (
            "jsconfig.json",
            "{\"compilerOptions\": {\"checkJs\": true}}\n",
            1,
        ),
        ("jsconfig.json", "{\"extends\": \"../base.json\"}\n", 1),
        (
            "jsconfig.json",
            "{ // editor\n\"compilerOptions\": {\"checkJs\": true}}\n",
            1,
        ),
        (
            "jsconfig.json",
            "{\"compilerOptions\": {\"checkJs\": false}}\n",
            0,
        ),
    ] {
        let file = join(dir, file);
        write(&repo.root, &file, content)?;
        assert_eq!(
            said(&repo, "check", code)?.contains(&fault),
            code == 1,
            "{file}"
        );
        fs::remove_file(repo.root.join(file))?;
    }
    write(
        &repo.root,
        &join(dir, "tsconfig.json"),
        "{\"compilerOptions\": {\"allowJs\": true}}\n",
    )?;
    commit(&mut repo)?;
    fs::remove_file(repo.root.join(dir).join("tsconfig.json"))?;
    assert!(said(&repo, "check", 1)?.contains(&fault));
    Ok(())
}

const CHECK_JS: &str = "{\"compilerOptions\": {\"allowJs\": true, \"checkJs\": true}}\n";

#[test]
fn a_package_with_checked_javascript_cannot_leave_the_type_job_by_a_move() -> Tested {
    let mut repo = ws::ready("other-moved")?;
    let old = "packages/app-two";
    for file in git(&repo.root, &["ls-files", old])?.lines() {
        if !file.ends_with("package.json") {
            fs::remove_file(repo.root.join(file))?;
        }
    }
    write(&repo.root, &join(old, "a.js"), "export const a = 1;\n")?;
    write(&repo.root, &join(old, "a.test.js"), A_TEST)?;
    write(&repo.root, &join(old, "tsconfig.json"), CHECK_JS)?;
    commit(&mut repo)?;
    let new = "packages/app-new";
    fs::rename(repo.root.join(old), repo.root.join(new))?;
    fs::remove_file(repo.root.join(new).join("tsconfig.json"))?;
    let heard = said(&repo, "check", 1)?;
    assert!(!heard.contains(UNTYPED), "{heard}");

    fs::rename(repo.root.join(new), repo.root.join(old))?;
    git(&repo.root, &["checkout", "-q", "--", "."])?;
    write(
        &repo.root,
        &join(new, "package.json"),
        "{\"name\": \"@fixture/app-new\", \"private\": true}\n",
    )?;
    write(&repo.root, &join(new, "b.js"), "export const b = 1;\n")?;
    write(
        &repo.root,
        &join(new, "b.test.js"),
        &A_TEST
            .replace(" a ", " b ")
            .replace("./a", "./b")
            .replace("(a)", "(b)"),
    )?;
    let edited = CHECK_JS.replacen('{', "{\"extends\": \"../../tsconfig.base.json\", ", 1);
    write(&repo.root, &join(old, "tsconfig.json"), &edited)?;
    locks::commit_matching_lock(&mut repo)?;
    let fault = format!("{new}/tsconfig.json this package has no tsconfig.json");
    let named = format!("{new} {UNTYPED}");
    let heard = said(&repo, "check", 0)?;
    assert!(heard.contains(&named), "{heard}");
    for file in ["a.js", "a.test.js"] {
        fs::remove_file(repo.root.join(old).join(file))?;
    }
    write(&repo.root, &join(old, "c.js"), "export const c = 1;\n")?;
    let heard = said(&repo, "check", 1)?;
    assert!(heard.contains(&fault), "{heard}");
    Ok(())
}

#[test]
fn settings_above_a_package_that_check_javascript_keep_its_type_job() -> Tested {
    let mut repo = ws::ready("other-above")?;
    let dir = "packages/app-two";
    for file in git(&repo.root, &["ls-files", dir])?.lines() {
        if !file.ends_with("package.json") {
            fs::remove_file(repo.root.join(file))?;
        }
    }
    write(&repo.root, &join(dir, "a.js"), "export const a = 1;\n")?;
    write(&repo.root, &join(dir, "a.test.js"), A_TEST)?;
    commit(&mut repo)?;
    write(
        &repo.root,
        &join(dir, "a.js"),
        "export const a = 1;\nexport const b = 1;\n",
    )?;
    let named = format!("not judged by types: {dir} {UNTYPED}");
    assert!(said(&repo, "check", 0)?.contains(&named));
    let kept = fs::read_to_string(repo.root.join("tsconfig.json")).ok();
    for place in ["tsconfig.json", "packages/app-two/deep/tsconfig.json"] {
        write(&repo.root, place, CHECK_JS)?;
        let heard = said(&repo, "check", 1)?;
        assert!(
            heard.contains(&format!(
                "{dir}/tsconfig.json this package has no tsconfig.json"
            )),
            "{place}: {heard}"
        );
        match &kept {
            Some(kept) if place == "tsconfig.json" => write(&repo.root, place, kept)?,
            _ => fs::remove_file(repo.root.join(place))?,
        }
    }
    write(
        &repo.root,
        &join(dir, "tsconfig.json"),
        "{\"compilerOptions\": {\"checkJs\": \"wrong\"}}\n",
    )?;
    let heard = said(&repo, "check", 1)?;
    assert!(!heard.contains(UNTYPED), "{heard}");
    Ok(())
}

#[test]
fn a_codex_session_whose_hooks_did_not_start_is_told_so() -> Tested {
    let mut with = project("codex-hooks-off", &[("a.txt", "one\n")])?;
    assert!(ws::hard_eng(&with.root, &["install"])?.status.success());
    commit(&mut with)?;
    let without = project("codex-no-hooks", &[("a.txt", "one\n")])?;
    let run = |repo: &Repo, command: &str, session: Option<&str>| -> Result<_, Box<dyn Error>> {
        let mut program = ws::program()?;
        program.args([command, "--base", &repo.base]);
        program
            .current_dir(&repo.root)
            .env("XDG_DATA_HOME", &repo.xdg);
        program.env_remove("CODEX_SESSION_ID");
        if let Some(session) = session {
            program.env("CODEX_SESSION_ID", session);
        }
        let out = program.output()?;
        assert!(out.status.success(), "{}", text(&out.stderr));
        Ok(text(&out.stdout).contains("Codex started no hook of Hard Eng in this session"))
    };
    for command in ["check", "verify"] {
        assert!(run(&with, command, Some(command))?, "{command}");
        assert!(!run(&with, command, Some(command))?, "{command} again");
        assert!(!run(&with, command, None)?, "{command} without Codex");
        assert!(
            !run(&without, command, Some("s1"))?,
            "{command} without hooks"
        );
    }
    // A long session can end a turn when its start is no longer kept.
    for (event, session) in [("SessionStart", "s1"), ("Stop", "s2")] {
        let input = serde_json::json!({
            "hook_event_name": event, "source": "startup", "session_id": session,
            "turn_id": "t", "stop_hook_active": false, "cwd": with.root,
        });
        let mut hook = ws::program()?
            .arg("hook")
            .env("XDG_DATA_HOME", &with.xdg)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()?;
        let mut stdin = hook.stdin.take().ok_or("no input")?;
        std::io::Write::write_all(&mut stdin, input.to_string().as_bytes())?;
        drop(stdin);
        assert!(hook.wait()?.success(), "{event}");
        assert!(!run(&with, "check", Some(session))?, "{event}");
    }
    assert!(run(&with, "check", Some("s3"))?);
    Ok(())
}

#[test]
fn a_run_below_the_top_names_the_changed_files_that_it_did_not_look_at() -> Tested {
    let files = [("docs/page.md", "one\n"), ("app/list.txt", "one\n")];
    let repo = project("below-top", &files)?;
    let docs = repo.root.join("docs");
    let top = fs::canonicalize(&repo.root)?;
    let top = hard_eng::git::shell_word(&top);
    for command in ["check", "verify"] {
        let out = ws::hard_eng(&docs, &[command, "--base", &repo.base])?;
        let heard = text(&out.stdout);
        assert!(out.status.success(), "{command}: {heard}");
        assert!(!heard.contains("not looked at"), "{command}: {heard}");
    }
    write(&repo.root, "app/list.txt", "two\n")?;
    write(&repo.root, "new.txt", "one\n")?;
    let from_top = ["--base", &repo.base, "--root", "docs"];
    for command in ["check", "verify"] {
        for (folder, words) in [(&docs, &from_top[..2]), (&repo.root, &from_top[..])] {
            let out = ws::hard_eng(folder, &[&[command], words].concat())?;
            let heard = text(&out.stdout);
            assert!(out.status.success(), "{command} {words:?}: {heard}");
            for part in [
                "pass, no file changed",
                "not looked at: 2 changed files outside docs/, first app/list.txt",
                &format!("{command} --base {} --root {top}`", repo.base),
            ] {
                assert!(heard.contains(part), "no {part:?} in {heard}");
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_change_that_leaves_hard_eng_json_alone_reads_no_older_copy_of_it() -> Tested {
    use std::os::unix::fs::PermissionsExt;
    let named = r#"{"schema_version": 1, "not_judged": {"Rust": "cargo test in CI"}}"#;
    let repo = project(
        "unjudged-no-base-read",
        &[("src/main.rs", "fn main() {}\n"), ("hard-eng.json", named)],
    )?;
    write(&repo.root, "src/main.rs", "fn main() { let _ = 1; }\n")?;
    let folder = repo.root.with_file_name("counted");
    fs::create_dir_all(&folder)?;
    let log = folder.join("log");
    let path = std::env::var_os("PATH").ok_or("PATH")?;
    let real = std::env::split_paths(&path)
        .map(|one| one.join("git"))
        .find(|one| one.is_file())
        .ok_or("no git on PATH")?;
    let shown = hard_eng::git::shown;
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
        shown(&log),
        shown(&real)
    );
    fs::write(folder.join("git"), script)?;
    fs::set_permissions(folder.join("git"), fs::Permissions::from_mode(0o755))?;
    let folders = std::iter::once(folder).chain(std::env::split_paths(&path));
    let path = std::env::join_paths(folders)?;
    let path = path.to_str().ok_or("PATH")?;
    let out = repo.run_with_env("check", &[("PATH", path)])?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(said.contains("not judged by"), "{said}");
    let started = fs::read_to_string(&log)?;
    assert!(
        !started
            .lines()
            .any(|line| line.contains(":./hard-eng.json")),
        "{started}"
    );
    Ok(())
}
