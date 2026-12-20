use crate::report::Location;
use ast_grep_config::{GlobalRules, RuleConfig, SerializableRuleConfig, from_str};
use ast_grep_core::{AstGrep, tree_sitter::StrDoc};
use ast_grep_language::SupportLang as Language;
use serde::Deserialize;

mod constants;
mod imports;
mod schema;
mod scope;
mod view;
use view::{Syntax, View};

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
    syntax: Syntax,
    once_per_line: OncePerLine,
    scope: Scope,
    imports: std::collections::BTreeMap<String, Vec<String>>,
    when: std::collections::BTreeMap<String, scope::Condition>,
    config: RuleConfig<Language>,
    constants: std::collections::BTreeMap<String, constants::Condition>,
}
type Tree = AstGrep<View>;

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

#[derive(Debug)]
pub struct PartialFile {
    pub file: String,
    /// One-based inclusive ranges of syntax errors or missing tokens.
    pub ranges: Vec<std::ops::RangeInclusive<usize>>,
}

#[must_use = "inspect incomplete files together with findings"]
#[derive(Debug, Default)]
pub struct Scan {
    findings: Vec<Location>,
    partial_files: Vec<PartialFile>,
}

impl Scan {
    pub fn into_parts(self) -> (Vec<Location>, Vec<PartialFile>) {
        (self.findings, self.partial_files)
    }
}

fn unread(tree: &Tree) -> Vec<std::ops::RangeInclusive<usize>> {
    let mut ranges = Vec::new();
    for node in tree.root().dfs().filter(|n| n.is_error() || n.is_missing()) {
        if node.ancestors().any(|n| n.is_error()) {
            continue;
        }
        let start = node.start_pos().line() + 1;
        let end = node.end_pos();
        let last = end.line() + usize::from(end.column(&node) > 0);
        ranges.push(start..=start.max(last));
    }
    ranges.dedup();
    ranges
}

pub struct Engine {
    rules: Vec<Rule>,
    #[cfg(test)]
    parses: std::cell::Cell<usize>,
}

impl Engine {
    pub fn embedded() -> Result<Self, String> {
        Self::load(FILES)
    }

    fn load(files: &[(&str, &str)]) -> Result<Self, String> {
        let mut rules = Vec::new();
        for &(name, text) in files {
            compile(name, text, &mut rules).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(Self {
            rules,
            #[cfg(test)]
            parses: std::cell::Cell::new(0),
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

    pub fn scan_with_context<'a>(
        &self,
        files: impl IntoIterator<Item = (&'a str, &'a str, Context)>,
    ) -> Result<Scan, String> {
        let mut scan = Scan::default();
        for (file, source, context) in files {
            let Some(lang) = language(file) else { continue };
            let rules = self
                .rules
                .iter()
                .filter(|r| r.config.language == lang && r.scope.reads(file, context));
            if rules.clone().next().is_none() {
                continue;
            }
            #[cfg(test)]
            self.parses.set(self.parses.get() + 1);
            let doc =
                StrDoc::try_new(source, lang).map_err(|e| format!("{file}: parse failed: {e}"))?;
            let partial = doc.tree.root_node().has_error();
            let tree = Tree::doc(View::new(doc));
            if partial {
                scan.partial_files.push(PartialFile {
                    file: file.to_owned(),
                    ranges: unread(&tree),
                });
            }
            let facts = scope::Facts::new(file, &tree, context);
            for rule in rules.filter(|r| facts.accepts(r.scope)) {
                for line in lines(&tree, rule, Some(&facts))? {
                    scan.findings.push(Location {
                        file: file.to_owned(),
                        line: Some(line),
                        rule: Some(rule.config.id.clone()),
                    });
                }
            }
        }
        Ok(scan)
    }
}

fn compile(name: &str, text: &str, rules: &mut Vec<Rule>) -> Result<(), String> {
    let (mut yaml, examples, scope) = schema::documents(name, text)?;
    let once_per_line = yaml
        .as_object_mut()
        .and_then(|obj| obj.remove("oncePerLine"))
        .map(serde_json::from_value::<OncePerLine>)
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or(OncePerLine::Enabled(false));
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
        .map(serde_json::from_value::<std::collections::BTreeMap<String, Vec<String>>>)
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
    let mut config: SerializableRuleConfig<Language> =
        serde_json::from_value(yaml).map_err(|e| e.to_string())?;
    let examples: Examples = from_str(examples).map_err(|e| e.to_string())?;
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
        if let OncePerLine::Capture(name) = &once_per_line
            && !compiled.matcher.defined_vars().contains(name.as_str())
        {
            return Err(format!("unbound line capture {name}"));
        }
        for (name, targets) in &imports {
            if targets.is_empty()
                || targets.iter().any(String::is_empty)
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
        let rule = Rule {
            syntax,
            once_per_line: once_per_line.clone(),
            scope,
            imports: imports.clone(),
            when: when.clone(),
            config: compiled,
            constants: constants.clone(),
        };
        if lang != Language::TypeScript
            || matches!(
                scope,
                Scope::Production | Scope::Owned | Scope::Test | Scope::Journey | Scope::TestOrE2e
            )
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

fn lines(tree: &Tree, rule: &Rule, facts: Option<&scope::Facts<'_>>) -> Result<Vec<u32>, String> {
    let expressions = Tree::doc(tree.root().get_doc().with(rule.syntax));
    let mut seen = std::collections::BTreeSet::new();
    let mut result = expressions
        .root()
        .find_all(&rule.config.matcher)
        .filter(|m| !m.dfs().any(|n| n.is_error() || n.is_missing()))
        .filter(|m| {
            facts.is_none_or(|file| {
                rule.imports.iter().all(|(name, targets)| {
                    m.get_env()
                        .get_match(name)
                        .is_none_or(|node| file.resolves(node, targets))
                }) && rule.when.iter().all(|(name, condition)| {
                    m.get_env().get_match(name).is_none() || file.allows(condition)
                })
            })
        })
        .filter(|m| {
            rule.constants.iter().all(|(name, condition)| {
                m.get_env()
                    .get_match(name)
                    .is_none_or(|node| condition.accepts(node))
            })
        })
        .filter(|m| match &rule.once_per_line {
            OncePerLine::Capture(name) => m
                .get_env()
                .get_match(name)
                .is_none_or(|key| seen.insert((m.start_pos().line(), key.text().into_owned()))),
            OncePerLine::Enabled(_) => true,
        })
        .map(|m| {
            // The Python module node starts after leading whitespace.
            if rule.scope == Scope::Module && m.parent().is_none() {
                return Ok(1);
            }
            u32::try_from(m.start_pos().line() + 1).map_err(|e| e.to_string())
        })
        .collect::<Result<Vec<_>, String>>()?;
    if matches!(rule.once_per_line, OncePerLine::Enabled(true)) {
        result.dedup();
    }
    Ok(result)
}

fn production(path: &str) -> bool {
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
    match std::path::Path::new(path).extension()?.to_str()? {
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
