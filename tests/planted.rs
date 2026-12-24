//! The list of faults that can be planted in the changed lines of a JavaScript or TypeScript file.
use hard_eng::planted::{CAP, Fault, capped, faults};
use std::collections::BTreeSet;
use std::error::Error;

type Fine = Result<(), Box<dyn Error>>;

type Place = (u32, u32, String);

fn every_line(source: &str) -> BTreeSet<u32> {
    (1..).take(source.lines().count()).collect()
}

fn listed(file: &str, source: &str) -> Result<Vec<Fault>, Box<dyn Error>> {
    faults(file, source, &every_line(source)).map_err(|error| format!("{error:?}: {source}").into())
}

/// Each fault of the source as its name and the source with the fault.
fn planted(file: &str, source: &str) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    listed(file, source)?
        .into_iter()
        .map(|fault| {
            let text = fault.planted(source).ok_or("no planted source")?;
            Ok((fault.name, text))
        })
        .collect()
}

fn wanted(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect()
}

/// Each source with the faults that it must give, and nothing else.
fn expect(file: &str, cases: &[(&str, &[(&str, &str)])]) -> Fine {
    for (source, found) in cases {
        assert_eq!(planted(file, source)?, wanted(found), "{source}");
    }
    Ok(())
}

#[test]
fn a_comparison_gets_its_neighbour() -> Fine {
    expect(
        "a.ts",
        &[
            (
                "x(a < b);",
                &[
                    ("the call is removed", ";"),
                    ("`<` becomes `<=`", "x(a <= b);"),
                ],
            ),
            (
                "const c = a <= b;",
                &[("`<=` becomes `<`", "const c = a < b;")],
            ),
            (
                "const c = a > b;",
                &[("`>` becomes `>=`", "const c = a >= b;")],
            ),
            (
                "const c = a >= b;",
                &[("`>=` becomes `>`", "const c = a > b;")],
            ),
            (
                "const c = a === b;",
                &[("`===` becomes `!==`", "const c = a !== b;")],
            ),
            (
                "const c = a !== b;",
                &[("`!==` becomes `===`", "const c = a === b;")],
            ),
            ("const c = a == b;", &[]),
            ("const c = a << b;", &[]),
            ("const c = new Map<string, number>();", &[]),
        ],
    )
}

#[test]
fn and_and_or_change_places() -> Fine {
    expect(
        "a.ts",
        &[
            (
                "const c = a && b;",
                &[("`&&` becomes `||`", "const c = a || b;")],
            ),
            (
                "const c = a || b;",
                &[("`||` becomes `&&`", "const c = a && b;")],
            ),
            ("const c = a ?? b;", &[]),
            ("const c = a & b;", &[]),
        ],
    )
}

#[test]
fn a_sum_is_changed_only_when_it_is_surely_no_text_join() -> Fine {
    let typed = "(a: number, b: number) => { const c = a + b; };";
    let less = "(a: number, b: number) => { const c = a - b; };";
    expect(
        "a.ts",
        &[
            (typed, &[("`+` becomes `-`", less)]),
            (less, &[("`-` becomes `+`", typed)]),
            (
                "const c = 1 + 2;",
                &[("`+` becomes `-`", "const c = 1 - 2;")],
            ),
            (
                "const c = items.length - 1;",
                &[("`-` becomes `+`", "const c = items.length + 1;")],
            ),
            (
                "const n = 2; const c = n * 3 + -n;",
                &[("`+` becomes `-`", "const n = 2; const c = n * 3 - -n;")],
            ),
            (
                "let n = 2; const c = n + 1;",
                &[("`+` becomes `-`", "let n = 2; const c = n - 1;")],
            ),
            ("(a: string, b: number) => { const c = a + b; };", &[]),
            ("(a, b) => { const c = a + b; };", &[]),
            ("const c = a.total + 1;", &[]),
            ("const c = 'a' + 1;", &[]),
            ("const c = `a` + 1;", &[]),
            ("const c = total - discount;", &[]),
            ("const n = 2; { const n = name; const c = n + 1; }", &[]),
            (
                "const n = 2; { const { n } = other; const c = n + 1; }",
                &[],
            ),
            ("const n = 2; (n: string) => { const c = n + 1; };", &[]),
            ("const n = 2; (n) => { const c = n + 1; };", &[]),
            (
                "const n = 2; for (const n of names) { const c = n + 1; }",
                &[],
            ),
            ("const n = 2; try {} catch (n) { const c = n + 1; }", &[]),
        ],
    )?;
    expect(
        "a.js",
        &[
            ("let n = 2; const c = n + 1;", &[]),
            (
                "const n = 2; const c = n + 1;",
                &[("`+` becomes `-`", "const n = 2; const c = n - 1;")],
            ),
        ],
    )
}

