use hard_eng::batch::{
    Answer, Base, Branch, Checked, Facts, Fault, Join, Joined, Member, Refusal, Subject, next,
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
