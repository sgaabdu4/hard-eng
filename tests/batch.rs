use hard_eng::batch::{
    Answer, Aside, Base, Branch, Cause, Checked, Facts, Fault, Join, Joined, Member, Move,
    Possible, Proved, Refusal, Subject, With, next,
};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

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

fn at(place: usize, fault: Fault) -> Refusal {
    Refusal {
        subject: Subject::Member { place },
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
            vec![at(2, Fault::BadName)],
        ),
        (
            "member head",
            |_, members, _| members[1].branch.head.clear(),
            vec![at(2, Fault::BadCommit)],
        ),
        (
            "member tree",
            |_, members, _| members[1].tree.clear(),
            vec![at(2, Fault::BadTree)],
        ),
        (
            "member path",
            |_, members, _| members[1].paths.push(String::new()),
            vec![at(2, Fault::BadPath)],
        ),
        (
            "not passed alone",
            |_, members, _| members[1].passed_alone = false,
            vec![at(2, Fault::NotPassedAlone)],
        ),
        (
            "a failed check of the member's own tree",
            |_, _, facts| {
                facts.checks.insert(id("alone-b"), failed(&["types"]));
            },
            vec![at(2, Fault::FailedAlone)],
        ),
        (
            "one name twice",
            |_, members, _| members[1].branch.name = "a".into(),
            vec![at(1, Fault::SameName), at(2, Fault::SameName)],
        ),
        (
            "one head twice",
            |_, members, _| members[1].branch.head = id("head-a"),
            vec![at(1, Fault::SameHead), at(2, Fault::SameHead)],
        ),
        (
            "member's own base",
            |_, members, _| members[1].own_base.clear(),
            vec![at(2, Fault::BadOwnBase)],
        ),
        (
            "own base with no move to this base",
            |_, members, _| members[1].own_base = id("older-base"),
            vec![at(2, Fault::NoBaseMove)],
        ),
        (
            "moves to another base only",
            |_, _, facts| {
                facts.moves = BTreeMap::from([(moved("old-base", "base-2"), vec!["x.ts".into()])]);
            },
            vec![at(1, Fault::NoBaseMove), at(2, Fault::NoBaseMove)],
        ),
        (
            "move with no path",
            |_, _, facts| {
                facts.moves.insert(moved("old-base", "base"), vec![]);
            },
            vec![of(Subject::Move { place: 1 }, Fault::NoMovedPath)],
        ),
        (
            "move with an empty path",
            |_, _, facts| {
                facts.moves.insert(
                    moved("old-base", "base"),
                    vec!["x.ts".into(), String::new()],
                );
            },
            vec![of(Subject::Move { place: 1 }, Fault::BadPath)],
        ),
        (
            "move from a tree to itself",
            |_, _, facts| {
                facts
                    .moves
                    .insert(moved("base", "base"), vec!["x.ts".into()]);
            },
            vec![of(Subject::Move { place: 1 }, Fault::NoMove)],
        ),
        (
            "move from an empty tree",
            |_, _, facts| {
                facts.moves.insert(from_nothing(), vec!["x.ts".into()]);
            },
            vec![of(Subject::Move { place: 1 }, Fault::BadFrom)],
        ),
        (
            "move to an empty tree",
            |_, _, facts| {
                facts.moves.insert(to_nothing(), vec!["x.ts".into()]);
            },
            vec![of(Subject::Move { place: 1 }, Fault::BadTo)],
        ),
        (
            "conflict with no path",
            |_, _, facts| {
                facts.joins.insert(onto("+a", "b"), conflict(&[]));
            },
            vec![of(Subject::Join { place: 1 }, Fault::NoConflictPath)],
        ),
        (
            "conflict with an empty path",
            |_, _, facts| {
                facts.joins.insert(onto("+a", "b"), conflict(&["b.ts", ""]));
            },
            vec![of(Subject::Join { place: 1 }, Fault::BadPath)],
        ),
        (
            "join that made an empty tree",
            |_, _, facts| {
                facts
                    .joins
                    .insert(onto("+a", "b"), Joined::Tree(String::new()));
            },
            vec![of(Subject::Join { place: 1 }, Fault::BadTree)],
        ),
        (
            "join onto an empty tree",
            |_, _, facts| {
                facts.joins.insert(join_onto_nothing(), tree("+b"));
            },
            vec![of(Subject::Join { place: 1 }, Fault::BadOnto)],
        ),
        (
            "join of a member with no name",
            |_, _, facts| {
                facts.joins.insert(nameless_join(), tree("+b"));
            },
            vec![of(Subject::Join { place: 2 }, Fault::BadName)],
        ),
        (
            "join of a member with no head",
            |_, _, facts| {
                facts.joins.insert(headless_join(), tree("+b"));
            },
            vec![of(Subject::Join { place: 3 }, Fault::BadCommit)],
        ),
        (
            "failure with no job",
            |_, _, facts| {
                facts.checks.insert(id("+a+b"), failed(&[]));
            },
            vec![of(Subject::Check { place: 1 }, Fault::NoFailedJob)],
        ),
        (
            "failure with an empty job name",
            |_, _, facts| {
                facts.checks.insert(id("+a+b"), failed(&["types", ""]));
            },
            vec![of(Subject::Check { place: 1 }, Fault::BadName)],
        ),
        (
            "check of an empty tree",
            |_, _, facts| {
                facts.checks.insert(String::new(), Checked::Passed);
            },
            vec![of(Subject::Check { place: 1 }, Fault::BadTree)],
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
        ("own base", Fault::BadOwnBase, |_, members, _, text| {
            members[1].own_base = text
        }),
        ("joined onto", Fault::BadOnto, |_, _, facts, text| {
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
        ("moved from", Fault::BadFrom, |_, _, facts, text| {
            let mut moved = moved("old-base", "base");
            moved.from = text;
            facts.moves.insert(moved, vec!["x.ts".into()]);
        }),
        ("moved to", Fault::BadTo, |_, _, facts, text| {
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
        "%",
        "%c3.ts",
        "a%20b.ts",
        "a%2Fb.ts",
    ];
    let good = [
        "a.ts",
        "a b/c.ts",
        ".github/x.yml",
        "a..b",
        "...",
        "%C3%A9/x.ts",
        "%20a%25/b%20",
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
                        _ => plain || "_-+@~#=,()[]{}!$&'".contains(letter),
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
            at(1, Fault::BadPath),
            at(1, Fault::NotPassedAlone),
            at(3, Fault::BadTree),
            Refusal {
                subject: Subject::Join { place: 1 },
                fault: Fault::NoConflictPath,
            },
            Refusal {
                subject: Subject::Check { place: 1 },
                fault: Fault::NoFailedJob,
            },
        ])
    );
}

type Found = (Option<usize>, Fault);

fn faults(answer: &Answer) -> Vec<Found> {
    let Answer::Refused(found) = answer else {
        return Vec::new();
    };
    found
        .iter()
        .map(|one| match &one.subject {
            Subject::Member { place } => (Some(*place), one.fault),
            _ => (None, one.fault),
        })
        .collect()
}

#[test]
fn a_fact_against_a_members_own_pass_is_refused_for_every_member_and_never_hides() {
    let clash = conflict(&["x"]);
    let pair = [("base", "a", tree("+a")), ("+a", "b", tree("+a+b"))];
    let with = |more: &[(&str, &str, Joined)]| {
        facts(&[&pair, more].concat(), &[("+a+b", Checked::Passed)])
    };
    let both = facts(
        &[("base", "a", clash.clone()), ("base", "b", clash.clone())],
        &[],
    );
    let mut fails_here = with(&[("base", "b", tree("+b"))]);
    fails_here.checks.insert(id("+b"), failed(&["types"]));
    let mut older = with(&[]);
    older.joins.insert(onto("old-base", "b"), clash.clone());
    let mut own_tree = with(&[("base", "b", tree("alone-b"))]);
    own_tree.checks.insert(id("alone-b"), failed(&["types"]));
    let good = || [here("a", &["a.ts"]), here("b", &["b.ts"])];
    let [a, mut bad_path] = good();
    bad_path.paths.push(String::new());
    let [mut first_bad, b] = good();
    first_bad.paths.push(String::new());
    let [first, mut no_pass] = good();
    no_pass.passed_alone = false;
    let no_pass_and_failed = [first.clone(), no_pass.clone()];
    let against = |place| (Some(place), Fault::AgainstOwnBase);
    let rows = [
        (
            "a conflict behind a review",
            good(),
            with(&[("base", "b", clash.clone())]),
            vec![against(2)],
        ),
        (
            "a failed check behind a review",
            good(),
            fails_here,
            vec![against(2)],
        ),
        (
            "both members",
            good(),
            both.clone(),
            vec![against(1), against(2)],
        ),
        (
            "beside another fault of the other member",
            [first_bad, b],
            with(&[("base", "b", clash.clone())]),
            vec![(Some(1), Fault::BadPath), against(2)],
        ),
        (
            "beside another fault of the same member",
            [a, bad_path],
            both,
            vec![against(1), (Some(2), Fault::BadPath), against(2)],
        ),
        (
            "onto an older base that the member passed on",
            [here("a", &["a.ts"]), member("b", &["b.ts"])],
            older,
            vec![against(2)],
        ),
        (
            "its own tree",
            good(),
            own_tree.clone(),
            vec![(Some(2), Fault::FailedAlone)],
        ),
        (
            "no pass to speak against",
            [first, no_pass],
            with(&[("base", "b", clash)]),
            vec![(Some(2), Fault::NotPassedAlone)],
        ),
        (
            "no pass and a failed check of its own tree",
            no_pass_and_failed,
            own_tree,
            vec![(Some(2), Fault::NotPassedAlone)],
        ),
        (
            "another tree of the same join that no check failed",
            good(),
            with(&[("base", "b", tree("+b"))]),
            vec![],
        ),
    ];
    for (row, members, made, expected) in rows {
        let answer = next(&base(), &members, &made);
        assert_eq!(faults(&answer), expected, "{row}: {answer:?}");
        assert_eq!(
            expected.is_empty(),
            matches!(answer, Answer::Review { .. }),
            "{row}"
        );
    }
}

#[test]
fn each_bad_field_has_its_own_fault_and_no_fault_comes_from_a_bad_field() {
    type Change = fn(&mut Vec<Member>, &mut Facts);
    let rows: [(&str, Change, &[Found]); 11] = [
        (
            "both trees of a member",
            |members, _| {
                members[1].tree.clear();
                members[1].own_base.clear();
            },
            &[(Some(2), Fault::BadTree), (Some(2), Fault::BadOwnBase)],
        ),
        (
            "both trees of a move",
            |_, facts| {
                let nothing = Move {
                    from: String::new(),
                    to: String::new(),
                };
                facts.moves.insert(nothing, vec!["x.ts".into()]);
            },
            &[(None, Fault::BadFrom), (None, Fault::BadTo)],
        ),
        (
            "both trees of a join",
            |_, facts| {
                facts
                    .joins
                    .insert(join_onto_nothing(), Joined::Tree(String::new()));
            },
            &[(None, Fault::BadOnto), (None, Fault::BadTree)],
        ),
        (
            "one bad name of two members",
            |members, _| members.iter_mut().for_each(|one| one.branch.name.clear()),
            &[(Some(1), Fault::BadName), (Some(2), Fault::BadName)],
        ),
        (
            "one bad head of two members",
            |members, _| members.iter_mut().for_each(|one| one.branch.head.clear()),
            &[(Some(1), Fault::BadCommit), (Some(2), Fault::BadCommit)],
        ),
        (
            "a bad tree of a member with a failed check of that text",
            |members, facts| {
                members[1].tree.clear();
                facts.checks.insert(String::new(), failed(&["types"]));
            },
            &[(Some(2), Fault::BadTree), (None, Fault::BadTree)],
        ),
        (
            "a bad own base with a conflict onto that text",
            |members, facts| {
                members[1].own_base.clear();
                facts.joins.insert(join_onto_nothing(), conflict(&["x"]));
            },
            &[(Some(2), Fault::BadOwnBase), (None, Fault::BadOnto)],
        ),
        (
            "a bad name with a conflict of that text onto its own base",
            |members, facts| {
                members[1].branch.name.clear();
                let mut join = nameless_join();
                join.onto = id("old-base");
                facts.joins.insert(join, conflict(&["x"]));
            },
            &[(Some(2), Fault::BadName), (None, Fault::BadName)],
        ),
        (
            "a bad head with a conflict of that text onto its own base",
            |members, facts| {
                members[1].branch.head.clear();
                let mut join = headless_join();
                join.onto = id("old-base");
                facts.joins.insert(join, conflict(&["x"]));
            },
            &[(Some(2), Fault::BadCommit), (None, Fault::BadCommit)],
        ),
        (
            "a bad joined tree with a failed check of that text",
            |_, facts| {
                facts
                    .joins
                    .insert(onto("old-base", "b"), Joined::Tree(String::new()));
                facts.checks.insert(String::new(), failed(&["types"]));
            },
            &[(None, Fault::BadTree), (None, Fault::BadTree)],
        ),
        (
            "a bad tree of a member with a failed check of its join onto its own base",
            |members, facts| {
                members[1].tree.clear();
                facts.joins.insert(onto("old-base", "b"), tree("+b"));
                facts.checks.insert(id("+b"), failed(&["types"]));
            },
            &[(Some(2), Fault::BadTree)],
        ),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(row, change, expected)| {
            let (base, mut members, mut made) = ready_pair();
            change(&mut members, &mut made);
            let got = faults(&next(&base, &members, &made));
            (got != expected).then(|| format!("{row}: {got:?}, not {expected:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

type PutText = fn(&mut Base, &mut Vec<Member>, &mut Facts, String);

const TEXT_FIELDS: [(&str, PutText); 17] = [
    ("base commit", |base, _, _, text| base.commit = text),
    ("base tree", |base, _, _, text| base.tree = text),
    ("member name", |_, members, _, text| {
        members[1].branch.name = text
    }),
    ("member head", |_, members, _, text| {
        members[1].branch.head = text
    }),
    ("member tree", |_, members, _, text| members[1].tree = text),
    ("own base", |_, members, _, text| members[1].own_base = text),
    ("member path", |_, members, _, text| {
        members[1].paths.push(text)
    }),
    ("moved from", |_, _, facts, text| {
        let to = id("base");
        facts
            .moves
            .insert(Move { from: text, to }, vec!["x.ts".into()]);
    }),
    ("moved to", |_, _, facts, text| {
        let from = id("old-base");
        facts
            .moves
            .insert(Move { from, to: text }, vec!["x.ts".into()]);
    }),
    ("moved path", |_, _, facts, text| {
        facts.moves.insert(moved("old-base", "base-2"), vec![text]);
    }),
    ("joined onto", |_, _, facts, text| {
        let join = Join {
            onto: text,
            member: branch("b"),
        };
        facts.joins.insert(join, tree("+b"));
    }),
    ("joined name", |_, _, facts, text| {
        let mut join = onto("+b", "b");
        join.member.name = text;
        facts.joins.insert(join, tree("+b"));
    }),
    ("joined head", |_, _, facts, text| {
        let mut join = onto("+b", "b");
        join.member.head = text;
        facts.joins.insert(join, tree("+b"));
    }),
    ("joined tree", |_, _, facts, text| {
        facts.joins.insert(onto("+b", "b"), Joined::Tree(text));
    }),
    ("conflict path", |_, _, facts, text| {
        facts
            .joins
            .insert(onto("+b", "b"), Joined::Conflict { paths: vec![text] });
    }),
    ("checked tree", |_, _, facts, text| {
        facts.checks.insert(text, Checked::Passed);
    }),
    ("job", |_, _, facts, text| {
        facts
            .checks
            .insert(id("+b"), Checked::Failed { jobs: vec![text] });
    }),
];

#[test]
fn a_refusal_holds_no_text_of_the_input() {
    let wrong: Vec<String> = TEXT_FIELDS
        .into_iter()
        .flat_map(|(field, put)| {
            ["MARKER\n7", "3ac3e53ac3e53ac3e53ac3e53ac3e53ac3e53ac3"].map(|marker| {
                let (mut base, mut members, mut made) = ready_pair();
                members[0].passed_alone = false;
                members[1].paths.push(String::new());
                put(&mut base, &mut members, &mut made, marker.into());
                let answer = next(&base, &members, &made);
                let text = format!("{answer:?} {answer:#?}");
                let refused = matches!(answer, Answer::Refused(_));
                let shown = text.contains("MARKER") || text.contains("3ac3e5");
                (!refused || shown).then(|| format!("{field}: {text:.300}"))
            })
        })
        .flatten()
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn play(
    onto: &Base,
    members: &[Member],
    mut facts: Facts,
    join: impl Fn(&Join) -> Joined,
    check: impl Fn(&str) -> Checked,
) -> (Vec<Answer>, Facts) {
    let mut answers = Vec::new();
    for _ in 0..200 {
        let answer = next(onto, members, &facts);
        answers.push(answer.clone());
        match answer {
            Answer::Join(asked) => {
                let made = join(&asked);
                facts.joins.insert(asked, made);
            }
            Answer::Check { base: on, tree } => {
                assert_eq!(on, onto.tree);
                let result = check(&tree);
                facts.checks.insert(tree, result);
            }
            Answer::Refused(_)
            | Answer::BaseFails { .. }
            | Answer::Nothing { .. }
            | Answer::Review { .. } => break,
        }
    }
    (answers, facts)
}

fn play_table(members: &[Member], world: &Facts) -> Vec<Answer> {
    play(
        &base(),
        members,
        Facts {
            moves: world.moves.clone(),
            ..Facts::default()
        },
        |join| world.joins[join].clone(),
        |tree| world.checks[tree].clone(),
    )
    .0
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
fn a_way_back_to_a_passing_tree_keeps_a_member_that_fails_before_it() {
    let members = [
        member("a", &["a.ts"]),
        member("b", &["b.ts"]),
        member("c", &["b.ts"]),
    ];
    let joins = [
        ("base", "a", tree("+a")),
        ("+a", "b", tree("+a+b")),
        ("+a+b", "c", tree("+a")),
    ];
    let checks = [("+a", Checked::Passed), ("+a+b", failed(&["types"]))];
    assert_eq!(
        next(&base(), &members, &facts(&joins, &checks)),
        review("+a", &["a", "b", "c"], vec![])
    );
}

#[test]
fn a_member_that_takes_back_the_repair_of_a_failing_base_is_set_aside() {
    let members = [here("a", &["a.ts"]), member("b", &["a.ts"])];
    let made = facts(
        &[
            ("base", "a", tree("alone-a")),
            ("alone-a", "b", tree("base")),
        ],
        &[("base", failed(&["types"]))],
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
    tree.get(..40)
        .and_then(|short| short.strip_prefix(['a', 'c']))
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
        let (answers, _) = play(
            &base(),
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
            Answer::Refused(vec![at(members.len(), Fault::AgainstOwnBase)])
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
    let rows: [(&[&str], bool, bool, bool); 19] = [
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
        (&["a", "-b"], false, false, false),
        (&["a", "b:c"], false, false, false),
        (&["a", "b\n"], false, false, false),
        (&["a", "é"], false, false, false),
        (&["a", &long], false, false, false),
        (&["a", "b", "c"], false, true, true),
        (&["a", "b c", "d"], false, false, false),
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
    let refused = Answer::Refused(vec![at(3, Fault::AgainstOwnBase)]);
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
            "the first path is the one that nothing touches",
            vec![here("a", &["p2"]), here("b", &["other.ts"]), here("c", &[])],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", conflict(&["p1", "p2"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b"], false),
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
            "back to an earlier tree and again to the tree that it left",
            vec![
                here("a", &["a.ts"]),
                here("b", &["b.ts"]),
                here("c", &["b.ts"]),
                here("d", &["b.ts"]),
                here("e", &[]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", tree("+a")),
                ("+a", "d", tree("+a+b")),
                ("+a+b", "e", tree("bad")),
            ],
            &["moved.ts"],
            one_of(&["a", "b", "c", "d"], false),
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
fn two_ways_back_that_cross_leave_every_member_of_both_as_a_source() {
    let shared = conflict(&["shared.ts"]);
    let six_trees = |last: Joined| {
        vec![
            ("base", "a", tree("A")),
            ("A", "b", tree("B")),
            ("B", "c", tree("A")),
            ("A", "d", tree("C")),
            ("C", "e", tree("B")),
            ("B", "f", last),
        ]
    };
    let six = |touching: &[&str]| -> Vec<Member> {
        ["a", "b", "c", "d", "e", "f"]
            .into_iter()
            .map(|name| {
                let path = if touching.contains(&name) {
                    "shared.ts"
                } else {
                    "own.ts"
                };
                here(name, &[path])
            })
            .collect()
    };
    let there_and_back = |trees: &[&'static str], last: Joined| {
        let names = ["a", "b", "c", "d", "e"];
        let mut joins = vec![("base", "a", tree(trees[0]))];
        for (place, pair) in trees.windows(2).enumerate() {
            joins.push((pair[0], names[place + 1], tree(pair[1])));
        }
        joins.push((trees[trees.len() - 1], "f", last));
        joins
    };
    let first = |count: usize, last: Member| {
        let mut members = six(&["a", "b", "c", "d", "e"]);
        members.truncate(count);
        members.push(last);
        members
    };
    names_in_each_story(vec![
        (
            "a conflict path that the second and the fourth touch",
            six(&["b", "d"]),
            six_trees(shared.clone()),
            &["moved.ts"],
            one_of(&["b", "d"], false),
        ),
        (
            "a conflict path that only the second touches",
            six(&["b"]),
            six_trees(shared.clone()),
            &["moved.ts"],
            one_of(&["a", "b", "c", "d", "e"], false),
        ),
        (
            "a conflict path that only the third touches",
            six(&["c"]),
            six_trees(shared.clone()),
            &["moved.ts"],
            one_of(&["a", "b", "c", "d", "e"], false),
        ),
        (
            "a conflict path that only the fourth touches",
            six(&["d"]),
            six_trees(shared.clone()),
            &["moved.ts"],
            one_of(&["a", "b", "c", "d", "e"], false),
        ),
        (
            "a conflict path that only the fifth touches",
            six(&["e"]),
            six_trees(shared.clone()),
            &["moved.ts"],
            one_of(&["a", "b", "c", "d", "e"], false),
        ),
        (
            "a conflict path that only the member before both ways touches",
            six(&["a"]),
            six_trees(shared.clone()),
            &["moved.ts"],
            With::Member("a".into()),
        ),
        (
            "one path of the member before both ways and one of a member on them",
            {
                let mut members = six(&["a"]);
                members[2].paths = vec!["second.ts".into()];
                members
            },
            six_trees(conflict(&["shared.ts", "second.ts"])),
            &["moved.ts"],
            one_of(&["a", "b", "c", "d", "e"], false),
        ),
        (
            "a path of a member on both ways, on a moved base",
            {
                let mut members = six(&["c"]);
                members[5] = member("f", &[]);
                members
            },
            six_trees(shared.clone()),
            &["moved.ts"],
            one_of(&["a", "b", "c", "d", "e"], true),
        ),
        (
            "a conflict path that nobody touches",
            six(&[]),
            six_trees(shared.clone()),
            &["moved.ts"],
            one_of(&["a", "b", "c", "d", "e"], false),
        ),
        (
            "a failed check",
            six(&[]),
            six_trees(tree("bad")),
            &["moved.ts"],
            one_of(&["a", "b", "c", "d", "e"], false),
        ),
        (
            "away from this base two times",
            first(3, here("f", &[])),
            there_and_back(&["A", "base", "A"], tree("bad")),
            &["moved.ts"],
            one_of(&["a", "b", "c"], false),
        ),
        (
            "crossing ways inside one whole way back",
            first(4, member("f", &[])),
            there_and_back(&["A", "base", "A", "base"], shared.clone()),
            &["moved.ts"],
            one_of(&[], true),
        ),
        (
            "a join that changed nothing inside crossing ways",
            first(5, here("f", &[])),
            there_and_back(&["A", "B", "B", "A", "B"], shared),
            &["moved.ts"],
            one_of(&["a", "b", "d", "e"], false),
        ),
    ]);
}

#[test]
fn long_walks_with_ways_back_keep_each_member_that_an_uncrossed_way_does_not_take_away() {
    let names = ["a", "b", "c", "d", "e", "f", "g"];
    let story = |trees: [&'static str; 7]| {
        let from = ["base"].into_iter().chain(trees);
        let mut joins: Vec<_> = from
            .zip(names)
            .zip(trees)
            .map(|((onto, name), made)| (onto, name, tree(made)))
            .collect();
        joins.push((trees[6], "last", conflict(&["shared.ts"])));
        joins
    };
    let members = || {
        let mut all: Vec<_> = names.iter().map(|name| here(name, &["own.ts"])).collect();
        all.push(here("last", &["shared.ts"]));
        all
    };
    names_in_each_story(vec![
        (
            "a chain of three ways back, each crossed by the next",
            members(),
            story(["A", "B", "A", "C", "B", "D", "C"]),
            &["moved.ts"],
            one_of(&names, false),
        ),
        (
            "a way back inside a second one, both crossed by a third",
            members(),
            story(["A", "B", "C", "B", "A", "D", "C"]),
            &["moved.ts"],
            one_of(&names, false),
        ),
        (
            "an uncrossed way back inside a way that another crosses",
            members(),
            story(["A", "B", "C", "B", "D", "A", "D"]),
            &["moved.ts"],
            one_of(&["a", "b", "e", "f", "g"], false),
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

fn causes(with: &With) -> (bool, Vec<String>, bool) {
    match with {
        With::Base => (true, Vec::new(), true),
        With::Member(name) => (true, vec![name.clone()], false),
        With::Each(all) => (true, all.members().to_vec(), all.base()),
        With::OneOf(some) => (false, some.members().to_vec(), some.base()),
    }
}

#[test]
fn a_clean_join_onto_a_tree_with_every_change_of_a_conflict_path_leaves_no_proof() {
    let hidden = &[".gitattributes"];
    let one: &[&str] = &["shared.ts"];
    let two: &[&str] = &["p1", "p2"];
    let rows = [
        (
            "the base changed the path",
            vec![member("a", hidden), member("b", one)],
            (one, "base", Last::Conflicts(&["shared.ts"])),
            [one_of(&["a"], true), one_of(&["a"], false)],
        ),
        (
            "a member changed one path and the base the other",
            vec![here("a", &["p1"]), here("b", hidden), member("c", two)],
            (&["p2"], "base", Last::Conflicts(&["p1", "p2"])),
            [one_of(&["a", "b"], true), one_of(&["a", "b"], false)],
        ),
        (
            "a member before the last one changed the path",
            vec![here("a", one), here("b", hidden), here("c", one)],
            (&["moved.ts"], "alone-a", Last::Conflicts(&["shared.ts"])),
            [one_of(&["a", "b"], false), one_of(&["a", "b"], false)],
        ),
        (
            "only the change of the first path stood in the tree",
            vec![
                here("a", &["p1"]),
                here("b", &["p2"]),
                here("d", hidden),
                here("c", two),
            ],
            (&["moved.ts"], "alone-a", Last::Conflicts(&["p1", "p2"])),
            [
                one_of(&["a", "b", "d"], false),
                one_of(&["a", "b", "d"], false),
            ],
        ),
        (
            "two members changed the path",
            vec![
                here("a", one),
                here("b", one),
                here("d", hidden),
                here("c", one),
            ],
            (&["moved.ts"], "+a+b", Last::Conflicts(&["shared.ts"])),
            [
                one_of(&["a", "b", "d"], false),
                one_of(&["a", "b", "d"], false),
            ],
        ),
    ];
    let mut wrong = Vec::new();
    for (row, members, (moved_paths, clean, ends), [not_passed, passed]) in rows {
        let kept: Vec<_> = members.iter().map(|one| (one.clone(), true)).collect();
        let Some(((last, _), kept)) = kept.split_last() else {
            continue;
        };
        for (checked, with) in [
            (None, &not_passed),
            (Some(failed(&["types"])), &not_passed),
            (Some(Checked::Passed), &passed),
        ] {
            let mut made = after(kept, last, moved_paths, &ends);
            made.joins
                .insert(onto(clean, &last.branch.name), tree("clean"));
            made.checks
                .extend(checked.clone().map(|result| (id("clean"), result)));
            let got = named(kept, last, &made);
            if got.as_ref() != Some(with) {
                wrong.push(format!("{row}, {checked:?}: {got:?}, not {with:?}"));
            }
        }
        let (_, few, few_base) = causes(&passed);
        let (_, many, many_base) = causes(&not_passed);
        assert!(few.iter().all(|one| many.contains(one)), "{row}");
        assert!(many_base || !few_base, "{row}");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_join_onto_a_tree_without_every_change_of_a_conflict_path_keeps_the_names() {
    let shared = conflict(&["shared.ts"]);
    names_in_each_story(vec![
        (
            "the change of the path came after the clean join",
            vec![
                here("a", &["other.ts"]),
                here("b", &["shared.ts"]),
                here("c", &["shared.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a", "c", tree("+a+c")),
                ("+a+b", "c", shared.clone()),
            ],
            &["moved.ts"],
            With::Member("b".into()),
        ),
        (
            "the join onto the tree with the change is a conflict too",
            vec![
                here("a", &["shared.ts"]),
                here("b", &["other.ts"]),
                here("c", &["shared.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a", "c", shared.clone()),
                ("+a+b", "c", shared.clone()),
            ],
            &["moved.ts"],
            With::Member("a".into()),
        ),
        (
            "the way back to the tree of the clean join took the changes away",
            vec![
                here("a", &["shared.ts"]),
                here("b", &["shared.ts"]),
                here("c", &["other.ts"]),
                here("d", &["shared.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("base")),
                ("base", "c", tree("+a")),
                ("base", "d", tree("+d")),
                ("+a", "d", shared.clone()),
            ],
            &["moved.ts"],
            one_of(&["a", "b"], false),
        ),
        (
            "one of the two changes of the path came after the clean join",
            vec![
                here("a", &["shared.ts"]),
                here("b", &["other.ts"]),
                here("c", &["shared.ts"]),
                here("d", &["shared.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", tree("+a+b+c")),
                ("+a", "d", tree("+a+d")),
                ("+a+b+c", "d", shared.clone()),
            ],
            &["moved.ts"],
            one_of(&["a", "c"], false),
        ),
        (
            "the clean tree had the first and the last of three changes of the path",
            vec![
                member("a", &["p"]),
                member("b", &["other.ts"]),
                member("c", &["p"]),
                member("d", &["p"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", tree("+a+b+c")),
                ("+a", "d", tree("+a+d")),
                ("+a+b+c", "d", conflict(&["p"])),
            ],
            &["p"],
            one_of(&["a", "c"], true),
        ),
        (
            "an earlier clean join had both changes and a later one had none",
            vec![
                here("a", &["shared.ts"]),
                here("b", &["shared.ts"]),
                here("c", &["other.ts"]),
                here("d", &["other.ts"]),
                here("e", &["other.ts"]),
                here("f", &["shared.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", tree("base")),
                ("base", "d", tree("+a")),
                ("+a", "e", tree("+a+e")),
                ("+a+b", "f", tree("+a+b+f")),
                ("base", "f", tree("+f")),
                ("+a+e", "f", shared),
            ],
            &["moved.ts"],
            one_of(&["a", "b", "c", "d", "e"], false),
        ),
    ]);
    let kept = [("a", "shared.ts"), ("b", "other.ts")];
    let kept = kept.map(|(name, path)| (member(name, &[path]), true));
    let last = member("last", &["shared.ts"]);
    let ends = Last::Conflicts(&["shared.ts"]);
    let mut made = after(&kept, &last, &["shared.ts"], &ends);
    made.joins.insert(onto("base", "last"), tree("+last"));
    let with = one_of(&["a"], true);
    assert_eq!(
        named(&kept, &last, &made),
        Some(with),
        "a member and the base"
    );
}

#[test]
fn a_recorded_conflict_that_does_not_agree_with_a_proof_leaves_no_proof() {
    let shared = conflict(&["shared.ts"]);
    names_in_each_story(vec![
        (
            "both members stood in a tree where only the first path was in conflict",
            vec![
                here("a", &["p1"]),
                here("b", &["p2"]),
                here("d", &[".gitattributes"]),
                here("c", &["p1", "p2"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "d", tree("+a+b+d")),
                ("+a+b", "c", conflict(&["p1"])),
                ("+a+b+d", "c", conflict(&["p1", "p2"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b", "d"], false),
        ),
        (
            "the path was in conflict before the only member that lists it",
            vec![
                here("a", &["other.ts"]),
                here("b", &[".gitattributes"]),
                here("e", &["shared.ts"]),
                here("c", &["shared.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "e", tree("+a+b+e")),
                ("+a", "c", tree("+a+c")),
                ("+a+b", "c", shared.clone()),
                ("+a+b+e", "c", shared.clone()),
            ],
            &["moved.ts"],
            one_of(&["a", "b", "e"], false),
        ),
        (
            "the path was in conflict on this base and the base does not list it",
            vec![member("a", &["shared.ts"]), member("b", &["shared.ts"])],
            vec![
                ("base", "a", tree("+a")),
                ("base", "b", shared.clone()),
                ("+a", "b", shared.clone()),
            ],
            &["moved.ts"],
            one_of(&["a"], true),
        ),
        (
            "the second path was in conflict before the only member that lists it",
            vec![
                here("a", &["p1"]),
                here("b", &["p2"]),
                here("c", &["p1", "p2"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a", "c", conflict(&["p1", "p2"])),
                ("+a+b", "c", conflict(&["p1", "p2"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b"], false),
        ),
        (
            "the member that lists the path stood in a tree with a conflict in the folder",
            vec![
                here("a", &["dir/x.ts"]),
                here("b", &[".gitattributes"]),
                here("c", &["dir/x.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a", "c", conflict(&["dir"])),
                ("+a+b", "c", conflict(&["dir/x.ts"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b"], false),
        ),
        (
            "only a path below the listed one was in conflict in the tree of its member",
            vec![
                here("a", &["dir"]),
                here("b", &[".gitattributes"]),
                here("c", &["dir"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a", "c", conflict(&["dir/x.ts"])),
                ("+a+b", "c", conflict(&["dir"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b"], false),
        ),
        (
            "the path is the middle one of an earlier conflict",
            vec![
                here("a", &[".gitattributes"]),
                here("b", &["p"]),
                here("c", &["p"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a", "c", conflict(&["x", "p", "z"])),
                ("+a+b", "c", conflict(&["p"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b"], false),
        ),
        (
            "the walk stood on the last tree before the members that list the path",
            vec![
                here("a", &["x"]),
                here("b", &["y"]),
                here("c", &["shared.ts"]),
                here("d", &["shared.ts"]),
                here("e", &["shared.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "c", tree("+a")),
                ("+a", "d", tree("+a+b")),
                ("+a+b", "e", conflict(&["shared.ts"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b", "c", "d"], false),
        ),
        (
            "the folder was in conflict before the only member that lists the path",
            vec![
                here("a", &["other.ts"]),
                here("b", &[".gitattributes"]),
                here("e", &["dir/x.ts"]),
                here("c", &["dir/x.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "e", tree("+a+b+e")),
                ("+a+b", "c", conflict(&["dir"])),
                ("+a+b+e", "c", conflict(&["dir/x.ts"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b", "e"], false),
        ),
        (
            "a path in the folder was in conflict before the only member that lists it",
            vec![
                here("a", &["other.ts"]),
                here("b", &[".gitattributes"]),
                here("e", &["dir/x.ts"]),
                here("c", &["dir/x.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "e", tree("+a+b+e")),
                ("+a+b", "c", conflict(&["dir/x.ts"])),
                ("+a+b+e", "c", conflict(&["dir"])),
            ],
            &["moved.ts"],
            one_of(&["a", "b", "e"], false),
        ),
    ]);
}

#[test]
fn an_earlier_join_of_another_head_of_the_member_is_not_used() {
    let kept = [
        (here("a", &["shared.ts"]), true),
        (here("b", &[".gitattributes"]), true),
    ];
    let last = here("c", &["shared.ts"]);
    let ends = Last::Conflicts(&["shared.ts"]);
    let mut made = after(&kept, &last, &["moved.ts"], &ends);
    let mut older = onto("alone-a", "c");
    older.member.head = id("older-head-c");
    made.joins.insert(older, tree("older"));
    assert_eq!(named(&kept, &last, &made), Some(With::Member("a".into())));
    made.joins.insert(onto("alone-a", "c"), tree("this"));
    assert_eq!(named(&kept, &last, &made), Some(one_of(&["a", "b"], false)));
}

#[test]
fn a_recorded_conflict_that_agrees_with_the_names_keeps_them() {
    let shared = conflict(&["shared.ts"]);
    names_in_each_story(vec![
        (
            "one of two members that list the path stood in the tree",
            vec![
                here("a", &["shared.ts"]),
                here("b", &["other.ts"]),
                here("d", &["shared.ts"]),
                here("c", &["shared.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "d", tree("+a+b+d")),
                ("+a", "c", shared.clone()),
                ("+a+b+d", "c", shared.clone()),
            ],
            &["moved.ts"],
            one_of(&["a", "d"], false),
        ),
        (
            "only the middle one of three members that list the path stood in the tree",
            vec![
                here("a", &["p"]),
                here("b", &["other.ts"]),
                here("c", &["p"]),
                here("d", &["p"]),
                here("e", &["p"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("base")),
                ("base", "c", tree("+c")),
                ("+c", "d", tree("+a")),
                ("+c", "e", conflict(&["p"])),
                ("+a", "e", conflict(&["p"])),
            ],
            &["moved.ts"],
            one_of(&["a", "c", "d"], false),
        ),
        (
            "one of two members that list the path stood in a tree with a conflict in the folder",
            vec![
                here("a", &["dir/x.ts"]),
                here("b", &["other.ts"]),
                here("d", &["dir/x.ts"]),
                here("c", &["dir/x.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "d", tree("+a+b+d")),
                ("+a", "c", conflict(&["dir"])),
                ("+a+b+d", "c", conflict(&["dir/x.ts"])),
            ],
            &["moved.ts"],
            one_of(&["a", "d"], false),
        ),
        (
            "the base lists the path too and it was in conflict on this base",
            vec![
                member("a", &["shared.ts"]),
                member("b", &["other.ts"]),
                member("c", &["shared.ts"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("base", "c", shared.clone()),
                ("+a+b", "c", shared),
            ],
            &["shared.ts"],
            one_of(&["a"], true),
        ),
        (
            "each path was in conflict from the member that lists it",
            vec![
                here("a", &["p1"]),
                here("b", &["p2"]),
                here("d", &["other.ts"]),
                here("c", &["p1", "p2"]),
            ],
            vec![
                ("base", "a", tree("+a")),
                ("+a", "b", tree("+a+b")),
                ("+a+b", "d", tree("+a+b+d")),
                ("base", "c", tree("+c")),
                ("+a", "c", conflict(&["p1"])),
                ("+a+b", "c", conflict(&["p1", "p2"])),
                ("+a+b+d", "c", conflict(&["p1", "p2"])),
            ],
            &["moved.ts"],
            each(&["a", "b"], false),
        ),
    ]);
}

#[test]
fn a_member_that_joins_this_base_as_its_own_tree_passes_here_without_a_check() {
    let kept = [(member("a", &["a.ts"]), true)];
    let last = member("b", &["b.ts"]);
    let mut made = after(&kept, &last, &["moved.ts"], &Last::Fails);
    assert_eq!(named(&kept, &last, &made), Some(one_of(&["a"], true)));
    made.joins.insert(onto("base", "b"), tree("alone-b"));
    assert_eq!(named(&kept, &last, &made), Some(With::Member("a".into())));
}

#[test]
fn an_object_name_holds_only_lower_case_hex_digits_at_every_place() {
    let (_, members, made) = ready_pair();
    for length in [40, 64] {
        for place in [0, 1, length / 2, length - 1] {
            for byte in 0..=127_u8 {
                let mut text = vec![b'a'; length];
                text[place] = byte;
                let base = Base {
                    commit: text.into_iter().map(char::from).collect(),
                    ..base()
                };
                let refused = matches!(next(&base, &members, &made), Answer::Refused(_));
                let hex = byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
                assert_eq!(refused, !hex, "{length} {place} {byte}");
            }
        }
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
        Answer::Refused(vec![at(2, Fault::BadPath)])
    );
    let (base, members, mut made) = ready_pair();
    made.checks.insert(id("+b"), failed(&["", "types"]));
    assert_eq!(
        next(&base, &members, &made),
        Answer::Refused(vec![Refusal {
            subject: Subject::Check { place: 2 },
            fault: Fault::BadName,
        }])
    );
    let (base, members, mut made) = ready_pair();
    let bad_first = vec![String::new(), "x.ts".into()];
    made.moves
        .insert(moved("old-base", "base-2"), bad_first.clone());
    made.joins
        .insert(onto("base", "b"), Joined::Conflict { paths: bad_first });
    let bad_path = |subject| Refusal {
        subject,
        fault: Fault::BadPath,
    };
    assert_eq!(
        next(&base, &members, &made),
        Answer::Refused(vec![
            bad_path(Subject::Move { place: 2 }),
            bad_path(Subject::Join { place: 3 }),
        ])
    );
}

#[test]
fn one_bad_text_between_two_good_ones_is_refused() {
    let bad_middle = vec!["a.ts".to_owned(), "../bad".into(), "c.ts".into()];
    let (base, mut members, mut made) = ready_pair();
    members[1].paths = bad_middle.clone();
    made.moves
        .insert(moved("old-base", "base-2"), bad_middle.clone());
    made.joins
        .insert(onto("base", "b"), Joined::Conflict { paths: bad_middle });
    made.checks
        .insert(id("+b"), failed(&["lint", "bad job", "test"]));
    let of = |subject, fault| Refusal { subject, fault };
    assert_eq!(
        next(&base, &members, &made),
        Answer::Refused(vec![
            at(2, Fault::BadPath),
            of(Subject::Move { place: 2 }, Fault::BadPath),
            of(Subject::Join { place: 3 }, Fault::BadPath),
            of(Subject::Check { place: 2 }, Fault::BadName),
        ])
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

#[test]
fn a_whole_that_equals_the_tree_of_the_middle_member_needs_no_check() {
    let members = ["a", "b", "c"].map(|name| member(name, &["x.ts"]));
    let made = facts(
        &[
            ("base", "a", tree("+a")),
            ("+a", "b", tree("+a+b")),
            ("+a+b", "c", tree("alone-b")),
        ],
        &[],
    );
    assert_eq!(
        next(&base(), &members, &made),
        review("alone-b", &["a", "b", "c"], vec![])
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
    BackToBase,
    BackByOne,
    To(u64),
}

const OWN: [Own; 7] = [
    Own::ThisBase,
    Own::OlderBase(Pair::Clear),
    Own::OlderBase(Pair::Conflict),
    Own::OlderBase(Pair::Fails),
    Own::AlreadyIn,
    Own::BackToBase,
    Own::BackByOne,
];

impl Own {
    fn stays(self) -> bool {
        matches!(self, Own::ThisBase | Own::OlderBase(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    OneFile,
    FolderFirst,
    FolderLast,
    AllChangeIt,
    AllChangeTheFirst,
    NotListed,
    OneMore,
    OneOnEachSide,
    OnlyTheFirstListsIt,
    OnlyTheLastListsIt,
}

const SHAPES: [Shape; 8] = [
    Shape::OneFile,
    Shape::FolderFirst,
    Shape::FolderLast,
    Shape::AllChangeIt,
    Shape::AllChangeTheFirst,
    Shape::NotListed,
    Shape::OneMore,
    Shape::OneOnEachSide,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Culprit {
    Member(usize),
    Base,
}

struct Spot {
    culprit: Culprit,
    name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Known {
    Nothing,
    BaseResult,
    EachAlone,
}

const KNOWN: [Known; 3] = [Known::Nothing, Known::BaseResult, Known::EachAlone];

#[derive(Debug, Clone, Copy, Default)]
struct Extra {
    one_own_base: bool,
    long_ids: bool,
    base_fails: bool,
}

#[derive(Debug)]
struct World {
    base: Base,
    members: Vec<Member>,
    own: Vec<Own>,
    pairs: BTreeMap<(usize, usize), Pair>,
    shape: Shape,
    extra: Extra,
}

impl World {
    fn new(
        own: Vec<Own>,
        pairs: BTreeMap<(usize, usize), Pair>,
        shape: Shape,
        extra: Extra,
    ) -> World {
        let mut world = World {
            base: base(),
            members: Vec::new(),
            own,
            pairs,
            shape,
            extra,
        };
        world.base = Base {
            commit: world.long(base().commit),
            tree: world.long(base().tree),
        };
        world.members = (0..world.own.len())
            .map(|place| Member {
                branch: Branch {
                    name: place.to_string(),
                    head: world.long(id(&format!("head-{place}"))),
                },
                tree: world.long(alone(place)),
                own_base: world.own_base(place),
                paths: world.changed_by(place),
                passed_alone: true,
            })
            .collect();
        world
    }

    fn long(&self, short: String) -> String {
        if self.extra.long_ids {
            format!("{short:0<64}")
        } else {
            short
        }
    }

    fn own_base(&self, place: usize) -> String {
        if self.own[place] == Own::ThisBase {
            self.base.tree.clone()
        } else if self.extra.one_own_base {
            self.long(id("before"))
        } else {
            self.long(id(&format!("before-{place}")))
        }
    }

    fn against(&self, last: usize, inside: u64, kind: Pair) -> Vec<Spot> {
        let mut spots = Vec::new();
        let own = self.own[last];
        if own == Own::OlderBase(kind) {
            spots.push(Spot {
                culprit: Culprit::Base,
                name: format!("base-{last}"),
            });
        }
        for first in 0..last {
            if !own.stays() || self.pairs.get(&(first, last)) != Some(&kind) {
                continue;
            }
            let culprit = match self.own[first] {
                Own::AlreadyIn if own != Own::ThisBase => Culprit::Base,
                kept if kept.stays() && inside & (1 << first) != 0 => Culprit::Member(first),
                _ => continue,
            };
            spots.push(Spot {
                culprit,
                name: format!("shared-{first}-{last}"),
            });
        }
        spots
    }

    fn lists(&self, who: Culprit, spot: &Spot) -> bool {
        match self.shape {
            Shape::NotListed => false,
            Shape::AllChangeIt => true,
            Shape::AllChangeTheFirst if !spot.name.starts_with("shared-1") => true,
            Shape::OnlyTheFirstListsIt => who == spot.culprit,
            Shape::OnlyTheLastListsIt => match spot.culprit {
                Culprit::Base => who == Culprit::Base,
                Culprit::Member(first) => (0..self.own.len())
                    .rfind(|place| self.remakes(*place, first))
                    .is_some_and(|last| who == Culprit::Member(last)),
            },
            _ => match (who, spot.culprit) {
                (Culprit::Member(who), Culprit::Member(first)) => self.remakes(who, first),
                (who, culprit) => who == culprit,
            },
        }
    }

    fn remakes(&self, who: usize, first: usize) -> bool {
        let before = (0..who).fold(0, |inside, place| self.after(inside, place));
        (before ^ self.after(before, who)) & (1 << first) != 0
    }

    fn goes_back_and_forth(&self) -> bool {
        self.own.iter().any(|own| matches!(own, Own::To(_)))
    }

    fn written(&self, who: Culprit) -> Vec<String> {
        (0..self.own.len())
            .flat_map(|last| self.against(last, u64::MAX, Pair::Conflict))
            .filter_map(|spot| {
                if !self.lists(who, &spot) {
                    (who == spot.culprit).then(|| format!("{}-other", spot.name))
                } else if self.shape == Shape::FolderFirst {
                    Some(format!("{}/x.ts", spot.name))
                } else {
                    Some(spot.name)
                }
            })
            .collect()
    }

    fn reported(&self, spot: &Spot) -> String {
        if self.shape == Shape::FolderLast {
            format!("{}/x.ts", spot.name)
        } else {
            spot.name.clone()
        }
    }

    fn unlisted(&self, last: usize) -> (Option<String>, Option<String>) {
        let (before, after) = (format!("before-{last}"), format!("after-{last}"));
        match self.shape {
            Shape::OneMore => (None, Some(after)),
            Shape::OneOnEachSide => (Some(before), Some(after)),
            _ => (None, None),
        }
    }

    fn changed_by(&self, place: usize) -> Vec<String> {
        let mut paths = vec![format!("own-{place}")];
        paths.extend(self.written(Culprit::Member(place)));
        for last in 0..self.own.len() {
            let no_source = !self.own[place].stays()
                && (self.own[place] == Own::AlreadyIn || !self.goes_back_and_forth());
            if last != place && !no_source {
                continue;
            }
            for spot in self.against(last, u64::MAX, Pair::Conflict) {
                paths.push(self.reported(&spot));
            }
            let (before, after) = self.unlisted(last);
            paths.extend(before.into_iter().chain(after));
        }
        paths
    }

    fn moves(&self) -> BTreeMap<Move, Vec<String>> {
        let mut paths = vec!["moved".to_owned()];
        paths.extend(self.written(Culprit::Base));
        (0..self.own.len())
            .filter(|place| self.own[*place] != Own::ThisBase)
            .map(|place| {
                let moved = Move {
                    from: self.own_base(place),
                    to: self.base.tree.clone(),
                };
                (moved, paths.clone())
            })
            .collect()
    }

    fn after(&self, inside: u64, place: usize) -> u64 {
        match self.own[place] {
            Own::ThisBase | Own::OlderBase(_) => inside | 1 << place,
            Own::AlreadyIn => inside,
            Own::BackToBase => 0,
            Own::BackByOne if place == 0 => 0,
            Own::BackByOne => inside & !(1 << (place - 1)),
            Own::To(earlier) => earlier,
        }
    }

    fn tree(&self, inside: u64) -> String {
        let only = (0..self.own.len()).find(|place| inside == 1 << place);
        self.long(match only {
            Some(place) if self.own[place] == Own::ThisBase => alone(place),
            _ => grown(inside),
        })
    }

    fn join(&self, join: &Join) -> Joined {
        let inside = mask(&join.onto);
        let place = self.place(&join.member.name);
        let spots = self.against(place, inside, Pair::Conflict);
        if spots.is_empty() {
            return Joined::Tree(self.tree(self.after(inside, place)));
        }
        let (before, after) = self.unlisted(place);
        Joined::Conflict {
            paths: before
                .into_iter()
                .chain(spots.iter().map(|spot| self.reported(spot)))
                .chain(after)
                .collect(),
        }
    }

    fn jobs(&self, tree: &str) -> Vec<String> {
        let inside = mask(tree);
        let of_the_base = self.extra.base_fails.then(|| "job-of-the-base".to_owned());
        (0..self.own.len())
            .filter(|place| inside & (1 << place) != 0)
            .flat_map(|place| self.against(place, inside, Pair::Fails))
            .map(|spot| format!("job-{}", spot.name))
            .chain(of_the_base)
            .collect()
    }

    fn check(&self, tree: &str) -> Checked {
        let jobs = self.jobs(tree);
        if jobs.is_empty() {
            Checked::Passed
        } else {
            Checked::Failed { jobs }
        }
    }

    fn play(&self, before: Known) -> (Vec<Answer>, Facts) {
        let mut known = Facts {
            moves: self.moves(),
            ..Facts::default()
        };
        if before != Known::Nothing {
            let tree = &self.base.tree;
            known.checks.insert(tree.clone(), self.check(tree));
        }
        if before == Known::EachAlone {
            for member in &self.members {
                let join = Join {
                    onto: self.base.tree.clone(),
                    member: member.branch.clone(),
                };
                let made = self.join(&join);
                if let Joined::Tree(tree) = &made {
                    known.checks.insert(tree.clone(), self.check(tree));
                }
                known.joins.insert(join, made);
            }
        }
        play(
            &self.base,
            &self.members,
            known,
            |join| self.join(join),
            |tree| self.check(tree),
        )
    }

    fn story(&self) -> (Vec<usize>, u64, Vec<(usize, u64, Pair)>) {
        let mut gone = BTreeMap::new();
        loop {
            let (mut kept, mut inside, mut aside) = (Vec::new(), 0, Vec::new());
            let mut first_failure = None;
            for place in 0..self.own.len() {
                if let Some(before) = gone.get(&place) {
                    aside.push((place, *before, Pair::Fails));
                } else if !self.against(place, inside, Pair::Conflict).is_empty() {
                    aside.push((place, inside, Pair::Conflict));
                } else {
                    if !self.against(place, inside, Pair::Fails).is_empty() {
                        first_failure = first_failure.or(Some((place, inside)));
                    }
                    kept.push(place);
                    inside = self.after(inside, place);
                }
            }
            let ends = self.extra.base_fails || self.check(&self.tree(inside)) == Checked::Passed;
            match first_failure {
                Some((place, before)) if !ends => gone.insert(place, before),
                _ => return (kept, inside, aside),
            };
        }
    }

    fn keeps_a_hidden_failure(&self) -> bool {
        let (kept, _, _) = self.story();
        let mut inside = 0;
        !self.extra.base_fails
            && kept.into_iter().any(|place| {
                let fails = !self.against(place, inside, Pair::Fails).is_empty();
                inside = self.after(inside, place);
                fails
            })
    }

    fn end(&self, facts: &Facts) -> Answer {
        let (kept, inside, set_aside) = self.story();
        let aside: Vec<Aside> = set_aside
            .into_iter()
            .map(|(place, inside, kind)| {
                let before: Vec<usize> = kept.iter().copied().filter(|one| *one < place).collect();
                let sources = self.sources(&before, inside);
                self.aside(place, kind, sources, (inside, facts))
            })
            .collect();
        if kept.is_empty() {
            Answer::Nothing { aside }
        } else if self.extra.base_fails {
            Answer::BaseFails {
                jobs: self.jobs(&self.base.tree),
            }
        } else {
            Answer::Review {
                base: self.base.tree.clone(),
                tree: self.tree(inside),
                kept: kept
                    .iter()
                    .map(|place| self.members[*place].branch.clone())
                    .collect(),
                aside,
            }
        }
    }

    fn sources(&self, kept: &[usize], inside: u64) -> (Vec<Culprit>, Vec<Culprit>) {
        let mut stood = vec![0];
        for place in kept {
            stood.push(self.after(stood[stood.len() - 1], *place));
        }
        let mut ways_back = Vec::new();
        for end in 1..stood.len() {
            for start in 0..end {
                if stood[start] == stood[end] {
                    ways_back.push(start + 1..=end);
                }
            }
        }
        let holds = |one: &RangeInclusive<usize>, other: &RangeInclusive<usize>| {
            one.contains(other.start()) && one.contains(other.end())
        };
        let cross = |one: &RangeInclusive<usize>, other: &RangeInclusive<usize>| {
            one.clone().any(|join| other.contains(&join))
                && !holds(one, other)
                && !holds(other, one)
        };
        let (crossing, alone): (Vec<_>, Vec<_>) = ways_back
            .iter()
            .partition(|one| ways_back.iter().any(|other| cross(one, other)));
        let sources: Vec<Culprit> = (1..)
            .zip(kept)
            .filter(|(join, _)| !alone.iter().any(|way| way.contains(join)))
            .map(|(_, place)| Culprit::Member(*place))
            .collect();
        let whole: Vec<Culprit> = (0..self.own.len())
            .filter(|place| inside & (1 << place) != 0)
            .map(Culprit::Member)
            .collect();
        assert!(!crossing.is_empty() || sources == whole, "{self:?}");
        let on_two_ways = (1..)
            .zip(kept)
            .filter(|(join, _)| crossing.iter().any(|way| way.contains(join)))
            .map(|(_, place)| Culprit::Member(*place))
            .collect();
        (sources, on_two_ways)
    }

    fn aside(
        &self,
        place: usize,
        kind: Pair,
        (mut sources, crossing): (Vec<Culprit>, Vec<Culprit>),
        (inside, facts): (u64, &Facts),
    ) -> Aside {
        let spots = self.against(place, inside, kind);
        if self.own[place] != Own::ThisBase && !self.passed_here(place, facts) {
            sources.push(Culprit::Base);
        }
        let (cause, mut touching): (_, Vec<Vec<Culprit>>) = if kind == Pair::Fails {
            let failed = self.tree(self.after(inside, place));
            (Cause::Jobs(self.jobs(&failed)), vec![sources.clone()])
        } else {
            let (before, after) = self.unlisted(place);
            let nobody = [&before, &after].map(|path| path.iter().map(|_| Vec::new()));
            let touching = spots
                .iter()
                .map(|spot| {
                    let mut who = sources.clone();
                    who.retain(|one| self.lists(*one, spot));
                    who
                })
                .chain(nobody.into_iter().flatten())
                .collect();
            let paths = spots.iter().map(|spot| self.reported(spot));
            let paths = before.into_iter().chain(paths).chain(after).collect();
            (Cause::Paths(paths), touching)
        };
        for who in &mut touching {
            if who.len() == 1 && crossing.contains(&who[0]) {
                who.clear();
            }
        }
        let proved = touching.iter().all(|who| who.len() == 1);
        let mut named = if touching.contains(&Vec::new()) {
            sources
        } else {
            touching.concat()
        };
        named.sort();
        named.dedup();
        let mut true_causes: Vec<Culprit> = spots.iter().map(|spot| spot.culprit).collect();
        true_causes.sort();
        true_causes.dedup();
        assert!(
            true_causes.iter().all(|one| named.contains(one)),
            "{self:?}"
        );
        assert!(!proved || true_causes == named, "{self:?}");
        Aside {
            member: self.members[place].branch.clone(),
            cause,
            with: self.with(proved, &named),
        }
    }

    fn with(&self, proved: bool, named: &[Culprit]) -> With {
        let members: Vec<String> = named
            .iter()
            .filter_map(|one| match one {
                Culprit::Member(place) => Some(place.to_string()),
                Culprit::Base => None,
            })
            .collect();
        let members: Vec<&str> = members.iter().map(String::as_str).collect();
        let base = named.contains(&Culprit::Base);
        match (proved, named) {
            (true, [Culprit::Base]) => With::Base,
            (true, [Culprit::Member(place)]) => With::Member(place.to_string()),
            (true, _) => each(&members, base),
            (false, _) => one_of(&members, base),
        }
    }

    fn passed_here(&self, place: usize, facts: &Facts) -> bool {
        let join = Join {
            onto: self.base.tree.clone(),
            member: self.members[place].branch.clone(),
        };
        match facts.joins.get(&join) {
            Some(Joined::Tree(tree)) => {
                facts.checks.get(tree) == Some(&Checked::Passed)
                    || self.members.iter().any(|member| member.tree == *tree)
            }
            Some(Joined::Conflict { .. }) | None => false,
        }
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
    let [here, clear, conflicts, fails, inside, to_base, by_one] = OWN;
    vec![
        vec![here; 4],
        vec![clear; 4],
        vec![here, clear, conflicts, fails],
        vec![clear, conflicts, fails, here],
        vec![conflicts, fails, here, clear],
        vec![fails, here, clear, conflicts],
        vec![inside, here, conflicts, fails],
        vec![clear, inside, fails, conflicts],
        vec![here, to_base, clear, here],
        vec![clear, here, to_base, conflicts],
        vec![here, clear, by_one, here],
        vec![clear, by_one, here, clear],
        vec![here, clear, by_one, fails],
        vec![to_base, here, here, by_one],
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
    let mut worlds: Vec<World> = Vec::new();
    for relation in every(&PAIRS, places.len()) {
        let pairs: BTreeMap<_, _> = places.iter().copied().zip(relation).collect();
        for own in &owns {
            let meet = |first: usize, last: usize| {
                own[last].stays()
                    && (own[first].stays()
                        || own[first] == Own::AlreadyIn && own[last] != Own::ThisBase)
            };
            if pairs
                .iter()
                .any(|((first, last), pair)| *pair != Pair::Clear && !meet(*first, *last))
            {
                continue;
            }
            let conflicts = pairs.values().any(|pair| *pair == Pair::Conflict)
                || own.contains(&Own::OlderBase(Pair::Conflict));
            let turn = worlds.len();
            let shapes = match (conflicts, count) {
                (false, _) => vec![Shape::OneFile],
                (true, 4) => vec![SHAPES[turn % 8], SHAPES[(turn + 3) % 8]],
                (true, _) => SHAPES.to_vec(),
            };
            let one_shape = shapes[turn % shapes.len()];
            let more = (!own.contains(&Own::ThisBase)).then_some((one_shape, true));
            for (shape, base_fails) in shapes.into_iter().map(|one| (one, false)).chain(more) {
                let turn = worlds.len();
                let extra = Extra {
                    one_own_base: (turn / 8 + turn).is_multiple_of(2),
                    long_ids: turn.is_multiple_of(3),
                    base_fails,
                };
                worlds.push(World::new(own.clone(), pairs.clone(), shape, extra));
            }
        }
    }
    worlds
}

fn worlds_that_go_back_and_forth() -> Vec<World> {
    let one_lists_it = [Shape::OnlyTheFirstListsIt, Shape::OnlyTheLastListsIt];
    let shapes = [SHAPES.as_slice(), &one_lists_it].concat();
    let (a, b, c) = (0b1, 0b10, 0b100);
    let ways: [(usize, &[Own]); 7] = [
        (1, &[Own::BackByOne, Own::To(a)]),
        (1, &[Own::BackToBase, Own::To(a), Own::BackToBase]),
        (2, &[Own::BackByOne, Own::To(a | b)]),
        (2, &[Own::AlreadyIn, Own::To(a), Own::To(a | b)]),
        (2, &[Own::To(a), Own::To(a | b), Own::To(a)]),
        (3, &[Own::To(a), Own::To(a | b | c), Own::To(a | b)]),
        (3, &[Own::To(a | b), Own::To(a), Own::To(a | b | c)]),
    ];
    let mut worlds: Vec<World> = Vec::new();
    for (count, way) in ways {
        for real in every(&[Own::ThisBase, Own::OlderBase(Pair::Clear)], count) {
            for late in [None, Some(Own::ThisBase)] {
                for last in &OWN[..4] {
                    let own = [real.as_slice(), way, late.as_slice(), &[*last]].concat();
                    let end = own.len() - 1;
                    let changes: Vec<usize> =
                        (0..end).filter(|place| own[*place].stays()).collect();
                    for pairs in every(&PAIRS, changes.len()) {
                        let pairs: BTreeMap<_, _> = changes
                            .iter()
                            .map(|first| (*first, end))
                            .zip(pairs)
                            .collect();
                        let turn = worlds.len();
                        for shape in [shapes[turn % 10], shapes[(turn / 10 + turn + 3) % 10]] {
                            let turn = worlds.len();
                            let extra = Extra {
                                one_own_base: (turn / 8 + turn).is_multiple_of(2),
                                long_ids: turn.is_multiple_of(3),
                                base_fails: false,
                            };
                            worlds.push(World::new(own.clone(), pairs.clone(), shape, extra));
                        }
                    }
                }
            }
        }
    }
    worlds
}

fn judge(world: &World, known: Known) -> Vec<Answer> {
    let (answers, facts) = world.play(known);
    for (index, answer) in answers.iter().enumerate() {
        assert!(
            !answers[..index].contains(answer),
            "{answer:?} twice in {world:?}"
        );
    }
    let end = world.end(&facts);
    assert_eq!(answers.last(), Some(&end), "{known:?} {world:?}");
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

fn counts(worlds: &[World]) -> [usize; 5] {
    let of = |is: fn(&&World) -> bool| worlds.iter().filter(is).count();
    [
        worlds.len(),
        of(|world| world.keeps_a_hidden_failure()),
        of(|world| world.extra.base_fails),
        of(|world| world.extra.one_own_base),
        of(|world| world.extra.long_ids),
    ]
}

#[test]
fn every_world_of_up_to_three_members_ends_with_the_whole_answer_of_its_story() {
    let worlds: Vec<World> = (1..=3).flat_map(worlds_of).collect();
    assert_eq!(counts(&worlds), [19_493, 235, 1_482, 9_746, 6_499]);
    judge_all(&worlds);
}

#[test]
fn worlds_of_four_members_with_mixed_bases_end_with_the_whole_answer_of_their_story() {
    let worlds = worlds_of(4);
    assert_eq!(counts(&worlds), [10_806, 35, 972, 5_403, 3_602]);
    judge_all(&worlds);
}

#[test]
fn worlds_whose_joins_go_back_and_forth_end_with_the_whole_answer_of_their_story() {
    let worlds = worlds_that_go_back_and_forth();
    assert_eq!(counts(&worlds), [17_664, 0, 0, 8_832, 5_888]);
    judge_all(&worlds);
}

/// The trees of a walk, and each change that can start the conflict with the member that made it.
type Walk = (&'static [&'static str], &'static [(usize, &'static str)]);

const WALKS: [Walk; 9] = [
    (&["base", "+a"], &[(0, "+a")]),
    (&["base", "+a", "+a+b"], &[(0, "+a"), (1, "+b")]),
    (
        &["base", "+a", "+a+b", "+a+b+c"],
        &[(0, "+a"), (1, "+b"), (2, "+c")],
    ),
    (
        &["base", "+a", "+a+b", "+a+b+c", "+a+b+c+d"],
        &[(1, "+b"), (3, "+d")],
    ),
    (&["base", "+a", "base", "+c"], &[(2, "+c")]),
    (
        &["base", "+a", "+a+b", "+a", "+a+d"],
        &[(0, "+a"), (3, "+d")],
    ),
    (
        &["base", "+a", "+a+b", "+a+b+c", "+a+b"],
        &[(0, "+a"), (1, "+b")],
    ),
    (
        &["base", "+a", "+a+b", "+a", "+a+b"],
        &[(0, "+a"), (1, "+b")],
    ),
    (
        &["base", "+a", "+a+b", "+a", "+a+b", "+a+b+e"],
        &[(1, "+b"), (4, "+e")],
    ),
];

const RESULTS: [Option<bool>; 3] = [None, Some(false), Some(true)];

const STARTED: [&str; 2] = ["one/x.ts", "two/x.ts"];

/// The two paths in an earlier conflict: the same, their folders, or a path below each.
const EARLIER: [[&str; 2]; 3] = [STARTED, ["one", "two"], ["one/x.ts/y", "two/x.ts/y"]];

/// Each conflict path has one change that starts it and one change that lists it.
fn planted(
    trees: &[&str],
    lists: &[Option<usize>],
    earlier: &[(&str, Vec<&str>, Option<bool>)],
    last_here: bool,
) -> (Vec<(Member, bool)>, Member, Facts) {
    let listed = |by: Option<usize>| -> Vec<&str> {
        let paths = STARTED.into_iter().zip(lists);
        paths
            .filter(|(_, one)| **one == by)
            .map(|(path, _)| path)
            .collect()
    };
    let letters = ["a", "b", "c", "d", "e"];
    let kept: Vec<_> = (0..trees.len() - 1)
        .map(|place| (here(letters[place], &listed(Some(place))), true))
        .collect();
    let last = if last_here {
        here("last", &STARTED)
    } else {
        member("last", &STARTED)
    };
    let mut made = facts(
        &[(trees[trees.len() - 1], "last", conflict(&STARTED))],
        &[(trees[trees.len() - 1], Checked::Passed)],
    );
    made.moves = moves(&[listed(None), vec!["moved.ts"]].concat());
    for (place, step) in trees.windows(2).enumerate() {
        made.joins
            .insert(onto(step[0], letters[place]), tree(step[1]));
    }
    for (at, paths, passes) in earlier {
        if !paths.is_empty() {
            made.joins.insert(onto(at, "last"), conflict(paths));
            continue;
        }
        let joined = format!("{at}+last");
        made.joins.insert(onto(at, "last"), tree(&joined));
        let result = |passes| {
            if passes {
                Checked::Passed
            } else {
                failed(&["types"])
            }
        };
        made.checks
            .extend(passes.map(|passes| (id(&joined), result(passes))));
    }
    (kept, last, made)
}

#[test]
fn a_walk_with_each_clean_join_known_names_the_change_that_starts_the_conflict() {
    let (mut worlds, mut wrong) = (0, Vec::new());
    for (trees, starts) in WALKS {
        for (starter, change) in starts {
            let mut clean = trees.to_vec();
            clean.retain(|one| !one.contains(change));
            clean.sort_unstable();
            clean.dedup();
            let mut listers = vec![None];
            listers.extend((0..=*starter).map(Some));
            for lists in every(&listers, 2) {
                for results in every(&RESULTS, clean.len()) {
                    let clean: Vec<_> = clean.iter().copied().zip(results).collect();
                    let against = clean.contains(&("base", Some(false))) || lists.contains(&None);
                    let earlier: Vec<_> = clean
                        .iter()
                        .map(|(at, passes)| (*at, Vec::new(), *passes))
                        .collect();
                    for last_here in [false, true] {
                        if last_here && against {
                            continue;
                        }
                        worlds += 1;
                        let (kept, last, made) = planted(trees, &lists, &earlier, last_here);
                        let cause = &kept[*starter].0.branch.name;
                        let got = named(&kept, &last, &made);
                        let holds = got.as_ref().is_some_and(|with| {
                            let (proved, names, base) = causes(with);
                            names.contains(cause) && (!proved || names.len() == 1 && !base)
                        });
                        if !holds {
                            wrong.push(format!("{trees:?} {cause} {lists:?} {clean:?}: {got:?}"));
                        }
                    }
                }
            }
        }
    }
    assert_eq!(worlds, 6_780);
    let first = &wrong[..wrong.len().min(5)];
    assert!(wrong.is_empty(), "{} worlds: {first:#?}", wrong.len());
}

#[test]
fn a_walk_with_each_earlier_join_known_names_the_change_that_starts_each_path() {
    let (mut worlds, mut wrong) = (0, Vec::new());
    for (trees, starts) in WALKS {
        let members = trees.len() - 1;
        let mut listers = vec![None];
        listers.extend((0..members).map(Some));
        for start in every(starts, 2) {
            let results = every(&listers, 2)
                .into_iter()
                .flat_map(|lists| RESULTS.map(|passes| (lists.clone(), passes)));
            for ((lists, passes), in_conflict) in
                results.flat_map(|one| EARLIER.map(|paths| (one.clone(), paths)))
            {
                let earlier: Vec<_> = trees[..members]
                    .iter()
                    .map(|at| {
                        let paths = in_conflict.into_iter().zip(&start);
                        let paths = paths.filter(|(_, (_, change))| at.contains(change));
                        (*at, paths.map(|(path, _)| path).collect(), passes)
                    })
                    .collect();
                for last_here in [false, true] {
                    if last_here && (passes == Some(false) || lists.contains(&None)) {
                        continue;
                    }
                    worlds += 1;
                    let (kept, last, made) = planted(trees, &lists, &earlier, last_here);
                    let mut starters = vec![start[0].0, start[1].0];
                    starters.sort_unstable();
                    starters.dedup();
                    let starters: Vec<&String> = starters
                        .iter()
                        .map(|place| &kept[*place].0.branch.name)
                        .collect();
                    let got = named(&kept, &last, &made);
                    let holds = got.as_ref().is_some_and(|with| {
                        let (proved, names, base) = causes(with);
                        starters.iter().all(|one| names.contains(one))
                            && (!proved || names.len() == starters.len() && !base)
                    });
                    if !holds {
                        wrong.push(format!(
                            "{trees:?} {start:?} {lists:?} {passes:?} {in_conflict:?}: {got:?}"
                        ));
                    }
                }
            }
        }
    }
    assert_eq!(worlds, 9_474);
    let first = &wrong[..wrong.len().min(5)];
    assert!(wrong.is_empty(), "{} worlds: {first:#?}", wrong.len());
}

fn checks_asked(count: usize, bad: Option<usize>, base_known: bool) -> usize {
    let mut own = vec![Own::OlderBase(Pair::Clear); count];
    if let Some(bad) = bad {
        own[bad] = Own::OlderBase(Pair::Fails);
    }
    let world = World::new(own, BTreeMap::new(), Shape::OneFile, Extra::default());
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
