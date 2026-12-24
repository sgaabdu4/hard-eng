use super::options::{Argument, Form, scan};
use super::program;
use super::shell::Call;
use super::wait::{UNKNOWN_ROUNDS, UNKNOWN_SECONDS};
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use std::collections::HashMap;
use tree_sitter::Node;

mod plain;

/// A wait that stands in the text of a program.
#[derive(Clone, Copy)]
pub(super) struct Wait {
    pub rounds: f64,
    pub seconds: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Language {
    Python,
    JavaScript,
    /// Perl and Ruby have no grammar here.
    Plain,
}

/// The text of a program that stands in the command.
pub(super) fn text(call: &Call) -> Option<(Language, String)> {
    let (first, words) = call.words.split_first()?;
    let name = program(&first.text);
    let name = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let (language, values, long, texts): (_, _, &'static [_], &[&str]) = match name {
        "python" => (Language::Python, "cmWX", &[], &["-c"]),
        "node" | "bun" => (
            Language::JavaScript,
            "epr",
            &["eval", "print", "input-type", "import", "require"],
            &["-e", "-p", "--eval", "--print"],
        ),
        "perl" => (Language::Plain, "eEMmI", &[], &["-e", "-E"]),
        "ruby" => (Language::Plain, "erI", &[], &["-e"]),
        _ => return None,
    };
    let form = Form {
        values,
        attached: if language == Language::Plain {
            "i0l"
        } else {
            ""
        },
        long,
        ..Form::default()
    };
    let (options, at) = scan(words, form, true);
    let mut given = options.iter().filter_map(|option| match option {
        Argument::Value(name, text) if texts.contains(&&**name) => Some(text),
        _ => None,
    });
    let is_module = |option: &Argument| matches!(option, Argument::Value(name, _) if name == "-m");
    let is_open = words.get(at).is_none_or(|word| word.text == "-");
    let input = call
        .input
        .last()
        .or(call.piped.last().and_then(|words| words.last()));
    let input = input.filter(|_| is_open && !options.iter().any(is_module));
    given
        .next()
        .or(input)
        .map(|text| (language, text.text.clone()))
}

pub(super) fn waits(language: Language, text: &str) -> Vec<Wait> {
    match language {
        Language::Python => read(text, SupportLang::Python),
        Language::JavaScript => read(text, SupportLang::JavaScript),
        Language::Plain => plain::waits(text),
    }
}

/// The loops around a place.
#[derive(Clone, Copy)]
struct Around {
    rounds: f64,
    /// A loop whose rounds the text does not give counts once, also inside another such loop.
    is_unknown: bool,
    is_endless: bool,
    /// The seconds after which a clock ends a loop.
    end: Option<f64>,
}

#[derive(Clone, Copy)]
enum Rounds {
    Known(f64),
    /// A clock ends the loop after these seconds.
    Until(f64),
    Unknown,
    Endless,
}

impl Rounds {
    fn rank(self) -> (u8, f64) {
        match self {
            Rounds::Known(count) => (0, count),
            Rounds::Until(seconds) => (1, seconds),
            Rounds::Unknown => (2, 0.0),
            Rounds::Endless => (3, 0.0),
        }
    }

    fn least(self, other: Rounds) -> Rounds {
        if other.rank() < self.rank() {
            other
        } else {
            self
        }
    }

    fn most(self, other: Rounds) -> Rounds {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }
}

impl Around {
    const NONE: Around = Around {
        rounds: 1.0,
        is_unknown: false,
        is_endless: false,
        end: None,
    };

    fn with(mut self, rounds: Rounds) -> Around {
        match rounds {
            Rounds::Known(count) => self.rounds *= count,
            Rounds::Until(seconds) => self.end = Some(seconds),
            Rounds::Unknown => self.is_unknown = true,
            Rounds::Endless => self.is_endless = true,
        }
        self
    }

    fn wait(self, seconds: f64) -> Wait {
        let mut rounds = self.rounds;
        if self.is_unknown {
            rounds *= UNKNOWN_ROUNDS;
        }
        if let Some(end) = self.end.filter(|_| !self.is_endless && seconds > 0.0) {
            rounds *= (end / seconds).ceil();
        }
        if self.is_endless && rounds > 0.0 {
            rounds = f64::INFINITY;
        }
        Wait { rounds, seconds }
    }
}

const CLOCKS: [&str; 9] = [
    "time.time",
    "time.monotonic",
    "time.perf_counter",
    "monotonic",
    "perf_counter",
    "Date.now",
    "performance.now",
    "datetime.now",
    "datetime.datetime.now",
];

/// How deep a value is followed through names and arithmetic.
const DEPTH: usize = 12;

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.children(&mut node.walk()).collect()
}

