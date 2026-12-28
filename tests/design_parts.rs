mod answers;
mod dart_sdk;
mod scratch;
mod screens;
mod ws;

use answers::{answer, land, records};
use hard_eng::record::Outcome;
use screens::{Fine, Ran, based, check, check_with, commit, project, put};
use serde_json::{Value, json};
use std::fs;
use ws::{Repo, git, text};

const UI: &str = "packages/shared/src/ui";
const HOME: &str = "packages/app-one/src/home.tsx";
const BUTTON: &str = "/** The one button. */\nexport function Button() {\n  return null;\n}\n";
const SPINNER: &str = "export function Spinner() {\n  return null;\n}\n";

fn library() -> serde_json::Value {
    json!({"library": [UI]})
}

fn base_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("packages/shared/src/ui/button.tsx", BUTTON),
        ("packages/shared/src/ui/spinner.tsx", SPINNER),
        (HOME, "export const Home = () => <Button />;\n"),
    ]
}

fn part(name: &str) -> String {
    format!("export function {name}() {{\n  return null;\n}}\n")
}

/// The new parts that no screen uses yet, and the new variants, as the job names them.
fn fresh(ran: &Ran) -> Vec<String> {
    let told = ran.said.lines().filter(|line| line.ends_with(" (design)"));
    let names = told.filter_map(|line| {
        if let Some((_, rest)) = line.split_once("no screen uses the new part ") {
            return Some(rest.split_once(". ")?.0.to_owned());
        }
        let (names, rest) = line.split_once("new variant ")?.1.split_once(" of ")?;
        Some(format!("{} {names}", rest.split_once(": ")?.0))
    });
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

fn passes(ran: &Ran) {
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);
}

/// A new part with this comment above it, on a screen.
fn promo(repo: &Repo, comment: &str) -> Result<Ran, Box<dyn std::error::Error>> {
    let text = format!("{comment}{}", part("PromoSpinner"));
    put(repo, &format!("{UI}/promo.tsx"), &text)?;
    check(repo)
}

const EXACT: &str =
    "it turns without an end, and the promotion shows how many seconds of the offer are left.";

