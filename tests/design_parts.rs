mod scratch;
mod screens;
mod ws;

use hard_eng::record::Outcome;
use screens::{Fine, answer, based, check, check_with, commit, project, put};
use serde_json::json;
use std::fs;
use ws::git;

const UI: &str = "packages/shared/src/ui";
const BUTTON: &str = "/** The one button. */\nexport function Button() {\n  return null;\n}\n";
const SPINNER: &str = "export function Spinner() {\n  return null;\n}\n";

fn library() -> serde_json::Value {
    json!({"library": [UI]})
}

fn base_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("packages/shared/src/ui/button.tsx", BUTTON),
        ("packages/shared/src/ui/spinner.tsx", SPINNER),
    ]
}

#[test]
fn a_new_part_needs_the_yes_of_the_person_and_the_printed_record_gives_it() -> Fine {
    let repo = based("design-new-part", &library(), &base_files())?;
    let file = "packages/shared/src/ui/promo.tsx";
    put(
        &repo,
        file,
        "export function PromoSpinner() {\n  return null;\n}\n",
    )?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [format!("{file}:1 design-part")],
        "{}",
        ran.said
    );
    assert!(matches!(ran.design, Some(Outcome::Failure)), "{}", ran.said);
    assert!(
        ran.told()
            .contains("Spinner (packages/shared/src/ui/spinner.tsx)"),
        "{}",
        ran.said
    );
    let records = ran.records();
    assert_eq!(records.len(), 1, "{}", ran.said);
    assert_eq!(records[0]["act"], "design-part:PromoSpinner");
    assert_eq!(records[0]["scope"], "branch task/screens");

    answer(&repo, &records[0], 2)?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Failure)), "{}", ran.said);
    assert!(ran.told().contains("said no"), "{}", ran.said);

    answer(&repo, &records[0], 1)?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);

    git(&repo.root, &["checkout", "-q", "-b", "task/other"])?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Failure)), "{}", ran.said);
    Ok(())
}

#[test]
fn each_form_of_an_export_counts_and_a_value_that_is_no_part_does_not() -> Fine {
    let repo = based("design-export-forms", &library(), &base_files())?;
    let forms = [
        (
            "list",
            "function Listed() {\n  return null;\n}\nexport { Listed };\n",
            "Listed",
        ),
        (
            "named",
            "const local = () => null;\nexport { local as Renamed };\n",
            "Renamed",
        ),
        (
            "later",
            "const Later = () => null;\nexport default Later;\n",
            "Later",
        ),
        (
            "memo",
            "import { memo } from \"react\";\nfunction Kept() {\n  return null;\n}\nexport default memo(Kept);\n",
            "Kept",
        ),
        ("lone-card", "export default () => null;\n", "LoneCard"),
        (
            "barrel",
            "export { Outside } from \"../outside\";\n",
            "Outside",
        ),
    ];
    for (file, body, _) in forms {
        put(&repo, &format!("{UI}/{file}.tsx"), body)?;
    }
    let quiet = "export const SIZES = [1, 2];\nexport const Theme = { dark: true };\nexport type Shape = string;\nexport interface Row { id: string }\nexport function useRow() {\n  return 1;\n}\nexport { Button } from \"./button\";\n";
    put(&repo, &format!("{UI}/quiet.tsx"), quiet)?;
    put(
        &repo,
        &format!("{UI}/button.test.tsx"),
        "export function Fake() {\n  return null;\n}\n",
    )?;
    put(
        &repo,
        &format!("{UI}/button.stories.tsx"),
        "export const Primary = () => null;\n",
    )?;
    let ran = check(&repo)?;
    let mut asked: Vec<String> = ran
        .records()
        .iter()
        .filter_map(|record| record["act"].as_str().map(str::to_owned))
        .collect();
    asked.sort();
    let mut wanted: Vec<String> = forms
        .iter()
        .map(|(_, _, name)| format!("design-part:{name}"))
        .collect();
    wanted.sort();
    assert_eq!(asked, wanted, "{}", ran.said);
    Ok(())
}

