use super::bump::bump;
use super::faults::{NONE_KNOWN, store_list};
use super::full;
use super::ws::{Repo, git, program, ready, repo, text};
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;

type Fine = Result<(), Box<dyn Error>>;

struct Said {
    code: Option<i32>,
    text: String,
}

fn version_only(repo: &Repo, words: &[&str]) -> Result<Said, Box<dyn Error>> {
    let out = program()?
        .arg("version-only")
        .args(words)
        .current_dir(&repo.root)
        .output()?;
    Ok(Said {
        code: out.status.code(),
        text: format!("{}{}", text(&out.stdout), text(&out.stderr)),
    })
}

fn put(repo: &Repo, file: &str, content: &str) -> Fine {
    let path = repo.root.join(file);
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    Ok(fs::write(path, content)?)
}

const YES: &str = "hard-eng version-only: yes, this change only moves versions
  bun.lock: @types/bun 1.4.5 -> 1.4.6
  bun.lock: bun-types 1.4.5 -> 1.4.6
  package.json: @types/bun 1.4.5 -> 1.4.6
";

#[test]
fn the_command_judges_the_files_of_now_and_the_commits() -> Fine {
    let repo = repo("version-only-yes", false)?;
    let base = ["--base", &repo.base];
    let none = version_only(&repo, &base)?;
    assert_eq!(none.code, Some(1), "{}", none.text);
    assert_eq!(none.text, "hard-eng version-only: no. . no file changes\n");
    bump(&repo, "", "1.4.6")?;
    let open = version_only(&repo, &base)?;
    assert_eq!((open.code, open.text.as_str()), (Some(0), YES));
    git(&repo.root, &["commit", "-qam", "bump"])?;
    let done = version_only(&repo, &[&base[..], &["--root", "packages/shared"]].concat())?;
    assert_eq!((done.code, done.text.as_str()), (Some(0), YES));
    Ok(())
}

type Edit = fn(&Repo) -> Fine;