#[test]
fn a_new_part_beside_a_close_one_says_what_that_one_cannot_do() -> Fine {
    let repo = based("design-new-part", &library(), &base_files())?;
    put(&repo, HOME, "export const Home = () => <PromoSpinner />;\n")?;
    let ran = promo(&repo, "")?;
    let found = [format!("{UI}/promo.tsx:1 design-part")];
    assert_eq!(ran.found(), found, "{}", ran.said);
    let told = ran.told();
    let near = "Close are: Spinner (packages/shared/src/ui/spinner.tsx)";
    assert!(
        told.contains("`Not Spinner: ") && told.contains(near),
        "{told}"
    );
    // The person is asked nothing, and a CI run judges it too.
    assert!(records(&ran).is_empty(), "{told}");
    let ran = check_with(&repo, &[("CI", "true")])?;
    assert_eq!(ran.found(), found, "{}", ran.said);

    for (lazy, why) in [
        ("it did not fit.", "is too short"),
        (
            "the existing part does not support what we need here for this screen, so a new one is better.",
            "holds only words that fit each part",
        ),
        (
            "Spinner is not the right PromoSpinner and the Spinner would not work for a PromoSpinner.",
            "holds only words that fit each part",
        ),
        (
            "We wanted a cleaner, simpler, nicer and prettier approach here today.",
            "holds only words that fit each part",
        ),
    ] {
        let ran = promo(&repo, &format!("// Not Spinner: {lazy}\n"))?;
        assert!(
            ran.found().len() == 1 && ran.told().contains(why),
            "{lazy} {}",
            ran.said
        );
    }
    for exact in [
        format!("// Not Spinner: {EXACT}\n"),
        format!("// Not `Spinner`: {EXACT}\n"),
        format!("// Not <Spinner> - {EXACT}\n"),
        "// Not Spinner: it has no loading state.\n".to_owned(),
    ] {
        passes(&promo(&repo, &exact)?);
    }
    let (first, rest) = EXACT.split_once(", ").ok_or("one part only")?;
    passes(&promo(
        &repo,
        &format!("/**\n * Counts an offer down.\n * Not Spinner: {first}\n *   {rest}\n */\n"),
    )?);
    // A sentence in the code is none.
    let ran = promo(
        &repo,
        &format!("export const why = \"Not Spinner: {EXACT}\";\n"),
    )?;
    assert!(ran.told().contains("Close are: Spinner"), "{}", ran.said);

    // Nothing is close to a part with another job. The same sentence shows nothing for two parts.
    fs::remove_file(repo.root.join(UI).join("promo.tsx"))?;
    put(
        &repo,
        HOME,
        "export const Home = () => <>{Chart}<IconButton /><LinkButton /></>;\n",
    )?;
    put(&repo, &format!("{UI}/chart.tsx"), &part("Chart"))?;
    passes(&check(&repo)?);
    // A part that draws the close one, and one that was cut out of it, are no second version.
    let spinner = format!("{UI}/spinner.tsx");
    let cut = "export function Spinner() {\n  return <TinySpinner />;\n}\n";
    put(&repo, &spinner, cut)?;
    put(&repo, &format!("{UI}/tiny.tsx"), &part("TinySpinner"))?;
    let drawn = "export function RowSpinner() {\n  return <Spinner />;\n}\n";
    put(&repo, &format!("{UI}/row.tsx"), drawn)?;
    let home = "export const Home = () => <><Chart /><RowSpinner /></>;\n";
    put(&repo, HOME, home)?;
    passes(&check(&repo)?);
    for gone in ["tiny.tsx", "row.tsx"] {
        fs::remove_file(repo.root.join(UI).join(gone))?;
    }
    put(&repo, &spinner, SPINNER)?;
    put(
        &repo,
        HOME,
        "export const Home = () => <>{Chart}<IconButton /><LinkButton /></>;\n",
    )?;
    let same = "// Not Button: it has a text and no place for a picture beside the arrow keys.\n";
    put(
        &repo,
        &format!("{UI}/icon-button.tsx"),
        &(same.to_owned() + &part("IconButton")),
    )?;
    passes(&check(&repo)?);
    put(
        &repo,
        &format!("{UI}/link-button.tsx"),
        &(same.to_owned() + &part("LinkButton")),
    )?;
    let ran = check(&repo)?;
    assert!(
        ran.found().len() == 1 && ran.told().contains("is the same as the one for Button"),
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_row_of_a_list_is_not_held_against_the_row_of_a_table() -> Fine {
    let mut files = base_files();
    let row = format!("{UI}/table-row.tsx");
    let table = "export function TableRow(props: object) {\n  return <tr className=\"line\" {...props} />;\n}\n";
    files.push((&row, table));
    let repo = based("design-table-row", &library(), &files)?;
    put(&repo, HOME, "export const Home = () => <AskRow />;\n")?;
    let ask = format!("{UI}/ask-row.tsx");
    let drawn = |tag: &str| {
        format!("export const AskRow = () => <{tag}>A question and its answer</{tag}>;\n")
    };
    put(&repo, &ask, &drawn("div"))?;
    passes(&check(&repo)?);
    put(&repo, &ask, &drawn("tr"))?;
    let ran = check(&repo)?;
    assert!(ran.told().contains("Close are: TableRow"), "{}", ran.said);
    Ok(())
}

#[test]
fn a_last_word_that_many_parts_share_is_no_like_job_without_like_code() -> Fine {
    let row = |name: &str, inside: &str| {
        format!(
            "export function {name}() {{\n  return <div className=\"row\">{inside}</div>;\n}}\n"
        )
    };
    let toggle = row(
        "ToggleRow",
        "<label>On<input type=\"checkbox\" role=\"switch\" /></label>",
    );
    let price = row("PriceRow", "<b>12</b><i>a month</i><s>14</s>");
    let person = row(
        "PersonRow",
        "<img alt=\"\" src=\"/me.png\" /><h3>Her name</h3>",
    );
    let paths = ["toggle", "price", "person"].map(|name| format!("{UI}/{name}-row.tsx"));
    for (count, wanted) in [(2, true), (3, false)] {
        let mut files = base_files();
        let all = paths.iter().zip([&toggle, &price, &person]);
        files.extend(
            all.take(count)
                .map(|(path, text)| (path.as_str(), text.as_str())),
        );
        let repo = based(&format!("design-kind-{count}"), &library(), &files)?;
        put(&repo, HOME, "export const Home = () => <AskRow />;\n")?;
        let ask = format!("{UI}/ask-row.tsx");
        put(
            &repo,
            &ask,
            "export function AskRow() {\n  return <details><summary>Why?</summary>Because.</details>;\n}\n",
        )?;
        let ran = check(&repo)?;
        assert_eq!(
            ran.told().contains("Close are: "),
            wanted,
            "{count} {}",
            ran.said
        );
        // A general part of the kind and a part with like code stay close.
        put(
            &repo,
            &ask,
            &toggle.replace("ToggleRow", "AskRow").replace("On<", "Yes<"),
        )?;
        let ran = check(&repo)?;
        assert!(ran.told().contains("ToggleRow"), "{count} {}", ran.said);
    }
    Ok(())
}

#[test]
fn a_part_of_a_kind_that_draws_the_same_parts_stays_close() -> Fine {
    let sure = "export function ConfirmDialog({ title, onYes }) {\n  const sure = useSure(onYes);\n  return (\n    <Modal title={title}>\n      <ModalBody>This cannot be undone</ModalBody>\n      <ModalFooter><Action onPress={sure}>Yes</Action></ModalFooter>\n    </Modal>\n  );\n}\n";
    let bullets = "export const BulletList = ({ items }) => <ul className=\"dots\">{items.map((item) => <li key={item}>{item}</li>)}</ul>;\n";
    let other = |name: &str| format!("export const {name} = () => <video src=\"/{name}\" />;\n");
    let names = ["PhotoDialog", "FilmDialog", "PhotoList", "FilmList"];
    let others = names.map(|name| (format!("{UI}/{}.tsx", name.to_lowercase()), other(name)));
    let (confirm, bullet) = (format!("{UI}/confirm.tsx"), format!("{UI}/bullet.tsx"));
    let mut files = base_files();
    files.extend([(&*confirm, sure), (&*bullet, bullets)]);
    files.extend(
        others
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );
    let repo = based("design-kind-same", &library(), &files)?;
    for (name, near, text) in [
        (
            "NoticeDialog",
            "ConfirmDialog",
            "export function NoticeDialog(props) {\n  return <Modal title=\"Saved\"><ModalBody>{props.children}<p>We sent it to them.</p></ModalBody><ModalFooter><Action tone=\"quiet\">Close it</Action></ModalFooter></Modal>;\n}\n",
        ),
        (
            "TickList",
            "BulletList",
            "export function TickList(props: Props) {\n  const all = props.items.filter(Boolean);\n  return <ul>{all.map((one, at) => <li key={at}><span>{one.done}</span><b>{one.name}</b></li>)}</ul>;\n}\n",
        ),
    ] {
        put(
            &repo,
            HOME,
            &format!("export const Home = () => <{name} />;\n"),
        )?;
        put(&repo, &format!("{UI}/fresh.tsx"), text)?;
        let ran = check(&repo)?;
        assert!(
            ran.told().contains(&format!("Close are: {near}")),
            "{near} {}",
            ran.said
        );
    }
    Ok(())
}

#[test]
fn a_new_part_is_used_by_a_screen_also_through_another_part() -> Fine {
    let repo = based("design-used", &library(), &base_files())?;
    put(&repo, &format!("{UI}/tile.tsx"), &part("Tile"))?;
    let shelf = "import { Tile } from \"./tile\";\nexport const Shelf = () => <Tile />;\nexport function showShelf() {\n  return <Shelf />;\n}\n";
    put(&repo, &format!("{UI}/shelf.tsx"), shelf)?;
    assert_eq!(fresh(&check(&repo)?), ["Shelf", "Tile"]);
    // A comment and a test show nothing.
    let home = "// <Shelf />\nexport const Home = 1;\n";
    put(&repo, HOME, home)?;
    put(
        &repo,
        "packages/app-one/src/home.test.tsx",
        "export const a = <Shelf />;\n",
    )?;
    assert_eq!(fresh(&check(&repo)?), ["Shelf", "Tile"]);
    // Each way to reach it counts: what code cannot tell for certain is left to the review.
    for home in [
        "export const Home = () => <Shelf />;\n",
        "import { Shelf as Rack } from \"@acme/shared\"; export const Home = () => <Rack />;\n",
        "import Rack from \"../../shared/src/ui/shelf\";\nexport const Home = () => <Rack />;\n",
        "const Rack = lazy(() => import(\"../../shared/src/ui/shelf\"));\nexport const Home = () => <Rack />;\n",
        "export const Home = () => <main>{/* all */}<Shelf /></main>;\n",
        "export const Home = () => <button onClick={() => showShelf()} />;\n",
    ] {
        put(&repo, HOME, home)?;
        passes(&check(&repo)?);
    }
    Ok(())
}

#[test]
fn a_second_part_in_the_same_file_is_judged_by_its_own_name() -> Fine {
    let repo = based("design-second", &library(), &base_files())?;
    put(&repo, HOME, "export const Home = () => <Chart />;\n")?;
    let file = format!("{UI}/chart.tsx");
    let family = part("Chart") + &part("ChartLegend");
    put(&repo, &file, &family)?;
    passes(&check(&repo)?);
    let more = family + &part("PromoButton");
    put(&repo, &file, &more)?;
    let ran = check(&repo)?;
    assert!(ran.told().contains("`Not Button: "), "{}", ran.said);
    let said = "// Not Button: the label is cut there, and a legal notice stays readable.\n";
    put(&repo, &file, &(said.to_owned() + &more))?;
    passes(&check(&repo)?);
    Ok(())
}

const PANEL: &str = "export function Panel({ title, body, onClose }: { title: string; body: string; onClose: () => void }) {\n  const id = title.toLowerCase();\n  const label = `${id}-label`;\n  return (\n    <section aria-labelledby={label}>\n      <h2 id={label}>{title}</h2>\n      <p>{body}</p>\n      <button onClick={onClose}>Close</button>\n    </section>\n  );\n}\n";

#[test]
fn a_near_copy_of_a_part_is_refused_and_a_part_with_another_name_is_none() -> Fine {
    let mut files = base_files();
    files.push(("packages/shared/src/ui/panel.tsx", PANEL));
    let repo = based("design-copy", &library(), &files)?;
    put(&repo, HOME, "export const Home = () => <Notice />;\n")?;
    let copy = PANEL
        .replace("Panel", "Notice")
        .replace("<p>", "<p lang=\"en\">");
    let comment = "// Not Panel: it closes by a button, and a notice leaves after four seconds without a click.\n";
    let file = format!("{UI}/notice.tsx");
    put(&repo, &file, &(comment.to_owned() + &copy))?;
    let ran = check(&repo)?;
    assert!(
        ran.found().len() == 1 && ran.told().contains("nearly a copy of Panel"),
        "{}",
        ran.said
    );

    // The old one goes, so the new one is the same part. The sentence about it goes too.
    fs::remove_file(repo.root.join(UI).join("panel.tsx"))?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [format!("{file}:1 design-part")],
        "{}",
        ran.said
    );
    assert!(
        ran.told().contains("the part Panel is gone"),
        "{}",
        ran.said
    );
    put(&repo, &file, &copy)?;
    passes(&check(&repo)?);
    Ok(())
}

const SHEET: &str = "export function Sheet({ rows, onSort }: Grid) {\n  const sorted = [...rows].sort((a, b) => a.rank - b.rank);\n  return <table role=\"grid\">{sorted.map((row) => <tr onClick={onSort} key={row.id}><td>{row.name}</td></tr>)}</table>;\n}\n";

#[test]
fn a_part_that_takes_the_place_of_a_removed_one_needs_no_sentence_about_it() -> Fine {
    let mut files = base_files();
    files.push(("packages/shared/src/ui/list-sheet.tsx", LIST_SHEET));
    let repo = based("design-replaced", &library(), &files)?;
    put(&repo, HOME, "export const Home = () => <Sheet />;\n")?;
    let file = format!("{UI}/sheet.tsx");
    put(&repo, &file, SHEET)?;
    let ran = check(&repo)?;
    assert!(ran.told().contains("`Not ListSheet: "), "{}", ran.said);
    fs::remove_file(repo.root.join(UI).join("list-sheet.tsx"))?;
    passes(&check(&repo)?);
    // Its sentence about a part that stays can go on in the new one.
    let old = LIST_SHEET.lines().next().ok_or("no sentence")?;
    put(&repo, &file, &format!("{old}\n{SHEET}"))?;
    passes(&check(&repo)?);
    Ok(())
}

const LIST_SHEET: &str = "// Not Button: it holds one label, and the list shows a line for each order.\nexport function ListSheet() {\n  return null;\n}\n";

#[test]
fn the_parts_of_a_library_folder_that_moves_are_no_new_ones() -> Fine {
    let mut files = base_files();
    let twin = PANEL.replace("Panel", "Notice");
    files.push(("packages/shared/src/ui/panel.tsx", PANEL));
    files.push(("packages/shared/src/ui/notice.tsx", &twin));
    let repo = based("design-library-moved", &library(), &files)?;
    let kit = "packages/shared/src/kit";
    fs::rename(repo.root.join(UI), repo.root.join(kit))?;
    let screens = json!({"library": [kit]});
    put(&repo, "hard-eng.json", &project(&screens))?;
    passes(&check(&repo)?);
    put(&repo, &format!("{kit}/promo.tsx"), &part("PromoSpinner"))?;
    let ran = check(&repo)?;
    assert!(ran.told().contains("`Not Spinner: "), "{}", ran.said);
    Ok(())
}

#[test]
fn an_icon_with_another_drawing_is_no_copy_of_the_one_beside_it() -> Fine {
    let icon = |name: &str, path: &str| {
        format!(
            "export function {name}(props: Props) {{\n  return (\n    <svg width=\"24\" height=\"24\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" strokeWidth={{2}} strokeLinecap=\"round\" {{...props}}>\n      <path d=\"{path}\" />\n    </svg>\n  );\n}}\n"
        )
    };
    let house = icon("HomeIcon", "M3 9h18");
    let mut files = base_files();
    files.push(("packages/shared/src/ui/home-icon.tsx", &house));
    let repo = based("design-icons", &library(), &files)?;
    put(&repo, HOME, "export const Home = () => <BackIcon />;\n")?;
    let file = format!("{UI}/back-icon.tsx");
    let said = "// Not HomeIcon: it draws a house, and the way back needs an arrow.\n";
    put(
        &repo,
        &file,
        &(said.to_owned() + &icon("BackIcon", "M19 12H5")),
    )?;
    passes(&check(&repo)?);
    put(
        &repo,
        &file,
        &(said.to_owned() + &icon("BackIcon", "M3 9h18")),
    )?;
    let ran = check(&repo)?;
    assert!(
        ran.told().contains("nearly a copy of HomeIcon"),
        "{}",
        ran.said
    );
    Ok(())
}

const PILL: &str = "import { cva } from \"./cva\";\nconst styles = cva(\"pill\", {\n  variants: { look: { solid: \"a\", ghost: \"b\" }, size: { small: \"c\" } },\n});\nexport function Pill() {\n  return styles;\n}\n";

#[test]
fn a_new_variant_says_why_no_present_one_does_the_job_and_a_refactor_does_not() -> Fine {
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
    assert_eq!(fresh(&ran), ["Pill look=danger wide=true"], "{}", ran.said);
    let said = "// Variant look=danger wide=true: solid and ghost look harmless, and a deletion must fill the row in red.\n";
    put(
        &repo,
        &file,
        &more.replace("const styles", &format!("{said}const styles")),
    )?;
    passes(&check(&repo)?);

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
    passes(&ran);
    Ok(())
}

#[test]
fn a_plainly_new_look_needs_the_yes_of_the_person_and_another_change_of_the_rules_does_not() -> Fine
{
    let rules = "# Design\n\n- A page has one action.\n- Blue is the only colour of a link.\n";
    let mut files = base_files();
    files.push(("DESIGN.md", rules));
    let repo = based("design-rules", &library(), &files)?;
    put(
        &repo,
        "DESIGN.md",
        &rules.replace("one action", "two actions"),
    )?;
    passes(&check(&repo)?);

    put(&repo, "DESIGN.md", "# Design\n\n- Dark, loud and round.\n")?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), ["DESIGN.md design-rules"], "{}", ran.said);
    let asked = records(&ran).pop().ok_or("no record")?;
    let ci = check_with(&repo, &[("CI", "true")])?;
    assert!(
        ci.found().is_empty() && ci.told().contains("hard-eng merge"),
        "{}",
        ci.said
    );
    let mut other = asked.clone();
    other["question"] = json!("Go on with the task?");
    answer(&repo, &other, 1)?;
    assert_eq!(check(&repo)?.found(), ["DESIGN.md design-rules"]);
    answer(&repo, &asked, 2)?;
    let ran = check(&repo)?;
    assert!(ran.told().contains("said no"), "{}", ran.said);
    answer(&repo, &asked, 1)?;
    passes(&check(&repo)?);
    fs::remove_file(repo.root.join("DESIGN.md"))?;
    assert_eq!(check(&repo)?.found(), ["DESIGN.md design-rules"]);
    Ok(())
}

