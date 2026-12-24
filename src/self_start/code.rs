//! The writes of the Appwrite SDK in the code of one function, read from the syntax trees of its files.

use super::events::{Action, Ids, Kind};
use ast_grep_core::{AstGrep, tree_sitter::StrDoc};
use ast_grep_language::SupportLang as Language;
use std::collections::{BTreeMap, BTreeSet};

type Node<'a> = ast_grep_core::Node<'a, StrDoc<Language>>;

pub(super) struct Write {
    pub(super) file: String,
    pub(super) line: u32,
    pub(super) method: String,
    pub(super) kind: Kind,
    pub(super) action: Action,
    /// `None` for a call that does not show its target.
    pub(super) ids: Option<Ids>,
}

/// The values that each name has in the code. `None` is a value that is no literal.
#[derive(Default)]
struct Names(BTreeMap<String, BTreeSet<Option<String>>>);

impl Names {
    fn bind(&mut self, name: impl Into<String>, value: Option<String>) {
        self.0.entry(name.into()).or_default().insert(value);
    }

    fn get(&self, name: &str) -> Option<String> {
        let values = self.0.get(name)?;
        values.first().filter(|_| values.len() == 1)?.clone()
    }

    fn pattern(&mut self, pattern: &Node<'_>) {
        for node in pattern.dfs() {
            let kind = node.kind();
            if kind == "identifier" || kind == "shorthand_property_identifier_pattern" {
                self.bind(node.text(), None);
            }
        }
    }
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

fn parts<'a>(node: &Node<'a>) -> Vec<Node<'a>> {
    let named = node.children().filter(Node::is_named);
    named.filter(|child| child.kind() != "comment").collect()
}

