use super::python_code::has_test;
use super::{Files, NAMED, Run, Told, Tools, agrees, report, text_of};
use crate::git;
use crate::report::Location;
use crate::store::Lookup;
use crate::tools::sha256_hex;
use crate::verify::is_test_file;
use crate::work::{CheckError, io, path_args};
use ast_grep_core::{AstGrep, Node};
use ast_grep_language::SupportLang;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const SCANNER: &str = "opengrep";
const RULES: &str = "semgrep-rules";
pub(super) const TOOLS: [&str; 2] = [SCANNER, RULES];
const SCRIPTS: [&str; 8] = ["js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts"];
const DOCKER: [&str; 2] = ["dockerfile", "containerfile"];
/// The files that one start of the scanner reads, with the folders of their rules.
const GROUPS: [Group; 6] = [
    Group {
        has: |_, path| ending(path) == "py",
        rules: &["python"],
        own: Some(OWN_PYTHON),
    },
    Group {
        has: |_, path| SCRIPTS.contains(&ending(path)),
        rules: &["javascript", "typescript", "problem-based-packs"],
        own: Some(OWN_SCRIPTS),
    },
    Group {
        has: |_, path| is_docker(path),
        rules: &["dockerfile"],
        own: None,
    },
    Group {
        has: |_, path| ending(path) == "tf",
        rules: &["terraform"],
        own: None,
    },
    Group {
        has: is_kubernetes,
        rules: &["yaml"],
        own: None,
    },
    Group {
        has: is_app,
        rules: &[],
        own: Some(OWN_APPS),
    },
];
/// The pinned packs follow no request into a database command that is built apart, and into few addresses.
const OWN_SCRIPTS: (&str, &str) = ("risky-code-scripts.yaml", include_str!("risky-code.yaml"));
/// The pinned packs know no input of FastAPI.
const OWN_PYTHON: (&str, &str) = (
    "risky-code-python.yaml",
    include_str!("risky-code-python.yaml"),
);
/// The pinned packs hold no rule for Dart, for Swift or for the settings of a phone or desktop app.
const OWN_APPS: (&str, &str) = ("risky-code-apps.yaml", include_str!("risky-code-apps.yaml"));
/// Each own rule for an app needs one of these words, in small letters. Most files have none, and then no scan is owed.
const APP_WORDS: [(&str, &[&str]); 6] = [
    ("dart", &["badcertificate", "runinshell"]),
    (
        "swift",
        &[
            "urlcredential",
            "cc_md5",
            "cc_sha1",
            "insecure",
            "kccalgorithm",
            "kccoptionecbmode",
            "ksecattraccessiblealways",
            "secret",
            "passw",
            "token",
            "apikey",
            "api_key",
            "privatekey",
            "private_key",
        ],
    ),
    (
        "plist",
        &[
            "nsallowsarbitraryloads",
            "insecurehttploads",
            "enableimpeller",
        ],
    ),
    ("xml", &["enableimpeller"]),
    ("cc", &["set_enable_impeller"]),
    ("cpp", &["set_impeller_switch"]),
];
/// The pinned packs know the modules of Node only by their older names, such as `path` for `node:path`.
const NODE: [(&str, &str); 2] = [("\"node:", "\""), ("'node:", "'")];
const COPIES: &str = "risky-code-copies";
/// A log line must not hold a value with one of these names.
const SECRETS: [&str; 7] = [
    "api_key",
    "api-key",
    "apikey",
    "credential",
    "password",
    "secret",
    "token",
];
/// The first three share a file with a rule of a pack and are in no pack. The last one takes an object that was found by an id for HTML; an own rule stands for it.
const LEFT_OUT: [&str; 4] = [
    ".avoid-pickle",
    ".avoid-cPickle",
    ".avoid-dill",
    ".direct-response-write",
];
/// Two rules of one name in one folder. The scanner drops one of them and goes on.
const DROPPED: &str = "Duplicated rule id";
const TEST_FOLDERS: [&str; 3] = ["test", "tests", "__tests__"];
const DART_TEST_FOLDERS: [&str; 2] = ["integration_test", "test_driver"];
const LONGEST: usize = 300;
/// For one rule and one file, in seconds. The scanner counts the time of the clock, and 600 kB take
/// 6 seconds, so only an endless expression needs more, also on a machine with much other work.
const TIME_LIMIT: u32 = 600;
/// The time of a rule that follows a value from one function into another one grows with the square of the functions.
const LONG: usize = 100_000;
const FOLLOWS: &str = "taint_intrafile: true";
const STAYS: &str = "taint_intrafile: false";

