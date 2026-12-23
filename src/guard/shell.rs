use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use std::collections::HashMap;
use tree_sitter::Node;

/// Stands in a word for text that the shell builds at run time.
pub(super) const RUN_TIME: char = '\u{e000}';

#[derive(Debug, Clone, Default)]
pub(super) struct Word {
    pub text: String,
    pub source: String,
}

impl Word {
    pub(super) fn plain(text: &str) -> Word {
        Word {
            text: text.to_owned(),
            source: text.to_owned(),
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
    /// The name of the function that the call stands in.
    pub function: String,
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
    /// The words that the text gives `$name`, or as `@name` the `"$@"` of a function; none when it does not give them all.
    pub given: HashMap<String, Option<Vec<Vec<Word>>>>,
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
                let mut values = children(node);
                values.retain(|part| LITERALS.contains(&part.kind()));
                if values.is_empty() {
                    self.assigns(node.child(1), None);
                }
                for value in values {
                    self.assigns(node.child(1), Some(value));
                }
            }
            "variable_assignment" => {
                if node.parent().is_none_or(|above| above.kind() != "command") {
                    let whole = node.child(1).is_some_and(|part| part.kind() == "=");
                    self.assigns(node.child(0), node.child(2).filter(|_| whole));
                    let assignment = self.assignment(node);
                    self.reading.kept.push(assignment);
                }
            }
            "declaration_command" => {
                for part in children(node)
                    .into_iter()
                    .filter(|part| LITERALS.contains(&part.kind()))
                {
                    let word = self.word(part);
                    self.reading.kept.push(word);
                }
            }
            "heredoc_redirect" => self.backticks(node),
            _ if node.is_error() => self.unread(node),
            _ => {}
        }
    }

    fn gives(&mut self, name: String, words: Option<Vec<Word>>) {
        let known = self.reading.given.entry(name);
        let known = known.or_insert_with(|| Some(Vec::new()));
        match (known.as_mut(), words) {
            (Some(known), Some(words)) => known.push(words),
            _ => *known = None,
        }
    }

    fn assigns(&mut self, name: Option<Node<'_>>, value: Option<Node<'_>>) {
        let value = value.map(|value| self.word(value).text);
        let literal = value.filter(|text| !text.contains([RUN_TIME, '*', '?', '[', '{']));
        let words = literal.map(|text| text.split_whitespace().map(Word::plain).collect());
        let name = name.map_or_else(String::new, |name| self.word(name).text);
        self.gives(name, words);
    }

    fn command(&mut self, node: Node<'_>) {
        let mut call = Call::default();
        let mut at = node.start_byte();
        let mut torn = false;
        for part in children(node) {
            self.dropped(at, part.start_byte(), &mut call);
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
                _ => call.words.push(self.word(part)),
            }
        }
        if let Some(added) = self.added.remove(&node.id()) {
            call.words.extend(added.words);
            call.input.extend(added.input);
        }
        let mut above = node.parent();
        while let Some(outer) = above.filter(|outer| outer.kind() != "function_definition") {
            above = outer.parent();
        }
        let name = above.and_then(|function| function.child_by_field_name("name"));
        call.function = name.map_or_else(String::new, |name| self.word(name).text);
        let mut words = call.words.iter().cloned();
        let first = words.next().unwrap_or_default().text;
        match &*first {
            "read" | "mapfile" | "readarray" | "getopts" | "printf" => {
                words.for_each(|word| self.gives(word.text, None));
            }
            "shift" | "set" => self.gives(format!("@{}", call.function), None),
            _ => self.gives(format!("@{first}"), Some(words.collect())),
        }
        self.reading.calls.push(call);
    }

    fn redirected(&mut self, node: Node<'_>) {
        let mut added = Call::default();
        let mut body = None;
        let mut at = node.start_byte();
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
        let mut word = Word {
            text: String::new(),
            source: self.slice(node.start_byte(), node.end_byte()).to_owned(),
        };
        for part in children(node) {
            word.text.push_str(&self.word(part).text);
        }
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
        let text = match node.kind() {
            "word" | "variable_name" | "subscript" => unescaped(source, None),
            "raw_string" => within(source, "'", "'").to_owned(),
            "ansi_c_string" => ansi(within(source, "$'", "'")),
            "string" => self.joined(node, Some("\"$`\\")),
            "heredoc_body" => self.joined(node, Some("$`\\")),
            "translated_string" | "command_name" | "concatenation" => self.joined(node, None),
            "number" if node.child_count() == 0 => source.to_owned(),
            "simple_expansion"
            | "expansion"
            | "command_substitution"
            | "process_substitution"
            | "arithmetic_expansion"
            | "brace_expression"
            | "array"
            | "number" => RUN_TIME.to_string(),
            "``" => String::new(),
            _ => source.to_owned(),
        };
        Word {
            text,
            source: source.to_owned(),
        }
    }

    /// The parts of a word, with the text between them that the grammar gives no node.
    fn joined(&self, node: Node<'_>, quoted: Option<&str>) -> String {
        let mut text = String::new();
        let mut at = node.start_byte();
        for part in children(node) {
            text.push_str(&unescaped(self.slice(at, part.start_byte()), quoted));
            match part.kind() {
                "\"" => {}
                "$" if node.kind() == "translated_string" => {}
                "string_content" | "heredoc_content" => {
                    text.push_str(&unescaped(
                        self.slice(part.start_byte(), part.end_byte()),
                        quoted,
                    ));
                }
                _ => text.push_str(&self.word(part).text),
            }
            at = part.end_byte();
        }
        text.push_str(&unescaped(self.slice(at, node.end_byte()), quoted));
        text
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
