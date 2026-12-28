//! The job `react` through the real `check`, with the pinned React Doctor.

mod command;
#[cfg(target_os = "linux")]
mod counted;
mod dart_project;
mod dart_sdk;
mod scratch;
mod support;

use dart_project::{Files, Project, git, said};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type Fine = Result<(), Box<dyn Error>>;

const MANIFEST: (&str, &str) = (
    "package.json",
    r#"{"name":"own","private":true,"dependencies":{"react":"19.3.1"}}"#,
);
const KEYED: &str = "export const List = ({ items }: { items: string[] }) => (
  <ul>
    {items.map((item, index) => (
      <li key={index}>{item}</li>
    ))}
  </ul>
);
";
const GOOD: &str = "export const Name = ({ name }: { name: string }) => <p>{name}</p>;\n";
const KEY: &str = "react-doctor/no-array-index-as-key";

/// The pinned React Doctor, as `hard-eng tools install react-doctor` put it into the data folder.
fn doctor() -> Result<PathBuf, Box<dyn Error>> {
    let version = hard_eng::react_doctor::VERSION;
    let folder = command::bun_dir()?.with_file_name("react-doctor");
    let program = folder
        .join(version)
        .join("node_modules/react-doctor/dist/cli.js");
    if !program.is_file() {
        return Err("run hard-eng tools install react-doctor first".into());
    }
    Ok(program)
}

/// A project whose packages are installed, because no other one has stored results.
fn plain(name: &str, base: Files) -> Result<Project, Box<dyn Error>> {
    let own = (".gitignore", "node_modules/\n");
    let project = Project::new(name, &[&[own], base].concat())?;
    let react = r#"{"name":"react","version":"19.3.1"}"#;
    project.edit(&[("node_modules/react/package.json", react)])?;
    Ok(project)
}

fn project(name: &str, base: Files, edits: Files) -> Result<Project, Box<dyn Error>> {
    let project = plain(name, base)?;
    project.tool("react-doctor", &doctor()?)?;
    project.edit(edits)?;
    Ok(project)
}

/// The places that the job names, each with its rule.
fn places(all: &str) -> Vec<String> {
    let lines = all.lines().filter(|line| line.ends_with("(react)"));
    lines
        .filter_map(|line| line.split_once(": ").map(|(place, _)| place.to_owned()))
        .collect()
}

fn started(all: &str) -> bool {
    all.contains("memory booking: starts, react project")
}

#[test]
fn a_new_fault_is_named_and_an_old_one_is_counted() -> Fine {
    let base = [MANIFEST, ("src/a.tsx", KEYED), ("src/far.tsx", KEYED)];
    let moved = format!("{GOOD}\n{KEYED}");
    let edits = [("src/a.tsx", moved.as_str()), ("src/b.tsx", KEYED)];
    let project = project("react-new", &base, &edits)?;
    let all = project.check()?;
    assert_eq!(places(&all), [format!("src/b.tsx:4 {KEY}")], "{all}");
    assert!(all.contains("react: 1 old finding"), "{all}");
    project.edit(&[("src/b.tsx", GOOD)])?;
    let all = project.check()?;
    assert!(places(&all).is_empty() && started(&all), "{all}");
    let trees = git(&project.root, &["worktree", "list", "--porcelain"])?;
    assert_eq!(trees.matches("worktree ").count(), 1, "{trees}");
    Ok(())
}

#[test]
fn a_public_file_and_a_table_that_each_person_can_read_are_named() -> Fine {
    let table = "create table public.notes (id uuid primary key, body text);\n";
    let edits = [
        ("public/debug.log", "a trace\n"),
        ("supabase/migrations/1_notes.sql", table),
    ];
    let all = project("react-public", &[MANIFEST, ("src/a.tsx", GOOD)], &edits)?.check()?;
    let wanted = [
        "public/debug.log:1 react-doctor/public-debug-artifact",
        "supabase/migrations/1_notes.sql:1 react-doctor/supabase-table-missing-rls",
    ];
    assert_eq!(places(&all), wanted, "{all}");
    Ok(())
}

