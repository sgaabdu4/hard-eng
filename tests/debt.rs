use hard_eng::debt::{
    Answer, Change, Cohort, Estimate, Fault, Inputs, Kind, Moved, Numbers, allowed, compare,
    estimate,
};
use std::collections::BTreeMap;

const BASE: &str = "base-commit-1";
const NEW_BASE: &str = "base-commit-2";

const KINDS: [(Kind, bool); 6] = [
    (Kind::Ordinary, true),
    (Kind::ClassB, true),
    (Kind::ClassA, true),
    (Kind::Small, false),
    (Kind::VersionOnly, false),
    (Kind::Hotfix, false),
];

fn inputs(base: &str, kind: Kind, cohorts: &[(&str, u64, u64)], counts: &[(&str, u64)]) -> Inputs {
    Inputs {
        base: base.into(),
        kind,
        cohorts: cohorts
            .iter()
            .map(|(rule, first, counted)| Cohort {
                rule: (*rule).into(),
                first: *first,
                counted: *counted,
            })
            .collect(),
        counts: counts
            .iter()
            .map(|(rule, now)| ((*rule).into(), *now))
            .collect(),
    }
}

fn numbers(estimate: &Estimate, rule: &str) -> Numbers {
    match estimate.rows.get(rule) {
        Some(Ok(numbers)) => *numbers,
        other => unreachable!("{rule} has no numbers: {other:?}"),
    }
}

fn second_reading(first: u64, counted: u64, now: u64) -> (u64, u64) {
    let steps_left = [9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 0][counted as usize];
    let allowed = (0..=first)
        .find(|whole| whole * 10 >= first * steps_left)
        .unwrap_or(first);
    let must_go = (0..=now).find(|gone| now - gone <= allowed).unwrap_or(now);
    (allowed, must_go)
}

fn pay_eleven(first: u64) -> Vec<(u64, u64)> {
    let mut now = first;
    let mut counted = 0;
    (0..11)
        .map(|_| {
            let seen = estimate(&inputs(
                BASE,
                Kind::Ordinary,
                &[("rule-a", first, counted)],
                &[("rule-a", now)],
            ));
            let row = numbers(&seen, "rule-a");
            now -= row.must_go;
            counted = Kind::Ordinary.counted_after(counted);
            (row.allowed, row.must_go)
        })
        .collect()
}

#[test]
fn a_first_count_of_twenty_steps_down_by_two_and_ends_at_the_tenth() {
    let after: Vec<_> = (1..=11).map(|counted| allowed(20, counted)).collect();
    assert_eq!(
        after,
        [18, 16, 14, 12, 10, 8, 6, 4, 2, 0, 0].map(Ok::<u64, Fault>)
    );
}

#[test]
fn a_first_count_of_one_falls_due_at_the_tenth_and_not_before() {
    let after: Vec<_> = (1..=11).map(|counted| allowed(1, counted)).collect();
    assert_eq!(
        after,
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0].map(Ok::<u64, Fault>)
    );
}

#[test]
fn a_product_that_does_not_fit_is_named_and_not_wrapped() {
    let largest = 1_844_674_407_370_955_161;
    assert_eq!(allowed(largest, 0), Ok(largest));
    assert_eq!(allowed(largest + 1, 0), Err(Fault::TooLarge));
    assert_eq!(allowed(u64::MAX, 8), Err(Fault::TooLarge));
    assert_eq!(allowed(u64::MAX, 9), Ok(1_844_674_407_370_955_162));
    assert_eq!(allowed(u64::MAX, 10), Ok(0));
    assert_eq!(allowed(u64::MAX, u64::MAX), Ok(0));
}

#[test]
fn only_a_kind_that_owes_moves_the_count_of_pull_requests() {
    for (kind, owes) in KINDS {
        assert_eq!(kind.owes(), owes, "{kind:?}");
        for counted in 0..=11 {
            let after = if owes { counted + 1 } else { counted };
            assert_eq!(kind.counted_after(counted), after, "{kind:?} at {counted}");
        }
        assert_eq!(kind.counted_after(u64::MAX), u64::MAX, "{kind:?}");
    }
}

#[test]
fn a_change_that_owes_nothing_between_two_steps_takes_no_step() {
    let landed = [
        Kind::Ordinary,
        Kind::Hotfix,
        Kind::ClassB,
        Kind::Small,
        Kind::VersionOnly,
        Kind::ClassA,
    ];
    let mut counted = 0;
    let after = landed.map(|kind| {
        counted = kind.counted_after(counted);
        allowed(20, counted)
    });
    assert_eq!(after, [18, 18, 16, 16, 16, 14].map(Ok));
}

