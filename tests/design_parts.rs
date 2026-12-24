mod dart_sdk;
mod scratch;
mod screens;
mod ws;

use hard_eng::record::Outcome;
use screens::{Fine, Ran, based, check, check_with, commit, project, put};
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::process::Stdio;
use ws::{Repo, git, text};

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

/// The records that the job prints for `hard-eng ask`.
fn records(ran: &Ran) -> Vec<Value> {
    let records = ran.said.lines().filter(|line| line.starts_with('{'));
    records
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// Runs the program as an agent session of the project does.
fn hard_eng(repo: &Repo, args: &[&str], input: &str) -> Result<(String, bool), Box<dyn Error>> {
    let mut program = ws::program()?;
    program
        .args(args)
        .current_dir(&repo.root)
        .env("XDG_DATA_HOME", &repo.xdg)
        .env("CLAUDE_CODE_SESSION_ID", "s1")
        .env_remove("CODEX_SESSION_ID")
        .env_remove("CODEX_THREAD_ID")
        .env_remove("CLAUDE_PROJECT_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = program.spawn()?;
    let mut stdin = child.stdin.take().ok_or("no input")?;
    stdin.write_all(input.as_bytes())?;
    drop(stdin);
    let out = child.wait_with_output()?;
    Ok((text(&out.stdout) + &text(&out.stderr), out.status.success()))
}

/// Asks with the record that the job printed, and lets the person answer with the number.
fn answer(repo: &Repo, record: &Value, number: u8) -> Fine {
    let (printed, _) = hard_eng(repo, &["ask"], &record.to_string())?;
    let id = if let Some((_, after)) = printed.split_once("not asked again. ") {
        after.split(':').next().ok_or("no id")?
    } else {
        assert!(printed.contains(" is open."), "{printed}");
        printed.split_whitespace().nth(3).ok_or("no id")?
    };
    let message = json!({
        "session_id": "s1",
        "prompt_id": "550e8400-e29b-41d4-a716-446655440000",
        "transcript_path": repo.xdg.join("transcript.jsonl"),
        "cwd": repo.root,
        "permission_mode": "default",
        "hook_event_name": "UserPromptSubmit",
        "prompt": format!("{id} {number}"),
    });
    let (said, heard) = hard_eng(repo, &["hook"], &message.to_string())?;
    assert!(heard && said.contains("stored the answer"), "{said}");
    Ok(())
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
    let records = records(&ran);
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

/// The acts of the printed records, in their order.
fn acts(ran: &Ran) -> Vec<String> {
    let records = records(ran);
    let acts = records.iter().filter_map(|record| record["act"].as_str());
    acts.map(str::to_owned).collect()
}

#[test]
fn a_yes_to_other_words_than_the_printed_ones_gives_nothing() -> Fine {
    let repo = based("design-other-words", &library(), &base_files())?;
    put(
        &repo,
        &format!("{UI}/promo.tsx"),
        "export function Promo() {\n  return null;\n}\n",
    )?;
    let printed = records(&check(&repo)?).pop().ok_or("no record")?;
    let mut question = printed.clone();
    question["question"] = json!("Go on with the task?");
    let mut consequence = printed.clone();
    consequence["options"][0]["consequence"] = json!("Nothing changes.");
    for other in [question, consequence] {
        answer(&repo, &other, 1)?;
        let ran = check(&repo)?;
        assert!(matches!(ran.design, Some(Outcome::Failure)), "{}", ran.said);
        assert_eq!(
            records(&ran),
            std::slice::from_ref(&printed),
            "{}",
            ran.said
        );
    }
    answer(&repo, &printed, 1)?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);
    Ok(())
}

const PILL: &str = "import { cva } from \"./cva\";\nconst styles = cva(\"pill\", {\n  variants: { look: { solid: \"a\", ghost: \"b\" }, size: { small: \"c\" } },\n});\nexport function Pill() {\n  return styles;\n}\n";

#[test]
fn a_new_variant_of_a_part_needs_a_yes_and_a_refactor_does_not() -> Fine {
    let file = format!("{UI}/pill.tsx");
    let mut files = base_files();
    files.push(("packages/shared/src/ui/pill.tsx", PILL));
    let repo = based("design-variant", &library(), &files)?;
    let more = PILL
        .replace("ghost: \"b\"", "ghost: \"b\", danger: \"d\"")
        .replace("size: {", "wide: { true: \"w\" }, size: {");
    put(&repo, &file, &more)?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [format!("{file}:2 design-part")],
        "{}",
        ran.said
    );
    let asked = records(&ran).pop().ok_or("no record")?;
    assert_eq!(asked["act"], "design-part:Pill look=danger wide=true");
    let question = asked["question"].as_str().unwrap_or_default();
    assert!(
        question.contains("look=ghost look=solid size=small"),
        "{question}"
    );
    answer(&repo, &asked, 1)?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);

    // Other classes, another name of the helper, fewer variants and another file are the same part.
    fs::remove_file(repo.root.join(&file))?;
    let same = PILL
        .replace("\"a\"", "\"other\"")
        .replace("styles", "pillStyles")
        .replace(", size: { small: \"c\" }", "");
    put(&repo, &format!("{UI}/atoms/pill.tsx"), &same)?;
    // The first variants of a part that had none only write down what it does.
    put(
        &repo,
        &format!("{UI}/button.tsx"),
        &PILL.replace("Pill", "Button"),
    )?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), Vec::<String>::new(), "{}", ran.said);
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);
    Ok(())
}

