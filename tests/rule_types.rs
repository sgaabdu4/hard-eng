use hard_eng::rules::{Context, Engine};
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Debug, Deserialize, PartialEq)]
struct Corpus {
    total: usize,
    files: Vec<Partial>,
}

#[derive(Debug, Deserialize, PartialEq)]
struct Partial {
    path: String,
    ranges: Vec<(usize, usize, usize, usize)>,
    hits: Vec<(String, usize)>,
}

fn check(corpus: &Corpus, expected: (usize, usize)) -> Result<(), String> {
    println!(
        "{} partial files in {} inputs",
        corpus.files.len(),
        corpus.total
    );
    for file in &corpus.files {
        println!("{} {:?}", file.path, file.ranges);
        if file.ranges.is_empty()
            || file
                .ranges
                .iter()
                .any(|&(a, b, c, d)| a == 0 || b == 0 || d == 0 || (c, d) < (a, b))
        {
            return Err(format!("invalid ranges in {}", file.path));
        }
        for (rule, n) in &file.hits {
            if file.ranges.iter().any(|&(a, _, b, _)| (a..=b).contains(n)) {
                return Err(format!(
                    "unread reference finding {rule} {} line {n}",
                    file.path
                ));
            }
        }
    }
    if (corpus.total, corpus.files.len()) != expected {
        return Err("review the changed corpus or grammar".into());
    }
    Ok(())
}

fn scan(root: &Path) -> Result<Corpus, String> {
    let read = |path: &str| fs::read_to_string(root.join(path)).map_err(|e| e.to_string());
    let engine = Engine::embedded()?;
    let files = read("files")?;
    let reference = read("reference")?;
    let mut corpus = Corpus {
        total: files.lines().count(),
        files: Vec::new(),
    };
    for line in files.lines() {
        let (path, _) = line.split_once('\t').ok_or("missing UI flag")?;
        if !Path::new(path)
            .components()
            .all(|p| matches!(p, std::path::Component::Normal(_)))
        {
            return Err("expected a relative source path".into());
        }
        let text = read(path)?;
        let (_, partial) = engine
            .scan_with_context([(
                path,
                text.as_str(),
                Context {
                    ui: true,
                    ..Context::default()
                },
            )])?
            .into_parts();
        for file in partial {
            let mut hits = Vec::new();
            for entry in reference.lines() {
                let mut parts = entry.split('\t');
                let rule = parts.next().ok_or("missing rule")?;
                if parts.next() == Some(path) {
                    let n = parts
                        .next()
                        .ok_or("missing line")?
                        .parse()
                        .map_err(|_| "invalid line")?;
                    hits.push((rule.to_owned(), n));
                }
            }
            corpus.files.push(Partial {
                path: file.file,
                hits,
                ranges: file
                    .ranges
                    .into_iter()
                    .map(|r| {
                        (
                            *r.lines.start(),
                            r.start_column,
                            *r.lines.end(),
                            r.end_column,
                        )
                    })
                    .collect(),
            });
        }
    }
    Ok(corpus)
}

