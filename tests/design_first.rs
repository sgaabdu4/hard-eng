//! In a new project the design system stands before the first page, in each kind of app.
mod scratch;
mod screens;
mod ws;

use screens::{Fine, Ran, based, check, commit, put};
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::process::Stdio;
use ws::{Repo, program, text};

const REACT: &str = "{\"name\": \"web\", \"dependencies\": {\"react-dom\": \"19.0.0\"}}";
const BILL: &str = "export function BillPage() {\n  return <h1>Bills</h1>;\n}\n";
const TITLE: &str =
    "export function Title({ text }: { text: string }) {\n  return <h1>{text}</h1>;\n}\n";
const TITLED: &str = "import { Title } from \"../components/atoms/title\";\n\nexport function BillPage() {\n  return <Title text=\"Bills\" />;\n}\n";
const SHELL: &str = "export function Title() {\n  return null;\n}\n";
const FLUTTER: &str = "name: shop\ndependencies:\n  flutter:\n    sdk: flutter\n";

/// One kind of app: its settings file, its first page drawn by hand, a real part and the page drawn from it.
struct Kind {
    name: &'static str,
    settings: (&'static str, &'static str),
    page: (&'static str, &'static str),
    part: (&'static str, &'static str),
    drawn: &'static str,
}

const KINDS: [Kind; 5] = [
    Kind {
        name: "react",
        settings: ("web/package.json", REACT),
        page: ("web/src/pages/bill.tsx", BILL),
        part: ("web/src/components/atoms/title.tsx", TITLE),
        drawn: TITLED,
    },
    Kind {
        name: "vue",
        settings: (
            "web/package.json",
            "{\"name\": \"web\", \"dependencies\": {\"vue\": \"3.5.0\"}}",
        ),
        page: (
            "web/src/views/Bill.vue",
            "<template><h1>Bills</h1></template>\n",
        ),
        part: (
            "web/src/components/atoms/AppTitle.vue",
            "<template><h1><slot /></h1></template>\n",
        ),
        drawn: "<script setup>\nimport AppTitle from \"../components/atoms/AppTitle.vue\";\n</script>\n\n<template><AppTitle>Bills</AppTitle></template>\n",
    },
    Kind {
        name: "svelte",
        settings: (
            "web/package.json",
            "{\"name\": \"web\", \"dependencies\": {\"@sveltejs/kit\": \"2.0.0\"}}",
        ),
        page: ("web/src/routes/+page.svelte", "<h1>Bills</h1>\n"),
        part: (
            "web/src/components/atoms/Title.svelte",
            "<h1><slot /></h1>\n",
        ),
        drawn: "<script>\n  import Title from \"../components/atoms/Title.svelte\";\n</script>\n\n<Title>Bills</Title>\n",
    },
    Kind {
        name: "flutter",
        settings: ("shop/pubspec.yaml", FLUTTER),
        page: (
            "shop/lib/bill_page.dart",
            "class BillPage extends StatelessWidget {\n  @override\n  Widget build(BuildContext context) => Text('Bills');\n}\n",
        ),
        part: (
            "shop/lib/ui/atoms/app_title.dart",
            "class AppTitle extends StatelessWidget {\n  @override\n  Widget build(BuildContext context) => Text(text);\n}\n",
        ),
        drawn: "class BillPage extends StatelessWidget {\n  @override\n  Widget build(BuildContext context) => AppTitle('Bills');\n}\n",
    },
    Kind {
        name: "swift",
        settings: ("Shop.xcodeproj/project.pbxproj", "// !$*UTF8*$!\n"),
        page: (
            "Shop/BillView.swift",
            "import SwiftUI\n\nstruct BillView: View {\n  var body: some View { Text(\"Bills\") }\n}\n",
        ),
        part: (
            "Shop/atoms/AppTitle.swift",
            "import SwiftUI\n\nstruct AppTitle: View {\n  var body: some View { Text(text) }\n}\n",
        ),
        drawn: "import SwiftUI\n\nstruct BillView: View {\n  var body: some View { AppTitle(text: \"Bills\") }\n}\n",
    },
];

/// The findings of this rule, each with its file.
fn first(ran: &Ran) -> Vec<String> {
    let mut found = ran.found();
    found.retain(|one| one.ends_with(" design-first"));
    found
}

fn stops(ran: &Ran, path: &str, why: &str) {
    assert_eq!(first(ran), [format!("{path} design-first")], "{}", ran.said);
    assert!(ran.told().contains(why), "{}", ran.said);
}

