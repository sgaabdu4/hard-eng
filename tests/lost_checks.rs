mod program_file;
mod scratch;
mod ws;

use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, ready, text};

fn lost(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    let out = repo.run("check")?;
    let all = text(&out.stderr) + &text(&out.stdout);
    let found = all.lines().filter(|line| line.contains(" lost-check: "));
    Ok(found.map(str::to_owned).collect())
}

const TEST: &str = "packages/shared/src/money.test.ts";

#[test]
fn a_check_that_is_gone_from_a_test_that_stays_stops_and_another_value_does_not()
-> Result<(), Box<dyn Error>> {
    let repo = ready("lost-check")?;
    repo.edit(TEST, |text| {
        text.replace("(1234)", "(1235)").replace(
            "  expect(formatCents(total)).toBe(\"1.25\");\n",
            "  formatCents(total);\n",
        )
    })?;
    assert_eq!(
        lost(&repo)?,
        [format!(
            "{TEST}:8 lost-check: this test has fewer checks (1 before, 0 now). Keep the check, or write one as strong in this file. Gone: expect(formatCents(total)).toBe(\"1.25\") (switch-offs-added)"
        )]
    );
    repo.edit(TEST, |text| {
        text.replace(
            "  formatCents(total);\n",
            "  expect(formatCents(total)).toBe(\"1.26\");\n",
        )
    })?;
    assert_eq!(lost(&repo)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_check_goes_with_its_code_and_not_while_the_code_stays() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("lost-check-code")?;
    let code = "packages/shared/src/money.ts";
    let vat = "\nexport const vat = (cents: number) => cents * 2;\n";
    let check = "  expect(vat(1)).toBe(2);\n";
    repo.append(code, vat)?;
    repo.append(
        TEST,
        &format!("\ntest(\"tax\", () => {{\n  expect(toCents(1)).toBe(100);\n{check}}});\n"),
    )?;
    repo.edit(TEST, |text| text.replace("toCents }", "toCents, vat }"))?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "tax"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?.trim().to_owned();
    repo.edit(TEST, |text| {
        text.replace(check, "").replace(", vat }", " }")
    })?;
    assert_eq!(lost(&repo)?.len(), 1);
    assert_eq!(
        repo.records(&["switch-offs-added"])?["switch-offs-added"].result,
        Outcome::Failure
    );
    repo.edit(code, |text| text.replace(vat, ""))?;
    assert_eq!(lost(&repo)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_dart_test_goes_with_its_part_and_not_with_a_new_name_or_a_helper() -> Result<(), Box<dyn Error>>
{
    let mut repo = ready("lost-check-dart")?;
    let card = "class Card {\n  final int size = 4;\n  int get edge => size * 4;\n}\n";
    let test = "void main() {\n  test('card', () {\n    final card = Card();\n    expect(card.size, 4);\n  });\n}\n";
    let files = [
        ("lib/card.dart", card),
        ("lib/cart.dart", "class Cart {\n  int count = 0;\n}\n"),
        ("test/card_test.dart", test),
        (
            "test/cart_test.dart",
            "void main() {\n  test('cart', () {\n    final card = Card();\n    final cart = Cart(card);\n    expect(cart.count, 0);\n  });\n}\n",
        ),
    ];
    for (file, text) in files {
        let path = repo.root.join(file);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, text)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "cards"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?.trim().to_owned();

    fs::remove_file(repo.root.join("test/card_test.dart"))?;
    assert_eq!(lost(&repo)?.len(), 1, "the part stays");
    fs::write(
        repo.root.join("lib/card.dart"),
        card.replace("Card", "Tile"),
    )?;
    assert_eq!(lost(&repo)?.len(), 1, "a new name");
    fs::remove_file(repo.root.join("lib/card.dart"))?;
    assert_eq!(lost(&repo)?, Vec::<String>::new());
    fs::remove_file(repo.root.join("test/cart_test.dart"))?;
    let found = lost(&repo)?;
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found.iter().all(|line| line.contains("Test: cart")),
        "{found:?}"
    );
    Ok(())
}

fn dart_test(before: &str, tests: &[(&str, &str)]) -> String {
    let each = tests
        .iter()
        .map(|(name, body)| format!("  test('{name}', () {{ {body} }});\n"));
    format!(
        "void main() {{\n  {before}\n{}}}\n",
        each.collect::<String>()
    )
}

#[test]
fn a_dart_check_of_a_part_that_stays_does_not_go_with_a_helper() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("lost-check-helper")?;
    let old = "class OldTheme {\n  final int shade = 4;\n  int get dark => shade * 9;\n}\n";
    let stays = "class Order {\n  Order(this.theme);\n  final Object theme;\n  int total(int a) => a * 3;\n}\nclass Rates {\n  static int get high => 36;\n}\nextension Money on int {\n  int get cents => this * 100;\n}\nint price(int a) => a;\n";
    let left = dart_test("", &[("left", "Order(1); price(1); run(Host());")]);
    let cases = [
        (
            "by a variable",
            dart_test(
                "",
                &[(
                    "a",
                    "final order = Order(OldTheme()); expect(order.total(2), 6);",
                )],
            ),
            1,
        ),
        (
            "by the set-up",
            dart_test(
                "final theme = OldTheme(); final order = Order(theme);",
                &[("a", "expect(order.total(2), 6);")],
            ),
            1,
        ),
        (
            "set-up of no use",
            dart_test(
                "final theme = OldTheme();",
                &[("a", "expect(Order(1).total(2), 6);")],
            ),
            1,
        ),
        (
            "by a function",
            dart_test("", &[("a", "run(OldTheme()); expect(price(2), 2);")]),
            1,
        ),
        (
            "by a helper",
            dart_test(
                "Order make() => Order(OldTheme());",
                &[("a", "run(OldTheme()); expect(make().total(2), 6);")],
            ),
            1,
        ),
        (
            "the last of a static value",
            dart_test("", &[("a", "run(OldTheme()); expect(size, Rates.high);")]),
            1,
        ),
        (
            "the last of an extension",
            dart_test("", &[("a", "run(OldTheme()); expect(size, 5.cents);")]),
            1,
        ),
        (
            "given to a part that stays",
            dart_test("", &[("a", "run(Order(OldTheme())); expect(find(2), 6);")]),
            1,
        ),
        (
            "found by a text that stays",
            dart_test(
                "",
                &[("a", "run(OldTheme()); expect(find.text(price(2)), 6);")],
            ),
            0,
        ),
        (
            "the part itself",
            dart_test("", &[("a", "expect(OldTheme().dark, 36);")]),
            0,
        ),
        (
            "the part around another",
            dart_test(
                "late OldTheme old; setUp(() { old = OldTheme(Order(1)); });",
                &[("a", "run(old); expect(find(2), 6);")],
            ),
            0,
        ),
    ];
    let file = |at: usize| format!("test/case_{at}_test.dart");
    let texts = cases
        .iter()
        .enumerate()
        .map(|(at, (_, text, _))| (file(at), text.as_str()));
    let fixed = [
        ("lib/old.dart", old),
        ("lib/stays.dart", stays),
        ("test/left_test.dart", &left),
    ];
    let fixed = fixed.map(|(file, text)| (file.to_owned(), text));
    for (file, text) in texts.chain(fixed) {
        let path = repo.root.join(file);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, text)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "orders"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?.trim().to_owned();
    fs::remove_file(repo.root.join("lib/old.dart"))?;
    for at in 0..cases.len() {
        fs::remove_file(repo.root.join(file(at)))?;
    }
    let out = repo.run("check")?;
    let said = text(&out.stderr) + &text(&out.stdout);
    let count = |at: usize| {
        let lines = said.lines().filter(|line| line.contains(" lost-check: "));
        lines.filter(|line| line.starts_with(&file(at))).count()
    };
    for (at, (name, _, expected)) in cases.iter().enumerate() {
        assert_eq!(count(at), *expected, "{name}\n{said}");
    }
    let note = "switch-offs-added: 3 removed tests gone together with the tested part: test/case_10_test.dart: a; test/case_8_test.dart: a; test/case_9_test.dart: a";
    assert!(said.contains(note), "{said}");
    Ok(())
}

#[test]
fn a_dart_test_file_can_go_when_an_untouched_file_of_its_name_has_the_same_test_with_each_check()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("lost-check-copy")?;
    let address = "class Address {\n  Address(this.line);\n  final String line;\n  String get short => line.split(',').first;\n}\n";
    let checks = "final a = Address('1 Road, Town'); expect(a.short, '1 Road'); expect(a.line, '1 Road, Town');";
    let kept = dart_test("", &[("short line", checks), ("more", "expect(1, 1);")]);
    let files = [
        ("packages/kit/lib/address.dart", address),
        ("packages/kit/test/address_test.dart", kept.as_str()),
        ("functions/site/lib/address.dart", address),
    ];
    for (file, text) in files {
        let path = repo.root.join(file);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, text)?;
    }
    let copy = "functions/site/test/address_test.dart";
    for (body, title, stops) in [
        (checks, "short line", false),
        // One check less than the copy is still the copy.
        (
            "final a = Address('1 Road, Town'); expect(a.short, '1 Road');",
            "short line",
            false,
        ),
        // A check that the other test lacks, or another title, is no copy.
        (
            &*format!("{checks} expect(a.short.length, 6);"),
            "short line",
            true,
        ),
        (checks, "first part", true),
    ] {
        let path = repo.root.join(copy);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(&path, dart_test("", &[(title, body)]))?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-qm", "copies"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?.trim().to_owned();
        fs::remove_file(&path)?;
        let found = lost(&repo)?;
        assert_eq!(
            found.len(),
            usize::from(stops),
            "{title}: {body}: {found:?}"
        );
    }
    Ok(())
}

