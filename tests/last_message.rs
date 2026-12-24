use hard_eng::last_message::{card_fault, promises_check};
use serde_json::json;

#[test]
fn a_promise_of_a_later_look_is_found() {
    for message in [
        "CI runs now. I'll check it when it finishes.",
        "I\u{2019}m watching the run and will report once it ends.",
        "I will look again in 10 minutes.",
        "The deploy is running. I'll report back once it's live.",
        "I'll keep watching until the import is done.",
        "I will check the count after the import is complete.",
    ] {
        assert!(promises_check(message), "{message}");
    }
}

#[test]
fn an_ordinary_message_promises_no_check() {
    for message in [
        "",
        "I checked the run when it ended. It passed.",
        "I will check it again when you send the file.",
        "Nobody watches the run, and I will not check it later.",
        "Here is the mail to the customer:\n\nHello,\n\nI'll check back in a few minutes.",
        "The parser now handles trailing commas and will report the line number for a broken entry in the log.",
        "If the queue is down it will then check the connection again after 30 seconds.",
        "I will keep the public API as it is for this release.",
        "Phase 1 moves the tables. We will monitor the lag for a week once phase 2 starts.",
        "In stage 2 I'll monitor both queues until the old one is empty.",
        "I'm watching three risks here: cost, load, and what happens when the token expires.",
        "I'll be happy to look at the other pages when there is time.",
        "The user story: As an admin I'll check the report when a sale ends.",
        "I'm checking in the lock file too, because CI reads it when it installs.",
        "The README now says: \"I'll check the build when it ends\" is not allowed.",
        "> I'll check it when it finishes.\n\nThat was the other agent.",
        "```\nI'll check it when it finishes.\n```\nThe script prints this line.",
        "I'm waiting for the key; the sign-in works once it is there.",
        "I'll report it as a separate issue once the owner agrees.",
        "I will report bugs of the tool once per week, that is the agreed habit.",
        "I will watch for this class of fault in later work.",
        "I'll follow up in a separate PR once this one is live.",
        "I'll look into the end-to-end tests when the refactor is done.",
        "I'll check the other tests when the refactor is done.",
        "I'll report that upstream; it fails only after a full run.",
        "I'll report the timing in seconds from now on.",
        "I'll check that rule; it fails only after a full run.",
        "I'll check the timing in seconds from now on.",
        "Please click Rebase and merge.",
        "Should I also repair the second place?",
    ] {
        assert!(!promises_check(message), "{message}");
    }
}

#[test]
fn a_promise_after_a_code_block_is_found() {
    for message in [
        "````\n```\n````\nI'll check it when it finishes.",
        "~~~~\n~~~\n~~~~\nI'll check it when it finishes.",
        "- - deep\n\n      I'll check it when it finishes.",
        "1. - * deep\n\n         I'll check it when it finishes.",
        "```\nlog\n````\nI'll check it when it finishes.",
        "    ```\nI'll check it when it finishes.",
        "```make``` is the step.\nI'll check it when it finishes.",
        "- The step:\n\n  ```\n  make\n\nI'll check it when it finishes.",
    ] {
        assert!(promises_check(message), "{message}");
    }
}

#[test]
fn a_line_inside_a_code_block_promises_no_check() {
    for message in [
        "````\n```\nI'll check it when it finishes.\n````",
        "````\n```\nmake\n```\nI'll check it when it finishes.\n````",
        "```\n~~~\nI'll check it when it finishes.\n```",
        "~~~\n```\nI'll check it when it finishes.\n~~~",
        "```\n``` sh\nI'll check it when it finishes.\n```",
        "   ```\nI'll check it when it finishes.\n   ```",
        "1. The script prints:\n\n    ```\n    I'll check it when it finishes.\n    ```",
        "- ```\n  I'll check it when it finishes.\n  ```",
        "A block is written so:\n\n    ```\n    I'll check it when it finishes.\n    ```",
        "The script prints:\n\n    I'll check it when it finishes.",
        "```\nI'll check it when it finishes.",
    ] {
        assert!(!promises_check(message), "{message}");
    }
}

