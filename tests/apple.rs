mod named;
mod scratch;
mod support;

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const PROGRAM: &str = env!("CARGO_BIN_EXE_hard-eng");
const WORKFLOW: &str = ".github/workflows/ci.yml";
const SCENE: &str = "import Flutter\n\nfinal class Own {\n  func one() -> Int { 1 }\n}\n";
/// What `flutter create` writes, with the comments and the gaps of a person.
const STARTER: &str = "import Flutter\nimport UIKit\n\n@main\n@objc class AppDelegate: FlutterAppDelegate {\n  override func application(\n    _ application: UIApplication,\n    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?\n  ) -> Bool {\n    GeneratedPluginRegistrant.register(with: self)\n    return super.application(application, didFinishLaunchingWithOptions: launchOptions)\n  }\n}\n";

fn said(out: &Output) -> String {
    let text =
        |bytes: &[u8]| String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| "no UTF-8".into());
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

struct World {
    dir: PathBuf,
    root: PathBuf,
}

impl World {
    /// A project with these files at its base, and Hard Eng installed.
    fn new(name: &str, files: &[(&str, &str)]) -> Result<World, Box<dyn Error>> {
        let dir = scratch::scratch(name)?;
        let root = dir.join("project");
        fs::create_dir(&root)?;
        fs::create_dir(dir.join("bin"))?;
        let world = World { dir, root };
        world.git(&["init", "-q", "-b", "develop"])?;
        let digest = Sha256::digest(fs::read(PROGRAM)?);
        let program: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let line = |platform: &str| {
            let archive = "0".repeat(64);
            format!("{platform} {archive} {program} https://example.invalid/{platform}.gz\n")
        };
        let lock = format!(
            "hard-eng-lock 1\n{}{}",
            line("darwin-arm64"),
            line("linux-x64")
        );
        write(&world.root, ".he/hard-eng.lock", &lock)?;
        write(
            &world.root,
            "hard-eng.json",
            "{\n  \"schema_version\": 1,\n  \"base_branch\": \"develop\",\n  \"flutter\": \"3.47.9\"\n}\n",
        )?;
        for (path, text) in files {
            write(&world.root, path, text)?;
        }
        world.commit("files")?;
        let out = world.command(PROGRAM).arg("install").output()?;
        assert!(out.status.success(), "{}", said(&out));
        world.commit("base")?;
        Ok(world)
    }

    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut command = named::named(program);
        let path = format!(
            "{}:/usr/bin:/bin",
            hard_eng::git::path_text(&self.dir.join("bin")).unwrap_or("")
        );
        command
            .current_dir(&self.root)
            .env("PATH", path)
            .env("XDG_DATA_HOME", self.dir.join("data"));
        for name in [
            "GIT_DIR",
            "GITHUB_ACTIONS",
            "GITHUB_OUTPUT",
            "HARD_ENG_APPLE",
            "IS_PRIVATE",
            "MAC",
            "CI",
        ] {
            command.env_remove(name);
        }
        command
    }

    fn git(&self, words: &[&str]) -> Tested {
        let out = self
            .command("git")
            .args(["-c", "user.name=fixture"])
            .args(["-c", "user.email=fixture@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(words)
            .output()?;
        assert!(out.status.success(), "{words:?}: {}", said(&out));
        Ok(())
    }

    fn commit(&self, name: &str) -> Tested {
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "-m", name])
    }

    /// Adds these files as one change and says what the plan answers.
    fn plan(&self, path: &str, text: &str) -> Result<(String, String), Box<dyn Error>> {
        write(&self.root, path, text)?;
        self.commit("change")?;
        let output = self.dir.join("output");
        fs::write(&output, "")?;
        let mut command = self.command(PROGRAM);
        command.args(["apple", "plan", "--base", "HEAD^"]);
        let out = command.env("GITHUB_OUTPUT", &output).output()?;
        assert!(out.status.success(), "{}", said(&out));
        Ok((said(&out), fs::read_to_string(output)?))
    }

    fn workflow(&self) -> Result<Value, Box<dyn Error>> {
        let text = fs::read_to_string(self.root.join(WORKFLOW))?;
        Ok(yaml_serde::from_str(&text)?)
    }

    /// A program of the Mac that writes its words down and then does this.
    fn fake(&self, name: &str, text: &str) -> Tested {
        let path = self.dir.join("bin").join(name);
        let log = hard_eng::git::path_text(&self.dir.join("log"))?.to_owned();
        fs::write(
            &path,
            format!("#!/bin/sh\necho \"{name} $*\" >>'{log}'\n{text}\n"),
        )?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        Ok(())
    }
}

