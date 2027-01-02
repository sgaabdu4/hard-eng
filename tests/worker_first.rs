mod deployed;
mod scratch;
mod ws;

use deployed::ready_to_deploy as ready;
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, text};

type Fine = Result<(), Box<dyn Error>>;

const RULE: &str = "worker-runs-first";
const OLD: &str = "own-rules: 1 old finding on lines that this change does not touch";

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
    let own: Vec<String> = said
        .lines()
        .filter(|line| line.ends_with(" (own-rules)") || line.starts_with("own-rules: "))
        .map(|line| match line.split_once(&format!(" {RULE}: ")) {
            Some((place, _)) => format!("{place} {RULE}"),
            None => line.to_owned(),
        })
        .collect();
    assert_eq!(own, wanted, "{said}");
    let record = repo.records(&["own-rules"])?.remove("own-rules");
    assert_eq!(record.map(|it| it.result), Some(result), "{said}");
    Ok(())
}

fn jsonc(first: &str) -> String {
    format!(
        "{{\n  // the site\n  \"name\": \"shop\",\n  \"assets\": {{\n    \"directory\": \"./dist\",\n    \"run_worker_first\": {first},\n  }},\n}}\n"
    )
}

#[test]
fn a_worker_that_runs_before_every_file_stops_and_one_that_skips_files_passes() -> Fine {
    let mut repo = ready("worker-first-jsonc")?;
    put(&repo, "wrangler.jsonc", &jsonc("false"))?;
    commit(&mut repo)?;
    let found = format!("wrangler.jsonc:6 {RULE}");
    put(&repo, "wrangler.jsonc", &jsonc("true"))?;
    let told = "own-rules: wrangler.jsonc: `assets.run_worker_first` is true";
    assert_said(&repo, &[&found, told], Outcome::Failure)?;
    put(&repo, "wrangler.jsonc", &jsonc("[\"/*\"]"))?;
    let told = "own-rules: wrangler.jsonc: `assets.run_worker_first` sends every path to the Worker and leaves none out";
    assert_said(&repo, &[&found, told], Outcome::Failure)?;
    put(&repo, "wrangler.jsonc", &jsonc("\"true\""))?;
    let told = "own-rules: wrangler.jsonc: `assets.run_worker_first` is neither true, false nor a list of paths, so this check does not understand it";
    assert_said(&repo, &[&found, told], Outcome::Failure)?;
    put(&repo, "wrangler.jsonc", &jsonc("[\"/*\", \"!/assets/*\"]"))?;
    assert_said(&repo, &[], Outcome::Success)?;
    put(&repo, "wrangler.jsonc", &jsonc("[\"/api/*\"]"))?;
    assert_said(&repo, &[], Outcome::Success)
}

#[test]
fn a_worker_of_one_environment_that_runs_first_stops_in_toml() -> Fine {
    let mut repo = ready("worker-first-toml")?;
    let text = |first: &str| {
        format!(
            "name = \"shop\"\n\n[assets]\ndirectory = \"./dist\"\n\n[env.staging.assets]\ndirectory = \"./dist\"\nrun_worker_first = {first}\n"
        )
    };
    put(&repo, "app/wrangler.toml", &text("false"))?;
    commit(&mut repo)?;
    put(&repo, "app/wrangler.toml", &text("[\"/api/*\"]"))?;
    assert_said(&repo, &[], Outcome::Success)?;
    put(&repo, "app/wrangler.toml", &text("true"))?;
    let found = format!("app/wrangler.toml:8 {RULE}");
    let told = "own-rules: app/wrangler.toml: `env.staging.assets.run_worker_first` is true";
    assert_said(&repo, &[&found, told], Outcome::Failure)
}

#[test]
fn a_new_environment_that_runs_the_worker_first_stops_though_another_one_already_did() -> Fine {
    let mut repo = ready("worker-first-new-env")?;
    let staging = "name = \"shop\"\n\n[env.staging.assets]\nrun_worker_first = true\n";
    put(&repo, "wrangler.toml", staging)?;
    commit(&mut repo)?;
    repo.append(
        "wrangler.toml",
        "\n[env.staging.vars]\nSITE = \"staging\"\n",
    )?;
    assert_said(&repo, &[OLD], Outcome::Success)?;
    put(
        &repo,
        "wrangler.toml",
        &format!("{staging}\n[env.production.assets]\nrun_worker_first = true\n"),
    )?;
    let found = format!("wrangler.toml:7 {RULE}");
    let told = "own-rules: wrangler.toml: `env.production.assets.run_worker_first` is true";
    assert_said(&repo, &[&found, told, OLD], Outcome::Failure)
}

