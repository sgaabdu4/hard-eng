use crate::git::{self, Change};
use crate::report::{Location, Outcome};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) const JOB: &str = "missing";
const README: &str = "starter-readme";
const TEST: &str = "test-not-run";

/// The start of the line in which a starter describes itself. A whole line ends with a line end here.
const STARTERS: [&str; 9] = [
    "A new Flutter project.\n",
    "A new Flutter plugin project.\n",
    "This is a [Next.js](https://nextjs.org) project bootstrapped with [`create-next-app`]",
    "This is a [Next.js](https://nextjs.org/) project bootstrapped with [`create-next-app`]",
    "This project was bootstrapped with [Create React App]",
    "This project was generated using [Angular CLI]",
    "This project was generated with [Angular CLI]",
    "This template provides a minimal setup to get React working in Vite",
    "This template should help get you started developing with",
];
/// Only the first lines describe the project. Further down, such a line can be a word of thanks.
const FIRST_LINES: usize = 5;
const MANIFESTS: [&str; 5] = [
    "Cargo.toml",
    "deno.json",
    "package.json",
    "pubspec.yaml",
    "pyproject.toml",
];

pub(crate) const OTHERS: [&str; 6] = [
    "__fixtures__",
    "fixtures",
    "node_modules",
    "testdata",
    "third_party",
    "vendor",
];
const AGENTS: [&str; 4] = [".agents/", ".claude/", ".codex/", ".hooks/"];
/// Words that show a program which finds the test files itself, or a pattern of their names.
const FINDERS: [&str; 10] = [
    "hatch test",
    "manage.py test",
    "nox",
    "pytest",
    "tox",
    "unittest",
    "test_*",
    "test*",
    "*_test",
    "*test",
];
/// What stands behind the program in the workflow that `install` writes.
const VARIABLE: &str = "$COMMAND";
const SHELL_FINDERS: [&str; 7] = [
    "bats", "*.bats", "*.sh", "test_*", "test*", "*_test", "*test",
];
const COMMANDS: [&str; 16] = [
    ".justfile",
    ".gitlab-ci.yml",
    ".mise.toml",
    "BUILD.bazel",
    "composer.json",
    "deno.json",
    "deno.jsonc",
    "hard-eng.gates.json",
    "noxfile.py",
    "package.json",
    "pixi.toml",
    "project.json",
    "tasks.json",
    "tox.ini",
    "turbo.json",
    "mise.toml",
];
/// In these parts of a `pyproject.toml` stand commands. Elsewhere `pytest` is a setting or a package.
const TASKS: [&str; 5] = [
    "[tool.hatch.env",
    "[tool.pdm.scripts",
    "[tool.poe.",
    "[tool.taskipy.",
    "[tool.tox",
];

/// Names what a project lacks: a readme of its own, and a command for a test.
pub(crate) fn job(root: &Path, changes: &[Change]) -> Outcome {
    let files: Vec<&str> = changes
        .iter()
        .filter(|change| !change.deleted && is_own(&change.path))
        .filter(|change| !crate::foreign::is_foreign(root, &change.path))
        .map(|change| change.path.as_str())
        .collect();
    let read = |path: &str| {
        let bytes = git::read_project_file(root, path)?;
        String::from_utf8(bytes).ok()
    };
    let mut locations: Vec<Location> = files
        .iter()
        .filter(|path| is_main_readme(path, &files))
        .filter_map(|path| Some(place(path, Some(starter_line(&read(path)?)?), README)))
        .collect();
    let tests: Vec<&str> = files
        .iter()
        .copied()
        .filter(|path| is_test_name(path))
        .filter(|path| !path.ends_with(".py") || read(path).is_some_and(|text| holds_test(&text)))
        .collect();
    let commands: Vec<(&str, String)> = files
        .iter()
        .filter(|path| !tests.is_empty() && can_name_a_test(path))
        .filter(|path| !path.ends_with(".py") || !tests.contains(path))
        .filter_map(|path| Some((*path, read(path)?)))
        .collect();
    let mut words: BTreeSet<&str> = BTreeSet::new();
    for (path, text) in &commands {
        let found = text.split(|one: char| !in_word(one));
        words.extend(found.filter(|word| !tests.contains(path) || *word != stem(path)));
    }
    let python_tests: Vec<String> = tests
        .iter()
        .filter(|path| path.ends_with(".py") && tests.iter().any(|test| !test.ends_with(".py")))
        .filter_map(|path| read(path))
        .collect();
    let is_named = |test: &str| {
        let stem = stem(test);
        let (_, name) = split(test);
        let others = tests.iter().filter(|other| self::stem(other) == stem);
        let is_shell = !test.ends_with(".py");
        if is_shell && python_tests.iter().any(|text| has_word(text, name)) {
            return true;
        }
        if test.ends_with(".bats") || others.count() > 1 {
            let files = commands.iter().filter(|(path, _)| *path != test);
            let (folder, _) = split(test);
            let mut forms = vec![name.to_owned()];
            if !is_shell {
                forms.push(format!("{}.{stem}", split(folder).1));
                forms.push(format!("import {stem}"));
            }
            return files
                .into_iter()
                .any(|(_, text)| forms.iter().any(|form| has_word(text, form)));
        }
        words.contains(stem)
            || (!stem.chars().all(in_word)
                && commands
                    .iter()
                    .any(|(path, text)| *path != test && has_word(text, stem)))
    };
    let is_found = |finders: &[&str]| {
        commands
            .iter()
            .any(|(path, text)| finds_tests(path, text, finders))
    };
    let is_verified = commands
        .iter()
        .any(|(path, text)| starts_verify(path, text));
    let python = is_verified || is_found(&FINDERS);
    let shell = is_found(&SHELL_FINDERS);
    let unrun = tests.iter().copied().filter(|test| {
        let has_finder = if test.ends_with(".py") { python } else { shell };
        !has_finder && !is_named(test)
    });
    locations.extend(unrun.map(|test| place(test, None, TEST)));
    if locations.is_empty() {
        return Outcome::Pass;
    }
    Outcome::Findings {
        count: locations.len(),
        locations,
    }
}

