use crate::report::Location;
use ast_grep_config::{GlobalRules, RuleConfig, SerializableRuleConfig, from_str};
use ast_grep_core::{AstGrep, tree_sitter::StrDoc};
use ast_grep_language::SupportLang as Language;
use serde::Deserialize;

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/rules.rs"));

type Rule = RuleConfig<Language>;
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
        let mut hits = Vec::new();
        for (file, source) in files {
            let Some(lang) = language(file) else { continue };
            #[cfg(test)]
            self.parses.set(self.parses.get() + 1);
            let tree = parse(lang, source).map_err(|e| format!("{file}: {e}"))?;
            for rule in self.rules.iter().filter(|r| r.language == lang) {
                for line in lines(&tree, rule)? {
                    hits.push(Location {
                        file: file.to_owned(),
                        line: Some(line),
                        rule: Some(rule.id.clone()),
                    });
                }
            }
        }
        Ok(hits)
    }
}

fn compile(name: &str, text: &str, rules: &mut Vec<Rule>) -> Result<(), String> {
    let (yaml, examples) = text
        .split_once("\n---\n")
        .ok_or("missing --- before examples")?;
    let mut config: SerializableRuleConfig<Language> = from_str(yaml).map_err(|e| e.to_string())?;
    let examples: Examples = from_str(examples).map_err(|e| e.to_string())?;
    let suffix = match config.language {
        Language::TypeScript => "typescript",
        Language::JavaScript => "javascript",
        _ => return Err("expected TypeScript or JavaScript".into()),
    };
    let expected = format!("{}.{suffix}.yml", config.id);
    if name != expected {
        return Err(format!("expected filename {expected}"));
    }
    let mut languages = vec![config.language];
    if config.language == Language::TypeScript {
        languages.push(Language::Tsx);
    }
    for lang in languages {
        config.language = lang;
        let rule = Rule::try_from(config.clone(), &GlobalRules::default())
            .map_err(|e| format!("{e:?}"))?;
        examples.check(&rule).map_err(|e| format!("{lang}: {e}"))?;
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
    let tree = parse(rule.language, source).map_err(|e| format!("{kind}: {e}"))?;
    let actual = lines(&tree, rule)?;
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

fn lines(tree: &Tree, rule: &Rule) -> Result<Vec<u32>, String> {
    tree.root()
        .find_all(&rule.matcher)
        .map(|m| u32::try_from(m.start_pos().line() + 1).map_err(|e| e.to_string()))
        .collect()
}

fn language(path: &str) -> Option<Language> {
    if path.split('/').any(|part| {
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
    }) {
        return None;
    }
    match std::path::Path::new(path).extension()?.to_str()? {
        "ts" | "mts" | "cts" => Some(Language::TypeScript),
        "tsx" => Some(Language::Tsx),
        "js" | "jsx" | "mjs" | "cjs" => Some(Language::JavaScript),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
