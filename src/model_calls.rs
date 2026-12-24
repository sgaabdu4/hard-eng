use crate::evals_run;
use crate::git::{self, GitError};
use crate::hidden_errors::{children, is_read, language, lines};
use crate::rules;
use ast_grep_language::{LanguageExt, SupportLang as Language};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Range, RangeInclusive};
use std::path::Path;
use tree_sitter::{Node, Parser};

const LISTED: usize = 10;
const QUESTIONS: &str = "Lines of this change shape a call to an AI model. Answer these for each place below, and report only an answer that is a defect:
- Could plain code, or a decision model with fixed answers, decide this? Does code skip the call when it already knows the answer?
- Is the input capped, also a history or a search result? Can a retry or a second run pay two times?
- Does personal data leave unmasked, or data of another user get in?
- Does code check facts, prices, quotes and permissions of the answer, and handle a refused, cut-off or empty one?
- Does the user wait for the model to save something?
- With no eval: does this feature need one? With an eval: does it list each file that shapes the prompt, with real cases that hold no personal data?";

/// A text of this many bytes beside a call is taken as a prompt.
const PROMPT: usize = 80;
const WORDS: usize = 8;

struct Kit {
    imports: &'static str,
    calls: &'static str,
}

const OPENAI: &str = "chat.completions.create chat.completions.parse chat.completions.stream responses.create responses.parse responses.stream decisions.create images.generate images.edit audio.transcriptions.create";
const ANTHROPIC: &str =
    "messages.create messages.parse messages.stream messages.toolRunner messages.tool_runner";

const WEB: [Kit; 5] = [
    Kit {
        imports: "ai",
        calls: "generateText streamText generateObject streamObject ToolLoopAgent generateImage transcribe experimental_decide experimental_extract",
    },
    Kit {
        imports: "openai groq-sdk",
        calls: OPENAI,
    },
    Kit {
        imports: "@anthropic-ai/sdk @anthropic-ai/bedrock-sdk @anthropic-ai/vertex-sdk",
        calls: ANTHROPIC,
    },
    Kit {
        imports: "@google/genai",
        calls: "models.generateContent models.generateContentStream interactions.create decisions.create",
    },
    Kit {
        imports: "firebase/ai @firebase/ai @google/generative-ai",
        calls: "getGenerativeModel generateContent generateContentStream sendMessage sendMessageStream",
    },
];
const PYTHON: [Kit; 5] = [
    Kit {
        imports: "openai groq",
        calls: OPENAI,
    },
    Kit {
        imports: "anthropic",
        calls: ANTHROPIC,
    },
    Kit {
        imports: "google.genai",
        calls: "models.generate_content models.generate_content_stream interactions.create decisions.create",
    },
    Kit {
        imports: "google.generativeai",
        calls: "GenerativeModel generate_content send_message",
    },
    Kit {
        imports: "litellm",
        calls: "completion acompletion responses aresponses",
    },
];
const DART: [Kit; 4] = [
    Kit {
        imports: "firebase_ai google_generative_ai",
        calls: "generativeModel GenerativeModel generateContent generateContentStream sendMessage sendMessageStream",
    },
    Kit {
        imports: "googleai_dart openai_dart",
        calls: "models.generateContent models.generateContentStream chat.completions.create chat.completions.createStream responses.create responses.createStream",
    },
    Kit {
        imports: "dart_openai",
        calls: "chat.create chat.createStream",
    },
    Kit {
        imports: "anthropic_sdk_dart",
        calls: "messages.create messages.createStream",
    },
];
/// With no import of a kit, these count when they also name a `model`.
const BY_MODEL: &str = "chat.completions.create chat.completions.parse chat.completions.stream responses.create responses.parse responses.stream messages.create messages.parse messages.stream models.generateContent models.generateContentStream models.generate_content models.generate_content_stream";
/// A text with one of these is the address of a request to a model.
const ADDRESSES: [&str; 11] = [
    "/chat/completions",
    "api.openai.com/v1/responses",
    "api.openai.com/v1/images/",
    "api.openai.com/v1/audio/",
    "api.anthropic.com/v1/messages",
    ":generateContent",
    ":streamGenerateContent",
    "generativelanguage.googleapis.com/v1beta/interactions",
    "router.huggingface.co",
    "api-inference.huggingface.co",
    "bedrock-runtime.",
];

