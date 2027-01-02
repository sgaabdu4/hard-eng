mod program_file;
mod scratch;
mod screens;
mod ws;

use screens::{Fine, based, check, commit, put};
use serde_json::{Value, json};
use ws::git;

const PARTS: &str = "packages/app-one/src/components";

fn part(name: &str, tag: &str) -> String {
    format!("export function {name}({{ label }}) {{\n  return <{tag}>{{label}}</{tag}>;\n}}\n")
}

fn own(found: Vec<String>) -> Vec<String> {
    let rules = [" part-twice", " part-outside-tiers", " part-copy"];
    found
        .into_iter()
        .filter(|line| rules.iter().any(|rule| line.ends_with(rule)))
        .collect()
}

fn repo(name: &str) -> Result<ws::Repo, Box<dyn std::error::Error>> {
    with_library(name, &json!([PARTS]))
}

fn with_library(name: &str, library: &Value) -> Result<ws::Repo, Box<dyn std::error::Error>> {
    let files = [
        (format!("{PARTS}/atoms/Label.tsx"), part("Label", "span")),
        (
            format!("{PARTS}/molecules/FieldPair.tsx"),
            part("FieldPair", "dl"),
        ),
        (
            format!("{PARTS}/organisms/SwitchRow.tsx"),
            part("SwitchRow", "div"),
        ),
        (
            format!("{PARTS}/organisms/TabBar.tsx"),
            part("TabBar", "nav"),
        ),
        (format!("{PARTS}/feature/TabBar.tsx"), part("TabBar", "nav")),
        (format!("{PARTS}/feature/Steps.tsx"), part("Steps", "ol")),
    ];
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, body)| (path.as_str(), body.as_str()))
        .collect();
    based(name, &json!({ "library": library }), &files)
}

#[test]
fn a_part_built_again_or_beside_the_tiers_is_named_and_an_old_one_or_a_re_export_is_not() -> Fine {
    let repo = repo("design-twins")?;
    put(
        &repo,
        &format!("{PARTS}/atoms/Badge.tsx"),
        &part("Badge", "b"),
    )?;
    repo.append(
        &format!("{PARTS}/feature/TabBar.tsx"),
        "export const bar = 1;\n",
    )?;
    put(
        &repo,
        &format!("{PARTS}/feature/FieldPair.tsx"),
        "export { FieldPair } from \"../molecules/FieldPair\";\n",
    )?;
    git(
        &repo.root,
        &[
            "mv",
            &format!("{PARTS}/feature/Steps.tsx"),
            &format!("{PARTS}/feature/Stages.tsx"),
        ],
    )?;
    let ran = check(&repo)?;
    assert_eq!(own(ran.found()), Vec::<String>::new(), "{}", ran.said);

    git(
        &repo.root,
        &[
            "mv",
            &format!("{PARTS}/feature/Stages.tsx"),
            &format!("{PARTS}/feature/Steps.tsx"),
        ],
    )?;
    put(
        &repo,
        &format!("{PARTS}/feature/FieldPair.tsx"),
        &part("FieldPair", "div"),
    )?;
    put(
        &repo,
        &format!("{PARTS}/molecules/SwitchRow.tsx"),
        &part("SwitchRow", "label"),
    )?;
    let ran = check(&repo)?;
    assert_eq!(
        own(ran.found()),
        [
            format!("{PARTS}/feature/FieldPair.tsx part-outside-tiers"),
            format!("{PARTS}/feature/FieldPair.tsx part-twice"),
            format!("{PARTS}/molecules/SwitchRow.tsx part-twice"),
        ],
        "{}",
        ran.said
    );
    assert!(ran.design.is_some(), "{}", ran.said);
    let told = ran.told();
    assert!(
        told.contains(&format!("{PARTS}/molecules/FieldPair.tsx"))
            && told.contains(&format!("{PARTS}/organisms/SwitchRow.tsx")),
        "{told}"
    );
    assert!(told.contains("atoms, molecules, organisms"), "{told}");

    let mut repo = self::repo("design-twins-re-export")?;
    let shim = format!("{PARTS}/feature/FieldPair.tsx");
    put(
        &repo,
        &shim,
        "export { FieldPair } from \"../molecules/FieldPair\";\n",
    )?;
    commit(&mut repo)?;
    put(&repo, &shim, &part("FieldPair", "div"))?;
    let ran = check(&repo)?;
    assert_eq!(
        own(ran.found()),
        [
            format!("{shim} part-outside-tiers"),
            format!("{shim} part-twice"),
        ],
        "{}",
        ran.said
    );

    let repo = self::repo("design-twins-moved-out")?;
    let steps = format!("{PARTS}/feature/Steps.tsx");
    let tiered = format!("{PARTS}/organisms/Steps.tsx");
    let fresh = format!("{PARTS}/feature/Fresh.tsx");
    git(&repo.root, &["mv", &steps, &tiered])?;
    put(&repo, &fresh, &part("Fresh", "em"))?;
    let ran = check(&repo)?;
    assert_eq!(
        own(ran.found()),
        [format!("{fresh} part-outside-tiers")],
        "{}",
        ran.said
    );

    let repo = self::repo("design-twins-renamed")?;
    let label = format!("{PARTS}/feature/Label.tsx");
    git(&repo.root, &["mv", &steps, &label])?;
    let ran = check(&repo)?;
    assert_eq!(
        own(ran.found()),
        [format!("{label} part-twice")],
        "{}",
        ran.said
    );
    Ok(())
}