#[test]
fn a_worker_that_ran_first_before_passes_when_reformatted_renamed_or_moved() -> Fine {
    let mut repo = ready("worker-first-old")?;
    put(&repo, "wrangler.jsonc", &jsonc("true"))?;
    commit(&mut repo)?;
    put(
        &repo,
        "admin/wrangler.jsonc",
        &jsonc("true").replace("shop", "admin"),
    )?;
    let found = format!("admin/wrangler.jsonc:6 {RULE}");
    let told = "own-rules: admin/wrangler.jsonc: `assets.run_worker_first` is true";
    assert_said(&repo, &[&found, told], Outcome::Failure)?;
    fs::remove_dir_all(repo.root.join("admin"))?;
    put(&repo, "wrangler.jsonc", &jsonc("true").replace("  ", "\t"))?;
    assert_said(&repo, &[OLD], Outcome::Success)?;
    put(
        &repo,
        "wrangler.jsonc",
        &jsonc("true").replace("shop", "renamed"),
    )?;
    assert_said(&repo, &[OLD], Outcome::Success)?;
    fs::remove_file(repo.root.join("wrangler.jsonc"))?;
    put(
        &repo,
        "site/wrangler.toml",
        "name = \"shop\"\n\n[assets]\nrun_worker_first = true\n",
    )?;
    assert_said(&repo, &[OLD], Outcome::Success)
}

#[test]
fn worker_settings_of_a_fixture_pass_and_those_that_do_not_parse_are_not_judged() -> Fine {
    let mut repo = ready("worker-first-apart")?;
    put(&repo, "wrangler.jsonc", &jsonc("false"))?;
    commit(&mut repo)?;
    put(&repo, "fixtures/wrangler.jsonc", &jsonc("true"))?;
    repo.append("wrangler.jsonc", "// kept\n")?;
    assert_said(&repo, &[], Outcome::Success)?;
    repo.append("wrangler.jsonc", "{\n  \"assets\": {\n")?;
    let told = "own-rules: 1 file not judged, Worker settings that do not parse: wrangler.jsonc";
    assert_said(&repo, &[told], Outcome::Success)
}

#[test]
fn the_older_ways_to_let_the_worker_serve_every_file_stop() -> Fine {
    let mut repo = ready("worker-first-legacy")?;
    let direct = |flag: &str| {
        format!(
            "{{\n  \"name\": \"shop\",\n  \"assets\": {{ \"experimental_serve_directly\": {flag} }}\n}}\n"
        )
    };
    put(&repo, "wrangler.json", &direct("true"))?;
    commit(&mut repo)?;
    put(&repo, "wrangler.json", &direct("false"))?;
    let found = format!("wrangler.json:3 {RULE}");
    let told = "own-rules: wrangler.json: `assets.experimental_serve_directly` is false";
    assert_said(&repo, &[&found, told], Outcome::Failure)?;
    put(
        &repo,
        "wrangler.json",
        "{\n  \"name\": \"shop\",\n  \"site\": {\n    \"bucket\": \"./public\"\n  }\n}\n",
    )?;
    let found = format!("wrangler.json:4 {RULE}");
    let told = "own-rules: wrangler.json: `site.bucket` lets the Worker serve every file";
    assert_said(&repo, &[&found, told], Outcome::Failure)
}

#[test]
fn worker_settings_that_start_with_a_byte_order_mark_are_judged() -> Fine {
    let mut repo = ready("worker-first-mark")?;
    put(
        &repo,
        "wrangler.jsonc",
        &format!("\u{feff}{}", jsonc("false")),
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        "wrangler.jsonc",
        &format!("\u{feff}{}", jsonc("[\"/api/*\"]")),
    )?;
    assert_said(&repo, &[], Outcome::Success)?;
    put(
        &repo,
        "wrangler.jsonc",
        &format!("\u{feff}{}", jsonc("true")),
    )?;
    let found = format!("wrangler.jsonc:6 {RULE}");
    let told = "own-rules: wrangler.jsonc: `assets.run_worker_first` is true";
    assert_said(&repo, &[&found, told], Outcome::Failure)
}
