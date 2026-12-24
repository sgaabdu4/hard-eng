use hard_eng::versions::rule::{Known, Next, Verdict, judge};
use std::collections::BTreeSet;

const DAY: u64 = 86_400;
/// 24 December 2026, 15:30 UTC, and the start of that day.
const READ: u64 = 1_798_126_200;
const TODAY: u64 = 20_811;
const MIDNIGHT: u64 = TODAY * DAY;

/// Releases with their age in seconds at the start of the day of the copy.
fn known(latest: &str, releases: &[(&str, u64)]) -> Known {
    Known {
        latest: Some(latest.to_owned()),
        releases: releases
            .iter()
            .map(|(version, age)| ((*version).to_owned(), Some(MIDNIGHT - age)))
            .collect(),
        judged: releases
            .iter()
            .map(|(version, _)| (*version).to_owned())
            .collect(),
        ..Known::default()
    }
}

fn of(version: &str, known: &Known) -> Verdict {
    judge(version, known, &BTreeSet::new(), READ)
}

fn due(to: &str, since: u64, is_late: bool) -> Verdict {
    Verdict::Due {
        to: to.to_owned(),
        since,
        is_late,
        next: None,
    }
}

fn soon(to: &str, day: u64) -> Verdict {
    Verdict::Soon(Next {
        to: to.to_owned(),
        day,
    })
}

