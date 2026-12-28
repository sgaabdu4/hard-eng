use hard_eng::screen::{CaptureFacts, Check, Fault, Finding, Print, RequestKind};
use hard_eng::screen_page::{
    Answers, Asked, Audit, AuditParts, Unread, capture, done, is_still, look,
};
use serde_json::{Value, json};

const ORIGIN: &str = "http://127.0.0.1:4100";
const WAY: &str = "body > footer:nth-child(1) > a:nth-child(2)";

fn told(data: &Value) -> String {
    json!({"success": true, "data": data, "error": null}).to_string()
}

fn rule(id: &str, nodes: &[(&str, &str)]) -> Value {
    let nodes: Vec<Value> = nodes
        .iter()
        .map(|(target, words)| json!({"target": [target], "failureSummary": words, "html": "<x>"}))
        .collect();
    json!({"id": id, "nodeCount": nodes.len(), "nodes": nodes, "impact": "serious"})
}

fn report(violations: &[Value], incomplete: &[Value]) -> String {
    counted_report(violations, incomplete, 2)
}

fn counted_report(violations: &[Value], incomplete: &[Value], passes: usize) -> String {
    let counts = json!({"passes": passes, "inapplicable": 0, "violations": violations.len(), "incomplete": 0});
    told(&json!({"violations": violations, "incomplete": incomplete, "counts": counts}))
}

fn page(change: impl Fn(&mut Value)) -> String {
    let mut page = json!({
        "status": 200, "origin": ORIGIN, "path": "/a", "width": 390, "isBlank": false, "isCanvas": false, "look": "d".repeat(64), "shared": ["footer"],
        "parts": {
            "page": {"print": "ownContent", "elements": ["body-1"]},
            "footer": {"print": {"digest": "e".repeat(64)}, "elements": ["a-1", "a-2"]},
        },
        "places": [], "overflow": [], "layout": [], "objects": [], "refused": [],
    });
    change(&mut page);
    told(&json!({"origin": ORIGIN, "result": page.to_string()}))
}

fn console(messages: &[(&str, &str)]) -> String {
    let messages: Vec<Value> = messages
        .iter()
        .map(|(kind, text)| json!({"type": kind, "text": text, "args": []}))
        .collect();
    told(&json!({ "messages": messages }))
}

fn errors(texts: &[&str]) -> String {
    let errors: Vec<Value> = texts
        .iter()
        .map(|text| json!({"text": text, "line": 3}))
        .collect();
    told(&json!({ "errors": errors }))
}

fn requests(all: &[Value]) -> String {
    told(&json!({ "requests": all }))
}

fn read(audit: &str, page: &str, console: &str, errors: &str) -> Result<CaptureFacts, Vec<Unread>> {
    read_as("/a", audit, page, console, errors)
}

fn read_as(
    path: &str,
    audit: &str,
    page: &str,
    console: &str,
    errors: &str,
) -> Result<CaptureFacts, Vec<Unread>> {
    let asked = Asked {
        origin: ORIGIN,
        route: path,
        path,
        state: None,
        width: 390,
        height: 900,
        is_signed: false,
    };
    let answers = Answers {
        page,
        console,
        errors,
        requests: &requests(&[]),
    };
    let audit = Audit::read(audit).map_err(|why| vec![why])?;
    capture(&asked, audit, &answers).map(|capture| capture.facts)
}

fn faults(violations: &[Value], incomplete: &[Value]) -> Result<Vec<Fault>, Vec<Unread>> {
    let count: usize = violations
        .iter()
        .chain(incomplete)
        .filter_map(|rule| rule["nodes"].as_array())
        .map(Vec::len)
        .sum();
    let page = page(|page| {
        page["places"] = json!(vec![
            json!({"part": "footer", "element": "a-1", "way": WAY});
            count
        ]);
    });
    let audit = report(violations, incomplete);
    let facts = read(&audit, &page, &console(&[]), &errors(&[]))?;
    Ok(facts.findings.into_iter().map(|one| one.fault).collect())
}

