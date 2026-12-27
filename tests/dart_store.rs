mod command;
mod dart_sdk;
mod scratch;
mod support;

use hard_eng::git::shown;
use hard_eng::record::{Evidence, Outcome, Record};
use hard_eng::work::tool_command;
use scratch::scratch;
use std::error::Error;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Output;
use support::write;

type Fine = Result<(), Box<dyn Error>>;

const CONFIG: &str = ".dart_tool/package_config.json";
const OPTIONS: &str = "analysis_options.yaml";
const PLUGIN_LINKS: &str = "windows/flutter/ephemeral/.plugin_symlinks";
const CLEAN: &str = r#"{"version":1,"diagnostics":[]}"#;

struct Project {
    root: PathBuf,
    base: String,
    home: PathBuf,
    app: PathBuf,
}

fn say(out: &Output) -> Result<String, Box<dyn Error>> {
    Ok(format!(
        "{}{}",
        std::str::from_utf8(&out.stdout)?,
        std::str::from_utf8(&out.stderr)?
    ))
}

fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = tool_command(Path::new("git"), root)
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .output()?;
    assert!(out.status.success(), "git {args:?}: {}", say(&out)?);
    Ok(say(&out)?.trim().to_owned())
}

fn uri(dir: &Path) -> Result<String, Box<dyn Error>> {
    Ok(url::Url::from_directory_path(dir)
        .map_err(|()| "no folder URI")?
        .to_string())
}

impl Project {
    fn new(name: &str) -> Result<Self, Box<dyn Error>> {
        let root = scratch(name)?.join("ws");
        write(&root, "README.md", "# Fixture\n")?;
        git(&root, &["init", "-q"])?;
        git(&root, &["add", "-A"])?;
        git(&root, &["commit", "-q", "-m", "base"])?;
        let base = git(&root, &["rev-parse", "HEAD"])?;
        let home = root.with_file_name("home");
        let sdk = home.join("flutter/bin/cache/dart-sdk");
        write(&sdk, "version", "3.14.2")?;
        let script = "echo start \"$@\" >> \"$HOME/starts\"\ncat \"$HOME/answer\"\n";
        dart_sdk::dart(&sdk.join("bin/dart"), script)?;
        write(&home, "flutter/bin/flutter", "#!/bin/sh\nexit 2\n")?;
        let flutter = home.join("flutter/bin/flutter");
        fs::set_permissions(flutter, fs::Permissions::from_mode(0o755))?;
        write(&home, "answer", CLEAN)?;
        write(&home, "starts", "")?;
        let app = root.join("app");
        write(&app, "pubspec.yaml", "name: app\n")?;
        write(&app, "lib/main.dart", "import 'package:dep/dep.dart';\n")?;
        write(&home, "cache/dep-1.0.0/lib/dep.dart", "int dep = 1;\n")?;
        let project = Self {
            root,
            base,
            home,
            app,
        };
        project.list(&project.app, "../")?;
        Ok(project)
    }

    fn dep(&self) -> PathBuf {
        self.home.join("cache/dep-1.0.0")
    }

    fn list(&self, folder: &Path, app: &str) -> Fine {
        write(
            folder,
            CONFIG,
            &serde_json::json!({
                "configVersion": 2,
                "packages": [
                    {"name": "app", "rootUri": app, "packageUri": "lib/", "languageVersion": "3.0"},
                    {"name": "dep", "rootUri": uri(&self.dep())?, "packageUri": "lib/", "languageVersion": "3.0"}
                ],
                "generator": "pub",
                "generatorVersion": "3.14.2",
                "flutterRoot": uri(&self.home.join("flutter"))?,
                "flutterVersion": "3.50.2",
                "pubCache": uri(&self.home.join("cache"))?
            })
            .to_string(),
        )
    }

    fn start(&self) -> Result<Output, Box<dyn Error>> {
        let records = self.root.with_file_name("records");
        if records.exists() {
            fs::remove_dir_all(&records)?;
        }
        Ok(self
            .command()?
            .args(["check", "--base", &self.base, "--records"])
            .arg(&records)
            .output()?)
    }

    fn command(&self) -> Result<std::process::Command, Box<dyn Error>> {
        let mut program = command::program()?;
        program
            .current_dir(&self.app)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", shown(&self.home.join("flutter/bin"))),
            )
            .env("HOME", &self.home)
            .env("XDG_DATA_HOME", self.root.with_file_name("xdg"));
        Ok(program)
    }

    fn check(&self) -> Result<(String, bool, bool), Box<dyn Error>> {
        let before = self.starts()?;
        let out = self.start()?;
        let said = say(&out)?;
        let records = self.root.with_file_name("records");
        let tree = fs::read_dir(&records)?.next().ok_or("no records")??;
        let record =
            Record::from_json(&fs::read_to_string(tree.path().join("dart-analyze.json"))?)?;
        let passed = record.result == Outcome::Success;
        let failed = said.rsplit_once(" failed: ").map_or("", |(_, end)| end);
        let is_other = |job: &str| job.contains('-') && !job.starts_with("dart-analyze");
        let names = failed.split(" owed").next().unwrap_or_default().split(", ");
        let is_alone = !said.contains("but no result counts") && !names.clone().any(is_other);
        assert_eq!(out.status.success(), passed && is_alone, "{said}");
        let hit = matches!(record.evidence, Evidence::StoreHit { .. });
        assert_eq!(self.starts()? - before, usize::from(!hit), "{said}");
        Ok((said, passed, hit))
    }

    fn starts(&self) -> Result<usize, Box<dyn Error>> {
        Ok(fs::read_to_string(self.home.join("starts"))?
            .lines()
            .count())
    }

    fn reused(&self) -> Fine {
        for hit in [false, true, true] {
            let (said, passed, stored) = self.check()?;
            assert!(passed && stored == hit, "hit {hit}: {said}");
        }
        Ok(())
    }

    fn refused(&self, words: &[&str]) -> Fine {
        for _ in 0..2 {
            let (said, passed, stored) = self.check()?;
            assert!(passed && !stored, "{said}");
            for word in words {
                assert!(said.contains(word), "{word}: {said}");
            }
        }
        Ok(())
    }

    /// Each edit gives a new run, and the edited project is then stored again.
    fn each_edit_runs(&self, edits: &[(&Path, &str)]) -> Fine {
        self.reused()?;
        for (dir, file) in edits {
            let path = dir.join(file);
            let old = fs::read_to_string(&path)?;
            fs::write(&path, format!("{old} "))?;
            self.reused()
                .map_err(|e| format!("{}: {e}", shown(&path)))?;
        }
        Ok(())
    }
}