fn facts(name: &str) -> String {
    format!(
        "import {{ Label }} from \"../atoms/Label\";\nimport {{ FieldPair }} from \"../molecules/FieldPair\";\n\nexport function {name}({{ step, owner, due, notes, done }}) {{\n  const when = due ? new Date(due).toLocaleDateString() : \"no date\";\n  const state = done ? \"finished\" : \"open\";\n  return (\n    <section className=\"facts\">\n      <Label label={{step.title}} />\n      <FieldPair label=\"Owner\" value={{owner.name}} />\n      <FieldPair label=\"Due\" value={{when}} />\n      <FieldPair label=\"State\" value={{state}} />\n      {{notes.map((note) => (\n        <FieldPair key={{note.id}} label={{note.kind}} value={{note.text}} />\n      ))}}\n    </section>\n  );\n}}\n"
    )
}

#[test]
fn a_renamed_copy_of_a_part_beside_the_tiers_is_named_as_a_copy_and_an_old_one_is_not() -> Fine {
    let files = [
        (format!("{PARTS}/atoms/Label.tsx"), part("Label", "span")),
        (
            format!("{PARTS}/molecules/FieldPair.tsx"),
            part("FieldPair", "dl"),
        ),
        (format!("{PARTS}/work/StepFacts.tsx"), facts("StepFacts")),
        (
            format!("{PARTS}/work/OldStepFacts.tsx"),
            facts("OldStepFacts"),
        ),
    ];
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, body)| (path.as_str(), body.as_str()))
        .collect();
    let tiers = [format!("{PARTS}/atoms"), format!("{PARTS}/molecules")];
    for (name, library, is_library) in [
        ("design-copy", json!(tiers), false),
        ("design-copy-in-library", json!([PARTS]), true),
    ] {
        let repo = based(name, &json!({ "library": library }), &files)?;
        let old = format!("{PARTS}/work/OldStepFacts.tsx");
        let moved = format!("{PARTS}/work/KeptStepFacts.tsx");
        git(&repo.root, &["mv", &old, &moved])?;
        let ran = check(&repo)?;
        assert_eq!(own(ran.found()), Vec::<String>::new(), "{}", ran.said);
        git(&repo.root, &["mv", &moved, &old])?;

        repo.append(
            &format!("{PARTS}/work/OldStepFacts.tsx"),
            "export const kept = 1;\n",
        )?;
        let ran = check(&repo)?;
        assert_eq!(own(ran.found()), Vec::<String>::new(), "{}", ran.said);

        put(
            &repo,
            &format!("{PARTS}/work/CaseStepFacts.tsx"),
            &facts("CaseStepFacts"),
        )?;
        let ran = check(&repo)?;
        let case = format!("{PARTS}/work/CaseStepFacts.tsx");
        let mut expected = vec![format!("{case} part-outside-tiers")];
        if !is_library {
            expected.insert(0, format!("{case} part-copy"));
        }
        assert_eq!(own(ran.found()), expected, "{}", ran.said);
        assert!(ran.design.is_some(), "{}", ran.said);
        let told = ran.told();
        assert!(
            told.contains("nearly a copy of")
                && told.contains(&format!("{PARTS}/work/StepFacts.tsx")),
            "{told}"
        );
    }
    Ok(())
}

