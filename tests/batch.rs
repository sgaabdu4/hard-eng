use hard_eng::batch::{
    Answer, Aside, Base, Branch, Cause, Checked, Facts, Fault, Join, Joined, Member, Move,
    Possible, Proved, Refusal, Subject, With, next,
};
use std::collections::BTreeMap;

fn id(label: &str) -> String {
    let hex: String = label.bytes().map(|byte| format!("{byte:02x}")).collect();
    format!("{hex:0<40}")
}

fn base() -> Base {
    Base {
        commit: id("base-commit"),
        tree: id("base"),
    }
}

fn branch(name: &str) -> Branch {
    Branch {
        name: name.into(),
        head: id(&format!("head-{name}")),
    }
}

fn member(name: &str, paths: &[&str]) -> Member {
    Member {
        branch: branch(name),
        tree: id(&format!("alone-{name}")),
        own_base: id("old-base"),
        paths: paths.iter().map(|path| (*path).into()).collect(),
        passed_alone: true,
    }
}

fn onto(tree: &str, name: &str) -> Join {
    Join {
        onto: id(tree),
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
        from: id(from),
        to: id(to),
    }
}

fn moves(paths: &[&str]) -> BTreeMap<Move, Vec<String>> {
    let paths = paths.iter().map(|path| (*path).into()).collect();
    BTreeMap::from([(moved("old-base", "base"), paths)])
}

fn on_this_base(mut member: Member) -> Member {
    member.own_base = id("base");
    member
}

fn each(members: &[&str], base: bool) -> With {
    Proved::new(texts(members), base).map_or(With::Member("no cause".into()), With::Each)
}

fn one_of(members: &[&str], base: bool) -> With {
    Possible::new(texts(members), base).map_or(With::Member("no cause".into()), With::OneOf)
}

fn texts(list: &[&str]) -> Vec<String> {
    list.iter().map(|text| (*text).into()).collect()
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
            .map(|(tree, checked)| (id(tree), checked.clone()))
            .collect(),
    }
}

