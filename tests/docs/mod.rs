use super::ws::{Repo, git, ready, text};
use super::{Fine, check, commit, listed, put, weighed};
use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;

const README: &str = "README.md";
const SETUP: &str = "docs/setup.md";
const PAGE: &str = "# Set up\n\n## Step one\n\n## Step one\n\n## What's new & next\n\n## Größe\n\nUnder\n-----\n\n<a id=\"old-name\"></a>\n\n<h2 align=\"center\">In the middle</h2>\n";
const SKILL: &str = ".agents/skills/tidy/SKILL.md";
const HEADER: &str = "---\nname: tidy\ndescription: Tidies.\n---\n";

fn own(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    Ok(check(repo)?.own())
}

fn at(path: &str, line: usize, rule: &str) -> String {
    format!("{path}:{line} {rule} (own-rules)")
}

/// One paragraph for each line, so the first stands on line 3 and each other one two lines below.
fn page(lines: &[&str]) -> String {
    format!("# Sample\n\n{}\n", lines.join("\n\n"))
}

fn each_line(path: &str, count: usize, rule: &str) -> Vec<String> {
    (0..count)
        .map(|at| self::at(path, 3 + 2 * at, rule))
        .collect()
}

fn with(label: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(label)?;
    for (path, body) in files {
        put(&repo, path, body)?;
    }
    commit(&mut repo)?;
    Ok(repo)
}

fn remove(repo: &Repo, path: &str) -> Fine {
    Ok(fs::remove_file(repo.root.join(path))?)
}

/// The findings about documents, without the notes.
fn judged(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    let mut found = own(repo)?;
    found.retain(|line| line.contains(" doc-"));
    Ok(found)
}

#[test]
fn a_link_of_a_core_document_to_no_file_or_heading_blocks() -> Fine {
    let repo = with("docs-link-bad", &[(SETUP, PAGE)])?;
    let bad = [
        "[a](docs/gone.md)",
        "[a](docs/setup.md#gone)",
        "[a](#gone)",
        "[a](<docs/gone page.md>)",
        "![a](docs/gone.png \"Title\")",
        "[a](./gone/)",
        "[a](/docs/gone.md)",
        "[`a`](docs/gone.md?plain=1)",
        "[a](docs/setup.md#step-one-2)",
        "[a](packages/shared/src/gone.ts#L3)",
        "[a][b]",
        "[b]: docs/gone.md",
    ];
    put(&repo, README, page(&bad))?;
    let mut wanted = each_line(README, bad.len(), "doc-link");
    wanted.remove(bad.len() - 2);
    assert_eq!(own(&repo)?, wanted);

    remove(&repo, README)?;
    for name in [
        "packages/shared/AGENTS.md",
        ".github/copilot-instructions.md",
        ".claude/rules/one.md",
    ] {
        put(&repo, name, "[a](gone.md)\n")?;
    }
    assert_eq!(
        own(&repo)?,
        [
            at(".claude/rules/one.md", 1, "doc-link"),
            at(".github/copilot-instructions.md", 1, "doc-link"),
            at("packages/shared/AGENTS.md", 1, "doc-link"),
        ]
    );
    Ok(())
}

#[test]
fn a_link_that_opens_or_that_the_program_cannot_judge_passes() -> Fine {
    let mut repo = with(
        "docs-link-good",
        &[
            (SETUP, PAGE),
            ("docs/a b.md", "# A\n\n## हिन्दी\n\n<a name='Kept'></a>\n"),
            ("LICENSE", "Free.\n"),
            (".gitignore", "node_modules\n/dist\n"),
        ],
    )?;
    symlink("docs", repo.root.join("manual"))?;
    let library = repo.root.join("library");
    fs::create_dir(&library)?;
    git(&library, &["init", "-q"])?;
    git(&library, &["commit", "-q", "--allow-empty", "-m", "one"])?;
    let head = git(&library, &["rev-parse", "HEAD"])?;
    put(
        &repo,
        ".gitmodules",
        "[submodule \"library\"]\n\tpath = library\n\turl = https://example.invalid/library\n",
    )?;
    let entry = format!("160000,{head},library");
    git(
        &repo.root,
        &["update-index", "--add", "--cacheinfo", &entry],
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        README,
        page(&[
            "[a](docs/setup.md) [a](docs) [a](docs/) [a](./docs/../docs/setup.md) [a](LICENSE)",
            "[a](docs/setup.md#step-one) [a](docs/setup.md#step-one-1) [a](docs/setup.md#whats-new--next)",
            "[a](docs/setup.md#gr%C3%B6%C3%9Fe) [a](docs/setup.md#under) [a](docs/setup.md#old-name) [a](docs/setup.md#in-the-middle)",
            "[a](docs/a%20b.md) [a](<docs/a b.md>) [a](docs/a%20b.md#हिन्दी) [a](docs/a%20b.md#kept) [a](docs/setup) [a](#sample) [a](#top) [a](#)",
            "[a](https://example.invalid/gone.md) [a](mailto:a@example.invalid) [a](//example.invalid/gone) <https://example.invalid>",
            "[a](packages/shared/src/clock.ts#L3) [a](docs/setup.md#L3) [a](docs/setup.md?plain=1#under)",
            "`[a](docs/gone.md)` \\[a](docs/gone.md) <!-- [a](docs/gone.md) -->",
            "[a]({{ page }}/gone.md) [a](docs/$NAME.md) [a](docs/<name>.md) [a](docs/*.md) [a](path/to/file.md) [a](url)",
            "[a](../../issues) [a](/pricing) [a](dist/report.html) [a](node_modules/none/README.md)",
            "[a](manual/setup.md) [a](library/README.md)",
            "[c]: docs/gone.md",
            "[Note]: gone",
            "```md\n[a](docs/gone.md)\n```",
            "<!--\n[a](docs/gone.md)\n-->",
        ]),
    )?;
    for name in [
        "docs/adr/README.md",
        "docs/plans/README.md",
        "features/one/README.md",
        ".cache/README.md",
        "vendor/one/README.md",
        "docs/handover/README.md",
    ] {
        put(&repo, name, "[a](gone.md)\n")?;
    }
    put(
        &repo,
        "packages/shared/README.md",
        "<!-- @generated by a tool -->\n\n[a](gone.md)\n",
    )?;
    let left = "own-rules: 1 file not judged, written by a tool: packages/shared/README.md";
    assert_eq!(own(&repo)?, [left]);
    Ok(())
}

