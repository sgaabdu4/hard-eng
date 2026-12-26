use super::{call_of, each, is_wrapper, named_by};
use crate::code::{
    Code, DECLARATORS, DEPTH, ancestors, arguments, below, children, field, is_function, taker,
};
use tree_sitter::Node;

/// Calls that give the same moment in another form.
const FORMS: [&str; 9] = [
    "getTime",
    "valueOf",
    "toISOString",
    "toJSON",
    "toUtc",
    "toLocal",
    "toIso8601String",
    "add",
    "subtract",
];
/// Fields that say when a record was written.
const STAMPS: [&str; 4] = ["createdAt", "updatedAt", "$createdAt", "$updatedAt"];
/// Parts of the names of calls that compare.
const COMPARES: [&str; 6] = ["assert", "verify", "equal", "same", "match", "like"];
const DART_NUMBERS: [&str; 2] = ["millisecondsSinceEpoch", "microsecondsSinceEpoch"];

/// Each reading of the clock on the line only measures a time span, or only fills a field that nothing reads.
pub(super) fn is_spare(code: Code<'_>, row: usize) -> bool {
    let readings: Vec<_> = code
        .on_row(row)
        .iter()
        .copied()
        .filter(|node| is_clock(code, *node))
        .collect();
    each(&readings, |reading| {
        let value = if code.property(reading).is_some() {
            call_of(reading)
        } else {
            Some(reading)
        };
        value.is_some_and(|value| {
            is_harmless(code, value, DEPTH) || is_stamp(code, derived(code, value))
        })
    })
}

fn is_clock(code: Code<'_>, node: Node<'_>) -> bool {
    match node.kind() {
        "member_expression" => {
            let object = field(node, "object").map_or("", |object| code.said(object));
            let object = object.rsplit(['.', '?']).next().unwrap_or(object);
            matches!(
                (object, code.property(node)),
                ("Date" | "DateTime", Some("now"))
                    | ("DateTime", Some("timestamp"))
                    | ("Temporal", Some("Now"))
            )
        }
        "call_expression" => {
            field(node, "function").is_some_and(|called| code.said(called) == "Date")
        }
        "new_expression" => {
            let made = field(node, "constructor").map_or("", |made| code.said(made));
            made == "Date" && arguments(node).is_empty()
        }
        _ => false,
    }
}

/// The largest expression around `node` that is still the same moment.
fn same_moment<'t>(code: Code<'t>, node: Node<'t>) -> Node<'t> {
    let mut value = node;
    while let Some(parent) = value.parent() {
        let word = code
            .property(parent)
            .filter(|_| field(parent, "object") == Some(value));
        value = match word {
            Some(word) if DART_NUMBERS.contains(&word) => parent,
            Some("getTime" | "valueOf" | "toUtc" | "toLocal") => match call_of(parent) {
                Some(call) => call,
                None => break,
            },
            Some(_) => break,
            None if is_wrapper(parent) || is_plus(code, parent) => parent,
            None => break,
        };
    }
    value
}

fn is_plus(code: Code<'_>, node: Node<'_>) -> bool {
    node.kind() == "unary_expression"
        && field(node, "operator").is_some_and(|sign| code.said(sign) == "+")
}

/// Whether the expression is one reading of the clock, by itself or by the name of its one value.
fn is_reading<'t>(code: Code<'t>, node: Node<'t>, depth: usize) -> bool {
    if depth == 0 {
        return false;
    }
    if is_clock(code, node) && code.property(node).is_none() {
        return true;
    }
    if node.kind() == "identifier" {
        return code
            .value(node)
            .is_some_and(|value| is_reading(code, value, depth - 1));
    }
    if is_wrapper(node) || is_plus(code, node) {
        let inner = field(node, "argument").or_else(|| node.named_child(0));
        return inner.is_some_and(|inner| is_reading(code, inner, depth - 1));
    }
    let member = if node.kind() == "call_expression" {
        field(node, "function")
    } else {
        Some(node)
    };
    let Some(member) = member.filter(|member| code.property(*member).is_some()) else {
        return false;
    };
    let is_form = code.property(member).is_some_and(|word| {
        DART_NUMBERS.contains(&word) || matches!(word, "getTime" | "valueOf" | "toUtc" | "toLocal")
    });
    is_clock(code, member)
        || is_form
            && field(member, "object").is_some_and(|inner| is_reading(code, inner, depth - 1))
}

