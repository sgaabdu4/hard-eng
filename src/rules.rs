use crate::report::Location;
use ast_grep_config::{GlobalRules, RuleConfig, SerializableRuleConfig, from_str};
use ast_grep_core::{AstGrep, tree_sitter::StrDoc};
use ast_grep_language::SupportLang as Language;
use serde::Deserialize;

mod constants;
mod facts;
mod flow;
mod generated;
mod imports;
mod schema;
mod scope;
mod tokens;
mod view;
use view::{Syntax, View};

pub(crate) use generated::has_generated_name;
pub use generated::is_generated;
use schema::Scope;
pub use scope::Context;

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/rules.rs"));

#[derive(Clone, Deserialize)]
#[serde(untagged)]
enum OncePerLine {
    Enabled(bool),
    Capture(String),
}

struct Rule {
    input: Option<facts::Input>,
    syntax: Syntax,
    tokens: Option<tokens::Tokens>,
    through: Option<String>,
    unread_context: Option<fancy_regex::Regex>,
    requires_import: Option<fancy_regex::Regex>,
    requires_text: Option<fancy_regex::Regex>,
    once_per_line: OncePerLine,
    scope: Scope,
    imports: std::collections::BTreeMap<String, imports::Targets>,
    when: std::collections::BTreeMap<String, scope::Condition>,
    config: RuleConfig<Language>,
    file_rule: Option<(String, RuleConfig<Language>)>,
    constants: std::collections::BTreeMap<String, constants::Condition>,
}
type Tree = AstGrep<View>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    Syntax,
    Settings,
}

pub fn reading(path: &str) -> Option<Reading> {
    if language(path).is_some() {
        return Some(Reading::Syntax);
    }
    let name = path.rsplit('/').next();
    matches!(name, Some("shellcheckrc" | ".shellcheckrc")).then_some(Reading::Settings)
}

