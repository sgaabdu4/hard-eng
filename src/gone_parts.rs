//! Whether the Dart part that a removed test was about went with its code.

use crate::code::{self, field};
use crate::dart_added::is_declared;
use crate::dart_names::OWNERS;
use crate::dart_uses::{Made, Use, Uses};
use crate::design_parts;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use tree_sitter::{Node, Tree};

/// The Dart texts of a project around a change.
#[derive(Default)]
pub(crate) struct Parts {
    /// The changed files of the product, before the change.
    pub(crate) was: Vec<String>,
    /// The same files now.
    pub(crate) now: Vec<String>,
    /// The other files of the product.
    pub(crate) still: Vec<String>,
    /// The tests now.
    pub(crate) tests: Vec<String>,
}

struct Names {
    /// What the product declares at the top of a file.
    declared: BTreeSet<String>,
    /// The files of the product that do not parse.
    unread: Vec<String>,
    /// What the tests that are left use.
    used: BTreeSet<String>,
}

pub(crate) struct Gone {
    parts: Parts,
    dropped: RefCell<BTreeMap<String, bool>>,
    names: OnceCell<Names>,
    /// The lines of `now` and of `still`.
    lines: OnceCell<[BTreeSet<String>; 2]>,
}

impl Gone {
    pub(crate) fn new(parts: Parts) -> Self {
        Self {
            parts,
            dropped: RefCell::default(),
            names: OnceCell::new(),
            lines: OnceCell::new(),
        }
    }

    /// Whether a removed test, with what stands `around` it in its file, was about a type that went with its code, and
    /// each part that stays has a test left.
    pub(crate) fn is_test_of_it(&self, test: &Uses, around: &Made) -> bool {
        self.reaches(&test.body, (test, around), false)
            && !test.names(around).iter().any(|name| self.is_untested(name))
    }

    /// Whether the value that a check asks about comes from a part that stays.
    pub(crate) fn asks_what_stays(&self, value: &[Use], test: &Uses, around: &Made) -> bool {
        self.reaches(value, (test, around), true)
    }

    /// Goes from the uses to what their variables are made of, until a part of the product that stays or that went.
    fn reaches(&self, uses: &[Use], (test, around): (&Uses, &Made), is_kept: bool) -> bool {
        let mut open: Vec<&Use> = uses.iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(one) = open.pop() {
            let made = test.made_of(&one.name, around);
            if made.is_none() && !one.name.is_empty() && !one.is_named_only() {
                if self.is_declared(&one.name) {
                    if is_kept {
                        return true;
                    }
                    continue;
                }
                if self.is_dropped_type(&one.name) {
                    if !is_kept {
                        return true;
                    }
                    continue;
                }
            }
            let is_extended = |member: &String| self.is_declared(&format!(".{member}"));
            if is_kept && one.members.iter().any(is_extended) {
                return true;
            }
            // `find.text(l10n.save)` says what to look for on the screen, not what is asked.
            if !is_kept || one.name != "find" {
                open.extend(&one.given);
            }
            if seen.insert(one.name.as_str()) {
                open.extend(made.into_iter().flatten());
            }
        }
        false
    }

    fn is_dropped_type(&self, name: &str) -> bool {
        let known = self.dropped.borrow().get(name).copied();
        known.unwrap_or_else(|| {
            let answer = self.is_dropped(name);
            self.dropped.borrow_mut().insert(name.to_owned(), answer);
            answer
        })
    }

    fn product(&self) -> impl Iterator<Item = &String> {
        self.parts.now.iter().chain(&self.parts.still)
    }

    /// Lines that stood only in the type and stand somewhere now are the same code by another name or in another shape.
    fn is_dropped(&self, name: &str) -> bool {
        if self.product().any(|text| holds(text, name)) {
            return false;
        }
        let (mut own, mut beside) = (BTreeSet::new(), BTreeSet::new());
        let mut is_found = false;
        for text in &self.parts.was {
            let ranges = if holds(text, name) {
                let Some(tree) = parsed(text) else {
                    return false;
                };
                bodies(&tree, text, name)
            } else {
                Vec::new()
            };
            is_found |= !ranges.is_empty();
            let mut at = 0;
            for range in ranges {
                beside.extend(lines(text.get(at..range.start).unwrap_or_default()));
                own.extend(lines(text.get(range.clone()).unwrap_or_default()));
                at = range.end;
            }
            beside.extend(lines(text.get(at..).unwrap_or_default()));
        }
        let [now, still] = self.lines.get_or_init(|| {
            [&self.parts.now, &self.parts.still].map(|texts| {
                let all = texts.iter().flat_map(|text| lines(text));
                all.map(str::to_owned).collect()
            })
        });
        own.retain(|line| !holds(line, name) && !beside.contains(line) && !still.contains(*line));
        let kept = own.iter().filter(|line| now.contains(**line)).count();
        let is_out = if own.is_empty() {
            !self.has_new_type()
        } else {
            kept * 2 < own.len()
        };
        is_found && is_out
    }

