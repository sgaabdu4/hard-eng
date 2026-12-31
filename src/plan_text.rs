use crate::built;
use crate::criteria::{self, Field, Missing, NotIn, Place, Reason};
use crate::fallow::{MOST_BRANCHES, MOST_COGNITIVE};
use crate::jobs;
use crate::own_rules;
use crate::plan_run::Kept;
use crate::prepared::Digests;
use crate::regression::{self, Run, Side, State};
use crate::regression_run::Ask;
use crate::risk::LIMIT;
use crate::test_calls::Calls;
use std::collections::BTreeSet;

fn field(field: &Field) -> String {
    match field.item {
        None => field.name.to_owned(),
        Some(item) => format!("{} item {}", field.name, item + 1),
    }
}

pub(crate) fn criteria_fault(fault: &criteria::Fault) -> String {
    let place = match &fault.place {
        Place::File => "the file".to_owned(),
        Place::Row => "the row".to_owned(),
        Place::Field(at) => field(at),
        Place::Entry { object, index } => format!("key {} of the {object}", index + 1),
    };
    let what = match &fault.reason {
        Reason::NotJson { line, column } => {
            format!("is not JSON (line {line}, column {column}). Next step: fix the text there.")
        }
        Reason::NotObject => "is not a JSON object. Next step: write it as an object.".into(),
        Reason::UnknownVersion => "is not 1. Next step: write \"schema_version\": 1.".into(),
        Reason::UnknownField => {
            "is not a key of the form. Next step: fix its spelling, or remove it.".into()
        }
        Reason::MissingField => "is missing. Next step: add it.".into(),
        Reason::RepeatedField => "is there more than one time. Next step: keep one.".into(),
        Reason::Empty => "is empty. Next step: fill it in.".into(),
        Reason::StrayControl => {
            "holds a control character. Next step: remove it; only a tab and a line end may stay."
                .into()
        }
        Reason::NotText => "is not text. Next step: write it as a JSON string.".into(),
        Reason::NotList => "is not a list. Next step: write it as a JSON list.".into(),
        Reason::NotTextOrList => {
            "is not text and not a list. Next step: list the other places of the same cause, or write the search that found none.".into()
        }
        Reason::NotFlow => {
            "is not one sentence and not a list of one or two Mermaid texts, such as [\"flowchart TD\\n  a --> b\"]. Next step: list the way before and the new way with no code fence, only the new way when there was none, or say in one sentence on one line, with no code or markup, why the way stays the same.".into()
        }
        Reason::UnsupportedKind => {
            "is not a known kind. Next step: use test, journey, regression, rule, pin or service.".into()
        }
        Reason::SharedId { first_row } => format!(
            "is also the ID of row {}. Next step: give each row an ID of its own.",
            first_row + 1
        ),
        Reason::NotName => {
            "is not in the form of an ID. Next step: use at most 128 letters, digits and . _ - / + @ # =, with a letter or a digit first.".into()
        }
        Reason::NotTestName => {
            "is not in the form of a test name. Next step: give the test a name of at most 512 printable ASCII characters, with a letter or a digit in it and no space at an end.".into()
        }
        Reason::NotRuleId => {
            "is not in the form of a rule ID. Next step: write the ID of a rule that the program holds.".into()
        }
        Reason::UnknownRule(rule) => match own_rules::why_not_read(rule) {
            Some(why) => format!(
                "names the rule {rule}, which no check reads, because {why}. Next step: prove the row with a test."
            ),
            None => {
                let what = if jobs::ALL.contains(&rule.as_str()) {
                    format!("names the job {rule}, which is no rule")
                } else {
                    format!("names the rule {rule}, which the program does not hold")
                };
                let all = Vec::from_iter(own_rules::named()).join(", ");
                format!("{what}. Next step: name one of these, or prove the row with a test: {all}.")
            }
        },
        Reason::NotPlainPath => {
            "is not a plain path. Next step: write the path from the project root, with / between its parts, no . or .. part, and each special byte as %XX.".into()
        }
        Reason::Production => {
            "means production, and no proof runs there. Next step: name the test or staging environment that the run uses.".into()
        }
        Reason::NotDate => "is not a date. Next step: write it as YYYY-MM-DD.".into(),
        Reason::NotScript => {
            "is not a JavaScript or TypeScript file, which Bun runs. Next step: name a file that ends in .ts, .tsx, .js, .jsx, .mts, .cts, .mjs or .cjs.".into()
        }
        Reason::NotMcpTool => {
            "is not the name of an MCP tool. Next step: write it as the client names it, mcp__<server>__<tool>.".into()
        }
        Reason::ScriptAndTool => {
            "has proof.script and proof.tool, and one run proves a row. Next step: keep one of the two.".into()
        }
        Reason::NoScriptOrTool => {
            "names no run: proof.script or proof.tool is needed. Next step: add the script that calls the service, or the MCP tool.".into()
        }
        Reason::InputWithoutTool => {
            "goes only with proof.tool. Next step: remove it, or name the tool in place of the script.".into()
        }
        Reason::NotInBase(path) => format!(
            "names {path}, which the base does not hold, so it cannot pin what the base does. Next step: name a test of the base, or use the kind test."
        ),
        Reason::NotInHead(path) => format!(
            "names {path}, which this tree does not hold. Next step: add the file, or name the right one."
        ),
        Reason::NotInEitherTree(path) => format!(
            "names {path}, which neither the base nor this tree holds. Next step: name a file that the fix changes."
        ),
    };
    format!("{place} {what}")
}