fn app(more: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut files = vec![
        (
            "pubspec.yaml",
            "name: app\nenvironment:\n  sdk: ^3.9.0\n  flutter: 3.47.9\ndependencies:\n  flutter:\n    sdk: flutter\n  native:\n    path: packages/native\n",
        ),
        (
            "packages/native/pubspec.yaml",
            "name: native\nenvironment:\n  sdk: ^3.9.0\n",
        ),
        ("lib/main.dart", "void main() {}\n"),
        (
            "ios/Runner.xcodeproj/project.pbxproj",
            "path = ../macos/Runner/Native/Shared.swift;\n",
        ),
        ("ios/Runner/AppDelegate.swift", STARTER),
        ("ios/Flutter/Generated.swift", SCENE),
    ];
    files.extend(more);
    files
}

const OWN: (&str, &str) = ("ios/Runner/Own.swift", SCENE);
const OWN_TESTS: (&str, &str) = ("ios/RunnerTests/OwnTests.swift", "import XCTest\n");
const PACKAGE: [(&str, &str); 4] = [
    (
        "Package.swift",
        "// swift-tools-version: 6.0\nimport PackageDescription\n",
    ),
    ("Sources/Core/one.swift", SCENE),
    ("Tests/CoreTests/one.swift", "import Testing\n"),
    ("server/index.txt", "one\n"),
];

#[test]
fn install_gives_a_project_with_its_own_apple_code_a_job_on_a_mac() -> Tested {
    for (name, files, on_mac) in [
        ("apple-own", app(&[OWN]), true),
        ("apple-starter", app(&[]), false),
        ("apple-package", PACKAGE.to_vec(), true),
        ("apple-package-bare", vec![PACKAGE[0], PACKAGE[1]], false),
    ] {
        let world = World::new(name, &files)?;
        let workflow = world.workflow()?;
        let jobs = workflow["jobs"].as_object().ok_or("no jobs")?;
        assert_eq!(jobs.contains_key("apple"), on_mac, "{name}");
        assert_eq!(jobs.contains_key("apple-plan"), on_mac, "{name}");
        let verify = &jobs["verify"];
        if on_mac {
            assert_eq!(verify["needs"], serde_json::json!(["stage", "apple"]));
            assert_eq!(verify["env"]["HARD_ENG_APPLE"], "${{ needs.apple.result }}");
            assert_eq!(verify["env"]["BASE_SHA"], jobs["check"]["env"]["BASE_SHA"]);
        } else {
            assert_eq!(verify["needs"], "stage", "{name}");
            assert_eq!(verify["env"], jobs["check"]["env"], "{name}");
        }
        let steps = jobs.get("apple").map(|job| job["steps"].to_string());
        let has_flutter = steps.is_some_and(|steps| steps.contains("releases_macos.json"));
        assert_eq!(has_flutter, name == "apple-own", "{name}");
        let text = fs::read_to_string(world.root.join(WORKFLOW))?;
        assert!(!text.contains("@VERIFY") && !text.contains("@APPLE") && !text.contains("@MAC"));
    }
    Ok(())
}

#[test]
fn only_a_change_that_the_app_is_built_from_asks_for_a_mac() -> Tested {
    let world = World::new("apple-plan", &app(&[OWN, OWN_TESTS]))?;
    for (path, on_mac) in [
        ("lib/main.dart", false),
        ("README.md", false),
        ("ios/README.md", false),
        ("android/app/One.kt", false),
        ("ios/Runner/Own.swift", true),
        ("ios/Runner/Info.plist", true),
        ("pubspec.lock", true),
        ("packages/native/lib/one.dart", false),
        ("packages/native/darwin/one.swift", true),
        ("macos/Runner/Native/Shared.swift", true),
    ] {
        let (said, output) = world.plan(path, "// another\n")?;
        assert_eq!(output, format!("mac={on_mac}\n"), "{path}: {said}");
    }
    let world = World::new("apple-plan-package", &PACKAGE)?;
    for (path, on_mac) in [
        ("server/index.txt", false),
        ("Sources/Core/one.swift", true),
    ] {
        let (said, output) = world.plan(path, "// another\n")?;
        assert_eq!(output, format!("mac={on_mac}\n"), "{path}: {said}");
    }
    Ok(())
}