#[test]
fn joined_lines_keep_the_finding_after_the_unread_construct() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let mut failures = Vec::new();
    for (path, form, unread, after, id) in [
        (
            "ui/a.css",
            ".icon{mask:url(#shape-mask)}",
            "mask:url(#shape-mask)",
            ".card{transition:all 1s}",
            "ui-transition-all",
        ),
        (
            "ui/a.css",
            "@font-face{src:url(./icon.woff)format('woff')}",
            "src:url(./icon.woff)format('woff')",
            ".card{transition:all 1s}",
            "ui-transition-all",
        ),
        (
            "ui/a.css",
            "@media only screen and (width<=600px){.card{width:100%}}",
            "@media only screen and (width<=600px)",
            ".card{transition:all 1s}",
            "ui-transition-all",
        ),
        (
            "ui/a.css",
            ".card{--theme\\.ink:#ffffff}",
            "--theme\\.ink:#ffffff",
            ".card{transition:all 1s}",
            "ui-transition-all",
        ),
        (
            "src/a.ts",
            "interface A<out T> { label: 'jsonb' }",
            "interface A<out T> { label: 'jsonb' }",
            "jsonb('ok');",
            "hot-path-json-column",
        ),
        (
            "src/a.js",
            "export {f as null};",
            "f as null",
            "jsonb('ok');",
            "hot-path-json-column",
        ),
    ] {
        let text = format!("{form} {after}");
        let (hits, partial) = engine
            .scan_with_context([(
                path,
                text.as_str(),
                Context {
                    ui: true,
                    ..Context::default()
                },
            )])?
            .into_parts();
        let start = text.find(unread).ok_or("missing unread form")?;
        let end = start + unread.len();
        if partial.len() != 1
            || partial[0].ranges.len() != 1
            || partial[0].ranges[0].bytes != (start..end)
            || partial[0].to_string()
                != format!(
                    "{path} not fully read (line 1, columns {} to {end})",
                    start + 1
                )
            || hits
                .iter()
                .filter(|h| h.rule.as_deref() == Some(id) && h.line == Some(1))
                .count()
                != 1
        {
            failures.push(format!("{text} {partial:?} {hits:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[test]
fn type_declarations_keep_the_next_lines_readable() -> Result<(), String> {
    let engine = Engine::embedded()?;
    let mut failed = Vec::new();
    let after = "jsonb('ok');\nqueueMicrotask(run);\nnew Array(n).fill(false);";
    let (hits, partial) = engine.scan([("a.ts", after)])?.into_parts();
    assert!(partial.is_empty());
    assert_eq!(hits.len(), 3);
    for form in [
        "interface A<out T> {\n tag: 'jsonb';\n}",
        "interface A<in T> {\n tag: 'jsonb';\n}",
        "type A<T> = import('x').Y<\n  T, 'jsonb'\n>;",
        "type A = Readonly<\n import('x').Y['jsonb']\n>;",
        "declare module 'm' {\n global { interface C { tag: 'jsonb' } }\n}",
        "export type *\n as Group\n from 'jsonb';",
        "export default function (): {\n tag: 'jsonb';\n};",
        "interface A {\n abstract?: boolean;\n tag: 'jsonb';\n}",
        "interface A {\n [K in keyof readonly any[]]?: 'jsonb';\n}",
        "declare module '*' with { type: 'text' } {\n export default 'jsonb';\n}",
        "interface A {\n <T>(v: T): (T extends true ? T : never) extends true\n  ? 'jsonb' : never\n <U>(v: U): U\n}",
        "interface A<> {\n tag: 'jsonb';\n}",
        "```ts,example ````;",
        "export default class {\n readonly x: {\n new <T>(s: import('x').Y<T>): T;\n };\n tag: 'jsonb';\n}",
        "export default class A {\n readonly x: {\n new <T>(s: import('x').Y<T>): T;\n };\n tag: 'jsonb';\n}",
    ] {
        let last = form.lines().count();
        for suffix in ["", after] {
            let source = format!("{form}\n{suffix}");
            let (actual, files) = engine.scan([("a.ts", source.as_str())])?.into_parts();
            let expected = if suffix.is_empty() { &[][..] } else { &hits };
            if files.len() != 1
                || files[0].file != "a.ts"
                || !files[0]
                    .ranges
                    .iter()
                    .any(|r| r.lines.contains(&1) && r.lines.contains(&last))
                || actual.len() != expected.len()
                || actual
                    .iter()
                    .zip(expected)
                    .any(|(a, b)| a.rule != b.rule || a.line != b.line.map(|n| n + last as u32))
            {
                failed.push(format!(
                    "{form:?} with suffix {} {files:?} {actual:?}",
                    !suffix.is_empty()
                ));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    Ok(())
}

#[test]
fn corpus_rejects_reference_hits_on_unread_lines() -> Result<(), String> {
    for (data, variable, expected) in [
        (
            include_str!("data/rule_types.json"),
            "RULE_TYPES_REAL",
            (4487, 41),
        ),
        (include_str!("data/rule_css.json"), "RULE_CSS_REAL", (9, 6)),
    ] {
        let mut corpus: Corpus = serde_json::from_str(data).map_err(|e| e.to_string())?;
        check(&corpus, expected)?;
        if let Some(root) = std::env::var_os(variable) {
            let live = scan(Path::new(&root))?;
            check(&live, expected)?;
            assert_eq!(corpus, live);
        }
        let first = corpus.files.first_mut().ok_or("no partial files")?;
        first
            .hits
            .push(("sample".into(), first.ranges.first().ok_or("no ranges")?.0));
        assert!(check(&corpus, expected).is_err());
    }
    Ok(())
}
