use hard_eng::screen::{
    CaptureFacts, Cause, Check, Facts, Fault, Field, Finding, FindingField, Judged, Part, Place,
    Print, Refused, RequestKind, Screens, Side, Why, judge,
};
use std::collections::{BTreeMap, BTreeSet};
use std::slice::from_ref;
use std::time::{Duration, Instant};

const FOOTER: &str = "footer";
const SCRIPT: &str = "src/app.js";
const WIDE: u32 = 1280;

fn overflow(element: &str, pixels: u32) -> Fault {
    let element = element.into();
    Fault::Overflow { element, pixels }
}

fn contrast(element: &str, ratio: u32) -> Fault {
    let element = element.into();
    Fault::Contrast { element, ratio }
}

fn touch(element: &str, pixels: u32) -> Fault {
    let element = element.into();
    Fault::TouchSize { element, pixels }
}

fn space(element: &str, pixels: u32) -> Fault {
    let element = element.into();
    Fault::TouchSpace { element, pixels }
}

fn undecided(element: &str, check: Check) -> Fault {
    let element = element.into();
    Fault::Undecided { element, check }
}

fn digest(letter: char) -> Print {
    Print::Digest(letter.to_string().repeat(64))
}

fn part(elements: &[&str]) -> Part {
    Part {
        print: digest('e'),
        elements: elements.iter().map(|name| (*name).into()).collect(),
    }
}

fn message(letter: char) -> Fault {
    Fault::ConsoleError {
        digest: letter.to_string().repeat(64),
    }
}

/// A capture that measured `one` and `two` in the footer and in `form`, with these findings.
fn capture(route: &str, findings: &[(&str, Fault)]) -> CaptureFacts {
    CaptureFacts {
        route: route.into(),
        state: None,
        width: WIDE,
        measured: BTreeMap::from([
            (FOOTER.into(), part(&["one", "two"])),
            ("form".into(), part(&["one", "two"])),
            (SCRIPT.into(), part(&[])),
        ]),
        findings: findings
            .iter()
            .map(|(part, fault)| Finding {
                part: (*part).into(),
                fault: fault.clone(),
            })
            .collect(),
    }
}

fn in_state(state: &str, capture: CaptureFacts) -> CaptureFacts {
    CaptureFacts {
        state: Some(state.into()),
        ..capture
    }
}

fn at_width(width: u32, capture: CaptureFacts) -> CaptureFacts {
    CaptureFacts { width, ..capture }
}

fn without(part: &str, mut capture: CaptureFacts) -> CaptureFacts {
    capture.measured.remove(part);
    capture
}

fn facts(head: &[CaptureFacts], base: &[CaptureFacts]) -> Facts {
    Facts {
        head: head.to_vec(),
        base: base.to_vec(),
    }
}

/// A page that both apps have, with no element in its parts.
fn common(prints: &[(&str, Print)]) -> CaptureFacts {
    let mut page = capture("/common", &[]);
    for part in page.measured.values_mut() {
        part.elements.clear();
    }
    for (name, print) in prints {
        let print = print.clone();
        let elements = BTreeSet::new();
        page.measured
            .insert((*name).into(), Part { print, elements });
    }
    page
}

/// The two apps with a common page, on which only the edited parts are not the same.
fn with_common(head: &[CaptureFacts], base: &[CaptureFacts], edited: &[&str]) -> Facts {
    let edited: Vec<(&str, Print)> = edited.iter().map(|name| (*name, digest('f'))).collect();
    let mut facts = facts(head, base);
    facts.head.push(common(&edited));
    facts.base.push(common(&[]));
    facts
}

fn judged(facts: &Facts) -> Result<Judged, Vec<Refused>> {
    Screens::new(facts).map(|screens| judge(&screens))
}

fn causes(
    head: &[CaptureFacts],
    base: &[CaptureFacts],
    edited: &[&str],
) -> Result<Vec<Cause>, Vec<Refused>> {
    let judged = judged(&with_common(head, base, edited))?;
    let causes: Vec<Cause> = judged.new_findings().iter().map(|new| new.cause).collect();
    assert_eq!(judged.blocks(), !causes.is_empty());
    Ok(causes)
}

