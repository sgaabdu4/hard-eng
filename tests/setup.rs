mod scratch;
mod support;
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
    // The program commits as the person of the project, and a machine of CI names none.
    git(&repo.root, &["config", "user.name", "fixture"])?;
    git(
        &repo.root,
        &["config", "user.email", "fixture@example.invalid"],
    )?;
    git(&repo.root, &["switch", "-q", "-c", "prepare"])?;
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
    assert!(said.contains("Each file is as it was before"), "{said}");
    untouched(&repo)?;
    fs::remove_file(place)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    Ok(())
}

fn hook(repo: &Repo, name: &str, body: &str) -> Fine {
    let place = repo.root.join(".git/hooks").join(name);
    fs::create_dir_all(repo.root.join(".git/hooks"))?;
    fs::write(&place, format!("#!/bin/sh\n{body}\n"))?;
    Ok(fs::set_permissions(
        place,
        fs::Permissions::from_mode(0o755),
    )?)
}

fn untouched(repo: &Repo) -> Fine {
    assert_eq!(made(repo)?, "0");
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "");
    assert_eq!(fs::read_to_string(repo.root.join(SHARED))?, OLD);
    Ok(())
}

#[test]
fn work_that_starts_during_the_run_stops_setup_or_stays_out_of_the_commit() -> Fine {
    let mut repo = old_project("setup-during")?;
    fs::write(repo.root.join("notes.txt"), "old\n")?;
    commit(&mut repo)?;
    let (root, records) = (repo.root.clone(), repo.records.clone());
    let person = std::thread::spawn(move || {
        while !records.exists() {
            std::thread::yield_now();
        }
        fs::write(root.join("notes.txt"), "mine\n")
    });
    let (code, said) = setup(&repo)?;
    person.join().map_err(|_| "the person stopped")??;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("a file changed during the run"), "{said}");
    assert_eq!(made(&repo)?, "0");
    assert_eq!(fs::read_to_string(repo.root.join(SHARED))?, OLD);
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "M notes.txt");

    git(&repo.root, &["commit", "-qam", "notes"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    hook(
        &repo,
        "pre-commit",
        "echo later > notes.txt; echo new > new.txt",
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    let files = git(&repo.root, &["show", "--name-only", "--format=", "HEAD"])?;
    assert!(files.contains(SHARED) && !files.contains("txt"), "{files}");
    let open = git(&repo.root, &["status", "--porcelain"])?;
    assert_eq!(open, "M notes.txt\n?? new.txt");
    Ok(())
}

#[test]
fn a_file_that_git_status_hides_by_a_setting_is_open_work_too() -> Fine {
    let repo = old_project("setup-hidden")?;
    git(&repo.root, &["config", "status.showUntrackedFiles", "no"])?;
    let mine = repo.root.join("packages/app-one/src/mine.ts");
    fs::write(&mine, "export const mine  =  1\n")?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("not in a commit"), "{said}");
    assert_eq!(fs::read_to_string(&mine)?, "export const mine  =  1\n");
    untouched(&repo)
}

#[test]
fn a_hook_that_writes_a_file_and_adds_it_leaves_no_open_work_and_its_format_is_judged() -> Fine {
    let repo = old_project("setup-hook-writes")?;
    let tidy = format!("echo 'export const wide = \"hook\";' > {WIDE}; git add {WIDE}");
    hook(&repo, "pre-commit", &tidy)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "");
    let held = git(&repo.root, &["show", &format!("HEAD:{WIDE}")])?;
    assert_eq!(held, "export const wide = \"hook\";");

    let repo = old_project("setup-hook-untidy")?;
    let untidy = format!("echo \"export const wide  =  'hook'\" > {WIDE}; git add {WIDE}");
    hook(&repo, "pre-commit", &untidy)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "");
    let told = format!("a hook of the project gave 1 file another format: {WIDE}");
    assert!(said.contains(&told), "{said}");
    Ok(())
}

#[test]
fn a_stop_during_the_commit_leaves_each_file_as_it_was() -> Fine {
    for (at, signal) in ["INT", "TERM"].into_iter().enumerate() {
        let repo = old_project(&format!("setup-stop-{at}"))?;
        let stop = format!("kill -{signal} $(ps -o ppid= -p $PPID); exit 1");
        hook(&repo, "pre-commit", &stop)?;
        let (code, said) = setup(&repo)?;
        assert_eq!(code, None, "{said}");
        untouched(&repo)?;
    }
    Ok(())
}