fn passes(ran: &Ran) {
    assert_eq!(first(ran), Vec::<String>::new(), "{}", ran.said);
}

#[test]
fn the_first_page_of_each_kind_of_app_waits_for_a_real_part_that_it_draws() -> Fine {
    for kind in &KINDS {
        let repo = based(
            &format!("first-{}", kind.name),
            &json!({}),
            &[kind.settings],
        )?;
        let (page, by_hand) = kind.page;
        put(&repo, page, by_hand)?;
        stops(&check(&repo)?, page, "no design system yet");
        put(&repo, kind.part.0, kind.part.1)?;
        stops(&check(&repo)?, page, "draws no part of the library");
        put(&repo, page, kind.drawn)?;
        passes(&check(&repo)?);
    }
    Ok(())
}

#[test]
fn an_empty_folder_and_an_empty_shell_are_no_design_system() -> Fine {
    let page = "web/src/pages/bill.tsx";
    let part = "web/src/components/atoms/title.tsx";
    let repo = based("first-fake", &json!({}), &[("web/package.json", REACT)])?;
    put(&repo, page, TITLED)?;
    for (fake, why) in [
        ("export {};\n", "no design system yet"),
        (SHELL, "empty shell"),
        (
            "export function Title({ children }: { children: unknown }) {\n  return <>{children}</>;\n}\n",
            "empty shell",
        ),
    ] {
        put(&repo, part, fake)?;
        stops(&check(&repo)?, page, why);
    }
    // A part of a package that the library hands on is the choice of the project.
    put(&repo, part, "export { Title } from \"@acme/ui\";\n")?;
    passes(&check(&repo)?);

    let page = "shop/lib/bill_page.dart";
    let [.., flutter, _] = &KINDS;
    let repo = based("first-fake-dart", &json!({}), &[flutter.settings])?;
    put(&repo, page, flutter.drawn)?;
    let shell = flutter.part.1.replace("Text(text)", "const SizedBox()");
    put(&repo, flutter.part.0, &shell)?;
    stops(&check(&repo)?, page, "empty shell");
    Ok(())
}

#[test]
fn a_design_system_alone_owes_no_page_and_its_first_page_draws_from_it() -> Fine {
    let mut repo = based("first-alone", &json!({}), &[("web/package.json", REACT)])?;
    let part = format!(
        "import {{ shown }} from \"../../text\";\n\n{}",
        TITLE.replace("{text}", "{shown(text)}")
    );
    put(&repo, "web/src/components/atoms/title.tsx", &part)?;
    put(
        &repo,
        "web/src/text.ts",
        "export function shown(text: string): string {\n  return text.trim();\n}\n",
    )?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    commit(&mut repo)?;
    put(&repo, "web/src/pages/bill.tsx", BILL)?;
    stops(
        &check(&repo)?,
        "web/src/pages/bill.tsx",
        "draws no part of the library",
    );
    put(&repo, "web/src/pages/bill.tsx", TITLED)?;
    passes(&check(&repo)?);
    Ok(())
}

#[test]
fn a_project_with_pages_and_one_with_no_screen_are_left_alone() -> Fine {
    let old = [
        ("web/package.json", REACT),
        ("web/src/pages/home.tsx", BILL),
        ("web/src/pages/sale.tsx", BILL),
    ];
    let repo = based("first-grown", &json!({}), &old)?;
    put(&repo, "web/src/pages/bill.tsx", BILL)?;
    repo.append("web/src/pages/home.tsx", "export const seen = true;\n")?;
    passes(&check(&repo)?);

    let repo = based("first-none", &json!({}), &[])?;
    put(&repo, "tool/sum.ts", "export const sum = 1;\n")?;
    put(&repo, "tool/sum.dart", "int sum() => 1;\n")?;
    let mail = "import { Html } from \"@react-email/components\";\n\nexport function WelcomePage() {\n  return <Html><p>Hello</p></Html>;\n}\n";
    put(&repo, "mail/pages/welcome.tsx", mail)?;
    let ran = check(&repo)?;
    assert!(ran.design.is_none(), "{}", ran.said);

    // A part that is no page is not judged before a page comes.
    let repo = based("first-part", &json!({}), &[("web/package.json", REACT)])?;
    put(&repo, "web/src/chart.tsx", BILL)?;
    passes(&check(&repo)?);
    Ok(())
}