fn a1() -> String {
    "a-1".into()
}

#[test]
fn the_numbers_of_an_audit_are_read_from_its_words() {
    let contrast = |ratio| Fault::Contrast {
        element: a1(),
        ratio,
    };
    for (words, ratio) in [
        (
            "Fix any of the following:\n  Element has insufficient color contrast of 1.91 (foreground color: #bbbbbb",
            191,
        ),
        (
            "Element has insufficient color contrast of 4.4 (foreground",
            440,
        ),
        (
            "Element has insufficient color contrast of 3 (foreground",
            300,
        ),
        (
            "Element has insufficient color contrast of 4.499 (foreground",
            449,
        ),
        (
            "Element has insufficient color contrast of 2.5:1 with the surrounding text.",
            250,
        ),
    ] {
        let found = faults(&[rule("color-contrast", &[("p", words)])], &[]);
        assert_eq!(found, Ok(vec![contrast(ratio)]), "{words}");
    }
    let size = |pixels| Fault::TouchSize {
        element: a1(),
        pixels,
    };
    let space = |pixels| Fault::TouchSpace {
        element: a1(),
        pixels,
    };
    let near = "Target has insufficient space to its closest neighbors. Safe clickable space has a diameter of 15.4px instead of at least 24px.";
    let small = "Target has insufficient size (41px by 21.5px, should be at least 24px by 24px)";
    let hidden = "Target has insufficient size because it is partially obscured (smallest space is 9px by 30px, should be at least 24px by 24px)";
    for (words, expected) in [
        (format!("{small}\n  {near}"), vec![size(21), space(15)]),
        (small.into(), vec![size(21)]),
        (hidden.into(), vec![size(9)]),
        (near.into(), vec![space(15)]),
    ] {
        let found = faults(&[rule("target-size", &[("a", &words)])], &[]);
        assert_eq!(found, Ok(expected), "{words}");
    }
}

#[test]
fn a_fault_with_no_number_is_not_a_pass() {
    for (id, words) in [
        ("color-contrast", ""),
        (
            "color-contrast",
            "Element has insufficient color contrast of low",
        ),
        ("target-size", "Target is small"),
        ("target-size", "Target has insufficient size (41px)"),
        ("target-size", "Safe clickable space has a diameter of px"),
    ] {
        let found = faults(&[rule(id, &[("a", words)])], &[]);
        assert_eq!(found, Err(vec![Unread::AuditNumber]), "{words}");
    }
}

#[test]
fn a_check_that_the_audit_cannot_decide_is_a_finding() {
    for (id, check) in [
        ("color-contrast", Check::Contrast),
        ("target-size", Check::Touch),
    ] {
        let element = a1();
        assert_eq!(
            faults(&[], &[rule(id, &[("a", "")])]),
            Ok(vec![Fault::Undecided { element, check }])
        );
    }
    assert_eq!(faults(&[], &[]), Ok(vec![]));
}

#[test]
fn an_audit_that_leaves_an_element_out_is_refused() {
    let mut short = rule(
        "target-size",
        &[("a", "Target has insufficient size (4px by 4px")],
    );
    short["nodeCount"] = json!(2);
    assert_eq!(
        Audit::read(&report(&[short], &[])),
        Err(Unread::AuditIsShort)
    );
}

fn part(violations: &[Value]) -> String {
    let answer: Value = serde_json::from_str(&report(violations, &[])).unwrap_or_default();
    json!([{"error": null, "index": 0, "success": true, "result": answer["data"]}]).to_string()
}

fn small(targets: &[&str], count: usize) -> Value {
    let words = "Target has insufficient size (4px by 4px";
    let nodes: Vec<(&str, &str)> = targets.iter().map(|target| (*target, words)).collect();
    let mut rule = rule("target-size", &nodes);
    rule["nodeCount"] = json!(count);
    rule
}

