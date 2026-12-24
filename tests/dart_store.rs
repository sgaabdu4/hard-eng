mod command;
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
        write(
            &sdk,
            "bin/dart",
            "#!/bin/sh\necho start >> \"$HOME/starts\"\ncat \"$HOME/answer\"\n",
        )?;
        write(&home, "flutter/bin/flutter", "#!/bin/sh\nexit 2\n")?;
        for tool in [sdk.join("bin/dart"), home.join("flutter/bin/flutter")] {
            fs::set_permissions(tool, fs::Permissions::from_mode(0o755))?;
        }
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

    fn check(&self) -> Result<(String, bool, bool), Box<dyn Error>> {
        let records = self.root.with_file_name("records");
        if records.exists() {
            fs::remove_dir_all(&records)?;
        }
        let before = self.starts()?;
        let out = command::program()?
            .args(["check", "--base", &self.base, "--records"])
            .arg(&records)
            .current_dir(&self.app)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", shown(&self.home.join("flutter/bin"))),
            )
            .env("HOME", &self.home)
            .env("XDG_DATA_HOME", self.root.with_file_name("xdg"))
            .output()?;
        let said = say(&out)?;
        let tree = fs::read_dir(&records)?.next().ok_or("no records")??;
        let record =
            Record::from_json(&fs::read_to_string(tree.path().join("dart-analyze.json"))?)?;
        assert_eq!(
            out.status.success(),
            record.result == Outcome::Success,
            "{said}"
        );
        let hit = matches!(record.evidence, Evidence::StoreHit { .. });
        assert_eq!(self.starts()? - before, usize::from(!hit), "{said}");
        Ok((said, out.status.success(), hit))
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
        ("plugins: {lints: ^1.0.0}", ["plugin lints", OPTIONS]),
        (
            "plugins: {lints: {path: ../lints}}",
            ["plugin lints", OPTIONS],
        ),
        ("analyzer: {plugins: [lints]}", ["plugin lints", OPTIONS]),
        ("analyzer: {plugins: lints}", ["plugin lints", OPTIONS]),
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
    write(app, OPTIONS, "include: package:dep/base.yaml")?;
    write(&dep, "lib/strict.yaml", "plugins: {lints: ^1.0.0}")?;
    project.refused(&["plugin lints", "lib/strict.yaml"])
}

#[test]
fn settings_that_the_analyzer_never_reads_do_not_switch_the_store_off() -> Fine {
    let project = Project::new("dart-store-unread")?;
    let app = &project.app;
    let lost = "include: package:lost/all.yaml\nplugins: {lints: ^1.0.0}\n";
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
    write(app, "samples/one/pubspec.yaml", "name: one\n")?;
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
    project.refused(&[CONFIG, "dart pub get"])?;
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
    project.refused(&["nested package"])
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
    let mut found = Vec::new();
    let mut finding = |file: &str, code: &str, word: &str| -> Fine {
        let text = fs::read_to_string(app.join(file))?;
        let (before, _) = text.split_once(word).ok_or("no word")?;
        let start = before.encode_utf16().count();
        found.push(serde_json::json!({
            "code": code,
            "location": {
                "file": shown(&app.join(file)),
                "range": {"start": {"offset": start, "line": 1}, "end": {"offset": start + word.encode_utf16().count()}}
            }
        }));
        write(
            &project.home,
            "answer",
            &serde_json::json!({"version": 1, "diagnostics": found}).to_string(),
        )
    };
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
    finding("lib/a.dart", "uri_has_not_been_generated", "'a.g.dart'")?;
    finding("lib/a.dart", "uri_does_not_exist", "'a.freezed.dart'")?;
    finding(
        "lib/b.dart",
        "uri_does_not_exist",
        "'package:app/a.freezed.dart'",
    )?;
    finding("lib/b.dart", "undefined_class", "import")?;
    let line = "2 generated files that Git ignores are missing, the first is app/lib/a.freezed.dart. Run `dart run build_runner build` in app, then check again.";
    let (said, passed, _) = project.check()?;
    assert!(!passed && said.contains(line), "{said}");
    assert!(
        !said.contains("undefined_class") && !said.contains("uri_"),
        "{said}"
    );
    assert!(said.contains("4 findings"), "{said}");

    finding("lib/b.dart", "uri_does_not_exist", "'b.gr.dart'")?;
    let (said, passed, _) = project.check()?;
    assert!(
        !passed && said.contains(line) && said.contains("lib/b.dart:1 uri_does_not_exist"),
        "{said}"
    );
    assert!(!said.contains("undefined_class"), "{said}");

    write(app, "pubspec.yaml", "name: app\n")?;
    let (said, _, _) = project.check()?;
    assert!(
        said.contains("app/pubspec.yaml names no build_runner") && !said.contains("dart run"),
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