/// The two parts of an address that a file can hold apart.
const PARTS: [(&str, &str); 4] = [
    ("api.openai.com", "/v1/responses"),
    ("api.openai.com", "/v1/images/"),
    ("api.openai.com", "/v1/audio/"),
    ("api.anthropic.com", "/v1/messages"),
];

struct Place {
    path: String,
    line: u32,
    what: String,
}

/// The questions of the brief with the added places that shape a call to a model, or an empty text without one.
pub(crate) fn questions(root: &Path, top: &Path, from: &str, to: &str) -> Result<String, GitError> {
    let mut places = Vec::new();
    for file in git::texts_between(top, from, to, is_read)? {
        let shapes = shapes(&file.path, &file.text);
        if shapes.is_empty() || rules::is_generated(&file.path, &file.text) {
            continue;
        }
        let added = file.added();
        // A call holds its own texts, so a line counts for the call only.
        let mut last = 0;
        for (lines, what) in shapes {
            let from = *lines.start().max(&(last + 1));
            let end = *lines.end();
            let Some(line) = (from <= end)
                .then(|| added.range(from..=end).next())
                .flatten()
            else {
                continue;
            };
            last = end;
            places.push(Place {
                path: file.path.clone(),
                line: *line,
                what,
            });
        }
    }
    if places.is_empty() {
        return Ok(String::new());
    }
    let listed = evals_run::listed(root, to)?;
    let more = places.len().saturating_sub(LISTED);
    let shown = places.iter().take(LISTED).map(|place| {
        let eval = match listed.get(&place.path) {
            Some(feature) => format!("in the eval {feature}"),
            None => "no eval lists this file".to_owned(),
        };
        format!("  {}:{} ({}), {eval}\n", place.path, place.line, place.what)
    });
    let shown: String = shown.collect();
    let rest = match more {
        0 => String::new(),
        _ => format!("  and {more} more\n"),
    };
    Ok(format!("{QUESTIONS}\n{shown}{rest}\n"))
}