fn refusals(facts: &Facts) -> Vec<Refused> {
    Screens::new(facts).err().unwrap_or_default()
}

/// A page that asks who is signed in gets 401 when nobody is: no fault on a page that is new, and one where the base got its answer.
#[test]
fn a_question_that_only_a_signed_in_person_gets_answered_blocks_only_where_the_base_had_no_fault()
-> Result<(), Vec<Refused>> {
    let question = Fault::FailedRequest {
        digest: "a".repeat(64),
        kind: RequestKind::SignedOut,
        status: 401,
    };
    let head = [capture("/a", &[(SCRIPT, question)])];
    let told = judged(&with_common(&head, &[], &[]))?;
    assert!(!told.blocks());
    assert_eq!(told.told().len(), 1);
    let new = causes(&head, &[capture("/a", &[])], &[])?;
    assert_eq!(new, vec![Cause::CleanAtBase]);
    assert!(causes(&head, &head, &[])?.is_empty());
    Ok(())
}

#[test]
fn a_finding_that_the_base_capture_records_is_old() -> Result<(), Vec<Refused>> {
    for fault in [
        overflow("one", 4),
        contrast("one", 310),
        touch("one", 20),
        space("one", 15),
        undecided("one", Check::Contrast),
        undecided("one", Check::Touch),
        message('a'),
    ] {
        let part = if fault == message('a') {
            SCRIPT
        } else {
            FOOTER
        };
        let same = capture("/", &[(part, fault)]);
        let judged = judged(&with_common(from_ref(&same), from_ref(&same), &[part]))?;
        assert!(!judged.blocks());
        assert_eq!(judged.old_findings().len(), 1);
    }
    Ok(())
}

#[test]
fn a_finding_that_the_base_shows_clean_is_new() {
    for (part, fault) in [
        (FOOTER, overflow("one", 1)),
        (FOOTER, contrast("one", 449)),
        (FOOTER, touch("one", 23)),
        (FOOTER, space("one", 15)),
        (FOOTER, undecided("one", Check::Contrast)),
        (SCRIPT, message('a')),
    ] {
        let head = capture("/", &[(part, fault)]);
        assert_eq!(
            causes(&[head], &[capture("/", &[])], &[]),
            Ok(vec![Cause::CleanAtBase])
        );
    }
}

#[test]
fn only_more_harm_than_the_base_is_new() {
    for (base, worse, better) in [
        (overflow("one", 4), overflow("one", 5), overflow("one", 3)),
        (
            contrast("one", 310),
            contrast("one", 309),
            contrast("one", 311),
        ),
        (touch("one", 20), touch("one", 19), touch("one", 21)),
        (space("one", 15), space("one", 14), space("one", 16)),
    ] {
        let base = [capture("/", &[(FOOTER, base)])];
        let of = |fault| causes(&[capture("/", &[(FOOTER, fault)])], &base, &[]);
        assert_eq!(of(worse), Ok(vec![Cause::WorseThanBase]));
        assert_eq!(of(better), Ok(vec![]));
    }
}

/// The name that the page script gives to an element: its tag and a digest of its own words.
fn named(tag: &str, letter: char) -> String {
    format!("{tag}-{}", letter.to_string().repeat(16))
}

