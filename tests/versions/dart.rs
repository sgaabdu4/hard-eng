use super::fake_host::{Fake, Reply, Seen, serve};
use super::ground::{DAY, Fine, Ground, MIDNIGHT, READ, ground, said, stamp, text};
use serde_json::{Value, json};
use std::error::Error;
use std::fmt::Write as _;
use std::fs;

const CONFIG: &str = ".dart_tool/package_config.json";

fn package(name: &str, latest: &str, releases: &[(&str, u64)]) -> Value {
    let release = |(version, age): &(&str, u64)| json!({ "version": version, "published": stamp(MIDNIGHT - age * DAY) });
    let versions: Vec<Value> = releases.iter().map(release).collect();
    json!({ "name": name, "latest": { "version": latest }, "versions": versions })
}

fn registry(seen: &Seen, _: u16) -> Reply {
    let Some(name) = seen.target.strip_prefix("/api/packages/") else {
        return Reply::missing();
    };
    let age = |version: &'static str, days: u64| (version, days);
    match name {
        "late" => Reply::json(&package(
            name,
            "2.0.0",
            &[age("1.0.0", 90), age("1.1.0", 20), age("2.0.0", 8)],
        )),
        "young" => Reply::json(&package(
            name,
            "1.1.0",
            &[age("1.0.0", 90), age("1.1.0", 1)],
        )),
        "newest" => Reply::json(&package(
            name,
            "1.0.0+2",
            &[age("1.0.0+2", 90), age("2.0.0-dev.1", 30)],
        )),
        "back" => {
            let mut back = package(name, "1.0.0", &[age("1.0.0", 90), age("1.1.0", 20)]);
            back["versions"][1]["retracted"] = json!(true);
            back["latest"]["version"] = json!("1.1.0");
            Reply::json(&back)
        }
        "other" => Reply::json(&package("late", "1.0.0", &[age("1.0.0", 90)])),
        _ => Reply::missing(),
    }
}

/// The lock file of an app with these packages: name, kind and version.
fn lock(address: &str, packages: &[(&str, &str, &str)]) -> Result<String, Box<dyn Error>> {
    let mut lock = "packages:\n".to_owned();
    for (name, kind, version) in packages {
        write!(
            lock,
            "  {name}:\n    dependency: \"{kind}\"\n    description:\n      name: {name}\n      sha256: \"{}\"\n      url: \"{address}\"\n    source: hosted\n    version: \"{version}\"\n",
            "0".repeat(64)
        )?;
    }
    Ok(lock + "sdks:\n  dart: \">=3.9.0 <4.0.0\"\n")
}

fn app(
    name: &str,
    address: &str,
    packages: &[(&str, &str, &str)],
) -> Result<Ground, Box<dyn Error>> {
    let ground = ground(name)?;
    ground.write("app/pubspec.yaml", "name: app\n")?;
    ground.write("app/pubspec.lock", &lock(address, packages)?)?;
    Ok(ground)
}

/// The lines of `versions` after a refresh, and its exit code.
fn told(ground: &Ground) -> Result<(String, Option<i32>), Box<dyn Error>> {
    ground.run(&["refresh"], READ)?;
    let out = ground.run(&[], READ)?;
    assert!(out.stderr.is_empty(), "{}", said(&out));
    Ok((text(&out.stdout), out.status.code()))
}

fn asked(host: &Fake) -> Vec<String> {
    let mut asked: Vec<String> = host.targets().into_iter().map(|seen| seen.target).collect();
    asked.sort_unstable();
    asked
}

#[test]
fn each_direct_package_of_a_dart_lock_is_judged_by_its_registry() -> Fine {
    let host = serve(registry)?;
    let ground = app(
        "dart",
        &host.address(),
        &[
            ("late", "direct main", "1.0.0"),
            ("young", "direct dev", "1.0.0"),
            ("newest", "direct main", "1.0.0+2"),
            ("back", "direct main", "1.0.0"),
            ("gone", "direct main", "1.0.0"),
            ("other", "direct main", "1.0.0"),
            ("deep", "transitive", "1.0.0"),
        ],
    )?;
    ground.write("lib/pubspec.yaml", "name: lib\n")?;
    let (told, code) = told(&ground)?;
    let wanted = "\
overdue Dart package late in app/pubspec.lock: 1.0.0 -> 2.0.0, due since 2026-12-07
soon Dart package young in app/pubspec.lock: 1.0.0 -> 1.1.0, due from 2026-12-26
not known Dart package gone in app/pubspec.lock: the registry answered 404
not known Dart package other in app/pubspec.lock: the registry answered for another name
not read lib/pubspec.yaml: no pubspec.lock holds its packages
hard-eng versions: by the copy of 2026-12-24: 1 overdue, 1 soon, 2 not known, 2 newest
";
    assert_eq!(told, wanted);
    assert_eq!(code, Some(1));
    let names = ["back", "gone", "late", "newest", "other", "young"];
    assert_eq!(
        asked(&host),
        names.map(|name| format!("/api/packages/{name}"))
    );
    Ok(())
}

#[test]
fn a_release_that_another_resolved_package_refuses_does_not_count() -> Fine {
    let host = serve(registry)?;
    for (name, kind, range, wanted) in [
        ("caret", "direct main", "^1.0.0", Some("1.1.0")),
        ("exact", "direct main", "1.0.0", None),
        ("between", "direct main", ">=1.0.0 <2.0.0", Some("1.1.0")),
        ("any", "direct main", "any", Some("2.0.0")),
        ("unknown", "direct main", "one", Some("2.0.0")),
        ("free", "direct overridden", "1.0.0", Some("2.0.0")),
    ] {
        let packages = [("late", kind, "1.0.0")];
        let ground = app(&format!("dart-{name}"), &host.address(), &packages)?;
        let sdk = ground.tools.join("flutter");
        fs::create_dir_all(&sdk)?;
        let spec = format!("name: flutter\ndependencies:\n  late: \"{range}\"\n");
        fs::write(sdk.join("pubspec.yaml"), spec)?;
        // The project can change its own range, so that one keeps nothing back.
        ground.write(
            "app/pubspec.yaml",
            "name: app\ndependencies:\n  late: 1.0.0\n",
        )?;
        let sdk = hard_eng::git::path_text(&sdk)?.to_owned();
        let config = json!({ "configVersion": 2, "packages": [
            { "name": "flutter", "rootUri": format!("file://{sdk}") },
            { "name": "app", "rootUri": "../" },
        ]});
        ground.write(&format!("app/{CONFIG}"), &config.to_string())?;
        let (told, _) = told(&ground)?;
        match wanted {
            Some(to) => assert!(
                told.contains(&format!("late in app/pubspec.lock: 1.0.0 -> {to},")),
                "{name}: {told}"
            ),
            None => assert!(told.contains(": 1 newest"), "{name}: {told}"),
        }
    }
    Ok(())
}

#[test]
fn a_registry_with_a_login_or_without_https_gets_no_request() -> Fine {
    let login = "user:word";
    for address in [
        "http://pub.test",
        &format!("https://{login}@pub.test"),
        "https://pub.test?token=word",
    ] {
        let ground = app("dart-address", address, &[("late", "direct main", "1.0.0")])?;
        let out = ground.run(&["refresh"], READ)?;
        let said = said(&out);
        assert!(
            said.contains("the program asks only a plain https address"),
            "{said}"
        );
        assert!(!said.contains("word"), "{said}");
    }
    Ok(())
}
