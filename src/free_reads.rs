//! What a script can read beside its imports. A script that touches files, `Bun`, its process or its own place reads
//! every file, except when each such use has one of a few plain forms that show their whole place.

#[path = "free_reads/heard.rs"]
mod heard;

use crate::covered::project_path;
use crate::documents;
use crate::graph;
use heard::uploads_bytes;
pub(super) use heard::{without_heard, without_lists};
use std::collections::BTreeSet;

/// Modules of the computer that read no file. Each other `node:` module counts.
const HARMLESS: [&str; 24] = [
    "assert",
    "assert/strict",
    "async_hooks",
    "buffer",
    "console",
    "constants",
    "crypto",
    "dns",
    "events",
    "http",
    "https",
    "net",
    "os",
    "path",
    "path/posix",
    "perf_hooks",
    "querystring",
    "stream",
    "string_decoder",
    "timers",
    "timers/promises",
    "url",
    "util",
    "zlib",
];
/// Names that lead to a file wherever they stand in quotes.
const MODULES: [&str; 13] = [
    "Bun",
    "bun",
    "child_process",
    "cluster",
    "file:",
    "fs",
    "fs/promises",
    "inspector",
    "module",
    "process",
    "repl",
    "vm",
    "worker_threads",
];
/// Packages that open no script, text or plan of the project, each with what lies below its name. Each other package
/// counts as one that does.
const PACKAGES: [&str; 62] = [
    "@anthropic-ai/sdk",
    "@dnd-kit",
    "@faker-js/faker",
    "@floating-ui",
    "@happy-dom/global-registrator",
    "@headlessui",
    "@heroicons",
    "@hookform/resolvers",
    "@radix-ui",
    "@reduxjs/toolkit",
    "@stripe/stripe-js",
    "@supabase/supabase-js",
    "@tanstack",
    "@testing-library",
    "ai",
    "appwrite",
    "axios",
    "big.js",
    "bignumber.js",
    "bun:test",
    "class-variance-authority",
    "clsx",
    "date-fns",
    "dayjs",
    "decimal.js",
    "dompurify",
    "fast-check",
    "fflate",
    "framer-motion",
    "immer",
    "jose",
    "jotai",
    "ky",
    "lodash",
    "lodash-es",
    "lucide-react",
    "luxon",
    "motion",
    "nanoid",
    "next/headers",
    "next/image",
    "next/link",
    "next/navigation",
    "next/server",
    "node-appwrite",
    "openai",
    "pdf-lib",
    "pdfjs-dist",
    "react",
    "react-dom",
    "react-hook-form",
    "react-redux",
    "react-router",
    "react-router-dom",
    "recharts",
    "redux",
    "rxjs",
    "stripe",
    "swr",
    "tailwind-merge",
    "uuid",
    "zod",
];
/// Parts of these packages that read files of the project.
const READERS: [&str; 4] = [
    "@tanstack/router-cli",
    "@tanstack/router-generator",
    "@tanstack/router-plugin",
    UPLOAD,
];
const UPLOAD: &str = "node-appwrite/file";
const FILES: [&str; 4] = ["node:fs", "fs", "node:fs/promises", "fs/promises"];
/// Calls of these modules that tell nothing about a file.
const WRITES: [&str; 14] = [
    "appendFile",
    "appendFileSync",
    "chmod",
    "chmodSync",
    "mkdir",
    "mkdirSync",
    "mkdtemp",
    "mkdtempSync",
    "rm",
    "rmSync",
    "utimes",
    "utimesSync",
    "writeFile",
    "writeFileSync",
];
const READS: [&str; 12] = [
    "access",
    "accessSync",
    "createReadStream",
    "existsSync",
    "lstat",
    "lstatSync",
    "readFile",
    "readFileSync",
    "readdir",
    "readdirSync",
    "stat",
    "statSync",
];
/// What a script can take from an object without a read of a file.
const TAKEN: [(&str, &[&str]); 3] = [
    (
        "Bun",
        &[
            "CryptoHasher",
            "deepEquals",
            "env",
            "escapeHTML",
            "fetch",
            "gc",
            "hash",
            "inspect",
            "nanoseconds",
            "password",
            "randomUUIDv7",
            "revision",
            "sleep",
            "sleepSync",
            "version",
        ],
    ),
    (
        "process",
        &[
            "arch",
            "emit",
            "env",
            "exit",
            "exitCode",
            "hrtime",
            "memoryUsage",
            "nextTick",
            "off",
            "on",
            "once",
            "pid",
            "platform",
            "stderr",
            "stdout",
            "uptime",
            "version",
            "versions",
        ],
    ),
    ("import.meta", &["env", "hot", "main"]),
];
/// Words that lead to a file or to the place of the script.
const WORDS: [&str; 10] = [
    "Deno",
    "Function",
    "INIT_CWD",
    "PWD",
    "__dirname",
    "__filename",
    "dirname",
    "eval",
    "pathToFileURL",
    "file://",
];
const OWN: [&str; 3] = ["import.meta.dirname", "import.meta.dir", "__dirname"];

