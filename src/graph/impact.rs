use super::loaders::{REAL, hands_on_a_loader};
use super::{Cause, Names, Texts, join, manifest_dependencies, owner, packages, pick_with};
use crate::git::{self, DetachedCheckout, TreeHasher};
use crate::project::Project;
use crate::test_calls;
use crate::tools::sha256_hex;
use crate::verify;
use crate::work::{self, CheckError};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use tree_sitter::{Node, Parser};

type Paths = BTreeSet<String>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Language {
    Script,
    Python,
    Dart,
}

fn language(path: &str) -> Option<Language> {
    match path.rsplit_once('.')?.1 {
        "ts" | "tsx" | "js" | "jsx" | "mts" | "cts" | "mjs" | "cjs" => Some(Language::Script),
        "py" => Some(Language::Python),
        "dart" => Some(Language::Dart),
        _ => None,
    }
}

fn test(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    verify::is_test_file(path)
        || name.ends_with("_test.dart")
        || name.ends_with("_test.py")
        || name.starts_with("test_") && name.ends_with(".py")
}

pub(crate) fn local(dir: &Path, spec: &str) -> Option<String> {
    let mut target = dir.to_path_buf();
    for part in Path::new(spec).components() {
        match part {
            Component::Normal(name) => target.push(name),
            Component::CurDir => {}
            Component::ParentDir if target.pop() => {}
            _ => return None,
        }
    }
    target.into_os_string().into_string().ok()
}

/// The files that a relative import can mean.
pub(crate) fn relative(files: &Paths, file: &str, spec: &str) -> Option<Paths> {
    if !spec.starts_with('.') {
        return None;
    }
    Some(meant(files, local(Path::new(file).parent()?, spec)?))
}

const ENDINGS: [&str; 9] = ["ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs", "json"];

/// Whether the path leads into a folder whose manifest can name another file than its index.
fn has_own_manifest(files: &Paths, path: &str) -> bool {
    let stem = path.strip_suffix(".js").unwrap_or(path);
    let is_file = |ext: &&str| files.contains(&format!("{stem}.{ext}"));
    !files.contains(path)
        && !ENDINGS.iter().any(is_file)
        && files.contains(&join(path, "package.json"))
}

/// The files that a script means by a path with or without its ending.
fn meant(files: &Paths, path: String) -> Paths {
    let stem = path.strip_suffix(".js").unwrap_or(&path);
    let mut matches = Paths::new();
    if files.contains(&path) {
        matches.insert(path.clone());
    }
    for ext in ENDINGS {
        for candidate in [format!("{stem}.{ext}"), format!("{path}/index.{ext}")] {
            if files.contains(&candidate) {
                matches.insert(candidate);
            }
        }
    }
    matches
}

pub(crate) fn script_grammar(file: &str) -> tree_sitter::Language {
    if file.ends_with("sx") {
        tree_sitter_typescript::LANGUAGE_TSX.into()
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    }
}

pub(crate) struct Resolver<'a> {
    files: &'a Paths,
    external: BTreeMap<String, Paths>,
    workspace: BTreeMap<String, String>,
    /// The names of all packages of the project, and of those that a manifest takes from another place than the registry.
    own: Paths,
    names: Option<Names>,
    /// Each name of a file or folder, without its ending. Only another name can be a package from outside.
    parts: BTreeSet<&'a str>,
    /// The packages that settings files name for the markup of pages.
    markup: Paths,
}

