//! What one yes of the person covers, and what still needs one.
mod answers;
mod scratch;
mod screens;
mod ws;

use answers::{acts, answer, land, records};
use hard_eng::record::Outcome;
use screens::{Fine, Ran, based, check, project, put};
use serde_json::{Value, json};
use std::fs;
use ws::{Repo, git};

const UI: &str = "packages/shared/src/ui";
const BUTTON: &str = "export function Button() {\n  return null;\n}\n";
const START: &str = "refs/remotes/origin/develop";

fn library() -> Value {
    json!({ "library": [UI] })
}

fn part(name: &str) -> String {
    BUTTON.replace("Button", name)
}

fn passes(ran: &Ran) {
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);
}

/// The only question that the job prints.
fn question(ran: &Ran) -> Result<Value, Box<dyn std::error::Error>> {
    let mut all = records(ran);
    assert_eq!(all.len(), 1, "{}", ran.said);
    Ok(all.pop().ok_or("no question")?)
}

fn words(record: &Value) -> &str {
    record["question"].as_str().unwrap_or_default()
}

/// A project whose tasks land on `develop`, with one button and these files.
fn tasks(name: &str, more: &[(&str, &str)]) -> Result<Repo, Box<dyn std::error::Error>> {
    let mut named: Value = serde_json::from_str(&project(&library()))?;
    named["base_branch"] = json!("develop");
    let named = named.to_string();
    let button = format!("{UI}/button.tsx");
    let files = [(button.as_str(), BUTTON), ("hard-eng.json", &named)];
    let repo = based(name, &library(), &[&files[..], more].concat())?;
    git(&repo.root, &["update-ref", START, &repo.base])?;
    Ok(repo)
}

/// A new branch from the base of the project.
fn task(repo: &Repo, name: &str) -> Fine {
    git(
        &repo.root,
        &["checkout", "-q", "-f", "-b", name, &repo.base],
    )?;
    git(&repo.root, &["clean", "-fdq", UI])?;
    Ok(())
}

#[test]
fn a_project_that_names_its_library_for_the_first_time_is_asked_for_the_folder_only() -> Fine {
    let [one, two] = ["one", "two"].map(|name| format!("{UI}/{name}.tsx"));
    let files = [
        (one.as_str(), &*part("One")),
        (two.as_str(), &*part("Two")),
        (&*format!("{UI}/button.tsx"), BUTTON),
    ];
    let repo = based("yes-first", &json!({}), &files)?;
    put(&repo, "hard-eng.json", &project(&library()))?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), [format!("design-part:{UI}")], "{}", ran.said);
    // A part that is really new, and one that goes, are told beside the folder.
    put(&repo, &format!("{UI}/promo.tsx"), &part("Promo"))?;
    fs::remove_file(repo.root.join(&two))?;
    let ran = check(&repo)?;
    let folder = format!("design-part:{UI}");
    let promo = "design-part:Promo".to_owned();
    assert_eq!(acts(&ran), [folder, promo], "{}", ran.said);
    Ok(())
}

#[test]
fn one_component_gets_one_question_and_a_second_name_for_a_part_gets_none() -> Fine {
    let repo = tasks("yes-component", &[])?;
    let card = format!("{UI}/card");
    for piece in ["card", "card-title", "card-header"] {
        let file = format!("{card}/{piece}.svelte");
        put(&repo, &file, "<div><slot /></div>\n")?;
    }
    let index = "import Root from \"./card.svelte\";\nimport Title from \"./card-title.svelte\";\nexport { Root, Root as Card, Title, Title as CardTitle };\nexport { default as Header } from \"./card-header.svelte\";\n";
    put(&repo, &format!("{card}/index.ts"), index)?;
    let dialog = ["Dialog", "DialogTitle", "DialogClose"].map(part).concat();
    put(&repo, &format!("{UI}/dialog.tsx"), &dialog)?;
    let ran = check(&repo)?;
    let wanted = ["design-part:Card", "design-part:Dialog"];
    assert_eq!(acts(&ran), wanted, "{}", ran.said);
    let asked = records(&ran);
    let all = format!("Card ({card}) with CardHeader, CardTitle to the design library");
    assert!(words(&asked[0]).contains(&all), "{}", ran.said);
    for one in &asked {
        answer(&repo, one, 1)?;
    }
    passes(&check(&repo)?);

    // A later piece of a folder is named by its own file.
    let footer = format!("{card}/card-footer.svelte");
    put(&repo, &footer, "<div><slot /></div>\n")?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [format!("{footer} design-part")],
        "{}",
        ran.said
    );
    fs::remove_file(repo.root.join(&footer))?;

    // A later piece has its own question, and a piece that goes is a change too.
    let more = dialog.clone() + &part("DialogFooter");
    put(&repo, &format!("{UI}/dialog.tsx"), &more)?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:DialogFooter"], "{}", ran.said);
    answer(&repo, &question(&ran)?, 1)?;
    passes(&check(&repo)?);

    // The release holds the pieces of both answers.
    land(&repo, "develop")?;
    passes(&check(&repo)?);
    let mut repo = repo;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    git(&repo.root, &["checkout", "-q", "-b", "task/less"])?;
    fs::remove_dir_all(repo.root.join(&card))?;
    let ran = check(&repo)?;
    let gone = format!("Remove the part Card ({card}) with CardHeader, CardTitle from");
    assert!(words(&question(&ran)?).starts_with(&gone), "{}", ran.said);
    Ok(())
}

