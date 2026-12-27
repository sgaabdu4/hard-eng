//! A line about a repair that brings no test, so that the same fault can come back and nothing says it. It stops nothing.

use crate::git;
use crate::work::Loaded;

const STARTS: [&str; 5] = ["bug", "correct", "fix", "hotfix", "repair"];
/// A repair for a check, or of a text, changes nothing that a test can see.
const OF_A_CHECK: [&str; 26] = [
    "cast", "check", "checks", "ci", "comment", "comments", "debt", "doc", "docs", "doctor",
    "finding", "findings", "format", "gate", "gates", "lint", "name", "review", "rule", "rules",
    "spec", "test", "tests", "type", "types", "warning",
];
const LONGEST: usize = 80;

/// The first commit after the base that repairs code while no test changes.
pub(crate) fn line(loaded: &Loaded) -> Option<String> {
    let is_test = |path: &str| {
        !crate::rules::production(path)
            || crate::verify::is_test_file(path)
            || path.split(['/', '-', '.']).any(|part| part == "e2e")
    };
    let changes = &loaded.changes;
    let is_code = |path: &str| {
        path.rsplit_once('.').is_some_and(|(_, end)| {
            ["dart", "py", "swift"].contains(&end)
                || crate::verify::BUN_TEST_EXTENSIONS.contains(&end)
        })
    };
    if changes.iter().any(|change| is_test(&change.path))
        || !changes
            .iter()
            .any(|change| !change.deleted && is_code(&change.path))
    {
        return None;
    }
    // A history that is not there names no repair.
    let subjects = git::subjects(&loaded.root, &loaded.base).ok()?;
    let mut repairs = subjects.lines().filter(|subject| is_repair(subject));
    let first = repairs.next()?;
    let shown = first
        .get(..first.floor_char_boundary(LONGEST))?
        .replace(char::is_control, " ");
    Some(format!(
        "no test for a repair: \"{shown}\", {} more, and no test changes with it, so the same fault can come back unseen. Next step: add a test that fails without the repair, or say in the request why none can",
        repairs.count()
    ))
}

fn is_repair(subject: &str) -> bool {
    let lower = subject.to_lowercase();
    let mut words = lower
        .split(|sign: char| !sign.is_alphanumeric())
        .filter(|word| !word.is_empty());
    words.next().is_some_and(|first| STARTS.contains(&first))
        && !words.any(|word| OF_A_CHECK.contains(&word))
}

#[cfg(test)]
mod tests {
    use super::is_repair;

    #[test]
    fn only_the_repair_of_a_fault_is_a_repair() {
        for subject in [
            "fix(list): show all members",
            "Fix: a refused save keeps the old text",
            "Repair the order of the days",
            "hotfix login",
        ] {
            assert!(is_repair(subject), "{subject}");
        }
        for subject in [
            "Add a list",
            "fix(ui): satisfy the lint rules",
            "Fix the types of the list",
            "Fixtures for the list",
            "",
        ] {
            assert!(!is_repair(subject), "{subject}");
        }
    }
}
