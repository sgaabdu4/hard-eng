mod command;
mod planted_project;

use planted_project::{Project, git};
use std::error::Error;

type Files<'a> = &'a [(&'a str, &'a str)];
type Fine = Result<(), Box<dyn Error>>;

const PAY: &str = "export function price(count: number) {\n  return count * 2;\n}\n\nexport function label(count: number) {\n  return `£${count}`;\n}\n";
const TEST: &str = "import { expect, test } from \"bun:test\";\nimport { label, price } from \"./pay\";\ntest(\"price\", () => expect(price(2)).toBe(4));\ntest(\"label\", () => expect(label(2)).toContain(\"2\"));\n";
const ALONE: &str = "export const alone = 1;\n";
const FILES: [(&str, &str); 4] = [
    ("src/pay.ts", PAY),
    ("src/pay.test.ts", TEST),
    ("src/alone.ts", ALONE),
    ("tools/one.py", "x = 1\n"),
];

fn review(project: &Project) -> Result<String, Box<dyn Error>> {
    let out = command::program()?
        .args(["review", "--base", &project.base])
        .current_dir(&project.root)
        .output()?;
    let printed = String::from_utf8(out.stdout)?;
    let errors = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(0), "{printed}{errors}");
    Ok(printed)
}

#[test]
fn a_small_change_needs_a_reader_unless_a_test_notices_each_place_of_it() -> Fine {
    let many = PAY.replace("count * 2", "count * (count > 9 ? 1 : 2)");
    let many_test = format!("{TEST}test(\"many\", () => expect(price(10)).toBe(10));\n");
    let longer = PAY.replace(
        "export function label",
        "export const none = 0;\n\nexport function label",
    );
    let longer_test = format!(
        "{TEST}import {{ none }} from \"./pay\";\ntest(\"none\", () => expect(none).toBe(0));\n"
    );
    let more_test = format!("{TEST}test(\"more\", () => expect(price(3)).toBe(6));\n");
    let red_test = format!("{TEST}test(\"red\", () => expect(price(3)).toBe(7));\n");
    // What the brief says, or `None` when no reader is needed.
    let rows: [(&str, Files<'_>, Option<&str>); 9] = [
        (
            "tested",
            &[("src/pay.ts", &many), ("src/pay.test.ts", &many_test)],
            None,
        ),
        (
            "tested-export",
            &[("src/pay.ts", &longer), ("src/pay.test.ts", &longer_test)],
            None,
        ),
        (
            "no-test",
            &[("src/pay.ts", &many)],
            Some("it brings no test that fails without it"),
        ),
        (
            "other-test",
            &[("src/pay.ts", &many), ("src/pay.test.ts", &more_test)],
            Some("each test still passes without the change at src/pay.ts:2"),
        ),
        (
            "untested-place",
            &[
                ("src/pay.ts", &many.replace('£', "$")),
                ("src/pay.test.ts", &many_test),
            ],
            Some("each test still passes without the change at src/pay.ts:6"),
        ),
        (
            "untested-file",
            &[
                ("src/pay.ts", &many),
                ("src/pay.test.ts", &many_test),
                ("src/alone.ts", "export const alone = 2;\n"),
            ],
            Some("each test still passes without the change at src/alone.ts:1"),
        ),
        (
            "red-test",
            &[("src/pay.ts", &many), ("src/pay.test.ts", &red_test)],
            Some("the tests that fail without it do not pass with it"),
        ),
        (
            "other-language",
            &[("tools/one.py", "x = 2\n"), ("src/pay.test.ts", &more_test)],
            Some("no run can tell whether a test notices tools/one.py"),
        ),
        // Nothing changes for a program, so a person who asks for a reader gets the brief as it was.
        (
            "comment",
            &[("src/pay.ts", &format!("// Prices.\n{PAY}"))],
            Some(""),
        ),
    ];
    for (name, files, reader) in rows {
        let project = Project::new(&format!("noticed-{name}"), &FILES)?;
        for (file, text) in files {
            project.write(file, text)?;
        }
        git(&project.root, &["commit", "-qam", "change"])?;
        let state = project.state()?;
        let printed = review(&project)?;
        let start = match reader {
            None => "hard-eng review: not needed\n",
            Some(_) => "Review brief: round 1 of ",
        };
        assert!(printed.starts_with(start), "{name}: {printed}");
        let told = match reader {
            None => "lines), and without it src/pay.test.ts fails.\n".to_owned(),
            Some("") => String::new(),
            Some(why) => format!("This small change has a reader, because {why}.\n"),
        };
        assert!(printed.contains(&told), "{name}: {printed}");
        let is_told = printed.contains("This small change has a reader");
        assert_eq!(is_told, reader.is_some_and(|why| !why.is_empty()), "{name}");
        assert_eq!(review(&project)?, printed, "{name}");
        assert_eq!(project.state()?, state, "{name}");
    }
    let project = Project::new("noticed-deleted", &FILES)?;
    project.remove("src/alone.ts")?;
    git(&project.root, &["commit", "-qam", "change"])?;
    assert!(review(&project)?.starts_with("Review brief: round 1 of "));
    Ok(())
}

/// The new test looks at the price alone.
#[test]
fn a_check_that_goes_away_beside_a_tested_line_needs_a_reader() -> Fine {
    let base = "export function price(count: number, isMember: boolean) {\n  if (!isMember) throw new Error(\"no\");\n  return count * 2;\n}\n";
    let guard = "  if (!isMember) throw new Error(\"no\");\n";
    let test = "import { expect, test } from \"bun:test\";\nimport { price } from \"./pay\";\ntest(\"price\", () => expect(price(2, true)).toBe(4));\n";
    let new_test = format!("{test}test(\"many\", () => expect(price(10, true)).toBe(10));\n");
    let dearer = base.replace("count * 2", "count * (count > 9 ? 1 : 2)");
    let name = "count: number, isMember: boolean";
    for (row, now, line) in [
        ("beside", dearer.replace(guard, ""), 2),
        ("for-another", dearer.replace("!isMember", "count > 99"), 2),
        (
            "with-a-second",
            dearer.replace("!isMember", "!isMember && count > 99"),
            2,
        ),
        (
            "for-a-name",
            base.replace(guard, "  const each = count > 9 ? 1 : 2;\n")
                .replace("count * 2", "count * each"),
            2,
        ),
        (
            "for-more-lines",
            base.replace(
                guard,
                "  const isMany = count > 9;\n  const each = isMany ? 1 : 2;\n",
            )
            .replace("count * 2", "count * each"),
            2,
        ),
        (
            "below-the-name",
            dearer
                .replace(guard, "")
                .replace(name, "count: number, _isMember: boolean"),
            1,
        ),
    ] {
        let files = [("src/pay.ts", base), ("src/pay.test.ts", test)];
        let project = Project::new(&format!("noticed-check-{row}"), &files)?;
        project.write("src/pay.ts", &now)?;
        project.write("src/pay.test.ts", &new_test)?;
        git(&project.root, &["commit", "-qam", "change"])?;
        let printed = review(&project)?;
        let told = format!("because a check may be gone at src/pay.ts:{line}.\n");
        assert!(printed.contains(&told), "{row}: {printed}");
    }
    Ok(())
}

/// The price is tested, and the other change stands in two places that only work together.
#[test]
fn places_that_only_work_together_are_judged_together() -> Fine {
    let price = ("count * 2", "count * (count > 9 ? 1 : 2)");
    let lists = "export const mine = (user: string) => [user];\nexport const everyone = (user: string) => [user, \"other\"];\n";
    let test = "import { expect, test } from \"bun:test\";\nimport { price, shown } from \"./pay\";\ntest(\"price\", () => expect(price(2)).toBe(4));\ntest(\"shown\", () => expect(shown(\"a\", true)).toContain(\"a\"));\n";
    let new_test = format!("{test}test(\"many\", () => expect(price(10)).toBe(10));\n");
    let import = "import { mine } from \"./lists\";\n\nexport const price = (count: number) => count * 2;\n\nexport const shown = (user: string, _isMember: boolean) => {\n  const list = mine;\n  return list(user);\n};\n";
    let guard = "export const price = (count: number) => count * 2;\n\nexport const shown = (user: string, isMember: boolean) => {\n  const found: string[] = [];\n  if (isMember) {\n    // Its own.\n    found.push(user);\n    // No other.\n  }\n  return found;\n};\n";
    for (name, base, now, lines) in [
        (
            "import",
            import,
            import.replace("mine", "everyone"),
            "src/pay.ts:1 and src/pay.ts:6",
        ),
        (
            "guard",
            guard,
            guard
                .replace("  if (isMember) {\n", "")
                .replace("other.\n  }\n", "other.\n"),
            "src/pay.ts:5 and src/pay.ts:8",
        ),
    ] {
        let files = [
            ("src/pay.ts", base),
            ("src/lists.ts", lists),
            ("src/pay.test.ts", test),
        ];
        let project = Project::new(&format!("noticed-pair-{name}"), &files)?;
        project.write("src/pay.ts", &now.replace(price.0, price.1))?;
        project.write("src/pay.test.ts", &new_test)?;
        git(&project.root, &["commit", "-qam", "change"])?;
        let printed = review(&project)?;
        let told = format!("because each test still passes without the change at {lines}.\n");
        assert!(printed.contains(&told), "{name}: {printed}");
    }
    Ok(())
}