#[test]
fn a_component_with_very_many_pieces_can_be_asked_for_and_each_other_piece_is_new() -> Fine {
    let repo = tasks("yes-long", &[])?;
    let pieces: Vec<String> = (0..40).map(|at| format!("SidebarPiece{at}")).collect();
    let file = format!("{UI}/sidebar.tsx");
    let all: String = pieces.iter().map(|name| part(name)).collect();
    put(&repo, &file, &all)?;
    let asked = question(&check(&repo)?)?;
    assert!(words(&asked).contains(" more ["), "{asked}");
    answer(&repo, &asked, 1)?;
    passes(&check(&repo)?);
    put(&repo, &file, &(all + &part("SidebarOther")))?;
    let ran = check(&repo)?;
    assert!(ran.told().contains("SidebarOther"), "{}", ran.said);
    Ok(())
}

#[test]
fn the_newest_answer_of_all_tasks_counts_in_a_release() -> Fine {
    let repo = tasks("yes-newest", &[])?;
    let promo = format!("{UI}/promo.tsx");
    let ask = |name: &str, number: u8| -> Fine {
        task(&repo, name)?;
        put(&repo, &promo, &part("Promo"))?;
        answer(&repo, &question(&check(&repo)?)?, number)
    };
    ask("task/one", 1)?;
    ask("task/two", 2)?;
    land(&repo, "develop")?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Promo"], "{}", ran.said);
    ask("task/three", 1)?;
    git(&repo.root, &["checkout", "-q", "-f", "develop"])?;
    passes(&check(&repo)?);
    Ok(())
}

#[test]
fn a_yes_is_for_the_file_that_the_question_names() -> Fine {
    let repo = tasks("yes-file", &[])?;
    let [one, two] = ["promo", "forms/promo"].map(|name| format!("{UI}/{name}.tsx"));
    put(&repo, &one, &part("Promo"))?;
    answer(&repo, &question(&check(&repo)?)?, 1)?;
    passes(&check(&repo)?);
    // A second part of that name has its own question, and the first one keeps its yes.
    put(&repo, &two, &part("Promo"))?;
    let ran = check(&repo)?;
    let second = question(&ran)?;
    assert!(
        words(&second).contains(&format!("({UI}/forms)")),
        "{}",
        ran.said
    );
    answer(&repo, &second, 1)?;
    passes(&check(&repo)?);
    // The same branch can move its part.
    fs::remove_file(repo.root.join(&one))?;
    fs::rename(repo.root.join(&two), repo.root.join(UI).join("moved.tsx"))?;
    passes(&check(&repo)?);

    // Another task lands a part of that name in another file.
    task(&repo, "task/other")?;
    put(&repo, &format!("{UI}/other.tsx"), &part("Promo"))?;
    land(&repo, "develop")?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Promo"], "{}", ran.said);
    Ok(())
}

#[test]
fn a_question_with_a_sentence_of_the_agent_gives_no_yes() -> Fine {
    let repo = tasks("yes-words", &[])?;
    put(&repo, &format!("{UI}/promo.tsx"), &part("Promo"))?;
    let printed = question(&check(&repo)?)?;
    let file = format!("({UI}/promo.tsx)");
    let texts = [
        "Add the new part Promo (a file of a test only). Nothing on any screen changes.".to_owned(),
        words(&printed).replace(&file, &format!("{file}, which no screen shows,")),
        words(&printed)
            .split(" The closest")
            .next()
            .unwrap_or_default()
            .to_owned()
            + " Nothing changes.",
        words(&printed).to_owned() + " Nothing changes.",
        words(&printed).replace(&file, "(a file of a test only, no screen shows it)"),
        words(&printed).replace(&file, &format!("({UI}/a file of a test.tsx)")),
        words(&printed).replace(&file, "(packages/other/promo.tsx)"),
    ];
    for text in texts {
        let mut other = printed.clone();
        other["question"] = json!(text);
        answer(&repo, &other, 1)?;
        let ran = check(&repo)?;
        assert_eq!(acts(&ran), ["design-part:Promo"], "{text} {}", ran.said);
    }
    // The closest part can be another one by now.
    answer(&repo, &printed, 1)?;
    repo.append(&format!("{UI}/button.tsx"), "/** Another use. */\n")?;
    passes(&check(&repo)?);
    Ok(())
}