/// #1347: other words in an element give it another name.
#[test]
fn a_finding_of_an_element_that_only_got_another_name_is_old_one_time_for_each_that_is_gone() {
    let shown = |elements: &[&str], findings: &[(&str, Fault)]| {
        let mut capture = capture("/a", findings);
        capture.measured.insert("main".into(), part(elements));
        capture
    };
    let (old, new) = (named("section", 'a'), named("section", 'b'));
    let (third, other) = (named("section", 'c'), named("div", 'b'));
    let base = shown(&[&old], &[("main", overflow(&old, 9))]);
    let now = |elements: &[&str], findings: &[(&str, Fault)]| {
        causes(&[shown(elements, findings)], from_ref(&base), &[])
    };
    let none = Ok(vec![]);
    let one = Ok(vec![Cause::NotAtBase]);
    assert_eq!(now(&[&new], &[("main", overflow(&new, 9))]), none);
    // The base has one such element, so a second one is new.
    let two = [("main", overflow(&new, 9)), ("main", overflow(&third, 9))];
    assert_eq!(now(&[&new, &third], &two), one);
    // The old one is still there.
    assert_eq!(now(&[&old, &new], &[("main", overflow(&new, 9))]), one);
    for fault in [overflow(&new, 10), overflow(&other, 9), touch(&new, 9)] {
        assert_eq!(now(&[&new, &other], &[("main", fault)]), one);
    }
    let dialog = in_state("open", shown(&[&new], &[("main", overflow(&new, 9))]));
    assert_eq!(causes(&[dialog], from_ref(&base), &[]), one);
    let mut moved = shown(&[], &[("form", overflow(&new, 9))]);
    moved.measured.insert("form".into(), part(&[&new]));
    assert_eq!(causes(&[moved], from_ref(&base), &[]), one);
}

/// Equal elements are numbered in their order, so a good one that comes first moves every number.
#[test]
fn faults_of_equal_elements_are_matched_by_their_harm_whatever_their_numbers() {
    let q = named("input", 'a');
    let [one, two, three] = [q.clone(), format!("{q}-2"), format!("{q}-3")];
    let shown = |elements: &[&str], findings: &[(&str, u32)]| {
        let faults: Vec<(&str, Fault)> = findings
            .iter()
            .map(|(element, pixels)| ("main", overflow(element, *pixels)))
            .collect();
        let mut capture = capture("/a", &faults);
        capture.measured.insert("main".into(), part(elements));
        capture
    };
    let all = [one.as_str(), &two, &three];
    for [first, second] in [[3, 6], [6, 3]] {
        let base = [shown(&all[..2], &[(&one, first), (&two, second)])];
        let head = [shown(&all, &[(&two, first), (&three, second)])];
        assert_eq!(causes(&head, &base, &[]), Ok(vec![]), "{first} {second}");
    }
    let base = [shown(&all[..2], &[(&two, 3)])];
    let worse = [shown(&all[..2], &[(&two, 4)])];
    assert_eq!(causes(&worse, &base, &[]), Ok(vec![Cause::WorseThanBase]));
    // One base fault stands for one head fault, also for one of an element with another name.
    let other = named("input", 'b');
    let head = [shown(&[&one, &other], &[(&one, 3), (&other, 3)])];
    assert_eq!(causes(&head, &base, &[]), Ok(vec![Cause::NotAtBase]));
}

/// A label on a part, a new part before it or `div` turned into `main` gives the part another name.
#[test]
fn a_finding_of_an_element_whose_part_only_got_another_name_is_old() {
    let field = named("input", 'a');
    let shown = |parts: &[(&str, &[&str])], findings: &[(&str, Fault)]| {
        let mut capture = capture("/a", findings);
        for (name, elements) in parts {
            capture.measured.insert((*name).into(), part(elements));
        }
        capture
    };
    let fault = || overflow(&field, 9);
    let base = [shown(&[("nav", &[&field])], &[("nav", fault())])];
    let renamed = shown(&[("main", &[&field])], &[("main", fault())]);
    assert_eq!(causes(&[renamed], &base, &[]), Ok(vec![]));
    let pushed = [("nav", &[][..]), ("nav-2", &[field.as_str()][..])];
    let pushed = shown(&pushed, &[("nav-2", fault())]);
    assert_eq!(causes(&[pushed], &base, &[]), Ok(vec![]));
    // The element is still in its part, so the other one is a second one.
    let both = [
        ("nav", &[field.as_str()][..]),
        ("main", &[field.as_str()][..]),
    ];
    let both = shown(&both, &[("nav", fault()), ("main", fault())]);
    assert_eq!(causes(&[both], &base, &[]), Ok(vec![Cause::NotAtBase]));
    let worse = shown(&[("main", &[&field])], &[("main", overflow(&field, 10))]);
    assert_eq!(causes(&[worse], &base, &[]), Ok(vec![Cause::NotAtBase]));
}

