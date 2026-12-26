//! Runs the pinned Fallow on copies of the workspace fixture with one planted fault for each case.
#[path = "fallow_tool/tool.rs"]
mod fallow_tool;
mod support;

use fallow_tool::tool;
use hard_eng::fallow::{Answers, VERSION, read, run};
use hard_eng::work::TempFolder;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;
use support::write;

type Fine = Result<(), Box<dyn Error>>;
type Named = Vec<(String, Option<u32>, String)>;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ts-workspace");
const LONELY: &str = "packages/shared/src/lonely.ts";

struct Project {
    folder: TempFolder,
    generated: BTreeSet<String>,
}

fn sources(root: &Path, folder: &Path, into: &mut BTreeSet<String>) -> Fine {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let name = path
            .strip_prefix(root)?
            .to_str()
            .ok_or("a name is not text")?;
        if name.ends_with("node_modules") {
            continue;
        }
        if path.is_dir() {
            sources(root, &path, into)?;
        } else {
            into.insert(name.to_owned());
        }
    }
    Ok(())
}

impl Project {
    fn new(files: &[(&str, &str)]) -> Result<Self, Box<dyn Error>> {
        let folder = TempFolder::create("fallow-test")?;
        let copied = Command::new("cp")
            .arg("-R")
            .arg(format!("{FIXTURE}/."))
            .arg(folder.path())
            .status()?;
        assert!(copied.success());
        for (path, text) in files {
            write(folder.path(), path, text)?;
        }
        Ok(Self {
            folder,
            generated: BTreeSet::new(),
        })
    }

    fn named(&self) -> Result<Named, Box<dyn Error>> {
        let root = self.folder.path();
        let mut all = BTreeSet::new();
        sources(root, root, &mut all)?;
        let found = run(
            &tool("fallow")?,
            root,
            &all,
            &self.generated,
            |mut command| command.output(),
        )?;
        Ok(found?.into_iter().collect())
    }
}

fn place(file: &str, line: Option<u32>, rule: &str) -> (String, Option<u32>, String) {
    (file.to_owned(), line, rule.to_owned())
}

fn long(name: &str) -> String {
    let lines: String = (0..25)
        .map(|n| format!("  if (n > {n}) {{ total += {n} * n; }} else {{ total -= n; }}\n"))
        .collect();
    format!(
        "export function {name}(n: number): number {{\n  let total = 0;\n{lines}  return total;\n}}\n"
    )
}

#[test]
fn a_clean_workspace_passes_with_no_test_run() -> Fine {
    assert_eq!(Project::new(&[])?.named()?, []);
    Ok(())
}

#[test]
fn dead_code_copies_and_complexity_are_named_with_file_line_and_rule() -> Fine {
    let index = fs::read_to_string(format!("{FIXTURE}/packages/shared/src/index.ts"))?;
    let used = "export { one } from \"./one\";\nexport { two } from \"./two\";\n";
    let project = Project::new(&[
        (LONELY, "export const lonely = 1;\n"),
        ("packages/shared/src/one.ts", &long("one")),
        ("packages/shared/src/two.ts", &long("two")),
        ("packages/shared/src/index.ts", &format!("{index}{used}")),
        ("packages/shared/src/[id] é.ts", "export const odd = 1;\n"),
    ])?;
    let found = project.named()?;
    for wanted in [
        place(LONELY, None, "fallow/unused-file"),
        place("packages/shared/src/[id] é.ts", None, "fallow/unused-file"),
        place(
            "packages/shared/src/one.ts",
            Some(1),
            "fallow/code-duplication",
        ),
        place(
            "packages/shared/src/two.ts",
            Some(1),
            "fallow/code-duplication",
        ),
        place(
            "packages/shared/src/one.ts",
            Some(1),
            "fallow/high-complexity",
        ),
        place(
            "packages/shared/src/two.ts",
            Some(1),
            "fallow/high-complexity",
        ),
    ] {
        assert!(found.contains(&wanted), "no {wanted:?} in {found:?}");
    }
    assert_eq!(found.len(), 6, "{found:?}");
    Ok(())
}

