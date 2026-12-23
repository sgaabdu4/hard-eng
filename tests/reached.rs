mod scratch;
mod support;

use hard_eng::graph::{Cause, pick, with_dependencies};
use scratch::scratch;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::path::{Path, PathBuf};
use support::write;

type Fine = Result<(), Box<dyn Error>>;

const APP: &str = "packages/app";
const SHARED: &str = "packages/shared";
const LONE: &str = "packages/lone";
const NAME: &str = "@f/shared";
const ALIAS: &str = "npm:@f/shared@1.0.0";
const PACKAGES: [(&str, &str); 4] = [
    (APP, "app"),
    (SHARED, NAME),
    ("packages/plain", "plain"),
    (LONE, "lone"),
];
const SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Reach {
    Nothing,
    Shared,
    Every,
}
use Reach::{Every, Nothing, Shared};

struct Row {
    name: String,
    root: Value,
    lock: Option<String>,
    reach: Reach,
}

fn sides(name: &str) -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let top = scratch(name)?;
    write(&top, "there/package.json", "{}")?;
    let (base, head) = (top.join("base"), top.join("head"));
    for side in [&base, &head] {
        for (dir, name) in PACKAGES {
            let text = json!({"name": name, "version": "1.0.0"}).to_string();
            write(side, &format!("{dir}/package.json"), &text)?;
        }
        for dir in ["vendor/v", "packages/shared/vendor/v"] {
            write(side, &format!("{dir}/package.json"), r#"{"name":"v"}"#)?;
            for end in ["tgz", "tar.gz"] {
                write(side, &format!("{dir}.{end}"), "")?;
            }
        }
        std::os::unix::fs::symlink("../there", side.join("leaves"))?;
    }
    Ok((base, head))
}

fn reach(base: &Path, head: &Path) -> Result<Reach, String> {
    let every = BTreeSet::from(PACKAGES.map(|(dir, _)| dir));
    let picks = [SHARED, LONE].map(|dir| pick(base, head, &[], &[format!("{dir}/index.js")]));
    if picks.iter().any(|pick| pick.is_all()) {
        return Err(format!(
            "a refusal: {:?}",
            picks.map(|pick| pick.causes().to_vec())
        ));
    }
    let [shared, lone] = [0, 1].map(|at: usize| picks[at].packages());
    let found = match (shared == every, lone == every) {
        (true, true) => Every,
        (true, false) if lone == BTreeSet::from([LONE]) => Shared,
        (false, false) if shared == BTreeSet::from([SHARED]) && lone == BTreeSet::from([LONE]) => {
            Nothing
        }
        _ => return Err(format!("{shared:?} and {lone:?}")),
    };
    let closure = with_dependencies(head, &BTreeSet::from([APP.to_owned()]))
        .map_err(|cause| format!("no closure: {cause:?}"))?;
    let expected = match found {
        Nothing => BTreeSet::from([APP]),
        Shared => BTreeSet::from([APP, SHARED]),
        Every => every,
    };
    if closure != expected.into_iter().map(str::to_owned).collect() {
        return Err(format!("{found:?} with the closure {closure:?}"));
    }
    Ok(found)
}

fn judge(table: &str, rows: &[Row]) -> Fine {
    let (base, head) = sides(&format!("reached-{table}"))?;
    let here = hard_eng::git::shown(&head.canonicalize()?);
    let mut wrong = Vec::new();
    for row in rows {
        let mut root = json!({"name": "r", "private": true, "workspaces": ["packages/*"]});
        for (key, value) in row.root.as_object().into_iter().flatten() {
            root[key] = value.clone();
        }
        for side in [&base, &head] {
            write(
                side,
                "package.json",
                &root.to_string().replace("ROOT", &here),
            )?;
        }
        match &row.lock {
            Some(text) => write(&head, "bun.lock", text)?,
            None => drop(std::fs::remove_file(head.join("bun.lock"))),
        }
        let found = reach(&base, &head);
        if found != Ok(row.reach) {
            wrong.push(format!(
                "{}: expected {:?}, found {found:?}",
                row.name, row.reach
            ));
        }
    }
    let (count, all) = (wrong.len(), rows.len());
    assert!(
        wrong.is_empty(),
        "{count} of {all} rows:\n{}",
        wrong.join("\n")
    );
    Ok(())
}