/// The numbers that `check` and `verify` judge with, so the work can keep them from its start.
pub(crate) fn limits() -> String {
    format!(
        "limits for JavaScript and TypeScript: A function that is new or became more complex, with more than {MOST_BRANCHES} branches or a cognitive complexity above {MOST_COGNITIVE}, does not pass hard-eng check. A function that the change writes or changes does not pass hard-eng verify when branches² × untested³ + branches reaches {LIMIT}, where untested is the part of its lines that no test runs."
    )
}

pub(crate) fn missing(missing: &Missing) -> String {
    let tree = match missing.not_in {
        NotIn::Head => "this tree does not hold it yet",
        NotIn::EitherTree => "neither the base nor this tree holds it yet",
    };
    format!("{} names {}; {tree}", field(&missing.field), missing.path)
}

/// `None`: exactly one plain test has the name.
pub(crate) fn test_fault(calls: Calls, file: &str) -> Option<String> {
    let what = match calls {
        Calls::One(_) => return None,
        Calls::None => {
            "holds no test of this name. Next step: add the test, or write proof.test as the title stands in the test or it call (one literal text), or with the title of each group around it, as group > test. A test that runs once for each entry of a list, as test.each, cannot be named: write the claim as a plain test. In Python it is the name of the test function, or TestClass > test_name."
        }
        Calls::Failing => {
            "marks this test with failing, so a pass of it means a fault. Next step: write it as a plain test."
        }
        Calls::Several => {
            "holds this test name more than one time. Next step: give each test a name of its own, or write proof.test with the title of each group around it, as group > test."
        }
    };
    Some(format!("{file} {what}"))
}

pub(crate) fn test_as_fix(file: &str) -> String {
    format!(
        "proof.fixes names the test file {file}, and a change of a test is no fix. Next step: name the files of the code that the fix changes."
    )
}

pub(crate) const NO_FLOW: &str = "flow is missing. Next step: add it while the way of now is in view: two Mermaid texts, the way before and the new way, or only the new way when there was none, or one sentence when the way stays the same. The request shows it to the person.";

pub(crate) const HELD_TEST: &str = "the base already holds this test, so it did not catch the fault. Next step: add a new test that fails on the old code, or use the kind test when this test already failed at the base.";

pub(crate) const NO_PRODUCT_FIX: &str = "proof.fixes names only stored snapshots, mocks and fixtures, and a change of them is no fix. Next step: name the files of the code that the fix changes.";