#[test]
fn a_new_look_in_a_change_of_documents_alone_is_refused_where_no_folder_is_named() -> Fine {
    let rules = "# Design\n\n- A page has one action.\n- Blue is the only colour of a link.\n";
    let new = "# Design\n\n- Dark, loud and round.\n";
    let files = [("site/next.config.mjs", "export default {};\n")];
    for (name, file) in [("plain", "DESIGN.md"), ("linked", "docs/look.md")] {
        let mut files = files.to_vec();
        files.push((file, rules));
        let mut repo = based(&format!("design-rules-{name}"), &json!({}), &files)?;
        if file != "DESIGN.md" {
            std::os::unix::fs::symlink(file, repo.root.join("DESIGN.md"))?;
            git(&repo.root, &["add", "-A"])?;
            git(&repo.root, &["commit", "-q", "-m", "link"])?;
            repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        }
        put(&repo, "README.md", "# Other\n")?;
        assert_eq!(check(&repo)?.found(), Vec::<String>::new());
        put(&repo, file, new)?;
        let ran = check(&repo)?;
        assert_eq!(ran.found(), ["DESIGN.md design-rules"], "{}", ran.said);
    }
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
    let mut wanted: Vec<String> = forms
        .iter()
        .map(|(_, _, name)| (*name).to_owned())
        .collect();
    wanted.sort();
    assert_eq!(fresh(&ran), wanted, "{}", ran.said);
    Ok(())
}

