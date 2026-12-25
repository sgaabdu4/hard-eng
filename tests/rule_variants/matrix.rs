use ast_grep_config::from_str;
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang as Lang;
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

pub(super) type Site = (String, String, String, String, String, String, Vec<u32>);
/// Rules that the pinned hooks lack or have in a wider form, by rule and language. They have no reference answer.
const OWN_RULES: [(&str, &str); 15] = [
    ("sentry-dsn-in-source", "typescript"),
    ("sentry-dsn-in-source", "javascript"),
    ("sentry-dsn-in-source", "python"),
    ("sentry-dsn-in-source", "dart"),
    ("one-time-page-read", "javascript"),
    ("one-time-page-read", "typescript"),
    ("ui-delayed-choice", "javascript"),
    ("ui-delayed-choice", "typescript"),
    ("real-clock-tests", "python"),
    ("ui-loading-text", "javascript"),
    ("ui-loading-text", "typescript"),
    ("hot-path-await-in-loop", "javascript"),
    ("hot-path-await-in-loop", "typescript"),
    ("ui-index-react-key", "javascript"),
    ("ui-index-react-key", "typescript"),
];

pub(super) type Case = (String, String, String, String, String);

fn paths(source: &str, suffixes: &str) -> Result<Vec<String>, String> {
    suffixes
        .split(',')
        .map(|ext| {
            Path::new(source)
                .with_extension(ext)
                .into_os_string()
                .into_string()
                .map_err(|_| "invalid example path".to_owned())
        })
        .collect()
}

