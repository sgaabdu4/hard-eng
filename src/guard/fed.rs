use super::options::{Argument, Form, scan};
use super::program;
use super::shell::Call;
use super::wait::{UNKNOWN_ROUNDS, UNKNOWN_SECONDS};
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use tree_sitter::Node;

/// A wait that stands in the text of a program.
pub(super) struct Wait {
    pub rounds: f64,
    pub seconds: f64,
}

/// The waits of a program in Python, JavaScript, Perl or Ruby whose text stands in the command.
pub(super) fn waits(call: &Call) -> Vec<Wait> {
    let Some((first, words)) = call.words.split_first() else {
        return Vec::new();
    };
    let name = program(&first.text);
    let name = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let (form, texts): (Form, &[&str]) = match name {
        "python" => (form("cmWX", &[]), &["-c"]),
        "node" | "bun" => (
            form("epr", &["eval", "print", "input-type", "import", "require"]),
            &["-e", "-p", "--eval", "--print"],
        ),
        "perl" => (form("eEI", &[]), &["-e", "-E"]),
        "ruby" => (form("erI", &[]), &["-e"]),
        _ => return Vec::new(),
    };
    let (options, at) = scan(words, form, true);
    let mut given = options.iter().filter_map(|option| match option {
        Argument::Value(name, text) if texts.contains(&&**name) => Some(text),
        _ => None,
    });
    let is_module = |option: &Argument| matches!(option, Argument::Value(name, _) if name == "-m");
    let is_open = words.get(at).is_none_or(|word| word.text == "-");
    let input = call.input.last();
    let input = input.filter(|_| is_open && !options.iter().any(is_module));
    let Some(text) = given.next().or(input) else {
        return Vec::new();
    };
    match name {
        "python" => read(&text.text, SupportLang::Python),
        "node" | "bun" => read(&text.text, SupportLang::JavaScript),
        _ => scanned(&text.text),
    }
}

fn form(values: &'static str, long: &'static [&'static str]) -> Form {
    Form {
        values,
        long,
        ..Form::default()
    }
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.children(&mut node.walk()).collect()
}

fn read(text: &str, language: SupportLang) -> Vec<Wait> {
    let Ok(doc) = StrDoc::try_new(text, language) else {
        return Vec::new();
    };
    let slice = |node: Node<'_>| text.get(node.byte_range()).unwrap_or_default();
    let mut found = Vec::new();
    let mut open = vec![(doc.tree.root_node(), 1.0)];
    while let Some((node, around)) = open.pop() {
        if matches!(node.kind(), "call" | "call_expression")
            && let Some(seconds) = slept(node, &slice)
        {
            found.push(Wait {
                rounds: around,
                seconds,
            });
        }
        let inside = around * rounds(node, &slice);
        open.extend(children(node).into_iter().map(|node| (node, inside)));
    }
    found
}

/// The seconds of a call that waits.
fn slept<'t>(node: Node<'_>, slice: &impl Fn(Node<'_>) -> &'t str) -> Option<f64> {
    let called = slice(node.child_by_field_name("function")?);
    let name = called.rsplit('.').next().unwrap_or(called);
    let given = children(node.child_by_field_name("arguments")?);
    let mut given = given.into_iter().filter(Node::is_named);
    let first = given.next();
    let number = |node: Option<Node<'_>>| slice(node?).replace('_', "").parse::<f64>().ok();
    if node.kind() == "call" {
        return (name == "sleep").then(|| number(first).unwrap_or(UNKNOWN_SECONDS));
    }
    let milliseconds = match name {
        "sleep" | "delay" | "waitForTimeout" | "sleepSync" => first,
        // Only `setTimeout(resolve, <time>)` is a wait; another function is work for later.
        "setTimeout" if first.is_some_and(|first| first.kind() == "identifier") => given.next(),
        "setTimeout" if first.is_some_and(|first| first.kind() == "number") => first,
        _ => return None,
    };
    Some(number(milliseconds).map_or(UNKNOWN_SECONDS, |number| number / 1000.0))
}

/// How often a loop runs its body; 1 for a node that is no loop.
fn rounds<'t>(node: Node<'_>, slice: &impl Fn(Node<'_>) -> &'t str) -> f64 {
    let field = |name: &str| node.child_by_field_name(name);
    let number = |text: &str| text.trim().parse::<f64>().ok();
    match node.kind() {
        "while_statement" | "do_statement" => {
            let compares = field("condition").is_some_and(|it| slice(it).contains(['<', '>']));
            if compares {
                UNKNOWN_ROUNDS
            } else {
                f64::INFINITY
            }
        }
        // Python: `for x in range(5)` or in a list.
        "for_statement" if field("right").is_some() => listed(field("right"), slice),
        "for_in_statement" => listed(field("right"), slice),
        "for_statement" => {
            let condition = field("condition").map_or("", slice).trim_end_matches(';');
            let last = condition.split(['<', '>']).nth(1);
            match last.map(|last| number(last.trim_start_matches('='))) {
                None if condition.trim().is_empty() => f64::INFINITY,
                Some(Some(last)) if last > 0.0 => last,
                _ => UNKNOWN_ROUNDS,
            }
        }
        _ => 1.0,
    }
}

fn listed<'t>(list: Option<Node<'_>>, slice: &impl Fn(Node<'_>) -> &'t str) -> f64 {
    let Some(list) = list else {
        return UNKNOWN_ROUNDS;
    };
    if matches!(list.kind(), "list" | "tuple" | "array") {
        return f64::from(u32::try_from(list.named_child_count()).unwrap_or(u32::MAX));
    }
    let range = slice(list).strip_prefix("range(");
    let range = range.and_then(|range| range.strip_suffix(')'));
    let numbers = range.map(|range| range.split(',').map(|part| part.trim().parse::<f64>()));
    let numbers: Option<Vec<f64>> =
        numbers.and_then(|numbers| numbers.collect::<Result<_, _>>().ok());
    match numbers.as_deref() {
        Some([to]) => *to,
        Some([from, to]) => to - from,
        Some([from, to, by]) if *by != 0.0 => (to - from) / by,
        _ => return UNKNOWN_ROUNDS,
    }
    .max(0.0)
    .ceil()
}

/// Perl and Ruby have no grammar here: the words outside quotes, each wait in the loops that stand before it.
fn scanned(text: &str) -> Vec<Wait> {
    let mut plain = String::new();
    let mut signs = text.chars();
    while let Some(sign) = signs.next() {
        if !matches!(sign, '\'' | '"') {
            plain.push(sign);
            continue;
        }
        while let Some(inside) = signs.next().filter(|inside| *inside != sign) {
            if inside == '\\' {
                signs.next();
            }
        }
    }
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.');
    let words: Vec<&str> = plain
        .split(|c| !is_word(c))
        .filter(|word| !word.is_empty())
        .collect();
    let mut around = 1.0;
    let mut found = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let number = |after: usize| words.get(at + after)?.parse::<f64>().ok();
        match *word {
            "while" | "until" | "loop" => around = f64::INFINITY,
            "for" | "foreach" => around *= UNKNOWN_ROUNDS,
            "sleep" => found.push(Wait {
                rounds: around,
                seconds: number(1).unwrap_or(UNKNOWN_SECONDS),
            }),
            "select" if words.get(at + 1) == Some(&"undef") => found.push(Wait {
                rounds: around,
                seconds: number(4).unwrap_or(UNKNOWN_SECONDS),
            }),
            _ => {}
        }
    }
    found
}