#[test]
fn a_second_page_beside_the_start_page_of_a_new_app_waits_too() -> Fine {
    let start = [("web/package.json", REACT), ("web/src/App.tsx", BILL)];
    let repo = based("first-start", &json!({}), &start)?;
    fs::rename(
        repo.root.join("web/src/App.tsx"),
        repo.root.join("web/src/HomePage.tsx"),
    )?;
    passes(&check(&repo)?);
    fs::rename(
        repo.root.join("web/src/HomePage.tsx"),
        repo.root.join("web/src/App.tsx"),
    )?;
    repo.edit("web/src/App.tsx", |text| text.replace("Bills", "Sales"))?;
    passes(&check(&repo)?);
    put(&repo, "web/src/pages/bill.tsx", BILL)?;
    stops(
        &check(&repo)?,
        "web/src/pages/bill.tsx",
        "no design system yet",
    );
    Ok(())
}

#[test]
fn a_button_drawn_by_hand_stops_while_no_other_screen_has_one() -> Fine {
    let [_, vue, _, flutter, _] = &KINDS;
    let by_hand = [
        vue.drawn
            .replace("</AppTitle>", "</AppTitle><button>Pay</button>"),
        flutter.drawn.replace(
            "AppTitle('Bills')",
            "Column(children: [AppTitle('Bills'), FilledButton.icon(label: pay)])",
        ),
    ];
    for (kind, by_hand) in [vue, flutter].into_iter().zip(by_hand) {
        let files = [kind.settings, kind.part, (kind.page.0, kind.drawn)];
        let name = format!("first-own-{}", kind.name);
        let mut repo = based(&name, &json!({}), &files)?;
        let next = kind.page.0.replace("ill", "uy");
        put(&repo, &next, &by_hand)?;
        let ran = check(&repo)?;
        let found = first(&ran);
        assert!(
            matches!(found.as_slice(), [one] if one.starts_with(&format!("{next}:"))),
            "{}",
            ran.said
        );
        // With an old one in the project the next one does not stop.
        commit(&mut repo)?;
        put(&repo, &kind.page.0.replace("ill", "ook"), &by_hand)?;
        passes(&check(&repo)?);
    }
    Ok(())
}

/// A project of these files, with these new ones on it.
fn with(name: &str, old: &[(&str, &str)], new: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let repo = based(name, &json!({}), old)?;
    for (path, text) in new {
        put(&repo, path, text)?;
    }
    Ok(repo)
}

fn widget(name: &str, body: &str) -> String {
    format!(
        "class {name} extends StatelessWidget {{\n  @override\n  Widget build(BuildContext context) => {body};\n}}\n"
    )
}

#[test]
fn a_part_counts_wherever_the_first_page_draws_it() -> Fine {
    let [.., flutter, _] = &KINDS;
    let page = widget("BillPage", "BillBody()");
    let body = widget("BillBody", "AppTitle('Bills')");
    let files = [
        flutter.part,
        (flutter.page.0, page.as_str()),
        ("shop/lib/bill_body.dart", body.as_str()),
    ];
    passes(&check(&with("first-far", &[flutter.settings], &files)?)?);

    let part = widget("AppSelect<T>", "Text('a')");
    let page = widget("BillPage", "AppSelect<List<int>>(1)");
    let files = [
        ("shop/lib/ui/atoms/app_select.dart", part.as_str()),
        (flutter.page.0, page.as_str()),
    ];
    passes(&check(&with("first-typed", &[flutter.settings], &files)?)?);

    let nuxt = "{\"name\": \"web\", \"dependencies\": {\"nuxt\": \"4.0.0\"}}";
    let files = [
        (
            "web/components/atoms/AppTitle.vue",
            "<template><h1><slot /></h1></template>\n",
        ),
        (
            "web/pages/index.vue",
            "<template><AtomsAppTitle>Bills</AtomsAppTitle></template>\n",
        ),
    ];
    let repo = with("first-nuxt", &[("web/package.json", nuxt)], &files)?;
    passes(&check(&repo)?);
    Ok(())
}

#[test]
fn pages_of_a_server_and_screens_in_the_folder_of_the_library_are_old_pages_too() -> Fine {
    let old = [
        ("web/package.json", REACT),
        ("views/bills/index.html.erb", "<h1>Bills</h1>\n"),
        ("views/bills/show.html.erb", "<h1>Bill</h1>\n"),
    ];
    let new = [("web/src/pages/bill.tsx", BILL)];
    passes(&check(&with("first-server", &old, &new)?)?);

    let [.., flutter, _] = &KINDS;
    let old = [
        flutter.settings,
        ("shop/lib/ui/home/home_screen.dart", flutter.page.1),
        ("shop/lib/ui/sale/sale_screen.dart", flutter.page.1),
    ];
    let repo = with("first-ui-old", &old, &[flutter.page])?;
    passes(&check(&repo)?);
    // The same place is judged in a new app.
    let page = "shop/lib/ui/home/home_screen.dart";
    let new = [(page, flutter.page.1)];
    let repo = with("first-ui-new", &[flutter.settings], &new)?;
    stops(&check(&repo)?, page, "no design system yet");
    Ok(())
}