/// Some rules count a line at more characters than Git does.
pub(crate) fn has_own_line_ends(text: &str) -> bool {
    tokens::normalize_lines(text) != text.replace("\r\n", "\n")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bad {
    source: String,
    path: Option<String>,
    lines: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(untagged)]
enum Passing {
    Plain(String),
    Located { path: String, source: String },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Examples {
    bad: Vec<Bad>,
    good: Vec<Passing>,
    near: Vec<Passing>,
}

mod partial;
use partial::unread;
pub use partial::{PartialFile, UnreadRange};

#[must_use = "inspect incomplete files together with findings"]
#[derive(Debug, Default)]
pub struct Scan {
    findings: Vec<Location>,
    partial_files: Vec<PartialFile>,
}

impl Scan {
    fn record_partial(&mut self, file: &str, ranges: Vec<UnreadRange>) {
        let list = if let Some(previous) = self.partial_files.iter_mut().find(|p| p.file == file) {
            previous.ranges.extend(ranges);
            &mut previous.ranges
        } else {
            self.partial_files.push(PartialFile {
                file: file.to_owned(),
                ranges,
            });
            return;
        };
        list.sort_by_key(|r| (r.bytes.start, r.bytes.end));
        list.dedup();
    }

    pub fn into_parts(self) -> (Vec<Location>, Vec<PartialFile>) {
        (self.findings, self.partial_files)
    }
}

pub struct Engine {
    rules: Vec<Rule>,
    #[cfg(test)]
    parses: std::sync::atomic::AtomicUsize,
}

impl Engine {
    pub fn scan_project(
        &self,
        files: &std::collections::BTreeMap<String, String>,
    ) -> Result<Scan, String> {
        let mut run = facts::Run::new(files)?;
        let mut scan = Scan::default();
        for rule in &self.rules {
            if let Some(input) = rule.input {
                scan.findings
                    .extend(project_matches(rule, input, &mut run)?);
            }
        }
        Ok(scan)
    }

    pub fn ids(&self) -> std::collections::BTreeSet<String> {
        self.rules
            .iter()
            .map(|rule| rule.config.id.clone())
            .collect()
    }

    /// A test of this module proves the examples of the embedded files, so a run does not repeat them.
    pub fn embedded() -> Result<Self, String> {
        Self::read(FILES, false)
    }

    /// The rules of the languages that `paths` name.
    pub fn embedded_for<'a>(paths: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let endings: std::collections::BTreeSet<String> = paths
            .into_iter()
            .filter_map(|path| match reading(path)? {
                Reading::Syntax => language(path).map(rule_ending),
                Reading::Settings => Some(rule_ending(Language::Json)),
            })
            .collect();
        let wanted: Vec<_> = FILES
            .iter()
            .filter(|(name, _)| endings.iter().any(|ending| name.ends_with(ending)))
            .copied()
            .collect();
        Self::read(&wanted, false)
    }

    pub fn reads_file(&self, path: &str, context: Context) -> bool {
        if reading(path) == Some(Reading::Settings) {
            return self.rules.iter().any(|rule| rule.input.is_some());
        }
        self.rules.iter().any(|rule| reads(rule, path, context))
    }

    #[cfg(test)]
    fn load(files: &[(&str, &str)]) -> Result<Self, String> {
        Self::read(files, true)
    }

    fn read(files: &[(&str, &str)], with_examples: bool) -> Result<Self, String> {
        let mut rules = Vec::new();
        for &(name, text) in files {
            compile(name, text, with_examples, &mut rules).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(Self {
            rules,
            #[cfg(test)]
            parses: std::sync::atomic::AtomicUsize::new(0),
        })
    }

    pub fn scan<'a>(
        &self,
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Scan, String> {
        self.scan_with_context(
            files
                .into_iter()
                .map(|(path, text)| (path, text, Context::default())),
        )
    }

    pub fn reads(&self, id: &str, file: &str, context: Context) -> bool {
        self.rules
            .iter()
            .any(|rule| rule.config.id == id && reads(rule, file, context))
    }

    pub fn scan_with_context<'a>(
        &self,
        files: impl IntoIterator<Item = (&'a str, &'a str, Context)>,
    ) -> Result<Scan, String> {
        let mut scan = Scan::default();
        for (file, source, context) in files {
            let Some(lang) = language(file) else { continue };
            let rules = self.rules.iter().filter(|r| {
                r.input.is_none() && r.config.language == lang && r.scope.reads(file, context)
            });
            if rules.clone().next().is_none() {
                continue;
            }
            #[cfg(test)]
            self.parses
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let failed = |e| format!("{file}: parse failed: {e}");
            let mut doc = StrDoc::try_new(source, lang).map_err(failed)?;
            if doc.tree.root_node().has_error()
                && let Some(plain) = without_ampersands(&doc.tree, source, lang)
            {
                let whole = StrDoc::try_new(&plain, lang).map_err(failed)?;
                if !whole.tree.root_node().has_error() {
                    doc = whole;
                }
            }
            if lang == Language::Yaml && is_too_deep(&doc.tree) {
                return Err(format!(
                    "{file}: more than {YAML_LEVELS} levels in the tree"
                ));
            }
            let partial = doc.tree.root_node().has_error();
            let tree = Tree::doc(View::new(doc));
            let facts = scope::Facts::new(file, &tree, context);
            for rule in rules.filter(|r| facts.accepts(r.scope)) {
                for line in lines(&tree, rule, Some(&facts))? {
                    scan.findings.push(Location {
                        file: file.to_owned(),
                        line: Some(line),
                        rule: Some(rule.config.id.clone()),
                        message: None,
                    });
                }
            }
            if partial {
                scan.record_partial(file, facts.unread);
            }
        }
        Ok(scan)
    }
}

/// The grammar of JSX stops at a plain `&` in a text, which React shows as it is. The copy holds a
/// `+` for each one inside an unread part, so each place in it stays the same.
fn without_ampersands(tree: &tree_sitter::Tree, source: &str, lang: Language) -> Option<String> {
    if !matches!(lang, Language::Tsx | Language::JavaScript) || !source.contains('&') {
        return None;
    }
    let mut unread: Option<std::ops::Range<usize>> = None;
    let mut open = vec![tree.root_node()];
    while let Some(node) = open.pop() {
        if node.is_error() || node.is_missing() {
            let found = node.byte_range();
            unread = Some(match unread {
                Some(known) => known.start.min(found.start)..known.end.max(found.end),
                None => found,
            });
        } else if node.has_error() {
            let mut cursor = node.walk();
            open.extend(node.children(&mut cursor));
        }
    }
    let unread = unread?;
    let bytes = source.as_bytes();
    let is_plain = |at: usize| {
        let rest = source.get(at + 1..).unwrap_or_default();
        let name = rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '#');
        let is_entity = name.len() < rest.len() && name.starts_with(';');
        let is_double =
            rest.starts_with('&') || at.checked_sub(1).map(|at| bytes.get(at)) == Some(Some(&b'&'));
        !is_entity && !is_double
    };
    let copy = source.char_indices().map(|(at, c)| {
        let is_unread = c == '&' && unread.contains(&at);
        if is_unread && is_plain(at) { '+' } else { c }
    });
    Some(copy.collect())
}

