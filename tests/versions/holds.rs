use super::ground::{DAY, Fine, Ground, MIDNIGHT, READ, project, said, text};
use serde_json::{Value, json};
use std::error::Error;

const FILE: &str = "hard-eng.holds.json";

fn hold(name: &str, version: &str, until: &str) -> Value {
    json!({ "kind": "package", "name": name, "version": version, "until": until, "reason": "it breaks the build" })
}

/// A project with one overdue package that has two newer releases.
fn late(name: &str) -> Result<Ground, Box<dyn Error>> {
    let ground = project(name, &[("late", "1.0.0")])?;
    let releases = [
        ("1.0.0", MIDNIGHT - 90 * DAY),
        ("2.0.0", MIDNIGHT - 9 * DAY),
    ];
    ground.answers("late", "2.0.0", &releases)?;
    ground.refresh()?;
    Ok(ground)
}

impl Ground {
    fn hold(&self, holds: &[Value]) -> Fine {
        self.write(FILE, &json!({ "holds": holds }).to_string())
    }

    /// Commits all files on this day before the day of the copy.
    fn commit_before(&self, days: u64) -> Fine {
        let at = format!("{} +0000", READ - days * DAY);
        self.git(&["add", "-A"])?;
        let out = hard_eng::work::tool_command(std::path::Path::new("git"), &self.root)
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=f@example.invalid",
            ])
            .args(["commit", "-q", "-m", "hold"])
            .env("GIT_COMMITTER_DATE", &at)
            .env("GIT_AUTHOR_DATE", &at)
            .output()?;
        assert!(out.status.success(), "{}", said(&out));
        Ok(())
    }

    fn told(&self) -> Result<(String, Option<i32>), Box<dyn Error>> {
        let out = self.run(&[], READ)?;
        Ok((text(&out.stdout) + &text(&out.stderr), out.status.code()))
    }
}

const OVERDUE: &str = "overdue package late in package.json: 1.0.0 -> 2.0.0";

#[test]
fn a_dated_hold_keeps_one_release_back_and_the_next_one_counts() -> Fine {
    let ground = late("hold")?;
    assert!(ground.told()?.0.starts_with(OVERDUE));
    ground.hold(&[hold("late", "2.0.0", "2026-12-30")])?;
    ground.commit_before(3)?;
    let wanted = "\
held package late in package.json: 1.0.0 -> 2.0.0 waits until 2026-12-30: it breaks the build
hard-eng versions: by the copy of 2026-12-24: 1 held
";
    assert_eq!(ground.told()?, (wanted.to_owned(), Some(0)));

    let releases = [
        ("1.0.0", MIDNIGHT - 90 * DAY),
        ("1.5.0", MIDNIGHT - 8 * DAY),
        ("2.0.0", MIDNIGHT - 9 * DAY),
    ];
    ground.answers("late", "2.0.0", &releases)?;
    ground.refresh()?;
    let (all, code) = ground.told()?;
    assert!(
        all.contains("overdue package late in package.json: 1.0.0 -> 1.5.0"),
        "{all}"
    );
    assert!(all.contains("held package late"), "{all}");
    assert_eq!(code, Some(1));
    Ok(())
}

#[test]
fn a_hold_lasts_through_its_last_day_and_an_old_one_is_named() -> Fine {
    let ground = late("hold-ended")?;
    ground.hold(&[hold("late", "2.0.0", "2026-12-24")])?;
    ground.commit_before(3)?;
    let (all, code) = ground.told()?;
    assert!(all.starts_with("held package late"), "{all}");
    assert_eq!(code, Some(0));
    ground.hold(&[hold("late", "2.0.0", "2026-12-23")])?;
    ground.commit_before(3)?;
    let (all, code) = ground.told()?;
    assert!(all.starts_with(OVERDUE), "{all}");
    let named = "hold not used in hard-eng.holds.json: package late ended on 2026-12-23. Next step: remove it";
    assert!(all.contains(named), "{all}");
    assert_eq!(code, Some(1));
    Ok(())
}

