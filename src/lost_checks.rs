//! A test that stays and checks less than before: the short way to turn a red test green. Each lost check needs an equal
//! one elsewhere, a new one in the same file or in a helper, or code that is gone.

use crate::code::{self, ancestors, field};
use crate::dart_uses::{Made, Use, Uses};
use crate::design_parts;
use crate::fallow::plain;
use crate::git::{self, Change, GitError};
use crate::gone_parts::{Gone, Parts, holds};
use crate::tool_output::is_generated;
use crate::{added_places, foreign, work};
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::Node;

const TESTS: [&str; 8] = [
    "test",
    "it",
    "xtest",
    "xit",
    "fit",
    "testWidgets",
    "testGoldens",
    "blocTest",
];
const GROUPS: [&str; 6] = [
    "describe",
    "fdescribe",
    "xdescribe",
    "suite",
    "context",
    "group",
];
const MOCK_CHECKS: [&str; 5] = [
    "verify",
    "verifyNever",
    "verifyInOrder",
    "verifyNoMoreInteractions",
    "verifyZeroInteractions",
];
const LOOPS: [&str; 6] = [
    "for_statement",
    "for_in_statement",
    "while_statement",
    "for_element",
    "list_comprehension",
    "generator_expression",
];
/// These say only that there is some value.
const WEAK: [&str; 6] = [
    "toBeDefined",
    "toBeTruthy",
    "assertIsNotNone",
    "isNotNull",
    "anything",
    "returnsNormally",
];
const WEAK_WITH_NOT: [&str; 3] = ["toBeNull", "toBeUndefined", "toThrow"];
const EXACT: [&str; 8] = [
    "toBe",
    "toEqual",
    "toStrictEqual",
    "equal",
    "strictEqual",
    "deepEqual",
    "deepStrictEqual",
    "assertEqual",
];
/// These hold for many values.
const OPEN: [&str; 16] = [
    "toBeGreaterThan",
    "toBeGreaterThanOrEqual",
    "toBeLessThan",
    "toBeLessThanOrEqual",
    "toBeTypeOf",
    "toBeInstanceOf",
    "assertGreater",
    "assertGreaterEqual",
    "assertLess",
    "assertLessEqual",
    "assertNotEqual",
    "greaterThan",
    "greaterThanOrEqualTo",
    "lessThan",
    "lessThanOrEqualTo",
    "isPositive",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Grip {
    /// One written value.
    Exact,
    /// Any value of many, such as each one above zero.
    Open,
    Other,
}

struct Check {
    form: String,
    text: String,
    /// The value that it asks about.
    subject: String,
    is_weak: bool,
    is_looped: bool,
    grip: Grip,
    /// How many values it compares.
    weight: usize,
    /// What the value that it asks about uses, in Dart.
    about: Vec<Use>,
}

struct Unit {
    groups: String,
    title: String,
    /// The title as it is written.
    name: String,
    line: u32,
    /// Whether a loop makes more than one test of it.
    is_table: bool,
    checks: Vec<Check>,
    /// Its text.
    body: String,
    /// Only in Dart.
    uses: Uses,
}

#[derive(Default)]
struct Read {
    units: Vec<Unit>,
    /// The checks outside each test, such as in a helper.
    loose: Vec<Check>,
    /// Each `throw` behind an `if`: a check that also tells the types what is there.
    throws: usize,
    /// What the code around the tests makes, in Dart.
    around: Made,
}

/// A changed test file. A side with no file is empty.
struct Texts {
    file: String,
    old: String,
    new: String,
}

#[derive(Debug, PartialEq, Eq)]
struct Lost {
    file: String,
    line: u32,
    said: String,
}

const RULE: &str = "lost-check";

struct Found {
    lost: Vec<Lost>,
    /// The removed tests that went with their part, each with its file.
    let_go: Vec<String>,
}

pub(crate) struct Told {
    pub(crate) findings: Vec<Value>,
    pub(crate) let_go: Vec<String>,
}

/// The findings of a change, as the job that reads the added lines tells them.
pub(crate) fn findings(
    root: &Path,
    base: &str,
    changes: &[Change],
    listed: &BTreeSet<String>,
) -> Result<Told, GitError> {
    let is_test = |file: &str| is_test(file) && is_ours(root, file);
    let tests: Vec<&str> = paths(changes).filter(|file| is_test(file)).collect();
    if tests.is_empty() {
        return Ok(Told {
            findings: Vec::new(),
            let_go: Vec::new(),
        });
    }
    let now = |file: &str| git::project_text(root, file).unwrap_or_default();
    let olds = old_texts(root, base, &tests)?;
    let texts: Vec<Texts> = tests
        .iter()
        .filter_map(|file| {
            let (old, new) = (olds.get(*file).cloned().unwrap_or_default(), now(file));
            let is_written = is_generated(file, if old.is_empty() { &new } else { &old });
            (!is_written).then(|| Texts {
                file: (*file).to_owned(),
                old,
                new,
            })
        })
        .collect();
    if texts.iter().all(|text| text.old.is_empty()) {
        return Ok(Told {
            findings: Vec::new(),
            let_go: Vec::new(),
        });
    }
    // Read only when a check is gone, because all code of the product is asked.
    let was = OnceCell::new();
    let is = OnceCell::new();
    let failed = OnceCell::new();
    let was = || {
        was.get_or_init(|| {
            let code: Vec<&str> = paths(changes).filter(|file| is_product(file)).collect();
            old_texts(root, base, &code).unwrap_or_else(|error| {
                drop(failed.set(error));
                BTreeMap::new()
            })
        })
    };
    let is_gone = |word: &str| {
        was().values().any(|text| holds(text, word)) && {
            let is = is.get_or_init(|| {
                let code = listed.iter().filter(|file| is_product(file));
                code.map(|file| now(file)).collect::<Vec<String>>()
            });
            !is.iter().any(|text| holds(text, word))
        }
    };
    let gone = OnceCell::new();
    let is_free = |check: &Check, unit: &Unit, around: &Made| {
        let gone = gone.get_or_init(|| {
            let is_dart = |file: &&str| file.ends_with(".dart");
            let is_part = |file: &&str| is_dart(file) && is_product(file);
            let changed: BTreeSet<&str> = paths(changes).filter(is_part).collect();
            let old = was().iter().filter(|(file, _)| is_dart(&file.as_str()));
            let all = || listed.iter().map(String::as_str);
            let other = all().filter(is_part).filter(|file| !changed.contains(file));
            let tests = all().filter(|file| is_dart(file) && is_test(file));
            Gone::new(Parts {
                was: old.map(|(_, text)| text.clone()).collect(),
                now: changed.iter().map(|file| now(file)).collect(),
                still: other.map(now).collect(),
                tests: tests.map(now).collect(),
            })
        });
        gone.is_test_of_it(&unit.uses, around)
            && !gone.asks_what_stays(&check.about, &unit.uses, around)
    };
    let Found { lost, let_go } = lost(&texts, &is_gone, &is_free);
    if let Some(error) = failed.into_inner() {
        return Err(error);
    }
    let told = lost.into_iter().map(|lost| {
        serde_json::json!({
            "file": lost.file,
            "line": lost.line,
            "rule": RULE,
            "message": lost.said,
        })
    });
    Ok(Told {
        findings: told.collect(),
        let_go,
    })
}

fn paths(changes: &[Change]) -> impl Iterator<Item = &str> {
    changes.iter().map(|change| change.path.as_str())
}

/// The texts of the files that the base has. One that is no UTF-8 is left out.
fn old_texts(
    root: &Path,
    base: &str,
    files: &[&str],
) -> Result<BTreeMap<String, String>, GitError> {
    if files.is_empty() {
        return Ok(BTreeMap::new());
    }
    let held = git::blobs_at(root, base)?;
    let files: Vec<&str> = files
        .iter()
        .copied()
        .filter(|file| held.contains_key(*file))
        .collect();
    let bytes = git::bytes_at(root, base, &files)?;
    let texts = files
        .iter()
        .zip(bytes)
        .filter_map(|(file, bytes)| Some(((*file).to_owned(), String::from_utf8(bytes).ok()?)));
    Ok(texts.collect())
}

fn is_ours(root: &Path, file: &str) -> bool {
    !work::has_modules_folder(file) && !foreign::is_foreign(root, file)
}

/// A test, or a file beside the tests that can hold the checks of a helper.
fn is_test(file: &str) -> bool {
    added_places::is_code(file) && added_places::is_test(file)
}

fn is_product(file: &str) -> bool {
    let is_text = [".arb", ".json", ".css", ".html", ".sql", ".svelte", ".vue"]
        .iter()
        .any(|end| file.ends_with(end));
    (is_text || added_places::is_code(file)) && !added_places::is_test(file)
}

/// A file and a test in it.
type At = (usize, usize);
type IsFree<'a> = dyn Fn(&Check, &Unit, &Made) -> bool + 'a;
type IsPair<'a> = dyn Fn(&At, &At) -> bool + 'a;

/// `is_gone`: whether a word stood in the changed code of the product and stands nowhere in it now.
/// `is_free`: whether a check of a removed Dart test went with the part that it was about.
fn lost(texts: &[Texts], is_gone: &dyn Fn(&str) -> bool, is_free: &IsFree<'_>) -> Found {
    let mut let_go = Vec::new();
    let mut names = Vec::new();
    let (mut olds, mut news) = (Vec::new(), Vec::new());
    for text in texts {
        if let (Some(old), Some(new)) = (read(&text.file, &text.old), read(&text.file, &text.new)) {
            names.push(text.file.as_str());
            olds.push(old);
            news.push(new);
        }
    }
    let pairs = paired(&olds, &news);
    let mut spare = Spare::of(&olds, &news, &pairs);
    let mut found = Vec::new();
    for (was, is) in &pairs {
        let (old, new) = (&olds[was.0].units[was.1], &news[is.0].units[is.1]);
        let fewer = (old.checks.len().saturating_sub(new.checks.len()))
            .max(strong(&old.checks).saturating_sub(strong(&new.checks)));
        let added = extra(&new.checks, &old.checks);
        if let Some(check) = opened(&old.checks, &new.checks)
            && !words(&check.text).any(is_gone)
            && !spare.has_equal(check)
        {
            found.push(Lost {
                file: names[is.0].to_owned(),
                line: new.line,
                said: format!(
                    "a check of one value in this test became one that many values pass. Keep the value, or write the new right one. Gone: {}",
                    first(&[check])
                ),
            });
            continue;
        }
        if fewer == 0 || added.iter().any(|check| check.is_looped && !check.is_weak) {
            continue;
        }
        let mut gone = extra(&old.checks, &new.checks);
        let is_said = |check: &Check| {
            let mut now = new.checks.iter().filter(|other| !other.is_weak);
            check.is_weak && now.any(|other| other.subject == check.subject)
        };
        gone.retain(|check| {
            !is_said(check) && !words(&check.text).any(is_gone) && !spare.has_equal(check)
        });
        // One check of a list or an object can say what more than one said.
        let less = |is_strong| values(&gone, is_strong).saturating_sub(values(&added, is_strong));
        let less = less(true).max(less(false));
        let missing = fewer.min(less).min(gone.len());
        if cover(&mut spare.files[is.0], &mut spare.helpers, missing) < missing {
            found.push(Lost {
                file: names[is.0].to_owned(),
                line: new.line,
                said: said(new, &gone, old.checks.len()),
            });
        }
    }
    // `test-rules` and `py-test` ask by planted faults or by a run whether a removed test can go. Dart has no such run.
    let is_kept = |at: &At| pairs.iter().any(|(was, _)| was == at);
    for (file, read) in news.iter().enumerate() {
        let is_new = |number: usize| !pairs.iter().any(|(_, is)| *is == (file, number));
        let units = read.units.iter().enumerate();
        for (_, unit) in units.filter(|(number, unit)| is_new(*number) && checks_nothing(unit)) {
            let removed = olds[file].units.iter().enumerate();
            let mut gone = removed
                .filter(|(number, _)| !is_kept(&(file, *number)))
                .flat_map(|(_, old)| &old.checks)
                .filter(|check| !check.is_weak && asks_about(check, unit));
            let Some(check) =
                gone.find(|check| !words(&check.text).any(is_gone) && !spare.has_equal(check))
            else {
                continue;
            };
            if cover(&mut spare.files[file], &mut spare.helpers, 1) == 0 {
                found.push(Lost {
                    file: names[file].to_owned(),
                    line: unit.line,
                    said: format!(
                        "this new test runs the code of a removed test and checks nothing. Check the value here. Gone: {}",
                        first(&[check])
                    ),
                });
            }
        }
    }
    for (file, read) in olds.iter().enumerate() {
        let units = read.units.iter().enumerate();
        for (number, unit) in units.filter(|_| names[file].ends_with(".dart")) {
            if is_kept(&(file, number)) {
                continue;
            }
            let mut gone: Vec<&Check> = unit.checks.iter().collect();
            gone.retain(|check| {
                !words(&check.text).any(is_gone)
                    && !spare.has_equal(check)
                    && !is_free(check, unit, &read.around)
            });
            if unit
                .checks
                .iter()
                .any(|check| is_free(check, unit, &read.around))
            {
                let_go.push(format!("{}: {}", names[file], unit.name));
            }
            if cover(&mut spare.rows[file], &mut spare.helpers, gone.len()) < gone.len() {
                found.push(Lost {
                    file: names[file].to_owned(),
                    line: 1,
                    said: format!(
                        "a test is gone with checks that no other test has. Put it back, or write checks as strong in this file. Test: {}. First check: {}",
                        unit.name,
                        first(&gone)
                    ),
                });
            }
        }
    }
    Found {
        lost: found,
        let_go,
    }
}

/// A check of one written value that is now a check of the same thing with room for many values.
fn opened<'a>(old: &'a [Check], new: &[Check]) -> Option<&'a Check> {
    let count = |checks: &[Check], grip: Grip, subject: Option<&str>| {
        let held = checks.iter().filter(|check| check.grip == grip);
        held.filter(|check| subject.is_none_or(|subject| check.subject == subject))
            .count()
    };
    if count(new, Grip::Exact, None) >= count(old, Grip::Exact, None) {
        return None;
    }
    old.iter().find(|check| {
        let subject = Some(check.subject.as_str());
        check.grip == Grip::Exact
            && count(new, Grip::Exact, subject) < count(old, Grip::Exact, subject)
            && count(new, Grip::Open, subject) > count(old, Grip::Open, subject)
    })
}