#[test]
fn a_page_with_another_name_or_a_lost_import_waits_too() -> Fine {
    let app =
        "import { Board } from \"./board\";\n\nexport function App() {\n  return <Board />;\n}\n";
    let files = [("web/src/App.tsx", app), ("web/src/board.tsx", BILL)];
    let mut files = files.to_vec();
    if let Some(board) = files.last_mut() {
        board.1 = "export function Board() {\n  return <h1>Bills</h1>;\n}\n";
    }
    let react = [("web/package.json", REACT)];
    let ran = check(&with("first-app", &react, &files)?)?;
    stops(&ran, "web/src/App.tsx", "no design system yet");

    let next = "{\"name\": \"web\", \"dependencies\": {\"next\": \"16.0.0\"}}";
    let files = [
        (
            "web/app/page.tsx",
            "export { default } from \"../src/bill\";\n",
        ),
        (
            "web/src/bill.tsx",
            "export default function Bill() {\n  return <h1>Bills</h1>;\n}\n",
        ),
    ];
    let ran = check(&with(
        "first-handed",
        &[("web/package.json", next)],
        &files,
    )?)?;
    stops(&ran, "web/app/page.tsx", "no design system yet");

    let page = "web/src/pages/bill.tsx";
    let lost = format!("import \"no-such-kit\";\n\n{BILL}");
    let ran = check(&with("first-lost", &react, &[(page, &lost)])?)?;
    stops(&ran, page, "no design system yet");
    Ok(())
}

#[test]
fn parts_that_only_look_like_parts_do_not_count() -> Fine {
    let react = [("web/package.json", REACT)];
    let (page, part) = (
        "web/src/pages/bill.tsx",
        "web/src/components/atoms/title.tsx",
    );
    let repo = with("first-looks", &react, &[(page, TITLED)])?;
    for fake in [
        "// styled\nexport function Title() {\n  return null;\n}\n",
        "export function Title() {\n  return <div />;\n}\n",
        "export function Title() {\n  return null;\n}\n\nexport function Note() {\n  return <p>a</p>;\n}\n",
    ] {
        put(&repo, part, fake)?;
        let ran = check(&repo)?;
        assert_eq!(first(&ran), [format!("{page} design-first")], "{fake}");
    }
    let [.., flutter, _] = &KINDS;
    let new = [(flutter.page.0, flutter.drawn)];
    let repo = with("first-boxes", &[flutter.settings], &new)?;
    for body in ["Container()", "const Column()"] {
        put(&repo, flutter.part.0, &widget("AppTitle", body))?;
        stops(&check(&repo)?, flutter.page.0, "empty shell");
    }
    put(
        &repo,
        flutter.part.0,
        &widget("AppTitle", "Container(color: ink)"),
    )?;
    passes(&check(&repo)?);
    Ok(())
}

#[test]
fn each_first_page_is_asked_and_a_few_loose_parts_are_no_grown_project() -> Fine {
    let start = [
        ("web/package.json", REACT),
        ("web/src/App.tsx", BILL),
        ("web/src/chart.tsx", BILL),
        ("web/src/menu.tsx", BILL),
    ];
    let new = [
        ("web/src/components/atoms/title.tsx", TITLE),
        ("web/src/pages/bill.tsx", TITLED),
        ("web/src/pages/buy.tsx", BILL),
        ("web/src/pages/sale.tsx", BILL),
    ];
    let ran = check(&with("first-each", &start, &new)?)?;
    let wanted = ["buy", "sale"].map(|name| format!("web/src/pages/{name}.tsx design-first"));
    assert_eq!(first(&ran), wanted, "{}", ran.said);
    Ok(())
}

