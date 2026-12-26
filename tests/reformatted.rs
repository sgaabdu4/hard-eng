//! A line that only the format changed is no added line, so the commit of `setup` passes the jobs.

mod scratch;
mod support;
mod ws;

use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use support::write;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const OLD: &str = "packages/shared/src/old.ts";
const MONEY: &str = "packages/shared/src/money.ts";
const SETTINGS: &str = "tsconfig.base.json";

/// Code from before Hard Eng: badly formatted, with no test, and with a finding of each kind.
const UNTIDY: &str = "export function pick( a: string,b: number ) {
    if(b==1){ return a+'x' }
    return a
}
export const seen  =  new Array( 8 ).fill( false )
export const quiet: string  =  'a' // eslint-disable-line
export const token  =  'PLANTED-old'
export function count( start: number ) {
    let total=start
    total+=1
    return total
}
export function label( ) {
    return `a  b`
}
";
const UNUSED: &str = "
export function unused( value: number ){
      return value*2
}
";

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

/// A project on a branch of its own, whose default branch holds `files` as they are.
fn project(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    git(&repo.root, &["config", "user.name", "fixture"])?;
    let email = "fixture@example.invalid";
    git(&repo.root, &["config", "user.email", email])?;
    git(&repo.root, &["branch", "-q", "-M", "main"])?;
    for (file, content) in files {
        write(&repo.root, file, content)?;
    }
    commit(&mut repo)?;
    git(&repo.root, &["switch", "-q", "-c", "prepare"])?;
    Ok(repo)
}

fn setup(repo: &Repo) -> Fine {
    if !repo.xdg.exists() {
        let bun = ws::command::bun_dir()?;
        let tools = bun.parent().ok_or("the pinned Bun has no folder")?;
        for name in ["bun", "opengrep", "semgrep-rules"] {
            let place = repo.xdg.join("hard-eng/tools").join(name);
            ws::command::link_tree(&tools.join(name), &place)?;
        }
    }
    let records = hard_eng::git::path_text(&repo.records)?;
    let out = ws::program()?
        .args(["setup", "--records", records])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert!(out.status.success(), "{said}");
    fs::remove_dir_all(&repo.records)?;
    Ok(())
}

fn run(repo: &Repo, command: &str) -> Result<(bool, String), Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run(command)?;
    let said = text(&out.stdout) + &text(&out.stderr);
    Ok((out.status.success(), said))
}

/// The places of the findings of one job.
fn places(said: &str, job: &str) -> Vec<String> {
    let end = format!(" ({job})");
    let found = said.lines().filter(|line| line.ends_with(&end));
    let mut places: Vec<String> = found
        .filter_map(|line| Some(line.split_once(' ')?.0.to_owned()))
        .collect();
    places.sort();
    places
}

/// The places of the lines of `file` that hold `part`.
fn holding(repo: &Repo, file: &str, part: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let body = fs::read_to_string(repo.root.join(file))?;
    Ok((1..)
        .zip(body.lines())
        .filter(|(_, line)| line.contains(part))
        .map(|(number, _): (u32, _)| format!("{file}:{number}"))
        .collect())
}

/// The place of the one line of `file` that holds `part`.
fn place(repo: &Repo, file: &str, part: &str) -> Result<String, Box<dyn Error>> {
    match holding(repo, file, part)?.as_slice() {
        [one] => Ok(one.clone()),
        other => Err(format!("{} lines of {file} hold {part}", other.len()).into()),
    }
}

fn passes(repo: &Repo, command: &str) -> Result<String, Box<dyn Error>> {
    let (passed, said) = run(repo, command)?;
    assert!(passed, "{command}: {said}");
    Ok(said)
}

const LEFT_OUT: &str = "js-lint: 1 file with no change but the format, 1 finding left out";

