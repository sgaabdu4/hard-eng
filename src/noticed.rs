//! Whether a test notices a small change: the changed lines are put back as they were in a copy, and the tests that the
//! change brings run there. Where they still pass, only a reader can judge the change.
mod lines;

use crate::code;
use crate::git::{self, Edit};
use crate::planted_run::{self, Bench, Limit};
use crate::sealed;
use crate::small_change::{is_code, is_test};
use crate::tools::{data_dir_from_env, sha256_hex};
use crate::tsc;
use crate::work::{self, CheckError, Tool};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tree_sitter::Node;

/// All runs of one change together end in this time.
const MOST_TIME: Duration = Duration::from_secs(60);
/// Five places make 31 groups.
const MOST_PLACES: usize = 5;
const STYLES: [&str; 3] = ["css", "less", "scss"];
/// TypeScript removes these before the code runs. In Dart they stay.
const TYPES: [&str; 5] = [
    "interface_declaration",
    "type_alias_declaration",
    "type_annotation",
    "type_arguments",
    "type_parameters",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Answer {
    /// These test files fail without the change.
    By(BTreeSet<String>),
    /// Why no test is known to notice it.
    Not(String),
}

pub(crate) struct Small<'a> {
    pub(crate) root: &'a Path,
    pub(crate) start: &'a str,
    pub(crate) head: &'a str,
}

/// A file whose code does something else now.
struct Changed {
    path: String,
    base: String,
    now: String,
    /// Bun runs tests of it, and it is a text.
    is_judged: bool,
}

impl Small<'_> {
    fn changed(&self, edits: &[Edit]) -> Result<Vec<Changed>, CheckError> {
        let kind = |path: &str| path.rsplit_once('.').map(|(_, kind)| kind.to_lowercase());
        let is_style = |path: &str| kind(path).is_some_and(|kind| STYLES.contains(&&*kind));
        let mut changed = Vec::new();
        for Edit { path, .. } in edits {
            if !is_code(path) || is_style(path) {
                continue;
            }
            let name = git::name_of(path).unwrap_or_default();
            let text = |rev: &str| -> Result<Option<String>, CheckError> {
                let bytes = git::file_at(self.root, rev, &name)?;
                Ok(bytes.and_then(|bytes| String::from_utf8(bytes).ok()))
            };
            let texts = text(self.start)?.zip(text(self.head)?);
            let is_judged = texts.is_some() && tsc::is_source(path);
            let (base, now) = texts.unwrap_or_default();
            if base.is_empty() && now.is_empty() || !does_the_same(path, &base, &now) {
                changed.push(Changed {
                    path: path.clone(),
                    base,
                    now,
                    is_judged,
                });
            }
        }
        Ok(changed)
    }

    /// Where the answer for these two trees is kept, and what it is sealed with.
    fn place(&self) -> Result<(PathBuf, String), CheckError> {
        let tree = |rev: &str| git::tree_of(self.root, rev);
        let key = format!("{}..{}", tree(self.start)?, tree(self.head)?);
        let data = data_dir_from_env().map_err(|error| CheckError(error.to_string()))?;
        let common = git::common_dir(self.root)?;
        let folder = sha256_hex(common.as_os_str().as_encoded_bytes());
        let file = format!("{}.json", sha256_hex(key.as_bytes()));
        Ok((data.join("noticed").join(folder).join(file), key))
    }

    /// The answer that the text of the change or an earlier review gives. `None`: no code changed what it does.
    pub(crate) fn kept(&self, edits: &[Edit]) -> Result<Option<Answer>, CheckError> {
        let changed = self.changed(edits)?;
        if changed.is_empty() {
            return Ok(None);
        }
        Ok(Some(match self.told(edits, &changed)? {
            Some(answer) => answer,
            None => Answer::Not("no run has shown that a test notices it".to_owned()),
        }))
    }

    fn told(&self, edits: &[Edit], changed: &[Changed]) -> Result<Option<Answer>, CheckError> {
        if !edits.iter().any(|edit| is_test(&edit.path)) {
            let why = "it brings no test that fails without it";
            return Ok(Some(Answer::Not(why.to_owned())));
        }
        if let Some(other) = changed.iter().find(|one| !one.is_judged) {
            let why = format!("no run can tell whether a test notices {}", other.path);
            return Ok(Some(Answer::Not(why)));
        }
        let (file, key) = self.place()?;
        let kept = sealed::kept(&file, &key);
        Ok(kept.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
    }

    /// Runs the tests, unless the answer is known. A run that cannot be made is no fault of the change: a reader judges it
    /// then.
    pub(crate) fn find(
        &self,
        edits: &[Edit],
        bun: impl FnOnce() -> Result<Tool, String>,
    ) -> Result<Option<Answer>, CheckError> {
        let changed = self.changed(edits)?;
        if changed.is_empty() {
            return Ok(None);
        }
        if let Some(answer) = self.told(edits, &changed)? {
            return Ok(Some(answer));
        }
        let run = bun().map_err(CheckError);
        let answer = match run.and_then(|bun| self.run(edits, &changed, &bun)) {
            Ok(answer) => answer,
            Err(error) => {
                let why = error.0.trim_end_matches('.');
                return Ok(Some(Answer::Not(format!("its tests did not run: {why}"))));
            }
        };
        if let Ok(bytes) = serde_json::to_vec(&answer) {
            let (file, key) = self.place()?;
            sealed::keep(&file, &key, &bytes);
        }
        Ok(Some(answer))
    }

    fn run(&self, edits: &[Edit], changed: &[Changed], bun: &Tool) -> Result<Answer, CheckError> {
        let paths = edits.iter().map(|edit| edit.path.clone());
        let brought = paths.filter(|path| is_test(path)).collect();
        let loaded = work::load(self.root, self.start)?;
        let units = changed.iter().map(|one| one.path.as_str()).collect();
        planted_run::with_copy(&loaded, bun, &units, |bench| {
            judged(bench, changed, &brought)
        })
    }
}