#[test]
fn settings_that_name_no_plugin_and_no_lost_include_are_reused_until_a_byte_changes() -> Fine {
    let project = Project::new("dart-store-settings")?;
    let (app, dep) = (&project.app, project.dep());
    write(
        &dep,
        "lib/base.yaml",
        "include: strict.yaml\nlinter:\n  rules: [a]\n",
    )?;
    write(
        &dep,
        "lib/strict.yaml",
        "analyzer:\n  language: {strict-casts: true}\n",
    )?;
    write(app, "tool/more.yaml", "formatter: {page_width: 100}\n")?;
    write(
        app,
        "tool/analysis_options.yaml",
        "include: ../analysis_options.yaml\n",
    )?;
    write(
        app,
        OPTIONS,
        "include:\n  - package:dep/base.yaml\n  - tool/more.yaml\nplugins:\nanalyzer:\n  plugins: []\n  exclude: ['**/*.g.dart', build/**]\n  errors: {todo: ignore}\n  cannot-ignore: [warning]\n  enable-experiment: [macros]\n  strong-mode: {implicit-casts: false}\n  optional-checks: {chrome-os-manifest-checks: true}\nlinter:\n  rules: {one: true}\nformatter: {page_width: 80, trailing_commas: preserve}\ncode-style: {format: true}\nunknown_tool: {1: x}\n",
    )?;
    project.each_edit_runs(&[
        (app, OPTIONS),
        (app, "tool/more.yaml"),
        (app, "tool/analysis_options.yaml"),
        (&dep, "lib/base.yaml"),
        (&dep, "lib/strict.yaml"),
        (&dep, "lib/dep.dart"),
        (app, "lib/main.dart"),
        (app, "pubspec.yaml"),
        (app, CONFIG),
        (&project.home.join("flutter/bin/cache/dart-sdk"), "version"),
    ])?;
    write(
        app,
        OPTIONS,
        "shared: &shared {linter: {rules: [a]}}\n<<: *shared\n",
    )?;
    project.reused()?;
    for (body, words) in [
        (
            "include: package:lost/all.yaml",
            ["package:lost/all.yaml", OPTIONS],
        ),
        (
            "include: [tool/more.yaml, gone.yaml]",
            ["gone.yaml", OPTIONS],
        ),
        ("linter: [", ["YAML", OPTIONS]),
    ] {
        write(app, OPTIONS, body)?;
        project.refused(&words)?;
    }
    Ok(())
}

#[test]
fn an_analyzer_plugin_does_not_run_is_named_and_leaves_the_store_on() -> Fine {
    let project = Project::new("dart-store-plugin")?;
    let (app, dep) = (&project.app, project.dep());
    let named = |words: &str| -> Fine {
        for hit in [false, true] {
            let (said, passed, stored) = project.check()?;
            let line = format!("not judged by dart-analyze: the analyzer {words}");
            assert!(passed && stored == hit && said.contains(&line), "{said}");
        }
        Ok(())
    };
    for body in [
        "plugins: {lints: ^1.0.0}",
        "plugins: {lints: {path: ../lints}}",
        "analyzer: {plugins: [lints]}",
        "analyzer: {plugins: lints}",
        "defaults: &defaults {plugins: [lints]}\nanalyzer:\n  <<: *defaults",
    ] {
        write(app, OPTIONS, body)?;
        named("plugin lints")?;
    }
    write(app, OPTIONS, "include: package:dep/base.yaml")?;
    write(&dep, "lib/base.yaml", "plugins: {far: ^1.0.0}")?;
    write(app, "tool/analysis_options.yaml", "plugins: {near: any}")?;
    named("plugins far, near")?;
    let starts = fs::read_to_string(project.home.join("starts"))?;
    assert!(
        !starts.is_empty() && starts.lines().all(|line| line.contains(" --no-plugins")),
        "{starts}"
    );
    write(&dep, "lib/base.yaml", "plugins: {}")?;
    fs::remove_file(app.join("tool/analysis_options.yaml"))?;
    let (said, passed, _) = project.check()?;
    assert!(passed && !said.contains("the analyzer plugin"), "{said}");
    Ok(())
}

#[test]
fn the_analyzer_gets_the_whole_app_and_each_level_of_finding() -> Fine {
    let project = Project::new("dart-store-arguments")?;
    write(&project.app, OPTIONS, "plugins: {lints: ^1.0.0}")?;
    project.check()?;
    let starts = fs::read_to_string(project.home.join("starts"))?;
    let (known, cache) = starts.trim().rsplit_once(" --cache=").ok_or("no cache")?;
    assert_eq!(
        known,
        "start --suppress-analytics analyze --format=json --fatal-infos --no-plugins"
    );
    assert!(!cache.contains(' '), "{starts}");
    Ok(())
}