/// What one script can read.
pub(super) enum Reads {
    Every,
    /// Files and folders in full, and patterns, each with the folder that it is taken from.
    Known(Vec<Place>, Vec<(String, Option<Place>)>),
}

/// A path in small letters, as a Mac finds a file by both.
#[derive(Debug, PartialEq)]
pub(super) enum Place {
    /// From the top of the project.
    Known(String),
    /// From a working folder.
    Loose(String),
}

impl Place {
    fn holds(&self, target: &str) -> bool {
        match self {
            Self::Known(place) => graph::below(place, target).is_some() || place == target,
            Self::Loose(path) => format!("/{target}/").contains(&format!("/{path}/")),
        }
    }
}

impl Reads {
    /// `own` holds the names of the packages of the project.
    pub(super) fn of(file: &str, text: &str, own: &BTreeSet<String>) -> Self {
        let (text, has_plugin) = without_own_start(text);
        let is_open =
            |name: &str| !is_known(name, own) && !(name == UPLOAD && uploads_bytes(&text));
        if packages(&text).any(is_open) {
            return Self::Every;
        }
        let Some((left, names)) = without_imports(&text, has_plugin) else {
            return Self::Every;
        };
        let (mut places, mut patterns) = (Vec::new(), Vec::new());
        let (mut left, mut rest) = (left.as_str(), String::new());
        let mut before = ' ';
        while let Some(sign) = left.chars().next() {
            let found = (!is_part(before) && (before != '.' || rest.ends_with("...")))
                .then(|| shown(file, left, &names))
                .flatten();
            if let Some((after, place, pattern)) = found {
                match pattern {
                    Some(pattern) => patterns.push((pattern.to_owned(), Some(place))),
                    None => places.push(place),
                }
                rest.push(' ');
                (left, before) = (after, ' ');
                continue;
            }
            rest.push(sign);
            before = sign;
            left = left.get(sign.len_utf8()..).unwrap_or_default();
        }
        if touches(&rest, &names) {
            return Self::Every;
        }
        let stars = graph::quoted(&rest).map(|(_, named)| named);
        let stars = stars.filter(|named| named.contains("**") || named.contains("*."));
        patterns.extend(stars.map(|named| (named.to_owned(), None)));
        Self::Known(places, patterns)
    }

    /// Whether the script can read the file, or a folder that holds it, by a name that does not stand in it.
    pub(super) fn holds(&self, target: &str) -> bool {
        let target = target.to_lowercase();
        let ending = target.rsplit('.').next().unwrap_or_default();
        match self {
            Self::Every => true,
            Self::Known(places, patterns) => {
                places.iter().any(|place| place.holds(&target))
                    || patterns.iter().any(|(pattern, place)| {
                        !documents::is_foreign(&pattern.to_lowercase(), ending)
                            && place.as_ref().is_none_or(|place| place.holds(&target))
                    })
            }
        }
    }
}

fn is_part(sign: char) -> bool {
    sign.is_alphanumeric() || matches!(sign, '_' | '$')
}

/// What stands before and after each use of the name as a whole word.
pub(super) fn uses<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    text.match_indices(name).filter_map(move |(at, _)| {
        let before = text.get(..at)?;
        let after = text.get(at + name.len()..)?;
        (!before.ends_with(is_part) && !after.starts_with(is_part)).then_some((before, after))
    })
}

