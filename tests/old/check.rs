//! `hard-eng check` asks what a request owes.
use super::{
    FILE, Fine, Repo, Said, WAITS, commit, entries, fs, git, old, plain, put, start, started,
    waits, whole,
};
use std::error::Error;

const CI: &[(&str, &str)] = &[("CI", "true")];
const REFUSED: &str = "hard-eng check: refused by the old findings. Each job of the check passed";

fn check(repo: &Repo, base: &str, env: &[(&str, &str)]) -> Result<Said, Box<dyn Error>> {
    let records = hard_eng::git::path_text(&repo.records)?.to_owned();
    start(repo, &["check", "--base", base, "--records", &records], env)
}

/// More lines than a small change has, with no finding.
fn work(repo: &Repo) -> Fine {
    put(
        repo,
        "src/steps.py",
        &(0..30)
            .map(|step| format!("print({step})\n"))
            .collect::<String>(),
    )
}

#[test]
fn a_request_that_clears_too_little_is_refused_on_the_host_and_one_that_clears_enough_is_not()
-> Fine {
    let repo = plain("check-owed")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    work(&repo)?;
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.has(REFUSED), "{}", said.text);
    assert!(
        said.has("This request must clear 2 findings"),
        "{}",
        said.text
    );
    assert!(!said.holds("hard-eng check: pass"), "{}", said.text);

    put(&repo, "tests/pages.py", &waits(1..=18))?;
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(1), "not counted: {}", said.text);
    assert!(said.holds("Next step: hard-eng old count"), "{}", said.text);
    assert_eq!(old(&repo, &["count", "--base", &base])?.code, Some(0));
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    assert!(
        said.has("old findings: This request must clear 0 findings"),
        "{}",
        said.text
    );
    Ok(())
}

#[test]
fn another_machine_starts_no_whole_run_and_uses_a_stored_one() -> Fine {
    let repo = plain("check-local")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    work(&repo)?;
    let here = &[("CI", "")];
    let said = check(&repo, &base, here)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    assert!(
        said.holds("old findings: it is not known here what this request must clear"),
        "{}",
        said.text
    );
    whole(&repo)?;
    let said = check(&repo, &base, here)?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.has(REFUSED), "{}", said.text);
    Ok(())
}

#[test]
fn another_machine_refuses_what_the_files_alone_show_without_a_whole_run() -> Fine {
    let repo = plain("check-files")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    put(&repo, "src/steps.py", "print(1)\n")?;
    let base = started(&repo)?;
    let here = &[("CI", "")];
    put(&repo, "src/steps.py", "print(2)\n")?;
    let said = check(&repo, &base, here)?;
    assert_eq!(said.code, Some(0), "a small change: {}", said.text);

    work(&repo)?;
    let said = check(&repo, &base, here)?;
    assert_eq!(said.code, Some(0), "unchanged: {}", said.text);
    assert!(said.holds("Unless none is left"), "{}", said.text);
    let step = format!("Next step: hard-eng old count --base {base}");
    assert!(said.holds(&step), "{}", said.text);

    put(&repo, "tests/pages.py", &waits([]))?;
    let said = check(&repo, &base, here)?;
    assert_eq!(said.code, Some(0), "no finding is left: {}", said.text);
    put(&repo, "tests/pages.py", &waits(1..=20))?;

    assert_eq!(old(&repo, &["count", "--base", &base])?.code, Some(0));
    let said = check(&repo, &base, here)?;
    assert_eq!(said.code, Some(0), "counted: {}", said.text);
    assert!(said.holds("it is not known here"), "{}", said.text);
    assert!(!said.holds("Unless none is left"), "{}", said.text);

    put(&repo, FILE, &entries(&[(WAITS, 19, 0)]))?;
    let said = check(&repo, &base, here)?;
    assert_eq!(said.code, Some(0), "a lowered count: {}", said.text);
    assert!(said.holds("Unless none is left"), "{}", said.text);

    put(&repo, FILE, &entries(&[(WAITS, 20, 1)]))?;
    let counted = commit(&repo)?;
    put(&repo, FILE, &entries(&[(WAITS, 20, 0)]))?;
    let said = check(&repo, counted.trim(), here)?;
    assert_eq!(said.code, Some(1), "a count taken back: {}", said.text);
    assert!(said.has(REFUSED), "{}", said.text);
    assert!(
        said.holds("is not that of the base commit"),
        "{}",
        said.text
    );
    assert!(!said.holds("the first count is"), "{}", said.text);

    put(&repo, FILE, &entries(&[(WAITS, 21, 1)]))?;
    let said = check(&repo, &base, here)?;
    assert_eq!(said.code, Some(1), "a higher first count: {}", said.text);
    let told = format!("{WAITS}: the first count is 21, and that of the base commit is 20");
    assert!(said.has(&told), "{}", said.text);
    Ok(())
}