#[test]
fn true_and_false_change_places() -> Fine {
    expect(
        "a.ts",
        &[
            (
                "const c = true;",
                &[("`true` becomes `false`", "const c = false;")],
            ),
            (
                "const c = false;",
                &[("`false` becomes `true`", "const c = true;")],
            ),
            ("const c: true = d;", &[]),
            ("type A = false;", &[]),
            ("interface B { c: true }", &[]),
            ("const c = d as true;", &[]),
            ("const c = \"true\";", &[]),
            ("// true", &[]),
        ],
    )
}

#[test]
fn a_returned_value_becomes_undefined() -> Fine {
    let name = "the returned value becomes undefined";
    expect(
        "a.ts",
        &[
            (
                "function f() { return a; }",
                &[(name, "function f() { return undefined; }")],
            ),
            (
                "const f = () => a;",
                &[(name, "const f = () => undefined;")],
            ),
            (
                "const f = () => ({ a });",
                &[(name, "const f = () => undefined;")],
            ),
            ("function f() { return; }", &[]),
            ("function f() { return undefined; }", &[]),
            ("function f() { return void 0; }", &[]),
        ],
    )
}

#[test]
fn a_call_that_stands_alone_is_removed() -> Fine {
    let name = "the call is removed";
    expect(
        "a.ts",
        &[
            ("save(a);", &[(name, ";")]),
            (
                "if (a) save.all(a);",
                &[
                    ("the condition is negated", "if (!(a)) save.all(a);"),
                    (name, "if (a) ;"),
                ],
            ),
            (
                "async () => { await save(a); };",
                &[(name, "async () => { ; };")],
            ),
            ("const b = save(a);", &[]),
            ("require(\"./setup\");", &[]),
            ("await import(\"./setup\");", &[]),
            ("import \"./setup\";", &[]),
        ],
    )
}

#[test]
fn a_condition_is_negated_when_no_other_fault_does_the_same() -> Fine {
    let name = "the condition is negated";
    expect(
        "a.ts",
        &[
            ("if (a) {}", &[(name, "if (!(a)) {}")]),
            ("while (a) {}", &[(name, "while (!(a)) {}")]),
            ("do {} while (a);", &[(name, "do {} while (!(a));")]),
            ("for (; a; ) {}", &[(name, "for (; !(a); ) {}")]),
            ("const c = a ? d : e;", &[(name, "const c = !(a) ? d : e;")]),
            (
                "if (a === b) {}",
                &[("`===` becomes `!==`", "if (a !== b) {}")],
            ),
            (
                "if (true) {}",
                &[("`true` becomes `false`", "if (false) {}")],
            ),
            ("for (;;) {}", &[]),
        ],
    )
}

#[test]
fn an_element_of_a_page_is_read_as_code() -> Fine {
    let source = "const f = () => <p hidden={true}>a &amp;&amp; b</p>;";
    let names: Vec<String> = listed("a.tsx", source)?
        .into_iter()
        .map(|one| one.name)
        .collect();
    assert_eq!(
        names,
        [
            "the returned value becomes undefined",
            "`true` becomes `false`"
        ]
    );
    Ok(())
}