/// A rule for YAML calls itself for each level. The stack of a thread held 2,000 levels and not 3,000.
const YAML_LEVELS: u32 = 1_000;

fn is_too_deep(tree: &tree_sitter::Tree) -> bool {
    let mut cursor = tree.walk();
    loop {
        if cursor.depth() > YAML_LEVELS {
            return true;
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return false;
            }
        }
    }
}

fn reads(rule: &Rule, file: &str, context: Context) -> bool {
    rule.input.is_none()
        && Some(rule.config.language) == language(file)
        && rule.scope.reads(file, context)
}

/// The end of the file name of each rule for this language. `schema::documents` holds the build to it.
fn rule_ending(language: Language) -> String {
    let name = match language {
        Language::Tsx => Language::TypeScript,
        other => other,
    };
    format!(".{}.yml", name.to_string().to_ascii_lowercase())
}

fn project_matches(
    rule: &Rule,
    input: facts::Input,
    run: &mut facts::Run,
) -> Result<Vec<Location>, String> {
    let mut hits = Vec::new();
    for record in run.records(input)? {
        if !lines(&record.tree, rule, None)?.is_empty() {
            hits.push(Location {
                file: record.file.clone(),
                line: Some(record.line),
                rule: Some(rule.config.id.clone()),
                message: None,
            });
        }
    }
    Ok(hits)
}

