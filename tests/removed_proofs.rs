//! The removed tests that `verify` lets go, or names as not judged: a plain revert, and a test of Deno.
mod program_file;
mod rules_repo;
mod scratch;
mod support;
mod ws;

use hard_eng::record::{Evidence, Outcome};
use rules_repo::{BIG_TEST, Fine, JOB, commit, decided, found, said, touch};
use std::error::Error;
use std::fs;
use support::write;
use ws::{Repo, git, ready};

#[test]
fn a_removed_test_that_gives_no_finding_looks_for_no_revert() -> Fine {
    let (repo, edge) = decided("rules-no-walk")?;
    repo.edit(BIG_TEST, |text| {
        text.replace(&edge, "").replace(
            "expect(isBig(99)).toBe(true);",
            "expect(isBig(99)).toBe(true);\n  expect(isBig(10)).toBe(false);",
        )
    })?;
    let counting = repo.root.with_file_name("counting");
    let log = counting.join("started");
    fs::create_dir_all(&counting)?;
    let path = std::env::var("PATH")?;
    program_file::program_file(
        &counting.join("git"),
        &format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nPATH='{path}'\nexec git \"$@\"\n",
            hard_eng::git::path_text(&log)?
        ),
    )?;
    let path = format!("{}:{path}", hard_eng::git::path_text(&counting)?);
    let out = repo.run_with_env("verify", &[("PATH", path.as_str())])?;
    assert!(out.status.success(), "{}", said(&out));
    let started = fs::read_to_string(&log)?;
    assert!(started.contains("write-tree"), "{started}");
    assert!(!started.contains("rev-list --first-parent"), "{started}");
    Ok(())
}

fn undo_base(name: &str) -> Result<Repo, Box<dyn Error>> {
    let (mut repo, edge) = decided(name)?;
    let code = "packages/app-two/src/big.ts";
    let old =
        "\nexport const legacy: number[] = [];\nif (legacy.length > 0) {\n  legacy.push(1);\n}\n";
    repo.append(code, old)?;
    repo.edit(BIG_TEST, |text| text.replace(&edge, ""))?;
    commit(&mut repo)?;
    repo.edit(code, |text| text.replace(old, ""))?;
    repo.append(BIG_TEST, &edge)?;
    commit(&mut repo)?;
    git(&repo.root, &["revert", "--no-edit", "HEAD"])?;
    Ok(repo)
}

#[test]
fn a_revert_to_a_recent_base_commit_is_judged_against_it_and_one_more_line_is_not() -> Fine {
    let repo = undo_base("rules-undo")?;
    let out = repo.run("verify")?;
    let all = said(&out);
    assert!(out.status.success(), "{all}");
    let records = repo.records(&[JOB, "changed-lines-covered"])?;
    for (job, result) in [
        (JOB, Outcome::Success),
        ("changed-lines-covered", Outcome::Skipped),
    ] {
        let record = records.get(job).ok_or("no record")?;
        assert_eq!(record.result, result, "{all}");
    }
    let base = repo.base.get(..9).ok_or("short base")?;
    assert!(all.contains(&format!("this undoes {base}")), "{all}");
    fs::remove_dir_all(&repo.records)?;
    let again = said(&repo.run("verify")?);
    let records = repo.records(&[JOB])?;
    let stored = &records.get(JOB).ok_or("no record")?.evidence;
    let Evidence::StoreHit { path, .. } = stored else {
        return Err(format!("not stored: {again}").into());
    };
    let kept = fs::read_to_string(path)?;
    assert!(kept.contains(&format!("this undoes {base}")), "{kept}");
    assert!(
        again.contains(&format!("this undoes {base}")),
        "a stored result tells the undo too: {again}"
    );
    let more = undo_base("rules-undo-more")?;
    more.append("packages/app-two/src/big.ts", "export const more = 1;\n")?;
    let out = more.run("verify")?;
    let all = said(&out);
    assert_eq!(out.status.code(), Some(1), "{all}");
    assert!(all.contains(" removed-test: edge: "), "{all}");
    assert!(
        all.contains("no test reaches this line (changed-lines-covered)"),
        "{all}"
    );
    Ok(())
}

/// #2136: Bun cannot load a test of Deno, so what it imports is read from its text.
#[test]
fn verify_names_no_removed_deno_test_whose_relative_import_changed() -> Fine {
    let mut repo = ready("rules-removed-deno")?;
    let head = "import { assert } from \"@own/check\";\nimport { price } from \"./handler.ts\";\nconst it = (name: string, run: () => void) => Deno.test(name, run);\nit(\"ten\", () => assert(price(10) === 2));\n";
    let handler = "export const price = (total: number) => total > 5 ? 2 : 0;\n";
    let test = "packages/app-two/functions/handler_test.ts";
    let folder = repo.root.join("packages/app-two/functions");
    fs::create_dir(&folder)?;
    write(
        &folder,
        "deno.json",
        "{ \"imports\": { \"@own/check\": \"./check.ts\" } }\n",
    )?;
    write(
        &folder,
        "check.ts",
        "export const assert = (holds: boolean) => {\n  if (!holds) throw new Error(\"not so\");\n};\n",
    )?;
    write(&folder, "handler.ts", handler)?;
    let other = "export const other = () => 1;\n";
    write(&folder, "other.ts", other)?;
    write(
        &folder,
        "other_test.ts",
        "import { other } from \"./other.ts\";\nDeno.test(\"other\", () => {\n  other();\n});\n",
    )?;
    let two = format!("{head}it(\"one\", () => assert(price(1) === 0));\n");
    write(&repo.root, test, &two)?;
    commit(&mut repo)?;
    write(&repo.root, test, head)?;
    touch(&repo, "packages/shared/src/money.test.ts")?;
    write(&folder, "other.ts", &other.replace('1', "2"))?;
    let out = repo.run("verify")?;
    let lines = found(&out);
    let start = format!("{test}:5 removed-test: one: ");
    assert!(
        lines.len() == 1 && lines[0].starts_with(&start),
        "{}",
        said(&out)
    );
    fs::remove_dir_all(&repo.records)?;
    write(&folder, "handler.ts", &handler.replace("> 5", ">= 5"))?;
    let out = repo.run("verify")?;
    assert_eq!(found(&out), Vec::<String>::new(), "{}", said(&out));
    let records = repo.records(&[JOB])?;
    let record = records.get(JOB).ok_or("no test-rules record")?;
    assert_eq!(record.result, Outcome::Success, "{}", said(&out));
    let unloaded = format!(
        "{JOB}: these removed tests do not load against the new code, so they are not judged: {test}:5 one"
    );
    assert!(
        said(&out).lines().any(|line| line == unloaded),
        "{}",
        said(&out)
    );
    Ok(())
}
