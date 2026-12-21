use hard_eng::batch::{
    Answer, Aside, Base, Branch, Cause, Checked, Facts, Fault, Join, Joined, Member, Refusal,
    Subject, With, next,
};

fn base() -> Base {
    Base {
        commit: "base-commit".into(),
        tree: "base".into(),
    }
}

fn branch(name: &str) -> Branch {
    Branch {
        name: name.into(),
        head: format!("head-{name}"),
    }
}

fn member(name: &str, paths: &[&str]) -> Member {
    Member {
        branch: branch(name),
        tree: format!("alone-{name}"),
        paths: paths.iter().map(|path| (*path).into()).collect(),
        passed_alone: true,
    }
}

fn onto(tree: &str, name: &str) -> Join {
    Join {
        onto: tree.into(),
        member: branch(name),
    }
}

fn conflict(paths: &[&str]) -> Joined {
    Joined::Conflict {
        paths: paths.iter().map(|path| (*path).into()).collect(),
    }
}

fn failed(jobs: &[&str]) -> Checked {
    Checked::Failed {
        jobs: jobs.iter().map(|job| (*job).into()).collect(),
    }
}

fn facts(joins: &[(&str, &str, Joined)], checks: &[(&str, Checked)]) -> Facts {
    Facts {
        joins: joins
            .iter()
            .map(|(tree, name, joined)| (onto(tree, name), joined.clone()))
            .collect(),
        checks: checks
            .iter()
            .map(|(tree, checked)| ((*tree).into(), checked.clone()))
            .collect(),
    }
}

fn tree(name: &str) -> Joined {
    Joined::Tree(name.into())
}

fn ready_pair() -> (Base, Vec<Member>, Facts) {
    (
        base(),
        vec![member("a", &["a.ts"]), member("b", &["b.ts"])],
        facts(
            &[("base", "a", tree("+a")), ("+a", "b", tree("+a+b"))],
            &[("+a+b", Checked::Passed)],
        ),
    )
}

fn at(place: usize, name: &str, fault: Fault) -> Refusal {
    Refusal {
        subject: Subject::Member {
            place,
            branch: branch(name),
        },
        fault,
    }
}

fn nameless_join() -> Join {
    let mut join = onto("base", "b");
    join.member.name.clear();
    join
}

fn headless_join() -> Join {
    let mut join = onto("base", "b");
    join.member.head.clear();
    join
}

type Change = fn(&mut Base, &mut Vec<Member>, &mut Facts);