fn compile(
    name: &str,
    text: &str,
    with_examples: bool,
    rules: &mut Vec<Rule>,
) -> Result<(), String> {
    let (mut yaml, examples, scope) = schema::documents(name, text)?;
    let input = yaml
        .as_object_mut()
        .and_then(|obj| obj.remove("facts"))
        .map(serde_json::from_value::<facts::Input>)
        .transpose()
        .map_err(|e| e.to_string())?;
    tokens::expand(&mut yaml)?;
    let through = yaml
        .as_object_mut()
        .and_then(|obj| obj.remove("through"))
        .map(serde_json::from_value::<String>)
        .transpose()
        .map_err(|e| e.to_string())?;
    let once_per_line = yaml
        .as_object_mut()
        .and_then(|obj| obj.remove("oncePerLine"))
        .map(serde_json::from_value::<OncePerLine>)
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or(OncePerLine::Enabled(false));
    let mut pattern = |key: &str| {
        yaml.as_object_mut()
            .and_then(|obj| obj.remove(key))
            .map(|value| {
                fancy_regex::Regex::new(
                    value
                        .as_str()
                        .ok_or_else(|| format!("{key} needs a pattern"))?,
                )
                .map_err(|e| e.to_string())
            })
            .transpose()
    };
    let unread_context = pattern("unreadContext")?;
    let requires_import = pattern("requiresImport")?;
    let requires_text = pattern("requiresText")?;
    let tokens = yaml
        .as_object_mut()
        .and_then(|obj| obj.remove("tokens"))
        .map(serde_json::from_value::<tokens::Tokens>)
        .transpose()
        .map_err(|e| e.to_string())?;
    let syntax = yaml
        .as_object_mut()
        .and_then(|obj| obj.remove("syntax"))
        .map(serde_json::from_value::<Syntax>)
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let imports = yaml
        .as_object_mut()
        .and_then(|obj| obj.remove("imports"))
        .map(serde_json::from_value::<std::collections::BTreeMap<String, imports::Targets>>)
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let when = yaml
        .as_object_mut()
        .and_then(|obj| obj.remove("when"))
        .map(serde_json::from_value::<std::collections::BTreeMap<String, scope::Condition>>)
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let constants = yaml
        .as_object_mut()
        .and_then(|obj| obj.remove("constants"))
        .map(serde_json::from_value::<std::collections::BTreeMap<String, constants::Condition>>)
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let file_rule = yaml.as_object_mut().and_then(|obj| obj.remove("fileRule"));
    let mut config: SerializableRuleConfig<Language> =
        serde_json::from_value(yaml).map_err(|e| e.to_string())?;
    let examples: Option<Examples> = with_examples
        .then(|| from_str(examples).map_err(|e| e.to_string()))
        .transpose()?;
    if rules.iter().any(|rule| {
        rule.config.id == config.id
            && (rule.config.language == config.language
                || (config.language == Language::TypeScript
                    && rule.config.language == Language::Tsx))
    }) {
        return Err(format!(
            "duplicate rule {} for {}",
            config.id, config.language
        ));
    }
    let mut languages = vec![config.language];
    if config.language == Language::TypeScript {
        languages.push(Language::Tsx);
    }
    for lang in languages {
        if lang == Language::TypeScript && matches!(scope, Scope::Jsx | Scope::Loading) {
            continue;
        }
        config.language = lang;
        let compiled =
            RuleConfig::try_from(config.clone(), &GlobalRules::default()).map_err(|e| {
                let patterns = text.split_once("\n---\n").map_or(text, |(rule, _)| rule);
                format!("rule {} ({lang}): {e:?}\n{patterns}", config.id)
            })?;
        if let Some(name) = &through
            && !compiled.matcher.defined_vars().contains(name.as_str())
        {
            return Err(format!("unbound end capture {name}"));
        }
        if let OncePerLine::Capture(name) = &once_per_line
            && !compiled.matcher.defined_vars().contains(name.as_str())
        {
            return Err(format!("unbound line capture {name}"));
        }
        for (name, targets) in &imports {
            if targets.names().is_empty()
                || targets.names().iter().any(String::is_empty)
                || !compiled.matcher.defined_vars().contains(name.as_str())
            {
                return Err(format!("invalid import capture {name}"));
            }
        }
        for var in when.keys() {
            if !compiled.matcher.defined_vars().contains(var.as_str()) {
                return Err(format!("unbound scope capture {var}"));
            }
        }
        for var in constants.keys() {
            if !compiled.matcher.defined_vars().contains(var.as_str()) {
                return Err(format!("unbound constant capture {var}"));
            }
        }
        let file_rule = if let Some(guard) = &file_rule {
            let capture = guard["capture"]
                .as_str()
                .ok_or("fileRule requires a capture")?;
            if !compiled.matcher.defined_vars().contains(capture) {
                return Err(format!("unbound fileRule capture {capture}"));
            }
            let raw: SerializableRuleConfig<Language> = serde_json::from_value(serde_json::json!({
                "id":config.id, "language":lang, "rule":guard["rule"]
            }))
            .map_err(|e| e.to_string())?;
            Some((
                capture.to_owned(),
                RuleConfig::try_from(raw, &GlobalRules::default())
                    .map_err(|e| format!("fileRule: {e:?}"))?,
            ))
        } else {
            None
        };
        let rule = Rule {
            input,
            file_rule,
            syntax,
            tokens,
            through: through.clone(),
            unread_context: unread_context.clone(),
            requires_import: requires_import.clone(),
            requires_text: requires_text.clone(),
            once_per_line: once_per_line.clone(),
            scope,
            imports: imports.clone(),
            when: when.clone(),
            config: compiled,
            constants: constants.clone(),
        };
        if let Some(examples) = &examples
            && (lang != Language::TypeScript
                || matches!(
                    scope,
                    Scope::Production
                        | Scope::Owned
                        | Scope::Test
                        | Scope::Journey
                        | Scope::TestOrE2e
                ))
        {
            examples.check(&rule).map_err(|e| format!("{lang}: {e}"))?;
        }
        rules.push(rule);
    }
    Ok(())
}