#[test]
fn a_long_list_of_the_audit_is_read_in_parts_and_only_as_a_whole() -> Result<(), Unread> {
    let mut parts = AuditParts::read(&report(&[small(&["a", "b"], 5)], &[]))?;
    let after_b = ":has(:is(b)) ~ *, :is(b) ~ *, :is(b) > *";
    assert_eq!(parts.next_part()?.as_deref(), Some(after_b));
    // An element inside of a listed one can come again.
    parts.add(&part(&[small(&["b", "c"], 4)]))?;
    let after_c = after_b.replace("(b)", "(c)");
    assert_eq!(parts.next_part()?, Some(after_c));
    parts.add(&part(&[small(&["d", "e"], 2)]))?;
    assert_eq!(parts.next_part()?, None);
    let whole = small(&["a", "b", "c", "d", "e"], 5);
    assert_eq!(parts.whole(), Audit::read(&report(&[whole], &[])));

    let begun = || AuditParts::read(&report(&[small(&["a", "b"], 3)], &[]));
    let nothing =
        r#"[{"error":"No element matches selector: x","index":0,"result":null,"success":false}]"#;
    for (answer, why) in [
        (part(&[small(&["b"], 1)]), Unread::AuditIsShort),
        (part(&[]), Unread::AuditIsShort),
        (nothing.to_owned(), Unread::AuditIsShort),
        ("[]".to_owned(), Unread::AnswerForm),
    ] {
        let mut parts = begun()?;
        parts.next_part()?;
        assert_eq!(parts.add(&answer), Err(why), "{answer}");
    }
    let mut more = begun()?;
    more.next_part()?;
    more.add(&part(&[small(&["c", "d"], 2)]))?;
    assert_eq!(more.next_part(), Err(Unread::AuditIsShort));
    let mut inner = small(&["a"], 2);
    inner["nodes"][0]["target"] = json!([["host", "a"]]);
    let mut inner = AuditParts::read(&report(&[inner], &[]))?;
    assert_eq!(inner.next_part(), Err(Unread::AuditIsShort));
    Ok(())
}

#[test]
fn an_audit_that_ran_fewer_rules_than_it_was_asked_for_is_refused() {
    for (passes, found) in [
        (0, Err(Unread::AuditIsEmpty)),
        (1, Err(Unread::AuditIsEmpty)),
        (2, Ok(())),
    ] {
        let audit = Audit::read(&counted_report(&[], &[], passes));
        assert_eq!(audit.map(|_| ()), found);
    }
}

#[test]
fn only_a_page_that_stands_still_is_measured() {
    for (result, found) in [
        ("still", Ok(())),
        ("moving", Err(Unread::PageIsMoving)),
        ("loading", Err(Unread::PageIsLoading)),
        ("", Err(Unread::AnswerForm)),
    ] {
        assert_eq!(is_still(&told(&json!({ "result": result }))), found);
    }
    assert_eq!(is_still(&told(&json!({}))), Err(Unread::AnswerForm));
}

#[test]
fn the_look_of_a_page_is_a_digest() {
    assert_eq!(look(&page(|_| {})), Ok("d".repeat(64)));
    assert_eq!(
        look(&page(|page| page["look"] = json!("d"))),
        Err(Unread::AnswerForm)
    );
}

#[test]
fn an_answer_of_another_form_is_refused() {
    let failed = json!({"success": false, "data": null, "error": "x"}).to_string();
    let empty = json!({"success": true, "data": null}).to_string();
    assert_eq!(done(&failed), Err(Unread::ToolFailed));
    assert_eq!(done(&told(&json!({}))), Ok(()));
    for (text, why) in [
        ("", Unread::AnswerForm),
        ("[]", Unread::AnswerForm),
        (empty.as_str(), Unread::AnswerForm),
        (failed.as_str(), Unread::ToolFailed),
    ] {
        assert_eq!(done(text), Err(why));
        assert_eq!(Audit::read(text), Err(why));
        let audit = report(&[], &[]);
        let (page, console, errors) = (page(|_| {}), console(&[]), errors(&[]));
        assert_eq!(read(&audit, text, &console, &errors), Err(vec![why]));
        assert_eq!(read(&audit, &page, text, &errors), Err(vec![why]));
        assert_eq!(read(&audit, &page, &console, text), Err(vec![why]));
    }
}