pub(crate) fn played_regression(file: &str) -> String {
    format!(
        "Playwright runs {file}, and a regression row needs a test that bun test runs on the old code. Next step: write such a test for this row, or give it the kind journey."
    )
}

pub(crate) const OWN_FAULT: &str = "no file of proof.fixes differs between the base and the head, so the fault came and went in this branch. Next step: use the kind test for this row, or give the right base.";

pub(crate) const OLD_TEST_STANDS: &str = "the base holds this row with another test name or file, and a test of that name still stands there, so no run shows that this one catches the fault. Next step: name the test of the base again, or give this row the kind test.";
pub(crate) const OTHER_TEST: &str = "the base holds this row with another test, and the two tests have different texts, so no run shows that this one catches the fault. Next step: give the test the text that it has at the base, or give this row the kind test.";

pub(crate) fn not_utf8(file: &str) -> String {
    format!("{file} is not UTF-8 text. Next step: save it as UTF-8.")
}

pub(crate) fn not_regular(file: &str) -> String {
    format!("{file} is not a regular file of the project. Next step: put a plain file there.")
}

pub(crate) fn not_pinned(file: &str) -> String {
    format!(
        "the base holds no test of this name in {file}, so it cannot pin what the base does. Next step: name a test of the base, or use the kind test."
    )
}

/// The count of the files, and the first one.
fn counted(files: &Digests) -> Option<(String, String)> {
    let first = crate::git::plain_path(files.keys().next()?.as_bytes());
    Some(match files.len() {
        1 => ("1 file that Git ignores".into(), first),
        many => (
            format!("{many} files that Git ignores"),
            format!("the first {first}"),
        ),
    })
}

pub(crate) fn copies(files: &Digests) -> String {
    counted(files).map_or_else(String::new, |(count, first)| {
        format!(". Both runs had a copy of {count}: {first}")
    })
}

pub(crate) fn made_again(files: &BTreeSet<String>) -> String {
    files.first().map_or_else(String::new, |first| {
        let first = crate::git::plain_path(first.as_bytes());
        let more = match files.len() {
            1 => String::new(),
            many => format!(" and {} more", many - 1),
        };
        format!(". For the old code build_runner made {first}{more} again")
    })
}

pub(crate) fn builds(packages: &BTreeSet<String>) -> String {
    if packages.is_empty() {
        return String::new();
    }
    let packages = built::shown(packages);
    format!(". Each side ran the script build of {packages} first")
}

fn checkout(files: &Digests) -> String {
    let ignored = counted(files).map_or_else(
        || "no ignored file".into(),
        |(count, first)| format!("a copy of {count} ({first})"),
    );
    format!("in a clean checkout with {ignored}, no submodule and no install script")
}

pub(crate) fn settled(kept: &Kept) -> &'static str {
    match kept {
        Kept::Same => "settled; the base holds the same row and the same test",
        Kept::OtherTitle => {
            "settled; the base holds the same row, and its test has a new title and the same text"
        }
        Kept::OtherText => {
            "settled; the base holds the same row and a test of this name. The text of the test changed since the base, and no run shows that it still catches the fault"
        }
    }
}

pub(crate) fn lost_commit(name: &str) -> String {
    format!(
        "the file names the commit {name}, which neither HEAD nor the base holds, as after a rebase, a squash or an amend, so a later reader does not find it. Next step: name the commit that holds the change now, or say in words what it did."
    )
}

pub(crate) fn own_commit(name: &str) -> String {
    format!(
        "the file names the commit {name}, which only this branch holds. A squash or a rebase gives it another ID. Next step: say in words what it did, unless this branch lands with a merge commit."
    )
}

pub(crate) fn not_run(file: &str) -> String {
    format!(
        "not run: Playwright runs {file}, and no command of hard-eng starts it. Next step: run it yourself, and tell the reviewer the result."
    )
}

pub(crate) fn can_be_left_out(file: &str) -> String {
    format!(
        "not seen in a run: the test in {file} stands under a condition, in a loop or in a function, so a run can leave it out with no word. Next step: look for its name in the output of the test run, or put it at the top of the file or in a group."
    )
}