#[test]
fn only_the_faults_that_touch_a_given_line_are_listed_with_their_places() -> Fine {
    let source = "const a = true;\nconst b = save(\n  a,\n  false,\n);\nif (\n  a &&\n  b\n) {}\n";
    let places = |lines: &[u32]| -> Result<Vec<Place>, Box<dyn Error>> {
        Ok(faults("a.ts", source, &lines.iter().copied().collect())
            .map_err(|error| format!("{error:?}"))?
            .into_iter()
            .map(|fault| (fault.line, fault.column, fault.name))
            .collect())
    };
    let one = |line, column, name: &str| (line, column, name.to_owned());
    assert_eq!(places(&[4])?, [one(4, 3, "`false` becomes `true`")]);
    assert_eq!(
        places(&[8])?,
        [
            one(7, 3, "the condition is negated"),
            one(7, 5, "`&&` becomes `||`")
        ]
    );
    assert_eq!(places(&[2, 3, 5, 9])?, []);
    assert_eq!(places(&[])?, []);
    Ok(())
}

#[test]
fn test_files_generated_files_and_other_files_get_no_fault() -> Fine {
    let source = "const a = true;\n";
    assert_eq!(listed("src/a.ts", source)?.len(), 1);
    for file in [
        "src/a.test.ts",
        "src/a_spec.js",
        "node_modules/a/a.ts",
        "a.py",
        "a.d.ts",
    ] {
        assert_eq!(listed(file, source)?, [], "{file}");
    }
    assert_eq!(listed("a.ts", &format!("// @generated\n{source}"))?, []);
    Ok(())
}

#[test]
fn a_file_that_does_not_parse_is_an_error() {
    assert!(faults("a.ts", "if (", &BTreeSet::from([1])).is_err());
}

#[test]
fn a_fault_that_leaves_no_valid_source_is_not_made() -> Fine {
    let source = "const c = a < b > (d);";
    for fault in listed("a.ts", source)? {
        assert!(fault.planted(source).is_some());
    }
    Ok(())
}

#[test]
fn two_runs_give_the_same_list_in_the_order_of_place_and_kind() -> Fine {
    let source = "function f(a: boolean) {\n  if (a) return true;\n  return a && false;\n}\n";
    let first = listed("a.ts", source)?;
    assert_eq!(first, listed("a.ts", source)?);
    let order: Vec<usize> = first.iter().map(|fault| fault.range.start).collect();
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(order, sorted);
    assert!(first.len() > 4, "{first:?}");
    Ok(())
}

#[test]
fn one_run_takes_the_faults_in_turns_from_each_function_and_tells_how_many_are_left() -> Fine {
    let body = |name: &str, count: usize| {
        let lines = "  x(true);\n".repeat(count);
        format!("function {name}() {{\n{lines}}}\n")
    };
    let source = [body("a", 15), body("b", 2), body("c", 15)].concat();
    let all: Vec<(String, Fault)> = listed("a.ts", &source)?
        .into_iter()
        .map(|fault| ("a.ts".to_owned(), fault))
        .collect();
    let total = all.len();
    assert_eq!(total, 64);
    let (taken, left) = capped(all.clone());
    assert_eq!((taken.len(), left), (CAP, total - CAP));
    assert_eq!(capped(all.clone()).0, taken);
    let mut per_function = std::collections::BTreeMap::new();
    for (_, fault) in &taken {
        *per_function.entry(fault.function).or_insert(0) += 1;
    }
    let counts: Vec<i32> = per_function.into_values().collect();
    assert_eq!(counts, [8, 4, 8]);
    let order: Vec<usize> = taken.iter().map(|(_, fault)| fault.range.start).collect();
    assert!(order.is_sorted(), "{order:?}");
    let few = all.into_iter().take(3).collect::<Vec<_>>();
    assert_eq!(capped(few.clone()), (few, 0));
    Ok(())
}