#[test]
fn the_start_page_that_becomes_the_first_real_page_waits_too() -> Fine {
    let next = "{\"name\": \"web\", \"dependencies\": {\"next\": \"16.0.0\"}}";
    let start = "export default function Home() {\n  return <h1>Welcome</h1>;\n}\n";
    let page = "web/app/page.tsx";
    let real = "export default function Bills() {\n  const open = useOpenBills();\n  return (\n    <section>\n      <h1>Open bills</h1>\n      <ul>{open.map((bill) => <li key={bill.id}>{bill.amount}</li>)}</ul>\n    </section>\n  );\n}\n";
    let repo = with(
        "first-rewritten",
        &[("web/package.json", next), (page, start)],
        &[(page, real)],
    )?;
    stops(&check(&repo)?, page, "no design system yet");
    put(&repo, page, &start.replace("Welcome", "Hello"))?;
    passes(&check(&repo)?);
    Ok(())
}

/// What the hook answers to an edit of these files, for Claude, Codex and Antigravity.
fn edits(repo: &Repo, file: &str, more: &str) -> Result<[String; 3], Box<dyn Error>> {
    let patch = format!("*** Begin Patch\n*** Add File: {file}\n+a\n{more}*** End Patch\n");
    let event = |tool: &str, input: Value| {
        json!({
            "session_id": "a", "cwd": repo.root, "hook_event_name": "PreToolUse",
            "tool_name": tool, "tool_input": input,
        })
    };
    let path = repo.root.join(file);
    let all = [
        event("Write", json!({ "file_path": path, "content": "a" })),
        event("apply_patch", json!({ "command": patch })),
        json!({
            "conversationId": "a", "workspacePaths": [repo.root], "cwd": repo.root,
            "hookEventName": "PreToolUse",
            "toolCall": { "name": "write_file", "args": { "Path": path } },
        }),
    ];
    let mut said = [String::new(), String::new(), String::new()];
    for (input, said) in all.iter().zip(&mut said) {
        let mut child = program()?
            .arg("hook")
            .current_dir(&repo.root)
            .env("XDG_DATA_HOME", &repo.xdg)
            .env_remove("CLAUDE_PROJECT_DIR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut into = child.stdin.take().ok_or("no input")?;
        into.write_all(input.to_string().as_bytes())?;
        drop(into);
        *said = text(&child.wait_with_output()?.stdout);
    }
    Ok(said)
}

#[test]
fn the_first_page_is_refused_before_it_is_written_in_each_client() -> Fine {
    let repo = based("first-hook", &json!({}), &[("web/package.json", REACT)])?;
    put(&repo, "AGENTS.md", &hard_eng::install::marked_block())?;
    let page = "web/src/pages/bill.tsx";
    for said in edits(&repo, page, "")? {
        assert!(
            said.contains("no design system yet") && said.contains("deny"),
            "{said}"
        );
    }
    let is_quiet = |all: [String; 3]| all.iter().all(String::is_empty);
    assert!(is_quiet(edits(&repo, "web/src/sum.ts", "")?));
    assert!(is_quiet(edits(
        &repo,
        "web/src/components/atoms/title.tsx",
        ""
    )?));
    let both = "*** Add File: web/src/components/atoms/title.tsx\n+a\n";
    let [_, patched, _] = edits(&repo, page, both)?;
    assert_eq!(patched, "");
    put(&repo, "web/src/components/atoms/title.tsx", TITLE)?;
    assert!(is_quiet(edits(&repo, page, "")?));

    fs::remove_dir_all(repo.root.join("web/src/components"))?;
    for name in ["home", "sale"] {
        put(&repo, &format!("web/src/pages/{name}.tsx"), BILL)?;
    }
    assert!(is_quiet(edits(&repo, page, "")?));
    Ok(())
}

#[test]
fn the_hook_leaves_the_files_of_a_server_alone() -> Fine {
    let server = "{\"name\": \"api\", \"dependencies\": {\"express\": \"5.0.0\"}}";
    let old = [
        ("api/package.json", server),
        (
            "frog/pubspec.yaml",
            "name: api\ndependencies:\n  dart_frog: ^1.0.0\n",
        ),
        ("web/package.json", REACT),
    ];
    let repo = based("first-hook-server", &json!({}), &old)?;
    put(&repo, "AGENTS.md", &hard_eng::install::marked_block())?;
    for file in [
        "api/routes/users.js",
        "api/src/pages/print.tsx",
        "frog/routes/index.dart",
        "web/src/routes/api/+server.js",
        "web/pages/api/pay.tsx",
        "web/emails/WelcomePage.tsx",
    ] {
        let all = edits(&repo, file, "")?;
        assert!(all.iter().all(String::is_empty), "{file}: {all:?}");
    }
    Ok(())
}