#[test]
fn a_change_that_breaks_a_link_of_an_unchanged_document_blocks_and_an_old_break_does_not() -> Fine {
    let links = page(&[
        "[a](docs/setup.md#step-one)",
        "[a](docs/old.md)",
        "[a](docs/gone.md)",
    ]);
    let mut repo = with(
        "docs-link-caused",
        &[
            (SETUP, PAGE),
            ("docs/old.md", "# Old\n"),
            (README, &links),
            (
                SKILL,
                &format!("{HEADER}\n[a](../../../docs/setup.md#under)\n"),
            ),
        ],
    )?;
    repo.edit(SETUP, |text| text.replace("Step", "Part"))?;
    assert_eq!(own(&repo)?, [at(README, 3, "doc-link")]);

    repo.edit(SETUP, |text| text.replace("Under", "Below"))?;
    git(&repo.root, &["mv", "docs/old.md", "docs/new.md"])?;
    assert_eq!(
        own(&repo)?,
        [
            at(SKILL, 6, "doc-link"),
            at(README, 3, "doc-link"),
            at(README, 5, "doc-link"),
        ]
    );
    commit(&mut repo)?;

    let old = |count: usize| super::old_line(count);
    repo.append(README, "\nMore words.\n")?;
    assert_eq!(own(&repo)?, [old(3)]);
    repo.append(README, "\n[a](docs/late.md)\n")?;
    assert_eq!(own(&repo)?, [at(README, 11, "doc-link"), old(3)]);
    git(&repo.root, &["checkout", "-q", README])?;
    repo.append(README, "\n[a](docs/new.md)\n")?;
    commit(&mut repo)?;
    fs::create_dir(repo.root.join("notes"))?;
    git(&repo.root, &["mv", README, "notes/README.md"])?;
    assert_eq!(own(&repo)?, [at("notes/README.md", 9, "doc-link"), old(3)]);
    Ok(())
}

#[test]
fn a_core_document_that_names_a_file_that_the_change_removed_blocks() -> Fine {
    let lines = [
        "Run `tools/old.sh` first.",
        "Run `sh ./tools/old.sh --all`.",
        "See `tools/old.sh:12`.",
        "All of `packages/shared/extra/` is old.",
        "Set it in `limits.json`.",
        "```sh\nsh tools/old.sh\n```",
        "```text\nlib/\n  extra/\n```",
        "Now `tools/new.sh`, `old.sh`, `sizes.json`, `tools/old.sh.bak`, `tools`, `local.json` and tools/old.sh.",
    ];
    let repo = with(
        "docs-removed-name",
        &[
            ("tools/old.sh", "echo old\n"),
            ("tools/new.sh", "echo new\n"),
            ("packages/shared/extra/one.txt", "1\n"),
            ("limits.json", "{}\n"),
            ("extra/two.txt", "2\n"),
            ("sizes.json", "{}\n"),
            ("local.json", "{}\n"),
            ("tools/sizes.json", "{}\n"),
            (README, &page(&lines)),
            ("packages/shared/README.md", "Read `extra/one.txt`.\n"),
            ("docs/adr/README.md", "Read `tools/old.sh`.\n"),
            ("docs/guide.md", "Read `tools/old.sh`.\n"),
        ],
    )?;
    for path in [
        "tools/old.sh",
        "packages/shared/extra/one.txt",
        "extra/two.txt",
        "limits.json",
        "sizes.json",
    ] {
        remove(&repo, path)?;
    }
    git(&repo.root, &["rm", "-q", "--cached", "local.json"])?;
    put(&repo, ".gitignore", "node_modules\nlocal.json\n")?;
    let mut wanted: Vec<String> = [3, 5, 7, 9, 11, 14]
        .map(|line| at(README, line, "doc-removed-name"))
        .into();
    wanted.push(at("packages/shared/README.md", 1, "doc-removed-name"));
    assert_eq!(own(&repo)?, wanted);
    Ok(())
}

#[test]
fn a_decision_whose_last_file_is_removed_blocks_and_a_replaced_one_does_not() -> Fine {
    let holds = "Status: Accepted\n**Applies to:** `tools/`, `src/`, `gone/`\n- Applies to: `./limits.json`\n\nRead `tools/old.sh`.\n";
    let repo = with(
        "docs-decision",
        &[
            ("tools/old.sh", "echo old\n"),
            ("tools-two/new.sh", "echo new\n"),
            ("src/one.txt", "1\n"),
            ("src/two.txt", "2\n"),
            ("limits.json", "{}\n"),
            ("docs/adr/0001-one.md", holds),
            (
                "docs/adr/0002-two.md",
                &holds.replace("Accepted", "Superseded by 0001"),
            ),
            (
                "docs/guide.md",
                "[a](adr/0001-one.md)\nApplies to: `tools/`\n",
            ),
        ],
    )?;
    remove(&repo, "src/one.txt")?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    remove(&repo, "tools/old.sh")?;
    remove(&repo, "limits.json")?;
    let wanted = [2, 3].map(|line| at("docs/adr/0001-one.md", line, "doc-removed-name"));
    assert_eq!(own(&repo)?, wanted);
    Ok(())
}

#[test]
fn a_decision_is_read_in_its_one_form_and_with_each_usual_status() -> Fine {
    let live = "# One\n\n## Status\n\nAccepted. It replaced the wiki.\n\n## Context\n\nA rejected way.\n\n";
    let line = "Applies to: `tools/`\n";
    let old = |status: &str| format!("# Two\n\n{status}\n\n{line}");
    let example = format!("{live}```md\nStatus: Superseded\n{line}```\n<!--\n{line}-->\n");
    let pages = [
        (
            "docs/adr/01.md",
            old("## Status\n\nSuperseded by [2](2.md)"),
        ),
        ("docs/adr/02.md", old("Status: Deprecated")),
        ("docs/adr/03.md", old("- **Status:** replaced by 0002")),
        ("docs/adr/04.md", example.clone()),
        ("docs/adr/05.md", example + line),
        (
            "docs/adr/06.md",
            format!("{live}Applies to: `tools/**`, `tools/*.sh`\n"),
        ),
        (
            "docs/adr/07.md",
            format!("{live}Applies to:\n- `src/`\n- Turned down: `tools/`\n"),
        ),
        (
            "docs/adr/08.md",
            old("## Status\n\nAccepted\n\nSuperseded by 2"),
        ),
        ("docs/adr/09.md", old("Status\n------\n\nObsolete")),
        ("docs/adr/10.md", old("| Status | Rejected |")),
        ("docs/adr/13.md", old("Status: Replaced")),
        ("docs/adr/16.md", old("> **Status:** Superseded by 1")),
        ("docs/adr/17.md", old("## 1. Status\n\nSuperseded")),
        ("docs/adr/18.md", old("superseded-by: 0001")),
        ("docs/adr/19.md", old("> Superseded by [1](01-near.md).")),
        (
            "docs/adr/20.md",
            old("| Status | Date |\n|---|---|\n| Superseded by 1 | 2026-01-01 |"),
        ),
        (
            "docs/adr/21.md",
            old(
                "Status: Accepted\nsuperseded-by: null\nSuperseded by: (none)\nThe queue was\nsuperseded by Kafka.",
            ),
        ),
        ("docs/adr/22.md", old("| Superseded by | - |")),
        ("docs/adr/23.md", format!("{live}Applies to: `kept/`\n")),
        (
            "docs/adr/14.md",
            old("## Status\n\nAccepted\n\nReplaced with 2"),
        ),
        (
            "docs/adr/15.md",
            format!("Status\n---\n\nAccepted\n\nContext\n---\n\nA rejected way.\n\n{line}"),
        ),
        (
            "docs/adr/11.md",
            format!(
                "{live}Applies to: `src/`\n- Turned down: keep `tools/`\n**Decision:** `tools/` goes.\n"
            ),
        ),
        (
            "docs/adr/12.md",
            format!("{live}Applies to: `lib/*.sql`, `lib/*.txt`\n"),
        ),
        ("web/docs/adr/09.md", format!("{live}Applies to: `lib/`\n")),
        (
            "web/docs/adr/08.md",
            format!("{live}Applies to: `ui/`, `tools/old.sh`\n"),
        ),
    ];
    let mut files = vec![
        ("tools/old.sh", "echo old\n"),
        ("src/one.txt", "1\n"),
        ("lib/one.sql", "1\n"),
        ("lib/one.txt", "1\n"),
        ("web/lib/one.txt", "1\n"),
        ("web/ui/one.txt", "1\n"),
        ("web/app.txt", "1\n"),
        ("kept/one.txt", "1\n"),
        ("docs/kept/one.txt", "1\n"),
    ];
    files.extend(pages.iter().map(|(path, text)| (*path, text.as_str())));
    let repo = with("docs-decision-forms", &files)?;
    remove(&repo, "tools/old.sh")?;
    remove(&repo, "web/ui/one.txt")?;
    remove(&repo, "lib/one.sql")?;
    remove(&repo, "docs/kept/one.txt")?;
    let wanted = [
        ("docs/adr/05.md", 18),
        ("docs/adr/15.md", 11),
        ("docs/adr/21.md", 9),
        ("docs/adr/22.md", 5),
        ("web/docs/adr/08.md", 11),
    ]
    .map(|(page, line)| at(page, line, "doc-removed-name"));
    assert_eq!(own(&repo)?, wanted);
    Ok(())
}