impl<'a> Resolver<'a> {
    pub(crate) fn new(root: &Path, files: &'a Paths) -> Self {
        let dirs = packages(root);
        let workspace: BTreeMap<_, _> = dirs
            .iter()
            .filter_map(|dir| Some((manifest_dependencies(root, dir)?.0?, dir.clone())))
            .collect();
        let mut external = BTreeMap::new();
        let mut own: Paths = workspace.keys().cloned().collect();
        for dir in dirs {
            if let Some((_, deps)) = manifest_dependencies(root, &dir) {
                let is_local = |spec: &str| {
                    let starts = ["file:", "link:", "workspace:", ".", "/", "~"];
                    starts.iter().any(|start| spec.starts_with(start))
                        || super::alias_in_spec(spec)
                            .is_some_and(|name| workspace.contains_key(name))
                };
                let placed = deps.iter().filter(|one| is_local(one.spec.trim()));
                own.extend(placed.map(|one| one.name.clone()));
                let declared = deps
                    .into_iter()
                    .map(|d| d.name)
                    .filter(|d| !workspace.contains_key(d))
                    .collect();
                external.insert(dir, declared);
            }
        }
        let workspace = workspace
            .into_iter()
            .filter_map(|(name, dir)| {
                let manifest = super::read_json(root, &join(&dir, "package.json"))?;
                let exports = &manifest["exports"];
                let entry = exports.as_str().or_else(|| exports["."].as_str())?;
                let path = local(Path::new(&dir), entry.strip_prefix("./")?)?;
                (Path::new(&path).starts_with(&dir) && files.contains(&path))
                    .then_some((name, path))
            })
            .collect();
        Self {
            files,
            external,
            workspace,
            own,
            names: None,
            parts: BTreeSet::new(),
            markup: Paths::new(),
        }
    }

    /// Adds packages that the folder may import.
    pub(crate) fn declare(&mut self, dir: &str, names: Vec<String>) {
        self.external
            .entry(dir.to_owned())
            .or_default()
            .extend(names);
    }

    pub(crate) fn script(&self, file: &str, spec: &str, found: &mut Paths) -> Option<()> {
        if spec.starts_with("node:") || spec.starts_with("bun:") || spec == "bun" {
            return Some(());
        }
        if let Some(path) = self.workspace.get(spec) {
            found.insert(path.clone());
            return Some(());
        }
        if !spec.starts_with('.') {
            let dir = owner(self.external.keys(), file).map_or("", String::as_str);
            let places = self.names.iter().flat_map(|names| names.places(dir, spec));
            let places: Paths = places.flat_map(|path| meant(self.files, path)).collect();
            if !places.is_empty() {
                found.extend(places);
                return Some(());
            }
            if self.names.is_some() {
                let first = spec.split('/').next().unwrap_or_default();
                let is_plain = first.starts_with(|c: char| c.is_ascii_alphabetic())
                    || first.starts_with('@') && first.len() > 1;
                let is_own = |name: &String| {
                    let rest = spec.strip_prefix(name.as_str());
                    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
                };
                let is_known = is_plain && !self.own.iter().any(is_own);
                let is_declared = self.external.get(dir).is_some_and(|names| {
                    names.iter().any(|name| {
                        let rest = spec.strip_prefix(name.as_str());
                        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
                    })
                });
                return (is_known && (is_declared || !self.parts.contains(first))).then_some(());
            }
            return self
                .external
                .get(dir)?
                .iter()
                .any(|name| {
                    spec == name
                        || spec
                            .strip_prefix(name)
                            .is_some_and(|part| part.starts_with('/'))
                })
                .then_some(());
        }
        let matches = relative(self.files, file, spec)?;
        let path = local(Path::new(file).parent()?, spec)?;
        if matches.is_empty() || has_own_manifest(self.files, &path) {
            return None;
        }
        found.extend(matches);
        Some(())
    }

    fn python(&self, file: &str, module: &str, items: &[&str], found: &mut Paths) -> Option<()> {
        let name = module.trim_start_matches('.');
        let levels = module.len() - name.len();
        let mut dir = PathBuf::new();
        if levels > 0 {
            dir = Path::new(file).parent()?.to_owned();
            for _ in 1..levels {
                if !dir.pop() {
                    return None;
                }
            }
        }
        let path = local(&dir, &name.replace('.', "/"))?;
        let mut matched = false;
        for stem in
            std::iter::once(path.clone()).chain(items.iter().map(|item| format!("{path}/{item}")))
        {
            for candidate in [format!("{stem}.py"), format!("{stem}/__init__.py")] {
                if self.files.contains(&candidate) {
                    found.insert(candidate);
                    matched = true;
                }
            }
        }
        for parent in Path::new(&path).ancestors().skip(1) {
            let init = parent
                .join("__init__.py")
                .into_os_string()
                .into_string()
                .ok()?;
            if self.files.contains(&init) {
                found.insert(init);
            }
        }
        matched.then_some(())
    }