/// The packages and modules that a script loads, without imports of types.
fn packages(text: &str) -> impl Iterator<Item = &str> {
    const LOADS: [&str; 5] = ["from", "import", "import(", "require(", "resolve("];
    graph::quoted(text).filter_map(|(end, named)| {
        // A quote that ends a text starts none, and no package has other signs in its name.
        let is_name = |sign: char| sign.is_ascii_alphanumeric() || "@/._-~$#:".contains(sign);
        if !named.chars().all(is_name) {
            return None;
        }
        let before = text.get(..end - named.len() - 1)?.trim_end();
        let is_loaded = LOADS.iter().any(|word| {
            let start = before.strip_suffix(word);
            start.is_some_and(|start| !start.ends_with(is_part))
        });
        let last = before.rfind("import").and_then(|at| before.get(at..));
        let last = last.and_then(|last| last.strip_prefix("import type ")?.strip_suffix("from"));
        // Only what a list of names can hold. Else the words stand in a text or belong to an earlier import.
        let is_type = last.is_some_and(|names| {
            let is_listed =
                |sign: char| is_part(sign) || sign.is_whitespace() || "{},*".contains(sign);
            !names.trim().is_empty()
                && names.chars().all(is_listed)
                && uses(names, "export").next().is_none()
        });
        (is_loaded && !is_type).then_some(named)
    })
}

fn is_known(name: &str, own: &BTreeSet<String>) -> bool {
    let is_in = |known: &str| {
        let below = name.strip_prefix(known);
        below.is_some_and(|below| below.is_empty() || below.starts_with('/'))
    };
    // No package has a name that starts like the last four, so these are paths of the project.
    name.is_empty()
        || ["node:", ".", "@/", "~", "#", "$"]
            .iter()
            .any(|start| name.starts_with(start))
        || FILES.contains(&name)
        || HARMLESS.contains(&name)
        || name == "bun"
        || PACKAGES.iter().any(|known| is_in(known)) && !READERS.iter().any(|known| is_in(known))
        || own.iter().any(|known| is_in(known))
}

/// The text without its lines of comment, without a read of the started test, and without the read of a plugin that
/// hands an imported file on.
fn without_own_start(text: &str) -> (String, bool) {
    // A line that only looks like a comment can end a text of many lines and go on with code.
    let is_comment = |line: &&str| {
        let line = line.trim();
        let is_whole = line.starts_with("/*") && line.find("*/") == line.len().checked_sub(2);
        let is_line =
            line.starts_with("//") && !line.contains("*/") && !line.contains(['(', ';', '"']);
        (is_line || is_whole) && !line.contains('$')
    };
    let lines: Vec<&str> = text.lines().filter(|line| !is_comment(line)).collect();
    let left = without_main(&lines.join("\n"));
    if is_plain_plugin(&left) {
        return (left.replace("Bun.file(path)", "(path)"), true);
    }
    (left, false)
}

/// The text without the questions that a script asks about the name or the text of the started test.
fn without_main(text: &str) -> String {
    const ASKED: [&str; 2] = ["readFileSync(Bun.main, \"utf8\")", "Bun.main"];
    const QUESTIONS: [&str; 3] = [".endsWith(", ".startsWith(", ".includes("];
    let asked = ASKED.iter().flat_map(|asked| {
        let forms = QUESTIONS.iter();
        forms.map(move |question| (format!("{asked}{question}"), *question))
    });
    asked.fold(text.to_owned(), |text, (form, question)| {
        text.replace(&form, &format!("(\"\"){question}"))
    })
}

/// Whether the script holds one plugin of Bun, and it hands on the unchanged text of scripts, whose imports this
/// program reads by their own names.
fn is_plain_plugin(text: &str) -> bool {
    const SETUP: &str = "setup(build) {";
    const START: &str = "build.onLoad({ filter: ";
    const ANSWER: &str = "({ path }) =>";
    const READ: &str = "contents: await Bun.file(path).text(),";
    let once = [
        SETUP,
        START,
        ANSWER,
        READ,
        "Bun.file(path)",
        "contents",
        "plugin(",
    ];
    if once.iter().any(|form| text.matches(form).count() != 1)
        || text.contains("...")
        || uses(text, "build").count() != 2
    {
        return false;
    }
    let Some((before, after)) = text.split_once(START) else {
        return false;
    };
    let Some((filter, after)) = after.split_once(" }, ") else {
        return false;
    };
    let after = after.strip_prefix("async ").unwrap_or(after);
    let answer = after.strip_prefix(ANSWER);
    let Some((answer, behind)) = answer.and_then(|answer| answer.split_once(READ)) else {
        return false;
    };
    let named = format!("const {filter} = ");
    let filter = match before.split_once(&named) {
        Some((_, rest)) => rest.split(';').next().unwrap_or_default(),
        None => filter,
    };
    // Another use can give the name to something else.
    let is_read = |(_, after): (&str, &str)| {
        after.starts_with('.')
            || after
                .strip_prefix(')')
                .is_some_and(|after| after.starts_with([';', ',', ')']))
    };
    let is_only_answer = match answer.matches("return").count() {
        0 => answer.trim() == "({",
        1 => answer.trim_end().ends_with("return {"),
        _ => false,
    };
    takes_scripts(filter)
        && is_only_answer
        && !behind.contains("return")
        && left_open(answer).is_some_and(|open| open > 0)
        && uses(answer, "path").all(is_read)
}

