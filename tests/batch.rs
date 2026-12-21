use hard_eng::batch::{
    Answer, Aside, Base, Branch, Cause, Checked, Facts, Fault, Join, Joined, Member, Move, Refusal,
    Subject, With, next,
};
use std::collections::BTreeMap;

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
        own_base: "old-base".into(),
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

fn moved(from: &str, to: &str) -> Move {
    Move {
        from: from.into(),
        to: to.into(),
    }
}

fn moves(paths: &[&str]) -> BTreeMap<Move, Vec<String>> {
    let paths = paths.iter().map(|path| (*path).into()).collect();
    BTreeMap::from([(moved("old-base", "base"), paths)])
}

fn on_this_base(mut member: Member) -> Member {
    member.own_base = "base".into();
    member
}

fn each(members: &[&str], base: bool) -> With {
    With::Each {
        members: members.iter().map(|name| (*name).into()).collect(),
        base,
    }
}

fn one_of(members: &[&str], base: bool) -> With {
    With::OneOf {
        members: members.iter().map(|name| (*name).into()).collect(),
        base,
    }
}

fn facts(joins: &[(&str, &str, Joined)], checks: &[(&str, Checked)]) -> Facts {
    Facts {
        moves: moves(&["moved.ts"]),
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
            "member's own base",
            |_, members, _| members[1].own_base.clear(),
            vec![at(2, "b", Fault::EmptyTree)],
        ),
        (
            "own base with no move to this base",
            |_, members, _| members[1].own_base = "older-base".into(),
            vec![at(2, "b", Fault::NoBaseMove)],
        ),
        (
            "moves to another base only",
            |_, _, facts| {
                facts.moves = BTreeMap::from([(moved("old-base", "base-2"), vec!["x.ts".into()])]);
            },
            vec![at(1, "a", Fault::NoBaseMove), at(2, "b", Fault::NoBaseMove)],
        ),
        (
            "move with no path",
            |_, _, facts| {
                facts.moves.insert(moved("old-base", "base"), vec![]);
            },
            vec![of(
                Subject::Move(moved("old-base", "base")),
                Fault::NoMovedPath,
            )],
        ),
        (
            "move with an empty path",
            |_, _, facts| {
                facts.moves.insert(
                    moved("old-base", "base"),
                    vec!["x.ts".into(), String::new()],
                );
            },
            vec![of(
                Subject::Move(moved("old-base", "base")),
                Fault::EmptyPath,
            )],
        ),
        (
            "move from a tree to itself",
            |_, _, facts| {
                facts
                    .moves
                    .insert(moved("base", "base"), vec!["x.ts".into()]);
            },
            vec![of(Subject::Move(moved("base", "base")), Fault::NoMove)],
        ),
        (
            "move from an empty tree",
            |_, _, facts| {
                facts.moves.insert(moved("", "base"), vec!["x.ts".into()]);
            },
            vec![of(Subject::Move(moved("", "base")), Fault::EmptyTree)],
        ),
        (
            "move to an empty tree",
            |_, _, facts| {
                facts
                    .moves
                    .insert(moved("old-base", ""), vec!["x.ts".into()]);
            },
            vec![of(Subject::Move(moved("old-base", "")), Fault::EmptyTree)],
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
        Facts {
            moves: world.moves.clone(),
            ..Facts::default()
        },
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
    let (old_base, members, mut made) = ready_pair();
    made.moves
        .insert(moved("old-base", "base-2"), vec!["moved.ts".into()]);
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
fn a_member_on_this_base_needs_no_move_of_the_base() {
    let members = [on_this_base(member("a", &["a.ts"]))];
    assert_eq!(
        next(&base(), &members, &Facts::default()),
        ask_join("base", "a")
    );
}

#[test]
fn a_join_conflict_names_each_kept_member_before_it_and_the_base_that_change_a_conflict_path() {
    let shared = ["shared.ts"];
    let own = ["own.ts"];
    let rows = [
        ("no member changes it", [own, own, own], own, With::Base),
        (
            "one kept member changes it",
            [own, shared, own],
            own,
            With::Member("b".into()),
        ),
        (
            "two kept members change it",
            [shared, shared, own],
            own,
            each(&["a", "b"], false),
        ),
        (
            "only a later member changes it",
            [own, own, shared],
            own,
            With::Base,
        ),
        (
            "only the base changes it",
            [own, own, own],
            shared,
            With::Base,
        ),
        (
            "the base and one kept member change it",
            [own, shared, own],
            shared,
            each(&["b"], true),
        ),
        (
            "the base and two kept members change it",
            [shared, shared, own],
            shared,
            each(&["a", "b"], true),
        ),
    ];
    for (row, [a, b, later], base_paths, with) in rows {
        let members = [
            member("a", &a),
            member("b", &b),
            member("c", &shared),
            member("d", &later),
        ];
        let mut made = facts(
            &[
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", conflict(&shared)),
                ("+a+b", "d", tree("+a+b+d")),
            ],
            &[("+a+b+d", Checked::Passed)],
        );
        made.moves = moves(&base_paths);
        made.moves
            .insert(moved("other-base", "base"), vec!["shared.ts".into()]);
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

fn aside_by_jobs(name: &str, jobs: &[&str], with: With) -> Aside {
    Aside {
        member: branch(name),
        cause: Cause::Jobs(jobs.iter().map(|job| (*job).into()).collect()),
        with,
    }
}

#[test]
fn two_members_that_join_and_fail_one_job_are_found_before_the_review_and_the_third_stays() {
    let members = [
        member("a", &["a.ts"]),
        member("b", &["b.ts"]),
        member("c", &["c.ts"]),
    ];
    let world = facts(
        &[
            ("base", "a", tree("+a")),
            ("+a", "b", tree("+a+b")),
            ("+a+b", "c", tree("+a+b+c")),
            ("+a", "c", tree("+a+c")),
        ],
        &[
            ("+a", Checked::Passed),
            ("+a+b", failed(&["types"])),
            ("+a+b+c", failed(&["lint", "types"])),
            ("+a+c", Checked::Passed),
        ],
    );
    assert_eq!(
        play_table(&members, &world),
        vec![
            ask_join("base", "a"),
            ask_join("+a", "b"),
            ask_join("+a+b", "c"),
            ask_check("+a+b+c"),
            ask_check("+a"),
            ask_check("+a+b"),
            ask_join("+a", "c"),
            ask_check("+a+c"),
            review(
                "+a+c",
                &["a", "c"],
                vec![aside_by_jobs("b", &["types"], one_of(&["a"], true))],
            ),
        ]
    );
}

#[test]
fn a_member_that_fails_with_the_new_base_alone_names_the_base_and_never_only_the_innocent_member() {
    let members = [member("a", &["x.ts"]), member("b", &["x.ts"])];
    let made = facts(
        &[
            ("base", "a", tree("+a")),
            ("+a", "b", tree("+a+b")),
            ("base", "b", tree("+b")),
        ],
        &[
            ("+a", Checked::Passed),
            ("+a+b", failed(&["types"])),
            ("+b", failed(&["types"])),
        ],
    );
    assert_eq!(
        next(&base(), &members, &made),
        review(
            "+a",
            &["a"],
            vec![aside_by_jobs("b", &["types"], one_of(&["a"], true))]
        )
    );
}

#[test]
fn a_failed_member_names_the_base_unless_it_passed_alone_on_this_base() {
    let last = member("c", &["c.ts"]);
    let rows = [
        (
            vec!["a"],
            on_this_base(last.clone()),
            With::Member("a".into()),
        ),
        (vec!["a"], last.clone(), one_of(&["a"], true)),
        (
            vec!["a", "b"],
            on_this_base(last.clone()),
            one_of(&["a", "b"], false),
        ),
        (vec!["a", "b"], last, one_of(&["a", "b"], true)),
    ];
    for (kept, last, with) in rows {
        let mut members: Vec<Member> = kept.iter().map(|name| member(name, &["x.ts"])).collect();
        members.push(last);
        let whole = format!("+{}+c", kept.join("+"));
        let passing = format!("+{}", kept.join("+"));
        let mut made = facts(
            &[("base", "a", tree("+a")), ("+a", "b", tree("+a+b"))],
            &[
                ("+a", Checked::Passed),
                ("+a+b", Checked::Passed),
                (&whole, failed(&["types"])),
            ],
        );
        made.joins.insert(onto(&passing, "c"), tree(&whole));
        assert_eq!(
            next(&base(), &members, &made),
            review(&passing, &kept, vec![aside_by_jobs("c", &["types"], with)])
        );
    }
}

#[test]
fn a_failure_at_the_first_join_asks_for_the_base_and_a_failing_base_blames_no_member() {
    let members = [member("a", &["a.ts"])];
    let made = |checks: &[(&str, Checked)]| facts(&[("base", "a", tree("+a"))], checks);
    let whole = ("+a", failed(&["types"]));
    let rows = [
        (made(std::slice::from_ref(&whole)), ask_check("base")),
        (
            made(&[whole.clone(), ("base", failed(&["lint"]))]),
            Answer::BaseFails {
                jobs: vec!["lint".into()],
            },
        ),
        (
            made(&[whole, ("base", Checked::Passed)]),
            Answer::Nothing {
                aside: vec![aside_by_jobs("a", &["types"], With::Base)],
            },
        ),
    ];
    for (made, expected) in rows {
        assert_eq!(next(&base(), &members, &made), expected);
    }
}

#[test]
fn the_search_uses_a_tree_that_passed_alone_and_asks_no_check_of_it() {
    let members = [member("a", &["a.ts"]), member("b", &["b.ts"])];
    let made = facts(
        &[
            ("base", "a", tree("alone-a")),
            ("alone-a", "b", tree("+a+b")),
        ],
        &[("+a+b", failed(&["types"]))],
    );
    assert_eq!(
        next(&base(), &members, &made),
        review(
            "alone-a",
            &["a"],
            vec![aside_by_jobs("b", &["types"], one_of(&["a"], true))]
        )
    );
}

#[test]
fn a_member_whose_conflict_partner_fails_is_joined_again() {
    let members = [
        member("a", &["a.ts"]),
        member("b", &["shared.ts"]),
        member("c", &["shared.ts"]),
    ];
    let world = facts(
        &[
            ("base", "a", tree("+a")),
            ("+a", "b", tree("+a+b")),
            ("+a+b", "c", conflict(&["shared.ts"])),
            ("+a", "c", tree("+a+c")),
        ],
        &[
            ("+a", Checked::Passed),
            ("+a+b", failed(&["types"])),
            ("+a+c", Checked::Passed),
        ],
    );
    assert_eq!(
        play_table(&members, &world).last(),
        Some(&review(
            "+a+c",
            &["a", "c"],
            vec![aside_by_jobs("b", &["types"], one_of(&["a"], true))]
        ))
    );
}

#[test]
fn the_named_member_always_turns_a_passing_tree_into_a_failing_tree() {
    let names = ["a", "b", "c", "d"];
    let chain = ["base", "+a", "+a+b", "+a+b+c", "+a+b+c+d"];
    let members = names.map(|name| member(name, &[name]));
    for pattern in 0..16_u32 {
        let fails = |index: usize| index == 4 || pattern & (1 << index) != 0;
        let answers = play(
            &members,
            facts(&[], &[]),
            |join| {
                let next = names
                    .iter()
                    .position(|name| *name == join.member.name)
                    .filter(|place| chain[*place] == join.onto)
                    .map(|place| chain[place + 1].to_owned());
                Joined::Tree(next.unwrap_or_else(|| format!("{}/{}", join.onto, join.member.name)))
            },
            |tree| match chain.iter().position(|known| *known == tree) {
                Some(index) if fails(index) => failed(&[tree]),
                _ => Checked::Passed,
            },
        );
        let named = match answers.last() {
            Some(Answer::BaseFails { jobs }) => fails(0) && *jobs == ["base"],
            Some(Answer::Review { aside, .. }) => (0..4).any(|place| {
                !fails(place)
                    && fails(place + 1)
                    && matches!(
                        aside.as_slice(),
                        [found] if found.member.name == names[place]
                            && found.cause == Cause::Jobs(vec![chain[place + 1].into()])
                    )
            }),
            _ => false,
        };
        assert!(named, "{pattern:04b}: {answers:#?}");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pair {
    Clear,
    Conflict,
    Fails,
}

const PAIRS: [Pair; 3] = [Pair::Clear, Pair::Conflict, Pair::Fails];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Own {
    ThisBase,
    OlderBase(Pair),
}

const OWN: [Own; 4] = [
    Own::ThisBase,
    Own::OlderBase(Pair::Clear),
    Own::OlderBase(Pair::Conflict),
    Own::OlderBase(Pair::Fails),
];

#[derive(Debug)]
struct World {
    members: Vec<Member>,
    own: Vec<Own>,
    pairs: BTreeMap<(usize, usize), Pair>,
}

impl World {
    fn new(own: Vec<Own>, pairs: BTreeMap<(usize, usize), Pair>) -> World {
        let members = (0..own.len())
            .map(|place| {
                let mut paths = vec![format!("own-{place}"), format!("base-{place}")];
                for ((first, second), pair) in &pairs {
                    if *pair == Pair::Conflict && (*first == place || *second == place) {
                        paths.push(format!("shared-{first}-{second}"));
                    }
                }
                let mut made = member(&place.to_string(), &[]);
                made.own_base = match own[place] {
                    Own::ThisBase => "base".into(),
                    Own::OlderBase(_) => format!("base-before-{place}"),
                };
                made.paths = paths;
                made
            })
            .collect();
        World {
            members,
            own,
            pairs,
        }
    }

    fn moves(&self) -> BTreeMap<Move, Vec<String>> {
        let mut moves = BTreeMap::new();
        for (place, own) in self.own.iter().enumerate() {
            if let Own::OlderBase(pair) = own {
                let mut paths = vec!["moved".to_owned()];
                if *pair == Pair::Conflict {
                    paths.push(format!("base-{place}"));
                }
                moves.insert(moved(&format!("base-before-{place}"), "base"), paths);
            }
        }
        moves
    }

    fn tree(&self, inside: &[usize]) -> String {
        match inside {
            [only] if self.own[*only] == Own::ThisBase => format!("alone-{only}"),
            _ => inside
                .iter()
                .fold("base".into(), |tree, place| format!("{tree}+{place}")),
        }
    }

    fn inside(&self, tree: &str) -> Vec<usize> {
        let names = tree.strip_prefix("alone-").or(tree.strip_prefix("base"));
        names
            .into_iter()
            .flat_map(|names| names.split('+'))
            .filter_map(|name| name.parse().ok())
            .collect()
    }

    fn partners(&self, place: usize, inside: &[usize], kind: Pair) -> Vec<usize> {
        inside
            .iter()
            .copied()
            .filter(|other| self.pairs.get(&(*other, place)) == Some(&kind))
            .collect()
    }

    fn marks(&self, place: usize, inside: &[usize], kind: Pair, word: &str) -> Vec<String> {
        let base = (self.own[place] == Own::OlderBase(kind)).then(|| format!("base-{place}"));
        let shared = self.partners(place, inside, kind);
        base.into_iter()
            .chain(shared.iter().map(|other| format!("{word}-{other}-{place}")))
            .collect()
    }

    fn join(&self, join: &Join) -> Joined {
        let mut inside = self.inside(&join.onto);
        let place = self
            .members
            .iter()
            .position(|member| member.branch == join.member)
            .unwrap_or_default();
        let paths = self.marks(place, &inside, Pair::Conflict, "shared");
        if !paths.is_empty() {
            return Joined::Conflict { paths };
        }
        inside.push(place);
        Joined::Tree(self.tree(&inside))
    }

    fn check(&self, tree: &str) -> Checked {
        let inside = self.inside(tree);
        let jobs: Vec<String> = inside
            .iter()
            .flat_map(|place| self.marks(*place, &inside, Pair::Fails, "job"))
            .collect();
        if jobs.is_empty() {
            Checked::Passed
        } else {
            Checked::Failed { jobs }
        }
    }

    fn play(&self, base_known: bool) -> Vec<Answer> {
        let mut known = Facts {
            moves: self.moves(),
            ..Facts::default()
        };
        if base_known {
            known.checks.insert("base".into(), Checked::Passed);
        }
        play(
            &self.members,
            known,
            |join| self.join(join),
            |tree| self.check(tree),
        )
    }

    fn end(&self) -> Answer {
        let mut kept: Vec<usize> = Vec::new();
        let mut aside = Vec::new();
        for (place, member) in self.members.iter().enumerate() {
            let paths = self.marks(place, &kept, Pair::Conflict, "shared");
            let jobs = self.marks(place, &kept, Pair::Fails, "job");
            let (cause, with) = if !paths.is_empty() {
                let partners = self.partners(place, &kept, Pair::Conflict);
                let with = match (partners.as_slice(), self.own[place]) {
                    ([], _) => With::Base,
                    ([one], Own::ThisBase | Own::OlderBase(Pair::Clear | Pair::Fails)) => {
                        With::Member(one.to_string())
                    }
                    (_, own) => With::Each {
                        members: partners.iter().map(usize::to_string).collect(),
                        base: own == Own::OlderBase(Pair::Conflict),
                    },
                };
                (Cause::Paths(paths), with)
            } else if !jobs.is_empty() {
                let with = match (kept.as_slice(), self.own[place]) {
                    ([], _) => With::Base,
                    ([one], Own::ThisBase) => With::Member(one.to_string()),
                    (_, own) => With::OneOf {
                        members: kept.iter().map(usize::to_string).collect(),
                        base: own != Own::ThisBase,
                    },
                };
                (Cause::Jobs(jobs), with)
            } else {
                kept.push(place);
                continue;
            };
            aside.push(Aside {
                member: member.branch.clone(),
                cause,
                with,
            });
        }
        if kept.is_empty() {
            return Answer::Nothing { aside };
        }
        Answer::Review {
            tree: self.tree(&kept),
            kept: kept
                .iter()
                .map(|place| self.members[*place].branch.clone())
                .collect(),
            aside,
        }
    }

    fn proves(&self, kept: &[Branch], aside: &Aside) -> bool {
        let place = self.place(&aside.member.name);
        let kind = match aside.cause {
            Cause::Paths(_) => Pair::Conflict,
            Cause::Jobs(_) => Pair::Fails,
        };
        let before: Vec<usize> = kept
            .iter()
            .map(|branch| self.place(&branch.name))
            .filter(|other| *other < place)
            .collect();
        let causes = self.partners(place, &before, kind);
        let base_is_a_cause = self.own[place] == Own::OlderBase(kind);
        match &aside.with {
            With::Base => base_is_a_cause && causes.is_empty(),
            With::Member(name) => !base_is_a_cause && causes == [self.place(name)],
            With::Each { members, base } | With::OneOf { members, base } => {
                (*base || !base_is_a_cause)
                    && causes
                        .iter()
                        .all(|cause| members.contains(&cause.to_string()))
            }
        }
    }

    fn place(&self, name: &str) -> usize {
        self.members
            .iter()
            .position(|member| member.branch.name == name)
            .unwrap_or(usize::MAX)
    }
}

fn every<T: Copy>(choices: &[T], count: usize) -> Vec<Vec<T>> {
    (0..count).fold(vec![Vec::new()], |lists, _| {
        lists
            .iter()
            .flat_map(|list| {
                choices
                    .iter()
                    .map(|choice| [list.as_slice(), &[*choice]].concat())
            })
            .collect()
    })
}

fn worlds() -> Vec<World> {
    let mut worlds = Vec::new();
    for count in 1..=4 {
        let places: Vec<(usize, usize)> = (0..count)
            .flat_map(|second| (0..second).map(move |first| (first, second)))
            .collect();
        let owns = if count == 4 {
            vec![
                vec![Own::ThisBase; count],
                vec![Own::OlderBase(Pair::Clear); count],
            ]
        } else {
            every(&OWN, count)
        };
        for relation in every(&PAIRS, places.len()) {
            let pairs: BTreeMap<_, _> = places.iter().copied().zip(relation).collect();
            for own in &owns {
                worlds.push(World::new(own.clone(), pairs.clone()));
            }
        }
    }
    worlds
}

#[test]
fn every_world_ends_with_the_members_that_go_together_and_asks_no_step_twice() {
    let worlds = worlds();
    assert_eq!(worlds.len(), 3238);
    for world in &worlds {
        for base_known in [false, true] {
            let answers = world.play(base_known);
            for (index, answer) in answers.iter().enumerate() {
                assert!(
                    !answers[..index].contains(answer),
                    "{answer:?} twice in {world:?}"
                );
            }
            let expected = world.end();
            assert_eq!(answers.last(), Some(&expected), "{world:?}");
            if let Answer::Review { tree, .. } = &expected {
                assert_eq!(world.check(tree), Checked::Passed);
            }
        }
    }
}

#[test]
fn in_every_world_the_named_set_holds_each_true_cause_and_a_single_name_is_the_only_cause() {
    for world in &worlds() {
        let answers = world.play(false);
        let (kept, aside): (&[Branch], &[Aside]) = match answers.last() {
            Some(Answer::Review { kept, aside, .. }) => (kept, aside),
            Some(Answer::Nothing { aside }) => (&[], aside),
            _ => (&[], &[]),
        };
        assert_eq!(kept.len() + aside.len(), world.members.len(), "{world:?}");
        for one in aside {
            assert!(world.proves(kept, one), "{one:?} in {world:?}");
        }
    }
}

fn checks_asked(count: usize, bad: Option<usize>, base_known: bool) -> usize {
    let mut own = vec![Own::OlderBase(Pair::Clear); count];
    if let Some(bad) = bad {
        own[bad] = Own::OlderBase(Pair::Fails);
    }
    let world = World::new(own, BTreeMap::new());
    let answers = world.play(base_known);
    assert_eq!(answers.last(), Some(&world.end()));
    answers
        .iter()
        .filter(|answer| matches!(answer, Answer::Check { .. }))
        .count()
}

#[test]
fn a_batch_with_no_conflict_asks_for_one_check_for_any_number_of_members() {
    for count in 1..=33 {
        for base_known in [false, true] {
            assert_eq!(checks_asked(count, None, base_known), 1, "{count}");
        }
    }
}

#[test]
fn one_bad_member_costs_the_whole_the_halves_and_the_whole_without_it() {
    for count in 1..=33_usize {
        let halves = count.next_power_of_two().trailing_zeros() as usize;
        for bad in 0..count {
            let known = checks_asked(count, Some(bad), true);
            assert!(known <= 2 + halves, "{known} checks, {bad} of {count}");
            assert_eq!(
                checks_asked(count, Some(bad), false),
                known + usize::from(bad == 0),
                "{bad} of {count}"
            );
        }
    }
}