#[test]
fn a_finding_of_another_element_part_kind_or_message_does_not_make_it_old() {
    let base = [capture(
        "/",
        &[
            (FOOTER, touch("one", 1)),
            (FOOTER, undecided("one", Check::Touch)),
            (SCRIPT, message('a')),
        ],
    )];
    for (part, fault) in [
        (FOOTER, touch("two", 20)),
        ("form", touch("one", 20)),
        (FOOTER, contrast("one", 310)),
        (FOOTER, space("one", 15)),
        (FOOTER, undecided("one", Check::Contrast)),
        (SCRIPT, message('b')),
    ] {
        let head = capture("/", &[(part, fault)]);
        assert_eq!(causes(&[head], &base, &[]), Ok(vec![Cause::CleanAtBase]));
    }
}

#[test]
fn a_new_page_does_not_pay_for_a_shared_part_that_the_change_leaves_alone() {
    let fault = [(FOOTER, touch("one", 20))];
    let base = [capture("/a", &fault), capture("/b", &fault)];
    let head = [capture("/new", &fault)];
    assert_eq!(causes(&head, &base, &["form"]), Ok(vec![]));
    assert_eq!(causes(&head, &base, &[FOOTER]), Ok(vec![Cause::EditedPart]));
    let own = [capture("/new", &[("form", touch("one", 20))])];
    let bare = base.map(|one| without("form", one));
    assert_eq!(causes(&own, &bare, &[]), Ok(vec![Cause::NotAtBase]));
}

#[test]
fn only_a_page_of_both_apps_proves_that_a_part_is_unchanged() {
    let fault = [(FOOTER, touch("one", 20))];
    let of = |pairs: &[(Print, Print)], shown: Print| {
        let mut head = capture("/new", &fault);
        for part in head.measured.values_mut() {
            part.print = shown.clone();
        }
        let mut told = facts(&[head], &[capture("/a", &fault)]);
        for (at, (head, base)) in pairs.iter().enumerate() {
            for (side, print) in [(&mut told.head, head), (&mut told.base, base)] {
                side.push(CaptureFacts {
                    route: format!("/common-{at}"),
                    ..common(&[(FOOTER, print.clone())])
                });
            }
        }
        judged(&told).map(|judged| {
            let mut new = judged.new_findings().iter().map(|new| new.cause);
            (new.next(), judged.old_findings().len())
        })
    };
    let same = || (digest('e'), digest('e'));
    let other = || (digest('e'), digest('f'));
    let blocked = |cause| Ok((Some(cause), 0));
    assert_eq!(of(&[same()], digest('e')), Ok((None, 1)));
    let active = || (digest('a'), digest('a'));
    assert_eq!(of(&[same()], digest('a')), blocked(Cause::PageLook));
    assert_eq!(of(&[same(), active()], digest('a')), Ok((None, 1)));
    assert_eq!(of(&[other()], digest('a')), blocked(Cause::EditedPart));
    assert_eq!(of(&[], digest('e')), blocked(Cause::NoCommonPage));
    for pairs in [vec![other()], vec![same(), other()], vec![other(), same()]] {
        assert_eq!(of(&pairs, digest('e')), blocked(Cause::EditedPart));
    }
    for (print, cause) in [
        (Print::Hidden, Cause::HiddenContent),
        (Print::OwnContent, Cause::OwnContent),
    ] {
        assert_eq!(of(&[same()], print.clone()), blocked(cause));
        for pair in [(print.clone(), digest('e')), (digest('e'), print.clone())] {
            assert_eq!(of(&[same(), pair], digest('e')), blocked(cause));
        }
        assert_eq!(of(&[(print.clone(), print)], digest('e')), blocked(cause));
    }
}

