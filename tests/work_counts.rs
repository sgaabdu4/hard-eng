mod scratch;
mod ws;

use std::error::Error;
use std::fs;
use ws::{Repo, git, ready, text};

type Tested = Result<(), Box<dyn Error>>;

/// How many programs beside Git `check` and then `verify` start after each kind of change.
/// The number is exact, so a gain stays too. A higher one makes every task slower, so it needs a reason.
const MOST: [(&str, [usize; 2]); 6] = [
    ("a code edit", [10, 3]),
    ("nothing new", [0, 0]),
    ("a test edit", [8, 3]),
    ("a README line", [8, 3]),
    ("a new plan", [9, 3]),
    ("a tsconfig edit", [9, 3]),
];

const FILES: usize = 160;

const PLAN: &str = r#"{"schema_version":1,"outcome":"The total is right","scope":"shared","undo":"revert","criteria":[{"id":"total","text":"The total adds","proof":{"kind":"test","file":"packages/shared/src/work.test.ts","test":"adds"}}]}"#;

fn change(repo: &Repo, kind: &str) -> Tested {
    let code = "packages/shared/src/work.ts";
    let test = "packages/shared/src/work.test.ts";
    match kind {
        "a code edit" => {
            let body = "export function work(): number {\n  return 1;\n}\n\nexport function added(a: number, b: number): number {\n  return a + b;\n}\n";
            let asks = "import { expect, test } from \"bun:test\";\nimport { added } from \"./work\";\n\ntest(\"adds\", () => {\n  expect(added(2, 3)).toBe(5);\n});\n";
            fs::write(repo.root.join(code), body)?;
            fs::write(repo.root.join(test), asks)?;
        }
        "a test edit" => repo.append(
            test,
            "\ntest(\"adds nothing\", () => {\n  expect(added(2, 0)).toBe(2);\n});\n",
        )?,
        "a README line" => fs::write(repo.root.join("README.md"), "# Shop\n")?,
        "a new plan" => {
            let folder = repo.root.join("features/total");
            fs::create_dir_all(&folder)?;
            fs::write(folder.join("criteria.json"), PLAN)?;
        }
        "a tsconfig edit" => {
            let folder = repo.root.join("environments");
            fs::create_dir_all(&folder)?;
            let live = "{\"sentry\": {\"dsn\": \"https://abc@o1.ingest.sentry.io/1\", \"environment\": \"production\"}}\n";
            fs::write(folder.join("production.json"), live)?;
            let local = "{\"sentry\": {\"dsn\": null, \"environment\": \"local\"}}\n";
            fs::write(folder.join("local.json"), local)?;
            fs::write(
                repo.root.join("packages/shared/tsconfig.json"),
                "{\n  \"extends\": \"../../tsconfig.base.json\",\n  \"compilerOptions\": { \"paths\": { \"@site\": [\"../../environments/local.json\"] } },\n  \"include\": [\"src\"]\n}\n",
            )?;
        }
        _ => {}
    }
    Ok(())
}

/// The small project has too few tests to be started in groups. Here all of them use one file, so an edit of it reaches each.
fn grow(repo: &mut Repo) -> Tested {
    let source = "packages/shared/src";
    fs::write(
        repo.root.join(source).join("work.ts"),
        "export function work(): number {\n  return 1;\n}\n",
    )?;
    for number in 0..FILES {
        let test = format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ work }} from \"./work\";\n\ntest(\"work {number}\", () => {{\n  expect(work() + {number}).toBe({});\n}});\n",
            number + 1
        );
        fs::write(
            repo.root.join(source).join(format!("many{number}.test.ts")),
            test,
        )?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "many tests"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

/// The programs that one passing command starts.
fn starts(repo: &Repo, command: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let list = repo.root.with_file_name("starts");
    fs::write(&list, "")?;
    let path = hard_eng::git::path_text(&list)?;
    let out = repo.run_with_env(command, &[("HARD_ENG_TEST_STARTS", path)])?;
    let said = text(&out.stdout) + &text(&out.stderr);
    if !out.status.success() {
        return Err(format!("{command}: {said}").into());
    }
    Ok(fs::read_to_string(&list)?
        .lines()
        .map(str::to_owned)
        .collect())
}

fn other_work(kind: &str, command: &str, started: &[String], most: usize) -> Option<String> {
    let count = started.len();
    (count != most).then(|| {
        format!(
            "`{command}` after {kind} starts {count} programs, and MOST says {most}: {}",
            started.join(" ")
        )
    })
}

#[test]
fn check_and_verify_start_only_the_programs_of_their_limit_after_each_kind_of_change() -> Tested {
    let mut repo = ready("work-counts")?;
    grow(&mut repo)?;
    let mut wrong = Vec::new();
    for (kind, most) in MOST {
        change(&repo, kind)?;
        if repo.records.exists() {
            fs::remove_dir_all(&repo.records)?;
        }
        for (command, most) in ["check", "verify"].into_iter().zip(most) {
            let started = starts(&repo, command)?;
            wrong.extend(other_work(kind, command, &started, most));
        }
        assert!(
            repo.records(&["js-test"])?.contains_key("js-test"),
            "{kind}"
        );
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // A project without its results starts each program again, as a change that loses them would.
    fs::remove_dir_all(repo.xdg.join("hard-eng/store"))?;
    let started = starts(&repo, "verify")?;
    let said = other_work("nothing new", "verify", &started, 0).unwrap_or_default();
    assert!(
        said.contains("MOST says 0: ") && said.contains("bun"),
        "{said}"
    );
    assert!(repo.run("verify")?.status.success());
    Ok(())
}
