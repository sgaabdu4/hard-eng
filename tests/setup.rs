mod scratch;
mod support;
mod ws;

use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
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
        ws::command::link_tools(&repo.xdg.join("hard-eng/tools"))?;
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
    assert!(!said.contains("hard-eng branch-rules"), "{said}");
    assert_eq!(made(&repo)?, "0");
    // The merge button of GitHub goes around this machine, and setup says so without a question.
    fs::create_dir_all(repo.root.join(".github"))?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("hard-eng branch-rules --repo"), "{said}");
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

type During = (Repo, Option<i32>, String, i32);

/// Runs setup while a person writes a file, and says how setup ended and how often the person wrote.
fn worked_during(name: &str) -> Result<During, Box<dyn Error>> {
    let mut repo = old_project(name)?;
    fs::write(repo.root.join("notes.txt"), "mine 99999999\n")?;
    commit(&mut repo)?;
    let (root, records) = (repo.root.clone(), repo.records.clone());
    let is_over = Arc::new(AtomicBool::new(false));
    let over = Arc::clone(&is_over);
    let person = std::thread::spawn(move || {
        while !records.exists() && !over.load(Ordering::Relaxed) {
            // A loop that only yields can lose the processor for the whole run on a busy machine.
            std::thread::sleep(Duration::from_millis(1));
        }
        // The text never stands still, so the first and the last look at the files always differ.
        let mut edit = 0;
        loop {
            // Written over in place with one length, because Git refuses a file that is cut short while it reads.
            let mut notes = fs::OpenOptions::new()
                .write(true)
                .open(root.join("notes.txt"))?;
            notes.write_all(format!("mine {edit:08}\n").as_bytes())?;
            edit += 1;
            if over.load(Ordering::Relaxed) {
                return Ok::<i32, std::io::Error>(edit);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    let ran = setup(&repo);
    is_over.store(true, Ordering::Relaxed);
    let edits = person.join().map_err(|_| "the person stopped")??;
    let (code, said) = ran?;
    Ok((repo, code, said, edits))
}

#[test]
fn work_that_starts_during_the_run_stops_setup_or_stays_out_of_the_commit() -> Fine {
    let (mut repo, code, said, edits) = {
        let mut last = worked_during("setup-during")?;
        // On a busy machine the person can start after the last look at the files, and the commit is right then.
        for turn in 1..5 {
            if made(&last.0)? == "0" {
                break;
            }
            last = worked_during(&format!("setup-during-{turn}"))?;
        }
        last
    };
    assert_eq!(code, Some(1), "{edits} edits: {said}");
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
fn setup_links_each_add_on_as_a_skill_of_the_user_and_keeps_a_folder_of_the_user() -> Fine {
    let repo = bare_project(
        "setup-add-ons",
        &[
            ("pubspec.yaml", "name: a\n"),
            ("lib/a.dart", "void a() {}\n"),
        ],
    )?;
    let home = repo.xdg.join("hard-eng/home");
    let own = home.join(".agents/skills/he-diagrams");
    fs::create_dir_all(&own)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    for skills in [".claude/skills", ".agents/skills"] {
        for name in ["trello-coordinator", "he-security-review"] {
            let skill = home.join(skills).join(name).join("SKILL.md");
            assert!(
                skill.is_file(),
                "no {}: {said}",
                hard_eng::git::shown(&skill)
            );
        }
    }
    assert!(home.join(".claude/skills/he-diagrams/SKILL.md").is_file());
    assert!(own.is_dir() && fs::read_link(&own).is_err(), "{said}");
    assert!(said.contains("is a skill of your own"), "{said}");
    Ok(())
}

/// Runs tests of the board add-on on the scripts that this program links for the user, so that a change of the add-on
/// is judged through the program that carries it.
#[track_caller]
fn board_of_this_program(name: &str, test: &str) {
    let ran = || -> Result<(bool, String), Box<dyn Error>> {
        let repo = bare_project(name, &[("note.txt", "a\n")])?;
        setup(&repo)?;
        let top = repo.root.parent().ok_or("no folder above")?.join("board");
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("addons/board/tests");
        fs::create_dir_all(top.join("tests"))?;
        for file in fs::read_dir(tests)? {
            let file = file?;
            if file.file_type()?.is_file() {
                fs::copy(file.path(), top.join("tests").join(file.file_name()))?;
            }
        }
        let skill = repo
            .xdg
            .join("hard-eng/home/.agents/skills/trello-coordinator");
        symlink(skill.join("scripts"), top.join("scripts"))?;
        let out = Command::new("python3")
            .args([
                "-I",
                "-B",
                "tests/run.py",
                "--one",
                "tests",
                "report.json",
                test,
            ])
            .current_dir(&top)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").ok_or("no PATH")?)
            .env("TMPDIR", &top)
            .output()?;
        let report = fs::read_to_string(top.join("report.json"))?;
        let report: serde_json::Value = serde_json::from_str(&report)?;
        let passed = report["passed"] == serde_json::json!([test]);
        Ok((passed, text(&out.stdout) + &text(&out.stderr)))
    };
    let (passed, said) = ran().unwrap_or_else(|error| (false, error.to_string()));
    assert!(passed, "{test}: {said}");
}

#[test]
fn a_reply_of_the_linked_board_add_on_hides_no_request_that_came_after_the_read() {
    board_of_this_program(
        "board-reply",
        "test_requests.Requests.test_our_reply_hides_no_request_that_came_after_the_read",
    );
}

#[test]
fn the_linked_board_add_on_lists_a_picture_or_description_edit_by_hand() {
    board_of_this_program(
        "board-picture",
        "test_requests.Requests.test_a_picture_or_description_by_hand_is_listed",
    );
}

#[test]
fn the_linked_board_add_on_says_what_of_a_refused_request_is_the_cause() {
    board_of_this_program(
        "board-refusal",
        "test_faults.Faults.test_a_401_names_what_trello_refused",
    );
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

const SHARED_DIR: &str = "packages/shared";
const ONE: &str = "export const one = 1;\n";

fn settings(body: &str) -> String {
    format!("{{\n  // The settings of the package.\n  {body}\n}}\n")
}

/// The old project with these files in the shared package, committed.
fn widening(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = old_project(name)?;
    for (file, content) in files {
        support::write(&repo.root.join(SHARED_DIR), file, content)?;
    }
    if !files.is_empty() {
        commit(&mut repo)?;
    }
    Ok(repo)
}

fn parsed(repo: &Repo, file: &str) -> Result<serde_json::Value, Box<dyn Error>> {
    let text = fs::read_to_string(repo.root.join(SHARED_DIR).join(file))?;
    Ok(jsonc_parser::parse_to_serde_value(
        text.trim_start_matches('\u{feff}'),
        &Default::default(),
    )?)
}

fn second_run_changes_nothing(repo: &mut Repo) -> Fine {
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let (_, said) = setup(repo)?;
    assert!(said.contains("nothing to change"), "{said}");
    assert_eq!(made(repo)?, "0");
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "");
    Ok(())
}

#[test]
fn a_file_that_the_settings_leave_out_goes_into_files_and_a_whole_folder_into_include() -> Fine {
    let held = settings(
        "\"extends\": \"../../tsconfig.base.json\",\n  \"include\": [\"src\", \"scripts\", \"gone\"],\n  \"exclude\": [\"scripts/**/*.test.mjs\"],",
    );
    let mut repo = widening(
        "setup-widen",
        &[
            ("tsconfig.json", &held),
            ("scripts/run.mjs", ONE),
            ("scripts/run.test.mjs", ONE),
            ("performance/b.test.mjs", ONE),
            ("performance/a.test.mjs", ONE),
            ("vite.config.mobile.ts", ONE),
            ("budget.config.ts", ONE),
        ],
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(made(&repo)?, "1");
    let now = parsed(&repo, "tsconfig.json")?;
    assert_eq!(
        now["include"],
        serde_json::json!(["src", "scripts", "gone", "performance"])
    );
    assert_eq!(
        now["files"],
        serde_json::json!([
            "budget.config.ts",
            "scripts/run.test.mjs",
            "vite.config.mobile.ts"
        ])
    );
    assert_eq!(now["exclude"], serde_json::json!(["scripts/**/*.test.mjs"]));
    let text = fs::read_to_string(repo.root.join(SHARED))?;
    assert!(text.contains("// The settings of the package."), "{text}");
    second_run_changes_nothing(&mut repo)?;
    repo.append("packages/shared/src/text.ts", "export const size = 8;\n")?;
    let checked = repo.run("check")?;
    assert!(checked.status.success(), "{}", ws::text(&checked.stderr));
    Ok(())
}

#[test]
fn files_with_no_include_anywhere_keeps_the_default_include() -> Fine {
    let held =
        settings("\"extends\": \"../../tsconfig.base.json\",\n  \"exclude\": [\"performance\"]");
    let mut repo = widening(
        "setup-widen-default",
        &[
            ("tsconfig.json", &held),
            ("performance/a.ts", ONE),
            ("performance/b.ts", ONE),
        ],
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    let now = parsed(&repo, "tsconfig.json")?;
    assert_eq!(now["include"], serde_json::json!(["**/*"]));
    assert_eq!(
        now["files"],
        serde_json::json!(["performance/a.ts", "performance/b.ts"])
    );
    second_run_changes_nothing(&mut repo)
}

#[test]
fn a_folder_that_exclude_matches_goes_into_files_and_not_into_include() -> Fine {
    let held = settings(
        "\"extends\": \"../../tsconfig.base.json\",\n  \"include\": [\"src\"],\n  \"exclude\": [\"**/*.test.mjs\"]",
    );
    let mut repo = widening(
        "setup-widen-excluded",
        &[
            ("tsconfig.json", &held),
            ("performance/a.test.mjs", ONE),
            ("performance/b.test.mjs", ONE),
        ],
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    let now = parsed(&repo, "tsconfig.json")?;
    assert_eq!(now["include"], serde_json::json!(["src"]));
    assert_eq!(
        now["files"],
        serde_json::json!(["performance/a.test.mjs", "performance/b.test.mjs"])
    );
    second_run_changes_nothing(&mut repo)
}

#[test]
fn an_inherited_include_and_inherited_files_stay_in_force() -> Fine {
    let base = "{\n  \"extends\": \"../../../tsconfig.base.json\",\n  \"files\": [\"../extra/kept.ts\"],\n  \"include\": [\"../src\"]\n}\n";
    let held = settings("\"extends\": \"./config/base.json\"");
    let mut repo = widening(
        "setup-widen-inherited",
        &[
            ("tsconfig.json", &held),
            ("config/base.json", base),
            ("extra/kept.ts", ONE),
            ("scripts/tool.ts", ONE),
        ],
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    let now = parsed(&repo, "tsconfig.json")?;
    assert_eq!(
        now["files"],
        serde_json::json!(["extra/kept.ts", "scripts/tool.ts"])
    );
    assert!(now.get("include").is_none(), "{now}");
    let kept = fs::read_to_string(repo.root.join(SHARED_DIR).join("config/base.json"))?;
    assert_eq!(kept, base);
    second_run_changes_nothing(&mut repo)
}

const WRONG: &str = "/** @type {number} */\nexport const size = \"one\";\n";

#[test]
fn a_package_with_no_settings_gets_new_ones_and_its_type_errors_are_named() -> Fine {
    let mut repo = widening(
        "setup-new-settings",
        &[("tools/run.mjs", WRONG), (".tools/dot.mjs", ONE)],
    )?;
    fs::remove_file(repo.root.join(SHARED))?;
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("packages/shared/tools/run.mjs:2 "), "{said}");
    assert!(said.contains("1 finding of js-types is left"), "{said}");
    assert_eq!(made(&repo)?, "1");
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "");
    let added = git(
        &repo.root,
        &[
            "show",
            "--name-only",
            "--diff-filter=A",
            "--format=",
            "HEAD",
        ],
    )?;
    assert_eq!(added, SHARED);
    assert_eq!(
        parsed(&repo, "tsconfig.json")?,
        serde_json::json!({
            "compilerOptions": {
                "strict": true,
                "allowJs": true,
                "checkJs": true,
                "noEmit": true,
                "module": "Preserve",
                "moduleResolution": "bundler",
                "allowImportingTsExtensions": true,
                "jsx": "react-jsx",
                "target": "ESNext",
                "skipLibCheck": true,
                "types": ["bun"]
            },
            "include": ["**/*"],
            "files": [".tools/dot.mjs"]
        })
    );
    assert_eq!(
        fs::read_to_string(repo.root.join("packages/shared/tools/run.mjs"))?,
        WRONG
    );
    second_run_changes_nothing(&mut repo)
}

#[test]
fn a_new_settings_file_keeps_the_root_settings_that_bun_reads() -> Fine {
    let mut repo = widening(
        "setup-new-extends",
        &[(
            "tools/four.ts",
            "import { two } from \"#util/two\";\nexport const four: number = two + two;\nconsole.log(four);\n",
        )],
    )?;
    fs::remove_file(repo.root.join(SHARED))?;
    support::write(&repo.root, "util/two.ts", "export const two = 2;\n")?;
    let above = "{ \"compilerOptions\": { \"strict\": true, \"noEmit\": true, \"module\": \"ESNext\", \"moduleResolution\": \"bundler\", \"target\": \"ES2022\", \"types\": [], \"composite\": true, \"rootDir\": \"util\", \"declaration\": true, \"isolatedDeclarations\": true, \"noImplicitAny\": false, \"jsx\": \"react\", \"paths\": { \"#util/*\": [\"./util/*\"], \"#own/*\": [\"./packages/shared/own/*\"] } }, \"files\": [\"util/two.ts\"], \"exclude\": [\"packages\"] }\n";
    support::write(&repo.root, "tsconfig.json", above)?;
    commit(&mut repo)?;
    let bun = fs::read_dir(ws::command::bun_dir()?)?
        .filter_map(Result::ok)
        .find(|entry| entry.path().is_dir())
        .ok_or("the pinned Bun is not installed")?
        .path()
        .join("bun");
    let run = || -> Result<String, Box<dyn Error>> {
        let mut command = hard_eng::work::tool_command(&bun, &repo.root);
        let out = command.arg("packages/shared/tools/four.ts").output()?;
        Ok(text(&out.stdout) + &text(&out.stderr))
    };
    assert_eq!(run()?, "4\n");
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(run()?, "4\n");
    let new = parsed(&repo, "tsconfig.json")?;
    assert!(new.get("extends").is_none(), "{new}");
    let options = &new["compilerOptions"];
    assert_eq!(options["jsx"], "react");
    assert_eq!(
        options["paths"],
        serde_json::json!({ "#util/*": ["../../util/*"], "#own/*": ["./own/*"] })
    );
    assert!(options.get("isolatedDeclarations").is_none(), "{new}");
    second_run_changes_nothing(&mut repo)
}

#[test]
fn a_file_that_needs_a_second_pass_of_the_format_tool_is_ready_after_setup() -> Fine {
    let mut repo = old_project("setup-format-twice")?;
    let wild = "type U<T, P> = (\n  // one of two\n  { a: T; } | { b: T }) & { d: P };\nexport type { U };\n";
    support::write(&repo.root, "packages/shared/src/wild.ts", wild)?;
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    second_run_changes_nothing(&mut repo)
}

#[test]
fn a_new_settings_file_is_removed_when_the_commit_fails() -> Fine {
    let mut repo = widening("setup-new-removed", &[])?;
    fs::remove_file(repo.root.join(SHARED))?;
    commit(&mut repo)?;
    hook(&repo, "pre-commit", "exit 1")?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("Each file is as it was before"), "{said}");
    assert!(!repo.root.join(SHARED).exists(), "{said}");
    assert_eq!(made(&repo)?, "0");
    assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "");
    Ok(())
}

#[test]
fn settings_above_or_beside_that_read_the_files_stop_a_new_settings_file() -> Fine {
    let mut repo = widening("setup-covered-above", &[])?;
    fs::remove_file(repo.root.join(SHARED))?;
    let above = "{ \"extends\": \"./tsconfig.base.json\", \"include\": [\"packages/shared\"] }\n";
    fs::write(repo.root.join("tsconfig.json"), above)?;
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(!repo.root.join(SHARED).exists(), "{said}");
    assert!(said.contains("tsconfig.json above already reads"), "{said}");

    fs::remove_file(repo.root.join("tsconfig.json"))?;
    support::write(&repo.root, "packages/shared/jsconfig.json", "{}\n")?;
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(!repo.root.join(SHARED).exists(), "{said}");
    assert!(said.contains("packages/shared/jsconfig.json"), "{said}");
    Ok(())
}

#[test]
fn with_references_a_file_goes_into_the_nearest_settings_file() -> Fine {
    let root = "{ \"files\": [], \"references\": [{ \"path\": \"./tsconfig.lib.json\" }, { \"path\": \"./test\" }] }\n";
    let lib = "{ \"extends\": \"../../tsconfig.base.json\", \"include\": [\"src\"] }\n";
    let test = "{ \"extends\": \"../../../tsconfig.base.json\", \"include\": [\"a.ts\"] }\n";
    let mut repo = widening(
        "setup-references",
        &[
            ("tsconfig.json", root),
            ("tsconfig.lib.json", lib),
            ("test/tsconfig.json", test),
            ("test/a.ts", ONE),
            ("test/b.ts", ONE),
            ("tool.ts", ONE),
        ],
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(
        parsed(&repo, "test/tsconfig.json")?["files"],
        serde_json::json!(["b.ts"])
    );
    assert_eq!(
        parsed(&repo, "tsconfig.lib.json")?["files"],
        serde_json::json!(["tool.ts"])
    );
    let kept = fs::read_to_string(repo.root.join(SHARED))?;
    assert_eq!(kept, root);
    second_run_changes_nothing(&mut repo)
}

#[test]
fn with_two_references_as_near_setup_changes_nothing_and_names_the_files() -> Fine {
    let root = "{ \"files\": [], \"references\": [{ \"path\": \"./tsconfig.app.json\" }, { \"path\": \"./tsconfig.node.json\" }] }\n";
    let app = "{ \"extends\": \"../../tsconfig.base.json\", \"include\": [\"src\"] }\n";
    let node = "{ \"extends\": \"../../tsconfig.base.json\", \"include\": [\"vite.config.ts\"] }\n";
    let repo = widening(
        "setup-references-unsure",
        &[
            ("tsconfig.json", root),
            ("tsconfig.app.json", app),
            ("tsconfig.node.json", node),
            ("vite.config.ts", ONE),
            ("tool.ts", ONE),
        ],
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("cannot tell which settings file")
            && said.contains("packages/shared/tool.ts"),
        "{said}"
    );
    for file in ["tsconfig.app.json", "tsconfig.node.json"] {
        let now = parsed(&repo, file)?;
        assert!(now.get("files").is_none(), "{now}");
        assert_eq!(now["include"].as_array().map(Vec::len), Some(1), "{now}");
    }
    Ok(())
}

fn pinned_bun() -> Result<String, Box<dyn Error>> {
    let lock = hard_eng::tools::embedded_lock()?;
    Ok(lock.tools.get("bun").ok_or("no bun")?.version.clone())
}

/// The old project with these fields in the root manifest and this `.bun-version`, committed.
fn pinning(name: &str, fields: &str, file: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = old_project(name)?;
    let at = "\"type\": \"module\",\n";
    repo.edit("package.json", |text| {
        text.replace(at, &format!("{at}  {fields},\n"))
    })?;
    fs::write(repo.root.join(".bun-version"), file)?;
    commit(&mut repo)?;
    Ok(repo)
}

#[test]
fn a_pin_of_another_bun_gets_the_bun_of_hard_eng_in_the_setup_commit() -> Fine {
    let bun = pinned_bun()?;
    let fields = "\"packageManager\": \"bun@0.0.1+sha512.abc\",\n  \"engines\": { \"node\": \">=20\", \"bun\": \"0.0.1\" }";
    let mut repo = pinning("setup-pin", fields, "v0.0.1\n")?;
    let before = fs::read_to_string(repo.root.join("package.json"))?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(made(&repo)?, "1");
    assert_eq!(
        fs::read_to_string(repo.root.join("package.json"))?,
        before
            .replace("bun@0.0.1+sha512.abc", &format!("bun@{bun}"))
            .replace("\"bun\": \"0.0.1\"", &format!("\"bun\": \"{bun}\""))
    );
    let file = fs::read_to_string(repo.root.join(".bun-version"))?;
    assert_eq!(file, format!("v{bun}\n"));
    for told in [
        format!("package.json: packageManager is bun@{bun}"),
        format!("package.json: engines.bun is {bun}"),
        format!(".bun-version is {bun}"),
        "Use that version in CI too".to_owned(),
    ] {
        assert!(said.contains(&told), "{told}: {said}");
    }
    second_run_changes_nothing(&mut repo)
}

#[test]
fn a_pin_in_the_file_of_a_version_manager_gets_the_bun_of_hard_eng() -> Fine {
    let bun = pinned_bun()?;
    let fields = "\"devEngines\": { \"runtime\": [{ \"name\": \"node\", \"version\": \"0.0.1\" }, { \"name\": \"bun\", \"version\": \"0.0.1\" }] }";
    let mut repo = pinning("setup-pin-tools", fields, "bun-v0.0.1\n")?;
    let files = [
        (".tool-versions", "node 0.0.1\nbun  0.0.1 0.0.2 # own\n"),
        (
            "mise.toml",
            "[tools]\nnode = \"0.0.1\"\nbun = \"0.0.1\" # own\n",
        ),
        (
            ".mise.toml",
            "[tools.bun]\npostinstall = \"0.0.1\"\nversion = '0.0.1'\n",
        ),
    ];
    for (name, text) in files {
        fs::write(repo.root.join(name), text)?;
    }
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    for (name, old) in files {
        let now = fs::read_to_string(repo.root.join(name))?;
        let wanted = match name {
            ".tool-versions" => old.replace("bun  0.0.1", &format!("bun  {bun}")),
            "mise.toml" => old.replace("bun = \"0.0.1\"", &format!("bun = \"{bun}\"")),
            _ => old.replace("'0.0.1'", &format!("'{bun}'")),
        };
        assert_eq!(now, wanted, "{name}");
        assert!(said.contains(&format!("bun in {name} is {bun}")), "{said}");
    }
    let manifest = fs::read_to_string(repo.root.join("package.json"))?;
    assert!(manifest.contains("\"name\": \"node\", \"version\": \"0.0.1\""));
    assert!(manifest.contains(&format!("\"name\": \"bun\", \"version\": \"{bun}\"")));
    let file = fs::read_to_string(repo.root.join(".bun-version"))?;
    assert_eq!(file, format!("bun-v{bun}\n"));
    second_run_changes_nothing(&mut repo)?;
    fs::write(repo.root.join(".gitignore"), "/mise.toml\n")?;
    git(&repo.root, &["rm", "-q", "--cached", "mise.toml"])?;
    commit(&mut repo)?;
    let own = "[tools]\nbun = \"0.0.1\"\n";
    fs::write(repo.root.join("mise.toml"), own)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(fs::read_to_string(repo.root.join("mise.toml"))?, own);
    Ok(())
}

#[test]
fn a_pin_of_this_bun_a_range_and_another_manager_stay_as_they_are() -> Fine {
    let bun = pinned_bun()?;
    let same = format!("\"packageManager\": \"bun@{bun}+sha512.abc\"");
    let other = "\"packageManager\": \"pnpm@0.0.1\",\n  \"engines\": { \"bun\": \">=0.0.1\" }";
    for (at, (fields, file)) in [
        (same.as_str(), format!("{bun}\n")),
        (other, "latest\n".into()),
    ]
    .into_iter()
    .enumerate()
    {
        let repo = pinning(&format!("setup-pin-kept-{at}"), fields, &file)?;
        let before = fs::read_to_string(repo.root.join("package.json"))?;
        let (code, said) = setup(&repo)?;
        assert_eq!(code, Some(0), "{said}");
        assert_eq!(fs::read_to_string(repo.root.join("package.json"))?, before);
        assert_eq!(fs::read_to_string(repo.root.join(".bun-version"))?, file);
        assert!(!said.contains("CI"), "{said}");
    }
    Ok(())
}

#[test]
fn a_package_of_only_javascript_below_settings_that_read_nothing_gets_new_ones() -> Fine {
    let mut repo = old_project("setup-new-mjs")?;
    let above = "{ \"extends\": \"./tsconfig.base.json\", \"files\": [] }\n";
    fs::write(repo.root.join("tsconfig.json"), above)?;
    let package = repo.root.join("packages/app-two");
    fs::remove_dir_all(package.join("src"))?;
    fs::remove_file(package.join("tsconfig.json"))?;
    support::write(&package, "run.mjs", ONE)?;
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains("packages/app-two/tsconfig.json: new"),
        "{said}"
    );
    assert!(repo.root.join("packages/app-two/tsconfig.json").is_file());
    assert_eq!(fs::read_to_string(repo.root.join("tsconfig.json"))?, above);
    second_run_changes_nothing(&mut repo)
}

#[test]
fn a_file_outside_the_root_dir_of_the_settings_is_named_and_not_added() -> Fine {
    let held = settings(
        "\"extends\": \"../../tsconfig.base.json\",\n  \"compilerOptions\": { \"rootDir\": \"src\" },\n  \"include\": [\"src\"],\n  \"exclude\": [\"src/skipped.ts\"]",
    );
    let repo = widening(
        "setup-root-dir",
        &[
            ("tsconfig.json", &held),
            ("src/skipped.ts", ONE),
            ("tool.ts", ONE),
        ],
    )?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("rootDir") && said.contains("packages/shared/tool.ts"),
        "{said}"
    );
    assert!(!said.contains("TS6059"), "{said}");
    assert_eq!(
        parsed(&repo, "tsconfig.json")?["files"],
        serde_json::json!(["src/skipped.ts"])
    );
    Ok(())
}

/// The fixture has no types of Node, and Git ignores this folder.
fn types_of_node(repo: &Repo) -> Fine {
    let folder = repo.root.join("node_modules/@types/node");
    support::write(
        &folder,
        "package.json",
        "{ \"name\": \"@types/node\", \"version\": \"1.0.0\" }\n",
    )?;
    support::write(
        &folder,
        "index.d.ts",
        "declare const process: { readonly pid: number };\n",
    )
}

#[test]
fn an_added_test_of_bun_brings_the_types_of_bun_to_a_list_without_them() -> Fine {
    const TESTED: &str = "import { expect, test } from \"bun:test\";\ntest(\"one is one\", () => {\n  expect(1).toBe(1);\n});\n";
    for (name, options, content, file, wanted) in [
        (
            "own",
            "\"types\": [\"node\"]",
            TESTED,
            "tests/a.test.ts",
            Some(vec!["node", "bun"]),
        ),
        (
            "empty",
            "\"types\": []",
            TESTED,
            "tests/a.test.ts",
            Some(vec!["bun"]),
        ),
        ("other", "\"types\": []", ONE, "tests/a.ts", Some(vec![])),
        (
            "held",
            "\"types\": [\"bun\"]",
            TESTED,
            "tests/a.test.ts",
            Some(vec!["bun"]),
        ),
    ] {
        let held = settings(&format!(
            "\"extends\": \"../../tsconfig.base.json\",\n  \"compilerOptions\": {{ {options} }},\n  \"include\": [\"src\"]"
        ));
        let repo = widening(
            &format!("setup-widen-types-{name}"),
            &[("tsconfig.json", &held), (file, content)],
        )?;
        types_of_node(&repo)?;
        let (_, said) = setup(&repo)?;
        assert!(!said.contains("cannot be trusted"), "{name}: {said}");
        let now = parsed(&repo, "tsconfig.json")?;
        assert_eq!(now["files"], serde_json::json!([file]), "{name}: {said}");
        assert_eq!(
            now["compilerOptions"]["types"],
            serde_json::json!(wanted),
            "{name}: {said}"
        );
    }
    let above = "{ \"compilerOptions\": { \"types\": [\"node\"] }, \"extends\": \"../../tsconfig.base.json\" }\n";
    let held = settings("\"extends\": \"./above.json\",\n  \"include\": [\"src\"]");
    let repo = widening(
        "setup-widen-types-above",
        &[
            ("above.json", above),
            ("tsconfig.json", &held),
            ("tests/a.test.ts", TESTED),
        ],
    )?;
    types_of_node(&repo)?;
    let (_, said) = setup(&repo)?;
    let now = parsed(&repo, "tsconfig.json")?;
    assert_eq!(
        now["compilerOptions"]["types"],
        serde_json::json!(["node", "bun"]),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_settings_file_that_extends_a_widened_one_keeps_its_own_files() -> Fine {
    let own = "\"extends\": \"../tsconfig.json\"";
    for (name, include, heir, wanted) in [
        (
            "own",
            ",\n  \"include\": [\"src\"]",
            ",\n  \"include\": [\"*.ts\"]",
            ["[\"*.ts\"]", "[]"],
        ),
        (
            "taken",
            ",\n  \"include\": [\"src\", \"e2e\"]",
            "",
            ["[\"../src\",\"../e2e\"]", "[]"],
        ),
        ("open", "", "", ["[\"**/*\"]", "[]"]),
    ] {
        let held = settings(&format!(
            "\"extends\": \"../../tsconfig.base.json\"{include}"
        ));
        let repo = widening(
            &format!("setup-heir-{name}"),
            &[
                ("tsconfig.json", &held),
                ("e2e/tsconfig.json", &format!("{{ {own}{heir} }}\n")),
                ("e2e/page.ts", ONE),
                (".tools/one.ts", ONE),
                ("tools/two.ts", ONE),
                ("tools/three.ts", ONE),
            ],
        )?;
        let (_, said) = setup(&repo)?;
        let base = parsed(&repo, "tsconfig.json")?.to_string();
        assert!(base.contains(".tools/one.ts"), "{name}: {base} {said}");
        let now = parsed(&repo, "e2e/tsconfig.json")?;
        let lists = [&now["include"], &now["files"]].map(|list| list.to_string());
        assert_eq!(lists, wanted, "{name}: {said}");
    }
    Ok(())
}

#[test]
fn a_test_of_bun_stays_out_of_a_list_with_the_types_of_another_runtime() -> Fine {
    const TESTED: &str = "import { expect, test } from \"bun:test\";\ntest(\"one is one\", () => {\n  expect(1).toBe(1);\n});\n";
    for (name, types) in [
        ("package", "@cloudflare/workers-types"),
        ("file", "./worker-configuration.d.ts"),
    ] {
        let held = settings(&format!(
            "\"extends\": \"../../tsconfig.base.json\",\n  \"compilerOptions\": {{ \"types\": [\"{types}\"] }},\n  \"include\": [\"src\"]"
        ));
        let mut repo = widening(
            &format!("setup-widen-workers-{name}"),
            &[
                ("tsconfig.json", &held),
                ("worker-configuration.d.ts", "declare const HELD: string;\n"),
                ("tests/a.test.ts", TESTED),
                ("tests/b.ts", ONE),
            ],
        )?;
        for test in ["clock", "list", "money", "text"] {
            let path = format!("{SHARED_DIR}/src/{test}.test.ts");
            fs::remove_file(repo.root.join(path))?;
        }
        commit(&mut repo)?;
        types_of_node(&repo)?;
        let types_folder = repo.root.join("node_modules/@cloudflare/workers-types");
        fs::create_dir_all(&types_folder)?;
        fs::write(
            types_folder.join("index.d.ts"),
            "declare const HELD: string;\n",
        )?;
        let (code, said) = setup(&repo)?;
        assert_eq!(code, Some(1), "{name}: {said}");
        let now = parsed(&repo, "tsconfig.json")?;
        assert_eq!(now["compilerOptions"]["types"], serde_json::json!([types]));
        let files = now["files"].to_string();
        assert!(files.contains("tests/b.ts"), "{name}: {files}");
        assert!(!files.contains("a.test.ts"), "{name}: {files}");
        assert!(
            said.contains("Next step: split packages/shared/tsconfig.json in three"),
            "{name}: {said}"
        );
        // The step, done as it is told.
        const EMIT: &str = "\"composite\": true, \"noEmit\": false, \"emitDeclarationOnly\": true";
        let shared = repo.root.join(SHARED_DIR);
        let text = fs::read_to_string(shared.join("tsconfig.json"))?;
        let own = text.replacen("\"types\"", &format!("{EMIT}, \"types\""), 1);
        support::write(&shared, "tsconfig.src.json", &own)?;
        let bun = format!(
            "{{ \"extends\": \"../tsconfig.src.json\", \"compilerOptions\": {{ \"types\": [\"bun\"], {EMIT} }}, \"files\": [], \"include\": [\".\", \"../src\"] }}\n"
        );
        support::write(&shared, "tests/tsconfig.json", &bun)?;
        let split = "{ \"extends\": \"../../tsconfig.base.json\", \"files\": [], \"references\": [{ \"path\": \"./tsconfig.src.json\" }, { \"path\": \"./tests\" }] }\n";
        support::write(&shared, "tsconfig.json", split)?;
        support::write(
            &shared,
            "tests/a.test.ts",
            &format!(
                "import {{ addDays }} from \"../src/clock\";\n{TESTED}\ntest(\"day\", () => {{\n  expect(addDays).toBeDefined();\n}});\n"
            ),
        )?;
        commit(&mut repo)?;
        let (code, said) = setup(&repo)?;
        assert_eq!(code, Some(0), "{name}: {said}");
    }
    Ok(())
}

#[test]
fn a_type_file_of_a_tool_that_the_settings_leave_out_stays_out() -> Fine {
    // Its global types would hide the ones of the page.
    const MADE: &str = "/* eslint-disable */\n// Generated by Wrangler by running `wrangler types` (hash: 0123)\ninterface Response {\n  json(): number;\n}\n";
    const OWN: &str = "declare const HELD: string;\n";
    let held = settings("\"extends\": \"../../tsconfig.base.json\",\n  \"include\": [\"src\"]");
    let mut repo = widening(
        "setup-widen-made-types",
        &[
            ("tsconfig.json", &held),
            ("worker-configuration.d.ts", MADE),
            ("types/env.d.ts", MADE),
            ("types/own.d.ts", OWN),
        ],
    )?;
    let (code, said) = setup(&repo)?;
    let now = parsed(&repo, "tsconfig.json")?;
    assert_eq!(
        now["files"],
        serde_json::json!(["types/own.d.ts"]),
        "{said}"
    );
    assert_eq!(now["include"], serde_json::json!(["src"]), "{said}");
    assert_eq!(code, Some(0), "{said}");
    second_run_changes_nothing(&mut repo)?;

    // A header that a change puts on a file of a person frees nothing.
    let config = repo.root.join(SHARED);
    let without = fs::read_to_string(&config)?.replace("\"types/own.d.ts\"", "");
    fs::write(&config, without)?;
    let claimed = format!(
        "{}{OWN}",
        MADE.split_inclusive('\n').take(2).collect::<String>()
    );
    support::write(&repo.root.join(SHARED_DIR), "types/own.d.ts", &claimed)?;
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let unlisted = |file: &str| {
        said.lines().any(|line| {
            line.starts_with(&format!("{SHARED_DIR}/{file}"))
                && line.contains("not in the compiled set")
        })
    };
    assert!(unlisted("types/own.d.ts"), "{said}");
    assert!(!unlisted("types/env.d.ts"), "{said}");
    Ok(())
}

#[test]
fn a_place_that_git_ignores_or_that_holds_a_link_gets_no_new_settings_file() -> Fine {
    let mut repo = widening("setup-covered-place", &[])?;
    fs::remove_file(repo.root.join(SHARED))?;
    fs::write(
        repo.root.join(".gitignore"),
        "node_modules\npackages/shared/tsconfig.json\n",
    )?;
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("Git ignores packages/shared/tsconfig.json"),
        "{said}"
    );
    assert!(!repo.root.join(SHARED).exists(), "{said}");

    fs::write(repo.root.join(".gitignore"), "node_modules\n")?;
    symlink("nowhere.json", repo.root.join(SHARED))?;
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("packages/shared/tsconfig.json is no regular file"),
        "{said}"
    );
    assert!(fs::symlink_metadata(repo.root.join(SHARED))?.is_symlink());
    Ok(())
}

/// What the formatter of a project with these settings makes of the file.
fn formatted(repo: &Repo, file: &str, flags: &[&str]) -> Fine {
    let bun = ws::hard_eng(Path::new(ws::FIXTURE), &["tools", "path", "bun"])?;
    let out = Command::new(text(&bun.stdout).trim())
        .args(["--config=/dev/null", "fmt", "--no-script", "--no-config"])
        .args(flags)
        .arg(file)
        .current_dir(&repo.root)
        .output()?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    Ok(())
}

#[test]
fn the_types_for_text_from_outside_move_out_of_the_folder_of_the_old_version() -> Fine {
    const READER: &str = "packages/app-one/tsconfig.json";
    const PLACE: &str = "untrusted-input.d.ts";
    let mut repo = old_project("setup-untrusted-types")?;
    let types = include_str!("../text/untrusted-input.d.ts");
    fs::create_dir(repo.root.join(".hooks"))?;
    fs::write(repo.root.join(".hooks/untrusted-input.d.ts"), types)?;
    let include = |text: String| {
        text.replace(
            "\"include\": [",
            "\"include\": [\"../../.hooks/untrusted-input.d.ts\", ",
        )
    };
    repo.edit(READER, include)?;
    assert!(fs::read_to_string(repo.root.join(READER))?.contains(".hooks/"));
    commit(&mut repo)?;
    let (code, said) = setup(&repo)?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains(PLACE) && said.contains(READER), "{said}");
    assert_eq!(fs::read_to_string(repo.root.join(PLACE))?, types);
    let settings = fs::read_to_string(repo.root.join(READER))?;
    assert!(
        settings.contains("\"../../untrusted-input.d.ts\""),
        "{settings}"
    );
    // The change that setup makes passes, also when a tool of the project gives the file another format.
    let of_file = |repo: &Repo, file: &str| -> Result<Vec<String>, Box<dyn Error>> {
        let out = repo.run("check")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        let named = said
            .lines()
            .filter(|line| line.starts_with(&format!("{file}:")));
        Ok(named.map(str::to_owned).collect())
    };
    let of_place = |repo: &Repo| of_file(repo, PLACE);
    git(&repo.root, &["rm", "-r", "-q", ".hooks"])?;
    assert_eq!(of_place(&repo)?, Vec::<String>::new());
    for flags in [
        &["--use-tabs"][..],
        &["--no-semi", "--single-quote", "--print-width", "200"],
        &["--print-width", "20", "--trailing-comma", "none"],
    ] {
        fs::write(repo.root.join(PLACE), types)?;
        formatted(&repo, PLACE, flags)?;
        assert_ne!(fs::read_to_string(repo.root.join(PLACE))?, types);
        assert_eq!(of_place(&repo)?, Vec::<String>::new(), "{flags:?}");
    }
    // Another grouping is another text, with the same words.
    fs::write(
        repo.root.join(PLACE),
        types.replace("T & any[]", "(T & any)[]"),
    )?;
    assert_ne!(of_place(&repo)?, Vec::<String>::new());
    // Text of a person in it is judged.
    fs::write(
        repo.root.join(PLACE),
        format!("{types}\ndeclare const open: any;\n"),
    )?;
    let named = of_place(&repo)?;
    assert!(
        named.iter().any(|line| line.contains("no-explicit-any")),
        "{named:?}"
    );
    fs::write(repo.root.join(PLACE), types)?;
    // The old place is free only while it says what the older version wrote there.
    const OLD: &str = ".hooks/untrusted-input.d.ts";
    fs::create_dir(repo.root.join(".hooks"))?;
    fs::write(repo.root.join(OLD), types)?;
    formatted(&repo, OLD, &["--no-semi"])?;
    assert_eq!(of_file(&repo, OLD)?, Vec::<String>::new());
    fs::write(
        repo.root.join(OLD),
        format!("{types}\ndeclare const open: any;\n"),
    )?;
    let named = of_file(&repo, OLD)?;
    assert!(
        named.iter().any(|line| line.contains("no-explicit-any")),
        "{named:?}"
    );
    fs::remove_dir_all(repo.root.join(".hooks"))?;
    commit(&mut repo)?;
    second_run_changes_nothing(&mut repo)?;
    fs::write(
        repo.root.join(WIDE),
        "export const wide: string = JSON.parse(\"{}\").name;\n",
    )?;
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert!(said.contains("app-one/src/wide.ts:1 TS"), "{said}");
    Ok(())
}

#[test]
fn setup_works_with_the_line_ends_of_windows_and_a_hook_that_wants_a_kind_of_change() -> Fine {
    let mut repo = old_project("setup-crlf")?;
    fs::write(
        repo.root.join(".gitattributes"),
        "* text=auto eol=crlf\nnode_modules/** -text\n",
    )?;
    commit(&mut repo)?;
    // Git writes a file with its line ends only when it is not there.
    let held = git(&repo.root, &["ls-files", "packages"])?;
    for file in held.lines().filter(|file| !file.contains("node_modules")) {
        fs::remove_file(repo.root.join(file))?;
    }
    git(
        &repo.root,
        &["checkout", "-q", "-f", "HEAD", "--", "packages"],
    )?;
    assert!(fs::read_to_string(repo.root.join(SHARED))?.contains("\r\n"));
    let hooks = repo.root.join(".git/hooks");
    fs::create_dir_all(&hooks)?;
    let hook = hooks.join("commit-msg");
    fs::write(&hook, "#!/bin/sh\ngrep -qE '^(chore|fix|feat): ' \"$1\"\n")?;
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))?;
    for wanted in ["1", "1"] {
        let (code, said) = setup(&repo)?;
        assert_eq!(code, Some(0), "{said}");
        assert_eq!(made(&repo)?, wanted, "{said}");
        assert_eq!(git(&repo.root, &["status", "--porcelain"])?, "", "{said}");
    }
    let names = git(&repo.root, &["show", "--name-only", "--format=", "HEAD"])?;
    assert!(!names.contains("money.ts"), "{names}");
    Ok(())
}