impl Examples {
    fn check(&self, rule: &Rule) -> Result<(), String> {
        if self.bad.is_empty() || self.good.is_empty() || self.near.is_empty() {
            return Err("bad, good and near must each contain examples".into());
        }
        for bad in &self.bad {
            if bad.lines.is_empty() {
                return Err("bad example needs expected lines".into());
            }
            check_example(rule, "bad", bad.path.as_deref(), &bad.source, &bad.lines)?;
        }
        for (kind, cases) in [("good", &self.good), ("near", &self.near)] {
            for case in cases {
                let (path, source) = match case {
                    Passing::Plain(s) => (None, s),
                    Passing::Located { path, source } => (Some(path.as_str()), source),
                };
                check_example(rule, kind, path, source, &[])?;
            }
        }
        for condition in rule.when.values() {
            let terms = match condition {
                scope::Condition::Folders(terms) => terms.as_slice(),
                scope::Condition::ExceptStemSuffix(term) => std::slice::from_ref(term),
                _ => continue,
            };
            for term in terms {
                let uses = |file: &str| match condition {
                    scope::Condition::Folders(_) => file
                        .rsplit('/')
                        .skip(1)
                        .any(|part| part.eq_ignore_ascii_case(term)),
                    _ => std::path::Path::new(file)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .is_some_and(|stem| {
                            stem.to_ascii_lowercase()
                                .contains(&term.to_ascii_lowercase())
                        }),
                };
                if !self
                    .bad
                    .iter()
                    .any(|bad| bad.path.as_deref().is_some_and(uses))
                    || !self
                        .near
                        .iter()
                        .any(|case| matches!(case,Passing::Located{path,..} if uses(path)))
                {
                    return Err(format!("path term {term} needs a bad and a near example"));
                }
            }
        }
        Ok(())
    }
}

fn check_example(
    rule: &Rule,
    kind: &str,
    path: Option<&str>,
    source: &str,
    expected: &[u32],
) -> Result<(), String> {
    if let Some(input) = rule.input {
        let files = serde_json::from_str(source).map_err(|e| format!("{kind} input files: {e}"))?;
        let path = path.ok_or_else(|| format!("{kind} project example needs a path"))?;
        let hits = project_matches(rule, input, &mut facts::Run::new(&files)?)?;
        if hits.iter().any(|hit| hit.file != path)
            || hits
                .iter()
                .filter_map(|hit| hit.line)
                .ne(expected.iter().copied())
        {
            return Err(format!(
                "{kind}: expected {path} {expected:?}, got {hits:?} for {source}"
            ));
        }
        return Ok(());
    }
    let tree = parse(rule.config.language, source).map_err(|e| format!("{kind}: {e}"))?;
    if !rule.when.is_empty() && path.is_none_or(str::is_empty) {
        return Err(format!("{kind} example requires a path for when"));
    }
    let context = Context {
        ui: true,
        library: rule.scope == Scope::Library,
        ..Context::default()
    };
    let file = path.unwrap_or("sample.test.ts");
    let facts = scope::Facts::new(file, &tree, context);
    let actual = if (path.is_some()
        && (!rule.scope.reads(file, context) || !facts.accepts(rule.scope)))
        || (rule.scope == Scope::Journey && !facts.accepts(rule.scope))
    {
        Vec::new()
    } else {
        lines(&tree, rule, Some(&facts))?
    };
    if actual != expected {
        return Err(format!(
            "{kind}: expected lines {expected:?}, got {actual:?} for {source}"
        ));
    }
    Ok(())
}