#[test]
fn a_package_with_a_list_of_its_own_inside_the_app_is_reused_until_one_of_its_inputs_changes()
-> Fine {
    let project = Project::new("dart-store-example")?;
    let app = &project.app;
    let example = app.join("example");
    let far = project.home.join("cache/far-1.0.0");
    write(&far, "lib/far.dart", "int far = 1;\n")?;
    write(&far, "lib/far.yaml", "linter: {rules: [a]}\n")?;
    write(&example, "pubspec.yaml", "name: example\n")?;
    write(&example, OPTIONS, "include: package:far/far.yaml\n")?;
    write(
        &example,
        "lib/main.dart",
        "import 'package:far/far.dart';\nimport 'package:app/main.dart';\n",
    )?;
    let list = |far: &Path| -> Result<String, Box<dyn Error>> {
        Ok(serde_json::json!({
            "configVersion": 2,
            "packages": [
                {"name": "example", "rootUri": "../", "packageUri": "lib/"},
                {"name": "app", "rootUri": "../../", "packageUri": "lib/"},
                {"name": "far", "rootUri": uri(far)?, "packageUri": "lib/"},
                {"name": "dep", "rootUri": uri(&project.dep())?, "packageUri": "lib/"}
            ]
        })
        .to_string())
    };
    write(&example, CONFIG, &list(&far)?)?;
    project.each_edit_runs(&[
        (&example, "lib/main.dart"),
        (&example, OPTIONS),
        (&example, CONFIG),
        (&far, "lib/far.dart"),
        (&far, "lib/far.yaml"),
        (app, "lib/main.dart"),
    ])?;

    write(app, "lib/other.dart", "import 'package:far/far.dart';\n")?;
    project.refused(&["lib/other.dart", "package:far/far.dart"])?;
    fs::remove_file(app.join("lib/other.dart"))?;
    write(
        &example,
        "lib/main.dart",
        "import 'package:gone/gone.dart';\n",
    )?;
    project.refused(&["example/lib/main.dart", "package:gone/gone.dart"])?;
    write(&example, "lib/main.dart", "")?;
    project.reused()?;
    write(&example, CONFIG, "{}")?;
    project.refused(&["nested package", "example"])
}

#[test]
fn a_failed_analysis_is_answered_again_until_an_input_changes() -> Fine {
    let project = Project::new("dart-store-failed")?;
    let app = &project.app;
    write(app, "lib/bad.dart", "int bad = 'x';\n")?;
    let mut report = Report::new(&project);
    report.add("lib/bad.dart", "invalid_assignment", "'x'")?;
    let failed = |hit: bool| -> Fine {
        let (said, passed, stored) = project.check()?;
        assert!(!passed && stored == hit, "hit {hit}: {said}");
        assert!(
            said.lines()
                .any(|line| line == "lib/bad.dart:1 invalid_assignment (dart-analyze)"),
            "{said}"
        );
        Ok(())
    };
    failed(false)?;
    failed(true)?;
    write(app, "lib/bad.dart", "int bad = 'x'; \n")?;
    failed(false)?;
    write(app, "lib/lost.dart", "import 'gone.dart';\n")?;
    failed(false)?;
    failed(false)?;
    fs::remove_file(app.join("lib/lost.dart"))?;
    failed(true)?;
    write(&project.home, "answer", CLEAN)?;
    write(app, "lib/bad.dart", "int bad = 1;\n")?;
    project.reused()
}

#[test]
fn settings_that_the_analyzer_never_reads_do_not_switch_the_store_off() -> Fine {
    let project = Project::new("dart-store-unread")?;
    let app = &project.app;
    let lost = "include: package:lost/all.yaml\n";
    let agent = ".agents/skills/dart/analysis_options.yaml";
    write(app, agent, lost)?;
    write(app, ".agents/skills/dart/pubspec.yaml", "name: example\n")?;
    write(
        app,
        ".agents/skills/dart/lib/a.dart",
        "import '../../../../../../gone.dart';\n",
    )?;
    write(app, OPTIONS, "analyzer:\n  exclude:\n    - samples/**\n")?;
    write(app, "samples/one/analysis_options.yaml", lost)?;
    write(
        app,
        "samples/one/lib/a.dart",
        "import 'package:gone/a.dart';\n",
    )?;
    write(&project.root, OPTIONS, lost)?;
    write(&project.root, "other/analysis_options.yaml", lost)?;
    project.each_edit_runs(&[(app, agent), (app, "samples/one/analysis_options.yaml")])?;

    write(
        app,
        OPTIONS,
        "analyzer:\n  exclude:\n    - samples/*/none/**\n",
    )?;
    project.refused(&["samples/one/analysis_options.yaml"])?;
    fs::remove_dir_all(app.join("samples"))?;
    write(app, "tool/analysis_options.yaml", lost)?;
    project.refused(&["tool/analysis_options.yaml"])?;
    fs::remove_file(app.join("tool/analysis_options.yaml"))?;
    project.reused()?;
    fs::remove_file(app.join(OPTIONS))?;
    project.refused(&["ws/analysis_options.yaml"])?;
    fs::remove_file(project.root.join(OPTIONS))?;
    let above = project.root.with_file_name(OPTIONS);
    fs::write(&above, "")?;
    project.refused(&["lies above the repository"])?;
    write(app, OPTIONS, "linter: {rules: [a]}")?;
    project.reused()
}

#[test]
fn a_link_of_the_flutter_tool_is_an_input_by_its_text_and_code_behind_it_is_never_stored() -> Fine {
    let project = Project::new("dart-store-links")?;
    let (app, dep) = (&project.app, project.dep());
    let links = app.join(PLUGIN_LINKS);
    fs::create_dir_all(&links)?;
    let link = links.join("dep");
    symlink(&dep, &link)?;
    project.each_edit_runs(&[(&dep, "lib/dep.dart")])?;

    let stale = project.home.join("cache/dep-0.9.0");
    write(&stale, "lib/dep.dart", "int dep = 0;\n")?;
    let point = |target: &Path| {
        fs::remove_file(&link)?;
        symlink(target, &link)
    };
    point(&stale)?;
    project.reused()?;
    let relative = Path::new("../../../../../../home/cache/dep-0.9.0");
    point(relative)?;
    project.reused()?;
    fs::remove_dir_all(&stale)?;
    project.reused()?;
    write(&stale, "lib/dep.dart", "int dep = 0;\n")?;

    write(
        app,
        "bin/main.dart",
        &format!("import '../{PLUGIN_LINKS}/dep/lib/dep.dart';\n"),
    )?;
    project.refused(&["bin/main.dart", "outside analyzer inputs"])?;
    point(&dep)?;
    project.each_edit_runs(&[(&dep, "lib/dep.dart")])?;

    let open = app.join("windows/dep");
    symlink(&dep, &open)?;
    project.refused(&["windows/dep", "outside the project"])?;
    fs::remove_file(&open)?;
    write(&stale, "package_config.json", "{}")?;
    symlink(&stale, app.join("lib/.dart_tool"))?;
    project.refused(&["lib/.dart_tool", "outside the project"])
}

