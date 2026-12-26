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
        assert!(
            passed && said.contains(&format!("{NOTE}1 TS2322")),
            "{said}"
        );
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
        (
            TWO.replace("width: number = 2", "width: number = \"a\""),
            false,
        ),
        (TWO.replace("size", "sizes"), false),
        (
            TWO.replace("\"a\"", "2").replace(
                "= 2;\nexport const width: number = 2",
                "= 2;\nexport const width: number = \"a\"",
            ),
            false,
        ),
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
    let link = repo
        .root
        .join("packages/consumer/node_modules/@fixture/app-one");
    let tests = "packages/consumer/src/summary.test.ts:";
    for is_whole_path in [false, true] {
        if is_whole_path {
            fs::remove_file(&link)?;
            symlink(repo.root.join("packages/app-one"), &link)?;
        }
        fs::write(repo.root.join(INVOICE), &other)?;
        let (passed, said) = check(&repo)?;
        let is_named = |line: &str| line.starts_with(tests) && line.ends_with("(js-types)");
        assert!(
            !passed && said.lines().any(is_named),
            "{is_whole_path}: {said}"
        );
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
    fs::write(
        repo.root.join(file),
        settings.replace("\"types\": [\"bun\"]", "\"types\": []"),
    )?;
    let (passed, said) = check(&repo)?;
    assert!(!passed && said.contains(&format!("{OLD}:1")), "{said}");
    Ok(())
}

/// The base commit gets the packages of its own lock file.
#[test]
fn an_old_error_stays_old_when_the_change_touches_a_package_file() -> Fine {
    let repo = project("types-packages")?;
    let file = "packages/app-one/package.json";
    let other = |text: String| text.replace("\"version\": \"1.0.0\"", "\"version\": \"1.0.1\"");
    let before = fs::read_to_string(repo.root.join(file))?;
    repo.edit(file, other)?;
    assert_ne!(before, fs::read_to_string(repo.root.join(file))?);
    repo.append(TEXT, "export const size = 8;\n")?;
    let (_, said) = check(&repo)?;
    assert!(said.contains(&format!("{NOTE}1 TS2322")), "{said}");
    Ok(())
}

#[test]
fn an_old_error_of_a_file_that_the_change_brings_into_the_format_is_old() -> Fine {
    let mut repo = project("types-reformat")?;
    let wide = "\n\nexport const size: number  =  \"a\"\nexport const width: number  =  2\n";
    fs::write(repo.root.join(OLD), wide)?;
    commit(&mut repo)?;
    fs::write(repo.root.join(OLD), TWO)?;
    let (passed, said) = check(&repo)?;
    assert!(
        passed && said.contains(&format!("{NOTE}1 TS2322")),
        "{said}"
    );
    Ok(())
}

/// Git ignores the file, so the checkout of the base commit gets the one of now.
#[test]
fn an_error_that_the_change_brings_beside_a_written_file_stops_it() -> Fine {
    let mut repo = project("types-written")?;
    fs::write(repo.root.join(".gitignore"), "node_modules\nmade.ts\n")?;
    let made = "packages/shared/src/made.ts";
    fs::write(repo.root.join(made), "export const made: number = 1;\n")?;
    let user = "packages/shared/src/user.ts";
    let old = "import { made } from \"./made\";\nexport const text: string = made;\n";
    fs::write(repo.root.join(user), old)?;
    commit(&mut repo)?;
    repo.append(TEXT, "export const size = 8;\n")?;
    let (passed, said) = check(&repo)?;
    assert!(
        passed && said.contains("js-types: 2 old findings"),
        "{said}"
    );
    repo.append(user, "export const more: string = made;\n")?;
    let (passed, said) = check(&repo)?;
    let is_right = said.contains(&format!("{user}:3")) && said.contains("js-types: 2 old findings");
    assert!(!passed && is_right, "{said}");
    Ok(())
}

/// The compiler names the file of a type with its whole path, and the base commit lies in another folder.
#[test]
fn an_old_error_whose_words_name_a_file_is_old() -> Fine {
    let mut repo = project("types-path")?;
    fs::remove_file(repo.root.join(OLD))?;
    let folder = repo.root.join("packages/shared/src");
    fs::write(
        folder.join("a.ts"),
        "export interface Size {\n  readonly a: number;\n}\n",
    )?;
    fs::write(
        folder.join("b.ts"),
        "export interface Size {\n  readonly b: number;\n}\n",
    )?;
    let both = "import type { Size as A } from \"./a\";\nimport type { Size as B } from \"./b\";\n\nexport const same = (one: A): B => one;\n";
    fs::write(repo.root.join(OLD), both)?;
    commit(&mut repo)?;
    repo.append(TEXT, "export const size = 8;\n")?;
    let (passed, said) = check(&repo)?;
    assert!(passed && said.contains(NOTE), "{said}");
    Ok(())
}