/// Only the tests that the change brings can notice it: each other one passed on the old code. A tested line must not
/// carry another one through, so each place is put back alone too. A place that belongs to another one, such as an import
/// and its use, fails alone whatever the tests say, so each group of places is put back as well.
fn judged(
    bench: &Bench<'_>,
    changed: &[Changed],
    brought: &BTreeSet<String>,
) -> Result<Answer, CheckError> {
    let tests: BTreeSet<String> = bench.tests().intersection(brought).cloned().collect();
    if tests.is_empty() {
        return Ok(Answer::Not(
            "the change brings no test that Bun runs".to_owned(),
        ));
    }
    let end = Instant::now() + MOST_TIME;
    let mut places = Vec::new();
    for one in changed {
        match self::places(one) {
            Ok(found) => places.extend(found),
            Err(line) => {
                let path = &one.path;
                return Ok(Answer::Not(format!("a check may be gone at {path}:{line}")));
            }
        }
    }
    if places.len() > MOST_PLACES {
        let count = places.len();
        return Ok(Answer::Not(format!(
            "it changes {count} places, and at most {MOST_PLACES} are judged by tests"
        )));
    }
    let mut noticing = BTreeSet::new();
    for chosen in groups(&places) {
        let files = without(&chosen);
        if files.is_empty() {
            continue;
        }
        let tested = bench.over(&files, || bench.run(&tests, Limit::until(end), true))?;
        if tested.stopped {
            let most = MOST_TIME.as_secs();
            return Ok(Answer::Not(format!("its tests take more than {most} s")));
        }
        let failed = tested.failed().filter_map(|case| case.file.clone());
        let mut found: BTreeSet<String> = failed.collect();
        if found.is_empty() && tested.is_failed() {
            found.clone_from(&tests);
        }
        if found.is_empty() {
            let named: Vec<String> = chosen.iter().map(|place| place.name()).collect();
            return Ok(Answer::Not(format!(
                "each test still passes without the change at {}",
                named.join(" and ")
            )));
        }
        noticing.extend(found);
    }
    // A test that fails now and then proves nothing.
    let tested = bench.run(&noticing, Limit::until(end), false)?;
    Ok(if tested.stopped || tested.is_failed() {
        Answer::Not("the tests that fail without it do not pass with it".to_owned())
    } else {
        Answer::By(noticing)
    })
}