#[test]
fn the_package_list_of_a_workspace_counts_for_its_member() -> Fine {
    let project = Project::new("dart-store-workspace")?;
    let (app, root) = (&project.app, &project.root);
    fs::remove_dir_all(app.join(".dart_tool"))?;
    let started = project.starts()?;
    let out = project.start()?;
    let said = say(&out)?;
    let step = "dart-analyze: the result cannot be trusted: the project root has no resolved packages. Next step: run dart pub get";
    assert!(said.contains(step) && !out.status.success(), "{said}");
    assert_eq!(project.starts()?, started, "{said}");
    project.list(root, "../app")?;
    write(
        app,
        ".dart_tool/pub/workspace_ref.json",
        r#"{"workspaceRoot":"../../.."}"#,
    )?;
    let dep = project.dep();
    project.each_edit_runs(&[
        (root, CONFIG),
        (&dep, "lib/dep.dart"),
        (app, "lib/main.dart"),
    ])?;

    let kept = project.home.join("kept");
    fs::rename(&dep, &kept)?;
    symlink(&kept, &dep)?;
    project.each_edit_runs(&[(&kept, "lib/dep.dart")])?;
    let other = project.home.join("other");
    write(&other, "lib/dep.dart", "int dep = 2;\n")?;
    fs::remove_file(&dep)?;
    symlink(&other, &dep)?;
    project.each_edit_runs(&[(&other, "lib/dep.dart")])?;

    let two = project.home.join("cache/two");
    symlink(&kept, &two)?;
    let list = fs::read_to_string(root.join(CONFIG))?;
    let entry = serde_json::json!({"name": "two", "rootUri": uri(&two)?, "packageUri": "lib/"});
    write(
        root,
        CONFIG,
        &list.replacen("\"packages\":[", &format!("\"packages\":[{entry},"), 1),
    )?;
    project.reused()?;
    for (link, target) in [(&dep, &kept), (&two, &other)] {
        fs::remove_file(link)?;
        symlink(target, link)?;
    }
    project.reused()?;

    fs::remove_dir_all(root.join(".dart_tool"))?;
    let above = root.parent().ok_or("no parent")?;
    project.list(above, "../ws/app")?;
    project.refused(&[CONFIG, "above the repository"])
}

#[test]
fn the_settings_of_the_workspace_root_count_beside_those_of_the_member() -> Fine {
    let project = Project::new("dart-store-root-settings")?;
    let (app, root) = (&project.app, &project.root);
    fs::remove_dir_all(app.join(".dart_tool"))?;
    project.list(root, "../app")?;
    write(app, OPTIONS, "linter: {rules: [a]}\n")?;
    write(root, OPTIONS, "analyzer: {exclude: [other/**]}\n")?;
    project.each_edit_runs(&[(root, OPTIONS), (app, OPTIONS)])?;

    let above = root.parent().ok_or("no parent")?;
    write(above, "outside/o.yaml", "linter: {rules: []}\n")?;
    for (body, word) in [
        ("include: ../outside/o.yaml", "../outside/o.yaml"),
        ("include: package:lost/all.yaml", "package:lost/all.yaml"),
    ] {
        write(root, OPTIONS, body)?;
        project.refused(&[word, "ws/analysis_options.yaml"])?;
    }
    fs::remove_file(root.join(OPTIONS))?;
    project.reused()?;
    write(above, OPTIONS, "analyzer: {exclude: ['**/lib/**']}\n")?;
    project.refused(&[OPTIONS, "above the repository"])
}

#[test]
fn a_link_out_of_the_repository_counts_only_at_the_places_of_the_flutter_tool() -> Fine {
    let project = Project::new("dart-store-link-places")?;
    let (app, dep) = (&project.app, project.dep());
    let place = |at: &str| -> Result<PathBuf, Box<dyn Error>> {
        let link = app.join(at);
        fs::create_dir_all(link.parent().ok_or("no parent")?)?;
        symlink(&dep, &link)?;
        Ok(link)
    };
    for at in [
        "windows/flutter/ephemeral/.plugin_symlinks/dep",
        "linux/flutter/ephemeral/.plugin_symlinks/dep",
        "ios/.symlinks/plugins/dep",
        "macos/Flutter/ephemeral/.symlinks/plugins/dep",
        "ios/Flutter/ephemeral/Packages/.packages/dep-1.0.0",
        "macos/Flutter/ephemeral/Packages/.packages/dep-1.0.0",
    ] {
        place(at)?;
    }
    project.reused()?;
    for at in [
        ".links/dep",
        ".dart_tool/build",
        ".symlinks/plugins/dep",
        ".plugin_symlinks/dep",
        "tool/ios/.symlinks/plugins/dep",
        "ios/.symlinks/dep",
        "ios/.symlinks/plugins/a/dep",
        "ios/Flutter/.symlinks/plugins/dep",
        "macos/Flutter/ephemeral/Packages/dep",
        "macos/Packages/.packages/dep",
    ] {
        let link = place(at)?;
        project
            .refused(&[at, "outside the project"])
            .map_err(|e| format!("{at}: {e}"))?;
        fs::remove_file(link)?;
    }
    project.reused()
}

#[test]
fn an_app_in_a_dot_folder_has_no_exception_for_links() -> Fine {
    let mut project = Project::new("dart-store-dot-app")?;
    let hidden = project.root.join(".tools/app");
    fs::create_dir_all(project.root.join(".tools"))?;
    fs::rename(&project.app, &hidden)?;
    project.app = hidden;
    project.reused()?;
    let links = project.app.join(PLUGIN_LINKS);
    fs::create_dir_all(&links)?;
    symlink(project.dep(), links.join("dep"))?;
    project.refused(&[PLUGIN_LINKS, "outside the project"])?;
    fs::remove_file(links.join("dep"))?;
    let list = fs::read_to_string(project.app.join(CONFIG))?;
    write(
        &project.app,
        CONFIG,
        &list.replacen(
            r#""packages":["#,
            r#""packages":[{"name":"part","rootUri":"../../../part","packageUri":"lib/"},"#,
            1,
        ),
    )?;
    let links = project.root.join("part").join(PLUGIN_LINKS);
    fs::create_dir_all(&links)?;
    project.reused()?;
    symlink(project.dep(), links.join("dep"))?;
    project.refused(&["part/windows", "outside the project"])?;
    fs::remove_file(links.join("dep"))?;
    write(&project.home, "o.yaml", "linter: {rules: []}\n")?;
    symlink(
        project.home.join("o.yaml"),
        project.root.join(".tools").join(OPTIONS),
    )?;
    project.refused(&[".tools/analysis_options.yaml", "outside the project"])
}

