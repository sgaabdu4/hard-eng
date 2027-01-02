mod command;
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
        self.planned()
    }

    /// What the plan answers to the files as they are now.
    fn planned(&self) -> Result<(String, String), Box<dyn Error>> {
        self.commit("change")?;
        let output = self.dir.join("output");
        fs::write(&output, "")?;
        let mut command = self.command(PROGRAM);
        command.args(["apple", "plan", "--base", "HEAD^"]);
        let out = command.env("GITHUB_OUTPUT", &output).output()?;
        assert!(out.status.success(), "{}", said(&out));
        Ok((said(&out), fs::read_to_string(output)?))
    }

    /// Runs `verify` on the last commit, on GitHub with this result of the Mac, or here.
    fn verify(&self, result: Option<&str>, hosted: bool) -> Result<Output, Box<dyn Error>> {
        let mut command = self.command(PROGRAM);
        command.args(["verify", "--base", "HEAD^"]);
        command.arg("--records").arg(self.dir.join("records"));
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

/// A hung build ends red before GitHub cancels the job, and each job of the Mac says when that is.
#[test]
fn a_hung_build_stops_red_at_the_end_of_the_ci_job() -> Tested {
    let world = World::new(
        "apple-hung",
        &app(&[OWN, OWN_TESTS, ("ios/Podfile", "platform :ios\n")]),
    )?;
    let jobs = world.workflow()?["jobs"].clone();
    for name in ["apple-plan", "apple"] {
        let steps = jobs[name]["steps"].as_array().ok_or("no steps")?;
        let end = steps
            .iter()
            .find(|step| step["name"] == "Set the end of the job");
        let end = end.ok_or_else(|| format!("{name} sets no end"))?;
        assert_eq!(
            end["env"]["MINUTES"], jobs[name]["timeout-minutes"],
            "{name}"
        );
    }
    write(&world.root, OWN_TESTS.0, "import XCTest\n\n")?;
    mac(&world, PASSED, (8, 10))?;
    world.fake(
        "xcodebuild",
        "[ \"$1\" = -checkFirstLaunchStatus ] || exec sleep 40",
    )?;
    let until = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    let mut command = world.command(PROGRAM);
    command.env("HARD_ENG_UNTIL", (until.as_secs() + 5).to_string());
    let out = command.args(["apple", "--base", "HEAD"]).output()?;
    assert!(!out.status.success(), "{}", said(&out));
    let told = said(&out);
    assert!(told.contains("time limit of this CI job"), "{told}");
    Ok(())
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
            assert_eq!(
                verify["needs"],
                serde_json::json!(["stage", "night", "apple"])
            );
            assert_eq!(verify["env"]["HARD_ENG_APPLE"], "${{ needs.apple.result }}");
            assert_eq!(verify["env"]["BASE_SHA"], jobs["check"]["env"]["BASE_SHA"]);
            // A public repository gives no request from outside to a machine of the owner.
            let machine = jobs["apple"]["runs-on"].as_str().unwrap_or_default();
            assert!(
                machine.starts_with("${{ github.event.repository.private && "),
                "{machine}"
            );
        } else {
            assert_eq!(
                verify["needs"],
                serde_json::json!(["stage", "night"]),
                "{name}"
            );
            assert_eq!(verify["env"], jobs["check"]["env"], "{name}");
        }
        let steps = jobs.get("apple").map(|job| job["steps"].to_string());
        let has_flutter = steps.is_some_and(|steps| steps.contains("releases_macos.json"));
        assert_eq!(has_flutter, name == "apple-own", "{name}");
        let text = fs::read_to_string(world.root.join(WORKFLOW))?;
        assert!(!text.contains("@VERIFY") && !text.contains("@APPLE") && !text.contains("@MAC"));
        assert!(!text.contains("@SHARED"), "{name}");
        let judged = command::program()?
            .current_dir(&world.root)
            .env("PATH", "/usr/bin:/bin")
            .env_remove("GIT_DIR")
            .args(["check", "--base", "HEAD^"])
            .output()?;
        // No Dart SDK is here, so those jobs stay open.
        assert!(
            said(&judged).contains(" 0 failed"),
            "{name}: {}",
            said(&judged)
        );
    }
    Ok(())
}