#[test]
fn a_change_beside_the_versions_makes_a_no_that_names_the_file() -> Fine {
    let other = "is no package file or lock file that the program can judge";
    let rows: [(&str, Edit, String); 7] = [
        (
            "source",
            |repo| repo.append("packages/shared/src/money.ts", "// more\n"),
            format!("packages/shared/src/money.ts {other}"),
        ),
        (
            "workflow",
            |repo| put(repo, ".github/workflows/ci.yml", "name: ci\n"),
            ".github/workflows/ci.yml is added, deleted or has another mode".into(),
        ),
        (
            "new",
            |repo| put(repo, "packages/new/package.json", "{}\n"),
            "packages/new/package.json is added, deleted or has another mode".into(),
        ),
        (
            "gone",
            |repo| {
                Ok(fs::remove_file(
                    repo.root.join("packages/app-two/package.json"),
                )?)
            },
            "packages/app-two/package.json is added, deleted or has another mode".into(),
        ),
        (
            "mode",
            |repo| {
                let file = repo.root.join("package.json");
                Ok(fs::set_permissions(
                    file,
                    fs::Permissions::from_mode(0o755),
                )?)
            },
            "package.json is added, deleted or has another mode".into(),
        ),
        (
            "bytes",
            |repo| {
                Ok(fs::write(
                    repo.root.join("packages/app-two/package.json"),
                    b"{\"a\":\"\xff\"}",
                )?)
            },
            "packages/app-two/package.json cannot be read as text on both sides".into(),
        ),
        (
            "old-lock",
            |repo| {
                git(&repo.root, &["checkout", "-q", "bun.lock"])?;
                Ok(())
            },
            "bun.lock does not hold the devDependencies of the workspace .".into(),
        ),
    ];
    for (name, change, why) in rows {
        let repo = repo(&format!("version-only-{name}"), false)?;
        bump(&repo, "", "1.4.6")?;
        change(&repo)?;
        let said = version_only(&repo, &["--base", &repo.base])?;
        assert_eq!(said.code, Some(1), "{name}: {}", said.text);
        assert_eq!(
            said.text,
            format!("hard-eng version-only: no. {why}\n"),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn what_cannot_be_judged_has_the_code_two() -> Fine {
    let repo = repo("version-only-words", false)?;
    for words in [
        &[][..],
        &["--base"],
        &["--root", "."],
        &["--base", "HEAD", "--base", "HEAD"],
        &["--base", "HEAD", "--kind", "small"],
    ] {
        let said = version_only(&repo, words)?;
        assert_eq!(said.code, Some(2), "{words:?}: {}", said.text);
        let usage = "usage: hard-eng version-only --base <commit> [--root <dir>]\n";
        assert_eq!(said.text, usage, "{words:?}");
    }
    let said = version_only(&repo, &["--base", "no-such-commit"])?;
    assert_eq!(said.code, Some(2), "{}", said.text);
    assert!(
        said.text.starts_with("hard-eng: not known: "),
        "{}",
        said.text
    );
    Ok(())
}

#[test]
fn a_package_that_is_too_young_is_refused_by_its_job_and_not_by_the_judge() -> Fine {
    let mut repo = ready("version-only-young")?;
    store_list(&repo.xdg, NONE_KNOWN, 0)?;
    repo.edit("package.json", |text| {
        text.replacen("{", r#"{ "dependencies": { "mover": "8.0.0" },"#, 1)
    })?;
    repo.edit("bun.lock", |text| {
        let name = r#""name": "ts-workspace-fixture","#;
        let own = format!(r#"{name} "dependencies": {{ "mover": "8.0.0" }},"#);
        let table = "\"packages\": {\n";
        let entry =
            format!("{table}    \"mover\": [\"mover@8.0.0\", \"\", {{}}, \"sha512-mover800\"],\n");
        text.replacen(name, &own, 1).replacen(table, &entry, 1)
    })?;
    git(&repo.root, &["commit", "-qam", "mover"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    for (version, digest, is_fine) in [
        ("8.1.0", "sha512-mover810", true),
        ("9.0.0", "sha512-mover900", false),
    ] {
        git(&repo.root, &["checkout", "-q", "."])?;
        repo.edit("package.json", |text| text.replace("8.0.0", version))?;
        repo.edit("bun.lock", |text| {
            text.replace("8.0.0", version)
                .replace("sha512-mover800", digest)
        })?;
        let said = version_only(&repo, &["--base", &repo.base])?;
        assert_eq!(said.code, Some(0), "{}", said.text);
        let refreshed = program()?
            .args(["packages", "refresh", "--base", &repo.base])
            .env("XDG_DATA_HOME", &repo.xdg)
            .current_dir(&repo.root)
            .output()?;
        assert!(refreshed.status.success(), "{}", text(&refreshed.stderr));
        let checked = repo.run("check")?;
        let told = format!("{}{}", text(&checked.stdout), text(&checked.stderr));
        let young = told.contains("mover@9.0.0: published") && told.contains("(packages)");
        assert_eq!(young, !is_fine, "{told}");
        let records = repo.records(&["packages"])?;
        let result = records.get("packages").map(|record| record.result);
        let wanted = if is_fine {
            Outcome::Success
        } else {
            Outcome::Failure
        };
        assert_eq!(result, Some(wanted), "{told}");
        fs::remove_dir_all(&repo.records)?;
        assert_eq!(checked.status.success(), is_fine, "{told}");
    }
    Ok(())
}

#[test]
fn a_lock_of_deno_that_stays_behind_is_read_too() -> Fine {
    let mut repo = repo("version-only-deno", false)?;
    let settings = |version: &str| format!(r#"{{ "imports": {{ "a": "npm:a@{version}" }} }}"#);
    let lock = |version: &str, hash: &str| {
        format!(
            r#"{{ "version": "5", "specifiers": {{ "npm:a@{version}": "{version}" }},
              "npm": {{ "a@{version}": {{ "integrity": "sha512-{hash}" }} }},
              "workspace": {{ "members": {{ "m": {{ "dependencies": ["npm:a@{version}"] }} }} }} }}"#
        )
    };
    put(&repo, "tools/m/deno.json", &settings("1.0.0"))?;
    put(&repo, "tools/deno.lock", &lock("1.0.0", &full("‹h1›")))?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "deno"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(&repo, "tools/m/deno.json", &settings("1.1.0"))?;
    let behind = version_only(&repo, &["--base", &repo.base])?;
    let why = "tools/deno.lock does not hold the import npm:a@1.1.0 of tools/m/deno.json";
    let no = format!("hard-eng version-only: no. {why}\n");
    assert_eq!((behind.code, behind.text), (Some(1), no));
    put(&repo, "tools/deno.lock", &lock("1.1.0", &full("‹h2›")))?;
    let both = version_only(&repo, &["--base", &repo.base])?;
    assert_eq!(both.code, Some(0), "{}", both.text);
    Ok(())
}