#[test]
fn a_cohort_of_twenty_is_paid_in_ten_equal_steps_over_eleven_pull_requests() {
    assert_eq!(
        pay_eleven(20),
        [
            (18, 2),
            (16, 2),
            (14, 2),
            (12, 2),
            (10, 2),
            (8, 2),
            (6, 2),
            (4, 2),
            (2, 2),
            (0, 2),
            (0, 0),
        ]
    );
}

#[test]
fn a_cohort_of_one_is_paid_by_the_tenth_of_eleven_pull_requests() {
    assert_eq!(
        pay_eleven(1),
        [
            (1, 0),
            (1, 0),
            (1, 0),
            (1, 0),
            (1, 0),
            (1, 0),
            (1, 0),
            (1, 0),
            (1, 0),
            (0, 1),
            (0, 0),
        ]
    );
}

#[test]
fn an_estimate_names_its_base_its_kind_and_the_numbers_of_each_rule() {
    let cohorts = [("rule-a", 20, 3), ("rule-b", 5, 9), ("rule-c", 7, 0)];
    let counts = [("rule-a", 14), ("rule-b", 4), ("rule-c", 2)];
    for (kind, owes) in KINDS {
        let seen = estimate(&inputs(BASE, kind, &cohorts, &counts));
        assert_eq!(seen.base, Ok(BASE.into()));
        assert_eq!(seen.kind, kind);
        assert_eq!(seen.kind.owes(), owes);
        let row = |first, counted, now, allowed, must_go| {
            Ok(Numbers {
                first,
                counted,
                now,
                allowed,
                must_go,
            })
        };
        assert_eq!(
            seen.rows,
            BTreeMap::from([
                ("rule-a".into(), row(20, 3, 14, 12, 2)),
                ("rule-b".into(), row(5, 9, 4, 0, 4)),
                ("rule-c".into(), row(7, 0, 2, 7, 0)),
            ]),
            "{kind:?}"
        );
    }
}

#[test]
fn each_generated_cohort_gets_the_numbers_of_the_second_reading() {
    let mut rows = 0;
    for first in 1..=40_u64 {
        let mut before = first;
        assert_eq!(allowed(first, 0), Ok(first));
        for counted in 0..=11_u64 {
            let (allowed, _) = second_reading(first, counted, 0);
            assert!(allowed <= before, "{first} at {counted}");
            assert!(
                counted < 9 || allowed == 0,
                "the tenth pull request leaves {allowed} of {first}"
            );
            before = allowed;
            for now in 0..=first {
                let (_, must_go) = second_reading(first, counted, now);
                for (kind, _) in KINDS {
                    let seen = estimate(&inputs(
                        BASE,
                        kind,
                        &[("rule-a", first, counted)],
                        &[("rule-a", now)],
                    ));
                    assert_eq!(
                        seen.rows,
                        BTreeMap::from([(
                            "rule-a".into(),
                            Ok(Numbers {
                                first,
                                counted,
                                now,
                                allowed,
                                must_go,
                            })
                        )]),
                        "{kind:?}"
                    );
                    rows += 1;
                }
            }
        }
    }
    assert_eq!(rows, 61_920);
}

type Case<'a> = (
    &'a [(&'a str, u64, u64)],
    &'a [(&'a str, u64)],
    &'a str,
    Option<Fault>,
);