#[test]
fn only_a_package_that_names_react_is_judged() -> Fine {
    let none = ("package.json", r#"{"name":"own","private":true}"#);
    let app = ("web/package.json", MANIFEST.1);
    let edits = [("src/a.tsx", KEYED)];
    let project = project("react-owner", &[none, app], &edits)?;
    let all = project.check()?;
    assert!(!started(&all) && places(&all).is_empty(), "{all}");
    project.edit(&[("web/src/b.tsx", KEYED)])?;
    let all = project.check()?;
    assert_eq!(places(&all), [format!("web/src/b.tsx:4 {KEY}")], "{all}");
    Ok(())
}

#[test]
fn a_comment_hides_no_finding() -> Fine {
    let hidden = KEYED.replace(
        "    {items",
        "    {/* react-doctor-disable-next-line */}\n    {items",
    );
    let hidden = format!("/* react-doctor-disable */\n{hidden}");
    let base = [MANIFEST, ("src/a.tsx", GOOD)];
    let all = project("react-comment", &base, &[("src/b.tsx", &hidden)])?.check()?;
    assert_eq!(places(&all), [format!("src/b.tsx:6 {KEY}")], "{all}");
    Ok(())
}

#[test]
fn the_same_state_starts_no_tool_again() -> Fine {
    let base = [MANIFEST, ("src/a.tsx", GOOD)];
    let project = project("react-stored", &base, &[("src/b.tsx", KEYED)])?;
    assert!(started(&project.check()?));
    let again = project.check()?;
    assert!(!started(&again), "{again}");
    assert_eq!(places(&again), [format!("src/b.tsx:4 {KEY}")], "{again}");
    project.edit(&[("src/b.tsx", GOOD)])?;
    assert!(started(&project.check()?));
    Ok(())
}

#[test]
fn a_kept_compiled_tool_does_not_grow_and_a_damaged_one_hides_no_finding() -> Fine {
    let base = [MANIFEST, ("src/a.tsx", GOOD)];
    let project = project("react-compiled", &base, &[("src/b.tsx", GOOD)])?;
    let versions = project
        .root
        .with_file_name("xdg/hard-eng/compiled-tools/react-doctor");
    let kept = versions.join(hard_eng::react_doctor::VERSION);
    let all = project.check()?;
    assert!(started(&all) && places(&all).is_empty(), "{all}");
    let mut first = files_under(&kept)?;
    assert!(
        !first.is_empty(),
        "nothing is kept in {}",
        hard_eng::git::path_text(&kept)?
    );
    // The tool ends before it has written all of it, so a few runs fill the folder.
    let mut is_full = false;
    for turn in 0..8 {
        project.edit(&[("src/b.tsx", &format!("{GOOD}// {turn}\n"))])?;
        assert!(started(&project.check()?));
        let now = files_under(&kept)?;
        is_full = now == first;
        first = now;
        if is_full {
            break;
        }
    }
    assert!(is_full, "each run adds files to the {} there", first.len());
    for (number, file) in first.iter().enumerate() {
        let bytes = fs::read(file)?;
        let half = bytes.get(..bytes.len() / 2).unwrap_or_default();
        let damaged = if number % 2 == 0 { half } else { b"no code" };
        fs::write(file, damaged)?;
    }
    project.edit(&[("src/b.tsx", KEYED)])?;
    let all = project.check()?;
    assert_eq!(places(&all), [format!("src/b.tsx:4 {KEY}")], "{all}");

    let before = versions.join("0.0.1");
    for is_late in [false, true] {
        fs::create_dir_all(&kept)?;
        fs::rename(&kept, &before)?;
        if is_late {
            fs::create_dir_all(&kept)?;
        }
        // A process of the run before can still write into the moved folder while it is removed, so the
        // next run takes the rest.
        for turn in 0..3 {
            let text = format!("{GOOD}// late {is_late} {turn}\n");
            project.edit(&[("src/b.tsx", &text)])?;
            assert!(started(&project.check()?));
            if !before.exists() {
                break;
            }
        }
        assert!(
            !before.exists(),
            "the older version stays, late write: {is_late}"
        );
    }
    Ok(())
}

fn files_under(folder: &Path) -> Result<BTreeSet<PathBuf>, Box<dyn Error>> {
    let mut found = BTreeSet::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            found.append(&mut files_under(&path)?);
        } else {
            found.insert(path);
        }
    }
    Ok(found)
}