/// The lines of each call to a model, and of each long text in a file with such a call, in the order of the text.
fn shapes(path: &str, text: &str) -> Vec<(RangeInclusive<u32>, String)> {
    let Some(language) = language(path) else {
        return Vec::new();
    };
    let kits: &[Kit] = match language {
        Language::Python => &PYTHON,
        Language::Dart => &DART,
        _ => &WEB,
    };
    let mut parser = Parser::new();
    let parts: Vec<&str> = PARTS
        .iter()
        .filter(|(host, path)| text.contains(host) && text.contains(path))
        .flat_map(|(host, path)| [*host, *path])
        .collect();
    let has_address = |text: &str| {
        let mut all = ADDRESSES.iter().chain(&parts);
        all.any(|address| text.contains(address))
    };
    let is_possible = has_address(text)
        || kits.iter().any(|kit| {
            kit.calls.split(' ').any(|call| {
                let last = call.rsplit('.').next().unwrap_or(call);
                text.contains(last)
            })
        });
    if !is_possible || parser.set_language(&language.get_ts_language()).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(text, None) else {
        return Vec::new();
    };
    let source = Source { text };
    let (mut calls, mut texts, mut values) = (Vec::new(), Vec::new(), Vec::new());
    let (mut known, mut aliases) = (Vec::new(), BTreeMap::new());
    let mut waiting = vec![At {
        node: tree.root_node(),
        outer: None,
        scope: tree.root_node(),
    }];
    while let Some(At {
        node,
        mut outer,
        mut scope,
    }) = waiting.pop()
    {
        let kind = node.kind();
        if ENDS.iter().any(|end| kind.ends_with(end)) {
            outer = None;
        }
        if kind.ends_with("block") || kind.ends_with("body") {
            scope = node;
        }
        match kind {
            "import_statement" | "import_from_statement" | "import_or_export" => {
                source.import(node, &mut known, &mut aliases);
                continue;
            }
            "call_expression" | "call" | "new_expression" => {
                outer = outer.or(Some(node));
                calls.push(node);
            }
            "concatenated_string" => {
                texts.push((node, outer));
                continue;
            }
            "string" | "template_string" | "string_literal" => texts.push((node, outer)),
            "variable_declarator"
            | "assignment"
            | "static_final_declaration"
            | "initialized_identifier"
            | "initialized_variable_declaration" => values.extend(source.value(node, scope)),
            _ => {}
        }
        let is_compared = source.compares(node);
        let inner = children(node).into_iter();
        let inner = inner.filter(|one| !(is_compared && one.kind().starts_with("string")));
        waiting.extend(inner.map(|node| At { node, outer, scope }));
    }
    known.extend(calls.iter().filter_map(|call| source.required(*call)));
    let own: Vec<&str> = kits
        .iter()
        .filter(|kit| known.iter().any(|name| is_of(kit, name)))
        .flat_map(|kit| kit.calls.split(' '))
        .collect();
    let named = calls.iter().filter_map(|call| {
        let name = source.model_call(*call, &own, &aliases)?;
        Some((*call, source.lines_of(*call), name))
    });
    let mut found: Vec<_> = named.collect();
    let mut asked = BTreeSet::new();
    for (node, outer) in &texts {
        let text = source.of(*node);
        // The outermost call around an address holds the body of the request too.
        let request = outer.unwrap_or(*node);
        if has_address(text) && !text.contains(char::is_whitespace) && asked.insert(request.id()) {
            found.push((request, lines(request, request), "model address"));
        }
    }
    let given = source.given(&found, &values);
    let found = found.into_iter();
    let mut found: Vec<_> = found
        .map(|(_, lines, name)| (lines, name.to_owned()))
        .chain(given)
        .collect();
    if found.is_empty() {
        return found;
    }
    let long = texts
        .iter()
        .map(|(node, _)| node)
        .filter(|node| node.byte_range().len() >= PROMPT && is_prose(source.of(**node)));
    found.extend(long.map(|node| (lines(*node, *node), "text".to_owned())));
    // Of two that start at one line, the longer one comes first.
    found.sort_by_key(|(lines, what)| (*lines.start(), u32::MAX - *lines.end(), what == "text"));
    found
}

/// A pattern, a date form or a list of keys is not. A language without spaces has its letters counted.
fn is_prose(text: &str) -> bool {
    let is_word = |word: &str| {
        let word = word.trim_matches(|mark: char| !mark.is_alphanumeric());
        !word.is_empty()
            && word
                .chars()
                .all(|mark| mark.is_alphabetic() || mark == '\'')
    };
    let letters = text.chars();
    let letters = letters.filter(|mark| mark.is_alphabetic() && !mark.is_ascii());
    text.split_whitespace().filter(|word| is_word(word)).count() >= WORDS
        || letters.count() >= PROMPT / 4
}

/// A node with the outermost call around it in its statement, and with the block that it stands in.
struct At<'t> {
    node: Node<'t>,
    outer: Option<Node<'t>>,
    scope: Node<'t>,
}

const ENDS: [&str; 5] = ["block", "body", "statement", "declaration", "definition"];

/// A name that the file gives a written value, such as `const MODEL = "x"`.
struct Written<'t, 's> {
    name: &'s str,
    node: Node<'t>,
    value: Node<'t>,
    scope: Range<usize>,
}

fn is_of(kit: &Kit, name: &str) -> bool {
    kit.imports.split(' ').any(|own| {
        name.strip_prefix(own)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '.']))
    })
}

struct Source<'a> {
    text: &'a str,
}

