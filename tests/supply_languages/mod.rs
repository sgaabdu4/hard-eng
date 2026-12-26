//! The job `packages` for the locks of Python, Dart and Deno, and for a fault that became public later.
use super::faults::{NONE_KNOWN, store_list, store_list_of};
use super::ws::{Repo, git, ready};
use super::{Fine, has, refresh};
use std::fs;
use std::os::unix::fs::symlink;

const PROGRAM_LOCK: &str = ".he/hard-eng.lock";

/// The file, the registry of its list, and the lock with one release of one package.
struct Kind {
    file: &'static str,
    list: &'static str,
    package: &'static str,
    lock: fn(&str) -> String,
}

fn uv(version: &str) -> String {
    format!(
        "version = 1\n\n[[package]]\nname = \"api\"\nversion = \"0.1.0\"\nsource = {{ virtual = \".\" }}\n\n[[package]]\nname = \"Py.Yaml\"\nversion = \"{version}\"\nsource = {{ registry = \"https://pypi.org/simple\" }}\n"
    )
}

fn pubspec(version: &str) -> String {
    format!(
        "packages:\n  dio:\n    dependency: \"direct main\"\n    description:\n      name: dio\n      url: \"https://pub.dev\"\n    source: hosted\n    version: \"{version}\"\n"
    )
}

fn deno(version: &str) -> String {
    format!(
        "{{\n  \"version\": \"5\",\n  \"npm\": {{\n    \"qs@{version}\": {{ \"integrity\": \"sha512-a\" }}\n  }}\n}}\n"
    )
}

const KINDS: [Kind; 3] = [
    Kind {
        file: "services/api/uv.lock",
        list: "PyPI",
        package: "py-yaml",
        lock: uv,
    },
    Kind {
        file: "app/pubspec.lock",
        list: "Pub",
        package: "dio",
        lock: pubspec,
    },
    Kind {
        file: "functions/deno.lock",
        list: "npm",
        package: "qs",
        lock: deno,
    },
];

fn write(repo: &Repo, path: &str, text: &str) -> Fine {
    let path = repo.root.join(path);
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    Ok(fs::write(path, text)?)
}

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

#[test]
fn a_new_faulty_package_blocks_in_the_lock_of_each_language_and_an_old_one_does_not() -> Fine {
    for Kind {
        file,
        list,
        package,
        lock,
    } in KINDS
    {
        let mut repo = ready(&format!("supply-language-{list}"))?;
        write(&repo, file, &lock("1.0.0"))?;
        has(&repo.run("check")?, false, &["packages (no-list)"]);
        has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
        let clean = repo.run("check")?;
        has(&clean, true, &[]);

        let known = format!(
            "{package}@1.0.0 GHSA-a CWE-79 2001-01-01\n{package}@1.1.0 GHSA-a CWE-79 2001-01-01\n{package}@1.1.0 GHSA-b CWE-79 2001-01-01\n"
        );
        store_list_of(&repo.xdg, list, &known, 0)?;
        let found = format!("{package}@1.0.0: GHSA-a (HIGH), fixed in 99.0.0 (packages)");
        has(&repo.run("check")?, false, &[&found, &format!("{file}:")]);

        commit(&mut repo)?;
        repo.append(file, "\n")?;
        has(&repo.run("check")?, true, &["packages: 1 old fault"]);
        write(&repo, file, &lock("1.1.0"))?;
        let more = format!("{package}@1.1.0: GHSA-b (HIGH)");
        has(&repo.run("check")?, false, &[&more]);
        write(&repo, file, &lock("1.2.0"))?;
        has(&repo.run("check")?, true, &[]);

        // A made-up lock of a test, and one that is gone.
        write(&repo, &format!("tests/{file}"), &lock("1.1.0"))?;
        has(&repo.run("check")?, true, &[]);
        fs::remove_file(repo.root.join(file))?;
        has(&repo.run("check")?, true, &[]);
        write(&repo, file, "[[[\n")?;
        has(
            &repo.run("check")?,
            false,
            &[&format!("{file} cannot be read")],
        );
    }
    Ok(())
}