    fn imports(&self, file: &str, source: &str, kind: Language) -> Option<Paths> {
        let mut found = Paths::new();
        let grammar = match kind {
            Language::Python => tree_sitter_python::LANGUAGE.into(),
            Language::Dart => {
                for uri in dart_uris(source)? {
                    if !uri.starts_with("dart:") {
                        let path = local(Path::new(file).parent()?, &uri)?;
                        if !self.files.contains(&path) {
                            return None;
                        }
                        found.insert(path);
                    }
                }
                return Some(found);
            }
            Language::Script => script_grammar(file),
        };
        let text = |node: Node<'_>| source.get(node.byte_range());
        visit(source, grammar, |node| {
            match (kind, node.kind()) {
                (Language::Script, _) => {
                    if let Some(spec) = script_spec(source, node)? {
                        self.script(file, spec, &mut found)?;
                    }
                }
                (Language::Python, "import_from_statement") => {
                    let module = text(node.child_by_field_name("module_name")?)?;
                    let mut items = Vec::new();
                    for child in node.children_by_field_name("name", &mut node.walk()) {
                        items.push(text(child.child_by_field_name("name").unwrap_or(child))?);
                    }
                    self.python(file, module, &items, &mut found)?;
                }
                (Language::Python, "import_statement") => {
                    for child in node.children_by_field_name("name", &mut node.walk()) {
                        self.python(
                            file,
                            text(child.child_by_field_name("name").unwrap_or(child))?,
                            &[],
                            &mut found,
                        )?;
                    }
                }
                (Language::Python, "call")
                    if matches!(
                        text(node.child_by_field_name("function")?)?,
                        "__import__" | "importlib.import_module"
                    ) =>
                {
                    return None;
                }
                _ => {}
            }
            Some(())
        })?;
        if kind == Language::Script && self.names.is_some() {
            self.page_parts(file, source, &mut found)?;
        }
        Some(found)
    }

    /// The files that a script with markup loads for it without an import.
    fn page_parts(&self, file: &str, source: &str, found: &mut Paths) -> Option<()> {
        const DEFAULT: &str = "react";
        const COMMENT: &str = "@jsxImportSource";
        if [".ts", ".mts", ".cts"]
            .iter()
            .any(|end| file.ends_with(end))
        {
            return Some(());
        }
        let own = source.match_indices(COMMENT).map(|(at, _)| {
            let rest = source.get(at + COMMENT.len()..).unwrap_or_default();
            rest.split_whitespace().next().unwrap_or_default()
        });
        let named = self.markup.iter().map(String::as_str).chain(own);
        for package in named.chain([DEFAULT]) {
            for part in ["jsx-runtime", "jsx-dev-runtime"] {
                let spec = format!("{package}/{part}");
                let is_known = self.script(file, &spec, found).is_some();
                if !is_known && (package != DEFAULT || self.own.contains(DEFAULT)) {
                    return None;
                }
            }
        }
        Some(())
    }
}

/// The name that a JavaScript or TypeScript node imports. The outer `None`: an import of which the
/// text does not show the name.
pub(crate) fn script_spec<'a>(source: &'a str, node: Node<'_>) -> Option<Option<&'a str>> {
    let text = |node: Node<'_>| source.get(node.byte_range());
    let named = match node.kind() {
        "import_statement" => node.child_by_field_name("source")?,
        "export_statement" => match node.child_by_field_name("source") {
            Some(named) => named,
            None => return Some(None),
        },
        "call_expression" => {
            let call = text(node.child_by_field_name("function")?)?;
            let given = node.child_by_field_name("arguments");
            let last = call.rsplit('.').next().unwrap_or(call);
            // Without a stand-in the test program takes the names from the real file.
            let is_bare_mock = matches!(last, "mock" | "doMock" | "module")
                && given.is_some_and(|given| {
                    given.named_child_count() == 1
                        && given
                            .named_child(0)
                            .is_some_and(|one| one.kind() == "string")
                });
            if !matches!(call, "require" | "import" | "require.resolve")
                && !REAL.contains(&last)
                && !is_bare_mock
            {
                return Some(None);
            }
            given?.named_child(0)?
        }
        _ if hands_on_a_loader(source, node) => return None,
        _ => return Some(None),
    };
    quoted(text(named)?).map(Some)
}