/// Whether the pattern of a plugin takes only files whose imports this program reads.
fn takes_scripts(filter: &str) -> bool {
    const ENDINGS: [&str; 8] = ["cjs", "cts", "js", "jsx", "mjs", "mts", "ts", "tsx"];
    let ending = filter
        .strip_prefix('/')
        .and_then(|text| text.strip_suffix("$/"));
    let Some((stem, endings)) = ending.and_then(|text| text.rsplit_once("\\.")) else {
        return false;
    };
    let list = endings
        .strip_prefix('(')
        .and_then(|list| list.strip_suffix(')'));
    let list = list.map(|list| list.strip_prefix("?:").unwrap_or(list));
    let mut endings = list.unwrap_or(endings).split('|');
    !stem.contains('|') && endings.all(|ending| ENDINGS.contains(&ending))
}

/// How many brackets the text leaves open, or `None` when it closes one that was open before it.
fn left_open(text: &str) -> Option<usize> {
    let mut signs = text.chars();
    signs.try_fold(0_usize, |depth, sign| match sign {
        '(' | '{' | '[' => Some(depth + 1),
        ')' | '}' | ']' => depth.checked_sub(1),
        _ => Some(depth),
    })
}

/// The text without its plain imports from `bun` and the modules of files, and the names that these bring. `None` when
/// one brings a name that this program does not know.
fn without_imports(text: &str, has_plugin: bool) -> Option<(String, Vec<&str>)> {
    let (mut left, mut names) = (String::new(), Vec::new());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("import") {
        left.push_str(before);
        rest = after;
        let import = after.trim_start().strip_prefix('{').and_then(|inside| {
            let (inside, after) = inside.split_once(['}', ';', '"'])?;
            let after = after.trim_start().strip_prefix("from")?.trim_start();
            let quote = after.chars().next().filter(|sign| "\"'".contains(*sign))?;
            let (module, after) = after.get(1..)?.split_once(quote)?;
            (FILES.contains(&module) || module == "bun").then_some((inside, module, after))
        });
        let Some((inside, module, after)) = import else {
            left.push_str("import");
            continue;
        };
        for name in inside.split(',').map(str::trim) {
            let is_plugin = module == "bun" && name == "plugin" && has_plugin;
            if name.is_empty() || name.starts_with("type ") || is_plugin {
                continue;
            }
            let is_known = if module == "bun" {
                name == "Glob"
            } else {
                READS.contains(&name) || WRITES.contains(&name)
            };
            if !is_known {
                return None;
            }
            names.push(name);
        }
        rest = after;
    }
    left.push_str(rest);
    Some((left, names))
}

/// Words that code can hold beside a name.
const CODE: [&str; 18] = [
    "as",
    "await",
    "case",
    "default",
    "delete",
    "do",
    "else",
    "extends",
    "in",
    "instanceof",
    "new",
    "of",
    "return",
    "satisfies",
    "throw",
    "typeof",
    "void",
    "yield",
];

/// Whether another word stands beside the name or a quoted text ends behind it, which code does not have.
fn is_prose(before: &str, after: &str) -> bool {
    let next = after.strip_prefix(' ').unwrap_or_default();
    let next = next.split(|sign| !is_part(sign)).next().unwrap_or_default();
    let last = before.strip_suffix(' ').unwrap_or_default();
    let last = last
        .rsplit(|sign| !is_part(sign))
        .next()
        .unwrap_or_default();
    let is_word = |word: &str| word.starts_with(char::is_alphabetic) && !CODE.contains(&word);
    after.starts_with(['"', '\'']) || is_word(next) || is_word(last)
}