/// Two files of the package: the change edits the first one, and the second one stays.
fn pair(name: &str, first: &str, second: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = project(name)?;
    fs::write(repo.root.join(OLD), first)?;
    let user = "packages/shared/src/user.ts";
    fs::write(repo.root.join(user), second)?;
    commit(&mut repo)?;
    repo.append(TEXT, "export const size = 8;\n")?;
    let (passed, said) = check(&repo)?;
    assert!(passed && said.contains("js-types: 1 old finding"), "{said}");
    Ok(repo)
}

#[test]
fn another_argument_or_another_reason_on_the_same_line_is_no_old_error() -> Fine {
    let call = "import { join } from \"./old\";\n\nexport const call = (left: string, right: string): string => join(left, right);\n";
    let of = |parameters: &str| {
        format!(
            "export function join({parameters}): string {{\n  return `${{size}}${{name}}`;\n}}\n"
        )
    };
    let shape = |a: &str, b: &str| {
        format!(
            "export interface Mine {{\n  readonly a: string;\n  readonly b: string;\n}}\n\nexport interface Shape {{\n  readonly a: {a};\n  readonly b: {b};\n}}\n"
        )
    };
    let make = "import type { Mine, Shape } from \"./old\";\n\nexport const make = (mine: Mine): Shape => mine;\n";
    for (name, second, first, now) in [
        (
            "types-column",
            call,
            of("size: number, name: string"),
            of("name: string, size: number"),
        ),
        (
            "types-reason",
            make,
            shape("number", "string"),
            shape("string", "number"),
        ),
    ] {
        let repo = pair(name, &first, second)?;
        fs::write(repo.root.join(OLD), now)?;
        let (passed, said) = check(&repo)?;
        assert!(
            !passed && said.contains("packages/shared/src/user.ts:3"),
            "{name}: {said}"
        );
    }
    Ok(())
}

#[test]
fn the_line_of_a_repaired_function_in_a_new_one_is_new() -> Fine {
    let mut repo = project("types-block")?;
    let of = |name: &str, line: &str| {
        format!("export function {name}(value: string): number {{\n  {line}\n}}\n")
    };
    fs::write(repo.root.join(OLD), of("size", "return value;"))?;
    commit(&mut repo)?;
    let (size, width) = (
        of("size", "return value.length;"),
        of("width", "return value;"),
    );
    for (text, line) in [
        (format!("{size}\n{width}"), 6),
        (format!("{width}\n{size}"), 2),
    ] {
        fs::write(repo.root.join(OLD), text)?;
        let (passed, said) = check(&repo)?;
        assert!(!passed && said.contains(&format!("{OLD}:{line}")), "{said}");
    }
    Ok(())
}

/// Each base commit and each state of the ignored files has an answer of its own.
#[test]
fn the_stored_errors_are_those_of_this_base_and_of_these_files() -> Fine {
    let mut repo = project("types-key")?;
    fs::write(repo.root.join(".gitignore"), "node_modules\nmade.ts\n")?;
    let made = repo.root.join("packages/shared/src/made.ts");
    fs::write(&made, "export const made: string = \"a\";\n")?;
    let user = "packages/shared/src/user.ts";
    let text = "import { made } from \"./made\";\n\nexport const text: string = made;\n";
    fs::write(repo.root.join(user), text)?;
    commit(&mut repo)?;
    repo.append(TEXT, "export const size = 8;\n")?;
    let (passed, said) = check(&repo)?;
    assert!(passed && said.contains(NOTE), "{said}");
    fs::write(&made, "export const made: number = 1;\n")?;
    let (passed, said) = check(&repo)?;
    assert!(
        passed && said.contains("js-types: 2 old findings"),
        "{said}"
    );
    fs::write(&made, "export const made: string = \"a\";\n")?;
    fs::write(repo.root.join(OLD), TWO.replace("\"a\"", "2"))?;
    commit(&mut repo)?;
    fs::write(repo.root.join(OLD), TWO)?;
    let (passed, said) = check(&repo)?;
    assert!(!passed && said.contains(&format!("{OLD}:1")), "{said}");
    Ok(())
}

#[test]
fn with_too_many_ignored_files_or_refused_settings_on_the_base_commit_no_error_is_old() -> Fine {
    let mut repo = project("types-many")?;
    fs::write(repo.root.join(".gitignore"), "node_modules\nmade/\n")?;
    commit(&mut repo)?;
    let made = repo.root.join("packages/shared/made");
    fs::create_dir(&made)?;
    for number in 0..=2000 {
        fs::write(made.join(format!("a{number}.ts")), "export {};\n")?;
    }
    repo.append(TEXT, "export const size = 8;\n")?;
    let (passed, said) = check(&repo)?;
    assert!(!passed && said.contains(&format!("{OLD}:1")), "{said}");
    fs::remove_dir_all(&made)?;

    let file = "packages/shared/tsconfig.json";
    let good = fs::read_to_string(repo.root.join(file))?;
    fs::write(
        repo.root.join(file),
        "{ \"compilerOptions\": { \"strict\": 7 } }\n",
    )?;
    commit(&mut repo)?;
    fs::write(repo.root.join(file), good)?;
    let (passed, said) = check(&repo)?;
    assert!(!passed && said.contains(&format!("{OLD}:1")), "{said}");
    Ok(())
}