/// The expression below the forms that change its type and not its value.
fn bare(mut node: Node<'_>) -> Node<'_> {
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

fn literal(node: &Node<'_>) -> Option<String> {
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

fn value(node: Node<'_>, names: &Names) -> Option<String> {
    let node = bare(node);
    match node.kind().as_ref() {
        "identifier" | "shorthand_property_identifier" => names.get(&node.text()),
        "member_expression" | "attribute" => match parts(&node).as_slice() {
            [owner, name] if owner.kind() == "identifier" => {
                names.get(&format!("{}.{}", owner.text(), name.text()))
            }
            _ => None,
        },
        _ => literal(&node),
    }
}

/// The name of the class or enum around a node.
fn owner(node: &Node<'_>, kinds: &[&str]) -> Option<String> {
    let found = node
        .ancestors()
        .find(|above| kinds.contains(&above.kind().as_ref()))?;
    let name = parts(&found)
        .into_iter()
        .find(|part| part.kind().ends_with("identifier"))?;
    Some(name.text().into_owned())
}

/// A JavaScript `const`, also the fields of an object that it holds.
fn declared(node: &Node<'_>, names: &mut Names) {
    let (Some(name), held) = (node.field("name"), node.field("value")) else {
        return;
    };
    let mut held = held.map(bare);
    if let Some(call) = held.as_ref().filter(|one| one.kind() == "call_expression") {
        let callee = call.field("function").map(|it| it.text().into_owned());
        match callee.as_deref() {
            // What another file gives is bound there.
            Some("require" | "import") => return,
            Some("Object.freeze") => {
                let arguments = call.field("arguments").map(|it| parts(&it));
                held = arguments.and_then(|all| all.into_iter().next()).map(bare);
            }
            _ => {}
        }
    }
    if name.kind() != "identifier" {
        names.pattern(&name);
        return;
    }
    let is_const = node
        .parent()
        .and_then(|above| above.child(0))
        .is_some_and(|word| word.kind() == "const");
    let held = held.filter(|_| is_const);
    names.bind(name.text(), held.as_ref().and_then(literal));
    for pair in held.iter().flat_map(parts) {
        if let (Some(key), Some(inner)) = (pair.field("key"), pair.field("value")) {
            let key = literal(&key).unwrap_or_else(|| key.text().into_owned());
            names.bind(format!("{}.{key}", name.text()), literal(&bare(inner)));
        }
    }
}

fn bound(node: &Node<'_>, names: &mut Names) {
    let all = parts(node);
    let first = all.first();
    let last = all.last().filter(|_| all.len() > 1);
    match node.kind().as_ref() {
        "variable_declarator" => declared(node, names),
        "public_field_definition" | "field_definition" => {
            let is_static = node.children().any(|word| word.kind() == "static");
            let class = owner(node, &["class_declaration", "class"]);
            let name = all.iter().find(|part| part.kind() == "property_identifier");
            if let (true, Some(class), Some(name)) = (is_static, class, name) {
                let held = node.field("value").and_then(|it| literal(&bare(it)));
                names.bind(format!("{class}.{}", name.text()), held);
            }
        }
        "enum_assignment" => {
            if let (Some(owner), Some(name)) = (owner(node, &["enum_declaration"]), first) {
                let held = last.and_then(literal);
                names.bind(format!("{owner}.{}", name.text()), held);
            }
        }
        // Dart: `const` and `final` at the top and in a class.
        "static_final_declaration" => {
            if let Some(name) = first {
                let held = last.and_then(literal);
                if let Some(class) = owner(node, &["class_declaration"]) {
                    names.bind(format!("{class}.{}", name.text()), held.clone());
                }
                names.bind(name.text(), held);
            }
        }
        "initialized_identifier" | "initialized_variable_declaration" => {
            let is_fixed = node
                .children()
                .any(|word| matches!(word.kind().as_ref(), "const" | "final"));
            if let Some(name) = all.iter().find(|part| part.kind() == "identifier") {
                let held = last.filter(|_| is_fixed).and_then(literal);
                names.bind(name.text(), held);
            }
        }
        "assignment" => {
            let Some(left) = node.field("left") else {
                return;
            };
            if left.kind() != "identifier" {
                if left.kind() != "attribute" {
                    names.pattern(&left);
                }
                return;
            }
            let held = node.field("right").and_then(|it| literal(&it));
            let class = node
                .parent()
                .and_then(|statement| statement.parent())
                .and_then(|block| block.parent())
                .filter(|above| above.kind() == "class_definition")
                .and_then(|above| above.field("name"));
            match class {
                Some(class) => names.bind(format!("{}.{}", class.text(), left.text()), held),
                None => names.bind(left.text(), held),
            }
        }
        "assignment_expression" | "augmented_assignment" | "augmented_assignment_expression" => {
            let left = first.filter(|left| {
                matches!(left.kind().as_ref(), "identifier" | "assignable_expression")
            });
            if let Some(left) = left {
                names.bind(left.text(), None);
            }
        }
        "formal_parameters"
        | "formal_parameter_list"
        | "optional_formal_parameters"
        | "parameters"
        | "lambda_parameters" => {
            for parameter in all {
                let name = match parameter.kind().as_ref() {
                    "identifier" => Some(parameter),
                    "formal_parameter" => parts(&parameter)
                        .into_iter()
                        .rfind(|part| part.kind() == "identifier"),
                    "optional_formal_parameters" => None,
                    "object_pattern" | "array_pattern" => Some(parameter),
                    _ => parts(&parameter).into_iter().next(),
                };
                if let Some(name) = name {
                    names.pattern(&name);
                }
            }
        }
        "arrow_function" | "for_in_statement" | "for_statement" | "for_in_clause" => {
            let held = node.field("parameter").or_else(|| node.field("left"));
            if let Some(name) = held {
                names.pattern(&name);
            }
        }
        _ => {}
    }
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

fn camel(name: &str) -> String {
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
fn target(arguments: &Node<'_>, kind: Kind, names: &Names) -> Option<Option<Ids>> {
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
    let mut named: Vec<(String, Node<'_>)> = Vec::new();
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
    if has_key || object.is_none() && positional.len() > 1 {
        let ids = slots.iter().enumerate().map(|(at, keys)| {
            let by_name = named.iter().find(|(name, _)| keys.contains(&name.as_str()));
            let found = by_name.map(|(_, value)| value).or(positional.get(at));
            found.and_then(|node| value(node.clone(), names))
        });
        return Some(Some(ids.collect()));
    }
    let is_hidden = is_spread || object.is_none() && positional.len() == 1;
    is_hidden.then_some(None)
}

fn written(file: &str, call: &Node<'_>, names: &Names) -> Option<Write> {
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
    let (kind, action) = method(&camel(&written))?;
    let arguments = all
        .iter()
        .find(|part| matches!(part.kind().as_ref(), "arguments" | "argument_list"))?;
    Some(Write {
        file: file.to_owned(),
        line: u32::try_from(name.start_pos().line() + 1).unwrap_or(u32::MAX),
        method: written,
        kind,
        action,
        ids: target(arguments, kind, names)?,
    })
}

/// The writes in the files of one function, and the files that the grammar did not read in full.
pub(super) fn read(files: &BTreeMap<String, String>) -> (Vec<Write>, Vec<String>) {
    let trees: Vec<(&String, AstGrep<StrDoc<Language>>)> = files
        .iter()
        .filter_map(|(path, text)| Some((path, AstGrep::new(text, language(path)?))))
        .collect();
    let mut names = Names::default();
    let mut unread = Vec::new();
    for (path, tree) in &trees {
        let mut is_partial = false;
        for node in tree.root().dfs() {
            is_partial |= node.is_error() || node.is_missing();
            bound(&node, &mut names);
        }
        if is_partial {
            unread.push((*path).clone());
        }
    }
    let mut writes = Vec::new();
    for (path, tree) in &trees {
        let calls = tree
            .root()
            .dfs()
            .filter(|node| matches!(node.kind().as_ref(), "call_expression" | "call"))
            .filter_map(|call| written(path, &call, &names))
            .collect::<Vec<_>>();
        writes.extend(calls);
    }
    (writes, unread)
}
