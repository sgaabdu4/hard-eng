use hard_eng::question_card::card_fault;
use serde_json::json;

#[test]
fn a_card_that_only_names_a_skip_in_quotes_passes() {
    let is_refused = |question: &str| {
        let card = json!({ "questions": [{ "question": question, "options": [] }] });
        card_fault(&card, |_| false).is_some()
    };
    for names in [
        "Which file holds the text on `skip checks`?",
        "Which of `skip checks` and `skip tests` is the older name?",
        "Which file holds `a`` skip the tests`?",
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
        "Skip`the tests?",
        "Which is it, `skip checks with --no-verify`?",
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
fn a_long_question_full_of_lone_signs_is_read_in_time() {
    let question = format!("{}Skip the tests?", "` \"b `` ".repeat(200));
    let card = json!({ "questions": [{ "question": question, "options": [] }] });
    let started = std::time::Instant::now();
    assert!(card_fault(&card, |_| false).is_some());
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