fn is_directive(source: &str, node: Node<'_>) -> bool {
    let text = source.get(node.byte_range()).unwrap_or_default();
    let text = text.trim_end_matches(';').trim_matches(['"', '\'']);
    matches!(text, "use client" | "use server" | "use strict")
}

/// Whether a script holds nothing but types and exports of names that it imports, so it has no behaviour of its own.
pub(crate) fn passes_names_on(file: &str, source: &str) -> bool {
    let mut parser = Parser::new();
    if parser.set_language(&script_grammar(file)).is_err() {
        return false;
    }
    let Some(tree) = parser.parse(source, None) else {
        return false;
    };
    let root = tree.root_node();
    let has = |node: Node<'_>, kind: &str| {
        let mut cursor = node.walk();
        node.children(&mut cursor).any(|child| child.kind() == kind)
    };
    let types = ["type_alias_declaration", "interface_declaration"];
    let is_type = |node: Node<'_>| types.contains(&node.kind());
    let mut exports = false;
    let is_plain = root
        .children(&mut root.walk())
        .all(|node| match node.kind() {
            "comment" => true,
            _ if is_type(node) => true,
            "import_statement" => has(node, "import_clause"),
            "expression_statement" => is_directive(source, node),
            "export_statement" => {
                let passes =
                    node.child_by_field_name("source").is_some() || has(node, "export_clause");
                exports |= passes;
                passes || node.child_by_field_name("declaration").is_some_and(is_type)
            }
            _ => false,
        });
    is_plain && exports && !root.has_error()
}

/// Whether a script imports the file `target`. It does too when it holds the name of that file and
/// one of its imports cannot be read.
pub(crate) fn imports_file(file: &str, source: &str, target: &str) -> bool {
    let without_ending = |path: &str| match path.rsplit_once('.') {
        Some((stem, _)) if language(path) == Some(Language::Script) => stem.to_owned(),
        _ => path.to_owned(),
    };
    let target = without_ending(target);
    let name = target.rsplit('/').next().unwrap_or(&target);
    if !source.contains(name) {
        return false;
    }
    let dir = Path::new(file).parent().unwrap_or(Path::new(""));
    let mut is_found = false;
    let read = visit(source, script_grammar(file), |node| {
        if let Some(spec) = script_spec(source, node)? {
            let spec = without_ending(spec);
            is_found |= if spec.starts_with('.') {
                local(dir, &spec).is_some_and(|path| path == target)
            } else {
                spec.rsplit('/').next() == Some(name)
            };
        }
        Some(())
    });
    is_found || read.is_none()
}

/// The answers of this run by the hash of the text. The same text has the same answer, wherever its file lies.
struct Once<T>(Mutex<BTreeMap<String, T>>);

impl<T: Clone> Once<T> {
    fn of(&self, source: &str, read: impl FnOnce(&str) -> T) -> T {
        let held = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let name = sha256_hex(source.as_bytes());
        if let Some(known) = held().get(&name) {
            return known.clone();
        }
        let found = read(source);
        held().insert(name, found.clone());
        found
    }
}

/// The names in the imports of a Dart file. One run asks for the same files several times, and to parse a file is slow.
pub(crate) fn dart_uris(source: &str) -> Option<Vec<String>> {
    static READ: Once<Option<Vec<String>>> = Once(Mutex::new(BTreeMap::new()));
    READ.of(source, parsed_uris)
}

fn parsed_uris(source: &str) -> Option<Vec<String>> {
    let mut uris = Vec::new();
    visit(source, tree_sitter_dart::LANGUAGE.into(), |node| {
        if node.kind() == "uri" {
            uris.push(super::directives::joined(source.get(node.byte_range())?)?);
        }
        Some(())
    })?;
    Some(uris)
}

