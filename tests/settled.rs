mod scratch;
mod ws;
use hard_eng::jobs;
use hard_eng::record::Evidence;
use std::error::Error;
use std::fs;
use std::path::Path;

type Fine = Result<(), Box<dyn Error>>;
const ALL: &str = "6 passed here, 0 failed, 0 owed";
const APP: &str = "packages/app-one";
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
    let bun = hard_eng::work::absolute(&ws::command::bun_dir()?.join("1.5.0/bun"))?;
    let app = repo.root.join(APP);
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

#[test]
fn no_reviewed_settings_input_settles_a_job_wrongly() -> Fine {
    let mut wrong = Vec::new();
    for group in rows().chunks(4) {
        std::thread::scope(|scope| {
            let runs: Vec<_> = group
                .iter()
                .map(|row| {
                    let run = scope.spawn(|| run_row(row).map_err(|error| error.to_string()));
                    (row.name, run)
                })
                .collect();
            for (name, run) in runs {
                match run.join() {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => wrong.push(format!("{name}: {error}")),
                    Err(_) => wrong.push(format!("{name}: panic")),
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