/// Whether a test holds no check, also none that a query or a helper makes by itself.
fn checks_nothing(unit: &Unit) -> bool {
    const BY_THEMSELVES: [&str; 9] = [
        "getBy",
        "getAllBy",
        "findBy",
        "findAllBy",
        "waitFor",
        "assert",
        "expect",
        "verify",
        "check",
    ];
    let mut names = words(&unit.body);
    unit.checks.is_empty()
        && !names.any(|name| BY_THEMSELVES.iter().any(|one| name.starts_with(one)))
}

/// Whether the test calls what the check asked about.
fn asks_about(check: &Check, unit: &Unit) -> bool {
    let calls = |name: &str| check.subject.contains(&format!("{name}("));
    words(&check.subject).any(|name| calls(name) && words(&unit.body).any(|word| word == name))
}

fn strong(checks: &[Check]) -> usize {
    checks.iter().filter(|check| !check.is_weak).count()
}

/// How many values the checks compare, or only the strong ones of them.
fn values(checks: &[&Check], is_strong: bool) -> usize {
    let counted = checks.iter().filter(|check| !is_strong || !check.is_weak);
    counted.map(|check| check.weight).sum()
}

fn first(gone: &[&Check]) -> String {
    let text = gone.first().map_or("", |check| check.text.as_str());
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ")
}