fn parse(lang: Language, source: &str) -> Result<Tree, String> {
    let doc = StrDoc::try_new(source, lang).map_err(|e| format!("parse failed: {e}"))?;
    if doc.tree.root_node().has_error() {
        return Err(format!("cannot parse {lang} source"));
    }
    Ok(Tree::doc(View::new(doc)))
}

fn uncertain(tree: &Tree, rule: &Rule) -> Result<Vec<std::ops::Range<usize>>, String> {
    let mut ranges = Vec::new();
    let Some(context) = &rule.unread_context else {
        return Ok(ranges);
    };
    if !tree.root().get_inner_node().damaged() {
        return Ok(ranges);
    }
    for error in tree.root().dfs().filter(|n| n.is_error() || n.is_missing()) {
        // A stray semicolon can make the parser attach the next statement
        // as the value of an unfinished declaration. Its contents are intact.
        if error.text() == ";"
            && error.parent().is_some_and(|p| {
                p.kind() == "variable_declarator"
                    && p.field("value").is_some_and(|v| {
                        v.start_pos().line() > error.end_pos().line()
                            && !v.get_inner_node().damaged()
                    })
            })
        {
            continue;
        }
        let mut region = error.clone();
        for outer in error.ancestors() {
            if matches!(
                outer.kind().as_ref(),
                "program" | "source_file" | "statement_block" | "block" | "module"
            ) {
                if context
                    .is_match(region.text().as_ref())
                    .map_err(|e| e.to_string())?
                {
                    ranges.push(region.range().start..outer.range().end);
                }
                break;
            }
            region = outer;
        }
        if region.parent().is_none()
            && context
                .is_match(region.text().as_ref())
                .map_err(|e| e.to_string())?
        {
            ranges.push(region.range());
        }
    }
    Ok(ranges)
}

