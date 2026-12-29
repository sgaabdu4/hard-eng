//! The code that Deno runs: its types, its tests and the tested lines, beside a JavaScript package and with none.

mod command;
mod language_repo;
mod scratch;
mod support;

use language_repo::{Repo, git, has, project, said, workflow};
use std::error::Error;
use std::fs;
use std::path::Path;
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const PAY: &str = "supabase/functions/pay/index.ts";
const PRICE: &str = "supabase/functions/_shared/price.ts";
const TEST: &str = "supabase/functions/pay/index_test.ts";
const PAY_TEXT: &str = "import { price } from \"../_shared/price.ts\";\nimport { fee } from \"fees\";\n\nexport function pay(count: number): number {\n  return price(count) + fee;\n}\n";
const PRICE_TEXT: &str = "export function price(count: number): number {\n  return count * 2;\n}\n";
const TEST_TEXT: &str = "import { pay } from \"./index.ts\";\n\nDeno.test(\"two cost five\", () => {\n  if (pay(2) !== 5) {\n    throw new Error(`it is ${pay(2)}`);\n  }\n});\n";

/// One function with its own settings, and code that it shares.
fn shop(name: &str, more: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let files = [
        (
            "supabase/functions/pay/deno.json",
            "{ \"imports\": { \"fees\": \"./fees.ts\" } }\n",
        ),
        ("supabase/functions/pay/fees.ts", "export const fee = 1;\n"),
        (PAY, PAY_TEXT),
        (PRICE, PRICE_TEXT),
        (TEST, TEST_TEXT),
    ];
    project(name, &[&files, more].concat())
}

fn passes(repo: &Repo, command: &str) -> Tested {
    let heard = said(repo, command, 0)?;
    has(&heard, &["0 failed"]);
    assert!(!heard.contains("not judged by"), "{heard}");
    Ok(())
}

#[test]
fn a_wrong_type_is_stopped_and_a_right_one_is_not() -> Tested {
    let repo = shop("deno-types", &[])?;
    let more = "\nexport function tax(count: number): number {\n  return price(count);\n}\n";
    write(&repo.root, PAY, &format!("{PAY_TEXT}{more}"))?;
    let heard = said(&repo, "check", 0)?;
    assert!(!heard.contains("not judged by"), "{heard}");
    let wrong = more.replace("price(count)", "price(\"2\")");
    write(&repo.root, PAY, &format!("{PAY_TEXT}{wrong}"))?;
    has(
        &said(&repo, "check", 1)?,
        &["supabase/functions/pay/index.ts:9 ts2345", "(deno-types)"],
    );
    Ok(())
}

#[test]
fn a_change_of_shared_code_reaches_the_function_that_imports_it() -> Tested {
    let repo = shop("deno-shared", &[])?;
    write(
        &repo.root,
        PRICE,
        &PRICE_TEXT.replace("count: number", "count: string"),
    )?;
    has(
        &said(&repo, "check", 1)?,
        &[
            "supabase/functions/pay/index.ts:5 ts2345",
            "price.ts:2 ts2362",
        ],
    );
    write(&repo.root, PRICE, &PRICE_TEXT.replace("* 2", "* 3"))?;
    has(
        &said(&repo, "verify", 1)?,
        &["index_test.ts:3 test-failed: two cost five", "it is 7"],
    );
    Ok(())
}

#[test]
fn an_old_fault_stays_and_no_setting_hides_a_new_one() -> Tested {
    let wrong = "export const wrong: number = \"a\";\n";
    let repo = shop("deno-old", &[("supabase/functions/pay/old.ts", wrong)])?;
    let old = format!("// It was here before.\n{wrong}");
    write(&repo.root, "supabase/functions/pay/old.ts", &old)?;
    has(
        &said(&repo, "check", 0)?,
        &["deno-types: 1 old finding", "old.ts:2 ts2322"],
    );
    write(&repo.root, "supabase/functions/pay/new.ts", wrong)?;
    write(
        &repo.root,
        "supabase/functions/pay/deno.json",
        "{ \"exclude\": [\"new.ts\"], \"compilerOptions\": { \"strict\": false }, \"imports\": { \"fees\": \"./fees.ts\" } }\n",
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["new.ts:1 ts2322", "deno.json strict-off: strict is off"],
    );
    Ok(())
}

#[test]
fn functions_with_no_settings_of_deno_are_judged_too() -> Tested {
    let hello = "Deno.serve(() => new Response(\"hello\"));\n";
    let repo = project(
        "deno-plain",
        &[("supabase/functions/hello/index.ts", hello)],
    )?;
    write(
        &repo.root,
        "supabase/functions/hello/index.ts",
        "Deno.serve(() => \"hello\");\n",
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["supabase/functions/hello/index.ts:1 ts2769"],
    );
    Ok(())
}

