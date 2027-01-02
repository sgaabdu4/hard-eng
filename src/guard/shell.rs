use super::braces::{self, Sign};
use super::program;
use crate::code::all_children;
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::{Deref, Range};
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

    /// One word of both, as the shell reads them without a space.
    pub(super) fn followed_by(&self, next: &Word) -> Word {
        let mut word = self.clone();
        word.add(next.clone());
        word.source.push_str(&next.source);
        word
    }

    pub(super) fn is_known(&self) -> bool {
        !self.text.contains(RUN_TIME)
    }

    pub(super) fn is_all_run_time(&self) -> bool {
        !self.text.is_empty() && self.text.chars().all(|c| c == RUN_TIME)
    }
}

/// The first items of a list that the later commands of a pipe share, because a copy for each costs the square of its length.
#[derive(Debug, Clone)]
pub(super) struct Shared<T> {
    all: Rc<[T]>,
    count: usize,
}

impl<T> Default for Shared<T> {
    fn default() -> Self {
        Vec::new().into()
    }
}

impl<T> From<Vec<T>> for Shared<T> {
    fn from(all: Vec<T>) -> Self {
        Shared {
            count: all.len(),
            all: all.into(),
        }
    }
}

impl<T> Deref for Shared<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.all.get(..self.count).unwrap_or_default()
    }
}

/// What the commands of one pipe give, each item with the place of its command.
#[derive(Debug)]
struct Given<T> {
    places: Vec<usize>,
    all: Rc<[T]>,
}

/// By the start of a pipe.
type ByPipe<T> = RefCell<HashMap<usize, Given<T>>>;

#[derive(Debug, Clone, Default)]
pub(super) struct Call {
    pub assignments: Vec<Word>,
    pub words: Vec<Word>,
    pub input: Vec<Word>,
    /// The words of each `echo` or `printf` that gives it a text through a pipe.
    pub piped: Shared<Vec<Word>>,
    /// The files that it reads through `<`.
    pub files: Vec<Word>,
    /// The files that it reads from `cat`.
    pub poured: Shared<Word>,
    pub at: usize,
    /// For a write: the part of the text whose output it takes; after `exec`, all that follows.
    pub of: Option<Range<usize>>,
    /// For a write: the output it takes, 1 unless the redirect names another.
    pub descriptor: u32,
    /// Where the braces begin whose whole output a redirect takes.
    pub group: Option<usize>,
    /// Where the part ends that the shell reaches only when this `cd` has run.
    pub until: usize,
    /// From where the shell goes on also when this `cd` has failed.
    pub goes_on: usize,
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
    /// `tee /dev/fd/<n>` for each redirect that joins the output to another one, as `>&2` does.
    pub joined: Vec<Call>,
    /// Assignments that stay for later commands.
    pub kept: Vec<Word>,
    pub unset_unknown: bool,
    /// Words in the parts that the grammar cannot read.
    pub unread: Vec<String>,
    /// Commands in backticks that the grammar leaves in the text of a here-document.
    pub quoted: Vec<String>,
    pub assigned: Vec<Assigned>,
    /// Where a `[` or `[[` test stands.
    pub tests: Vec<usize>,
    /// Variables that more than plain assignments set, `*` for all, and `@name` for the words of a function.
    pub unfollowed: HashSet<String>,
    pub functions: Vec<(Range<usize>, String)>,
    pub loops: Vec<Loop>,
    pub compared: Vec<Compared>,
    /// The parts that the shell does not wait for.
    pub background: Vec<Range<usize>>,
    /// The parts that a shell of their own runs.
    pub subshells: Vec<Range<usize>>,
    /// The parts whose output the shell puts into a word.
    pub substituted: Vec<Range<usize>>,
    /// The parts whose output goes to the program around them as a file, as in `<(...)`.
    pub fed: Vec<Range<usize>>,
    /// What `export` and `unset` say of `GH_REPO`, with the place.
    pub repositories: Vec<(usize, Word)>,
    /// Each later part of a pipeline, with what stands before it.
    pub pipes: Vec<(Range<usize>, Range<usize>)>,
    /// What the shell really pipes: each part of a pipeline but the last, of a list before it
    /// only the last.
    pub piped: Vec<Range<usize>>,
    /// Where a declaration keeps a variable inside its function.
    pub locals: Vec<(Range<usize>, String)>,
    /// The declarations that write variables out, such as `export -p`.
    pub listings: Vec<Vec<Word>>,
    printed: ByPipe<Vec<Word>>,
    shown: ByPipe<Word>,
}