#[test]
fn files_behind_a_visible_link_are_judged_at_the_place_of_the_link() -> Fine {
    let project = Project::new("dart-store-behind")?;
    let (app, root) = (&project.app, &project.root);
    let outside = root.with_file_name("outside");
    write(&outside, "o.dart", "int o = 1;\n")?;
    write(&outside, "o.yaml", "linter: {rules: []}\n")?;
    write(root, "shared/deep/s.dart", "int s = 1;\n")?;
    write(root, "shared/.x/bad.dart", "import '/gone/o.dart';\n")?;
    fs::create_dir_all(app.join("tool"))?;
    symlink("../../shared", app.join("tool/shared"))?;
    project.each_edit_runs(&[(root, "shared/deep/s.dart")])?;

    let out = url::Url::from_file_path(outside.join("o.dart")).map_err(|()| "no URI")?;
    for uri in [out.as_str(), "../../../../../outside/o.dart"] {
        write(root, "shared/deep/s.dart", &format!("import '{uri}';\n"))?;
        project.refused(&[
            "app/tool/shared/deep/s.dart",
            uri,
            "outside analyzer inputs",
        ])?;
    }
    write(root, "shared/deep/s.dart", "int s = 1;\n")?;
    write(
        root,
        "shared/analysis_options.yaml",
        "include: ../../../../outside/o.yaml\n",
    )?;
    project.refused(&["app/tool/shared/analysis_options.yaml", "outside/o.yaml"])?;
    fs::remove_file(root.join("shared/analysis_options.yaml"))?;
    write(root, "shared/deep/s.dart", "int s = 2;\n")?;
    project.reused()?;
    symlink("deep", root.join("shared/again"))?;
    project.refused(&["app/tool/shared/again", "behind a link"])?;
    write(
        app,
        OPTIONS,
        "analyzer:\n  exclude:\n    - tool/shared/**\n",
    )?;
    project.reused()
}

#[test]
fn a_built_file_that_dart_reads_in_place_of_a_source_is_judged_as_that_source() -> Fine {
    let project = Project::new("dart-store-built")?;
    let app = &project.app;
    let built = ".dart_tool/build/generated/app/lib/g.g.dart";
    write(app, "lib/g.dart", "part 'g.g.dart';\n")?;
    write(app, "lib/g.g.dart", "part of 'g.dart';\n")?;
    write(app, built, "part of 'g.dart';\n")?;
    project.each_edit_runs(&[(app, built)])?;
    let outside = project.root.with_file_name("outside");
    write(&outside, "o.dart", "int o = 1;\n")?;
    let uri = "../../../outside/o.dart";
    write(app, built, &format!("import '{uri}';\n"))?;
    project.refused(&["app/lib/g.g.dart", uri, "outside analyzer inputs"])?;
    fs::remove_dir_all(app.join(".dart_tool/build"))?;
    write(app, "out/generated/app/lib/g.g.dart", "part of 'g.dart';\n")?;
    symlink("../out", app.join(".dart_tool/build"))?;
    project.refused(&[".dart_tool/build", "link"])
}

#[test]
fn an_import_in_a_doc_comment_is_an_input_like_any_other() -> Fine {
    let project = Project::new("dart-store-doc-import")?;
    let app = &project.app;
    write(app, "lib/other.dart", "class Other {}\n")?;
    let source = |line: &str| {
        write(
            app,
            "lib/a.dart",
            &format!("/// {line}\nlibrary;\n\n/// See [Other].\nint a = 1;\n"),
        )
    };
    source("@docImport 'other.dart' show Other;")?;
    project.each_edit_runs(&[(app, "lib/other.dart")])?;
    write(
        &project.root.with_file_name("outside"),
        "o.dart",
        "class Other {}\n",
    )?;
    source("@docImport '../../../outside/o.dart';")?;
    project.refused(&[
        "lib/a.dart",
        "../../../outside/o.dart",
        "outside analyzer inputs",
    ])?;
    source("@docImport '../../../outside/o.dart'")?;
    project.refused(&["cannot read Dart directives", "lib/a.dart"])
}

#[test]
fn an_address_of_two_literals_side_by_side_is_followed() -> Fine {
    let project = Project::new("dart-store-two-literals")?;
    let (app, dep) = (&project.app, project.dep());
    write(app, "lib/other.dart", "class Other {}\n")?;
    write(app, "lib/a.dart", "import 'oth' 'er.dart';\nint a = 1;\n")?;
    write(&dep, "lib/more.dart", "class More {}\n")?;
    write(
        &dep,
        "lib/dep.dart",
        "import 'package:dep'\n    '/more.dart' as more show More;\nint dep = 1;\n",
    )?;
    write(
        app,
        "lib/b.dart",
        "import 'package:dep/dep.dart';\nint b = 1;\n",
    )?;
    project.each_edit_runs(&[(app, "lib/other.dart"), (&dep, "lib/more.dart")])?;
    write(
        &dep,
        "lib/dep.dart",
        "import '../../../' 'outside/o.dart';\nint dep = 1;\n",
    )?;
    project.refused(&["lib/dep.dart"])
}