struct Group {
    has: fn(&Path, &str) -> bool,
    rules: &'static [&'static str],
    /// The name and the text of the own rules for these files.
    own: Option<(&'static str, &'static str)>,
}

impl Group {
    /// Whether a rule follows a value from one function into another one.
    fn follows(&self) -> bool {
        self.own.is_some_and(|(_, text)| text.contains(FOLLOWS))
    }
}

/// `Dockerfile`, `Dockerfile.dev` and `web.dockerfile`.
fn is_docker(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    DOCKER.iter().any(|word| {
        let rest = name.strip_prefix(word);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '-']))
            || name
                .strip_suffix(word)
                .is_some_and(|rest| rest.ends_with('.'))
    })
}

/// Each object of Kubernetes names its version and its kind.
fn is_kubernetes(root: &Path, path: &str) -> bool {
    let has = |text: &str, word: &str| text.lines().any(|line| line.starts_with(word));
    ["yaml", "yml"].contains(&ending(path))
        && text_of(root, path).is_some_and(|text| has(&text, "apiVersion:") && has(&text, "kind:"))
}

fn is_app(root: &Path, path: &str) -> bool {
    let words = APP_WORDS.iter().find(|(own, _)| *own == ending(path));
    words.is_some_and(|(_, words)| {
        text_of(root, path).is_some_and(|text| {
            let text = text.to_ascii_lowercase();
            words.iter().any(|word| text.contains(word))
        })
    })
}

fn ending(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, ending)| ending)
}

/// Made-up faults are the work of a test.
fn is_test(root: &Path, path: &str) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let in_folder = |is_one: &dyn Fn(&str) -> bool| folders.split('/').any(is_one);
    if is_test_file(path) || in_folder(&|one| TEST_FOLDERS.contains(&one)) {
        return true;
    }
    match ending(path) {
        "dart" => {
            name.ends_with("_test.dart") || in_folder(&|one| DART_TEST_FOLDERS.contains(&one))
        }
        // An app can have a folder such as `LabTests`, so the file must be a test too.
        "swift" => {
            in_folder(&|one| one == "Tests")
                || in_folder(&|one| one.ends_with("Tests"))
                    && text_of(root, path).is_some_and(|text| {
                        let imports = ["import XCTest", "import Testing", "@testable import"];
                        imports.iter().any(|one| text.contains(one))
                    })
        }
        "plist" | "xml" | "cc" | "cpp" => false,
        _ => {
            name == "conftest.py"
                || name == "tests.py" && has_test(root, path)
                || name.starts_with("test_")
                || name.ends_with("_test.py")
        }
    }
}

pub(super) fn is_judged(root: &Path, path: &str) -> bool {
    !is_test(root, path) && GROUPS.iter().any(|group| (group.has)(root, path))
}

#[derive(Deserialize)]
struct Report {
    results: Vec<Found>,
    errors: Vec<Fault>,
    paths: Paths,
}

#[derive(Deserialize)]
struct Found {
    check_id: String,
    path: String,
    start: Start,
    extra: Extra,
}

#[derive(Deserialize)]
struct Start {
    line: u32,
}

#[derive(Deserialize)]
struct Extra {
    message: String,
    /// The code of the finding.
    #[serde(default)]
    lines: String,
    /// A comment in the code asks to hide it. It is a finding, and the exit code leaves it out.
    #[serde(default)]
    is_ignored: bool,
}

#[derive(Deserialize)]
struct Paths {
    scanned: BTreeSet<String>,
}

#[derive(Deserialize)]
struct Fault {
    /// A word, or a list that starts with it.
    #[serde(rename = "type")]
    kind: Value,
    path: Option<String>,
    rule_id: Option<String>,
    message: String,
}

impl Fault {
    /// The places that the scanner could not read, or the first line for a whole file. Its reader
    /// does not know each new form of a language, and the lint and types jobs find a broken file.
    fn unread(&self) -> Option<Vec<(String, u64)>> {
        if self.kind == "Syntax error" {
            return Some(vec![(self.path.clone()?, 1)]);
        }
        let [kind, places] = self.kind.as_array()?.as_slice() else {
            return None;
        };
        if kind != "PartialParsing" {
            return None;
        }
        let place = |one: &Value| {
            let line = one.pointer("/start/line")?.as_u64()?;
            Some((one.get("path")?.as_str()?.to_owned(), line))
        };
        places.as_array()?.iter().map(place).collect()
    }