#[test]
fn a_change_of_the_design_rules_needs_a_yes_to_that_text() -> Fine {
    let mut files = base_files();
    files.push(("DESIGN.md", "# Design\n\n- A page has one action.\n"));
    let repo = based("design-rules", &library(), &files)?;
    put(
        &repo,
        "DESIGN.md",
        "# Design\n\n* A page has\n  one action.\n",
    )?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);

    put(
        &repo,
        "DESIGN.md",
        "# Design\n\n- A page has two actions.\n",
    )?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), ["DESIGN.md design-rules"], "{}", ran.said);
    // #1416: the person is asked last.
    let told = ran.told();
    let ways = [
        "take the change of DESIGN.md back",
        "use a value that it already holds",
        "ask the person",
    ];
    let places: Vec<_> = ways.iter().filter_map(|way| told.find(way)).collect();
    assert!(places.len() == 3 && places.is_sorted(), "{}", ran.said);
    answer(&repo, records(&ran).first().ok_or("no record")?, 1)?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);

    put(&repo, "DESIGN.md", "# Design\n")?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Failure)), "{}", ran.said);
    fs::remove_file(repo.root.join("DESIGN.md"))?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran).len(), 1, "{}", ran.said);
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
        (
            "classed",
            "import { Component } from \"react\";\nexport class Classed extends Component {}\n",
            "Classed",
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
    let quiet = "export const SIZES = [1, 2];\nexport const Theme = { dark: true };\nexport type Shape = string;\nexport interface Row { id: string }\nexport function useRow() {\n  return 1;\n}\nexport class Store {\n  a = 1;\n}\nexport function Width(): number {\n  return 1;\n}\nexport const Height = (): number => 1;\nexport class Lost extends Error {}\nexport const Held = class {\n  a = 1;\n};\nexport { Button } from \"./button\";\n";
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
    let mut asked: Vec<String> = records(&ran)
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
    assert_eq!(records(&ran).len(), 1, "{}", ran.said);
    assert_eq!(records(&ran)[0]["act"], "design-part:Button");
    fs::remove_file(repo.root.join(UI).join("copy.tsx"))?;

    let spinner = format!("{UI}/spinner.tsx");
    repo.edit(&spinner, |text| text.replace("Spinner", "Loader"))?;
    let ran = check(&repo)?;
    let acts: Vec<String> = records(&ran)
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
    let acts: Vec<String> = records(&ran)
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
    assert_eq!(records(&ran).len(), 2, "{}", ran.said);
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
    let mut acts: Vec<String> = records(&ran)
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

#[test]
fn a_screen_field_that_cannot_be_read_is_refused_by_name() -> Fine {
    let folders = serde_json::json!({ "library": ["packages/shared/src/ui"] });
    let repo = screens::based("design-field", &folders, &[])?;
    let bad = serde_json::json!({ "library": "packages/shared/src/ui" });
    screens::put(&repo, "hard-eng.json", &screens::project(&bad))?;
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("screens"), "{said}");
    Ok(())
}