#[test]
fn a_small_change_owes_nothing_and_a_project_with_no_first_counts_is_not_asked() -> Fine {
    let repo = plain("check-small")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    put(&repo, "src/steps.py", "print(1)\n")?;
    let before = commit(&repo)?;
    work(&repo)?;
    let said = check(&repo, &before, CI)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    assert!(!said.holds("old finding"), "{}", said.text);

    put(&repo, "src/steps.py", "print(1)\n")?;
    let base = started(&repo)?;
    put(&repo, "src/steps.py", "print(2)\n")?;
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let line = "old findings: A request of the kind small owes nothing.";
    assert!(said.holds(line), "{}", said.text);
    put(&repo, FILE, &entries(&[(WAITS, 99, 0)]))?;
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(1), "raised by hand: {}", said.text);
    Ok(())
}

#[test]
fn the_host_counts_the_base_commit_itself_for_a_request_that_brings_the_first_counts() -> Fine {
    let repo = plain("check-brings")?;
    put(&repo, "tests/pages.py", &waits(1..=10))?;
    let base = commit(&repo)?;
    for (first, code) in [(10, 0), (11, 1)] {
        put(&repo, FILE, &entries(&[(WAITS, first, 0)]))?;
        fs::remove_dir_all(repo.xdg.join("hard-eng/store")).or_else(|error| {
            match error.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(error),
            }
        })?;
        let said = check(&repo, &base, CI)?;
        assert_eq!(said.code, Some(code), "{first}: {}", said.text);
        assert!(!said.holds("not known"), "{}", said.text);
    }
    Ok(())
}

#[test]
fn an_urgent_repair_waits_for_no_old_finding_and_a_large_change_owes_under_each_name() -> Fine {
    let repo = plain("check-hotfix")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    let named = |branch| {
        let request = [
            ("CI_PIPELINE_SOURCE", "merge_request_event"),
            ("CI_MERGE_REQUEST_SOURCE_BRANCH_NAME", branch),
        ];
        [&PUSH[1..], &request].concat()
    };
    work(&repo)?;
    let said = check(&repo, &base, &named("hotfix/pay"))?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let said = check(&repo, &base, &named("fix/hotfix/pay"))?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    // On the machine of a person the checked-out branch has the name.
    git(&repo.root, &["switch", "-q", "-c", "hotfix/pay"])?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let kind = "the kind is hotfix, because the branch is hotfix/pay and the change is small enough for one (1 files, 30 lines)";
    assert!(said.has(kind), "{}", said.text);

    let six = |lines: usize| {
        let more = (1..6).map(|number| (format!("src/part{number}.py"), 1));
        more.chain([("src/steps.py".to_owned(), lines)])
    };
    for (extra, lines, code) in [(None, 195, 0), (None, 196, 1), (Some("src/last.py"), 1, 1)] {
        for (file, lines) in six(lines).chain(extra.map(|file| (file.to_owned(), 1))) {
            let text: String = (0..lines).map(|line| format!("print({line})\n")).collect();
            put(&repo, &file, &text)?;
        }
        let said = check(&repo, &base, &named("hotfix/pay"))?;
        assert_eq!(said.code, Some(code), "{extra:?} {lines}: {}", said.text);
        let is_told = said.holds("So it owes as each other request");
        assert_eq!(is_told, code == 1, "{}", said.text);
    }
    Ok(())
}

