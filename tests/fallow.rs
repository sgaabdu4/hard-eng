//! Runs the pinned Fallow on copies of the workspace fixture with one planted fault for each case.
mod support;

use hard_eng::fallow::{Answers, VERSION, read, run};
use hard_eng::report::Outcome;
use hard_eng::tools;
use hard_eng::work::TempFolder;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use support::write;

type Fine = Result<(), Box<dyn Error>>;
type Named = Vec<(String, Option<u32>, String)>;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ts-workspace");
const LONELY: &str = "packages/shared/src/lonely.ts";

fn tool() -> Result<PathBuf, Box<dyn Error>> {
    let data = match std::env::var_os("HARD_ENG_TEST_DATA_HOME") {
        Some(home) => PathBuf::from(home).join("hard-eng"),
        None => tools::data_dir_from_env()?,
    };
    let platform = tools::platform().ok_or("no platform")?;
    Ok(tools::binary_path(
        &tools::embedded_lock()?,
        "fallow",
        platform,
        &data,
    )?)
}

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

    fn outcome(&self) -> Result<Outcome, Box<dyn Error>> {
        let root = self.folder.path();
        let mut all = BTreeSet::new();
        sources(root, root, &mut all)?;
        Ok(run(
            &tool()?,
            root,
            &all,
            &self.generated,
            |mut command| command.output(),
        )?)
    }

    fn named(&self) -> Result<Named, Box<dyn Error>> {
        named(self.outcome()?)
    }
}

fn named(outcome: Outcome) -> Result<Named, Box<dyn Error>> {
    match outcome {
        Outcome::Pass => Ok(Vec::new()),
        Outcome::Findings { count, locations } => {
            assert_eq!(count, locations.len());
            let places = locations.into_iter();
            Ok(places
                .map(|one| (one.file, one.line, one.rule.unwrap_or_default()))
                .collect())
        }
        Outcome::Invalid(why) => Err(why.into()),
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
    assert_eq!(Project::new(&[])?.outcome()?, Outcome::Pass);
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
fn a_copy_in_a_generated_file_is_no_finding() -> Fine {
    let mut project = Project::new(&[
        ("packages/shared/src/one.ts", &long("one")),
        ("packages/shared/src/two.ts", &long("two")),
    ])?;
    let copies = |found: Named| {
        let rules = found
            .into_iter()
            .filter(|one| one.2 == "fallow/code-duplication");
        rules.map(|one| one.0).collect::<Vec<_>>()
    };
    let both = ["packages/shared/src/one.ts", "packages/shared/src/two.ts"];
    assert_eq!(copies(project.named()?), both);
    project.generated.insert(both[0].to_owned());
    assert_eq!(copies(project.named()?), both[1..]);
    Ok(())
}

#[test]
fn no_file_of_the_project_hides_a_finding_in_silence() -> Fine {
    let off = r#"{"rules":{"unused-files":"off"},"ignorePatterns":["**"],"entry":["**"]}"#;
    let plugin = r#"{"name":"x","detection":{"type":"fileExists","pattern":"package.json"},"entryPoints":["**/*.ts"]}"#;
    let lonely = "export const lonely = 1;\n";
    let kept = place(LONELY, None, "fallow/unused-file");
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
    ] {
        let found = Project::new(&[(LONELY, lonely), (path, text)])?.named()?;
        assert!(
            found.contains(&wanted),
            "{path}: no {wanted:?} in {found:?}"
        );
    }
    let harmless = Project::new(&[(".ignore", "*.log\n")])?;
    assert_eq!(harmless.outcome()?, Outcome::Pass);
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

fn reports() -> (Value, Value, Value) {
    let part = |results: Value| json!({ "tool": { "driver": { "name": "fallow", "version": VERSION } }, "results": results });
    let finding = json!({ "ruleId": "fallow/unused-export", "locations": [{ "physicalLocation": {
        "artifactLocation": { "uri": "a.ts" }, "region": { "startLine": 3 } } }] });
    (
        json!({ "files": ["a.ts"] }),
        json!({ "version": "2.1.0", "runs": [part(json!([finding]))] }),
        json!({
            "check": { "total_issues": 1 },
            "dupes": { "stats": { "clone_instances": 0 } },
            "health": { "summary": { "files_analyzed": 1 } },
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
        named(judge(Some(0), |_, _, _| ()))?,
        [place("a.ts", Some(3), "fallow/unused-export")]
    );
    for code in [None, Some(1), Some(2), Some(101)] {
        assert!(
            matches!(judge(code, |_, _, _| ()), Outcome::Invalid(_)),
            "{code:?}"
        );
    }
    let changes: [Change; 12] = [
        |listed, _, _| listed["files"] = json!(["a.ts", "b.ts"]),
        |listed, _, _| *listed = json!({}),
        |_, findings, _| *findings = json!("cut"),
        |_, findings, _| findings["version"] = json!("2.0.0"),
        |_, findings, _| findings["runs"] = json!([]),
        |_, findings, _| findings["runs"][0]["tool"]["driver"]["version"] = json!("3.0.0"),
        |_, findings, _| findings["runs"][0]["results"][0]["locations"] = json!([]),
        |_, findings, _| findings["runs"][0]["results"] = json!([]),
        |_, _, facts| facts["check"]["total_issues"] = json!(2),
        |_, _, facts| facts["dupes"]["stats"]["clone_instances"] = json!(2),
        |_, _, facts| facts["health"]["findings"] = json!([{}]),
        |_, _, facts| {
            facts["workspace_diagnostics"] =
                json!([{ "path": "a.ts", "kind": "new-reason", "degrades_analysis": true }]);
        },
    ];
    for (number, change) in changes.into_iter().enumerate() {
        let outcome = judge(Some(0), change);
        assert!(
            matches!(outcome, Outcome::Invalid(_)),
            "{number}: {outcome:?}"
        );
    }
    Ok(())
}
