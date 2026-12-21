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

fn moves(paths: &[&str]) -> BTreeMap<Move, Vec<String>> {
    let moved = Move {
        from: "old-base".into(),
        to: "base".into(),
    };
    BTreeMap::from([(moved, paths.iter().map(|path| (*path).into()).collect())])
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
        facts(&[], &[]),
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
            With::Each {
                members: vec!["a".into(), "b".into()],
                base: false,
            },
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
                vec![aside_by_jobs("b", &["types"], With::Member("a".into()))],
            ),
        ]
    );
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
            vec![aside_by_jobs("b", &["types"], With::Member("a".into()))]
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
            vec![aside_by_jobs("b", &["types"], With::Member("a".into()))]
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

#[derive(Debug)]
struct World {
    members: Vec<Member>,
    with_base: Vec<Pair>,
    pairs: BTreeMap<(usize, usize), Pair>,
    built_on_this_base: bool,
}

impl World {
    fn new(with_base: Vec<Pair>, pairs: BTreeMap<(usize, usize), Pair>, on_this: bool) -> World {
        let members = (0..with_base.len())
            .map(|place| {
                let mut paths = vec![format!("own-{place}"), format!("base-{place}")];
                for ((first, second), pair) in &pairs {
                    if *pair == Pair::Conflict && (*first == place || *second == place) {
                        paths.push(format!("shared-{first}-{second}"));
                    }
                }
                let mut made = member(&place.to_string(), &[]);
                made.paths = paths;
                made
            })
            .collect();
        World {
            members,
            with_base,
            pairs,
            built_on_this_base: on_this,
        }
    }

    fn tree(&self, inside: &[usize]) -> String {
        match inside {
            [only] if self.built_on_this_base => format!("alone-{only}"),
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
        let base = (self.with_base[place] == kind).then(|| format!("base-{place}"));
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
        let checks: &[(&str, Checked)] = if base_known {
            &[("base", Checked::Passed)]
        } else {
            &[]
        };
        play(
            &self.members,
            facts(&[], checks),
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
            let (cause, named, many): (_, _, fn(Vec<String>) -> With) = if !paths.is_empty() {
                let partners = self.partners(place, &kept, Pair::Conflict);
                (Cause::Paths(paths), partners, |members| With::Each {
                    members,
                    base: false,
                })
            } else if !jobs.is_empty() {
                (Cause::Jobs(jobs), kept.clone(), |members| With::OneOf {
                    members,
                    base: false,
                })
            } else {
                kept.push(place);
                continue;
            };
            aside.push(Aside {
                member: member.branch.clone(),
                cause,
                with: match named.as_slice() {
                    [] => With::Base,
                    [one] => With::Member(one.to_string()),
                    _ => many(named.iter().map(usize::to_string).collect()),
                },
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
}

fn every(count: usize) -> Vec<Vec<Pair>> {
    (0..count).fold(vec![Vec::new()], |lists, _| {
        lists
            .iter()
            .flat_map(|list| PAIRS.map(|pair| [list.as_slice(), &[pair]].concat()))
            .collect()
    })
}

fn worlds() -> Vec<World> {
    let mut worlds = Vec::new();
    for count in 1..=4 {
        let places: Vec<(usize, usize)> = (0..count)
            .flat_map(|second| (0..second).map(move |first| (first, second)))
            .collect();
        for relation in every(places.len()) {
            let pairs: BTreeMap<_, _> = places.iter().copied().zip(relation).collect();
            let clear = vec![Pair::Clear; count];
            worlds.push(World::new(clear.clone(), pairs.clone(), true));
            let with_base = if count == 4 {
                vec![clear]
            } else {
                every(count)
            };
            for list in with_base {
                worlds.push(World::new(list, pairs.clone(), false));
            }
        }
    }
    worlds
}

fn without_the_named(answer: &Answer) -> Answer {
    let mut plain = answer.clone();
    if let Answer::Nothing { aside } | Answer::Review { aside, .. } = &mut plain {
        for one in aside {
            one.with = With::Base;
        }
    }
    plain
}

#[test]
fn every_world_ends_with_the_members_that_go_together_and_asks_no_step_twice() {
    let worlds = worlds();
    assert_eq!(worlds.len(), 2248);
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
            let clear = world.with_base.iter().all(|pair| *pair == Pair::Clear);
            let same = answers.last().is_some_and(|last| {
                if clear {
                    *last == expected
                } else {
                    without_the_named(last) == without_the_named(&expected)
                }
            });
            assert!(same, "{expected:?} is not the end of {answers:#?}");
            if let Answer::Review { tree, .. } = &expected {
                assert_eq!(world.check(tree), Checked::Passed);
            }
        }
    }
}

fn checks_asked(count: usize, bad: Option<usize>, base_known: bool) -> usize {
    let mut with_base = vec![Pair::Clear; count];
    if let Some(bad) = bad {
        with_base[bad] = Pair::Fails;
    }
    let world = World::new(with_base, BTreeMap::new(), false);
    let answers = world.play(base_known);
    assert_eq!(
        answers.last().map(without_the_named),
        Some(without_the_named(&world.end()))
    );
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