fn tree(name: &str) -> Joined {
    Joined::Tree(id(name))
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

fn join_onto_nothing() -> Join {
    let mut join = onto("base", "b");
    join.onto.clear();
    join
}

fn from_nothing() -> Move {
    let mut moved = moved("old-base", "base");
    moved.from.clear();
    moved
}

fn to_nothing() -> Move {
    let mut moved = moved("old-base", "base");
    moved.to.clear();
    moved
}

type Change = fn(&mut Base, &mut Vec<Member>, &mut Facts);

#[test]
fn each_malformed_input_is_refused_by_its_place_and_its_fault() {
    let unnamed = Branch {
        name: String::new(),
        head: id("head-b"),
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
            vec![of(Subject::Base, Fault::BadCommit)],
        ),
        (
            "base tree",
            |base, _, _| base.tree.clear(),
            vec![of(Subject::Base, Fault::BadTree)],
        ),
        (
            "member name",
            |_, members, _| members[1].branch.name.clear(),
            vec![second(&unnamed, Fault::BadName)],
        ),
        (
            "member head",
            |_, members, _| members[1].branch.head.clear(),
            vec![second(&headless, Fault::BadCommit)],
        ),
        (
            "member tree",
            |_, members, _| members[1].tree.clear(),
            vec![at(2, "b", Fault::BadTree)],
        ),
        (
            "member path",
            |_, members, _| members[1].paths.push(String::new()),
            vec![at(2, "b", Fault::BadPath)],
        ),
        (
            "not passed alone",
            |_, members, _| members[1].passed_alone = false,
            vec![at(2, "b", Fault::NotPassedAlone)],
        ),
        (
            "a failed check of the member's own tree",
            |_, _, facts| {
                facts.checks.insert(id("alone-b"), failed(&["types"]));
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
                        head: id("head-b"),
                    },
                    Fault::SameName,
                ),
            ],
        ),
        (
            "one head twice",
            |_, members, _| members[1].branch.head = id("head-a"),
            vec![
                at(1, "a", Fault::SameHead),
                second(
                    &Branch {
                        name: "b".into(),
                        head: id("head-a"),
                    },
                    Fault::SameHead,
                ),
            ],
        ),
        (
            "member's own base",
            |_, members, _| members[1].own_base.clear(),
            vec![at(2, "b", Fault::BadTree)],
        ),
        (
            "own base with no move to this base",
            |_, members, _| members[1].own_base = id("older-base"),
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
            vec![of(Subject::Move(moved("old-base", "base")), Fault::BadPath)],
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
                facts.moves.insert(from_nothing(), vec!["x.ts".into()]);
            },
            vec![of(Subject::Move(from_nothing()), Fault::BadTree)],
        ),
        (
            "move to an empty tree",
            |_, _, facts| {
                facts.moves.insert(to_nothing(), vec!["x.ts".into()]);
            },
            vec![of(Subject::Move(to_nothing()), Fault::BadTree)],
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
            vec![of(Subject::Join(onto("+a", "b")), Fault::BadPath)],
        ),
        (
            "join that made an empty tree",
            |_, _, facts| {
                facts
                    .joins
                    .insert(onto("+a", "b"), Joined::Tree(String::new()));
            },
            vec![of(Subject::Join(onto("+a", "b")), Fault::BadTree)],
        ),
        (
            "join onto an empty tree",
            |_, _, facts| {
                facts.joins.insert(join_onto_nothing(), tree("+b"));
            },
            vec![of(Subject::Join(join_onto_nothing()), Fault::BadTree)],
        ),
        (
            "join of a member with no name",
            |_, _, facts| {
                facts.joins.insert(nameless_join(), tree("+b"));
            },
            vec![of(Subject::Join(nameless_join()), Fault::BadName)],
        ),
        (
            "join of a member with no head",
            |_, _, facts| {
                facts.joins.insert(headless_join(), tree("+b"));
            },
            vec![of(Subject::Join(headless_join()), Fault::BadCommit)],
        ),
        (
            "failure with no job",
            |_, _, facts| {
                facts.checks.insert(id("+a+b"), failed(&[]));
            },
            vec![of(Subject::Check { tree: id("+a+b") }, Fault::NoFailedJob)],
        ),
        (
            "failure with an empty job name",
            |_, _, facts| {
                facts.checks.insert(id("+a+b"), failed(&["types", ""]));
            },
            vec![of(Subject::Check { tree: id("+a+b") }, Fault::BadName)],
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
                Fault::BadTree,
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
fn only_an_object_name_is_a_commit_or_a_tree() {
    type Put = fn(&mut Base, &mut Vec<Member>, &mut Facts, String);
    let places: [(&str, Fault, Put); 11] = [
        ("base commit", Fault::BadCommit, |base, _, _, text| {
            base.commit = text
        }),
        ("base tree", Fault::BadTree, |base, _, _, text| {
            base.tree = text
        }),
        ("member head", Fault::BadCommit, |_, members, _, text| {
            members[1].branch.head = text
        }),
        ("member tree", Fault::BadTree, |_, members, _, text| {
            members[1].tree = text
        }),
        ("own base", Fault::BadTree, |_, members, _, text| {
            members[1].own_base = text
        }),
        ("joined onto", Fault::BadTree, |_, _, facts, text| {
            let mut join = onto("base", "b");
            join.onto = text;
            facts.joins.insert(join, tree("+b"));
        }),
        ("head of a join", Fault::BadCommit, |_, _, facts, text| {
            let mut join = onto("base", "b");
            join.member.head = text;
            facts.joins.insert(join, tree("+b"));
        }),
        ("joined tree", Fault::BadTree, |_, _, facts, text| {
            facts.joins.insert(onto("base", "b"), Joined::Tree(text));
        }),
        ("moved from", Fault::BadTree, |_, _, facts, text| {
            let mut moved = moved("old-base", "base");
            moved.from = text;
            facts.moves.insert(moved, vec!["x.ts".into()]);
        }),
        ("moved to", Fault::BadTree, |_, _, facts, text| {
            let mut moved = moved("old-base", "base");
            moved.to = text;
            facts.moves.insert(moved, vec!["x.ts".into()]);
        }),
        ("checked tree", Fault::BadTree, |_, _, facts, text| {
            facts.checks.insert(text, Checked::Passed);
        }),
    ];
    let bad = [
        String::new(),
        " ".into(),
        "a".repeat(39),
        "a".repeat(41),
        "a".repeat(63),
        "a".repeat(65),
        "A".repeat(40),
        "g".repeat(40),
        format!("{} ", "a".repeat(39)),
        "é".repeat(20),
    ];
    for (place, fault, put) in places {
        let answer = |text: String| {
            let (mut base, mut members, mut facts) = ready_pair();
            put(&mut base, &mut members, &mut facts, text);
            next(&base, &members, &facts)
        };
        for text in &bad {
            let got = answer(text.clone());
            assert!(
                matches!(&got, Answer::Refused(found) if found.len() == 1 && found[0].fault == fault),
                "{place} {text:?}: {got:?}"
            );
        }
        for text in ["0123456789abcdef".repeat(4), "9f".repeat(20)] {
            let got = answer(text.clone());
            assert!(
                !matches!(&got, Answer::Refused(found) if found.iter().any(|one| one.fault == fault)),
                "{place} {text:?}: {got:?}"
            );
        }
    }
}

#[test]
fn a_name_starts_with_a_letter_or_a_digit_and_has_at_most_128_characters() {
    type Put = fn(&mut Vec<Member>, &mut Facts, &str);
    let places: [(&str, Put); 3] = [
        ("member", |members, _, text| {
            members[1].branch.name = text.into()
        }),
        ("join", |_, facts, text| {
            let mut join = onto("base", "b");
            join.member.name = text.into();
            facts.joins.insert(join, tree("+b"));
        }),
        ("job", |_, facts, text| {
            facts.checks.insert(id("+b"), failed(&[text]));
        }),
    ];
    for (place, put) in places {
        for (text, refused) in [
            ("", true),
            (" ", true),
            ("--", true),
            ("/", true),
            ("é", true),
            ("a\0", true),
            ("a\r\nb", true),
            ("a\tb\nc", true),
            ("a\u{200b}", true),
            ("a b", true),
            ("a:b", true),
            ("-7-", true),
            (&"a".repeat(129), true),
            (&"a".repeat(128), false),
            ("7", false),
            ("task/Q._-/+@#=", false),
        ] {
            let (base, mut members, mut facts) = ready_pair();
            put(&mut members, &mut facts, text);
            let got = next(&base, &members, &facts);
            let bad_name = matches!(
                &got,
                Answer::Refused(found) if found.len() == 1 && found[0].fault == Fault::BadName
            );
            assert_eq!(bad_name, refused, "{place} {text:?}: {got:?}");
        }
    }
}

#[test]
fn only_a_plain_path_is_a_path() {
    type Put = fn(&mut Vec<Member>, &mut Facts, String);
    let places: [(&str, Put); 3] = [
        ("member", |members, _, path| members[1].paths = vec![path]),
        ("move", |_, facts, path| {
            facts.moves.insert(moved("old-base", "base"), vec![path]);
        }),
        ("conflict", |_, facts, path| {
            facts
                .joins
                .insert(onto("base", "b"), Joined::Conflict { paths: vec![path] });
        }),
    ];
    let bad = [
        "",
        "/",
        "/a.ts",
        "a/",
        "a//b.ts",
        ".",
        "./a.ts",
        "a/./b.ts",
        "a/.",
        "..",
        "../a.ts",
        "a/../b.ts",
        "a/..",
        "a\\b.ts",
        "c:a.ts",
        "a\nb.ts",
        "a\u{7f}",
        "a\u{85}",
        " a.ts",
        "a.ts ",
        "a /b.ts",
        "a/ b.ts",
        "a/ /b.ts",
        "é/ü.ts",
        "a\u{200b}.ts",
        "a\"b.ts",
        "a*.ts",
    ];
    let good = [
        "a.ts",
        "a b/c.ts",
        ".github/x.yml",
        "a..b",
        "...",
        "%C3%A9/x.ts",
        "app/(shop)/[id]/{x}/@y/_z-1+2~3#4=5,6!7$8&9'.ts",
    ];
    for (place, put) in places {
        for (path, refused) in bad
            .map(|path| (path, true))
            .into_iter()
            .chain(good.map(|path| (path, false)))
        {
            let (base, mut members, mut facts) = ready_pair();
            put(&mut members, &mut facts, path.into());
            let got = next(&base, &members, &facts);
            let bad_path = matches!(
                &got,
                Answer::Refused(found) if found.len() == 1 && found[0].fault == Fault::BadPath
            );
            assert_eq!(bad_path, refused, "{place} {path:?}: {got:?}");
        }
    }
}

#[test]
fn a_name_and_a_path_hold_only_characters_of_their_closed_set_at_every_place() {
    std::thread::scope(|scope| {
        for (before, after) in [("", ""), ("", "a"), ("a", ""), ("a", "a")] {
            scope.spawn(move || {
                let (base, facts) = (base(), Facts::default());
                let mut member = [here("a", &["a.ts"])];
                for letter in '\0'..=char::MAX {
                    let plain = letter.is_ascii_alphanumeric();
                    let name = plain || (before == "a" && "._-/+@#=".contains(letter));
                    let path = match letter {
                        ' ' | '/' => (before, after) == ("a", "a"),
                        '.' => (before, after) != ("", ""),
                        _ => plain || "_-+@~#%=,()[]{}!$&'".contains(letter),
                    };
                    let text = format!("{before}{letter}{after}");
                    member[0].branch.name.clone_from(&text);
                    member[0].paths = vec![text];
                    let found = match next(&base, &member, &facts) {
                        Answer::Refused(found) => found.iter().map(|one| one.fault).collect(),
                        Answer::Join(join) if join.member == member[0].branch => Vec::new(),
                        _ => vec![Fault::NoMember],
                    };
                    let wanted: &[Fault] = match (name, path) {
                        (true, true) => &[],
                        (true, false) => &[Fault::BadPath],
                        (false, true) => &[Fault::BadName],
                        (false, false) => &[Fault::BadName, Fault::BadPath],
                    };
                    assert_eq!(found, wanted, "{before:?} {letter:?} {after:?}");
                }
            });
        }
    });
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
            at(1, "a", Fault::BadPath),
            at(1, "a", Fault::NotPassedAlone),
            at(3, "c", Fault::BadTree),
            Refusal {
                subject: Subject::Join(onto("base", "b")),
                fault: Fault::NoConflictPath,
            },
            Refusal {
                subject: Subject::Check { tree: id("+b") },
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
            Answer::Check { base: on, tree } => {
                assert_eq!(on, base().tree);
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
    Answer::Check {
        base: id("base"),
        tree: id(tree),
    }
}

fn review(tree: &str, kept: &[&str], aside: Vec<Aside>) -> Answer {
    Answer::Review {
        base: id("base"),
        tree: id(tree),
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
                if *tree == id("+a+c") && *kept == [branch("a"), branch("c")]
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
    let mut world = facts(
        &[
            ("base", "a", conflict(&["a.ts"])),
            ("base", "b", conflict(&["b.ts"])),
        ],
        &[],
    );
    world.moves = moves(&["a.ts", "b.ts"]);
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
        commit: id("base-commit-2"),
        tree: id("base-2"),
    };
    assert_eq!(next(&moved_base, &members, &made), ask_join("base-2", "a"));
    let mut moved = members;
    moved[1].branch.head = id("head-b-2");
    moved[1].tree = id("alone-b-2");
    assert_eq!(
        next(&old_base, &moved, &made),
        Answer::Join(Join {
            onto: id("+a"),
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
        (
            "nothing known changes it",
            [own, own, own],
            own,
            one_of(&["a", "b"], true),
        ),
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
            one_of(&["a", "b"], false),
        ),
        (
            "only a later member changes it",
            [own, own, shared],
            shared,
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
            one_of(&["b"], true),
        ),
        (
            "the base and two kept members change it",
            [shared, shared, own],
            shared,
            one_of(&["a", "b"], true),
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
    let mut made = facts(
        &[
            ("base", "a", tree("+a")),
            ("+a", "b", conflict(&["first.ts"])),
            ("+a", "c", conflict(&["second.ts"])),
        ],
        &[("+a", Checked::Passed)],
    );
    made.moves = moves(&["second.ts"]);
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

fn grown(mask: u64) -> String {
    if mask == 0 {
        id("base")
    } else {
        format!("c{mask:039x}")
    }
}

fn alone(place: usize) -> String {
    format!("a{:039x}", 1_u64 << place)
}

fn mask(tree: &str) -> u64 {
    tree.strip_prefix(['a', 'c'])
        .and_then(|digits| u64::from_str_radix(digits, 16).ok())
        .unwrap_or(0)
}

#[test]
fn the_named_member_always_turns_a_passing_tree_into_a_failing_tree() {
    let names = ["a", "b", "c", "d"];
    let members = names.map(|name| member(name, &[name]));
    let place = |name: &str| names.iter().position(|one| *one == name).unwrap_or(64);
    for pattern in 0..16_u32 {
        let fails = |joined: usize| joined == 4 || pattern & (1 << joined) != 0;
        let job = |joined: usize| format!("fails-with-{joined}");
        let answers = play(
            &members,
            facts(&[], &[]),
            |join| Joined::Tree(grown(mask(&join.onto) | 1 << place(&join.member.name))),
            |tree| match (0..=4).find(|joined| grown((1 << joined) - 1) == tree) {
                Some(joined) if fails(joined) => failed(&[&job(joined)]),
                _ => Checked::Passed,
            },
        );
        let named = match answers.last() {
            Some(Answer::BaseFails { jobs }) => fails(0) && *jobs == [job(0)],
            Some(Answer::Review { aside, .. }) => (0..4).any(|place| {
                !fails(place)
                    && fails(place + 1)
                    && matches!(
                        aside.as_slice(),
                        [found] if found.member.name == names[place]
                            && found.cause == Cause::Jobs(vec![job(place + 1)])
                    )
            }),
            _ => false,
        };
        assert!(named, "{pattern:04b}: {answers:#?}");
    }
}

enum Last {
    Conflicts(&'static [&'static str]),
    Fails,
}

fn after(kept: &[(Member, bool)], last: &Member, moved_paths: &[&str], ends: &Last) -> Facts {
    let mut made = Facts {
        moves: moves(moved_paths),
        ..Facts::default()
    };
    let mut onto = base().tree;
    let mut label = String::new();
    made.checks.insert(onto.clone(), Checked::Passed);
    for (member, changes) in kept {
        let join = Join {
            onto: onto.clone(),
            member: member.branch.clone(),
        };
        if *changes {
            label = format!("{label}+{}", member.branch.name);
            onto = if onto == member.own_base {
                member.tree.clone()
            } else {
                id(&label)
            };
        }
        made.joins.insert(join, Joined::Tree(onto.clone()));
        made.checks.insert(onto.clone(), Checked::Passed);
    }
    let join = Join {
        onto,
        member: last.branch.clone(),
    };
    match ends {
        Last::Conflicts(paths) => {
            made.joins.insert(join, conflict(paths));
        }
        Last::Fails => {
            let whole = format!("{label}+{}", last.branch.name);
            made.joins.insert(join, tree(&whole));
            made.checks.insert(id(&whole), failed(&["types"]));
        }
    }
    made
}

fn named(kept: &[(Member, bool)], last: &Member, facts: &Facts) -> Option<With> {
    let mut members: Vec<Member> = kept.iter().map(|(member, _)| member.clone()).collect();
    members.push(last.clone());
    match next(&base(), &members, facts) {
        Answer::Review { aside, .. } | Answer::Nothing { aside } => match aside.as_slice() {
            [one] if one.member == last.branch => Some(one.with.clone()),
            _ => None,
        },
        Answer::Refused(_) | Answer::Join(_) | Answer::Check { .. } | Answer::BaseFails { .. } => {
            None
        }
    }
}

fn here(name: &str, paths: &[&str]) -> Member {
    on_this_base(member(name, paths))
}

#[test]
fn a_folder_and_a_path_in_it_touch_in_a_member_in_the_base_and_in_a_conflict() {
    let rows: [(&str, &str, bool); 8] = [
        ("dir/x.ts", "dir", true),
        ("dir", "dir/x.ts", true),
        ("dir/deep/x.ts", "dir", true),
        ("dir", "dir", true),
        ("dir2/x.ts", "dir", false),
        ("dir", "dir.ts", false),
        ("x/dir", "dir", false),
        ("dir/x.ts", "dir/y.ts", false),
    ];
    for (changed, conflicted, touch) in rows {
        let paths: &'static [&'static str] = match conflicted {
            "dir" => &["dir"],
            "dir/x.ts" => &["dir/x.ts"],
            "dir.ts" => &["dir.ts"],
            _ => &["dir/y.ts"],
        };
        let ends = Last::Conflicts(paths);
        let kept = [
            (here("a", &[changed]), true),
            (here("b", &["other.ts"]), true),
        ];
        let last = here("c", &[conflicted]);
        let by_member = if touch {
            With::Member("a".into())
        } else {
            one_of(&["a", "b"], false)
        };
        assert_eq!(
            named(&kept, &last, &after(&kept, &last, &["moved.ts"], &ends)),
            Some(by_member),
            "member {changed} {conflicted}"
        );
        let kept = [(member("a", &["other.ts"]), true)];
        let last = member("c", &[conflicted]);
        let by_base = if touch {
            With::Base
        } else {
            one_of(&["a"], true)
        };
        assert_eq!(
            named(&kept, &last, &after(&kept, &last, &[changed], &ends)),
            Some(by_base),
            "base {changed} {conflicted}"
        );
    }
}

#[test]
fn a_conflict_in_a_file_and_in_a_folder_names_the_cause_of_each() {
    let ends = Last::Conflicts(&["shared.ts", "dir"]);
    let kept = [(member("a", &["shared.ts"]), true)];
    let last = member("b", &["shared.ts", "dir"]);
    assert_eq!(
        named(&kept, &last, &after(&kept, &last, &["dir/x.ts"], &ends)),
        Some(each(&["a"], true))
    );
    let kept = [
        (here("a", &["shared.ts"]), true),
        (here("b", &["dir/x.ts"]), true),
    ];
    let last = here("c", &["shared.ts", "dir"]);
    assert_eq!(
        named(&kept, &last, &after(&kept, &last, &["moved.ts"], &ends)),
        Some(each(&["a", "b"], false))
    );
}

#[test]
fn a_member_against_the_base_that_it_passed_on_is_refused_by_name() {
    let conflicts = Last::Conflicts(&["a.ts"]);
    let nothing_new = (member("a", &["a.ts"]), false);
    let rows = [
        (vec![], &conflicts),
        (vec![], &Last::Fails),
        (vec![nothing_new.clone()], &conflicts),
        (vec![nothing_new], &Last::Fails),
    ];
    for (kept, ends) in rows {
        let last = here("b", &["a.ts"]);
        let made = after(&kept, &last, &["a.ts"], ends);
        let mut members: Vec<Member> = kept.iter().map(|(member, _)| member.clone()).collect();
        members.push(last);
        assert_eq!(
            next(&base(), &members, &made),
            Answer::Refused(vec![at(members.len(), "b", Fault::AgainstOwnBase)])
        );
    }
}

#[test]
fn a_conflict_that_no_known_change_touches_names_everything_that_can_be_the_cause() {
    let ends = Last::Conflicts(&["shared.ts"]);
    let rows = [
        (vec!["a"], true, one_of(&["a"], false)),
        (vec!["a", "b"], true, one_of(&["a", "b"], false)),
        (vec!["a"], false, one_of(&["a"], true)),
        (vec![], false, one_of(&[], true)),
    ];
    for (names, on_this, with) in rows {
        let kept: Vec<(Member, bool)> = names
            .iter()
            .map(|name| (here(name, &["own.ts"]), true))
            .collect();
        let last = if on_this {
            here("c", &["shared.ts"])
        } else {
            member("c", &["shared.ts"])
        };
        let made = after(&kept, &last, &["moved.ts"], &ends);
        assert_eq!(
            named(&kept, &last, &made),
            Some(with),
            "{names:?} {on_this}"
        );
    }
}

#[test]
fn a_conflict_that_no_known_change_touches_leaves_out_what_is_proved_not_to_be_the_cause() {
    let ends = Last::Conflicts(&["shared.ts"]);
    let same = (member("a", &["own.ts"]), false);
    let other = (member("b", &["own.ts"]), true);
    let last = member("c", &["shared.ts"]);
    let rows = [
        (
            "a member that changed nothing",
            vec![same.clone(), other.clone()],
            false,
            one_of(&["b"], true),
        ),
        (
            "the base that the member passes on alone",
            vec![other.clone()],
            true,
            one_of(&["b"], false),
        ),
        (
            "both",
            vec![same.clone(), other],
            true,
            one_of(&["b"], false),
        ),
        ("all but the base", vec![same], false, one_of(&[], true)),
    ];
    for (left_out, kept, passes_here, with) in rows {
        let mut made = after(&kept, &last, &["moved.ts"], &ends);
        if passes_here {
            made.joins.insert(onto("base", "c"), tree("c-here"));
            made.checks.insert(id("c-here"), Checked::Passed);
        }
        assert_eq!(named(&kept, &last, &made), Some(with), "{left_out}");
    }
}

#[test]
fn a_list_of_causes_refuses_each_form_that_no_answer_has() {
    let long = "a".repeat(129);
    let rows: [(&[&str], bool, bool, bool); 14] = [
        (&[], false, false, false),
        (&[], true, false, true),
        (&["a"], false, false, true),
        (&["a"], true, true, true),
        (&["a", "b"], false, true, true),
        (&["a", "b"], true, true, true),
        (&["a", "a"], false, false, false),
        (&["a", "b", "a"], true, false, false),
        (&["a", ""], true, false, false),
        (&["", "a"], true, false, false),
        (&["a", "b c"], false, false, false),
        (&["a", "b\u{200b}"], false, false, false),
        (&["a", &long], false, false, false),
        (&["a", "b", "c"], false, true, true),
    ];
    for (names, base, in_proved, in_possible) in rows {
        let members = texts(names);
        let proved = Proved::new(members.clone(), base);
        assert_eq!(
            proved.as_ref().map(|one| (one.members(), one.base())),
            in_proved.then_some((members.as_slice(), base)),
            "proved {names:?} {base}"
        );
        let possible = Possible::new(members.clone(), base);
        assert_eq!(
            possible.as_ref().map(|one| (one.members(), one.base())),
            in_possible.then_some((members.as_slice(), base)),
            "possible {names:?} {base}"
        );
    }
}

#[test]
fn a_conflict_with_no_possible_cause_left_is_refused_by_name() {
    let last = here("c", &["shared.ts"]);
    let refused = Answer::Refused(vec![at(3, "c", Fault::AgainstOwnBase)]);
    for path in ["own.ts", "shared.ts"] {
        let members = [member("a", &[path]), member("b", &[path]), last.clone()];
        for middle in ["base", "+a"] {
            let mut made = facts(
                &[
                    ("base", "a", tree(middle)),
                    (middle, "b", tree("base")),
                    ("base", "c", conflict(&["shared.ts"])),
                ],
                &[],
            );
            made.moves = moves(&["moved.ts"]);
            assert_eq!(next(&base(), &members, &made), refused, "{path} {middle}");
        }
    }
}

#[test]
fn no_kept_member_is_named_when_the_joins_come_back_to_the_tree_of_this_base() {
    let shared = conflict(&["shared.ts"]);
    let rows = [
        ("own.ts", "moved.ts", &shared, one_of(&[], true)),
        ("own.ts", "shared.ts", &shared, With::Base),
        ("shared.ts", "moved.ts", &shared, one_of(&[], true)),
        ("shared.ts", "shared.ts", &shared, With::Base),
        ("shared.ts", "moved.ts", &tree("+c"), With::Base),
    ];
    for (path, moved_path, joined, with) in rows {
        let kept = [(member("a", &[path]), true), (member("b", &[path]), true)];
        let last = member("c", &["shared.ts"]);
        let mut made = facts(
            &[
                ("base", "a", tree("+a")),
                ("+a", "b", tree("base")),
                ("base", "c", joined.clone()),
            ],
            &[
                ("base", Checked::Passed),
                ("+a", Checked::Passed),
                ("+c", failed(&["types"])),
            ],
        );
        made.moves = moves(&[moved_path]);
        assert_eq!(
            named(&kept, &last, &made),
            Some(with),
            "{path} {moved_path} {joined:?}"
        );
    }
}

type Story<'a> = (
    &'a str,
    Vec<Member>,
    Vec<(&'a str, &'a str, Joined)>,
    &'a [&'a str],
    With,
);

fn names_in_each_story(stories: Vec<Story>) {
    let wrong: Vec<String> = stories
        .into_iter()
        .filter_map(|(story, members, joins, moved_paths, with)| {
            let mut made = facts(&joins, &[("base", Checked::Passed)]);
            for (_, _, joined) in &joins {
                if let Joined::Tree(tree) = joined {
                    made.checks.insert(tree.clone(), Checked::Passed);
                }
            }
            made.checks.insert(id("bad"), failed(&["types"]));
            made.moves = moves(moved_paths);
            let (last, before) = members.split_last()?;
            let kept: Vec<_> = before.iter().map(|one| (one.clone(), true)).collect();
            let got = named(&kept, last, &made);
            (got != Some(with.clone())).then(|| format!("{story}: {got:?}, not {with:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_conflict_path_that_no_source_touches_keeps_every_possible_cause() {
    names_in_each_story(vec![
        (
            "a member touches one of two paths",
            vec![here("a", &["p1"]), here("b", &["other.ts"]), here("c", &[])],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", conflict(&["p1", "p2"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b"], false),
        ),
        (
            "a member touches one of two paths and the base moved",
            vec![member("a", &["p1"]), member("b", &[])],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", conflict(&["p1", "p2"])),
            ],
            &["moved.ts"],
            one_of(&["a"], true),
        ),
        (
            "the base touches one of two paths",
            vec![member("a", &["other.ts"]), member("b", &[])],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", conflict(&["p1", "p2"])),
            ],
            &["p1"],
            one_of(&["a"], true),
        ),
        (
            "two members touch two of three paths",
            vec![
                here("a", &["p1"]),
                here("b", &["p2"]),
                here("c", &["other.ts"]),
                here("d", &[]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", tree("+a+b+c")),
                ("+a+b+c", "d", conflict(&["p1", "p2", "p3"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b", "c"], false),
        ),
    ]);
}

#[test]
fn members_whose_joins_come_back_to_an_earlier_tree_are_no_source() {
    let shared = conflict(&["shared.ts"]);
    let back_to_base = |last: Joined| {
        vec![
            ("base", "a", tree("+a")),
            ("+a", "b", tree("base")),
            ("base", "c", tree("+c")),
            ("+c", "d", last),
        ]
    };
    let back_to_a = |last: Joined| {
        vec![
            ("base", "a", tree("+a")),
            ("+a", "b", tree("+a+b")),
            ("+a+b", "c", tree("+a")),
            ("+a", "d", last),
        ]
    };
    let four = |a, b, c| {
        vec![
            here("a", &[a]),
            here("b", &[b]),
            here("c", &[c]),
            here("d", &[]),
        ]
    };
    names_in_each_story(vec![
        (
            "back to this base, then a failed check",
            four("a.ts", "a.ts", "c.ts"),
            back_to_base(tree("bad")),
            &["moved.ts"],
            With::Member("c".into()),
        ),
        (
            "back to this base, then a conflict in a path of the member that is gone",
            four("shared.ts", "shared.ts", "c.ts"),
            back_to_base(shared.clone()),
            &["moved.ts"],
            one_of(&["c"], false),
        ),
        (
            "back to this base, then a conflict in a path of the only source",
            four("shared.ts", "shared.ts", "shared.ts"),
            back_to_base(shared.clone()),
            &["moved.ts"],
            With::Member("c".into()),
        ),
        (
            "back to an earlier tree, then a failed check",
            four("a.ts", "b.ts", "b.ts"),
            back_to_a(tree("bad")),
            &["moved.ts"],
            With::Member("a".into()),
        ),
        (
            "back to an earlier tree, then a conflict",
            four("a.ts", "shared.ts", "shared.ts"),
            back_to_a(shared),
            &["moved.ts"],
            one_of(&["a"], false),
        ),
    ]);
}

#[test]
fn two_sources_that_touch_one_conflict_path_are_possible_and_not_proved() {
    let shared = conflict(&["shared.ts"]);
    names_in_each_story(vec![
        (
            "two members",
            vec![
                here("a", &["shared.ts"]),
                here("b", &["shared.ts"]),
                here("c", &["shared.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", shared.clone()),
            ],
            &["moved.ts"],
            one_of(&["a", "b"], false),
        ),
        (
            "a member and the base",
            vec![member("a", &["shared.ts"]), member("b", &["shared.ts"])],
            vec![("base", "a", tree("+a")), ("+a", "b", shared)],
            &["shared.ts"],
            one_of(&["a"], true),
        ),
        (
            "one path with one source and one path with two, beside a member with none",
            vec![
                here("a", &["p1", "p2"]),
                here("b", &["p2"]),
                here("c", &["other.ts"]),
                here("d", &[]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", tree("+a+b+c")),
                ("+a+b+c", "d", conflict(&["p1", "p2"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b"], false),
        ),
        (
            "two paths with one source each, beside a member with none",
            vec![
                here("a", &["p1"]),
                here("b", &["other.ts"]),
                here("c", &["p2"]),
                here("d", &[]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", tree("+a+b+c")),
                ("+a+b+c", "d", conflict(&["p1", "p2"])),
            ],
            &["moved.ts"],
            each(&["a", "c"], false),
        ),
    ]);
}

#[test]
fn a_kept_member_whose_join_changed_nothing_is_not_named() {
    let same = (member("a", &["shared.ts"]), false);
    let other = (member("b", &["shared.ts"]), true);
    let last = member("c", &["shared.ts"]);
    let conflicts = Last::Conflicts(&["shared.ts"]);
    let rows = [
        (vec![same.clone()], &Last::Fails, With::Base),
        (vec![same.clone()], &conflicts, With::Base),
        (
            vec![same.clone(), other.clone()],
            &Last::Fails,
            one_of(&["b"], true),
        ),
        (vec![other, same], &conflicts, one_of(&["b"], true)),
    ];
    for (kept, ends, with) in rows {
        let made = after(&kept, &last, &["shared.ts"], ends);
        assert_eq!(named(&kept, &last, &made), Some(with), "{kept:?}");
    }
}

#[test]
fn a_member_that_is_known_to_pass_on_this_base_alone_clears_the_base() {
    let kept = [(member("a", &["shared.ts"]), true)];
    let last = member("b", &["shared.ts"]);
    let conflicts = Last::Conflicts(&["shared.ts"]);
    let pair = With::Member("a".into());
    let rows = [
        (&Last::Fails, Some(Checked::Passed), pair.clone()),
        (&Last::Fails, None, one_of(&["a"], true)),
        (&Last::Fails, Some(failed(&["types"])), one_of(&["a"], true)),
        (&conflicts, Some(Checked::Passed), pair),
        (&conflicts, None, one_of(&["a"], true)),
    ];
    for (ends, alone_here, with) in rows {
        let mut made = after(&kept, &last, &["shared.ts"], ends);
        made.joins.insert(onto("base", "b"), tree("b-here"));
        if let Some(result) = alone_here {
            made.checks.insert(id("b-here"), result);
        }
        assert_eq!(named(&kept, &last, &made), Some(with), "{made:#?}");
    }
}

#[test]
fn a_passed_check_of_a_members_own_tree_is_no_fault() {
    let (base, members, mut made) = ready_pair();
    made.checks.insert(id("alone-b"), Checked::Passed);
    assert_eq!(
        next(&base, &members, &made),
        review("+a+b", &["a", "b"], vec![])
    );
}

#[test]
fn a_move_to_another_base_does_not_make_this_base_a_cause() {
    let kept = [(member("a", &["shared.ts"]), true)];
    let last = member("b", &["shared.ts"]);
    let ends = Last::Conflicts(&["shared.ts"]);
    let mut made = after(&kept, &last, &["moved.ts"], &ends);
    made.moves
        .insert(moved("old-base", "a-base"), vec!["shared.ts".into()]);
    assert_eq!(named(&kept, &last, &made), Some(With::Member("a".into())));
}

#[test]
fn every_conflict_path_and_every_changed_path_counts() {
    let kept = [(member("a", &["x.ts", "shared.ts"]), true)];
    let last = member("b", &["shared.ts", "second.ts"]);
    let ends = Last::Conflicts(&["shared.ts", "second.ts"]);
    let made = after(&kept, &last, &["moved.ts", "second.ts"], &ends);
    assert_eq!(named(&kept, &last, &made), Some(each(&["a"], true)));
}

#[test]
fn one_bad_text_before_a_good_one_is_refused() {
    let (base, mut members, made) = ready_pair();
    members[1].paths = vec![String::new(), "b.ts".into()];
    assert_eq!(
        next(&base, &members, &made),
        Answer::Refused(vec![at(2, "b", Fault::BadPath)])
    );
    let (base, members, mut made) = ready_pair();
    made.checks.insert(id("+b"), failed(&["", "types"]));
    assert_eq!(
        next(&base, &members, &made),
        Answer::Refused(vec![Refusal {
            subject: Subject::Check { tree: id("+b") },
            fault: Fault::BadName,
        }])
    );
}

fn three_with(change: fn(&mut Branch)) -> Vec<Fault> {
    let mut members = ["a", "b", "c"].map(|name| member(name, &["x.ts"]));
    for member in &mut members {
        change(&mut member.branch);
    }
    match next(&base(), &members, &facts(&[], &[])) {
        Answer::Refused(found) => found.iter().map(|one| one.fault).collect(),
        Answer::Join(_)
        | Answer::Check { .. }
        | Answer::BaseFails { .. }
        | Answer::Nothing { .. }
        | Answer::Review { .. } => Vec::new(),
    }
}

#[test]
fn three_members_with_one_name_are_each_refused() {
    assert_eq!(
        three_with(|branch| branch.name = "a".into()),
        [Fault::SameName; 3]
    );
}

#[test]
fn three_members_with_one_head_are_each_refused() {
    assert_eq!(
        three_with(|branch| branch.head = id("head-a")),
        [Fault::SameHead; 3]
    );
}

#[test]
fn a_base_tree_that_a_member_passed_on_needs_no_check() {
    let mut same_as_base = member("b", &["b.ts"]);
    same_as_base.tree = id("base");
    let made = facts(
        &[
            ("base", "a", tree("+a")),
            ("+a", "b", tree("+a")),
            ("base", "b", tree("base")),
        ],
        &[("+a", failed(&["types"]))],
    );
    assert_eq!(
        next(&base(), &[member("a", &["a.ts"]), same_as_base], &made),
        review(
            "base",
            &["b"],
            vec![aside_by_jobs("a", &["types"], With::Base)]
        )
    );
}

#[test]
fn a_whole_of_two_members_that_equals_a_tree_that_passed_alone_needs_no_check() {
    let members = [member("a", &["a.ts"]), member("b", &["a.ts", "b.ts"])];
    let made = facts(
        &[("base", "a", tree("+a")), ("+a", "b", tree("alone-b"))],
        &[],
    );
    assert_eq!(
        next(&base(), &members, &made),
        review("alone-b", &["a", "b"], vec![])
    );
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
    AlreadyIn,
}

const OWN: [Own; 5] = [
    Own::ThisBase,
    Own::OlderBase(Pair::Clear),
    Own::OlderBase(Pair::Conflict),
    Own::OlderBase(Pair::Fails),
    Own::AlreadyIn,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    OneFile,
    FolderFirst,
    FolderLast,
    AllChangeIt,
    NotListed,
}

const SHAPES: [Shape; 5] = [
    Shape::OneFile,
    Shape::FolderFirst,
    Shape::FolderLast,
    Shape::AllChangeIt,
    Shape::NotListed,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Culprit {
    Base,
    Member(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Known {
    Nothing,
    BaseResult,
    EachAlone,
}

const KNOWN: [Known; 3] = [Known::Nothing, Known::BaseResult, Known::EachAlone];

#[derive(Debug)]
struct World {
    members: Vec<Member>,
    own: Vec<Own>,
    pairs: BTreeMap<(usize, usize), Pair>,
    shape: Shape,
}

impl World {
    fn new(own: Vec<Own>, pairs: BTreeMap<(usize, usize), Pair>, shape: Shape) -> World {
        let mut world = World {
            members: Vec::new(),
            own,
            pairs,
            shape,
        };
        world.members = (0..world.own.len())
            .map(|place| {
                let mut made = member(&place.to_string(), &[]);
                made.tree = alone(place);
                made.own_base = match world.own[place] {
                    Own::ThisBase => id("base"),
                    Own::OlderBase(_) | Own::AlreadyIn => id(&format!("before-{place}")),
                };
                made.paths = world.changed_by(place);
                made
            })
            .collect();
        world
    }

    fn changed_by(&self, place: usize) -> Vec<String> {
        let mut paths = vec![format!("own-{place}"), self.last(&format!("base-{place}"))];
        for ((first, second), pair) in &self.pairs {
            let spot = format!("shared-{first}-{second}");
            if *pair != Pair::Conflict {
                continue;
            }
            if *second == place {
                paths.push(self.last(&spot));
            } else if *first == place || self.shape == Shape::AllChangeIt {
                paths.push(self.first(&spot));
            }
        }
        paths
    }

    fn first(&self, spot: &str) -> String {
        match self.shape {
            Shape::FolderFirst => format!("{spot}/x.ts"),
            Shape::NotListed => format!("{spot}-other"),
            Shape::OneFile | Shape::FolderLast | Shape::AllChangeIt => spot.into(),
        }
    }

    fn last(&self, spot: &str) -> String {
        match self.shape {
            Shape::FolderLast => format!("{spot}/x.ts"),
            Shape::OneFile | Shape::FolderFirst | Shape::AllChangeIt | Shape::NotListed => {
                spot.into()
            }
        }
    }

    fn moves(&self) -> BTreeMap<Move, Vec<String>> {
        let mut moves = BTreeMap::new();
        for (place, own) in self.own.iter().enumerate() {
            if *own == Own::ThisBase {
                continue;
            }
            let mut paths = vec!["moved".to_owned(), self.first(&format!("base-{place}"))];
            if *own != Own::OlderBase(Pair::Conflict) {
                paths.pop();
            }
            for ((first, second), pair) in &self.pairs {
                if *pair == Pair::Conflict && self.own[*first] == Own::AlreadyIn {
                    paths.push(self.first(&format!("shared-{first}-{second}")));
                }
            }
            moves.insert(moved(&format!("before-{place}"), "base"), paths);
        }
        moves
    }

    fn tree(&self, inside: u64) -> String {
        let only = (0..self.own.len()).find(|place| inside == 1 << place);
        match only {
            Some(place) if self.own[place] == Own::ThisBase => alone(place),
            _ => grown(inside),
        }
    }

    fn causes(&self, place: usize, inside: u64, kind: Pair) -> Vec<Culprit> {
        let mut causes = Vec::new();
        if self.own[place] == Own::AlreadyIn {
            return causes;
        }
        if self.own[place] == Own::OlderBase(kind) {
            causes.push(Culprit::Base);
        }
        for first in 0..place {
            if self.pairs.get(&(first, place)) != Some(&kind) {
                continue;
            }
            if self.own[first] == Own::AlreadyIn {
                if self.own[place] != Own::ThisBase {
                    causes.push(Culprit::Base);
                }
            } else if inside & (1 << first) != 0 {
                causes.push(Culprit::Member(first));
            }
        }
        causes.sort();
        causes.dedup();
        causes
    }

    fn join(&self, join: &Join) -> Joined {
        let inside = mask(&join.onto);
        let place = self.place(&join.member.name);
        let causes = self.causes(place, inside, Pair::Conflict);
        if causes.is_empty() {
            return if self.own[place] == Own::AlreadyIn {
                Joined::Tree(join.onto.clone())
            } else {
                Joined::Tree(self.tree(inside | 1 << place))
            };
        }
        let mut spots = Vec::new();
        if self.own[place] == Own::OlderBase(Pair::Conflict) {
            spots.push(format!("base-{place}"));
        }
        for first in 0..place {
            let in_the_tree = inside & (1 << first) != 0
                || (self.own[first] == Own::AlreadyIn && self.own[place] != Own::ThisBase);
            if in_the_tree && self.pairs.get(&(first, place)) == Some(&Pair::Conflict) {
                spots.push(format!("shared-{first}-{place}"));
            }
        }
        Joined::Conflict { paths: spots }
    }

    fn check(&self, tree: &str) -> Checked {
        let inside = mask(tree);
        let jobs: Vec<String> = (0..self.own.len())
            .filter(|place| inside & (1 << place) != 0)
            .flat_map(|place| self.causes(place, inside, Pair::Fails))
            .map(|cause| match cause {
                Culprit::Base => "job-base".into(),
                Culprit::Member(other) => format!("job-{other}"),
            })
            .collect();
        if jobs.is_empty() {
            Checked::Passed
        } else {
            Checked::Failed { jobs }
        }
    }

    fn play(&self, before: Known) -> Vec<Answer> {
        let mut known = Facts {
            moves: self.moves(),
            ..Facts::default()
        };
        if before != Known::Nothing {
            known.checks.insert(id("base"), Checked::Passed);
        }
        if before == Known::EachAlone {
            for member in &self.members {
                let join = onto("base", &member.branch.name);
                let made = self.join(&join);
                if let Joined::Tree(tree) = &made {
                    known.checks.insert(tree.clone(), self.check(tree));
                }
                known.joins.insert(join, made);
            }
        }
        play(
            &self.members,
            known,
            |join| self.join(join),
            |tree| self.check(tree),
        )
    }

    fn end(&self) -> (Option<String>, Vec<usize>) {
        let (mut inside, mut kept) = (0, Vec::new());
        for place in 0..self.own.len() {
            let against = [Pair::Conflict, Pair::Fails]
                .iter()
                .any(|kind| !self.causes(place, inside, *kind).is_empty());
            if against {
                continue;
            }
            kept.push(place);
            if self.own[place] != Own::AlreadyIn {
                inside |= 1 << place;
            }
        }
        ((!kept.is_empty()).then(|| self.tree(inside)), kept)
    }

    fn proves(&self, kept: &[usize], aside: &Aside, facts: Known) -> bool {
        let place = self.place(&aside.member.name);
        let kind = match aside.cause {
            Cause::Paths(_) => Pair::Conflict,
            Cause::Jobs(_) => Pair::Fails,
        };
        let before: Vec<usize> = kept
            .iter()
            .copied()
            .filter(|other| *other < place && self.own[*other] != Own::AlreadyIn)
            .collect();
        let inside = before.iter().map(|other| 1 << other).sum();
        let causes = self.causes(place, inside, kind);
        let listed = kind == Pair::Fails || self.shape != Shape::NotListed;
        let (members, base) = match &aside.with {
            With::Base => return listed && causes == [Culprit::Base],
            With::Member(name) => {
                return listed && causes == [Culprit::Member(self.place(name))];
            }
            With::Each(proved) => (proved.members(), proved.base()),
            With::OneOf(possible) => (possible.members(), possible.base()),
        };
        let named: Vec<Culprit> = members
            .iter()
            .map(|name| Culprit::Member(self.place(name)))
            .chain(base.then_some(Culprit::Base))
            .collect();
        let passes_here = [Pair::Conflict, Pair::Fails]
            .iter()
            .all(|kind| self.causes(place, 0, *kind).is_empty());
        let base_is_out =
            self.own[place] == Own::ThisBase || (facts == Known::EachAlone && passes_here);
        let possible = |culprit: &Culprit| match culprit {
            Culprit::Base => !base_is_out,
            Culprit::Member(other) => before.contains(other),
        };
        let word_fits = match &aside.with {
            With::Each(_) => kind == Pair::Conflict && listed && named.len() > 1,
            With::OneOf(_) => {
                (kind == Pair::Fails && named.len() > 1)
                    || (!listed && members.len() == before.len())
            }
            With::Base | With::Member(_) => false,
        };
        word_fits
            && !causes.is_empty()
            && named.iter().all(possible)
            && causes.iter().all(|cause| named.contains(cause))
    }

    fn place(&self, name: &str) -> usize {
        self.members
            .iter()
            .position(|member| member.branch.name == name)
            .unwrap_or(63)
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

fn four_owns() -> Vec<Vec<Own>> {
    let [here, clear, conflicts, fails, inside] = OWN;
    vec![
        vec![here; 4],
        vec![clear; 4],
        vec![here, clear, conflicts, fails],
        vec![clear, conflicts, fails, here],
        vec![conflicts, fails, here, clear],
        vec![fails, here, clear, conflicts],
        vec![inside, here, conflicts, fails],
        vec![clear, inside, fails, conflicts],
    ]
}

fn worlds_of(count: usize) -> Vec<World> {
    let places: Vec<(usize, usize)> = (0..count)
        .flat_map(|second| (0..second).map(move |first| (first, second)))
        .collect();
    let owns = if count == 4 {
        four_owns()
    } else {
        every(&OWN, count)
    };
    let mut worlds = Vec::new();
    for relation in every(&PAIRS, places.len()) {
        let pairs: BTreeMap<_, _> = places.iter().copied().zip(relation).collect();
        for own in &owns {
            let shapes = if count == 4 {
                vec![SHAPES[(worlds.len() / owns.len() + worlds.len()) % SHAPES.len()]]
            } else {
                SHAPES.to_vec()
            };
            for shape in shapes {
                worlds.push(World::new(own.clone(), pairs.clone(), shape));
            }
        }
    }
    worlds
}

fn judge(world: &World, known: Known) -> Vec<Answer> {
    let answers = world.play(known);
    for (index, answer) in answers.iter().enumerate() {
        assert!(
            !answers[..index].contains(answer),
            "{answer:?} twice in {world:?}"
        );
    }
    let (tree, places) = world.end();
    let (ended, kept, aside): (Option<&String>, &[Branch], &[Aside]) = match answers.last() {
        Some(Answer::Review {
            tree, kept, aside, ..
        }) => (Some(tree), kept, aside),
        Some(Answer::Nothing { aside }) => (None, &[], aside),
        _ => (None, &[], &[]),
    };
    let kept: Vec<usize> = kept
        .iter()
        .map(|branch| world.place(&branch.name))
        .collect();
    assert_eq!((ended, &kept), (tree.as_ref(), &places), "{world:?}");
    assert_eq!(kept.len() + aside.len(), world.members.len(), "{world:?}");
    if let Some(tree) = tree {
        assert_eq!(world.check(&tree), Checked::Passed);
    }
    for one in aside {
        assert!(
            world.proves(&kept, one, known),
            "{one:?} {known:?} {world:?}"
        );
    }
    answers
}

fn judge_all(worlds: &[World]) {
    std::thread::scope(|scope| {
        for known in KNOWN {
            scope.spawn(move || {
                for world in worlds {
                    judge(world, known);
                }
            });
        }
    });
}

#[test]
fn every_world_of_up_to_three_members_ends_right_and_names_the_true_causes() {
    let worlds: Vec<World> = (1..=3).flat_map(worlds_of).collect();
    assert_eq!(worlds.len(), 17_275);
    judge_all(&worlds);
}

#[test]
fn worlds_of_four_members_with_mixed_bases_end_right_and_name_the_true_causes() {
    let worlds = worlds_of(4);
    assert_eq!(worlds.len(), 5_832);
    judge_all(&worlds);
}

fn checks_asked(count: usize, bad: Option<usize>, base_known: bool) -> usize {
    let mut own = vec![Own::OlderBase(Pair::Clear); count];
    if let Some(bad) = bad {
        own[bad] = Own::OlderBase(Pair::Fails);
    }
    let world = World::new(own, BTreeMap::new(), Shape::OneFile);
    let known = if base_known {
        Known::BaseResult
    } else {
        Known::Nothing
    };
    judge(&world, known)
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