fn said(new: &Unit, gone: &[&Check], before: usize) -> String {
    let now = new.checks.len();
    let what = if now < before {
        format!("this test has fewer checks ({before} before, {now} now)")
    } else {
        "a check of a value in this test became one that any value passes".to_owned()
    };
    format!(
        "{what}. Keep the check, or write one as strong in this file. Gone: {}",
        first(gone)
    )
}

/// The checks that the change adds and that no test needs to make up for its own.
struct Spare {
    /// The files that hold each new form.
    equal: BTreeMap<String, Vec<usize>>,
    /// How many more strong checks the new tests and the grown ones of each file hold.
    files: Vec<usize>,
    /// How many more values they compare: one new test can hold what more than one removed test held.
    rows: Vec<usize>,
    helpers: usize,
}

const MANY: usize = 10_000;

impl Spare {
    fn of(olds: &[Read], news: &[Read], pairs: &[(At, At)]) -> Spare {
        let mut equal: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut files = Vec::new();
        let mut rows = Vec::new();
        let mut helpers = 0;
        for (at, (old, new)) in olds.iter().zip(news).enumerate() {
            for check in extra(all(new), all(old)) {
                equal.entry(check.form.clone()).or_default().push(at);
            }
            helpers += strong(&new.loose).saturating_sub(strong(&old.loose));
            let before = |number: usize| {
                let was = pairs.iter().find(|(_, is)| *is == (at, number));
                was.map(|(was, _)| &olds[was.0].units[was.1])
            };
            let throws = new.throws.saturating_sub(old.throws);
            let units = || new.units.iter().enumerate();
            let grown = units().map(|(number, unit)| {
                strong(&unit.checks)
                    .saturating_sub(before(number).map_or(0, |was| strong(&was.checks)))
            });
            files.push(grown.sum::<usize>() + throws);
            let wider = units().map(|(number, unit)| {
                let was = before(number);
                if was.is_none() && unit.is_table && strong(&unit.checks) > 0 {
                    // Each row is a test, and the rows can come from anywhere.
                    return MANY;
                }
                let all = |unit: &Unit| values(&unit.checks.iter().collect::<Vec<_>>(), true);
                all(unit).saturating_sub(was.map_or(0, all))
            });
            rows.push(wider.sum::<usize>() + throws);
        }
        Spare {
            equal,
            files,
            rows,
            helpers,
        }
    }

    fn has_equal(&mut self, check: &Check) -> bool {
        let Some(at) = self.equal.get_mut(&check.form).and_then(Vec::pop) else {
            return false;
        };
        self.files[at] = self.files[at].saturating_sub(1);
        self.rows[at] = self.rows[at].saturating_sub(check.weight);
        true
    }
}