/// Runs `check` with a git on the `PATH` that writes down each start, and gives what it said and the starts.
fn counted_check(repo: &Repo) -> Result<(String, String), Box<dyn Error>> {
    let counting = repo.root.with_file_name("counting");
    let log = counting.join("started");
    fs::create_dir_all(&counting)?;
    let path = std::env::var("PATH")?;
    program_file::program_file(
        &counting.join("git"),
        &format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nPATH='{path}'\nexec git \"$@\"\n",
            hard_eng::git::path_text(&log)?
        ),
    )?;
    let path = format!("{}:{path}", hard_eng::git::path_text(&counting)?);
    let out = repo.run_with_env("check", &[("PATH", path.as_str())])?;
    let all = text(&out.stderr) + &text(&out.stdout);
    Ok((all, fs::read_to_string(&log)?))
}

#[test]
fn a_test_edit_that_loses_no_check_looks_for_no_revert() -> Result<(), Box<dyn Error>> {
    let repo = ready("lost-check-no-walk")?;
    repo.edit(TEST, |text| text.replace("(1234)", "(1235)"))?;
    let (all, started) = counted_check(&repo)?;
    assert!(!all.contains(" lost-check: "), "{all}");
    assert!(started.contains("write-tree"), "{started}");
    assert!(!started.contains("rev-list --first-parent"), "{started}");
    Ok(())
}