    fn has_new_type(&self) -> bool {
        self.parts.now.iter().any(|text| {
            parsed(text).is_none_or(|tree| {
                let mut all = design_parts::nodes(tree.root_node()).into_iter();
                all.any(|node| {
                    let name = field(node, "name").and_then(|one| text.get(one.byte_range()));
                    OWNERS.contains(&node.kind())
                        && !self
                            .parts
                            .was
                            .iter()
                            .any(|was| name.is_some_and(|name| holds(was, name)))
                })
            })
        })
    }

    fn names(&self) -> &Names {
        self.names.get_or_init(|| {
            let mut names = Names {
                declared: BTreeSet::new(),
                unread: Vec::new(),
                used: BTreeSet::new(),
            };
            for text in self.product() {
                match parsed(text) {
                    Some(tree) => names.declared.extend(declared(&tree, text)),
                    None => names.unread.push(text.clone()),
                }
            }
            for text in &self.parts.tests {
                if let Some(tree) = parsed(text) {
                    let all = Uses::of(tree.root_node(), text, &|_| false);
                    names.used.extend(all.all_names());
                }
            }
            names
        })
    }

    fn is_declared(&self, name: &str) -> bool {
        let names = self.names();
        names.declared.contains(name)
            || !name.starts_with('.') && names.unread.iter().any(|text| holds(text, name))
    }

    fn is_untested(&self, name: &str) -> bool {
        !self.names().used.contains(name) && self.is_declared(name)
    }
}

fn parsed(text: &str) -> Option<Tree> {
    code::whole(text, &tree_sitter_dart::LANGUAGE.into())
}

/// Whether the text has the word, not as a part of a longer one.
pub(crate) fn holds(text: &str, word: &str) -> bool {
    let is_part =
        |sign: Option<char>| sign.is_some_and(|sign| sign.is_alphanumeric() || sign == '_');
    text.match_indices(word).any(|(at, _)| {
        let (before, after) = (text.get(..at), text.get(at + word.len()..));
        !is_part(before.and_then(|text| text.chars().next_back()))
            && !is_part(after.and_then(|text| text.chars().next()))
    })
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| line.contains(char::is_alphanumeric))
}

/// Where a Dart text holds the type of this name, and the state of its widget.
fn bodies(tree: &Tree, text: &str, name: &str) -> Vec<Range<usize>> {
    let state = format!("State<{name}>");
    let is_it = |node: &Node<'_>| {
        let mut cursor = node.walk();
        let is_state = |one: Node<'_>| {
            one.kind() == "superclass"
                && text
                    .get(one.byte_range())
                    .is_some_and(|said| said.contains(&state))
        };
        OWNERS.contains(&node.kind())
            && (is_named(*node, text, name) || node.children(&mut cursor).any(is_state))
    };
    let all = design_parts::nodes(tree.root_node()).into_iter();
    all.filter(is_it).map(|node| node.byte_range()).collect()
}

fn is_named(node: Node<'_>, text: &str, name: &str) -> bool {
    field(node, "name").and_then(|one| text.get(one.byte_range())) == Some(name)
}