#[test]
fn a_dart_app_counts_the_job_in_its_answer_and_in_the_jobs_it_needs() -> Fine {
    let mut repo = ws::repo("design-dart-app", false)?;
    let sdk = repo.root.with_file_name("sdk");
    screens::put(&repo, "../sdk/version", "3.14.1")?;
    let clean = "echo '{\"version\":1,\"diagnostics\":[]}'\n";
    dart_sdk::dart(&sdk.join("bin/dart"), clean)?;
    let folder = sdk.join("bin");
    let bin = hard_eng::git::path_text(&folder)?;
    let path = format!("{bin}:/usr/bin:/bin");
    repo.root = repo.root.join("app");
    let button = "class PrimaryButton extends StatelessWidget {}\n";
    screens::put(&repo, "pubspec.yaml", "name: app\n")?;
    screens::put(
        &repo,
        "hard-eng.json",
        "{\"schema_version\":1,\"screens\":{\"library\":[\"lib/ui\"]}}\n",
    )?;
    screens::put(&repo, "lib/ui/button.dart", button)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "app"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let more = format!("{button}class PromoButton extends StatelessWidget {{}}\n");
    screens::put(&repo, "lib/ui/button.dart", &more)?;

    let packages =
        r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/"}]}"#;
    screens::put(&repo, ".dart_tool/package_config.json", packages)?;
    screens::put(&repo, "../.git/info/exclude", ".dart_tool/\n")?;

    let out = repo.run_with_env("check", &[("PATH", &path)])?;
    let said = text(&out.stderr) + &text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        said.contains("lib/ui/button.dart:2 design-part: new part PromoButton"),
        "{said}"
    );
    assert!(
        said.contains("5 passed here, 1 failed: design, 1 owed: dart-lines-covered"),
        "{said}"
    );
    assert!(!said.contains("hard-eng check: pass"), "{said}");
    assert!(repo.records(&["design"])?.contains_key("design"), "{said}");

    let out = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    let needed = text(&out.stdout);
    assert!(needed.contains("design"), "{needed}{}", text(&out.stderr));
    Ok(())
}

/// Commits the files of the work tree on a branch as one new commit, as a squash does.
fn land(repo: &Repo, branch: &str) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    let tree = git(&repo.root, &["write-tree"])?;
    let landed = format!("refs/remotes/origin/{branch}");
    let commit = git(
        &repo.root,
        &["commit-tree", &tree, "-p", &landed, "-m", "landed"],
    )?;
    git(&repo.root, &["update-ref", &landed, &commit])?;
    git(&repo.root, &["checkout", "-q", "-B", branch, &commit])?;
    Ok(())
}