#[test]
fn a_generated_file_has_no_finding_but_that_it_is_not_used() -> Fine {
    let mut project = Project::new(&[
        ("packages/shared/src/one.ts", &long("one")),
        ("packages/shared/src/two.ts", &long("two")),
    ])?;
    let of = |found: &Named, file: &str| -> Vec<String> {
        let own = found.iter().filter(|one| one.0 == file);
        own.map(|one| one.2.clone()).collect()
    };
    let copies = |found: Named| {
        let rules = found
            .into_iter()
            .filter(|one| one.2 == "fallow/code-duplication");
        rules.map(|one| one.0).collect::<Vec<_>>()
    };
    let both = ["packages/shared/src/one.ts", "packages/shared/src/two.ts"];
    let found = project.named()?;
    assert_eq!(copies(found.clone()), both);
    let own = ["unused-file", "code-duplication", "high-complexity"];
    assert_eq!(
        of(&found, both[0]),
        own.map(|rule| format!("fallow/{rule}"))
    );
    project.generated.insert(both[0].to_owned());
    let found = project.named()?;
    assert_eq!(of(&found, both[0]), ["fallow/unused-file"]);
    assert_eq!(copies(found), both[1..]);
    Ok(())
}

#[test]
fn no_file_of_the_project_hides_a_finding_in_silence() -> Fine {
    let off = r#"{"rules":{"unused-files":"off"},"ignorePatterns":["**"],"entry":["**"]}"#;
    let plugin = r#"{"name":"x","detection":{"type":"fileExists","pattern":"package.json"},"entryPoints":["**/*.ts"]}"#;
    let lonely = "export const lonely = 1;\n";
    let kept = place(LONELY, None, "fallow/unused-file");
    let money = fs::read_to_string(format!("{FIXTURE}/packages/shared/src/money.ts"))?;
    let expected_line = u32::try_from(money.lines().count())? + 1;
    let tagged = |tag: &str| format!("{money}/** {tag} */\nexport const gone = 1;\n");
    let (expected, public) = (tagged("@expected-unused"), tagged("@public"));
    let raised = format!(
        "// fallow-override-threshold-next-line maxCyclomatic=99 maxCognitive=99 -- reason\n{}",
        long("lonely")
    );
    for (path, text, wanted) in [
        (".fallowrc.json", off, kept.clone()),
        ("packages/shared/.fallowrc.json", off, kept),
        (
            "fallow-plugin-x.json",
            plugin,
            place("fallow-plugin-x.json", None, "fallow/plugin"),
        ),
        (
            ".fallow/plugins/x.json",
            plugin,
            place(".fallow/plugins/x.json", None, "fallow/plugin"),
        ),
        (
            ".ignore",
            "lonely.ts\n",
            place(LONELY, None, "fallow/not-read"),
        ),
        (
            ".ignore",
            "lonely.ts\n",
            place(".ignore", None, "fallow/ignore-file"),
        ),
        (
            "packages/shared/.ignore",
            "lonely.ts\n",
            place("packages/shared/.ignore", None, "fallow/ignore-file"),
        ),
        (
            LONELY,
            "// fallow-ignore-file\nexport const lonely = 1;\n",
            place(LONELY, Some(1), "fallow-ignore"),
        ),
        (
            "packages/shared/src/Dead.vue",
            "<!-- fallow-ignore-file -->\n<template><p>a</p></template>\n",
            place("packages/shared/src/Dead.vue", Some(1), "fallow-ignore"),
        ),
        (
            "packages/shared/src/money.ts",
            &expected,
            place(
                "packages/shared/src/money.ts",
                Some(expected_line),
                "@expected-unused",
            ),
        ),
        (
            "packages/shared/src/money.ts",
            &public,
            place(
                "packages/shared/src/money.ts",
                Some(expected_line + 1),
                "fallow/unused-export",
            ),
        ),
        (
            LONELY,
            &raised,
            place(LONELY, Some(2), "fallow/high-complexity"),
        ),
    ] {
        let found = Project::new(&[(LONELY, lonely), (path, text)])?.named()?;
        assert!(
            found.contains(&wanted),
            "{path}: no {wanted:?} in {found:?}"
        );
    }
    let harmless = Project::new(&[(".ignore", "*.log\n")])?;
    assert_eq!(harmless.named()?, []);
    Ok(())
}