#[test]
fn a_page_of_both_apps_counts_only_for_its_own_width_state_and_parts() {
    let fault = [(FOOTER, touch("one", 20))];
    let told = |head: &[CaptureFacts], base: &[CaptureFacts]| {
        let new = capture("/new", &fault);
        let old = capture("/old", &fault);
        let mut told = facts(&[new], &[old]);
        told.head.extend_from_slice(head);
        told.base.extend_from_slice(base);
        judged(&told).map(|judged| judged.new_findings().first().map(|new| new.cause))
    };
    let page = || common(&[]);
    let narrow = || at_width(390, page());
    let open = || in_state("open", page());
    let bare = || without(FOOTER, page());
    let none = Ok(Some(Cause::NoCommonPage));
    assert_eq!(told(&[page()], &[page()]), Ok(None));
    assert_eq!(told(&[narrow()], &[narrow()]), none);
    assert_eq!(told(&[open()], &[page()]), none);
    assert_eq!(told(&[open()], &[open()]), Ok(None));
    assert_eq!(told(&[bare()], &[bare()]), none);
    assert_eq!(told(&[page()], &[bare()]), none);
    assert_eq!(told(&[bare()], &[page()]), none);
}

#[test]
fn a_new_page_that_makes_a_shared_part_worse_blocks() {
    let base = [capture("/a", &[(FOOTER, touch("one", 20))])];
    let head = [capture("/new", &[(FOOTER, touch("one", 19))])];
    assert_eq!(causes(&head, &base, &[]), Ok(vec![Cause::WorseThanBase]));
    let clean = [capture("/a", &[])];
    assert_eq!(causes(&head, &clean, &[]), Ok(vec![Cause::CleanAtBase]));
}

#[test]
fn other_pages_that_do_not_agree_do_not_make_a_finding_old() {
    let (fault, clean) = (
        capture("/a", &[(FOOTER, touch("one", 20))]),
        capture("/b", &[]),
    );
    let head = [capture("/new", &[(FOOTER, touch("one", 20))])];
    for base in [[fault.clone(), clean.clone()], [clean, fault]] {
        assert_eq!(causes(&head, &base, &[]), Ok(vec![Cause::PagesDisagree]));
    }
}

#[test]
fn each_other_capture_of_the_base_counts() {
    let head = [capture("/new", &[(FOOTER, touch("one", 20))])];
    let fault = capture("/a", &[(FOOTER, touch("one", 20))]);
    for other in [
        capture("/b", &[(FOOTER, touch("one", 22))]),
        in_state("open", capture("/a", &[])),
    ] {
        for base in [
            [fault.clone(), other.clone()],
            [other.clone(), fault.clone()],
        ] {
            assert_eq!(causes(&head, &base, &[]), Ok(vec![Cause::PagesDisagree]));
        }
    }
    let less =
        [22, 23].map(|pixels| capture(&format!("/{pixels}"), &[(FOOTER, touch("one", pixels))]));
    assert_eq!(causes(&head, &less, &[]), Ok(vec![Cause::WorseThanBase]));
    let more =
        [19, 20].map(|pixels| capture(&format!("/{pixels}"), &[(FOOTER, touch("one", pixels))]));
    assert_eq!(causes(&head, &more, &[]), Ok(vec![]));
}

#[test]
fn a_state_that_does_not_show_the_part_at_the_base_is_no_proof_for_it() {
    let fault = [(FOOTER, touch("one", 20))];
    let plain = capture("/a", &fault);
    let open = in_state("open", plain.clone());
    let bare = in_state("open", without(FOOTER, capture("/a", &[])));
    let base = [plain, bare];
    let head = [open];
    assert_eq!(causes(&head, &base, &[FOOTER]), Ok(vec![Cause::EditedPart]));
    assert_eq!(causes(&head, &base, &[]), Ok(vec![]));
}

#[test]
fn the_same_page_at_the_base_decides_before_other_pages() {
    let fault = [(FOOTER, touch("one", 20))];
    let head = [capture("/a", &fault)];
    let clean_here = [capture("/a", &[]), capture("/b", &fault)];
    assert_eq!(
        causes(&head, &clean_here, &[]),
        Ok(vec![Cause::CleanAtBase])
    );
    let fault_here = [capture("/a", &fault), capture("/b", &[])];
    assert_eq!(causes(&head, &fault_here, &[FOOTER]), Ok(vec![]));
}

