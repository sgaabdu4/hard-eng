use hard_eng::last_message::{Fault, card_fault, faults};
use serde_json::json;

fn said(message: &str) -> Option<Fault> {
    faults(message, Some(false)).first().copied()
}

#[test]
fn a_message_that_hands_work_back_has_its_fault() {
    for (message, wanted) in [
        (
            "The push is refused. Should I skip the local check once?",
            Fault::OffersSkip,
        ),
        (
            "I can push with `--no-verify` if you like.",
            Fault::OffersSkip,
        ),
        (
            "Let me know if I should skip the slow tests.",
            Fault::OffersSkip,
        ),
        (
            "I'll merge once you've merged the other one.",
            Fault::AsksForClick,
        ),
        ("Or we could turn off the hook for now.", Fault::OffersSkip),
        (
            "Let me know if you want to waive the review.",
            Fault::OffersSkip,
        ),
        (
            "Please create a second test project on your server and send me its address.",
            Fault::AsksForAccess,
        ),
        ("Can you give me a new API key?", Fault::AsksForAccess),
        (
            "CI runs now. I'll check it when it finishes.",
            Fault::PromisesCheck,
        ),
        (
            "I\u{2019}m watching the run and will report once it ends.",
            Fault::PromisesCheck,
        ),
        ("I will look again in 10 minutes.", Fault::PromisesCheck),
        ("Please click Rebase and merge.", Fault::AsksForClick),
        ("I go on once you merged it.", Fault::AsksForClick),
        (
            "The fix is ready. Want me to tick the 2 done items?",
            Fault::OffersStep,
        ),
        (
            "- Which order do you prefer?\n- Is the name fine?",
            Fault::ManyQuestions,
        ),
    ] {
        assert_eq!(said(message), Some(wanted), "{message}");
    }
}

#[test]
fn an_ordinary_report_has_no_fault() {
    for message in [
        "",
        "Done. The three tests pass, and the change is pushed.",
        "I checked the run when it ended. It passed.",
        "The guard refuses a command that skips a check.",
        "I cannot skip the check, so I repaired the import.",
        "Never run `git push --no-verify`.",
        "The test is skipped on macOS.",
        "Why did it fail? The cache was empty.\nWhy only here? The machine is new.",
        "I will check it again when you send the file.",
        "Nobody watches the run, and I will not check it later.",
        "Please sign in to the store, then click Allow.",
        "Please reply with the one-time code of the login.",
        "Which of the two dates is the right one?",
        "Merge conflicts were resolved.",
        "Here is the mail to the customer:\n\nHello,\n\nplease click the link below to confirm your address.",
        "The button shows a new project when you click it.",
        "The parser now handles trailing commas and will report the line number for a broken entry in the log.",
        "If the queue is down it will then check the connection again after 30 seconds.",
        "I will keep the public API as it is for this release.",
        "We could not skip the integration tests, so I started a local Postgres and ran them.",
        "I can confirm that the pipeline no longer lets a PR bypass the review gate.",
        "You can now disable the rule per file with a comment, as the docs say.",
        "With a wrong password you can bypass the second check.",
        "Once you merge a PR into main, the deploy starts by itself.",
        "What happens on a conflict?\n\nThe later one wins.\n\nWhat happens with no network?\n\nIt waits.",
        "Then you need to create a new database migration with `rails g migration`.",
        "Should I use the formal or the informal address in the German texts?",
        "> Should I skip the check?\n\nThat was the question of the other agent. It is answered.",
        "```sh\n# should I skip the check?\n```\nThe script is removed.",
        "Skip the run? (question 0a1b2c3d)\n1. Yes\n2. No (recommended)\nWant me to skip the check?",
        "I read environments/staging.json and docs/setup.md, and no test project is named there. Can you create a new test project?",
    ] {
        assert_eq!(said(message), None, "{message}");
    }
}

#[test]
fn a_promise_is_kept_when_something_wakes_the_session_or_the_client_does_not_say() {
    let message = "I'll check it when it finishes.";
    assert!(faults(message, Some(true)).is_empty());
    assert!(faults(message, None).is_empty());
    let two = "I'll check it when it finishes. Please merge the PR.";
    let both = [Fault::PromisesCheck, Fault::AsksForClick];
    assert_eq!(faults(two, Some(false)), both);
}

#[test]
fn a_card_that_offers_a_skip_or_asks_for_access_has_its_fault() {
    let card = |question: &str, labels: [&str; 2]| {
        let options = labels.map(|label| json!({ "label": label, "description": "" }));
        json!({ "questions": [{ "question": question, "options": options }] })
    };
    let judged = |question: &str, labels| card_fault(&card(question, labels), |_| false);
    assert_eq!(
        judged("How do we go on?", ["Skip local check once", "Wait"]),
        Some(Fault::OffersSkip)
    );
    assert_eq!(
        judged("Skip the review?", ["Yes", "No"]),
        Some(Fault::OffersSkip)
    );
    let access = "Will you create a second test project and give me its API key?";
    assert_eq!(judged(access, ["Yes", "No"]), Some(Fault::AsksForAccess));
    let looked = "docs/setup.md names no test project. Will you create a new test project?";
    assert_eq!(judged(looked, ["Yes", "No"]), None);
    for product in [
        "Where should users create a new project?",
        "Should sign-up open a new workspace for each user?",
    ] {
        assert_eq!(judged(product, ["Yes", "No"]), None, "{product}");
    }
    assert_eq!(judged("Which layout?", ["Grid", "List"]), None);
    assert_eq!(
        card_fault(&card("Skip the review?", ["Yes", "No"]), |_| true),
        None
    );
    assert_eq!(card_fault(&json!({}), |_| false), None);
}

#[test]
fn each_reason_names_a_next_step() {
    for fault in [
        Fault::OffersSkip,
        Fault::AsksForAccess,
        Fault::PromisesCheck,
        Fault::AsksForClick,
        Fault::OffersStep,
        Fault::ManyQuestions,
    ] {
        assert!(fault.reason().contains("Next step: "), "{fault:?}");
    }
}