#[test]
fn an_import_that_leads_nowhere_and_broken_settings_are_told() -> Tested {
    let repo = shop("deno-broken", &[])?;
    fs::remove_file(repo.root.join(PRICE))?;
    has(
        &said(&repo, "check", 1)?,
        &["supabase/functions/pay/index.ts:1"],
    );
    write(&repo.root, PRICE, PRICE_TEXT)?;
    write(
        &repo.root,
        "supabase/functions/pay/deno.json",
        "{ \"imports\": \n",
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["supabase/functions/pay/deno.json cannot be read"],
    );
    Ok(())
}

#[test]
fn a_new_line_needs_a_test_that_reaches_it() -> Tested {
    let repo = shop("deno-lines", &[])?;
    let more = "\nexport function half(count: number): number {\n  return count / 2;\n}\n";
    write(&repo.root, PRICE, &format!("{PRICE_TEXT}{more}"))?;
    has(
        &said(&repo, "verify", 1)?,
        &["_shared/price.ts:6 not-covered: no test reaches this line"],
    );
    write(
        &repo.root,
        "supabase/functions/pay/lone.ts",
        "export const lone = 1;\n",
    )?;
    let test = format!(
        "import {{ half }} from \"../_shared/price.ts\";\n{TEST_TEXT}\nDeno.test(\"half of four\", () => {{\n  if (half(4) !== 2) {{\n    throw new Error(\"no half\");\n  }}\n}});\n"
    );
    write(&repo.root, TEST, &test)?;
    has(
        &said(&repo, "verify", 1)?,
        &["pay/lone.ts:1 not-covered: no test loads this file"],
    );
    fs::remove_file(repo.root.join("supabase/functions/pay/lone.ts"))?;
    passes(&repo, "verify")
}

fn files_below(folder: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(files_below(&path)?);
        } else {
            found.push(path.to_str().ok_or("no name")?.to_owned());
        }
    }
    Ok(found)
}

/// #2055: the raw cover of each run stayed in the records, thousands of files that nobody read again.
#[test]
fn a_run_keeps_its_report_and_no_raw_cover() -> Tested {
    let repo = shop("deno-kept", &[])?;
    let temp = repo.data.with_file_name("temp");
    fs::create_dir(&temp)?;
    for (count, code) in [("3", 1), ("2", 0)] {
        write(&repo.root, PRICE, &PRICE_TEXT.replace('2', count))?;
        write(&repo.root, TEST, &format!("{TEST_TEXT}// {count}\n"))?;
        let out = command::program()?
            .args(["verify", "--base", &repo.base])
            .env("XDG_DATA_HOME", &repo.data)
            .env("TMPDIR", &temp)
            .current_dir(&repo.root)
            .output()?;
        assert_eq!(out.status.code(), Some(code), "{out:?}");
    }
    let kept = files_below(&repo.data.join("hard-eng/records"))?;
    let of_deno: Vec<&str> = kept
        .iter()
        .filter_map(|path| path.split_once("/deno-test-0/"))
        .map(|(_, name)| name)
        .collect();
    let of = |name: &str| of_deno.iter().filter(|one| **one == name).count();
    assert_eq!((of("junit.xml"), of("output.txt")), (2, 2), "{of_deno:?}");
    assert_eq!(of_deno.len(), 4, "{of_deno:?}");
    let left = files_below(&temp)?;
    assert!(!left.iter().any(|path| path.contains("cover")), "{left:?}");
    Ok(())
}

#[test]
fn a_test_that_is_switched_off_left_out_or_lost_is_told() -> Tested {
    let repo = shop("deno-off", &[])?;
    write(
        &repo.root,
        TEST,
        &TEST_TEXT.replace("Deno.test(", "Deno.test.ignore("),
    )?;
    has(
        &said(&repo, "verify", 1)?,
        &["index_test.ts:3 test-skipped"],
    );
    write(&repo.root, TEST, "import \"./index.ts\";\n")?;
    has(&said(&repo, "verify", 1)?, &["index_test.ts test-not-run"]);
    write(&repo.root, TEST, "import \"./none.ts\";\n")?;
    has(&said(&repo, "verify", 1)?, &["index_test.ts:1 not-loaded"]);
    fs::remove_file(repo.root.join(TEST))?;
    has(&said(&repo, "verify", 1)?, &["index_test.ts test-lost"]);
    Ok(())
}

