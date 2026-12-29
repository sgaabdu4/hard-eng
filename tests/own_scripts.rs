mod command;
mod scratch;

use hard_eng::work::tool_command;
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;

struct Repo {
    root: PathBuf,
    base: String,
}

fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let named = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
    let mut command = tool_command(Path::new("git"), root);
    let out = command.args(named).args(args).output()?;
    if !out.status.success() {
        return Err(String::from_utf8(out.stderr)?.into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn scripts_of(package: &str, scripts: &[(&str, &str, &str)]) -> Map<String, Value> {
    let up = if package == "." { ".." } else { "../../.." };
    let own = scripts.iter().filter(|(of, ..)| *of == package);
    own.map(|(_, script, ends)| {
        let line = format!("echo {package} {script} >>{up}/log && exit {ends}");
        ((*script).to_owned(), line.into())
    })
    .collect()
}

/// `consumer` needs `app-one`, which needs `shared`. Each script writes its name into a file beside the project.
fn project(name: &str, scripts: &[(&str, &str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let root = scratch::scratch(name)?.join("project");
    let needs = [
        ("shared", None),
        ("app-one", Some("shared")),
        ("app-two", None),
        ("consumer", Some("app-one")),
        ("journeys", None),
    ];
    let top = scripts_of(".", scripts);
    let top = json!({"name": "top", "private": true, "workspaces": ["packages/*"], "scripts": top});
    fs::create_dir_all(&root)?;
    fs::write(root.join("package.json"), top.to_string())?;
    for (package, needed) in needs {
        let own = scripts_of(package, scripts);
        let needed = needed.map(|name| (format!("@t/{name}"), Value::from("workspace:*")));
        let needed: Map<String, Value> = needed.into_iter().collect();
        let mut text =
            json!({"name": format!("@t/{package}"), "scripts": own, "dependencies": needed});
        if package == "journeys" {
            text["devDependencies"] = json!({"playwright": "1.0.0"});
        }
        let folder = root.join("packages").join(package);
        fs::create_dir_all(&folder)?;
        fs::write(folder.join("package.json"), text.to_string())?;
        fs::write(folder.join("index.ts"), "export const one = 1;\n")?;
    }
    git(&root, &["init", "-q"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-qm", "base"])?;
    let base = git(&root, &["rev-parse", "HEAD"])?;
    let changed = root.join("packages/app-one/index.ts");
    fs::write(changed, "export const one = 2;\n")?;
    Ok(Repo { root, base })
}

fn scripts(repo: &Repo) -> Result<(Option<i32>, String, String), Box<dyn Error>> {
    started(repo, false)
}

fn started(repo: &Repo, is_hosted: bool) -> Result<(Option<i32>, String, String), Box<dyn Error>> {
    let mut program = command::program()?;
    program
        .args(["scripts", "--base", &repo.base])
        .current_dir(&repo.root);
    if is_hosted {
        program.env("CI", "true");
    } else {
        program.env_remove("CI");
    }
    let out = program.output()?;
    let told = String::from_utf8([out.stdout, out.stderr].concat())?;
    let started = fs::read_to_string(repo.root.with_file_name("log")).unwrap_or_default();
    Ok((out.status.code(), told, started))
}

#[test]
fn a_build_and_the_browser_tests_of_the_packages_that_a_change_reaches_start_in_order() -> Tested {
    let repo = project(
        "own-scripts-order",
        &[
            ("shared", "build", "0"),
            ("shared", "test:ui", "0"),
            ("app-one", "build", "0"),
            ("app-one", "test:integration", "0"),
            ("app-two", "build", "1"),
            ("consumer", "test:ui", "0"),
            ("consumer", "check:generated", "0"),
            ("consumer", "deploy", "1"),
        ],
    )?;
    let (code, told, started) = scripts(&repo)?;
    assert_eq!(code, Some(0), "{told}");
    let wanted = "consumer check:generated\nshared build\napp-one build\napp-one test:integration\nconsumer test:ui\n";
    assert_eq!(started, wanted, "{told}");
    assert!(
        told.contains("hard-eng scripts: pass (packages/consumer: check:generated; "),
        "{told}"
    );
    Ok(())
}

#[test]
fn a_build_that_does_not_end_well_is_named_and_the_others_still_start() -> Tested {
    let repo = project(
        "own-scripts-broken",
        &[("app-one", "build", "3"), ("consumer", "build", "0")],
    )?;
    let (code, told, started) = scripts(&repo)?;
    assert_eq!(code, Some(1), "{told}");
    assert_eq!(started, "app-one build\nconsumer build\n");
    assert!(
        told.contains("packages/app-one: build did not end well"),
        "{told}"
    );
    assert!(told.contains("scripts --base"), "{told}");
    Ok(())
}

#[test]
fn a_change_that_reaches_no_such_script_says_so() -> Tested {
    let repo = project("own-scripts-none", &[("app-two", "build", "1")])?;
    let (code, told, started) = scripts(&repo)?;
    assert_eq!((code, started.as_str()), (Some(0), ""), "{told}");
    assert!(told.contains("reaches no package with a script"), "{told}");
    Ok(())
}

#[test]
fn a_browser_test_under_another_name_is_named_as_not_run() -> Tested {
    let mut repo = project("own-scripts-unstarted", &[("app-one", "build", "0")])?;
    let file = repo.root.join("packages/journeys/package.json");
    let mut text: Value = serde_json::from_str(&fs::read_to_string(&file)?)?;
    let write = |scripts: Value, text: &mut Value| {
        text["scripts"] = scripts;
        fs::write(&file, text.to_string())
    };
    write(
        json!({
            "e2e": "TZ=UTC playwright test --project=phone",
            "e2e:live": "node --env-file=.env node_modules/@playwright/test/cli.js test",
            "browsers": "playwright install chromium",
            "e2e:env": "dotenv -e .env -- playwright test",
            "e2e:pinned": "bunx playwright@1.50.0 test",
            "e2e:short": "npx --yes @playwright/test -c other.ts test",
            "report": "playwright show-report test",
            "help": "echo playwright test",
        }),
        &mut text,
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "names"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::write(
        repo.root.join("packages/app-one/index.ts"),
        "export const one = 3;\n",
    )?;
    let (code, told, _) = scripts(&repo)?;
    assert_eq!(code, Some(0), "{told}");
    let line = "not run: packages/journeys: browser tests of the script e2e, e2e:env, e2e:live, e2e:pinned, e2e:short. hard-eng scripts starts only check:generated, build, test:integration, test:ui";
    assert!(told.contains(line), "{told}");

    write(
        json!({
            "e2e": "playwright test",
            "ci": "true || bun run e2e",
            "test:ui": "true || bun run ci",
        }),
        &mut text,
    )?;
    let (code, told, _) = scripts(&repo)?;
    assert_eq!(code, Some(0), "{told}");
    assert!(!told.contains("not run"), "{told}");

    write(
        json!({
            "e2e:one": "playwright test one",
            "posttest:ui": "true || playwright test two",
            "test:ui": "true || run-s e2e:*",
        }),
        &mut text,
    )?;
    let (_, told, _) = scripts(&repo)?;
    assert!(!told.contains("not run"), "{told}");

    write(
        json!({
            "e2e": "playwright test",
            "test:ui": "true || concurrently 'bun run e2e' 'bun run dev'",
        }),
        &mut text,
    )?;
    let (_, told, _) = scripts(&repo)?;
    assert!(!told.contains("not run"), "{told}");

    for starts in [
        "echo e2e",
        "true || vitest run e2e",
        "true || bunx vitest run e2e",
    ] {
        write(
            json!({"e2e": "playwright test", "test:ui": starts}),
            &mut text,
        )?;
        let (_, told, _) = scripts(&repo)?;
        assert!(told.contains("browser tests of the script e2e. "), "{told}");
    }
    Ok(())
}

#[test]
fn every_change_reaches_the_top_folder_and_the_journeys() -> Tested {
    let repo = project(
        "own-scripts-top",
        &[
            (".", "build", "7"),
            ("app-one", "build", "0"),
            ("app-two", "build", "0"),
            ("journeys", "build", "0"),
            ("journeys", "test:ui", "0"),
        ],
    )?;
    let (code, told, started) = scripts(&repo)?;
    assert_eq!(code, Some(1), "{told}");
    let wanted = "app-two build\njourneys build\napp-one build\n. build\njourneys test:ui\n";
    assert_eq!(started, wanted, "{told}");
    assert!(
        told.contains("the project root: build did not end well"),
        "{told}"
    );
    Ok(())
}

type Files<'a> = &'a [(&'a str, &'a str)];

#[test]
fn a_change_that_nothing_built_reads_starts_no_build_and_no_journey() -> Tested {
    const PLAYS: &str = "0 && playwright test";
    const ALL: &str = "app-one build\n. build\njourneys test:ui\n";
    let start = |ends: &str, name: &str, held: Files, edits: Files| {
        let scripts_of = [
            (".", "build", "0"),
            ("app-one", "build", "0"),
            ("journeys", "test:ui", ends),
        ];
        let mut repo = project(&format!("own-scripts-reach-{name}"), &scripts_of)?;
        git(&repo.root, &["checkout", "-q", "--", "."])?;
        for (files, is_held) in [(held, true), (edits, false)] {
            for (path, text) in files {
                let file = repo.root.join(path);
                fs::create_dir_all(file.parent().ok_or("no folder")?)?;
                fs::write(file, text)?;
            }
            if is_held && !held.is_empty() {
                git(&repo.root, &["add", "-A"])?;
                git(&repo.root, &["commit", "-qm", "held"])?;
                repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
            }
        }
        scripts(&repo)
    };
    let unit = "import { test } from \"bun:test\";\ntest(\"one\", () => {});\n";
    let free: [(&str, Files, &str); 4] = [
        (
            "readme",
            &[("README.md", "One.\n")],
            "only people and agents",
        ),
        (
            "agents",
            &[
                ("AGENTS.md", "One.\n"),
                ("docs/a/b.md", "One.\n"),
                (".agents/skills/one/SKILL.md", "One.\n"),
            ],
            "only people and agents",
        ),
        (
            "unit",
            &[("packages/app-one/one.test.ts", unit)],
            "only unit tests",
        ),
        (
            "both",
            &[
                ("packages/app-one/one.test.ts", unit),
                ("README.md", "One.\n"),
            ],
            "only unit tests",
        ),
    ];
    for (name, edits, why) in free {
        let (code, told, started) = start(PLAYS, name, &[], edits)?;
        assert_eq!((code, started.as_str()), (Some(0), ""), "{name}: {told}");
        assert!(told.contains(why), "{name}: {told}");
    }
    let docs = [("docs/a.md", "One.\n")];
    let readme = [("README.md", "One.\n")];
    let journey = "import { test } from \"@playwright/test\";\ntest(\"one\", () => {});\n";
    let bound: [(&str, Files, Files); 17] = [
        (
            "named",
            &[(
                "packages/app-one/help.ts",
                "export const at = \"../../README.md\";\n",
            )],
            &readme,
        ),
        ("listed", &[("scripts/all.sh", "git ls-files\n")], &readme),
        ("site", &[("mkdocs.yml", "site_name: one\n")], &readme),
        (
            "packed",
            &[("Dockerfile", "COPY docs/ /app/docs/\n")],
            &[("docs/a.md", "One.\n")],
        ),
        (
            "in-a-package",
            &[],
            &[("packages/app-one/help.md", "One.\n")],
        ),
        (
            "journey",
            &[],
            &[("packages/journeys/one.spec.ts", journey)],
        ),
        (
            "imported",
            &[("packages/app-one/use.ts", "import \"./one.test\";\n")],
            &[("packages/app-one/one.test.ts", unit)],
        ),
        (
            "language",
            &[("scripts/build.sh", "cp docs/guide-$L.md dist\n")],
            &[("docs/guide-en.md", "One.\n")],
        ),
        (
            "version",
            &[("scripts/build.sh", "cp -r docs/v$VERSION dist/docs\n")],
            &[("docs/v2/setup.md", "One.\n")],
        ),
        (
            "top-language",
            &[("scripts/build.ts", "read(`../README.${lang}.md`);\n")],
            &[("README.de.md", "One.\n")],
        ),
        ("setting", &[], &[("tsconfig.json", "{}\n")]),
        (
            "copied",
            &[("scripts/build.sh", "cp -r docs dist/docs\n")],
            &docs,
        ),
        (
            "gatsby",
            &[("gatsby-config.js", "export default {};\n")],
            &docs,
        ),
        (
            "quoted",
            &[("scripts/build.ts", "cpSync(\"docs\", \"dist/docs\");\n")],
            &docs,
        ),
        (
            "below",
            &[("scripts/build.ts", "cpSync(\"./docs/a\", \"dist\");\n")],
            &[("docs/a/b.md", "One.\n")],
        ),
        ("star", &[("scripts/build.sh", "cp *.md dist\n")], &readme),
        (
            "folder",
            &[(
                "packages/app-one/pages.ts",
                "require.context(\"../../docs\", true);\n",
            )],
            &docs,
        ),
    ];
    for (name, held, edits) in bound {
        let (code, told, started) = start(PLAYS, name, held, edits)?;
        assert_eq!(code, Some(0), "{name}: {told}");
        assert_eq!(started, ALL, "{name}: {told}");
    }
    let one = [("packages/app-one/one.test.ts", unit)];
    let (_, told, started) = start("0 && bun test", "own-runner", &[], &one)?;
    assert_eq!(started, ALL, "{told}");
    Ok(())
}

/// What starts after a change of `README.md`, with these files beside two builds and a journey.
fn after_readme(name: &str, held: Files) -> Result<(String, String), Box<dyn Error>> {
    let scripts_of = [
        ("app-one", "build", "0"),
        (".", "build", "0"),
        ("journeys", "test:ui", "0 && playwright test"),
    ];
    let mut repo = project(&format!("own-scripts-whole-{name}"), &scripts_of)?;
    git(&repo.root, &["checkout", "-q", "--", "."])?;
    for (path, text) in held {
        let file = repo.root.join(path);
        // A manifest gets these scripts and keeps the others.
        let text = if path.ends_with("package.json") {
            let mut whole: Value = serde_json::from_str(&fs::read_to_string(&file)?)?;
            let more: Map<String, Value> = serde_json::from_str(text)?;
            let scripts = whole["scripts"].as_object_mut().ok_or("no scripts")?;
            for (script, line) in more {
                let line = line.as_str().ok_or("no line")?;
                let own = scripts.get(&script).and_then(Value::as_str);
                let line = own.map_or_else(|| line.to_owned(), |own| format!("{line}\n{own}"));
                scripts.insert(script, line.into());
            }
            whole.to_string()
        } else {
            (*text).to_owned()
        };
        fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        fs::write(file, text)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "held", "--allow-empty"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::write(repo.root.join("README.md"), "One.\n")?;
    let (code, told, started) = scripts(&repo)?;
    assert_eq!(code, Some(0), "{name}: {told}");
    Ok((told, started))
}

#[test]
fn a_build_that_takes_the_whole_project_runs_after_each_change() -> Tested {
    const TOP: &str = "package.json";
    const ONE: &str = "packages/app-one/package.json";
    let whole: [(&str, Files); 14] = [
        ("copy", &[(TOP, r#"{"build": "true || cp -r . out"}"#)]),
        (
            "grep",
            &[
                (TOP, r#"{"build": "true || sh scripts/pack.sh"}"#),
                (
                    "scripts/pack.sh",
                    "for one in $(git grep -l one); do cp $one out; done\n",
                ),
            ],
        ),
        (
            "before",
            &[(TOP, r#"{"prebuild": "true || tar -czf out.tgz \"$PWD\""}"#)],
        ),
        (
            "named",
            &[(
                TOP,
                r#"{"build": "true || bun run pack", "pack": "true || zip -r out.zip ./*"}"#,
            )],
        ),
        (
            "then",
            &[
                (TOP, r#"{"build": "true || sh scripts/pack.sh"}"#),
                ("scripts/pack.sh", ". ./more.sh\n"),
                ("scripts/more.sh", "bash scripts/pack.sh\nrsync -a ./ out\n"),
            ],
        ),
        (
            "code",
            &[
                (TOP, r#"{"build": "true || bun tools/build.ts"}"#),
                (
                    "tools/build.ts",
                    "import { pack } from \"./pack\";\npack();\n",
                ),
                (
                    "tools/pack.ts",
                    "export const pack = () => glob(\"**/*.md\");\n",
                ),
            ],
        ),
        (
            "walk",
            &[
                (TOP, r#"{"build": "true || bun tools/build.ts"}"#),
                ("tools/build.ts", "readdirSync(process.cwd());\n"),
            ],
        ),
        (
            "listed",
            &[
                (TOP, r#"{"build": "true || python3 tools/build.py"}"#),
                ("tools/build.py", "run([\"git\", \"ls-files\"])\n"),
            ],
        ),
        (
            "found",
            &[(TOP, r#"{"build": "true || find -name '*.md'"}"#)],
        ),
        ("searched", &[(TOP, r#"{"build": "true || grep -rl one"}"#)]),
        ("up", &[(ONE, r#"{"build": "true || cp -r ../.. out"}"#)]),
        (
            "from-the-top",
            &[(ONE, r#"{"build": "true || git grep one -- :/"}"#)],
        ),
        (
            "both",
            &[(
                TOP,
                r#"{"build": "true || concurrently 'cp -r . out' 'true'"}"#,
            )],
        ),
        (
            "moved",
            &[
                (TOP, r#"{"build": "true || (cd tools && sh pack.sh)"}"#),
                ("tools/pack.sh", "cp -r .. out\n"),
            ],
        ),
    ];
    let mut missed = Vec::new();
    for (name, held) in whole {
        let (_, started) = after_readme(name, held)?;
        if started != "app-one build\n. build\njourneys test:ui\n" {
            missed.push(name);
        }
    }
    assert_eq!(missed, Vec::<&str>::new());
    Ok(())
}

#[test]
fn a_whole_read_that_no_build_starts_starts_no_build() -> Tested {
    const TOP: &str = "package.json";
    const ONE: &str = "packages/app-one/package.json";
    let free: [(&str, Files); 6] = [
        (
            "unstarted",
            &[
                (TOP, r#"{"format:check": "prettier --check ."}"#),
                ("scripts/all.sh", "cp -r . out\n"),
            ],
        ),
        (
            "folder",
            &[(TOP, r#"{"build": "true || cp -r public dist"}"#)],
        ),
        (
            "plain",
            &[(
                TOP,
                r#"{"build": "true || cd . && tsc -p . && tsc --project . && find src -name x && grep -r one src && rg one src"}"#,
            )],
        ),
        (
            "sourced",
            &[
                (TOP, r#"{"build": "true || . scripts/env.sh"}"#),
                ("scripts/env.sh", "A=1\n"),
            ],
        ),
        (
            "package",
            &[(
                ONE,
                r#"{"build": "true || (cp -r . out && find && rsync -a ./* out)"}"#,
            )],
        ),
        ("printed", &[(TOP, r#"{"build": "echo cp -r . out"}"#)]),
    ];
    for (name, held) in free {
        let (told, started) = after_readme(name, held)?;
        assert_eq!(started, "", "{name}: {told}");
        assert!(told.contains("only people and agents"), "{name}: {told}");
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_text_that_a_link_leads_to_and_a_check_of_it_still_count() -> Tested {
    let scripts_of = [
        ("app-one", "build", "0"),
        (".", "check:generated", "0"),
        (".", "build", "0"),
    ];
    let mut repo = project("own-scripts-link", &scripts_of)?;
    git(&repo.root, &["checkout", "-q", "--", "."])?;
    fs::create_dir_all(repo.root.join("docs"))?;
    fs::write(repo.root.join("docs/a.md"), "One.\n")?;
    let (code, told, started) = scripts(&repo)?;
    assert_eq!(
        (code, started.as_str()),
        (Some(0), ". check:generated\n"),
        "{told}"
    );
    for (name, place) in [("a.md", "../../docs/a.md"), ("content", "../../docs")] {
        let link = repo.root.join("packages/app-one").join(name);
        std::os::unix::fs::symlink(place, &link)?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-qm", "link"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        fs::write(repo.root.join("docs/a.md"), format!("{name}\n"))?;
        let (code, told, started) = scripts(&repo)?;
        assert_eq!(code, Some(0), "{told}");
        assert!(started.ends_with(". build\n"), "{name}: {told}");
        fs::remove_file(link)?;
        fs::remove_file(repo.root.with_file_name("log"))?;
    }
    Ok(())
}

#[test]
fn a_change_of_a_journey_builds_the_app_that_it_opens_and_does_not_name() -> Tested {
    let journeys = "packages/journeys/package.json";
    let alone = json!({"devDependencies": {"playwright": "1.0.0"}});
    let helped = json!({"devDependencies": {"playwright": "1.0.0", "@t/shared": "workspace:*"}});
    let bare = json!({"devDependencies": {}});
    let tool = json!({"devDependencies": {"@playwright/test": "1.0.0"}});
    let none = json!({});
    let cases = [
        ("alone", &alone, &none),
        ("helped", &helped, &none),
        ("tool-at-the-top", &bare, &tool),
    ];
    for (name, of_journeys, of_top) in cases {
        let mut repo = project(
            &format!("own-scripts-{name}"),
            &[
                ("app-one", "build", "0"),
                ("app-two", "build", "0"),
                ("journeys", "test:ui", "0"),
            ],
        )?;
        git(&repo.root, &["checkout", "-q", "--", "."])?;
        for (path, more) in [(journeys, of_journeys), ("package.json", of_top)] {
            let file = repo.root.join(path);
            let mut text: Map<String, Value> = serde_json::from_str(&fs::read_to_string(&file)?)?;
            text.extend(more.as_object().cloned().unwrap_or_default());
            fs::write(file, Value::from(text).to_string())?;
        }
        git(&repo.root, &["commit", "-qam", "needs", "--allow-empty"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        fs::write(
            repo.root.join("packages/journeys/index.ts"),
            "export const one = 2;\n",
        )?;
        let (code, told, started) = scripts(&repo)?;
        assert_eq!(code, Some(0), "{name}: {told}");
        let builds = started.strip_suffix("journeys test:ui\n");
        let builds = builds.ok_or_else(|| format!("{name}: no journey at the end: {told}"))?;
        assert!(builds.contains("app-one build\n"), "{name}: {told}");
        assert!(builds.contains("app-two build\n"), "{name}: {told}");
    }
    Ok(())
}

#[test]
fn a_hosted_run_gets_the_browsers_before_the_first_journey() -> Tested {
    let repo = project("own-scripts-hosted", &[("journeys", "test:ui", "0")])?;
    let bin = repo.root.join("packages/journeys/node_modules/.bin");
    fs::create_dir_all(&bin)?;
    let tool = bin.join("playwright");
    fs::write(&tool, "#!/bin/sh\necho \"$@\" >>../../../log\n")?;
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o755))?;
    let (code, told, log) = started(&repo, true)?;
    assert_eq!(code, Some(0), "{told}");
    assert_eq!(log, "install --with-deps\njourneys test:ui\n", "{told}");
    Ok(())
}