#[test]
fn another_rule_of_the_audit_counts_one_time_for_an_element_and_only_when_it_is_decided()
-> Result<(), Vec<Unread>> {
    let twice = rule("button-name", &[("a", "x"), ("b", "x")]);
    let open = rule("link-name", &[("c", "x")]);
    let page = page(|page| {
        page["places"] = json!(vec![
            json!({"part": "footer", "element": "a-1", "way": WAY});
            2
        ]);
    });
    let facts = read(
        &report(&[twice], &[open]),
        &page,
        &console(&[]),
        &errors(&[]),
    )?;
    let found: Vec<Fault> = facts.findings.into_iter().map(|one| one.fault).collect();
    let once = Fault::Audit {
        element: a1(),
        rule: "button-name".into(),
    };
    assert_eq!(found, vec![once]);
    Ok(())
}

#[test]
fn a_page_that_is_not_the_asked_page_is_refused() {
    let read_page = |change: &dyn Fn(&mut Value)| {
        read(
            &report(&[], &[]),
            &page(change),
            &console(&[]),
            &errors(&[]),
        )
        .map(|_| ())
    };
    for (status, why) in [
        (404, Unread::PageMissing),
        (410, Unread::PageMissing),
        (500, Unread::PageStatus(500)),
        (0, Unread::PageStatus(0)),
        (302, Unread::PageStatus(302)),
    ] {
        let found = read_page(&|page| {
            page["status"] = json!(status);
            page["path"] = json!("/other");
        });
        assert_eq!(found, Err(vec![why]));
    }
    for origin in [
        "http://127.0.0.1:4200",
        "http://localhost:4100",
        "https://127.0.0.1:4100",
        "",
    ] {
        let found = read_page(&|page| page["origin"] = json!(origin));
        assert_eq!(found, Err(vec![Unread::PageMoved]), "{origin}");
    }
    let moved = read_page(&|page| {
        page["path"] = json!("/sign-in");
        page["width"] = json!(980);
    });
    assert_eq!(moved, Err(vec![Unread::PageMoved, Unread::PageWidth(980)]));
    assert_eq!(
        read_page(&|page| page["look"] = json!("d")),
        Err(vec![Unread::AnswerForm])
    );
    assert_eq!(
        read_page(&|page| page["isBlank"] = json!(true)),
        Err(vec![Unread::PageBlank])
    );
    assert_eq!(
        read_page(&|page| page["path"] = json!("/a?b=1")),
        Err(vec![Unread::PageMoved])
    );
    assert_eq!(read_page(&|page| page["path"] = json!("/a/")), Ok(()));
    // An app can take the end slash off a path that has a query.
    for (shown, is_same) in [("/a?b=1", true), ("/a/?b=1", true), ("/a?b=2", false)] {
        let page = page(|page| page["path"] = json!(shown));
        let (audit, console, errors) = (report(&[], &[]), console(&[]), errors(&[]));
        let found = read_as("/a/?b=1", &audit, &page, &console, &errors);
        assert_eq!(found.is_ok(), is_same, "{shown}: {found:?}");
    }
    assert_eq!(
        read_page(&|page| page["parts"]["a b"] = json!({"print": "hidden", "elements": []})),
        Err(vec![Unread::ElementName])
    );
    assert_eq!(
        read_page(&|page| page["more"] = json!(1)),
        Err(vec![Unread::AnswerForm])
    );
}