#[test]
fn a_test_gets_only_the_rights_that_the_project_names() -> Tested {
    let settings = "{ \"tasks\": { \"test\": \"deno test --allow-read\" }, \"imports\": { \"fees\": \"./fees.ts\" } }\n";
    let repo = shop("deno-rights", &[])?;
    let reads =
        format!("{TEST_TEXT}\nDeno.test(\"the home\", () => {{\n  Deno.env.get(\"HOME\");\n}});\n");
    write(&repo.root, TEST, &reads)?;
    passes(&repo, "verify")?;
    write(&repo.root, "supabase/functions/pay/deno.json", settings)?;
    has(&said(&repo, "verify", 1)?, &["test-failed: the home"]);
    Ok(())
}

#[test]
fn a_package_of_javascript_around_the_functions_leaves_them_to_deno() -> Tested {
    let repo = shop(
        "deno-package",
        &[
            (
                "package.json",
                "{ \"name\": \"shop\", \"private\": true }\n",
            ),
            (
                "bun.lock",
                "{\n  \"lockfileVersion\": 1,\n  \"configVersion\": 1,\n  \"workspaces\": {\n    \"\": {\n      \"name\": \"shop\",\n    },\n  },\n  \"packages\": {}\n}\n",
            ),
            (
                ".github/workflows/ci.yml",
                &workflow("run: echo", "ubuntu-24.04"),
            ),
            (
                "tsconfig.json",
                "{ \"compilerOptions\": { \"strict\": true, \"checkJs\": true, \"noEmit\": true, \"types\": [], \"module\": \"preserve\", \"allowImportingTsExtensions\": true }, \"include\": [\"src\"] }\n",
            ),
            ("src/two.ts", "export const two = 2;\n"),
            (
                "src/two.test.ts",
                "import { two } from \"./two.ts\";\n\nif (two !== 2) {\n  throw new Error(\"two\");\n}\n",
            ),
        ],
    )?;
    write(
        &repo.root,
        PRICE,
        &PRICE_TEXT.replace("count * 2", "count + count"),
    )?;
    git(&repo.root, &["add", "-A"])?;
    let heard = said(&repo, "check", 0)?;
    assert!(!heard.contains("compiled set"), "{heard}");
    let heard = language_repo::run(&repo, "verify")?;
    let heard = String::from_utf8([heard.stdout, heard.stderr].concat())?;
    assert!(!heard.contains("index_test.ts"), "{heard}");
    assert!(!heard.contains("price.ts"), "{heard}");
    Ok(())
}

#[test]
fn the_settings_can_stand_above_the_functions() -> Tested {
    let settings = "{ \"imports\": { \"fees\": \"./functions/pay/fees.ts\" } }\n";
    for (place, map) in [
        ("supabase/deno.json", settings.to_owned()),
        (
            "deno.json",
            settings.replace("./functions", "./supabase/functions"),
        ),
    ] {
        let repo = project(
            &format!("deno-above-{}", place.len()),
            &[
                (
                    "package.json",
                    "{ \"name\": \"shop\", \"private\": true }\n",
                ),
                (place, &map),
                ("supabase/functions/pay/fees.ts", "export const fee = 1;\n"),
                (PAY, PAY_TEXT),
                (PRICE, PRICE_TEXT),
                (TEST, TEST_TEXT),
            ],
        )?;
        let more = "\nexport function tax(count: number): number {\n  return count + fee;\n}\n";
        write(&repo.root, PAY, &format!("{PAY_TEXT}{more}"))?;
        let heard = said(&repo, "check", 1)?;
        assert!(
            !heard.contains("(deno-types)") && !heard.contains("deno-types:"),
            "{heard}"
        );
        has(
            &said(&repo, "verify", 1)?,
            &["index.ts:9 not-covered: no test reaches this line"],
        );
        write(&repo.root, PAY, &PAY_TEXT.replace("+ fee", "+ fee.length"))?;
        has(&said(&repo, "check", 1)?, &["index.ts:5 ts2339"]);
    }
    Ok(())
}