#[test]
fn a_part_that_the_same_page_gets_from_other_pages_is_read_there() {
    let fault = [(FOOTER, touch("one", 20))];
    let base = [without(FOOTER, capture("/a", &[])), capture("/b", &fault)];
    let head = [capture("/a", &fault)];
    assert_eq!(causes(&head, &base, &[]), Ok(vec![]));
    assert_eq!(causes(&head, &base, &[FOOTER]), Ok(vec![Cause::EditedPart]));
}

#[test]
fn a_state_that_only_the_head_has_is_compared_with_the_plain_page() {
    let fault = [("form", touch("one", 20))];
    let head = [in_state("step-2", capture("/a", &fault))];
    let plain = capture("/a", &fault);
    assert_eq!(causes(&head, from_ref(&plain), &["form"]), Ok(vec![]));
    let with_state = [plain, in_state("step-2", capture("/a", &[]))];
    assert_eq!(
        causes(&head, &with_state, &[]),
        Ok(vec![Cause::CleanAtBase])
    );
}

#[test]
fn a_width_is_never_compared_with_another_width() {
    let fault = [(FOOTER, touch("one", 20))];
    let base = [capture("/a", &fault)];
    for route in ["/a", "/new"] {
        let head = [at_width(390, capture(route, &fault))];
        assert_eq!(causes(&head, &base, &[]), Ok(vec![Cause::NotAtBase]));
    }
}

#[test]
fn every_finding_is_in_one_list_in_any_input_order() -> Result<(), Vec<Refused>> {
    let head = [
        capture(
            "/b",
            &[(FOOTER, touch("one", 20)), ("form", overflow("two", 9))],
        ),
        in_state("open", capture("/a", &[(FOOTER, contrast("two", 200))])),
        at_width(390, capture("/a", &[(SCRIPT, message('c'))])),
    ];
    let base = [
        capture("/b", &[(FOOTER, touch("one", 20))]),
        capture("/a", &[(FOOTER, contrast("two", 200))]),
    ];
    let forward = judged(&with_common(&head, &base, &[]))?;
    assert_eq!(forward.new_findings().len(), 2);
    assert_eq!(forward.old_findings().len(), 2);
    let (mut head, mut base) = (head, base);
    head.reverse();
    head.iter_mut().for_each(|one| one.findings.reverse());
    base.reverse();
    assert_eq!(judged(&with_common(&head, &base, &[]))?, forward);
    Ok(())
}

#[test]
fn no_head_capture_is_refused() {
    let place = Place::HeadCaptures;
    let why = Why::Missing;
    assert_eq!(
        refusals(&facts(&[], &[capture("/", &[])])),
        vec![Refused { place, why }]
    );
}

fn at(side: Side, capture: usize, field: Field, why: Why) -> Refused {
    let place = Place::Capture {
        side,
        capture,
        field,
    };
    Refused { place, why }
}

fn in_finding(side: Side, at: [usize; 2], field: FindingField, why: Why) -> Refused {
    let [capture, finding] = at;
    let place = Place::Finding {
        side,
        capture,
        finding,
        field,
    };
    Refused { place, why }
}