#[test]
fn a_sign_with_no_partner_hides_no_promise() {
    for message in [
        "The screen is 5\" wide. I'll check it when it finishes.",
        "The sign ` opens it. I'll check it when it finishes.",
        "The \" sign is read. I'll check it when it finishes.",
        "Add one \"(\" and `\"` to it. I'll check it when it finishes.",
        "- `open\n- I'll check it when it finishes.\n- `open",
        "1. He said \"yes\n2. I'll check it when it finishes.\n3. the end\"",
    ] {
        assert!(promises_check(message), "{message}");
    }
}

#[test]
fn a_named_promise_is_no_promise_beside_a_lone_sign() {
    for message in [
        "On a 5\" screen the rule refuses \"I will check again when the run ends\".",
        "The rule for `\"` also covers \"I will check again when the run ends\".",
        "The rule covers ``a ` sign`` and `I will check again when the run ends`.",
        "He wrote \"Thanks.\nI'll check it when it ends.\nBye\" and left.",
        "The mail said \u{201c}I'll check it when it ends.\u{201d}",
    ] {
        assert!(!promises_check(message), "{message}");
    }
}

#[test]
fn a_card_that_only_names_a_skip_in_quotes_passes() {
    let is_refused = |question: &str| {
        let card = json!({ "questions": [{ "question": question, "options": [] }] });
        card_fault(&card, |_| false).is_some()
    };
    for names in [
        "Which file holds the text on `skip checks`?",
        "Which of `skip checks` and `skip tests` is the older name?",
    ] {
        assert!(!is_refused(names), "{names}");
    }
    for offers in [
        "Skip the review?",
        "Skip the `e2e` tests?",
        "Should I `disable` the lint rule?",
        "May I commit with `--no-verify`?",
        "`Skip the tests`",
        "Should I \"skip the tests\"?",
        "On the 5\" screen: skip the \"slow\" tests?",
    ] {
        assert!(is_refused(offers), "{offers}");
    }
}

#[test]
fn an_option_whose_description_starts_with_a_skip_is_refused() {
    let is_refused = |description: &str| {
        let option = json!({ "label": "Push now", "description": description });
        let card =
            json!({ "questions": [{ "question": "How do we go on?", "options": [option] }] });
        card_fault(&card, |_| false).is_some()
    };
    for offers in [
        "Skip the local push check once",
        "The push goes out at once. Skip the review this time.",
        "Uses `git push --no-verify`.",
    ] {
        assert!(is_refused(offers), "{offers}");
    }
    for other in [
        "Runs each check first; no option here can skip the tests.",
        "Adds a button to skip the intro.",
        "",
    ] {
        assert!(!is_refused(other), "{other}");
    }
}

#[test]
fn a_long_message_full_of_lone_signs_is_read_in_time() {
    let message = format!(
        "{}{}\nI'll check it when it finishes.",
        "the \"a ".repeat(40_000),
        "` \"b `` ".repeat(200)
    );
    let started = std::time::Instant::now();
    assert!(promises_check(&message));
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}

#[test]
fn a_card_that_offers_a_skip_is_refused_unless_its_question_is_stored() {
    let card = |question: &str, labels: [&str; 2]| {
        let options = labels.map(|label| json!({ "label": label, "description": "" }));
        json!({ "questions": [{ "question": question, "options": options }] })
    };
    let is_refused = |question: &str, labels| {
        let fault = card_fault(&card(question, labels), |_| false);
        fault.is_some_and(|reason| reason.contains("Next step: "))
    };
    assert!(is_refused(
        "How do we go on?",
        ["Skip local check once", "Wait"]
    ));
    assert!(is_refused("Skip the review?", ["Yes", "No"]));
    for other in [
        "Where should users create a new project?",
        "Will you create a new test project?",
        "Which layout?",
    ] {
        assert!(!is_refused(other, ["Grid", "List"]), "{other}");
    }
    assert_eq!(
        card_fault(&card("Skip the review?", ["Yes", "No"]), |_| true),
        None
    );
    assert_eq!(card_fault(&json!({}), |_| false), None);
}
