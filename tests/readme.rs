mod command;

use hard_eng::guides::PAGES;
use hard_eng::jobs;
use hard_eng::project::Project;
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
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

/// The cells of each row whose first cell is a name in back quotes.
fn job_rows() -> Vec<Vec<&'static str>> {
    let rows = README.lines().filter(|line| line.starts_with("| `"));
    rows.map(|line| line.trim_matches('|').split('|').map(str::trim).collect())
        .collect()
}

#[test]
fn the_table_of_the_jobs_holds_each_job_where_it_runs() {
    let mut shown: Vec<(&str, Option<&str>)> = job_rows()
        .iter()
        .map(|cells| (cells[0].trim_matches('`'), cells.get(1).copied()))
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
    let rows: Vec<&str> = README
        .lines()
        .filter(|line| line.starts_with('|'))
        .collect();
    let readme = plain(&rows.join("\n"));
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

/// The grammars that ast-grep is built with.
fn grammars() -> Result<usize, Box<dyn Error>> {
    let cargo = cargo()?;
    let features = cargo
        .get("dependencies")
        .and_then(|found| found.get("ast-grep-language"))
        .and_then(|found| found.get("features"))
        .and_then(toml::Value::as_array)
        .ok_or("Cargo.toml gives ast-grep-language no features")?;
    Ok(features
        .iter()
        .filter_map(toml::Value::as_str)
        .filter(|name| name.starts_with("tree-sitter-"))
        .count())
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

fn part(heading: &str, faults: &mut Vec<String>) -> &'static str {
    let Some((_, after)) = README.split_once(&format!("\n## {heading}\n")) else {
        faults.push(format!("no part ## {heading}"));
        return "";
    };
    after
        .split_once("\n## ")
        .map_or(after, |(inside, _)| inside)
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

/// The figures of the row at the top, each standing between two stars.
fn top_figures() -> Vec<&'static str> {
    let row = README
        .lines()
        .find(|line| line.starts_with("| **"))
        .unwrap_or_default();
    row.split("**").skip(1).step_by(2).collect()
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
    let parts = part("Checks", &mut faults)
        .lines()
        .filter(|line| line.starts_with("| **"))
        .count();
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
    let lines: usize = column
        .lines()
        .find(|line| line.starts_with("| program_lines |"))
        .and_then(|line| line.trim_end_matches('|').rsplit('|').next())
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
        .map(str::trim)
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
    let mut cells: Vec<&str> = job_rows()
        .iter()
        .filter_map(|cells| cells.get(2).copied())
        .collect();
    let stacks = stacks.lines().filter(|line| line.starts_with("| **"));
    cells.extend(stacks.flat_map(|line| line.trim_matches('|').split('|').skip(1)));
    let unknown: Vec<&str> = cells
        .into_iter()
        .flat_map(names)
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
                inside = &*kind == "mermaid";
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
    let head = drawing
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"));
    let mut words = head.unwrap_or_default().split_whitespace();
    ["flowchart", "graph"].contains(&words.next().unwrap_or_default())
        && ["LR", "RL"].contains(&words.next().unwrap_or_default())
}

/// Bold words of a drawing that name no command.
const NOT_COMMANDS: [&str; 4] = ["build", "github", "hard eng", "hard-eng"];

/// The ids that a drawing draws: a whole word right before `[`, `(` or `{`, or after `subgraph`, outside quoted labels.
fn drawn(drawing: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for piece in drawing.split('"').step_by(2) {
        let mut word = String::new();
        let mut last = String::new();
        for sign in piece.chars().chain([' ']) {
            if sign.is_ascii_alphanumeric() || sign == '_' {
                word.push(sign);
                continue;
            }
            if !word.is_empty() {
                if ['[', '(', '{'].contains(&sign) || last == "subgraph" {
                    ids.push(word.clone());
                }
                last = std::mem::take(&mut word);
            }
        }
    }
    ids
}

/// What is wrong in one drawing: a bold word that is no command, a class that is not defined, a class line that names an
/// id that is drawn nowhere, or a wide drawing with no room for GitHub's zoom buttons.
fn drawing_faults(drawing: &str, commands: &[String]) -> Vec<String> {
    let mut faults = Vec::new();
    for bold in drawing
        .split("<b>")
        .skip(1)
        .filter_map(|after| after.split_once("</b>"))
    {
        for word in bold.0.split(", ").map(str::to_lowercase) {
            if !NOT_COMMANDS.contains(&word.as_str()) && !commands.contains(&word) {
                faults.push(format!("a drawing names {word}, which is no command"));
            }
        }
    }
    let defined: Vec<&str> = drawing
        .lines()
        .filter_map(|line| line.trim().strip_prefix("classDef "))
        .filter_map(|rest| rest.split(' ').next())
        .collect();
    let drawn = drawn(drawing);
    for line in drawing
        .lines()
        .filter_map(|line| line.trim().strip_prefix("class "))
    {
        let Some((ids, class)) = line.split_once(' ') else {
            faults.push(format!("the class line {line} names no class"));
            continue;
        };
        if !defined.contains(&class) {
            faults.push(format!("the class {class} is not defined"));
        }
        for id in ids
            .split(',')
            .filter(|id| !drawn.iter().any(|one| one == id))
        {
            faults.push(format!("the class line names {id}, which is drawn nowhere"));
        }
    }
    if is_wide(drawing)
        && !(drawn.iter().any(|one| one == "room") && drawing.contains("class room room"))
    {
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
    for planted in ["  class M,om m\n", "  class m m\n"] {
        let faults = drawing_faults(&format!("{drawing}{planted}"), &commands);
        let first = planted
            .trim()
            .trim_start_matches("class ")
            .split([',', ' '])
            .next()
            .unwrap_or_default();
        assert!(
            faults
                .iter()
                .any(|fault| fault.contains(&format!("names {first},"))),
            "{planted}: {faults:?}"
        );
    }
    let bare = drawing.replace(" ~~~ room[\"buttons\"]", "");
    assert!(
        drawing_faults(&bare, &commands)
            .iter()
            .any(|fault| fault.contains("no room"))
    );
}
