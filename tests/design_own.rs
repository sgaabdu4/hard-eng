mod scratch;
mod screens;
mod ws;

use hard_eng::record::Outcome;
use screens::{Fine, based, check, put};
use serde_json::{Value, json};

const UI: &str = "packages/shared/src/ui";
const APP: &str = "packages/app-one/src/app";
const DIALOG: &str =
    "export function Dialog({ children }) {\n  return <dialog open>{children}</dialog>;\n}\n";
const FRAME: &str = "class AppScaffold extends StatelessWidget {\n  Widget build(BuildContext context) {\n    return Scaffold(body: child);\n  }\n}\n";

fn folders() -> Value {
    json!({ "library": [UI] })
}

fn view(body: &str) -> String {
    format!("export function View() {{\n  return (\n{body}  );\n}}\n")
}

#[test]
fn a_page_uses_the_dialog_of_the_library_and_draws_none_itself() -> Fine {
    let old = view("    <dialog open>old</dialog>\n");
    let panel = view("    <div\n      id=\"a\"\n    >a</div>\n");
    let side = format!("{APP}/side.tsx");
    let shop = format!("{APP}/shop/view.tsx");
    let files = [
        ("packages/shared/src/ui/dialog.tsx", DIALOG),
        (shop.as_str(), old.as_str()),
        (side.as_str(), panel.as_str()),
    ];
    let repo = based("design-own-dialog", &folders(), &files)?;
    // The old one, a word in a text, a role that a part gets and a test are no new dialog.
    repo.append(&shop, "export const role = \"dialog\";\n")?;
    let quiet = view("    <Panel role=\"dialog\" title=\"<dialog>\">a</Panel>\n");
    put(&repo, &format!("{APP}/quiet.tsx"), &quiet)?;
    let fake = view("    <dialog open>a</dialog>\n");
    put(&repo, &format!("{APP}/view.test.tsx"), &fake)?;
    let inside = DIALOG.replace("{children}", "<div role=\"dialog\">{children}</div>");
    put(&repo, &format!("{UI}/dialog.tsx"), &inside)?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);

    let drawn = view(
        "    <main>\n      <dialog open>a</dialog>\n      <div\n        role=\"alertdialog\"\n      >b</div>\n    </main>\n",
    );
    let file = format!("{APP}/sale/view.tsx");
    put(&repo, &file, &drawn)?;
    let role = panel.replace("id=\"a\"", "id=\"a\"\n      role=\"dialog\"");
    put(&repo, &side, &role)?;
    let markup = format!("{APP}/sale.svelte");
    put(&repo, &markup, "<p>a</p>\n<div role=\"dialog\">a</div>\n")?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [
            format!("{markup}:2 own-dialog"),
            format!("{file}:4 own-dialog"),
            format!("{file}:5 own-dialog"),
            format!("{side}:3 own-dialog"),
        ],
        "{}",
        ran.said
    );
    let named = "Dialog (packages/shared/src/ui/dialog.tsx)";
    assert!(ran.told().contains(named), "{}", ran.said);
    Ok(())
}

#[test]
fn a_library_with_no_dialog_and_no_frame_asks_for_none() -> Fine {
    let button = "export function Button() {\n  return null;\n}\n";
    let files = [("packages/shared/src/ui/button.tsx", button)];
    let repo = based("design-own-none", &folders(), &files)?;
    let drawn = view("    <dialog open>a</dialog>\n");
    put(&repo, &format!("{APP}/sale/view.tsx"), &drawn)?;
    put(
        &repo,
        "packages/app-one/lib/sale.dart",
        &screen("Scaffold()"),
    )?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    Ok(())
}

fn screen(body: &str) -> String {
    format!(
        "class SalePage extends StatelessWidget {{\n  Widget build(BuildContext context) {{\n    return {body};\n  }}\n}}\n"
    )
}

#[test]
fn a_flutter_page_uses_the_frame_and_the_dialog_of_the_library() -> Fine {
    let dialog = "class ConfirmDialog extends StatelessWidget {}\n";
    let files = [
        ("packages/shared/src/ui/app_scaffold.dart", FRAME),
        ("packages/shared/src/ui/confirm_dialog.dart", dialog),
    ];
    let repo = based("design-own-dart", &folders(), &files)?;
    let file = "packages/app-one/lib/sale.dart";
    let good = "AppScaffold(\n      // Scaffold(body: a)\n      child: Text('Scaffold(a) AlertDialog(b)'),\n      state: Scaffold.of(context),\n    )";
    put(&repo, file, &screen(good))?;
    put(
        &repo,
        "packages/app-one/test/sale_test.dart",
        &screen("Scaffold()"),
    )?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);

    let bad = "Scaffold(\n      body: const AlertDialog(),\n    )";
    put(&repo, file, &screen(bad))?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [
            format!("{file}:3 own-frame"),
            format!("{file}:4 own-dialog")
        ],
        "{}",
        ran.said
    );
    let told = ran.told();
    assert!(
        told.contains("AppScaffold (packages/shared/src/ui/app_scaffold.dart)"),
        "{told}"
    );
    assert!(
        told.contains("ConfirmDialog (packages/shared/src/ui/confirm_dialog.dart)"),
        "{told}"
    );
    Ok(())
}