#[test]
fn settings_count_for_the_base_too_and_a_change_of_them_is_named() -> Fine {
    let off = r#"{ "rules": { "react-doctor/no-array-index-as-key": "off" } }"#;
    let base = [MANIFEST, ("doctor.config.json", off), ("src/a.tsx", KEYED)];
    let changed = format!("{KEYED}\n{GOOD}");
    let edits = [("src/a.tsx", changed.as_str()), ("src/b.tsx", KEYED)];
    let project = project("react-settings", &base, &edits)?;
    let all = project.check()?;
    assert!(started(&all) && places(&all).is_empty(), "{all}");
    let told = "react: this change also changes the settings of React Doctor, so read that part: doctor.config.json";
    assert!(!all.contains(told), "{all}");
    project.edit(&[("doctor.config.json", "{}")])?;
    let all = project.check()?;
    assert!(all.contains(told), "{all}");
    assert_eq!(places(&all), [format!("src/b.tsx:4 {KEY}")], "{all}");
    assert!(all.contains("react: 1 old finding"), "{all}");
    Ok(())
}

#[test]
fn settings_that_are_a_program_are_refused_and_do_not_run() -> Fine {
    let program = "import { writeFileSync } from \"node:fs\";\nwriteFileSync(\"ran\", \"\");\nexport default {};\n";
    let edits = [("doctor.config.ts", program), ("src/a.tsx", GOOD)];
    let project = project("react-program", &[MANIFEST], &edits)?;
    let all = project.check()?;
    let told = "doctor.config.ts is a program, and check runs no code of the project";
    assert!(all.contains(told), "{all}");
    assert!(!project.root.join("ran").exists());
    Ok(())
}

#[test]
fn a_missing_react_doctor_is_owed_with_the_command() -> Fine {
    let project = plain("react-no-tool", &[MANIFEST])?;
    project.edit(&[("src/a.tsx", GOOD)])?;
    let all = project.check()?;
    let step = "react: not run, react-doctor is not installed. Next step: run hard-eng tools install react-doctor";
    assert!(all.contains(step), "{all}");
    assert!(all.contains("react (no-tool)"), "{all}");
    Ok(())
}

#[test]
fn a_comment_of_a_linter_is_never_changed_in_the_project() -> Fine {
    let line =
        "// eslint-disable-next-line no-console\nexport const say = () => console.info(1);\n";
    let text = format!("{line}{KEYED}");
    let project = project("react-source", &[MANIFEST], &[("src/a.tsx", &text)])?;
    let file = project.root.join("src/a.tsx");
    let before = fs::metadata(&file)?.modified()?;
    let all = project.check()?;
    assert!(!all.contains("a file changed during the run"), "{all}");
    assert_eq!(places(&all), [format!("src/a.tsx:6 {KEY}")], "{all}");
    assert_eq!(fs::read_to_string(&file)?, text);
    assert_eq!(fs::metadata(&file)?.modified()?, before);
    Ok(())
}

#[test]
fn a_changed_file_that_react_doctor_never_reads_stops_nothing() -> Fine {
    let packed = format!("export const a = [{}];\n", "1,".repeat(15_000));
    let edits = [
        ("src/__generated__/client.ts", "export const a = 1;\n"),
        ("public/lib.min.js", "var a=1;\n"),
        ("src/packed.js", packed.as_str()),
        ("tool.cjs", "module.exports = 1;\n"),
    ];
    let project = project("react-never-read", &[MANIFEST], &edits)?;
    let all = project.check()?;
    assert!(started(&all) && places(&all).is_empty(), "{all}");
    assert!(!all.contains("react: the result cannot"), "{all}");
    project.edit(&[("src/a.tsx", KEYED)])?;
    let all = project.check()?;
    assert_eq!(places(&all), [format!("src/a.tsx:4 {KEY}")], "{all}");
    Ok(())
}

#[test]
fn settings_in_the_manifest_are_named_when_they_change() -> Fine {
    let off = r#""reactDoctor":{"rules":{"react-doctor/no-array-index-as-key":"off"}},"private""#;
    let manifest = MANIFEST.1.replace("\"private\"", off);
    let project = project(
        "react-manifest",
        &[MANIFEST],
        &[("package.json", &manifest)],
    )?;
    let told = "also changes the settings of React Doctor, so read that part: package.json";
    let all = project.check()?;
    assert!(all.contains(told), "{all}");
    project.edit(&[("package.json", &MANIFEST.1.replace("own", "other"))])?;
    let all = project.check()?;
    assert!(!all.contains(told), "{all}");
    Ok(())
}