/// `npm:openai@7/x`, `https://esm.sh/openai@7?target=deno` and `package:x/x.dart` name the package `openai` or `x`.
fn package(from: &str) -> &str {
    let from = from.trim_matches(['"', '\'', '`']);
    if let Some(dart) = from.strip_prefix("package:") {
        return dart.split('/').next().unwrap_or(dart);
    }
    let from = ["npm:", "jsr:", "https://esm.sh/"]
        .iter()
        .find_map(|start| from.strip_prefix(start))
        .unwrap_or(from);
    let from = from.split('?').next().unwrap_or(from);
    match from.char_indices().skip(1).find(|(_, mark)| *mark == '@') {
        Some((at, _)) => from.get(..at).unwrap_or(from),
        None => from,
    }
}

impl<'a> Source<'a> {
    fn of(&self, node: Node<'_>) -> &'a str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    /// Adds the packages of an import, and each second name that it gives.
    fn import(
        &self,
        node: Node<'_>,
        known: &mut Vec<String>,
        aliases: &mut BTreeMap<&'a str, &'a str>,
    ) {
        let mut waiting = vec![node];
        let module = node.child_by_field_name("module_name");
        while let Some(node) = waiting.pop() {
            match node.kind() {
                "string" | "string_literal" | "uri" => known.push(package(self.of(node)).into()),
                "dotted_name" if Some(node) == module => known.push(self.of(node).into()),
                "dotted_name" => {
                    let name = self.of(node);
                    known.push(
                        module.map_or(name.to_owned(), |from| format!("{}.{name}", self.of(from))),
                    );
                }
                "import_specifier" | "aliased_import" => {
                    let part = |field| node.child_by_field_name(field);
                    if let (Some(name), Some(alias)) = (part("name"), part("alias")) {
                        aliases.insert(self.of(alias), self.of(name));
                    }
                    waiting.extend(part("name"));
                }
                _ => waiting.extend(children(node)),
            }
        }
    }

    /// The package of a `require("x")` or an `import("x")`.
    fn required(&self, call: Node<'_>) -> Option<String> {
        let function = call.child_by_field_name("function")?;
        let given = *children(call.child_by_field_name("arguments")?).first()?;
        (matches!(self.of(function), "require" | "import") && given.kind() == "string")
            .then(|| package(self.of(given)).to_owned())
    }

    fn value<'t>(&self, node: Node<'t>, scope: Node<'t>) -> Option<Written<'t, 'a>> {
        let parts = children(node);
        let (name, value) = (*parts.first()?, *parts.last()?);
        let mut inner = value;
        while matches!(
            inner.kind(),
            "as_expression" | "satisfies_expression" | "parenthesized_expression"
        ) {
            inner = inner.named_child(0)?;
        }
        let is_written = match inner.kind() {
            // Such as `GenerationConfig(temperature: 0)` and `JSON.stringify({ model })`.
            "call_expression" | "call" | "new_expression" => {
                let called = inner.child_by_field_name("function").unwrap_or(inner);
                self.of(called)
                    .trim_start_matches("new ")
                    .split('.')
                    .any(|name| name.starts_with(char::is_uppercase))
            }
            kind => ![
                "identifier",
                "await",
                "member",
                "attribute",
                "subscript",
                "function",
                "lambda",
            ]
            .iter()
            .any(|word| kind.contains(word)),
        };
        (parts.len() > 1 && name.kind() == "identifier" && is_written).then(|| Written {
            name: self.of(name),
            node,
            value,
            scope: scope.byte_range(),
        })
    }

    /// `host == "api.openai.com"` asks about an address and sends nothing.
    fn compares(&self, node: Node<'_>) -> bool {
        let kind = node.kind();
        matches!(kind, "comparison_operator" | "equality_expression")
            || kind == "binary_expression"
                && node
                    .child_by_field_name("operator")
                    .is_some_and(|sign| self.of(sign).contains("=="))
    }