/// Whether the text, without the forms that show their place, still holds a way to a file.
fn touches(text: &str, names: &[&str]) -> bool {
    let is_module = |named: &str| {
        let node = named.strip_prefix("node:");
        node.is_some_and(|name| !HARMLESS.contains(&name)) || MODULES.contains(&named)
    };
    let takes = |(object, harmless): &(&str, &[&str])| {
        uses(text, object).any(|(before, after)| {
            let after = after.strip_prefix('?').unwrap_or(after);
            let Some(taken) = after.strip_prefix('.') else {
                return !is_prose(before, after);
            };
            let is_end = taken.starts_with([' ', '"', '\'']);
            let taken = taken.split(|sign| !is_part(sign)).next();
            !is_end && !taken.is_some_and(|taken| harmless.contains(&taken))
        })
    };
    graph::quoted(text).any(|(_, named)| is_module(named))
        || WORDS.iter().any(|word| match word.ends_with(is_part) {
            true => uses(text, word).next().is_some(),
            false => text.contains(word),
        })
        || TAKEN.iter().any(takes)
        || names
            .iter()
            .filter(|name| !WRITES.contains(name))
            .any(|name| uses(text, name).next().is_some())
}

/// The form at the start of the text that shows all that it reads, with the text after it.
fn shown<'a>(
    file: &str,
    text: &'a str,
    names: &[&str],
) -> Option<(&'a str, Place, Option<&'a str>)> {
    let pattern = ["new Bun.Glob(", "new Glob("]
        .iter()
        .find_map(|start| text.strip_prefix(start));
    if let Some(call) = pattern {
        let (pattern, after) = quoted(call)?;
        let scan = after.strip_prefix(").")?;
        let scan = ["scanSync(", "scan("]
            .iter()
            .find_map(|start| scan.strip_prefix(start))?;
        let (place, after) = place(file, scan)?;
        let is_plain = !pattern.contains("..") && !pattern.starts_with('/');
        return (is_plain && after.starts_with(')')).then_some((after, place, Some(pattern)));
    }
    let word = text.split(|sign| !is_part(sign)).next()?;
    let call = if READS.contains(&word) && names.contains(&word) {
        text.get(word.len()..)?.strip_prefix('(')
    } else {
        text.strip_prefix("Bun.file(")
    };
    if let Some(call) = call {
        let (place, after) = place(file, call)?;
        return after
            .starts_with([',', ')'])
            .then_some((after, place, None));
    }
    if !["new URL(", "join(", "path.join("]
        .iter()
        .any(|start| text.starts_with(start))
    {
        return None;
    }
    // A place that is given away is one file. From a folder a name could lead on.
    let (place, after) = place(file, text)?;
    let Place::Known(path) = &place else {
        return None;
    };
    let is_file = path.rsplit('/').next()?.contains('.');
    let ends = [".href", ".pathname", ".toString()"];
    let end = ends.iter().find_map(|end| after.strip_prefix(end));
    let is_whole = end
        .unwrap_or(after)
        .trim_start()
        .starts_with([',', ')', ';']);
    (is_file && is_whole).then_some((after, place, None))
}

/// The plain quoted text at the start, with the text after it.
fn quoted(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    let quote = text.chars().next().filter(|sign| "\"'`".contains(*sign))?;
    let (named, after) = text.get(1..)?.split_once(quote)?;
    let is_plain = !named.contains(['\\', '$', '\n', '%', '?', '#', ':']);
    is_plain.then_some((named, after))
}

/// The place at the start of the text, when it shows it in full, with the text after it.
fn place<'a>(file: &str, text: &'a str) -> Option<(Place, &'a str)> {
    let text = text.trim_start();
    let known = |path: &str| {
        let path = project_path(graph::folder_of(file), path)?;
        let is_own = path.split('/').all(|part| part != "node_modules");
        is_own.then(|| Place::Known(path.to_lowercase()))
    };
    if let Some(call) = text.strip_prefix("new URL(") {
        let (path, after) = quoted(call)?;
        let after = after.trim_start().strip_prefix(',')?.trim_start();
        let after = after.strip_prefix("import.meta.url")?.trim_start();
        let after = after.strip_prefix(',').unwrap_or(after).trim_start();
        return Some((known(path)?, after.strip_prefix(')')?));
    }
    let own = |text: &'a str| {
        let after = OWN.iter().find_map(|own| text.strip_prefix(own))?;
        (!after.starts_with(is_part)).then_some(after)
    };
    let join = ["path.join(", "join("]
        .iter()
        .find_map(|start| text.strip_prefix(start));
    if let Some(call) = join {
        let mut after = own(call.trim_start())?.trim_start();
        let mut path = String::from(".");
        while let Some(next) = after.strip_prefix(',') {
            if next.trim_start().starts_with(')') {
                after = next.trim_start();
                break;
            }
            let (part, rest) = quoted(next)?;
            path = format!("{path}/{part}");
            after = rest.trim_start();
        }
        return Some((known(&path)?, after.strip_prefix(')')?));
    }
    if let Some(after) = own(text) {
        return Some((known(".")?, after));
    }
    if let Some(inside) = text.strip_prefix("`${") {
        let (path, after) = own(inside)?.strip_prefix('}')?.split_once('`')?;
        let is_plain = path.starts_with('/') && !path.contains(['\\', '$', '\n']);
        return Some((is_plain.then(|| known(&format!(".{path}")))??, after));
    }
    let (path, after) = quoted(text)?;
    let path = path.strip_prefix("./").unwrap_or(path);
    let is_own = !path.starts_with('/') && !path.split('/').any(|part| part == "node_modules");
    // The working folder is not known, so what a `..` at the start leaves is not either.
    let path = project_path("", path).filter(|path| is_own && !path.is_empty())?;
    Some((Place::Loose(path.to_lowercase()), after))
}

