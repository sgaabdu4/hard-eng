//! The writes of the Appwrite SDK in the code of one function, read from the syntax trees of its files.

use super::events::{Action, Ids, Kind};
use super::names::{Names, Seen};
use super::web;
use ast_grep_core::{AstGrep, tree_sitter::StrDoc};
use ast_grep_language::SupportLang as Language;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Node<'a> = ast_grep_core::Node<'a, StrDoc<Language>>;

pub(super) struct Write {
    pub(super) file: String,
    pub(super) line: u32,
    pub(super) method: String,
    pub(super) kind: Kind,
    pub(super) action: Action,
    /// `None` for a call that does not show its target.
    pub(super) ids: Option<Ids>,
    /// The code itself has a method of this name, so the call can be one of that.
    pub(super) is_own: bool,
}

pub(super) fn language(path: &str) -> Option<Language> {
    match path.rsplit_once('.')?.1 {
        "ts" | "mts" | "cts" => Some(Language::TypeScript),
        "tsx" => Some(Language::Tsx),
        "js" | "jsx" | "mjs" | "cjs" => Some(Language::JavaScript),
        "py" => Some(Language::Python),
        "dart" => Some(Language::Dart),
        _ => None,
    }
}

pub(super) fn parts<'a>(node: &Node<'a>) -> Vec<Node<'a>> {
    let named = node.children().filter(Node::is_named);
    named.filter(|child| child.kind() != "comment").collect()
}