#[test]
fn a_package_that_leaves_out_javascript_gets_settings_that_the_compiler_accepts() -> Fine {
    let mut repo = old_project("setup-allow")?;
    let base = |text: String| text.replace("\"allowJs\": true", "\"allowJs\": false");
    repo.edit("tsconfig.base.json", base)?;
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains(&format!("{SHARED}: allowJs: true, checkJs: true")),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_byte_order_mark_at_the_start_of_a_settings_file_stays() -> Fine {
    let mut repo = old_project("setup-mark")?;
    fs::write(repo.root.join(SHARED), format!("\u{feff}{OLD}"))?;
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(
        fs::read_to_string(repo.root.join(SHARED))?,
        format!("\u{feff}{NEW}")
    );
    Ok(())
}

#[test]
fn half_done_work_of_git_and_a_checkout_without_a_branch_are_refused() -> Fine {
    let repo = old_project("setup-half")?;
    git(&repo.root, &["branch", "side"])?;
    git(&repo.root, &["commit", "-q", "--allow-empty", "-m", "mine"])?;
    git(&repo.root, &["switch", "-q", "side"])?;
    git(
        &repo.root,
        &["commit", "-q", "--allow-empty", "-m", "other"],
    )?;
    git(
        &repo.root,
        &["merge", "-q", "--no-commit", "-s", "ours", "prepare"],
    )?;
    let refused = |words: &str| -> Fine {
        let head = git(&repo.root, &["rev-parse", "HEAD"])?;
        let (code, said) = setup(&repo)?;
        assert_eq!(code, Some(1), "{said}");
        assert!(said.contains(words), "{words}: {said}");
        assert_eq!(git(&repo.root, &["rev-parse", "HEAD"])?, head);
        assert_eq!(fs::read_to_string(repo.root.join(SHARED))?, OLD);
        Ok(())
    };
    refused("a merge is in progress")?;
    git(&repo.root, &["merge", "--abort"])?;
    git(&repo.root, &["switch", "-q", "--detach"])?;
    refused("no branch")?;
    git(&repo.root, &["switch", "-q", "side"])?;
    for (file, words) in [
        ("CHERRY_PICK_HEAD", "a cherry-pick is in progress"),
        ("REVERT_HEAD", "a revert is in progress"),
    ] {
        let head = git(&repo.root, &["rev-parse", "HEAD"])?;
        git(&repo.root, &["update-ref", file, &head])?;
        refused(words)?;
        git(&repo.root, &["update-ref", "-d", file])?;
    }
    fs::create_dir(repo.root.join(".git/rebase-merge"))?;
    refused("a rebase is in progress")?;
    fs::remove_dir(repo.root.join(".git/rebase-merge"))?;
    git(&repo.root, &["switch", "-q", "-C", "main"])?;
    refused("the default branch of the project is not known, and this one is main")
}

/// A project from before Hard Eng with no `package.json`, on a branch of its own.
fn bare_project(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let top = scratch::scratch(name)?;
    let mut repo = Repo {
        root: top.join("project"),
        records: top.join("records"),
        xdg: top.join("xdg"),
        base: String::new(),
    };
    fs::create_dir_all(&repo.root)?;
    git(&repo.root, &["init", "-q", "-b", "prepare"])?;
    git(&repo.root, &["config", "user.name", "fixture"])?;
    git(
        &repo.root,
        &["config", "user.email", "fixture@example.invalid"],
    )?;
    for (file, content) in files {
        support::write(&repo.root, file, content)?;
    }
    commit(&mut repo)?;
    Ok(repo)
}

#[test]
fn loose_javascript_with_no_package_gets_the_format_in_one_commit() -> Fine {
    let repo = bare_project(
        "setup-loose",
        &[
            ("tool.js", "export const a  =  1\n"),
            ("bin/run.mjs", "export const b  =  2\n"),
        ],
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(made(&repo)?, "1");
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "");
    for (file, held) in [("tool.js", "a = 1;\n"), ("bin/run.mjs", "b = 2;\n")] {
        let text = fs::read_to_string(repo.root.join(file))?;
        assert_eq!(text, format!("export const {held}"), "{file}");
    }
    Ok(())
}

#[test]
fn a_dart_app_has_nothing_for_setup_to_do() -> Fine {
    let repo = bare_project(
        "setup-dart",
        &[
            ("pubspec.yaml", "name: a\n"),
            ("lib/a.dart", "void a()   {}\n"),
        ],
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("nothing for setup to do"), "{said}");
    assert!(said.contains("hard-eng check --base <commit>"), "{said}");
    assert_eq!(made(&repo)?, "0");
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "");
    Ok(())
}

#[test]
fn with_no_packages_installed_setup_stops_before_the_commit() -> Fine {
    let repo = old_project("setup-bare")?;
    fs::remove_dir_all(repo.root.join("node_modules"))?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("no packages are installed"), "{said}");
    assert!(said.contains("bun install --frozen-lockfile"), "{said}");
    untouched(&repo)
}

/// The names of the files that the jobs of one `setup` run wrote.
fn evidence(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    let mut names = Vec::new();
    for tree in fs::read_dir(repo.records.join("setup"))? {
        for file in fs::read_dir(tree?.path())? {
            let name = file?.file_name().into_string();
            names.push(name.map_err(|_| "a name that is no UTF-8")?);
        }
    }
    names.sort();
    Ok(names)
}

#[test]
fn setup_runs_only_the_types_job_and_once_when_it_changes_nothing() -> Fine {
    let repo = old_project("setup-types-only")?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    let names = evidence(&repo)?;
    // The second kind holds the error output of the compiler.
    let is_of_types = |name: &String| name.starts_with("js-types") || name.starts_with("bun-");
    assert!(names.iter().all(is_of_types), "{names:?}");
    fs::remove_dir_all(&repo.records)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    let compiled = evidence(&repo)?
        .into_iter()
        .filter(|name| name.starts_with("js-types."))
        .filter(|name| name != "js-types.txt")
        .count();
    assert_eq!(compiled, 4, "one start for each package");
    Ok(())
}
