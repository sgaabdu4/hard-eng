use crate::report::Location;
use ast_grep_config::{GlobalRules, RuleConfig, SerializableRuleConfig, from_str};
use ast_grep_core::{AstGrep, tree_sitter::StrDoc};
use ast_grep_language::SupportLang as Language;
use serde::Deserialize;

mod constants;
mod schema;
mod scope;

use schema::Scope;
pub use scope::Context;

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/rules.rs"));

struct Rule {
    scope: Scope,
    when: std::collections::BTreeMap<String, scope::Condition>,
    config: RuleConfig<Language>,
    constants: std::collections::BTreeMap<String, constants::Condition>,
}
type Tree = AstGrep<StrDoc<Language>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bad {
    source: String,
    lines: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Examples {
    bad: Vec<Bad>,
    good: Vec<String>,
    near: Vec<String>,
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
    ) -> Result<Vec<Location>, String> {
        self.scan_with_context(
            files
                .into_iter()
                .map(|(path, text)| (path, text, Context::default())),
        )
    }

    pub fn scan_with_context<'a>(
        &self,
        files: impl IntoIterator<Item = (&'a str, &'a str, Context)>,
    ) -> Result<Vec<Location>, String> {
        let mut hits = Vec::new();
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
            let tree = parse(lang, source).map_err(|e| format!("{file}: {e}"))?;
            let facts = scope::Facts::new(file, &tree, context);
            for rule in rules.filter(|r| facts.accepts(r.scope)) {
                for line in lines(&tree, rule, Some(&facts))? {
                    hits.push(Location {
                        file: file.to_owned(),
                        line: Some(line),
                        rule: Some(rule.config.id.clone()),
                    });
                }
            }
        }
        Ok(hits)
    }
}

fn compile(name: &str, text: &str, rules: &mut Vec<Rule>) -> Result<(), String> {
    let (mut yaml, examples, scope) = schema::documents(name, text)?;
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
        let compiled = RuleConfig::try_from(config.clone(), &GlobalRules::default())
            .map_err(|e| format!("{e:?}"))?;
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
            scope,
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
            check_example(rule, "bad", &bad.source, &bad.lines)?;
        }
        for (kind, cases) in [("good", &self.good), ("near", &self.near)] {
            for source in cases {
                check_example(rule, kind, source, &[])?;
            }
        }
        Ok(())
    }
}

fn check_example(rule: &Rule, kind: &str, source: &str, expected: &[u32]) -> Result<(), String> {
    let tree = parse(rule.config.language, source).map_err(|e| format!("{kind}: {e}"))?;
    let facts = matches!(rule.scope, Scope::TestOrE2e | Scope::Journey)
        .then(|| scope::Facts::new("sample.test.ts", &tree, Context::default()));
    let actual = if facts.as_ref().is_some_and(|file| !file.accepts(rule.scope)) {
        Vec::new()
    } else {
        lines(&tree, rule, facts.as_ref())?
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
    Ok(Tree::doc(doc))
}

fn lines(tree: &Tree, rule: &Rule, facts: Option<&scope::Facts<'_>>) -> Result<Vec<u32>, String> {
    tree.root()
        .find_all(&rule.config.matcher)
        .filter(|m| {
            facts.is_none_or(|file| {
                rule.when.iter().all(|(name, condition)| {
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
        .map(|m| {
            // The Python module node starts after leading whitespace.
            if rule.scope == Scope::Module && m.parent().is_none() {
                return Ok(1);
            }
            u32::try_from(m.start_pos().line() + 1).map_err(|e| e.to_string())
        })
        .collect()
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
        _ => None,
    }
}

#[cfg(test)]
mod tests;
