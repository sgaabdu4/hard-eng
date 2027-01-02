mod command;

use hard_eng::guides::PAGES;
use hard_eng::jobs;
use hard_eng::project::Project;
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use serde_json::{Map, Value};
use std::error::Error;

type Tested = Result<(), Box<dyn Error>>;

const README: &str = include_str!("../README.md");
const SETTINGS: &str = include_str!("../text/pages/settings.md");

fn example() -> Result<&'static str, Box<dyn Error>> {
    let (_, after) = SETTINGS.split_once("```json\n").ok_or("no example")?;
    Ok(after.split_once("```").ok_or("no end of the example")?.0)
}

/// The program names all its settings when it meets one that it does not know.
fn settings() -> Vec<String> {
    let said = Project::from_json(r#"{"no_such_setting":1}"#)
        .map_or_else(|why| why.to_string(), |_| String::new());
    let listed = said
        .split_once("expected one of")
        .map_or("", |(_, listed)| listed);
    listed
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_example_of_the_settings_is_valid_and_holds_each_setting() -> Tested {
    Project::from_json(example()?)?;
    let settings = settings();
    assert!(settings.len() > 9, "{settings:?}");
    let shown: Map<String, Value> = serde_json::from_str(example()?)?;
    // A project names one SDK, so the text below the example holds the other one.
    let missing =
        |name: &&String| !shown.contains_key(*name) && !SETTINGS.contains(&format!("`{name}`"));
    let missing: Vec<&String> = settings.iter().filter(missing).collect();
    assert!(missing.is_empty(), "{missing:?}");
    Ok(())
}

#[test]
fn each_command_of_the_readme_and_of_the_pages_exists() -> Tested {
    let commands = commands()?;
    assert!(commands.iter().any(|name| name == "check"), "{commands:?}");
    let texts = PAGES.iter().map(|page| page.text).chain([README]);
    let starts = ["/hard-eng ", "`hard-eng ", " hard-eng "];
    for after in texts.flat_map(|text| starts.iter().flat_map(|start| text.split(start).skip(1))) {
        let word: String = after
            .chars()
            .take_while(|sign| sign.is_ascii_lowercase() || *sign == '-')
            .collect();
        assert!(
            ["", "help"].contains(&word.as_str()) || commands.contains(&word),
            "{word}"
        );
    }
    Ok(())
}

#[test]
fn each_page_that_the_readme_names_is_one_of_the_program() {
    let named: Vec<&str> = README
        .split("hard-eng read ")
        .skip(1)
        .filter_map(|after| after.split(|sign: char| !sign.is_ascii_lowercase()).next())
        .collect();
    assert!(named.contains(&"start"));
    let unknown = |name: &&&str| !PAGES.iter().any(|page| page.name == **name);
    assert_eq!(named.iter().find(unknown), None);
}

/// A table of the README, read by a Markdown reader: the part it stands in, its head and its rows, each cell as plain
/// text with code in back quotes.
struct Table {
    part: String,
    head: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn tables() -> Vec<Table> {
    tables_of(README)
}

fn tables_of(markdown: &str) -> Vec<Table> {
    let mut tables: Vec<Table> = Vec::new();
    let mut part = String::new();
    let mut heading: Option<String> = None;
    let mut row: Option<Vec<String>> = None;
    for event in Parser::new_ext(markdown, Options::ENABLE_TABLES) {
        match event {
            Event::Start(Tag::Heading {
                level: HeadingLevel::H2,
                ..
            }) => heading = Some(String::new()),
            Event::End(TagEnd::Heading(HeadingLevel::H2)) => {
                part = heading.take().unwrap_or_default();
            }
            Event::Start(Tag::Table(_)) => tables.push(Table {
                part: part.clone(),
                head: Vec::new(),
                rows: Vec::new(),
            }),
            Event::Start(Tag::TableHead | Tag::TableRow) => row = Some(Vec::new()),
            Event::End(TagEnd::TableHead) => {
                if let (Some(table), Some(cells)) = (tables.last_mut(), row.take()) {
                    table.head = cells;
                }
            }
            Event::End(TagEnd::TableRow) => {
                if let (Some(table), Some(cells)) = (tables.last_mut(), row.take()) {
                    table.rows.push(cells);
                }
            }
            Event::Start(Tag::TableCell) => {
                if let Some(cells) = row.as_mut() {
                    cells.push(String::new());
                }
            }
            Event::InlineHtml(_) | Event::SoftBreak | Event::HardBreak => {
                if let Some(cell) = row.as_mut().and_then(|cells| cells.last_mut()) {
                    cell.push_str(", ");
                }
            }
            Event::Text(_) | Event::Code(_) => {
                let words = match &event {
                    Event::Code(code) => format!("`{code}`"),
                    Event::Text(text) => text.to_string(),
                    _ => String::new(),
                };
                if let Some(cell) = row.as_mut().and_then(|cells| cells.last_mut()) {
                    cell.push_str(&words);
                } else if let Some(title) = heading.as_mut() {
                    title.push_str(&words);
                }
            }
            _ => {}
        }
    }
    tables
}

/// The rows of the tables of one part whose head starts with the word; a part with no such table is a fault, so that no
/// table is left unread.
fn rows_of(part: &str, first: &str, faults: &mut Vec<String>) -> Vec<Vec<String>> {
    let rows: Vec<Vec<String>> = tables()
        .into_iter()
        .filter(|table| table.part == part && table.head.first().is_some_and(|head| head == first))
        .flat_map(|table| table.rows)
        .collect();
    if rows.is_empty() {
        faults.push(format!(
            "## {part} has no table whose head starts with {first}"
        ));
    }
    rows
}

fn job_rows(faults: &mut Vec<String>) -> Vec<Vec<String>> {
    rows_of("Checks", "Job", faults)
}

#[test]
fn the_table_of_the_jobs_holds_each_job_where_it_runs() {
    let mut faults = Vec::new();
    let rows = job_rows(&mut faults);
    assert!(faults.is_empty(), "{faults:#?}");
    let mut shown: Vec<(&str, Option<&str>)> = rows
        .iter()
        .map(|cells| (cells[0].trim_matches('`'), cells.get(1).map(String::as_str)))
        .collect();
    let mut jobs = jobs::ALL.map(|job| (job, jobs::host_job(job))).to_vec();
    shown.sort_unstable();
    jobs.sort_unstable();
    assert_eq!(shown, jobs);
    assert!(README.contains(&format!("All {} jobs", jobs.len())));
}

#[test]
fn the_readme_names_each_tool_that_the_program_brings() -> Tested {
    /// They belong to pytest, to deptry or to a tool that starts them.
    const PARTS: [&str; 8] = [
        "click",
        "iniconfig",
        "packaging",
        "pluggy",
        "pygments",
        "requirements-parser",
        "semgrep-rules",
        "uv",
    ];
    let lock: Value = serde_json::from_str(include_str!("../tools.lock.json"))?;
    let tools = lock["tools"].as_object().ok_or("no tools")?;
    let plain = |text: &str| text.to_lowercase().replace([' ', '-'], "");
    let cells: Vec<String> = tables()
        .into_iter()
        .flat_map(|table| table.rows)
        .flatten()
        .collect();
    let readme = plain(&cells.join("\n"));
    let missing: Vec<&String> = tools
        .keys()
        .filter(|tool| !PARTS.contains(&tool.as_str()))
        .filter(|tool| !readme.contains(plain(tool).trim_end_matches("headlessshell")))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
    Ok(())
}

fn cargo() -> Result<toml::Table, Box<dyn Error>> {
    Ok(include_str!("../Cargo.toml").parse::<toml::Table>()?)
}

/// The names of the packages of every dependency table, also of a target.
fn crates() -> Result<Vec<String>, Box<dyn Error>> {
    let cargo = cargo()?;
    let targets = cargo.get("target").and_then(toml::Value::as_table);
    let tables = std::iter::once(&cargo).chain(
        targets
            .into_iter()
            .flat_map(|all| all.values().filter_map(toml::Value::as_table)),
    );
    let mut names = Vec::new();
    for table in tables {
        for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
            if let Some(found) = table.get(kind).and_then(toml::Value::as_table) {
                names.extend(found.keys().cloned());
            }
        }
    }
    Ok(names)
}

/// The grammars of the syntax tree: those that ast-grep is built with, and those that the program holds itself.
fn grammars() -> Result<usize, Box<dyn Error>> {
    let cargo = cargo()?;
    let features = cargo
        .get("dependencies")
        .and_then(|found| found.get("ast-grep-language"))
        .and_then(|found| found.get("features"))
        .and_then(toml::Value::as_array)
        .ok_or("Cargo.toml gives ast-grep-language no features")?;
    let mut names: Vec<String> = features
        .iter()
        .filter_map(toml::Value::as_str)
        .map(str::to_owned)
        .chain(crates()?)
        .filter(|name| name.starts_with("tree-sitter-"))
        .collect();
    names.sort_unstable();
    names.dedup();
    Ok(names.len())
}

/// Each addition pays for itself with a cut elsewhere.
#[test]
fn the_readme_stays_small() {
    assert!(
        README.len() <= 16384,
        "README.md has {} bytes, more than 16384: cut as much as it adds",
        README.len()
    );
}

/// The text of a part, from its heading of level two to the next, as a Markdown reader finds them.
fn part(heading: &str, faults: &mut Vec<String>) -> &'static str {
    // Each heading of level two: its words, where it starts and where it ends.
    let mut headings: Vec<(String, usize, usize)> = Vec::new();
    let mut inside = false;
    for (event, place) in Parser::new_ext(README, Options::ENABLE_TABLES).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading {
                level: HeadingLevel::H2,
                ..
            }) => {
                inside = true;
                headings.push((String::new(), place.start, place.end));
            }
            Event::Text(text) | Event::Code(text) if inside => {
                if let Some((words, _, _)) = headings.last_mut() {
                    words.push_str(&text);
                }
            }
            Event::End(TagEnd::Heading(HeadingLevel::H2)) => inside = false,
            _ => {}
        }
    }
    let Some(found) = headings.iter().position(|(words, _, _)| words == heading) else {
        faults.push(format!("no part ## {heading}"));
        return "";
    };
    let end = headings.get(found + 1).map_or(README.len(), |next| next.1);
    README.get(headings[found].2..end).unwrap_or_default()
}