/// The names that a Dart text declares outside of a type and a function, and each member of an extension, as `.cents`.
fn declared(tree: &Tree, text: &str) -> BTreeSet<String> {
    let mut open = vec![(tree.root_node(), false)];
    let mut found = BTreeSet::new();
    while let Some((node, is_extension)) = open.pop() {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            let kind = child.kind();
            let said = text.get(child.byte_range()).unwrap_or_default();
            if is_declared(child, Some(&node)) {
                let is_member = is_extension && node.kind() != "extension_declaration";
                found.insert(if is_member {
                    format!(".{said}")
                } else {
                    said.to_owned()
                });
            }
            let is_inside = kind.ends_with("body") && !(is_extension && kind == "extension_body")
                || matches!(kind, "block" | "formal_parameter_list" | "type_parameters");
            if !is_inside {
                open.push((child, is_extension || kind == "extension_declaration"));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{Gone, Made, Parts, Uses, parsed};

    const CARD: &str = "class Card extends Tile {\n  final int size = 4;\n  int get edge => size * 4;\n  bool get isWide => size > 3;\n}\n";
    const PAGE: &str = "class Page extends StatefulWidget {\n  final int first = 1;\n  State<Page> createState() => _PageState();\n}\nclass _PageState extends State<Page> {\n  int count = 7;\n  void add() => count += 2;\n}\n";
    const PLAIN: &str =
        "class Cart {\n  int count = 0;\n}\nint price(int a) => a;\nfinal cartProvider = 1;\n";

    fn all(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|&text| text.to_owned()).collect()
    }

    fn is_out(was: &str, now: &str, tests: &str, used: &[&str]) -> bool {
        let gone = Gone::new(Parts {
            was: all(&[was]),
            now: all(&[now]),
            still: all(&[PLAIN, "class Old {\n  @override\n  int draw() {\n  }\n}\n"]),
            tests: all(&[tests]),
        });
        let calls: Vec<String> = used.iter().map(|name| format!("{name}();")).collect();
        let text = format!("void main() {{ {} }}", calls.concat());
        let tree = parsed(&text);
        let test = tree.map(|tree| Uses::of(tree.root_node(), &text, &|_| false));
        gone.is_test_of_it(&test.unwrap_or_default(), &Made::new())
    }

    #[test]
    fn a_type_is_out_only_when_its_code_is_nowhere() {
        for kind in ["class", "sealed class", "mixin", "enum", "extension type"] {
            let head = if kind == "extension type" {
                "Card(int a)"
            } else {
                "Card"
            };
            let one = if kind == "enum" { "a;" } else { "" };
            let was = format!("{kind} {head} {{\n  {one}\n  static int size = 4;\n}}\n");
            assert!(is_out(&was, "", "", &["Card"]), "{kind}");
        }
        let small = "class Card {\n  @override\n  int draw() {\n    return 5;\n  }\n}\n";
        let other = "class Clock {\n  @override\n  int draw() {\n    return 9;\n  }\n}\n";
        assert!(is_out(small, other, "", &["Card"]), "lines of each widget");
        let beside = "class B {\n  final int size = 4;\n  int get edge => size * 4;\n}\n";
        assert!(
            is_out(&format!("{CARD}{beside}"), beside, "", &["Card"]),
            "lines of a neighbour"
        );
        let line = "class Card {\n  int count = 0;\n}\n";
        assert!(is_out(line, "", "", &["Card"]), "no line of its own");
        assert!(!is_out(line, &line.replace("Card", "Row"), "", &["Card"]));
        assert!(is_out(PAGE, "", "", &["Page"]));
        let bare = PAGE.replace("  final int first = 1;\n", "");
        assert!(is_out(&bare, "", "", &["Page"]), "a page with a state only");

        let row = CARD.replace("Card", "Row");
        for (was, now) in [
            (CARD, row.clone()),
            (CARD, row.replace("size > 3", "size > 2")),
            (CARD, format!("{row}class {{")),
            (CARD, "// Card\n".to_owned()),
            (CARD, format!("// Card\n{CARD}")),
            (
                CARD,
                "class A {\n  final int size = 4;\n}\nclass B {\n  int get edge => size * 4;\n}\n"
                    .to_owned(),
            ),
            (PAGE, PAGE.replace("Page", "View").replace("first", "start")),
            ("class Card {}\n", "class Row {}\n".to_owned()),
            ("class Card { final int hour = 1;", String::new()),
            ("int size = 1;\n", String::new()),
        ] {
            assert!(!is_out(was, &now, "", &["Card", "Page"]), "{was}{now}");
        }
    }

    #[test]
    fn a_part_that_stays_keeps_a_test() {
        let used = |other| ["Card", other];
        for (tests, call) in [
            ("void main() { test('a', () { Cart(); }); }", "Cart"),
            ("void main() { test('a', () { price(1); }); }", "price"),
            (
                "void main() { test('a', () { read(cartProvider.first); }); }",
                "cartProvider",
            ),
            ("", "MaterialApp"),
        ] {
            assert!(is_out(CARD, "", tests, &used(call)), "{call}");
        }
        assert!(
            !is_out(CARD, "class Row { int a() =>", "", &used("Row")),
            "a file that does not parse"
        );
        for tests in [
            "",
            "// Cart() price(1)\nvoid main() { group('Cart', () {}); find.byType(Cart); a.price(1); }",
            "void main() { Cart(); price(1);",
        ] {
            assert!(!is_out(CARD, "", tests, &used("Cart")), "{tests}");
            assert!(!is_out(CARD, "", tests, &used("price")), "{tests}");
            assert!(!is_out(CARD, "", tests, &used("cartProvider")), "{tests}");
        }
    }
}