    fn said(&self) -> String {
        let kind = self.kind.as_str().or_else(|| self.kind.get(0)?.as_str());
        if kind == Some("Timeout")
            && let (Some(path), Some(rule)) = (&self.path, &self.rule_id)
        {
            return format!(
                "the rule {rule} did not end in {TIME_LIMIT} s for {path}, so this file is not judged. Next step: look in this file for a long expression that the rule reads without an end, and split it"
            );
        }
        let message = self.message.split_whitespace().collect::<Vec<_>>();
        format!("{SCANNER} said: {}", message.join(" "))
    }
}

/// The text of a rule in one line, up to the end of a sentence.
fn short(message: &str) -> String {
    let text = message.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut kept = String::new();
    for sentence in text.split_inclusive(". ") {
        if !kept.is_empty() && kept.len() + sentence.len() > LONGEST {
            break;
        }
        kept.push_str(sentence);
    }
    kept.trim_end().to_owned()
}

/// What the scanner said about one file. It follows no value into another file, so the content of
/// the file, its path and the program with its pinned rules are all that counts.
#[derive(Default, Serialize, Deserialize)]
struct Answer {
    /// Line, rule and text.
    found: BTreeSet<(u32, String, String)>,
    /// The lines that could not be read.
    unread: BTreeSet<u64>,
    is_long: bool,
}

impl Answer {
    /// An own rule has no folder in its name. A rule of a pack for the same line says it already.
    fn keep_one_of_two(&mut self) {
        let is_own = |rule: &str| !rule.contains('.');
        let told: BTreeSet<u32> = self
            .found
            .iter()
            .filter(|(_, rule, _)| !is_own(rule))
            .map(|(line, ..)| *line)
            .collect();
        self.found
            .retain(|(line, rule, _)| !is_own(rule) || !told.contains(line));
    }
}

fn key(root: &Path, path: &str) -> Option<String> {
    let content = sha256_hex(&git::read_project_file(root, path)?);
    let build = env!("PROGRAM_BUILD");
    Some(sha256_hex(
        format!("risky code 4\n{build}\n{content}\n{path}").as_bytes(),
    ))
}

fn is_long(root: &Path, path: &str) -> bool {
    text_of(root, path).is_some_and(|text| text.len() > LONG)
}

fn stored(run: &Run<'_>, path: &str) -> Option<Answer> {
    match run.store?.lookup(&key(run.root, path)?) {
        Lookup::Report(report) => serde_json::from_slice(&report).ok(),
        _ => None,
    }
}

pub(super) fn known(run: &Run<'_>, files: &Files) -> Option<Told> {
    let answers = files.judged.iter();
    let answers = answers.map(|path| Some((path.clone(), stored(run, path)?)));
    answers
        .collect::<Option<BTreeMap<_, _>>>()
        .map(|answers| told(&answers))
}