fn cover(left: &mut usize, helpers: &mut usize, wanted: usize) -> usize {
    let own = wanted.min(*left);
    *left -= own;
    let other = (wanted - own).min(*helpers);
    *helpers -= other;
    own + other
}

fn all(read: &Read) -> impl Iterator<Item = &Check> {
    read.units
        .iter()
        .flat_map(|unit| &unit.checks)
        .chain(&read.loose)
}

/// The checks of `these` that `those` do not hold as often.
fn extra<'a>(
    these: impl IntoIterator<Item = &'a Check>,
    those: impl IntoIterator<Item = &'a Check>,
) -> Vec<&'a Check> {
    let mut held: BTreeMap<&str, usize> = BTreeMap::new();
    for check in those {
        *held.entry(&check.form).or_default() += 1;
    }
    these
        .into_iter()
        .filter(|check| match held.get_mut(check.form.as_str()) {
            Some(count) if *count > 0 => {
                *count -= 1;
                false
            }
            _ => true,
        })
        .collect()
}

/// Each old test with the test that it is now: by its groups and title, by its title, then by equal checks.
fn paired(olds: &[Read], news: &[Read]) -> Vec<(At, At)> {
    let places = |reads: &[Read]| -> Vec<At> {
        let each = reads.iter().enumerate();
        each.flat_map(|(file, read)| (0..read.units.len()).map(move |unit| (file, unit)))
            .collect()
    };
    let (mut left, mut free) = (places(olds), places(news));
    let old = |at: &At| &olds[at.0].units[at.1];
    let new = |at: &At| &news[at.0].units[at.1];
    let shared =
        |was: &At, is: &At| old(was).checks.len() - extra(&old(was).checks, &new(is).checks).len();
    let same_title = |was: &At, is: &At| old(was).title == new(is).title;
    let same_groups = |was: &At, is: &At| same_title(was, is) && old(was).groups == new(is).groups;
    let ways: [&IsPair<'_>; 4] = [
        &|was, is| was.0 == is.0 && same_groups(was, is),
        &|was, is| was.0 == is.0 && same_title(was, is),
        &|was, is| same_title(was, is) && shared(was, is) > 0,
        &|was, is| was.0 == is.0 && shared(was, is) > 0,
    ];
    let mut pairs = Vec::new();
    for is_pair in ways {
        left.retain(|was| {
            let fits = free.iter().enumerate().filter(|(_, is)| is_pair(was, is));
            // Of equal ones the first.
            let best = fits.min_by_key(|(_, is)| std::cmp::Reverse(shared(was, is)));
            let Some(at) = best.map(|(at, _)| at) else {
                return true;
            };
            pairs.push((*was, free.remove(at)));
            false
        });
    }
    pairs.sort_unstable();
    pairs
}

/// The names in a check and its texts in quotes.
fn words(text: &str) -> impl Iterator<Item = &str> {
    let names = text.split(|sign: char| !sign.is_alphanumeric() && sign != '_' && sign != '$');
    let quoted = text.split(['"', '\'', '`']).skip(1).step_by(2);
    names
        .chain(quoted)
        .filter(|word| word.chars().count() > 2 && !word.bytes().all(|byte| byte.is_ascii_digit()))
}

fn read(file: &str, text: &str) -> Option<Read> {
    let tree = code::tree(file, text)?;
    let said = |node: Node<'_>| text.get(node.byte_range()).unwrap_or_default();
    let mut found = Read::default();
    let mut units: BTreeMap<usize, Unit> = BTreeMap::new();
    let is_dart = file.ends_with(".dart");
    for node in design_parts::nodes(tree.root_node())
        .into_iter()
        .filter(Node::is_named)
    {
        if let Some((name, line)) = titled(node, &said, &TESTS) {
            units.entry(node.id()).or_insert_with(|| Unit {
                groups: groups(node, &said),
                title: plain(name),
                name: name.trim_matches(['"', '\'', '`']).to_owned(),
                line,
                is_table: ancestors(node).any(|one| is_loop(one, &said)),
                checks: Vec::new(),
                body: said(node).to_owned(),
                uses: if is_dart {
                    Uses::of(node, text, &|_| false)
                } else {
                    Uses::default()
                },
            });
        }
        let is_behind_if =
            |one: Node<'_>| ancestors(one).take(2).any(|up| up.kind() == "if_statement");
        if node.kind() == "throw_statement" && is_behind_if(node) {
            found.throws += 1;
        }
        if is_check(node, &said) && !is_never_run(node, text, &said) {
            let mut test = ancestors(node).filter(|one| units.contains_key(&one.id()));
            // A test of Python can hold a function of its own.
            let own = test
                .by_ref()
                .last()
                .and_then(|one| units.get_mut(&one.id()));
            let mut check = check(node, &said);
            if is_dart {
                let asked = code::arguments(node).into_iter().take(1);
                let uses = asked.map(|one| Uses::of(one, text, &|_| false));
                check.about = uses.flat_map(|uses| uses.body).collect();
            }
            own.map_or(&mut found.loose, |unit| &mut unit.checks)
                .push(check);
        }
    }
    if is_dart {
        let is_test = |node: Node<'_>| units.contains_key(&node.id());
        found.around = Uses::of(tree.root_node(), text, &is_test).made;
    }
    found.units = units.into_values().collect();
    found.units.sort_by_key(|unit| unit.line);
    Some(found)
}

/// The last name of what is called, and the first one of its chain.
fn called<'t>(call: Node<'_>, said: &impl Fn(Node<'_>) -> &'t str) -> Option<(&'t str, &'t str)> {
    let mut node = field(call, "function")?;
    let mut last = None;
    loop {
        node = match node.kind() {
            "identifier" => return Some((last.unwrap_or_else(|| said(node)), said(node))),
            "member_expression" | "attribute" => {
                let name = field(node, "property").or_else(|| field(node, "attribute"))?;
                last = last.or_else(|| Some(said(name)));
                field(node, "object")?
            }
            "call_expression" | "call" | "instantiation_expression" => field(node, "function")?,
            _ => return last.map(|last| (last, "")),
        };
    }
}

fn is_call(node: Node<'_>) -> bool {
    matches!(node.kind(), "call_expression" | "call")
}

