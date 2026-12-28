//! The request that brings the first counts is judged on a machine that has nothing stored, as on the host.
use super::super::faults;
use super::super::ws::{Repo, git, ready};
use super::{FILE, Fine, NO_PRESENT, Said, commit, entries, old, plain, put, start, waits, whole};
use std::error::Error;
use std::fs;

const CI: &[(&str, &str)] = &[("CI", "true")];
const LOAD: &str = "packages/shared/src/load.ts";
const DROP: &str = "export async function load(url: string): Promise<null | number> {\n  const reply = await fetch(url);\n  if (!reply.ok) return null;\n  return reply.status;\n}\n";
const SETTINGS: &str = "tsconfig.base.json";
const CHECK_JS: &str = "    \"checkJs\": true,\n";

fn on_host(repo: &Repo, base: &str) -> Result<Said, Box<dyn Error>> {
    let records = hard_eng::git::path_text(&repo.records)?.to_owned();
    start(repo, &["check", "--base", base, "--records", &records], CI)
}

fn refresh(repo: &Repo, base: &str, env: &[(&str, &str)]) -> Result<Said, Box<dyn Error>> {
    start(repo, &["packages", "refresh", "--base", base], env)
}

/// The store of another machine: no run, and no list of known faults.
fn forget(repo: &Repo) -> Fine {
    for name in ["store", "advisories"] {
        let folder = repo.xdg.join("hard-eng").join(name);
        if folder.exists() {
            fs::remove_dir_all(folder)?;
        }
    }
    Ok(())
}

/// Hard Eng sets the types of an old project in the same request that writes its first counts.
#[test]
fn the_move_of_a_project_with_refused_type_settings_passes_on_the_host() -> Fine {
    let repo = ready("first-move")?;
    fs::write(repo.root.join(LOAD), DROP)?;
    let good = fs::read_to_string(repo.root.join(SETTINGS))?;
    let bad = good.replace(CHECK_JS, "");
    assert_ne!(good, bad);
    fs::write(repo.root.join(SETTINGS), bad)?;
    let base = commit(&repo)?;
    fs::write(repo.root.join(SETTINGS), good)?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    whole(&repo)?;
    let said = old(&repo, &["start"])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    commit(&repo)?;

    forget(&repo)?;
    let said = refresh(&repo, &base, CI)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let said = on_host(&repo, &base)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let counts = fs::read_to_string(repo.root.join(FILE))?;
    let more = counts.replacen("\"first\":", "\"first\":9", 1);
    assert_ne!(counts, more);
    let types = entries(&[("js-types TS2322", 1, 0)]);
    for wrong in [more, types] {
        fs::write(repo.root.join(FILE), &wrong)?;
        let said = on_host(&repo, &base)?;
        let is_told = said.holds("and the base commit holds ");
        assert!(said.code == Some(1) && is_told, "{wrong}: {}", said.text);
    }
    Ok(())
}

#[test]
fn each_request_gets_the_list_that_its_check_needs_also_one_that_only_brings_the_first_counts()
-> Fine {
    const PUSH: &[(&str, &str)] = &[
        ("GITLAB_CI", "true"),
        ("CI", "true"),
        ("CI_PIPELINE_SOURCE", "push"),
    ];
    const LIST: &str = "the list of known faults is stored";
    let repo = ready("first-alone")?;
    fs::write(repo.root.join(LOAD), DROP)?;
    let base = commit(&repo)?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    whole(&repo)?;
    forget(&repo)?;
    fs::write(repo.root.join("notes.txt"), "a\n")?;
    let said = refresh(&repo, &base, CI)?;
    assert!(said.holds(LIST), "no first counts: {}", said.text);
    fs::remove_file(repo.root.join("notes.txt"))?;

    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    whole(&repo)?;
    assert_eq!(old(&repo, &["start"])?.code, Some(0));
    commit(&repo)?;
    forget(&repo)?;
    let said = refresh(&repo, &base, PUSH)?;
    assert!(said.holds(LIST), "a push: {}", said.text);
    forget(&repo)?;
    let said = refresh(&repo, &base, CI)?;
    assert!(said.code == Some(0) && said.holds(LIST), "{}", said.text);
    let said = on_host(&repo, &base)?;
    assert_eq!(said.code, Some(0), "{}", said.text);

    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let clock = "packages/shared/src/clock.ts";
    repo.edit(clock, |text| text.replace("24 * 60", "60 * 24"))?;
    forget(&repo)?;
    let said = refresh(&repo, &base, CI)?;
    assert!(
        said.holds(LIST),
        "an old package can have a new urgent fault: {}",
        said.text
    );
    Ok(())
}