impl Reading {
    /// The function around a place.
    pub(super) fn function(&self, at: usize) -> Option<&(Range<usize>, String)> {
        let mut functions = self.functions.iter();
        functions.rfind(|(range, _)| range.contains(&at))
    }

    /// The words that `echo` or `printf` gives the program at a place through a pipe.
    pub(super) fn piped(&self, at: usize) -> Shared<Vec<Word>> {
        self.given_by_pipe(
            at,
            &self.printed,
            &["echo", "printf", "cat"],
            |words, call| {
                let is_cat = call.words.iter().any(|word| program(&word.text) == "cat");
                let given = if is_cat { &call.input } else { words };
                Some(given.to_vec())
                    .filter(|given| !given.is_empty())
                    .into_iter()
                    .collect()
            },
        )
    }

    /// The files that `cat` gives the program at a place through a pipe.
    pub(super) fn poured(&self, at: usize) -> Shared<Word> {
        self.given_by_pipe(at, &self.shown, &["cat"], |words, call| {
            let named = |word: &&Word| !word.text.starts_with('-');
            words
                .iter()
                .filter(named)
                .chain(&call.files)
                .cloned()
                .collect()
        })
    }

    fn given_by_pipe<T: Clone>(
        &self,
        at: usize,
        by_pipe: &ByPipe<T>,
        names: &[&str],
        take: fn(&[Word], &Call) -> Vec<T>,
    ) -> Shared<T> {
        let collect = |range: &Range<usize>| {
            let mut found = Vec::new();
            for call in self.calls.iter().filter(|call| range.contains(&call.at)) {
                let is_own = |word: &&Word| program(&word.text) == "command";
                let own = call.words.iter().take_while(is_own).count();
                let words = call.words.get(own..).and_then(<[Word]>::split_first);
                let words = words.filter(|(first, _)| names.contains(&program(&first.text)));
                let taken = words.map(|(_, words)| take(words, call));
                found.extend(taken.into_iter().flatten().map(|one| (call.at, one)));
            }
            found.sort_by_key(|(at, _)| *at);
            found
        };
        let mut pipes = self.pipes.iter().filter(|(_, part)| part.contains(&at));
        let Some((before, _)) = pipes.next() else {
            return Shared::default();
        };
        let others: Vec<_> = pipes.collect();
        if !others.is_empty() {
            let all = std::iter::once(before).chain(others.into_iter().map(|(before, _)| before));
            let all = all.flat_map(collect).map(|(_, one)| one);
            return all.collect::<Vec<T>>().into();
        }
        let mut by_pipe = by_pipe.borrow_mut();
        let given = by_pipe.entry(before.start).or_insert_with(|| {
            let same = self.pipes.iter().map(|(before, _)| before);
            let ends = same.filter(|one| one.start == before.start);
            let end = ends.map(|one| one.end).max().unwrap_or(before.end);
            let (places, all): (Vec<_>, Vec<_>) = collect(&(before.start..end)).into_iter().unzip();
            Given {
                places,
                all: all.into(),
            }
        });
        Shared {
            all: Rc::clone(&given.all),
            count: given.places.partition_point(|place| *place < before.end),
        }
    }