#[test]
fn a_report_that_is_not_whole_fails_the_job() -> Fine {
    for (name, word, why) in [
        (
            "react-left-check",
            "left",
            "react-doctor left out its check lint",
        ),
        ("react-error", "fault", "react-doctor did not end its work"),
        ("react-silent", "silent", "react-doctor judged nothing"),
    ] {
        let file = format!("src/{word}.tsx");
        let all = told(name, &[MANIFEST], &[(&file, GOOD)])?;
        assert!(all.contains(why), "{word}: {all}");
    }
    Ok(())
}

#[test]
fn the_answer_of_the_base_belongs_to_the_changed_files() -> Fine {
    let base = [MANIFEST, ("src/a.tsx", KEYED), ("src/b.tsx", KEYED)];
    let more = format!("{KEYED}\n{GOOD}");
    let project = project("react-base-files", &base, &[("src/a.tsx", &more)])?;
    let all = project.check()?;
    assert!(all.contains("react: 1 old finding,"), "{all}");
    project.edit(&[("src/b.tsx", &more)])?;
    let all = project.check()?;
    assert!(places(&all).is_empty(), "{all}");
    assert!(all.contains("react: 2 old findings"), "{all}");
    Ok(())
}

const LAYOUT: &str = "export const metadata = { title: \"Shop\" };\n\nexport default function Layout({ children }: { children: unknown }) {\n  return children;\n}\n";
const PAGE: &str = "export default function Page() {\n  return <p>Shop</p>;\n}\n";
const UNTITLED: &str = "react-doctor/nextjs-missing-metadata";

/// A Next.js project whose layout gives the title of its page.
fn shop(name: &str, more: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
    let next = MANIFEST
        .1
        .replace("\"react\":", "\"next\": \"16.0.0\", \"react\":");
    let mut base = vec![
        ("package.json", next.as_str()),
        ("src/app/shop/layout.tsx", LAYOUT),
        ("src/app/shop/page.tsx", PAGE),
    ];
    base.extend(more);
    project(name, &base, &[])
}

#[test]
fn a_fault_that_a_layout_makes_in_its_page_is_named() -> Fine {
    let project = shop("react-layout", &[("src/app/old/page.tsx", PAGE)])?;
    let bare = LAYOUT.split_once("\n\n").ok_or("no parts")?.1;
    project.edit(&[("src/app/shop/layout.tsx", bare)])?;
    let all = project.check()?;
    assert!(all.contains(UNTITLED), "{all}");
    assert_eq!(places(&all).len(), 1, "{all}");
    assert!(
        places(&all)[0].starts_with("src/app/shop/page.tsx:"),
        "{all}"
    );
    Ok(())
}

#[test]
fn an_old_fault_in_a_file_that_imports_the_changed_one_stops_nothing() -> Fine {
    let user = format!("import {{ Name }} from \"./name\";\n\nexport const Two = Name;\n{KEYED}");
    let base = [
        MANIFEST,
        ("src/name.tsx", GOOD),
        ("src/user.tsx", &user),
        ("src/far.tsx", KEYED),
    ];
    let edit = format!("{GOOD}\nexport const more = 1;\n");
    let all = project("react-importer", &base, &[("src/name.tsx", &edit)])?.check()?;
    assert!(places(&all).is_empty(), "{all}");
    assert!(all.contains("react: 1 old finding,"), "{all}");
    Ok(())
}

#[test]
fn a_file_that_very_many_import_starts_no_reading_of_them() -> Fine {
    let user = format!("import {{ Name }} from \"./name\";\n\nexport const Two = Name;\n{KEYED}");
    let names: Vec<String> = (0..=50).map(|one| format!("src/user{one}.tsx")).collect();
    let mut base = vec![MANIFEST, ("src/name.tsx", GOOD)];
    base.extend(names.iter().map(|name| (name.as_str(), user.as_str())));
    let edit = format!("{GOOD}\nexport const more = 1;\n");
    let all = project("react-many", &base, &[("src/name.tsx", &edit)])?.check()?;
    assert!(started(&all) && !all.contains("old finding"), "{all}");
    Ok(())
}