pub(crate) fn visit(
    source: &str,
    grammar: tree_sitter::Language,
    mut read: impl FnMut(Node<'_>) -> Option<()>,
) -> Option<()> {
    let mut parser = Parser::new();
    parser.set_language(&grammar).ok()?;
    let mut tree = parser.parse(source, None)?;
    if tree.root_node().has_error() {
        // Only the grammars of TypeScript have this node.
        let is_script = grammar.id_for_node_kind("satisfies_expression", true) != 0;
        tree = is_script
            .then(|| test_calls::reread(&grammar, source))
            .flatten()?;
    }
    walk(tree.root_node(), &mut read)
}

pub(crate) fn walk<'a>(top: Node<'a>, read: &mut impl FnMut(Node<'a>) -> Option<()>) -> Option<()> {
    let mut cursor = top.walk();
    loop {
        read(cursor.node())?;
        if !cursor.goto_first_child() {
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return Some(());
                }
            }
        }
    }
}

pub(crate) fn literal(text: &str) -> Option<&str> {
    quoted(text).filter(|value| !value.contains('$'))
}

/// The text between the quotes, where a `$` is a plain letter, as in JavaScript and not in Dart.
fn quoted(text: &str) -> Option<&str> {
    let quote = text.chars().next()?;
    let value = text.strip_prefix(quote)?.strip_suffix(quote)?;
    (matches!(quote, '\'' | '"') && !value.contains([quote, '\\'])).then_some(value)
}

#[derive(Default)]
pub(crate) struct Edges {
    /// (file, a file that it imports)
    pub(crate) imports: BTreeSet<(String, String)>,
    /// The files with an import that cannot be read.
    pub(crate) unknown: Paths,
}

impl Edges {
    fn read(resolver: &Resolver<'_>, root: &Path, languages: &BTreeSet<Language>) -> Self {
        Self::read_when(resolver, root, languages, |_| true)
    }

    /// The imports of only the files whose text `is_asked` accepts.
    fn read_when(
        resolver: &Resolver<'_>,
        root: &Path,
        languages: &BTreeSet<Language>,
        is_asked: impl Fn(&str) -> bool + Sync,
    ) -> Self {
        let files = resolver.files;
        let known: Vec<_> = files
            .iter()
            .filter_map(|file| Some((file, language(file)?)))
            .filter(|(_, kind)| languages.contains(kind))
            .collect();
        let read = |(file, kind): &(&String, Language)| {
            let source = git::project_text(root, file)?;
            if is_asked(&source) {
                resolver.imports(file, &source, *kind)
            } else {
                Some(Paths::new())
            }
        };
        let mut edges = Self::default();
        let workers = std::thread::available_parallelism().map_or(1, usize::from);
        let size = known.len().div_ceil(workers).max(1);
        let found: Vec<Option<Paths>> = std::thread::scope(|scope| {
            let parts: Vec<_> = known
                .chunks(size)
                .map(|part| (part.len(), scope.spawn(|| part.iter().map(read).collect())))
                .collect();
            let ended = |(count, part): (usize, std::thread::ScopedJoinHandle<'_, Vec<_>>)| {
                part.join().unwrap_or_else(|_| vec![None; count])
            };
            parts.into_iter().flat_map(ended).collect()
        });
        for ((file, _), imports) in known.into_iter().zip(found) {
            let Some(imports) = imports else {
                edges.unknown.insert(file.clone());
                continue;
            };
            let imports = imports.into_iter().map(|target| (file.clone(), target));
            edges.imports.extend(imports);
        }
        edges
    }
}

/// The imports of `targets` alone. An import names its file as `/stem`, or by the folder of an index file, or by a package, so a script whose text holds none of these has no such import.
pub(crate) fn script_imports_of(
    root: &Path,
    files: &Paths,
    targets: &BTreeSet<&str>,
) -> BTreeSet<(String, String)> {
    let resolver = Resolver::new(root, files);
    let stem = |file: &str| {
        let name = file.rsplit('/').next().unwrap_or(file);
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        format!("/{stem}")
    };
    let mut stems: BTreeSet<String> = targets.iter().map(|file| stem(file)).collect();
    let is_any = stems.remove("/index");
    let is_target = |(_, path): &(&String, &String)| targets.contains(path.as_str());
    let packages = resolver.workspace.iter().filter(is_target);
    let packages: Vec<&String> = packages.map(|(name, _)| name).collect();
    let is_named = |source: &str, stem: &String| {
        source.match_indices(stem.as_str()).any(|(at, _)| {
            let rest = source.get(at + stem.len()..).unwrap_or_default();
            rest.starts_with(['\'', '"', '`', '.', '/'])
        })
    };
    let is_asked = |source: &str| {
        is_any
            || stems.iter().any(|stem| is_named(source, stem))
            || packages.iter().any(|name| source.contains(*name))
    };
    let scripts = BTreeSet::from([Language::Script]);
    let mut found = Edges::read_when(&resolver, root, &scripts, is_asked).imports;
    found.retain(|(_, to)| targets.contains(to.as_str()));
    found
}