pub(crate) fn language_fault(file: &str) -> String {
    format!(
        "{file} is not a test file that this command can read. Next step: name a file that ends in .test, .spec, _test or _spec and then .js, .jsx, .ts, .tsx, .mjs, .cjs, .mts or .cts, a Dart file that ends in _test.dart below a folder test, or a Python file such as test_total.py."
    )
}

pub(crate) fn no_name(file: &str) -> String {
    format!(
        "{file} does not hold the name of this test. Next step: write the name in proof.test exactly as the file has it, or add the test."
    )
}

pub(crate) fn not_read(file: &str) -> String {
    format!(
        "not read and not run: no command of hard-eng reads the tests of {file}; only the name of the test was found there. Next step: run it yourself, and tell the reviewer the result."
    )
}

pub(crate) fn unread_regression(file: &str) -> String {
    format!(
        "no command of hard-eng runs the tests of {file} on the old code, so nothing here proves a regression row. Next step: give this row the kind test, run the test yourself without and with the fix, and tell the reviewer both results."
    )
}

pub(crate) fn needs_a_device(file: &str) -> String {
    format!(
        "not run: {file} needs a device, and no command of hard-eng starts one. Next step: run it yourself with flutter test, and tell the reviewer the result."
    )
}

pub(crate) fn device_regression(file: &str) -> String {
    format!(
        "{file} needs a device, and a regression row needs a test that runs on the old code without one. Next step: write such a test below the folder test for this row, or give it the kind journey."
    )
}

pub(crate) fn deno_regression(file: &str) -> String {
    format!(
        "{file} holds a test of Deno, and no deno.json or deno.jsonc stands nearer to it than a package.json, so no command of hard-eng runs it on the old code. Next step: put a deno.json in its folder or one above, with no package.json beside it or nearer."
    )
}

pub(crate) fn no_deno_settings(file: &str) -> String {
    format!(
        "not run: {file} holds a test of Deno, and no deno.json or deno.jsonc stands nearer to it than a package.json, so no command of hard-eng starts it. Next step: put a deno.json in its folder or one above, with no package.json beside it or nearer."
    )
}

/// `landed`: the base holds a row with this ID.
pub(crate) fn regression_fault(fault: &regression::Fault, landed: bool) -> String {
    use regression::Fault;
    match fault {
        Fault::FixNeverChanged(files) => format!(
            "no commit since the base changes {}. Next step: list only the files that the fix changes in proof.fixes.",
            files.join(", ")
        ),
        Fault::TestNotInHead => {
            "the head does not hold the test. Next step: add the test, or name the right one.".into()
        }
        Fault::TestNotNew if landed => {
            "the base holds this row with another test name, file or fixes, and it already holds the test. Next step: write the three in the row as the base has them, also when a file of proof.fixes is gone.".into()
        }
        Fault::TestNotNew => {
            HELD_TEST.into()
        }
        Fault::NoFixAfterStart => {
            "no commit after the one that adds the test changes a file of proof.fixes, so the test never ran on the old code. Next step: commit the test first and the fix after it. A commit in between without the test, or with a test file that does not parse, starts the count again: join it with the commit that puts the test back.".into()
        }
        Fault::NotOneParent(commits) => format!(
            "the history since the base is not one line: {}. Next step: fetch the whole history (git fetch --unshallow) when this clone does not hold it. Else rebase the branch onto the base, so that each commit has one parent.",
            commits.join(", ")
        ),
        Fault::SourceNotKnown(files) => format!(
            "one commit moves the test out of more than one file ({}), so its first commit is not known. Next step: move the test in a commit of its own.",
            files.join(", ")
        ),
        Fault::NoFixPath => {
            "proof.fixes names no file. Next step: list the files that the fix changes.".into()
        }
    }
}