#[test]
fn a_moved_and_a_removed_part_owe_nothing_and_a_second_one_of_a_name_does() -> Fine {
    let repo = based("design-moved", &library(), &base_files())?;
    put(&repo, &format!("{UI}/copy.tsx"), BUTTON)?;
    let ran = check(&repo)?;
    assert!(ran.told().contains("`Not Button: "), "{}", ran.said);
    fs::remove_file(repo.root.join(UI).join("copy.tsx"))?;

    let moved = repo.root.join(UI).join("atoms/button.tsx");
    fs::create_dir_all(moved.parent().ok_or("no folder")?)?;
    fs::rename(repo.root.join(UI).join("button.tsx"), &moved)?;
    passes(&check(&repo)?);
    let spinner = format!("{UI}/spinner.tsx");
    repo.edit(&spinner, |text| text.replace("Spinner", "Loader"))?;
    passes(&check(&repo)?);
    fs::remove_file(repo.root.join(&spinner))?;
    passes(&check(&repo)?);
    Ok(())
}

#[test]
fn a_folder_stays_in_the_settings_while_it_holds_files() -> Fine {
    let app = "packages/app-one/src/app";
    let page = format!("{app}/page.tsx");
    let mut files = base_files();
    files.push((&page, "export const page = 1;\n"));
    let both = json!({ "pages": [app], "library": [UI] });
    let repo = based("design-folders", &both, &files)?;
    for (left, name) in [
        (json!({ "library": [UI] }), app),
        (json!({ "pages": [app] }), UI),
    ] {
        put(&repo, "hard-eng.json", &project(&left))?;
        let ran = check(&repo)?;
        assert_eq!(ran.found(), ["hard-eng.json design-folder"], "{}", ran.said);
        assert!(
            ran.told().contains(&format!("{name} still holds files")),
            "{}",
            ran.said
        );
    }
    // More folders, folders inside the old one and a folder that moved are fine.
    let screens = "packages/app-one/src/screens";
    fs::create_dir_all(repo.root.join(screens))?;
    fs::rename(
        repo.root.join(&page),
        repo.root.join(screens).join("page.tsx"),
    )?;
    let inside = format!("{UI}/atoms");
    put(
        &repo,
        "hard-eng.json",
        &project(&json!({ "pages": [screens], "library": [inside, "packages/shared/src/kit"] })),
    )?;
    passes(&check(&repo)?);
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
fn a_dart_widget_and_a_swift_view_are_parts_and_an_unread_language_is_named() -> Fine {
    let button = "class AppButton extends StatelessWidget {}\n";
    let base = [
        ("packages/shared/src/ui/app_button.dart", button),
        (HOME, "export const Home = 1;\n"),
    ];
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
    assert_eq!(fresh(&ran), ["AppChip", "Badge"], "{}", ran.said);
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
        said.contains("6 passed here, 1 failed: design, 1 owed: dart-lines-covered"),
        "{said}"
    );
    assert!(!said.contains("hard-eng check: pass"), "{said}");
    assert!(repo.records(&["design"])?.contains_key("design"), "{said}");

    let out = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    let needed = text(&out.stdout);
    assert!(needed.contains("design"), "{needed}{}", text(&out.stderr));
    Ok(())
}