#[test]
fn a_pubspec_that_leads_out_of_the_known_folders_switches_the_store_off() -> Fine {
    let project = Project::new("dart-store-pubspec")?;
    let (app, root) = (&project.app, &project.root);
    let outside = root.with_file_name("outside");
    write(&outside, "foo/pubspec.yaml", "name: foo\n")?;
    write(&outside, "i.png", "x")?;
    write(app, "assets/i.png", "x")?;
    let good = "name: app\ndescription: Shows ../ and more.\nhomepage: https://example.invalid/a\nenvironment: {sdk: ^3.9.0}\ndependencies:\n  dep: {path: ../../home/cache/dep-1.0.0}\nflutter:\n  assets: [assets/, assets/gone.png]\n";
    write(app, "pubspec.yaml", good)?;
    project.reused()?;
    let gone = "../../outside/gone";
    for (part, uri) in [
        (
            "dependencies: {foo: {path: ../../outside/foo}}",
            "../../outside/foo",
        ),
        ("dependencies: {foo: {path: ../../outside/gone}}", gone),
        (
            "flutter: {assets: [../../outside/i.png]}",
            "../../outside/i.png",
        ),
        (
            "flutter: {assets: [{path: ../../outside/i.png}]}",
            "../../outside/i.png",
        ),
        (
            "screenshots: [{description: d, path: ../../outside/i.png}]",
            "../../outside/i.png",
        ),
    ] {
        write(app, "pubspec.yaml", &format!("name: app\n{part}\n"))?;
        project.refused(&["app/pubspec.yaml", uri])?;
    }
    write(root, "shared/a.txt", "x")?;
    fs::create_dir_all(app.join("a/b"))?;
    symlink("../../../shared", app.join("a/b/into"))?;
    for uri in ["gone/../../../outside/foo", "a/b/into/../../outside/i.png"] {
        write(
            app,
            "pubspec.yaml",
            &format!("name: app\nflutter: {{assets: [{uri}]}}\n"),
        )?;
        project.refused(&["app/pubspec.yaml", uri])?;
    }
    write(app, "pubspec.yaml", "name: [")?;
    let out = project.start()?;
    let said = say(&out)?;
    let words = "pubspec.yaml cannot be read: ";
    assert!(!out.status.success() && said.contains(words), "{said}");
    write(app, "pubspec.yaml", good)?;
    write(
        app,
        "tool/pubspec.yaml",
        "name: t\ndependencies: {foo: {path: ../../../outside/foo}}\n",
    )?;
    project.refused(&["app/tool/pubspec.yaml", "../../../outside/foo"])?;
    write(app, OPTIONS, "analyzer: {exclude: [tool/**]}\n")?;
    project.reused()
}

#[test]
fn a_listed_package_inside_the_app_uses_the_list_of_the_app() -> Fine {
    let project = Project::new("dart-store-member")?;
    let app = &project.app;
    write(app, "packages/part/pubspec.yaml", "name: part\n")?;
    write(
        app,
        "packages/part/lib/part.dart",
        "import 'package:dep/dep.dart';\n",
    )?;
    project.refused(&["nested package"])?;
    let list = fs::read_to_string(app.join(CONFIG))?;
    write(
        app,
        CONFIG,
        &list.replacen(
            r#""packages":["#,
            r#""packages":[{"name":"part","rootUri":"../packages/part","packageUri":"lib/"},"#,
            1,
        ),
    )?;
    project.each_edit_runs(&[(app, "packages/part/lib/part.dart")])?;
    write(app, &format!("packages/part/{CONFIG}"), &list)?;
    project.each_edit_runs(&[(app, &format!("packages/part/{CONFIG}"))])
}

#[test]
fn an_older_dart_starts_without_the_option_and_its_plugins_leave_the_store_off() -> Fine {
    let project = Project::new("dart-store-older")?;
    let sdk = project.home.join("flutter/bin/cache/dart-sdk");
    write(&sdk, "version", "3.11.4")?;
    let (_, passed, _) = project.check()?;
    let starts = fs::read_to_string(project.home.join("starts"))?;
    assert!(
        passed && starts.contains("--fatal-infos") && !starts.contains("--no-plugins"),
        "{starts}"
    );
    assert!(project.check()?.2, "with no plugin the store answers");
    write(&project.app, OPTIONS, "plugins: {lints: ^1.0.0}")?;
    project.refused(&["the analyzer plugin lints runs"])?;
    let (said, _, _) = project.check()?;
    assert!(!said.contains("not judged by dart-analyze"), "{said}");
    write(&sdk, "version", "3.12.0")?;
    project.check()?;
    assert!(project.check()?.2, "the newer Dart leaves the plugin out");
    Ok(())
}

/// The stand-in says what its cache holds, and leaves a word there.
const KEEPS: &str = r#"echo start >> "$HOME/starts"
for arg in "$@"; do case "$arg" in --cache=*) cache=${arg#--cache=} ;; esac; done
echo "$(cat "$cache/word" 2>/dev/null) $cache" >> "$HOME/caches"
if [ "$(cat "$cache/word" 2>/dev/null)" = broken ]; then echo 'Unhandled exception' >&2; exit 255; fi
echo known > "$cache/word"
cat "$HOME/answer"
"#;

#[test]
fn the_analyzer_keeps_what_it_worked_out_for_one_sdk_and_a_broken_folder_is_replaced() -> Fine {
    let project = Project::new("dart-store-kept")?;
    let sdk = project.home.join("flutter/bin/cache/dart-sdk");
    dart_sdk::dart(&sdk.join("bin/dart"), KEEPS)?;
    let run = |text: &str| -> Result<Vec<String>, Box<dyn Error>> {
        let place = project.home.join("caches");
        let before = fs::read_to_string(&place).unwrap_or_default();
        write(&project.app, "lib/other.dart", text)?;
        let out = project.start()?;
        assert!(!say(&out)?.contains("report is empty"), "{}", say(&out)?);
        let all = fs::read_to_string(&place)?;
        let new = all.strip_prefix(&before).ok_or("another text")?;
        Ok(new.lines().map(str::to_owned).collect())
    };
    let first = run("int a = 1;\n")?;
    let folder = PathBuf::from(first[0].trim());
    assert!(first[0].starts_with(' ') && first.len() == 1, "{first:?}");
    assert_eq!(run("int a = 2;\n")?, [format!("known {}", shown(&folder))]);

    write(&folder, "word", "broken")?;
    let again = run("int a = 3;\n")?;
    assert_eq!(again.len(), 2, "{again:?}");
    assert!(again[0].starts_with("broken ") && again[1].starts_with(' '));
    assert!(!folder.exists());
    assert_eq!(run("int a = 4;\n")?, [format!(" {}", shown(&folder))]);

    write(&sdk, "version", "3.14.3")?;
    let other = run("int a = 5;\n")?;
    assert!(other[0].starts_with(' ') && !other[0].contains(&shown(&folder)));
    assert!(folder.exists());

    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 24 * 3600);
    fs::File::options()
        .write(true)
        .open(folder.join("used"))?
        .set_modified(long_ago)?;
    write(&sdk, "version", "3.14.4")?;
    run("int a = 6;\n")?;
    assert!(!folder.exists());
    Ok(())
}