fn told(answers: &BTreeMap<String, Answer>) -> Told {
    let findings = answers.iter().flat_map(|(file, answer)| {
        answer.found.iter().map(|(line, rule, said)| Location {
            file: file.clone(),
            line: Some(*line),
            rule: Some(rule.clone()),
            message: Some(said.clone()),
        })
    });
    let unread = answers.iter().flat_map(|(file, answer)| {
        answer
            .unread
            .iter()
            .map(move |line| format!("{file}:{line}"))
    });
    let unread: Vec<String> = unread.collect();
    let long = answers.iter().filter(|(_, answer)| answer.is_long);
    let long: Vec<String> = long.map(|(file, _)| file.clone()).collect();
    let named = |all: &[String]| {
        let named: Vec<&str> = all.iter().take(NAMED).map(String::as_str).collect();
        let more = match all.len().saturating_sub(NAMED) {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        format!("{}{more}", named.join(", "))
    };
    let mut notes = Vec::new();
    if !unread.is_empty() {
        notes.push(format!(
            "{SCANNER} could not read the code at {}",
            named(&unread)
        ));
    }
    if !long.is_empty() {
        notes.push(format!(
            "too long to follow a value from one function into another, so each function is judged alone: {}",
            named(&long)
        ));
    }
    let note = (!notes.is_empty()).then(|| notes.join("\n"));
    Told {
        findings: findings.collect(),
        reports: vec![json!({ "unread": unread })],
        note,
        ..Told::default()
    }
}

pub(super) fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let mut answers = BTreeMap::new();
    let mut left = Vec::new();
    for path in &files.judged {
        match stored(run, path) {
            Some(answer) => {
                answers.insert(path.clone(), answer);
            }
            None => left.push(path.clone()),
        }
    }
    let keys: Vec<Option<String>> = left.iter().map(|path| key(run.root, path)).collect();
    let mut new = BTreeMap::new();
    for group in &GROUPS {
        let own = left.iter().filter(|path| (group.has)(run.root, path));
        let is_long = |path: &&String| group.follows() && is_long(run.root, path);
        let (long, short): (Vec<&String>, Vec<&String>) = own.partition(is_long);
        for (own, is_long) in [(short, false), (long, true)] {
            if own.is_empty() {
                continue;
            }
            let own: Vec<String> = own.into_iter().cloned().collect();
            match scan(run, &own, group, is_long, tools)? {
                Ok(found) => new.extend(found),
                Err(why) => return Ok(Told::fault(why)),
            }
        }
    }
    let mut kept = Vec::new();
    for (path, key) in left.iter().zip(keys) {
        let Some(answer) = new.remove(path) else {
            return Ok(Told::fault(format!("{path} changed during the run")));
        };
        if let (Some(key), Ok(report)) = (key, serde_json::to_vec(&answer)) {
            kept.push((key, report));
        }
        answers.insert(path.clone(), answer);
    }
    Ok(Told {
        kept,
        ..told(&answers)
    })
}

/// The name of a rule with its folder. In front of it stands the place of the installed rules.
fn rule_name(told: &str, version: &str) -> String {
    let installed = told.rsplit_once(&format!("{version}."));
    let own = || told.rsplit_once('.');
    installed
        .or_else(own)
        .map_or(told, |(_, name)| name)
        .to_owned()
}

/// `JSON.stringify(...)` with each `<` written as `\u003c` holds no tag, as the documents of Next.js show it.
fn is_escaped_json(code: &str) -> bool {
    const START: &str = "__html:JSON.stringify(";
    let Some((_, rest)) = code.split_once(START) else {
        return false;
    };
    let mut open = 1_usize;
    let end = rest.char_indices().find(|(_, one)| {
        match one {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        open == 0
    });
    let after = end.and_then(|(at, _)| rest.get(at + 1..));
    after.is_some_and(|after| {
        ["\"", "'"].iter().any(|quote| {
            let wanted = format!(".replace(/</g,{quote}\\\\u003c{quote})");
            let left = after.strip_prefix(&wanted);
            left.is_some_and(|left| left.trim_start_matches(',').starts_with('}'))
        })
    })
}

/// The log line names a secret in its text only, such as "password reset asked for %s", and gives no value of that name.
fn names_no_secret(code: &str) -> bool {
    let is_secret = |text: &str| {
        let text = text.to_ascii_lowercase();
        SECRETS.iter().any(|word| text.contains(word))
    };
    let shows = |text: &str| {
        let text = text.to_ascii_lowercase();
        SECRETS.iter().any(|word| {
            text.match_indices(word).any(|(at, _)| {
                let after = text.get(at + word.len()..).unwrap_or_default();
                // Whose it is: "password for user %s is %s".
                let is_owner = |words: &str| {
                    [" for ", " of "].iter().any(|one| words.starts_with(one))
                        && words.split_whitespace().count() < 4
                };
                let owner = after.split_once("%s");
                let owner = owner.filter(|(words, _)| is_owner(words));
                let owner = owner.map(|(_, rest)| rest);
                let value = owner.unwrap_or(after);
                let value = value.strip_prefix(" is ").unwrap_or(value);
                let next = value.trim_start_matches([' ', ':', '=', '\'', '"', '(', '[']);
                next.starts_with("%s")
            })
        })
    };
    let is_inside = |one: &Node<'_, _>| {
        let calls = one.ancestors().filter(|one| one.kind() == "call");
        one.ancestors().any(|one| one.kind() == "subscript") || calls.count() > 1
    };
    let tree = AstGrep::new(code.trim(), SupportLang::Python);
    let has_value = tree.root().dfs().any(|one| {
        let text = one.text();
        let names = match one.kind().as_ref() {
            "identifier" => true,
            "string" => !text.contains(' ') && is_inside(&one),
            _ => false,
        };
        names && is_secret(&text)
    });
    !has_value && !shows(code)
}

