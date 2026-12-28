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

/// Two old pages, so that the project is past its first page.
const OLD: [(&str, &str); 2] = [
    ("packages/app-one/lib/old/home.dart", HAND),
    ("packages/app-one/lib/old/help.dart", HAND),
];
const HAND: &str = "class OldPage extends StatelessWidget {\n  Widget build(BuildContext context) => Text('old');\n}\n";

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
    let [home, help] = OLD;
    let files = [("packages/shared/src/ui/button.tsx", button), home, help];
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
        OLD[0],
        OLD[1],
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

#[test]
fn an_old_dialog_or_frame_that_moves_or_changes_is_not_new() -> Fine {
    let one = view("    <div role=\"dialog\" className=\"a\">old</div>\n");
    let two =
        "class SalePage {\n  build() {\n    return Scaffold(\n      body: x,\n    );\n  }\n}\n";
    let [web, dart] = ["view.tsx", "lib/sale.dart"].map(|name| format!("{APP}/{name}"));
    let files = [
        ("packages/shared/src/ui/dialog.tsx", DIALOG),
        ("packages/shared/src/ui/app_scaffold.dart", FRAME),
        (web.as_str(), one.as_str()),
        (dart.as_str(), two),
    ];
    let repo = based("design-own-old", &folders(), &files)?;
    let quiet = |files: &[(&str, &str)]| -> Fine {
        for (path, text) in files {
            put(&repo, path, text)?;
        }
        let ran = check(&repo)?;
        assert_eq!(ran.found(), Vec::<String>::new(), "{files:?} {}", ran.said);
        Ok(())
    };
    quiet(&[
        (&web, &one.replace("\"a\"", "\"b\"")),
        (&dart, &two.replace("Scaffold(", "const Scaffold(")),
    ])?;
    let wrapped = "    <main>\n      <div role=\"dialog\" className=\"a\">old</div>\n    </main>\n";
    let popped = two.replace(
        "Scaffold(\n      body: x,\n    )",
        "PopScope(child: Scaffold(body: x))",
    );
    quiet(&[(&web, &view(wrapped)), (&dart, &popped)])?;

    // Beside the old one, only the new one is told, wherever the old one stands now.
    let both = view(
        "    <main>\n      <div role=\"dialog\">new</div>\n      <div role=\"dialog\" className=\"a\">old</div>\n    </main>\n",
    );
    put(&repo, &web, &both)?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), [format!("{web}:4 own-dialog")], "{}", ran.said);

    // The old ones move to other files.
    put(&repo, &web, &view("    <p>a</p>\n"))?;
    std::fs::remove_file(repo.root.join(&dart))?;
    let [new_web, new_dart] =
        ["next/view.tsx", "lib/next/sale.dart"].map(|name| format!("{APP}/{name}"));
    quiet(&[(&new_web, &one), (&new_dart, two)])?;
    // A frame that went away gives no place for a dialog in another language.
    put(&repo, &web, &one)?;
    std::fs::remove_file(repo.root.join(&new_dart))?;
    let ran = check(&repo)?;
    let told = [format!("{new_web}:3 own-dialog")];
    assert_eq!(ran.found(), told, "{}", ran.said);
    Ok(())
}