/// Some lines of a file that changed together. Lines count from 0.
struct Place<'a> {
    of: &'a Changed,
    base: Range<usize>,
    now: Range<usize>,
}

impl Place<'_> {
    fn name(&self) -> String {
        format!("{}:{}", self.of.path, self.now.start + 1)
    }
}

fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// `Err`: the line of a block where an old line is gone beside other changes, or a condition is another one. Put back, it would stand in the way of a new
/// line, or come back only together with one that a test sees, so no run shows that it alone is missed.
fn places(of: &Changed) -> Result<Vec<Place<'_>>, usize> {
    let mut places = Vec::new();
    let (base, now) = (lines(&of.base), lines(&of.now));
    for op in similar::capture_diff_slices(similar::Algorithm::Myers, &base, &now) {
        let block = Place {
            of,
            base: op.old_range(),
            now: op.new_range(),
        };
        if op.tag() == similar::DiffTag::Equal || without(&[&block]).is_empty() {
            continue;
        }
        let old = base.get(block.base.clone()).unwrap_or_default();
        let new = now.get(block.now.clone()).unwrap_or_default();
        let pairs = lines::pairs(old, new);
        let is_gone = |at: &usize| {
            let is_blank = old.get(*at).is_none_or(|line| line.trim().is_empty());
            !is_blank && !pairs.iter().any(|(one, _)| one == at)
        };
        let gone = (0..old.len()).filter(is_gone).count();
        if gone > 1 || gone == 1 && !new.is_empty() {
            return Err(block.now.start + 1);
        }
        if new.is_empty() {
            places.push(block);
            continue;
        }
        // The new lines between two pairs are one place.
        let mut at = 0;
        let end = (old.len(), new.len());
        for (one, other) in pairs.into_iter().chain([end]) {
            let (from, to) = (block.now.start + at, block.now.start + other);
            if from < to {
                if lines::is_part_of_a_condition(now.get(from..to).unwrap_or_default()) {
                    return Err(from + 1);
                }
                places.push(Place {
                    of,
                    base: block.base.start..block.base.start,
                    now: from..to,
                });
            }
            if other < new.len() {
                let base = block.base.start + one;
                places.push(Place {
                    of,
                    base: base..base + 1,
                    now: to..to + 1,
                });
            }
            at = other + 1;
        }
    }
    places.retain(|place| !without(&[place]).is_empty());
    Ok(places)
}

/// Each group of the places: all of them first, then the smallest groups.
fn groups<'p, 'a>(places: &'p [Place<'a>]) -> Vec<Vec<&'p Place<'a>>> {
    let numbers = 1_usize..1 << places.len();
    let mut groups: Vec<Vec<_>> = numbers
        .map(|number| {
            let all = places.iter().enumerate();
            let chosen = all.filter(|(at, _)| number >> at & 1 == 1);
            chosen.map(|(_, place)| place).collect()
        })
        .collect();
    groups.sort_by_key(|group| (group.len() != places.len(), group.len()));
    groups
}