fn named(node: Node<'_>) -> Vec<Node<'_>> {
    let mut all = children(node);
    all.retain(|node| node.is_named() && node.kind() != "comment");
    all
}

fn field<'n>(node: Node<'n>, name: &str) -> Option<Node<'n>> {
    node.child_by_field_name(name)
}

/// The values that a program gives its names, and what one round of a loop adds to them.
struct Reader<'t, 'n> {
    text: &'t str,
    is_python: bool,
    /// None for a name that gets more than one value.
    given: HashMap<&'t str, Option<Node<'n>>>,
    /// None for a step that is no number.
    steps: HashMap<&'t str, Option<Node<'n>>>,
}

fn read(text: &str, language: SupportLang) -> Vec<Wait> {
    let Ok(doc) = StrDoc::try_new(text, language) else {
        return Vec::new();
    };
    let mut reader = Reader {
        text,
        is_python: language == SupportLang::Python,
        given: HashMap::new(),
        steps: HashMap::new(),
    };
    let mut open = vec![doc.tree.root_node()];
    while let Some(node) = open.pop() {
        reader.note(node);
        open.extend(children(node));
    }
    let mut found = Vec::new();
    let mut open = vec![(doc.tree.root_node(), Around::NONE, None)];
    while let Some((node, around, resolve)) = open.pop() {
        if let Some(seconds) = reader.slept(node, resolve) {
            found.push(around.wait(seconds));
        }
        let resolve = reader.resolve(node).or(resolve);
        let around = around.with(reader.rounds(node));
        let inside = children(node).into_iter();
        open.extend(inside.map(|node| (node, around, resolve)));
    }
    found
}

