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
        stops(&check(&repo)?, page, "no new page draws a part");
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
        "no new page draws a part",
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
