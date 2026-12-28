use super::ground::{DAY, Fine, Ground, MIDNIGHT, READ, project, said, text};
use hard_eng::versions::store::{Stored, read, save};
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;

const LONG_AGO: u64 = MIDNIGHT - 90 * DAY;

/// One package for each word of the verdict.
fn each_word(name: &str) -> Result<Ground, Box<dyn std::error::Error>> {
    let ground = project(
        name,
        &[
            ("current", "1.0.0"),
            ("due", "1.0.0"),
            ("holed", "1.0.0"),
            ("late", "1.0.0"),
            ("open", "1.0.0"),
            ("quiet", "1.0.0"),
            ("young", "1.0.0"),
        ],
    )?;
    let old = ("1.0.0", LONG_AGO);
    ground.answers("current", "1.0.0", &[old])?;
    ground.answers("due", "1.1.0", &[old, ("1.1.0", MIDNIGHT - 4 * DAY)])?;
    ground.answers("holed", "1.0.1", &[old, ("1.0.1", MIDNIGHT)])?;
    let late = [old, ("1.1.0", MIDNIGHT - 9 * DAY), ("2.0.0", MIDNIGHT)];
    ground.answers("late", "2.0.0", &late)?;
    ground.answers("open", "1.0.0", &[old])?;
    ground.fails("quiet", "404 Not Found")?;
    ground.answers("young", "1.1.0", &[old, ("1.1.0", MIDNIGHT - DAY)])?;
    ground.list("holed@1.0.0 GHSA-1 CWE-1\nopen@1.0.0 GHSA-2 CWE-1\n", 0)?;
    ground.write("tools/Cargo.toml", "")?;
    ground.write("ios/Package.swift", "")?;
    assert!(ground.refresh()?.status.success());
    Ok(ground)
}

const EACH_WORD: &str = "\
fault package holed in package.json: 1.0.0 -> 1.0.1, due at once, because 1.0.0 has the known fault GHSA-1
overdue package late in package.json: 1.0.0 -> 1.1.0, due since 2026-12-18, and 2.0.0 is due from 2026-12-27
due package due in package.json: 1.0.0 -> 1.1.0, due since 2026-12-23
soon package young in package.json: 1.0.0 -> 1.1.0, due from 2026-12-26
no repair package open in package.json: 1.0.0 has the known fault GHSA-2, and no newer release is without it
not known package quiet in package.json: the registry gave no answer: 404 Not Found
not read tools/Cargo.toml: no reader for Rust
not read ios/Package.swift: no reader for Swift
hard-eng versions: by the copy of 2026-12-24: 1 fault, 1 overdue, 1 due, 1 soon, 1 no repair, 1 not known, 1 newest
";

#[test]
fn each_word_of_the_verdict_has_its_line_and_the_copy_alone_decides_at_every_hour() -> Fine {
    let ground = each_word("words")?;
    let asked = ground.asked()?;
    for now in [READ, READ + 3600, READ + 7 * DAY] {
        let out = ground.run(&[], now)?;
        assert_eq!(text(&out.stdout), EACH_WORD, "{}", said(&out));
        assert_eq!(out.status.code(), Some(1));
    }
    assert_eq!(ground.asked()?, asked, "a tell asks no registry");
    Ok(())
}

#[test]
fn a_due_package_alone_is_no_failure() -> Fine {
    let ground = project("only-due", &[("due", "1.0.0")])?;
    let releases = [("1.0.0", LONG_AGO), ("1.1.0", MIDNIGHT - 7 * DAY + 1)];
    ground.answers("due", "1.1.0", &releases)?;
    ground.refresh()?;
    let out = ground.run(&[], READ)?;
    assert!(said(&out).starts_with("due package due"), "{}", said(&out));
    assert_eq!(out.status.code(), Some(0));
    // One second older, and it is overdue.
    let releases = [("1.0.0", LONG_AGO), ("1.1.0", MIDNIGHT - 7 * DAY)];
    ground.answers("due", "1.1.0", &releases)?;
    ground.refresh()?;
    let out = ground.run(&[], READ)?;
    assert!(
        said(&out).starts_with("overdue package due"),
        "{}",
        said(&out)
    );
    assert_eq!(out.status.code(), Some(1));
    Ok(())
}

#[test]
fn a_version_in_use_that_can_be_malware_is_a_failure_with_no_repair_too() -> Fine {
    let ground = project("malware", &[("bad", "1.0.0")])?;
    ground.answers("bad", "1.0.0", &[("1.0.0", LONG_AGO)])?;
    for (list, code) in [
        ("bad@1.0.0 GHSA-1 CWE-1\n", 0),
        ("bad@1.0.0 MAL-1 CWE-506\n", 1),
    ] {
        ground.list(list, 0)?;
        ground.refresh()?;
        let out = ground.run(&[], READ)?;
        assert!(
            said(&out).starts_with("no repair package bad"),
            "{}",
            said(&out)
        );
        assert_eq!(out.status.code(), Some(code), "{list}");
    }
    Ok(())
}