/// The counts are no work of the change, so they do not turn a small one into one that owes.
#[test]
fn a_small_change_is_not_counted_and_one_that_counted_itself_still_owes_nothing() -> Fine {
    let repo = plain("check-small-count")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    put(&repo, "src/steps.py", "print(1)\n")?;
    let base = started(&repo)?;
    let counts = fs::read_to_string(repo.root.join(FILE))?;
    put(&repo, "src/steps.py", "print(2)\n")?;
    let said = old(&repo, &["count", "--base", &base])?;
    assert!(
        said.code == Some(0) && said.holds("so it is not counted"),
        "{}",
        said.text
    );
    assert_eq!(fs::read_to_string(repo.root.join(FILE))?, counts);
    for (count, code) in [(1, 0), (2, 1)] {
        put(&repo, FILE, &entries(&[(WAITS, 20, count)]))?;
        whole(&repo)?;
        let said = check(&repo, &base, CI)?;
        assert_eq!(said.code, Some(code), "counted {count}: {}", said.text);
    }
    // `check` names this command for a file that is not that of the base commit.
    for other in [None, Some(entries(&[(WAITS, 25, 0)]))] {
        match &other {
            Some(other) => put(&repo, FILE, other)?,
            None => fs::remove_file(repo.root.join(FILE))?,
        }
        let said = check(&repo, &base, CI)?;
        assert_eq!(said.code, Some(1), "{other:?}: {}", said.text);
        assert!(said.holds("hard-eng old count --base"), "{}", said.text);
        let said = old(&repo, &["count", "--base", &base])?;
        assert!(
            said.has("Next step: commit hard-eng.old.json"),
            "{}",
            said.text
        );
        assert_eq!(fs::read_to_string(repo.root.join(FILE))?, counts);
        let said = check(&repo, &base, CI)?;
        assert_eq!(said.code, Some(0), "{other:?}: {}", said.text);
    }
    work(&repo)?;
    put(&repo, FILE, &entries(&[(WAITS, 20, 1)]))?;
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(1), "no small change: {}", said.text);
    Ok(())
}

const PUSH: &[(&str, &str)] = &[
    ("CI_PIPELINE_SOURCE", "push"),
    ("CI", "true"),
    ("GITLAB_CI", "true"),
    ("CI_PROJECT_PATH", "group/project"),
    ("CI_PIPELINE_ID", "1"),
    ("CI_JOB_ID", "2"),
    ("CI_JOB_NAME", "check"),
    ("CI_COMMIT_SHA", "0123456789012345678901234567890123456789"),
];
const ONLY_REQUESTS: &str =
    "old findings: only a request that is not merged yet is asked to clear some";

fn write_count(repo: &Repo, first: usize, counted: u64) -> Result<String, Box<dyn Error>> {
    put(repo, "tests/pages.py", &waits(first..=20))?;
    put(repo, FILE, &entries(&[(WAITS, 20, counted)]))?;
    commit(repo)
}

#[test]
fn a_merge_is_not_refused_for_two_requests_that_paid_side_by_side() -> Fine {
    let repo = plain("check-side")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    started(&repo)?;
    // The first of the two, and then the state with both: Git joins the two equal counts.
    let first = write_count(&repo, 3, 1)?;
    write_count(&repo, 5, 1)?;
    work(&repo)?;
    let queue = [&PUSH[1..], &[("CI_PIPELINE_SOURCE", "merge_request_event")]].concat();
    let train = [
        &queue[..],
        &[("CI_MERGE_REQUEST_EVENT_TYPE", "merge_train")],
    ]
    .concat();
    for env in [PUSH, &train] {
        let said = check(&repo, &first, env)?;
        assert_eq!(said.code, Some(0), "{env:?}: {}", said.text);
        assert!(said.holds(ONLY_REQUESTS), "{}", said.text);
    }
    // A request can still count itself.
    let said = check(&repo, &first, &queue)?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.holds("Next step: hard-eng old count"), "{}", said.text);
    Ok(())
}

#[test]
fn a_release_with_several_requests_owes_what_they_owed_together() -> Fine {
    let repo = plain("check-release")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    work(&repo)?;
    for (first, code) in [(7, 0), (6, 1)] {
        write_count(&repo, first, 3)?;
        let said = check(&repo, &base, CI)?;
        assert_eq!(said.code, Some(code), "{first}: {}", said.text);
        assert!(
            !said.holds("is not that of the base commit"),
            "{}",
            said.text
        );
    }
    Ok(())
}