/// The number that stands right before the words, as digits with commas or as a word.
fn number_before(words: &str) -> Result<usize, Box<dyn Error>> {
    const WORDS: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    let (before, _) = README
        .split_once(words)
        .ok_or_else(|| format!("the README does not say {words}"))?;
    let last = before
        .rsplit(|sign: char| sign.is_whitespace() || sign == '*')
        .find(|word| !word.is_empty())
        .ok_or("no number")?;
    let plain = last.replace(',', "").to_lowercase();
    match WORDS.iter().position(|word| *word == plain) {
        Some(number) => Ok(number),
        None => Ok(plain.parse()?),
    }
}

/// A figure of the README, or a fault that it cannot be read, so that the other figures are still judged.
fn told(words: &str, faults: &mut Vec<String>) -> Option<usize> {
    number_before(words)
        .map_err(|why| faults.push(format!("{words}: {why}")))
        .ok()
}

/// The figures at the top: the head of the first table.
fn top_figures() -> Vec<String> {
    tables()
        .into_iter()
        .next()
        .map(|table| table.head)
        .unwrap_or_default()
}

#[test]
fn the_numbers_of_the_readme_follow_the_code() -> Tested {
    let mut faults = Vec::new();
    let same = |what: &str, told: Option<usize>, count: usize, faults: &mut Vec<String>| {
        if told.is_some_and(|told| told != count) {
            faults.push(format!(
                "{what}: the README says {told:?}, the code has {count}"
            ));
        }
    };
    let top = top_figures();
    let first = top.first().and_then(|figure| figure.parse().ok());
    if first.is_none() {
        faults.push(format!(
            "the first figure of the top row is no number: {top:?}"
        ));
    }
    same("the first figure", first, jobs::ALL.len(), &mut faults);
    let parts = rows_of("Checks", "Part", &mut faults).len();
    let told_parts = told(" parts of the work", &mut faults);
    same("parts of the work", told_parts, parts, &mut faults);
    let languages = grammars()?;
    let told_languages = told(" languages, not on text", &mut faults);
    same("languages", told_languages, languages, &mut faults);
    // The rules that an agent reads at its start, told in the words of the page and in the last figure at the top.
    let words = include_str!("../text/block.md").split_whitespace().count();
    let last = top.last().and_then(|figure| figure.parse().ok());
    if last.is_none() {
        faults.push(format!(
            "the last figure of the top row is no number: {top:?}"
        ));
    }
    for about in [told(" words of rules", &mut faults), last]
        .into_iter()
        .flatten()
    {
        if words.abs_diff(about) * 10 > about {
            faults.push(format!(
                "about {about} words, but text/block.md has {words}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
    Ok(())
}

fn rust_files(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) -> Tested {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            rust_files(&path, found)?;
        } else if path.extension().is_some_and(|end| end == "rs") {
            found.push(path);
        }
    }
    Ok(())
}

/// A figure "more than N" may lag the count by a quarter, so it lasts as the code grows.
fn holds(told: usize, count: usize, what: &str, faults: &mut Vec<String>) {
    if told > count || count * 4 >= told * 5 {
        faults.push(format!(
            "the README says more than {told} {what}, and there are {count}: give the figure again"
        ));
    }
}

#[test]
fn the_size_told_is_that_of_the_code() -> Tested {
    // As the last column of the criteria table measured them.
    let column = include_str!("../release/column.txt");
    let lines: usize = tables_of(column)
        .into_iter()
        .flat_map(|table| table.rows)
        .find(|cells| cells.first().is_some_and(|first| first == "program_lines"))
        .and_then(|cells| cells.last().cloned())
        .ok_or("release/column.txt has no program_lines")?
        .trim()
        .parse()?;
    let mut faults = Vec::new();
    if let Some(told) = told(" lines of Rust in the program", &mut faults) {
        holds(told, lines, "lines", &mut faults);
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files)?;
    rust_files(&root.join("tests"), &mut files)?;
    let mut tests = 0;
    for file in files {
        let text = std::fs::read_to_string(file)?;
        tests += text.lines().filter(|line| line.trim() == "#[test]").count();
    }
    if let Some(told) = told(" tests that hold it", &mut faults) {
        holds(told, tests, "tests", &mut faults);
    }
    assert!(faults.is_empty(), "{faults:#?}");
    Ok(())
}

/// The names in a cell of a table: "Fallow and own code", "Dart or Flutter SDK", "Xcode, on a Mac at GitHub".
fn names(cell: &str) -> impl Iterator<Item = &str> {
    cell.split(", ")
        .flat_map(|piece| piece.split(" and "))
        .flat_map(|piece| piece.split(" or "))
        .map(|name| name.trim().trim_matches('`'))
        .filter(|name| !name.is_empty() && !name.starts_with("on "))
}

#[test]
fn each_tool_of_the_readme_is_pinned_or_the_persons_own() -> Tested {
    let lock: Value = serde_json::from_str(include_str!("../tools.lock.json"))?;
    let tools = lock["tools"].as_object().ok_or("no tools")?;
    let plain = |text: &str| text.to_lowercase().replace(' ', "-");
    // The packages that the program holds, as ast-grep.
    let crates = crates()?;
    let mut faults = Vec::new();
    let stacks = part("Stacks and tools", &mut faults);
    let own = stacks
        .lines()
        .find_map(|line| line.split_once(" are your own."))
        .and_then(|(before, _)| before.rsplit_once("Only "))
        .map_or("", |(_, own)| own);
    if own.is_empty() {
        faults.push("## Stacks and tools does not say: Only <tools> are your own.".to_owned());
    }
    let is_own = |name: &str| {
        name == "own code"
            || name
                .split(' ')
                .filter(|word| !["SDK", "the"].contains(word))
                .all(|word| own.split([' ', ',']).any(|one| one == word))
    };
    let pinned = |name: &str| {
        let name = plain(name).replace("chrome", "chrome-headless-shell");
        tools.contains_key(&name)
            || crates.iter().any(|one| {
                one.strip_prefix(&name).is_some_and(|rest| {
                    rest.is_empty() || (name.contains('-') && rest.starts_with('-'))
                })
            })
    };
    let mut cells: Vec<String> = job_rows(&mut faults)
        .into_iter()
        .filter_map(|cells| cells.into_iter().nth(2))
        .collect();
    cells.extend(
        rows_of("Stacks and tools", "Stack", &mut faults)
            .into_iter()
            .flat_map(|cells| cells.into_iter().skip(1)),
    );
    let unknown: Vec<&str> = cells
        .iter()
        .flat_map(|cell| names(cell))
        .filter(|name| !is_own(name) && !pinned(name))
        .collect();
    faults.extend(
        unknown
            .iter()
            .map(|name| format!("{name}: not in tools.lock.json and not your own")),
    );
    assert!(faults.is_empty(), "{faults:#?}");
    Ok(())
}

/// How the README tells the builds that there are not, in its sentence "There is no build for".
const MISSING: [(&str, &str); 3] = [
    ("windows-x64", "Windows"),
    ("darwin-x64", "an Intel Mac"),
    ("linux-arm64", "Linux on ARM"),
];

/// How the README tells each build of the program.
const PLATFORMS: [(&str, &str); 2] = [
    ("darwin-arm64", "Macs with Apple silicon"),
    ("linux-x64", "Linux with an Intel or AMD processor"),
];

#[test]
fn the_limits_name_each_build_and_each_tool_that_misses_one() -> Tested {
    let mut faults = Vec::new();
    let limits = part("Limits", &mut faults);
    let told: Vec<&str> = PLATFORMS.iter().map(|(name, _)| *name).collect();
    for (file, script) in [
        ("fetch.sh", include_str!("../release/fetch.sh")),
        ("launch.sh", include_str!("../release/launch.sh")),
        ("pack.sh", include_str!("../release/pack.sh")),
    ] {
        let mut names: Vec<&str> = script
            .split(|sign: char| !sign.is_ascii_alphanumeric() && sign != '-')
            .filter(|word| {
                ["linux-", "darwin-", "windows-"]
                    .iter()
                    .any(|os| word.starts_with(os))
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        if names != told {
            faults.push(format!(
                "release/{file} builds {names:?}: tell each in ## Limits"
            ));
        }
    }
    for (_, words) in PLATFORMS
        .iter()
        .filter(|(_, words)| !limits.contains(words))
    {
        faults.push(format!("## Limits does not say {words}"));
    }
    let lacking = limits
        .split_once("no build for")
        .map_or("", |(_, after)| after.lines().next().unwrap_or_default());
    for (name, words) in PLATFORMS.iter().chain(&MISSING) {
        if told.contains(name) == lacking.contains(words) {
            faults.push(format!(
                "{name} is built: {}, and ## Limits says there is no build for {words}: {}",
                told.contains(name),
                lacking.contains(words)
            ));
        }
    }
    let lock: Value = serde_json::from_str(include_str!("../tools.lock.json"))?;
    let tools = lock["tools"].as_object().ok_or("no tools")?;
    let limits = limits.to_lowercase();
    let said: Vec<&str> = limits
        .split(|sign: char| !sign.is_ascii_alphanumeric() && sign != '-' && sign != '_')
        .collect();
    for (name, tool) in tools {
        let Some(has) = tool["platforms"].as_object() else {
            continue;
        };
        if !told.iter().any(|build| has.contains_key(*build)) {
            continue;
        }
        let misses = told.iter().any(|build| !has.contains_key(*build));
        if misses != said.contains(&name.as_str()) {
            faults.push(format!(
                "{name} misses a build: {misses}, and ## Limits names it: {}",
                !misses
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
    Ok(())
}

fn commands() -> Result<Vec<String>, Box<dyn Error>> {
    let help = command::program()?.arg("help").output()?;
    let help = String::from_utf8(help.stdout)?;
    assert!(help.contains("hard-eng read settings"), "{help}");
    Ok(help
        .lines()
        .filter_map(|line| line.strip_prefix("  "))
        .filter_map(|line| line.split(' ').next())
        .map(str::to_owned)
        .collect())
}

/// The text of each Mermaid block.
fn drawings() -> Vec<String> {
    let mut drawings = Vec::new();
    let mut inside = false;
    for event in Parser::new(README) {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(kind))) => {
                inside = kind.split_whitespace().next() == Some("mermaid");
                if inside {
                    drawings.push(String::new());
                }
            }
            Event::Text(text) if inside => {
                if let Some(last) = drawings.last_mut() {
                    last.push_str(&text);
                }
            }
            Event::End(TagEnd::CodeBlock) => inside = false,
            _ => {}
        }
    }
    drawings
}

/// A drawing whose first line runs it left to right or right to left.
fn is_wide(drawing: &str) -> bool {
    let mut lines = drawing
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"))
        .peekable();
    // Front matter, from --- to ---, stands before the head.
    if lines.next_if_eq(&"---").is_some() {
        lines.by_ref().find(|line| *line == "---");
    }
    let mut words = lines.next().unwrap_or_default().split_whitespace();
    ["flowchart", "graph"].contains(&words.next().unwrap_or_default())
        && ["LR", "RL", ">", "<"].contains(&words.next().unwrap_or_default().trim_end_matches(';'))
}

/// Bold words of a drawing that name no command.
const NOT_COMMANDS: [&str; 4] = ["build", "github", "hard eng", "hard-eng"];

/// The lines of a drawing that are no comment, with no `;` at their end.
fn lines_of(drawing: &str) -> impl Iterator<Item = &str> {
    drawing
        .lines()
        .map(|line| line.trim().trim_end_matches(';'))
        .filter(|line| !line.starts_with("%%"))
}

/// The ids that a drawing draws: a whole word right before `[`, `(` or `{`, or after `subgraph`, outside labels and
/// comments. A node that stands only in an edge is not counted: give each node that a class line names its shape.
fn drawn(drawing: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let text: Vec<&str> = lines_of(drawing).collect();
    let mut word = String::new();
    let mut last = String::new();
    // How deep in a shape, and whether in quotes or in the text of an edge, where words are labels.
    let mut depth = 0_usize;
    let mut quoted = false;
    let mut edge = false;
    for sign in text.join("\n").chars().chain([' ']) {
        if quoted {
            quoted = sign != '"';
            continue;
        }
        if (sign.is_ascii_alphanumeric() || sign == '_') && depth == 0 && !edge {
            word.push(sign);
            continue;
        }
        if !word.is_empty() {
            if ['[', '(', '{'].contains(&sign) || last == "subgraph" {
                ids.push(word.clone());
            }
            last = std::mem::take(&mut word);
        }
        match sign {
            '"' => quoted = true,
            '|' if depth == 0 => edge = !edge,
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    ids
}

/// What is wrong in one drawing: a bold word that is no command, a class that is not defined, a class line that names an
/// id that is drawn nowhere, or a wide drawing with no room for GitHub's zoom buttons.
fn drawing_faults(drawing: &str, commands: &[String]) -> Vec<String> {
    let mut faults = Vec::new();
    if drawing.contains("\"`") {
        faults.push(
            "a drawing has a Markdown label, which this test does not read: write bold as <b>"
                .to_owned(),
        );
    }
    let lower = drawing.to_lowercase();
    let mut bolds: Vec<String> = Vec::new();
    for tag in ["b", "strong"] {
        let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
        bolds.extend(
            lower
                .split(open.as_str())
                .skip(1)
                .filter_map(|after| after.split_once(close.as_str()))
                .map(|(bold, _)| bold.to_owned()),
        );
    }
    for bold in bolds {
        for word in bold.split(", ").map(str::to_owned) {
            if !NOT_COMMANDS.contains(&word.as_str()) && !commands.contains(&word) {
                faults.push(format!("a drawing names {word}, which is no command"));
            }
        }
    }
    let defined: Vec<&str> = lines_of(drawing)
        .filter_map(|line| line.strip_prefix("classDef "))
        .filter_map(|rest| rest.split(' ').next())
        .flat_map(|names| names.split(','))
        .collect();
    // Each class given with the short form `A[a]:::name`, outside quoted labels.
    let text: Vec<&str> = lines_of(drawing).collect();
    let text = text.join("\n");
    let short = text
        .split('"')
        .step_by(2)
        .flat_map(|piece| piece.split(":::").skip(1))
        .map(|after| {
            let end = after
                .find(|sign: char| !sign.is_ascii_alphanumeric() && sign != '_' && sign != '-')
                .unwrap_or(after.len());
            after.get(..end).unwrap_or_default()
        });
    for class in short.filter(|class| !defined.contains(class)) {
        faults.push(format!("the class {class} is not defined"));
    }
    let shown = drawn(drawing);
    for line in lines_of(drawing).filter_map(|line| line.strip_prefix("class ")) {
        let Some((ids, class)) = line.split_once(' ') else {
            faults.push(format!("the class line {line} names no class"));
            continue;
        };
        if !defined.contains(&class) {
            faults.push(format!("the class {class} is not defined"));
        }
        for id in ids
            .split(',')
            .filter(|id| !shown.iter().any(|one| one == id))
        {
            faults.push(format!("the class line names {id}, which is drawn nowhere"));
        }
    }
    let room = lines_of(drawing).any(|line| {
        let by_line = line
            .strip_prefix("class ")
            .and_then(|rest| rest.split_once(' '))
            .is_some_and(|(ids, class)| class == "room" && ids.split(',').any(|id| id == "room"));
        by_line || (line.ends_with(":::room") && drawn(line).last().is_some_and(|id| id == "room"))
    });
    if is_wide(drawing) && !(shown.iter().any(|one| one == "room") && room) {
        faults.push(format!(
            "a wide drawing keeps no room for the buttons: {drawing}"
        ));
    }
    faults
}

#[test]
fn each_drawing_names_real_commands_and_keeps_room_for_the_buttons() -> Tested {
    let commands = commands()?;
    let drawings = drawings();
    assert!(!drawings.is_empty());
    let faults: Vec<String> = drawings
        .iter()
        .flat_map(|drawing| drawing_faults(drawing, &commands))
        .collect();
    assert!(faults.is_empty(), "{faults:#?}");
    Ok(())
}

#[test]
fn a_class_line_of_an_id_that_only_ends_another_id_is_a_fault() {
    let commands = vec!["check".to_owned()];
    let drawing = "flowchart LR\n  A[\"<b>check</b>\"] ~~~ room[\"buttons\"]\n  classDef m fill:none\n  classDef room fill:none\n  class room room\n  class A m\n";
    assert_eq!(drawing_faults(drawing, &commands), Vec::<String>::new());
    for planted in ["  class om m\n", "  class A,m m\n"] {
        let faults = drawing_faults(&format!("{drawing}{planted}"), &commands);
        let last = planted
            .trim()
            .trim_start_matches("class ")
            .split([',', ' '])
            .nth_back(1)
            .unwrap_or_default();
        assert!(
            faults
                .iter()
                .any(|fault| fault.contains(&format!("names {last},"))),
            "{planted}: {faults:?}"
        );
    }
    assert!(
        drawing_faults(
            &format!("{drawing}  B[\"b\"]:::m\n  N[n]:::nope\n"),
            &commands
        )
        .iter()
        .any(|fault| fault.contains("the class nope is not defined"))
    );
    let two = drawing.replace("classDef m fill:none", "classDef m,k fill:none");
    assert_eq!(drawing_faults(&two, &commands), Vec::<String>::new());
    let semi = drawing.replace("flowchart LR", "graph LR;");
    assert_eq!(drawing_faults(&semi, &commands), Vec::<String>::new());
    let short_room = drawing
        .replace("room[\"buttons\"]", "room[\"buttons\"]:::room")
        .replace("  class room room\n", "");
    assert_eq!(drawing_faults(&short_room, &commands), Vec::<String>::new());
    for (planted, fault) in [
        ("  B[\"<strong>mrege</strong>\"]\n", "names mrege,"),
        ("  B[\"<B>mrege</B>\"]\n", "names mrege,"),
        ("  B[\"`**mrege**`\"]\n", "Markdown label"),
        ("  B[Run check(s)]\n  class check m\n", "names check,"),
        ("  B[b] -->|see(x)| A\n  class see m\n", "names see,"),
    ] {
        let faults = drawing_faults(&format!("{drawing}{planted}"), &commands);
        assert!(
            faults.iter().any(|one| one.contains(fault)),
            "{planted}: {faults:?}"
        );
    }
    let bare = drawing.replace(" ~~~ room[\"buttons\"]", "");
    for header in [
        "flowchart LR",
        "graph LR;",
        "flowchart RL;",
        "graph >",
        "---\ntitle: x\n---\nflowchart LR",
    ] {
        assert!(
            drawing_faults(&bare.replace("flowchart LR", header), &commands)
                .iter()
                .any(|fault| fault.contains("no room")),
            "{header}"
        );
    }
}