#[test]
fn a_link_to_a_lock_of_the_project_is_judged_as_that_lock_and_any_other_link_is_refused() -> Fine {
    let mut repo = ready("supply-linked-lock")?;
    let pinned = "paint==1.0.0\n";
    write(&repo, "requirements.txt", pinned)?;
    write(&repo, "delete/main.py", "print(1)\n")?;
    symlink(
        "../requirements.txt",
        repo.root.join("delete/requirements.txt"),
    )?;
    let known = "paint@1.0.0 GHSA-a CWE-79 2001-01-01\n";
    store_list_of(&repo.xdg, "PyPI", known, 0)?;
    let found = "requirements.txt:1 paint@1.0.0: GHSA-a (HIGH), fixed in 99.0.0 (packages)";
    let first = repo.run("check")?;
    has(&first, false, &[found]);
    assert!(!super::said(&first).contains("delete/requirements.txt"));

    // The lock alone stays, and the change brings only the link.
    fs::remove_file(repo.root.join("delete/requirements.txt"))?;
    commit(&mut repo)?;
    symlink(
        "../requirements.txt",
        repo.root.join("delete/requirements.txt"),
    )?;
    has(&repo.run("check")?, true, &[]);

    // A clean lock that becomes the link brings the fault to its place.
    let link = repo.root.join("delete/requirements.txt");
    fs::remove_file(&link)?;
    write(&repo, "delete/requirements.txt", "paint==2.0.0\n")?;
    commit(&mut repo)?;
    fs::remove_file(&link)?;
    symlink("../requirements.txt", &link)?;
    has(&repo.run("check")?, false, &[found]);

    let outside = repo.xdg.join("outside.txt");
    fs::write(&outside, pinned)?;
    fs::write(repo.root.join("notes.txt"), pinned)?;
    write(&repo, ".gitignore", "node_modules\nhidden/\n")?;
    write(&repo, "hidden/requirements.txt", "paint==2.0.0\n")?;
    for target in [
        "../hidden/requirements.txt".as_ref(),
        outside.as_path(),
        "../notes.txt".as_ref(),
        "gone.txt".as_ref(),
    ] {
        fs::remove_file(&link)?;
        symlink(target, &link)?;
        let refused = "delete/requirements.txt is not a regular UTF-8 file";
        has(&repo.run("check")?, false, &[refused]);
    }
    Ok(())
}

#[test]
fn an_urgent_fault_that_became_public_after_the_start_blocks_each_change_until_it_is_repaired()
-> Fine {
    const LATER: &str = "2099-01-01";
    let bun = Kind {
        file: "bun.lock",
        list: "npm",
        package: "undici-types",
        lock: |_| String::new(),
    };
    for Kind {
        file,
        list,
        package,
        lock,
    } in KINDS.into_iter().chain([bun])
    {
        let mut repo = ready(&format!("supply-later-{}", file.replace(['/', '.'], "-")))?;
        let version = if file == "bun.lock" {
            let text = fs::read_to_string(repo.root.join(file))?;
            let at = text
                .split("\"undici-types@")
                .nth(1)
                .and_then(|rest| rest.split('"').next());
            at.ok_or("no package")?.to_owned()
        } else {
            write(&repo, file, &lock("1.0.0"))?;
            commit(&mut repo)?;
            "1.0.0".to_owned()
        };
        repo.append("packages/shared/src/money.ts", "\nexport const more = 1;\n")?;
        let store = |day: &str| {
            let known = format!("{package}@{version} GHSA-late CWE-79 {day}\n");
            store_list_of(&repo.xdg, list, &known, 0)
        };
        // With no start there is no later.
        store(LATER)?;
        has(&repo.run("check")?, true, &["packages: 1 old fault"]);

        write(&repo, PROGRAM_LOCK, "hard-eng-lock 1\n")?;
        git(&repo.root, &["add", PROGRAM_LOCK])?;
        git(&repo.root, &["commit", "-qm", "start"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        store("2001-01-01")?;
        has(&repo.run("check")?, true, &["packages: 1 old fault"]);
        store(LATER)?;
        let wanted = format!(
            "{package}@{version}: GHSA-late (HIGH), fixed in 99.0.0. It is public since {LATER}"
        );
        for _ in 0..2 {
            let out = repo.run("check")?;
            has(
                &out,
                false,
                &[&wanted, "Next step: move", &format!("{file}:")],
            );
        }
        // A machine of CI keeps no answer.
        let ci = repo.run_with_env("check", &[("CI", "true")])?;
        has(&ci, false, &[&wanted]);
        store_list_of(&repo.xdg, list, NONE_KNOWN, 0)?;
        has(&repo.run("check")?, true, &[]);
    }
    Ok(())
}

#[test]
fn the_refresh_gets_only_the_lists_of_the_locks_that_a_project_has() -> Fine {
    let mut repo = ready("supply-lists")?;
    for (file, text) in [
        ("a/uv.lock", uv("1.0.0")),
        ("b/pubspec.lock", pubspec("1.0.0")),
    ] {
        write(&repo, file, &text)?;
    }
    commit(&mut repo)?;
    store_list(&repo.xdg, NONE_KNOWN, 0)?;
    has(
        &refresh(&repo, &["--base", &repo.base])?,
        true,
        &["the list of known faults is stored"],
    );
    let list = repo.xdg.join("hard-eng/advisories");
    for name in ["npm.json", "pypi.json", "pub.json"] {
        assert!(list.join(name).is_file(), "{name}");
    }
    has(
        &refresh(&repo, &["--base", &repo.base])?,
        true,
        &["less than 24 hours old"],
    );
    for file in ["b/pubspec.lock", "bun.lock"] {
        fs::remove_file(repo.root.join(file))?;
    }
    commit(&mut repo)?;
    fs::remove_dir_all(&list)?;
    has(&refresh(&repo, &["--base", &repo.base])?, true, &[]);
    assert!(list.join("pypi.json").is_file() && !list.join("pub.json").exists());
    Ok(())
}
