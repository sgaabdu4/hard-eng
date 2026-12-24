use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use tree_sitter::Node;

/// Stands in a word for text that the shell builds at run time.
pub(super) const RUN_TIME: char = '\u{e000}';

#[derive(Debug, Clone, Default)]
pub(super) struct Word {
    pub text: String,
    pub source: String,
    /// The text again with its variables; none for a word without them.
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone)]
pub(super) enum Part {
    Text(String),
    Variable { name: String, quoted: bool },
}

impl Word {
    pub(super) fn plain(text: &str) -> Word {
        Word {
            text: text.to_owned(),
            source: text.to_owned(),
            parts: Vec::new(),
        }
    }

    pub(super) fn with(&self, text: String) -> Word {
        Word {
            text,
            source: self.source.clone(),
            parts: Vec::new(),
        }
    }

    fn add(&mut self, other: Word) {
        self.text.push_str(&other.text);
        if other.parts.is_empty() {
            self.parts.push(Part::Text(other.text));
        } else {
            self.parts.extend(other.parts);
        }
    }

    pub(super) fn is_known(&self) -> bool {
        !self.text.contains(RUN_TIME)
    }

    pub(super) fn is_all_run_time(&self) -> bool {
        !self.text.is_empty() && self.text.chars().all(|c| c == RUN_TIME)
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Call {
    pub assignments: Vec<Word>,
    pub words: Vec<Word>,
    pub input: Vec<Word>,
    pub at: usize,
}

#[derive(Debug)]
pub(super) struct Assigned {
    pub name: String,
    pub at: usize,
    /// Where the shell comes only after this place.
    pub holds: Range<usize>,
    pub values: Vec<String>,
}

#[derive(Debug, Default)]
pub(super) struct Reading {
    pub calls: Vec<Call>,
    /// Assignments that stay for later commands.
    pub kept: Vec<Word>,
    /// Words in the parts that the grammar cannot read.
    pub unread: Vec<String>,
    /// Commands in backticks that the grammar leaves in the text of a here-document.
    pub quoted: Vec<String>,
    pub assigned: Vec<Assigned>,
    /// Variables that more than plain assignments set, `*` for all, and `@name` for the words of a function.
    pub unfollowed: HashSet<String>,
    functions: Vec<(Range<usize>, String)>,
    loops: Vec<Range<usize>>,
}

impl Reading {
    /// The function around a place.
    pub(super) fn function(&self, at: usize) -> Option<&str> {
        let around = self
            .functions
            .iter()
            .rfind(|(range, _)| range.contains(&at));
        around.map(|(_, name)| name.as_str())
    }

    pub(super) fn is_function(&self, name: &str) -> bool {
        self.functions.iter().any(|(_, function)| function == name)
    }

    /// True where the shell can come again after a later place.
    pub(super) fn repeats(&self, at: usize) -> bool {
        self.function(at).is_some() || self.loops.iter().any(|range| range.contains(&at))
    }
}

const LITERALS: [&str; 16] = [
    "word",
    "number",
    "string",
    "raw_string",
    "ansi_c_string",
    "translated_string",
    "concatenation",
    "command_name",
    "simple_expansion",
    "expansion",
    "command_substitution",
    "process_substitution",
    "arithmetic_expansion",
    "brace_expression",
    "regex",
    "extglob_pattern",
];

/// The grammar loses a here-document that starts with a backslash, and a space before it changes no command.
fn readable(source: &str) -> String {
    let mut text = String::new();
    let mut opens = false;
    for line in source.split_inclusive('\n') {
        if opens && line.starts_with('\\') {
            text.push(' ');
        }
        text.push_str(line);
        opens = line.contains("<<");
    }
    text
}

pub(super) fn read(source: &str) -> Result<Reading, String> {
    let source = readable(source);
    let source = source.as_str();
    let doc = StrDoc::try_new(source, SupportLang::Bash)?;
    let mut reader = Reader {
        source,
        reading: Reading::default(),
        added: HashMap::new(),
    };
    let mut open = vec![doc.tree.root_node()];
    while let Some(node) = open.pop() {
        reader.visit(node);
        let from = open.len();
        open.extend(children(node));
        open.get_mut(from..).unwrap_or_default().reverse();
    }
    Ok(reader.reading)
}

/// True for a text that is one command of two words and nothing else.
pub(crate) fn is_pair(source: &str) -> bool {
    let doc = StrDoc::try_new(source, SupportLang::Bash);
    doc.is_ok_and(|doc| {
        let parts = children(doc.tree.root_node());
        matches!(&*parts, [only] if only.kind() == "command" && only.child_count() == 2)
    })
}

/// The end of the part that the shell reaches only when `node` has run.
fn holds_until(mut node: Node<'_>) -> usize {
    let comes =
        |node: Node<'_>, sign: &str| node.next_sibling().is_some_and(|next| next.kind() == sign);
    while let Some(above) = node.parent() {
        let is_first = above.child(0) == Some(node);
        let is_and = above.child(1).is_some_and(|sign| sign.kind() == "&&");
        match above.kind() {
            _ if comes(node, "&") => return 0,
            "compound_statement"
            | "redirected_statement"
            | "negated_command"
            | "declaration_command"
            | "variable_assignments" => {}
            "list" if is_first => {}
            "list" if is_and => {
                let mut last = above;
                while comes(last, "&&")
                    && let Some(next) = last.parent()
                {
                    last = next;
                }
                return last.end_byte();
            }
            "list" | "pipeline" | "command" => return 0,
            "if_statement" => {
                let mut after = std::iter::successors(Some(node), Node::next_sibling);
                let other = after.find(|next| matches!(next.kind(), "elif_clause" | "else_clause"));
                return other.map_or(above.end_byte(), |other| other.start_byte());
            }
            _ => return above.end_byte(),
        }
        node = above;
    }
    usize::MAX
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.children(&mut node.walk()).collect()
}

struct Reader<'s> {
    source: &'s str,
    reading: Reading,
    added: HashMap<usize, Call>,
}

impl Reader<'_> {
    fn visit(&mut self, node: Node<'_>) {
        match node.kind() {
            "command" => self.command(node),
            "redirected_statement" => self.redirected(node),
            "for_statement" => {
                self.reading.loops.push(node.byte_range());
                let mut parts = children(node);
                let is_list = node.child(0).is_some_and(|word| word.kind() == "for")
                    && parts.iter().any(|part| part.kind() == "in");
                parts.retain(|part| LITERALS.contains(&part.kind()));
                let values = parts.into_iter().map(|part| self.word(part).text);
                let values = values.map(|text| {
                    let is_plain = !text.contains(['*', '?', '[', '{', RUN_TIME]);
                    if is_plain { text } else { RUN_TIME.to_string() }
                });
                let values = is_list.then(|| values.collect());
                self.assign(node.child(1), node.child(1), values);
            }
            "while_statement" | "c_style_for_statement" => {
                self.reading.loops.push(node.byte_range());
            }
            "function_definition" => {
                let name = node.child_by_field_name("name");
                let name = name.map_or_else(String::new, |name| self.word(name).text);
                self.reading.functions.push((node.byte_range(), name));
            }
            "expansion" | "binary_expression" | "unary_expression" | "postfix_expression" => {
                let source = self.slice(node.start_byte(), node.end_byte());
                if ["=", "++", "--"].iter().any(|sign| source.contains(sign)) {
                    let name = children(node).into_iter().find(Node::is_named);
                    let is_name = |name: &Node<'_>| {
                        name.kind() != "simple_expansion" && name.kind() != "string"
                    };
                    self.assign(name.filter(is_name), None, None);
                }
            }
            "variable_assignment" => {
                let is_plain = node.child(1).is_some_and(|sign| sign.kind() == "=");
                let value = node.child(2).map(|value| self.word(value).text);
                let values = is_plain.then(|| vec![value.unwrap_or_default()]);
                self.assign(node.child(0), Some(node), values);
                if node.parent().is_none_or(|above| above.kind() != "command") {
                    let assignment = self.assignment(node);
                    self.reading.kept.push(assignment);
                }
            }
            "declaration_command" => {
                let parts: Vec<_> = children(node)
                    .into_iter()
                    .map(|part| (part, self.word(part)))
                    .collect();
                let shapes = |word: &Word| {
                    word.text.starts_with('-') && !["-r", "-x", "-g"].contains(&&*word.text)
                };
                let changes = parts.iter().any(|(_, word)| shapes(word));
                for (part, word) in parts {
                    let is_word = LITERALS.contains(&part.kind());
                    if changes || is_word && word.text.contains('=') {
                        self.unfollow(&word.text);
                    }
                    if is_word {
                        self.reading.kept.push(word);
                    }
                }
            }
            "unset_command" => {
                let names = children(node).into_iter().map(|name| self.word(name).text);
                let names: Vec<String> = names.collect();
                names.iter().for_each(|name| self.unfollow(name));
            }
            "heredoc_redirect" => self.backticks(node),
            _ if node.is_error() => self.unread(node),
            _ => {}
        }
    }

    /// Notes the values that a variable gets at a place; none when the text does not give them.
    fn assign(
        &mut self,
        name: Option<Node<'_>>,
        at: Option<Node<'_>>,
        values: Option<Vec<String>>,
    ) {
        let name = name.map_or_else(String::new, |name| self.word(name).text);
        match (at, values) {
            (Some(at), Some(values)) if name != "IFS" && !name.contains('[') => {
                self.reading.assigned.push(Assigned {
                    name,
                    at: at.start_byte(),
                    holds: at.end_byte()..holds_until(at),
                    values,
                });
            }
            _ => self.unfollow(&name),
        }
    }

    /// Takes the names at the start of `text`, or each name when the splitting of words changes.
    fn unfollow(&mut self, text: &str) {
        let mut name = text.trim_start_matches("-v").split(['=', '[', '+', '-']);
        let name = name.next().unwrap_or_default();
        let name = if name == "IFS" || name.contains(RUN_TIME) {
            "*"
        } else {
            name
        };
        self.reading.unfollowed.insert(name.to_owned());
    }

    /// Notes the variables that a command of the shell sets.
    fn sets(&mut self, node: Node<'_>, words: &[Word]) {
        let starts = |word: &&Word| ["builtin", "command"].contains(&&*word.text);
        let mut words = words.iter().skip_while(starts);
        match words.next().map(|first| &*first.text) {
            Some("read" | "mapfile" | "readarray" | "getopts" | "printf" | "let") => {
                let words = words.filter(|word| word.is_known());
                words.for_each(|word| self.unfollow(&word.text));
            }
            Some("eval" | "source" | ".") => self.reading.assigned.push(Assigned {
                name: "*".into(),
                at: node.start_byte(),
                holds: 0..0,
                values: vec![RUN_TIME.to_string()],
            }),
            Some("shift" | "set") => {
                let function = self.reading.function(node.start_byte());
                let name = format!("@{}", function.unwrap_or_default());
                self.reading.unfollowed.insert(name);
            }
            _ => {}
        }
    }

    fn command(&mut self, node: Node<'_>) {
        let mut at = node.start_byte();
        let mut call = Call {
            at,
            ..Call::default()
        };
        let mut torn = false;
        for part in children(node) {
            self.dropped(at, part.start_byte(), &mut call);
            let is_torn_off = at == part.start_byte();
            at = part.end_byte();
            if part.is_error() {
                torn = true;
                continue;
            }
            if torn {
                let word = self.word(part).text;
                self.reading.unread.push(word);
            }
            match part.kind() {
                "variable_assignment" => call.assignments.push(self.assignment(part)),
                "file_redirect" | "herestring_redirect" => self.redirect(part, &mut call),
                "subshell" | "comment" => {}
                _ => {
                    // The grammar makes two words of `$a:$b-$c`.
                    let last = call.words.pop_if(|_| is_torn_off);
                    let whole = last.map(|last| last.with(format!("{}{RUN_TIME}", last.text)));
                    call.words.push(whole.unwrap_or_else(|| self.word(part)));
                }
            }
        }
        if let Some(added) = self.added.remove(&node.id()) {
            call.words.extend(added.words);
            call.input.extend(added.input);
        }
        self.sets(node, &call.words);
        self.reading.calls.push(call);
    }

    fn redirected(&mut self, node: Node<'_>) {
        let mut at = node.start_byte();
        let mut added = Call {
            at,
            ..Call::default()
        };
        let mut body = None;
        for part in children(node) {
            self.dropped(at, part.start_byte(), &mut added);
            at = part.end_byte();
            match part.kind() {
                "file_redirect" | "herestring_redirect" | "heredoc_redirect" => {
                    self.redirect(part, &mut added);
                }
                "comment" => {}
                _ => body = Some(part),
            }
        }
        let Some(body) = body else {
            if !added.words.is_empty() {
                self.reading.calls.push(added);
            }
            return;
        };
        let mut last = body;
        while matches!(last.kind(), "list" | "pipeline" | "negated_command") {
            let Some(next) = children(last).into_iter().rfind(|part| part.is_named()) else {
                break;
            };
            last = next;
        }
        self.added.insert(last.id(), added);
    }

    fn backticks(&mut self, node: Node<'_>) {
        let parts = children(node);
        let find = |kind: &str| parts.iter().find(|part| part.kind() == kind);
        let (Some(start), Some(body)) = (find("heredoc_start"), find("heredoc_body")) else {
            return;
        };
        if self
            .slice(start.start_byte(), start.end_byte())
            .contains(['\'', '"', '\\'])
        {
            return;
        }
        let mut text = String::new();
        let mut at = body.start_byte();
        for part in children(*body) {
            if part.kind() == "command_substitution" {
                text.push_str(self.slice(at, part.start_byte()));
                text.push_str("$_");
                at = part.end_byte();
            }
        }
        text.push_str(self.slice(at, body.end_byte()));
        let mut found: Option<String> = None;
        let mut rest = text.chars();
        while let Some(c) = rest.next() {
            match (c, &mut found) {
                ('`', None) => found = Some(String::new()),
                ('`', Some(_)) => self.reading.quoted.extend(found.take()),
                ('\\', None) => drop(rest.next()),
                ('\\', Some(command)) => {
                    let next = rest.next().unwrap_or_default();
                    if !matches!(next, '`' | '$' | '\\') {
                        command.push(c);
                    }
                    command.push(next);
                }
                (_, Some(command)) => command.push(c),
                (_, None) => {}
            }
        }
    }

    /// The grammar loses a lone `-` before a here-document.
    fn dropped(&self, from: usize, to: usize, call: &mut Call) {
        let words = self.slice(from, to).split_whitespace();
        call.words
            .extend(words.filter(|word| *word == "-").map(Word::plain));
    }

    /// The grammar puts the words after a redirect's target into the redirect.
    fn redirect(&self, node: Node<'_>, call: &mut Call) {
        let mut targets = 0;
        for part in children(node) {
            match part.kind() {
                "file_redirect" => self.redirect(part, call),
                "heredoc_body" => call.input.push(self.word(part)),
                kind if !LITERALS.contains(&kind) => {}
                _ if node.kind() == "herestring_redirect" => call.input.push(self.word(part)),
                _ if node.kind() == "heredoc_redirect" => call.words.push(self.word(part)),
                _ => {
                    targets += 1;
                    if targets > 1 {
                        call.words.push(self.word(part));
                    }
                }
            }
        }
    }

    fn assignment(&self, node: Node<'_>) -> Word {
        let mut word = Word::default();
        for part in children(node) {
            word.add(self.word(part));
        }
        word.source = self.slice(node.start_byte(), node.end_byte()).to_owned();
        word
    }

    fn unread(&mut self, node: Node<'_>) {
        let mut at = node.start_byte();
        for part in children(node) {
            self.loose(at, part.start_byte());
            if LITERALS.contains(&part.kind()) {
                let word = self.word(part).text;
                self.reading.unread.push(word);
            }
            at = part.end_byte();
        }
        self.loose(at, node.end_byte());
    }

    fn loose(&mut self, from: usize, to: usize) {
        let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/');
        let words = self.source.get(from..to).unwrap_or_default();
        let words = words.split(|c| !part(c)).filter(|word| !word.is_empty());
        self.reading.unread.extend(words.map(str::to_owned));
    }

    fn slice(&self, from: usize, to: usize) -> &str {
        self.source.get(from..to).unwrap_or_default()
    }

    fn word(&self, node: Node<'_>) -> Word {
        let source = self.slice(node.start_byte(), node.end_byte());
        let mut word = match node.kind() {
            "word" | "variable_name" | "subscript" => Word::plain(&unescaped(source, None)),
            "raw_string" => Word::plain(within(source, "'", "'")),
            "ansi_c_string" => Word::plain(&ansi(within(source, "$'", "'"))),
            "string" => self.joined(node, Some("\"$`\\")),
            "heredoc_body" => self.joined(node, Some("$`\\")),
            "translated_string" | "command_name" | "concatenation" => self.joined(node, None),
            "simple_expansion" | "expansion" => self.variable(node, source),
            "number" if node.child_count() == 0 => Word::plain(source),
            "command_substitution"
            | "process_substitution"
            | "arithmetic_expansion"
            | "brace_expression"
            | "array"
            | "number" => Word::plain(&RUN_TIME.to_string()),
            "``" => Word::default(),
            _ => Word::plain(source),
        };
        word.source = source.to_owned();
        word
    }

    fn variable(&self, node: Node<'_>, source: &str) -> Word {
        let mut word = Word::plain(&RUN_TIME.to_string());
        let name = source.strip_prefix('$').unwrap_or_default();
        let name = within(name, "{", "}");
        if name == "@" || name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            let above = node.parent().map_or("", |above| above.kind());
            word.parts.push(Part::Variable {
                name: name.to_owned(),
                quoted: matches!(above, "string" | "heredoc_body"),
            });
        }
        word
    }

    /// The parts of a word, with the text between them that the grammar gives no node.
    fn joined(&self, node: Node<'_>, quoted: Option<&str>) -> Word {
        let mut word = Word::default();
        let mut at = node.start_byte();
        let plain = |from: usize, to: usize, word: &mut Word| {
            if from < to {
                word.add(Word::plain(&unescaped(self.slice(from, to), quoted)));
            }
        };
        for part in children(node) {
            plain(at, part.start_byte(), &mut word);
            at = part.end_byte();
            match part.kind() {
                "\"" => {}
                "$" if node.kind() == "translated_string" => {}
                "string_content" | "heredoc_content" => plain(part.start_byte(), at, &mut word),
                _ => word.add(self.word(part)),
            }
        }
        plain(at, node.end_byte(), &mut word);
        word
    }
}

