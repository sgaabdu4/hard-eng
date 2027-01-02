mod scratch;
mod ws;

use std::error::Error;
use std::fs;
use ws::{Repo, git, ready, text};

type Tested = Result<(), Box<dyn Error>>;

/// How many programs beside Git `check` and then `verify` start after each kind of change.
/// The number is exact, so a gain stays too. A higher one makes every task slower, so it needs a reason.
const MOST: [(&str, [usize; 2]); 5] = [
    ("a code edit", [10, 3]),
    ("nothing new", [0, 0]),
    ("a test edit", [8, 3]),
    ("a README line", [8, 3]),
    ("a new plan", [9, 3]),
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

#[test]
fn check_reads_the_design_rules_of_the_base_once_when_a_change_edits_them() -> Tested {
    let project = r#"{"schema_version":1,"deploy_units":[{"name":"app-one","path":"packages/app-one"}],"screens":{"library":["packages/shared/src/ui"]}}"#;
    // A named colour makes the own rules read the old copy too, so one read shows that it is shared.
    let rules = "---\ncolors:\n  ink: '#101010'\n---\n\n# Design\n\n- Blue links.\n";
    design_reads("work-counts-design", Some(project), rules, 1)
}

/// No screens, so no job `design`, and no colour, so none can have changed.
#[test]
fn check_does_not_read_the_old_design_when_the_new_one_names_no_colour() -> Tested {
    design_reads(
        "work-counts-no-colour",
        None,
        "# Design\n\n- Blue links.\n",
        0,
    )
}

fn design_reads(label: &str, project: Option<&str>, rules: &str, reads: usize) -> Tested {
    use std::os::unix::fs::PermissionsExt;
    let mut repo = ready(label)?;
    if let Some(project) = project {
        fs::write(repo.root.join("hard-eng.json"), project)?;
    }
    fs::write(repo.root.join("DESIGN.md"), rules)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "rules"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append("DESIGN.md", "- Round cards.\n")?;
    // Git is not in the list of started programs, so a `git` that writes a line counts it.
    let bin = repo.root.with_file_name("counted-git");
    let log = repo.root.with_file_name("git.log");
    fs::create_dir_all(&bin)?;
    let old = std::env::var("PATH")?;
    let wrapper = bin.join("git");
    let log_path = hard_eng::git::path_text(&log)?;
    fs::write(
        &wrapper,
        format!("#!/bin/sh\necho \"$*\" >> '{log_path}'\nPATH='{old}' exec git \"$@\"\n"),
    )?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))?;
    let path = format!("{}:{old}", hard_eng::git::path_text(&bin)?);
    let out = repo.run_with_env("check", &[("PATH", &path)])?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    if project.is_some() {
        assert!(repo.records(&["design"])?.contains_key("design"));
    }
    let log = fs::read_to_string(&log)?;
    let base = &repo.base;
    for read in [
        format!("ls-tree -r -z --name-only {base} -- DESIGN.md"),
        format!("show {base}:./DESIGN.md"),
    ] {
        let count = log.lines().filter(|line| line.ends_with(&read)).count();
        assert_eq!(count, reads, "{read}");
    }
    Ok(())
}

/// Each changed icon asks whether DESIGN.md names a colour, so the answer must not open the file again.
#[cfg(target_os = "linux")]
#[test]
fn check_opens_the_design_no_more_often_for_forty_changed_icons_than_for_one() -> Tested {
    let one = design_opens("work-counts-one-icon", 1)?;
    let forty = design_opens("work-counts-forty-icons", 40)?;
    // Two jobs that open the file at once can count as one open, so the counts may differ by a few.
    assert!(forty <= one + 3, "one icon: {one}, forty: {forty}");
    Ok(())
}

#[cfg(target_os = "linux")]
fn design_opens(label: &str, icons: usize) -> Result<usize, Box<dyn Error>> {
    use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
    let mut repo = ready(label)?;
    let rules = "---\ncolors:\n  ink: '#101010'\n---\n\n# Design\n";
    fs::write(repo.root.join("DESIGN.md"), rules)?;
    // Git reads a file again that is as new as its index, which would change the count from run to run.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "rules"])?;
    git(&repo.root, &["update-index", "--really-refresh"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let icon = "<svg xmlns=\"http://www.w3.org/2000/svg\">\n<path fill=\"#101010\"/>\n</svg>\n";
    fs::create_dir_all(repo.root.join("public"))?;
    for number in 0..icons {
        fs::write(repo.root.join(format!("public/icon{number}.svg")), icon)?;
    }
    let watch = Inotify::init(InitFlags::IN_NONBLOCK | InitFlags::IN_CLOEXEC)?;
    // Two events that are the same and not yet read count as one, so each close parts two opens.
    watch.add_watch(
        &repo.root.join("DESIGN.md"),
        AddWatchFlags::IN_OPEN | AddWatchFlags::IN_CLOSE_NOWRITE,
    )?;
    let out = repo.run("check")?;
    assert!(
        out.status.success(),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    let mut opens = 0;
    loop {
        match watch.read_events() {
            Ok(events) => {
                let is_open = |mask: AddWatchFlags| mask.contains(AddWatchFlags::IN_OPEN);
                opens += events.iter().filter(|event| is_open(event.mask)).count();
            }
            Err(nix::errno::Errno::EAGAIN) => break,
            Err(error) => return Err(error.into()),
        }
    }
    assert!(opens > 0);
    Ok(opens)
}