#[test]
fn a_changed_document_that_names_a_file_which_an_older_commit_removed_is_told() -> Fine {
    let old = "Read `packages/shared/src/gone.ts` and `packages/shared/src/moved.ts`.";
    let mut repo = with(
        "docs-removed-before",
        &[
            ("packages/shared/src/gone.txt", "1\n"),
            ("packages/shared/src/gone.ts", "export const gone = 1;\n"),
            ("packages/shared/src/moved.ts", "export const moved = 1;\n"),
            ("made/one.json", "{}\n"),
            (README, &page(&[old])),
        ],
    )?;
    remove(&repo, "packages/shared/src/gone.ts")?;
    remove(&repo, "packages/shared/src/gone.txt")?;
    remove(&repo, "made/one.json")?;
    fs::create_dir(repo.root.join("packages/shared/src/deep"))?;
    fs::create_dir_all(repo.root.join("extra/packages/shared/src"))?;
    fs::rename(
        repo.root.join("packages/shared/src/moved.ts"),
        repo.root.join("extra/packages/shared/src/moved.ts"),
    )?;
    put(&repo, ".gitignore", "node_modules\nmade/\n")?;
    commit(&mut repo)?;

    put(&repo, "SUPPORT.md", "Words.\n")?;
    assert_eq!(own(&repo)?, Vec::<String>::new(), "an unchanged document");
    let added = [
        old,
        "Read `packages/shared/src/gone.txt`.",
        "Made: `made/one.json`, never there: `packages/shared/src/new.ts`.",
    ];
    put(&repo, README, page(&added))?;
    assert_eq!(judged(&repo)?, [at(README, 5, "doc-removed-name")]);

    // A cut history knows nothing of that commit. The check says so, and its answer does not stay.
    let cut = repo.root.join(".git/shallow");
    fs::write(&cut, format!("{}\n", repo.base))?;
    let unknown = "not judged: whether README.md names a file that an older commit removed";
    for _ in 0..2 {
        let ran = check(&repo)?;
        assert!(!ran.said.contains("doc-removed-name"), "{}", ran.said);
        assert!(ran.said.contains(unknown), "{}", ran.said);
        assert!(ran.said.contains("git fetch --unshallow"), "{}", ran.said);
    }
    // A name that stands from the top folder, and an example, need no history.
    put(&repo, README, page(&["Words."]))?;
    let near = "packages/shared/README.md";
    let kept = fs::read_to_string(repo.root.join(near)).ok();
    put(
        &repo,
        near,
        "Read `extra/packages/shared/src/moved.ts` and `path/to/file.ts`.\n",
    )?;
    let ran = check(&repo)?;
    assert!(!ran.said.contains("not judged: whether"), "{}", ran.said);
    if let Some(kept) = kept {
        put(&repo, near, kept)?;
    }
    put(&repo, README, page(&added))?;
    fs::remove_file(&cut)?;
    let ran = check(&repo)?;
    assert!(!ran.said.contains(unknown), "{}", ran.said);
    let named = at(README, 5, "doc-removed-name");
    assert!(ran.own().contains(&named), "{}", ran.said);
    Ok(())
}

#[test]
fn a_document_that_names_code_which_the_change_took_away_blocks() -> Fine {
    let guide = page(&[
        "A tour mixes in `TourScreenMixin` and calls `startTour(tour_steps)`.",
        "Saving goes through `rows.saveAllRows()`, never `localStorage`.",
        "TourScreenMixin in plain words is not read.",
    ]);
    let tour = "export class TourScreenMixin {}\nexport const tour_steps = 3;\n";
    let save = "export const saveAllRows = (): number => 1;\n";
    let [tour_file, save_file, rows_file] =
        ["tour", "save", "rows"].map(|name| format!("packages/shared/src/{name}.ts"));
    let repo = with(
        "docs-lost-names",
        &[
            ("AGENTS.md", &guide),
            ("docs/guide.md", &guide),
            (&tour_file, tour),
            (&save_file, save),
        ],
    )?;
    let hit = |line: usize| at("AGENTS.md", line, "doc-removed-name");

    put(&repo, &save_file, "export const rows = 1;\n")?;
    put(&repo, &rows_file, save)?;
    assert_eq!(
        judged(&repo)?,
        Vec::<String>::new(),
        "the name moved to another file"
    );
    remove(&repo, &tour_file)?;
    assert_eq!(judged(&repo)?, [hit(3)]);
    put(
        &repo,
        "tour.yaml",
        "mixin: TourScreenMixin\nsteps: tour_steps\n",
    )?;
    assert_eq!(
        judged(&repo)?,
        Vec::<String>::new(),
        "a file of another kind holds it"
    );
    put(&repo, &rows_file, "export const count = 1;\n")?;
    assert_eq!(judged(&repo)?, [hit(5)], "the last place of the name went");
    put(&repo, "assets/saveAllRows.svg", "<svg/>\n")?;
    assert_eq!(
        judged(&repo)?,
        Vec::<String>::new(),
        "a path holds the name"
    );
    Ok(())
}

#[test]
fn a_document_that_forbids_a_name_or_names_the_platform_stays_when_the_last_use_goes() -> Fine {
    let guide = page(&[
        "Never use `localStorage` here.",
        "Keep the token in a cookie instead of `localStorage`.",
        "- No `dangerouslySetInnerHTML`.",
        "For a new list use `structuredClone`.",
        "Do not call\n`saveAllRows`. The helper `oldTimer_two` is gone.",
        "- Rows: never through `saveAllRows`\n- Time: `resetTimer` starts it again",
    ]);
    let save = "packages/shared/src/save.ts";
    let uses = "const kept = localStorage.getItem(\"a\");\nconst copy = structuredClone({});\nconst html = { dangerouslySetInnerHTML: 1 };\n";
    let makes = "export function saveAllRows() {}\nexport const oldTimer_two = 2;\nclass Clock {\n  resetTimer() {\n  }\n}\n";
    let repo = with(
        "docs-forbidden-names",
        &[("AGENTS.md", &guide), (save, &format!("{uses}{makes}"))],
    )?;
    put(&repo, save, "export const one = 1;\n")?;
    assert_eq!(judged(&repo)?, [at("AGENTS.md", 15, "doc-removed-name")]);
    Ok(())
}