impl<'t, 'n> Reader<'t, 'n> {
    fn slice(&self, node: Node<'_>) -> &'t str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    /// Keeps what an assignment, a step or a loop head says of a name.
    fn note(&mut self, node: Node<'n>) {
        let (name, value) = match node.kind() {
            "variable_declarator" => (field(node, "name"), field(node, "value")),
            "function_declaration" => (field(node, "name"), Some(node)),
            "assignment" | "assignment_expression" => (field(node, "left"), field(node, "right")),
            "for_in_statement" | "for_in_clause" => (field(node, "left"), None),
            "for_statement" if self.is_python => (field(node, "left"), None),
            "update_expression" => {
                if let Some(name) = field(node, "argument") {
                    self.steps.entry(self.slice(name)).or_insert(None);
                }
                return;
            }
            "augmented_assignment" | "augmented_assignment_expression" => {
                let sign = field(node, "operator").map_or("", |sign| self.slice(sign));
                if let Some(name) = field(node, "left") {
                    let name = self.slice(name);
                    if ["+=", "-="].contains(&sign) {
                        self.steps.insert(name, field(node, "right"));
                    } else {
                        self.given.insert(name, None);
                    }
                }
                return;
            }
            _ => return,
        };
        let Some(name) = name.filter(|name| name.kind() == "identifier") else {
            return;
        };
        let is_first = !self.given.contains_key(self.slice(name));
        self.given
            .insert(self.slice(name), value.filter(|_| is_first));
    }

    fn value(&self, name: Node<'_>) -> Option<Node<'n>> {
        self.given.get(self.slice(name)).copied().flatten()
    }

    fn number(&self, node: Node<'_>, depth: usize) -> Option<f64> {
        if depth == 0 {
            return None;
        }
        let inner = |node: Node<'_>| self.number(node, depth - 1);
        match node.kind() {
            "integer" | "float" | "number" => self.slice(node).replace('_', "").parse().ok(),
            "identifier" => inner(self.value(node)?),
            "parenthesized_expression" => inner(*named(node).first()?),
            "binary_operator" | "binary_expression" => {
                let (left, right) = (inner(field(node, "left")?)?, inner(field(node, "right")?)?);
                match self.slice(field(node, "operator")?) {
                    "+" => Some(left + right),
                    "-" => Some(left - right),
                    "*" => Some(left * right),
                    "/" | "//" if right != 0.0 => Some(left / right),
                    _ => None,
                }
            }
            "member_expression" if self.slice(field(node, "property")?) == "length" => {
                self.count(field(node, "object")?, depth - 1)
            }
            "call" | "call_expression" => {
                let called = self.slice(field(node, "function")?);
                if CLOCKS.contains(&called) {
                    return Some(0.0);
                }
                let given = named(field(node, "arguments")?);
                match called {
                    "len" => self.count(*given.first()?, depth - 1),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The parts of a list that stands in the text.
    fn count(&self, list: Node<'_>, depth: usize) -> Option<f64> {
        if depth == 0 {
            return None;
        }
        let inner = |node: Node<'_>| self.count(node, depth - 1);
        match list.kind() {
            "identifier" => inner(self.value(list)?),
            "parenthesized_expression" => inner(*named(list).first()?),
            "list" | "tuple" | "set" | "dictionary" | "array" | "object" => {
                let source = self.slice(list);
                if !source.contains(['*', '.', '#', '/']) {
                    return u32::try_from(list.named_child_count()).ok().map(f64::from);
                }
                let parts = named(list);
                let is_open = |part: &Node<'_>| {
                    ["spread_element", "list_splat", "dictionary_splat"].contains(&part.kind())
                };
                let count = u32::try_from(parts.len()).ok().map(f64::from);
                count.filter(|_| !parts.iter().any(is_open))
            }
            "new_expression" => {
                let given = named(field(list, "arguments")?);
                let is_plain = ["Set", "Map"].contains(&self.slice(field(list, "constructor")?));
                inner(*given.first().filter(|_| is_plain)?)
            }
            "call" | "call_expression" => {
                let called = field(list, "function")?;
                let given = named(field(list, "arguments")?);
                match self.slice(called) {
                    "range" => self.range(&given, depth - 1),
                    "enumerate" | "zip" | "reversed" | "sorted" | "list" | "tuple" | "set"
                    | "Object.keys" | "Object.values" | "Object.entries" => inner(*given.first()?),
                    _ if given.is_empty() => {
                        let name = field(called, "attribute").or(field(called, "property"))?;
                        let is_view =
                            ["items", "keys", "values", "entries"].contains(&self.slice(name));
                        inner(field(called, "object").filter(|_| is_view)?)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn range(&self, given: &[Node<'_>], depth: usize) -> Option<f64> {
        let numbers = given.iter().map(|node| self.number(*node, depth));
        let numbers: Vec<f64> = numbers.collect::<Option<_>>()?;
        let (from, to, by) = match *numbers {
            [to] => (0.0, to, 1.0),
            [from, to] => (from, to, 1.0),
            [from, to, by] if by != 0.0 => (from, to, by),
            _ => return None,
        };
        Some(((to - from) / by).ceil().max(0.0))
    }

    /// How often a node runs what stands in it.
    fn rounds(&self, node: Node<'_>) -> Rounds {
        let listed = |node: Node<'_>| {
            let count = field(node, "right").and_then(|list| self.count(list, DEPTH));
            count.map_or(Rounds::Unknown, Rounds::Known)
        };
        let condition = || field(node, "condition");
        match node.kind() {
            "while_statement" | "do_statement" => {
                condition().map_or(Rounds::Endless, |it| self.tried(it, None, DEPTH))
            }
            "for_in_statement" => listed(node),
            "for_statement" if self.is_python => listed(node),
            "for_statement" => {
                let head = field(node, "initializer");
                condition().map_or(Rounds::Endless, |it| self.tried(it, head, DEPTH))
            }
            "list_comprehension"
            | "set_comprehension"
            | "dictionary_comprehension"
            | "generator_expression" => {
                let clauses = named(node).into_iter();
                let clauses = clauses.filter(|part| part.kind() == "for_in_clause");
                let count = clauses
                    .map(|clause| field(clause, "right").and_then(|list| self.count(list, DEPTH)));
                let count: Option<f64> = count.product();
                count.map_or(Rounds::Unknown, Rounds::Known)
            }
            _ => Rounds::Known(1.0),
        }
    }

    /// The rounds until a condition ends the loop.
    fn tried(&self, condition: Node<'_>, head: Option<Node<'_>>, depth: usize) -> Rounds {
        let parts = named(condition);
        match condition.kind() {
            _ if depth == 0 => Rounds::Unknown,
            "parenthesized_expression" | "expression_statement" => {
                let inner = parts.first();
                inner.map_or(Rounds::Endless, |inner| self.tried(*inner, head, depth - 1))
            }
            "boolean_operator" | "binary_expression" | "comparison_operator" => {
                let sign = field(condition, "operator").or(field(condition, "operators"));
                let sign = sign.map_or("", |sign| self.slice(sign));
                let [left, right] = *parts else {
                    return Rounds::Unknown;
                };
                let each = || {
                    let tried = |part| self.tried(part, head, depth - 1);
                    (tried(left), tried(right))
                };
                match sign {
                    "and" | "&&" => {
                        let (left, right) = each();
                        left.least(right)
                    }
                    "or" | "||" => {
                        let (left, right) = each();
                        left.most(right)
                    }
                    "<" | "<=" | ">" | ">=" | "!=" | "!==" => {
                        self.compared(left, right, sign, head)
                    }
                    _ => Rounds::Endless,
                }
            }
            _ => Rounds::Endless,
        }
    }

    fn compared(
        &self,
        left: Node<'_>,
        right: Node<'_>,
        sign: &str,
        head: Option<Node<'_>>,
    ) -> Rounds {
        let unknown = if sign.contains(['<', '>']) {
            Rounds::Unknown
        } else {
            Rounds::Endless
        };
        // A `for` loop gives its variable the first value itself.
        let first = |node: Node<'_>| {
            let parts = head.map(named).unwrap_or_default();
            let mut parts = parts.into_iter();
            let own = parts.find(|part| {
                field(*part, "name").is_some_and(|name| self.slice(name) == self.slice(node))
            });
            let own = own.and_then(|part| field(part, "value"));
            self.number(own.unwrap_or(node), DEPTH)
        };
        let (Some(from), Some(to)) = (first(left), first(right)) else {
            return unknown;
        };
        let far = (to - from).abs();
        let sides = [left, right];
        if sides.iter().any(|side| self.is_clock(*side, DEPTH)) {
            return Rounds::Until(if self.is_python { far } else { far / 1000.0 });
        }
        let mut steps = sides
            .iter()
            .filter_map(|side| self.steps.get(self.slice(*side)));
        let by = steps.next().map(|step| match step {
            Some(step) => self.number(*step, DEPTH),
            None => Some(1.0),
        });
        match by.flatten().filter(|by| *by != 0.0) {
            Some(by) => {
                let last = f64::from(u8::from(["<=", ">="].contains(&sign)));
                Rounds::Known(((far + last) / by.abs()).ceil())
            }
            None => unknown,
        }
    }

    fn is_clock(&self, node: Node<'_>, depth: usize) -> bool {
        let inner = |node: Node<'_>| depth > 0 && self.is_clock(node, depth - 1);
        match node.kind() {
            "call" | "call_expression" => {
                field(node, "function").is_some_and(|called| CLOCKS.contains(&self.slice(called)))
            }
            "identifier" => self.value(node).is_some_and(inner),
            "binary_operator" | "binary_expression" | "parenthesized_expression" => {
                named(node).into_iter().any(inner)
            }
            _ => false,
        }
    }

    /// The function that ends the promise that a node makes.
    fn resolve(&self, node: Node<'_>) -> Option<&'t str> {
        let made = (node.kind() == "new_expression").then(|| field(node, "constructor"))??;
        let given = field(node, "arguments").filter(|_| self.slice(made) == "Promise")?;
        let function = *named(given).first()?;
        let first = field(function, "parameter")
            .or_else(|| named(field(function, "parameters")?).first().copied())?;
        Some(self.slice(first))
    }

    /// The seconds of a call that waits.
    fn slept(&self, node: Node<'_>, resolve: Option<&str>) -> Option<f64> {
        if !matches!(node.kind(), "call" | "call_expression") {
            return None;
        }
        let called = self.slice(field(node, "function")?);
        let name = called.rsplit('.').next().unwrap_or(called);
        let given = named(field(node, "arguments")?);
        let first = given.first().copied();
        let number = |node: Option<Node<'_>>| node.and_then(|node| self.number(node, DEPTH));
        if self.is_python {
            return (name == "sleep").then(|| number(first).unwrap_or(UNKNOWN_SECONDS));
        }
        let milliseconds = match name {
            "sleep" | "delay" | "waitForTimeout" | "sleepSync" => number(first),
            // Any other function in `setTimeout` is work for later, such as the end of another run.
            "setTimeout" if first.is_some_and(|first| self.ends(first, resolve)) => {
                number(given.get(1).copied())
            }
            "setTimeout" => Some(number(first)?),
            _ if self.is_wait(called) => number(first),
            _ => return None,
        };
        Some(milliseconds.map_or(UNKNOWN_SECONDS, |number| number / 1000.0))
    }

    /// True for a function of the program with one parameter that makes a promise with `setTimeout`.
    fn is_wait(&self, name: &str) -> bool {
        let Some(function) = self.given.get(name).copied().flatten() else {
            return false;
        };
        let is_function = field(function, "body").is_some();
        let parameters = field(function, "parameters").map_or(1, |all| named(all).len());
        let text = self.slice(function);
        is_function && parameters == 1 && text.contains("Promise(") && text.contains("setTimeout(")
    }

    /// True for the function that ends the promise, and for one that starts with a call of it.
    fn ends(&self, function: Node<'_>, resolve: Option<&str>) -> bool {
        let Some(resolve) = resolve else {
            return false;
        };
        let body = field(function, "body").map_or("", |body| self.slice(body));
        let body = body.trim_start_matches(['{', ' ', '\n']);
        let rest = body.strip_prefix(resolve);
        self.slice(function) == resolve || rest.is_some_and(|rest| rest.starts_with('('))
    }
}
