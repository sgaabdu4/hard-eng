mod scratch;
mod ws;

use hard_eng::record::Outcome;
use std::error::Error;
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