#[test]
fn a_folder_with_the_name_of_a_build_a_link_and_a_short_history_are_no_fault() -> Fine {
    let index = fs::read_to_string(format!("{FIXTURE}/packages/shared/src/index.ts"))?;
    let used = ["build", "dist", "coverage"]
        .map(|name| (name, format!("packages/shared/src/{name}/a.ts")));
    let exports: String = used
        .iter()
        .map(|(name, _)| format!("export {{ {name} }} from \"./{name}/a\";\n"))
        .collect();
    let texts = used
        .clone()
        .map(|(name, _)| format!("export const {name} = 1;\n"));
    let mut files: Vec<(&str, &str)> = used
        .iter()
        .zip(&texts)
        .map(|((_, path), text)| (path.as_str(), text.as_str()))
        .collect();
    let index = format!("{index}{exports}");
    files.push(("packages/shared/src/index.ts", &index));
    let project = Project::new(&files)?;
    let found = project.named()?;
    assert!(
        !found.iter().any(|one| one.2 == "fallow/not-read"),
        "{found:?}"
    );

    let project = Project::new(&[])?;
    let root = project.folder.path();
    std::os::unix::fs::symlink("index.ts", root.join("packages/shared/src/link.ts"))?;
    let git = |folder: &Path, words: &[&str]| -> Fine {
        let mut command = hard_eng::work::tool_command(Path::new("git"), folder);
        command.args(["-c", "user.name=t", "-c", "user.email=t@t"]);
        assert!(command.args(words).status()?.success(), "{words:?}");
        Ok(())
    };
    fs::write(root.join(".gitignore"), "node_modules\n")?;
    git(root, &["init", "-q"])?;
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-q", "-m", "one"])?;
    git(root, &["commit", "-q", "--allow-empty", "-m", "two"])?;
    let first = root.join(".git/HEAD");
    let head = hard_eng::work::tool_command(Path::new("git"), root)
        .args(["rev-parse", "HEAD"])
        .output()?;
    assert!(first.is_file());
    fs::write(root.join(".git/shallow"), &head.stdout)?;
    let link = place("packages/shared/src/link.ts", None, "fallow/unused-file");
    assert_eq!(project.named()?, [link]);
    Ok(())
}

#[test]
fn a_file_that_fallow_cannot_read_and_absent_packages_are_no_pass() -> Fine {
    let bad = Project::new(&[(LONELY, "export const = ;\nfunction (\n")])?;
    let why = bad.named().err().ok_or("a broken file passed")?.to_string();
    assert!(why.contains(LONELY) && why.contains("Next step"), "{why}");
    let project = Project::new(&[])?;
    fs::remove_dir_all(project.folder.path().join("node_modules"))?;
    let why = project
        .named()
        .err()
        .ok_or("absent packages passed")?
        .to_string();
    assert!(
        why.contains("node_modules") && why.contains("Next step"),
        "{why}"
    );
    Ok(())
}

#[test]
fn a_project_with_nothing_to_install_needs_no_packages_folder() -> Fine {
    let folder = TempFolder::create("fallow-alone")?;
    let root = folder.path();
    let files = BTreeSet::from(["index.js".to_owned()]);
    write(root, "index.js", "console.log(1);\n")?;
    let judge = |manifest: &str| -> Result<_, Box<dyn Error>> {
        write(root, "package.json", manifest)?;
        let start = |mut command: Command| command.output();
        Ok(run(
            &tool("fallow")?,
            root,
            &files,
            &BTreeSet::new(),
            start,
        )?)
    };
    let alone = r#"{ "name": "alone", "main": "index.js", "devDependencies": {} }"#;
    assert_eq!(judge(alone)?, Ok(BTreeSet::new()));
    let lacks = r#"{ "name": "alone", "main": "index.js", "devDependencies": { "zod": "4.0.0" } }"#;
    assert!(judge(lacks)?.is_err());
    Ok(())
}

