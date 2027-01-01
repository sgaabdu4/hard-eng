//! An old fault of js-lint in a changed file is counted, and each fault of the change stops it.
use super::super::ws::{Repo, git, ready, text};
use super::{Fine, entries};
use std::error::Error;
use std::fs;

const FILE: &str = "packages/shared/src/count.ts";
const OLD: &str = "export function one(): number {\n  var count = 1;\n  return count;\n}\n";
const NOTE: &str = "js-lint: 1 old finding on lines that this change did not add, with the same finding there on the base commit: ";

fn project(name: &str, content: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    fs::write(repo.root.join(FILE), content)?;
    fs::write(
        repo.root.join(super::FILE),
        entries(&[("js-lint no-var", 1, 0)]),
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(repo)
}

fn check(repo: &Repo) -> Result<(bool, String), Box<dyn Error>> {
    let out = repo.run("check")?;
    Ok((out.status.success(), text(&out.stdout) + &text(&out.stderr)))
}

#[test]
fn an_old_line_in_a_changed_file_is_counted_also_from_a_stored_result() -> Fine {
    let repo = project("lint-old", OLD)?;
    repo.append(FILE, "export const size = 8;\n")?;
    for run in ["first", "stored"] {
        let (passed, said) = check(&repo)?;
        assert!(passed && said.contains(NOTE), "{run}: {said}");
        assert!(said.contains(&format!("{FILE}:2 ")), "{run}: {said}");
    }
    Ok(())
}

#[test]
fn an_old_line_is_counted_also_when_the_project_has_no_first_counts() -> Fine {
    let mut repo = project("lint-no-counts", OLD)?;
    git(&repo.root, &["rm", "-q", super::FILE])?;
    git(&repo.root, &["commit", "-qm", "none"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append(FILE, "export const size = 8;\n")?;
    let (passed, said) = check(&repo)?;
    assert!(passed && said.contains(NOTE), "{said}");
    Ok(())
}

/// `hard-eng format` writes the whole file, so an old line gets another number and another text.
#[test]
fn an_old_line_of_a_file_that_the_change_brings_into_the_format_is_counted() -> Fine {
    let wide = OLD.replace("  ", "        ").replace(" = 1", "  =  1");
    let repo = project("lint-reformat", &format!("\n\n{wide}"))?;
    let both = format!("{OLD}\nexport const size = 8;\n");
    fs::write(repo.root.join(FILE), &both)?;
    let (passed, said) = check(&repo)?;
    assert!(passed && said.contains(NOTE), "{said}");
    fs::write(repo.root.join(FILE), both.replace("const size", "var size"))?;
    let (passed, said) = check(&repo)?;
    let is_right = said.contains("count.ts:6") && !said.contains("count.ts:2 eslint(no-var): ");
    assert!(!passed && is_right, "{said}");
    Ok(())
}

const WIDE: &str = "export const one  =  1;\nexport const two = 2;\nexport const three  =  3;\n";
const LEFT: &str = "js-format: 1 file without the standard format on the base commit, and the lines of this change have it: packages/shared/src/count.ts";

/// The case, the file on the base commit, the file of now and if the check passes.
const FORMATS: [(&str, &str, &str, bool); 11] = [
    (
        "another line",
        WIDE,
        "export const one  =  1;\nexport const two = 22;\nexport const three  =  3;\n",
        true,
    ),
    (
        "a line less",
        WIDE,
        "export const one  =  1;\nexport const three  =  3;\n",
        true,
    ),
    (
        "one repaired",
        WIDE,
        "export const one = 1;\nexport const two = 2;\nexport const three  =  3;\n",
        true,
    ),
    (
        "a bad line more",
        WIDE,
        "export const one  =  1;\nexport const two = 2;\nexport const three  =  3;\nexport const four  =  4;\n",
        false,
    ),
    (
        "a bad line edited",
        WIDE,
        "export const one  =  11;\nexport const two = 2;\nexport const three  =  3;\n",
        false,
    ),
    (
        "a bad line copied",
        WIDE,
        "export const one  =  1;\nexport const two = 2;\nexport const three  =  3;\nexport const { a  } = { a: 1 };\n",
        false,
    ),
    (
        "a good line made bad",
        WIDE,
        "export const one  =  1;\nexport const two  = 2;\nexport const three  =  3;\n",
        false,
    ),
    (
        "a good file",
        "export const one = 1;\n",
        "export const one  = 1;\n",
        false,
    ),
    (
        "other line ends",
        WIDE,
        "export const one  =  1;\r\nexport const two = 22;\r\nexport const three  =  3;\r\n",
        false,
    ),
    (
        "the same line ends as before",
        "export const one  =  1;\r\nexport const two = 2;\r\n",
        "export const one  =  1;\r\nexport const two = 22;\r\n",
        true,
    ),
    (
        "a file that the tool cannot read",
        WIDE,
        "export const one  =  1;\nexport const two = ;\nexport const three  =  3;\n",
        false,
    ),
];

const DEEP: &str = "declare function f(size: number): boolean;\n\nexport function one(): void {\n    f(1);\n    if (f(3)) {\n        f(1);\n        f(3);\n    }\n    f(3);\n}\n";

/// A line with an indent of 2 is right, also when each old line has 4 for each step.
#[test]
fn a_new_line_in_a_file_with_another_indent_is_judged_by_its_own_depth() -> Fine {
    let repo = project("lint-indent", DEEP)?;
    let last = "    f(3);\n}\n";
    for (line, passes) in [
        ("  f(1);\n", true),
        ("    f(1);\n", false),
        ("  f(3);\n", true),
        ("        f(3);\n", false),
    ] {
        fs::write(
            repo.root.join(FILE),
            DEEP.replace(last, &format!("{line}{last}")),
        )?;
        let (passed, said) = check(&repo)?;
        assert_eq!(passed, passes, "{line}: {said}");
    }
    let base = "declare function f(size: number): void;\n\nf(2)  ;\nf(2);\nf(3);\n";
    let repo = project("lint-equal", base)?;
    repo.append(FILE, "f(3);\n")?;
    let (passed, said) = check(&repo)?;
    assert!(passed, "{said}");
    Ok(())
}

#[test]
fn a_file_with_no_good_format_on_the_base_commit_stops_only_for_the_lines_of_the_change() -> Fine {
    let mut repo = project("lint-format", WIDE)?;
    for (name, before, now, passes) in FORMATS {
        fs::write(repo.root.join(FILE), before)?;
        git(&repo.root, &["commit", "-qam", name, "--allow-empty"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        fs::write(repo.root.join(FILE), now)?;
        for run in ["first", "stored"] {
            let (passed, said) = check(&repo)?;
            assert_eq!(passed, passes, "{name}, {run}: {said}");
            assert_eq!(said.contains(LEFT), passes, "{name}, {run}: {said}");
        }
    }
    Ok(())
}

/// The braces make the old line one that needs an indent, and the change did that.
#[test]
fn a_line_that_the_change_puts_into_a_block_with_no_indent_stops() -> Fine {
    let old = "export function one(size: number): number {\n  let count  =  size;\n  count += 1;\n  return count;\n}\n";
    let repo = project("lint-block", old)?;
    let step = "  count += 1;\n";
    repo.edit(FILE, |text| {
        text.replace(step, &format!("  if (size > 1) {{\n{step}  }}\n"))
    })?;
    let (passed, said) = check(&repo)?;
    assert!(
        !passed && !said.contains("js-format: 1 file without"),
        "{said}"
    );
    Ok(())
}

#[test]
fn the_same_rule_on_an_added_line_stops_and_only_that_line_is_named() -> Fine {
    let repo = project("lint-added", OLD)?;
    repo.append(FILE, "export var size = 8;\n")?;
    let (passed, said) = check(&repo)?;
    let is_right = said.contains("count.ts:5") && !said.contains("count.ts:2 eslint(no-var): ");
    assert!(!passed && is_right && said.contains(NOTE), "{said}");
    Ok(())
}

/// One finding is of the change and two were there: the check names the one and counts the two.
#[test]
fn the_findings_of_the_change_are_parted_from_the_old_ones() -> Fine {
    let two = format!("{OLD}\n{}", OLD.replace("one", "two"));
    let repo = project("lint-parted", &two)?;
    repo.append(FILE, "export var size = 8;\n")?;
    let (passed, said) = check(&repo)?;
    let named = said.matches(" eslint(no-var): ").count();
    assert!(
        !passed && named == 1 && said.contains("count.ts:10"),
        "{said}"
    );
    assert!(said.contains("js-lint: 2 old findings on lines"), "{said}");
    Ok(())
}

#[test]
fn a_second_copy_of_the_old_line_stops() -> Fine {
    let repo = project("lint-copy", OLD)?;
    repo.append(
        FILE,
        "\nexport function two(): number {\n  var count = 1;\n  return count;\n}\n",
    )?;
    let (passed, said) = check(&repo)?;
    let is_right = said.contains("count.ts:7") && !said.contains("count.ts:2 eslint(no-var): ");
    assert!(!passed && is_right, "{said}");
    Ok(())
}

#[test]
fn a_fault_that_the_change_causes_on_a_line_that_it_did_not_touch_stops() -> Fine {
    let content =
        "export function one(): number {\n  let count = 1;\n  count += 1;\n  return count;\n}\n";
    let repo = project("lint-caused", content)?;
    repo.edit(FILE, |text| text.replace("  count += 1;\n", ""))?;
    let (passed, said) = check(&repo)?;
    let is_right = said.contains("count.ts:2") && said.contains("prefer-const");
    assert!(
        !passed && is_right && !said.contains("old finding"),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_file_that_is_only_renamed_keeps_its_old_findings_and_a_copy_brings_them_again() -> Fine {
    const NEW: &str = "packages/shared/src/number.ts";
    let repo = project("lint-renamed", OLD)?;
    let counted = entries(&[("js-lint no-var", 1, 1)]);
    fs::write(repo.root.join(super::FILE), counted)?;
    git(&repo.root, &["mv", FILE, NEW])?;
    let (passed, said) = check(&repo)?;
    assert!(passed && said.contains(NOTE), "{said}");
    // Beside the renamed file a second one with the same text is of this change.
    fs::write(repo.root.join("packages/shared/src/other.ts"), OLD)?;
    let (passed, said) = check(&repo)?;
    let is_named = |line: &str| line.starts_with("packages/shared/src/other.ts:2 eslint(no-var): ");
    assert!(!passed && said.lines().any(is_named), "{said}");
    assert!(said.contains(NOTE), "the renamed one stays old: {said}");
    fs::remove_file(repo.root.join("packages/shared/src/other.ts"))?;
    repo.append(NEW, "export const size = 8;\n")?;
    let (passed, said) = check(&repo)?;
    assert!(passed && said.contains(NOTE), "{said}");
    repo.append(NEW, "export var width = 8;\n")?;
    let (passed, said) = check(&repo)?;
    assert!(!passed && said.contains("number.ts:2 "), "{said}");
    Ok(())
}

const TWO: &str = "export function one(): number {\n  let count = 1;\n  count += 1;\n  return count;\n}\n\nexport function two(): number {\n  let count = 1;\n  return count;\n}\n";

/// The old finding goes with its own line, and the same line in the function `one` gets a new one.
#[test]
fn a_new_finding_on_an_equal_line_does_not_take_the_place_of_the_old_one() -> Fine {
    let repo = project("lint-place", TWO)?;
    repo.append(FILE, "export const size = 8;\n")?;
    let (passed, said) = check(&repo)?;
    assert!(passed && said.contains("1 old finding"), "{said}");
    let step = "  count += 1;\n";
    let both = TWO.replace(step, "").replacen(
        "two(): number {\n  let count = 1;\n",
        "two(): number {\n  let count = 1;\n  count += 1;\n",
        1,
    );
    let only_one = both.split("\nexport function two").next();
    for content in [both.as_str(), only_one.ok_or("no first function")?] {
        fs::write(repo.root.join(FILE), content)?;
        let (passed, said) = check(&repo)?;
        let is_named = said.contains("count.ts:2 ") && said.contains("prefer-const");
        assert!(!passed && is_named, "{content}: {said}");
        assert!(!said.contains("old finding"), "{said}");
    }
    Ok(())
}

#[test]
fn a_finding_that_says_something_else_on_the_same_line_stops() -> Fine {
    let content = "function load(): { data: number; error: number } {\n  return { data: 1, error: 2 };\n}\n\nexport function pick(): number {\n  const { data, error } = load();\n  return data;\n}\n";
    let repo = project("lint-words", content)?;
    repo.append(FILE, "export const size = 8;\n")?;
    // The job `js-types` has a finding there too.
    let (_, said) = check(&repo)?;
    assert!(said.contains("js-lint: 1 old finding"), "{said}");
    repo.edit(FILE, |text| text.replace("return data;", "return error;"))?;
    let (passed, said) = check(&repo)?;
    let is_named = said.contains("count.ts:6 eslint(no-unused-vars): ");
    assert!(!passed && is_named, "{said}");
    assert!(!said.contains("old finding"), "{said}");
    Ok(())
}

/// `check` leaves out a hook finding in a file without React, so the base commit has none either.
#[test]
fn a_hook_finding_that_comes_with_react_is_not_old() -> Fine {
    let content = "import { useState } from \"./tiny.js\";\n\nexport function useSize(isOn: boolean): number {\n  if (isOn) {\n    return useState(0);\n  }\n  return 0;\n}\n";
    let repo = project("lint-react", content)?;
    repo.append(FILE, "export const size = 8;\n")?;
    let (_, said) = check(&repo)?;
    assert!(!said.contains("rules-of-hooks"), "{said}");
    repo.edit(FILE, |text| text.replace("./tiny.js", "react"))?;
    let (passed, said) = check(&repo)?;
    let is_named = said.contains("count.ts:5 ") && said.contains("rules-of-hooks");
    assert!(!passed && is_named, "{said}");
    assert!(!said.contains("old finding"), "{said}");
    Ok(())
}

/// The lint left this finding out on the base commit, where the default was sure. The change also
/// brings the file into the format, so the base text stands at other places.
#[test]
fn a_finding_that_the_base_had_no_right_to_is_no_old_one() -> Fine {
    const BUTTON: &str = "packages/shared/src/button.tsx";
    let mut repo = project("lint-sure", OLD)?;
    let tidy = "export function Save({ type = \"button\" }: { type?: \"button\" | \"submit\" }) {\n  return <button type={type}>Save</button>;\n}\n";
    fs::write(
        repo.root.join(BUTTON),
        format!("\n\n\n{}", tidy.replace("  return", "          return")),
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "button"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let place = "button.tsx:2 react(button-has-type)";
    fs::write(repo.root.join(BUTTON), tidy)?;
    let (_, said) = check(&repo)?;
    assert!(!said.contains(place), "sure: {said}");
    fs::write(repo.root.join(BUTTON), tidy.replace(" = \"button\"", ""))?;
    let (passed, said) = check(&repo)?;
    assert!(!passed && said.contains(place), "{said}");
    Ok(())
}