#[test]
fn a_page_in_a_folder_that_a_flutter_app_carries_whole_needs_no_name() -> Fine {
    let assets = "name: app\nflutter:\n  assets:\n    - assets/legal/\n";
    let repo = with("docs-assets", &[("other/pubspec.yaml", assets)])?;
    put(&repo, "other/assets/legal/imprint.md", "# I\n")?;
    put(&repo, "other/assets/terms-old/imprint.md", "# I\n")?;
    let left = at("other/assets/terms-old/imprint.md", 1, "doc-not-named");
    assert_eq!(judged(&repo)?, [left]);
    Ok(())
}

#[test]
fn a_finding_says_what_the_document_names() -> Fine {
    let repo = with("docs-said", &[(SETUP, PAGE)])?;
    put(
        &repo,
        README,
        "[a](docs/setup.md) [b](docs/b.md) [c](c.md)\n",
    )?;
    let said = check(&repo)?.said;
    assert!(said.contains("`c.md`, `docs/b.md`"), "{said}");
    Ok(())
}

#[test]
fn a_header_of_a_tool_that_the_change_adds_switches_no_rule_for_documents_off() -> Fine {
    const MADE: &str = "<!-- @generated by a tool -->\n";
    let mut repo = with("docs-claimed", &[(SETUP, PAGE), (README, "# R\n")])?;
    let body = "# R\n\n[a](docs/gone.md)\n";
    put(&repo, README, format!("{MADE}{body}"))?;
    assert_eq!(judged(&repo)?, [at(README, 4, "doc-link")]);

    put(&repo, README, "# R\n")?;
    put(&repo, "packages/shared/README.md", format!("{MADE}{body}"))?;
    assert_eq!(judged(&repo)?, Vec::<String>::new(), "a new page of a tool");
    commit(&mut repo)?;
    put(
        &repo,
        "packages/shared/README.md",
        format!("{MADE}{body}{body}"),
    )?;
    assert_eq!(
        judged(&repo)?,
        Vec::<String>::new(),
        "an old page of a tool"
    );
    Ok(())
}

#[test]
fn a_page_that_a_skill_copies_into_another_project_is_not_judged_as_one_of_this_project() -> Fine {
    let repo = with("docs-skill-sample", &[(SETUP, PAGE)])?;
    let linked = format!("{HEADER}\n[a](templates/README.md) [b](assets/spec-template.md)\n");
    put(&repo, SKILL, &linked)?;
    for name in [
        "templates/README.md",
        "assets/spec-template.md",
        "evals/fixtures/one.md",
    ] {
        put(
            &repo,
            &format!(".agents/skills/tidy/{name}"),
            "[MIT](LICENSE)\n",
        )?;
    }
    assert_eq!(own(&repo)?, Vec::<String>::new());
    remove(&repo, ".agents/skills/tidy/templates/README.md")?;
    assert_eq!(own(&repo)?, [at(SKILL, 6, "doc-link")]);
    Ok(())
}

#[test]
fn a_command_that_no_manifest_near_the_document_holds_blocks() -> Fine {
    let repo = with(
        "docs-command",
        &[
            (
                "package.json",
                "{\"name\":\"top\",\"private\":true,\"type\":\"module\",\"workspaces\":[\"packages/*\"],\"scripts\":{\"seed\":\"true\",\"db:up\":\"true\"},\"devDependencies\":{\"@types/bun\":\"1.4.5\"}}\n",
            ),
            (
                "packages/shared/package.json",
                "{\"name\":\"@fixture/shared\",\"version\":\"1.0.0\",\"type\":\"module\",\"scripts\":{\"part\":\"true\"},\"exports\":\"./src/index.ts\"}\n",
            ),
            (
                "tools/bun.lock",
                "{\n  // one\n  \"packages\": {\n    \"typescript\": [\"typescript@5.9.0\", \"\", { \"bin\": { \"tsc\": \"bin/tsc\" } }, \"\"],\n    \"@one/tidy\": [\"@one/tidy@1.0.0\", \"\", { \"bin\": \"cli.js\", }, \"\"],\n  },\n}\n",
            ),
            (
                "Makefile",
                "NAME := one\n\nbuild: tidy\n\ttrue\n\ntidy:\n\ttrue\n",
            ),
        ],
    )?;
    let bad = [
        "Run `npm run none`.",
        "Run `$ CI=1 pnpm run none -- --all`.",
        "Run `bun install && bun run none`.",
        "Run `yarn run db:none`.",
        "Run `make none`.",
    ];
    put(&repo, README, page(&bad))?;
    assert_eq!(
        own(&repo)?,
        each_line(README, bad.len(), "doc-removed-name")
    );

    let good = page(&[
        "Run `npm run seed`, `pnpm run db:up -- --all`, `yarn run seed`, `bun run part` and `make build`.",
        "Run `npm run <name>`, `npm run $NAME`, `bun run db:*`, `npm run env`, `npm run`, `make -C web none` and `make NAME=two`.",
        "Run `yarn run tsc`, `bun run tidy`, `bun run tools/none.ts`, `bun run --filter web none` and `cd web && npm run none`.",
        "Do not npm run none. Run `npm start` or `npm run 'none`.",
        "```sh\nnpm run none\n```",
    ]);
    put(&repo, README, &good)?;
    put(&repo, "docs/README.md", "Run `npm run part`.\n")?;
    put(&repo, "packages/shared/README.md", "Run `npm run seed`.\n")?;
    put(&repo, "packages/app-one/README.md", "Run `npm run part`.\n")?;
    assert_eq!(
        own(&repo)?,
        [at("packages/app-one/README.md", 1, "doc-removed-name")]
    );
    Ok(())
}

#[test]
fn a_change_that_removes_a_script_or_a_target_blocks_on_an_unchanged_document() -> Fine {
    let top = |script: &str| {
        format!(
            "{{\"name\":\"top\",\"private\":true,\"type\":\"module\",\"workspaces\":[\"packages/*\"],\"scripts\":{{\"{script}\":\"true\"}},\"devDependencies\":{{\"@types/bun\":\"1.4.5\"}}}}\n"
        )
    };
    let make = "build:\n\ttrue\n\ntidy:\n\ttrue\n";
    let words = page(&[
        "Run `yarn run seed`.",
        "Run `make tidy`.",
        "Run `npm run none` and `bun run tsc`.",
    ]);
    let mut repo = with(
        "docs-command-caused",
        &[
            ("package.json", &top("seed")),
            ("Makefile", make),
            (README, &words),
        ],
    )?;
    remove(&repo, "bun.lock")?;
    commit(&mut repo)?;
    put(&repo, "package.json", top("sow"))?;
    assert_eq!(own(&repo)?, [at(README, 3, "doc-removed-name")]);
    git(&repo.root, &["checkout", "-q", "package.json"])?;
    put(&repo, "Makefile", "build:\n\ttrue\n")?;
    assert_eq!(own(&repo)?, [at(README, 5, "doc-removed-name")]);
    for unsure in [
        "include more.mk\n",
        "%.txt:\n\ttrue\n",
        "$(NAMES):\n\ttrue\n",
    ] {
        put(&repo, "Makefile", unsure)?;
        assert_eq!(own(&repo)?, Vec::<String>::new(), "{unsure}");
    }
    Ok(())
}