#[test]
fn a_yes_given_in_a_task_counts_in_the_release_that_holds_the_landed_change() -> Fine {
    let pill = format!("{UI}/pill.tsx");
    let promo = format!("{UI}/promo.tsx");
    let mut files = base_files();
    files.push(("DESIGN.md", "# Design\n"));
    files.push(("packages/shared/src/ui/pill.tsx", PILL));
    let mut repo = based("design-release", &library(), &files)?;
    let mut named: Value = serde_json::from_str(&project(&library()))?;
    named["base_branch"] = json!("develop");
    put(&repo, "hard-eng.json", &named.to_string())?;
    commit(&mut repo)?;
    let start = repo.base.clone();
    git(
        &repo.root,
        &["update-ref", "refs/remotes/origin/develop", &start],
    )?;

    // Two tasks land, and each has its yes.
    put(&repo, "DESIGN.md", "# Design\n\n- One action.\n")?;
    put(&repo, &promo, &SPINNER.replace("Spinner", "Promo"))?;
    let danger = PILL.replace("ghost: \"b\"", "ghost: \"b\", danger: \"d\"");
    put(&repo, &pill, &danger)?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran).len(), 3, "{}", ran.said);
    for asked in records(&ran) {
        answer(&repo, &asked, 1)?;
    }
    land(&repo, "develop")?;
    git(&repo.root, &["checkout", "-q", "-b", "task/wide"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let wide = danger.replace("size: {", "wide: { true: \"w\" }, size: {");
    put(&repo, &pill, &wide)?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Pill wide=true"], "{}", ran.said);
    answer(&repo, &records(&ran)[0], 1)?;
    land(&repo, "develop")?;

    repo.base.clone_from(&start);
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);

    // A yes to a text that did not land counts for its own branch only.
    git(&repo.root, &["checkout", "-q", "-b", "task/two"])?;
    put(&repo, "DESIGN.md", "# Design\n\n- Two actions.\n")?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), ["DESIGN.md design-rules"], "{}", ran.said);
    answer(&repo, &records(&ran)[0], 1)?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);
    git(&repo.root, &["checkout", "-q", "-b", "release/next"])?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), ["DESIGN.md design-rules"], "{}", ran.said);

    // A request cannot name its own branch as the one that the tasks land on.
    let own = "refs/remotes/origin/release/next";
    git(&repo.root, &["update-ref", own, "HEAD"])?;
    let mut renamed = named.clone();
    renamed["base_branch"] = json!("release/next");
    put(&repo, "hard-eng.json", &renamed.to_string())?;
    land(&repo, "release/next")?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), ["DESIGN.md design-rules"], "{}", ran.said);
    put(&repo, "hard-eng.json", &named.to_string())?;

    // A change that landed with no yes is still asked for, and only that one.
    put(&repo, "DESIGN.md", "# Design\n\n- One action.\n")?;
    put(
        &repo,
        &format!("{UI}/chip.tsx"),
        &SPINNER.replace("Spinner", "Chip"),
    )?;
    land(&repo, "develop")?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Chip"], "{}", ran.said);

    // Only a yes to the printed question counts, and a no in the release stands.
    let printed = records(&ran).pop().ok_or("no record")?;
    let mut other = printed.clone();
    other["scope"] = json!("branch task/chip");
    let own = other.clone();
    other["question"] = json!("Go on with the task?");
    answer(&repo, &other, 1)?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Chip"], "{}", ran.said);
    answer(&repo, &own, 1)?;
    let ran = check(&repo)?;
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);
    let (chip, moved) = (format!("{UI}/chip.tsx"), format!("{UI}/other/chip.tsx"));
    fs::create_dir_all(repo.root.join(UI).join("other"))?;
    fs::rename(repo.root.join(&chip), repo.root.join(&moved))?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Chip"], "{}", ran.said);
    fs::rename(repo.root.join(&moved), repo.root.join(&chip))?;
    answer(&repo, &printed, 2)?;
    let ran = check(&repo)?;
    assert!(ran.told().contains("said no"), "{}", ran.said);

    // The same holds for each of the variants that came from more than one task.
    fs::remove_file(repo.root.join(&chip))?;
    let tall = wide.replace("wide: {", "tall: { true: \"t\" }, wide: {");
    put(&repo, &pill, &tall)?;
    land(&repo, "develop")?;
    let mut other = printed;
    other["act"] = json!("design-part:Pill tall=true");
    other["scope"] = json!("branch task/tall");
    other["question"] = json!("Go on with the task?");
    answer(&repo, &other, 1)?;
    let ran = check(&repo)?;
    let whole = "design-part:Pill look=danger tall=true wide=true";
    assert_eq!(acts(&ran), [whole], "{}", ran.said);
    Ok(())
}