#[test]
fn the_commit_of_setup_passes_and_a_later_new_line_is_the_only_one_named() -> Fine {
    let money = fs::read_to_string(format!("{}/{MONEY}", ws::FIXTURE))? + UNUSED;
    let base = fs::read_to_string(format!("{}/{SETTINGS}", ws::FIXTURE))?;
    let loose = base.replace("    \"checkJs\": true,\n", "");
    assert_ne!(loose, base);
    let files = [(OLD, UNTIDY), (MONEY, &money), (SETTINGS, &loose)];
    let mut repo = project("reformatted-walk", &files)?;
    setup(&repo)?;
    let held = fs::read_to_string(repo.root.join(OLD))?;
    assert!(held.contains("if (b == 1) {\n"), "{held}");

    // The second run takes the answer from the store, and it still says what it left out.
    for _ in 0..2 {
        let said = passes(&repo, "check")?;
        assert!(said.contains(LEFT_OUT), "{said}");
    }
    let records = repo.records(&["js-lint", "own-rules", "secrets"])?;
    assert_eq!(records.len(), 3);
    assert!(
        records
            .values()
            .all(|record| record.result == Outcome::Success)
    );
    passes(&repo, "verify")?;

    repo.edit(MONEY, |text| text.replace("value * 2", "value * 3"))?;
    git(&repo.root, &["commit", "-q", "-a", "-m", "three"])?;
    let said = passes(&repo, "check")?;
    assert!(said.contains(LEFT_OUT), "{said}");
    let (passed, said) = run(&repo, "verify")?;
    assert!(!passed, "{said}");
    let named = place(&repo, MONEY, "value * 3")?;
    assert_eq!(places(&said, "changed-lines-covered"), [named], "{said}");

    // Against the commit of setup the same line is the one change.
    repo.base = git(&repo.root, &["rev-parse", "HEAD~1"])?;
    passes(&repo, "check")?;
    Ok(())
}

#[test]
fn old_risky_code_stops_only_a_file_with_a_change_beside_the_format() -> Fine {
    let open = "\nexport function hidden( ): Promise<Response> {\n    return fetch( \"http://example.com/on\" )\n}\n";
    let mut repo = project("reformatted-risky", &[(OLD, &format!("{UNTIDY}{open}"))])?;
    setup(&repo)?;
    let said = passes(&repo, "check")?;
    let left = "risky-code: 1 file with no change but the format, 1 finding left out";
    assert!(said.contains(left), "{said}");
    let other = format!("{}/other.ts", OLD.rsplit_once('/').ok_or("no folder")?.0);
    let neat = "export function shown(): Promise<Response> {\n  return fetch(\"http://example.com/on\");\n}\n";
    fs::write(repo.root.join(&other), neat)?;
    let (_, said) = run(&repo, "check")?;
    let new = place(&repo, &other, "example.com")?;
    assert_eq!(places(&said, "risky-code"), [new], "{said}");
    assert!(said.contains(left), "{said}");
    fs::remove_file(repo.root.join(&other))?;
    repo.edit(OLD, |text| text.replace("com/on", "com/off"))?;
    let (passed, said) = run(&repo, "check")?;
    assert!(!passed, "{said}");
    let named = place(&repo, OLD, "example.com")?;
    assert_eq!(places(&said, "risky-code"), [named], "{said}");
    commit(&mut repo)?;
    Ok(())
}