    /// The shells that can read what the command at a place gives through a pipe.
    pub(super) fn shells_after(&self, at: usize, shells: &[&str]) -> Vec<&Call> {
        let is_shell = |call: &&Call| {
            let first = call.words.first();
            first.is_some_and(|first| shells.contains(&program(&first.text)))
        };
        let shells: Vec<_> = self.calls.iter().filter(is_shell).collect();
        if shells.is_empty() {
            return shells;
        }
        let parts = self.pipes.iter().filter(|(before, _)| before.contains(&at));
        let parts: Vec<_> = parts.map(|(_, part)| part).collect();
        let is_after = |call: &&Call| parts.iter().any(|part| part.contains(&call.at));
        shells.into_iter().filter(is_after).collect()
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

/// The text with each word in one piece that a backslash splits over two lines, when there is one.
/// The grammar keeps the halves.
pub(super) fn joined(source: &str) -> Option<String> {
    let mut text = String::new();
    let mut lines = source.split_inclusive('\n').peekable();
    let mut is_changed = false;
    while let Some(line) = lines.next() {
        let start = line.strip_suffix("\\\n");
        // Two backslashes stand for one, and join nothing.
        let signs = |start: &str| start.len() - start.trim_end_matches('\\').len();
        let is_open = |start: &&str| {
            !start.is_empty() && !start.ends_with([' ', '\t']) && signs(start) % 2 == 0
        };
        let goes_on = |next: &&str| !next.starts_with([' ', '\t', '\n']);
        match start
            .filter(is_open)
            .filter(|_| lines.peek().is_some_and(goes_on))
        {
            Some(start) => {
                text.push_str(start);
                is_changed = true;
            }
            None => text.push_str(line),
        }
    }
    is_changed.then_some(text)
}

/// The text with each name in braces, when the grammar tears a word such as `$a/$b/c` in two at a bare sign.
/// It keeps a word with braces whole.
pub(super) fn whole(source: &str) -> Option<String> {
    if source.matches('$').count() < 2 {
        return None;
    }
    let doc = StrDoc::try_new(source, SupportLang::Bash).ok()?;
    // To ask a node for the one above it costs a walk from the root.
    let mut open = vec![(doc.tree.root_node(), "")];
    let mut names = Vec::new();
    let mut is_torn = false;
    while let Some((node, above)) = open.pop() {
        let from = node.end_byte();
        match node.kind() {
            "$" if above == "concatenation" => {
                let length = name_length(source.get(from..)?);
                is_torn |= length > 0;
                names.extend((length > 0).then(|| from..from + length));
            }
            "simple_expansion" if above == "concatenation" => {
                names.push(node.start_byte() + 1..from);
            }
            _ => {}
        }
        open.extend(
            all_children(node)
                .into_iter()
                .map(|next| (next, node.kind())),
        );
    }
    names.sort_by_key(|name| name.start);
    let mut text = String::new();
    let mut at = 0;
    for name in names {
        let before = source.get(at..name.start)?;
        at = name.end;
        text.extend([before, "{", source.get(name)?, "}"]);
    }
    text.push_str(source.get(at..)?);
    is_torn.then_some(text)
}

/// How many bytes at the start of a text are the name of a variable.
fn name_length(text: &str) -> usize {
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if text.starts_with(|c: char| c.is_ascii_digit()) {
        return 1;
    }
    text.find(|c| !is_part(c)).unwrap_or(text.len())
}

/// Where a text of the form `$'...'` ends, when its first byte stands at `from`.
fn ansi_end(source: &str, from: usize) -> Option<usize> {
    let mut signs = source.get(from..)?.char_indices().skip(2);
    while let Some((at, sign)) = signs.next() {
        match sign {
            '\\' => {
                signs.next();
            }
            '\'' => return Some(from + at + 1),
            _ => {}
        }
    }
    None
}

/// The first text of the form `$'...'` that the grammar reads past its end, as the shell reads it.
/// The grammar takes the last sign of `$'\\'` for one of the text.
fn past_its_end(doc: &StrDoc<SupportLang>, source: &str) -> Option<Range<usize>> {
    let mut open = vec![doc.tree.root_node()];
    while let Some(node) = open.pop() {
        if node.kind() == "ansi_c_string"
            && let Some(end) = ansi_end(source, node.start_byte())
            && end < node.end_byte()
        {
            return Some(node.start_byte()..end);
        }
        open.extend(all_children(node).into_iter().rev());
    }
    None
}

/// The most texts of the form `$'...'` that are written in another way for the grammar.
const MOST_REWRITTEN: usize = 100;

pub(super) fn read(source: &str) -> Result<Reading, String> {
    let mut source = readable(source);
    let mut doc = StrDoc::try_new(&source, SupportLang::Bash)?;
    let may_be_misread = source.contains("$'") && source.contains("\\\\'");
    let mut rounds = 0;
    while may_be_misread && let Some(range) = past_its_end(&doc, &source) {
        if rounds == MOST_REWRITTEN {
            return Err("it holds too many texts of the form $'...'".into());
        }
        rounds += 1;
        let text = source.get(range.clone()).unwrap_or_default();
        let text = text.replace("\\\\", "\\x5c");
        source.replace_range(range, &text);
        doc = StrDoc::try_new(&source, SupportLang::Bash)?;
    }
    let source = source.as_str();
    let mut reader = Reader {
        source,
        reading: Reading::default(),
        added: HashMap::new(),
        zeros: HashSet::new(),
        left: Cell::new(Some(braces::MOST_WORDS)),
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
        open.extend(all_children(node));
        open.get_mut(from..).unwrap_or_default().reverse();
    }
    nodes.into_iter().for_each(|node| reader.visit(node));
    if reader.left.get().is_none() {
        return Err("its lists in braces make too many words".into());
    }
    Ok(reader.reading)
}

/// True for a text that is one command of two words and nothing else.
pub(crate) fn is_pair(source: &str) -> bool {
    let doc = StrDoc::try_new(source, SupportLang::Bash);
    doc.is_ok_and(|doc| {
        let parts = all_children(doc.tree.root_node());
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

/// The end of the part that the shell passes over when `node` has failed.
fn goes_on_from(mut node: Node<'_>) -> usize {
    while let Some(above) = node.parent() {
        let sign = above.child(1).map(|sign| sign.kind().to_string());
        let is_first = above.named_child(0) == Some(node);
        match above.kind() {
            "list" if sign.as_deref() == Some("&&") || !is_first => {}
            "redirected_statement" => {}
            "while_statement" | "negated_command" => return 0,
            "if_statement" if is_first => {
                let mut parts = std::iter::successors(Some(node), Node::next_sibling);
                let other = parts.find(|part| part.kind() == "else_clause");
                return other.map_or(above.end_byte(), |other| other.start_byte());
            }
            _ => break,
        }
        node = above;
    }
    node.end_byte()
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

struct Reader<'s> {
    source: &'s str,
    reading: Reading,
    added: HashMap<usize, Call>,
    /// Where a redirect stands whose lone `0` before it is no word of the command.
    zeros: HashSet<usize>,
    /// How many words the lists in braces may still make; none after more than that.
    left: Cell<Option<usize>>,
}

impl Reader<'_> {
    fn visit(&mut self, node: Node<'_>) {
        match node.kind() {
            "&" => {
                let before = node.prev_named_sibling().map(|before| before.byte_range());
                self.reading.background.extend(before);
            }
            "subshell" => self.reading.subshells.push(node.byte_range()),
            "command_substitution" => {
                self.reading.subshells.push(node.byte_range());
                self.reading.substituted.push(node.byte_range());
            }
            "process_substitution" => {
                self.reading.subshells.push(node.byte_range());
                self.reading.fed.push(node.byte_range());
            }
            "pipeline" => {
                let piped = all_children(node).into_iter().filter(Node::is_named);
                let own: Vec<Range<usize>> = piped
                    .map(|part| {
                        let list = listed(part);
                        let last = list.and_then(|list| all_children(list).pop());
                        last.unwrap_or(part).byte_range()
                    })
                    .collect();
                self.reading.subshells.extend(own.iter().cloned());
                // The last part writes where the pipeline writes.
                let before_last = own.len().saturating_sub(1);
                self.reading.piped.extend(own.into_iter().take(before_last));
                let parts = all_children(node)
                    .into_iter()
                    .filter(Node::is_named)
                    .skip(1);
                let pipes =
                    parts.map(|part| (node.start_byte()..part.start_byte(), part.byte_range()));
                self.reading.pipes.extend(pipes);
            }
            "command" => self.command(node),
            "test_command" => self.reading.tests.push(node.start_byte()),
            "redirected_statement" => self.redirected(node),
            "function_definition" => {
                for part in all_children(node) {
                    if part.kind() == "file_redirect" {
                        self.redirect(part, &mut Call::default());
                    }
                }
            }
            "for_statement" => {
                let mut parts = all_children(node);
                let is_list = node.child(0).is_some_and(|word| word.kind() == "for")
                    && parts.iter().any(|part| part.kind() == "in");
                parts.retain(|part| LITERALS.contains(&part.kind()));
                let values = parts.into_iter().flat_map(|part| {
                    let words = self.words(part);
                    let is_list = words.len() != 1;
                    words
                        .into_iter()
                        .chain(is_list.then(|| Word::plain(RUN_TEXT)))
                });
                let values = values.map(|word| {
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
                let parts = all_children(node);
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
            "heredoc_redirect" => {
                self.backticks(node);
                // The grammar puts the rest of a pipe behind `<<EOF` into the redirect.
                let rest = all_children(node).into_iter();
                let rest = rest.filter(|part| part.kind() == "pipeline");
                let from = node
                    .parent()
                    .map_or(node.start_byte(), |all| all.start_byte());
                let pipes = rest.map(|part| (from..part.start_byte(), part.byte_range()));
                self.reading.pipes.extend(pipes);
            }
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
        for part in all_children(node) {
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
        let parts = all_children(node);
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
                _ if self.zeros.contains(&part.end_byte()) => {}
                _ => {
                    // The grammar makes two words of `$a:$b-$c`.
                    let last = call.words.pop_if(|_| is_torn_off);
                    // The grammar keeps the sign of `$"text"` apart.
                    let last = last.filter(|last| last.source != "$" || part.kind() != "string");
                    match last.map(|last| last.with(format!("{}{RUN_TIME}", last.text))) {
                        Some(whole) => call.words.push(whole),
                        None => call.words.extend(self.words(part)),
                    }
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
            call.goes_on = goes_on_from(node);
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
        for part in all_children(node) {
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
            let Some(next) = all_children(last).into_iter().rfind(|part| part.is_named()) else {
                break;
            };
            last = next;
        }
        self.added.insert(last.id(), added);
    }

    fn backticks(&mut self, node: Node<'_>) {
        let parts = all_children(node);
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
        for part in all_children(*body) {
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
        let has = |sign: &str| all_children(node).iter().any(|part| part.kind() == sign);
        let is_output = all_children(node)
            .iter()
            .any(|part| part.kind().contains('>'));
        // A redirect before the name of a command belongs to that command, and the shell does it
        // before those after the name.
        // A redirect after a here-document stands inside it; one after a function's body is
        // taken as the function's.
        let mut parent = node.parent();
        while let Some(inner) = parent.filter(|one| one.kind().ends_with("doc_redirect")) {
            parent = inner.parent();
        }
        let mut around = parent.and_then(|parent| {
            if ["command", "function_definition"].contains(&parent.kind()) {
                Some(parent)
            } else {
                parent.named_child(0)
            }
        });
        // A redirect after `a && b` or `a | b` takes only the output of `b`.
        while let Some(list) = around.filter(|one| ["list", "pipeline"].contains(&one.kind())) {
            let last = u32::try_from(list.named_child_count().saturating_sub(1)).unwrap_or(0);
            around = list.named_child(last);
        }
        let is_group = |one: &Node<'_>| ["compound_statement", "subshell"].contains(&one.kind());
        let group = around.filter(is_group).map(|one| one.start_byte());
        let of = around.map(|one| one.byte_range());
        // The number before the sign, read from the text: the grammar splits `01>`.
        let text = self.slice(node.start_byte(), node.end_byte());
        let lead = text.split(['<', '>', '&']).next().unwrap_or_default();
        let descriptor = (!lead.is_empty() && lead.chars().all(|c| c.is_ascii_digit()))
            .then(|| lead.parse().unwrap_or(u32::MAX));
        // `{name}>file` opens a new output, which the grammar reads as a word before `>file`; it
        // reads a lone `0>` as `$0` and `>`.
        let before = self.slice(node.start_byte().saturating_sub(2), node.start_byte());
        let is_named = self.is_named_output(node.start_byte());
        // The `0` stands alone only after the start, a space or one of `;&|(`.
        // or the `)` that closes a subshell.
        let is_after_subshell = before.starts_with(')')
            && node
                .parent()
                .and_then(|parent| parent.named_child(0))
                .is_some_and(|body| body.kind() == "subshell");
        let is_input = before.ends_with('0')
            && (before.len() < 2
                || before.starts_with(|c: char| c.is_whitespace() || ";&|(".contains(c))
                || is_after_subshell)
            && descriptor.is_none();
        // That `0` is no word of the command, as in `cat 0<file`.
        if is_input {
            self.zeros.insert(node.start_byte());
            call.words.pop_if(|word| word.text == "0");
        }
        // Nor is the `{name}` of a new output.
        if is_named {
            self.zeros.insert(node.start_byte());
            call.words
                .pop_if(|word| word.text.starts_with('{') && word.text.ends_with('}'));
        }
        let descriptor = match (is_named, is_input) {
            (true, _) => u32::MAX,
            (_, true) => 0,
            _ => descriptor.unwrap_or(u32::from(is_output)),
        };
        // `>&-` closes the output and `<>`, which the grammar cannot read, opens a file: neither
        // leaves it on the log.
        let is_closed = has(">&-") || has("<&-") || has("ERROR");
        if is_closed {
            self.reading.joined.push(Call {
                words: vec![Word::plain("tee"), Word::plain("/dev/fd/-")],
                at: node.start_byte(),
                group,
                of: of.clone(),
                descriptor,
                ..Call::default()
            });
        }
        let mut targets = 0;
        if self.loose_line(node, call) {
            return;
        }
        for part in all_children(node) {
            match part.kind() {
                "file_redirect" => self.redirect(part, call),
                "heredoc_body" => call.input.push(self.word(part)),
                kind if !LITERALS.contains(&kind) => {}
                _ if node.kind() == "herestring_redirect" => call.input.push(self.word(part)),
                _ if node.kind() == "heredoc_redirect" => call.words.extend(self.words(part)),
                _ => {
                    targets += 1;
                    let word = self.word(part);
                    if targets > 1 {
                        call.words.extend(self.words(part));
                    } else if (has(">&") || has("<&"))
                        && word.text.chars().all(|c| matches!(c, '0'..='9' | '-'))
                    {
                        // `2>&1` joins two outputs and writes no file; `>&2-` moves one.
                        let from = word.text.trim_end_matches('-');
                        self.reading.joined.push(Call {
                            words: vec![
                                Word::plain("tee"),
                                Word::plain(&format!("/dev/fd/{from}")),
                            ],
                            at: node.start_byte(),
                            group,
                            of: of.clone(),
                            descriptor,
                            ..Call::default()
                        });
                        // The moved output is closed after it.
                        if word.text.ends_with('-') && from != descriptor.to_string() {
                            self.reading.joined.push(Call {
                                words: vec![Word::plain("tee"), Word::plain("/dev/fd/-")],
                                at: node.start_byte(),
                                group,
                                of: of.clone(),
                                descriptor: from.parse().unwrap_or(u32::MAX),
                                ..Call::default()
                            });
                        }
                    } else if is_output {
                        // `&>` and `>&file` take the second output too.
                        if has("&>") || has("&>>") || has(">&") {
                            self.reading.joined.push(Call {
                                words: vec![Word::plain("tee"), word.clone()],
                                at: node.start_byte(),
                                group,
                                of: of.clone(),
                                descriptor: 2,
                                ..Call::default()
                            });
                        }
                        self.reading.writes.push(Call {
                            words: vec![Word::plain("tee"), word],
                            at: node.start_byte(),
                            group,
                            of: of.clone(),
                            descriptor,
                            ..Call::default()
                        });
                    } else if has("<") && descriptor == 0 {
                        // Only `<file` and `0<file` give the input; `3<file` opens another.
                        call.files.push(word);
                    }
                }
            }
        }
    }

    /// A here-document's line with more after its start than the grammar can read, as
    /// `cat <<EOF file > out` or `cat <<EOF x; cat file`: its words count as the command's, with
    /// no redirect, and as unread.
    fn loose_line(&mut self, node: Node<'_>, call: &mut Call) -> bool {
        // A pipe the grammar reads, as `cat <<EOF | sh`, leaves no error.
        if node.kind() != "heredoc_redirect" || !node.has_error() {
            return false;
        }
        let parts = all_children(node);
        let start = parts.iter().find(|part| part.kind() == "heredoc_start");
        let body = parts.iter().find(|part| part.kind() == "heredoc_body");
        let (Some(start), Some(body)) = (start, body) else {
            return false;
        };
        let line = self.slice(start.end_byte(), body.start_byte()).to_owned();
        let words = line.split(|c: char| c.is_whitespace() || ";|&<>".contains(c));
        let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
        call.words.extend(words.iter().copied().map(Word::plain));
        self.reading
            .unread
            .extend(words.into_iter().map(str::to_owned));
        call.input.push(self.word(*body));
        true
    }

    /// A `{name}` that stands right before a redirect, as a word of its own.
    fn is_named_output(&self, at: usize) -> bool {
        let before = self.slice(0, at);
        let Some(inside) = before.strip_suffix('}') else {
            return false;
        };
        let Some((start, name)) = inside.rsplit_once('{') else {
            return false;
        };
        // A name, or an element of an array: `{a[1]}`.
        let own = name.split_once('[').map_or(name, |(own, _)| own);
        let is_name = !own.is_empty()
            && own.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !own.starts_with(|c: char| c.is_ascii_digit())
            && (own == name || name.ends_with(']'));
        let is_alone =
            start.is_empty() || start.ends_with(|c: char| c.is_whitespace() || ";&|(".contains(c));
        is_name && is_alone
    }

    fn assignment(&self, node: Node<'_>) -> Word {
        let mut word = Word::default();
        for part in all_children(node) {
            word.add(self.word(part));
        }
        word.source = self.slice(node.start_byte(), node.end_byte()).to_owned();
        word
    }

    fn unread(&mut self, node: Node<'_>) {
        let mut at = node.start_byte();
        for part in all_children(node) {
            self.loose(at, part.start_byte());
            if LITERALS.contains(&part.kind()) {
                let words = self.words(part).into_iter().map(|word| word.text);
                self.reading.unread.extend(words);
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

    /// The words that the shell makes of one word, by its lists in braces.
    fn words(&self, node: Node<'_>) -> Vec<Word> {
        let inner = Some(node).filter(|node| node.kind() == "command_name");
        let whole = inner.and_then(|name| name.child(0)).unwrap_or(node);
        if whole.kind() != "concatenation" {
            return vec![self.word(node)];
        }
        let mut signs = Vec::new();
        let from = node.start_byte();
        // At the start of a command the grammar keeps the first brace apart.
        if inner.is_some() && from > 0 && self.slice(from - 1, from) == "{" {
            signs.push(Sign::Open);
        }
        for part in all_children(whole) {
            match (part.kind(), self.slice(part.start_byte(), part.end_byte())) {
                ("word", "{") => signs.push(Sign::Open),
                ("word", "}") => signs.push(Sign::Close),
                ("word", source) => {
                    for (at, piece) in at_commas(source).into_iter().enumerate() {
                        signs.extend((at > 0).then_some(Sign::Comma));
                        let word = Word {
                            text: unescaped(piece, None),
                            ..Word::plain(piece)
                        };
                        signs.extend((!piece.is_empty()).then_some(Sign::Piece(word)));
                    }
                }
                _ => signs.push(Sign::Piece(self.word(part))),
            }
        }
        let has = |sign: fn(&Sign) -> bool| signs.iter().any(sign);
        if !has(|sign| matches!(sign, Sign::Open)) || !has(|sign| matches!(sign, Sign::Comma)) {
            return vec![self.word(node)];
        }
        let left = self.left.get().unwrap_or_default();
        let made = braces::words(&signs, left);
        let made_now = made.as_ref().map(Vec::len);
        self.left
            .set(made_now.and_then(|count| left.checked_sub(count)));
        made.unwrap_or_default()
    }

    fn word(&self, node: Node<'_>) -> Word {
        self.word_in("", node)
    }

    /// The word of a node inside another one of this kind.
    fn word_in(&self, above: &str, node: Node<'_>) -> Word {
        let source = self.slice(node.start_byte(), node.end_byte());
        let mut word = match node.kind() {
            "word" | "variable_name" | "subscript" => Word::plain(&unescaped(source, None)),
            "raw_string" => Word::plain(within(source, "'", "'")),
            "ansi_c_string" => Word::plain(&ansi(within(source, "$'", "'"))),
            "string" => self.joined(node, Some("\"$`\\")),
            "heredoc_body" => self.joined(node, Some("$`\\")),
            "translated_string" | "command_name" | "concatenation" => self.joined(node, None),
            "simple_expansion" | "expansion" => variable(above, source),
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

    /// The parts of a word, with the text between them that the grammar gives no node.
    fn joined(&self, node: Node<'_>, quoted: Option<&str>) -> Word {
        let mut word = Word::default();
        let mut at = node.start_byte();
        let plain = |from: usize, to: usize, word: &mut Word| {
            if from < to {
                word.add(Word::plain(&unescaped(self.slice(from, to), quoted)));
            }
        };
        for part in all_children(node) {
            plain(at, part.start_byte(), &mut word);
            at = part.end_byte();
            match part.kind() {
                "\"" => {}
                "$" if node.kind() == "translated_string" => {}
                "string_content" | "heredoc_content" => plain(part.start_byte(), at, &mut word),
                _ => word.add(self.word_in(node.kind(), part)),
            }
        }
        plain(at, node.end_byte(), &mut word);
        word
    }
}

fn variable(above: &str, source: &str) -> Word {
    let mut word = Word::plain(&RUN_TIME.to_string());
    let name = source.strip_prefix('$').unwrap_or_default();
    let name = within(name, "{", "}");
    let quoted = matches!(above, "string" | "heredoc_body");
    // Without quotes `$*` gives the same words as `$@`.
    let name = if name == "*" && !quoted { "@" } else { name };
    if name == "@" || name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        word.parts.push(Part::Variable {
            name: name.to_owned(),
            quoted,
        });
    }
    word
}

/// The parts between the commas that no backslash quotes.
fn at_commas(source: &str) -> Vec<&str> {
    let mut is_quoted = false;
    let is_split = |c: char| {
        let splits = c == ',' && !is_quoted;
        is_quoted = c == '\\' && !is_quoted;
        splits
    };
    source.split(is_split).collect()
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