pub(crate) fn script_edges(root: &Path, files: &Paths) -> Edges {
    let languages = BTreeSet::from([Language::Script]);
    Edges::read(&Resolver::new(root, files), root, &languages)
}

/// The packages that a settings file names for the markup of pages.
fn markup_of(text: &str) -> Vec<String> {
    let named = text.split("\"jsxImportSource\"").skip(1);
    named
        .map(|rest| rest.split('"').nth(1).unwrap_or_default().to_owned())
        .collect()
}

/// The same with the names that the settings files of the compiler give to paths.
pub(crate) fn named_edges(root: &Path, files: &Paths, own: &Paths, texts: Texts) -> Edges {
    let mut resolver = Resolver::new(root, files);
    resolver.own.extend(own.iter().cloned());
    let parts = files.iter().flat_map(|file| file.split('/'));
    resolver.parts = parts
        .map(|part| part.split('.').next().unwrap_or(part))
        .collect();
    let settings = texts.values().flatten();
    resolver.markup = settings.flat_map(|text| markup_of(text)).collect();
    resolver.names = Some(Names::of(root, &packages(root), files, texts));
    Edges::read(&resolver, root, &BTreeSet::from([Language::Script]))
}

/// The files that each script of `scripts` names in an import, or None when an import cannot be read. The manifests are under `manifests`.
pub(crate) fn named_by(
    manifests: &Path,
    files: &Paths,
    scripts: &BTreeMap<String, String>,
) -> Option<Paths> {
    let resolver = Resolver::new(manifests, files);
    let mut found = Paths::new();
    for (file, source) in scripts {
        found.extend(resolver.imports(file, source, Language::Script)?);
    }
    Some(found)
}

impl Edges {
    pub(crate) fn sources(&self, starts: Paths) -> Paths {
        closure(starts, self.imports.iter().map(|(from, to)| (from, to)))
    }

    pub(crate) fn consumers(&self, targets: Paths) -> Paths {
        closure(targets, self.imports.iter().map(|(from, to)| (to, from)))
    }
}

fn closure<'a>(mut found: Paths, steps: impl Iterator<Item = (&'a String, &'a String)>) -> Paths {
    let mut next: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (from, to) in steps {
        next.entry(from).or_default().push(to);
    }
    let mut pending: Vec<String> = found.iter().cloned().collect();
    while let Some(file) = pending.pop() {
        for &to in next.get(file.as_str()).into_iter().flatten() {
            if found.insert(to.to_owned()) {
                pending.push(to.to_owned());
            }
        }
    }
    found
}

fn affected(before: &Edges, after: &Edges, mut changed: Paths, unknown: &mut Paths) -> Paths {
    let imports = || before.imports.union(&after.imports);
    let imported: BTreeSet<&str> = imports()
        .filter(|(from, to)| from != to)
        .map(|(_, to)| to.as_str())
        .collect();
    for file in &changed {
        if language(file).is_some() && !test(file) && !imported.contains(file.as_str()) {
            unknown.insert(file.clone());
        }
    }
    for (_, target) in before.imports.difference(&after.imports) {
        changed.insert(target.clone());
    }
    closure(changed, imports().map(|(from, to)| (to, from)))
}

fn undeclared(root: &Path) -> Paths {
    packages(root)
        .into_iter()
        .map(|dir| join(&dir, "package.json"))
        .filter(|path| {
            !super::read_json(root, path).is_some_and(|manifest| {
                super::DEPENDENCY_SECTIONS
                    .iter()
                    .any(|section| manifest.get(section).is_some())
            })
        })
        .collect()
}