#[test]
fn a_session_start_lets_the_analyzer_work_beside_it_once_for_each_set_of_packages() -> Fine {
    let project = Project::new("dart-store-session")?;
    let sdk = project.home.join("flutter/bin/cache/dart-sdk");
    dart_sdk::dart(&sdk.join("bin/dart"), KEEPS)?;
    write(
        &project.root,
        "AGENTS.md",
        &hard_eng::install::marked_block(),
    )?;
    let session = || -> Fine {
        let input = serde_json::json!({
            "session_id": "one", "transcript_path": "/t.jsonl", "cwd": shown(&project.root),
            "hook_event_name": "SessionStart", "source": "startup",
        });
        let mut hook = project.command()?;
        hook.arg("hook").stdin(std::process::Stdio::piped());
        let mut hook = hook.stdout(std::process::Stdio::piped()).spawn()?;
        let mut pipe = hook.stdin.take().ok_or("no input")?;
        std::io::Write::write_all(&mut pipe, input.to_string().as_bytes())?;
        drop(pipe);
        assert!(hook.wait()?.success());
        Ok(())
    };
    let caches = || fs::read_to_string(project.home.join("caches")).unwrap_or_default();
    let knows = || {
        let all = caches();
        let folder = all.lines().last().unwrap_or_default().trim();
        let mut inside = fs::read_dir(folder).into_iter().flatten().flatten();
        inside.any(|entry| entry.file_name().as_encoded_bytes().starts_with(b"knows-"))
    };
    let pause = || std::thread::sleep(std::time::Duration::from_millis(50));
    session()?;
    for _ in 0..400 {
        if knows() {
            break;
        }
        pause();
    }
    assert_eq!(caches().lines().count(), 1, "{}", caches());
    session()?;
    (0..20).for_each(|_| pause());
    assert_eq!(caches().lines().count(), 1, "{}", caches());
    let said = say(&project.start()?)?;
    assert!(
        caches()
            .lines()
            .nth(1)
            .is_some_and(|line| line.starts_with("known ")),
        "{} {said}",
        caches()
    );
    Ok(())
}

#[test]
fn a_usage_error_of_dart_is_told() -> Fine {
    let project = Project::new("dart-store-usage")?;
    let dart = project.home.join("flutter/bin/cache/dart-sdk/bin/dart");
    let script = "echo start >> \"$HOME/starts\"\necho 'no such option' >&2\nexit 64\n";
    dart_sdk::dart(&dart, script)?;
    let (said, passed, _) = project.check()?;
    assert!(
        !passed && said.contains("the report is empty: no such option"),
        "{said}"
    );
    Ok(())
}

/// The report that the stand-in for Dart gives.
struct Report<'a> {
    project: &'a Project,
    found: Vec<serde_json::Value>,
}

impl<'a> Report<'a> {
    fn new(project: &'a Project) -> Self {
        Self {
            project,
            found: Vec::new(),
        }
    }

    /// One more finding, at the first place of `word` in the file.
    fn add(&mut self, file: &str, code: &str, word: &str) -> Fine {
        let path = self.project.app.join(file);
        let text = fs::read_to_string(&path)?;
        let (before, _) = text.split_once(word).ok_or("no word")?;
        let start = before.encode_utf16().count();
        self.found.push(serde_json::json!({
            "code": code,
            "location": {
                "file": shown(&path),
                "range": {
                    "start": {"offset": start, "line": before.matches('\n').count() + 1},
                    "end": {"offset": start + word.encode_utf16().count()}
                }
            }
        }));
        write(
            &self.project.home,
            "answer",
            &serde_json::json!({"version": 1, "diagnostics": self.found}).to_string(),
        )
    }
}

#[test]
fn missing_generated_files_give_one_line_and_the_command() -> Fine {
    let project = Project::new("dart-store-generated")?;
    let app = &project.app;
    write(
        app,
        "pubspec.yaml",
        "name: app\ndev_dependencies:\n  build_runner: any\n",
    )?;
    write(app, ".gitignore", "*.g.dart\n*.freezed.dart\n")?;
    let mut report = Report::new(&project);
    write(
        app,
        "lib/a.dart",
        "/* é😀 */ part 'a.g.dart'; part 'a.freezed.dart';\n",
    )?;
    write(
        app,
        "lib/b.dart",
        "import 'package:app/a.freezed.dart'; part 'b.gr.dart';\n",
    )?;
    report.add("lib/a.dart", "uri_has_not_been_generated", "'a.g.dart'")?;
    report.add("lib/a.dart", "uri_does_not_exist", "'a.freezed.dart'")?;
    report.add(
        "lib/b.dart",
        "uri_does_not_exist",
        "'package:app/a.freezed.dart'",
    )?;
    report.add("lib/b.dart", "undefined_class", "import")?;
    let line = "2 generated files that Git ignores are missing, the first is app/lib/a.freezed.dart, named by app/lib/a.dart:1. Run `dart run build_runner build` in app. Then check again, or remove the reference. 4 findings that follow from this are not listed";
    let (said, passed, _) = project.check()?;
    assert!(!passed && said.contains(line), "{said}");
    assert!(
        !said.contains("undefined_class") && !said.contains("uri_"),
        "{said}"
    );

    report.add("lib/b.dart", "uri_does_not_exist", "'b.gr.dart'")?;
    let (said, passed, _) = project.check()?;
    assert!(
        !passed && said.contains(line) && said.contains("lib/b.dart:1 uri_does_not_exist"),
        "{said}"
    );
    assert!(!said.contains("undefined_class"), "{said}");

    write(app, "pubspec.yaml", "name: app\n")?;
    let (said, _, _) = project.check()?;
    assert!(
        said.contains("No build_runner in app/pubspec.yaml") && !said.contains("dart run"),
        "{said}"
    );

    fs::remove_file(app.join(".gitignore"))?;
    let (said, passed, _) = project.check()?;
    assert!(
        !passed && said.contains("undefined_class") && !said.contains("that Git ignores"),
        "{said}"
    );
    write(app, ".gitignore", "*.g.dart\n*.freezed.dart\n")?;
    write(app, "lib/a.g.dart", "part of 'a.dart';\n")?;
    write(app, "lib/a.freezed.dart", "part of 'a.dart';\n")?;
    let (said, passed, _) = project.check()?;
    assert!(
        !passed && said.contains("undefined_class") && !said.contains("that Git ignores"),
        "{said}"
    );
    Ok(())
}