#[test]
fn a_part_that_landed_owes_nothing_in_the_release() -> Fine {
    let pill = format!("{UI}/pill.tsx");
    let mut files = base_files();
    files.push(("DESIGN.md", "# Design\n"));
    files.push(("packages/shared/src/ui/pill.tsx", PILL));
    let mut repo = based("design-release", &library(), &files)?;
    let mut named: Value = serde_json::from_str(&project(&library()))?;
    named["base_branch"] = json!("develop");
    put(&repo, "hard-eng.json", &named.to_string())?;
    commit(&mut repo)?;
    let start = "refs/remotes/origin/develop";
    git(&repo.root, &["update-ref", start, &repo.base])?;

    // The merge of a task judged these, with the parts that were there then.
    put(&repo, "DESIGN.md", "Other words\n")?;
    put(&repo, &format!("{UI}/promo.tsx"), &part("PromoSpinner"))?;
    let danger = PILL.replace("ghost: \"b\"", "ghost: \"b\", danger: \"d\"");
    put(&repo, &pill, &danger)?;
    assert_eq!(check(&repo)?.found().len(), 4);
    land(&repo, "develop")?;
    passes(&check(&repo)?);

    // What only the release branch holds is judged, and a request cannot name its own branch as the one that tasks land on.
    git(&repo.root, &["checkout", "-q", "-b", "release/next"])?;
    put(&repo, &format!("{UI}/chip.tsx"), &part("Chip"))?;
    put(
        &repo,
        &pill,
        &danger.replace("size: {", "wide: { true: \"w\" }, size: {"),
    )?;
    assert_eq!(fresh(&check(&repo)?), ["Chip", "Pill wide=true"]);
    let own = "refs/remotes/origin/release/next";
    git(&repo.root, &["update-ref", own, "HEAD"])?;
    named["base_branch"] = json!("release/next");
    put(&repo, "hard-eng.json", &named.to_string())?;
    land(&repo, "release/next")?;
    assert_eq!(fresh(&check(&repo)?), ["Chip", "Pill wide=true"]);
    Ok(())
}