const ROOT_VALUES: [(&str, &str, Reach); 55] = [
    (NAME, "workspace:*", Shared),
    (NAME, " workspace:^", Shared),
    (NAME, "*", Shared),
    (NAME, "2.0.0", Shared),
    ("left", ALIAS, Shared),
    ("left", " npm:@f/shared", Shared),
    ("left", "workspace:@f/shared@*", Shared),
    ("left", "./packages/shared", Shared),
    ("left", " ./packages/shared ", Shared),
    ("left", ".\\packages\\shared", Shared),
    ("left", "file:./packages/shared", Shared),
    ("left", "file:packages/shared", Shared),
    ("left", "link:./packages/shared", Shared),
    ("left", "workspace:./packages/shared", Shared),
    ("left", "workspace:packages/shared", Shared),
    ("left", "file:ROOT/packages/shared", Shared),
    ("left", "file:../head/packages/shared", Shared),
    ("left", "file:./packages/shared/vendor/v", Shared),
    ("left", "file:../head/packages/shared/vendor/v", Every),
    ("left", "file:./packages", Every),
    ("left", "file:./vendor/v", Every),
    ("left", "link:./vendor/v", Every),
    ("left", "link:./packages/shared/vendor/v", Every),
    ("left", "link:../there", Nothing),
    ("left", "./vendor/v", Every),
    ("left", "workspace:vendor/v", Every),
    ("plain", "file:./vendor/v", Every),
    ("left", "./archive.tgz", Every),
    ("left", "archive.tgz", Every),
    ("left", "packages/shared/vendor/v.tgz", Shared),
    ("left", "packages/shared/vendor/v.tar.gz", Shared),
    (
        "left",
        "http://example.invalid/packages/shared/vendor/v.tgz",
        Nothing,
    ),
    ("left", "file:./gone", Every),
    ("left", "file:./leaves", Nothing),
    ("left", "workspace:*", Every),
    ("left", "workspace:gone@*", Every),
    ("left", "file:", Every),
    ("left", "file:.", Every),
    ("left", "file:ROOT", Every),
    ("left", "file:ROOT/gone", Every),
    ("left", "file:../head", Every),
    ("left", "file:..", Every),
    ("left", "/", Every),
    ("left", "1.0.0", Nothing),
    ("left", "latest", Nothing),
    ("left", "", Nothing),
    ("left", "npm:other@1.0.0", Nothing),
    ("left", "npm:@f/shared-two@1.0.0", Nothing),
    ("@f/shared-two", "1.0.0", Nothing),
    ("left", "github:owner/name", Nothing),
    ("left", "https://example.invalid/a.tgz", Nothing),
    ("left", "file:../there", Nothing),
    ("left", "file:../gone", Nothing),
    ("left", "file:/gone/x", Nothing),
    ("left", "~/x", Nothing),
];

#[test]
fn a_dependency_of_the_root_links_each_package() -> Fine {
    let mut rows = Vec::new();
    let mut add = |name: String, root: Value, reach| {
        rows.push(Row {
            name,
            root,
            lock: None,
            reach,
        });
    };
    for section in SECTIONS {
        for (name, value, reach) in ROOT_VALUES {
            let root = json!({section: {name: value}});
            add(format!("{section} {name} {value:?}"), root, reach);
            for (spec, place) in [
                (
                    "catalog:",
                    json!({"catalog": {"left": value, "other": ALIAS}}),
                ),
                ("catalog:x", json!({"catalogs": {"x": {"left": value}}})),
            ] {
                let mut root = place;
                root[section] = json!({"left": spec});
                if name == "left" {
                    add(format!("{section} {spec} {value:?}"), root, reach);
                }
            }
        }
        let root = json!({section: {"left": "1.0.0", "right": ALIAS}});
        add(format!("{section} second entry"), root, Shared);
        let root = json!({section: {"left": "catalog:"}, "catalog": {"other": ALIAS}});
        add(format!("{section} catalog: with no entry"), root, Nothing);
        for (name, value) in [("a number", json!({"left": 1})), ("a list", json!([NAME]))] {
            add(format!("{section} {name}"), json!({section: value}), Every);
        }
    }
    judge("root", &rows)
}