fn logged(repo: &ws::Repo) -> Result<(Vec<String>, Vec<String>), Box<dyn std::error::Error>> {
    let counting = repo.root.with_file_name("counting");
    let log = counting.join("started");
    std::fs::create_dir_all(&counting)?;
    std::fs::write(&log, "")?;
    let path = std::env::var("PATH")?;
    program_file::program_file(
        &counting.join("git"),
        &format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nPATH='{path}'\nexec git \"$@\"\n",
            hard_eng::git::path_text(&log)?
        ),
    )?;
    let path = format!("{}:{path}", hard_eng::git::path_text(&counting)?);
    let ran = screens::check_with(repo, &[("PATH", path.as_str())])?;
    let log = std::fs::read_to_string(&log)?;
    Ok((own(ran.found()), log.lines().map(str::to_owned).collect()))
}

fn started(repo: &ws::Repo, file: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    repo.append(file, "export const edited = 1;\n")?;
    let (found, log) = logged(repo)?;
    assert_eq!(found, Vec::<String>::new());
    Ok(log)
}

#[test]
fn an_edit_of_an_old_part_beside_the_tiers_starts_git_as_often_as_in_a_tier() -> Fine {
    let tiers = [format!("{PARTS}/atoms"), format!("{PARTS}/molecules")];
    for (name, library, of_the_styles) in [
        ("in-library", json!([PARTS]), 0),
        ("outside-library", json!(tiers), 1),
    ] {
        let tiered = started(
            &with_library(&format!("design-twins-starts-tiered-{name}"), &library)?,
            &format!("{PARTS}/atoms/Label.tsx"),
        )?;
        let beside = started(
            &with_library(&format!("design-twins-starts-beside-{name}"), &library)?,
            &format!("{PARTS}/feature/Steps.tsx"),
        )?;
        assert_eq!(
            beside.len(),
            tiered.len() + of_the_styles,
            "{}\n---\n{}",
            beside.join("\n"),
            tiered.join("\n")
        );
        for log in [&tiered, &beside] {
            let resolved = log
                .iter()
                .filter(|line| line.contains(" rev-parse --verify --end-of-options "))
                .count();
            assert_eq!(resolved, 1, "{}", log.join("\n"));
            let listed = log
                .iter()
                .filter(|line| line.contains(" ls-tree -r -z "))
                .filter(|line| line.ends_with(" -- ."))
                .count();
            assert_eq!(listed, 1, "{}", log.join("\n"));
        }
    }
    Ok(())
}