#[test]
fn a_part_of_a_workspace_is_judged_with_the_parts_that_it_imports() -> Tested {
    let add = "export function add(one: number, two: number): number {\n  return one + two;\n}\n";
    let sub = "import { add } from \"@t/add\";\nimport { fee } from \"fees\";\n\nexport const sum: number = add(1, 2) + fee;\n";
    let test = "import { sum } from \"./mod.ts\";\n\nDeno.test(\"the sum\", () => {\n  if (sum !== 4) {\n    throw new Error(\"no sum\");\n  }\n});\n";
    let part = |name: &str| {
        format!(
            "{{ \"name\": \"@t/{name}\", \"version\": \"1.0.0\", \"exports\": \"./mod.ts\" }}\n"
        )
    };
    let repo = project(
        "deno-workspace",
        &[
            (
                "deno.json",
                "{ \"workspace\": [\"./add\", \"./sub\"], \"imports\": { \"fees\": \"./fees.ts\" } }\n",
            ),
            ("fees.ts", "export const fee = 1;\n"),
            ("add/deno.json", &part("add")),
            ("add/mod.ts", add),
            ("sub/deno.json", &part("sub")),
            ("sub/mod.ts", sub),
            ("sub/mod_test.ts", test),
        ],
    )?;
    write(
        &repo.root,
        "sub/mod.ts",
        &sub.replace("add(1, 2)", "add(2, 1)"),
    )?;
    passes(&repo, "check")?;
    passes(&repo, "verify")?;
    git(&repo.root, &["checkout", "-q", "sub"])?;
    write(
        &repo.root,
        "add/mod.ts",
        &add.replace("two: number", "two: string")
            .replace("one + two", "one + two.length"),
    )?;
    has(&said(&repo, "check", 1)?, &["sub/mod.ts:4 ts2345"]);
    write(
        &repo.root,
        "add/mod.ts",
        &add.replace("one + two", "one - two"),
    )?;
    has(
        &said(&repo, "verify", 1)?,
        &["sub/mod_test.ts:3 test-failed: the sum"],
    );
    Ok(())
}

#[test]
fn a_test_in_a_folder_of_its_own_reaches_the_lines_of_a_function() -> Tested {
    let repo = shop(
        "deno-tests-folder",
        &[
            (
                "supabase/functions/tests/deno.json",
                "{ \"imports\": { \"fees\": \"../pay/fees.ts\" } }\n",
            ),
            (
                "supabase/functions/tests/pay_test.ts",
                &TEST_TEXT.replace("./index.ts", "../pay/index.ts"),
            ),
        ],
    )?;
    fs::remove_file(repo.root.join(TEST))?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "one place for tests"])?;
    let repo = Repo {
        base: git(&repo.root, &["rev-parse", "HEAD"])?,
        ..repo
    };
    write(
        &repo.root,
        PAY,
        &PAY_TEXT.replace("price(count) + fee", "fee + price(count)"),
    )?;
    passes(&repo, "verify")?;
    let other = TEST_TEXT.replace("./index.ts", "../pay/index.ts");
    write(&repo.root, "supabase/functions/tests/pay-test.ts", &other)?;
    has(
        &said(&repo, "verify", 0)?,
        &[
            "Deno runs only test files with a name such as pay_test.ts",
            "tests/pay-test.ts",
        ],
    );
    Ok(())
}

#[test]
fn a_file_with_a_name_of_deno_asks_for_deno_only_where_deno_runs_code() -> Tested {
    let map = "{ \"imports\": {} }\n";
    let own = "{ \"name\": \"@t/a\", \"exports\": \"./a.ts\" }\n";
    let repo = project(
        "deno-names",
        &[
            ("lib/package.json", "{ \"name\": \"lib\" }\n"),
            ("static/import_map.json", map),
            ("tool/deno.json", own),
            ("tool/a.ts", "export const a = 1;\n"),
        ],
    )?;
    fs::remove_dir_all(repo.data.join("hard-eng/tools/deno"))?;
    write(&repo.root, "static/import_map.json", "{}\n")?;
    write(&repo.root, "lib/deno.json", own)?;
    write(&repo.root, "lib/deno.lock", "{\"version\": \"5\"}\n")?;
    let heard = said(&repo, "check", 0)?;
    assert!(!heard.contains("deno-types"), "{heard}");
    fs::remove_file(repo.root.join("tool/deno.json"))?;
    let heard = language_repo::run(&repo, "check")?;
    let heard = String::from_utf8([heard.stdout, heard.stderr].concat())?;
    has(
        &heard,
        &["deno-types (no-tool) run hard-eng tools install deno"],
    );
    Ok(())
}

#[test]
fn a_list_of_imports_of_the_functions_counts_below_settings_for_tools() -> Tested {
    let map = "{ \"imports\": { \"fees\": \"./pay/fees.ts\" } }\n";
    let repo = project(
        "deno-map",
        &[
            ("deno.json", "{ \"fmt\": { \"useTabs\": true } }\n"),
            ("supabase/functions/import_map.json", map),
            ("supabase/functions/pay/fees.ts", "export const fee = 1;\n"),
            (PAY, PAY_TEXT),
            (PRICE, PRICE_TEXT),
            (TEST, TEST_TEXT),
        ],
    )?;
    let sound = PAY_TEXT.replace("price(count) + fee", "fee + price(count)");
    write(&repo.root, PAY, &sound)?;
    passes(&repo, "check")?;
    passes(&repo, "verify")
}
