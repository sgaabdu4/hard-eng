mod scratch;
mod ws;

use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const STATES: &str =
    "export type Phase =\n  | \"asked\"\n  | \"reading\"\n  | \"split\"\n  | \"done\";\n";
const PHASES: &str =
    "const PHASES = [\"done\", \"asked\", \"reading\", \"split\"] as const;\nexport { PHASES };\n";

fn put(repo: &Repo, path: &str, body: &str) -> Fine {
    let file = repo.root.join(path);
    fs::create_dir_all(file.parent().ok_or("no folder")?)?;
    fs::write(file, body)?;
    Ok(())
}

fn based(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    for (path, body) in files {
        put(&repo, path, body)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base", "--allow-empty"])?;
    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(Repo { base, ..repo })
}

/// The findings of the rule, without what follows the place of the other list.
fn found(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert!(said.contains("run hard-eng verify"), "{said}");
    let lines = said.lines().filter(|line| line.contains(" same-list: "));
    Ok(lines
        .map(|line| line.split(". Keep").next().unwrap_or(line).to_owned())
        .collect())
}

#[test]
fn a_list_of_states_that_stands_in_another_file_of_the_package_is_stopped() -> Fine {
    let dart = "const _kinds = ['late', 'next', 'today', 'done'];\n";
    let python = "KINDS = frozenset({\"late\", \"next\", \"today\", \"done\"})\n";
    let repo = based(
        "twin-new",
        &[
            ("src/state.ts", STATES),
            ("app/pubspec.yaml", "name: app\n"),
            ("app/lib/a.dart", dart),
            ("tool/pyproject.toml", "[project]\nname = \"tool\"\n"),
            ("tool/a.py", python),
        ],
    )?;
    put(&repo, "src/parse.ts", PHASES)?;
    put(
        &repo,
        "app/lib/b.dart",
        "class Tabs {\n  static const all = <String>{'done', 'late', 'next', 'today'};\n}\n",
    )?;
    put(
        &repo,
        "tool/b.py",
        "from typing import Literal\n\nKind = Literal[\"done\", \"late\", \"next\", \"today\"]\n",
    )?;
    let mut found = found(&repo)?;
    found.sort();
    assert_eq!(
        found,
        [
            "app/lib/b.dart:2 same-list: all holds the same 4 words as _kinds in line 1 of app/lib/a.dart",
            "src/parse.ts:1 same-list: PHASES holds the same 4 words as Phase in line 2 of src/state.ts",
            "tool/b.py:3 same-list: Kind holds the same 4 words as KINDS in line 1 of tool/a.py",
        ]
    );
    Ok(())
}

#[test]
fn each_usual_way_to_write_a_list_is_read() -> Fine {
    let words = "'late', 'next', 'today', 'done'";
    let forms = [
        (
            "a.ts",
            format!("export const A = Object.freeze([{words}]);\n"),
        ),
        (
            "b.ts",
            format!("export class B {{\n  static readonly all = [{words}];\n}}\n"),
        ),
        ("c.ts", format!("export default [{words}];\n")),
        ("d.ts", format!("export const D = <const>[{words}];\n")),
        (
            "f.py",
            format!("import typing\n\nF = typing.Literal[{words}]\n"),
        ),
        (
            "g.dart",
            format!("class G {{\n  final all = [{words}];\n}}\n"),
        ),
    ];
    let base = [
        ("src/z.ts", format!("export const Z = [{words}];\n")),
        ("src/z.py", format!("Z = [{words}]\n")),
        ("src/z.dart", format!("const z = [{words}];\n")),
    ];
    let base = base.each_ref().map(|(path, body)| (*path, body.as_str()));
    let repo = based("twin-forms", &base)?;
    for (name, body) in &forms {
        let path = format!("src/{name}");
        put(&repo, &path, body)?;
        let found = found(&repo)?;
        assert!(
            found.len() == 1 && found[0].starts_with(&path),
            "{name} {found:?}"
        );
        assert!(!found[0].contains(": holds"), "{found:?}");
        fs::remove_file(repo.root.join(&path))?;
    }
    Ok(())
}

#[test]
fn a_package_in_a_new_folder_brings_no_copy_and_python_gives_on_the_same_names() -> Fine {
    let names = "__all__ = [\"Alpha\", \"Beta\", \"Gamma\", \"Delta\"]\n\n\nclass Row:\n    __slots__ = (\"ident\", \"name\", \"price\", \"count\")\n";
    let repo = based(
        "twin-moved",
        &[
            (
                "app/package.json",
                "{ \"name\": \"app\", \"private\": true }\n",
            ),
            ("app/state.ts", STATES),
            ("app/parse.ts", PHASES),
            ("src/a.py", names),
        ],
    )?;
    fs::create_dir_all(repo.root.join("apps"))?;
    git(&repo.root, &["mv", "app", "apps/web"])?;
    put(&repo, "src/b.py", names)?;
    let found = found(&repo)?;
    assert!(found.is_empty(), "{found:?}");
    Ok(())
}

#[test]
fn a_list_that_stood_twice_before_is_old() -> Fine {
    let repo = based(
        "twin-old",
        &[("src/state.ts", STATES), ("src/parse.ts", PHASES)],
    )?;
    for (path, one, two) in [
        ("src/state.ts", "| \"done\"", "| \"late\"\n  | \"done\""),
        ("src/parse.ts", "\"done\"", "\"late\", \"done\""),
    ] {
        repo.edit(path, |text| text.replace(one, two))?;
    }
    assert!(found(&repo)?.is_empty(), "both grew");
    let days = "[\"late\", \"next\", \"today\", \"done\"]";
    let two = format!(
        "export class A {{\n  static readonly all = [\"one\", \"two\", \"three\", \"four\"];\n}}\nexport class B {{\n  static readonly all = {days};\n}}\n"
    );
    let repo = based(
        "twin-classes",
        &[
            ("src/a.ts", &two),
            ("src/b.ts", &format!("export const DAYS = {days};\n")),
        ],
    )?;
    for path in ["src/a.ts", "src/b.ts"] {
        repo.edit(path, |text| text.replace("\"done\"", "\"done\", \"gone\""))?;
    }
    assert!(
        found(&repo)?.is_empty(),
        "both grew, beside a list of the same name"
    );
    let repo = based(
        "twin-renamed",
        &[("src/state.ts", STATES), ("src/parse.ts", PHASES)],
    )?;
    fs::remove_file(repo.root.join("src/parse.ts"))?;
    put(&repo, "src/read.ts", PHASES)?;
    assert!(found(&repo)?.is_empty(), "one has a new name");
    Ok(())
}

#[test]
fn an_equal_list_in_a_test_in_another_package_or_of_three_words_is_none() -> Fine {
    let three = "export const ANSWERS = [\"yes\", \"no\", \"unclear\"];\n";
    let repo = based(
        "twin-none",
        &[
            ("src/state.ts", STATES),
            ("src/answers.ts", three),
            (
                "lib/package.json",
                "{ \"name\": \"lib\", \"private\": true }\n",
            ),
        ],
    )?;
    put(&repo, "src/parse.test.ts", PHASES)?;
    put(&repo, "lib/parse.ts", PHASES)?;
    repo.append("src/answers.ts", "export const more = 1;\n")?;
    put(&repo, "src/more.ts", three)?;
    put(
        &repo,
        "src/call.ts",
        "export const picked = pick([\"asked\", \"reading\", \"split\", \"done\"]);\ndeclare function pick(from: string[]): string;\n",
    )?;
    let found = found(&repo)?;
    assert!(found.is_empty(), "{found:?}");
    let records = repo.records(&["own-rules"])?;
    let result = records.get("own-rules").map(|record| &record.result);
    assert_eq!(result, Some(&Outcome::Success));
    Ok(())
}