#[test]
fn each_bad_capture_field_is_named_at_its_place() {
    let bad = |change: &dyn Fn(&mut CaptureFacts)| {
        let mut one = capture("/bad", &[]);
        change(&mut one);
        one
    };
    let one_part = |name: &str, part: Part| BTreeMap::from([(name.to_owned(), part)]);
    let elements = part(&["a b", "c\u{200b}", "ok"]);
    let short = Part {
        print: Print::Digest("e".repeat(63)),
        elements: BTreeSet::new(),
    };
    let second = Field::MeasuredElement {
        part: 0,
        element: 1,
    };
    let first = Field::MeasuredElement {
        part: 0,
        element: 0,
    };
    let cases = [
        (
            bad(&|one| one.route = "bad".into()),
            vec![(Field::Route, Why::Form)],
        ),
        (
            bad(&|one| one.route = "/a?".into()),
            vec![(Field::Route, Why::Form)],
        ),
        (
            bad(&|one| one.route = "/a//b".into()),
            vec![(Field::Route, Why::Form)],
        ),
        (
            bad(&|one| one.state = Some(String::new())),
            vec![(Field::State, Why::Form)],
        ),
        (bad(&|one| one.width = 0), vec![(Field::Width, Why::Amount)]),
        (
            bad(&|one| one.measured = one_part(" x", part(&[]))),
            vec![(Field::MeasuredPart(0), Why::Form)],
        ),
        (
            bad(&|one| one.measured = one_part(FOOTER, short.clone())),
            vec![(Field::MeasuredPrint(0), Why::Form)],
        ),
        (
            bad(&|one| one.measured = one_part(FOOTER, elements.clone())),
            vec![(first, Why::Form), (second, Why::Form)],
        ),
    ];
    for side in [Side::Head, Side::Base] {
        for place in 0..3 {
            for (one, expected) in &cases {
                let mut all = vec![capture("/a", &[]), capture("/b", &[])];
                all.insert(place, one.clone());
                let good = [capture("/a", &[])];
                let told = match side {
                    Side::Head => facts(&all, &good),
                    Side::Base => facts(&good, &all),
                };
                let expected: Vec<Refused> = expected
                    .iter()
                    .map(|(field, why)| at(side, place, *field, *why))
                    .collect();
                assert_eq!(refusals(&told), expected);
            }
        }
    }
}

#[test]
fn each_bad_finding_is_named_at_its_place() {
    let short = Fault::ConsoleError {
        digest: "a".repeat(63),
    };
    for (part, fault, field, why) in [
        ("a b", touch("one", 1), FindingField::Part, Why::Form),
        (FOOTER, touch("", 1), FindingField::Element, Why::Form),
        (SCRIPT, short, FindingField::Digest, Why::Form),
        (
            FOOTER,
            overflow("one", 0),
            FindingField::Amount,
            Why::Amount,
        ),
        (
            FOOTER,
            contrast("one", 99),
            FindingField::Amount,
            Why::Amount,
        ),
        (
            FOOTER,
            contrast("one", 2101),
            FindingField::Amount,
            Why::Amount,
        ),
        (
            FOOTER,
            touch("three", 1),
            FindingField::Whole,
            Why::NotMeasured,
        ),
        (
            "header",
            touch("one", 1),
            FindingField::Whole,
            Why::NotMeasured,
        ),
        (
            "other.js",
            message('a'),
            FindingField::Whole,
            Why::NotMeasured,
        ),
    ] {
        for place in 0..3 {
            let mut all = vec![(FOOTER, touch("two", 9)), ("form", touch("two", 9))];
            all.insert(place, (part, fault.clone()));
            let good = capture("/", &[]);
            let bad = capture("/", &all);
            for side in [Side::Head, Side::Base] {
                let told = match side {
                    Side::Head => facts(from_ref(&bad), from_ref(&good)),
                    Side::Base => facts(from_ref(&good), from_ref(&bad)),
                };
                let expected = in_finding(side, [0, place], field, why);
                assert_eq!(refusals(&told), vec![expected]);
            }
        }
    }
    let edges = [
        (FOOTER, contrast("one", 100)),
        (FOOTER, contrast("two", 2100)),
    ];
    assert_eq!(refusals(&facts(&[capture("/", &edges)], &[])), vec![]);
}