#[test]
fn a_part_of_a_file_outside_that_the_library_hands_on_is_a_part_too() -> Fine {
    let mut files = base_files();
    files.push((
        "packages/shared/src/ui/index.ts",
        "export * from \"../outside\";\n",
    ));
    files.push(("packages/shared/src/outside.tsx", SPINNER));
    let repo = based("design-outside", &library(), &files)?;
    let more = part("Handed");
    repo.append("packages/shared/src/outside.tsx", &more)?;
    let ran = check(&repo)?;
    assert_eq!(fresh(&ran), ["Handed"], "{}", ran.said);
    Ok(())
}

#[test]
fn the_pieces_of_one_component_are_one_new_part() -> Fine {
    let repo = based("design-pieces", &library(), &base_files())?;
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
    assert_eq!(fresh(&ran), ["Card", "Dialog"], "{}", ran.said);
    // A folder with no part of its name, such as one of a layer, is no component.
    for name in ["Avatar", "Chart"] {
        put(&repo, &format!("{UI}/atoms/{name}.tsx"), &part(name))?;
    }
    assert_eq!(fresh(&check(&repo)?), ["Avatar", "Card", "Chart", "Dialog"]);
    fs::remove_dir_all(repo.root.join(UI).join("atoms"))?;
    // In markup a tag can be written with a sign between its words.
    let home = "packages/app-one/src/home.vue";
    put(
        &repo,
        home,
        "<template><card-title /><dialog-close /></template>\n",
    )?;
    passes(&check(&repo)?);
    Ok(())
}