#[test]
fn a_project_with_no_finding_and_no_list_owes_nothing() -> Fine {
    let repo = plain("old-none-owed")?;
    put(&repo, "README.md", "# Shop\n\nPrints one price.\n")?;
    let base = commit(&repo)?;
    whole(&repo)?;
    let owes = || old(&repo, &["--base", &base]);
    let same = owes()?;
    assert!(same.holds("holds 0 findings"), "{}", same.text);
    assert_eq!(same.code, Some(0), "{}", same.text);
    assert!(same.holds("so nothing is owed"), "{}", same.text);
    assert!(!same.holds("old start"), "{}", same.text);

    put(&repo, "tests/pages.py", &waits([1]))?;
    commit(&repo)?;
    let unknown = owes()?;
    assert_eq!(unknown.code, Some(1), "{}", unknown.text);
    assert!(unknown.holds(NO_PRESENT), "{}", unknown.text);
    whole(&repo)?;
    let more = owes()?;
    assert_eq!(more.code, Some(1), "{}", more.text);
    assert!(more.holds("so none of them is old"), "{}", more.text);

    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&repo, "tests/pages.py", &waits([]))?;
    commit(&repo)?;
    whole(&repo)?;
    let cleared = old(&repo, &["--base", &base])?;
    assert!(cleared.holds("holds 1 finding"), "{}", cleared.text);
    assert_eq!(cleared.code, Some(0), "{}", cleared.text);
    assert!(cleared.holds("so nothing is owed"), "{}", cleared.text);
    assert!(!cleared.holds("old start"), "{}", cleared.text);

    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&repo, "README.md", "# Shop\n\nPrints two prices.\n")?;
    commit(&repo)?;
    forget(&repo)?;
    let unknown = old(&repo, &["--base", &base])?;
    assert_eq!(unknown.code, Some(1), "{}", unknown.text);
    whole(&repo)?;
    let clear = old(&repo, &["--base", &base])?;
    assert!(clear.holds("are not known"), "{}", clear.text);
    assert_eq!(clear.code, Some(0), "{}", clear.text);
    assert!(clear.holds("so nothing is owed"), "{}", clear.text);
    assert!(!clear.holds("worktree add"), "{}", clear.text);
    Ok(())
}

/// The list of known faults grows with the days, so `check` stops no request for that. A request that brings the count
/// down by hand is another thing: nobody would ask for these faults again.
#[test]
fn a_first_count_of_known_package_faults_is_not_brought_below_what_the_files_have() -> Fine {
    let repo = ready("first-package-faults")?;
    let lock = fs::read_to_string(repo.root.join("bun.lock"))?;
    let (_, after) = lock.split_once("[\"bun-types@").ok_or("no package")?;
    let (at, _) = after.split_once('"').ok_or("no version")?;
    faults::store_list(&repo.xdg, &format!("bun-types@{at} GHSA-old CWE-79\n"), 0)?;
    whole(&repo)?;
    let said = old(&repo, &["start"])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let base = commit(&repo)?;
    let held = fs::read_to_string(repo.root.join(FILE))?;
    let lower = held.replace("\"first\":1", "\"first\":0");
    assert!(
        held.contains("\"packages bun-types@") && held != lower,
        "{held}"
    );
    for (first, code) in [(held, 0), (lower, 1)] {
        fs::write(repo.root.join(FILE), &first)?;
        let said = on_host(&repo, &base)?;
        assert_eq!(said.code, Some(code), "{first}: {}", said.text);
        let next = "Next step: write no first count into hard-eng.old.json that allows less";
        assert_eq!(said.holds(next), code == 1, "{first}: {}", said.text);
    }
    Ok(())
}