#[test]
fn a_private_repository_starts_no_paid_mac_that_nobody_chose() -> Tested {
    let world = World::new("apple-paid", &PACKAGE)?;
    write(&world.root, "Sources/Core/one.swift", "// another\n")?;
    world.commit("change")?;
    for (private, mac, passes) in [
        ("true", "", false),
        ("true", "\"macos-latest\"", true),
        ("false", "", true),
    ] {
        let mut command = world.command(PROGRAM);
        command.args(["apple", "plan", "--base", "HEAD^"]);
        let out = command
            .env("IS_PRIVATE", private)
            .env("MAC", mac)
            .output()?;
        assert_eq!(out.status.success(), passes, "{}", said(&out));
        assert_eq!(said(&out).contains("CI_MACOS_RUNS_ON"), !passes);
    }
    Ok(())
}

#[test]
fn verify_takes_the_answer_of_the_mac_and_nothing_else_passes() -> Tested {
    let world = World::new("apple-verify", &PACKAGE)?;
    write(&world.root, "Sources/Core/one.swift", "// another\n")?;
    world.commit("change")?;
    let verify = |result: Option<&str>, hosted: bool| -> Result<Output, Box<dyn Error>> {
        let mut command = world.command(PROGRAM);
        command.args(["verify", "--base", "HEAD^"]);
        command.arg("--records").arg(world.dir.join("records"));
        if let Some(result) = result {
            command.env("HARD_ENG_APPLE", result);
        }
        if hosted {
            for (name, value) in [
                ("GITHUB_ACTIONS", "true"),
                ("GITHUB_SHA", "0123456789012345678901234567890123456789"),
                ("GITHUB_RUN_ID", "7"),
                ("GITHUB_RUN_ATTEMPT", "1"),
                ("GITHUB_REPOSITORY", "one/app"),
                (
                    "GITHUB_WORKFLOW_REF",
                    "one/app/.github/workflows/ci.yml@refs/pull/1/merge",
                ),
            ] {
                command.env(name, value);
            }
        }
        Ok(command.output()?)
    };
    let here = verify(None, false)?;
    assert!(here.status.success(), "{}", said(&here));
    let wanted = "apple (needs-a-mac) the workflow of the pull request runs it on a Mac";
    assert!(said(&here).contains(wanted), "{}", said(&here));
    assert!(!said(&here).contains("not judged"), "{}", said(&here));
    for result in [None, Some("skipped"), Some("failure"), Some("cancelled")] {
        let out = verify(result, true)?;
        assert!(!out.status.success(), "{result:?}: {}", said(&out));
        assert!(said(&out).contains("Next step: "), "{}", said(&out));
    }
    let out = verify(Some("success"), true)?;
    assert!(out.status.success(), "{}", said(&out));
    let mut found = String::new();
    for tree in fs::read_dir(world.dir.join("records"))? {
        found = fs::read_to_string(tree?.path().join("apple.json")).unwrap_or(found);
    }
    assert!(found.contains("\"success\""), "{found}");
    Ok(())
}

const DEVICES: &str = r#"{"devices":{"com.apple.CoreSimulator.SimRuntime.iOS-26-2":[{"name":"iPhone 17","udid":"NEW","state":"Shutdown"},{"name":"iPad Pro","udid":"PAD","state":"Booted"}],"com.apple.CoreSimulator.SimRuntime.iOS-18-6":[{"name":"iPhone 16","udid":"OLD","state":"Shutdown"}]}}"#;

/// The programs of a Mac, with this answer of the tests and this coverage of the one source file.
fn mac(world: &World, tests: &str, lines: (u32, u32)) -> Tested {
    for name in ["swift", "pod", "flutter", "xcodebuild"] {
        world.fake(name, "")?;
    }
    let path = hard_eng::git::path_text(&world.root.join("ios/Runner/Own.swift"))?.to_owned();
    let (run, all) = lines;
    let lines = format!(
        r#"{{"targets":[{{"files":[{{"path":"{path}","executableLines":{all},"coveredLines":{run}}}]}}]}}"#
    );
    world.fake(
        "xcrun",
        &format!(
            "case \"$1 $2\" in\n'simctl list') echo '{DEVICES}' ;;\n'xcresulttool get') echo '{tests}' ;;\n'xccov view') echo '{lines}' ;;\nesac"
        ),
    )
}

