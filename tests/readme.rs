mod command;

use hard_eng::project::Project;
use serde_json::{Map, Value};
use std::error::Error;

type Tested = Result<(), Box<dyn Error>>;

const README: &str = include_str!("../README.md");

fn example() -> Result<&'static str, Box<dyn Error>> {
    let (_, after) = README.split_once("```json\n").ok_or("no example")?;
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
        |name: &&String| !shown.contains_key(*name) && !README.contains(&format!("`{name}`"));
    let missing: Vec<&String> = settings.iter().filter(missing).collect();
    assert!(missing.is_empty(), "{missing:?}");
    Ok(())
}

#[test]
fn each_command_of_the_readme_exists() -> Tested {
    let help = command::program()?.arg("help").output()?;
    let help = String::from_utf8(help.stdout)?;
    assert!(help.contains("/README.md#settings") && README.contains("\n## Settings\n"));
    let commands: Vec<&str> = help
        .lines()
        .filter_map(|line| line.strip_prefix("  "))
        .filter_map(|line| line.split(' ').next())
        .collect();
    assert!(commands.contains(&"check"), "{help}");
    for (at, name) in [".he/hard-eng ", "hard-eng-first/hard-eng ", "`hard-eng "]
        .iter()
        .flat_map(|start| README.match_indices(start))
    {
        let after = README.get(at + name.len()..).unwrap_or_default();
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