fn faults(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn the_day_of_the_copy_is_the_one_of_its_second() {
    assert_eq!(READ / DAY, TODAY);
}

#[test]
fn a_release_is_due_at_three_days_and_not_one_second_earlier() {
    let old = ("1.0.0", 100 * DAY);
    let rows = [
        (3 * DAY, due("1.1.0", TODAY, false)),
        (3 * DAY - 1, soon("1.1.0", TODAY + 1)),
        (0, soon("1.1.0", TODAY + 3)),
        (7 * DAY - 1, due("1.1.0", TODAY - 3, false)),
        (7 * DAY, due("1.1.0", TODAY - 4, true)),
    ];
    for (age, wanted) in rows {
        let known = known("1.1.0", &[old, ("1.1.0", age)]);
        assert_eq!(of("1.0.0", &known), wanted, "{age} seconds");
        assert_eq!(of("1.1.0", &known), Verdict::Newest, "{age} seconds");
    }
}

#[test]
fn a_release_of_the_day_of_the_copy_waits_three_whole_days() {
    let mut known = known("1.1.0", &[("1.0.0", 100 * DAY)]);
    known.releases.insert("1.1.0".into(), Some(READ - 60));
    assert_eq!(of("1.0.0", &known), soon("1.1.0", TODAY + 4));
}

#[test]
fn the_waiting_began_with_the_first_release_that_was_not_taken() {
    let known = known(
        "2.0.0",
        &[
            ("0.9.9", 5 * DAY),
            ("1.0.0", 100 * DAY),
            ("1.0.1", 40 * DAY),
            ("1.1.0", 4 * DAY),
            ("2.0.0", DAY),
        ],
    );
    let wanted = Verdict::Due {
        to: "1.1.0".into(),
        since: TODAY - 37,
        is_late: true,
        next: Some(Next {
            to: "2.0.0".into(),
            day: TODAY + 2,
        }),
    };
    assert_eq!(of("1.0.0", &known), wanted);
    assert_eq!(of("1.1.0", &known), soon("2.0.0", TODAY + 2));
}

#[test]
fn versions_are_compared_by_number() {
    let known = known("1.10.0", &[("1.9.0", 100 * DAY), ("1.10.0", 5 * DAY)]);
    assert_eq!(of("1.9.0", &known), due("1.10.0", TODAY - 2, false));
    assert_eq!(of("1.10.0", &known), Verdict::Newest);
}

#[test]
fn a_pre_release_and_a_release_above_the_latest_tag_are_not_offered() {
    let all = [
        ("1.0.0", 100 * DAY),
        ("1.1.0", 50 * DAY),
        ("2.0.0-rc.1", 40 * DAY),
        ("2.0.0", 30 * DAY),
    ];
    assert_eq!(
        of("1.0.0", &known("1.1.0", &all)),
        due("1.1.0", TODAY - 47, true)
    );
    assert_eq!(of("1.1.0", &known("1.1.0", &all)), Verdict::Newest);
    assert_eq!(
        of("1.1.0", &known("2.0.0", &all)),
        due("2.0.0", TODAY - 27, true)
    );
    let mut only = known("2.0.0", &all);
    only.releases.remove("2.0.0");
    assert_eq!(of("1.1.0", &only), Verdict::Newest);
}

#[test]
fn a_latest_tag_that_went_back_below_the_version_in_use_makes_nothing_due() {
    let known = known(
        "1.0.0",
        &[
            ("1.0.0", 100 * DAY),
            ("1.1.0", 50 * DAY),
            ("1.2.0", 40 * DAY),
        ],
    );
    assert_eq!(of("1.1.0", &known), Verdict::Newest);
    assert_eq!(of("1.0.0", &known), Verdict::Newest);
}

#[test]
fn a_release_date_that_is_missing_or_in_the_future_is_not_known() {
    for date in [None, Some(READ + 1), Some(u64::MAX)] {
        let mut known = known("1.1.0", &[("1.0.0", 100 * DAY)]);
        known.releases.insert("1.1.0".into(), date);
        let why = "the release 1.1.0 has no date that can be used";
        assert_eq!(of("1.0.0", &known), Verdict::NotKnown(why.into()));
        assert_eq!(of("1.1.0", &known), Verdict::Newest, "{date:?}");
        // Another release is still offered.
        known
            .releases
            .insert("1.0.5".into(), Some(MIDNIGHT - 5 * DAY));
        assert_eq!(of("1.0.0", &known), due("1.0.5", TODAY - 2, false));
    }
}

#[test]
fn a_version_or_a_latest_tag_that_cannot_be_ordered_is_not_known() {
    let good = known("1.1.0", &[("1.1.0", 5 * DAY)]);
    assert!(matches!(of("banana", &good), Verdict::NotKnown(_)));
    let mut none = good.clone();
    none.latest = None;
    assert!(matches!(of("1.0.0", &none), Verdict::NotKnown(_)));
    none.latest = Some("next".into());
    assert!(matches!(of("1.0.0", &none), Verdict::NotKnown(_)));
    assert_eq!(of("1.0.0", &good), due("1.1.0", TODAY - 2, false));
}

#[test]
fn a_known_fault_is_due_at_once_when_a_newer_release_lacks_it() {
    let mut known = known("1.2.0", &[("1.0.0", 100 * DAY), ("1.2.0", 60)]);
    known.faults.insert("1.0.0".into(), faults(&["GHSA-1"]));
    let wanted = Verdict::Fault {
        to: "1.2.0".into(),
        faults: faults(&["GHSA-1"]),
    };
    assert_eq!(of("1.0.0", &known), wanted);
    known
        .releases
        .insert("1.1.0".into(), Some(MIDNIGHT - 9 * DAY));
    assert_eq!(of("1.0.0", &known), wanted, "the faults of 1.1.0 are open");
    // A release that is old enough goes first.
    known.judged.insert("1.1.0".into());
    let wanted = Verdict::Fault {
        to: "1.1.0".into(),
        faults: faults(&["GHSA-1"]),
    };
    assert_eq!(of("1.0.0", &known), wanted);
    known.faults.clear();
    assert!(matches!(of("1.0.0", &known), Verdict::Due { .. }));
}

#[test]
fn a_fault_that_no_newer_release_lacks_is_told_as_one_with_no_repair() {
    let mut known = known("1.1.0", &[("1.0.0", 100 * DAY), ("1.1.0", 9 * DAY)]);
    for version in ["1.0.0", "1.1.0"] {
        known.faults.insert(version.into(), faults(&["GHSA-1"]));
    }
    // The newer release is not worse, so it is offered as any other one.
    assert_eq!(of("1.0.0", &known), due("1.1.0", TODAY - 6, true));
    assert_eq!(of("1.1.0", &known), Verdict::NoRepair(faults(&["GHSA-1"])));
}

#[test]
fn a_release_with_a_fault_that_the_version_in_use_lacks_is_not_offered() {
    let mut known = known(
        "1.2.0",
        &[("1.0.0", 100 * DAY), ("1.1.0", 9 * DAY), ("1.2.0", 8 * DAY)],
    );
    assert_eq!(of("1.0.0", &known), due("1.2.0", TODAY - 6, true));
    known.faults.insert("1.2.0".into(), faults(&["GHSA-2"]));
    assert_eq!(of("1.0.0", &known), due("1.1.0", TODAY - 6, true));
}

#[test]
fn a_young_release_is_no_repair_of_a_version_that_can_be_malware() {
    let mut known = known("1.2.0", &[("1.1.0", 9 * DAY), ("1.2.0", 60)]);
    known.faults.insert("1.1.0".into(), faults(&["MAL-1"]));
    assert!(matches!(of("1.1.0", &known), Verdict::Fault { .. }));
    known.malware.insert("1.1.0".into());
    assert_eq!(of("1.1.0", &known), soon("1.2.0", TODAY + 3));
}

#[test]
fn a_barred_release_is_left_out_and_the_next_one_counts() {
    let mut known = known("2.0.0", &[("1.0.0", 100 * DAY), ("2.0.0", 9 * DAY)]);
    let barred = BTreeSet::from(["2.0.0"]);
    assert_eq!(judge("1.0.0", &known, &barred, READ), Verdict::Newest);
    known
        .releases
        .insert("1.1.0".into(), Some(MIDNIGHT - 4 * DAY));
    assert_eq!(
        judge("1.0.0", &known, &barred, READ),
        due("1.1.0", TODAY - 1, false)
    );
}

#[test]
fn a_repair_with_no_date_is_due_at_once_but_not_for_malware() {
    for date in [None, Some(READ + 1)] {
        let mut known = known("1.1.0", &[("1.0.0", 100 * DAY), ("1.1.0", 0)]);
        known.releases.insert("1.1.0".into(), date);
        known.faults.insert("1.0.0".into(), faults(&["GHSA-1"]));
        let wanted = Verdict::Fault {
            to: "1.1.0".into(),
            faults: faults(&["GHSA-1"]),
        };
        assert_eq!(of("1.0.0", &known), wanted);
        // A repair with a date goes first.
        known.releases.insert("1.0.5".into(), Some(MIDNIGHT));
        known.judged.insert("1.0.5".into());
        assert!(matches!(of("1.0.0", &known), Verdict::Fault { to, .. } if to == "1.0.5"));
        known.releases.remove("1.0.5");
        known.malware.insert("1.0.0".into());
        assert!(matches!(of("1.0.0", &known), Verdict::NotKnown(_)));
        known.malware.clear();
        known.judged.remove("1.1.0");
        assert!(matches!(of("1.0.0", &known), Verdict::NotKnown(_)));
    }
}
