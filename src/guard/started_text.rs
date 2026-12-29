//! The commands that the text of a Python or JavaScript program starts by itself, as in `os.system('...')`.
//! Only a command that stands there whole is read: a value that the text puts together names no fault.

use super::fed::Language;
use crate::code::{all_children, below, children, field};
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use tree_sitter::Node;

const PYTHON: [&str; 8] = [
    "Popen",
    "call",
    "check_call",
    "check_output",
    "getoutput",
    "popen",
    "run",
    "system",
];
const NODE: [&str; 6] = [
    "exec",
    "execFile",
    "execFileSync",
    "execSync",
    "spawn",
    "spawnSync",
];

/// The command of each call of such a function.
pub(super) fn commands(language: Language, text: &str) -> Vec<String> {
    let is_python = language == Language::Python;
    let modules: &[&str] = if is_python {
        &["subprocess", "os"]
    } else {
        &["child_process", "$`", "Bun.spawn"]
    };
    // Most texts start nothing.
    if language == Language::Plain || !modules.iter().any(|module| text.contains(module)) {
        return Vec::new();
    }
    let grammar = if is_python {
        SupportLang::Python
    } else {
        SupportLang::JavaScript
    };
    let Ok(doc) = StrDoc::try_new(text, grammar) else {
        return Vec::new();
    };
    let nodes = below(doc.tree.root_node());
    let of = |node: Node<'_>| text.get(node.byte_range()).unwrap_or_default();
    let mut imported: Vec<&str> = if is_python {
        modules.to_vec()
    } else {
        Vec::new()
    };
    for node in &nodes {
        let is_import = [
            "import_statement",
            "import_from_statement",
            "variable_declarator",
        ]
        .contains(&node.kind());
        if is_import
            && (is_python || of(*node).contains("child_process"))
            && modules.iter().any(|module| of(*node).contains(module))
        {
            let named = field(*node, "name").filter(|_| !is_python).unwrap_or(*node);
            let names = below(named).into_iter().filter(|name| {
                name.kind() == "identifier"
                    || name.kind() == "shorthand_property_identifier_pattern"
            });
            imported.extend(names.map(of));
        }
    }
    // Where the program itself changes its folder, the folder of a command is not known.
    let is_moved = text.contains("chdir(") || text.contains(".cwd(");
    let mut commands = Vec::new();
    for node in nodes {
        if !["call", "call_expression"].contains(&node.kind()) {
            continue;
        }
        let parts = field(node, "function").zip(field(node, "arguments"));
        let Some((called, arguments)) = parts else {
            continue;
        };
        let (holder, last) = of(called).rsplit_once('.').unwrap_or(("", of(called)));
        let command = if arguments.kind() == "template_string" {
            (of(called) == "$").then(|| literal(arguments, &of))
        } else {
            let starts: &[&str] = if is_python { &PYTHON } else { &NODE };
            let start = if holder.is_empty() { last } else { holder };
            let is_module =
                holder == "Bun" || imported.contains(&start) || holder.contains("child_process");
            (starts.contains(&last) && is_module).then(|| started(last, arguments, &of))
        };
        let Some(command) = command.flatten() else {
            continue;
        };
        // What a name holds can be another folder or another index.
        let is_value = |one: &Node<'_>| {
            ["identifier", "spread_element", "dictionary_splat"].contains(&one.kind())
                || ["object", "keyword_argument"].contains(&one.kind())
                    && ["cwd", "env"].iter().any(|word| of(*one).contains(word))
        };
        let is_elsewhere = is_moved || children(arguments).iter().skip(1).any(is_value);
        commands.push(if is_elsewhere {
            format!("cd \"$(mktemp -d)\" && {command}")
        } else {
            command
        });
    }
    commands
}

/// The command that the first arguments hold. None: a part of it is not in the text.
fn started<'t>(
    last: &str,
    arguments: Node<'t>,
    of: &dyn Fn(Node<'t>) -> &'t str,
) -> Option<String> {
    let all = children(arguments);
    let first = *all.first()?;
    let words = |list: Node<'t>| -> Option<Vec<String>> {
        let words = children(list).into_iter();
        words.map(|word| literal(word, of)).collect()
    };
    let is_list = |one: &Node<'_>| ["array", "list", "tuple"].contains(&one.kind());
    if is_list(&first) {
        return Some(quoted(&words(first)?));
    }
    let program = literal(first, of)?;
    let takes_a_list = ["execFile", "execFileSync", "spawn", "spawnSync"].contains(&last);
    match all.get(1).filter(|_| takes_a_list) {
        Some(list) if is_list(list) => Some(quoted(&[vec![program], words(*list)?].concat())),
        // Its words can stand in a name.
        Some(other) if other.kind() != "object" => None,
        _ => Some(program),
    }
}

fn quoted(words: &[String]) -> String {
    let words = words.iter();
    let words = words.map(|word| format!("'{}'", word.replace('\'', "'\\''")));
    words.collect::<Vec<_>>().join(" ")
}

/// What a text in quotes says. None for any other value and for a text with a value in it.
fn literal<'t>(node: Node<'t>, of: &dyn Fn(Node<'t>) -> &'t str) -> Option<String> {
    if !["string", "template_string"].contains(&node.kind()) {
        return None;
    }
    let mut said = String::new();
    for part in all_children(node) {
        match part.kind() {
            "interpolation" | "template_substitution" => return None,
            "string_content" | "string_fragment" => {
                let mut from = part.start_byte();
                for escape in children(part) {
                    said.push_str(before(part, from, escape.start_byte(), of)?);
                    said.push(unescaped(of(escape))?);
                    from = escape.end_byte();
                }
                said.push_str(before(part, from, part.end_byte(), of)?);
            }
            "escape_sequence" => said.push(unescaped(of(part))?),
            _ => {}
        }
    }
    Some(said)
}

/// The text of a node between two bytes of the file.
fn before<'t>(
    node: Node<'t>,
    from: usize,
    to: usize,
    of: &dyn Fn(Node<'t>) -> &'t str,
) -> Option<&'t str> {
    let start = node.start_byte();
    of(node).get(from.checked_sub(start)?..to.checked_sub(start)?)
}

fn unescaped(escape: &str) -> Option<char> {
    match escape.strip_prefix('\\')? {
        "n" => Some('\n'),
        "t" => Some('\t'),
        sign @ ("\\" | "'" | "\"" | "`" | "$") => sign.chars().next(),
        _ => None,
    }
}
