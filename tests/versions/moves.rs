use super::ground::{DAY, Fine, said, text};
use super::registry::{Shop, shop};
use std::fs;

const ROOT: &str = r#"{
  "name": "root", "private": true,
  "workspaces": { "packages": ["apps/*"], "catalog": { "by-catalog": "~1.0.0" } },
  "scripts": { "prepare": "touch RAN; printf 'exit 1' > .git/hooks/pre-commit" },
  "dependencies": { "a": "^1.0.0", "quiet": "^1.0.0" },
  "devDependencies": {
      "open": ">=1.0.0"
  },
  "overrides": { "forced": "1.0.0" }
}
"#;
const APP: &str = r#"{"name": "app", "dependencies": {"a": "~1.0.0", "by-catalog": "catalog:"}}"#;

pub fn one(dependencies: &str) -> String {
    format!("{{ \"name\": \"root\", \"dependencies\": {{ {dependencies} }} }}\n")
}

/// Commits a hold of five days.
pub fn hold(shop: &Shop, kind: &str, name: &str, version: &str) -> Fine {
    let until = super::ground::stamp(shop.now + 5 * DAY);
    let hold = serde_json::json!({ "holds": [{
        "kind": kind, "name": name, "version": version,
        "until": until.get(..10), "reason": "a fault of ours",
    }] });
    shop.ground
        .write("hard-eng.holds.json", &hold.to_string())?;
    shop.ground.commit("hold")?;
    Ok(())
}

/// Runs `version-only` against the last commit.
fn is_only_versions(shop: &Shop) -> Fine {
    let mut command = super::ws::command::program()?;
    command.args(["version-only", "--base", "HEAD"]);
    let out = command.current_dir(&shop.ground.root).output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(said(&out).into())
    }
}