fn within<'t>(text: &'t str, open: &str, close: &str) -> &'t str {
    text.strip_prefix(open)
        .and_then(|rest| rest.strip_suffix(close))
        .unwrap_or(text)
}

/// Outside quotes a backslash quotes every character, inside them only the given ones.
fn unescaped(text: &str, quoted: Option<&str>) -> String {
    let mut out = String::new();
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match rest.peek().copied() {
            Some('\n') => {
                rest.next();
            }
            Some(next) if quoted.is_none_or(|special| special.contains(next)) => {
                out.push(next);
                rest.next();
            }
            _ => out.push(c),
        }
    }
    out
}

fn ansi(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(kind) = rest.next() else {
            break;
        };
        let (base, most) = match kind {
            'x' => (16, 2),
            'u' => (16, 4),
            'U' => (16, 8),
            '0'..='7' => (8, 3),
            _ => (0, 0),
        };
        if base == 0 {
            out.push(match kind {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                other => other,
            });
            continue;
        }
        let mut value = if base == 8 { kind.to_digit(8) } else { None };
        let mut left = most - usize::from(base == 8);
        while let Some(digit) = rest.peek().and_then(|c| c.to_digit(base))
            && left > 0
        {
            value = Some(value.unwrap_or(0).wrapping_mul(base).wrapping_add(digit));
            left -= 1;
            rest.next();
        }
        out.push(value.and_then(char::from_u32).unwrap_or(RUN_TIME));
    }
    out
}