pub(crate) fn impact(root: &Path, base: &str) -> Result<Value, CheckError> {
    let root = root.canonicalize().map_err(work::io)?;
    let base = git::compared(&root, base)?.from;
    let hasher = TreeHasher::new(&root);
    let tree = hasher.hash()?;
    let changed: Paths = git::changes(&root, &base)?
        .into_iter()
        .map(|change| change.path)
        .collect();
    let folder = work::TempFolder::create("hard-eng-impact")?;
    let checkout = DetachedCheckout::new(&root, &folder.path().join("tree"), &base)?;
    let old = checkout.path().join(git::prefix(&root)?);
    let base_files: Paths = git::files_at(&root, &base, ".")?.into_iter().collect();
    let head_files: Paths = git::tree_paths(&root, ".")?.into_iter().collect();
    let languages = changed.iter().filter_map(|path| language(path)).collect();
    let before = Edges::read(&Resolver::new(&old, &base_files), &old, &languages);
    let after = Edges::read(&Resolver::new(&root, &head_files), &root, &languages);
    let mut unknown: Paths = before
        .unknown
        .union(&after.unknown)
        .cloned()
        .chain(changed.iter().filter(|p| language(p).is_none()).cloned())
        .collect();
    let missing: Paths = undeclared(&old)
        .into_iter()
        .chain(undeclared(&root))
        .collect();
    let select = |paths: &Paths, problems: &Paths| {
        let causes = problems
            .iter()
            .map(|path| Cause::UnknownInput { path: path.clone() })
            .collect();
        pick_with(
            &old,
            &root,
            &paths.iter().cloned().collect::<Vec<_>>(),
            causes,
            super::ByPath::new(),
        )
        .0
    };
    let floor = select(&changed, &missing);
    let mut files = affected(&before, &after, changed, &mut unknown);
    let reached: Paths = files.iter().filter(|p| test(p)).cloned().collect();
    let pick = select(&files, &missing.union(&unknown).cloned().collect());
    work::refuse_unsure(&pick)?;
    if pick.is_all() {
        files.extend(base_files.union(&head_files).cloned());
    }
    let selected = pick.packages();
    let tests: Vec<_> = base_files
        .union(&head_files)
        .filter(|p| {
            test(p)
                && (pick.is_all()
                    || Path::new(p)
                        .ancestors()
                        .filter_map(Path::to_str)
                        .any(|dir| selected.contains(dir) || pick.removed().contains(dir)))
        })
        .collect();
    let project = Project::read(&root).map_err(|error| CheckError(error.to_string()))?;
    let units: Paths = project
        .units_for(
            &pick,
            &packages(&old).union(&packages(&root)).cloned().collect(),
        )
        .iter()
        .map(|unit| unit.name.clone())
        .collect();
    if hasher.hash()? != tree {
        return Err(CheckError(
            "the project changed while reading imports".into(),
        ));
    }
    Ok(json!({
        "package_level": {"packages":floor.packages(),"all":floor.is_all(),"missing_declarations":missing},
        "file_level": {"tests":reached,"unresolved":unknown},
        "files":files,"tests":tests,"packages":selected,"removed":pick.removed(),
        "units":units,"unresolved":unknown,"all":pick.is_all()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(source: &str) -> Option<Vec<String>> {
        let mut found = Vec::new();
        visit(source, script_grammar("a.tsx"), |node| {
            found.extend(script_spec(source, node)?.map(str::to_owned));
            Some(())
        })?;
        Some(found)
    }

    #[test]
    fn a_bare_and_in_jsx_hides_no_import_and_one_in_code_is_no_part_of_a_name() {
        let read = |source: &str| loaded(source).unwrap_or_else(|| vec!["not read".to_owned()]);
        let text = "const a = <a href=\"b?c&d=1\">b & c</a>;\nimport(\"./e\");";
        assert_eq!(read(text), ["./e"]);
        for call in ["import", "require"] {
            let beside = format!("const a = <a href=\"&nbsp;&\">b</a>;\nc &&{call}(\"./e\");");
            let next = format!("const a = <a href=\"&nbsp;&\">b</a>\n&{call}(\"./e\");");
            for source in [beside, next] {
                let found = read(&source);
                assert!(
                    found == ["./e"] || found == ["not read"],
                    "{source}: {found:?}"
                );
            }
        }
        assert_eq!(read("const a = & 1;\nimport(\"./e\");"), ["not read"]);
    }

    #[test]
    fn a_call_for_the_real_file_behind_a_mock_is_an_import() {
        let read = |source: &str| loaded(source).unwrap_or_else(|| vec!["not read".to_owned()]);
        for call in [
            "jest.requireActual(\"./e\")",
            "await vi.importActual<typeof E>(\"./e\")",
            "mock.module(\"./a\", () => ({ ...jest.requireActual(\"./e\") }))",
            "requireActual(\"./e\")",
            "vi.mock(\"./e\")",
        ] {
            assert_eq!(read(call), ["./e"], "{call}");
        }
        for call in [
            "jest.requireActual(name)",
            "const real = jest.requireActual;",
            "const { requireActual: real } = jest;",
            "jest[\"requireActual\"](\"./e\")",
        ] {
            assert_eq!(read(call), ["not read"], "{call}");
        }
        let none = "const one = mock(\"a\", 1); mock(run); vi.mock(\"./e\", () => ({}));";
        assert!(read(none).is_empty());
    }

    #[test]
    fn the_imports_of_a_few_files_are_the_ones_that_all_files_show() -> Result<(), CheckError> {
        let folder = work::TempFolder::create("hard-eng-imports-of")?;
        let texts = [
            (
                "package.json",
                r#"{"name":"top","workspaces":["shared"],"dependencies":{"@x/shared":"*"}}"#,
            ),
            (
                "shared/package.json",
                r#"{"name":"@x/shared","exports":{".":"./src/entry.ts"}}"#,
            ),
            ("shared/src/entry.ts", "export const entry = 1;"),
            ("src/plain.tsx", "export const plain = 1;"),
            ("src/deep/index.ts", "export const deep = 1;"),
            ("src/by_name.ts", "import { plain } from './plain';"),
            (
                "src/by_other_ending.ts",
                "const plain = require('./plain.js');",
            ),
            ("src/by_way_round.ts", "import '../src//./plain/';"),
            ("src/by_folder.ts", "export * from './deep';"),
            ("src/deep/by_dot.ts", "import { deep } from '.';"),
            ("src/by_package.ts", "import { entry } from '@x/shared';"),
            ("src/again.ts", "export { plain as other } from './plain';"),
            ("src/by_second_name.ts", "import { other } from './again';"),
            ("src/by_parts.ts", "await import('./pl' + 'ain');"),
            ("src/by_alias.ts", "import { plain } from '#plain';"),
            ("src/none.ts", "// plain\nexport const none = './plain';"),
        ];
        for (file, text) in texts {
            let place = folder.path().join(file);
            std::fs::create_dir_all(place.parent().unwrap_or(folder.path())).map_err(work::io)?;
            std::fs::write(place, text).map_err(work::io)?;
        }
        let files: Paths = texts.iter().map(|(file, _)| (*file).to_owned()).collect();
        let all = script_edges(folder.path(), &files).imports;
        let mut counts = Vec::new();
        for target in ["src/plain.tsx", "src/deep/index.ts", "shared/src/entry.ts"] {
            let wanted: BTreeSet<_> = all.iter().filter(|(_, to)| to == target).cloned().collect();
            let found = script_imports_of(folder.path(), &files, &BTreeSet::from([target]));
            assert_eq!(found, wanted, "{target}");
            counts.push(found.len());
        }
        assert_eq!(counts, [4, 2, 1]);
        Ok(())
    }

    #[test]
    fn one_run_reads_the_same_text_once() {
        let known = Once(Mutex::new(BTreeMap::new()));
        let reads = std::cell::Cell::new(0);
        let read = |source: &str| {
            known.of(source, |source| {
                reads.set(reads.get() + 1);
                parsed_uris(source)
            })
        };
        let (one, two) = ("import 'a.dart';\n", "import 'b.dart';\nvoid main( {");
        for _ in 0..3 {
            assert_eq!(read(one), Some(vec!["a.dart".to_owned()]));
            assert_eq!(read(two), None, "a text that cannot be read stays so");
        }
        assert_eq!(reads.get(), 2);
    }
}