#[test]
fn a_class_member_is_unused_only_when_no_file_reads_its_name() -> Fine {
    let folder = TempFolder::create("fallow-member")?;
    let root = folder.path();
    let manifest = r#"{ "name": "alone", "main": "index.js" }"#;
    write(root, "package.json", manifest)?;
    let start = "import { Box } from \"./box.js\";\nimport { empty } from \"./empty.js\";\n\nempty(new Box());\n";
    write(root, "index.js", start)?;
    let class = "export class Box {\n  drop() {\n    return 1;\n  }\n  dropAll() {\n    return 2;\n  }\n}\n";
    write(root, "box.js", class)?;
    let judge = |body: &str| -> Result<Named, Box<dyn Error>> {
        let empty = format!("export function empty(box) {{\n  {body}\n}}\n");
        write(root, "empty.js", &empty)?;
        let files = ["index.js", "box.js", "empty.js"].map(str::to_owned).into();
        let start = |mut command: Command| command.output();
        let found = run(&tool("fallow")?, root, &files, &BTreeSet::new(), start)?;
        Ok(found?.into_iter().collect())
    };
    let member = |line| place("box.js", Some(line), "fallow/unused-class-member");
    assert_eq!(judge("box.drop();\n  box?.dropAll();")?, []);
    assert_eq!(judge("box.dropAll();")?, [member(2)]);
    assert_eq!(judge("console.log(box);")?, [member(2), member(5)]);
    Ok(())
}

fn reports() -> (Value, Value, Value) {
    let part = |results: Value| json!({ "tool": { "driver": { "name": "fallow", "version": VERSION } }, "results": results });
    let finding = json!({ "ruleId": "fallow/unused-export", "message": { "text": "x" }, "locations": [{ "physicalLocation": {
        "artifactLocation": { "uri": "a.ts" }, "region": { "startLine": 3 } } }] });
    (
        json!({ "files": ["a.ts"] }),
        json!({ "version": "2.1.0", "runs": [part(json!([finding]))] }),
        json!({
            "kind": "combined",
            "version": VERSION,
            "dead_code": { "total_findings": 1 },
            "architecture": { "total_findings": 0 },
            "duplication": { "stats": { "clone_instances": 0 }, "findings": [] },
            "health": { "summary": { "files_analyzed": 1 }, "findings": [] },
            "workspace_diagnostics": [],
        }),
    )
}

#[test]
fn a_report_that_does_not_prove_the_run_is_no_pass() -> Fine {
    type Change = fn(&mut Value, &mut Value, &mut Value);
    let judge = |code: Option<i32>, change: Change| {
        let (mut listed, mut findings, mut facts) = reports();
        change(&mut listed, &mut findings, &mut facts);
        let answers = Answers {
            listed: &listed.to_string(),
            code,
            findings: &findings.to_string(),
            facts: &facts.to_string(),
        };
        read(
            &answers,
            &BTreeSet::from(["a.ts".to_owned()]),
            &BTreeSet::new(),
        )
    };
    assert_eq!(
        judge(Some(0), |_, _, _| ()),
        Ok(BTreeSet::from([place(
            "a.ts",
            Some(3),
            "fallow/unused-export"
        )]))
    );
    for code in [None, Some(1), Some(2), Some(101)] {
        assert!(judge(code, |_, _, _| ()).is_err(), "{code:?}");
    }
    let changes: [Change; 18] = [
        |_, _, facts| facts["kind"] = json!("health"),
        |_, _, facts| facts["version"] = json!("3.0.0"),
        |_, _, facts| facts["workspace_diagnostics"] = Value::Null,
        |_, _, facts| facts["health"]["findings"] = Value::Null,
        |_, _, facts| facts["duplication"]["findings"] = Value::Null,
        |listed, _, _| listed["files"] = json!(["a.ts", "b.ts"]),
        |listed, _, _| *listed = json!({}),
        |_, findings, _| *findings = json!("cut"),
        |_, findings, _| findings["version"] = json!("2.0.0"),
        |_, findings, _| findings["runs"] = json!([]),
        |_, findings, _| findings["runs"][0]["tool"]["driver"]["version"] = json!("3.0.0"),
        |_, findings, _| findings["runs"][0]["results"][0]["locations"] = json!([]),
        |_, findings, _| findings["runs"][0]["results"] = json!([]),
        |_, _, facts| facts["dead_code"]["total_findings"] = json!(2),
        |_, _, facts| facts["architecture"]["total_findings"] = json!(1),
        |_, _, facts| facts["duplication"]["stats"]["clone_instances"] = json!(2),
        |_, _, facts| {
            facts["health"]["findings"] = json!([{ "details": { "path": "a.ts", "name": "f", "line": 1, "cyclomatic": 30, "cognitive": 1 } }]);
        },
        |_, _, facts| {
            facts["workspace_diagnostics"] =
                json!([{ "path": "a.ts", "kind": "new-reason", "degrades_analysis": true }]);
        },
    ];
    for (number, change) in changes.into_iter().enumerate() {
        let outcome = judge(Some(0), change);
        assert!(outcome.is_err(), "{number}: {outcome:?}");
    }
    Ok(())
}