#[test]
fn an_object_of_parts_is_a_part_and_a_value_or_a_helper_is_none() -> Fine {
    let repo = based("design-object", &library(), &base_files())?;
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
    assert_eq!(fresh(&ran), ["Tile"], "{}", ran.said);
    for tile in [
        "const Root = forwardRef(() => null);\nexport const Tile = Object.assign(Root, { Body });\n",
        "export const Tile = Object.assign(() => null, { Body: () => null });\n",
    ] {
        put(&repo, &format!("{UI}/tile.tsx"), tile)?;
        let ran = check(&repo)?;
        assert_eq!(fresh(&ran), ["Tile"], "{tile} {}", ran.said);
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
    let repo = {
        let kit = kit("");
        let mut files = base_files();
        files.push((&file, &kit));
        based("design-lists", &library(), &files)?
    };
    // The first list of a part is what it does already, also beside a like list of another part.
    let first = "import { cva } from \"./cva\";\nconst buttonVariants = cva(\"\", { variants: { size: { sm: \"a\", xl: \"b\" } } });\n";
    let button = format!("{UI}/button.tsx");
    put(&repo, &button, &(first.to_owned() + BUTTON))?;
    passes(&check(&repo)?);
    put(&repo, &button, BUTTON)?;
    put(&repo, &file, &kit(", lg: \"z\""))?;
    let ran = check(&repo)?;
    assert_eq!(fresh(&ran), ["Pill size=lg"], "{}", ran.said);

    // The lists move to a file with no part, and one of them gains a variant.
    let moved = kit(", xl: \"z\"").replace("const ", "export const ");
    let (lists, _) = moved.split_once("export function").ok_or("no part")?;
    put(&repo, &format!("{UI}/kit-variants.ts"), lists)?;
    put(&repo, &file, &(part("Action") + &part("Pill")))?;
    let ran = check(&repo)?;
    assert_eq!(fresh(&ran), ["Pill size=xl"], "{}", ran.said);
    Ok(())
}

#[test]
fn the_names_of_a_family_in_one_file_need_one_short_reason_each() -> Fine {
    let repo = based("design-family", &library(), &base_files())?;
    put(&repo, HOME, "export const Home = () => <ButtonLink />;\n")?;
    let said =
        "// Not Button: it is an anchor with an href, and no button may stand inside a button.\n";
    let family = said.to_owned() + &part("ButtonLink") + &part("ButtonLook");
    put(
        &repo,
        &format!("{UI}/button.tsx"),
        &(BUTTON.to_owned() + &family),
    )?;
    passes(&check(&repo)?);
    Ok(())
}

#[test]
fn a_library_that_only_has_a_usual_name_asks_for_the_line_too() -> Fine {
    let mut files = base_files();
    files.push((
        "web/package.json",
        "{\"name\": \"web\", \"dependencies\": {\"react-dom\": \"19.0.0\"}}",
    ));
    let repo = based("design-usual-name", &json!({}), &files)?;
    put(&repo, HOME, "export const Home = () => <PromoSpinner />;\n")?;
    let ran = promo(&repo, "")?;
    let found = [format!("{UI}/promo.tsx:1 design-part")];
    assert_eq!(ran.found(), found, "{}", ran.said);
    passes(&promo(&repo, &format!("// Not Spinner: {EXACT}\n"))?);
    Ok(())
}

#[test]
fn a_new_part_in_a_file_that_takes_using_as_a_name_is_judged() -> Fine {
    let mut files = base_files();
    let picker = "export function Picker({ using }: { using: boolean }) {\n  return using ? null : null;\n}\n";
    let path = format!("{UI}/picker.tsx");
    files.push((path.as_str(), picker));
    let repo = based("design-using", &library(), &files)?;
    repo.append(&path, "\nexport function Added() {\n  return null;\n}\n")?;
    let ran = check(&repo)?;
    let asked = format!("{path}:5 design-part: no screen uses the new part Added.");
    assert!(ran.said.contains(&asked), "{}", ran.said);
    Ok(())
}