/// The difference of two readings, as `end - start` or `end.difference(start)`.
fn is_span<'t>(code: Code<'t>, value: Node<'t>) -> bool {
    let Some(parent) = value.parent() else {
        return false;
    };
    let is_other = |node: Node<'t>| node != value && is_reading(code, node, DEPTH);
    let is_difference = |member: Node<'t>| code.property(member) == Some("difference");
    if matches!(parent.kind(), "binary_expression" | "additive_expression") {
        let sign = field(parent, "operator").map_or("", |sign| code.said(sign));
        let sides = children(parent);
        return sign == "-" && sides.into_iter().any(is_other);
    }
    if is_difference(parent) && field(parent, "object") == Some(value) {
        return call_of(parent)
            .is_some_and(|call| arguments(call).first().copied().is_some_and(is_other));
    }
    let member = taker(value).and_then(|call| field(call, "function"));
    member
        .filter(|member| is_difference(*member))
        .and_then(|member| field(member, "object"))
        .is_some_and(is_other)
}

/// The largest expression around `node` that is made of the clock and fixed amounts only.
fn derived<'t>(code: Code<'t>, node: Node<'t>) -> Node<'t> {
    let mut value = node;
    loop {
        value = same_moment(code, value);
        let Some(parent) = value.parent() else {
            return value;
        };
        let next = match parent.kind() {
            "binary_expression" => {
                let sign = field(parent, "operator").map_or("", |sign| code.said(sign));
                matches!(sign, "+" | "-").then_some(parent)
            }
            "arguments" => taker(value).filter(|call| {
                let made = field(*call, "constructor").or_else(|| field(*call, "function"));
                made.is_some_and(|made| matches!(code.said(made), "Date" | "String" | "Number"))
            }),
            _ => code
                .property(parent)
                .filter(|word| FORMS.contains(word) && field(parent, "object") == Some(value))
                .and_then(|_| call_of(parent)),
        };
        match next {
            Some(outer) => value = outer,
            None => return value,
        }
    }
}

fn is_harmless<'t>(code: Code<'t>, node: Node<'t>, depth: usize) -> bool {
    if depth == 0 {
        return false;
    }
    if is_span(code, same_moment(code, node)) {
        return true;
    }
    let value = derived(code, node);
    if let Some(named) = named_by(value) {
        return code.once("harmless name", named, || {
            field(named, "name").is_some_and(|name| {
                each(&code.uses(named, name), |one| {
                    is_harmless(code, one, depth - 1)
                })
            })
        });
    }
    fills_unread_field(code, value)
}

/// The present moment as the stamp of a made-up record, when the file names that field only to fill it.
fn is_stamp<'t>(code: Code<'t>, value: Node<'t>) -> bool {
    let is_moved = |node: &Node<'t>| {
        node.kind() == "binary_expression"
            || matches!(code.property(*node), Some("add" | "subtract"))
    };
    let Some(field) = value
        .parent()
        .filter(|_| !below(value).iter().any(is_moved))
    else {
        return false;
    };
    let Some(name) = key(code, field).filter(|name| STAMPS.contains(name)) else {
        return false;
    };
    let all = code.named(name, code.root);
    let is_only_filled = |first: &Node<'t>| {
        code.once("field that is only filled", *first, || {
            let fills = |node: &&Node<'t>| {
                ancestors(**node)
                    .take(2)
                    .any(|outer| key(code, outer) == Some(name))
            };
            all.iter().filter(fills).count() == code.text.matches(name).count()
        })
    };
    all.first().is_some_and(is_only_filled) && !is_compared(code, value, DEPTH)
}

/// Whether a test compares the value, in place or by the name of the record that holds it.
fn is_compared<'t>(code: Code<'t>, node: Node<'t>, depth: usize) -> bool {
    if depth == 0 {
        return true;
    }
    let mut inner = node;
    let mut is_input = false;
    for outer in ancestors(node) {
        if field(outer, "arguments") == Some(inner) {
            let called = field(outer, "function").map_or("", |called| code.said(called));
            // `expect(got).toHaveBeenCalledWith(record)` and each other matcher.
            let is_matcher = called.starts_with("expect") && called != "expect";
            let word = called.rsplit(['.', '?']).next().unwrap_or(called);
            let word = word.to_lowercase();
            // `expect(show(record))` judges the answer of `show`, and `toEqual(show(record))` the record too.
            if is_matcher
                || word == "is"
                || COMPARES.iter().any(|part| word.contains(part))
                || !is_input && word == "expect"
            {
                return true;
            }
            // An object made of the record is the record too.
            is_input |= outer.kind() != "new_expression" && !makes_object(code, outer);
        }
        if outer.kind().contains("assignment") && field(outer, "left") != Some(inner) {
            return true;
        }
        inner = outer;
        if is_function(outer) {
            return false;
        }
        if DECLARATORS.contains(&outer.kind()) {
            return field(outer, "name").is_none_or(|name| {
                name.kind() != "identifier"
                    || code
                        .uses(outer, name)
                        .into_iter()
                        .any(|one| is_compared(code, one, depth - 1))
            });
        }
    }
    false
}

