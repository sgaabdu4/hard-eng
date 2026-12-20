use super::{Tree, View};
use std::ops::Range;
type Node<'a> = ast_grep_core::Node<'a, View>;

struct Binding {
    local: String,
    target: Option<String>,
    region: Range<usize>,
}

#[derive(Default)]
pub(super) struct Imports(Vec<Binding>);

impl Imports {
    pub(super) fn read(tree: &Tree) -> Self {
        let mut names = Self::default();
        let root = tree.root();
        let python = root.kind() == "module";
        for node in root.dfs() {
            match node.kind().as_ref() {
                "import_statement" | "import_from_statement" if python => names.python(&node),
                "import_statement" => names.web(&node),
                "import_specification" => names.dart(&node),
                "assignment" if python => {
                    if let Some(left) = node.field("left") {
                        names.shadow(&node, &left, node.range().start);
                    }
                }
                "function_definition" if python => {
                    if let Some(name) = node.field("name") {
                        names.shadow(&node, &name, node.range().start);
                    }
                    if let Some(params) = node.field("parameters") {
                        for p in params.children().filter(|p| p.is_named()) {
                            let name = p
                                .field("name")
                                .or_else(|| p.children().find(|x| x.kind() == "identifier"))
                                .unwrap_or(p);
                            names.shadow(&params, &name, params.range().start);
                        }
                    }
                }
                _ => (),
            }
        }
        names
    }
    fn record(&mut self, n: &Node, local: &str, target: Option<String>, start: usize) {
        let end = n
            .ancestors()
            .find(|a| {
                matches!(
                    a.kind().as_ref(),
                    "function_definition" | "module" | "program" | "source_file"
                )
            })
            .map_or(usize::MAX, |a| a.range().end);
        self.0.push(Binding {
            local: local.into(),
            target,
            region: start..end,
        });
    }
    fn shadow(&mut self, n: &Node, left: &Node, start: usize) {
        if left.kind() == "identifier" {
            self.record(n, &left.text(), None, start);
        } else if matches!(
            left.kind().as_ref(),
            "pattern_list" | "tuple_pattern" | "list_pattern"
        ) {
            for child in left.children().filter(|x| x.is_named()) {
                self.shadow(n, &child, start);
            }
        }
    }
    fn python(&mut self, n: &Node) {
        let module = n.field("module_name");
        for part in n.children().filter(|p| p.is_named()) {
            if module.as_ref().is_some_and(|m| m.range() == part.range()) {
                continue;
            }
            let start = n.range().end;
            if part.kind() == "wildcard_import" {
                if let Some(m) = &module {
                    self.record(n, "*", Some(m.text().into_owned()), start);
                }
                continue;
            }
            if !matches!(part.kind().as_ref(), "aliased_import" | "dotted_name") {
                continue;
            }
            let name = part.field("name").unwrap_or_else(|| part.clone()).text();
            let alias = part.field("alias").map(|a| a.text());
            let local = alias
                .as_deref()
                .unwrap_or_else(|| name.split('.').next().unwrap_or_default());
            let target = if let Some(m) = &module {
                format!("{}.{name}", m.text())
            } else if alias.is_some() {
                name.to_string()
            } else {
                local.to_owned()
            };
            self.record(n, local, Some(target), start);
        }
    }
    fn web(&mut self, n: &Node) {
        let Some(src) = n.field("source") else { return };
        let raw = src.text();
        let package = raw.trim_matches(['\'', '"']);
        for spec in n.dfs().filter(|s| s.kind() == "import_specifier") {
            if let Some(name) = spec.field("name") {
                let alias = spec.field("alias").unwrap_or_else(|| name.clone());
                self.record(
                    n,
                    &alias.text(),
                    Some(format!("{package}.{}", name.text())),
                    n.range().end,
                );
            }
        }
    }
    fn dart(&mut self, n: &Node) {
        if let (Some(uri), Some(alias)) = (n.field("uri"), n.field("alias")) {
            self.record(
                n,
                &alias.text(),
                Some(uri.text().trim_matches(['\'', '"']).to_owned()),
                n.range().end,
            );
        }
    }
    pub(super) fn matches(&self, n: &Node, targets: &[String]) -> bool {
        let raw = n.text();
        let name = raw.split_whitespace().collect::<String>();
        let (head, tail) = name
            .split_once('.')
            .map_or((name.as_str(), ""), |(a, b)| (a, b));
        let accepts = |s: &str| {
            targets.iter().any(|t| {
                t == s
                    || t.strip_prefix("*.")
                        .is_some_and(|suffix| s.rsplit('.').next() == Some(suffix))
            })
        };
        let active = || {
            self.0
                .iter()
                .rev()
                .filter(|b| b.region.contains(&n.range().start))
        };
        if let Some(binding) = active().find(|b| b.local == head) {
            return binding.target.as_ref().is_some_and(|s| {
                if tail.is_empty() {
                    accepts(s)
                } else {
                    accepts(&format!("{s}.{tail}"))
                }
            });
        }
        accepts(&name)
            || active().any(|b| {
                b.local == "*"
                    && b.target
                        .as_ref()
                        .is_some_and(|m| accepts(&format!("{m}.{name}")))
            })
    }
}