#[test]
fn a_real_change_in_a_reformatted_file_counts_line_by_line() -> Fine {
    let repo = project("reformatted-real", &[(OLD, UNTIDY)])?;
    setup(&repo)?;
    repo.append(
        OLD,
        "export const late: string = \"b\"; // eslint-disable-line\n",
    )?;
    repo.append(OLD, "export const again = new Array(9).fill(false);\n")?;
    repo.append(OLD, "export const other = \"PLANTED-new\";\n")?;
    // A second copy of a line that the file had, a changed white space in a text and a moved line.
    let moved = "export const quiet: string = \"a\"; // eslint-disable-line\n";
    repo.edit(OLD, |text| {
        let text = text.replace("  total += 1;\n", "  total += 1;\n  total += 1;\n");
        text.replace("`a  b`", "`a   b`").replace(moved, "") + moved
    })?;

    let (passed, said) = run(&repo, "check")?;
    assert!(!passed, "{said}");
    let late = place(&repo, OLD, "export const late")?;
    let again = place(&repo, OLD, "export const again")?;
    let other = place(&repo, OLD, "PLANTED-new")?;
    let mut switched = [late, place(&repo, OLD, "const quiet")?];
    switched.sort();
    assert_eq!(places(&said, "switch-offs-added"), switched, "{said}");
    assert_eq!(places(&said, "own-rules"), [again], "{said}");
    assert_eq!(places(&said, "secrets"), [other], "{said}");
    // The file has a change of its own, so the lint judges all of it and names the old finding.
    assert_eq!(places(&said, "js-lint"), [""; 0], "{said}");
    let line = holding(&repo, OLD, "if (b == 1)")?;
    assert!(said.contains("js-lint: 1 old finding on lines"), "{said}");
    assert!(
        line.iter().all(|line| said.contains(line.as_str())),
        "{said}"
    );
    assert!(!said.contains("no change but the format"), "{said}");

    let (passed, said) = run(&repo, "verify")?;
    assert!(!passed, "{said}");
    // No test loads the file, so one finding stands at its first changed line, a copy of an old line.
    let found = places(&said, "changed-lines-covered");
    let copies = holding(&repo, OLD, "total += 1")?;
    assert!(
        matches!(found.as_slice(), [one] if copies.contains(one)),
        "{said}"
    );
    Ok(())
}

#[test]
fn in_a_file_that_a_test_loads_only_the_changed_lines_of_a_reformat_are_owed() -> Fine {
    let body = "export function count( start: number ) {
    let total=start
    total+=1
    return total
}
export function label( ) {
    return `a  b`
}
";
    let money = fs::read_to_string(format!("{}/{MONEY}", ws::FIXTURE))? + body;
    let repo = project("reformatted-loaded", &[(MONEY, &money)])?;
    setup(&repo)?;
    passes(&repo, "verify")?;
    repo.edit(MONEY, |text| {
        let text = text.replace("  total += 1;\n", "  total += 1;\n  total += 1;\n");
        text.replace("`a  b`", "`a   b`")
    })?;
    let (passed, said) = run(&repo, "verify")?;
    assert!(!passed, "{said}");
    let found = places(&said, "changed-lines-covered");
    assert_eq!(found.len(), 2, "{said}");
    let copies = holding(&repo, MONEY, "total += 1")?;
    assert!(found.iter().any(|one| copies.contains(one)), "{said}");
    assert!(found.contains(&place(&repo, MONEY, "`a   b`")?), "{said}");
    Ok(())
}

#[test]
fn a_type_finding_of_a_reformatted_file_stays() -> Fine {
    let wrong = "export function size( text?: string ): number {
  return text.length
}
";
    let repo = project("reformatted-types", &[(OLD, wrong)])?;
    let records = hard_eng::git::path_text(&repo.records)?;
    ws::command::link_tree(
        &ws::command::bun_dir()?,
        &repo.xdg.join("hard-eng/tools/bun"),
    )?;
    let out = ws::program()?
        .args(["setup", "--records", records])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    let (passed, said) = run(&repo, "check")?;
    assert!(!passed, "{said}");
    assert!(said.contains(&format!("{OLD}:2 TS")), "{said}");
    Ok(())
}

/// The old rule: each line that Git shows as changed counts.
fn switch_off_stays(repo: &Repo, file: &str) -> Fine {
    let (passed, said) = run(repo, "check")?;
    assert!(!passed, "{said}");
    let quiet = place(repo, file, "eslint-disable-line")?;
    assert_eq!(places(&said, "switch-offs-added"), [quiet], "{said}");
    Ok(())
}

const QUIET: &str = "export const quiet: string  =  'a' // eslint-disable-line\n";
const TIDY_QUIET: &str = "export const quiet: string = \"a\"; // eslint-disable-line\n";