#[test]
fn a_function_over_one_limit_has_the_rule_of_that_limit() -> Fine {
    let index = fs::read_to_string(format!("{FIXTURE}/packages/shared/src/index.ts"))?;
    let used = "export { flat } from \"./flat\";\n";
    let branches: String = (0..21)
        .map(|n| format!("    case {n}:\n      return {};\n", n * n))
        .collect();
    let flat = format!(
        "export function flat(n: number): number {{\n  switch (n) {{\n{branches}    default:\n      return 0;\n  }}\n}}\n"
    );
    let project = Project::new(&[
        ("packages/shared/src/flat.ts", &flat),
        ("packages/shared/src/index.ts", &format!("{index}{used}")),
    ])?;
    assert_eq!(
        project.named()?,
        [place(
            "packages/shared/src/flat.ts",
            Some(1),
            "fallow/high-cyclomatic-complexity"
        )]
    );
    Ok(())
}

#[test]
fn a_deprecated_name_that_is_still_in_use_is_no_finding() -> Fine {
    let index = fs::read_to_string(format!("{FIXTURE}/packages/shared/src/index.ts"))?;
    let used = "import { older } from \"./older\";\nexport const newer = older() + 1;\n";
    let older = "/** @deprecated use newer */\nexport function older(): number {\n  return 1;\n}\n";
    let project = Project::new(&[
        ("packages/shared/src/older.ts", older),
        ("packages/shared/src/index.ts", &format!("{index}{used}")),
    ])?;
    assert_eq!(project.named()?, []);
    Ok(())
}

#[test]
fn a_copy_in_a_folder_with_the_name_of_an_output_is_named() -> Fine {
    let index = fs::read_to_string(format!("{FIXTURE}/packages/shared/src/index.ts"))?;
    let used = "export { one } from \"./out/one\";\nexport { two } from \"./build/two\";\n";
    let copies = [
        "packages/shared/src/build/two.ts",
        "packages/shared/src/out/one.ts",
    ];
    let project = Project::new(&[
        (copies[0], &long("two")),
        (copies[1], &long("one")),
        ("packages/shared/src/index.ts", &format!("{index}{used}")),
    ])?;
    let found = project.named()?;
    let named: Vec<&str> = found
        .iter()
        .filter(|one| one.2 == "fallow/code-duplication")
        .map(|one| one.0.as_str())
        .collect();
    assert_eq!(named, copies);
    Ok(())
}

#[test]
fn a_folder_of_a_skill_stops_no_run_and_another_dot_folder_is_read() -> Fine {
    let hidden = "// fallow-ignore-next-line\nexport const one = 1;\n";
    let older = (".hooks/hard-eng.py", "size = 1\n");
    let skill = ("packages/shared/.claude/skills/one/a.mjs", hidden);
    let hook = (".hooks/notify.mjs", hidden);
    assert_eq!(Project::new(&[skill, hook, older])?.named()?, []);
    for own in ["packages/shared/.claude/tools/a.mjs", ".hooks/notify.mjs"] {
        let named = Project::new(&[skill, (own, hidden)])?.named()?;
        assert!(!named.is_empty(), "{own}");
        assert!(named.iter().all(|(file, ..)| file == own), "{named:?}");
    }
    Ok(())
}