#[test]
fn an_element_that_the_page_script_cannot_name_is_refused() {
    let small = "Target has insufficient size (4px by 4px";
    let audit = report(&[rule("target-size", &[("a", small), ("b", small)])], &[]);
    let place = json!({"part": "footer", "element": "a-1", "way": WAY});
    let odd = |way: &str| json!({"part": "footer", "element": "a-1", "way": way});
    for (places, why) in [
        (json!([place, null]), Unread::ElementIsGone),
        (json!([place]), Unread::AnswerForm),
        (json!([place, odd("body > A b")]), Unread::ElementName),
        (json!([place, odd("")]), Unread::ElementName),
    ] {
        let page = page(|page| page["places"] = places.clone());
        assert_eq!(
            read(&audit, &page, &console(&[]), &errors(&[])),
            Err(vec![why])
        );
    }
}

#[test]
fn a_capture_holds_each_finding_and_each_measured_element() {
    let small = "Target has insufficient size (4px by 4px";
    let audit = report(&[rule("target-size", &[("iframe", small)])], &[]);
    let page = page(|page| {
        page["places"] = json!([{"part": "footer", "element": "iframe-1-in-2", "way": WAY}]);
        page["overflow"] = json!([{"part": "footer", "element": "a-2", "way": WAY, "pixels": 7}]);
    });
    let facts = read(&audit, &page, &console(&[]), &errors(&[]));
    let facts = facts.map(|one| (one.measured["footer"].elements.len(), one.findings));
    let finding = |fault| Finding {
        part: "footer".into(),
        fault,
    };
    let expected = vec![
        finding(Fault::TouchSize {
            element: "iframe-1-in-2".into(),
            pixels: 4,
        }),
        finding(Fault::Overflow {
            element: "a-2".into(),
            pixels: 7,
        }),
    ];
    assert_eq!(facts, Ok((3, expected)));
}

#[test]
fn an_error_has_one_digest_in_two_builds() {
    let digests = |console: &str, errors: &str| {
        read(&report(&[], &[]), &page(|_| {}), console, errors).map(|facts| {
            facts
                .findings
                .into_iter()
                .map(|one| (one.part, one.fault))
                .collect::<Vec<_>>()
        })
    };
    let first = digests(
        &console(&[("log", "fine"), ("warning", "old"), ("error", "bad thing")]),
        &errors(&[&format!(
            "Error: late at {ORIGIN}/app.js:4:115\n  at x (/app.js:9:1)"
        )]),
    );
    assert_eq!(first.as_ref().map(Vec::len), Ok(2));
    let same = digests(
        &console(&[("error", "bad thing"), ("error", "bad thing")]),
        &errors(&["Error: late at /app.js:9:2"]),
    );
    assert_eq!(first, same);
    let other = digests(&console(&[("error", "bad things")]), &errors(&[]));
    assert_ne!(first, other);
    let one = |text: &str| digests(&console(&[("error", text)]), &errors(&[]));
    for (left, right) in [
        ("status:500", "status:404"),
        ("Failed:\nno user", "Failed:\nno order"),
        ("late at 10:15", "late at 10:20"),
        ("bad port 127.0.0.1:80", "bad port 127.0.0.1:81"),
        ("no file a.js:4", "no file b.js:4"),
        (
            "at least one row is lost",
            "at the end the payment was lost",
        ),
        ("no answer of db.local:5432", "no answer of db.local:6379"),
        ("row.id:5", "row.id:6"),
    ] {
        assert_ne!(one(left), one(right), "{left}");
    }
    for (left, right) in [
        ("x (/a/b.js:4:115)", "x (/a/b.js:5:7)"),
        ("x /a.js:4", "x /a.js:5"),
        ("x\n    at f (/a.js:1:2)\ny", "x\n    at g (/c.js:3:4)\ny"),
        ("x\n    at /a.js:1:2", "x\n    at new Promise (<anonymous>)"),
        ("x (/a/b.ts?v=1:4:115)", "x (/a/b.ts?v=1:5:7)"),
    ] {
        assert_eq!(one(left), one(right), "{left}");
    }
}

#[test]
fn the_page_script_gets_the_address_of_each_element() {
    let small = "Target has insufficient size (4px by 4px";
    let audit = report(&[rule("target-size", &[("a[href=\"/x\"]", small)])], &[]);
    let script = Audit::read(&audit).map(|audit| audit.script());
    assert!(script.is_ok_and(|text| text.ends_with("([[\"a[href=\\\"/x\\\"]\"]]);\n")));
}