fn lines(tree: &Tree, rule: &Rule, facts: Option<&scope::Facts<'_>>) -> Result<Vec<u32>, String> {
    let unread = facts.map_or(&[][..], |file| file.unread.as_slice());
    if let Some(pattern) = &rule.requires_text
        && !pattern
            .is_match(tree.root().text().as_ref())
            .map_err(|e| e.to_string())?
    {
        return Ok(Vec::new());
    }
    if let Some(pattern) = &rule.requires_import {
        let mut found = false;
        for import in tree.root().dfs().filter(|n| {
            matches!(
                n.kind().as_ref(),
                "import_statement" | "import_from_statement"
            )
        }) {
            if !partial::overlaps(unread, import.range())
                && pattern
                    .is_match(import.text().as_ref())
                    .map_err(|e| e.to_string())?
            {
                found = true;
                break;
            }
        }
        if !found {
            return Ok(Vec::new());
        }
    }
    let uncertain = uncertain(tree, rule)?;
    let mut end = 0;
    let expressions = Tree::doc(tree.root().get_doc().with(rule.syntax));
    let mut seen = std::collections::BTreeSet::new();
    let mut result = Vec::new();
    let file_matches = std::cell::OnceCell::new();
    let bindings = std::cell::LazyCell::new(|| flow::Bindings::literals(&expressions.root()));
    for m in expressions
        .root()
        .find_all(&rule.config.matcher)
        .filter(|m| {
            rule.file_rule.as_ref().is_none_or(|(name, guard)| {
                m.get_env().get_match(name).is_none()
                    || *file_matches.get_or_init(|| expressions.root().matches(&guard.matcher))
            })
        })
        .filter(|m| !uncertain.iter().any(|r| r.contains(&m.range().start)))
        .filter(|m| {
            !m.dfs().any(|n| n.is_error() || n.is_missing())
                || matches!(
                    rule.tokens,
                    Some(tokens::Tokens::Config | tokens::Tokens::Properties)
                )
        })
        .filter(|m| {
            facts.is_none_or(|file| {
                (matches!(
                    rule.tokens,
                    Some(tokens::Tokens::Config | tokens::Tokens::Properties)
                ) || !partial::overlaps(unread, m.range()))
                    && rule.imports.iter().all(|(name, targets)| {
                        m.get_env()
                            .get_match(name)
                            .is_none_or(|node| file.resolves(node, targets))
                    })
                    && rule.when.iter().all(|(name, condition)| {
                        m.get_env().get_match(name).is_none() || file.allows(condition)
                    })
            })
        })
        .filter(|m| {
            rule.constants.iter().all(|(name, condition)| {
                m.get_env()
                    .get_match(name)
                    .is_none_or(|node| condition.accepts(node, &bindings))
            })
        })
    {
        if m.range().start < end {
            continue;
        }
        if let Some(name) = &rule.through
            && let Some(last) = m.get_env().get_match(name)
        {
            end = last.range().end;
        }
        let event = if matches!(rule.tokens, Some(tokens::Tokens::Drag)) {
            m.get_env().get_match("MOVE").and_then(|n| {
                bindings.literal(n, |v| constants::Condition::MoveEvent.accepts(v, &bindings))
            })
        } else {
            None
        };
        let start = if let Some(event) = &event {
            event.start_pos().line()
        } else if rule.scope == Scope::Module && m.parent().is_none() {
            0
        } else {
            m.start_pos().line()
        };
        let offsets = if matches!(rule.tokens, Some(tokens::Tokens::MacroCases))
            && m.kind() == "token_tree"
        {
            let mut offsets = Vec::new();
            for args in m.dfs().filter(|n| {
                n.kind() == "token_tree"
                    && n.prev()
                        .is_some_and(|prev| prev.text() == "proptest_config")
            }) {
                let text = args.text();
                let code = format!("use proptest::*; fn check() {{ let _ = {text}; }}");
                let expression = parse(Language::Rust, &code)?;
                for line in lines(&expression, rule, None)? {
                    offsets.push(args.start_pos().line() - start + line as usize - 1);
                }
            }
            offsets
        } else if let Some(tokens) = rule.tokens {
            tokens.lines(&m, event.as_ref().map(|v| v.range().start), unread)?
        } else {
            vec![0]
        };
        for offset in offsets {
            let line = start + offset + 1;
            if matches!(rule.tokens, Some(tokens::Tokens::WebStyle))
                && let Some(call) = tokens::class_helper(&m)
                && !seen.insert((line, call.to_string()))
            {
                continue;
            }
            if let OncePerLine::Capture(name) = &rule.once_per_line
                && let Some(key) = m.get_env().get_match(name)
                && !seen.insert((line, key.text().into_owned()))
            {
                continue;
            }
            result.push(u32::try_from(line).map_err(|e| e.to_string())?);
        }
    }
    result.sort_unstable();
    if matches!(rule.once_per_line, OncePerLine::Enabled(true)) {
        result.dedup();
    }
    Ok(result)
}

pub(crate) fn production(path: &str) -> bool {
    !path.split('/').any(|part| {
        matches!(
            part,
            ".agents"
                | "test"
                | "tests"
                | "integration_test"
                | "test_driver"
                | "__tests__"
                | "conftest.py"
        ) || part.ends_with("Tests")
            || part.contains(".test.")
            || part.contains(".spec.")
            || (part.starts_with("test_") && part.ends_with(".py"))
            || part.ends_with("_test.py")
            || part.ends_with("_test.dart")
            || part.ends_with("Tests.swift")
    })
}

fn language(path: &str) -> Option<Language> {
    match path.rsplit('/').next()?.rsplit_once('.')?.1 {
        "ts" | "mts" | "cts" => Some(Language::TypeScript),
        "tsx" => Some(Language::Tsx),
        "js" | "jsx" | "mjs" | "cjs" => Some(Language::JavaScript),
        "py" | "pyi" => Some(Language::Python),
        "dart" => Some(Language::Dart),
        "sh" | "bash" => Some(Language::Bash),
        "json" | "arb" => Some(Language::Json),
        "html" => Some(Language::Html),
        "css" | "scss" | "less" => Some(Language::Css),
        "yaml" | "yml" => Some(Language::Yaml),
        "rs" => Some(Language::Rust),
        "swift" => Some(Language::Swift),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