#[test]
fn a_very_large_old_file_stops_no_change_and_is_named() -> Fine {
    let large = format!(
        "export const d = [\n{}];\n",
        "  \"aaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\n".repeat(32_000)
    );
    let base = [
        MANIFEST,
        ("public/worker.js", &large),
        ("src/large.tsx", &large),
    ];
    let project = project("react-large", &base, &[("src/b.tsx", GOOD)])?;
    let all = project.check()?;
    assert!(started(&all) && places(&all).is_empty(), "{all}");
    assert!(!all.contains("react: the result cannot"), "{all}");
    assert!(
        all.contains("did not compare all files for copied markup"),
        "{all}"
    );
    assert!(all.contains("public/worker.js"), "{all}");
    let more = format!("{large}{KEYED}");
    project.edit(&[("src/b.tsx", KEYED), ("src/large.tsx", &more)])?;
    let all = project.check()?;
    let line = more.lines().count() - 3;
    assert_eq!(
        places(&all),
        [
            format!("src/b.tsx:4 {KEY}"),
            format!("src/large.tsx:{line} {KEY}")
        ],
        "{all}"
    );
    Ok(())
}

/// A component with enough markup to count as a copy of another one.
fn copied(name: &str) -> String {
    let rows = (0..12).map(|one| {
        format!("<li className=\"i{one}\">\n<b className=\"b{one}\">Name</b>\n<span>{{name}}</span>\n</li>\n")
    });
    let rows: String = rows.collect();
    format!(
        "export function {name}({{ name }}: {{ name: string }}) {{\n  return (\n    <section className=\"a\">\n<ul className=\"l\">\n{rows}</ul>\n</section>\n  );\n}}\n"
    )
}

#[test]
fn a_new_copy_of_markup_that_has_old_copies_is_named_in_its_file() -> Fine {
    let (one, two, three) = (copied("One"), copied("Two"), copied("Three"));
    let base = [MANIFEST, ("src/a.tsx", &one), ("src/b.tsx", &two)];
    let all = project("react-copies", &base, &[("src/c.tsx", &three)])?.check()?;
    assert_eq!(
        places(&all),
        ["src/c.tsx:3 react-doctor/duplicate-jsx-subtree"],
        "{all}"
    );
    Ok(())
}

#[test]
fn a_change_that_takes_one_of_three_old_copies_away_passes() -> Fine {
    let (one, two, three) = (copied("One"), copied("Two"), copied("Three"));
    let base = [
        MANIFEST,
        ("src/a.tsx", one.as_str()),
        ("src/b.tsx", &two),
        ("src/c.tsx", &three),
    ];
    let all = project("react-copies-less", &base, &[("src/a.tsx", GOOD)])?.check()?;
    assert!(started(&all) && places(&all).is_empty(), "{all}");
    Ok(())
}

#[test]
fn a_copy_that_goes_makes_no_other_one_new_in_a_file_that_is_read_too() -> Fine {
    let user = |text: &str| format!("import \"./a\";\n{text}");
    let (one, two) = (copied("One"), copied("Two"));
    let twice = format!("{one}{two}");
    let near = user(&copied("Near"));
    let base = [
        MANIFEST,
        ("src/a.tsx", twice.as_str()),
        ("src/b.tsx", &near),
        ("src/c.tsx", &copied("Far")),
    ];
    let project = project("react-copies-near", &base, &[("src/a.tsx", &two)])?;
    let all = project.check()?;
    assert!(started(&all) && places(&all).is_empty(), "{all}");
    let touched = format!("{near}\nexport const more = 1;\n");
    project.edit(&[("src/a.tsx", GOOD), ("src/b.tsx", &touched)])?;
    let all = project.check()?;
    assert!(started(&all) && places(&all).is_empty(), "{all}");
    Ok(())
}

#[test]
fn a_new_copy_is_named_beside_an_old_one_in_a_file_that_is_read_too() -> Fine {
    let (old, new) = (copied("Old"), copied("New"));
    let base = [
        MANIFEST,
        ("src/a.tsx", old.as_str()),
        ("src/b.tsx", &copied("Two")),
    ];
    let touched = format!("{old}\nexport const more = 1;\n");
    let edits = [("src/a.tsx", touched.as_str()), ("src/c.tsx", &new)];
    let all = project("react-copies-beside", &base, &edits)?.check()?;
    assert_eq!(
        places(&all),
        ["src/c.tsx:3 react-doctor/duplicate-jsx-subtree"],
        "{all}"
    );
    Ok(())
}

