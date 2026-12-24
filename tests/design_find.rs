mod command;
mod scratch;

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

type Fine = Result<(), Box<dyn Error>>;

fn put(root: &Path, path: &str, body: &str) -> Fine {
    let file = root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, body)?;
    Ok(())
}

fn project(name: &str) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let root = scratch::scratch(name)?.join("project");
    fs::create_dir_all(&root)?;
    let started = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .status()?;
    assert!(started.success());
    Ok(root)
}

/// The output of `hard-eng parts`, and its exit code.
fn parts(root: &Path, words: &[&str]) -> Result<(String, Option<i32>), Box<dyn Error>> {
    let args = [&["parts"], words].concat();
    let out = command::program()?.args(args).current_dir(root).output()?;
    let said = [out.stdout, out.stderr].concat();
    Ok((String::from_utf8(said)?, out.status.code()))
}

/// The part names of the list, in its order.
fn listed(said: &str) -> Vec<&str> {
    said.lines()
        .filter_map(|line| {
            let (number, rest) = line.split_once(". ")?;
            number.parse::<u32>().ok()?;
            rest.split(" — ").next()
        })
        .collect()
}

#[test]
fn a_job_in_plain_words_gets_the_fitting_parts_first_and_then_the_templates() -> Fine {
    let root = project("design-find")?;
    let screens = r#"{"schema_version":1,"screens":{"library":["ui"]}}"#;
    put(&root, "hard-eng.json", screens)?;
    let part = |name: &str, about: &str| {
        format!("/** {about} */\nexport function {name}() {{\n  return null;\n}}\n")
    };
    for (path, name, about) in [
        (
            "ui/delete-row.tsx",
            "DeleteRow",
            "A row that can be deleted.",
        ),
        (
            "ui/dialog.tsx",
            "Dialog",
            "Asks before a step that cannot be undone.",
        ),
        ("ui/avatar.tsx", "Avatar", "The picture of a person."),
        (
            "ui/text-field.tsx",
            "TextField",
            "One line of text that the person types.",
        ),
        (
            "ui/templates/page-frame.tsx",
            "PageFrame",
            "The frame of each page.",
        ),
    ] {
        put(&root, path, &part(name, about))?;
    }
    let (said, code) = parts(&root, &["confirm a delete"])?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(
        listed(&said),
        ["Dialog", "DeleteRow", "PageFrame"],
        "{said}"
    );
    assert!(
        said.contains(
            "1. Dialog — Asks before a step that cannot be undone.\n   File: ui/dialog.tsx"
        ),
        "{said}"
    );

    let (said, code) = parts(&root, &["type", "their", "name"])?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(listed(&said).first(), Some(&"TextField"), "{said}");

    let (said, code) = parts(&root, &["zebra"])?;
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("No part fits"), "{said}");
    Ok(())
}

#[test]
fn a_project_with_no_library_folder_gets_the_next_step() -> Fine {
    let root = project("design-find-none")?;
    let (said, code) = parts(&root, &["confirm"])?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("screens.library"), "{said}");
    let (said, code) = parts(&root, &[])?;
    assert_eq!(code, Some(2), "{said}");
    Ok(())
}