#[test]
fn each_due_version_moves_at_its_exact_place_and_nothing_else_happens() -> Fine {
    let shop = shop(
        "move-all",
        &[("package.json", ROOT), ("apps/app/package.json", APP)],
    )?;
    let head = shop.ground.git(&["rev-parse", "HEAD"])?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let moved = ROOT
        .replace(r#""a": "^1.0.0""#, r#""a": "^2.0.0""#)
        .replace(">=1.0.0", ">=1.1.0")
        .replace(r#""by-catalog": "~1.0.0""#, r#""by-catalog": "~1.5.0""#)
        .replace(r#""forced": "1.0.0""#, r#""forced": "1.5.0""#);
    assert_eq!(shop.read("package.json")?, moved);
    assert_eq!(
        shop.read("apps/app/package.json")?,
        APP.replace("~1.0.0", "~2.0.0")
    );
    let lock = shop.read("bun.lock")?;
    for id in [
        "a@2.0.0",
        "t@2.0.0",
        "open@1.1.0",
        "by-catalog@1.5.0",
        "forced@1.5.0",
        "quiet@1.0.0",
    ] {
        assert!(lock.contains(&format!("[\"{id}\", \"\",")), "{id}: {lock}");
    }
    is_only_versions(&shop)?;
    let all = text(&out.stdout);
    for line in [
        "moved package a 1.0.0 -> 2.0.0 in apps/app/package.json, package.json",
        "moved package by-catalog 1.0.0 -> 1.5.0 in package.json",
        "moved package forced 1.0.0 -> 1.5.0 in package.json",
        "moved package open 1.0.0 -> 1.1.0 in package.json",
        "  bun install --frozen-lockfile --ignore-scripts",
        "  git add -- apps/app/package.json bun.lock package.json",
        "  git push -u origin move",
    ] {
        assert!(all.lines().any(|own| own == line), "{line}: {all}");
    }
    assert_eq!(
        all.lines().filter(|line| line.starts_with("moved")).count(),
        4
    );
    assert_eq!(shop.ground.git(&["rev-parse", "HEAD"])?, head);
    assert_eq!(shop.ground.git(&["diff", "--cached", "--name-only"])?, "");
    let mut changed = shop.changed()?;
    changed.sort();
    assert_eq!(
        changed,
        ["apps/app/package.json", "bun.lock", "package.json"]
    );
    assert!(!shop.ground.root.join(".git/hooks/pre-commit").exists());
    let asked = shop.asked();
    assert!(
        !asked.is_empty() && !asked.contains(&"quiet".to_owned()),
        "{asked:?}"
    );
    Ok(())
}

#[test]
fn a_name_that_cannot_move_keeps_its_bytes_and_stops_no_other() -> Fine {
    let app = "{\"name\": \"app\",\r\n\t\"dependencies\": {\"broken\": \"^1.0.0\", \"wide\": \"1.x\", \"asks\": \"1.0.0\", \"other\": \"npm:real@^1.0.0\"}}";
    let root =
        one(r#""a": "^1.0.0""#).replace("{ \"name\"", "{ \"workspaces\": [\"apps/*\"], \"name\"");
    let shop = shop(
        "move-one",
        &[("package.json", &root), ("apps/app/package.json", app)],
    )?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    let all = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    for line in [
        "moved package a 1.0.0 -> 2.0.0 in package.json",
        "cannot move package broken 1.0.0 -> 2.0.0 in apps/app/package.json:",
        "  error: not-there@^1.0.0 failed to resolve",
        "moved package asks 1.0.0 -> 1.1.0 in apps/app/package.json",
        "cannot move package wide 1.0.0 -> 1.1.0 in apps/app/package.json:",
        "cannot move package real 1.0.0 -> 1.2.0 in apps/app/package.json:",
        "  the value 1.x of wide is no plain version of three numbers",
    ] {
        assert!(all.lines().any(|own| own == line), "{line}: {all}");
    }
    let moved = app.replace(r#""asks": "1.0.0""#, r#""asks": "1.1.0""#);
    assert_eq!(shop.read("apps/app/package.json")?, moved);
    assert_eq!(shop.read("package.json")?, root.replace("^1.0.0", "^2.0.0"));
    is_only_versions(&shop)
}

#[test]
fn a_failure_after_the_first_write_gives_each_byte_back() -> Fine {
    let root = one(r#""broken": "^1.0.0""#);
    let shop = shop("move-back", &[("package.json", &root)])?;
    let lock = shop.read("bun.lock")?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(!said(&out).contains("git add"), "{}", said(&out));
    assert_eq!(shop.read("package.json")?, root);
    assert_eq!(shop.read("bun.lock")?, lock);
    assert!(shop.changed()?.is_empty());
    assert!(!shop.asked().is_empty());
    Ok(())
}

#[test]
fn only_the_named_packages_move_and_a_wrong_name_is_refused() -> Fine {
    let root = one(r#""a": "^1.0.0", "open": "^1.0.0", "young": "^1.0.0""#);
    let shop = shop("move-named", &[("package.json", &root)])?;
    shop.refreshed()?;
    let out = shop.run(&["move", "a", "not-in-use"])?;
    assert_eq!(out.status.code(), Some(2), "{}", said(&out));
    assert!(
        said(&out).contains("no package not-in-use is in use"),
        "{}",
        said(&out)
    );
    assert!(shop.changed()?.is_empty());
    let out = shop.run(&["move", "a", "young"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert!(
        said(&out).contains("soon package young: 1.0.0 -> 1.1.0, due from "),
        "{}",
        said(&out)
    );
    let moved = root.replace(r#""a": "^1.0.0""#, r#""a": "^2.0.0""#);
    assert_eq!(shop.read("package.json")?, moved);
    Ok(())
}

#[test]
fn a_dirty_tree_the_default_branch_and_no_branch_are_refused() -> Fine {
    let root = one(r#""a": "^1.0.0""#);
    let shop = shop("move-refused", &[("package.json", &root)])?;
    shop.refreshed()?;
    shop.ground.write("notes.txt", "mine\n")?;
    let refused = |words: &str| -> Fine {
        for asked in [&["move"][..], &["move", "--actions"]] {
            let out = shop.run(asked)?;
            assert_eq!(out.status.code(), Some(2), "{}", said(&out));
            assert!(said(&out).contains(words), "{words}: {}", said(&out));
        }
        assert_eq!(shop.read("package.json")?, root);
        Ok(())
    };
    refused("notes.txt is not committed")?;
    fs::remove_file(shop.ground.root.join("notes.txt"))?;
    shop.ground.git(&["switch", "-q", "main"])?;
    refused("main is the default branch")?;
    shop.ground.git(&["switch", "-q", "--detach"])?;
    refused("HEAD names no branch")?;
    shop.ground.git(&["switch", "-q", "move"])?;
    shop.ground
        .git(&["update-ref", "refs/remotes/origin/move", "HEAD"])?;
    let default = [
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/move",
    ];
    shop.ground.git(&default)?;
    refused("move is the default branch")?;
    assert!(shop.asked().is_empty());
    Ok(())
}

#[test]
fn a_held_release_is_not_taken_by_the_range_that_allows_it() -> Fine {
    let root = one(r#""steps": "^1.0.0""#);
    let shop = shop("move-held", &[("package.json", &root)])?;
    hold(&shop, "package", "steps", "1.2.0")?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert_eq!(shop.read("package.json")?, root.replace("^1.0.0", "^1.1.0"));
    assert!(shop.read("bun.lock")?.contains("steps@1.1.0"));
    Ok(())
}

#[test]
fn a_repair_of_a_known_fault_moves_before_it_is_three_days_old() -> Fine {
    let root = one(r#""young": "^1.0.0""#);
    let shop = shop("move-fault", &[("package.json", &root)])?;
    shop.refreshed()?;
    shop.faulty("young", "1.1.0")?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert!(shop.read("bun.lock")?.contains("young@1.1.0"));
    Ok(())
}

#[test]
fn a_scanner_of_the_project_is_never_started() -> Fine {
    let root = one(r#""a": "^1.0.0""#);
    let scanner = "require('fs').writeFileSync('RAN', ''); export const scanner = { version: '1', scan: async () => [] };\n";
    let shop = shop("move-scanner", &[("package.json", &root)])?;
    shop.ground.write("scan.ts", scanner)?;
    shop.ground.write(
        "bunfig.toml",
        "[install.security]\nscanner = \"./scan.ts\"\n",
    )?;
    shop.ground.commit("scanner")?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(
        said(&out).contains("bunfig.toml names a security scanner"),
        "{}",
        said(&out)
    );
    assert!(shop.changed()?.is_empty());
    assert!(shop.asked().is_empty());
    Ok(())
}

#[test]
fn the_words_of_bun_are_cut_and_show_no_password() -> Fine {
    let shop = shop("move-words", &[("package.json", &one(r#""a": "^1.0.0""#))])?;
    shop.refreshed()?;
    let bun = shop.ground.tools.join("bun");
    fs::remove_file(&bun)?;
    let script = "#!/bin/bash\nseq 1 30 >&2\necho 'error: GET https://me:secret@npm.example/@s/a?key=secret - 401' >&2\nexit 1\n";
    shop.ground.executable(&bun, script)?;
    let out = shop.run(&["move"])?;
    let shown: Vec<String> = (12..=30).map(|line| format!("  {line}\n")).collect();
    let all = text(&out.stdout);
    assert_eq!(
        all,
        format!(
            "cannot move package a 1.0.0 -> 2.0.0 in package.json:\n{}  error: GET https://npm.example/@s/a - 401\n",
            shown.concat()
        )
    );
    Ok(())
}

#[test]
fn a_held_repair_of_a_known_fault_waits_and_the_fault_is_still_told() -> Fine {
    let root = one(r#""young": "^1.0.0""#);
    let shop = shop("move-held-fault", &[("package.json", &root)])?;
    hold(&shop, "package", "young", "1.1.0")?;
    shop.refreshed()?;
    shop.faulty("young", "1.1.0")?;
    let out = shop.run(&[])?;
    let all = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{all}");
    assert!(all.starts_with("fault package young"), "{all}");
    let out = shop.run(&["move", "young"])?;
    let all = said(&out);
    assert_eq!(out.status.code(), Some(0), "{all}");
    assert!(
        all.starts_with("held package young: 1.0.0 -> 1.1.0 waits until "),
        "{all}"
    );
    assert!(shop.changed()?.is_empty());
    assert!(shop.asked().is_empty());
    Ok(())
}

#[test]
fn a_place_that_has_a_higher_version_keeps_it() -> Fine {
    let root = one(r#""a": "^1.0.0""#).replace(
        "{ \"name\"",
        "{ \"workspaces\": { \"packages\": [\"app\"], \"catalog\": { \"a\": \"2.1.0\" } }, \"name\"",
    );
    let app = r#"{"name": "app", "dependencies": {"a": "catalog:"}}"#;
    let shop = shop(
        "move-higher",
        &[("package.json", &root), ("app/package.json", app)],
    )?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert_eq!(shop.read("package.json")?, root.replace("^1.0.0", "^2.0.0"));
    assert!(shop.read("bun.lock")?.contains("a@2.1.0"));
    Ok(())
}

#[test]
fn an_install_that_leaves_the_old_version_in_the_lock_is_no_move() -> Fine {
    let root = one(r#""a": "^1.0.0""#);
    let shop = shop("move-idle", &[("package.json", &root)])?;
    shop.refreshed()?;
    // This Bun writes the new range into the lock and keeps the old version.
    shop.before_bun(
        r#"new=$(grep -o '"a": "[^"]*"' package.json)
sed -i "s/^\( *\)\"a\": \"[^\"]*\"/\1$new/" bun.lock
[ "$1" = install ] && exit 0"#,
    )?;
    let out = shop.run(&["move"])?;
    let all = said(&out);
    assert_eq!(out.status.code(), Some(1), "{all}");
    assert!(
        all.contains("  bun.lock still holds a 1.0.0 after the install"),
        "{all}"
    );
    assert!(shop.changed()?.is_empty());
    Ok(())
}

#[test]
fn an_override_moves_no_further_than_its_users_can_take() -> Fine {
    let forced = r#"{ "name": "root", "dependencies": { "user": "1.0.0", "newer": "1.0.0" }, "overrides": { "major": "1.0.0", "nobody": "1.0.0" } }"#;
    let shop = shop("move-override", &[("package.json", forced)])?;
    shop.refreshed()?;
    let told = text(&shop.run(&[])?.stdout);
    let waits = "held package major in package.json: 1.0.0 -> 3.0.0 waits, because newer asks for ^1.1.0 and gets this version by an override";
    for line in [
        waits,
        "override major in package.json: it gives newer the version 1.0.0, and that package asks for ^1.1.0",
        "override nobody in package.json: bun.lock holds no package that it gives a version, so it changes nothing. Next step: remove it",
    ] {
        assert!(told.lines().any(|own| own == line), "{line}: {told}");
    }
    assert!(
        told.contains("package major in package.json: 1.0.0 -> 1.3.0"),
        "{told}"
    );
    assert!(!told.contains("gives user"), "{told}");
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let moved = forced.replace(r#""major": "1.0.0""#, r#""major": "1.3.0""#);
    assert_eq!(shop.read("package.json")?, moved);
    is_only_versions(&shop)?;
    shop.ground.commit("moved")?;
    let out = shop.run(&["move", "major"])?;
    let all = text(&out.stdout);
    let waits = "held package major: 1.3.0 -> 3.0.0 waits, because newer asks for ^1.1.0 and gets this version by an override";
    assert!(all.lines().any(|own| own == waits), "{all}");

    // A known fault that stays for the users is told without its name too.
    shop.ground
        .list_of("major@1.3.0 GHSA-9 CWE-1\n", shop.now)?;
    shop.refreshed()?;
    let all = text(&shop.run(&["move"])?.stdout);
    let left = "fault package major stays: 1.3.0 -> 3.0.0 waits, because newer asks for ^1.1.0 and gets this version by an override. 1.3.0 has a known fault, so move it again when that has changed";
    assert!(all.lines().any(|own| own == left), "{all}");
    Ok(())
}

/// The user of the override goes on in the same run, and its new release needs the faulty package no more.
#[test]
fn a_known_fault_that_goes_with_the_same_move_is_not_told_as_one_that_stays() -> Fine {
    let text_of = r#"{ "name": "root", "dependencies": { "leaves": "1.0.0" }, "overrides": { "major": "1.3.0" } }"#;
    let shop = shop("move-fault-goes", &[("package.json", text_of)])?;
    shop.ground
        .list_of("major@1.3.0 GHSA-9 CWE-1\n", shop.now)?;
    shop.refreshed()?;
    let out = shop.run(&["move", "major"])?;
    let stays = "fault package major stays: 1.3.0 -> 3.0.0 waits, because leaves asks for ^1.0.0";
    assert!(text(&out.stdout).contains(stays), "{}", said(&out));
    let all = text(&shop.run(&["move"])?.stdout);
    assert!(all.contains("moved package leaves 1.0.0 -> 1.1.0"), "{all}");
    assert!(!shop.read("bun.lock")?.contains("major@"), "{all}");
    assert!(!all.contains("major stays"), "{all}");
    Ok(())
}

#[test]
fn an_override_for_some_versions_moves_beside_the_direct_package() -> Fine {
    let text_of = |own: &str, some: &str| {
        format!(
            r#"{{ "name": "root", "dependencies": {{ "user": "1.0.0", "major": "{own}" }}, "overrides": {{ "major@1": "{some}" }} }}"#
        )
    };
    let shop = shop("move-some", &[("package.json", &text_of("2.0.0", "1.0.0"))])?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert_eq!(
        shop.read("package.json")?,
        text_of("3.0.0", "1.3.0"),
        "{} {}",
        said(&out),
        shop.ground.git(&["show", "HEAD:bun.lock"])?
    );
    let lock = shop.read("bun.lock")?;
    for id in ["major@3.0.0", "major@1.3.0"] {
        assert!(lock.contains(&format!("[\"{id}\", \"\",")), "{id}: {lock}");
    }
    is_only_versions(&shop)
}

#[test]
fn a_package_with_a_patch_of_the_project_is_refused_with_its_next_step() -> Fine {
    let patched = one(r#""steps": "1.0.0""#).replace(
        "{ \"name\"",
        r#"{ "patchedDependencies": { "steps@1.0.0": "patches/steps.patch" }, "name""#,
    );
    let patch = "diff --git a/one.js b/one.js\nnew file mode 100644\n--- /dev/null\n+++ b/one.js\n@@ -0,0 +1 @@\n+1;\n";
    let shop = shop(
        "move-patched",
        &[("package.json", &patched), ("patches/steps.patch", patch)],
    )?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    let step = "  steps@1.0.0 has a patch of this project, patches/steps.patch. Next step: set steps to 1.2.0 by hand in package.json and in the key of patchedDependencies, run bun install --ignore-scripts, and test that the patch still does its work";
    let all = text(&out.stdout);
    assert!(all.lines().any(|own| own == step), "{all}");
    assert_eq!(shop.read("package.json")?, patched);
    Ok(())
}

#[test]
fn an_override_for_some_versions_keeps_to_them_when_a_user_takes_any() -> Fine {
    let text_of = |own: &str, some: &str| {
        format!(
            r#"{{ "name": "root", "dependencies": {{ "lax": "1.0.0", "major": "{own}" }}, "overrides": {{ "major@1": "{some}" }} }}"#
        )
    };
    let shop = shop(
        "move-some-any",
        &[("package.json", &text_of("2.0.0", "1.0.0"))],
    )?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert_eq!(shop.read("package.json")?, text_of("3.0.0", "1.3.0"));
    let told = text(&shop.run(&[])?.stdout);
    let waits = "held package major in package.json: 1.3.0 -> 3.0.0 waits, because its override is for 1 alone";
    assert!(told.lines().any(|line| line == waits), "{told}");
    is_only_versions(&shop)
}

#[test]
fn an_override_by_a_catalog_or_another_name_is_not_told_as_one_that_does_nothing() -> Fine {
    for (name, value, words) in [
        ("catalog", "catalog:", "package major in package.json"),
        ("alias", "npm:major@1.0.0", "package major in package.json"),
        (
            "other",
            "npm:low@1.0.0",
            "package low in package.json: 1.0.0 -> 1.",
        ),
        (
            "tag",
            "latest",
            "the override major@1 gives latest, and which entry of bun.lock that is, is not read",
        ),
    ] {
        let root = format!(
            r#"{{ "name": "root", "workspaces": {{ "packages": [], "catalog": {{ "major": "1.0.0" }} }}, "dependencies": {{ "user": "1.0.0", "newer": "1.0.0" }}, "overrides": {{ "major@1": "{value}" }} }}"#
        );
        let shop = shop(&format!("override-{name}"), &[("package.json", &root)])?;
        shop.refreshed()?;
        let told = text(&shop.run(&[])?.stdout);
        assert!(!told.contains("changes nothing"), "{name}: {told}");
        assert!(told.contains(words), "{name}: {told}");
        // The version of another package answers no range of this one.
        let is_compared = told.contains("that package asks for");
        assert_eq!(
            is_compared,
            matches!(name, "catalog" | "alias"),
            "{name}: {told}"
        );
    }
    Ok(())
}

/// `"major@1"` with a value that no move can write stays, and the direct package moves alone.
#[test]
fn an_override_that_cannot_be_written_stays_and_stops_no_other_move() -> Fine {
    for (name, some, is_told) in [
        ("range", "\"1.x\"", true),
        ("follow", "\"$major\"", false),
        ("table", "{ \".\": \"1.0.0\" }", true),
    ] {
        let text_of = |own: &str| {
            format!(
                r#"{{ "name": "root", "dependencies": {{ "user": "1.0.0", "major": "{own}" }}, "overrides": {{ "major@1": {some} }} }}"#
            )
        };
        let shop = shop(
            &format!("stays-{name}"),
            &[("package.json", &text_of("2.0.0"))],
        )?;
        shop.refreshed()?;
        let told = text(&shop.run(&[])?.stdout);
        let words = "in a form that no move can write";
        assert_eq!(told.contains(words), is_told, "{name}: {told}");
        let out = shop.run(&["move", "major"])?;
        assert_eq!(out.status.code(), Some(0), "{name}: {}", said(&out));
        assert_eq!(shop.read("package.json")?, text_of("3.0.0"), "{name}");
        is_only_versions(&shop)?;
    }
    Ok(())
}

/// Each place moves only when it takes the version that goes, so the entry of the catalog keeps to its key.
#[test]
fn a_move_of_the_direct_package_leaves_the_catalog_entry_of_an_override() -> Fine {
    let text_of = |own: &str, entry: &str| {
        format!(
            r#"{{ "name": "root", "workspaces": {{ "packages": [], "catalog": {{ "major": "{entry}" }} }}, "dependencies": {{ "user": "1.0.0", "major": "{own}" }}, "overrides": {{ "major@1": "catalog:" }} }}"#
        )
    };
    let shop = shop(
        "move-entry",
        &[("package.json", &text_of("2.0.0", "1.0.0"))],
    )?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert_eq!(shop.read("package.json")?, text_of("3.0.0", "1.3.0"));
    is_only_versions(&shop)
}

/// `"major@<1.3.0": ">=1.3.0"` gives the version that is in use, so it moves with it.
#[test]
fn an_override_with_an_open_range_moves_when_it_takes_the_version_in_use() -> Fine {
    let text_of = |own: &str, floor: &str| {
        format!(
            r#"{{ "name": "root", "dependencies": {{ "user": "1.0.0", "major": "{own}" }}, "overrides": {{ "major@<1.3.0": ">={floor}" }} }}"#
        )
    };
    let shop = shop(
        "move-floor",
        &[("package.json", &text_of("2.0.0", "1.3.0"))],
    )?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    let now = shop.read("package.json")?;
    assert_eq!(out.status.code(), Some(0), "{} {now}", said(&out));
    assert_eq!(now, text_of("3.0.0", "3.0.0"));
    is_only_versions(&shop)
}

/// Both hold the same version, and each goes to its own release, also when the direct range is one that no move writes.
#[test]
fn an_override_with_the_version_of_the_direct_package_goes_to_its_own_release() -> Fine {
    let text_of = |own: &str, some: &str| {
        format!(
            r#"{{ "name": "root", "dependencies": {{ "user": "1.0.0", "major": "{own}" }}, "overrides": {{ "major@1": "{some}" }} }}"#
        )
    };
    for (name, own, is_moved) in [("same", "1.0.0", true), ("open", ">=1.0.0 <2", false)] {
        let shop = shop(name, &[("package.json", &text_of(own, "1.0.0"))])?;
        shop.refreshed()?;
        let out = shop.run(&["move"])?;
        let own = if is_moved { "3.0.0" } else { own };
        assert_eq!(
            shop.read("package.json")?,
            text_of(own, "1.3.0"),
            "{}",
            said(&out)
        );
        assert!(!is_moved || out.status.success(), "{}", said(&out));
    }
    Ok(())
}