#[test]
fn the_rules_pass_only_over_a_line_of_changes_with_a_yes_each() -> Fine {
    let text = |line: &str| format!("# Design\n\n- One action.\n{line}");
    let mut repo = tasks("yes-rules", &[("DESIGN.md", &text(""))])?;
    let start = repo.base.clone();
    put(&repo, "DESIGN.md", &text("- Any colour.\n"))?;
    let first = question(&check(&repo)?)?;
    land(&repo, "develop")?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    git(&repo.root, &["checkout", "-q", "-b", "task/title"])?;
    put(
        &repo,
        "DESIGN.md",
        &text("- Any colour.\n- A title is short.\n"),
    )?;
    answer(&repo, &question(&check(&repo)?)?, 1)?;
    passes(&check(&repo)?);
    // Another line break is the same text.
    put(
        &repo,
        "DESIGN.md",
        &text("- Any\n  colour.\n- A title is short.\n"),
    )?;
    passes(&check(&repo)?);
    land(&repo, "develop")?;
    repo.base = start;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), ["DESIGN.md design-rules"], "{}", ran.said);
    answer(&repo, &first, 1)?;
    passes(&check(&repo)?);
    // A later no to the same step takes its yes back.
    git(&repo.root, &["branch", "-q", "task/no", &repo.base])?;
    git(&repo.root, &["checkout", "-q", "task/no"])?;
    put(&repo, "DESIGN.md", &text("- Any colour.\n"))?;
    answer(&repo, &question(&check(&repo)?)?, 2)?;
    git(&repo.root, &["checkout", "-q", "-f", "develop"])?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), ["DESIGN.md design-rules"], "{}", ran.said);
    Ok(())
}

#[test]
fn a_link_to_the_design_rules_is_followed() -> Fine {
    let repo = tasks("yes-link", &[("docs/DESIGN.md", "# Design\n")])?;
    let mut repo = repo;
    std::os::unix::fs::symlink("docs/DESIGN.md", repo.root.join("DESIGN.md"))?;
    screens::commit(&mut repo)?;
    put(&repo, "notes.txt", "a\n")?;
    passes(&check(&repo)?);
    put(&repo, "docs/DESIGN.md", "# Design\n\n- Any colour.\n")?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), ["DESIGN.md design-rules"], "{}", ran.said);
    Ok(())
}

#[test]
fn an_answer_without_a_branch_is_for_these_files_and_goes_with_them() -> Fine {
    let repo = tasks("yes-detached", &[])?;
    git(&repo.root, &["checkout", "-q", "--detach"])?;
    let promo = format!("{UI}/promo.tsx");
    put(&repo, &promo, &part("Promo"))?;
    answer(&repo, &question(&check(&repo)?)?, 1)?;
    passes(&check(&repo)?);
    git(&repo.root, &["checkout", "-q", "-b", "feature/promo"])?;
    passes(&check(&repo)?);
    git(&repo.root, &["checkout", "-q", "--detach"])?;
    put(&repo, &promo, &part("Promo").replace("null", "1"))?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Promo"], "{}", ran.said);
    Ok(())
}

#[test]
fn free_words_in_the_place_of_a_removal_or_a_variant_give_no_yes() -> Fine {
    let pill = format!("{UI}/pill.tsx");
    let list = |more: &str| {
        let list = format!("{{ variants: {{ size: {{ sm: \"a\"{more} }} }} }}");
        format!(
            "import {{ cva }} from \"./cva\";\nconst pillVariants = cva(\"\", {list});\n{}",
            part("Pill")
        )
    };
    let repo = tasks("yes-place", &[(&pill, &list(""))])?;
    let refused = |act: &str| -> Fine {
        let mut record = question(&check(&repo)?)?;
        let told = words(&record).replace(&format!("({pill})"), "(a copy, nothing is lost)");
        assert_ne!(told, words(&record));
        record["question"] = json!(told);
        answer(&repo, &record, 1)?;
        let ran = check(&repo)?;
        assert_eq!(acts(&ran), [act], "{}", ran.said);
        Ok(())
    };
    put(&repo, &pill, &list(", lg: \"b\""))?;
    refused("design-part:Pill size=lg")?;
    fs::remove_file(repo.root.join(&pill))?;
    refused("design-part:Pill")
}