#[test]
fn a_copy_that_is_missing_old_from_the_future_or_damaged_is_told_and_judges_nothing() -> Fine {
    let ground = project("no-copy", &[("late", "1.0.0")])?;
    let releases = [("1.0.0", LONG_AGO), ("1.1.0", MIDNIGHT - 9 * DAY)];
    ground.answers("late", "1.1.0", &releases)?;
    let refused = |now: u64, word: &str| -> Fine {
        let out = ground.run(&[], now)?;
        assert_eq!(out.status.code(), Some(2), "{word}: {}", said(&out));
        assert_eq!(text(&out.stdout), "", "{word}");
        for part in [word, "Next step: hard-eng versions refresh"] {
            assert!(said(&out).contains(part), "no {part}: {}", said(&out));
        }
        Ok(())
    };
    refused(READ, "no copy")?;
    ground.refresh()?;
    assert_eq!(ground.run(&[], READ + 7 * DAY)?.status.code(), Some(1));
    refused(READ + 7 * DAY + 1, "older than 7 days")?;
    refused(READ - 1, "later than the clock")?;
    let folder = ground.xdg.join("hard-eng/versions");
    let file = fs::read_dir(folder)?.next().ok_or("no copy")??.path();
    let whole = fs::read_to_string(&file)?;
    fs::write(&file, whole.replacen("1.1.0", "1.0.9", 1))?;
    refused(READ, "damaged")?;
    fs::write(&file, whole)?;
    assert_eq!(ground.run(&[], READ)?.status.code(), Some(1));
    Ok(())
}

#[test]
fn a_stale_version_of_the_branch_and_one_of_the_base_have_two_texts() -> Fine {
    let ground = project("two-texts", &[("held", "1.0.0"), ("moved", "1.0.0")])?;
    ground.git(&["switch", "-q", "-c", "work"])?;
    ground.holds(&[("added", "1.0.0"), ("held", "1.0.0"), ("moved", "1.1.0")])?;
    ground.commit("work")?;
    let releases = [
        ("1.0.0", LONG_AGO),
        ("1.1.0", LONG_AGO + DAY),
        ("1.2.0", MIDNIGHT - 9 * DAY),
    ];
    for name in ["added", "held", "moved"] {
        ground.answers(name, "1.2.0", &releases)?;
    }
    ground.refresh()?;
    let before = ground.run(&["--base", "main"], READ)?;
    let line = |name: &str| {
        let all = text(&before.stdout);
        let found = all.lines().find(|line| line.contains(name));
        found.unwrap_or_default().to_owned()
    };
    let own = "; this branch added it: move it in this change";
    let old = "; the base holds it: move it in a change of its own";
    assert!(line("package added").ends_with(own), "{}", line("added"));
    assert!(line("package moved").ends_with(own), "{}", line("moved"));
    assert!(line("package held").ends_with(old), "{}", line("held"));
    let without = ground.run(&[], READ)?;
    assert!(!said(&without).contains("move it"), "{}", said(&without));

    // The base goes on by a merge of another change, and nothing here differs.
    ground.git(&["switch", "-q", "main"])?;
    ground.holds(&[("held", "1.2.0"), ("moved", "1.0.0")])?;
    ground.commit("a merge into the base")?;
    ground.git(&["switch", "-q", "work"])?;
    let after = ground.run(&["--base", "main"], READ + DAY)?;
    assert_eq!(after.stdout, before.stdout);
    Ok(())
}

#[test]
fn a_version_that_the_refresh_did_not_see_is_told_as_not_known() -> Fine {
    let ground = project("unseen", &[("old", "1.0.0")])?;
    ground.answers("old", "1.1.0", &[("1.0.0", LONG_AGO), ("1.1.0", LONG_AGO)])?;
    ground.refresh()?;
    ground.holds(&[("new", "1.0.0"), ("old", "0.9.0")])?;
    let out = ground.run(&[], READ)?;
    for part in [
        "not known package new in package.json: the last refresh did not ask for it. Next step: hard-eng versions refresh",
        "overdue package old in package.json: 0.9.0 -> 1.1.0",
        "the known faults of 1 version in use are not known, and the first is package old 0.9.0",
    ] {
        assert!(said(&out).contains(part), "no {part}: {}", said(&out));
    }
    Ok(())
}

#[test]
fn the_text_of_a_registry_is_cut_and_has_no_control_character() -> Fine {
    let ground = project("foreign", &[("bad", "1.0.0"), ("good", "1.0.0")])?;
    ground.answers("good", "1.0.0", &[("1.0.0", LONG_AGO)])?;
    ground.fails("bad", &format!("\u{1b}[2J{}\rend", "long ".repeat(500)))?;
    ground.refresh()?;
    let out = ground.run(&[], READ)?;
    let all = text(&out.stdout);
    let line = all.lines().next().unwrap_or_default();
    assert!(line.starts_with("not known package bad"), "{line}");
    assert!(line.chars().count() < 500, "{}", line.len());
    assert!(!line.contains(char::is_control), "{line:?}");
    Ok(())
}