const REGISTRY: &str = "http://example.invalid/ext.tgz";

fn lock_with(dirs: &[(&str, &str)], packages: &Value) -> String {
    let mut held = json!({"": {"name": "r"}});
    for (dir, name) in dirs {
        held[*dir] = json!({"name": name, "version": "1.0.0"});
    }
    json!({"lockfileVersion": 2, "configVersion": 1, "workspaces": held, "packages": packages})
        .to_string()
}

fn lock_of(packages: &Value) -> String {
    lock_with(&PACKAGES, packages)
}

fn entry(info: &Value) -> Value {
    json!(["ext@1.0.0", REGISTRY, info, "sha512-x"])
}

fn lock_row(name: impl Into<String>, lock: String, reach: Reach) -> Row {
    Row {
        name: name.into(),
        root: json!({}),
        lock: Some(lock),
        reach,
    }
}

const WRITTEN: &str = r#"{
  "lockfileVersion": 3,
  "configVersion": 1,
  "workspaces": {
    "": {
      "name": "r",
    },
    "packages/app": {
      "name": "app",
      "version": "1.0.0",
    },
    "packages/lone": {
      "name": "lone",
    },
    "packages/plain": {
      "name": "plain",
    },
    "packages/shared": {
      "name": "@f/shared",
    },
  },
  "packages": {
    "@f/shared": ["@f/shared@workspace:packages/shared"],

    "app": ["app@workspace:packages/app"],

    "ext": ["ext@1.0.0", "http://example.invalid/ext.tgz", { "peerDependencies": { "@f/shared": "*" }, "optionalPeers": ["@f/shared"] }, "sha512-x"],
  }
}
"#;

#[test]
fn a_dependency_of_an_installed_package_links_each_package() -> Fine {
    let mut rows = vec![lock_row("the text that Bun writes", WRITTEN.into(), Shared)];
    let mut add = |name: String, packages: Value, reach| {
        rows.push(lock_row(name, lock_of(&packages), reach));
    };
    for section in SECTIONS {
        for (name, value, reach) in [
            (NAME, "^1.0.0", Shared),
            (NAME, "^2.0.0", Shared),
            (NAME, "latest", Shared),
            (NAME, "workspace:*", Shared),
            ("deep", ALIAS, Shared),
            ("deep", "npm:@f/shared", Shared),
            ("deep", "npm:other@1.0.0", Nothing),
            ("deep", "^1.0.0", Nothing),
            ("@f/shared-two", "^1.0.0", Nothing),
        ] {
            let info = json!({"os": "linux", section: {"first": "1.0.0", name: value}});
            let name = format!("{section} {name} {value}");
            add(name.clone(), json!({"ext": entry(&info)}), reach);
            let two = json!({"a": ["a@1.0.0", "", {}, ""], "a/ext": entry(&info)});
            add(format!("{name} below another"), two, reach);
        }
    }
    let info = json!({"dependencies": {NAME: "^1.0.0"}});
    for (name, held) in [
        (
            "Git",
            json!(["ext@github:owner/name#1", info, "owner-name-1"]),
        ),
        ("a name with a scope", json!(["@s/ext@1.0.0", "", info, ""])),
    ] {
        add(name.into(), json!({"ext": held}), Shared);
    }
    for (source, reach) in [
        ("file:packages/shared", Shared),
        ("file:packages/shared/vendor/v", Shared),
        ("file:packages/shared/gone.tgz", Every),
        ("packages/shared/vendor/v.tgz", Shared),
        ("vendor/v.tar.gz", Every),
        ("link:packages/shared", Shared),
        ("link:packages/shared/vendor/v", Every),
        ("file:packages", Every),
        ("file:vendor/v", Every),
        ("link:./vendor/v", Every),
        ("./a.tgz", Every),
        ("root:", Every),
        ("file:../there", Nothing),
        ("link:../there", Nothing),
    ] {
        let two = json!({"a": ["a@1.0.0", "", {}, ""], "a/ext": [format!("ext@{source}"), {}]});
        add(format!("a source {source}"), two, reach);
    }
    for (name, held) in [
        (
            "a workspace package",
            json!(["app@workspace:packages/app", info]),
        ),
        (
            "one with a scope",
            json!(["@s/app@workspace:packages/app", info]),
        ),
    ] {
        add(name.into(), json!({"ext": held}), Nothing);
    }
    add("no installed package".into(), json!({}), Nothing);
    judge("installed", &rows)
}