/// One step from a value to the field that holds it: the name of the field and the names beside it.
struct Step<'t> {
    is_list: bool,
    field: Option<&'t str>,
    others: Vec<&'t str>,
}

fn key<'t>(code: Code<'t>, part: Node<'t>) -> Option<&'t str> {
    match part.kind() {
        "shorthand_property_identifier" => Some(code.said(part)),
        "pair" => field(part, "key").and_then(|key| match key.kind() {
            "property_identifier" => Some(code.said(key)),
            "string" => key.named_child(0).map(|inner| code.said(inner)),
            _ => None,
        }),
        "named_argument" => {
            let label = part
                .named_child(0)
                .filter(|label| label.kind() == "label")?;
            label.named_child(0).map(|name| code.said(name))
        }
        _ => None,
    }
}

/// The value is one field of an object that has a name, and each use of that name reads another field that the test wrote itself.
fn fills_unread_field<'t>(code: Code<'t>, value: Node<'t>) -> bool {
    let Some((whole, steps)) = holder(code, value) else {
        return false;
    };
    let name = named_by(whole).and_then(|named| Some((named, field(named, "name")?)));
    name.is_some_and(|(named, name)| {
        each(&code.uses(named, name), |one| {
            reads_other_field(code, one, &steps)
        })
    })
}

fn holder<'t>(code: Code<'t>, value: Node<'t>) -> Option<(Node<'t>, Vec<Step<'t>>)> {
    let mut steps = Vec::new();
    let mut inner = value;
    loop {
        let parent = inner.parent()?;
        if is_wrapper(parent) {
            inner = parent;
            continue;
        }
        let (part, list) = match parent.kind() {
            "pair" | "named_argument" => (parent, parent.parent()?),
            "object" | "array" | "arguments" => (inner, parent),
            _ if steps.is_empty() => return None,
            _ => break,
        };
        let own = key(code, part);
        let whole = match list.kind() {
            "object" => {
                own?;
                list
            }
            "array" => list,
            "arguments" if steps.is_empty() => {
                list.parent().filter(|call| makes_object(code, *call))?
            }
            _ => return None,
        };
        let beside = children(list).into_iter().filter(|other| *other != part);
        steps.push(Step {
            is_list: list.kind() == "array",
            field: own,
            others: beside.filter_map(|other| key(code, other)).collect(),
        });
        inner = whole;
    }
    steps.reverse();
    Some((inner, steps))
}

/// A Dart constructor, `Comment(...)` or `Comment.named(...)`.
fn makes_object(code: Code<'_>, call: Node<'_>) -> bool {
    let made = field(call, "type").or_else(|| {
        let called = field(call, "function")?;
        field(called, "object").or(Some(called))
    });
    let is_dart = code.root.kind() == "source_file";
    is_dart && made.is_some_and(|made| code.said(made).starts_with(|c: char| c.is_uppercase()))
}

fn reads_other_field<'t>(code: Code<'t>, one: Node<'t>, steps: &[Step<'t>]) -> bool {
    let mut read = one;
    for step in steps {
        while let Some(outer) = read.parent().filter(|outer| is_wrapper(*outer)) {
            read = outer;
        }
        let Some(parent) = read
            .parent()
            .filter(|parent| field(*parent, "object") == Some(read))
        else {
            return false;
        };
        if !step.is_list {
            let Some(word) = code.property(parent) else {
                return false;
            };
            if step.field != Some(word) {
                // A field that is called is a function, and it can read the clock's field.
                return step.others.contains(&word) && call_of(parent).is_none();
            }
        } else if parent.kind() != "subscript_expression" {
            return code.property(parent) == Some("length");
        }
        read = parent;
    }
    false
}