#[test]
fn a_hold_ends_at_most_14_days_after_the_commit_that_added_it() -> Fine {
    let ground = late("hold-long")?;
    ground.hold(&[hold("other", "9.0.0", "2026-12-30")])?;
    ground.commit_before(9)?;
    let both = [
        hold("other", "9.0.0", "2026-12-30"),
        hold("late", "2.0.0", "2027-01-03"),
    ];
    // Added on 20 December, so 3 January is the last day, and a later commit gives no new time.
    ground.hold(&both)?;
    ground.commit_before(4)?;
    ground.hold(&[both[1].clone(), both[0].clone()])?;
    ground.commit_before(1)?;
    let (all, code) = ground.told()?;
    assert!(all.starts_with("held package late"), "{all}");
    assert_eq!(code, Some(0));

    ground.hold(&[hold("late", "2.0.0", "2027-01-04")])?;
    ground.commit_before(4)?;
    ground.write("other.txt", "")?;
    ground.commit_before(0)?;
    let (all, code) = ground.told()?;
    let named = "package late is held until 2027-01-04, and that is more than 14 days after 2026-12-20, when it was added";
    assert!(all.contains(named), "{all}");
    assert!(all.starts_with(OVERDUE), "{all}");
    assert_eq!(code, Some(1));
    Ok(())
}

#[test]
fn a_hold_that_is_not_committed_counts_from_the_day_of_the_copy() -> Fine {
    let ground = late("hold-new")?;
    for (until, is_held) in [("2027-01-07", true), ("2027-01-08", false)] {
        ground.hold(&[hold("late", "2.0.0", until)])?;
        let (all, code) = ground.told()?;
        assert_eq!(
            all.starts_with("held package late"),
            is_held,
            "{until}: {all}"
        );
        assert_eq!(code, Some(i32::from(!is_held)), "{until}");
    }
    Ok(())
}

#[test]
fn an_entry_that_is_not_understood_is_named_and_holds_nothing() -> Fine {
    let ground = late("hold-wrong")?;
    let good = hold("late", "2.0.0", "2026-12-30");
    let with = |name: &str, value: Value| {
        let mut entry = good.clone();
        entry[name] = value;
        entry
    };
    let mut short = good.clone();
    short.as_object_mut().ok_or("no table")?.remove("reason");
    for (case, holds, named) in [
        (
            "field",
            vec![with("owner", json!("x"))],
            "unknown field `owner`",
        ),
        ("short", vec![short], "missing field `reason`"),
        ("blank", vec![with("reason", json!(" "))], "has no reason"),
        (
            "kind",
            vec![with("kind", json!("image"))],
            "unknown variant `image`",
        ),
        (
            "day",
            vec![with("until", json!("30.12.2026"))],
            "no day of the form",
        ),
        (
            "no-day",
            vec![with("until", json!("2026-02-30"))],
            "no day of the form",
        ),
        (
            "two",
            vec![good.clone(), hold("late", "1.9.0", "2026-12-29")],
            "two entries hold package late",
        ),
    ] {
        ground.hold(&holds)?;
        let (all, code) = ground.told()?;
        assert!(
            all.contains("hold not used in hard-eng.holds.json: "),
            "{case}: {all}"
        );
        assert!(all.contains(named), "{case}: {all}");
        assert!(all.starts_with(OVERDUE), "{case}: {all}");
        assert_eq!(code, Some(1), "{case}");
    }
    for text in ["[]", "{", r#"{"holds": [], "more": 1}"#, r#"{"holds": {}}"#] {
        ground.write(FILE, text)?;
        let (all, code) = ground.told()?;
        assert!(
            all.contains("no hold is used: hard-eng.holds.json"),
            "{text}: {all}"
        );
        assert_eq!(code, Some(1), "{text}");
    }
    ground.hold(&[good])?;
    assert_eq!(ground.told()?.1, Some(0));
    ground.hold(&[hold("late", "3.0.0", "2026-12-30")])?;
    ground.holds(&[("late", "2.0.0")])?;
    ground.refresh()?;
    let (all, _) = ground.told()?;
    assert!(all.ends_with(": 1 newest\n"), "{all}");
    Ok(())
}