/// The title and the line of a test or a group.
fn titled<'t>(
    node: Node<'_>,
    said: &impl Fn(Node<'_>) -> &'t str,
    names: &[&str],
) -> Option<(&'t str, u32)> {
    let line = u32::try_from(node.start_position().row + 1).ok()?;
    if matches!(node.kind(), "function_definition" | "class_definition") {
        let name = said(field(node, "name")?);
        let is_group = node.kind() == "class_definition";
        let is_wanted =
            is_group == names.contains(&"group") && (is_group || name.starts_with("test"));
        return is_wanted.then_some((name, line));
    }
    if !is_call(node) || node.parent().is_some_and(is_call) {
        return None;
    }
    let (last, first) = called(node, said)?;
    let is_group = GROUPS.contains(&last) || GROUPS.contains(&first);
    let is_named = names.contains(&first) && (is_group == names.contains(&"group"));
    if !is_named {
        return None;
    }
    let arguments = code::arguments(node);
    let title = arguments.first().filter(|_| arguments.len() > 1)?;
    Some((said(*title), line))
}

fn groups<'t>(node: Node<'_>, said: &impl Fn(Node<'_>) -> &'t str) -> String {
    let titles = ancestors(node).filter_map(|one| titled(one, said, &GROUPS));
    titles.map(|(title, _)| plain(title) + "\u{1}").collect()
}

fn is_check<'t>(node: Node<'_>, said: &impl Fn(Node<'_>) -> &'t str) -> bool {
    let is_word = |name: &str, word: &str| {
        name.strip_prefix(word)
            .is_some_and(|rest| !rest.starts_with(|sign: char| sign.is_ascii_lowercase()))
    };
    match node.kind() {
        "assert_statement" | "assertion" => true,
        "named_argument" => ["expect:", "verify:"]
            .iter()
            .any(|name| said(node).starts_with(name)),
        "call" => called(node, said).is_some_and(|(last, first)| {
            last.starts_with("assert") || first == "pytest" && matches!(last, "raises" | "warns")
        }),
        "call_expression" => {
            let Some(function) = field(node, "function") else {
                return false;
            };
            let name = said(function);
            let is_plain = function.kind() == "identifier";
            is_plain && (is_word(name, "expect") || is_word(name, "assert"))
                || is_plain && MOCK_CHECKS.contains(&name)
                || matches!(name, "expect.soft" | "expect.poll")
                || name.starts_with("assert.")
        }
        _ => false,
    }
}

fn is_loop<'t>(node: Node<'_>, said: &impl Fn(Node<'_>) -> &'t str) -> bool {
    let is_each = |(last, _)| matches!(last, "forEach" | "map");
    LOOPS.contains(&node.kind()) || is_call(node) && called(node, said).is_some_and(is_each)
}

/// Whether the code stands in a loop over an empty list, or behind `if (false)`.
fn is_never_run<'t>(node: Node<'_>, text: &str, said: &impl Fn(Node<'_>) -> &'t str) -> bool {
    let is_empty_list = |one: Node<'_>| {
        let mut one = one;
        while matches!(
            one.kind(),
            "as_expression" | "satisfies_expression" | "parenthesized_expression"
        ) {
            let Some(inner) = one.named_child(0) else {
                return false;
            };
            one = inner;
        }
        let is_bare = |one: Node<'_>| {
            matches!(one.kind(), "array" | "list" | "list_literal") && one.named_child_count() == 0
        };
        if one.kind() != "identifier" {
            return is_bare(one);
        }
        // A list that is named only where it is made and here gets no value between the two.
        let name = said(one);
        let named = words(text).filter(|word| *word == name).count();
        named == 2
            && ancestors(one).last().is_some_and(|top| {
                design_parts::nodes(top).into_iter().any(|made| {
                    made.kind() == "variable_declarator"
                        && field(made, "name").is_some_and(|own| said(own) == name)
                        && field(made, "value").is_some_and(is_bare)
                })
            })
    };
    ancestors(node).any(|around| match around.kind() {
        "for_in_statement" | "for_statement" => field(around, "right").is_some_and(is_empty_list),
        "if_statement" => {
            field(around, "condition")
                .is_some_and(|asked| matches!(said(asked), "(false)" | "false" | "False"))
                && field(around, "consequence")
                    .is_some_and(|then| then.byte_range().contains(&node.start_byte()))
        }
        _ => false,
    })
}

/// How much room a check leaves, and what it asks about.
fn grip<'t>(
    node: Node<'_>,
    matcher: &str,
    is_not: bool,
    whole: Node<'_>,
    said: &impl Fn(Node<'_>) -> &'t str,
) -> (Grip, Option<&'t str>) {
    if node.kind() == "assert_statement" {
        let Some(asked) = node
            .named_child(0)
            .filter(|one| one.kind() == "comparison_operator" && one.named_child_count() == 2)
        else {
            return (Grip::Other, None);
        };
        let (Some(left), Some(right)) = (asked.named_child(0), asked.named_child(1)) else {
            return (Grip::Other, None);
        };
        let sign = said(asked)
            .get(left.byte_range().len()..said(asked).len() - right.byte_range().len())
            .unwrap_or_default()
            .trim();
        let grip = match sign {
            "==" if is_fixed(right) => Grip::Exact,
            ">" | ">=" | "<" | "<=" | "!=" => Grip::Open,
            _ => Grip::Other,
        };
        return (grip, Some(said(left)));
    }
    let own = code::arguments(node);
    // `expect(value).toBe(1)` has the written value in its last call, the others in their second place.
    let written = if whole == node {
        own.get(1).copied()
    } else {
        code::arguments(whole).first().copied()
    };
    let is_open = |name: &str| OPEN.contains(&name);
    let is_exact = EXACT.contains(&matcher);
    let by_call = written.map(|one| said(one).split('(').next().unwrap_or_default());
    let is_plain = whole == node && matcher.is_empty();
    let grip = if is_open(matcher) || is_not && is_exact || is_plain && by_call.is_some_and(is_open)
    {
        Grip::Open
    } else if !is_not && written.is_some_and(is_fixed) && (is_exact || is_plain) {
        Grip::Exact
    } else {
        Grip::Other
    };
    (grip, None)
}