#[test]
fn a_new_file_and_a_renamed_one_have_no_base_text_so_all_their_lines_count() -> Fine {
    let repo = project("reformatted-new", &[(OLD, QUIET)])?;
    let moved = "packages/shared/src/moved.ts";
    git(&repo.root, &["mv", OLD, moved])?;
    write(&repo.root, moved, TIDY_QUIET)?;
    switch_off_stays(&repo, moved)
}

#[test]
fn a_base_text_that_the_format_tool_cannot_read_keeps_the_old_rule() -> Fine {
    let repo = project(
        "reformatted-unread",
        &[(OLD, &format!("{QUIET}export const = ;\n"))],
    )?;
    write(&repo.root, OLD, TIDY_QUIET)?;
    switch_off_stays(&repo, OLD)
}

#[test]
fn a_base_text_with_a_line_end_of_its_own_keeps_the_old_rule() -> Fine {
    let text = format!("export const gap  =  \"a\u{2028}b\"\n{QUIET}");
    let repo = project("reformatted-separator", &[(OLD, &text)])?;
    let tidy = format!("export const gap = \"a\u{2028}b\";\n{TIDY_QUIET}");
    write(&repo.root, OLD, &tidy)?;
    switch_off_stays(&repo, OLD)
}

#[test]
fn a_reformat_of_a_file_with_crlf_line_ends_is_no_change() -> Fine {
    let repo = project("reformatted-crlf", &[(OLD, &UNTIDY.replace('\n', "\r\n"))])?;
    setup(&repo)?;
    let said = passes(&repo, "check")?;
    assert!(said.contains(LEFT_OUT), "{said}");
    repo.append(
        OLD,
        "export const late: string = \"b\"; // eslint-disable-line\n",
    )?;
    let (passed, said) = run(&repo, "check")?;
    assert!(!passed, "{said}");
    let late = place(&repo, OLD, "export const late")?;
    assert_eq!(places(&said, "switch-offs-added"), [late], "{said}");
    Ok(())
}

#[test]
fn a_formatted_file_whose_crlf_line_ends_setup_rewrites_has_no_change_of_its_own() -> Fine {
    let loose = "export const same = (a: number) => a == 1;\r\n";
    let repo = project("reformatted-ends", &[(OLD, loose)])?;
    setup(&repo)?;
    let said = passes(&repo, "check")?;
    assert!(said.contains(LEFT_OUT), "{said}");
    Ok(())
}

#[test]
fn a_changed_white_space_in_a_text_is_a_change_of_its_own() -> Fine {
    let body = "export const same = (a: number) => a == 1;
export const gap = `a  b`
";
    let repo = project("reformatted-text", &[(OLD, body)])?;
    setup(&repo)?;
    assert!(passes(&repo, "check")?.contains(LEFT_OUT));
    repo.edit(OLD, |text| text.replace("`a  b`", "`a   b`"))?;
    let said = passes(&repo, "check")?;
    assert!(!said.contains(LEFT_OUT), "{said}");
    let loose = place(&repo, OLD, "a == 1")?;
    assert!(said.contains("js-lint: 1 old finding on lines"), "{said}");
    assert!(said.contains(&loose), "{said}");
    Ok(())
}

#[test]
fn a_moved_font_line_of_a_reformatted_file_stays_old() -> Fine {
    const LOOK: &str = "packages/shared/src/look.ts";
    let files = [
        (
            LOOK,
            "export const look  =  'font-family: Other'\nexport const size  =  1\n",
        ),
        ("DESIGN.md", "---\nfontFamily: Plain Sans\n---\n"),
    ];
    let repo = project("reformatted-font", &files)?;
    setup(&repo)?;
    let font = "export const look = \"font-family: Other\";\n";
    repo.edit(LOOK, |text| text.replace(font, "") + font)?;
    let (_, said) = run(&repo, "check")?;
    assert_eq!(places(&said, "own-rules"), [""; 0], "{said}");

    repo.append(LOOK, "export const more = \"font-family: Third\";\n")?;
    let (passed, said) = run(&repo, "check")?;
    assert!(!passed, "{said}");
    let named = place(&repo, LOOK, "Third")?;
    assert_eq!(places(&said, "own-rules"), [named], "{said}");
    Ok(())
}
