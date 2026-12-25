//! An old type error stops nothing, and each type error that the change brings stops it, also in a file that it leaves alone.
use super::super::ws::{Repo, git, ready, text};
use super::Fine;
use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;

const OLD: &str = "packages/shared/src/old.ts";
const TWO: &str = "export const size: number = \"a\";\nexport const width: number = 2;\n";
const NOTE: &str = "js-types: 1 old finding on lines that this change did not add, with the same finding there on the base commit: packages/shared/src/old.ts:";
const TEXT: &str = "packages/shared/src/text.ts";
const INVOICE: &str = "packages/app-one/src/invoice.ts";
const SUMMARY: &str = "packages/consumer/src/summary.ts";

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "old"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn project(name: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    fs::write(repo.root.join(OLD), TWO)?;
    commit(&mut repo)?;
    Ok(repo)
}

fn check(repo: &Repo) -> Result<(bool, String), Box<dyn Error>> {
    let out = repo.run("check")?;
    Ok((out.status.success(), text(&out.stdout) + &text(&out.stderr)))
}

/// The third run asks the store, and the fourth has another tree with the stored answer of the base.
#[test]
fn an_old_error_stops_no_change_in_its_package_also_from_a_stored_result() -> Fine {
    let repo = project("types-old")?;
    for size in [8, 8, 8, 9] {
        repo.append(TEXT, &format!("export const size{size} = {size};\n"))?;
        let (passed, said) = check(&repo)?;
        assert!(passed && said.contains(&format!("{NOTE}1 TS2322")), "{said}");
        git(&repo.root, &["checkout", "-q", TEXT])?;
    }
    Ok(())
}

#[test]
fn an_old_error_in_the_changed_file_is_old_on_its_own_line_only() -> Fine {
    let repo = project("types-line")?;
    let line = "export const height: number = \"a\";\n";
    for (now, passes) in [
        (format!("export const more = 1;\n{TWO}"), true),
        (format!("{TWO}{line}"), false),
        (TWO.replace("width: number = 2", "width: number = \"a\""), false),
        (TWO.replace("size", "sizes"), false),
        (TWO.replace("\"a\"", "2").replace("= 2;\nexport const width: number = 2", "= 2;\nexport const width: number = \"a\""), false),
    ] {
        fs::write(repo.root.join(OLD), &now)?;
        let (passed, said) = check(&repo)?;
        assert_eq!(passed, passes, "{now}\n{said}");
    }
    Ok(())
}

/// The package of the base must see the other package as it was too, not as it is now.
#[test]
fn an_error_that_the_change_causes_in_another_file_stops_it() -> Fine {
    let repo = project("types-caused")?;
    let invoice = fs::read_to_string(repo.root.join(INVOICE))?;
    let other = invoice.replace("amount: number", "amount: string");
    assert_ne!(invoice, other);
    let link = repo.root.join("packages/consumer/node_modules/@fixture/app-one");
    let tests = "packages/consumer/src/summary.test.ts:";
    let _ = SUMMARY;
    for is_whole_path in [false, true] {
        if is_whole_path {
            fs::remove_file(&link)?;
            symlink(repo.root.join("packages/app-one"), &link)?;
        }
        fs::write(repo.root.join(INVOICE), &other)?;
        let (passed, said) = check(&repo)?;
        assert!(!passed && said.contains(tests), "{is_whole_path}: {said}");
    }
    Ok(())
}

#[test]
fn an_error_of_changed_type_settings_stops_the_change() -> Fine {
    let mut repo = project("types-settings")?;
    fs::write(repo.root.join(OLD), "export const now = Bun.version;\n")?;
    commit(&mut repo)?;
    let file = "tsconfig.base.json";
    let settings = fs::read_to_string(repo.root.join(file))?;
    fs::write(repo.root.join(file), settings.replace("\"types\": [\"bun\"]", "\"types\": []"))?;
    let (passed, said) = check(&repo)?;
    assert!(!passed && said.contains(&format!("{OLD}:1")), "{said}");
    Ok(())
}