#[test]
fn only_undefined_names_that_can_come_from_a_missing_generated_file_are_left_out() -> Fine {
    let project = Project::new("dart-store-follows")?;
    let app = &project.app;
    write(app, ".gitignore", "*.g.dart\nbuild/\n")?;
    write(app, "lib/a.dart", "part 'a.g.dart';\nint a = _made();\n")?;
    write(app, "lib/b.dart", "export 'a.dart';\n")?;
    write(
        app,
        "lib/c.dart",
        "import 'package:app/b.dart';\nint c = made;\nint bad = 'x';\n",
    )?;
    write(
        app,
        "lib/d.dart",
        "import 'nohere.dart';\nimport 'package:gone/x.g.dart';\nimport '../build/vendor.lib.dart';\nint d = typo;\n",
    )?;
    write(app, OPTIONS, "include: package:lost/all.yaml\n")?;
    let mut report = Report::new(&project);
    report.add("lib/a.dart", "uri_has_not_been_generated", "'a.g.dart'")?;
    let one = "1 finding that follows from this is not listed";
    let (said, _, _) = project.check()?;
    assert!(said.contains(one), "{said}");
    report.add("lib/a.dart", "undefined_function", "_made")?;
    report.add("lib/c.dart", "undefined_identifier", "made")?;
    let kept = [
        ("lib/c.dart", "invalid_assignment", "'x'", 3),
        ("lib/a.dart", "expected_token", ";", 1),
        ("lib/d.dart", "uri_does_not_exist", "'nohere.dart'", 1),
        (
            "lib/d.dart",
            "uri_does_not_exist",
            "'package:gone/x.g.dart'",
            2,
        ),
        (
            "lib/d.dart",
            "uri_does_not_exist",
            "'../build/vendor.lib.dart'",
            3,
        ),
        ("lib/d.dart", "undefined_identifier", "typo", 4),
        (OPTIONS, "include_file_not_found", "package:lost", 1),
        (OPTIONS, "undefined_lint", "all", 1),
    ];
    for (file, code, word, _) in kept {
        report.add(file, code, word)?;
    }
    let (said, passed, _) = project.check()?;
    assert!(!passed, "{said}");
    for (file, code, _, line) in kept {
        let place = format!("{file}:{line} {code} (dart-analyze)");
        assert!(said.contains(&place), "{place}: {said}");
    }
    for words in [
        "1 generated file that Git ignores is missing, the first is app/lib/a.g.dart, named by app/lib/a.dart:1.",
        "3 findings that follow from this are not listed",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
    assert!(
        !said.contains("undefined_function") && !said.contains("c.dart:2 "),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_missing_file_that_git_ignores_is_named_with_the_step_that_writes_it() -> Fine {
    let project = Project::new("dart-store-ignored")?;
    let app = &project.app;
    write(
        app,
        ".gitignore",
        "lib/firebase_options.dart\nlib/env.dart\n",
    )?;
    write(
        app,
        "lib/a.dart",
        "import 'firebase_options.dart';\nimport 'env.dart';\nimport 'gone.dart';\nvar a = Options.now;\n",
    )?;
    let mut report = Report::new(&project);
    report.add(
        "lib/a.dart",
        "uri_does_not_exist",
        "'firebase_options.dart'",
    )?;
    report.add("lib/a.dart", "undefined_identifier", "Options")?;
    let firebase = "app/lib/firebase_options.dart is missing and Git ignores it, named by app/lib/a.dart:1. Keep the file in Git, because it holds no secret, or run `flutterfire configure` in app or the step of the project that writes this file. Then check again.";
    let listed = "lib/a.dart:4 undefined_identifier";
    let (said, passed, _) = project.check()?;
    assert!(
        !passed && said.contains(firebase) && said.contains(listed),
        "{said}"
    );
    report.add("lib/a.dart", "uri_does_not_exist", "'env.dart'")?;
    report.add("lib/a.dart", "uri_does_not_exist", "'gone.dart'")?;
    let (said, _, _) = project.check()?;
    let env = "app/lib/env.dart is missing and Git ignores it, named by app/lib/a.dart:2. Run the step of the project that writes this file. Then check again.";
    for words in [firebase, env, listed, "lib/a.dart:3 uri_does_not_exist"] {
        assert!(said.contains(words), "{words}: {said}");
    }
    assert!(!said.contains("gone.dart is missing"), "{said}");
    write(app, "lib/env.dart", "")?;
    let (said, _, _) = project.check()?;
    assert!(said.contains(firebase) && !said.contains(env), "{said}");
    Ok(())
}

#[test]
fn each_package_with_a_missing_generated_file_is_named_with_its_command() -> Fine {
    let project = Project::new("dart-store-generators")?;
    let (app, root) = (&project.app, &project.root);
    let runner = "dev_dependencies: {build_runner: any}\n";
    write(root, ".gitignore", "*.g.dart\n")?;
    write(app, "pubspec.yaml", &format!("name: app\n{runner}"))?;
    write(root, "two/pubspec.yaml", &format!("name: two\n{runner}"))?;
    write(root, "zz/pubspec.yaml", "name: zz\n")?;
    write(
        app,
        "lib/a.dart",
        "part 'a.g.dart';\nimport '../../two/lib/t.g.dart';\nimport '../../zz/lib/z.g.dart';\n",
    )?;
    let mut report = Report::new(&project);
    for word in [
        "'a.g.dart'",
        "'../../two/lib/t.g.dart'",
        "'../../zz/lib/z.g.dart'",
    ] {
        report.add("lib/a.dart", "uri_has_not_been_generated", word)?;
    }
    let (said, _, _) = project.check()?;
    for words in [
        "3 generated files that Git ignores are missing",
        "Run `dart run build_runner build` in app, two.",
        "No build_runner in zz/pubspec.yaml: run the generator that the project uses.",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
    Ok(())
}
