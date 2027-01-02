mod deployed;
mod scratch;
mod ws;

use deployed::ready_to_deploy as ready;
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, text};

type Fine = Result<(), Box<dyn Error>>;

const RULE: &str = "settings-alias-live";
const FOUND: &str = "app/tsconfig.json:4 settings-alias-live: type checks and tests that follow this path load the live settings. Point it at environments/local.json; the build picks the site itself (own-rules)";
const TOLD: &str =
    "own-rules: app/tsconfig.json: the alias `@site` points at ../environments/production.json";

fn put(repo: &Repo, path: &str, body: &str) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, body)?;
    Ok(())
}

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn assert_said(repo: &Repo, wanted: &[&str], result: Outcome) -> Fine {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let own: Vec<&str> = said
        .lines()
        .filter(|line| line.ends_with(" (own-rules)") || line.starts_with("own-rules: "))
        .collect();
    assert_eq!(own, wanted, "{said}");
    let record = repo.records(&["own-rules"])?.remove("own-rules");
    assert_eq!(record.map(|it| it.result), Some(result), "{said}");
    Ok(())
}

fn settings(target: &str) -> String {
    format!(
        "{{\n  // aliases\n  \"compilerOptions\": {{\n    \"paths\": {{ \"@site\": [\"../environments/{target}.json\"] }}\n  }}\n}}\n"
    )
}

#[test]
fn an_alias_to_the_live_settings_stops_and_one_to_the_local_settings_passes() -> Fine {
    let mut repo = ready("alias-live")?;
    put(&repo, "app/tsconfig.json", &settings("local"))?;
    commit(&mut repo)?;
    put(&repo, "app/tsconfig.json", &settings("production"))?;
    assert_said(&repo, &[FOUND, TOLD], Outcome::Failure)?;
    put(&repo, "app/tsconfig.json", &settings("staging"))?;
    assert_said(&repo, &[], Outcome::Success)?;
    put(&repo, "app/tsconfig.json", &settings("production"))?;
    commit(&mut repo)?;
    repo.append("app/tsconfig.json", "// kept\n")?;
    let old = "own-rules: 1 old finding on lines that this change does not touch";
    assert_said(&repo, &[old], Outcome::Success)
}

#[test]
fn an_alias_to_the_live_settings_passes_where_the_project_has_no_local_settings() -> Fine {
    let mut repo = ready("alias-no-local")?;
    put(&repo, "app/tsconfig.json", &settings("local"))?;
    commit(&mut repo)?;
    fs::remove_file(repo.root.join("environments/local.json"))?;
    put(&repo, "app/tsconfig.json", &settings("production"))?;
    let lost = repo.run("check")?;
    let said = text(&lost.stdout) + &text(&lost.stderr);
    assert!(!said.contains(RULE), "{said}");
    fs::write(repo.root.join("environments/local.json"), "{}\n")?;
    let found = repo.run("check")?;
    let said = text(&found.stdout) + &text(&found.stderr);
    assert!(said.contains(FOUND), "{said}");
    Ok(())
}

#[test]
fn a_new_package_that_copies_the_live_alias_of_another_stops() -> Fine {
    let mut repo = ready("alias-copied")?;
    put(&repo, "app/tsconfig.json", &settings("production"))?;
    commit(&mut repo)?;
    put(&repo, "web/tsconfig.json", &settings("local"))?;
    assert_said(&repo, &[], Outcome::Success)?;
    put(&repo, "web/tsconfig.json", &settings("production"))?;
    let found = FOUND.replace("app/", "web/");
    let told = TOLD.replace("app/", "web/");
    assert_said(&repo, &[&found, &told], Outcome::Failure)
}

#[test]
fn an_alias_to_the_live_settings_in_a_file_with_a_byte_order_mark_stops() -> Fine {
    let mut repo = ready("alias-mark")?;
    put(
        &repo,
        "app/tsconfig.json",
        &format!("\u{feff}{}", settings("local")),
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        "app/tsconfig.json",
        &format!("\u{feff}{}", settings("staging")),
    )?;
    assert_said(&repo, &[], Outcome::Success)?;
    put(
        &repo,
        "app/tsconfig.json",
        &format!("\u{feff}{}", settings("production")),
    )?;
    assert_said(&repo, &[FOUND, TOLD], Outcome::Failure)
}