#[test]
fn a_lock_that_cannot_be_read_links_every_package() -> Fine {
    let plain = entry(&json!({"dependencies": {"left": "1.0.0"}}));
    let sound = lock_of(&json!({"ext": plain}));
    let mut rows = vec![lock_row("sound", sound.clone(), Nothing)];
    for version in ["1", "3"] {
        let text = sound.replace(
            "\"lockfileVersion\":2",
            &format!("\"lockfileVersion\":{version}"),
        );
        rows.push(lock_row(format!("version {version}"), text, Nothing));
    }
    for version in ["0", "4", "2.5", "-1", "\"2\"", "null"] {
        let text = sound.replace(
            "\"lockfileVersion\":2",
            &format!("\"lockfileVersion\":{version}"),
        );
        rows.push(lock_row(format!("version {version}"), text, Every));
    }
    for (name, text) in [
        ("no version", sound.replace("lockfileVersion", "other")),
        ("no packages", sound.replace("\"packages\"", "\"other\"")),
        ("empty", String::new()),
        ("cut", sound.trim_end_matches('}').to_owned()),
        ("a conflict", format!("<<<<<<< a\n{sound}")),
        ("a list", "[]".to_owned()),
        (
            "a name two times",
            sound.replacen('{', "{\"packages\":{},", 1),
        ),
    ] {
        rows.push(lock_row(name, text, Every));
    }
    for (name, packages) in [
        ("packages is a list", json!([])),
        ("an entry is a text", json!({"ext": "ext@1.0.0"})),
        ("an entry is empty", json!({"ext": []})),
        ("an entry starts with an object", json!({"ext": [{}]})),
        ("a name with no source", json!({"ext": ["ext"]})),
        ("a part is a list", json!({"ext": ["ext@1.0.0", []]})),
        ("a part is a number", json!({"ext": ["ext@1.0.0", 1]})),
        (
            "a section is a list",
            json!({"ext": entry(&json!({"dependencies": [NAME]}))}),
        ),
        (
            "a value is a number",
            json!({"ext": entry(&json!({"dependencies": {"a": 1}}))}),
        ),
        ("the second entry", json!({"ext": plain, "last": 1})),
    ] {
        rows.push(lock_row(name, lock_of(&packages), Every));
    }
    judge("unread", &rows)
}

#[test]
fn a_lock_that_is_no_plain_file_links_every_package() -> Fine {
    let sound = lock_of(&json!({}));
    for (name, expected) in [
        ("binary", Every),
        ("both", Nothing),
        ("folder", Every),
        ("link", Every),
    ] {
        let (base, head) = sides(&format!("reached-file-{name}"))?;
        for side in [&base, &head] {
            write(
                side,
                "package.json",
                r#"{"name":"r","workspaces":["packages/*"]}"#,
            )?;
        }
        match name {
            "binary" => write(&head, "bun.lockb", "\0")?,
            "both" => {
                write(&head, "bun.lockb", "\0")?;
                write(&head, "bun.lock", &sound)?;
            }
            "folder" => std::fs::create_dir(head.join("bun.lock"))?,
            _ => {
                write(&head, "kept.lock", &sound)?;
                std::os::unix::fs::symlink("kept.lock", head.join("bun.lock"))?;
            }
        }
        assert_eq!(reach(&base, &head), Ok(expected), "{name}");
    }
    Ok(())
}

