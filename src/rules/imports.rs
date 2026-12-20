use super::{Tree, View};
use std::{cell::OnceCell, collections::BTreeMap, ops::Range};
type Node<'a> = ast_grep_core::Node<'a, View>;

#[derive(Clone, serde::Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Targets {
    Scoped(Vec<String>),
    Module { module: Vec<String> },
}

impl Targets {
    pub(super) fn names(&self) -> &[String] {
        match self {
            Self::Scoped(names) | Self::Module { module: names } => names,
        }
    }
}

struct Binding {
    id: usize,
    static_import: bool,
    target: Option<String>,
    region: Range<usize>,
    class: Option<Range<usize>>,
}

#[derive(Default)]
pub(super) struct Imports(BTreeMap<String, Vec<Binding>>);

fn python_class(n: &Node) -> Option<Range<usize>> {
    n.ancestors()
        .find(|p| {
            matches!(
                p.kind().as_ref(),
                "class_definition" | "function_definition"
            )
        })
        .filter(|p| p.kind() == "class_definition")
        .map(|p| p.range())
}

impl Imports {
    pub(super) fn read(tree: &Tree, unread: &[super::UnreadRange]) -> Self {
        let mut names = Self::default();
        let grouped = Tree::doc(tree.root().get_doc().with(super::Syntax::Groups));
        let root = grouped.root();
        let python = root.kind() == "module";
        for node in root.dfs() {
            if matches!(
                node.kind().as_ref(),
                "import_statement"
                    | "import_from_statement"
                    | "import_specification"
                    | "use_as_clause"
                    | "variable_declarator"
            ) && super::partial::overlaps(unread, node.range())
            {
                continue;
            }
            match node.kind().as_ref() {
                "import_statement" | "import_from_statement" if python => names.python(&node),
                "import_statement" => names.web(&node),
                "import_specification" => names.dart(&node),
                "use_as_clause" => names.rust(&node),
                "variable_declarator" => names.require(&node),
                "as_pattern_target" if python => {
                    for name in node.children().filter(|c| c.is_named()) {
                        names.shadow(&node, &name, node.range().end);
                    }
                }
                "assignment" | "for_statement" if python => {
                    if let Some(left) = node.field("left")
                        && node
                            .field("right")
                            .is_none_or(|rhs| rhs.text() != left.text())
                    {
                        if node.kind() == "assignment"
                            && left.kind() == "identifier"
                            && !node.ancestors().any(|p| {
                                matches!(
                                    p.kind().as_ref(),
                                    "function_definition" | "class_definition"
                                )
                            })
                            && let Some(right) = node.field("right").filter(|n| n.kind() == "call")
                            && let Some(callee) = right.field("function")
                            && names.matches(&callee, &["functools.lru_cache".into()], false, None)
                        {
                            names.record(
                                &node,
                                &left.text(),
                                Some("functools.lru_cache".into()),
                                node.range().end,
                            );
                        } else {
                            names.shadow(&node, &left, node.range().start);
                        }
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
                    "function_definition"
                        | "module"
                        | "program"
                        | "source_file"
                        | "class_definition"
                ) || (matches!(a.kind().as_ref(), "statement_block" | "switch_body")
                    && (n.kind() == "import_statement"
                        || (n.kind() == "variable_declarator"
                            && n.parent()
                                .is_some_and(|p| p.kind() == "lexical_declaration"))))
                    || (target.is_none()
                        && (matches!(a.kind().as_ref(), "if_statement" | "case_clause")
                            || (a.kind() == "except_clause" && n.kind() == "assignment")))
            })
            .map_or(usize::MAX, |a| a.range().end);
        self.0.entry(local.into()).or_default().push(Binding {
            id: n.node_id(),
            static_import: n.kind() == "import_statement",
            target,
            region: start..end,
            class: python_class(n),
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
    fn rust(&mut self, n: &Node) {
        let (Some(alias), Some(path)) = (n.field("alias"), n.field("path")) else {
            return;
        };
        let mut target = path.text().into_owned();
        for list in n.ancestors().filter(|a| a.kind() == "scoped_use_list") {
            if let Some(prefix) = list.field("path") {
                target = format!("{}::{target}", prefix.text());
            }
        }
        self.record(
            n,
            &alias.text(),
            Some(target.trim_start_matches("::").replace("::", ".")),
            0,
        );
    }
    fn require(&mut self, n: &Node) {
        let (Some(names), Some(call)) = (n.field("name"), n.field("value")) else {
            return;
        };
        let mut call = call;
        while call.kind() == "as_expression" {
            let Some(inner) = call.child(0) else { return };
            call = inner;
        }
        if names.kind() != "object_pattern"
            || call.kind() != "call_expression"
            || !call
                .field("function")
                .is_some_and(|f| f.text() == "require")
        {
            return;
        }
        let Some(raw) = call.field("arguments").and_then(|a| {
            a.children()
                .find(|c| c.is_named() && c.kind() != "comment")
                .and_then(|mut arg| {
                    while arg.kind() == "as_expression" {
                        arg = arg.child(0)?;
                    }
                    matches!(arg.kind().as_ref(), "string" | "template_string").then_some(arg)
                })
        }) else {
            return;
        };
        let src = raw.text();
        let package = src.trim_matches(['\'', '"', '`']);
        for spec in names.children().filter(|s| s.kind() == "pair_pattern") {
            if let (Some(key), Some(value)) = (spec.field("key"), spec.field("value")) {
                self.record(
                    n,
                    &value.text(),
                    Some(format!("{package}.{}", key.text())),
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
    pub(super) fn matches<'a>(
        &self,
        n: &Node,
        targets: &[String],
        module: bool,
        flow: Option<(&OnceCell<super::flow::Bindings<'a>>, &'a Tree)>,
    ) -> bool {
        let raw = n.text();
        let name = raw.split_whitespace().collect::<String>();
        let name = name.trim_start_matches("::").replace("::", ".");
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
        let class = OnceCell::new();
        let pos = n.range().start;
        let active = |key: &str| {
            self.0
                .get(key)
                .into_iter()
                .flatten()
                .rev()
                .filter(|b| {
                    b.region.contains(&pos) || (module && b.static_import && b.region.start <= pos)
                })
                .filter(|b| b.class.is_none() || &b.class == class.get_or_init(|| python_class(n)))
        };
        let matches = |binding: &Binding| {
            binding.target.as_ref().is_some_and(|s| {
                if tail == "Colors" && targets.iter().any(|t| t == "Colors") {
                    return !s.starts_with("dart:");
                }
                if tail.is_empty() {
                    accepts(s)
                } else {
                    accepts(&format!("{s}.{tail}"))
                }
            })
        };
        if let Some((cache, tree)) = flow
            && self
                .0
                .get(head)
                .is_some_and(|bindings| bindings.iter().any(matches))
            && cache
                .get_or_init(|| super::flow::Bindings::read(&tree.root()))
                .guarded_import(head)
        {
            return false;
        }
        if n.lang() == &super::Language::Python
            && !module
            && let Some((cache, tree)) = flow
            && let Some(bindings) = self.0.get(head)
            && bindings.len() > 1
            && bindings.iter().any(matches)
            && let Some(answer) = cache
                .get_or_init(|| super::flow::Bindings::read(&tree.root()))
                .reaches(n, head, |id| {
                    bindings.iter().any(|b| b.id == id && matches(b))
                })
        {
            return answer;
        }
        if let Some(binding) = active(head).next() {
            return matches(binding);
        }
        (tail == "Colors" && targets.iter().any(|t| t == "Colors"))
            || accepts(&name)
            || active("*").any(|b| {
                b.target
                    .as_ref()
                    .is_some_and(|m| accepts(&format!("{m}.{name}")))
            })
    }
}