#[test]
fn a_moved_part_owes_nothing_and_a_removed_renamed_or_second_one_does() -> Fine {
    let repo = based("design-moved", &library(), &base_files())?;
    let moved = repo.root.join(UI).join("atoms/button.tsx");
    fs::create_dir_all(moved.parent().ok_or("no folder")?)?;
    fs::rename(repo.root.join(UI).join("button.tsx"), &moved)?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);

    put(&repo, &format!("{UI}/copy.tsx"), "")?;
    repo.append(&format!("{UI}/copy.tsx"), BUTTON)?;
    let ran = check(&repo)?;
    assert_eq!(ran.records().len(), 1, "{}", ran.said);
    assert_eq!(ran.records()[0]["act"], "design-part:Button");
    fs::remove_file(repo.root.join(UI).join("copy.tsx"))?;

    let spinner = format!("{UI}/spinner.tsx");
    repo.edit(&spinner, |text| text.replace("Spinner", "Loader"))?;
    let ran = check(&repo)?;
    let acts: Vec<String> = ran
        .records()
        .iter()
        .filter_map(|record| record["act"].as_str().map(str::to_owned))
        .collect();
    assert!(
        acts.contains(&"design-part:Loader".to_owned())
            && acts.contains(&"design-part:Spinner".to_owned())
            && acts.len() == 2,
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_new_library_folder_needs_a_yes_and_so_does_a_project_that_drops_one() -> Fine {
    let repo = based("design-new-folder", &library(), &base_files())?;
    let other = "packages/shared/src/kit";
    put(
        &repo,
        "hard-eng.json",
        &project(&json!({"library": [UI, other]})),
    )?;
    put(
        &repo,
        &format!("{other}/chip.tsx"),
        "export function Chip() {\n  return null;\n}\n",
    )?;
    let ran = check(&repo)?;
    let acts: Vec<String> = ran
        .records()
        .iter()
        .filter_map(|record| record["act"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(
        acts,
        [
            format!("design-part:{other}"),
            "design-part:Chip".to_owned()
        ],
        "{}",
        ran.said
    );
    put(&repo, "hard-eng.json", &project(&json!({})))?;
    fs::remove_dir_all(repo.root.join(other))?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Failure)), "{}", ran.said);
    assert_eq!(ran.records().len(), 2, "{}", ran.said);
    Ok(())
}

#[test]
fn a_project_with_no_screen_folders_gets_no_job() -> Fine {
    let mut repo = ws::ready("design-none")?;
    commit_noop(&mut repo)?;
    put(&repo, &format!("{UI}/promo.tsx"), SPINNER)?;
    let ran = check(&repo)?;
    assert!(
        ran.design.is_none() && ran.told().is_empty(),
        "{}",
        ran.said
    );
    let listed = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    assert!(
        !ws::text(&listed.stdout).contains("\"job\":\"design\""),
        "{listed:?}"
    );
    Ok(())
}

fn commit_noop(repo: &mut ws::Repo) -> Fine {
    put(repo, "notes.txt", "base\n")?;
    commit(repo)
}

#[test]
fn a_ci_run_holds_no_answer_so_it_names_the_parts_and_leaves_them_to_the_merge() -> Fine {
    let repo = based("design-ci", &library(), &base_files())?;
    put(
        &repo,
        &format!("{UI}/promo.tsx"),
        "export function Promo() {\n  return null;\n}\n",
    )?;
    let ran = check_with(&repo, &[("CI", "true")])?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    assert!(
        ran.told().contains("Promo") && ran.told().contains("hard-eng merge"),
        "{}",
        ran.said
    );
    let listed = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    assert!(
        ws::text(&listed.stdout).contains("\"job\":\"design\""),
        "{listed:?}"
    );
    Ok(())
}

#[test]
fn a_dart_widget_and_a_swift_view_are_parts_and_an_unread_language_is_named() -> Fine {
    let button = "class AppButton extends StatelessWidget {}\n";
    let base = [("packages/shared/src/ui/app_button.dart", button)];
    let repo = based("design-dart", &library(), &base)?;
    let dart = "/// A chip.\nclass AppChip extends StatefulWidget {}\n\nclass _State extends State<AppChip> {}\n\nclass Helper {}\n";
    put(&repo, &format!("{UI}/app_chip.dart"), dart)?;
    put(
        &repo,
        &format!("{UI}/Badge.swift"),
        "struct Badge: View {\n  var body: some View { Text(\"a\") }\n}\nstruct Plain {}\n",
    )?;
    put(&repo, &format!("{UI}/Tag.kt"), "fun Tag() {}\n")?;
    let ran = check(&repo)?;
    let mut acts: Vec<String> = ran
        .records()
        .iter()
        .filter_map(|record| record["act"].as_str().map(str::to_owned))
        .collect();
    acts.sort();
    assert_eq!(
        acts,
        ["design-part:AppChip", "design-part:Badge"],
        "{}",
        ran.said
    );
    assert!(ran.told().contains("Tag.kt"), "{}", ran.said);
    Ok(())
}