#[test]
fn a_part_keeps_what_the_page_script_tells_of_it() {
    let prints = |change: &dyn Fn(&mut Value), messages: &[(&str, &str)]| {
        let audit = report(&[], &[]);
        read(&audit, &page(change), &console(messages), &errors(&[])).map(|facts| {
            facts
                .measured
                .into_values()
                .map(|part| part.print)
                .collect()
        })
    };
    let told: Result<Vec<Print>, _> = prints(
        &|page| page["parts"]["nav"] = json!({"print": "hidden", "elements": []}),
        &[],
    );
    let told = told.unwrap_or_default();
    assert!(matches!(
        told.as_slice(),
        [Print::Digest(_), Print::Digest(footer), Print::Hidden, Print::OwnContent]
            if *footer == "e".repeat(64)
    ));
    let first = |messages: &[(&str, &str)]| {
        prints(&|_| {}, messages).map(|all: Vec<Print>| all.into_iter().next())
    };
    assert_eq!(
        first(&[("error", "a"), ("error", "b")]),
        first(&[("error", "b"), ("error", "a")])
    );
    assert_ne!(first(&[("error", "a")]), first(&[]));
    let odd = |page: &mut Value| page["parts"]["nav"] = json!({"print": "same", "elements": []});
    assert_eq!(prints(&odd, &[]), Err(vec![Unread::AnswerForm]));
    let small = "Target has insufficient size (4px by 4px";
    let audit = report(&[rule("target-size", &[("a", small)])], &[]);
    let strange =
        page(|page| page["places"] = json!([{"part": "nav", "element": "a-1", "way": WAY}]));
    assert_eq!(
        read(&audit, &strange, &console(&[]), &errors(&[])),
        Err(vec![Unread::AnswerForm])
    );
}

#[test]
fn a_request_that_failed_is_a_fault_with_its_kind_and_result() -> Result<(), Vec<Unread>> {
    let faults = |all: &[Value], is_signed: bool| {
        let (page, console, errors) = (page(|_| {}), console(&[]), errors(&[]));
        let answers = Answers {
            page: &page,
            console: &console,
            errors: &errors,
            requests: &requests(all),
        };
        let asked = Asked {
            origin: ORIGIN,
            route: "/a",
            path: "/a",
            state: None,
            width: 390,
            height: 900,
            is_signed,
        };
        let audit = Audit::read(&report(&[], &[])).map_err(|why| vec![why])?;
        let facts = capture(&asked, audit, &answers)?.facts;
        Ok::<Vec<Fault>, Vec<Unread>>(facts.findings.into_iter().map(|one| one.fault).collect())
    };
    let one = |kind: &str, more: &Value| {
        let mut request =
            json!({"method": "GET", "url": format!("{ORIGIN}/x?at=1"), "resourceType": kind});
        for (name, value) in more.as_object().into_iter().flatten() {
            request[name] = value.clone();
        }
        request
    };
    for (kind, more, expected) in [
        (
            "Script",
            json!({"status": 404, "error": "net::ERR_ABORTED (canceled)"}),
            Some((RequestKind::Script, 404)),
        ),
        (
            "Script",
            json!({"status": 200, "mimeType": "text/html"}),
            Some((RequestKind::Script, 200)),
        ),
        (
            "Script",
            json!({"error": "Failed (blocked: csp)"}),
            Some((RequestKind::Script, 0)),
        ),
        (
            "Stylesheet",
            json!({"error": "net::ERR_CONNECTION_REFUSED"}),
            Some((RequestKind::Stylesheet, 0)),
        ),
        (
            "Image",
            json!({"status": 404}),
            Some((RequestKind::Image, 404)),
        ),
        (
            "Fetch",
            json!({"status": 500}),
            Some((RequestKind::Data, 500)),
        ),
        (
            "Fetch",
            json!({"error": "net::ERR_ABORTED (canceled)"}),
            None,
        ),
        (
            "Fetch",
            json!({"status": 200, "mimeType": "text/html"}),
            None,
        ),
        (
            "Script",
            json!({"status": 200, "mimeType": "text/javascript"}),
            None,
        ),
        ("Script", json!({"status": 304}), None),
        ("Fetch", json!({}), None),
    ] {
        let found: Vec<_> = faults(&[one(kind, &more)], false)?
            .into_iter()
            .map(|fault| match fault {
                Fault::FailedRequest { kind, status, .. } => Some((kind, status)),
                _ => None,
            })
            .collect();
        assert_eq!(found, Vec::from_iter(expected.map(Some)), "{kind} {more}");
    }
    let lost = json!({"status": 404});
    let mut later = one("Fetch", &lost);
    later["url"] = json!(format!("{ORIGIN}/x?at=2"));
    let mut other = later.clone();
    other["url"] = json!(format!("{ORIGIN}/y"));
    assert_eq!(
        faults(&[one("Fetch", &lost)], false)?,
        faults(&[later.clone()], false)?
    );
    assert_ne!(faults(&[later], false)?, faults(&[other], false)?);
    // An app that asks who is signed in gets 401 when nobody is.
    for (kind, status, is_signed, expected) in [
        ("Fetch", 401, false, RequestKind::SignedOut),
        ("Fetch", 401, true, RequestKind::Data),
        ("Fetch", 403, false, RequestKind::Data),
        ("Script", 401, false, RequestKind::Script),
    ] {
        let found = faults(&[one(kind, &json!({"status": status}))], is_signed)?;
        assert!(
            matches!(found.as_slice(), [Fault::FailedRequest { kind, .. }] if *kind == expected),
            "{kind} {status} {is_signed}: {found:?}"
        );
    }
    Ok(())
}