#[test]
fn each_malformed_input_is_refused_by_its_place_and_its_fault() {
    let unnamed = Branch {
        name: String::new(),
        head: "head-b".into(),
    };
    let headless = Branch {
        name: "b".into(),
        head: String::new(),
    };
    let second = |branch: &Branch, fault| Refusal {
        subject: Subject::Member {
            place: 2,
            branch: branch.clone(),
        },
        fault,
    };
    let of = |subject: Subject, fault| Refusal { subject, fault };
    let rows: Vec<(&str, Change, Vec<Refusal>)> = vec![
        (
            "no member",
            |_, members, _| members.clear(),
            vec![of(Subject::Batch, Fault::NoMember)],
        ),
        (
            "base commit",
            |base, _, _| base.commit.clear(),
            vec![of(Subject::Base, Fault::EmptyCommit)],
        ),
        (
            "base tree",
            |base, _, _| base.tree.clear(),
            vec![of(Subject::Base, Fault::EmptyTree)],
        ),
        (
            "member name",
            |_, members, _| members[1].branch.name.clear(),
            vec![second(&unnamed, Fault::EmptyName)],
        ),
        (
            "member head",
            |_, members, _| members[1].branch.head.clear(),
            vec![second(&headless, Fault::EmptyCommit)],
        ),
        (
            "member tree",
            |_, members, _| members[1].tree.clear(),
            vec![at(2, "b", Fault::EmptyTree)],
        ),
        (
            "member path",
            |_, members, _| members[1].paths.push(String::new()),
            vec![at(2, "b", Fault::EmptyPath)],
        ),
        (
            "not passed alone",
            |_, members, _| members[1].passed_alone = false,
            vec![at(2, "b", Fault::NotPassedAlone)],
        ),
        (
            "a failed check of the member's own tree",
            |_, _, facts| {
                facts.checks.insert("alone-b".into(), failed(&["types"]));
            },
            vec![at(2, "b", Fault::NotPassedAlone)],
        ),
        (
            "one name twice",
            |_, members, _| members[1].branch.name = "a".into(),
            vec![
                at(1, "a", Fault::SameName),
                second(
                    &Branch {
                        name: "a".into(),
                        head: "head-b".into(),
                    },
                    Fault::SameName,
                ),
            ],
        ),
        (
            "one head twice",
            |_, members, _| members[1].branch.head = "head-a".into(),
            vec![
                at(1, "a", Fault::SameHead),
                second(
                    &Branch {
                        name: "b".into(),
                        head: "head-a".into(),
                    },
                    Fault::SameHead,
                ),
            ],
        ),
        (
            "conflict with no path",
            |_, _, facts| {
                facts.joins.insert(onto("+a", "b"), conflict(&[]));
            },
            vec![of(Subject::Join(onto("+a", "b")), Fault::NoConflictPath)],
        ),
        (
            "conflict with an empty path",
            |_, _, facts| {
                facts.joins.insert(onto("+a", "b"), conflict(&["b.ts", ""]));
            },
            vec![of(Subject::Join(onto("+a", "b")), Fault::EmptyPath)],
        ),
        (
            "join that made an empty tree",
            |_, _, facts| {
                facts.joins.insert(onto("+a", "b"), tree(""));
            },
            vec![of(Subject::Join(onto("+a", "b")), Fault::EmptyTree)],
        ),
        (
            "join onto an empty tree",
            |_, _, facts| {
                facts.joins.insert(onto("", "b"), tree("+b"));
            },
            vec![of(Subject::Join(onto("", "b")), Fault::EmptyTree)],
        ),
        (
            "join of a member with no name",
            |_, _, facts| {
                facts.joins.insert(nameless_join(), tree("+b"));
            },
            vec![of(Subject::Join(nameless_join()), Fault::EmptyName)],
        ),
        (
            "join of a member with no head",
            |_, _, facts| {
                facts.joins.insert(headless_join(), tree("+b"));
            },
            vec![of(Subject::Join(headless_join()), Fault::EmptyCommit)],
        ),
        (
            "failure with no job",
            |_, _, facts| {
                facts.checks.insert("+a+b".into(), failed(&[]));
            },
            vec![of(
                Subject::Check {
                    tree: "+a+b".into(),
                },
                Fault::NoFailedJob,
            )],
        ),
        (
            "failure with an empty job name",
            |_, _, facts| {
                facts.checks.insert("+a+b".into(), failed(&["types", ""]));
            },
            vec![of(
                Subject::Check {
                    tree: "+a+b".into(),
                },
                Fault::EmptyName,
            )],
        ),
        (
            "check of an empty tree",
            |_, _, facts| {
                facts.checks.insert(String::new(), Checked::Passed);
            },
            vec![of(
                Subject::Check {
                    tree: String::new(),
                },
                Fault::EmptyTree,
            )],
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(fact, change, expected)| {
            let (mut base, mut members, mut facts) = ready_pair();
            change(&mut base, &mut members, &mut facts);
            let got = next(&base, &members, &facts);
            (got != Answer::Refused(expected)).then(|| format!("{fact}: {got:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn one_refusal_names_every_member_and_every_fault() {
    let mut first = member("a", &[""]);
    first.passed_alone = false;
    let mut third = member("c", &["c.ts"]);
    third.tree = String::new();
    let members = [first, member("b", &["b.ts"]), third];
    let malformed = facts(&[("base", "b", conflict(&[]))], &[("+b", failed(&[]))]);
    assert_eq!(
        next(&base(), &members, &malformed),
        Answer::Refused(vec![
            at(1, "a", Fault::EmptyPath),
            at(1, "a", Fault::NotPassedAlone),
            at(3, "c", Fault::EmptyTree),
            Refusal {
                subject: Subject::Join(onto("base", "b")),
                fault: Fault::NoConflictPath,
            },
            Refusal {
                subject: Subject::Check { tree: "+b".into() },
                fault: Fault::NoFailedJob,
            },
        ])
    );
}

fn play(
    members: &[Member],
    mut facts: Facts,
    join: impl Fn(&Join) -> Joined,
    check: impl Fn(&str) -> Checked,
) -> Vec<Answer> {
    let mut answers = Vec::new();
    for _ in 0..200 {
        let answer = next(&base(), members, &facts);
        answers.push(answer.clone());
        match answer {
            Answer::Join(asked) => {
                let made = join(&asked);
                facts.joins.insert(asked, made);
            }
            Answer::Check { tree } => {
                let result = check(&tree);
                facts.checks.insert(tree, result);
            }
            Answer::Refused(_)
            | Answer::BaseFails { .. }
            | Answer::Nothing { .. }
            | Answer::Review { .. } => break,
        }
    }
    answers
}

fn play_table(members: &[Member], world: &Facts) -> Vec<Answer> {
    play(
        members,
        Facts::default(),
        |join| world.joins[join].clone(),
        |tree| world.checks[tree].clone(),
    )
}

fn ask_join(tree: &str, name: &str) -> Answer {
    Answer::Join(onto(tree, name))
}

fn ask_check(tree: &str) -> Answer {
    Answer::Check { tree: tree.into() }
}

fn review(tree: &str, kept: &[&str], aside: Vec<Aside>) -> Answer {
    Answer::Review {
        tree: tree.into(),
        kept: kept.iter().map(|name| branch(name)).collect(),
        aside,
    }
}

fn aside_by_paths(name: &str, paths: &[&str], with: With) -> Aside {
    Aside {
        member: branch(name),
        cause: Cause::Paths(paths.iter().map(|path| (*path).into()).collect()),
        with,
    }
}

#[test]
fn two_members_that_conflict_in_one_file_are_found_before_the_review_and_the_third_stays() {
    let members = [
        member("a", &["shared.ts"]),
        member("b", &["shared.ts"]),
        member("c", &["c.ts"]),
    ];
    let world = facts(
        &[
            ("base", "a", tree("+a")),
            ("+a", "b", conflict(&["shared.ts"])),
            ("+a", "c", tree("+a+c")),
        ],
        &[("+a+c", Checked::Passed)],
    );
    assert_eq!(
        play_table(&members, &world),
        vec![
            ask_join("base", "a"),
            ask_join("+a", "b"),
            ask_join("+a", "c"),
            ask_check("+a+c"),
            review(
                "+a+c",
                &["a", "c"],
                vec![aside_by_paths(
                    "b",
                    &["shared.ts"],
                    With::Member("a".into())
                )],
            ),
        ]
    );
}

#[test]
fn a_batch_ends_the_same_as_when_the_conflicting_member_was_never_in_it() {
    let world = facts(
        &[
            ("base", "a", tree("+a")),
            ("+a", "b", conflict(&["shared.ts"])),
            ("+a", "c", tree("+a+c")),
        ],
        &[("+a+c", Checked::Passed)],
    );
    let a = member("a", &["shared.ts"]);
    let c = member("c", &["c.ts"]);
    let end = play_table(&[a.clone(), c.clone()], &world);
    assert_eq!(end.last(), Some(&review("+a+c", &["a", "c"], vec![])));
    let with_b = play_table(&[a, member("b", &["shared.ts"]), c], &world);
    assert!(
        matches!(
            with_b.last(),
            Some(Answer::Review { tree, kept, .. })
                if tree == "+a+c" && *kept == [branch("a"), branch("c")]
        ),
        "{with_b:?}"
    );
}

#[test]
fn only_a_tree_equal_to_a_tree_that_passed_alone_needs_no_new_check() {
    let members = [member("a", &["a.ts"])];
    let rows = [
        ("alone-a", review("alone-a", &["a"], vec![])),
        ("+a", ask_check("+a")),
    ];
    for (joined, expected) in rows {
        let made = facts(&[("base", "a", tree(joined))], &[]);
        assert_eq!(next(&base(), &members, &made), expected, "{joined}");
    }
}

#[test]
fn a_batch_with_every_member_set_aside_has_nothing_to_review() {
    let members = [member("a", &["a.ts"]), member("b", &["b.ts"])];
    let world = facts(
        &[
            ("base", "a", conflict(&["a.ts"])),
            ("base", "b", conflict(&["b.ts"])),
        ],
        &[],
    );
    assert_eq!(
        play_table(&members, &world),
        vec![
            ask_join("base", "a"),
            ask_join("base", "b"),
            Answer::Nothing {
                aside: vec![
                    aside_by_paths("a", &["a.ts"], With::Base),
                    aside_by_paths("b", &["b.ts"], With::Base),
                ],
            },
        ]
    );
}

#[test]
fn a_moved_base_or_a_moved_member_voids_the_joins_made_before() {
    let (old_base, members, made) = ready_pair();
    assert_eq!(
        next(&old_base, &members, &made),
        review("+a+b", &["a", "b"], vec![])
    );
    let moved_base = Base {
        commit: "base-commit-2".into(),
        tree: "base-2".into(),
    };
    assert_eq!(next(&moved_base, &members, &made), ask_join("base-2", "a"));
    let mut moved = members;
    moved[1].branch.head = "head-b-2".into();
    moved[1].tree = "alone-b-2".into();
    assert_eq!(
        next(&old_base, &moved, &made),
        Answer::Join(Join {
            onto: "+a".into(),
            member: moved[1].branch.clone(),
        })
    );
}

#[test]
fn a_join_conflict_names_each_kept_member_before_it_that_changes_a_conflict_path() {
    let shared = ["shared.ts"];
    let own = ["own.ts"];
    let rows = [
        ("no member changes it", [own, own, own], With::Base),
        (
            "one kept member changes it",
            [own, shared, own],
            With::Member("b".into()),
        ),
        (
            "two kept members change it",
            [shared, shared, own],
            With::Each(vec!["a".into(), "b".into()]),
        ),
        (
            "only a later member changes it",
            [own, own, shared],
            With::Base,
        ),
    ];
    for (row, [a, b, later], with) in rows {
        let members = [
            member("a", &a),
            member("b", &b),
            member("c", &shared),
            member("d", &later),
        ];
        let made = facts(
            &[
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", conflict(&shared)),
                ("+a+b", "d", tree("+a+b+d")),
            ],
            &[("+a+b+d", Checked::Passed)],
        );
        assert_eq!(
            next(&base(), &members, &made),
            review(
                "+a+b+d",
                &["a", "b", "d"],
                vec![aside_by_paths("c", &shared, with)]
            ),
            "{row}"
        );
    }
}

#[test]
fn a_member_that_is_set_aside_is_not_named_as_the_conflict_of_a_later_one() {
    let members = [
        member("a", &["first.ts"]),
        member("b", &["first.ts", "second.ts"]),
        member("c", &["second.ts"]),
    ];
    let made = facts(
        &[
            ("base", "a", tree("+a")),
            ("+a", "b", conflict(&["first.ts"])),
            ("+a", "c", conflict(&["second.ts"])),
        ],
        &[("+a", Checked::Passed)],
    );
    assert_eq!(
        next(&base(), &members, &made),
        review(
            "+a",
            &["a"],
            vec![
                aside_by_paths("b", &["first.ts"], With::Member("a".into())),
                aside_by_paths("c", &["second.ts"], With::Base),
            ]
        )
    );
}