/// The expression below the forms that change its type and not its value.
pub(super) fn bare(mut node: Node<'_>) -> Node<'_> {
    while matches!(
        node.kind().as_ref(),
        "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
            | "null_assertion_expression"
            | "parenthesized_expression"
            | "instantiation_expression"
            | "await_expression"
    ) {
        match parts(&node).into_iter().next() {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

pub(super) fn literal(node: &Node<'_>) -> Option<String> {
    let kind = node.kind();
    if !matches!(
        kind.as_ref(),
        "string" | "template_string" | "string_literal"
    ) || kind == "string_literal" && parts(node).len() > 1
        || node.dfs().any(|part| {
            matches!(
                part.kind().as_ref(),
                "template_substitution" | "interpolation" | "escape_sequence"
            )
        })
    {
        return None;
    }
    let text = node.text();
    let text = text.trim_start_matches(char::is_alphabetic);
    Some(text.trim_matches(['"', '\'', '`']).to_owned())
}

/// The kind of source and the action of a method of the SDK, by its name in camel case.
fn method(name: &str) -> Option<(Kind, Action)> {
    const VERBS: [(&str, Action, bool); 6] = [
        ("create", Action::Create, false),
        ("update", Action::Update, false),
        ("upsert", Action::Upsert, false),
        ("delete", Action::Delete, false),
        ("increment", Action::Update, true),
        ("decrement", Action::Update, true),
    ];
    let (noun, action, is_step) = VERBS
        .iter()
        .find_map(|(verb, action, is_step)| Some((name.strip_prefix(verb)?, *action, *is_step)))?;
    let kind = match noun {
        "Document" | "Documents" | "Row" | "Rows" if !is_step => Kind::Database,
        "DocumentAttribute" | "RowColumn" if is_step => Kind::Database,
        "File" if !is_step && action != Action::Upsert => Kind::Bucket,
        _ => return None,
    };
    Some((kind, action))
}

pub(super) fn camel(name: &str) -> String {
    let mut words = name.split('_');
    let mut all = words.next().unwrap_or_default().to_owned();
    for word in words {
        let mut letters = word.chars();
        all.extend(letters.next().into_iter().flat_map(char::to_uppercase));
        all.push_str(letters.as_str());
    }
    all
}

/// The ids that the arguments give. `None`: the call has another shape than the SDK. `Some(None)`: the target does not show.
fn target<'a>(
    arguments: &Node<'a>,
    (kind, method): (Kind, &str),
    names: &Seen<'_, 'a>,
) -> Option<Option<Ids>> {
    // One row is named by three ids, and a call for many rows or a new file by fewer.
    let least = match kind {
        Kind::Database if !method.ends_with('s') => 3,
        _ => 2,
    };
    let (slots, needed): (&[&[&str]], usize) = match kind {
        Kind::Database => (
            &[
                &["databaseId"],
                &["collectionId", "tableId"],
                &["documentId", "rowId"],
            ],
            2,
        ),
        Kind::Bucket => (&[&["bucketId"], &["fileId"]], 1),
    };
    let mut positional = Vec::new();
    let mut named: Vec<(String, Node<'a>)> = Vec::new();
    let mut is_spread = false;
    for argument in parts(arguments) {
        let held = parts(&argument);
        match argument.kind().as_ref() {
            "named_argument" | "keyword_argument" => {
                if let [name, .., value] = held.as_slice() {
                    let name = name.text();
                    let name = name.trim_end_matches(':').trim_end();
                    named.push((camel(name), value.clone()));
                }
            }
            "spread_element" | "list_splat" | "dictionary_splat" => is_spread = true,
            _ => positional.push(argument),
        }
    }
    let object = match positional.as_slice() {
        [only] if named.is_empty() => Some(bare(only.clone())).filter(|it| it.kind() == "object"),
        _ => None,
    };
    for entry in object.iter().flat_map(parts) {
        match entry.kind().as_ref() {
            "spread_element" => is_spread = true,
            "shorthand_property_identifier" => {
                named.push((entry.text().into_owned(), entry.clone()));
            }
            _ => {
                if let (Some(key), Some(value)) = (entry.field("key"), entry.field("value")) {
                    let key = literal(&key).unwrap_or_else(|| key.text().into_owned());
                    named.push((key, value));
                }
            }
        }
    }
    let targets = slots.iter().take(needed);
    let has_key = named
        .iter()
        .any(|(name, _)| targets.clone().any(|keys| keys.contains(&name.as_str())));
    if has_key || object.is_none() && positional.len() >= least {
        let ids = slots.iter().enumerate().map(|(at, keys)| {
            let by_name = named.iter().find(|(name, _)| keys.contains(&name.as_str()));
            let found = by_name.map(|(_, value)| value).or(positional.get(at));
            found.and_then(|node| names.value(node))
        });
        return Some(Some(ids.collect()));
    }
    let is_hidden = is_spread || object.is_none() && positional.len() == 1;
    is_hidden.then_some(None)
}

fn written<'a>(file: &str, call: &Node<'a>, names: &Seen<'_, 'a>) -> Option<Write> {
    let all = parts(call);
    let callee = bare(all.first()?.clone());
    if !matches!(
        callee.kind().as_ref(),
        "member_expression" | "null_aware_member_expression" | "attribute"
    ) {
        return None;
    }
    let name = parts(&callee).pop()?;
    let written = name.text().into_owned();
    let sdk = camel(&written);
    let (kind, action) = method(&sdk)?;
    let arguments = all
        .iter()
        .find(|part| matches!(part.kind().as_ref(), "arguments" | "argument_list"))?;
    Some(Write {
        file: file.to_owned(),
        line: u32::try_from(name.start_pos().line() + 1).unwrap_or(u32::MAX),
        method: written,
        kind,
        action,
        ids: target(arguments, (kind, &sdk), names)?,
        is_own: false,
    })
}

/// The writes in the files of one function, and the files that the grammar did not read in full.
pub(super) fn read(files: &BTreeMap<String, String>) -> (Vec<Write>, Vec<String>) {
    let trees: Vec<(&String, AstGrep<StrDoc<Language>>)> = files
        .iter()
        .filter_map(|(path, text)| Some((path, AstGrep::new(text, language(path)?))))
        .collect();
    let mut names = Vec::new();
    let mut own = BTreeSet::new();
    let mut unread = Vec::new();
    for (path, tree) in &trees {
        let mut is_partial = false;
        let mut found = Names::default();
        for node in tree.root().dfs() {
            is_partial |= node.is_error() || node.is_missing();
            found.add(&node);
            own.extend(defined(&node));
        }
        names.push(found);
        if is_partial {
            unread.push((*path).clone());
        }
    }
    let mut writes = Vec::new();
    for ((path, tree), own_names) in trees.iter().zip(&names) {
        let seen = Seen {
            own: own_names,
            all: &names,
        };
        let root = tree.root();
        let calls = root
            .dfs()
            .filter(|node| matches!(node.kind().as_ref(), "call_expression" | "call"));
        for call in calls {
            let write = written(path, &call, &seen).or_else(|| web::written(path, &call, &seen));
            writes.extend(write.map(|write| {
                let is_inside = || {
                    call.ancestors()
                        .any(|above| defined(&above).as_ref() == Some(&write.method))
                };
                let is_own = own.contains(&write.method) && !is_inside();
                Write { is_own, ..write }
            }));
        }
    }
    (writes, unread)
}

/// The name of a method or function that the node defines.
fn defined(node: &Node<'_>) -> Option<String> {
    let signed = match node.kind().as_ref() {
        "method_definition" | "function_declaration" | "function_definition" => node.clone(),
        "method_declaration" => node
            .children()
            .find(|part| part.kind() == "method_signature")?,
        _ => return None,
    };
    let inner = parts(&signed)
        .into_iter()
        .find(|part| part.kind() == "function_signature");
    let name = inner.unwrap_or(signed).field("name")?;
    Some(name.text().into_owned())
}