#[test]
fn a_hold_on_the_repair_of_a_known_fault_does_not_hide_the_fault() -> Fine {
    let ground = project("hold-fault", &[("holed", "1.0.0")])?;
    let old = ("1.0.0", MIDNIGHT - 90 * DAY);
    let repair = ("1.1.0", MIDNIGHT - 2 * DAY);
    ground.answers("holed", "1.1.0", &[old, repair])?;
    ground.list("holed@1.0.0 GHSA-2 CWE-1\nholed@1.0.5 GHSA-2 CWE-1\n", 0)?;
    ground.refresh()?;
    let fault = "fault package holed in package.json: 1.0.0 -> 1.1.0, due at once, because 1.0.0 has the known fault GHSA-2\n";
    let (all, code) = ground.told()?;
    assert!(all.starts_with(fault) && !all.contains("held"), "{all}");
    assert_eq!(code, Some(1));

    ground.hold(&[hold("holed", "1.1.0", "2026-12-30")])?;
    let held = "held package holed in package.json: 1.0.0 -> 1.1.0 waits until 2026-12-30: it breaks the build\n";
    let end = "hard-eng versions: by the copy of 2026-12-24: 1 fault, 1 held\n";
    assert_eq!(ground.told()?, (format!("{fault}{held}{end}"), Some(1)));

    // A release with the same fault is still offered beside it.
    ground.answers(
        "holed",
        "1.1.0",
        &[old, ("1.0.5", MIDNIGHT - 4 * DAY), repair],
    )?;
    ground.refresh()?;
    let (all, code) = ground.told()?;
    assert!(all.starts_with(fault) && all.contains(held), "{all}");
    assert!(all.contains("\ndue package holed in package.json: 1.0.0 -> 1.0.5, due since 2026-12-23, and 1.0.0 has the known fault GHSA-2\n"), "{all}");
    assert_eq!(code, Some(1));

    // With a second repair the hold only changes where the line points to.
    ground.list("holed@1.0.0 GHSA-2 CWE-1\n", 0)?;
    ground.refresh()?;
    let (all, code) = ground.told()?;
    assert!(
        all.contains("fault package holed in package.json: 1.0.0 -> 1.0.5"),
        "{all}"
    );
    assert_eq!(code, Some(1));
    Ok(())
}

#[test]
fn a_held_repair_of_malware_that_is_too_young_is_no_missing_repair() -> Fine {
    let ground = project("hold-malware", &[("bad", "1.0.0")])?;
    let releases = [
        ("1.0.0", MIDNIGHT - 90 * DAY),
        ("1.1.0", MIDNIGHT - 2 * DAY),
    ];
    ground.answers("bad", "1.1.0", &releases)?;
    ground.list("bad@1.0.0 MAL-1 CWE-506\n", 0)?;
    ground.refresh()?;
    ground.hold(&[hold("bad", "1.1.0", "2026-12-30")])?;
    let (all, code) = ground.told()?;
    assert!(!all.contains("no repair"), "{all}");
    assert!(
        all.contains("soon package bad") && all.contains("held package bad"),
        "{all}"
    );
    assert_eq!(code, Some(1));
    Ok(())
}

#[test]
fn another_date_or_reason_gives_a_hold_no_new_days() -> Fine {
    let ground = late("hold-again")?;
    let again = |until: &str, reason: &str| {
        let mut entry = hold("late", "2.0.0", until);
        entry["reason"] = json!(reason);
        entry
    };
    let named = "package late is held until 2027-01-03, and that is more than 14 days after 2026-11-29, when it was added";
    ground.hold(&[again("2026-12-13", "first")])?;
    ground.commit_before(25)?;
    // Between two holds the entry was gone for some days.
    ground.hold(&[])?;
    ground.commit_before(12)?;
    ground.hold(&[again("2027-01-03", "second")])?;
    ground.commit_before(4)?;
    let (all, code) = ground.told()?;
    assert!(all.contains(named), "{all}");
    assert!(all.starts_with(OVERDUE), "{all}");
    assert_eq!(code, Some(1));

    // Another release is another hold.
    let releases = [
        ("1.0.0", MIDNIGHT - 90 * DAY),
        ("2.1.0", MIDNIGHT - 9 * DAY),
    ];
    ground.answers("late", "2.1.0", &releases)?;
    ground.refresh()?;
    ground.hold(&[hold("late", "2.1.0", "2027-01-03")])?;
    ground.commit_before(3)?;
    let (all, code) = ground.told()?;
    assert!(all.starts_with("held package late"), "{all}");
    assert_eq!(code, Some(0));
    Ok(())
}

#[test]
fn a_hold_that_a_second_branch_adds_again_counts_from_the_first_one() -> Fine {
    let ground = late("hold-branches")?;
    ground.git(&["branch", "side"])?;
    ground.hold(&[hold("late", "2.0.0", "2027-01-03")])?;
    ground.commit_before(20)?;
    ground.git(&["switch", "-q", "side"])?;
    ground.hold(&[hold("late", "2.0.0", "2027-01-03")])?;
    ground.commit_before(4)?;
    ground.git(&["merge", "-q", "-m", "both", "main"])?;
    let (all, code) = ground.told()?;
    assert!(all.contains("more than 14 days after 2026-12-04"), "{all}");
    assert_eq!(code, Some(1));
    Ok(())
}
