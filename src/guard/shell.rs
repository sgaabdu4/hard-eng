use super::program;
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use tree_sitter::Node;

/// Stands in a word for text that the shell builds at run time.
pub(crate) const RUN_TIME: char = '\u{e000}';
pub(super) const RUN_TEXT: &str = "\u{e000}";
/// Where the shell splits words when nothing changes `IFS`.
pub(super) const SPACE: &str = " \t\n";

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

    /// True when the word takes text from this variable.
    pub(super) fn holds(&self, variable: &str) -> bool {
        let holds = |part: &Part| matches!(part, Part::Variable { name, .. } if name == variable);
        self.parts.iter().any(holds)
    }

    /// The word with a value in the place of this variable.
    pub(super) fn filled(&self, variable: &str, value: &str) -> Word {
        if !self.holds(variable) {
            return self.clone();
        }
        let mut word = self.with(String::new());
        for part in &self.parts {
            let mut one = match part {
                Part::Text(text) => Word::plain(text),
                Part::Variable { name, .. } if name == variable => Word::plain(value),
                Part::Variable { .. } => Word::plain(RUN_TEXT),
            };
            if one.text == RUN_TEXT {
                one.parts.push(part.clone());
            }
            word.add(one);
        }
        word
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
    /// The words of each `echo` or `printf` that gives it a text through a pipe.
    pub piped: Rc<[Vec<Word>]>,
    /// The files that it reads through `<` or from `cat`.
    pub files: Vec<Word>,
    pub at: usize,
    /// Where the part ends that the shell reaches only when this `cd` has run.
    pub until: usize,
    /// How long `timeout` lets it run.
    pub limit: Option<Word>,
}

#[derive(Debug)]
pub(super) struct Loop {
    pub range: Range<usize>,
    pub rounds: Rounds,
}

/// A variable, or the clock, that the text compares with a number.
#[derive(Debug)]
pub(super) struct Compared {
    pub at: usize,
    pub name: String,
    pub sign: String,
    pub to: String,
}

/// The variable that Bash counts the seconds in.
pub(super) const CLOCK: &str = "SECONDS";

pub(super) fn is_clock(source: &str) -> bool {
    source.contains(CLOCK) || source.contains("date +%s")
}

#[derive(Debug)]
pub(super) enum Rounds {
    /// One for each word of the list that this variable takes.
    Listed(String, Vec<Word>),
    Open,
}

#[derive(Debug)]
pub(super) struct Assigned {
    pub name: String,
    pub at: usize,
    /// Where the shell comes only after this place.
    pub holds: Range<usize>,
    pub values: Vec<Word>,
}

#[derive(Debug, Default)]
pub(super) struct Reading {
    pub calls: Vec<Call>,
    /// `tee <target>` for each file that a redirect writes.
    pub writes: Vec<Call>,
    /// Assignments that stay for later commands.
    pub kept: Vec<Word>,
    pub unset_unknown: bool,
    /// Words in the parts that the grammar cannot read.
    pub unread: Vec<String>,
    /// Commands in backticks that the grammar leaves in the text of a here-document.
    pub quoted: Vec<String>,
    pub assigned: Vec<Assigned>,
    /// Variables that more than plain assignments set, `*` for all, and `@name` for the words of a function.
    pub unfollowed: HashSet<String>,
    pub functions: Vec<(Range<usize>, String)>,
    pub loops: Vec<Loop>,
    pub compared: Vec<Compared>,
    /// The parts that the shell does not wait for.
    pub background: Vec<Range<usize>>,
    /// The parts that a shell of their own runs.
    pub subshells: Vec<Range<usize>>,
    /// What `export` and `unset` say of `GH_REPO`, with the place.
    pub repositories: Vec<(usize, Word)>,
    /// Each later part of a pipeline, with what stands before it.
    pub pipes: Vec<(Range<usize>, Range<usize>)>,
    /// Where a declaration keeps a variable inside its function.
    pub locals: Vec<(Range<usize>, String)>,
    /// The declarations that write variables out, such as `export -p`.
    pub listings: Vec<Vec<Word>>,
}

impl Reading {
    /// The function around a place.
    pub(super) fn function(&self, at: usize) -> Option<&(Range<usize>, String)> {
        let mut functions = self.functions.iter();
        functions.rfind(|(range, _)| range.contains(&at))
    }

    /// The words that `echo` or `printf` gives the program at a place through a pipe.
    pub(super) fn piped(&self, at: usize) -> Rc<[Vec<Word>]> {
        let given = self.before(at, &["echo", "printf"]);
        given.map(|(words, _)| words.to_vec()).collect()
    }