/// Whether the text is the same in each run, such as `true` or `1`.
fn is_fixed(node: Node<'_>) -> bool {
    let kind = node.kind();
    matches!(
        kind,
        "true" | "false" | "boolean_literal" | "none" | "null" | "integer" | "float"
    ) || kind.contains("number")
        || kind.contains("integer_literal")
        || kind.contains("string")
            && !code::below(node).iter().any(|one| {
                one.kind().contains("substitution") || one.kind().contains("interpolation")
            })
}

/// The check with the words that follow it, such as `.not.toBe(1)`.
fn check<'t>(node: Node<'_>, said: &impl Fn(Node<'_>) -> &'t str) -> Check {
    let mut whole = node;
    let mut matchers = Vec::new();
    while let Some(outer) = whole.parent() {
        let is_part = match outer.kind() {
            "member_expression" => {
                matchers.extend(field(outer, "property").map(said));
                true
            }
            "call_expression" => field(outer, "function") == Some(whole),
            _ => false,
        };
        if !is_part {
            break;
        }
        whole = outer;
    }
    let text = said(whole);
    let is_not = matchers.contains(&"not");
    let last = matchers.last().copied().unwrap_or_default();
    let arguments = code::arguments(node);
    let expected = arguments.get(1).map(|one| said(*one)).unwrap_or_default();
    let name = called(node, said).map_or("", |(last, _)| last);
    let is_compared = arguments
        .first()
        .is_some_and(|one| one.kind().contains("binary") || one.kind().contains("comparison"));
    let is_any = text.contains("(expect.anything())") || text.contains("(expect.any(Object))");
    let is_always = match node.kind() {
        "assert_statement" => node.named_child(0).is_some_and(is_fixed),
        // Some write the expected value first in `assert.equal(1, value)`.
        "call_expression" if called(node, said).is_some_and(|(_, first)| first == "assert") => {
            !arguments.is_empty() && arguments.iter().take(2).all(|one| is_fixed(*one))
        }
        "call_expression" => arguments.first().is_some_and(|one| is_fixed(*one)),
        _ => false,
    };
    let is_weak = is_any
        || is_always
        || !is_compared
            && (WEAK.contains(&last) && !is_not
                || is_not && WEAK_WITH_NOT.contains(&last)
                || WEAK.contains(&expected)
                || WEAK.contains(&name))
        || node.kind() == "assert_statement"
            && node.named_child(0).is_some_and(|one| {
                matches!(one.kind(), "identifier" | "attribute")
                    || said(one).trim_end().ends_with("is not None")
                        && one.kind() == "comparison_operator"
            });
    let is_plain_expect = field(node, "function").is_some_and(|one| said(one) == "expect");
    let matcher = if last.is_empty() && !is_plain_expect {
        name
    } else {
        last
    };
    let (grip, asked) = grip(node, matcher, is_not, whole, said);
    let subject = arguments.first().map_or(text, |one| said(*one));
    let mut around = ancestors(whole).take_while(|one| titled(*one, said, &TESTS).is_none());
    Check {
        form: plain(text),
        text: text.to_owned(),
        subject: asked.unwrap_or(subject).to_owned(),
        is_weak,
        grip,
        about: Vec::new(),
        is_looped: around.any(|one| is_loop(one, said)),
        weight: weight(whole),
    }
}

/// The values in the lists and objects of a check.
fn weight(node: Node<'_>) -> usize {
    let is_held = |one: &Node<'_>| {
        let is_box = |one: Node<'_>| {
            matches!(
                one.kind(),
                "array"
                    | "list"
                    | "list_literal"
                    | "tuple"
                    | "object"
                    | "dictionary"
                    | "set_or_map_literal"
                    | "record_literal"
            )
        };
        let is_value = one.kind() == "shorthand_property_identifier"
            || one.kind() == "pair" && !field(*one, "value").is_some_and(is_box);
        is_value
            || !is_box(*one)
                && one.parent().is_some_and(|parent| {
                    is_box(parent) && !matches!(parent.kind(), "object" | "dictionary")
                })
    };
    code::below(node)
        .iter()
        .filter(|one| is_held(one))
        .count()
        .max(1)
}

#[cfg(test)]
mod tests {
    use super::{Texts, lost};

    fn text(file: &str, old: &str, new: &str) -> Texts {
        Texts {
            file: file.into(),
            old: old.into(),
            new: new.into(),
        }
    }

    fn count(texts: &[Texts]) -> usize {
        lost(texts, &|word| word == "gone", &|_, unit, around| {
            unit.uses.names(around).contains("Gone")
        })
        .lost
        .len()
    }

    const SCRIPT: &str = "a.test.ts";
    const PYTHON: &str = "test_a.py";
    const DART: &str = "test/a_test.dart";

    fn script(body: &str) -> String {
        format!("test(\"adds\", async () => {{ {body} }});\n")
    }

    fn python(body: &str) -> String {
        format!("def test_adds():\n    {}\n", body.replace("; ", "\n    "))
    }

    fn dart(body: &str) -> String {
        format!("void main() {{ test('adds', () async {{ {body} }}); }}\n")
    }