#[test]
fn an_added_markdown_file_that_nothing_names_blocks() -> Fine {
    let repo = with(
        "docs-not-named",
        &[
            ("docs/past.md", "# Past\n"),
            ("docs/here.md", "# Here\n"),
            (
                "docs/list.txt",
                "far-notes.md notes.mdx docs/plain.txt docs/plain-old\n",
            ),
        ],
    )?;
    for path in ["notes.md", "docs/own.md", "docs/plain.md"] {
        put(&repo, path, format!("# This is {path}\n"))?;
    }
    git(&repo.root, &["mv", "docs/past.md", "docs/moved.md"])?;
    repo.append("docs/here.md", "\nMore.\n")?;
    let wanted =
        ["docs/own.md", "docs/plain.md", "notes.md"].map(|path| at(path, 1, "doc-not-named"));
    assert_eq!(own(&repo)?, wanted);

    put(
        &repo,
        "docs/index.txt",
        "notes.md\nsee docs/own and `docs/plain`\n",
    )?;
    assert_eq!(own(&repo)?, Vec::<String>::new());

    for path in [
        "packages/shared/README.md",
        "SECURITY.md",
        "CHANGELOG.md",
        "docs/adr/one.md",
        "docs/plans/two.md",
        "docs/requirements.md",
        ".changeset/three.md",
        ".github/four.md",
        "tests/fixtures/five.md",
    ] {
        put(&repo, path, "# Known\n")?;
    }
    put(&repo, "posts/six.md", "---\ntitle: Six\n---\n\nText.\n")?;
    assert_eq!(own(&repo)?, Vec::<String>::new());

    put(&repo, "messages/errors/seven.md", "# Seven\n")?;
    put(&repo, "tools/words.py", "FOLDER = \"messages\"\n")?;
    let unread = at("messages/errors/seven.md", 1, "doc-not-named");
    assert_eq!(own(&repo)?, [unread.as_str()]);
    put(
        &repo,
        "tools/words.py",
        "import glob\n\nNAMES = glob.glob(\"messages/**/*.toml\")\n",
    )?;
    assert_eq!(own(&repo)?, [unread]);
    put(
        &repo,
        "tools/words.py",
        "import os\n\nNAMES = os.listdir(\"messages\")\n",
    )?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_skill_that_a_host_cannot_load_blocks_at_its_line() -> Fine {
    let repo = with("docs-skill", &[(SETUP, PAGE)])?;
    let long = |count: usize| format!("---\nname: tidy\ndescription: {}\n---\n", "é".repeat(count));
    for (body, line) in [
        ("# Tidy\n", Some(1)),
        ("---\nname: tidy\ndescription: Tidies.\n", Some(1)),
        ("---\nname: tidy\ndescription: Tidies: all\n---\n", Some(1)),
        ("---\n- tidy\n---\n", Some(1)),
        ("---\nname: other\ndescription: Tidies.\n---\n", Some(2)),
        ("---\ndescription: Tidies.\n---\n", Some(1)),
        ("---\nname: tidy\ndescription: ' '\n---\n", Some(3)),
        ("---\nname: tidy\n---\n", Some(1)),
        (long(1025).as_str(), Some(3)),
        (long(1024).as_str(), None),
        (HEADER, None),
        (
            "---\r\nname: tidy\r\ndescription: >\r\n  Tidies: all\r\n---\r\n",
            None,
        ),
        (
            "---\nname: tidy\ndescription: 'Tidies: --- all'\n---\n\n---\n",
            None,
        ),
    ] {
        put(&repo, SKILL, body)?;
        let wanted: Vec<String> = line
            .iter()
            .map(|line| at(SKILL, *line, "skill-form"))
            .collect();
        assert_eq!(own(&repo)?, wanted, "{body}");
    }
    Ok(())
}

#[test]
fn the_documents_of_an_own_skill_have_links_that_open_and_an_installed_skill_is_left_out() -> Fine {
    let repo = with("docs-skill-links", &[(SETUP, PAGE)])?;
    put(
        &repo,
        SKILL,
        format!("{HEADER}\n[a](parts/more.md) [a](../../../docs/setup.md)\n"),
    )?;
    let more = ".agents/skills/tidy/parts/more.md";
    put(&repo, more, "[a](../SKILL.md)\n\n[a](gone.md)\n")?;
    put(&repo, ".claude/skills/other/SKILL.md", "# Other\n")?;
    put(&repo, ".agents/skills/loose/notes.md", "[a](gone.md)\n")?;
    assert_eq!(
        own(&repo)?,
        [
            at(more, 3, "doc-link"),
            at(".claude/skills/other/SKILL.md", 1, "skill-form"),
        ]
    );
    put(
        &repo,
        "skills-lock.json",
        "{\"version\":1,\"skills\":{\"other\":{\"source\":\"a/b\"}}}\n",
    )?;
    put(
        &repo,
        ".hooks/hard-eng-source.json",
        "{\"files\":[\".agents/skills/tidy/SKILL.md\"]}\n",
    )?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn only_the_page_of_an_installed_skill_is_told_as_judged_by_no_job() -> Fine {
    const LEFT: &str = "not judged by any job: skills of agents";
    let repo = with("docs-skill-told", &[(SETUP, PAGE)])?;
    put(&repo, SKILL, HEADER)?;
    let said = check(&repo)?.said;
    assert!(!said.contains(LEFT), "{said}");

    put(
        &repo,
        "skills-lock.json",
        "{\"version\":1,\"skills\":{\"tidy\":{\"source\":\"a/b\"}}}\n",
    )?;
    let said = check(&repo)?.said;
    let line = format!("{LEFT}, 1 changed file, first {SKILL}");
    assert!(said.contains(&line), "{said}");
    Ok(())
}

#[test]
fn a_text_that_an_agent_cannot_read_whole_blocks_at_the_cut_and_an_old_one_may_not_grow() -> Fine {
    const MORE: &str = ".agents/skills/tidy/parts/more.md";
    const CLAUDE: &str = ".claude/skills/tidy/SKILL.md";
    let linked = format!("{HEADER}\n[more](parts/more.md)\n");
    let repo = with(
        "docs-skill-size",
        &[(SETUP, PAGE), (SKILL, &linked), (MORE, "Words.\n")],
    )?;
    let sized =
        |start: &str, size: usize| format!("{start}{}\n", "a".repeat(size - start.len() - 1));
    let cut = linked.lines().count() + 1;
    for (path, start, size, line) in [
        (SKILL, linked.as_str(), 8_000, None),
        (SKILL, linked.as_str(), 8_001, Some(cut)),
        (MORE, "Words.\n", 36_000, None),
        (MORE, "Words.\n", 36_001, Some(2)),
        (CLAUDE, linked.as_str(), 8_001, Some(cut)),
        ("AGENTS.md", "Words.\n", 8_000, None),
        ("AGENTS.md", "Words.\n", 8_001, Some(2)),
        ("packages/shared/CLAUDE.md", "Words.\n", 8_001, Some(2)),
    ] {
        put(&repo, SKILL, &linked)?;
        put(&repo, MORE, "Words.\n")?;
        put(&repo, CLAUDE, &linked)?;
        put(&repo, "AGENTS.md", "Words.\n")?;
        put(&repo, ".claude/skills/tidy/parts/more.md", "Words.\n")?;
        put(&repo, path, sized(start, size))?;
        let wanted: Vec<String> = line
            .iter()
            .map(|line| at(path, *line, "agent-text-size"))
            .collect();
        assert_eq!(own(&repo)?, wanted, "{path} {size}");
    }

    let mut repo = repo;
    let long = format!("{linked}{}", "Words.\n".repeat(1_500));
    put(&repo, SKILL, &long)?;
    commit(&mut repo)?;
    let line = |at: usize| {
        long.lines()
            .take(at)
            .map(|line| line.len() + 1)
            .sum::<usize>()
    };
    for (at, words, grows) in [
        (cut, "a\n".repeat(20), true),
        (1_100, "b\n".to_owned(), false),
        (1_140, String::new(), false),
    ] {
        let start = long.get(..line(at)).unwrap_or_default();
        let end = long.get(line(at) + 7..).unwrap_or_default();
        put(&repo, SKILL, format!("{start}{words}{end}"))?;
        assert_eq!(!own(&repo)?.is_empty(), grows, "{at}");
    }
    Ok(())
}

#[test]
fn an_edit_by_hand_of_an_installed_skill_is_judged_and_an_update_by_the_installer_is_not() -> Fine {
    const LOCK: &str = "skills-lock.json";
    const LEFT: &str = "not judged by any job: skills of agents";
    let lock = |hash: &str| {
        format!("{{\"version\":1,\"skills\":{{\"tidy\":{{\"computedHash\":\"{hash}\"}}}}}}\n")
    };
    let repo = with(
        "docs-skill-edited",
        &[(SETUP, PAGE), (SKILL, HEADER), (LOCK, &lock("one"))],
    )?;
    let edited = format!("{HEADER}\n[a](gone.md)\n");
    put(&repo, "NOTICE.md", "Words.\n")?;
    assert_eq!(own(&repo)?, Vec::<String>::new());

    put(&repo, SKILL, &edited)?;
    let line = edited.lines().count();
    assert_eq!(own(&repo)?, [at(SKILL, line, "doc-link")]);
    assert!(!check(&repo)?.said.contains(LEFT));

    put(&repo, SKILL, HEADER)?;
    let second = ".codex/skills/tidy/SKILL.md";
    put(&repo, second, &edited)?;
    assert_eq!(own(&repo)?, Vec::<String>::new(), "a new folder");
    assert!(check(&repo)?.said.contains(LEFT));

    put(&repo, SKILL, &edited)?;
    put(&repo, LOCK, lock("two"))?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    assert!(check(&repo)?.said.contains(LEFT));
    Ok(())
}

#[test]
fn a_document_that_is_no_text_blocks_and_a_link_to_one_is_not_read() -> Fine {
    let repo = with("docs-unread", &[(SETUP, PAGE)])?;
    put(&repo, "AGENTS.md", b"# Caf\xe9\n")?;
    symlink("AGENTS.md", repo.root.join("CLAUDE.md"))?;
    assert_eq!(own(&repo)?, [at("AGENTS.md", 1, "unread-file")]);
    Ok(())
}

type Edit = fn(&Repo) -> Fine;

#[test]
fn the_list_check_and_verify_agree_on_when_a_document_needs_the_job() -> Fine {
    let mut repo = with(
        "docs-expected",
        &[
            (SETUP, PAGE),
            ("docs/other.md", "# Other\n"),
            ("docs/named.md", "# Named\n"),
            (README, "[a](docs/setup.md#under) [a](docs/other.md)\n"),
            (SKILL, HEADER),
            ("Makefile", "build:\n\ttrue\n"),
            ("notes.txt", "docs/late.md\n"),
        ],
    )?;
    let cases: [(&str, bool, Edit); 9] = [
        ("an ordinary page", false, |repo| {
            repo.append("docs/other.md", "\nMore.\n")
        }),
        ("a text file", false, |repo| {
            repo.append("notes.txt", "More.\n")
        }),
        ("a page with a linked heading", true, |repo| {
            repo.append(SETUP, "\nMore.\n")
        }),
        ("a core document", true, |repo| {
            repo.append(README, "\nMore.\n")
        }),
        ("a skill", true, |repo| repo.append(SKILL, "\nMore.\n")),
        ("a makefile", true, |repo| repo.append("Makefile", "\n")),
        ("an added page", true, |repo| {
            put(repo, "docs/late.md", "# Late\n")
        }),
        ("a removed page", true, |repo| remove(repo, "docs/named.md")),
        ("a removed file", true, |repo| remove(repo, "notes.txt")),
    ];
    for (label, is_due, change) in cases {
        change(&repo)?;
        let jobs = listed(&repo)?;
        assert_eq!(jobs.iter().any(|job| job == "own-rules"), is_due, "{label}");
        let ran = check(&repo)?;
        assert_eq!(ran.own(), Vec::<String>::new(), "{label}");
        assert_eq!(ran.result.is_some(), is_due, "{label}: {}", ran.said);
        assert_eq!(weighed(&ran.said)?, jobs.len(), "{label}: {}", ran.said);
        fs::remove_dir_all(&repo.records)?;
        let verified = repo.run("verify")?;
        let said = text(&verified.stdout) + &text(&verified.stderr);
        assert_eq!(weighed(&said)?, jobs.len(), "{label}: {said}");
        assert_eq!(said.contains("own-rules ("), is_due, "{label}: {said}");
        commit(&mut repo)?;
    }
    Ok(())
}

#[test]
fn a_link_that_writes_a_name_with_percent_signs_names_the_page() -> Fine {
    let repo = with("docs-named-encoded", &[(SETUP, PAGE)])?;
    for path in ["docs/a b.md", "docs/日本.md", "docs/c d.md"] {
        put(&repo, path, "# Page\n")?;
    }
    put(
        &repo,
        README,
        "[ab](docs/a%20b.md) [j](docs/%E6%97%A5%E6%9C%AC.md)\n",
    )?;
    assert_eq!(own(&repo)?, [at("docs/c d.md", 1, "doc-not-named")]);
    Ok(())
}

#[test]
fn a_page_that_a_documentation_site_lists_itself_needs_no_other_name() -> Fine {
    for (label, config, added) in [
        ("docusaurus", "docusaurus.config.js", "docs/start.md"),
        ("website", "website/docusaurus.config.ts", "docs/start.md"),
        ("vitepress", "docs/.vitepress/config.mts", "docs/start.md"),
        ("docsify", "docs/_sidebar.md", "docs/guide/start.md"),
        ("docsify-other", "manual/_sidebar.md", "manual/start.md"),
        ("mkdocs", "mkdocs.yml", "docs/start.md"),
        ("mkdocs-below", "site/mkdocs.yaml", "site/docs/start.md"),
    ] {
        let repo = with(&format!("docs-site-{label}"), &[(config, "a\n")])?;
        put(&repo, added, "# Start\n")?;
        put(&repo, "notes.md", "# Notes\n")?;
        assert_eq!(own(&repo)?, [at("notes.md", 1, "doc-not-named")], "{label}");
    }
    Ok(())
}

#[test]
fn a_page_with_a_well_known_name_or_in_a_folder_of_records_or_test_data_passes() -> Fine {
    let repo = with("docs-known", &[(SETUP, PAGE)])?;
    for path in [
        "docs/decisions/0001-use-x.md",
        "doc/architecture/decisions/0001-x.md",
        "docs/ADR/0001-x.md",
        "PULL_REQUEST_TEMPLATE.md",
        "docs/PULL_REQUEST_TEMPLATE.md",
        "ISSUE_TEMPLATE.md",
        "GEMINI.md",
        "AGENT.md",
        "WARP.md",
        "HISTORY.md",
        "RELEASES.md",
        "NEWS.md",
        "AUTHORS.md",
        "CONTRIBUTORS.md",
        "LICENSE-MIT.md",
        "PRIVACY_POLICY.md",
        "TERMS_AND_CONDITIONS.md",
        "CHANGELOG/1.md",
        "docs/index.md",
        "docs/guide/Index.md",
        "docs/SUMMARY.md",
        "docs/_sidebar.md",
        "test/cases/one.md",
        "tests/data/two.md",
        "src/__snapshots__/s.md",
        "Fixtures/three.md",
        "templates/app/notes.md",
    ] {
        put(&repo, path, "# Known\n")?;
    }
    put(
        &repo,
        "templates/app/README.md",
        "[a](gone.md) and `npm run serve`.\n",
    )?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    put(&repo, "loose-page.md", "# Loose\n")?;
    assert_eq!(own(&repo)?, [at("loose-page.md", 1, "doc-not-named")]);
    Ok(())
}

#[test]
fn a_heading_gives_the_name_that_github_gives_it() -> Fine {
    let target = "# Api\n\n## GET /users/{id}\n\n### Use {name}\n\n## <img src=\"x.png\" width=\"20\"> Installation\n\n## ![logo](a.png) Titled\n\n## <a name=\"q1\"></a> Question\n\nSetext\ntwo lines\n---\n\n## Noted[^1]\n\n## Own {#custom}\n\n[^1]: A note.\n";
    let repo = with("docs-slug", &[("docs/api.md", target), ("docs/a.png", "a")])?;
    let good = [
        "#get-usersid",
        "#get-users",
        "#use-name",
        "#-installation",
        "#installation",
        "#-titled",
        "#logo-titled",
        "#-question",
        "#setext-two-lines",
        "#noted1",
        "#noted",
        "#own-custom",
        "#custom",
        "#own",
    ];
    let links: Vec<String> = good.map(|it| format!("[a](docs/api.md{it})")).into();
    put(
        &repo,
        README,
        links.join(" ") + "\n\n[a](docs/api.md#none)\n",
    )?;
    assert_eq!(own(&repo)?, [at(README, 3, "doc-link")]);
    Ok(())
}

#[test]
fn a_route_and_a_name_that_still_stands_elsewhere_are_no_removed_file() -> Fine {
    let words = page(&[
        "Run `GET /api/users` or `curl -X POST /api/users`.",
        "Each package has `src/index.ts`.",
        "Run `/tools/old.sh`.",
    ]);
    let repo = with(
        "docs-route",
        &[
            ("api/users/index.ts", "1\n"),
            ("src/index.ts", "1\n"),
            ("tools/old.sh", "echo old\n"),
            (README, &words),
        ],
    )?;
    fs::create_dir_all(repo.root.join("server"))?;
    fs::create_dir_all(repo.root.join("packages/app"))?;
    git(&repo.root, &["mv", "api", "server/api"])?;
    git(&repo.root, &["mv", "src", "packages/app/src"])?;
    remove(&repo, "tools/old.sh")?;
    assert_eq!(own(&repo)?, [at(README, 7, "doc-removed-name")]);
    Ok(())
}

#[test]
fn a_change_of_the_local_ignore_file_gives_a_new_result() -> Fine {
    let repo = with("docs-exclude", &[(SETUP, PAGE)])?;
    put(&repo, README, "[a](out/x.md)\n")?;
    put(&repo, ".git/info/exclude", "/out/\n")?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    put(&repo, ".git/info/exclude", "")?;
    assert_eq!(own(&repo)?, [at(README, 1, "doc-link")]);
    put(&repo, ".git/info/exclude", "/out/\n")?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_claude_skill_may_leave_out_its_name_and_hint_two_arguments() -> Fine {
    let repo = with("docs-skill-host", &[(SETUP, PAGE)])?;
    let claude = ".claude/skills/tidy/SKILL.md";
    let hint = "argument-hint: [filename] [format]\n";
    for (path, head, line) in [
        (claude, "description: Tidies.\n".to_owned(), None),
        (
            claude,
            format!("name: tidy\ndescription: Tidies.\n{hint}"),
            None,
        ),
        (claude, format!("{hint}description: Tidies.\n"), None),
        (
            claude,
            "name: other\ndescription: Tidies.\n".to_owned(),
            None,
        ),
        (claude, hint.to_owned(), None),
        (claude, "description: ' '\n".to_owned(), Some(2)),
        (SKILL, "description: Tidies.\n".to_owned(), Some(1)),
        (
            SKILL,
            format!("name: tidy\ndescription: Tidies.\n{hint}"),
            Some(1),
        ),
    ] {
        put(&repo, path, format!("---\n{head}---\n"))?;
        let wanted: Vec<String> = line.iter().map(|it| at(path, *it, "skill-form")).collect();
        assert_eq!(own(&repo)?, wanted, "{path} {head}");
        remove(&repo, path)?;
    }
    Ok(())
}

#[test]
fn a_very_long_link_and_many_equal_headings_are_judged_in_little_time() -> Fine {
    let repo = with("docs-long", &[(SETUP, PAGE)])?;
    let link = format!("[a]({}end)\n\n", "x/".repeat(100_000));
    let headings = "## Bug fixes\n\n".repeat(30_000);
    put(&repo, README, link + &headings + "[b](#bug-fixes-29999)\n")?;
    let start = std::time::Instant::now();
    assert_eq!(own(&repo)?, [at(README, 1, "doc-link")]);
    assert!(start.elapsed().as_secs() < 30, "{:?}", start.elapsed());
    Ok(())
}

#[test]
fn a_link_that_mixes_percent_signs_or_entities_with_other_signs_names_the_page() -> Fine {
    let repo = with("docs-named-mixed", &[(SETUP, PAGE)])?;
    for path in [
        "docs/Plan (draft).md",
        "docs/R&D plan.md",
        "docs/what's new.md",
        "docs/a, b.md",
        "docs/über (1).md",
        "docs/a@b c.md",
        "docs/Q&A.md",
        "docs/left out (1).md",
    ] {
        put(&repo, path, "# Page\n")?;
    }
    let links = [
        "[x](docs/Plan%20(draft).md)",
        "[x](docs/R&D%20plan.md)",
        "[x](docs/what's%20new.md)",
        "[x](docs/a,%20b.md)",
        "[x](docs/%C3%BCber%20(1).md)",
        "[x](docs/a@b%20c.md)",
        "[x](docs/Q&amp;A.md)",
    ];
    put(&repo, README, page(&links))?;
    assert_eq!(
        own(&repo)?,
        [at("docs/left out (1).md", 1, "doc-not-named")]
    );
    Ok(())
}

#[test]
fn a_page_in_a_configured_site_folder_or_with_another_well_known_name_passes() -> Fine {
    for (label, config, body, added) in [
        (
            "vitepress-index",
            "docs/.vitepress/config/index.ts",
            "a\n",
            "docs/start.md",
        ),
        (
            "mkdocs-dir",
            "mkdocs.yml",
            "site_name: A\ndocs_dir: 'manual' # pages\n",
            "manual/start.md",
        ),
    ] {
        let repo = with(&format!("docs-site-{label}"), &[(config, body)])?;
        put(&repo, added, "# Start\n")?;
        put(&repo, "notes.md", "# Notes\n")?;
        assert_eq!(own(&repo)?, [at("notes.md", 1, "doc-not-named")], "{label}");
    }
    let repo = with("docs-known-more", &[(SETUP, PAGE)])?;
    for path in [
        "CHANGES.md",
        "TODO.md",
        "ROADMAP.md",
        "INSTALL.md",
        "UPGRADING.md",
        "CREDITS.md",
        "RELEASE_NOTES.md",
        "THIRD_PARTY_NOTICES.md",
        "README.de.md",
        "README.zh-CN.md",
        "docs/rfcs/0001.md",
        "docs/pull_request_template/a.md",
    ] {
        put(&repo, path, "# Known\n")?;
    }
    for path in ["README.pt_BR.md", "README.zh-Hans.md", "README.fil.md"] {
        put(&repo, path, "# Known\n")?;
    }
    let others = [
        "README.api.md",
        "README.de-old.md",
        "README.dev.md",
        "README.draft.md",
        "README.npm.md",
        "README.old.md",
    ];
    for path in others {
        put(&repo, path, "# Other\n")?;
    }
    assert_eq!(own(&repo)?, others.map(|path| at(path, 1, "doc-not-named")));
    Ok(())
}

#[test]
fn a_page_in_a_folder_that_a_document_links_or_a_program_reads_passes() -> Fine {
    let repo = with("docs-folder-named", &[(SETUP, PAGE)])?;
    for path in [
        "docs/runbooks/restore.md",
        "prompts/review.md",
        "texts/welcome.md",
    ] {
        put(&repo, path, "# Page\n")?;
    }
    put(&repo, README, "[Runbooks](docs/runbooks/)\n")?;
    put(
        &repo,
        "src/a.ts",
        "const DIR = \"prompts\";\nreaddirSync(DIR);\n",
    )?;
    let left = at("texts/welcome.md", 1, "doc-not-named");
    for body in ["const DIR = 'texts';\n", "const walked = 'texts';\n"] {
        put(&repo, "src/b.ts", body)?;
        assert_eq!(own(&repo)?, [left.as_str()], "{body}");
    }
    for body in [
        "const DIR = 'texts';\nread(`${DIR}/${name}.md`);\n",
        "read(`texts/${name}.md`);\n",
        "DIR = 'texts'\nnew Glob(\"**/*.md\").scan(DIR)\n",
        "DIR = 'texts/'\nnew Glob(\"**/*.md\").scan(DIR)\n",
    ] {
        put(&repo, "src/b.ts", body)?;
        assert_eq!(own(&repo)?, Vec::<String>::new(), "{body}");
    }
    Ok(())
}

#[test]
fn a_page_is_not_named_by_a_link_to_its_own_folder() -> Fine {
    let repo = with("docs-folder-self", &[(SETUP, PAGE)])?;
    let page = "docs/guides/orphan.md";
    for link in ["/docs/guides/", "../guides"] {
        put(&repo, page, format!("# Orphan\n\n[Guides]({link})\n"))?;
        assert_eq!(own(&repo)?, [at(page, 1, "doc-not-named")], "{link}");
    }
    put(&repo, page, "# Orphan\n")?;
    put(&repo, "docs/guides/next.md", "[Guides](../guides)\n")?;
    assert_eq!(own(&repo)?, [at("docs/guides/next.md", 1, "doc-not-named")]);
    Ok(())
}

#[test]
fn a_link_with_only_an_entity_or_only_percent_signs_names_a_page_or_its_folder() -> Fine {
    for (label, path, link) in [
        ("entity-page", "docs/Q&A.md", "[x](docs/Q&amp;A.md)\n"),
        ("entity-folder", "docs/r&d/one.md", "[x](docs/r&amp;d/)\n"),
        (
            "percent-folder",
            "docs/run books/one.md",
            "[x](docs/run%20books/)\n",
        ),
    ] {
        let repo = with(&format!("docs-only-{label}"), &[(SETUP, PAGE)])?;
        put(&repo, path, "# Page\n")?;
        put(&repo, README, link)?;
        assert_eq!(own(&repo)?, Vec::<String>::new(), "{label}");
    }
    Ok(())
}

#[test]
fn a_config_of_a_site_in_a_folder_for_documents_counts_that_whole_folder() -> Fine {
    for (label, config, added) in [
        ("doc", "doc/mkdocs.yml", "doc/scratch/one.md"),
        ("docs", "docs/mkdocs.yml", "docs/scratch/one.md"),
        ("site", "site/mkdocs.yml", "site/junk/one.md"),
        (
            "website",
            "website/docusaurus.config.ts",
            "website/src/one.md",
        ),
        ("beside", "website/docusaurus.config.ts", "docs/one.md"),
    ] {
        let repo = with(&format!("docs-whole-{label}"), &[(config, "a\n")])?;
        put(&repo, added, "# One\n")?;
        assert_eq!(own(&repo)?, Vec::<String>::new(), "{label}");
    }
    Ok(())
}

#[test]
fn a_link_in_a_file_that_is_no_markdown_names_no_folder_and_is_not_parsed() -> Fine {
    let repo = with("docs-other-file", &[(SETUP, PAGE)])?;
    let pages = ["docs/more/Plan (draft).md", "docs/orphans/one.md"];
    for path in pages {
        put(&repo, path, "# Page\n")?;
    }
    let links = "[x](docs/orphans/) [x](docs/more/Plan%20(draft).md)\n";
    put(&repo, "notes.txt", links)?;
    assert_eq!(own(&repo)?, pages.map(|path| at(path, 1, "doc-not-named")));
    Ok(())
}

#[test]
fn a_skill_folder_that_is_a_link_to_another_skill_folder_is_judged_once() -> Fine {
    let repo = with("docs-skill-linked", &[(SETUP, PAGE)])?;
    put(&repo, SKILL, format!("{HEADER}\n[a](gone.md)\n"))?;
    fs::create_dir_all(repo.root.join(".claude/skills"))?;
    symlink(
        "../../.agents/skills/tidy",
        repo.root.join(".claude/skills/tidy"),
    )?;
    assert_eq!(own(&repo)?, [at(SKILL, 6, "doc-link")]);
    Ok(())
}

#[test]
fn a_file_outside_the_skills_that_is_removed_while_a_skill_links_to_it_blocks() -> Fine {
    let body = format!("{HEADER}\n[a](../../../tools/run.sh)\n");
    let repo = with(
        "docs-skill-removed",
        &[(SETUP, PAGE), ("tools/run.sh", "echo\n"), (SKILL, &body)],
    )?;
    remove(&repo, "tools/run.sh")?;
    assert_eq!(own(&repo)?, [at(SKILL, 6, "doc-link")]);
    Ok(())
}

#[test]
fn a_placeholder_target_in_a_skill_does_not_block() -> Fine {
    let repo = with("docs-skill-placeholder", &[(SETUP, PAGE)])?;
    let links = "[Source](URL) [a](url) [b](LINK) [c](PATH) [d](<url>) [e](...) [f]({url})";
    put(&repo, SKILL, format!("{HEADER}\n{links}\n"))?;
    assert_eq!(own(&repo)?, Vec::<String>::new());
    Ok(())
}