fn wrapper(lang: Lang, s: &str) -> String {
    match lang {
        Lang::Bash => format!("if true; then\n{s}\nfi"),
        Lang::Json => format!(r#"{{"value":{s}}}"#),
        Lang::Html => format!("<main>{s}</main>"),
        Lang::Python => format!(
            "if ready:\n{}",
            s.lines()
                .map(|x| format!("    {x}"))
                .collect::<Vec<_>>()
                .join("\n")
        ),
        Lang::Css => format!("@media screen {{\n{s}\n}}"),
        Lang::Yaml => format!(
            "section:\n{}",
            s.lines()
                .map(|x| format!("  {x}"))
                .collect::<Vec<_>>()
                .join("\n")
        ),
        Lang::Swift => format!("struct Container {{\n{s}\n}}"),
        Lang::Rust => format!("mod inner {{\n{s}\n}}"),
        Lang::Dart => format!("class Container {{\n{s}\n}}"),
        _ => format!("async function outer() {{\n{s}\n}}"),
    }
}
fn literal(lang: Lang, s: &str) -> String {
    match lang {
        Lang::Json => Value::String(s.to_owned()).to_string(),
        Lang::Html => format!("<!-- {} -->", s.replace("--", " ")),
        Lang::Css => format!("/* {} */", s.replace("*/", " ")),
        _ => {
            let prefix = if matches!(lang, Lang::Python | Lang::Yaml | Lang::Bash) {
                "# "
            } else {
                "// "
            };
            s.lines()
                .map(|line| format!("{prefix}{line}"))
                .collect::<Vec<_>>()
                .join("\n")
        }
    }
}
fn errors(lang: Lang, s: &str) -> [String; 4] {
    let (error, open) = match lang {
        Lang::Bash => ("then )", "if ("),
        Lang::Json => ("]", "["),
        Lang::Html => ("</>", "<main title=\""),
        Lang::Python => ("broken = )", "def broken( ["),
        Lang::Dart | Lang::Swift => ("var broken = ;", "void broken( {\n}"),
        Lang::Rust => ("let = ;", "fn broken( {\n}"),
        Lang::Yaml => ("missing: ]", "missing: ["),
        Lang::Css => ("}", "a { color: ("),
        _ => ("const broken = ;", "function broken( {\n}"),
    };
    [
        format!("{error}\n{s}"),
        format!("(\n{s}\n]"),
        format!("{s}\n{error}"),
        format!("{open}\n{s}"),
    ]
}
fn valid(lang: Lang, s: &str) -> bool {
    StrDoc::try_new(s, lang).is_ok_and(|d| !d.tree.root_node().has_error())
}

fn project_cases(
    examples: &Value,
    mut add: impl FnMut(&str, usize, &str, String),
) -> Result<(), String> {
    for group in ["bad", "good", "near"] {
        for (index, case) in examples[group]
            .as_array()
            .ok_or("examples")?
            .iter()
            .enumerate()
        {
            let files: BTreeMap<String, String> =
                serde_json::from_str(case["source"].as_str().ok_or("input")?)
                    .map_err(|e| e.to_string())?;
            let mut emit = |col, site: &str, files: &BTreeMap<String, String>| {
                let text = serde_json::to_string(files).map_err(|e| e.to_string())?;
                add("input.project", col, site, text);
                Ok::<(), String>(())
            };
            emit(3, group, &files)?;
            if group != "bad" || index != 0 {
                continue;
            }
            let path = case["path"].as_str().ok_or("fact path")?;
            let text = files.get(path).ok_or("example file")?;
            let mut edited = files.clone();
            edited.remove(path);
            emit(4, "missing", &edited)?;
            edited.insert("other.txt".into(), text.clone());
            emit(5, "unrelated text", &edited)?;
            edited.remove("other.txt");
            edited.insert(format!("nested/{path}"), text.clone());
            emit(0, "nested", &edited)?;
            edited.insert(path.into(), text.clone());
            emit(2, "sibling", &edited)?;
            let mut edited = files.clone();
            edited.insert(path.into(), String::new());
            emit(4, "empty", &edited)?;
            edited.insert(path.into(), format!("\n{text}\n"));
            emit(3, "pretty", &edited)?;
        }
    }
    Ok(())
}

fn coverage(
    key: &str,
    generated: &[std::collections::BTreeSet<String>],
    cols: &[&str],
) -> Result<(), String> {
    for (index, (names, chosen)) in generated.iter().zip(cols).enumerate() {
        if let Some(reason) = chosen.strip_prefix("not applicable, ") {
            if reason.trim().is_empty() || !names.is_empty() {
                return Err(format!("invalid exemption for {key} {index}"));
            }
        } else if chosen.split(',').any(|name| !names.contains(name)) || names.is_empty() {
            return Err(format!("missing selected variant for {key} {index}"));
        }
    }
    Ok(())
}

pub(super) fn cases(table: &str, inputs: &str) -> Result<Vec<Case>, String> {
    let mut matrix = BTreeMap::new();
    for line in table.lines().skip(1) {
        let cells = line.split('\t').collect::<Vec<_>>();
        if cells.len() != 8
            || cells.iter().any(|x| x.trim().is_empty())
            || matrix.insert(cells[0], cells[1..].to_vec()).is_some()
        {
            return Err(format!("invalid coverage row {line}"));
        }
    }
    let sites = inputs
        .lines()
        .map(serde_json::from_str::<Site>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut output = Vec::new();
    for (id, _, path, kind, site, text, _) in &sites {
        if site.starts_with("review flow case ") {
            output.push((
                id.clone(),
                path.clone(),
                kind.clone(),
                site.clone(),
                text.clone(),
            ));
        }
    }
    let mut own = OWN_RULES.to_vec();
    for entry in fs::read_dir("rules").map_err(|e| e.to_string())? {
        let file = entry.map_err(|e| e.to_string())?.path();
        if file.extension().is_none_or(|ext| ext != "yml") {
            continue;
        }
        let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
        let (config, examples) = text.split_once("\n---\n").ok_or("examples")?;
        let c: Value = from_str(config).map_err(|e| e.to_string())?;
        let e: Value = from_str(examples).map_err(|e| e.to_string())?;
        let id = c["id"].as_str().ok_or("id")?;
        let language = c["language"].as_str().ok_or("language")?.to_lowercase();
        if let Some(at) = own.iter().position(|rule| *rule == (id, &*language)) {
            own.swap_remove(at);
            continue;
        }
        let scope = c["scope"].as_str().unwrap_or("production");
        let grammars = match language.as_str() {
            "typescript" if matches!(scope, "jsx" | "loading") => vec!["tsx"],
            "typescript" => vec!["typescript", "tsx"],
            other => vec![other],
        };
        for grammar in grammars {
            let project = c.get("facts").is_some();
            let key = format!("{id}.{}", if project { "project" } else { grammar });
            let lang = grammar.parse::<Lang>().map_err(|e| e.to_string())?;
            let cols = matrix
                .remove(key.as_str())
                .ok_or_else(|| format!("missing dimensions for {key}"))?;
            let mut generated: [std::collections::BTreeSet<String>; 7] =
                std::array::from_fn(|_| Default::default());
            let mut add = |path: &str, col: usize, site: &str, s: String| {
                let column = if col == 6 {
                    3
                } else if col == 7 {
                    6
                } else {
                    col
                };
                let selector = match col {
                    0 if !project => path.rsplit('.').next().unwrap_or_default(),
                    _ => site,
                };
                generated[column].insert(selector.to_string());
                if !cols[column].split(',').any(|v| v == selector) {
                    return;
                }
                output.push((
                    id.to_owned(),
                    path.to_owned(),
                    [
                        "path",
                        "binding",
                        "enclosing",
                        "syntax",
                        "error",
                        "literal",
                        "edit",
                        "span",
                    ][col]
                        .to_owned(),
                    site.to_owned(),
                    s,
                ));
            };
            if project {
                project_cases(&e, add)?;
                coverage(&key, &generated, &cols)?;
                continue;
            }
            for (row, l, p, k, site, s, _) in &sites {
                if row != id || l != &language {
                    continue;
                }
                if site.starts_with("review flow case ") || site.starts_with("review local case ") {
                    continue;
                }
                let column = match k.as_str() {
                    "binding" => 1,
                    "span" if s.lines().count() > 1 => 7,
                    "enclosing" => 2,
                    "syntax" => 3,
                    "error" => 4,
                    _ => return Err(k.clone()),
                };
                for path in paths(p, cols[0])? {
                    if column == 4 || valid(lang, s) {
                        add(&path, column, site, s.clone());
                    }
                }
            }
            let folder = if id.starts_with("ui-") {
                "ui/screens"
            } else if matches!(scope, "test" | "test-or-e2e" | "journey") {
                "tests"
            } else {
                "src"
            };
            let mut split = false;
            for group in ["bad", "good", "near"] {
                let mut count = 0;
                for sample in e[group].as_array().ok_or("example list")? {
                    let s = sample
                        .as_str()
                        .or_else(|| sample["source"].as_str())
                        .ok_or("source")?;
                    let default = format!("{folder}/View");
                    let p = sample["path"].as_str().unwrap_or(&default);
                    let names = paths(p, cols[0])?;
                    let path = if sample["path"].is_string() && names.contains(&p.to_owned()) {
                        p
                    } else {
                        &names[0]
                    };
                    if !valid(lang, s) {
                        if lang == Lang::TypeScript && valid(Lang::Tsx, s) {
                            add(path, 4, "JSX in plain TypeScript", s.to_owned());
                            continue;
                        }
                        return Err(format!("invalid {group} in {key}"));
                    }
                    if !split && group == "bad" {
                        for (offset, _) in s.match_indices(['(', '[', '{', ',']) {
                            let mut code = s.to_owned();
                            code.insert(offset + 1, '\n');
                            if valid(lang, &code) {
                                add(path, 7, "line break", code);
                                split = true;
                                break;
                            }
                        }
                    }
                    match lang {
                        Lang::TypeScript | Lang::Tsx | Lang::JavaScript | Lang::Python => {
                            let original = if lang == Lang::JavaScript && id.starts_with("ui-") {
                                names
                                    .iter()
                                    .find(|n| n.ends_with(".jsx"))
                                    .map_or(path, String::as_str)
                            } else {
                                path
                            };
                            for (edit, text) in super::variants(s, lang)? {
                                add(original, 6, edit, text);
                            }
                        }
                        Lang::Dart => (),
                        _ => {
                            for text in super::forms::edits(&language, s)? {
                                if valid(lang, &text) {
                                    add(path, 3, "format", text);
                                }
                            }
                        }
                    }
                    for name in &names {
                        add(name, 0, group, s.to_owned());
                    }
                    add(path, 3, group, format!("\n{s}"));
                    if group == "good" {
                        continue;
                    }
                    let nested = wrapper(lang, s);
                    if valid(lang, &nested) {
                        add(path, 2, group, nested);
                    }
                    if lang == Lang::Python
                        && let Some(pos) = s.find(['\'', '"'])
                    {
                        let mut code = s.to_owned();
                        code.insert(pos, 'f');
                        if valid(lang, &code) {
                            add(path, 3, "f-string", code);
                        }
                    }
                    if lang == Lang::Dart {
                        for (name, old, new) in [
                            ("typed", "final ", "final int "),
                            ("old keyword", "RegExp(", "new RegExp("),
                            ("old keyword", "Timer(", "new Timer("),
                            ("old keyword", "AsyncCache", "new AsyncCache"),
                            ("string", "'", "\""),
                        ] {
                            let code = if name == "string" {
                                s.replace(old, new)
                            } else {
                                s.replacen(old, new, 1)
                            };
                            if code != s && valid(lang, &code) {
                                add(path, 3, name, code);
                            }
                        }
                    }
                    add(path, 5, group, literal(lang, s));
                    for (kind, code) in ["before", "around", "after", "file-wide"]
                        .into_iter()
                        .zip(errors(lang, s))
                    {
                        add(path, 4, kind, code);
                    }
                    count += 1;
                }
                if count == 0 && group != "good" && lang != Lang::TypeScript {
                    return Err(format!("no {group} for {key}"));
                }
            }
            coverage(&key, &generated, &cols)?;
        }
    }
    if !matrix.is_empty() {
        return Err(format!("unused rules {:?}", matrix.keys()));
    }
    if !own.is_empty() {
        return Err(format!("no rule file for {own:?}"));
    }
    output.sort();
    Ok(output)
}