/// Without a run over the present files nobody knows if a lower count holds, so the host makes one.
#[test]
fn the_host_runs_over_the_present_files_for_a_first_count_that_a_small_change_lowers() -> Fine {
    let repo = plain("check-lowered")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    put(&repo, "src/steps.py", "print(1)\n")?;
    started(&repo)?;
    put(&repo, FILE, &entries(&[(WAITS, 25, 0)]))?;
    let base = commit(&repo)?;
    // A changed line makes the request a small one, which owes nothing.
    put(&repo, "src/steps.py", "print(2)\n")?;
    for (first, code) in [(20, 0), (19, 1)] {
        put(&repo, FILE, &entries(&[(WAITS, first, 0)]))?;
        let said = check(&repo, &base, CI)?;
        assert_eq!(said.code, Some(code), "{first}: {}", said.text);
    }
    Ok(())
}

/// Two requests are merged into a branch, and that branch is released into the one it started from.
#[test]
fn a_release_of_two_merged_requests_takes_an_entry_at_zero_that_the_other_branch_lacks() -> Fine {
    const OTHER: &str = "a rule";
    let repo = plain("check-release-pair")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    started(&repo)?;
    git(&repo.root, &["branch", "-M", "main"])?;
    git(&repo.root, &["switch", "-q", "-c", "develop"])?;
    for (request, first, counted) in [("one", 3, 0), ("two", 5, 1)] {
        git(&repo.root, &["switch", "-q", "-c", request])?;
        put(&repo, "tests/pages.py", &waits(first..=20))?;
        let steps = (0..30).map(|step| format!("print(\"{request} {step}\")\n"));
        put(&repo, "src/more.py", &steps.collect::<String>())?;
        put(
            &repo,
            FILE,
            &entries(&[(OTHER, 0, 0), (WAITS, 20, counted)]),
        )?;
        whole(&repo)?;
        let said = old(&repo, &["count", "--base", "develop"])?;
        assert_eq!(said.code, Some(0), "{request}: {}", said.text);
        commit(&repo)?;
        git(&repo.root, &["switch", "-q", "develop"])?;
        git(
            &repo.root,
            &["merge", "-q", "--no-ff", "--no-edit", request],
        )?;
    }
    let merges = git(
        &repo.root,
        &["rev-list", "--merges", "--count", "main..develop"],
    )?;
    assert_eq!(merges, "2");
    // The second request finds the entry in its base, so it counts for it too.
    let held = entries(&[(OTHER, 0, 1), (WAITS, 20, 2)]);
    assert_eq!(fs::read_to_string(repo.root.join(FILE))?, held);
    whole(&repo)?;
    let said = old(&repo, &["--base", "main"])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    assert!(
        said.has("This request must clear 0 findings"),
        "{}",
        said.text
    );
    let said = check(&repo, "main", CI)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    Ok(())
}

/// The first counts come on the default branch, go into the branch that joins the requests, are
/// counted there two times and come back.
#[test]
fn the_first_counts_go_over_an_integration_branch_and_back() -> Fine {
    let repo = plain("check-integration")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let start = commit(&repo)?;
    let main = started(&repo)?;
    git(&repo.root, &["switch", "-q", "-c", "next", &start])?;
    work(&repo)?;
    commit(&repo)?;
    git(&repo.root, &["merge", "-q", "--no-edit", &main])?;
    let mut base = git(&repo.root, &["rev-parse", "HEAD"])?;
    for (request, first) in [("one", 3), ("two", 5)] {
        git(&repo.root, &["switch", "-q", "-c", request])?;
        put(&repo, "tests/pages.py", &waits(first..=20))?;
        let steps = (0..30).map(|step| format!("print(\"{request} {step}\")\n"));
        put(&repo, "src/more.py", &steps.collect::<String>())?;
        whole(&repo)?;
        let said = old(&repo, &["count", "--base", &base])?;
        assert_eq!(said.code, Some(0), "{request}: {}", said.text);
        base = commit(&repo)?;
        let said = check(&repo, &format!("{base}~1"), CI)?;
        assert_eq!(said.code, Some(0), "{request}: {}", said.text);
    }
    let counts = fs::read_to_string(repo.root.join(FILE))?;
    assert_eq!(counts, entries(&[(WAITS, 20, 2)]));
    let said = check(&repo, &main, CI)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    Ok(())
}

/// The branch of a release took on the old findings, and its base has no first counts yet.
#[test]
fn a_release_that_brings_first_counts_with_counted_requests_holds_when_they_paid() -> Fine {
    let repo = plain("check-release-first")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = commit(&repo)?;
    work(&repo)?;
    for (first, code) in [(5, 0), (4, 1)] {
        write_count(&repo, first, 2)?;
        let said = check(&repo, &base, CI)?;
        assert_eq!(said.code, Some(code), "{first}: {}", said.text);
    }
    Ok(())
}