#[test]
fn a_second_capture_of_a_screen_and_a_second_finding_of_a_kind_are_refused() {
    let twice = [
        (FOOTER, touch("one", 9)),
        (FOOTER, touch("two", 9)),
        (FOOTER, touch("one", 8)),
    ];
    let head = [
        capture("/a", &twice),
        capture("/b", &[]),
        capture("/a", &[]),
    ];
    for side in [Side::Head, Side::Base] {
        let told = match side {
            Side::Head => facts(&head, &[]),
            Side::Base => facts(&[capture("/a", &[])], &head),
        };
        assert_eq!(
            refusals(&told),
            vec![
                at(side, 2, Field::Whole, Why::Repeated),
                in_finding(side, [0, 2], FindingField::Whole, Why::Repeated),
            ]
        );
    }
    let apart = [
        capture("/a", &[]),
        in_state("open", capture("/a", &[])),
        at_width(390, capture("/a", &[])),
    ];
    assert_eq!(refusals(&facts(&apart, &apart)), vec![]);
}

#[test]
fn a_bad_measured_name_hides_no_other_fault() {
    let mut one = capture(
        "/",
        &[("header", touch("one", 1)), ("a b", touch("one", 1))],
    );
    one.measured.insert("a b".into(), part(&["one"]));
    let head = Side::Head;
    let mut expected = vec![
        at(head, 0, Field::MeasuredPart(0), Why::Form),
        in_finding(head, [0, 0], FindingField::Whole, Why::NotMeasured),
        in_finding(head, [0, 1], FindingField::Part, Why::Form),
    ];
    expected.sort_unstable();
    assert_eq!(refusals(&facts(&[one], &[])), expected);
}

#[test]
fn a_route_can_end_with_a_slash() {
    let of = |route: &str| refusals(&facts(&[capture(route, &[])], &[]));
    for good in ["/", "/about", "/about/", "/a/b/", "/a%3Fnext=/"] {
        assert_eq!(of(good), vec![], "{good}");
    }
    for bad in ["", "//", "/a//", "about/", "/a?", "/a?b c", "/../", "/a%2F"] {
        let expected = at(Side::Head, 0, Field::Route, Why::Form);
        assert_eq!(of(bad), vec![expected], "{bad}");
    }
}

#[test]
fn every_refused_fact_is_in_one_answer() {
    let mut first = capture("no-slash", &[("a b", overflow("", 0))]);
    first.width = 0;
    let mut second = capture("//", &[]);
    second.measured.insert(
        "a".into(),
        Part {
            print: Print::Digest("short".into()),
            elements: BTreeSet::new(),
        },
    );
    let told = facts(&[first], &[second]);
    let mut expected = vec![
        at(Side::Head, 0, Field::Route, Why::Form),
        at(Side::Head, 0, Field::Width, Why::Amount),
        at(Side::Base, 0, Field::Route, Why::Form),
        in_finding(Side::Head, [0, 0], FindingField::Part, Why::Form),
        in_finding(Side::Head, [0, 0], FindingField::Element, Why::Form),
        in_finding(Side::Head, [0, 0], FindingField::Amount, Why::Amount),
        at(Side::Base, 0, Field::MeasuredPrint(0), Why::Form),
    ];
    expected.sort_unstable();
    assert_eq!(refusals(&told), expected);
}

#[test]
fn two_hundred_large_captures_are_judged_in_two_seconds() -> Result<(), Vec<Refused>> {
    let names: Vec<String> = (0..20).map(|at| format!("e{at}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let measured: BTreeMap<String, Part> = (0..20)
        .map(|at| (format!("part-{at}"), part(&names)))
        .collect();
    let findings: Vec<Finding> = (0..20)
        .map(|at| Finding {
            part: format!("part-{at}"),
            fault: touch("e7", 20),
        })
        .collect();
    let site = |start: &str| -> Vec<CaptureFacts> {
        (0..200)
            .map(|at| CaptureFacts {
                route: format!("/{start}{at}"),
                state: None,
                width: WIDE,
                measured: measured.clone(),
                findings: findings.clone(),
            })
            .collect()
    };
    let told = facts(&[site("new"), site("old")].concat(), &site("old"));
    let start = Instant::now();
    let judged = judged(&told)?;
    let time = start.elapsed();
    assert_eq!(judged.old_findings().len(), 8000);
    assert!(time < Duration::from_secs(2), "{time:?}");
    Ok(())
}
