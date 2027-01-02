mod command;

use hard_eng::guides::PAGES;
use hard_eng::jobs;
use hard_eng::project::Project;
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
fn the_settings_name_the_command_that_compares_live_tables() {
    assert!(SETTINGS.contains("`hard-eng drift`"));
}

#[test]
fn each_command_of_the_readme_and_of_the_pages_exists() -> Tested {
    let help = command::program()?.arg("help").output()?;
    let help = String::from_utf8(help.stdout)?;
    assert!(help.contains("hard-eng read settings"));
    let commands: Vec<&str> = help
        .lines()
        .filter_map(|line| line.strip_prefix("  "))
        .filter_map(|line| line.split(' ').next())
        .collect();
    assert!(commands.contains(&"check"), "{help}");
    let texts = PAGES.iter().map(|page| page.text).chain([README]);
    let starts = ["/hard-eng ", "`hard-eng ", " hard-eng "];
    for after in texts.flat_map(|text| starts.iter().flat_map(|start| text.split(start).skip(1))) {
        let word: String = after
            .chars()
            .take_while(|sign| sign.is_ascii_lowercase() || *sign == '-')
            .collect();
        assert!(
            ["", "help"].contains(&word.as_str()) || commands.contains(&word.as_str()),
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
