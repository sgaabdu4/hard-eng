use super::{Scope, Tree, production, tokens};
use std::{cell::OnceCell, path::Path};

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Condition {
    Folders(Vec<String>),
    ExceptStemSuffix(String),
    UiTest,
    /// A test of no screen: the rules for screens judge the waits there.
    NoUiTest,
    UiSelector,
}

#[derive(Clone, Copy, Default)]
pub struct Context {
    pub ui: bool,
    pub library: bool,
    pub generated: bool,
    pub pdf_part: bool,
    pub image_part: bool,
}

fn test(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or_default();
    parts.any(|part| {
        matches!(
            part,
            "test" | "tests" | "integration_test" | "test_driver" | "__tests__"
        )
    }) || name.starts_with("test_")
        || name.contains(".test.")
        || name.contains(".spec.")
        || name
            .rsplit_once('.')
            .is_some_and(|(stem, _)| stem.ends_with("_test") || name.ends_with("Tests.swift"))
}

fn e2e(path: &str) -> bool {
    path.rsplit('/')
        .skip(1)
        .any(|part| matches!(part, "e2e" | "integration_test" | "test_driver"))
}

fn theme(path: &str) -> bool {
    let word = |s: &str| tokens::any_name("ui_rules.THEME_WORDS", |w| s.eq_ignore_ascii_case(w));
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    name.starts_with("tailwind.config.")
        || dir.split('/').any(word)
        || stem.split('+').any(|part| {
            let tail = part
                .rsplit(|c: char| !c.is_ascii_alphanumeric())
                .find(|s| !s.is_empty())
                .unwrap_or_default();
            word(tail)
                || tail
                    .char_indices()
                    .any(|(i, c)| c.is_ascii_uppercase() && tail.get(i..).is_some_and(word))
        })
}

impl Scope {
    pub(super) fn reads(self, path: &str, context: Context) -> bool {
        if context.generated {
            return false;
        }
        if self == Self::Production {
            return production(path);
        }
        let ext = Path::new(path)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if path.starts_with(".hooks/")
            || path.starts_with(".agents/")
            || path.starts_with(".claude/")
        {
            return false;
        }
        let token = matches!(ext, "js" | "ts" | "dart" | "swift") && theme(path);
        match self {
            Self::Owned | Self::Journey => true,
            Self::Localization => ext == "arb" && !test(path),
            Self::Json => ext == "json",
            Self::Workflow | Self::Pipeline => {
                (matches!(ext, "yaml" | "yml")
                    && Path::new(path).parent() == Some(Path::new(".github/workflows")))
                    || (self == Self::Pipeline && path == ".gitlab-ci.yml")
            }
            Self::OwnedSource => matches!(ext, "py" | "dart") && !test(path),
            Self::Module => {
                ext == "py"
                    && !path.ends_with("/__init__.py")
                    && path != "__init__.py"
                    && !(test(path) && path.split('/').any(|part| part == "fixtures"))
            }
            Self::Test => test(path),
            Self::TestOrE2e => test(path) || e2e(path),
            _ if test(path)
                || !matches!(
                    ext,
                    "js" | "jsx"
                        | "ts"
                        | "tsx"
                        | "dart"
                        | "html"
                        | "css"
                        | "scss"
                        | "less"
                        | "swift"
                ) =>
            {
                false
            }
            Self::Production | Self::Web => true,
            Self::Colour => !theme(path),
            Self::Jsx => matches!(ext, "jsx" | "tsx") && !theme(path),
            Self::Library => context.library && !path.contains(".stories."),
            Self::Base => context.ui && !context.library,
            Self::Screen => context.ui && !context.library && !token,
            Self::Typed => context.ui && !token,
            Self::Loading => context.ui && ext != "ts",
        }
    }
}

#[derive(PartialEq)]
enum Exemption {
    Pdf,
    Email,
    Other,
}

pub(super) struct Facts<'a> {
    pub(super) unread: Vec<super::UnreadRange>,
    file: &'a str,
    tree: &'a Tree,
    context: Context,
    exemption: OnceCell<Option<Exemption>>,
    imports: OnceCell<super::imports::Imports>,
    bindings: OnceCell<super::flow::Bindings<'a>>,
    ui_test: OnceCell<bool>,
}

