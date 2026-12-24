use hard_eng::graph::{Link, Pick, pick};
use hard_eng::jobs;
use hard_eng::project::Project;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ts-workspace");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    change: Change,
    packages: BTreeSet<String>,
    jobs: BTreeSet<String>,
    tests: BTreeSet<String>,
    deploy_units: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    edited: Vec<String>,
}

fn expected() -> Result<Expected, Box<dyn Error>> {
    Ok(serde_json::from_str(&fs::read_to_string(
        Path::new(FIXTURE).join("expected.json"),
    )?)?)
}

fn project() -> Result<Project, Box<dyn Error>> {
    Ok(Project::from_json(&fs::read_to_string(
        Path::new(FIXTURE).join("hard-eng.json"),
    )?)?)
}

fn test_files(dir: &Path, root: &Path, found: &mut BTreeSet<String>) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(dir)? {
        let path: PathBuf = entry?.path();
        if path.file_name().is_some_and(|name| name == "node_modules") {
            continue;
        }
        if path.is_dir() {
            test_files(&path, root, found)?;
        } else if hard_eng::git::path_text(&path)?.ends_with(".test.ts") {
            found.insert(hard_eng::git::path_text(path.strip_prefix(root)?)?.to_owned());
        }
    }
    Ok(())
}

fn picked() -> Result<Pick, Box<dyn Error>> {
    let root = Path::new(FIXTURE);
    Ok(pick(root, root, &[] as &[Link], &expected()?.change.edited))
}

#[test]
fn the_change_edits_more_than_three_files_of_the_shared_package_only() -> Result<(), Box<dyn Error>>
{
    let edited = expected()?.change.edited;
    assert!(edited.len() > 3);
    for path in &edited {
        assert!(path.starts_with("packages/shared/src/"), "{path}");
        assert!(Path::new(FIXTURE).join(path).is_file(), "{path}");
    }
    Ok(())
}

#[test]
fn the_expected_packages_are_what_the_graph_picks() -> Result<(), Box<dyn Error>> {
    let result = picked()?;
    assert!(!result.is_all(), "{result:?}");
    let names: BTreeSet<String> = result.packages().into_iter().map(str::to_owned).collect();
    assert_eq!(names, expected()?.packages);
    assert!(!names.contains("packages/app-two"));
    Ok(())
}

#[test]
fn the_expected_tests_are_every_test_file_of_the_picked_packages() -> Result<(), Box<dyn Error>> {
    let root = Path::new(FIXTURE);
    let mut found = BTreeSet::new();
    for package in expected()?.packages {
        test_files(&root.join(&package), root, &mut found)?;
    }
    assert_eq!(found, expected()?.tests);
    Ok(())
}

#[test]
fn the_expected_deploy_units_are_the_units_of_the_picked_packages() -> Result<(), Box<dyn Error>> {
    let project = project()?;
    let result = picked()?;
    let names: BTreeSet<String> = project
        .units_for(&result, &hard_eng::graph::packages(Path::new(FIXTURE)))
        .into_iter()
        .map(|unit| unit.name.clone())
        .collect();
    assert_eq!(names, expected()?.deploy_units);
    Ok(())
}

#[test]
fn every_expected_job_is_a_job_name_that_the_program_defines() -> Result<(), Box<dyn Error>> {
    let defined: BTreeSet<String> = [
        jobs::FORMAT,
        jobs::LINT,
        jobs::SWITCH_OFFS,
        jobs::OWN_RULES,
        jobs::TYPES,
        jobs::SECRETS,
        jobs::PACKAGES,
        jobs::RISKY_CODE,
        jobs::DEAD_CODE,
        jobs::TEST,
        jobs::COVERED,
        jobs::TEST_RULES,
    ]
    .map(str::to_owned)
    .into();
    let stated = expected()?.jobs;
    assert!(!stated.is_empty());
    assert!(stated.is_subset(&defined), "{stated:?}");
    Ok(())
}

#[test]
fn the_unit_of_a_removed_package_is_reached() -> Result<(), Box<dyn Error>> {
    let project = project()?;
    let known: BTreeSet<String> = project
        .deploy_units
        .iter()
        .map(|unit| unit.path.clone())
        .collect();
    let gone = project.deploy_units.first().ok_or("no unit")?;
    let pick = Pick::Some {
        entries: BTreeMap::new(),
        removed: BTreeSet::from([gone.path.clone()]),
    };
    assert_eq!(project.units_for(&pick, &known), [gone]);
    Ok(())
}

#[test]
fn a_widened_pick_deploys_every_unit() -> Result<(), Box<dyn Error>> {
    let project = project()?;
    let widened = Pick::All {
        causes: Vec::new(),
        known: BTreeSet::new(),
        removed: BTreeSet::new(),
    };
    assert_eq!(
        project.units_for(&widened, &BTreeSet::new()).len(),
        project.deploy_units.len()
    );
    Ok(())
}

#[test]
fn a_project_file_with_a_fault_is_refused() {
    let cases = [
        r#"{"schema_version":1,"deploy_units":[],"extra":true}"#,
        r#"{"schema_version":2,"deploy_units":[]}"#,
        r#"{"schema_version":1,"deploy_units":[{"name":"a","path":"../out"}]}"#,
        r#"{"schema_version":1,"deploy_units":[{"name":"a","path":"p"},{"name":"a","path":"q"}]}"#,
        r#"{"schema_version":1,"deploy_units":[{"name":"a","path":"p"},{"name":"b","path":"p"}]}"#,
        r#"{"schema_version":1,"deploy_units":[{"name":"","path":"p"}]}"#,
        r#"{"schema_version":1}"#,
        r#"{"schema_version":1,"deploy_units":[],"screens":{"apps":[{"app":"/a","words":["--start","b"]}]}}"#,
        r#"{"schema_version":1,"deploy_units":[],"screens":{"apps":[{"app":"a","words":["--start"]}]}}"#,
        r#"{"schema_version":1,"deploy_units":[],"screens":{"apps":[{"app":"a","words":["--start","b","--app","c"]}]}}"#,
        r#"{"schema_version":1,"deploy_units":[],"screens":{"apps":[{"app":"a","words":["--start","b"]},{"app":"a","words":["--start","c"]}]}}"#,
    ];
    for text in cases {
        assert!(Project::from_json(text).is_err(), "{text}");
    }
}