#[test]
fn a_wide_object_in_an_error_is_read_in_a_short_time() -> Result<(), Vec<Unread>> {
    let numbers: Vec<String> = (0..60_000).map(|at| format!("{at}:{at}")).collect();
    let text = format!("{{{}}}", numbers.join(","));
    let start = std::time::Instant::now();
    let found = read(
        &report(&[], &[]),
        &page(|_| {}),
        &console(&[("error", &text)]),
        &errors(&[]),
    )?;
    assert_eq!(found.findings.len(), 1);
    assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
    Ok(())
}

#[test]
fn a_file_that_the_page_refuses_is_told_once_for_each_address_and_each_place()
-> Result<(), Vec<Unread>> {
    let asked = Asked {
        origin: ORIGIN,
        route: "/a",
        path: "/a",
        state: None,
        width: 390,
        height: 900,
        is_signed: false,
    };
    let count = |refused: Value| -> Result<usize, Vec<Unread>> {
        let page = page(|page| page["refused"] = refused.clone());
        let lost = json!({"method": "GET", "url": format!("{ORIGIN}/lost.js"), "resourceType": "Script", "mimeType": null, "status": 404, "error": null});
        let answers = Answers {
            page: &page,
            console: &console(&[]),
            errors: &errors(&[]),
            requests: &requests(&[lost]),
        };
        let audit = Audit::read(&report(&[], &[])).map_err(|why| vec![why])?;
        Ok(capture(&asked, audit, &answers)?.facts.findings.len())
    };
    let one = |kind: &str, address: &str| json!({"kind": kind, "address": address});
    let file = format!("{ORIGIN}/a.js");
    assert_eq!(count(json!([]))?, 1);
    assert_eq!(
        count(json!([one("script", &format!("{ORIGIN}/lost.js?v=1"))]))?,
        1
    );
    assert_eq!(
        count(json!([one("script", &file), one("script", &file)]))?,
        2
    );
    assert_eq!(
        count(json!([one("script", "inline"), one("script", "inline")]))?,
        3
    );
    assert_eq!(
        count(json!([one("other", "inline")])),
        Err(vec![Unread::AnswerForm])
    );
    Ok(())
}
