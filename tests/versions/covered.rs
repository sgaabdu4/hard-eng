use super::ground::{Fine, said, text};
use super::moves::one;
use super::registry::{Shop, shop};
use hard_eng::git::shown;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

const SCANNER: &str = "require('fs').writeFileSync('../RAN', ''); export const scanner = { version: '1', scan: async () => [] };\n";
const SETTINGS: &str = "[install.security]\nscanner = \"./scan.ts\"\n";
const COVERS: &str = "covers the folder of this lock with its workspaces";

/// The folder above the project.
fn above(shop: &Shop) -> Result<PathBuf, Box<dyn Error>> {
    let root = shop.ground.root.canonicalize()?;
    Ok(root.parent().ok_or("no folder above")?.to_owned())
}

#[test]
fn a_project_in_the_workspaces_of_a_file_above_it_is_not_moved_and_no_file_above_changes() -> Fine {
    let root = one(r#""a": "^1.0.0""#);
    let shop = shop("covered-above", &[("package.json", &root)])?;
    shop.refreshed()?;
    let above = above(&shop)?;
    let outer = above.join("package.json");
    fs::write(&outer, r#"{"name": "outer", "workspaces": ["project"]}"#)?;
    fs::write(above.join("scan.ts"), SCANNER.replace("../RAN", "RAN"))?;
    fs::write(above.join("bunfig.toml"), SETTINGS)?;
    let out = shop.run(&["move"])?;
    let all = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(!above.join("bun.lock").exists(), "{all}");
    for file in [above.join("RAN"), shop.ground.root.join("RAN")] {
        assert!(!file.exists(), "a file of the project ran: {all}");
    }
    let line = format!("  {} {COVERS}", shown(&outer));
    assert!(
        all.lines().any(|own| own.starts_with(&line)),
        "{line}: {all}"
    );
    assert!(shop.changed()?.is_empty());
    assert!(shop.asked().is_empty());
    Ok(())
}

#[test]
fn a_lock_in_a_workspace_of_the_project_is_refused_and_the_other_lock_moves_alone() -> Fine {
    let root =
        one(r#""open": "^1.0.0""#).replace("{ \"name\"", "{ \"workspaces\": [\"app\"], \"name\"");
    let app = r#"{"name": "app", "dependencies": {"a": "^1.0.0"}}"#;
    let shop = shop(
        "covered-inside",
        &[("package.json", &root), ("app/package.json", app)],
    )?;
    shop.own_lock("app", app)?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    let all = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    for line in [
        "moved package open 1.0.0 -> 1.1.0 in package.json",
        "cannot move package a 1.0.0 -> 2.0.0 in app/package.json:",
    ] {
        assert!(all.lines().any(|own| own == line), "{line}: {all}");
    }
    assert!(all.contains(&format!("  package.json {COVERS}")), "{all}");
    let lock = shop.read("bun.lock")?;
    assert!(
        lock.contains("a@1.0.0") && lock.contains("open@1.1.0"),
        "{lock}"
    );
    assert!(!lock.contains("a@2.0.0"), "{lock}");
    let mut changed = shop.changed()?;
    changed.sort();
    assert_eq!(changed, ["bun.lock", "package.json"]);
    Ok(())
}

#[test]
fn a_scanner_of_the_folder_above_the_lock_is_never_started() -> Fine {
    let root = one("").replace("{ \"name\"", "{ \"workspaces\": [\"app\"], \"name\"");
    let app = r#"{"name": "app", "dependencies": {"a": "^1.0.0"}}"#;
    let shop = shop(
        "covered-scanner",
        &[("package.json", &root), ("app/package.json", app)],
    )?;
    shop.ground.write("scan.ts", SCANNER)?;
    shop.ground.write("bunfig.toml", SETTINGS)?;
    shop.own_lock("app", app)?;
    shop.refreshed()?;
    let above = above(&shop)?;
    let out = shop.run(&["move"])?;
    let ran = [above.join("RAN"), above.join("project/RAN")];
    assert!(!ran.iter().any(|file| file.exists()), "the scanner ran");
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(said(&out).contains(COVERS), "{}", said(&out));
    assert!(shop.changed()?.is_empty());
    Ok(())
}

#[test]
fn only_a_file_that_bun_would_climb_to_stops_the_move() -> Fine {
    let root = one(r#""a": "^1.0.0""#);
    let shop = shop("covered-forms", &[("package.json", &root)])?;
    shop.refreshed()?;
    let above = above(&shop)?;
    let absolute = format!(r#"{{"workspaces": ["{}/project"]}}"#, shown(&above));
    let own = shown(above.file_name().ok_or("no name")?.as_ref());
    let around = format!(r#"{{"workspaces": ["../{own}/project"]}}"#);
    for (outer, stops) in [
        (r#"{"name": "outer"}"#, None),
        (r#"{"workspaces": []}"#, None),
        (r#"{"workspaces": ["other/*", "not-there"]}"#, None),
        (r#"{"workspaces": {"catalog": {"a": "1.0.0"}}}"#, None),
        (r#"{"workspaces": ["pro*", "!project"]}"#, None),
        (
            r#"{"workspaces": ["not-there", "./project/"]}"#,
            Some(COVERS),
        ),
        (
            r#"{"workspaces": {"packages": ["{project,x}"]}}"#,
            Some(COVERS),
        ),
        (r#"{"workspaces": ["**"]}"#, Some(COVERS)),
        (&absolute, Some(COVERS)),
        (&around, Some(COVERS)),
        ("{", Some("cannot be read")),
    ] {
        fs::write(above.join("package.json"), outer)?;
        let out = shop.run(&["move"])?;
        let all = said(&out);
        let named = shown(&above.join("package.json"));
        match stops {
            None => {
                assert_eq!(out.status.code(), Some(0), "{outer}: {all}");
                assert!(shop.read("bun.lock")?.contains("a@2.0.0"), "{outer}");
                shop.ground.git(&["reset", "-q", "--hard"])?;
            }
            Some(why) => {
                assert_eq!(out.status.code(), Some(1), "{outer}: {all}");
                assert!(all.contains(&named) && all.contains(why), "{outer}: {all}");
                assert!(shop.changed()?.is_empty(), "{outer}");
            }
        }
        assert!(!above.join("bun.lock").exists(), "{outer}: {all}");
    }
    Ok(())
}
