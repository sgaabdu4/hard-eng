mod locks;
mod scratch;
mod ws;

use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use std::path::Path;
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

fn put(root: &Path, relative: &str, body: &str) -> Result<(), Box<dyn Error>> {
    let path = root.join(relative);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, body)?;
    Ok(())
}

/// What `check` says on the lines that start with `start`.
fn told_by_check(repo: &Repo, start: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let out = repo.run("check")?;
    let all = text(&out.stdout) + &text(&out.stderr);
    let lines = all.lines().filter(|line| line.starts_with(start));
    Ok(lines.map(str::to_owned).collect())
}

#[test]
fn a_removed_text_that_a_browser_test_still_looks_for_is_named_with_its_line()
-> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-lost-text")?;
    let manifest = repo.root.join("packages/shared/package.json");
    let mut all: serde_json::Value = serde_json::from_str(&fs::read_to_string(&manifest)?)?;
    all["scripts"]["test:ui"] = "playwright test".into();
    all["devDependencies"]["@playwright/test"] = "1.61.0".into();
    fs::write(&manifest, serde_json::to_string_pretty(&all)? + "\n")?;
    let page = "packages/app-two/src/page.tsx";
    let journey = "packages/shared/e2e/home.spec.ts";
    let screen = |title: &str| {
        format!(
            "export const page = [\"{title}\", \"Open the door\", \"Old hint\", \"Typed name\"];\n"
        )
    };
    put(&repo.root, page, &screen("A calm start"))?;
    put(
        &repo.root,
        "packages/app-two/src/other.ts",
        "export const other = \"Please OPEN  the door now\";\n",
    )?;
    let spec = [
        "import { expect, test } from \"@playwright/test\";",
        "test(\"A calm start\", async ({ page }) => {",
        "  await page.getByLabel(\"Who\").fill(\"Typed name\");",
        "  await expect(page.getByText(\"Typed name\")).toBeVisible();",
        "  await expect(page.getByText(\"Old hint\")).toHaveCount(0);",
        "  const hint = page.getByText(\"Old hint\");",
        "  await expect(hint).not.toBeVisible();",
        "  await page.getByRole(\"button\", { name: /open the door/i }).click();",
        "  await expect(page.getByRole(\"heading\", { name: \"A calm start\" })).toBeVisible();",
        "});",
        "",
    ];
    put(&repo.root, journey, &spec.join("\n"))?;
    locks::commit_matching_lock(&mut repo)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "a journey"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let told = |command: &str| -> Result<Vec<String>, Box<dyn Error>> {
        let out = repo.run(command)?;
        let all = text(&out.stdout) + &text(&out.stderr);
        let lines = all.lines().filter(|line| line.contains("still look"));
        Ok(lines.map(str::to_owned).collect())
    };
    put(
        &repo.root,
        page,
        "export const page = [\"A quick start\"];\n",
    )?;
    let line = format!(
        "not judged by tests: the change takes the text \"A calm start\" out of the sources, and {journey}:9 still \
         looks for it. No job here starts that test, so change the test too, or give the text back"
    );
    assert_eq!(told("check")?, [line.as_str()]);
    assert_eq!(told("verify")?, [line.as_str()]);
    // The test writes the text itself.
    let seed = "packages/shared/e2e/seed.ts";
    put(
        &repo.root,
        seed,
        "export const seed = { title: \"A calm start\" };\n",
    )?;
    assert_eq!(told("check")?, Vec::<String>::new());
    fs::remove_file(repo.root.join(seed))?;
    put(
        &repo.root,
        "packages/app-two/src/title.json",
        "{\"title\": \"A calm start\"}\n",
    )?;
    assert_eq!(told("check")?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_new_read_by_rpc_that_no_client_sends_again_is_named() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-repeat-reads")?;
    let sql = "create function seen() returns int language sql stable as $$ select 1 $$;\n\
               create function send() returns void language sql as $$ select 1 $$;\n";
    put(&repo.root, "supabase/migrations/1_first.sql", sql)?;
    let file = "packages/app-two/src/read.ts";
    let old = "declare const db: { rpc(name: string, args?: object, how?: object): void };\n\
               db.rpc(\"seen\");\n";
    put(&repo.root, file, old)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "a read"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let good = format!("{old}db.rpc(\"send\");\ndb.rpc(\"seen\", {{}}, {{ get: true }});\n");
    put(&repo.root, file, &good)?;
    assert_eq!(told_by_check(&repo, "supabase:")?, Vec::<String>::new());
    put(&repo.root, file, &format!("{good}db.rpc(\"seen\");\n"))?;
    let told = told_by_check(&repo, "supabase:")?;
    assert_eq!(told.len(), 1, "{told:?}");
    let want = format!("supabase: {file}:5 calls rpc(\"seen\"), a function that only reads");
    assert!(told.iter().all(|line| line.starts_with(&want)), "{told:?}");
    Ok(())
}

#[test]
fn a_copy_of_a_colour_that_left_the_design_is_named_with_its_line() -> Result<(), Box<dyn Error>> {
    let mut repo = ready("verify-old-colours")?;
    let sheet = "packages/app-two/src/theme.css";
    let theme = |brand: &str| format!(":root {{\n  --brand: {brand};\n  --calm: #225588;\n}}\n");
    put(&repo.root, sheet, &theme("#5a2d75"))?;
    let icon = "packages/app-two/public/icon.svg";
    put(
        &repo.root,
        icon,
        "<svg xmlns=\"http://www.w3.org/2000/svg\">\n<path fill=\"#5A2D75\"/>\n</svg>\n",
    )?;
    put(
        &repo.root,
        "packages/app-two/src/mail.ts",
        "export const mail = \"<p style='color:#225588;background:#5a2d75'>\";\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "a brand"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&repo.root, sheet, &theme("#0f766e"))?;
    let line = format!(
        "old colour: the change takes #5a2d75 out of the design, and a copy still stands in {icon}:2, \
         packages/app-two/src/mail.ts:1. Give each the new colour, or name the old one in DESIGN.md"
    );
    assert_eq!(told_by_check(&repo, "old colour")?, [line]);
    // The same colour as a function is no new colour, and a colour that goes over to another file is there now.
    put(&repo.root, sheet, &theme("rgb(90 45 117)"))?;
    assert_eq!(told_by_check(&repo, "old colour")?, Vec::<String>::new());
    let moved = "packages/app-two/src/theme.ts";
    put(&repo.root, sheet, ":root {\n  --calm: #225588;\n}\n")?;
    assert_eq!(told_by_check(&repo, "old colour")?.len(), 1);
    put(&repo.root, moved, "export const brand = \"#5a2d75\";\n")?;
    assert_eq!(told_by_check(&repo, "old colour")?, Vec::<String>::new());
    fs::remove_file(repo.root.join(moved))?;
    let kept = theme("#0f766e").replace("--calm", "--was: #5a2d75;\n  --calm");
    put(&repo.root, sheet, &kept)?;
    assert_eq!(told_by_check(&repo, "old colour")?, Vec::<String>::new());
    Ok(())
}