/// The first parents of the base come from the start of Git that reads the old texts of the tests.
#[test]
fn a_lost_check_looks_for_a_revert_with_no_start_of_git_of_its_own() -> Result<(), Box<dyn Error>> {
    let repo = ready("lost-check-walk")?;
    repo.edit(TEST, |text| {
        text.replace(
            "  expect(formatCents(total)).toBe(\"1.25\");\n",
            "  formatCents(total);\n",
        )
    })?;
    let (all, started) = counted_check(&repo)?;
    assert!(all.contains(" lost-check: "), "{all}");
    assert!(!started.contains("rev-list --first-parent"), "{started}");
    assert!(started.lines().count() <= 29, "{started}");
    Ok(())
}

#[test]
fn a_revert_to_a_recent_base_commit_keeps_no_lost_check_and_other_jobs_still_judge()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("lost-check-undo")?;
    let check = "  expect(toCents(0.5)).toBe(50);\n";
    repo.edit(TEST, |text| {
        text.replace("toBe(1234);\n", &format!("toBe(1234);\n{check}"))
    })?;
    git(&repo.root, &["commit", "-qam", "stronger"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?.trim().to_owned();
    git(&repo.root, &["revert", "--no-edit", "HEAD"])?;
    let out = repo.run("check")?;
    let all = text(&out.stderr) + &text(&out.stdout);
    assert!(!all.contains(" lost-check: "), "{all}");
    let undone = format!("this undoes {}", repo.base.get(..9).unwrap_or_default());
    assert!(all.contains(&undone), "{all}");
    fs::remove_dir_all(&repo.records)?;
    let again = repo.run("check")?;
    let again = text(&again.stderr) + &text(&again.stdout);
    assert!(
        again.contains(&undone),
        "a stored result tells the undo too: {again}"
    );
    repo.edit(TEST, |text| {
        text.replace("toBe(\"-3.50\")", "toBe(\"-3.5\")")
    })?;
    repo.edit(TEST, |text| {
        text.replace(
            "  expect(formatCents(total)).toBe(\"1.25\");\n",
            "  formatCents(total);\n",
        )
    })?;
    assert_eq!(lost(&repo)?.len(), 2, "a revert and more keeps the base");

    let mut repo = ready("lost-check-undo-switch")?;
    let code = "packages/shared/src/money.ts";
    repo.append(code, "// @ts-ignore\nexport const loose = 1;\n")?;
    git(&repo.root, &["commit", "-qam", "loose"])?;
    repo.edit(code, |text| text.replace("// @ts-ignore\n", ""))?;
    repo.edit(TEST, |text| {
        text.replace("toBe(1234);\n", &format!("toBe(1234);\n{check}"))
    })?;
    git(&repo.root, &["commit", "-qam", "tight"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?.trim().to_owned();
    git(&repo.root, &["revert", "--no-edit", "HEAD"])?;
    let out = repo.run("check")?;
    let all = text(&out.stderr) + &text(&out.stdout);
    assert!(all.contains("this undoes"), "{all}");
    assert!(
        all.contains("switch-off"),
        "the restored switch-off is judged: {all}"
    );
    Ok(())
}