#[test]
fn each_fault_names_its_rule_and_keeps_the_line_of_every_other_rule() {
    let above = |first, now| Some(Fault::AboveFirst { first, now });
    let cases: [Case; 17] = [
        (
            &[],
            &[("rule-x", 3)],
            "rule-x",
            Some(Fault::NoCohort { now: 3 }),
        ),
        (&[], &[("rule-x", 0)], "rule-x", None),
        (
            &[("rule-x", 5, 1), ("rule-x", 5, 1)],
            &[("rule-x", 3)],
            "rule-x",
            Some(Fault::TwoCohorts),
        ),
        (
            &[("rule-x", 5, 1), ("rule-x", 9, 2)],
            &[("rule-x", 3)],
            "rule-x",
            Some(Fault::TwoCohorts),
        ),
        (
            &[("rule-x", 5, 1), ("rule-x", 0, 2)],
            &[("rule-x", 9)],
            "rule-x",
            Some(Fault::TwoCohorts),
        ),
        (
            &[("rule-x", 5, 1), ("rule-x", 5, 1)],
            &[],
            "rule-x",
            Some(Fault::TwoCohorts),
        ),
        (
            &[("rule-x", 0, 1)],
            &[("rule-x", 0)],
            "rule-x",
            Some(Fault::FirstZero),
        ),
        (
            &[("rule-x", 0, 1)],
            &[("rule-x", 3)],
            "rule-x",
            Some(Fault::FirstZero),
        ),
        (&[("rule-x", 0, 1)], &[], "rule-x", Some(Fault::FirstZero)),
        (&[("rule-x", 5, 1)], &[], "rule-x", Some(Fault::NoCount)),
        (&[("rule-x", 5, 1)], &[("rule-x", 6)], "rule-x", above(5, 6)),
        (
            &[("rule-x", 5, 10)],
            &[("rule-x", 6)],
            "rule-x",
            above(5, 6),
        ),
        (
            &[("rule-x", u64::MAX, 0)],
            &[("rule-x", 3)],
            "rule-x",
            Some(Fault::TooLarge),
        ),
        (&[("", 5, 1)], &[("", 3)], "", Some(Fault::EmptyRule)),
        (&[], &[("", 0)], "", Some(Fault::EmptyRule)),
        (&[], &[("", 3)], "", Some(Fault::EmptyRule)),
        (&[("", 5, 1), ("", 0, 1)], &[], "", Some(Fault::EmptyRule)),
    ];
    let good = Ok(Numbers {
        first: 20,
        counted: 3,
        now: 14,
        allowed: 12,
        must_go: 2,
    });
    for (cohorts, counts, rule, fault) in cases {
        for (kind, _) in KINDS {
            let mut given = inputs(
                BASE,
                kind,
                &[&[("rule-a", 20, 3)], cohorts, &[("rule-z", 20, 3)]].concat(),
                &[&[("rule-a", 14), ("rule-z", 14)], counts].concat(),
            );
            let mut rows =
                BTreeMap::from([("rule-a".to_owned(), good), ("rule-z".to_owned(), good)]);
            rows.extend(fault.map(|fault| (rule.to_owned(), Err(fault))));
            assert_eq!(
                estimate(&given).rows,
                rows,
                "{kind:?} {cohorts:?} {counts:?}"
            );
            given.cohorts.reverse();
            assert_eq!(estimate(&given).rows, rows, "reversed {cohorts:?}");
        }
    }
}

#[test]
fn a_count_equal_to_the_first_count_is_no_fault() {
    let seen = estimate(&inputs(
        BASE,
        Kind::Ordinary,
        &[("rule-x", 5, 1)],
        &[("rule-x", 5)],
    ));
    assert_eq!(numbers(&seen, "rule-x").must_go, 1);
}

#[test]
fn an_empty_base_is_refused_and_every_rule_keeps_its_line() {
    let cohorts = [("rule-a", 20, 3), ("rule-x", 0, 1)];
    let counts = [("rule-a", 14), ("rule-x", 1)];
    let named = estimate(&inputs(BASE, Kind::Ordinary, &cohorts, &counts));
    let unnamed = estimate(&inputs("", Kind::Ordinary, &cohorts, &counts));
    assert_eq!(unnamed.base, Err(Fault::EmptyBase));
    assert_eq!(unnamed.rows, named.rows);
    assert_eq!(numbers(&unnamed, "rule-a").must_go, 2);
    assert_eq!(unnamed.rows.get("rule-x"), Some(&Err(Fault::FirstZero)));
}

fn change(older: &Estimate, newer: &Inputs, rule: &str, moved: Option<Moved>) -> Change {
    Change {
        rule: rule.into(),
        before: older.rows.get(rule).copied(),
        after: estimate(newer).rows.get(rule).copied(),
        moved,
    }
}

fn moved(first: bool, counted: bool, now: bool) -> Option<Moved> {
    Some(Moved {
        first,
        counted,
        now,
    })
}

#[test]
fn a_second_branch_that_cleared_the_same_findings_owes_again_at_the_new_base() {
    let cohorts = |counted| {
        [
            ("rule-a", 20, counted),
            ("rule-b", 30, counted),
            ("rule-one", 1, counted),
        ]
    };
    let at_start = [("rule-a", 14), ("rule-b", 20), ("rule-one", 1)];
    let after_clearing = [("rule-a", 12), ("rule-b", 20), ("rule-one", 1)];

    let first = estimate(&inputs(BASE, Kind::Ordinary, &cohorts(3), &at_start));
    let second = first.clone();
    assert_eq!(numbers(&first, "rule-a").must_go, 2);
    let second_done = estimate(&inputs(BASE, Kind::Ordinary, &cohorts(3), &after_clearing));
    assert_eq!(numbers(&second_done, "rule-a").must_go, 0);

    let new_base = inputs(NEW_BASE, Kind::Ordinary, &cohorts(4), &after_clearing);
    let now = estimate(&new_base);
    assert_eq!(numbers(&now, "rule-a").must_go, 2);
    assert_eq!(numbers(&now, "rule-b").must_go, 5);
    assert_eq!(
        compare(&second, &new_base),
        Answer::Changed {
            kinds: None,
            rules: vec![
                change(&second, &new_base, "rule-a", moved(false, true, true)),
                change(&second, &new_base, "rule-b", moved(false, true, false)),
            ],
        }
    );
    assert_eq!(
        compare(&second_done, &new_base),
        Answer::Changed {
            kinds: None,
            rules: vec![
                change(&second_done, &new_base, "rule-a", moved(false, true, false)),
                change(&second_done, &new_base, "rule-b", moved(false, true, false)),
            ],
        }
    );
}