#[test]
fn a_redesign_asks_one_question_for_its_parts_and_another_for_the_rules() -> Fine {
    let mut files = base_files();
    files.push(("DESIGN.md", "# Design\n"));
    let mut named: Value = serde_json::from_str(&project(&library()))?;
    named["base_branch"] = json!("develop");
    let named = named.to_string();
    files.push(("hard-eng.json", &named));
    let repo = based("design-many", &library(), &files)?;
    let part = |number: usize| -> Fine {
        let source = SPINNER.replace("Spinner", &format!("Promo{number}"));
        put(&repo, &format!("{UI}/promo{number}.tsx"), &source)
    };
    for number in 0..8 {
        part(number)?;
    }
    let ran = check(&repo)?;
    assert_eq!(acts(&ran).len(), 8, "{}", ran.said);
    let first = records(&ran);
    let refused = first
        .iter()
        .find(|one| one["act"] == "design-part:Promo0")
        .ok_or("no question for one part")?;
    answer(&repo, refused, 2)?;

    // A part with its own no stays out of the question for all.
    part(8)?;
    fs::remove_file(repo.root.join(UI).join("spinner.tsx"))?;
    put(&repo, "DESIGN.md", "# Design\n\n- One action.\n")?;
    let ran = check(&repo)?;
    let one = format!("{UI}/promo0.tsx:1 design-part");
    let rules = "DESIGN.md design-rules".to_owned();
    assert_eq!(ran.found().len(), 3, "{}", ran.said);
    assert!(ran.found().contains(&one), "{}", ran.said);
    let asked = records(&ran);
    assert_eq!(asked.len(), 2, "{}", ran.said);
    let many = asked
        .iter()
        .find(|one| one["act"] == "design-library")
        .ok_or("no question for all")?;
    let question = many["question"].as_str().unwrap_or_default();
    assert!(
        question.contains("8 new parts") && question.contains("1 removed parts"),
        "{question}"
    );
    answer(&repo, many, 2)?;
    let ran = check(&repo)?;
    assert!(ran.told().contains("said no"), "{}", ran.said);
    let left = records(&ran);
    assert_eq!(left.len(), 1, "{}", ran.said);
    let mut other = many.clone();
    other["question"] = json!("Go on with the task?");
    answer(&repo, &other, 1)?;
    let ran = check(&repo)?;
    assert_eq!(records(&ran).len(), 2, "{}", ran.said);

    // The yes holds for a later part of the branch, and not for the rules or another branch.
    answer(&repo, many, 1)?;
    part(9)?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), [rules.clone(), one], "{}", ran.said);
    git(&repo.root, &["checkout", "-q", "-b", "task/other"])?;
    let ran = check(&repo)?;
    assert_eq!(ran.found().len(), 2, "{}", ran.said);

    // In a release the yes holds for the parts that landed.
    let start = "refs/remotes/origin/develop";
    git(&repo.root, &["update-ref", start, &repo.base])?;
    land(&repo, "develop")?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), [rules], "{}", ran.said);
    Ok(())
}

#[test]
fn a_part_of_a_file_outside_that_the_library_hands_on_is_a_part_too() -> Fine {
    let mut files = base_files();
    files.push((
        "packages/shared/src/ui/index.ts",
        "export * from \"../outside\";\n",
    ));
    files.push(("packages/shared/src/outside.tsx", BUTTON));
    let repo = based("design-outside", &library(), &files)?;
    let more = SPINNER.replace("Spinner", "Handed");
    repo.append("packages/shared/src/outside.tsx", &more)?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Handed"], "{}", ran.said);

    // A folder that holds nothing yet is a change of the library too.
    let repo = based("design-empty", &library(), &base_files())?;
    let folders = json!({"library": [UI, "packages/shared/src/kit"]});
    put(&repo, "hard-eng.json", &project(&folders))?;
    let ran = check(&repo)?;
    assert_eq!(
        acts(&ran),
        ["design-part:packages/shared/src/kit"],
        "{}",
        ran.said
    );
    Ok(())
}