impl<'a> Facts<'a> {
    pub(super) fn resolves(
        &self,
        node: &ast_grep_core::Node<'_, super::View>,
        targets: &super::imports::Targets,
    ) -> bool {
        self.imports
            .get_or_init(|| super::imports::Imports::read(self.tree, &self.unread))
            .matches(
                node,
                targets.names(),
                matches!(targets, super::imports::Targets::Module { .. }),
                Some((&self.bindings, self.tree)),
            )
    }

    pub(super) fn allows(&self, condition: &Condition) -> bool {
        match condition {
            Condition::ExceptStemSuffix(suffix) => !Path::new(self.file)
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|stem| {
                    stem.to_ascii_lowercase()
                        .ends_with(&suffix.to_ascii_lowercase())
                }),
            Condition::UiTest => self.ui_test(),
            Condition::NoUiTest => !self.ui_test(),
            Condition::UiSelector => {
                self.ui_test()
                    || self.file.contains(".cy.")
                    || self.tree.root().dfs().any(|n| {
                        n.kind() == "member_expression"
                            && n.field("object").is_some_and(|o| o.text() == "cy")
                    })
            }
            Condition::Folders(names) => self
                .file
                .rsplit('/')
                .skip(1)
                .any(|dir| names.iter().any(|name| dir.eq_ignore_ascii_case(name))),
        }
    }

    pub(super) fn new(file: &'a str, tree: &'a Tree, context: Context) -> Self {
        Self {
            file,
            unread: if tree.root().get_inner_node().damaged() {
                super::unread(tree, &super::partial::damaged_types(tree))
            } else {
                Vec::new()
            },
            tree,
            context,
            exemption: OnceCell::new(),
            imports: OnceCell::new(),
            bindings: OnceCell::new(),
            ui_test: OnceCell::new(),
        }
    }

    pub(super) fn accepts(&self, scope: Scope) -> bool {
        let exemption = || self.exemption.get_or_init(|| self.exemption());
        match scope {
            Scope::Journey => {
                (self.tree.root().text().contains("@playwright/test")
                    && self.imports(|s| s == "@playwright/test"))
                    || self.own_fixture()
            }
            Scope::Base => !matches!(exemption(), Some(Exemption::Email | Exemption::Pdf)),
            Scope::Screen => exemption().is_none(),
            Scope::Typed => !matches!(exemption(), Some(Exemption::Pdf)),
            Scope::Library => self.tree.root().children().any(|n| {
                if n.kind() != "export_statement" {
                    return false;
                }
                let Some(decl) = n.field("declaration") else {
                    return false;
                };
                if !matches!(
                    decl.kind().as_ref(),
                    "function_declaration" | "class_declaration"
                ) && !decl.child(0).is_some_and(|n| n.kind() == "const")
                {
                    return false;
                }
                let name = decl
                    .field("name")
                    .or_else(|| decl.children().find_map(|c| c.field("name")));
                name.is_some_and(|id| {
                    !self.file.ends_with('x')
                        || id.text().starts_with(|c: char| c.is_ascii_uppercase())
                })
            }),
            _ => true,
        }
    }

    fn imports(&self, matches: impl Fn(&str) -> bool) -> bool {
        self.tree.root().dfs().any(|n| {
            let source = match n.kind().as_ref() {
                "import_statement" => n.field("source"),
                "call_expression"
                    if n.field("function")
                        .is_some_and(|f| matches!(f.text().as_ref(), "require" | "import")) =>
                {
                    n.field("arguments")
                        .and_then(|args| args.children().find(|c| c.is_named()))
                }
                _ => None,
            };
            !super::partial::overlaps(&self.unread, n.range())
                && source.is_some_and(|mut s| {
                    while matches!(s.kind().as_ref(), "as_expression" | "satisfies_expression") {
                        let Some(value) = s.children().find(|c| c.is_named()) else {
                            return false;
                        };
                        s = value;
                    }
                    s.kind() == "string" && matches(s.text().trim_matches(['\'', '"']))
                })
        })
    }

    /// A `test` from a file of the project whose callback takes `page` is a Playwright fixture.
    fn own_fixture(&self) -> bool {
        let root = self.tree.root();
        let is_read = |n: &ast_grep_core::Node<'_, super::View>| {
            !super::partial::overlaps(&self.unread, n.range())
        };
        let is_imported = root.children().filter(is_read).any(|n| {
            n.kind() == "import_statement"
                && !n.text().starts_with("import type ")
                && n.field("source")
                    .is_some_and(|s| s.text().trim_matches(['\'', '"']).starts_with('.'))
                && n.dfs().any(|part| {
                    part.kind() == "import_specifier"
                        && part
                            .field("alias")
                            .or_else(|| part.field("name"))
                            .is_some_and(|name| name.text() == "test")
                })
        });
        is_imported
            && root.dfs().filter(is_read).any(|n| {
                n.kind() == "call_expression"
                    && n.field("function")
                        .is_some_and(|f| matches!(f.text().as_ref(), "test" | "test.only"))
                    && n.field("arguments").is_some_and(|args| {
                        args.children().any(|callback| {
                            callback.field("parameters").is_some_and(|list| {
                                list.dfs().any(|name| {
                                    name.kind().starts_with("shorthand_property_identifier")
                                        && name.text() == "page"
                                        || name.kind() == "pair_pattern"
                                            && name.field("key").is_some_and(|k| k.text() == "page")
                                })
                            })
                        })
                    })
            })
    }

    fn ui_test(&self) -> bool {
        *self.ui_test.get_or_init(|| {
            if self.file.ends_with(".dart") {
                let source = self.tree.root().text();
                return e2e(self.file)
                    || tokens::any_name("real_clock.DART_UI_HINTS", |hint| source.contains(hint));
            }
            if self.tree.root().kind() == "module" {
                return e2e(self.file)
                    || self.tree.root().dfs().any(|node| {
                        let module = match node.kind().as_ref() {
                            "import_from_statement" => node.field("module_name"),
                            "import_statement" => node.field("name"),
                            _ => None,
                        };
                        !super::partial::overlaps(&self.unread, node.range())
                            && module.is_some_and(|m| {
                                let name = m.field("name").unwrap_or(m);
                                tokens::any_name("real_clock.PYTHON_UI_HINTS", |hint| {
                                    name.text().split('.').next() == Some(hint)
                                })
                            })
                    });
            }
            e2e(self.file)
                || self.file.ends_with(".jsx")
                || self.file.ends_with(".tsx")
                || self.imports(tokens::ui_library)
        })
    }

    fn exemption(&self) -> Option<Exemption> {
        if self.context.pdf_part {
            return Some(Exemption::Pdf);
        }
        let root = self.tree.root();
        let mut found = None;
        for import in root
            .children()
            .filter(|n| n.kind() == "import_statement" && !n.text().starts_with("import type "))
        {
            let Some(module) = import.field("source") else {
                continue;
            };
            let raw = module.text();
            let path = raw.trim_matches(['\'', '"']);
            let kind = match path.split('/').next()? {
                "pdf-lib" | "jspdf" | "pdfmake" => Exemption::Pdf,
                "@react-pdf" if path.starts_with("@react-pdf/renderer") => Exemption::Pdf,
                "@react-email" | "mjml" => Exemption::Email,
                _ if matches!(path, "next/og" | "@vercel/og")
                    && root.text().contains("ImageResponse") =>
                {
                    Exemption::Other
                }
                _ => continue,
            };
            let used = import.dfs().any(|id| {
                id.kind() == "identifier"
                    && !id.parent().is_some_and(|p| {
                        p.field("alias").is_some_and(|a| a.range() != id.range())
                            || p.text().starts_with("type ")
                    })
                    && root.dfs().any(|n| {
                        n.kind() == "identifier"
                            && !import.range().contains(&n.range().start)
                            && n.text() == id.text()
                    })
            });
            if used {
                if kind == Exemption::Pdf {
                    return Some(kind);
                }
                if kind == Exemption::Email || found.is_none() {
                    found = Some(kind)
                }
            }
        }
        if found.is_some() {
            return found;
        }
        let path = format!("/{}", self.file);
        let script = path.ends_with(".ts") || path.ends_with(".js");
        (self.context.image_part
            || (script
                && (path.contains("/pages/api/")
                    || (path.contains("/app/")
                        && (path.ends_with("/route.ts") || path.ends_with("/route.js")))
                    || (root.text().to_ascii_lowercase().contains("<!doctype html")
                        && root.dfs().any(|n| {
                            matches!(n.kind().as_ref(), "string_fragment" | "jsx_text")
                                && n.text().to_ascii_lowercase().contains("<!doctype html")
                        })))))
        .then_some(Exemption::Other)
    }
}