#[test]
fn a_package_that_one_side_alone_has_keeps_its_links() -> Fine {
    let ext = entry(&json!({"dependencies": {NAME: "^1.0.0"}}));
    for route in ["installed", "root"] {
        for gone in ["base", "head"] {
            let (base, head) = sides(&format!("reached-side-{route}-{gone}"))?;
            let mut root = json!({"name": "r", "workspaces": ["packages/*"]});
            if route == "root" {
                root["dependencies"] = json!({NAME: "workspace:*"});
            } else {
                let is_there = |one: &&(&str, &str)| gone == "base" || one.0 != SHARED;
                let dirs: Vec<_> = PACKAGES.iter().filter(is_there).copied().collect();
                let text = lock_with(&dirs, &json!({"ext": ext}));
                write(&head, "bun.lock", &text)?;
            }
            for side in [&base, &head] {
                write(side, "package.json", &root.to_string())?;
            }
            let side = if gone == "base" { &base } else { &head };
            std::fs::remove_file(side.join(SHARED).join("package.json"))?;
            let result = pick(&base, &head, &[], &[format!("{SHARED}/index.js")]);
            assert!(!result.is_all(), "{route} {gone}: {result:?}");
            let found = result.packages();
            assert!(found.contains(APP), "{route} {gone}: {found:?}");
        }
    }
    Ok(())
}

#[test]
fn installed_packages_with_no_lock_link_every_package() -> Fine {
    for (name, folders, lock, expected) in [
        ("installed", &["node_modules"][..], None, Every),
        ("below", &["packages/app/node_modules"][..], None, Nothing),
        ("nothing", &[][..], None, Nothing),
        (
            "locked",
            &["node_modules"][..],
            Some(lock_of(&json!({}))),
            Nothing,
        ),
    ] {
        let (base, head) = sides(&format!("reached-no-lock-{name}"))?;
        for side in [&base, &head] {
            write(
                side,
                "package.json",
                r#"{"name":"r","workspaces":["packages/*"]}"#,
            )?;
        }
        for folder in folders {
            std::fs::create_dir_all(head.join(folder))?;
        }
        if let Some(text) = lock {
            write(&head, "bun.lock", &text)?;
        }
        assert_eq!(reach(&base, &head), Ok(expected), "{name}");
    }
    Ok(())
}

fn manifest(name: &str, more: &Value) -> Value {
    let mut found = json!({"name": name, "version": "1.0.0"});
    for (key, value) in more.as_object().into_iter().flatten() {
        found[key] = value.clone();
    }
    found
}