    /// The names in what a call or a value is given. Functions in it are not read.
    fn names(&self, from: Node<'_>) -> Vec<&'a str> {
        let mut names = Vec::new();
        let mut waiting = vec![from];
        while let Some(node) = waiting.pop() {
            let kind = node.kind();
            if matches!(kind, "identifier" | "shorthand_property_identifier") {
                names.push(self.of(node));
            }
            if ["function", "lambda", "label"]
                .iter()
                .any(|word| kind.contains(word))
            {
                continue;
            }
            let key = match kind {
                "keyword_argument" => node.child_by_field_name("name"),
                _ => None,
            };
            waiting.extend(children(node).into_iter().filter(|one| Some(*one) != key));
        }
        names
    }

    /// The lines of each written value that a found call uses, also through another such value.
    fn given(
        &self,
        found: &[(Node<'_>, RangeInclusive<u32>, &str)],
        values: &[Written<'_, 'a>],
    ) -> Vec<(RangeInclusive<u32>, String)> {
        let mut by_name: BTreeMap<&str, Vec<&Written<'_, 'a>>> = BTreeMap::new();
        for value in values {
            by_name.entry(value.name).or_default().push(value);
        }
        let mut seen = BTreeSet::new();
        let mut given = Vec::new();
        for (call, _, what) in found {
            let mut waiting: Vec<Node<'_>> =
                call.child_by_field_name("arguments").into_iter().collect();
            while let Some(node) = waiting.pop() {
                for name in self.names(node) {
                    let around = by_name.get(name).into_iter().flatten();
                    let around = around.filter(|one| one.scope.contains(&node.start_byte()));
                    // The nearest block that gives the name wins.
                    let nearest = around.clone().map(|one| one.scope.len()).min();
                    for one in around.filter(|one| Some(one.scope.len()) == nearest) {
                        if seen.insert(one.node.id()) {
                            given.push((lines(one.node, one.node), format!("value for {what}")));
                            waiting.push(one.value);
                        }
                    }
                }
            }
        }
        given
    }

    /// The names of the called function from its end, such as `chat.completions.create`.
    fn callee(&self, call: Node<'_>) -> Option<String> {
        let mut function = call
            .child_by_field_name("function")
            .or_else(|| call.child_by_field_name("constructor"))?;
        let mut names = Vec::new();
        loop {
            let name = function
                .child_by_field_name("property")
                .or_else(|| function.child_by_field_name("attribute"));
            match name {
                Some(name) => {
                    names.push(self.of(name));
                    function = function.child_by_field_name("object")?;
                }
                None if matches!(
                    function.kind(),
                    "non_null_expression"
                        | "null_assertion_expression"
                        | "parenthesized_expression"
                        | "await_expression"
                        | "instantiation_expression"
                ) =>
                {
                    function = function.named_child(0)?;
                }
                None => {
                    if children(function).is_empty() {
                        names.push(self.of(function));
                    }
                    break;
                }
            }
        }
        names.reverse();
        Some(names.join("."))
    }

    fn model_call(
        &self,
        call: Node<'_>,
        own: &[&'static str],
        aliases: &BTreeMap<&str, &'a str>,
    ) -> Option<&'static str> {
        let callee = self.callee(call)?;
        let callee = aliases.get(callee.as_str()).copied().unwrap_or(&callee);
        let is_it = |name: &&str| {
            callee
                .strip_suffix(*name)
                .is_some_and(|before| before.is_empty() || before.ends_with('.'))
        };
        own.iter().copied().find(is_it).or_else(|| {
            let mut names = BY_MODEL.split(' ');
            names.find(is_it).filter(|_| self.names_a_model(call))
        })
    }

    fn names_a_model(&self, call: Node<'_>) -> bool {
        let given = call.child_by_field_name("arguments").map(children);
        let given = given.unwrap_or_default().into_iter();
        let parts = given.flat_map(|one| match one.kind() {
            "object" => children(one),
            _ => vec![one],
        });
        parts.into_iter().any(|part| {
            let key = part
                .child_by_field_name("key")
                .or_else(|| part.child_by_field_name("name"))
                .unwrap_or(part);
            self.of(key).trim_matches(['"', '\'']) == "model"
        })
    }

    /// From the called name to the end, so that a long chain before the call does not count.
    fn lines_of(&self, call: Node<'_>) -> RangeInclusive<u32> {
        let name = call
            .child_by_field_name("function")
            .and_then(|function| {
                function
                    .child_by_field_name("property")
                    .or_else(|| function.child_by_field_name("attribute"))
            })
            .unwrap_or(call);
        lines(name, call)
    }
}