#[cfg(test)]
mod tests {
    use super::Reads;
    use std::collections::BTreeSet;

    const FS: &str = "import { readFileSync, readdirSync, appendFileSync } from \"node:fs\";\n";

    fn can_read(text: &str) -> bool {
        let own = BTreeSet::from(["@one/shared".to_owned()]);
        Reads::of("docs/one.test.ts", text, &own).holds("docs/content/a.md")
    }

    #[test]
    fn a_read_leaves_a_file_alone_only_when_its_whole_place_is_shown() {
        let own = [
            "readFileSync(name, \"utf8\")",
            "readFileSync(`${import.meta.dir}/${name}.md`, \"utf8\")",
            "readFileSync(`${import.meta.dir}/images/${name}`)",
            "readFileSync(new URL(`./images/${name}`, import.meta.url))",
            "readFileSync(`${ROOT}/images/b.md`)",
            "readFileSync(\"images/\" + name)",
            "readFileSync(resolve(fileURLToPath(import.meta.url), \"../images\"))",
            "readFileSync(`${import.meta.dir}/../node_modules/@one/docs/b.md`)",
            "readFileSync(\"node_modules/@one/docs/b.md\")",
            "readFileSync(\"%2e%2e/docs/b.md\")",
            "readFileSync(\"/one/b.md\")",
            "readFileSync(Bun.main + \"/../../docs/content/a.md\", \"utf8\")",
            "/* One. */ readFileSync(name); /* Two. */",
            "`\n// ${readFileSync(name)}\n`",
            "const all = [`\n// header`, readFileSync(name, \"utf8\")].join(\"\");",
            "/* old\n// note */ export const text = readFileSync(name, \"utf8\");",
            "readdirSync(import.meta.dir)",
            "readdirSync(import.meta.dir, \"utf8\")",
            "readdirSync(\"./\")",
            "readdirSync(\"docs\")",
            "readdirSync(\"Docs\")",
            "readdirSync(\"images/../docs\")",
            "readdirSync(\"../docs\")",
            "readdirSync(import.meta.dir + \"/images\")",
            "readdirSync(join(import.meta.dir, \"..\", \"docs\"), { recursive: true })",
            "readdirSync(`${import.meta.dir}/content`)",
            "readdirSync(new URL(\"./\", import.meta.url))",
            "names.map(readFileSync)",
            "export const io = { read: readFileSync };",
            "cached(readFileSync, name)",
            "export default { readFileSync };",
        ];
        for text in own {
            assert!(can_read(&format!("{FS}{text}")), "{text}");
        }
        let free = [
            "import { readFileSync as read } from \"node:fs\"; read(name)",
            "import * as disk from \"node:fs\"; disk.readFileSync(\"b.md\")",
            "import disk from \"node:fs\"; disk[call](name)",
            "import { realpathSync, appendFileSync } from \"node:fs\"; realpathSync(name)",
            "export { readFileSync } from \"node:fs\";",
            "const { readFileSync } = require(\"fs\"); readFileSync(\"b.md\")",
            "import { stat } from \"node:fs/promises\"; stat(name)",
            "Bun.file(at(\"intro\")).text()",
            "Bun.file(new URL(\"./images/\", import.meta.url) + name)",
            "Bun.mmap(\"docs/b.md\")",
            "const { file } = Bun; file(name)",
            "import { file } from \"bun\"; file(name)",
            "import { plugin } from \"bun\"; plugin({ setup(build) { build.onLoad(all, ({ path }) => Bun.file(other)) } });",
            "build.onLoad(all, ({ path }) => { path = name; return Bun.file(path); });",
            "one(({ path }) => Bun.file(path));",
            "build.onLoad(all, serve(pages.map(({ path }) => Bun.file(path))));",
            "build.onLoad(all, async ({ path }) => { say(path); }); async function load(path) { return Bun.file(path); }",
            "build.onLoad(all, async ({ path }) => { return all.map((path) => Bun.file(path)); });",
            "plugin({ setup(build) { build.onLoad(all, load) } })\ntest.each(pages)(\"page\", async ({ path }) => {\n  say(await Bun.file(path).text())\n})",
            "build.onLoad(all, (args) => load(args)); test.each(pages)(\"page\", async ({ path }) => { say(await Bun.file(path).text()); });",
            "build.onLoad(all, ({ path }) => ({ contents: \"\" })); const texts = names.map((path) => Bun.file(path).text());",
            "build.onLoad(all, ({ path }) => ({ contents: \"\" })); for (const path of names) await Bun.file(path).text();",
            "build.onLoad(all, ({ path }) => Bun.file(path)); names.map((path) => Bun.file(path).text());",
            "import { InputFile } from \"node-appwrite/file\"; InputFile.fromPath(name)",
            "import { generator } from \"@tanstack/router-generator\"; generator(name)",
            "fetch(new URL(`../docs/${name}`, import.meta.url))",
            "fetch(new URL(\"../docs/\", import.meta.url) + name)",
            "export const docs = new URL(\"../images/\", import.meta.url);",
            "export const at = (name) => `${import.meta.dir}/${name}.md`;",
            "export const { dir } = import.meta;",
            "load(import.meta.resolve(name))",
            "fetch(\"file://\" + name)",
            "Bun.fetch(new URL(`../docs/${name}`, import.meta.url))",
            "const { cwd } = process; fetch(cwd())",
            "load(process.cwd())",
            "globalThis[\"process\"].cwd()",
            "const all = process as Shell;",
            "return process",
            "globalThis[\"Bun\"].file(name)",
            "load(process.env.PWD)",
            "new Bun.Glob(\"**/*.md\").scanSync()",
            "new Bun.Glob(\"*.md\").scanSync({ cwd: top })",
            "new Bun.Glob(\"*.md\").scanSync(`${import.meta.dir}/content`)",
            "new Bun.Glob(\"../*.md\").scanSync(`${import.meta.dir}/../src`)",
            "import { Glob } from \"bun\"; new Glob(\"*.ts\").scanSync(import.meta.dir); new Glob(name).scanSync(import.meta.dir)",
            "import { globSync } from \"glob\"; globSync(name)",
            "project.addSourceFilesAtPaths(\"docs/**/*.md\")",
            "import {$} from \"bun\"; await $`cat a`",
            "import { $ as sh } from \"bun\"; sh`cat a`",
            "import matter from \"gray-matter\"; matter.read(join(\"docs/content\", name))",
            "import { serveStatic } from \"hono/bun\"; serveStatic({ root: \"./\" })",
            "import ts from \"typescript\"; ts.sys.readDirectory(\"docs\")",
            "import { x } from \"tinyexec\"; await x(\"grep\", [\"-rl\", \"MARK\", \"docs\"])",
            "const shell = require(\"shelljs\"); shell.ls(\"docs\")",
            "const { build } = await import(\"vite\"); build({ root: \"site\" })",
            "walk(dirname(fileURLToPath(new URL(\"../package.json\", import.meta.url))))",
            "fetch(pathToFileURL(resolve(\"docs/content\", name)))",
            "new Bun.Glob(\"*.MD\").scanSync(`${import.meta.dir}/content`)",
            "import { Database } from \"bun:sqlite\"; new Database(name)",
        ];
        for text in free {
            assert!(can_read(text), "{text}");
        }
        let hidden = [
            "fetch(\"file:\" + Bun.main)",
            "fetch(Bun.main.replace(\"a\", \"b\"))",
            "import type { P } from './types'\nexport { readFile } from 'fs-extra'",
            "import type from \"fs-extra\"",
            "/**\n * Use import type for the shapes.\n */\nexport { readFile } from \"fs-extra\"",
            "say(`import type A`)\nexport { readFile } from \"fs-extra\"",
        ];
        for text in hidden {
            assert!(can_read(text), "{text}");
        }
        let known = [
            "readFileSync(\"docs/b.md\", \"utf8\")",
            "readFileSync(join(import.meta.dir, \"..\", \"b.md\"), \"utf8\")",
            "readFileSync(new URL(\"./b.md\", import.meta.url), \"utf8\")",
            "readdirSync(`${import.meta.dir}/images`)",
            "readdirSync(\"src\")",
            "appendFileSync(log, \"one\")",
            "new Bun.Glob(\"*.tsx\").scanSync(import.meta.dir)",
            "new Bun.Glob(\"*.md\").scanSync(`${import.meta.dir}/../src`)",
            "load(new URL(\"./b.png\", import.meta.url))",
            "load(new URL(\"./b.png\", import.meta.url).href)",
            "[...new Bun.Glob(\"*.tsx\").scanSync(`${import.meta.dir}/../src`)]",
            "say(\"The process that Bun runs. A process. The meta-data process, and more of the process.\")",
            "import { z } from \"zod/v4\"; import { one } from \"@one/shared/one\"; import { two } from \"@/lib/two\";",
            "text(part, \"from\"), [\"\"]",
            "if (Bun.main.endsWith(\".tsx\")) start(readFileSync(Bun.main, \"utf8\").startsWith(\"one\"))",
            "one();\n  /** Slugs from `lifestyles.items` (\"one\"). */\n// from `one`\ntwo();",
            "mock.module(\"undici\", () => ({ fetch: Bun.fetch }))",
            "import type { Plugin } from \"vite\";",
            "import { crc32 } from \"node:zlib\";",
            "expect(profile(name)).toBe(4 * 2); Bun.sleep(1); Bun.fetch(address); process.env.ONE; fetch(address)",
        ];
        for text in known {
            assert!(!can_read(&format!("{FS}{text}")), "{text}");
        }
    }