    /// The files that `cat` gives the program at a place through a pipe.
    pub(super) fn poured(&self, at: usize) -> Vec<Word> {
        let given = self.before(at, &["cat"]);
        let named = |word: &&Word| !word.text.starts_with('-');
        given
            .flat_map(|(words, files)| words.iter().filter(named).chain(files))
            .cloned()
            .collect()
    }

    fn before(&self, at: usize, names: &[&str]) -> impl Iterator<Item = (&[Word], &[Word])> {
        let pipes = self
            .pipes
            .iter()
            .filter(move |(_, part)| part.contains(&at));
        pipes.flat_map(move |(before, _)| {
            self.calls.iter().filter_map(move |call| {
                let is_own = |word: &&Word| program(&word.text) == "command";
                let own = call.words.iter().take_while(is_own).count();
                let (first, words) = call.words.get(own..)?.split_first()?;
                let is_given = before.contains(&call.at) && names.contains(&program(&first.text));
                is_given.then_some((words, &*call.files))
            })
        })
    }

    pub(super) fn is_function(&self, name: &str) -> bool {
        self.functions.iter().any(|(_, function)| function == name)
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
    let mut nodes = Vec::new();
    while let Some(node) = open.pop() {
        nodes.push(node);
        if node.kind() == "function_definition" {
            let name = reader.named(node);
            reader.reading.functions.push((node.byte_range(), name));
        }
        let from = open.len();
        open.extend(children(node));
        open.get_mut(from..).unwrap_or_default().reverse();
    }
    nodes.into_iter().for_each(|node| reader.visit(node));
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

/// The list that the grammar puts in front of a pipe. The shell pipes only its last command.
fn listed(part: Node<'_>) -> Option<Node<'_>> {
    let inner = if part.kind() == "redirected_statement" {
        part.named_child(0)?
    } else {
        part
    };
    (inner.kind() == "list").then_some(inner)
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
            "pipeline" if is_first && listed(node).is_some() => {}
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

/// Whether a declaration names no variable to set and so writes variables out.
fn lists(parts: &[(bool, Word)]) -> bool {
    let mut words = parts.iter().map(|(_, word)| &*word.text);
    let command = words.next().unwrap_or_default();
    let rest: Vec<&str> = words.collect();
    let has = |letter: char| {
        let mut flags = rest.iter().filter(|word| word.starts_with('-'));
        flags.any(|flag| flag.contains(letter))
    };
    ["export", "declare", "typeset"].contains(&command)
        && !has('f')
        && !has('F')
        && (has('p') || rest.iter().all(|word| word.starts_with('-')))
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
            "&" => {
                let before = node.prev_named_sibling().map(|before| before.byte_range());
                self.reading.background.extend(before);
            }
            "subshell" | "command_substitution" | "process_substitution" => {
                self.reading.subshells.push(node.byte_range());
            }
            "pipeline" => {
                let piped = children(node).into_iter().filter(Node::is_named);
                let own = piped.map(|part| {
                    let list = listed(part);
                    let last = list.and_then(|list| children(list).pop());
                    last.unwrap_or(part)
                });
                self.reading
                    .subshells
                    .extend(own.map(|part| part.byte_range()));
                let parts = children(node).into_iter().filter(Node::is_named).skip(1);
                let pipes =
                    parts.map(|part| (node.start_byte()..part.start_byte(), part.byte_range()));
                self.reading.pipes.extend(pipes);
            }
            "command" => self.command(node),
            "redirected_statement" => self.redirected(node),
            "function_definition" => {
                for part in children(node) {
                    if part.kind() == "file_redirect" {
                        self.redirect(part, &mut Call::default());
                    }
                }
            }
            "for_statement" => {
                let mut parts = children(node);
                let is_list = node.child(0).is_some_and(|word| word.kind() == "for")
                    && parts.iter().any(|part| part.kind() == "in");
                parts.retain(|part| LITERALS.contains(&part.kind()));
                let values = parts.into_iter().map(|part| {
                    let word = self.word(part);
                    let is_plain = !word.text.contains(['*', '?', '[', '{', RUN_TIME]);
                    let text = if is_plain { &word.text } else { RUN_TEXT };
                    word.with(text.to_owned())
                });
                let values: Option<Vec<Word>> = is_list.then(|| values.collect());
                let listed = values
                    .clone()
                    .unwrap_or_else(|| vec![Word::plain(RUN_TEXT)]);
                let name = node.child(1).map(|name| self.word(name).text);
                self.reading.loops.push(Loop {
                    range: node.byte_range(),
                    rounds: Rounds::Listed(name.unwrap_or_default(), listed),
                });
                self.assign(node.child(1), node.child(1), values);
            }
            "while_statement" => {
                let mut first = node.child_by_field_name("condition");
                while let Some(list) = first.filter(|first| first.kind() == "list") {
                    first = list.child(0);
                }
                let rounds = if first.is_some_and(|first| self.named(first) == "read") {
                    Rounds::Listed(String::new(), vec![Word::plain(RUN_TEXT)])
                } else {
                    Rounds::Open
                };
                self.reading.loops.push(Loop {
                    range: node.byte_range(),
                    rounds,
                });
            }
            "c_style_for_statement" => self.reading.loops.push(Loop {
                range: node.byte_range(),
                rounds: Rounds::Open,
            }),
            "expansion" | "binary_expression" | "unary_expression" | "postfix_expression" => {
                let sets = |sign: &Node<'_>| {
                    let sign = sign.kind();
                    let compares = ["==", "!=", "<=", ">="].contains(&sign);
                    sign.ends_with('=') && !compares || ["++", "--"].contains(&sign)
                };
                let parts = children(node);
                let name = parts.iter().find(|part| part.is_named()).copied();
                let is_name =
                    |name: &Node<'_>| ["variable_name", "word", "subscript"].contains(&name.kind());
                if parts.iter().any(sets) {
                    let name = name.filter(is_name);
                    self.assign(name, None, None);
                    self.counted(name, node);
                }
                if let [left, sign, right] = &*parts {
                    self.compare(*left, *sign, *right);
                }
            }
            "variable_assignment" => {
                let front = node.parent().filter(|above| above.kind() == "command");
                let program = front.map(|command| self.named(command));
                if program.is_none_or(|name| self.reading.is_function(&name)) {
                    let is_plain = node.child(1).is_some_and(|sign| sign.kind() == "=");
                    let value = node.child(2).map(|value| self.word(value));
                    let values = is_plain.then(|| vec![value.unwrap_or_default()]);
                    self.assign(node.child(0), Some(node), values);
                }
                if front.is_none() {
                    let assignment = self.assignment(node);
                    self.reading.kept.push(assignment);
                }
            }
            "declaration_command" => {
                let parts = self.glued(node);
                if lists(&parts) {
                    let words = parts.iter().map(|(_, word)| word.clone()).collect();
                    self.reading.listings.push(words);
                }
                let shapes = |word: &Word| {
                    word.text.starts_with('-') && !["-r", "-x", "-g"].contains(&&*word.text)
                };
                let changes = parts.iter().any(|(_, word)| shapes(word));
                let leaves =
                    |(_, word): &(bool, Word)| ["export", "readonly", "-g"].contains(&&*word.text);
                let function = self.reading.function(node.start_byte());
                if let Some(function) = function.filter(|_| !parts.iter().any(leaves)) {
                    let range = node.start_byte()..function.0.end;
                    let names = parts.iter().map(|(_, word)| start(&word.text).to_owned());
                    let names = names.map(|name| (range.clone(), name));
                    self.reading.locals.extend(names);
                }
                let is_export = parts.iter().any(|(_, word)| word.text == "export");
                for (is_word, word) in parts {
                    if is_export && word.text.starts_with("GH_REPO=") {
                        let at = node.start_byte();
                        self.reading.repositories.push((at, word.clone()));
                    }
                    if changes || is_word && word.text.contains('=') {
                        self.unfollow(&word.text);
                    }
                    if is_word {
                        self.reading.kept.push(word);
                    }
                }
            }
            "unset_command" => {
                for (_, word) in self.glued(node) {
                    if word.text == "GH_REPO" {
                        let gone = Word::plain("GH_REPO=");
                        self.reading.repositories.push((node.start_byte(), gone));
                    }
                    let usual = (word.text == "IFS").then(|| vec![Word::plain(SPACE)]);
                    self.reading.unset_unknown |= !word.is_known() || word.text.contains('{');
                    if word.is_known() {
                        self.assign_named(word.text, Some(node), usual);
                    }
                }
            }
            "heredoc_redirect" => self.backticks(node),
            _ if node.is_error() => self.unread(node),
            _ => {}
        }
    }

    /// Notes the values that a variable gets at a place; none when the text does not give them.
    fn assign(&mut self, name: Option<Node<'_>>, at: Option<Node<'_>>, values: Option<Vec<Word>>) {
        let name = name.map_or_else(String::new, |name| self.word(name).text);
        self.assign_named(name, at, values);
    }

    fn assign_named(&mut self, name: String, at: Option<Node<'_>>, values: Option<Vec<Word>>) {
        match (at, values) {
            (Some(at), Some(values)) if !name.contains('[') => {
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

    /// The words of a builtin, where the grammar splits one word at a quote, and whether each is one.
    fn glued(&self, node: Node<'_>) -> Vec<(bool, Word)> {
        let mut found: Vec<(bool, Word)> = Vec::new();
        let (mut from, mut to) = (0, None);
        for part in children(node) {
            let is_word = LITERALS.contains(&part.kind());
            let word = self.word(part);
            match found.last_mut() {
                Some((was_word, last)) if to == Some(part.start_byte()) => {
                    let mut whole = Word::default();
                    whole.add(std::mem::take(last));
                    whole.add(word);
                    whole.source = self.slice(from, part.end_byte()).to_owned();
                    *last = whole;
                    *was_word |= is_word;
                }
                _ => {
                    from = part.start_byte();
                    found.push((is_word, word));
                }
            }
            to = Some(part.end_byte());
        }
        found
    }

    /// Takes the name at the start of `text`, or each name when that one is not known.
    fn unfollow(&mut self, text: &str) {
        let name = start(text);
        let name = if name.contains(RUN_TIME) { "*" } else { name };
        self.reading.unfollowed.insert(name.to_owned());
    }

    /// Notes the variables that a command of the shell sets.
    fn sets(&mut self, node: Node<'_>, words: &[Word]) {
        let starts = |word: &&Word| ["builtin", "command"].contains(&&*word.text);
        let mut words = words.iter().skip_while(starts);
        match words.next().map(|first| &*first.text) {
            Some("printf") => {
                let first = words.next().map_or("", |word| &*word.text);
                let name = match first.strip_prefix("-v") {
                    Some("") => words.next().map(|word| &*word.text),
                    attached => attached,
                };
                name.into_iter().for_each(|name| self.unfollow(name));
            }
            Some("read" | "mapfile" | "readarray" | "getopts" | "let" | "eval" | "wait") => {
                let words = words.filter(|word| word.is_known());
                words.for_each(|word| self.unfollow(&word.text));
            }
            Some("shift" | "set") => {
                let function = self.reading.function(node.start_byte());
                let name = format!("@{}", function.map_or("", |(_, name)| name));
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
        let parts = children(node);
        if let [name, left, sign, right] = parts[..]
            && self.slice(name.start_byte(), name.end_byte()) == "test"
        {
            self.compare(left, sign, right);
        }
        for part in parts {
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
            call.files.extend(added.files);
        }
        let is_front = |word: &&Word| ["builtin", "command"].contains(&&*word.text);
        let first = call.words.iter().find(|word| !is_front(word));
        if first.is_some_and(|first| first.text == "cd") {
            call.until = holds_until(node);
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
    fn redirect(&mut self, node: Node<'_>, call: &mut Call) {
        let has = |sign: &str| children(node).iter().any(|part| part.kind() == sign);
        let is_output = children(node).iter().any(|part| part.kind().contains('>'));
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
                    let word = self.word(part);
                    if targets > 1 {
                        call.words.push(word);
                    } else if is_output {
                        self.reading.writes.push(Call {
                            words: vec![Word::plain("tee"), word],
                            at: node.start_byte(),
                            ..Call::default()
                        });
                    } else if has("<") {
                        call.files.push(word);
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

    fn compare(&mut self, left: Node<'_>, sign: Node<'_>, right: Node<'_>) {
        let signs = [
            "-lt", "-le", "-gt", "-ge", "-eq", "-ne", "<", "<=", ">", ">=", "=", "==", "!=",
        ];
        let sign = self.slice(sign.start_byte(), sign.end_byte());
        let left = self.slice(left.start_byte(), left.end_byte());
        let name = left.trim_matches(['"', '$', '{', '}', '(', ')', '+', '-', ' ']);
        let name = if is_clock(left) { CLOCK } else { name };
        let is_name = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if is_name && !name.is_empty() && signs.contains(&sign) {
            self.reading.compared.push(Compared {
                at: right.start_byte(),
                name: name.to_owned(),
                sign: sign.to_owned(),
                to: self.slice(right.start_byte(), right.end_byte()).to_owned(),
            });
        }
    }

    /// Notes what arithmetic such as `((n++))` or `((n = 5))` does with a variable.
    fn counted(&mut self, name: Option<Node<'_>>, node: Node<'_>) {
        let source = self.slice(node.start_byte(), node.end_byte());
        let Some(name) = name.map(|name| self.word(name).text) else {
            return;
        };
        let given = source
            .split_once('=')
            .map(|(set, given)| (set.trim(), given.trim()));
        let given = given.filter(|(set, given)| *set == name && given.parse::<f64>().is_ok());
        let value = given.map_or_else(|| format!("$(({source}))"), |(_, given)| given.to_owned());
        self.reading.assigned.push(Assigned {
            name,
            at: node.start_byte(),
            holds: 0..0,
            values: vec![Word::plain(&value)],
        });
    }

    fn named(&self, node: Node<'_>) -> String {
        let name = node.child_by_field_name("name");
        name.map_or_else(String::new, |name| self.word(name).text)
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

/// The name that a word of an assignment starts with.
fn start(text: &str) -> &str {
    text.split(['=', '[', '+', '-']).next().unwrap_or_default()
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