/// These write a text so that HTML shows its signs.
const ESCAPES: [&str; 6] = [
    "encode",
    "encodeURIComponent",
    "escape",
    "escapeHTML",
    "escapeHtml",
    "sanitize",
];

/// The code is one text of HTML, and each value in it is escaped.
fn is_escaped_html(code: &str) -> bool {
    let tree = AstGrep::new(code.trim(), SupportLang::TypeScript);
    let root = tree.root();
    let is_escaped = |one: &Node<'_, _>| {
        let call = one.children().find(|part| part.is_named());
        call.and_then(|call| call.field("function"))
            .is_some_and(|name| {
                let name = name.text();
                ESCAPES.contains(&name.rsplit('.').next().unwrap_or_default())
            })
    };
    let mut values = root
        .dfs()
        .filter(|one| one.kind() == "template_substitution")
        .peekable();
    let is_joined = |one: Node<'_, _>| one.kind() == "binary_expression";
    values.peek().is_some() && values.all(|one| is_escaped(&one)) && !root.dfs().any(is_joined)
}

/// The code shows by itself that it does no harm, in a way that the packs do not know.
fn is_right(rule: &str, one: &Extra) -> bool {
    let is_owner_only = || {
        let mode = one.message.split("`0o").nth(1)?.split('`').next()?;
        let mode = u32::from_str_radix(&mode.replace('_', ""), 8).ok()?;
        Some(mode & 0o077 == 0)
    };
    let code: String = one.lines.split_whitespace().collect();
    rule.contains(".insecure-hash-") && code.contains("usedforsecurity=False")
        || rule.ends_with(".insecure-file-permissions") && is_owner_only() == Some(true)
        || rule.ends_with(".react-dangerouslysetinnerhtml") && is_escaped_json(&code)
        || rule.ends_with(".raw-html-format") && is_escaped_html(&one.lines)
        || rule.ends_with(".python-logger-credential-disclosure") && names_no_secret(&one.lines)
}

fn left_a_rule_out(said: &str) -> Option<String> {
    let line = said.lines().find(|line| line.contains(DROPPED))?;
    Some(format!("{SCANNER} said: {}", line.trim()))
}

/// One answer for each file.
fn scan(
    run: &Run<'_>,
    files: &[String],
    group: &Group,
    is_long: bool,
    tools: &Tools<'_, '_>,
) -> Result<Result<BTreeMap<String, Answer>, String>, CheckError> {
    let rules = tools.program(RULES)?.with_file_name("");
    let version = rules.file_name().and_then(|name| name.to_str());
    let version = version.unwrap_or_default();
    let mut command = tools.command(SCANNER, run.root)?;
    command
        .args(["scan", "--json", "--error", "--strict"])
        .args([
            "--disable-nosem",
            "--no-git-ignore",
            "--scan-unknown-extensions",
        ])
        .args(["--no-exclude-minified-files", "--max-target-bytes=0"])
        .arg(format!("--timeout={TIME_LIMIT}"))
        .arg("--timeout-threshold=1")
        .arg(format!("--jobs={}", tools.lease.workers));
    for name in group.rules {
        command.arg("--config").arg(rules.join(name));
    }
    if let Some((name, text)) = group.own {
        let own = run.dir.join(name);
        let text = if is_long {
            text.replace(FOLLOWS, STAYS)
        } else {
            text.to_owned()
        };
        fs::write(&own, text).map_err(io)?;
        command.arg("--config").arg(own);
    }
    let copies = copies(run, files)?;
    let given: Vec<String> = files
        .iter()
        .map(|path| copies.get(path).unwrap_or(path).clone())
        .collect();
    let real: BTreeMap<&str, &String> = copies
        .iter()
        .map(|(path, copy)| (copy.as_str(), path))
        .collect();
    let real = |told: &str| real.get(told).map_or(told, |path| path.as_str()).to_owned();
    command.args(path_args(&given));
    let output = tools.output(SCANNER, command)?;
    if let Some(why) = left_a_rule_out(&crate::check::escaped_output(&output.stderr)) {
        return Ok(Err(why));
    }
    let (found, _) = match report::<Report>(SCANNER, &output, &[0, 1, 2, 3]) {
        Ok(read) => read,
        Err(why) => return Ok(Err(why)),
    };
    let mut answers: BTreeMap<String, Answer> = files
        .iter()
        .map(|path| {
            let answer = Answer {
                is_long,
                ..Answer::default()
            };
            (path.clone(), answer)
        })
        .collect();
    let unknown = |path: &str| format!("{SCANNER} named {path}, which it was not given");
    for fault in &found.errors {
        let Some(places) = fault.unread() else {
            return Ok(Err(fault.said()));
        };
        for (path, line) in places {
            match answers.get_mut(&real(&path)) {
                Some(answer) => answer.unread.insert(line),
                None => return Ok(Err(unknown(&path))),
            };
        }
    }
    let is_missing = |path: &&String| !found.paths.scanned.contains(*path);
    if let Some(path) = given.iter().find(is_missing) {
        return Ok(Err(format!("{SCANNER} did not read {path}")));
    }
    let counted = found.results.iter().filter(|one| !one.extra.is_ignored);
    if found.errors.is_empty()
        && let Err(why) = agrees(SCANNER, &output, counted.count())
    {
        return Ok(Err(why));
    }
    for one in found.results {
        let rule = rule_name(&one.check_id, version);
        if LEFT_OUT.iter().any(|name| rule.ends_with(name)) || is_right(&rule, &one.extra) {
            continue;
        }
        let place = (one.start.line, rule, short(&one.extra.message));
        match answers.get_mut(&real(&one.path)) {
            Some(answer) => answer.found.insert(place),
            None => return Ok(Err(unknown(&one.path))),
        };
    }
    for answer in answers.values_mut() {
        answer.keep_one_of_two();
    }
    Ok(Ok(answers))
}

