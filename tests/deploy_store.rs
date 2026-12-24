use hard_eng::deploy_start::{self, BY_BRANCH, BY_REQUEST, Judged, Project};
use std::collections::BTreeMap;

const FILE: &str = "codemagic.yaml";
const APPLE: &str =
    "      app_store_connect:\n        auth: integration\n        submit_to_app_store: true\n";
const MAIN: &str = "      events: [push]\n      branch_patterns:\n        - pattern: main\n";

fn judged_in(text: &str, base_branch: Option<&str>) -> Judged {
    let texts = BTreeMap::from([(FILE.to_owned(), text.to_owned())]);
    deploy_start::judge(&Project {
        texts: &texts,
        base_branch,
    })
}

fn build(triggering: &str, publishing: &str) -> String {
    format!(
        "workflows:\n  ship:\n    name: Ship\n    triggering:\n{triggering}    scripts:\n      - flutter build ipa\n    publishing:\n{publishing}"
    )
}

/// The kinds of run that are refused, and those that are not known with a `?` before them.
fn ways(judged: &Judged) -> Vec<String> {
    assert!(judged.unread.is_empty(), "{:?}", judged.unread);
    let refused = judged.refused.iter().map(|found| {
        let is_branch = found.by.starts_with("a push");
        assert_eq!(found.rule, if is_branch { BY_BRANCH } else { BY_REQUEST });
        assert_eq!((found.job.as_str(), found.line), ("ship", 2));
        found.by.clone()
    });
    let unknown = judged.unknown.iter().map(|found| format!("? {}", found.by));
    refused.chain(unknown).collect()
}

fn patterns(event: &str, all: &[(&str, &str)]) -> String {
    let all: String = all
        .iter()
        .map(|(pattern, more)| format!("        - pattern: '{pattern}'\n{more}"))
        .collect();
    format!("      events: [{event}]\n      branch_patterns:\n{all}")
}

const OUT: &str = "          include: false\n";
const TARGET: &str = "          source: false\n";
const SOURCE: &str = "          source: true\n";

#[test]
fn a_store_release_starts_only_from_the_release_branch() {
    let push = |all| patterns("push", all);
    let request = |all| patterns("pull_request", all);
    let any = "a push to any branch";
    for (triggering, wanted) in [
        (MAIN.to_owned(), vec![]),
        (push(&[("{main,release}", "")]), vec![]),
        (push(&[("*", ""), ("*", OUT), ("main", "")]), vec![]),
        (push(&[("develop", "")]), vec!["a push to `develop`"]),
        (push(&[("*", "")]), vec![any]),
        ("      events: [push]\n".to_owned(), vec![any]),
        ("      events:\n        - push\n".to_owned(), vec![any]),
        (push(&[("feature/*", "")]), vec!["a push to `feature/x`"]),
        (push(&[("*", ""), ("develop", OUT)]), vec![any]),
        (
            push(&[("@(main|develop)", "")]),
            vec!["a push to `develop`"],
        ),
        (
            push(&[("v+([0-9]).+([0-9])", "")]),
            vec!["a push to `v1.1`"],
        ),
        (
            push(&[("[[:alpha:]]*", "")]),
            vec!["? a push to any branch"],
        ),
        (push(&[("!(main)", "")]), vec!["? a push to any branch"]),
        (push(&[("develop", OUT)]), vec!["? a push to any branch"]),
        (
            "      events: [pull_request]\n".to_owned(),
            vec!["a pull request"],
        ),
        (
            "      events: [pull_request_labeled]\n".to_owned(),
            vec!["a pull request"],
        ),
        (request(&[("main", TARGET)]), vec!["a pull request"]),
        (request(&[("develop", SOURCE)]), vec!["a pull request"]),
        (request(&[("main", SOURCE)]), vec![]),
        ("      events: [tag]\n".to_owned(), vec![]),
        ("      events: []\n".to_owned(), vec![]),
        (
            "      events: [other]\n".to_owned(),
            vec!["? the event `other`"],
        ),
    ] {
        let text = build(&triggering, APPLE);
        assert_eq!(ways(&judged_in(&text, Some("develop"))), wanted, "{text}");
    }
    let by_hand = "workflows:\n  ship:\n    publishing:\n      app_store_connect:\n        submit_to_app_store: true\n";
    assert_eq!(ways(&judged_in(by_hand, Some("develop"))), [""; 0]);
}