#[test]
fn only_a_part_that_is_a_dialog_or_a_frame_stands_for_one() -> Fine {
    let button = "export function DialogButton() {\n  return null;\n}\n";
    let row = "class DialogActions extends StatelessWidget {}\n";
    let files = [
        ("packages/shared/src/ui/dialog.tsx", button),
        ("packages/shared/src/ui/dialog_actions.dart", row),
    ];
    let repo = based("design-own-part", &folders(), &files)?;
    let page = view("    <dialog open>a</dialog>\n");
    put(&repo, &format!("{APP}/view.tsx"), &page)?;
    let sale = format!("{APP}/lib/sale.dart");
    put(&repo, &sale, &screen("AlertDialog(title: x)"))?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);

    let modal = "class SheetModal extends StatelessWidget {}\n";
    let files = [("packages/shared/src/ui/sheet_modal.dart", modal)];
    let repo = based("design-own-modal", &folders(), &files)?;
    let own = "class SimpleDialog {\n  SimpleDialog(this.a);\n  const SimpleDialog.adaptive(this.a);\n  final int a;\n}\nbool f(Object w) => switch (w) { AlertDialog() => true, _ => false };\n";
    put(&repo, &sale, own)?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    let calls = "[\n      AlertDialog.adaptive(title: x),\n      const Dialog.fullscreen(child: x),\n      m.AlertDialog(title: x),\n    ]";
    put(&repo, &sale, &screen(calls))?;
    let ran = check(&repo)?;
    let told = [4, 5, 6].map(|line| format!("{sale}:{line} own-dialog"));
    assert_eq!(ran.found(), told, "{}", ran.said);
    Ok(())
}

#[test]
fn a_helper_of_the_tests_an_example_and_a_written_file_are_no_page() -> Fine {
    let folders = json!({ "library": [UI, "app/lib/ui"] });
    let files = [
        ("packages/shared/src/ui/dialog.tsx", DIALOG),
        ("app/lib/ui/app_scaffold.dart", FRAME),
        OLD[0],
        OLD[1],
    ];
    let repo = based("design-own-aside", &folders, &files)?;
    let page = FRAME.replace("AppScaffold", "Page");
    let drawn = view("    <div role=\"dialog\">a</div>\n");
    for path in [
        "app/test/helpers/pump_app.dart",
        "app/integration_test/robots/page.dart",
        "app/example/lib/main.dart",
        "app/widgetbook/lib/main.dart",
        "app/lib/screens/page.g.dart",
        "app/lib/screens/page.freezed.dart",
    ] {
        put(&repo, path, &page)?;
    }
    for path in [
        "packages/app-one/test/helpers/render.tsx",
        "packages/app-one/e2e/robot.tsx",
        "e2e/app/robot.tsx",
        "packages/app-one/src/__fixtures__/page.tsx",
    ] {
        put(&repo, path, &drawn)?;
    }
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);

    // Below the folder of the source, such a name is the name of a page.
    let pages = ["app/lib/example/page.dart", "app/lib/test/page.dart"];
    for path in pages {
        put(&repo, path, &page)?;
    }
    let views = [
        "packages/app-one/app/test/page.tsx",
        "packages/app-one/example/view.tsx",
        "packages/app-one/src/app/e2e/view.tsx",
    ];
    for path in views {
        put(&repo, path, &drawn)?;
    }
    let ran = check(&repo)?;
    let mut wanted = pages.map(|path| format!("{path}:3 own-frame")).to_vec();
    wanted.extend(views.map(|path| format!("{path}:3 own-dialog")));
    assert_eq!(ran.found(), wanted, "{}", ran.said);
    Ok(())
}

#[test]
fn a_flutter_app_with_no_library_makes_one_frame_when_two_pages_draw_it() -> Fine {
    let app = "packages/app-one/pubspec.yaml";
    let needs = "name: app_one\ndependencies:\n  flutter:\n    sdk: flutter\n";
    let repo = based(
        "design-own-frames",
        &json!({}),
        &[(app, needs), OLD[0], OLD[1]],
    )?;
    put(
        &repo,
        "packages/app-one/lib/sale.dart",
        &screen("Scaffold()"),
    )?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    put(
        &repo,
        "packages/app-one/lib/bill.dart",
        &screen("Scaffold()"),
    )?;
    let ran = check(&repo)?;
    let both = ["bill", "sale"].map(|name| format!("packages/app-one/lib/{name}.dart:3 own-frame"));
    assert_eq!(ran.found(), both, "{}", ran.said);
    assert!(
        ran.told().contains("Make one, such as AppScaffold"),
        "{}",
        ran.said
    );
    Ok(())
}
