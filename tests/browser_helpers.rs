mod scratch;
mod support;
mod ws;

use std::error::Error;
use std::fs;
use support::write;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const FAKE: &str = "packages/shared/test/fake.ts";
const SPEC: &str = "packages/shared/e2e/save.spec.ts";
const HELPER: &str = "export function rowOf(name: string) {\n  return { name };\n}\n\nexport function pageAnswer(name: string) {\n  return `${name} is saved`;\n}\n";
const BROWSER_TEST: &str = "import { expect, test } from \"@playwright/test\";\nimport { pageAnswer } from \"../test/fake\";\n\ntest(\"saved\", async ({ page }) => {\n  await expect(page.getByText(pageAnswer(\"Ann\"))).toBeVisible();\n});\n";
const FREED: &str = "not judged by tests: browser tests use these helpers, and no report shows them, 1 changed file, first packages/shared/";

/// One helper for a unit test and a browser test. The files of `more` stand at the base too.
fn project(name: &str, more: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    let unit = "import { expect, test } from \"bun:test\";\nimport { rowOf } from \"../test/fake\";\n\ntest(\"row\", () => {\n  expect(rowOf(\"a\").name).toBe(\"a\");\n});\n";
    let browser =
        "{ \"name\": \"browser\", \"devDependencies\": { \"@playwright/test\": \"1.65.2\" } }\n";
    let files = [
        (FAKE, HELPER),
        ("packages/shared/src/row.test.ts", unit),
        (SPEC, BROWSER_TEST),
        ("tools/package.json", browser),
    ];
    for (file, body) in files.iter().chain(more) {
        write(&repo.root, file, body)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "helpers"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(repo)
}

fn change(repo: &Repo, file: &str, from: &str, to: &str) -> Fine {
    assert!(
        fs::read_to_string(repo.root.join(file))?.contains(from),
        "{file} holds no {from}"
    );
    repo.edit(file, |text| text.replace(from, to))
}

fn verified(repo: &Repo) -> Result<(bool, String), Box<dyn Error>> {
    let out = repo.run("verify")?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    Ok((out.status.success(), said))
}

fn passes(repo: &Repo, file: &str) -> Fine {
    let (is_good, said) = verified(repo)?;
    assert!(
        is_good && said.contains(&format!("{FREED}{file}")),
        "{said}"
    );
    Ok(())
}

fn is_refused(repo: &Repo, finding: &str) -> Fine {
    let (is_good, said) = verified(repo)?;
    assert!(!is_good && said.contains(finding), "{said}");
    assert!(!said.contains(FREED), "{said}");
    Ok(())
}

#[test]
fn a_helper_that_only_tests_use_and_a_browser_test_loads_owes_no_unit_test() -> Fine {
    let repo = project(
        "browser-helper",
        &[(
            "packages/shared/src/look.ts",
            "import type { Test } from \"@types/bun/test/fake\";\n\nexport type Look = Test;\n",
        )],
    )?;
    change(&repo, FAKE, "is saved", "was saved")?;
    repo.append(
        FAKE,
        "\nexport const more = (name: string) => name.trim();\n",
    )?;
    passes(&repo, "test/fake.ts")?;
    git(&repo.root, &["checkout", "-q", "--", "."])?;
    write(
        &repo.root,
        "packages/shared/test/session.ts",
        "import type { Page } from \"@playwright/test\";\n\nexport const wide = (page: Page) => page.evaluate(() => 1);\n",
    )?;
    is_refused(&repo, "test/session.ts:1 no test loads this file")?;
    let import = "import { pageAnswer } from \"../test/fake\";";
    let both = format!(
        "{import}\nimport {{ wide }} from \"../test/session\";\n\nexport const used = wide;"
    );
    change(&repo, SPEC, import, &both)?;
    passes(&repo, "test/session.ts")
}

#[test]
fn a_changed_browser_test_is_named_as_a_test_and_not_as_a_helper() -> Fine {
    let file = "packages/shared/e2e/save.e2e.ts";
    let repo = project("browser-test-itself", &[(file, BROWSER_TEST)])?;
    change(&repo, file, "Ann", "Bob")?;
    let (is_good, said) = verified(&repo)?;
    let line = format!(
        "not judged by tests: these files are browser tests, and no report shows them, 1 changed file, first {file}"
    );
    assert!(is_good && said.contains(&line), "{said}");
    assert!(!said.contains("use these helpers"), "{said}");
    Ok(())
}

#[test]
fn a_file_that_the_settings_of_the_browser_tests_start_owes_no_unit_test() -> Fine {
    let repo = project(
        "browser-start",
        &[(
            "packages/shared/test/playwright.config.ts",
            "export default { testDir: \"../e2e\", globalSetup: \"./start.ts\" };\n",
        )],
    )?;
    write(
        &repo.root,
        "packages/shared/test/start.ts",
        "export default function start() {\n  return 1;\n}\n",
    )?;
    passes(&repo, "test/start.ts")?;
    let ran = repo.records(&["js-test"])?;
    assert_eq!(ran.len(), 1, "the unit tests ran");
    Ok(())
}

#[test]
fn a_file_of_a_test_folder_that_the_product_uses_owes_its_test() -> Fine {
    let line = "test/fake.ts:6 no test reaches this line";
    let direct =
        "import { pageAnswer } from \"../test/fake\";\n\nexport const answer = pageAnswer;\n";
    let barrel = "import { pageAnswer } from \"../test\";\n\nexport const answer = pageAnswer;\n";
    let cases = [
        ("direct", direct, None),
        (
            "barrel",
            barrel,
            Some((
                "packages/shared/test/index.ts",
                "export * from \"./fake\";\n",
            )),
        ),
    ];
    for (name, body, more) in cases {
        let mut files = vec![("packages/shared/src/answer.ts", body)];
        files.extend(more);
        let repo = project(&format!("browser-product-{name}"), &files)?;
        change(&repo, FAKE, "is saved", "was saved")?;
        is_refused(&repo, line)?;
    }
    Ok(())
}

#[test]
fn a_file_that_the_package_hands_out_owes_its_test() -> Fine {
    let mut repo = project("browser-exports", &[])?;
    change(
        &repo,
        "packages/shared/package.json",
        "\".\": \"./src/index.ts\"",
        "\".\": \"./src/index.ts\", \"./fakes\": \"./test/fake.ts\"",
    )?;
    git(&repo.root, &["commit", "-q", "-a", "-m", "exports"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    change(&repo, FAKE, "is saved", "was saved")?;
    is_refused(&repo, "test/fake.ts:6 no test reaches this line")
}

#[test]
fn a_product_file_that_only_a_browser_test_loads_owes_its_test() -> Fine {
    let repo = project("browser-labels", &[])?;
    write(
        &repo.root,
        "packages/shared/src/label.ts",
        "export function label(name: string) {\n  return `Dear ${name}`;\n}\n",
    )?;
    let import = "import { pageAnswer } from \"../test/fake\";";
    let both = format!(
        "{import}\nimport {{ label }} from \"../src/label\";\n\nexport const used = label;"
    );
    change(&repo, SPEC, import, &both)?;
    is_refused(&repo, "src/label.ts:1 no test loads this file")
}

#[test]
fn a_browser_test_that_takes_using_as_a_name_is_read() -> Fine {
    let repo = project("browser-using", &[])?;
    let import = "import { pageAnswer } from \"../test/fake\";";
    let named = format!("{import}\n\nexport const used = (using: string) => pageAnswer(using);");
    change(&repo, SPEC, import, &named)?;
    git(&repo.root, &["commit", "-q", "-a", "-m", "using"])?;
    change(&repo, FAKE, "is saved", "was saved")?;
    passes(&repo, "test/fake.ts")
}

const STARTED: &str = "not judged by tests: tests name these scripts by their path to start them, and no report shows them, ";

#[test]
fn a_script_of_a_test_folder_that_a_test_names_by_its_path_owes_no_unit_test() -> Fine {
    let mut repo = ready("started-scripts")?;
    let manifest = |scripts: &str| {
        format!(
            "{{ \"name\": \"@fixture/shared\", \"version\": \"1.0.0\", \"private\": true, \"type\": \"module\", \"exports\": {{ \".\": \"./src/index.ts\" }}, \"scripts\": {{ \"test\": \"bun test\", {scripts} }} }}\n"
        )
    };
    let start = "import { expect, test } from \"bun:test\";\n\n// node tests/npm/lone.cjs\nconst NAMED = [\n  `${import.meta.dir}/../tests/npm/tool.cjs`,\n  \"tests/npm/lone.json\",\n  \"other/tests/npm/lone.cjs\",\n  \"tests/npm/lone.cjs.map\",\n];\n\ntest(\"named\", () => {\n  expect(NAMED.length).toBe(4);\n});\n";
    let files = [
        (
            "packages/shared/tests/npm/tool.cjs",
            "const { said } = require(\"./support.cjs\");\nconsole.log(said());\n",
        ),
        (
            "packages/shared/tests/npm/support.cjs",
            "exports.said = () => \"a\";\n",
        ),
        ("packages/shared/tests/npm/lone.cjs", "console.log(1);\n"),
        (
            "packages/shared/src/paths.ts",
            "export const LONE = \"tests/npm/lone.cjs\";\n",
        ),
        ("packages/shared/src/start.test.ts", start),
        (
            "packages/shared/package.json",
            &manifest("\"build\": \"node tests/npm/lone.cjs\""),
        ),
    ];
    for (file, body) in files {
        write(&repo.root, file, body)?;
    }
    let commit = |repo: &mut Repo| -> Fine {
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-q", "-m", "scripts"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        Ok(())
    };
    commit(&mut repo)?;
    let undo = |repo: &Repo| git(&repo.root, &["checkout", "-q", "--", "."]);
    let is_freed = |repo: &Repo, files: &str| -> Fine {
        let (is_good, said) = verified(repo)?;
        assert!(
            is_good && said.contains(&format!("{STARTED}{files}")),
            "{said}"
        );
        Ok(())
    };
    let is_owed = |repo: &Repo, finding: &str| -> Fine {
        let (is_good, said) = verified(repo)?;
        assert!(!is_good && said.contains(finding), "{said}");
        assert!(!said.contains(STARTED), "{said}");
        Ok(())
    };
    change(
        &repo,
        "packages/shared/tests/npm/tool.cjs",
        "said());",
        "said(), 2);",
    )?;
    change(
        &repo,
        "packages/shared/tests/npm/support.cjs",
        "\"a\"",
        "\"b\"",
    )?;
    is_freed(
        &repo,
        "2 changed files, first packages/shared/tests/npm/support.cjs",
    )?;
    undo(&repo)?;
    change(&repo, "packages/shared/tests/npm/lone.cjs", "(1)", "(2)")?;
    is_owed(&repo, "tests/npm/lone.cjs:1 no test loads this file")?;
    undo(&repo)?;

    let loaded = manifest("\"test:npm\": \"bun test --preload ./tests/npm/lone.cjs\"");
    write(&repo.root, "packages/shared/package.json", &loaded)?;
    commit(&mut repo)?;
    change(&repo, "packages/shared/tests/npm/lone.cjs", "(1)", "(2)")?;
    is_owed(&repo, "tests/npm/lone.cjs:1 no test loads this file")?;
    undo(&repo)?;

    let named = manifest("\"test:npm\": \"node ./tests/npm/lone.cjs\"");
    write(&repo.root, "packages/shared/package.json", &named)?;
    commit(&mut repo)?;
    change(&repo, "packages/shared/tests/npm/lone.cjs", "(1)", "(2)")?;
    is_freed(
        &repo,
        "1 changed file, first packages/shared/tests/npm/lone.cjs",
    )?;
    undo(&repo)?;

    repo.edit("packages/shared/src/start.test.ts", |text| {
        format!("import \"../tests/npm/support.cjs\";\n{text}")
    })?;
    commit(&mut repo)?;
    repo.append(
        "packages/shared/tests/npm/support.cjs",
        "exports.more = () => {\n  return 1;\n};\n",
    )?;
    is_owed(&repo, "tests/npm/support.cjs:3 no test reaches this line")?;
    undo(&repo)?;

    let used = "import \"../tests/npm/lone.cjs\";\n";
    write(&repo.root, "packages/shared/src/used.ts", used)?;
    commit(&mut repo)?;
    change(&repo, "packages/shared/tests/npm/lone.cjs", "(1)", "(2)")?;
    is_owed(&repo, "tests/npm/lone.cjs:1 no test loads this file")
}