#[test]
fn a_function_at_a_limit_passes_and_one_over_it_is_named() -> Fine {
    let cases = |name: &str, branches: usize| {
        let lines: String = (1..branches)
            .map(|at| format!("    case {at}: return {};\n", at * 7))
            .collect();
        format!(
            "export function {name}(a: number): number {{\n  switch (a) {{\n{lines}  }}\n  return a;\n}}\n"
        )
    };
    let steps = |name: &str, points: usize| {
        let lines: String = (0..points)
            .map(|at| format!("  if (a === {at}) a += {};\n", at * 3))
            .collect();
        format!("export function {name}(a: number): number {{\n{lines}  return a;\n}}\n")
    };
    let index = fs::read_to_string(format!("{FIXTURE}/packages/shared/src/index.ts"))?;
    let used = "export { cases } from \"./cases\";\nexport { steps } from \"./steps\";\n";
    let of = |branches, points| -> Result<Named, Box<dyn Error>> {
        Project::new(&[
            ("packages/shared/src/cases.ts", &cases("cases", branches)),
            ("packages/shared/src/steps.ts", &steps("steps", points)),
            ("packages/shared/src/index.ts", &format!("{index}{used}")),
        ])?
        .named()
    };
    assert_eq!(of(20, 15)?.len(), 0);
    let over = of(21, 16)?;
    assert_eq!(over.len(), 2, "{over:?}");
    Ok(())
}

#[test]
fn a_package_that_the_settings_of_deno_name_is_listed_for_the_code_of_deno_alone() -> Fine {
    let uses = |names: &[&str]| {
        let lines = names.iter().enumerate();
        let imports: String = lines
            .clone()
            .map(|(n, name)| format!("import p{n} from \"{name}\";\n"))
            .collect();
        let used: String = lines
            .map(|(n, _)| format!("console.log(p{n});\n"))
            .collect();
        imports + &used
    };
    let one = uses(&["zod", "deep/part", "npm:direct@1.0.0", "nowhere"]);
    let own = uses(&["pointed", "zod"]);
    let part = uses(&["shared-lib", "part-lib"]);
    let mapped = uses(&["scoped-only", "zod"]);
    let web = uses(&["zod"]);
    let project = Project::new(&[
        (
            "supabase/functions/deno.json",
            r#"{ "imports": { "zod": "npm:zod@4.0.0", "deep/": "npm:/deep@1.0.0/" } }"#,
        ),
        ("supabase/functions/one/index.ts", &one),
        (
            "supabase/functions/own/deno.jsonc",
            "{ // the map stands beside it\n \"importMap\": \"./map.json\" }",
        ),
        (
            "supabase/functions/own/map.json",
            r#"{ "imports": { "pointed": "npm:pointed@1.0.0" } }"#,
        ),
        ("supabase/functions/own/index.ts", &own),
        (
            "jobs/deno.json",
            r#"{ "workspace": ["./part"], "imports": { "shared-lib": "npm:shared-lib@1.0.0" } }"#,
        ),
        (
            "jobs/part/deno.json",
            r#"{ "imports": { "part-lib": "npm:part-lib@1.0.0" } }"#,
        ),
        ("jobs/part/main.ts", &part),
        (
            "other/supabase/functions/import_map.json",
            r#"{ "scopes": { "./two/": { "scoped-only": "npm:scoped-only@1.0.0" } } }"#,
        ),
        ("other/supabase/functions/two/index.ts", &mapped),
        ("packages/shared/src/web.ts", &web),
    ])?;
    let rule = "fallow/unlisted-dependency";
    let named = project.named()?;
    let unlisted: Vec<_> = named.into_iter().filter(|place| place.2 == rule).collect();
    assert_eq!(
        unlisted,
        [
            place("other/supabase/functions/two/index.ts", Some(2), rule),
            place("packages/shared/src/web.ts", Some(1), rule),
            place("supabase/functions/one/index.ts", Some(4), rule),
            place("supabase/functions/own/index.ts", Some(2), rule),
        ]
    );
    Ok(())
}