#[test]
fn a_re_export_outside_the_library_that_becomes_a_part_is_named() -> Fine {
    let tiers = json!([format!("{PARTS}/atoms"), format!("{PARTS}/molecules")]);
    let mut repo = with_library("design-twins-outside", &tiers)?;
    let proxy = format!("{PARTS}/feature/Label.tsx");
    put(&repo, &proxy, "export { Label } from \"../atoms/Label\";\n")?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "proxy"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&repo, &proxy, &part("Label", "span"))?;
    let ran = check(&repo)?;
    assert_eq!(
        own(ran.found()),
        [
            format!("{proxy} part-outside-tiers"),
            format!("{proxy} part-twice")
        ],
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_part_added_beside_the_tiers_while_a_file_goes_looks_up_renames_once_for_design_and_once_for_dead_code()
-> Fine {
    let tiers = json!([format!("{PARTS}/atoms"), format!("{PARTS}/molecules")]);
    let repo = with_library("design-twins-renames", &tiers)?;
    git(
        &repo.root,
        &["rm", "-q", &format!("{PARTS}/organisms/SwitchRow.tsx")],
    )?;
    put(
        &repo,
        &format!("{PARTS}/feature/Fresh.tsx"),
        &part("Fresh", "div"),
    )?;
    let (found, log) = logged(&repo)?;
    assert_eq!(
        found,
        [format!("{PARTS}/feature/Fresh.tsx part-outside-tiers")]
    );
    let lookups = log
        .iter()
        .filter(|line| line.contains(" --find-renames=50% -l1000 --diff-filter=R "))
        .count();
    assert_eq!(lookups, 2, "{}", log.join("\n"));
    Ok(())
}

#[test]
fn a_link_at_the_base_that_becomes_a_re_export_is_no_part_there() -> Fine {
    let tiers = json!([format!("{PARTS}/atoms"), format!("{PARTS}/molecules")]);
    for (name, library) in [
        ("design-twins-link", json!([PARTS])),
        ("design-twins-link-outside", tiers),
    ] {
        let mut repo = with_library(name, &library)?;
        let linked = format!("{PARTS}/feature/Label.tsx");
        std::os::unix::fs::symlink("../atoms/Label.tsx", repo.root.join(&linked))?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-qm", "link"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        std::fs::remove_file(repo.root.join(&linked))?;
        put(
            &repo,
            &linked,
            "export { Label } from \"../atoms/Label\";\n",
        )?;
        let added = format!("{PARTS}/molecules/Label.tsx");
        put(&repo, &added, &part("Label", "strong"))?;
        let ran = check(&repo)?;
        assert_eq!(
            own(ran.found()),
            [format!("{added} part-twice")],
            "{}",
            ran.said
        );
    }
    Ok(())
}

const APP: &str = "packages/app-one/src";
const SHARED: &str = "packages/shared/src";

#[test]
fn nested_tiers_a_lone_template_folder_and_the_platform_files_of_one_part_are_no_twins() -> Fine {
    let files = [
        (format!("{APP}/atoms/Icon.tsx"), part("Icon", "i")),
        (format!("{APP}/templates/Page.tsx"), part("Page", "main")),
        (
            format!("{APP}/components/atoms/Button.tsx"),
            part("Button", "button"),
        ),
        (
            format!("{APP}/components/molecules/Row.tsx"),
            part("Row", "div"),
        ),
        (
            format!("{SHARED}/templates/Mail.tsx"),
            part("Mail", "table"),
        ),
    ];
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, body)| (path.as_str(), body.as_str()))
        .collect();
    let library = json!([format!("{APP}/components/molecules")]);
    let mut repo = based("design-nested", &json!({ "library": library }), &files)?;
    put(
        &repo,
        &format!("{APP}/components/atoms/Badge.tsx"),
        &part("Badge", "b"),
    )?;
    put(
        &repo,
        &format!("{APP}/components/atoms/Sheet.tsx"),
        &part("Sheet", "aside"),
    )?;
    put(
        &repo,
        &format!("{APP}/components/atoms/Sheet.web.tsx"),
        &part("Sheet", "dialog"),
    )?;
    put(
        &repo,
        &format!("{SHARED}/widgets/Nav.tsx"),
        &part("Nav", "nav"),
    )?;
    let ran = check(&repo)?;
    assert_eq!(own(ran.found()), Vec::<String>::new(), "{}", ran.said);
    commit(&mut repo)?;

    put(
        &repo,
        &format!("{APP}/components/work/Card.tsx"),
        &part("Card", "article"),
    )?;
    put(
        &repo,
        &format!("{APP}/components/molecules/Sheet.tsx"),
        &part("Sheet", "section"),
    )?;
    put(
        &repo,
        &format!("{APP}/components/work/Panel.tsx"),
        &facts("Panel"),
    )?;
    put(
        &repo,
        &format!("{APP}/components/work/Panel.web.tsx"),
        &facts("Panel"),
    )?;
    let ran = check(&repo)?;
    assert_eq!(
        own(ran.found()),
        [
            format!("{APP}/components/molecules/Sheet.tsx part-twice"),
            format!("{APP}/components/work/Card.tsx part-outside-tiers"),
            format!("{APP}/components/work/Panel.tsx part-outside-tiers"),
        ],
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_twin_that_goes_outside_the_library_starts_no_git_of_its_own() -> Fine {
    let tiers = json!([format!("{PARTS}/atoms"), format!("{PARTS}/molecules")]);
    let mut starts = Vec::new();
    for (name, is_gone) in [("kept", false), ("gone", true)] {
        let mut repo = with_library(&format!("design-twins-gone-{name}"), &tiers)?;
        let frame = format!("{PARTS}/admin/AppFrame.tsx");
        let twin = format!("{PARTS}/feature/AppFrame.tsx");
        put(&repo, &frame, &part("AppFrame", "main"))?;
        put(&repo, &twin, &part("AppFrame", "nav"))?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-qm", "frames"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        repo.append(&frame, "export const edited = 1;\n")?;
        if is_gone {
            git(&repo.root, &["rm", "-q", &twin])?;
        }
        let (found, log) = logged(&repo)?;
        assert_eq!(found, Vec::<String>::new());
        let batches = log
            .iter()
            .filter(|line| line.ends_with(" cat-file --batch"));
        starts.push(batches.count());
    }
    assert_eq!(starts.first(), starts.last(), "{starts:?}");
    Ok(())
}