#[test]
fn a_project_with_no_old_finding_left_can_delete_the_file_and_counts_no_more() -> Fine {
    let repo = plain("check-over")?;
    put(&repo, "tests/pages.py", &waits(1..=2))?;
    let base = started(&repo)?;
    fs::remove_file(repo.root.join(FILE))?;
    put(&repo, "tests/pages.py", &waits(1..=1))?;
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(1), "one is left: {}", said.text);
    put(&repo, "tests/pages.py", &waits([]))?;
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(0), "{}", said.text);

    put(&repo, FILE, &entries(&[(WAITS, 2, 10)]))?;
    let base = commit(&repo)?;
    work(&repo)?;
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let told = "old findings: No old finding is left, so hard-eng.old.json can be deleted";
    assert!(said.has(told), "{}", said.text);
    Ok(())
}

#[test]
fn a_request_owes_only_in_the_projects_that_it_touches() -> Fine {
    let mut repo = plain("check-two")?;
    let top = repo.root.clone();
    let mut base = String::new();
    for name in ["one", "two"] {
        repo.root = top.join(name);
        put(&repo, "tests/pages.py", &waits(1..=20))?;
        base = started(&repo)?;
    }
    repo.root = top.join("one");
    work(&repo)?;
    for (name, code) in [("one", 1), ("two", 0)] {
        repo.root = top.join(name);
        let said = check(&repo, &base, CI)?;
        assert_eq!(said.code, Some(code), "{name}: {}", said.text);
    }
    Ok(())
}

#[test]
fn a_request_that_only_moves_the_pin_of_an_action_owes_nothing() -> Fine {
    const FLOW: &str = ".github/workflows/night.yml";
    let flow = |digit: &str, tag: &str, step: &str| {
        let commit = digit.repeat(40);
        format!(
            "name: night\non: workflow_dispatch\npermissions: {{}}\njobs:\n  one:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps:\n      - uses: actions/checkout@{commit} # {tag}\n        with:\n          persist-credentials: false\n      - run: {step}\n"
        )
    };
    let repo = plain("check-action")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    put(&repo, FLOW, &flow("a", "v4.0.0", "true"))?;
    let base = started(&repo)?;
    let kind = |content: String| -> Result<Said, Box<dyn Error>> {
        put(&repo, FLOW, &content)?;
        old(&repo, &["--base", &base])
    };
    let said = kind(flow("b", "v4.1.0", "true"))?;
    assert!(
        said.holds("kind version-only owes nothing"),
        "{}",
        said.text
    );
    let good = flow("b", "v4.1.0", "true");
    for other in [
        flow("b", "v4.1.0", "false"),
        flow("b", "v4.0.0", "true"),
        flow("a", "v4.1.0", "true"),
        flow("b", "v3.9.0", "true"),
        flow("b", "v4.1.0-beta.1", "true"),
        flow("a", "v4.0.0", "false"),
        good.replace("actions/checkout@", "someone/checkout@"),
        good.replace("actions/checkout@", "actions/checkout/more@"),
    ] {
        let said = kind(other)?;
        assert!(!said.holds("version-only"), "{}", said.text);
    }
    Ok(())
}

#[test]
fn a_small_change_on_a_branch_that_is_behind_the_first_counts_is_not_asked() -> Fine {
    let repo = plain("check-behind")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    put(&repo, "README.md", "one\n")?;
    let before = commit(&repo)?;
    let base = started(&repo)?;
    super::super::ws::git(&repo.root, &["switch", "-qc", "behind", &before])?;
    put(&repo, "README.md", "two\n")?;
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    work(&repo)?;
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.holds("came with a later commit"), "{}", said.text);
    Ok(())
}

#[test]
fn a_finding_of_a_rule_with_no_first_count_is_left_to_the_jobs() -> Fine {
    let repo = plain("check-no-first")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    put(&repo, "tests/test_1.sh", "#!/bin/sh\nexit 0\n")?;
    put(&repo, FILE, &entries(&[(WAITS, 20, 0)]))?;
    let base = commit(&repo)?;
    work(&repo)?;
    write_count(&repo, 3, 1)?;
    assert!(
        whole(&repo)?.holds(super::SHELL),
        "the other finding is there"
    );
    let said = check(&repo, &base, CI)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    Ok(())
}