pub(crate) fn run_lines(state: &State, ask: &Ask, copies: &Digests) -> Vec<String> {
    let sides = match state {
        State::Proved => return Vec::new(),
        State::Failed(wrong) => wrong.clone(),
        State::Owed(sides) => sides.iter().map(|side| (*side, Run::NotRun)).collect(),
    };
    sides
        .iter()
        .map(|(side, run)| match side {
            Side::Replay => {
                let told = match (run, counted(copies)) {
                    (Run::Passed, Some((count, first))) if !ask.head_file.ends_with(".dart") => format!(
                        "the test passes, but both sides ran with a copy of {count} ({first}). When one is a build of the source, both sides ran the same code. Next step: give its package a script build that makes it, so that each side builds its own source. When none is, change the test so that it fails there, in a commit before the fix."
                    ),
                    _ => replayed(*run).to_owned(),
                };
                let told = match run {
                    _ if !ask.has_test_of_head() => told,
                    Run::DidNotStart => format!(
                        "{told} When it needs another new file, commit the test and that file before the fix."
                    ),
                    _ => told.replace(", in a commit before the fix", ""),
                };
                format!("on the old code (commit {}) {told}", ask.commit)
            }
            Side::Unfixed => format!(
                "on the head with the files of proof.fixes as at the commit {} {}",
                ask.unfixed.as_ref().map_or("", |one| one.commit.as_str()),
                unfixed(*run)
            ),
            Side::Head => format!("on the head {}", now(*run, copies)),
        })
        .collect()
}

/// Where a proved test failed.
pub(crate) fn failed_at(ask: &Ask) -> String {
    let commit = &ask.commit;
    if ask.is_then {
        return format!(
            "fails on the old code (commit {commit}), with its text of the head on the head without the fix, and"
        );
    }
    match ask.unfixed {
        None => format!("fails on the old code (commit {commit}) and"),
        Some(_) => format!(
            "fails with its text of the head on the old code (commit {commit}) and on the head without the fix, and"
        ),
    }
}

fn unfixed(run: Run) -> &'static str {
    match run {
        Run::Passed => {
            "the test passes, so these files did not repair a fault of the base. Next step: name the files that did, or commit the test first when the fix is another version of a package."
        }
        Run::DidNotStart => {
            "the test stops on an error before its own check fails. Next step: name each file of the code that the fix changes in proof.fixes, or commit the test before the fix."
        }
        _ => replayed(run),
    }
}

fn replayed(run: Run) -> &'static str {
    match run {
        Run::Passed => {
            "the test passes, so it does not catch the fault. Next step: change the test so that it fails there, in a commit before the fix."
        }
        Run::DidNotStart => {
            "the test stops on an error before its own check fails, so the fault is not shown. Next step: make the test reach an expect that fails there."
        }
        Run::Skipped => "the test is skipped. Next step: let it run, in a commit before the fix.",
        Run::NotListed => {
            "the test report does not name the test. Next step: write its title as one plain text."
        }
        Run::TimedOut => {
            "the test runs out of time, which does not show the fault. Next step: make the test fail by an expect."
        }
        Run::NotSteady => {
            "the test failed by its own check and ended in another way when it ran there again, so its result is chance. Next step: make the test give the same result each time, without a random value, the clock or a file outside the project."
        }
        Run::FailedByTest | Run::NotRun => "the test has no result.",
    }
}

fn now(run: Run, copies: &Digests) -> String {
    match run {
        Run::FailedByTest => {
            return format!("the test fails, {}. Next step: finish the fix, or take what the test needs into the commit.", checkout(copies));
        }
        Run::DidNotStart => {
            return format!("the test stops on an error before its check ends, {}. Next step: run the file alone in such a checkout to see the error, then fix it.", checkout(copies));
        }
        Run::Skipped => "the test is skipped. Next step: let it run.",
        Run::NotListed => {
            "the test report does not name the test. Next step: write its title as one plain text."
        }
        Run::TimedOut => "the test runs out of time. Next step: make it end in its time limit.",
        Run::Passed | Run::NotSteady | Run::NotRun => "the test has no result.",
    }
    .to_owned()
}