/// The files with these places as they were. A file that then does the same as it does now is left out.
fn without(chosen: &[&Place<'_>]) -> BTreeMap<String, Vec<u8>> {
    let mut by_file: BTreeMap<&str, Vec<&Place<'_>>> = BTreeMap::new();
    for place in chosen {
        by_file.entry(&place.of.path).or_default().push(place);
    }
    let texts = by_file.into_iter().filter_map(|(path, chosen)| {
        let of = chosen.first()?.of;
        let (base, now) = (lines(&of.base), lines(&of.now));
        let (mut text, mut at) = (String::new(), 0);
        for place in chosen {
            text.extend(now.get(at..place.now.start)?.iter().copied());
            text.extend(base.get(place.base.clone())?.iter().copied());
            at = place.now.end;
        }
        text.extend(now.get(at..)?.iter().copied());
        (!does_the_same(path, &text, &of.now)).then(|| (path.to_owned(), text.into_bytes()))
    });
    texts.collect()
}

/// Whether two texts of a file differ in blanks, comments and types only.
fn does_the_same(path: &str, one: &str, other: &str) -> bool {
    let words = |text: &str| -> Option<Vec<String>> {
        let tree = code::tree(path, text)?;
        let mut words = Vec::new();
        add_words(tree.root_node(), text, tsc::is_source(path), &mut words);
        Some(words)
    };
    one == other
        || words(one)
            .zip(words(other))
            .is_some_and(|(one, other)| one == other)
}

fn add_words(node: Node<'_>, text: &str, drops_types: bool, words: &mut Vec<String>) {
    // A comment that a tool obeys changes nothing at run time either.
    if node.kind() == "comment" || drops_types && TYPES.contains(&node.kind()) {
        return;
    }
    let mut children = code::all_children(node);
    let is_import = drops_types && matches!(node.kind(), "import_statement" | "import_specifier");
    if is_import && children.iter().any(|child| child.kind() == "type") {
        return;
    }
    if drops_types && matches!(node.kind(), "as_expression" | "satisfies_expression") {
        children.truncate(1);
    }
    // The blanks of a text or of the text between two tags are part of what it says.
    let is_whole = matches!(
        node.kind(),
        "string" | "template_string" | "jsx_text" | "regex"
    );
    if children.is_empty() || is_whole {
        words.push(text.get(node.byte_range()).unwrap_or_default().to_owned());
    } else {
        children
            .into_iter()
            .for_each(|child| add_words(child, text, drops_types, words));
        // In Python only the tree tells where a block ends.
        words.push(format!("end of {}", node.kind()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_blanks_comments_and_types_leave_the_code_the_same() {
        let same = |path: &str, one: &str, other: &str| does_the_same(path, one, other);
        let base = "export const a = (b: number) => b + 1;\n";
        assert!(same(
            "a.ts",
            base,
            "// why\nexport const a = (b: string) =>\n  b + 1;\n"
        ));
        assert!(!same(
            "a.ts",
            base,
            "export const a = (b: number) => b + 2;\n"
        ));
        assert!(!same("a.ts", "f(\"a b\");\n", "f(\"a  b\");\n"));
        assert!(!same("a.ts", "f(`a ${b}`);\n", "f(`a  ${b}`);\n"));
        assert!(same(
            "a.ts",
            "f(a as B);\n",
            "import type { B } from \"b\";\nf(a as unknown);\n"
        ));
        assert!(!same("a.tsx", "f(<p>a</p>);\n", "f(<p>b</p>);\n"));
        assert!(same("a.py", "x = 1\n", "x = 1  # one\n"));
        assert!(!same(
            "a.py",
            "if a:\n    b()\nc()\n",
            "if a:\n    b()\n    c()\n"
        ));
        // A text that no grammar reads is never the same.
        assert!(!same("a.go", "a", "b"));
    }

    #[test]
    fn types_stand_for_themselves_in_dart() {
        for (one, other) in [
            (
                "bool a(Object x) => x is List<int>;\n",
                "bool a(Object x) => x is List<String>;\n",
            ),
            (
                "void a(dynamic b) => b.read<Guard>();\n",
                "void a(dynamic b) => b.read<Open>();\n",
            ),
        ] {
            assert!(!does_the_same("a.dart", one, other), "{other}");
        }
        assert!(does_the_same(
            "a.dart",
            "int a() => 1;\n",
            "// one\nint a() => 1;\n"
        ));
    }

    #[test]
    fn an_old_line_needs_a_new_form_of_itself() {
        type Lines = Vec<(Range<usize>, Range<usize>)>;
        let found = |base: &str, now: &str| -> Result<Lines, usize> {
            let of = Changed {
                path: "a.txt".into(),
                base: base.into(),
                now: now.into(),
                is_judged: true,
            };
            let places = places(&of)?.into_iter();
            Ok(places.map(|place| (place.base, place.now)).collect())
        };
        let guard = "if (!isMember) throw new Error(1);\n";
        let result = "return count * 2;\n";
        let new = "const each = count > 9 ? 1 : 2;\nreturn count * each;\n";
        assert_eq!(found(&format!("{guard}{result}"), new), Err(1));
        assert_eq!(found(guard, new), Err(1));
        assert_eq!(
            found(&format!("{guard}{result}"), "return count * 3;\n"),
            Err(1)
        );
        assert_eq!(found(&format!("{guard}{result}"), ""), Err(1));
        assert_eq!(found(guard, ""), Ok(vec![(0..1, 0..0)]));
        assert_eq!(found(result, new), Ok(vec![(0..0, 0..1), (0..1, 1..2)]));
        for (old, new) in [
            ("check();", new),
            (
                "if (!isMember) throw new Error(1);",
                "if (count > 99) throw new Error(2);",
            ),
            ("if (!isMember) {", "if (!isMember && count > 99) {"),
            ("const mine = isMember && a;", "const mine = isMember || a;"),
            ("return isMember ? a : b;", "return isOwner ? a : b;"),
            (
                "await requireMember(user, id);",
                "await countUse(user, id);",
            ),
            (".eq('owner', user.id)", ".eq('status', user.id)"),
            ("", "  && count > 99"),
            ("", "  isGuest ||"),
        ] {
            assert_eq!(found(old, new), Err(1), "{old} {new}");
        }
        for (old, new) in [
            (
                "if (!isMember) throw new Error('no member');",
                "if ( !isMember ) throw new Error('not a member');",
            ),
            (
                "return isMember ? 'Save' : b;",
                "return isMember ? 'Saved' : b;",
            ),
            ("await count(user, 1);", "const all = await count(user, 2);"),
            ("add('a', 1);", "add('a', 2);"),
        ] {
            let same = Ok(vec![(0..1, 0..1)]);
            assert_eq!(found(old, new), same, "{old} {new}");
        }
        let longer = "return count * (count > 9 ? 1 : 2);\n";
        assert_eq!(found(result, longer), Ok(vec![(0..1, 0..1)]));
        assert_eq!(
            found(
                &format!("{guard}{result}"),
                "if (!isMember) throw new Error(2);\nreturn count * 3;\n"
            ),
            Ok(vec![(0..1, 0..1), (1..2, 1..2)])
        );
    }

    #[test]
    fn each_group_of_places_is_put_back() {
        let of = Changed {
            path: "a.txt".into(),
            base: "x y a\nx y b\nx y c\nx y d\n".into(),
            now: "x y A\nx y B\nx y c\nx y D\nx y e\n".into(),
            is_judged: true,
        };
        let places = places(&of).unwrap_or_default();
        let texts = groups(&places).into_iter().map(|group| {
            let text = without(&group).remove("a.txt").unwrap_or_default();
            String::from_utf8(text)
                .unwrap_or_default()
                .replace("x y ", "")
                .replace('\n', "")
        });
        let texts: Vec<String> = texts.collect();
        assert_eq!(
            texts,
            [
                "abcd", "aBcDe", "AbcDe", "ABcde", "ABcD", "abcDe", "aBcde", "Abcde", "aBcD",
                "AbcD", "ABcd", "abcde", "abcD", "aBcd", "Abcd"
            ]
        );
    }
}