fn place(file: &str, line: Option<u32>, rule: &str) -> Location {
    Location {
        file: file.to_owned(),
        line,
        rule: Some(rule.to_owned()),
        message: None,
    }
}

fn is_own(path: &str) -> bool {
    !AGENTS.iter().any(|folder| path.starts_with(folder))
        && !path.split('/').any(|part| OTHERS.contains(&part))
}

fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

fn stem(path: &str) -> &str {
    let (_, name) = split(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// The readme of the project or of one package of it.
fn is_main_readme(path: &str, files: &[&str]) -> bool {
    let (folder, name) = split(path);
    name.eq_ignore_ascii_case("readme.md")
        && (folder.is_empty()
            || files.iter().any(|file| {
                let (beside, name) = split(file);
                beside == folder && MANIFESTS.contains(&name)
            }))
}

fn starter_line(text: &str) -> Option<u32> {
    let lines = (1..).zip(text.lines());
    lines
        .filter(|(_, line)| !line.trim().is_empty())
        .take(FIRST_LINES)
        .find(|(_, line)| {
            let line = format!("{}\n", line.trim());
            STARTERS.iter().any(|starter| line.starts_with(starter))
        })
        .map(|(number, _)| number)
}

fn is_test_name(path: &str) -> bool {
    let (_, name) = split(path);
    name.ends_with(".bats")
        || [".py", ".sh"].iter().any(|ending| {
            name.strip_suffix(ending)
                .is_some_and(|stem| stem.starts_with("test_") || stem.ends_with("_test"))
        })
}

fn holds_test(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim_start();
        let line = line.strip_prefix("async ").unwrap_or(line);
        line.starts_with("def test") || line.starts_with("class Test")
    })
}

fn can_name_a_test(path: &str) -> bool {
    let (_, name) = split(path);
    let endings = [
        ".cfg", ".js", ".mjs", ".mk", ".py", ".rb", ".sh", ".toml", ".ts", ".yaml", ".yml",
    ];
    COMMANDS.contains(&name) || !name.contains('.') || endings.iter().any(|one| name.ends_with(one))
}

/// Whether each line of the file can be a command.
fn holds_commands(path: &str, text: &str) -> bool {
    let (_, name) = split(path);
    COMMANDS.contains(&name)
        || !name.contains('.')
        || [".mk", ".sh", ".yaml", ".yml"]
            .iter()
            .any(|one| name.ends_with(one))
        || (name == "pyproject.toml" && TASKS.iter().any(|task| text.contains(task)))
}

/// Whether the file starts `hard-eng verify`, whose job `py-test` finds the Python tests itself.
/// The workflow that `install` writes has the name of the command in a variable.
fn starts_verify(path: &str, text: &str) -> bool {
    let names_it = |line: &str| {
        let words: Vec<&str> = line
            .split_whitespace()
            .map(|word| word.trim_matches(['"', '\'', '`', ',']))
            .collect();
        words.windows(2).any(|pair| {
            matches!(pair, [program, command] if split(program).1 == "hard-eng"
                && (*command == "verify" || *command == VARIABLE && has_word(text, "verify")))
        })
    };
    holds_commands(path, text)
        && text
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .any(names_it)
}

/// Whether the file holds a command that finds test files with no name of one.
fn finds_tests(path: &str, text: &str, finders: &[&str]) -> bool {
    let (_, name) = split(path);
    let ends = |endings: &[&str]| endings.iter().any(|one| name.ends_with(one));
    if holds_commands(path, text) {
        return finders.iter().any(|finder| has_word(text, finder));
    }
    name != "setup.py" && ends(&[".js", ".mjs", ".py", ".rb", ".ts"]) && starts_one(text, finders)
}

/// Whether a script starts such a program. A name in quotes counts, but not an import or a comment.
fn starts_one(text: &str, finders: &[&str]) -> bool {
    let is_in_quotes = |line: &str, finder: &str| {
        word_places(line, finder).any(|at| {
            let front = line.get(..at).unwrap_or_default();
            front.matches(['"', '\'', '`']).count() % 2 == 1
        })
    };
    let has_name = text
        .lines()
        .filter(|line| {
            !["#", "//", "*"]
                .iter()
                .any(|one| line.trim_start().starts_with(one))
        })
        .filter(|line| !line.contains("\"\"\""))
        .any(|line| finders.iter().any(|finder| is_in_quotes(line, finder)));
    let is_python = finders.contains(&"pytest");
    has_name
        || (is_python
            && ["pytest.main(", "TestLoader"]
                .iter()
                .any(|one| text.contains(one)))
}

fn in_word(one: char) -> bool {
    one.is_ascii_alphanumeric() || one == '_'
}

/// Whether the text holds the word, and not only as a part of a longer one.
fn has_word(text: &str, word: &str) -> bool {
    word_places(text, word).next().is_some()
}

fn word_places<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    let starts_in_word = word.starts_with(in_word);
    text.match_indices(word)
        .map(|(at, _)| at)
        .filter(move |at| {
            let before = text.get(..*at).and_then(|front| front.chars().next_back());
            let after = text
                .get(*at + word.len()..)
                .and_then(|rest| rest.chars().next());
            let is_ending = word == "bats" && before == Some('.');
            !(starts_in_word && before.is_some_and(in_word))
                && !after.is_some_and(in_word)
                && !is_ending
        })
}