#[test]
fn an_old_copy_with_a_new_name_or_one_more_element_around_it_is_old() -> Fine {
    let base = format!("{}{}", copied("One"), copied("Two"));
    let wrapped = copied("New")
        .replace("    <section", "    <div>\n<section")
        .replace("</section>\n", "</section>\n</div>\n");
    let edit = format!("{}{wrapped}", copied("One"));
    let all = project(
        "react-copies-name",
        &[MANIFEST, ("src/a.tsx", &base)],
        &[("src/a.tsx", &edit)],
    )?
    .check()?;
    assert!(started(&all) && places(&all).is_empty(), "{all}");
    Ok(())
}

/// Says with which words it was started.
const STAND_IN: &str = r#"
import { writeFileSync } from "node:fs";
const args = process.argv.slice(2);
const out = args[args.indexOf("--json-out") + 1];
const files = args.filter((arg) => arg.startsWith("./")).map((arg) => arg.slice(2));
const judged = files.filter((file) => !file.includes("skip"));
const finding = {
  filePath: "package.json", plugin: "told", rule: "args", line: 1,
  message: args.filter((arg) => !arg.startsWith("/")).join(" "),
};
const has = (word) => files.some((file) => file.includes(word));
const skippedChecks = has("left") ? ["lint"] : [];
const project = { complete: files.length > 0, analyzedFiles: judged, skippedChecks };
if (has("silent")) process.exit();
writeFileSync(out, JSON.stringify({
  schemaVersion: 3, version: "VERSION", ok: !has("fault"), error: null,
  projects: [project], diagnostics: [finding],
}));
setInterval(() => {}, 1000);
"#;

fn told(name: &str, base: Files, edits: Files) -> Result<String, Box<dyn Error>> {
    let project = plain(name, base)?;
    let program = project.root.with_file_name("stand-in.mjs");
    let version = hard_eng::react_doctor::VERSION;
    fs::write(&program, STAND_IN.replace("VERSION", version))?;
    project.tool("react-doctor", &program)?;
    project.edit(edits)?;
    project.check()
}

#[test]
fn the_score_of_packages_is_asked_only_when_they_change() -> Fine {
    let base = [("package.json", "{}\n"), ("web/package.json", MANIFEST.1)];
    let all = told("react-no-score", &base, &[("web/src/a.tsx", GOOD)])?;
    let lint = "./src/a.tsx --no-supply-chain --blocking warning --no-respect-inline-disables";
    let rest = "--no-lint --no-dead-code --scope full --no-supply-chain --blocking warning";
    assert!(all.contains(lint) && all.contains(rest), "{all}");
    let all = told(
        "react-score",
        &base[..1],
        &[("web/package.json", MANIFEST.1)],
    )?;
    let rest = "--no-lint --no-dead-code --scope full --blocking warning";
    assert!(all.contains(rest) && !all.contains("./"), "{all}");
    Ok(())
}

#[test]
fn a_file_that_react_doctor_leaves_out_fails_the_job() -> Fine {
    let edits = [("src/skip.tsx", GOOD)];
    let all = told("react-left-out", &[MANIFEST], &edits)?;
    let why = "react-doctor did not judge src/skip.tsx";
    assert!(all.contains(why), "{all}");
    Ok(())
}

fn turn_end(project: &Project, session: &str) -> Result<String, Box<dyn Error>> {
    let input = serde_json::json!({
        "session_id": session,
        "cwd": project.root,
        "hook_event_name": "Stop",
        "stop_hook_active": false,
    });
    let file = project.root.with_file_name("input");
    fs::write(&file, input.to_string())?;
    let mut hook = project.program()?;
    let hook = hook.arg("hook").stdin(fs::File::open(&file)?);
    Ok(said(&hook.output()?))
}