#[test]
fn a_file_that_does_not_fit_its_lock_is_named_and_the_others_are_judged() -> Fine {
    let ground = project("stale-lock", &[("late", "1.0.0")])?;
    let releases = [("1.0.0", LONG_AGO), ("1.1.0", MIDNIGHT - 9 * DAY)];
    ground.answers("late", "1.1.0", &releases)?;
    ground.write("other/package.json", r#"{"dependencies": {"x": "1.0.0"}}"#)?;
    ground.write("lonely/package.json", "{")?;
    let lonely = r#"{"lockfileVersion": 1, "workspaces": {"": {}}, "packages": {}}"#;
    ground.write("lonely/bun.lock", lonely)?;
    ground.write("far/package.json", "{}")?;
    ground.write("far/bun.lock", r#"{"lockfileVersion": 99}"#)?;
    ground.refresh()?;
    let out = ground.run(&[], READ)?;
    for part in [
        "overdue package late in package.json",
        "not read other/package.json: bun.lock does not name the workspace other. Next step: bun install",
        "not read lonely/package.json: it cannot be read",
        "not read far/bun.lock: it has a lock version that the program does not know",
    ] {
        assert!(said(&out).contains(part), "no {part}: {}", said(&out));
    }
    let out = ground.run(&["--root", "lonely"], READ)?;
    assert!(
        said(&out).contains("not read package.json: it"),
        "{}",
        said(&out)
    );
    Ok(())
}

#[test]
fn a_wrong_word_gives_the_form_of_the_command() -> Fine {
    let ground = project("words-wrong", &[("late", "1.0.0")])?;
    for words in [
        &["--bas", "main"][..],
        &["--base"],
        &["--base", "main", "--base", "main"],
        &["refresh", "--base", "main"],
        &["--base", "no-such-branch"],
    ] {
        let out = ground.run(words, READ)?;
        assert_eq!(out.status.code(), Some(2), "{words:?}: {}", said(&out));
        assert_eq!(text(&out.stdout), "", "{words:?}");
    }
    Ok(())
}

#[test]
fn a_copy_that_cannot_be_opened_is_damaged_and_not_missing() -> Fine {
    let ground = project("closed", &[("late", "1.0.0")])?;
    ground.answers("late", "1.0.0", &[("1.0.0", LONG_AGO)])?;
    ground.refresh()?;
    let folder = ground.xdg.join("hard-eng/versions");
    let file = fs::read_dir(folder)?.next().ok_or("no copy")??.path();
    let copy = ground.stored()?;
    fs::remove_file(&file)?;
    fs::create_dir(&file)?;
    fs::set_permissions(&file, fs::Permissions::from_mode(0o700))?;
    assert!(matches!(read(&file), Stored::Damaged(_)));
    let out = ground.run(&[], READ)?;
    assert_eq!(out.status.code(), Some(2), "{}", said(&out));
    fs::remove_dir(&file)?;
    save(&file, &copy)?;
    assert_eq!(ground.run(&[], READ)?.status.code(), Some(0));
    Ok(())
}

#[test]
fn a_known_fault_is_named_when_the_registry_gives_no_date_or_no_latest_version() -> Fine {
    let ground = project(
        "no-dates",
        &[
            ("bad", "1.0.0"),
            ("clean", "1.0.0"),
            ("lost", "1.0.0"),
            ("undated", "1.0.0"),
        ],
    )?;
    for (name, latest) in [
        ("bad", "1.1.0"),
        ("clean", "1.1.0"),
        ("lost", "next"),
        ("undated", "1.1.0"),
    ] {
        let answer = json!({
            "name": name, "versions": ["1.0.0", "1.1.0"], "dist-tags": { "latest": latest },
        });
        ground.answer(name, &answer.to_string())?;
    }
    ground.refresh()?;
    let out = ground.run(&[], READ)?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));

    ground.list("undated@1.0.0 GHSA-1 CWE-1\nlost@1.0.0 GHSA-2 CWE-1\n", 0)?;
    ground.refresh()?;
    let out = ground.run(&[], READ)?;
    let wanted = "\
fault package undated in package.json: 1.0.0 -> 1.1.0, due at once, because 1.0.0 has the known fault GHSA-1
not known package bad in package.json: the release 1.1.0 has no date that can be used
not known package clean in package.json: the release 1.1.0 has no date that can be used
not known package lost in package.json: the registry names no latest version that can be ordered, and 1.0.0 has the known fault GHSA-2
hard-eng versions: by the copy of 2026-12-24: 1 fault, 3 not known
";
    assert_eq!(text(&out.stdout), wanted, "{}", said(&out));
    assert_eq!(out.status.code(), Some(1));

    // A fault with no other line that is late gives exit 1 too.
    ground.list("lost@1.0.0 GHSA-2 CWE-1\n", 0)?;
    ground.refresh()?;
    assert_eq!(ground.run(&[], READ)?.status.code(), Some(1));
    ground.list("bad@1.0.0 MAL-1 CWE-506\n", 0)?;
    ground.refresh()?;
    let out = ground.run(&[], READ)?;
    let named = "has no date that can be used, and 1.0.0 has the known fault MAL-1";
    assert!(said(&out).contains(named), "{}", said(&out));
    assert_eq!(out.status.code(), Some(1));
    Ok(())
}