const PASSED: &str = r#"{"result":"Passed","failedTests":0,"passedTests":3}"#;

#[test]
fn the_mac_builds_and_tests_the_app_and_each_fault_stops_it() -> Tested {
    let world = World::new(
        "apple-run",
        &app(&[OWN, OWN_TESTS, ("ios/Podfile", "platform :ios\n")]),
    )?;
    write(&world.root, OWN_TESTS.0, "import XCTest\n\n")?;
    let run = || -> Result<Output, Box<dyn Error>> {
        let mut command = world.command(PROGRAM);
        Ok(command.args(["apple", "--base", "HEAD"]).output()?)
    };
    let none = run()?;
    assert!(!none.status.success() && said(&none).contains("on a Mac"));

    mac(&world, PASSED, (8, 10))?;
    let out = run()?;
    assert!(out.status.success(), "{}", said(&out));
    let log = fs::read_to_string(world.dir.join("log"))?;
    for line in [
        "swift format lint --strict --parallel -- ios/RunnerTests/OwnTests.swift\n",
        "flutter precache --ios\n",
        "pod install --deployment\n",
        "-destination id=NEW ",
        "-onlyUsePackageVersionsFromResolvedFile",
        "SWIFT_TREAT_WARNINGS_AS_ERRORS=$(HARD_ENG_STRICT_$(PROJECT_NAME)) HARD_ENG_STRICT_Runner=YES\n",
    ] {
        assert!(log.contains(line), "{line}: {log}");
    }

    for name in ["swift", "pod", "flutter", "xcodebuild"] {
        // The first question to Xcode is only if it is ready.
        world.fake(name, "[ \"$1\" = -checkFirstLaunchStatus ]")?;
        let out = run()?;
        assert!(!out.status.success(), "{name}: {}", said(&out));
        assert!(
            said(&out).contains(&format!("`{name} ")),
            "{name}: {}",
            said(&out)
        );
        world.fake(name, "")?;
    }
    for (tests, why) in [
        (
            r#"{"result":"Failed","failedTests":1,"passedTests":2}"#,
            "1 tests failed",
        ),
        (
            r#"{"result":"Passed","failedTests":0,"passedTests":0}"#,
            "no test ran",
        ),
        ("{}", "cannot be read"),
    ] {
        mac(&world, tests, (8, 10))?;
        let out = run()?;
        assert!(!out.status.success(), "{}", said(&out));
        assert!(said(&out).contains(why), "{}", said(&out));
    }

    // Too few tested lines stop only a change of that file.
    mac(&world, PASSED, (6, 10))?;
    let out = run()?;
    assert!(out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("fewer than 70%"), "{}", said(&out));
    Ok(())
}

#[test]
fn a_setting_of_the_project_reaches_xcode_and_takes_no_check_away() -> Tested {
    let world = World::new("apple-settings", &app(&[OWN, OWN_TESTS]))?;
    mac(&world, PASSED, (8, 10))?;
    let run = |setting: &str| -> Result<Output, Box<dyn Error>> {
        let text = format!(
            "{{\"schema_version\": 1, \"base_branch\": \"develop\", \"flutter\": \"3.47.9\", \"xcode_settings\": [\"{setting}\"]}}\n"
        );
        write(&world.root, "hard-eng.json", &text)?;
        write(&world.root, OWN_TESTS.0, "import XCTest\n\n")?;
        let mut command = world.command(PROGRAM);
        Ok(command.args(["apple", "--base", "HEAD"]).output()?)
    };
    let out = run("RUNNER_ENTITLEMENTS=DebugCoverage")?;
    assert!(out.status.success(), "{}", said(&out));
    let log = fs::read_to_string(world.dir.join("log"))?;
    assert!(log.contains(" RUNNER_ENTITLEMENTS=DebugCoverage "), "{log}");
    for bad in [
        "HARD_ENG_STRICT_Runner=NO",
        "SWIFT_SUPPRESS_WARNINGS=YES",
        "-skip-testing:RunnerTests",
        "ONE",
    ] {
        let out = run(bad)?;
        assert!(!out.status.success(), "{bad}: {}", said(&out));
        assert!(
            said(&out).contains("xcode_settings"),
            "{bad}: {}",
            said(&out)
        );
    }
    Ok(())
}