#[test]
fn a_turn_end_starts_no_react_doctor_and_uses_an_answer_that_is_there() -> Fine {
    let block = hard_eng::install::marked_block();
    let base = [MANIFEST, ("AGENTS.md", &block)];
    let project = project("react-turn-end", &base, &[("src/a.tsx", KEYED)])?;
    let main = "refs/remotes/origin/main";
    git(&project.root, &["update-ref", main, "HEAD"])?;
    let head = "refs/remotes/origin/HEAD";
    git(&project.root, &["symbolic-ref", head, main])?;
    let data = project.root.with_file_name("xdg/hard-eng");
    let kingfisher = project.root.with_file_name("scanners/kingfisher");
    let rules = hard_eng::secrets::rules_folder(&data, &kingfisher);
    fs::create_dir_all(&rules)?;
    fs::write(rules.join("rules.vscdb"), "")?;
    command::link_tree(&command::bun_dir()?, &data.join("tools/bun"))?;
    let all = turn_end(&project, "one")?;
    assert!(!started(&all) && places(&all).is_empty(), "{all}");
    assert_eq!(places(&project.check()?).len(), 1);
    let all = turn_end(&project, "two")?;
    assert!(!started(&all) && all.contains("\"block\""), "{all}");
    assert!(all.contains(&format!("src/a.tsx:4 {KEY}")), "{all}");
    Ok(())
}

#[test]
fn the_start_of_react_doctor_is_held_by_the_lock() -> Fine {
    let lock = hard_eng::tools::embedded_lock()?;
    let tool = lock.tools.get("react-doctor").ok_or("no entry")?;
    assert_eq!(tool.version, hard_eng::react_doctor::VERSION);
    let parts = tool.platforms.values().flat_map(|artifact| &artifact.more);
    for part in tool.more.iter().chain(parts) {
        assert!(part.url.starts_with("https://registry.npmjs.org/"));
        assert!(Path::new(&part.into).starts_with("node_modules"));
    }
    Ok(())
}

/// The scripts and tests that the change does not touch: the program must not parse them all.
#[cfg(target_os = "linux")]
fn grow(project: &mut Project) -> Fine {
    for number in 0..500 {
        let line = |at: usize| {
            format!(
                "export const v{number}x{at} = (a: number) => [a, {{ b: a * {number} }}, [{at}, a - {at}]];\n"
            )
        };
        let body: String = (0..120).map(line).collect();
        let (file, start) = if number % 2 == 0 {
            (format!("src/part{number}.ts"), "")
        } else {
            let start = "import { expect, test } from \"bun:test\";\n";
            (format!("src/part{number}.test.ts"), start)
        };
        project.edit(&[(&file, &format!("{start}{body}"))])?;
    }
    project.edit(&[("src/a.tsx", GOOD)])?;
    project.commit()
}

#[cfg(target_os = "linux")]
#[test]
fn the_own_work_of_a_check_follows_the_change_and_not_the_size_of_the_project() -> Fine {
    use counted::{BUSY, Cost, Counted, slower};
    let mut project = project("react-own-work", &[MANIFEST, ("src/a.tsx", GOOD)], &[])?;
    let watch = Counted::new(project.root.with_file_name("watch"))?;
    let check = |project: &Project, turn: u8, first: &str| -> Result<Cost, Box<dyn Error>> {
        project.edit(&[("src/a.tsx", &format!("{KEYED}// {turn}\n"))])?;
        let mut command = watch.after(&project.program()?, &format!("exec 2>&1\n{first}"))?;
        command.args(["check", "--base", &project.base]);
        command.current_dir(&project.root);
        let cost = watch.run(command, "")?;
        let named = places(&cost.out);
        assert_eq!(named, [format!("src/a.tsx:4 {KEY}")], "{}", cost.out);
        Ok(cost)
    };
    check(&project, 0, "")?;
    let small = check(&project, 1, "")?;
    grow(&mut project)?;
    let large = check(&project, 2, "")?;
    // A slow machine can ask Git twice more in the small project, whose files are younger. Only more
    // work in the large one is a fault.
    let starts = small.git.len().min(large.git.len());
    let most = (starts, small.ticks + 100);
    let say = |cost: &Cost| slower("a check", &cost.git, cost.ticks, most);
    assert!(large.git.len() <= small.git.len(), "{:?}", large.git);
    assert_eq!((say(&large), large.code), (None, small.code));
    // Only its time counts here: it can miss the two starts that the runs before it had.
    let busy = check(&project, 3, &BUSY.repeat(9))?;
    let most = (busy.git.len(), most.1);
    let said = slower("a check", &busy.git, busy.ticks, most).unwrap_or_default();
    assert!(said.contains("processor time"), "{said}");
    Ok(())
}