#[test]
fn a_moved_base_changes_an_answer_only_where_the_numbers_differ() {
    let cohorts: Vec<(u64, u64, u64)> = (1..=5)
        .flat_map(|first| {
            (0..=11).flat_map(move |counted| (0..=first).map(move |now| (first, counted, now)))
        })
        .collect();
    let mut pairs = 0;
    for old in &cohorts {
        let (first, counted, now) = *old;
        let older = estimate(&inputs(
            BASE,
            Kind::Ordinary,
            &[("rule-a", first, counted)],
            &[("rule-a", now)],
        ));
        for new in &cohorts {
            let (new_first, new_counted, new_now) = *new;
            let newer = inputs(
                NEW_BASE,
                Kind::Ordinary,
                &[("rule-a", new_first, new_counted)],
                &[("rule-a", new_now)],
            );
            let same = now == new_now
                && second_reading(first, counted, now)
                    == second_reading(new_first, new_counted, new_now);
            let expected = if same {
                Answer::Same
            } else {
                Answer::Changed {
                    kinds: None,
                    rules: vec![change(
                        &older,
                        &newer,
                        "rule-a",
                        moved(first != new_first, counted != new_counted, now != new_now),
                    )],
                }
            };
            assert_eq!(compare(&older, &newer), expected, "{old:?} to {new:?}");
            pairs += 1;
        }
    }
    assert_eq!(pairs, 57_600);
}

#[test]
fn a_rule_without_numbers_on_a_side_is_never_the_same() {
    type Side<'a> = (&'a [(&'a str, u64, u64)], &'a [(&'a str, u64)]);
    let good: Side = (&[("rule-x", 5, 1)], &[("rule-x", 3)]);
    let faulty: Side = (&[("rule-x", 5, 1)], &[]);
    let absent: Side = (&[], &[]);
    for (old, new) in [
        (good, faulty),
        (faulty, good),
        (faulty, faulty),
        (good, absent),
        (absent, good),
    ] {
        let older = estimate(&inputs(BASE, Kind::Ordinary, old.0, old.1));
        let newer = inputs(NEW_BASE, Kind::Ordinary, new.0, new.1);
        assert_eq!(
            compare(&older, &newer),
            Answer::Changed {
                kinds: None,
                rules: vec![change(&older, &newer, "rule-x", None)],
            },
            "{old:?} to {new:?}"
        );
    }
    let older = estimate(&inputs(BASE, Kind::Ordinary, &[], &[]));
    let newer = inputs(NEW_BASE, Kind::Ordinary, &[], &[]);
    assert_eq!(compare(&older, &newer), Answer::Same);
}

#[test]
fn an_older_estimate_of_another_kind_is_never_the_same() {
    let cohorts = [("rule-a", 20, 3)];
    let counts = [("rule-a", 14)];
    for (old, _) in KINDS {
        for (new, _) in KINDS {
            let older = estimate(&inputs(BASE, old, &cohorts, &counts));
            let expected = if old == new {
                Answer::Same
            } else {
                Answer::Changed {
                    kinds: Some((old, new)),
                    rules: vec![],
                }
            };
            assert_eq!(
                compare(&older, &inputs(NEW_BASE, new, &cohorts, &counts)),
                expected
            );
        }
    }
}

#[test]
fn an_estimate_with_no_base_gives_no_answer() {
    for (old, new) in [("", NEW_BASE), (BASE, ""), ("", "")] {
        let older = estimate(&inputs(old, Kind::Ordinary, &[], &[]));
        assert_eq!(
            compare(&older, &inputs(new, Kind::Ordinary, &[], &[])),
            Answer::Refused(Fault::EmptyBase),
            "{old:?} to {new:?}"
        );
    }
}

#[test]
fn a_rule_that_judges_only_new_lines_owes_nothing_and_still_allows_no_more_than_its_first_count() {
    let rule = "own-rules ui-screen-styling";
    for counted in [0, 5, 10] {
        let at = |now| {
            let seen = estimate(&inputs(
                BASE,
                Kind::Ordinary,
                &[(rule, 20, counted)],
                &[(rule, now)],
            ));
            seen.rows[rule]
        };
        assert_eq!(at(20).map(|row| (row.allowed, row.must_go)), Ok((20, 0)));
        assert_eq!(at(21), Err(Fault::AboveFirst { first: 20, now: 21 }));
    }
}