#[test]
fn a_test_track_is_no_release_and_an_unknown_track_gives_a_line() {
    let play = |more: &str| format!("      google_play:\n        credentials: $KEY\n{more}");
    let develop = patterns("push", &[("develop", "")]);
    let refused = vec!["a push to `develop`"];
    let unknown = vec!["? a push to `develop`"];
    for (publishing, wanted) in [
        (play("        track: production\n"), refused.clone()),
        (play("        track: wear:production\n"), refused.clone()),
        (
            play("        track: alpha\n        release_promotion:\n          track: production\n"),
            refused.clone(),
        ),
        (play("        track: $TRACK\n"), unknown.clone()),
        (play("        track: internal\n"), vec![]),
        (
            play("        track: production\n        submit_as_draft: true\n"),
            vec![],
        ),
        (
            play(
                "        track: beta\n        release_promotion:\n          track: production\n          promote_as_draft: true\n",
            ),
            vec![],
        ),
        (
            APPLE.replace("submit_to_app_store: true", "submit_to_testflight: true"),
            vec![],
        ),
        (APPLE.replace("store: true", "store: $SUBMIT"), unknown),
        (
            "      email:\n        recipients: [a@example.com]\n".to_owned(),
            vec![],
        ),
    ] {
        let text = build(&develop, &publishing);
        assert_eq!(ways(&judged_in(&text, Some("develop"))), wanted, "{text}");
    }
}

#[test]
fn shared_parts_and_a_condition_are_read() {
    let shared = format!(
        "definitions:\n  store: &store\n    app_store_connect:\n      submit_to_app_store: true\nworkflows:\n  test:\n    triggering:\n      events: [push]\n  ship:\n    triggering:\n{MAIN}    publishing: *store\n"
    );
    assert_eq!(ways(&judged_in(&shared, Some("develop"))), [""; 0]);
    let wrong = shared.replace("pattern: main", "pattern: develop");
    let judged = judged_in(&wrong, Some("develop"));
    let found: Vec<_> = judged
        .refused
        .iter()
        .map(|it| (&*it.job, it.line))
        .collect();
    assert_eq!(found, [("ship", 9)], "{wrong}");

    let develop = patterns("push", &[("develop", "")]);
    let guarded = build(&develop, APPLE).replace(
        "    scripts:\n",
        "    when:\n      condition: env.RELEASE == \"yes\"\n    scripts:\n",
    );
    let judged = judged_in(&guarded, Some("develop"));
    assert_eq!(ways(&judged), ["? a push to `develop`"], "{guarded}");
    let changed = guarded.replace(
        "condition: env.RELEASE == \"yes\"",
        "changeset:\n        includes: ['.']",
    );
    let judged = judged_in(&changed, Some("develop"));
    assert_eq!(ways(&judged), ["a push to `develop`"], "{changed}");
}

#[test]
fn a_file_that_holds_no_workflow_that_can_be_read_is_named() {
    for text in ["workflows: [\n", "workflows:\n  - a\n", "- a\n"] {
        let judged = judged_in(text, None);
        assert_eq!(judged.unread.len(), 1, "{text}");
        assert!(judged.refused.is_empty() && judged.unknown.is_empty());
    }
    assert!(judged_in("definitions: {}\n", None).unread.is_empty());
}

/// The host lets this variable win over `track`.
#[test]
fn the_variables_of_the_workflow_give_the_track() {
    let develop = patterns("push", &[("develop", "")]);
    let refused = vec!["a push to `develop`"];
    let unknown = vec!["? a push to `develop`"];
    let live = "        GOOGLE_PLAY_TRACK: production\n";
    let test = "        GOOGLE_PLAY_TRACK: internal\n";
    for (vars, track, wanted) in [
        (live, "        track: internal\n", refused.clone()),
        (live, "        credentials: $KEY\n", refused.clone()),
        (test, "        track: production\n", vec![]),
        (
            "        GOOGLE_PLAY_TRACK: $OTHER\n",
            "        track: internal\n",
            unknown.clone(),
        ),
        ("        T: internal\n", "        track: $T\n", vec![]),
        (
            "        T: production\n",
            "        track: ${T}\n",
            refused.clone(),
        ),
        ("        T: internal\n", "        track: $U\n", unknown),
        (
            test,
            "        track: beta\n        release_promotion:\n          track: production\n",
            refused,
        ),
        (
            live,
            "        track: production\n        submit_as_draft: true\n",
            vec![],
        ),
    ] {
        let text = build(&develop, &format!("      google_play:\n{track}")).replace(
            "    scripts:\n",
            &format!("    environment:\n      vars:\n{vars}    scripts:\n"),
        );
        assert_eq!(ways(&judged_in(&text, Some("develop"))), wanted, "{text}");
    }
}