    #[test]
    fn a_test_that_stays_and_loses_a_check_is_named() {
        let cases = [
            (
                SCRIPT,
                script("expect(a).toBe(1); expect(b).toBe(2);"),
                script("expect(a).toBe(1);"),
            ),
            (SCRIPT, script("expect(a).toBe(1);"), script("run(a);")),
            (
                SCRIPT,
                script("expect(a).toBe(1);"),
                script("expect(a).toBeDefined();"),
            ),
            (
                SCRIPT,
                script("expect(a).toBe(1);"),
                script("expect(a).not.toBeNull();"),
            ),
            (
                SCRIPT,
                script("expect(a).toBe(1);"),
                script("/* expect(a).toBe(1); */"),
            ),
            (SCRIPT, script("assert.equal(a, 1);"), script("run();")),
            (
                PYTHON,
                python("assert a == 1; assert b == 2"),
                python("assert b == 2"),
            ),
            (
                PYTHON,
                python("assert a == 1"),
                python("assert a is not None"),
            ),
            (PYTHON, python("assert a == 1"), python("assert a")),
            (PYTHON, python("self.assertEqual(a, 1)"), python("run(a)")),
            (
                DART,
                dart("expect(a, 1); expect(b, 2);"),
                dart("expect(a, 1);"),
            ),
            // The other check is another one, not one of more values.
            (
                SCRIPT,
                script("expect(a).toEqual([1, 2, 3]); expect(b).toBe(6);"),
                script("expect(a).toEqual([1, 2, 4]);"),
            ),
            (
                SCRIPT,
                script("expect(a).toEqual({ a: 1, b: 2 }); expect(b).toBe(6);"),
                script("expect(a).toEqual({ a: 1, b: 3 });"),
            ),
            (
                PYTHON,
                python("assert a == [1, 2, 3]; assert b == 6"),
                python("assert a == [1, 2, 4]"),
            ),
            (
                DART,
                dart("expect(a, [1, 2, 3]); expect(b, 6);"),
                dart("expect(a, [1, 2, 4]);"),
            ),
            // These pass with any value.
            (
                SCRIPT,
                script("expect(a).toBe(1);"),
                script("expect(true).toBe(true);"),
            ),
            // These pass with many values.
            (
                SCRIPT,
                script("expect(f(9)).toBe(16);"),
                script("expect(f(9)).toBeGreaterThan(0);"),
            ),
            (
                SCRIPT,
                script("expect(f(9)).toEqual(16);"),
                script("expect(f(9)).not.toBe(0);"),
            ),
            (
                PYTHON,
                python("assert f(9) == 16"),
                python("assert f(9) > 0"),
            ),
            (
                PYTHON,
                python("self.assertEqual(f(9), 16)"),
                python("self.assertGreater(f(9), 0)"),
            ),
            (
                DART,
                dart("expect(f(9), 16);"),
                dart("expect(f(9), greaterThan(0));"),
            ),
            // These never run.
            (
                SCRIPT,
                script("expect(f(9)).toBe(16);"),
                script("for (const one of [] as number[]) { expect(f(one)).toBe(16); }"),
            ),
            (
                SCRIPT,
                script("expect(f(9)).toBe(16);"),
                script(
                    "const none: number[] = []; for (const one of none) { expect(f(one)).toBe(16); }",
                ),
            ),
            (
                SCRIPT,
                script("expect(f(9)).toBe(16);"),
                script("if (false) { expect(f(9)).toBe(16); }"),
            ),
            (
                PYTHON,
                python("assert f(9) == 16"),
                "def test_adds():\n    for one in []:\n        assert f(one) == 16\n".into(),
            ),
            // Another test takes the place of the one that failed, and checks nothing.
            (
                SCRIPT,
                script("expect(cost(9)).toBe(16);"),
                "test(\"has a cost\", () => { cost(9); });\n".into(),
            ),
            (
                SCRIPT,
                script("expect(a).toEqual({ a: 1 });"),
                script("expect(a).toEqual(expect.any(Object));"),
            ),
            (PYTHON, python("assert a == 1"), python("assert True")),
            (DART, dart("expect(a, 1);"), dart("expect(true, isTrue);")),
            (DART, dart("expect(a, 1);"), dart("expect(a, isNotNull);")),
            (
                DART,
                dart("verify(() => a.b()).called(1); expect(b, 2);"),
                dart("expect(b, 2);"),
            ),
            (
                DART,
                dart("expect(a, 1);"),
                "void main() { test('other', () { run(); }); }\n".into(),
            ),
        ];
        for (file, old, new) in cases {
            assert_eq!(count(&[text(file, &old, &new)]), 1, "{old}{new}");
            assert_eq!(count(&[text(file, &old, &old)]), 0, "{old}");
        }
    }

    #[test]
    fn a_usual_change_of_a_test_passes() {
        let two = "expect(a).toBe(1); expect(b).toBe(2);";
        let cases = [
            // Another value, a stronger check, one check of all values, a loop.
            (
                SCRIPT,
                script(two),
                script("expect(a).toBe(3); expect(b).toBe(4);"),
            ),
            (
                SCRIPT,
                script("expect(a).toBeDefined();"),
                script("expect(a).toBe(1);"),
            ),
            (
                SCRIPT,
                script(two),
                script("expect([a, b]).toEqual([1, 2]);"),
            ),
            (
                SCRIPT,
                script(two),
                script("expect({ a, b }).toEqual({ a: 1, b: 2 });"),
            ),
            (
                SCRIPT,
                script(two),
                script("for (const [is, was] of all) { expect(is).toBe(was); }"),
            ),
            // A check that also tells the type.
            (
                SCRIPT,
                script(two),
                script("if (a !== 1) { throw new Error(\"a\"); } expect(b).toBe(2);"),
            ),
            // A text can hold a value, and some write the expected value first.
            (
                SCRIPT,
                script("expect(String(a)).toBe(\"1\");"),
                script("expect(`${a}`).toBe(\"1\");"),
            ),
            (
                SCRIPT,
                script("assert.equal(a, 1);"),
                script("assert.equal(1, a);"),
            ),
            (
                DART,
                dart("expect(a.toString(), '1');"),
                dart("expect('$a', '1');"),
            ),
            // Room for many values beside a check of the whole, and a loop that gets its list.
            (
                SCRIPT,
                script("expect(f(9).length).toBe(2);"),
                script("expect(f(9).length).toBeGreaterThan(0); expect(f(9)).toEqual(\"ab\");"),
            ),
            (
                SCRIPT,
                script("expect(f(9)).toBeLessThan(20);"),
                script("expect(f(9)).toBeLessThan(10);"),
            ),
            (
                SCRIPT,
                script("expect(f(9)).toBe(16);"),
                script("const all: number[] = []; all.push(9); for (const one of all) { expect(f(one)).toBe(16); }"),
            ),
            (PYTHON, python("assert f(9) == 16"), python("assert f(9) == 18")),
            // A new test of other code, and one whose query checks by itself.
            (
                SCRIPT,
                script("expect(cost(9)).toBe(16);"),
                "test(\"starts\", () => { start(); });\n".into(),
            ),
            (
                SCRIPT,
                script("expect(cost(9)).toBe(16);"),
                "test(\"shows\", async () => { show(cost(9)); await screen.findByText(\"16\"); });\n".into(),
            ),
            // The code of the check is gone.
            (
                SCRIPT,
                script("expect(gone).toBe(1); expect(b).toBe(2);"),
                script("expect(b).toBe(2);"),
            ),
            (
                PYTHON,
                python("assert a == 1; assert b == 2"),
                python("assert (a, b) == (1, 2)"),
            ),
            (PYTHON, python("assert a == 1"), python("assert a == 2")),
            (
                PYTHON,
                python("assert x.gone == 1; assert b == 2"),
                python("assert b == 2"),
            ),
            (
                DART,
                dart("expect(a, 1); expect(b, 2);"),
                dart("expect([a, b], [1, 2]);"),
            ),
            (
                DART,
                dart("expect(a, 1); expect(b, 2);"),
                dart("expect((a, b), (1, 2));"),
            ),
            (
                SCRIPT,
                script(two),
                script("expect({ a, b }).toEqual(wanted);"),
            ),
            // A stronger check of the same value stays.
            (
                SCRIPT,
                script("expect(a).toBeDefined(); expect(a).toBe(1);"),
                script("expect(a).toBe(1);"),
            ),
            (DART, dart("expect(a, 1);"), dart("expect(a, 2);")),
            (DART, dart("expect(gone, 1);"), "void main() {}\n".into()),
        ];
        for (file, old, new) in cases {
            assert_eq!(count(&[text(file, &old, &new)]), 0, "{old}{new}");
        }
    }