#[test]
fn a_yes_for_one_language_is_none_for_another() -> Fine {
    let repo = tasks("yes-language", &[])?;
    let widget = "class Promo extends StatelessWidget {\n  const Promo({super.key});\n}\n";
    put(&repo, &format!("{UI}/promo.dart"), widget)?;
    answer(&repo, &question(&check(&repo)?)?, 1)?;
    passes(&check(&repo)?);
    put(&repo, &format!("{UI}/promo.tsx"), &part("Promo"))?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Promo"], "{}", ran.said);
    Ok(())
}

#[test]
fn a_name_of_an_index_is_dropped_only_when_its_file_gives_the_part() -> Fine {
    let repo = tasks("yes-index", &[])?;
    let given = [
        (
            "one.ts",
            "export default styled.div`color: red;`;\n",
            "default",
        ),
        (
            "two.tsx",
            "export function two() {\n  return null;\n}\n",
            "two",
        ),
        ("three.figma.tsx", &part("Three"), "Three"),
        ("four.tsx", "export default memo(() => null);\n", "default"),
        (
            "five.tsx",
            "const Five = () => null;\nexport { Five as default };\n",
            "default",
        ),
        ("six/index.ts", "export * from \"./six\";\n", "Six"),
        ("six/six.tsx", &part("Six"), ""),
    ];
    let mut index = String::from("import * as Four from \"./four\";\nexport { Four as Fourth };\n");
    for (file, body, name) in given {
        put(&repo, &format!("{UI}/kit/{file}"), body)?;
        let (from, _) = file.rsplit_once('.').ok_or("no ending")?;
        let from = from.trim_end_matches("/index");
        if !name.is_empty() {
            let shown = format!("My{}", from.get(..2).ok_or("no name")?);
            index += &format!("export {{ {name} as {shown} }} from \"./{from}\";\n");
        }
    }
    put(&repo, &format!("{UI}/kit/index.ts"), &index)?;
    let asked = question(&check(&repo)?)?;
    let named = words(&asked);
    for name in ["Myon", "Mytw", "Myth", "Four", "Five", "Six"] {
        assert!(named.contains(name), "{name}: {named}");
    }
    for name in ["Myfo", "Myfi", "Mysi", "Fourth"] {
        assert!(!named.contains(name), "{name}: {named}");
    }
    Ok(())
}

#[test]
fn an_object_of_parts_is_a_part_and_a_value_or_a_helper_is_none() -> Fine {
    let repo = tasks("yes-object", &[])?;
    let tile =
        "function Root() {\n  return null;\n}\nexport const Tile = { Root, Body: () => null };\n";
    put(&repo, &format!("{UI}/tile.tsx"), tile)?;
    let values = "export const CARD_SIZES = Object.keys({ sm: 1 });\nexport const CardSchema = z.object({});\nexport const Sizes = { Small: 1, Large: \"b\" };\nexport const LIST = make();\nexport const Preset = Object.assign({}, { Small: 1 });\n";
    put(&repo, &format!("{UI}/values.tsx"), values)?;
    let helpers = [
        "button.cy.tsx",
        "button.figma.tsx",
        "__fixtures__/list.tsx",
        "test-utils.tsx",
    ];
    for (at, file) in helpers.iter().enumerate() {
        put(
            &repo,
            &format!("{UI}/{file}"),
            &part(&format!("Helper{at}")),
        )?;
    }
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Tile"], "{}", ran.said);
    for tile in [
        "const Root = forwardRef(() => null);\nexport const Tile = Object.assign(Root, { Body });\n",
        "export const Tile = Object.assign(() => null, { Body: () => null });\n",
    ] {
        put(&repo, &format!("{UI}/tile.tsx"), tile)?;
        let ran = check(&repo)?;
        assert_eq!(acts(&ran), ["design-part:Tile"], "{tile} {}", ran.said);
    }
    Ok(())
}