    #[test]
    fn a_plugin_hides_no_import_only_when_it_hands_on_the_text_of_scripts() {
        let plugin = "import { plugin } from \"bun\";\nconst ONE = /\\.test\\.(?:js|tsx)$/;\nplugin({ name: \"one\", setup(build) {\n build.onLoad({ filter: ONE }, async ({ path }) => { seen.push(path); if (seen.length > 1) { throw new Error(\"One.\"); } return { contents: await Bun.file(path).text(), loader: all.get(path.slice(1)) }; });\n} });";
        assert!(!can_read(plugin));
        let open = [
            ("(?:js|tsx)$", "page$"),
            ("(?:js|tsx)$", "(?:js|page)$"),
            ("/\\.test", "/a|\\.test"),
            ("(?:js|tsx)$/", "(?:js|tsx)/"),
            ("filter: ONE", "filter: other"),
            ("Bun.file(path).text(),", "Bun.file(path).text() + more,"),
            ("Bun.file(path)", "Bun.file(other)"),
            ("seen.push(path);", "path += \"x\";"),
            (
                "path.slice(1)) }; });",
                "path.slice(1)) }; return generated(path); });",
            ),
            ("seen.push(path);", "if (one) return generated(path);"),
            ("seen.push(path);", "path ??= name;"),
            ("seen.push(path);", "[path] = names;"),
            ("loader: all.get(path.slice(1))", "...other"),
            (
                "setup(build) {",
                "setup(build) { build.onResolve({ filter: ONE }, other);",
            ),
            (
                "setup(build) {",
                "setup(build) { build.module(\"one\", other);",
            ),
            ("} });", "} }); plugin(other);"),
        ];
        for (old, new) in open {
            assert!(plugin.contains(old), "{old}");
            assert!(can_read(&plugin.replacen(old, new, 1)), "{old}: {new}");
        }
    }

    #[test]
    fn code_made_from_a_text_can_read_every_file() {
        for text in [
            "new Function(\"return 1\")();",
            "const make = Function; make(name)();",
        ] {
            assert!(can_read(text), "{text}");
        }
    }

    #[test]
    fn a_long_list_of_names_costs_no_time() {
        let names = "\"./pages/some-page.ts\",\n join( new URL( import { ".repeat(20_000);
        let start = std::time::Instant::now();
        assert!(!can_read(&names));
        assert!(start.elapsed().as_secs() < 5);
    }
}
