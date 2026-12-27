mod locks;
mod scratch;
mod ws;
use hard_eng::jobs;
use hard_eng::record::Evidence;
use std::error::Error;
use std::fs;
use std::path::Path;

type Fine = Result<(), Box<dyn Error>>;
const ALL: &str = "11 passed here, 0 failed, 0 owed";
const APP: &str = "packages/app-one";
const USER: &str = "packages/app-two";
const NAME: &str = "@fixture/shared";
const JSON: &str = "Fix the JSON in the settings file.";
const PATH: &str =
    "Name a path inside the project and outside .git, with / and with .. only at the start.";
const MOVE: &str = "Move the file into the project.";
const LOCAL: &str = r#""paths":{"@data/*":["./src/*"]}"#;
const DATA_TEST: &str = "import { expect, test } from \"bun:test\";\nimport data from \"@data/data.json\";\n\ntest(\"the tag is good\", () => {\n  expect(data.tag).toBe(\"good\");\n});\n";

#[derive(Clone, Copy)]
enum Answer {
    Types(&'static str),
    Tests,
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Test,
    Check,
    Accepts,
}

struct Row {
    name: &'static str,
    file: &'static str,
    answer: Answer,
    fails: Tool,
    keeps_records: bool,
}

fn rows() -> Vec<Row> {
    use Answer::{Tests, Types};
    let row = |name, file, answer, fails| Row {
        name,
        file,
        answer,
        fails,
        keeps_records: false,
    };
    let own = "packages/app-one/tsconfig.json";
    let sub = "packages/app-one/src/sub/tsconfig.json";
    let mut rows = vec![
        row("two-extends-git", own, Types(JSON), Tool::Test),
        row("two-extends-outside", own, Types(JSON), Tool::Test),
        row("two-extends-package", own, Types(JSON), Tool::Accepts),
        row("two-options-strict", own, Types(JSON), Tool::Accepts),
        row(
            "two-options-strict-base",
            "packages/app-one/base.json",
            Types(JSON),
            Tool::Accepts,
        ),
        row("two-options-trace", own, Types(JSON), Tool::Accepts),
        row("two-paths", own, Types(JSON), Tool::Test),
        row("sub-git", sub, Tests, Tool::Test),
        row("sub-outside", sub, Tests, Tool::Test),
        row("sub-absolute", sub, Tests, Tool::Test),
        row("sub-package", sub, Tests, Tool::Accepts),
        row("added-include-git", own, Types(PATH), Tool::Check),
        row("added-include-outside", own, Types(PATH), Tool::Check),
        row("added-paths", own, Types(PATH), Tool::Check),
        row("added-type-roots", own, Types(PATH), Tool::Check),
        row("edited-include", own, Types(PATH), Tool::Check),
        row(
            "edited-import",
            "outside/helper.ts",
            Types(MOVE),
            Tool::Check,
        ),
    ];
    rows.push(row("line-2028", sub, Tests, Tool::Test));
    rows.push(row("line-2029", own, Types(JSON), Tool::Accepts));
    for row in &mut rows {
        row.keeps_records = row.name.starts_with("edited-");
    }
    rows
}

fn put(path: &Path, text: &str) -> Fine {
    fs::create_dir_all(path.parent().ok_or("no parent")?)?;
    Ok(fs::write(path, text)?)
}

fn mapped(folder: &str) -> String {
    format!(r#"{{"compilerOptions":{{"paths":{{"@data/*":["./{folder}/*"]}}}}}}"#)
}

fn write_base(dir: &Path, name: &str) -> Fine {
    put(&dir.join("good/data.json"), r#"{"tag":"good"}"#)?;
    put(&dir.join("bad/data.json"), r#"{"tag":"bad"}"#)?;
    put(&dir.join(name), &mapped("good"))
}

fn prepare(repo: &ws::Repo, name: &str) -> Fine {
    let root = &repo.root;
    let app = root.join(APP);
    let (git, outside) = (root.join(".git"), root.with_file_name("outside"));
    let own = |text: &str| put(&app.join("tsconfig.json"), text);
    let options = |more: &str| {
        own(&format!(
            r#"{{"extends":"../../tsconfig.base.json","compilerOptions":{{{more}}},"include":["src"]}}"#
        ))
    };
    let include = |place: &str| {
        own(&format!(
            r#"{{"extends":"../../tsconfig.base.json","include":["src","{place}"]}}"#
        ))
    };
    if let Some(place) = name.strip_prefix("two-extends-") {
        let first = match place {
            "git" => {
                write_base(&git.join("secret"), "base.json")?;
                "../../.git/secret/base.json"
            }
            "outside" => {
                write_base(&outside, "base.json")?;
                "../../../outside/base.json"
            }
            _ => {
                write_base(&root.join("node_modules/@acme/cfg"), "tsconfig.json")?;
                "@acme/cfg/tsconfig.json"
            }
        };
        put(&app.join("src/data.json"), r#"{"tag":"good"}"#)?;
        if place != "package" {
            put(&app.join("src/data.test.ts"), DATA_TEST)?;
        }
        put(
            &app.join("local.json"),
            &format!(
                r#"{{"extends":"../../tsconfig.base.json","compilerOptions":{{{LOCAL}}},"include":["src"]}}"#
            ),
        )?;
        return own(&format!(
            r#"{{"extends":"{first}","extends":"./local.json","include":["src"]}}"#
        ));
    }
    if let Some(place) = name.strip_prefix("sub-") {
        let base = match place {
            "git" => {
                write_base(&git.join("secret"), "base.json")?;
                "../../../../.git/secret/base.json".to_owned()
            }
            "outside" => {
                write_base(&outside, "base.json")?;
                "../../../../../outside/base.json".to_owned()
            }
            "absolute" => {
                write_base(&outside, "base.json")?;
                hard_eng::git::shown(&outside.join("base.json"))
            }
            _ => {
                write_base(&root.join("node_modules/ext-cfg"), "tsconfig.json")?;
                "ext-cfg/tsconfig.json".to_owned()
            }
        };
        put(&app.join("src/data.json"), r#"{"tag":"good"}"#)?;
        if place != "package" {
            put(&app.join("src/sub/nested.test.ts"), DATA_TEST)?;
        }
        put(
            &app.join("src/sub/tsconfig.json"),
            &format!(r#"{{"extends":"{base}"}}"#),
        )?;
        return options(LOCAL);
    }
    if name == "line-2028" {
        put(&outside.join("data.json"), r#"{"tag":"good"}"#)?;
        put(&app.join("src/data.json"), r#"{"tag":"good"}"#)?;
        put(&app.join("src/sub/nested.test.ts"), DATA_TEST)?;
        put(
            &app.join("src/sub/tsconfig.json"),
            "{ // note\u{2028}\"compilerOptions\":{\"paths\":{\"@data/*\":[\"../../../../../outside/*\"]}}\n}",
        )?;
        return options(LOCAL);
    }
    let loose = "export function sneaky(x) {\n  return x;\n}\n";
    let two = |up: &str, first: &str| {
        format!(
            r#"{{"extends":"{up}","compilerOptions":{{{first}}},"compilerOptions":{{"strict":true}},"include":["src"]}}"#
        )
    };
    let shared = "../../tsconfig.base.json";
    match name {
        "two-options-strict" => {
            put(&app.join("src/sneaky.ts"), loose)?;
            own(&two(shared, r#""strict":false,"noImplicitAny":false"#))
        }
        "two-options-strict-base" => {
            put(&app.join("src/sneaky.ts"), loose)?;
            put(
                &app.join("base.json"),
                &two(shared, r#""strict":false,"noImplicitAny":false"#),
            )?;
            own(r#"{"extends":"./base.json"}"#)
        }
        "line-2029" => {
            put(&app.join("src/sneaky.ts"), loose)?;
            options("\"strict\":true, // note\u{2029}\"noImplicitAny\":false,\n")
        }
        "two-options-trace" => own(&two(shared, r#""generateTrace":"./trace-out""#)),
        "two-paths" => {
            put(&git.join("secret/data.json"), r#"{"tag":"good"}"#)?;
            put(&app.join("src/data.json"), r#"{"tag":"good"}"#)?;
            put(&app.join("src/data.test.ts"), DATA_TEST)?;
            options(&format!(
                r#""paths":{{"@data/*":["../../.git/secret/*"]}},{LOCAL}"#
            ))
        }
        "added-include-git" => {
            fs::create_dir_all(git.join("extra"))?;
            include("../../.git/extra")
        }
        "added-include-outside" => {
            fs::create_dir_all(&outside)?;
            include("../../../outside")
        }
        "added-paths" => {
            fs::create_dir_all(git.join("extra"))?;
            put(&app.join("src/tag.ts"), "export const tag = 1;\n")?;
            put(
                &app.join("src/use.ts"),
                "import { tag } from \"@x/tag\";\n\nexport const used: number = tag;\n",
            )?;
            options(r#""paths":{"@x/*":["../../.git/extra/*","./src/*"]}"#)
        }
        "added-type-roots" => {
            fs::create_dir_all(git.join("extra"))?;
            options(
                r#""typeRoots":["../../.git/extra","../../node_modules/@types"],"types":["bun"]"#,
            )
        }
        "edited-include" => {
            put(&outside.join("helper.ts"), "export const h = \"1\";\n")?;
            include("../../../outside/helper.ts")
        }
        "edited-import" => {
            put(&outside.join("helper.ts"), "export const h = \"1\";\n")?;
            repo.append(
                "packages/app-one/src/index.ts",
                "export { h } from \"../../../../outside/helper\";\n",
            )
        }
        _ => Err("unknown row".into()),
    }
}

fn break_it(repo: &ws::Repo, name: &str) -> Fine {
    let (git, outside) = (repo.root.join(".git"), repo.root.with_file_name("outside"));
    let wrong = "export const n: string = 1;\n";
    match name {
        "two-extends-git" | "sub-git" => put(&git.join("secret/base.json"), &mapped("bad")),
        "two-extends-outside" | "sub-outside" | "sub-absolute" => {
            put(&outside.join("base.json"), &mapped("bad"))
        }
        "two-paths" => put(&git.join("secret/data.json"), r#"{"tag":"bad"}"#),
        "line-2028" => put(&outside.join("data.json"), r#"{"tag":"bad"}"#),
        "added-include-git" => put(&git.join("extra/bad.ts"), wrong),
        "added-include-outside" => put(&outside.join("bad.ts"), wrong),
        "added-paths" => put(&git.join("extra/tag.ts"), "export const tag = \"1\";\n"),
        "added-type-roots" => put(&git.join("extra/bun/index.d.ts"), "export {};\n"),
        "edited-include" | "edited-import" => {
            put(&outside.join("helper.ts"), "export const h: string = 1;\n")
        }
        _ => Ok(()),
    }
}

fn tool_passes(repo: &ws::Repo, tool: Tool) -> Result<bool, Box<dyn Error>> {
    tool_passes_in(repo, APP, tool)
}

fn tool_passes_in(repo: &ws::Repo, dir: &str, tool: Tool) -> Result<bool, Box<dyn Error>> {
    let bun = hard_eng::work::absolute(&ws::command::bun_dir()?.join("1.5.0/bun"))?;
    let app = repo.root.join(dir);
    let args: &[&str] = if tool == Tool::Test {
        &["--config=/dev/null", "test"]
    } else {
        &["--config=/dev/null", "check", "--no-script", "--noEmit"]
    };
    Ok(hard_eng::work::tool_command(&bun, &app)
        .args(args)
        .output()?
        .status
        .success())
}

fn said(out: &std::process::Output) -> String {
    ws::text(&out.stderr) + &ws::text(&out.stdout)
}

fn run_row(row: &Row) -> Fine {
    let mut repo = ws::ready(&format!("settled-{}", row.name))?;
    prepare(&repo, row.name)?;
    ws::git(&repo.root, &["add", "--", "packages"])?;
    ws::git(&repo.root, &["commit", "-qm", "settings"])?;
    repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append(
        "packages/app-one/src/invoice.ts",
        "\nexport const touched = 1;\n",
    )?;
    let tools = [Tool::Test, Tool::Check];
    for tool in tools {
        if !tool_passes(&repo, tool)? {
            return Err("the tool fails before the change".into());
        }
    }
    let first = (repo.run("check")?, repo.run("verify")?);
    break_it(&repo, row.name)?;
    if row.fails != Tool::Accepts && tool_passes(&repo, row.fails)? {
        return Err("the tool passes after the change".into());
    }
    if !row.keeps_records {
        fs::remove_dir_all(&repo.records)?;
        repo.run("check")?;
    }
    let second = repo.run("verify")?;
    let (check, verify, again) = (said(&first.0), said(&first.1), said(&second));
    let settled = |text: &str| text.lines().any(|line| line == ALL);
    match row.answer {
        Answer::Types(step) => {
            if settled(&verify) || settled(&again) {
                return Err(format!("wrong settled: {again}").into());
            }
            let told = check.lines().any(|line| {
                line.contains("(js-types)") && line.contains(row.file) && line.contains(step)
            });
            if !told || first.0.status.code() != Some(1) {
                return Err(format!("no refusal with the file and the step: {check}").into());
            }
        }
        Answer::Tests => {
            if row.fails == Tool::Test && settled(&again) {
                return Err(format!("wrong settled: {again}").into());
            }
            let told = |text: &str| {
                text.lines().any(|line| {
                    line.contains("result store: not used (") && line.contains(row.file)
                })
            };
            if !settled(&verify) || !told(&verify) {
                return Err(format!("the run is reusable: {verify}").into());
            }
            if row.fails == Tool::Test && !again.contains(&format!("failed: {}", jobs::TEST)) {
                return Err(format!("the test did not run again: {again}").into());
            }
            let test = &repo.records(&[jobs::TEST])?[jobs::TEST];
            if matches!(test.evidence, Evidence::StoreHit { .. }) {
                return Err("the test result came from the store".into());
            }
        }
    }
    Ok(())
}

fn in_groups<T: Sync>(rows: &[T], run: impl Fn(&T) -> (&'static str, Fine) + Sync) -> Fine {
    let mut wrong = Vec::new();
    for group in rows.chunks(4) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = group
                .iter()
                .map(|row| {
                    scope.spawn(|| {
                        let (name, result) = run(row);
                        result.map_err(|error| format!("{name}: {error}"))
                    })
                })
                .collect();
            for run in runs {
                match run.join() {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => wrong.push(error),
                    Err(_) => wrong.push("a row panicked, printed above".into()),
                }
            }
        });
    }
    assert!(
        wrong.is_empty(),
        "{} rows:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    Ok(())
}

#[test]
fn no_reviewed_settings_input_settles_a_job_wrongly() -> Fine {
    in_groups(&rows(), |row| (row.name, run_row(row)))
}

struct Fault {
    name: &'static str,
    file: &'static str,
    text: &'static str,
    step: Option<&'static str>,
    changed: &'static str,
}

const LEAVES: &str = r#"{"compilerOptions":{"paths":{"x":["../../../../../../../outside/*"]}}}"#;
const TWICE: &str = r#"{"name":"extra","name":"extra"}"#;
const MONEY: &str = "packages/shared/src/money.ts";
const INVOICE: &str = "packages/app-one/src/invoice.ts";
const NOTES: &str = "packages/app-one/notes.md";
const DEMO: &str = "packages/app-one/src/fixtures/demo/demo.ts";

fn faults() -> Vec<Fault> {
    let row = |name, file, text, step, changed| Fault {
        name,
        file,
        text,
        step,
        changed,
    };
    let dep = "node_modules/dep/tsconfig.json";
    vec![
        row(
            "jsconfig",
            "packages/app-one/jsconfig.json",
            LEAVES,
            Some(PATH),
            MONEY,
        ),
        row("root", "tsconfig.json", LEAVES, Some(PATH), MONEY),
        row(
            "loose",
            "packages/app-one/src/tsconfig.json",
            LEAVES,
            Some(PATH),
            MONEY,
        ),
        row(
            "loose-above-a-change",
            "packages/shared/src/tsconfig.json",
            LEAVES,
            Some(PATH),
            MONEY,
        ),
        row("ignored", "extra/tsconfig.json", LEAVES, Some(PATH), MONEY),
        row(
            "fixture-settings",
            "packages/app-one/src/fixtures/demo/tsconfig.json",
            LEAVES,
            Some(PATH),
            DEMO,
        ),
        row(
            "fixture-manifest",
            "packages/app-one/src/fixtures/demo/package.json",
            TWICE,
            Some(JSON),
            DEMO,
        ),
        row(
            "nested-manifest",
            "packages/app-one/src/package.json",
            TWICE,
            Some(JSON),
            INVOICE,
        ),
        row(
            "dependency-settings",
            "packages/shared/tsconfig.json",
            LEAVES,
            Some(PATH),
            INVOICE,
        ),
        row(
            "other-package-settings",
            "packages/app-two/tsconfig.json",
            LEAVES,
            Some(PATH),
            MONEY,
        ),
        row(
            "other-package-manifest",
            "packages/app-two/package.json",
            r#"{"name":"@fixture/app-two","type":"module","type":"module"}"#,
            Some(JSON),
            MONEY,
        ),
        row("installed", dep, LEAVES, Some(PATH), MONEY),
        row(
            "installed-base",
            "node_modules/dep/jsconfig.json",
            r#"{"compilerOptions":{"baseUrl":"../../.."}}"#,
            Some(PATH),
            MONEY,
        ),
        row(
            "installed-text",
            dep,
            r#"{"compilerOptions":{},"compilerOptions":{}}"#,
            Some(JSON),
            MONEY,
        ),
        row(
            "installed-extends",
            dep,
            r#"{"extends":"@other/config","include":["../../../outside"],"compilerOptions":{"paths":{"x":["./lib/*"]}}}"#,
            None,
            MONEY,
        ),
    ]
}

fn run_fault(row: &Fault) -> Fine {
    let Fault {
        name,
        file,
        step,
        changed,
        ..
    } = *row;
    let mut repo = ws::ready(&format!("settled-kind-{name}"))?;
    put(&repo.root.join(DEMO), "export type Demo = 1;\n")?;
    put(
        &repo.root.join(DEMO).with_file_name("package.json"),
        r#"{"name":"demo"}"#,
    )?;
    put(&repo.root.join(file), row.text)?;
    commit_all(&mut repo)?;
    let more = if changed == DEMO {
        "type Touched = 1"
    } else {
        "const touched = 1"
    };
    repo.append(changed, &format!("\nexport {more};\n"))?;
    repo.run("check")?;
    for round in ["first", "second"] {
        let said = said(&repo.run("verify")?);
        assert!(said.lines().any(|line| line == ALL), "{name}: {said}");
        let told = said
            .lines()
            .find(|line| line.contains("result store: not used ("));
        assert_eq!(told.is_some(), step.is_some(), "{name} {round}: {said}");
        let tree = ws::single_entry(&repo.records)?.ok_or("no records")?;
        let why = fs::read_to_string(tree.join("result-store.txt")).unwrap_or_default();
        if let (Some(told), Some(step)) = (told, step) {
            assert!(told.contains(file) && told.contains(step), "{name}: {told}");
            assert!(
                why.starts_with("result store: not used (") && told.contains(why.trim()),
                "{name} {round}: the reason file holds {why:?}"
            );
        }
        let test = &repo.records(&[jobs::TEST])?[jobs::TEST];
        let is_hit = matches!(test.evidence, Evidence::StoreHit { .. });
        assert_eq!(
            is_hit,
            step.is_none() && round == "second",
            "{name} {round}"
        );
    }
    Ok(())
}

#[test]
fn a_fault_in_a_file_kind_that_only_tests_read_keeps_their_results_out_of_the_store() -> Fine {
    in_groups(&faults(), |row| (row.name, run_fault(row)))
}

fn commit_all(repo: &mut ws::Repo) -> Fine {
    ws::git(&repo.root, &["add", "--", "."])?;
    ws::git(&repo.root, &["commit", "--allow-empty", "-qm", "settings"])?;
    repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

struct Refused {
    name: &'static str,
    file: &'static str,
    is_committed: bool,
    changed: Option<&'static str>,
    alias: Option<&'static str>,
    makes: Makes,
}

#[derive(Clone, Copy)]
enum Makes {
    Twice,
    Line,
    Comment,
    Folder,
    LinkToFolder,
    Preload,
}

impl Makes {
    fn apply(self, repo: &ws::Repo, file: &str) -> Result<(String, &'static str), Box<dyn Error>> {
        let path = repo.root.join(file);
        let add = |text: &str| {
            repo.edit(file, |before| {
                before.replacen("\"private\"", &format!("{text}\"private\""), 1)
            })
        };
        match self {
            Makes::Twice => add("\"private\": true,\n  ")?,
            Makes::Line => add("\"description\": \"a\u{2028}b\",\n  ")?,
            Makes::Comment => add("// a note\n  ")?,
            Makes::Folder => fs::create_dir_all(&path)?,
            Makes::LinkToFolder => std::os::unix::fs::symlink(".", &path)?,
            Makes::Preload => {
                put(&repo.root.join("node_modules/early/index.js"), "")?;
                put(&path, "[test]\npreload = [\"early\"]\n")?;
            }
        }
        Ok(match self {
            Makes::Twice => (
                format!(
                    "{file} is not a plain JSON object: the name private stands two times in one object"
                ),
                JSON,
            ),
            Makes::Line => (
                format!(
                    "{file} is not a plain JSON object: it holds the character U+2028 or U+2029"
                ),
                JSON,
            ),
            Makes::Comment => (
                format!(
                    "the package graph cannot name the packages that the tests depend on: {file} cannot be read as strict JSON, or a field in it has the wrong form"
                ),
                JSON,
            ),
            Makes::Folder | Makes::LinkToFolder => (
                format!("{file} is a link, or lies behind a link, or is not a regular file"),
                "Use a regular project file with no links in its path.",
            ),
            Makes::Preload => (
                format!("the preload \"early\" in {file} is not a plain path to a project file"),
                "Use a plain ./ or ../ path to a project file for the preload.",
            ),
        })
    }
}

fn run_refused(row: &Refused) -> Fine {
    let name = row.name;
    let mut repo = ws::ready(&format!("settled-refused-{name}"))?;
    if let Some(alias) = row.alias {
        repo.edit("packages/app-one/package.json", |text| {
            text.replace(
                "\"@fixture/shared\": \"workspace:*\"",
                &format!("\"alias\": \"{alias}\""),
            )
        })?;
    }
    let mut told = None;
    if row.is_committed {
        told = Some(row.makes.apply(&repo, row.file)?);
    }
    put(&repo.root.join(NOTES), "# Notes\n")?;
    commit_all(&mut repo)?;
    match row.changed {
        Some("removed") => fs::remove_dir_all(repo.root.join("packages/app-two"))?,
        Some(changed) => repo.append(changed, "\nexport const touched = 1;\n")?,
        None => {}
    }
    locks::commit_matching_lock(&mut repo)?;
    let (why, step) = match told {
        Some(told) => told,
        None => row.makes.apply(&repo, row.file)?,
    };
    for host in ["check", "verify", "alone"] {
        let command = if host == "alone" {
            fs::remove_dir_all(&repo.records)?;
            "verify"
        } else {
            host
        };
        let said = said(&repo.run(command)?);
        let end = said.lines().last().unwrap_or_default();
        let lock = fs::read_to_string(repo.root.join("bun.lock"))?;
        let is_judged = host == "check" && row.changed == Some("removed");
        let failed = if is_judged && lock.contains(['\u{2028}', '\u{2029}']) {
            "1 failed: packages"
        } else if host == "check" && !row.is_committed && matches!(row.makes, Makes::Twice) {
            // The line of the second key is named too.
            "1 failed: own-rules"
        } else {
            "0 failed"
        };
        assert!(
            end.starts_with(&format!("0 passed here, {failed}, ")),
            "{name} {host}: {said}"
        );
        assert!(
            end.ends_with(&format!("Settings refused ({why}). {step}")),
            "{name} {host}: {said}"
        );
        let note = format!("result store: not used ({why}. {step})");
        if command == "verify" && row.changed != Some("removed") {
            assert!(said.contains(&note), "{name} {host}: {said}");
        }
        let stored = fs::read_dir(repo.xdg.join("hard-eng/store")).map_or(0, Iterator::count);
        assert_eq!(stored, 0, "{name} {host}: a result is stored: {said}");
        let tree = ws::single_entry(&repo.records)?.ok_or("no records")?;
        assert_eq!(
            fs::read_to_string(tree.join("result-store.txt")).unwrap_or_default(),
            note,
            "{name} {host}"
        );
    }
    Ok(())
}

#[test]
fn an_old_lock_stops_every_command_before_a_job_and_names_the_manifest_that_differs() -> Fine {
    let file = "packages/app-two/package.json";
    for is_committed in [false, true] {
        let mut repo = ws::ready(&format!("settled-old-lock-{is_committed}"))?;
        commit_all(&mut repo)?;
        repo.append(INVOICE, "\nexport const touched = 1;\n")?;
        let plan =
            |repo: &ws::Repo, command| ws::hard_eng(&repo.root, &[command, "--base", &repo.base]);
        for command in ["units", "impact"] {
            let out = plan(&repo, command)?;
            assert_eq!(out.status.code(), Some(0), "{command}: {}", said(&out));
        }
        repo.edit(file, |text| {
            let entry = "\"dependencies\": {\"left\": \"1.0.0\"},\n  \"private\"";
            text.replacen("\"private\"", entry, 1)
        })?;
        if is_committed {
            ws::git(&repo.root, &["commit", "-qm", "a dependency", "--", file])?;
            repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
        }
        for command in ["check", "verify", "units", "impact"] {
            let out = match command {
                "check" | "verify" => repo.run(command)?,
                _ => plan(&repo, command)?,
            };
            let case = format!("{command}, committed {is_committed}: {}", said(&out));
            assert_eq!(out.status.code(), Some(1), "{case}");
            assert_eq!(ws::text(&out.stdout), "", "{case}");
            let first = format!(
                "hard-eng: bun.lock does not match {file}, so the packages that the tests depend on are not known. Next step: run bun install, so that bun.lock matches each package.json."
            );
            let errors = ws::text(&out.stderr);
            assert_eq!(errors.lines().next(), Some(first.as_str()), "{case}");
            assert!(!repo.records.exists(), "a record is written: {case}");
            assert!(!repo.xdg.join("hard-eng/store").exists(), "{case}");
        }
    }
    Ok(())
}

#[test]
fn a_fault_that_the_type_job_or_the_graph_meets_refuses_every_job_and_stores_nothing() -> Fine {
    let shared = "packages/shared/package.json";
    let own = "packages/app-one/package.json";
    let row = |name, file, makes, changed| Refused {
        name,
        file,
        is_committed: true,
        changed,
        alias: None,
        makes,
    };
    let alias = |name, makes, alias| Refused {
        alias: Some(alias),
        ..row(name, shared, makes, Some(INVOICE))
    };
    let rows = [
        Refused {
            is_committed: false,
            ..row("own", own, Makes::Twice, Some(INVOICE))
        },
        Refused {
            is_committed: false,
            ..row("alone", own, Makes::Twice, None)
        },
        row("dependent", own, Makes::Twice, Some(MONEY)),
        row("dependency", shared, Makes::Twice, Some(INVOICE)),
        row("root", "package.json", Makes::Twice, Some(INVOICE)),
        row(
            "root-removed",
            "package.json",
            Makes::Twice,
            Some("removed"),
        ),
        row(
            "root-removed-line",
            "package.json",
            Makes::Line,
            Some("removed"),
        ),
        alias("alias", Makes::Twice, "../shared"),
        alias("alias-line", Makes::Line, "../shared"),
        alias("alias-dot", Makes::Twice, "./../shared"),
        alias("alias-dot-line", Makes::Line, "./../shared"),
        row(
            "comment",
            "packages/app-two/package.json",
            Makes::Comment,
            Some(INVOICE),
        ),
        row(
            "nested-folder",
            "packages/app-one/src/package.json",
            Makes::Folder,
            Some(INVOICE),
        ),
        row(
            "above-link",
            "packages/package.json",
            Makes::LinkToFolder,
            Some(INVOICE),
        ),
        row(
            "bunfig-folder",
            "packages/app-one/src/bunfig.toml",
            Makes::Folder,
            Some(INVOICE),
        ),
        row(
            "above-folder",
            "packages/package.json",
            Makes::Folder,
            Some(INVOICE),
        ),
        row(
            "preload",
            "packages/app-one/bunfig.toml",
            Makes::Preload,
            Some(INVOICE),
        ),
    ];
    in_groups(&rows, |row| (row.name, run_refused(row)))
}

const REFUSED: &str = "packages/app-one/tsconfig.json";

fn with_settings_fault(name: &str) -> Result<ws::Repo, Box<dyn Error>> {
    let mut repo = ws::ready(name)?;
    put(&repo.root.join(REFUSED), LEAVES)?;
    commit_all(&mut repo)?;
    repo.append(INVOICE, "\nexport const touched = 1;\n")?;
    Ok(repo)
}

#[test]
fn a_refused_check_reads_the_disk_one_time_as_no_job_gets_a_key() -> Fine {
    let repo = with_settings_fault("settled-one-walk")?;
    let out = said(&repo.run_with_env("check", &[("HARD_ENG_STATS", "1")])?);
    let end = out.lines().last().unwrap_or_default();
    assert!(
        end.contains("Settings refused (") && end.contains(REFUSED),
        "{out}"
    );
    assert_eq!(out.matches("disk walk: ").count(), 1, "{out}");
    Ok(())
}

#[test]
fn the_first_check_starts_its_jobs_before_it_has_read_the_installed_files() -> Fine {
    let repo = ws::ready("settled-first-reading")?;
    let large = fs::File::create(repo.root.join("node_modules/large.bin"))?;
    large.set_len(3_200 << 20)?;
    repo.append(INVOICE, "\nexport const touched = 1;\n")?;
    // A file that is new just now is read before the jobs start, and this one stands for an older install.
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let run = || {
        Ok::<_, Box<dyn Error>>(said(
            &repo.run_with_env("check", &[("HARD_ENG_STATS", "1")])?,
        ))
    };
    let first = run()?;
    let at = |word: &str| {
        first
            .find(word)
            .ok_or_else(|| format!("no {word}: {first}"))
    };
    assert!(
        at("memory booking: starts, js-format")? < at("disk walk: ")?,
        "{first}"
    );
    let again = run()?;
    assert!(!again.contains("memory booking: starts, js-"), "{again}");
    large.set_len(1)?;
    let changed = run()?;
    assert!(
        changed.contains("memory booking: starts, js-format"),
        "{changed}"
    );
    Ok(())
}

#[test]
fn an_install_elsewhere_during_the_first_reading_stops_no_check() -> Fine {
    let repo = ws::ready("settled-first-links")?;
    let modules = repo.root.join("node_modules");
    fs::File::create(modules.join("zy.bin"))?.set_len(400 << 20)?;
    let shared = modules.join("zz.js");
    put(&shared, "module.exports = 1;\n")?;
    repo.append(INVOICE, "\nexport const touched = 1;\n")?;
    std::thread::sleep(std::time::Duration::from_millis(2_200));
    let elsewhere = scratch::scratch("settled-first-links-elsewhere")?;
    let is_over = std::sync::atomic::AtomicBool::new(false);
    let first = std::thread::scope(|scope| {
        scope.spawn(|| {
            let pause = |time| std::thread::sleep(std::time::Duration::from_millis(time));
            let has_begun =
                || fs::read_dir(&repo.records).is_ok_and(|mut all| all.next().is_some());
            while !has_begun() && !is_over.load(std::sync::atomic::Ordering::SeqCst) {
                pause(5);
            }
            pause(60);
            let _ = fs::hard_link(&shared, elsewhere.join("zz.js"));
        });
        let out = repo.run_with_env("check", &[("HARD_ENG_STATS", "1")]);
        is_over.store(true, std::sync::atomic::Ordering::SeqCst);
        out.map(|out| said(&out)).map_err(|error| error.to_string())
    })?;
    assert!(!first.contains("changed while reading"), "{first}");
    assert!(first.contains("8 passed here, 0 failed"), "{first}");
    let runs = first.matches("memory booking: starts, js-types").count();
    assert_eq!(runs, 2, "{first}");
    let again = said(&repo.run_with_env("check", &[("HARD_ENG_STATS", "1")])?);
    assert!(!again.contains("memory booking: starts, js-"), "{again}");
    Ok(())
}

/// Runs `check` and calls `edit` as soon as the job with that report has ended.
fn check_while(
    repo: &ws::Repo,
    report: &str,
    edit: impl FnOnce() + Send,
) -> Result<String, Box<dyn Error>> {
    let is_over = std::sync::atomic::AtomicBool::new(false);
    let order = std::sync::atomic::Ordering::SeqCst;
    let out = std::thread::scope(|scope| {
        scope.spawn(|| {
            let has_ended = || {
                let mut trees = fs::read_dir(&repo.records).into_iter().flatten().flatten();
                trees.any(|tree| tree.path().join(report).exists())
            };
            while !has_ended() && !is_over.load(order) {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            edit();
        });
        let out = repo.run_with_env("check", &[("HARD_ENG_STATS", "1")]);
        is_over.store(true, order);
        out.map(|out| said(&out)).map_err(|error| error.to_string())
    })?;
    fs::remove_dir_all(&repo.records)?;
    Ok(out)
}

#[test]
fn an_ignored_log_that_grows_during_the_check_stops_nothing_and_stores_nothing() -> Fine {
    let mut repo = ws::ready("settled-log")?;
    repo.append(".gitignore", "logs/\n")?;
    ws::git(&repo.root, &["add", ".gitignore"])?;
    ws::git(&repo.root, &["commit", "-qm", "ignore the logs"])?;
    repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?
        .trim()
        .to_owned();
    let log = repo.root.join("logs/dev.log");
    put(&log, "start\n")?;
    repo.append(INVOICE, "\nexport const touched = 1;\n")?;
    let run = |edit: &str, file: &Path| {
        check_while(&repo, "js-format.txt", || {
            let _ = put(file, edit);
        })
    };
    // The first check starts again, because it reads the files beside its jobs.
    let first = run("one\n", &log)?;
    assert!(first.contains(", 0 failed"), "{first}");
    assert!(!first.contains("changed during the run, so"), "{first}");
    repo.append(INVOICE, "\nexport const more = 1;\n")?;
    let second = run("two\n", &log)?;
    assert!(second.contains(", 0 failed"), "{second}");
    assert!(
        second.contains("not stored (a file that Git ignores and that no job reads changed"),
        "{second}"
    );
    let again = said(&repo.run_with_env("check", &[("HARD_ENG_STATS", "1")])?);
    assert!(
        again.contains("memory booking: starts, js-types"),
        "{again}"
    );
    fs::remove_dir_all(&repo.records)?;
    // An ignored source file counts when the type job read it.
    let built = repo.root.join("logs/server/page.js");
    repo.append(INVOICE, "\nexport const last = 1;\n")?;
    let unread = run("module.exports = 1;\n", &built)?;
    assert!(unread.contains(", 0 failed"), "{unread}");
    let made = repo.root.join("packages/app-one/src/made.ts");
    ws::git(&repo.root, &["config", "core.excludesFile", ""])?;
    repo.append(".git/info/exclude", "made.ts\n")?;
    put(&made, "export const made = 1;\n")?;
    repo.edit(INVOICE, |text| {
        format!("import {{ made }} from \"./made\";\n{text}\nconsole.log(made);\n")
    })?;
    let source = run("export const made = 2;\n", &made)?;
    assert!(source.contains("a file changed during the run"), "{source}");
    Ok(())
}

#[test]
fn an_installed_file_that_holds_its_old_bytes_again_after_a_job_makes_the_check_start_again() -> Fine
{
    let repo = ws::ready("settled-back")?;
    let file = repo.root.join("node_modules/zz.js");
    put(&file, "module.exports = 1;\n")?;
    repo.append(INVOICE, "\nexport const touched = 1;\n")?;
    repo.run("check")?;
    fs::remove_dir_all(&repo.records)?;
    repo.append(INVOICE, "\nexport const more = 1;\n")?;
    let there_and_back = || {
        let _ = put(&file, "module.exports = 2;\n");
        let _ = put(&file, "module.exports = 1;\n");
    };
    let out = check_while(&repo, "js-format.txt", there_and_back)?;
    assert_eq!(
        out.matches("memory booking: starts, js-types").count(),
        2,
        "{out}"
    );
    assert!(out.contains(", 0 failed"), "{out}");
    Ok(())
}

#[test]
fn a_file_that_goes_away_during_the_first_reading_makes_the_check_start_again() -> Fine {
    let repo = ws::ready("settled-first-gone")?;
    let modules = repo.root.join("node_modules");
    fs::File::create(modules.join("zy.bin"))?.set_len(400 << 20)?;
    let gone = modules.join("zz.tmp");
    put(&gone, "half\n")?;
    repo.append(INVOICE, "\nexport const touched = 1;\n")?;
    std::thread::sleep(std::time::Duration::from_millis(2_200));
    let out = check_while(&repo, "js-format.txt", || {
        let _ = fs::remove_file(&gone);
    })?;
    assert!(out.contains(", 0 failed"), "{out}");
    assert!(!out.contains("cannot be read"), "{out}");
    Ok(())
}

#[test]
fn a_verify_with_two_faults_names_the_settings_fault_first() -> Fine {
    let repo = with_settings_fault("settled-two-faults")?;
    fs::create_dir_all(repo.root.join("packages/app-one/src/bunfig.toml"))?;
    let out = said(&repo.run("verify")?);
    let end = out.lines().last().unwrap_or_default();
    assert!(
        end.contains("Settings refused (") && end.contains(REFUSED) && end.ends_with(PATH),
        "{out}"
    );
    Ok(())
}

fn run_route(name: &str, dependency: &str, field: Option<&str>) -> Fine {
    let mut repo = ws::ready(&format!("settled-route-{name}"))?;
    let app = repo.root.join(APP);
    repo.edit("packages/app-one/package.json", |text| {
        text.replace(
            "\"@fixture/shared\": \"workspace:*\"",
            &format!("\"alias\": \"{dependency}\""),
        )
    })?;
    if let Some(field) = field {
        repo.edit("package.json", |text| {
            let entry = format!("\"{field}\": {{\"alias\": \"npm:@fixture/shared@1.0.0\"}},\n  ");
            text.replacen("\"private\"", &format!("{entry}\"private\""), 1)
        })?;
    }
    std::os::unix::fs::symlink("../../shared", app.join("node_modules/alias"))?;
    put(
        &app.join("src/tag.test.ts"),
        "import { expect, test } from \"bun:test\";\nimport { tag } from \"alias\";\n\ntest(\"the tag is 1\", () => {\n  expect(tag).toBe(1);\n});\n",
    )?;
    let shared = "packages/shared/src/index.ts";
    repo.append(shared, "\nexport const tag: number = 1;\n")?;
    commit_all(&mut repo)?;
    locks::commit_matching_lock(&mut repo)?;
    repo.edit(shared, |text| text.replace("number = 1", "number = 2"))?;
    if tool_passes(&repo, Tool::Test)? {
        return Err("the test passes after the change".into());
    }
    repo.run("check")?;
    let said = said(&repo.run("verify")?);
    if !said.contains(&format!("failed: {}", jobs::TEST)) {
        return Err(format!("the failed test counts as passed: {said}").into());
    }
    Ok(())
}

#[test]
fn a_change_behind_an_alias_or_a_root_field_runs_the_tests_of_the_user() -> Fine {
    let rows = [
        ("npm", "npm:@fixture/shared@1.0.0", None),
        ("catalog", "catalog:", Some("catalog")),
        ("overrides", "1.0.0", Some("overrides")),
        ("resolutions", "1.0.0", Some("resolutions")),
    ];
    in_groups(&rows, |(name, dependency, field)| {
        (*name, run_route(name, dependency, *field))
    })
}

fn run_reached(name: &str) -> Fine {
    let mut repo = ws::ready(&format!("settled-reached-{name}"))?;
    let modules = repo.root.join("node_modules");
    let from = if name == "root" { NAME } else { "ext" };
    fs::create_dir_all(modules.join("@fixture"))?;
    std::os::unix::fs::symlink("../../packages/shared", modules.join(NAME))?;
    if name == "root" {
        repo.edit("package.json", |text| {
            let entry = format!("\"devDependencies\": {{\n    \"{NAME}\": \"workspace:*\",");
            text.replacen("\"devDependencies\": {", &entry, 1)
        })?;
    } else {
        let info = format!(r#"{{ "dependencies": {{ "{NAME}": "^1.0.0" }} }}"#);
        let entry = format!(r#""ext": ["ext@1.0.0", "", {info}, "sha512-x"],"#);
        repo.edit("bun.lock", |text| {
            text.replacen(
                "\"packages\": {",
                &format!("\"packages\": {{\n    {entry}\n"),
                1,
            )
        })?;
        put(
            &modules.join("ext/package.json"),
            r#"{"name":"ext","version":"1.0.0","main":"index.js"}"#,
        )?;
        let text = format!("export {{ tag }} from \"{NAME}\";\n");
        put(&modules.join("ext/index.js"), &text)?;
        repo.edit(&format!("{USER}/package.json"), |text| {
            text.replacen('{', "{\n  \"dependencies\": { \"ext\": \"1.0.0\" },", 1)
        })?;
    }
    put(
        &repo.root.join(USER).join("src/tag.test.ts"),
        &format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ tag }} from \"{from}\";\n\ntest(\"the tag is 1\", () => {{\n  expect(tag).toBe(1);\n}});\n"
        ),
    )?;
    let shared = "packages/shared/src/index.ts";
    repo.append(shared, "\nexport const tag: number = 1;\n")?;
    commit_all(&mut repo)?;
    if !tool_passes_in(&repo, USER, Tool::Test)? {
        return Err("the test fails before the change".into());
    }
    locks::commit_matching_lock(&mut repo)?;
    repo.edit(shared, |text| text.replace("number = 1", "number = 2"))?;
    if tool_passes_in(&repo, USER, Tool::Test)? {
        return Err("the test passes after the change".into());
    }
    let said = said(&repo.run("verify")?);
    if !said.contains(&format!("failed: {}", jobs::TEST)) {
        return Err(format!("the failed test counts as passed: {said}").into());
    }
    Ok(())
}

#[test]
fn a_change_behind_an_installed_package_or_the_root_runs_the_tests_of_the_user() -> Fine {
    in_groups(&["root", "installed"], |name| (*name, run_reached(name)))
}

#[test]
fn a_run_in_ci_uses_no_stored_test_result() -> Fine {
    let mut repo = ws::ready("settled-ci")?;
    let outside = repo.root.with_file_name("outside/tag.txt");
    put(&outside, "good")?;
    put(
        &repo.root.join("packages/app-one/src/tag.test.ts"),
        "import { readFileSync } from \"node:fs\";\nimport { expect, test } from \"bun:test\";\n\ntest(\"the tag is good\", () => {\n  const file = `${import.meta.dir}/../../../../outside/tag.txt`;\n  expect(readFileSync(file, \"utf8\")).toBe(\"good\");\n});\n",
    )?;
    commit_all(&mut repo)?;
    repo.append(INVOICE, "\nexport const touched = 1;\n")?;
    let is_hit = |repo: &ws::Repo| -> Result<bool, Box<dyn Error>> {
        let test = &repo.records(&[jobs::TEST])?[jobs::TEST];
        Ok(matches!(test.evidence, Evidence::StoreHit { .. }))
    };
    for expected in [false, true] {
        assert_eq!(repo.run("verify")?.status.code(), Some(0));
        assert_eq!(is_hit(&repo)?, expected);
    }
    fs::write(&outside, "bad")?;
    assert_eq!(repo.run("verify")?.status.code(), Some(0));
    assert!(is_hit(&repo)?);
    for variable in ["CI", "GITHUB_ACTIONS"] {
        let ci = repo.run_with_env("verify", &ci_variables(variable))?;
        assert_eq!(ci.status.code(), Some(1), "{variable}: {}", said(&ci));
        assert!(!is_hit(&repo)?, "{variable}");
        fs::remove_dir_all(&repo.records)?;
    }
    Ok(())
}

fn ci_variables(name: &'static str) -> Vec<(&'static str, &'static str)> {
    let mut found = vec![(name, "true")];
    if name == "GITHUB_ACTIONS" {
        found.extend([
            (
                "GITHUB_WORKFLOW_REF",
                "owner/name/.github/workflows/ci.yml@refs/heads/x",
            ),
            ("GITHUB_RUN_ID", "5"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("GITHUB_SHA", "0123456789012345678901234567890123456789"),
        ]);
    }
    found
}

#[test]
fn each_value_of_a_settings_file_ends_inside_unless_its_name_is_free() -> Fine {
    let repo = ws::repo("settled-values", false)?;
    let file = "packages/app-one/tsconfig.json";
    let read = |text: String| -> Result<Result<String, String>, Box<dyn Error>> {
        put(&repo.root.join(file), &text)?;
        Ok(hard_eng::tsc::settings(&repo.root, file))
    };
    let away = "../../../outside";
    for name in [
        "$schema",
        "display",
        "exclude",
        "watchOptions",
        "typeAcquisition",
        "compilerOptions.outDir",
        "compilerOptions.outFile",
        "compilerOptions.declarationDir",
        "compilerOptions.tsBuildInfoFile",
        "compilerOptions.rootDir",
        "compilerOptions.mapRoot",
        "compilerOptions.sourceRoot",
        "compilerOptions.plugins",
    ] {
        let text = one_value(name, away);
        assert!(read(text)?.is_ok(), "{name}");
    }
    for name in [
        "include",
        "files",
        "later",
        "outDir",
        "Exclude",
        "compilerOptions.baseUrl",
        "compilerOptions.paths",
        "compilerOptions.rootDirs",
        "compilerOptions.typeRoots",
        "compilerOptions.types",
        "compilerOptions.later",
        "compilerOptions.exclude",
        "compilerOptions.OutDir",
    ] {
        let why = read(one_value(name, away))?.err().ok_or(name)?;
        let wanted = format!("{file} sets {name} to {away}, which leaves the project. {PATH}");
        assert_eq!(why, wanted);
        for inner in [r#"["src","AWAY"]"#, r#"{"a":[{"b":"AWAY"}]}"#] {
            let text = one_value(name, "HERE").replace("\"HERE\"", &inner.replace("AWAY", away));
            assert_eq!(read(text)?, Err(wanted.clone()), "{name} {inner}");
        }
    }
    for (base, options, is_inside) in [
        ("{}", r#""paths":{"x":["../../lib/*"]}"#, true),
        ("{}", r#""paths":{"x":["../../../lib/*"]}"#, false),
        (
            "{}",
            r#""baseUrl":"./src","paths":{"x":["../../../lib/*"]}"#,
            true,
        ),
        (
            "{}",
            r#""baseUrl":"./src","paths":{"x":["../../../../lib/*"]}"#,
            false,
        ),
        (
            "{}",
            r#""baseUrl":"../..","paths":{"x":["../lib/*"]}"#,
            false,
        ),
        (
            "{}",
            r#""baseUrl":null,"paths":{"x":["../../../lib/*"]}"#,
            false,
        ),
        (
            r#"{"compilerOptions":{"baseUrl":"."}}"#,
            r#""paths":{"x":["../lib/*"]}"#,
            false,
        ),
        (
            r#"{"compilerOptions":{"baseUrl":"./a/b/c"}}"#,
            r#""baseUrl":null,"paths":{"x":["../../../lib/*"]}"#,
            false,
        ),
        (
            r#"{"compilerOptions":{"paths":{"x":["./lib/*"]}}}"#,
            r#""baseUrl":"./src""#,
            true,
        ),
        (
            r#"{"compilerOptions":{"paths":{"x":["../lib/*"]}}}"#,
            r#""strict":true"#,
            false,
        ),
    ] {
        put(&repo.root.join("base.json"), base)?;
        let text = format!(r#"{{"extends":"../../base.json","compilerOptions":{{{options}}}}}"#);
        assert_eq!(read(text)?.is_ok(), is_inside, "{base} {options}");
    }
    for (target, is_inside) in [("../../lib/*", true), ("../../../lib/*", false)] {
        read(format!(
            r#"{{"compilerOptions":{{"paths":{{"x":["{target}"]}}}}}}"#
        ))?
        .ok();
        let below = hard_eng::tsc::settings(&repo.root.join("packages"), "app-one/tsconfig.json");
        assert_eq!(below.is_ok(), is_inside, "{target}: {below:?}");
    }
    Ok(())
}

fn one_value(name: &str, value: &str) -> String {
    match name.strip_prefix("compilerOptions.") {
        Some(option) => format!(r#"{{"compilerOptions":{{"{option}":"{value}"}}}}"#),
        None => format!(r#"{{"{name}":"{value}"}}"#),
    }
}

#[test]
fn an_edit_of_a_settings_file_during_the_test_job_gives_no_result() -> Fine {
    for (name, text) in [
        ("sound", "{}"),
        ("fault", r#"{"include":["../../outside"]}"#),
    ] {
        let repo = ws::ready(&format!("settled-edit-{name}"))?;
        repo.append(".gitignore", "\nextra/\n")?;
        put(&repo.root.join("extra/tsconfig.json"), text)?;
        put(
            &repo.root.join("packages/app-one/src/edit.test.ts"),
            "import { appendFileSync } from \"node:fs\";\nimport { expect, test } from \"bun:test\";\n\ntest(\"edits a settings file\", () => {\n  appendFileSync(\"extra/tsconfig.json\", \"\\n\");\n  expect(1).toBe(1);\n});\n",
        )?;
        let out = repo.run("verify")?;
        let said = said(&out);
        assert_eq!(out.status.code(), Some(1), "{name}: {said}");
        let why = "extra/tsconfig.json changed during the run, and verify reads it";
        assert!(said.contains(why), "{name}: {said}");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_settled_repeat_opens_each_settings_file_one_time_for_each_reader() -> Fine {
    use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
    let mut repo = ws::ready("settled-opens")?;
    put(
        &repo.root.join("node_modules/dep/tsconfig.json"),
        r#"{"compilerOptions":{"paths":{"x":["./lib/*"]}}}"#,
    )?;
    put(
        &repo.root.join("packages/app-one/src/jsconfig.json"),
        r#"{"extends":"../base.json"}"#,
    )?;
    put(
        &repo.root.join("packages/app-one/base.json"),
        r#"{"extends":"../../tsconfig.base.json"}"#,
    )?;
    std::thread::sleep(std::time::Duration::from_millis(1100));
    ws::git(&repo.root, &["add", "--", "packages"])?;
    ws::git(&repo.root, &["commit", "-qm", "settings"])?;
    ws::git(&repo.root, &["update-index", "--really-refresh"])?;
    repo.base = ws::git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append(
        "packages/shared/src/money.ts",
        "\nexport const touched = 1;\n",
    )?;
    let files = [
        "tsconfig.base.json",
        "packages/app-one/tsconfig.json",
        "packages/app-two/tsconfig.json",
        "packages/consumer/tsconfig.json",
        "packages/shared/tsconfig.json",
        "packages/app-one/src/jsconfig.json",
        "packages/app-one/base.json",
        "node_modules/dep/tsconfig.json",
    ];
    // A few files that are new at the first run are read again at each one, so the first run waits until none is.
    std::thread::sleep(std::time::Duration::from_millis(2100));
    for host in ["check", "verify"] {
        repo.run(host)?;
    }
    for host in ["check", "verify"] {
        repo.run(host)?;
    }
    for host in ["check", "verify"] {
        let watch = Inotify::init(InitFlags::IN_NONBLOCK | InitFlags::IN_CLOEXEC)?;
        let mut watched = std::collections::BTreeMap::new();
        for file in files {
            let id = watch.add_watch(
                &repo.root.join(file),
                AddWatchFlags::IN_OPEN | AddWatchFlags::IN_CLOSE_NOWRITE,
            )?;
            watched.insert(id, (file, 0));
        }
        let out = said(&repo.run(host)?);
        assert!(!out.contains(" failed:"), "{host}: {out}");
        loop {
            match watch.read_events() {
                Ok(events) => {
                    for event in events {
                        if event.mask.contains(AddWatchFlags::IN_OPEN)
                            && let Some((_, opens)) = watched.get_mut(&event.wd)
                        {
                            *opens += 1;
                        }
                    }
                }
                Err(nix::errno::Errno::EAGAIN) => break,
                Err(error) => return Err(error.into()),
            }
        }
        let found: Vec<_> = watched.into_values().collect();
        // The key of the stored results reads each one, and the search for paths into other packages does.
        assert!(
            found.iter().all(|(_, opens)| (1..=2).contains(opens)),
            "{host}: {found:?}"
        );
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn opens(host: &str, repo: &ws::Repo, file: &str) -> Result<usize, Box<dyn Error>> {
    use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify, InotifyEvent};
    let watch = Inotify::init(InitFlags::IN_NONBLOCK | InitFlags::IN_CLOEXEC)?;
    watch.add_watch(
        &repo.root.join(file),
        AddWatchFlags::IN_OPEN | AddWatchFlags::IN_CLOSE_NOWRITE,
    )?;
    let out = said(&repo.run_with_env(host, &[("HARD_ENG_STATS", "1")])?);
    assert!(
        !out.contains(" failed:") && !out.contains("result store: hit"),
        "{host}: {out}"
    );
    let mut found = 0;
    loop {
        match watch.read_events() {
            Ok(events) => {
                let opened = |event: &&InotifyEvent| event.mask.contains(AddWatchFlags::IN_OPEN);
                found += events.iter().filter(opened).count();
            }
            Err(nix::errno::Errno::EAGAIN) => return Ok(found),
            Err(error) => return Err(error.into()),
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_command_reads_the_lock_one_time_for_each_graph() -> Fine {
    let mut repo = ws::ready("settled-lock-reads")?;
    put(&repo.root.join("plain.lock"), "{}")?;
    std::thread::sleep(std::time::Duration::from_millis(2100));
    ws::git(&repo.root, &["add", "--", "plain.lock"])?;
    commit_all(&mut repo)?;
    ws::git(&repo.root, &["update-index", "--really-refresh"])?;
    let mut line = 0;
    let mut touched = |repo: &ws::Repo| {
        line += 1;
        repo.append(INVOICE, &format!("\nexport const touched{line} = 1;\n"))
    };
    for (host, graphs) in [("check", 2), ("verify", 3)] {
        touched(&repo)?;
        repo.run(host)?;
        touched(&repo)?;
        let plain = opens(host, &repo, "plain.lock")?;
        touched(&repo)?;
        assert_eq!(opens(host, &repo, "bun.lock")?, plain + graphs, "{host}");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_command_judges_its_settings_one_time() -> Fine {
    let prepared = |host: &'static str, fault: bool| -> Result<ws::Repo, Box<dyn Error>> {
        let repo = ws::ready(&format!("settled-judge-{host}-{fault}"))?;
        let text = if fault { LEAVES } else { "{}" };
        put(&repo.root.join("packages/app-one/jsconfig.json"), text)?;
        put(
            &repo.root.join("packages/app-one/src/place.test.ts"),
            "import { expect, test } from \"bun:test\";\nimport \"./invoice\";\n\ntest(`never stored: ${import.meta.dir}`, () => {\n  expect(1).toBe(1);\n});\n",
        )?;
        Ok(repo)
    };
    let mut repos = Vec::new();
    for host in ["check", "verify"] {
        repos.push((host, [prepared(host, false)?, prepared(host, true)?]));
    }
    std::thread::sleep(std::time::Duration::from_millis(2100));
    for (host, pair) in &mut repos {
        for repo in pair {
            commit_all(repo)?;
            ws::git(&repo.root, &["update-index", "--really-refresh"])?;
            repo.append(INVOICE, "\nexport const touched = 1;\n")?;
            repo.run(host)?;
        }
    }
    let manifest = "packages/app-two/package.json";
    let mut wrong = Vec::new();
    for (host, [sound, faulty]) in &repos {
        let (sound, faulty) = (
            opens(host, sound, manifest)?,
            opens(host, faulty, manifest)?,
        );
        if faulty != sound + 1 {
            wrong.push(format!(
                "{host}: {sound} opens with no fault, {faulty} with a fault"
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    Ok(())
}
