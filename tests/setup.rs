mod scratch;
mod ws;

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const SHARED: &str = "packages/shared/tsconfig.json";
const OLD: &str = "{\n  // The settings of the package.\n  \"extends\": \"../../tsconfig.base.json\",\n  \"compilerOptions\": { \"checkJs\": false, \"strictNullChecks\": false },\n  \"include\": [\"src\"],\n}\n";
const NEW: &str = "{\n  // The settings of the package.\n  \"extends\": \"../../tsconfig.base.json\",\n  \"compilerOptions\": { \"checkJs\": true, \"strictNullChecks\": true },\n  \"include\": [\"src\"],\n}\n";
const WIDE: &str = "packages/app-one/src/wide.ts";

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

/// A project from before Hard Eng, with a file in another format and loose type settings.
fn old_project(name: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    fs::write(repo.root.join(SHARED), OLD)?;
    let base = |text: String| text.replace("    \"checkJs\": true,\n", "");
    repo.edit("tsconfig.base.json", base)?;
    fs::write(repo.root.join(WIDE), "export const wide  =  'a'\n")?;
    commit(&mut repo)?;
    Ok(repo)
}

fn setup(repo: &Repo) -> Result<(Option<i32>, String), Box<dyn Error>> {
    if !repo.xdg.exists() {
        ws::link_tree(
            &ws::command::bun_dir()?,
            &repo.xdg.join("hard-eng/tools/bun"),
        )?;
    }
    let out = ws::program()?
        .args([
            "setup",
            "--records",
            hard_eng::git::path_text(&repo.records)?,
        ])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    Ok((out.status.code(), text(&out.stdout) + &text(&out.stderr)))
}

fn made(repo: &Repo) -> Result<String, Box<dyn Error>> {
    git(
        &repo.root,
        &["rev-list", "--count", &format!("{}..HEAD", repo.base)],
    )
}

#[test]
fn one_commit_formats_the_files_and_sets_the_types_so_that_a_first_change_passes() -> Fine {
    let mut repo = old_project("setup-old")?;
    repo.append(WIDE, "export const more  =  1\n")?;
    let checked = repo.run("check")?;
    assert!(!checked.status.success());
    let last = fs::read_dir(&repo.records)?.count();
    assert_eq!(last, 1);
    assert_eq!(repo.records(&["js-types"])?.len(), 1);
    git(&repo.root, &["stash", "-q"])?;

    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(made(&repo)?, "1");
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "");
    assert_eq!(fs::read_to_string(repo.root.join(SHARED))?, NEW);
    assert_eq!(
        fs::read_to_string(repo.root.join(WIDE))?,
        "export const wide = \"a\";\n"
    );
    assert!(
        said.contains(&format!("{SHARED}: checkJs: true, strictNullChecks: true")),
        "{said}"
    );

    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append(WIDE, "export const more = 1;\n")?;
    repo.append("packages/shared/src/text.ts", "export const size = 8;\n")?;
    let checked = repo.run("check")?;
    assert!(checked.status.success(), "{}", text(&checked.stderr));

    git(&repo.root, &["commit", "-qam", "change"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("nothing to change"), "{said}");
    assert_eq!(made(&repo)?, "0");
    Ok(())
}

#[test]
fn a_type_error_that_the_new_settings_show_is_named_and_is_no_pass() -> Fine {
    let mut repo = old_project("setup-error")?;
    let wrong = "export function size(text?: string): number {\n  return text.length;\n}\n";
    fs::write(repo.root.join("packages/shared/src/size.ts"), wrong)?;
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert_eq!(made(&repo)?, "1");
    assert!(said.contains("1 finding of js-types is left"), "{said}");
    assert!(said.contains("packages/shared/src/size.ts:2 "), "{said}");
    Ok(())
}

#[test]
fn setup_changes_nothing_with_open_work_or_on_the_default_branch() -> Fine {
    let repo = old_project("setup-refused")?;
    fs::write(repo.root.join("notes.txt"), "mine\n")?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("not in a commit"), "{said}");
    fs::remove_file(repo.root.join("notes.txt"))?;
    let on = git(&repo.root, &["branch", "--show-current"])?;
    let default = format!("refs/remotes/origin/{on}");
    git(&repo.root, &["update-ref", &default, "HEAD"])?;
    git(
        &repo.root,
        &["symbolic-ref", "refs/remotes/origin/HEAD", &default],
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("default branch"), "{said}");
    assert_eq!(made(&repo)?, "0");
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "");
    Ok(())
}

#[test]
fn the_hooks_of_the_project_run_on_the_commit() -> Fine {
    let repo = old_project("setup-hook")?;
    let hook = "#!/bin/sh\necho the hook says no >&2\nexit 1\n";
    let place = repo.root.join(".git/hooks/pre-commit");
    fs::create_dir_all(repo.root.join(".git/hooks"))?;
    fs::write(&place, hook)?;
    fs::set_permissions(&place, fs::Permissions::from_mode(0o755))?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("the hook says no"), "{said}");
    assert_eq!(made(&repo)?, "0");
    assert_eq!(fs::read_to_string(repo.root.join(SHARED))?, NEW);
    Ok(())
}
