//! The own rules that need the screen folders of `hard-eng.json`.

use super::ws::{Repo, git, ready, text};
use super::{Fine, at, check, put};
use hard_eng::record::Outcome;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;

fn settings(screens: &Value) -> String {
    let units = json!([{"name": "app-one", "path": "packages/app-one"}]);
    let mut file = json!({"schema_version": 1, "deploy_units": units});
    if !screens.is_null() {
        file["screens"] = screens.clone();
    }
    format!("{file}\n")
}

fn both() -> Value {
    json!({"pages": ["web/app"], "library": ["web/ui"]})
}

/// A project whose base names these screen folders and holds these files.
fn based(name: &str, screens: &Value, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    put(&repo, "hard-eng.json", settings(screens))?;
    for (path, body) in files {
        put(&repo, path, body)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(repo)
}

fn put_all(repo: &Repo, files: &[(&str, &str)]) -> Fine {
    for (path, body) in files {
        put(repo, path, body)?;
    }
    Ok(())
}

/// The findings and notes of `own-rules`. Other jobs judge these files too, so only its result is asked.
fn assert_own(repo: &Repo, wanted: &[String], passed: bool) -> Fine {
    let ran = check(repo)?;
    let mut found = ran.own();
    found.sort_unstable();
    let mut wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
    wanted.sort_unstable();
    assert_eq!(found, wanted, "{}", ran.said);
    let result = if passed {
        Outcome::Success
    } else {
        Outcome::Failure
    };
    assert_eq!(ran.result, Some(result), "{}", ran.said);
    Ok(())
}

/// The file, the good text, the bad text, the line and the rule.
const PAIRS: [(&str, &str, &str, usize, &str); 7] = [
    (
        "web/ui/atoms/Dot.tsx",
        "import \"./tone\";\nexport function Dot() {\n  return <span />;\n}\n",
        "import \"../organisms/Panel\";\nexport function Dot() {\n  return <span />;\n}\n",
        1,
        "ui-atomic-layers",
    ),
    (
        "web/app/send/page.tsx",
        "export default function Page() {\n  return <Button>Send</Button>;\n}\n",
        "export default function Page() {\n  return <button>Send</button>;\n}\n",
        2,
        "ui-base-elements-in-library",
    ),
    (
        "web/app/help/page.tsx",
        "export default function Page() {\n  return <Disclosure />;\n}\n",
        "export default function Page() {\n  return <details />;\n}\n",
        2,
        "ui-disclosure-part",
    ),
    (
        "web/app/list/page.tsx",
        "export default function Page({ isLoading }) {\n  return isLoading ? <ListSkeleton /> : <List />;\n}\n",
        "export default function Page({ isLoading }) {\n  return isLoading ? null : <List />;\n}\n",
        2,
        "ui-loading-states",
    ),
    (
        "web/app/card/page.tsx",
        "export default function Page() {\n  return <Card />;\n}\n",
        "export default function Page() {\n  return <div className=\"flex p-4\" />;\n}\n",
        2,
        "ui-screen-styling",
    ),
    (
        "web/app/tone/page.tsx",
        "export default function Page() {\n  return <Card fill={tone} />;\n}\n",
        "export default function Page() {\n  return <Card fill=\"#abc\" />;\n}\n",
        2,
        "ui-typed-values",
    ),
    (
        "web/app/lib/screen.dart",
        "Widget build() {\n  return AppCard();\n}\n",
        "Widget build() {\n  return Padding(padding: gap);\n}\n",
        2,
        "ui-screen-styling",
    ),
];

#[test]
fn each_screen_rule_fails_on_its_bad_form_and_passes_the_good_form() -> Fine {
    let repo = based("own-screen-pairs", &both(), &[])?;
    for (path, good, ..) in PAIRS {
        put(&repo, path, good)?;
    }
    assert_own(&repo, &[], true)?;
    for (path, _, bad, ..) in PAIRS {
        put(&repo, path, bad)?;
    }
    let wanted = PAIRS.map(|(path, _, _, line, rule)| at(path, line, rule));
    assert_own(&repo, &wanted, false)
}

const ROW: &str = "export function Row() {\n  return <div className=\"flex p-4\" />;\n}\n";

#[test]
fn a_route_handler_a_manifest_a_pdf_part_and_an_image_part_are_no_screens() -> Fine {
    let repo = based("own-screen-exempt", &both(), &[])?;
    put_all(
        &repo,
        &[
            (
                "web/app/api/send/route.ts",
                "export function GET() {\n  return new Response('<button>Send</button>');\n}\n",
            ),
            (
                "web/app/manifest.ts",
                "export default function manifest() {\n  return { theme_color: \"#000000\" };\n}\n",
            ),
            (
                "web/app/report/pdf.tsx",
                "import { Document } from \"@react-pdf/renderer\";\nimport { Table } from \"./table\";\nexport const Report = () => <Document><Table /></Document>;\n",
            ),
            (
                "web/app/report/table.tsx",
                "import { Row } from \"./row\";\nexport const Table = () => <Row />;\n",
            ),
            ("web/app/report/row.tsx", ROW),
            (
                "web/app/opengraph-image.tsx",
                "import { ImageResponse } from \"next/og\";\nimport { Row } from \"./badge\";\nexport default () => new ImageResponse(<Row />);\n",
            ),
            ("web/app/badge.tsx", ROW),
        ],
    )?;
    assert_own(&repo, &[], true)?;

    put(
        &repo,
        "web/app/both/page.tsx",
        "import { Row } from \"../report/row\";\nimport { Row as Badge } from \"../badge\";\nexport default () => <><Row /><Badge /></>;\n",
    )?;
    let wanted = ["web/app/report/row.tsx", "web/app/badge.tsx"]
        .map(|path| at(path, 2, "ui-screen-styling"));
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_class_text_in_a_constant_or_a_helper_of_the_screen_is_found() -> Fine {
    let repo = based("own-screen-constant", &both(), &[])?;
    put(
        &repo,
        "web/app/kept/page.tsx",
        "const BOX = \"flex p-4\";\nfunction tone() {\n  return \"rounded-lg bg-white\";\n}\nexport default () => <Card className={BOX} tone={tone()} />;\n",
    )?;
    let file = "web/app/kept/page.tsx";
    let wanted = [
        at(file, 1, "ui-screen-styling"),
        at(file, 3, "ui-screen-styling"),
        at(file, 3, "ui-typed-values"),
    ];
    assert_own(&repo, &wanted, false)
}

const OLD: &str = "export default function Page({ isLoading }) {\n  if (isLoading) return null;\n  return <button className=\"flex p-4\">Send</button>;\n}\n";

fn old_findings() -> String {
    "own-rules: 3 old findings on lines that this change does not touch".to_owned()
}

#[test]
fn an_old_finding_on_an_untouched_line_does_not_block() -> Fine {
    let file = "web/app/send/page.tsx";
    let repo = based("own-screen-old", &both(), &[(file, OLD)])?;
    repo.append(file, "export const size = 8;\n")?;
    assert_own(&repo, &[old_findings()], true)
}

#[test]
fn naming_the_folders_for_the_first_time_blocks_nothing_old() -> Fine {
    let file = "web/app/send/page.tsx";
    let layer = "web/ui/atoms/Dot.tsx";
    let dot = "import \"../organisms/Panel\";\nexport const Dot = () => <span />;\n";
    let files = [(file, OLD), (layer, dot)];
    let repo = based("own-screen-first", &Value::Null, &files)?;
    put(&repo, "hard-eng.json", settings(&both()))?;
    repo.append(file, "export const size = 8;\n")?;
    repo.append(layer, "export const size = 8;\n")?;
    let old = "own-rules: 4 old findings on lines that this change does not touch";
    assert_own(&repo, &[old.to_owned()], true)?;

    repo.append(file, "export const more = () => <details />;\n")?;
    let new = at(file, 6, "ui-disclosure-part");
    assert_own(&repo, &[new, old.to_owned()], false)
}

fn unread_rules(repo: &Repo) -> Result<BTreeSet<String>, Box<dyn Error>> {
    check(repo)?;
    let tree = super::ws::single_entry(&repo.records)?.ok_or("no records")?;
    let text = fs::read(tree.join("own-rules.evidence.json"))?;
    let evidence: Value = serde_json::from_slice(&text)?;
    let named = evidence["rules_not_read"].as_array().ok_or("no list")?;
    Ok(named
        .iter()
        .filter(|one| {
            one["why"]
                .as_str()
                .is_some_and(|why| why.contains("folder"))
        })
        .filter_map(|one| one["rule"].as_str().map(str::to_owned))
        .collect())
}

#[test]
fn a_library_part_is_no_screen_and_only_the_rules_with_a_folder_are_read() -> Fine {
    let library = json!({"library": ["web/ui"]});
    let repo = based("own-screen-library", &library, &[])?;
    put(
        &repo,
        "web/ui/Send.tsx",
        "export const Send = () => <button className=\"flex p-4\"><details /></button>;\n",
    )?;
    assert_own(&repo, &[], true)?;
    let screen_only = [
        "ui-base-elements-in-library",
        "ui-disclosure-part",
        "ui-screen-styling",
    ];
    let screen_only = screen_only.map(str::to_owned);
    assert_eq!(unread_rules(&repo)?, BTreeSet::from(screen_only));

    put(
        &repo,
        "hard-eng.json",
        settings(&json!({"pages": ["web/app"]})),
    )?;
    let unread = BTreeSet::from(["ui-atomic-layers".to_owned()]);
    assert_eq!(unread_rules(&repo)?, unread);

    put(&repo, "hard-eng.json", settings(&both()))?;
    assert_eq!(unread_rules(&repo)?, BTreeSet::new());
    Ok(())
}

#[test]
fn a_change_of_the_screen_folders_gives_a_new_run() -> Fine {
    let file = "web/app/send/page.tsx";
    let mut repo = based("own-screen-key", &Value::Null, &[])?;
    put(&repo, file, OLD)?;
    let absent = std::path::PathBuf::from("/absent/bun").into();
    let key = |repo: &Repo| -> Result<String, Box<dyn Error>> {
        let keys = hard_eng::check::keys(&repo.root, &repo.base, &absent)?;
        Ok(keys.jobs.get("own-rules").cloned().ok_or("no job")??)
    };
    let without = key(&repo)?;
    assert_eq!(check(&repo)?.result, Some(Outcome::Success));
    put(&repo, "hard-eng.json", settings(&both()))?;
    assert_ne!(key(&repo)?, without);
    assert_eq!(check(&repo)?.result, Some(Outcome::Failure));
    let listed = super::ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    assert!(text(&listed.stdout).contains("\"job\":\"own-rules\""));

    let head = key(&repo)?;
    git(&repo.root, &["stash", "-u"])?;
    put(&repo, "hard-eng.json", settings(&both()))?;
    git(&repo.root, &["commit", "-qam", "screens"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    git(&repo.root, &["stash", "pop"]).ok();
    put(&repo, file, OLD)?;
    assert_ne!(key(&repo)?, head);
    Ok(())
}

mod left_out;