/// The scanner loses the value of `const { id } = body as { id: string }`, and follows it through `as any`.
fn plain_casts(path: &str, text: &str) -> Option<String> {
    let language = match ending(path) {
        "ts" | "mts" | "cts" => SupportLang::TypeScript,
        "tsx" => SupportLang::Tsx,
        _ => return None,
    };
    let is_cast = |kind: &str| ["as_expression", "satisfies_expression"].contains(&kind);
    let tree = AstGrep::new(text, language);
    let root = tree.root();
    let casts = root.dfs().filter(|one| is_cast(&one.kind()));
    let types = casts.filter_map(|cast| cast.children().last());
    let mut types: Vec<_> = types
        .filter(|one| one.kind() == "object_type")
        .map(|one| one.range())
        .collect();
    types.sort_by_key(|range| range.start);
    let mut plain = String::new();
    let mut at = 0;
    for range in &types {
        let Some(kept) = text.get(at..range.start) else {
            continue;
        };
        plain.push_str(kept);
        plain.push_str("any");
        let lines = text.get(range.clone())?.matches('\n').count();
        plain.push_str(&"\n".repeat(lines));
        at = range.end;
    }
    plain.push_str(text.get(at..)?);
    (at > 0).then_some(plain)
}

/// The files that the scanner reads wrongly, each beside a copy with the same lines.
fn copies(run: &Run<'_>, files: &[String]) -> Result<BTreeMap<String, String>, CheckError> {
    let mut made = BTreeMap::new();
    for path in files.iter().filter(|path| SCRIPTS.contains(&ending(path))) {
        let Some(text) = text_of(run.root, path) else {
            continue;
        };
        let mut plain = plain_casts(path, &text).unwrap_or_else(|| text.clone());
        for (name, short) in NODE {
            plain = plain.replace(name, short);
        }
        if plain == text {
            continue;
        }
        let copy = run.dir.join(COPIES).join(path);
        if let Some(folder) = copy.parent() {
            fs::create_dir_all(folder).map_err(io)?;
        }
        fs::write(&copy, plain).map_err(io)?;
        made.insert(path.clone(), git::path_text(&copy)?.to_owned());
    }
    Ok(made)
}

#[test]
fn a_rule_that_the_scanner_drops_is_a_fault_and_its_other_words_are_none() {
    let line = "warning  Duplicated rule id. Rule 'rules.python.md5' (/rules/md5.yaml:2:6) will be ignored.";
    let quiet = "warning  interfile mode not enabled: 10 interfile rules run per file only:\n";
    assert_eq!(left_a_rule_out(quiet), None);
    let told = left_a_rule_out(&format!("{quiet}{line}\n"));
    assert_eq!(told, Some(format!("opengrep said: {line}")));
}