#[test]
fn a_lock_that_does_not_match_a_manifest_is_refused_with_the_file_named() -> Fine {
    let (base, head) = sides("reached-old-lock")?;
    let every = SECTIONS.map(|section| (section, json!({"left": "^1.0.0", "ext": "1.0.0"})));
    let held: Value = every.into_iter().collect();
    let with = |section: &str, value: Value| {
        let mut found = held.clone();
        found[section] = value;
        found
    };
    let plain = json!({});
    let mut rows = vec![
        ("the same", held.clone(), held.clone(), None),
        (
            "another order",
            held.clone(),
            with("dependencies", json!({"ext": "1.0.0", "left": "^1.0.0"})),
            None,
        ),
        (
            "an empty section in the lock",
            json!({"dependencies": {}}),
            plain.clone(),
            None,
        ),
        (
            "an empty section",
            plain.clone(),
            json!({"devDependencies": {}}),
            None,
        ),
        ("another version", held.clone(), manifest("", &held), None),
        (
            "a peer that only the meta field names",
            json!({"peerDependencies": {"left": "*"}, "optionalPeers": ["left"]}),
            json!({"peerDependenciesMeta": {"left": {"optional": true}, "ext": {"optional": false}}}),
            None,
        ),
        (
            "a peer that both fields name",
            json!({"peerDependencies": {"left": "^1.0.0"}, "optionalPeers": ["left"]}),
            json!({"peerDependencies": {"left": "^1.0.0"}, "peerDependenciesMeta": {"left": {"optional": true}}}),
            None,
        ),
        (
            "a new peer that only the meta field names",
            plain.clone(),
            json!({"peerDependenciesMeta": {"left": {"optional": true}}}),
            Some(()),
        ),
        (
            "a script",
            held.clone(),
            with("scripts", json!({"test": "bun test"})),
            None,
        ),
    ];
    for section in SECTIONS {
        for value in [
            json!({"left": "^1.0.0"}),
            json!({"left": "^1.0.0", "ext": "2.0.0"}),
            json!({"left": "^1.0.0", "ext": "1.0.0", "new": "1.0.0"}),
            json!({}),
        ] {
            rows.push((
                section,
                held.clone(),
                with(section, value.clone()),
                Some(()),
            ));
            rows.push((section, with(section, value), held.clone(), Some(())));
        }
    }
    let mut wrong = Vec::new();
    for dir in ["", APP] {
        for (name, in_lock, on_disk, refused) in &rows {
            let own = if dir.is_empty() { "r" } else { "app" };
            let mut on_disk = on_disk.clone();
            on_disk["name"] = json!(own);
            if dir.is_empty() {
                on_disk["workspaces"] = json!(["packages/*"]);
            }
            let file = if dir.is_empty() {
                "package.json".to_owned()
            } else {
                format!("{dir}/package.json")
            };
            for side in [&base, &head] {
                let root = json!({"name": "r", "workspaces": ["packages/*"]});
                write(side, "package.json", &root.to_string())?;
                write(side, "packages/app/package.json", r#"{"name":"app"}"#)?;
                write(side, &file, &on_disk.to_string())?;
            }
            let mut lock: Value = serde_json::from_str(&lock_of(&json!({})))?;
            lock["workspaces"][dir] = manifest(own, in_lock);
            write(&head, "bun.lock", &lock.to_string())?;
            let result = pick(&base, &head, &[], &[format!("{LONE}/index.js")]);
            let expected: Vec<_> = refused.iter().map(|()| old(&file)).collect();
            let closure = with_dependencies(&head, &BTreeSet::from([LONE.to_owned()])).err();
            if result.causes() != expected || closure != expected.first().cloned().map(Some) {
                wrong.push(format!(
                    "{file} {name} {on_disk}: {:?} {closure:?}",
                    result.causes()
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} rows:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    Ok(())
}

#[test]
fn a_peer_that_only_the_meta_field_of_a_package_names_is_a_link() -> Fine {
    for (is_optional, expected) in [(true, true), (false, false)] {
        let (base, head) = sides(&format!("reached-meta-{is_optional}"))?;
        for side in [&base, &head] {
            let root = json!({"name": "r", "workspaces": ["packages/*"]});
            write(side, "package.json", &root.to_string())?;
            let meta = json!({"peerDependenciesMeta": {NAME: {"optional": is_optional}}});
            let own = manifest("app", &meta).to_string();
            write(side, "packages/app/package.json", &own)?;
        }
        let found = pick(&base, &head, &[], &[format!("{SHARED}/index.js")]);
        assert!(!found.is_all(), "{found:?}");
        assert_eq!(found.packages().contains(APP), expected, "{found:?}");
    }
    Ok(())
}

#[test]
fn a_package_folder_that_is_a_link_is_refused_by_name() -> Fine {
    for (name, folder, target) in [
        ("folder", "packages/z", "../real/z"),
        ("above", "more/z", "real"),
    ] {
        let (base, head) = sides(&format!("reached-link-{name}"))?;
        for side in [&base, &head] {
            let root = json!({"name": "r", "workspaces": ["packages/*", "more/*"]});
            write(side, "package.json", &root.to_string())?;
            write(side, "real/z/package.json", r#"{"name":"z"}"#)?;
            let link = if name == "above" { "more" } else { folder };
            std::os::unix::fs::symlink(target, side.join(link))?;
        }
        let dirs = [&PACKAGES[..], &[(folder, "z")]].concat();
        write(&head, "bun.lock", &lock_with(&dirs, &json!({})))?;
        let found = pick(&base, &head, &[], &[format!("{LONE}/index.js")]);
        let expected = Cause::LinkedPackage {
            path: folder.to_owned(),
        };
        assert_eq!(found.causes(), std::slice::from_ref(&expected), "{name}");
        let uses = json!({"dependencies": {"z": "workspace:*"}});
        let mut lock: Value = serde_json::from_str(&lock_with(&dirs, &json!({})))?;
        lock["workspaces"][APP] = manifest("app", &uses);
        write(&head, "bun.lock", &lock.to_string())?;
        let own = manifest("app", &uses).to_string();
        for side in [&base, &head] {
            write(side, "packages/app/package.json", &own)?;
        }
        let found = pick(&base, &head, &[], &[format!("{LONE}/index.js")]);
        assert!(found.causes().contains(&expected), "{name}: {found:?}");
    }
    Ok(())
}

#[test]
fn an_old_lock_is_refused_beside_a_dependency_that_names_no_package() -> Fine {
    let (base, head) = sides("reached-old-unmapped")?;
    let more = json!({"dependencies": {"left": "1.0.0", "v": "file:./v"}});
    for side in [&base, &head] {
        let root = json!({"name": "r", "workspaces": ["packages/*"]});
        write(side, "package.json", &root.to_string())?;
        let own = manifest("app", &more).to_string();
        write(side, "packages/app/package.json", &own)?;
    }
    write(&head, "bun.lock", &lock_of(&json!({})))?;
    let found = pick(&base, &head, &[], &[format!("{LONE}/index.js")]);
    let expected = old("packages/app/package.json");
    assert!(found.causes().contains(&expected), "{found:?}");
    Ok(())
}

fn old(path: &str) -> Cause {
    Cause::OldLock {
        path: path.to_owned(),
    }
}

#[test]
fn a_lock_with_other_packages_or_names_is_refused_and_one_of_another_form_is_not_read() -> Fine {
    let own = [(APP, "app"), (SHARED, NAME), ("packages/plain", "plain")];
    let lone = "packages/lone/package.json";
    let more = |dir, name| [&PACKAGES[..], &[(dir, name)]].concat();
    for (name, dirs, expected) in [
        ("a package is new", own.to_vec(), vec![lone]),
        (
            "a package is gone",
            more("packages/gone", "gone"),
            vec!["packages/gone/package.json"],
        ),
        (
            "another name",
            [&own[..], &[(LONE, "other")]].concat(),
            vec![lone],
        ),
        ("another name of the root", more("", "other"), vec![]),
    ] {
        let (base, head) = sides(&format!("reached-old-{}", name.replace(' ', "-")))?;
        for side in [&base, &head] {
            write(
                side,
                "package.json",
                r#"{"name":"r","workspaces":["packages/*"]}"#,
            )?;
        }
        write(&head, "bun.lock", &lock_with(&dirs, &json!({})))?;
        let result = pick(&base, &head, &[], &[format!("{LONE}/index.js")]);
        let expected: Vec<_> = expected.into_iter().map(old).collect();
        assert_eq!(result.causes(), expected, "{name}");
    }
    let sound = lock_of(&json!({}));
    let rows: Vec<_> = [
        (
            "no workspaces",
            sound.replace("\"workspaces\"", "\"other\""),
        ),
        (
            "a list",
            sound.replace("\"workspaces\":{", "\"workspaces\":[],\"other\":{"),
        ),
    ]
    .into_iter()
    .map(|(name, text)| lock_row(name, text, Every))
    .collect();
    judge("no-workspaces", &rows)
}