    #[test]
    fn a_dart_test_goes_with_the_type_that_it_builds() {
        let empty = "void main() {}\n";
        for built in ["Gone(a)", "const Gone(a)", "Gone.wide(a)", "[Gone<int>(a)]"] {
            let old = dart(&format!("show({built}); expect(size, 4);"));
            assert_eq!(count(&[text(DART, &old, empty)]), 0, "{built}");
        }
        for named in ["Stays(a)", "/* Gone(a) */ b", "'Gone(a)'", "NotGone(a)"] {
            let old = dart(&format!("show({named}); expect(size, 4);"));
            assert_eq!(count(&[text(DART, &old, empty)]), 1, "{named}");
        }
        for before in [
            "setUp(() { a = Gone(1); });",
            "setUpAll(() { a = Gone(1); });",
            "final a = Gone(1);",
        ] {
            let old =
                dart("show(a); expect(size, 4);").replace("{ test", &format!("{{ {before} test"));
            assert_eq!(count(&[text(DART, &old, empty)]), 0, "{before}");
        }
        let old = dart("show(Gone(a)); expect(size, 4); expect(b, 1);");
        let new = dart("show(Stays(a)); expect(size, 4);");
        assert_eq!(count(&[text(DART, &old, &new)]), 1);
    }

    #[test]
    fn dart_tests_that_become_one_pass() {
        let old = "void main() { test('one', () { expect(f(1), 1); }); test('two', () { expect(f(2), 4); }); }\n";
        let table = "void main() { for (final (a, b) in [(1, 1), (2, 4)]) { test('of $a', () { expect(f(a), b); }); } }\n";
        let list = "void main() { test('both', () { expect([f(1), f(2)], [1, 4]); }); }\n";
        let one = "void main() { test('both', () { expect(g(1), 1); }); }\n";
        assert_eq!(count(&[text(DART, old, table)]), 0);
        assert_eq!(count(&[text(DART, old, list)]), 0);
        assert_eq!(count(&[text(DART, old, one)]), 1);
    }

    #[test]
    fn one_new_test_makes_up_for_no_more_than_its_checks_in_a_test_that_stays() {
        let all = "expect(a).toBe(1); expect(b).toBe(2); expect(c).toBe(3);";
        let old = script(all);
        let less = script("expect(a).toBe(1);");
        let object = "test(\"z\", () => { expect(q).toEqual({ a: 1, b: 2, c: 3 }); });\n";
        let table = "for (const n of [1]) { test(`z ${n}`, () => { expect(q).toBe(n); }); }\n";
        for new in [object, table] {
            assert_eq!(
                count(&[text(SCRIPT, &old, &(less.clone() + new))]),
                1,
                "{new}"
            );
        }
        let table = "void main() { test('adds', () async { expect(a, 1); }); for (final n in [1]) { test('z $n', () { expect(q, n); }); } }\n";
        let old = dart("expect(a, 1); expect(b, 2); expect(c, 3);");
        assert_eq!(count(&[text(DART, &old, table)]), 1);
    }

    #[test]
    fn a_check_that_moves_passes() {
        let old = script("expect(a).toBe(1); expect(b).toBe(2);");
        let split = script("expect(a).toBe(1);") + "test(\"b\", () => { expect(b).toBe(2); });\n";
        assert_eq!(count(&[text(SCRIPT, &old, &split)]), 0);
        // Into a helper, here and in another file, and into another test file.
        let helper = "export function same(a) { expect(a.b).toBe(1); expect(a.c).toBe(2); }\n";
        let calls = script("same(a);");
        assert_eq!(
            count(&[text(SCRIPT, &old, &(helper.to_owned() + &calls))]),
            0
        );
        assert_eq!(
            count(&[text(SCRIPT, &old, &calls), text("test/help.ts", "", helper)]),
            0
        );
        let fewer = script("expect(a).toBe(1);");
        let there = "test(\"b\", () => { expect(b).toBe(2); });\n";
        assert_eq!(
            count(&[text(SCRIPT, &old, &fewer), text("b.test.ts", "", there)]),
            0
        );
        // A new test of something else in another file makes up for nothing.
        let other = "test(\"c\", () => { expect(c).toBe(3); });\n";
        assert_eq!(
            count(&[text(SCRIPT, &old, &fewer), text("b.test.ts", "", other)]),
            1
        );
    }

    #[test]
    fn a_renamed_test_or_file_is_the_same_test() {
        let old = script("expect(a).toBe(1); expect(b).toBe(2);");
        let new = script("expect(a).toBe(1);");
        let titled = new.replace("adds", "adds well");
        assert_eq!(count(&[text(SCRIPT, &old, &titled)]), 1);
        assert_eq!(
            count(&[text(SCRIPT, &old, ""), text("b.test.ts", "", &new)]),
            1
        );
        assert_eq!(
            count(&[text(SCRIPT, &old, ""), text("b.test.ts", "", &old)]),
            0
        );
    }
}