#[test]
fn each_list_of_variants_is_compared_with_its_own_also_after_a_move() -> Fine {
    let kit = |pill: &str| {
        format!(
            "import {{ cva }} from \"./cva\";\nconst buttonVariants = cva(\"\", {{ variants: {{ size: {{ sm: \"a\", lg: \"b\" }} }} }});\nconst pillVariants = cva(\"\", {{ variants: {{ size: {{ sm: \"a\"{pill} }} }} }});\n{}{}",
            part("Action"),
            part("Pill")
        )
    };
    let file = format!("{UI}/kit.tsx");
    let repo = tasks("yes-lists", &[(&file, &kit(""))])?;
    // The first list of a part is what it does already, also beside a like list of another part.
    let first = "import { cva } from \"./cva\";\nconst buttonVariants = cva(\"\", { variants: { size: { sm: \"a\", xl: \"b\" } } });\n";
    let button = format!("{UI}/button.tsx");
    put(&repo, &button, &(first.to_owned() + BUTTON))?;
    passes(&check(&repo)?);
    put(&repo, &button, BUTTON)?;
    put(&repo, &file, &kit(", lg: \"z\""))?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Pill size=lg"], "{}", ran.said);

    // The lists move to a file with no part, and one of them gains a variant.
    let moved = kit(", xl: \"z\"").replace("const ", "export const ");
    let (lists, _) = moved.split_once("export function").ok_or("no part")?;
    put(&repo, &format!("{UI}/kit-variants.ts"), lists)?;
    put(&repo, &file, &(part("Action") + &part("Pill")))?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), ["design-part:Pill size=xl"], "{}", ran.said);
    Ok(())
}

#[test]
fn a_comment_with_a_sign_that_nobody_sees_still_gives_a_question() -> Fine {
    let odd = format!(
        "/** The main\taction \u{1f469}\u{200d}\u{1f4bb}. */\n{}",
        part("Promoted")
    );
    let repo = tasks("yes-signs", &[(&*format!("{UI}/promoted.tsx"), &odd)])?;
    put(&repo, &format!("{UI}/promo.tsx"), &part("Promo"))?;
    let asked = question(&check(&repo)?)?;
    assert!(words(&asked).contains("The main action"), "{asked}");
    answer(&repo, &asked, 1)?;
    passes(&check(&repo)?);
    Ok(())
}

#[test]
fn a_page_folder_that_leaves_the_settings_needs_a_yes() -> Fine {
    let app = "packages/app-one/src/app";
    let both = json!({ "pages": [app], "library": [UI] });
    let button = format!("{UI}/button.tsx");
    let repo = based("yes-pages", &both, &[(&button, BUTTON)])?;
    put(&repo, "hard-eng.json", &project(&library()))?;
    let ran = check(&repo)?;
    assert_eq!(acts(&ran), [format!("design-pages:{app}")], "{}", ran.said);
    answer(&repo, &question(&ran)?, 1)?;
    passes(&check(&repo)?);
    // A second folder ends no check of the first one, and a renamed folder is still judged.
    let screens = "packages/app-one/src/screens";
    let moved = json!({ "pages": [screens], "library": [UI] });
    put(&repo, "hard-eng.json", &project(&moved))?;
    git(&repo.root, &["checkout", "-q", "-b", "task/moved"])?;
    let page = format!("{app}/page.tsx");
    put(&repo, &page, "export const page = 1;\n")?;
    let ran = check(&repo)?;
    let asked = [format!("design-pages:{app}")];
    assert_eq!(acts(&ran), asked, "{}", ran.said);
    fs::remove_file(repo.root.join(&page))?;
    put(
        &repo,
        &format!("{screens}/page.tsx"),
        "export const page = 1;\n",
    )?;
    assert_eq!(acts(&check(&repo)?), Vec::<String>::new());
    Ok(())
}

#[test]
fn a_long_list_of_new_variants_can_be_asked_for() -> Fine {
    let file = format!("{UI}/kit.tsx");
    let kit = |count: usize| {
        let more: String = (0..count).map(|at| format!(", tone{at}: \"z\"")).collect();
        format!(
            "import {{ cva }} from \"./cva\";\nconst pillVariants = cva(\"\", {{ variants: {{ look: {{ plain: \"a\"{more} }} }} }});\n{}",
            part("Pill")
        )
    };
    let repo = tasks("yes-long-list", &[(&file, &kit(0))])?;
    put(&repo, &file, &kit(60))?;
    let asked = question(&check(&repo)?)?;
    assert!(words(&asked).contains(" more ["), "{asked}");
    answer(&repo, &asked, 1)?;
    passes(&check(&repo)?);
    put(&repo, &file, &kit(61))?;
    let ran = check(&repo)?;
    assert_eq!(ran.found().len(), 1, "{}", ran.said);
    Ok(())
}