#[test]
fn the_mac_takes_the_flutter_that_its_image_holds_before_it_loads_one() -> Tested {
    let world = World::new("apple-held", &app(&[OWN]))?;
    let steps = world.workflow()?["jobs"]["apple"]["steps"].clone();
    let step = steps
        .as_array()
        .and_then(|steps| {
            steps
                .iter()
                .find(|step| step["name"] == "Install Flutter 3.47.9")
        })
        .and_then(|step| step["run"].as_str())
        .ok_or("no Flutter step")?;
    // Each archive is asked for with this program, so a step that loads one fails here.
    world.fake("curl", "exit 9")?;
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "x64",
    };
    for (version, taken) in [("3.47.9", true), ("3.47.8", false)] {
        let cache = world.dir.join(format!("cache-{version}"));
        let held = cache.join(format!("flutter/stable-{version}-{arch}/flutter/bin"));
        fs::create_dir_all(&held)?;
        fs::write(held.join("flutter"), "#!/bin/sh\n")?;
        fs::set_permissions(held.join("flutter"), fs::Permissions::from_mode(0o755))?;
        let path = world.dir.join(format!("path-{version}"));
        let out = world
            .command("bash")
            .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", step])
            .env("RUNNER_TEMP", &world.dir)
            .env("RUNNER_TOOL_CACHE", &cache)
            .env("GITHUB_PATH", &path)
            .output()?;
        assert_eq!(out.status.success(), taken, "{version}: {}", said(&out));
        let added = fs::read_to_string(&path).unwrap_or_default();
        let wanted = format!("{}\n", hard_eng::git::path_text(&held)?);
        assert_eq!(added, if taken { wanted } else { String::new() });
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
    // The hosts name a commit of zeros before the first push, and then each file is new.
    for hosted in ["false", "true"] {
        let zeros = "0".repeat(40);
        let mut command = world.command(PROGRAM);
        command.args(["apple", "plan", "--base", &zeros]);
        let out = command.env("GITHUB_ACTIONS", hosted).output()?;
        assert!(out.status.success(), "{}", said(&out));
        assert!(said(&out).contains("a Mac judges "), "{}", said(&out));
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
    let verify = |result, hosted| world.verify(result, hosted);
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
        "PROJECT_NAME=x",
        "OTHER_SWIFT_FLAGS=-no-warnings-as-errors",
        "EXCLUDED_SOURCE_FILE_NAMES=Own.swift",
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

#[test]
fn a_change_that_takes_the_judge_of_swift_code_away_does_not_pass() -> Tested {
    let broken = "broken {{{\n";
    let package = "Sources/Core/one.swift";
    let app = app(&[OWN]);
    for (name, files, gone, to, code) in [
        ("apple-lost-tests", PACKAGE.to_vec(), "Tests", None, package),
        (
            "apple-moved-tests",
            PACKAGE.to_vec(),
            "Tests",
            Some("Checks"),
            package,
        ),
        (
            "apple-lost-manifest",
            PACKAGE.to_vec(),
            "Package.swift",
            None,
            package,
        ),
        (
            "apple-lost-project",
            app.clone(),
            "ios/Runner.xcodeproj",
            None,
            OWN.0,
        ),
        (
            "apple-moved-app",
            app.clone(),
            "ios",
            Some("apple"),
            "apple/Runner/Own.swift",
        ),
        (
            "apple-lost-renamed",
            PACKAGE.to_vec(),
            "Tests",
            None,
            "Sources/Core/two.swift",
        ),
        (
            "apple-moved-renamed",
            app.clone(),
            "ios",
            Some("apple"),
            "apple/Runner/Own2.swift",
        ),
    ] {
        let world = World::new(name, &files)?;
        match to {
            Some(to) => world.git(&["mv", gone, to])?,
            None => world.git(&["rm", "-rq", gone])?,
        }
        write(&world.root, code, broken)?;
        world.commit("change")?;
        for (result, hosted) in [
            (Some("skipped"), true),
            (Some("success"), true),
            (None, false),
        ] {
            let out = world.verify(result, hosted)?;
            assert!(!out.status.success(), "{name}: {}", said(&out));
            assert!(said(&out).contains(code), "{name}: {}", said(&out));
            assert!(said(&out).contains("Next step: "), "{name}: {}", said(&out));
        }
    }
    Ok(())
}

#[test]
fn swift_code_can_go_with_all_that_judges_it() -> Tested {
    let mut files = app(&[OWN]);
    let project = files.iter_mut().find(|file| file.0.ends_with("pbxproj"));
    project.ok_or("no project")?.1 = "path = Own.swift;\n";
    let world = World::new("apple-last", &files)?;
    world.git(&["rm", "-q", OWN.0])?;
    world.commit("change")?;
    let out = world.verify(Some("skipped"), true)?;
    assert!(!out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("still names"), "{}", said(&out));
    write(
        &world.root,
        "ios/Runner.xcodeproj/project.pbxproj",
        "path = AppDelegate.swift;\n",
    )?;
    world.git(&["commit", "-qa", "--amend", "-m", "change"])?;
    let out = world.verify(Some("skipped"), true)?;
    assert!(out.status.success(), "{}", said(&out));

    // The file moves to where the project still finds it, or to a package that the app builds.
    for (to, text) in [
        (
            "macos/Runner/Own.swift",
            "path = ../macos/Runner/Own.swift;\n",
        ),
        ("packages/native/ios/Own.swift", "path = MyOwn.swift;\n"),
    ] {
        write(&world.root, "ios/Runner.xcodeproj/project.pbxproj", text)?;
        write(&world.root, to, SCENE)?;
        world.git(&["add", "-A"])?;
        world.git(&["commit", "-qa", "--amend", "-m", "change"])?;
        let out = world.verify(Some("skipped"), true)?;
        assert!(!said(&out).contains("still names"), "{to}: {}", said(&out));
        assert!(!said(&out).contains("takes away"), "{to}: {}", said(&out));
        world.git(&["rm", "-q", "-f", to])?;
    }

    let mut files = app(&[OWN]);
    files.push(("server/Own.swift", SCENE));
    let world = World::new("apple-last-other", &files)?;
    world.git(&["rm", "-rq", "ios"])?;
    write(&world.root, "server/Own.swift", "// another\n")?;
    world.commit("change")?;
    let out = world.verify(Some("skipped"), true)?;
    assert!(out.status.success(), "{}", said(&out));

    let world = World::new("apple-last-package", &PACKAGE)?;
    world.git(&["rm", "-rq", "Package.swift", "Sources", "Tests"])?;
    world.commit("change")?;
    let out = world.verify(Some("skipped"), true)?;
    assert!(out.status.success(), "{}", said(&out));
    Ok(())
}

#[test]
fn code_that_the_build_takes_from_another_folder_asks_for_a_mac() -> Tested {
    let files = app(&[
        OWN,
        (
            "ios/Runner.xcodeproj/project.pbxproj",
            "path = ../macos/Runner/Native/Shared.swift;\nrelativePath = \"../Native Kit\";\n",
        ),
        (
            "Native Kit/Package.swift",
            "let package = Package(dependencies: [.package(path: \"../Deep\")])\n",
        ),
        ("Deep/Package.swift", "// one\n"),
        (
            "packages/native/pubspec.yaml",
            "name: native\nenvironment:\n  sdk: ^3.9.0\ndependencies:\n  second: any\n",
        ),
        (
            "packages/second/pubspec.yaml",
            "name: second\nenvironment:\n  sdk: ^3.9.0\n",
        ),
        (
            "packages/other/pubspec.yaml",
            "name: other\nenvironment:\n  sdk: ^3.9.0\n",
        ),
    ]);
    let world = World::new("apple-outside", &files)?;
    for (path, on_mac) in [
        ("Native Kit/Sources/one.swift", true),
        ("Deep/Sources/one.swift", true),
        ("packages/second/ios/one.swift", true),
        ("packages/other/ios/one.swift", false),
    ] {
        let (said, output) = world.plan(path, "// another\n")?;
        assert_eq!(output, format!("mac={on_mac}\n"), "{path}: {said}");
    }
    let settings = |more: &str| {
        format!(
            "{{\"schema_version\": 1, \"base_branch\": \"develop\", \"flutter\": \"3.47.9\"{more}}}\n"
        )
    };
    for (text, on_mac) in [
        (settings(""), false),
        (
            settings(", \"xcode_settings\": [\"CODE_SIGN_IDENTITY=-\"]"),
            true,
        ),
        (settings("").replace("3.47.9", "3.47.8"), true),
    ] {
        let (said, output) = world.plan("hard-eng.json", &text)?;
        assert_eq!(output, format!("mac={on_mac}\n"), "{text}: {said}");
    }

    let world = World::new(
        "apple-outside-example",
        &[
            (
                "pubspec.yaml",
                "name: native\nenvironment:\n  sdk: ^3.9.0\n",
            ),
            (
                "example/pubspec.yaml",
                "name: example\nenvironment:\n  sdk: ^3.9.0\ndependencies:\n  native:\n    path: ../\n",
            ),
            ("example/ios/Runner.xcodeproj/project.pbxproj", "one\n"),
            ("example/ios/Runner/Own.swift", SCENE),
        ],
    )?;
    for path in ["ios/Classes/one.swift", "darwin/Classes/one.swift"] {
        let (said, output) = world.plan(path, "// another\n")?;
        assert_eq!(output, "mac=true\n", "{path}: {said}");
    }

    let mut files = PACKAGE.to_vec();
    files[0].1 = "let package = Package(dependencies: [.package(path: \"local/Core\")], targets: [.target(name: \"Lib\", path: \"Lib\")])\n";
    files.push(("local/Core/Package.swift", "// one\n"));
    let world = World::new("apple-outside-package", &files)?;
    for path in ["Lib/one.swift", "local/Core/Sources/one.swift"] {
        let (said, output) = world.plan(path, "// another\n")?;
        assert_eq!(output, "mac=true\n", "{path}: {said}");
    }
    Ok(())
}

#[test]
fn a_file_that_a_step_of_the_workflow_wrote_asks_for_no_mac() -> Tested {
    let world = World::new("apple-dirty", &app(&[OWN]))?;
    write(&world.root, "lib/one.txt", "one\n")?;
    world.commit("change")?;
    write(&world.root, "pubspec.lock", "packages: {}\n")?;
    write(&world.root, OWN.0, "// written by a tool\n")?;
    let out = world.verify(Some("skipped"), true)?;
    assert!(!said(&out).contains("the job `apple`"), "{}", said(&out));
    Ok(())
}

/// A `swift` that writes these test cases and this coverage of the package.
fn swift(world: &World, cases: &str, coverage: &str) -> Tested {
    let path = |name: &str| -> Result<String, Box<dyn Error>> {
        Ok(hard_eng::git::path_text(&world.dir.join(name))?.to_owned())
    };
    let coverage_file = path("coverage.json")?;
    fs::write(&coverage_file, coverage)?;
    world.fake("xcodebuild", "")?;
    // Without `--parallel` the real program writes no report of XCTest.
    world.fake(
        "swift",
        &format!(
            "case \"$*\" in\n*--show-codecov-path*) echo '{coverage_file}' ;;\n*--parallel*--xunit-output*) for last; do :; done; echo '<testsuite>{cases}</testsuite>' >\"$last\" ;;\nesac"
        ),
    )
}

#[test]
fn a_package_passes_only_with_a_test_that_ran_and_a_coverage_that_names_its_code() -> Tested {
    let world = World::new("apple-package-run", &PACKAGE)?;
    write(&world.root, "Tests/CoreTests/one.swift", "import XCTest\n")?;
    let path = hard_eng::git::path_text(&world.root.join("Sources/Core/one.swift"))?.to_owned();
    let lines = |run: u32| {
        format!(
            r#"{{"data":[{{"files":[{{"filename":"{path}","summary":{{"lines":{{"count":10,"covered":{run}}}}}}}]}}]}}"#
        )
    };
    let one = "<testcase name=\"one\"></testcase>";
    let skipped = "<testcase name=\"one\"><skipped /></testcase>";
    for (cases, coverage, why) in [
        (one, lines(9), None),
        (skipped, lines(9), Some("no test ran")),
        ("", lines(9), Some("no test ran")),
        (one, "{\"data\":[]}".to_owned(), Some("names no line")),
    ] {
        swift(&world, cases, &coverage)?;
        let mut command = world.command(PROGRAM);
        let out = command.args(["apple", "--base", "HEAD"]).output()?;
        assert_eq!(out.status.success(), why.is_none(), "{}", said(&out));
        assert!(said(&out).contains(why.unwrap_or("pass")), "{}", said(&out));
    }
    Ok(())
}

#[test]
fn a_change_that_switches_a_check_of_swift_code_off_is_refused() -> Tested {
    let world = World::new("apple-off", &PACKAGE)?;
    for (path, text, is_off) in [
        (
            "Sources/Core/a.swift",
            "// swift-format-ignore-file\n",
            true,
        ),
        (
            "Sources/Core/b.swift",
            "Button(\"Go\") {}.disabled(isBusy)\n",
            false,
        ),
        (
            "Tests/CoreTests/c.swift",
            "throw XCTSkip(\"later\")\n",
            true,
        ),
        (
            "Tests/CoreTests/d.swift",
            "@Test(.disabled(\"later\")) func one() {}\n",
            true,
        ),
        (
            "Tests/CoreTests/e.swift",
            "@Test(.enabled(if: false)) func one() {}\n",
            true,
        ),
        ("one.xcscheme", "skipped = \"YES\"\n", true),
        ("two.xcscheme", "skipped = \"NO\"\n", false),
        (
            "Tests/CoreTests/f.swift",
            "XCTExpectFailure(\"later\")\n",
            true,
        ),
        ("ios/Pods/One/g.swift", "throw XCTSkip(\"later\")\n", false),
        ("two.xctestplan", "\"enabled\" : false,\n", true),
        ("one.xctestplan", "\"skippedTests\" : [\n", true),
    ] {
        write(&world.root, path, text)?;
        let mut command = world.command(PROGRAM);
        command.args(["check", "--base", "HEAD"]);
        let out = command.output()?;
        let is_told = said(&out).contains(&format!("{path}:1"));
        assert_eq!(is_told, is_off, "{path}: {}", said(&out));
        fs::remove_file(world.root.join(path))?;
    }
    Ok(())
}
