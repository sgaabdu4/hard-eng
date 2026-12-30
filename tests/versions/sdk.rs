use super::fake_host::{Reply, Seen, serve};
use super::ground::{DAY, Fine, Ground, MIDNIGHT, READ, ground, said, stamp, text};
use super::ws::command;
use hard_eng::tools::sha256_hex;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::process::Output;

fn flutter() -> Value {
    let one = |hash: &str, channel: &str, version: &str, arch: &str, age: u64| {
        json!({
            "hash": hash, "channel": channel, "version": version, "dart_sdk_arch": arch,
            "release_date": stamp(MIDNIGHT - age * DAY),
        })
    };
    json!({
        "current_release": { "beta": "b1", "stable": "s3" },
        "releases": [
            one("b1", "beta", "3.52.0-0.1.pre", "x64", 20),
            one("s4", "stable", "3.51.0", "arm64", 30),
            one("s3", "stable", "3.50.4", "x64", 2),
            one("s2", "stable", "3.50.0", "x64", 40),
            one("s1", "stable", "3.47.9", "x64", 90),
        ],
    })
}

/// The list of Flutter, and that of Dart on two pages, with the day on which each release came.
fn releases(seen: &Seen, _: u16) -> Reply {
    let day = |version: &str, age: u64| {
        let name = format!("channels/stable/release/{version}/VERSION");
        json!({ "name": name, "timeCreated": stamp(MIDNIGHT - age * DAY) })
    };
    let target = seen.target.as_str();
    if target.starts_with("/flutter_infra_release/") {
        return Reply::json(&flutter());
    }
    if target == "/dart-archive/channels/stable/release/latest/VERSION" {
        // The day of the build is long before that of the release.
        return Reply::json(&json!({ "version": "3.14.5", "date": "2026-01-01", "revision": "1" }));
    }
    if !target.starts_with("/storage/v1/b/dart-archive/o?") {
        return Reply::missing();
    }
    Reply::json(&if target.ends_with("&pageToken=a%2Fb%3D") {
        json!({ "items": [day("3.14.0", 20), day("3.14.5", 1), day("latest", 1)] })
    } else {
        let old = (0..12).map(|patch| day(&format!("3.13.{patch}"), 60 - patch));
        let items: Vec<Value> = std::iter::once(day("29803", 900)).chain(old).collect();
        json!({ "items": items, "nextPageToken": "a/b=" })
    })
}

fn settings(more: &str) -> String {
    format!("{{\n  \"schema_version\": 1,\n  {more},\n  \"deploy_units\": []\n}}\n")
}

fn refreshed(ground: &Ground) -> Result<Output, Box<dyn Error>> {
    let host = serve(releases)?;
    let mut refresh = ground.command(&["refresh"], READ)?;
    refresh.env("HARD_ENG_TEST_SDKS", host.address());
    Ok(refresh.output()?)
}

#[test]
fn the_sdk_of_the_settings_is_judged_like_each_other_version() -> Fine {
    let ground = ground("sdk")?;
    ground.write("app/hard-eng.json", &settings("\"flutter\": \"3.47.9\""))?;
    ground.write("tool/hard-eng.json", &settings("\"dart\": \"3.13.1\""))?;
    let out = refreshed(&ground)?;
    assert!(
        said(&out).contains("2 of 2 names are known"),
        "{}",
        said(&out)
    );
    let out = ground.run(&[], READ)?;
    let wanted = "\
overdue SDK dart in tool/hard-eng.json: 3.13.1 -> 3.14.0, due since 2026-10-30, and 3.14.5 is due from 2026-12-26
overdue SDK flutter in app/hard-eng.json: 3.47.9 -> 3.50.0, due since 2026-11-17, and 3.50.4 is due from 2026-12-25
hard-eng versions: by the copy of 2026-12-24: 2 overdue
";
    assert_eq!(text(&out.stdout), wanted, "{}", said(&out));
    assert_eq!(out.status.code(), Some(1));
    Ok(())
}

const DEPLOY: &str = "jobs:
  build:
    steps:
      - uses: o/flutter-action@1111111111111111111111111111111111111111 # v3.47.9
        with:
          flutter-version: 3.47.9
          python-version: 3.47.9
      - \"uses\": o/flutter-action@1111111111111111111111111111111111111111 # 3.47.9
";

#[test]
fn a_move_of_flutter_changes_each_file_that_names_it_and_nothing_else() -> Fine {
    let ground = ground("sdk-move")?;
    let old = settings("\"note\": \"flutter 3.47.9\", \"flutter\" : \"3.47.9\"");
    let files = [
        ("hard-eng.json", old.as_str()),
        (".fvmrc", "{\"flutter\": \"3.47.9\"}\n"),
        (".github/workflows/deploy.yml", DEPLOY),
        ("codemagic.yaml", "flutter: 3.47.9\n"),
        ("other.yaml", "flutter: 3.47.90\n"),
        (
            ".github/workflows/image.yml",
            "image: a/flutter:3.47.9@sha256:0123\n",
        ),
        ("mise.toml", "[tools]\nflutter = \"3.47.9\"\n"),
        ("tool/get.sh", "FLUTTER_VERSION=3.47.9\n"),
        ("docker/Dockerfile.ci", "FROM a/flutter:3.47.9\n"),
        ("Makefile", "sdk:\n\tfvm install 3.47.9 # Flutter\n"),
        ("tool/other.sh", "NODE_VERSION=3.47.9\n"),
        ("docs/log.md", "Flutter 3.47.9 is here.\n"),
    ];
    for (file, text) in files {
        ground.write(file, text)?;
    }
    ground.commit("base")?;
    ground.git(&["switch", "-q", "-c", "work"])?;
    refreshed(&ground)?;

    let out = ground.run(&["move"], READ)?;
    let told = said(&out);
    let step = "1 SDK is due too. Next step on a branch of its own: hard-eng versions move flutter";
    assert!(told.contains(step), "{told}");
    assert_eq!(ground.git(&["status", "--porcelain"])?, "");

    let out = ground.run(&["move", "flutter"], READ)?;
    let told = said(&out);
    assert_eq!(out.status.code(), Some(0), "{told}");
    for line in [
        "moved SDK flutter 3.47.9 -> 3.50.0 in hard-eng.json",
        "codemagic.yaml still names 3.47.9.",
        ".github/workflows/image.yml still names 3.47.9.",
        "mise.toml still names 3.47.9.",
        "tool/get.sh still names 3.47.9.",
        "docker/Dockerfile.ci still names 3.47.9.",
        "Makefile still names 3.47.9.",
        "git add -- .fvmrc .github/workflows/deploy.yml hard-eng.json",
    ] {
        assert!(told.contains(line), "{line}: {told}");
    }
    for file in ["other.yaml", "tool/other.sh", "docs/log.md"] {
        assert!(!told.contains(file), "{file}: {told}");
    }
    let read = |file: &str| fs::read_to_string(ground.root.join(file));
    let new = old.replace("\"flutter\" : \"3.47.9\"", "\"flutter\" : \"3.50.0\"");
    assert_eq!(read("hard-eng.json")?, new);
    assert_eq!(read(".fvmrc")?, "{\"flutter\": \"3.50.0\"}\n");
    let deploy = DEPLOY.replace("flutter-version: 3.47.9", "flutter-version: 3.50.0");
    assert_eq!(read(".github/workflows/deploy.yml")?, deploy);
    assert_eq!(read("codemagic.yaml")?, files[3].1);
    Ok(())
}

/// An older branch asks the same stored list, and a day later the list still tells its releases.
#[test]
fn the_list_holds_the_releases_below_the_version_in_use_too() -> Fine {
    let ground = ground("sdk-older")?;
    ground.write("hard-eng.json", &settings("\"dart\": \"3.14.0\""))?;
    refreshed(&ground)?;
    ground.write("hard-eng.json", &settings("\"dart\": \"3.13.11\""))?;
    let out = ground.run(&[], READ)?;
    let line = "overdue SDK dart in hard-eng.json: 3.13.11 -> 3.14.0";
    assert!(said(&out).contains(line), "{}", said(&out));
    Ok(())
}

/// `.fvmrc` above the settings counts for them, and one below other settings does not.
#[test]
fn a_move_of_flutter_takes_the_file_of_the_version_manager_that_counts_and_names_the_locks() -> Fine
{
    let ground = ground("sdk-near")?;
    let fvm = "{\"flutter\": \"3.47.9\"}\n";
    let files = [
        ("one/hard-eng.json", settings("\"flutter\": \"3.47.9\"")),
        ("one/parts/.fvmrc", fvm.to_owned()),
        ("one/pubspec.lock", "packages: {}\n".to_owned()),
        (
            "one/held/hard-eng.json",
            settings("\"flutter\": \"3.50.0\""),
        ),
        ("one/held/.fvmrc", fvm.to_owned()),
        ("other/pubspec.lock", "packages: {}\n".to_owned()),
        (".fvmrc", fvm.to_owned()),
    ];
    for (file, text) in &files {
        ground.write(file, text)?;
    }
    ground.commit("base")?;
    ground.git(&["switch", "-q", "-c", "work"])?;
    refreshed(&ground)?;
    let out = ground.run(&["move", "flutter"], READ)?;
    let told = said(&out);
    assert_eq!(out.status.code(), Some(0), "{told}");
    for line in [
        "git add -- .fvmrc one/hard-eng.json one/parts/.fvmrc one/pubspec.lock\n",
        "one/held/.fvmrc still names 3.47.9.",
        "get the new SDK on this machine, and run its pub get in each package. When `hard-eng version-only` then says no, the request needs a plan",
    ] {
        assert!(told.contains(line), "{line}: {told}");
    }
    let changed = ground.git(&["diff", "--name-only"])?;
    let wanted = ".fvmrc\none/hard-eng.json\none/parts/.fvmrc";
    assert_eq!(changed.trim(), wanted);
    Ok(())
}

/// `app` alone would leave the workflow above it behind.
#[test]
fn a_move_of_flutter_below_the_top_moves_nothing_when_a_file_above_names_it_too() -> Fine {
    let ground = ground("sdk-below")?;
    ground.write("app/hard-eng.json", &settings("\"flutter\": \"3.47.9\""))?;
    ground.write(".github/workflows/deploy.yml", DEPLOY)?;
    ground.commit("base")?;
    ground.git(&["switch", "-q", "-c", "work"])?;
    let host = serve(releases)?;
    let mut refresh = ground.command(&["refresh", "--root", "app"], READ)?;
    refresh.env("HARD_ENG_TEST_SDKS", host.address());
    refresh.output()?;
    let out = ground.run(&["move", "flutter", "--root", "app"], READ)?;
    let told = said(&out);
    let line = ".github/workflows/deploy.yml above this project names flutter 3.47.9 too";
    assert!(told.contains(line) && !out.status.success(), "{told}");
    assert_eq!(ground.git(&["status", "--porcelain"])?, "");
    Ok(())
}

/// The second project cannot be written, so the first one gets its bytes back.
#[test]
fn a_move_of_flutter_that_fails_halfway_leaves_no_file_moved() -> Fine {
    let ground = ground("sdk-half")?;
    let files = [
        ("a/hard-eng.json", settings("\"flutter\": \"3.47.9\"")),
        (
            "b/hard-eng.json",
            settings("\"flutter\\u0072\": \"1\", \"flutt\\u0065r\": \"3.47.9\""),
        ),
    ];
    for (file, text) in &files {
        ground.write(file, text)?;
    }
    ground.commit("base")?;
    ground.git(&["switch", "-q", "-c", "work"])?;
    refreshed(&ground)?;
    let out = ground.run(&["move", "flutter"], READ)?;
    assert!(!out.status.success(), "{}", said(&out));
    assert!(
        said(&out).contains("b/hard-eng.json was not written"),
        "{}",
        said(&out)
    );
    assert_eq!(ground.git(&["status", "--porcelain"])?, "");
    Ok(())
}

/// The texts of a move are those of install, so the request holds nothing but the version.
#[test]
fn a_moved_flutter_version_leaves_the_workflow_as_install_writes_it() -> Fine {
    let workflow = ".github/workflows/ci.yml";
    let ground = ground("sdk-install")?;
    let run = |words: &[&str]| -> Result<Output, Box<dyn Error>> {
        let mut program = command::program()?;
        program
            .args(words)
            .env("XDG_DATA_HOME", &ground.xdg)
            .env("HOME", &ground.tools);
        Ok(program.current_dir(&ground.root).output()?)
    };
    let program = sha256_hex(&fs::read(env!("CARGO_BIN_EXE_hard-eng"))?);
    let build = |platform: &str| {
        let archive = "0".repeat(64);
        format!("{platform} {archive} {program} https://example.invalid/{platform}.gz\n")
    };
    let lock = ["darwin-arm64", "linux-x64"].map(build).concat();
    ground.write(".he/hard-eng.lock", &format!("hard-eng-lock 1\n{lock}"))?;
    let app = "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n";
    ground.write("pubspec.yaml", app)?;
    let named = settings("\"base_branch\": \"main\", \"flutter\": \"3.47.9\"");
    ground.write("hard-eng.json", &named)?;
    ground.git(&["remote", "add", "origin", "https://example.invalid/a.git"])?;
    ground.commit("base")?;
    ground.git(&["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    let out = run(&["install"])?;
    assert!(out.status.success(), "{}", said(&out));
    ground.commit("installed")?;
    ground.git(&["switch", "-q", "-c", "work"])?;

    refreshed(&ground)?;
    let out = ground.run(&["move", "flutter"], READ)?;
    assert!(out.status.success(), "{}", said(&out));
    let read = || fs::read_to_string(ground.root.join(workflow));
    let moved = read()?;
    assert!(moved.contains("Install Flutter 3.50.0"), "{moved}");
    assert!(!moved.contains("3.47.9"), "{moved}");
    let out = run(&["install"])?;
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(read()?, moved);

    let judged = || run(&["version-only", "--base", "main"]);
    let wanted = format!(
        "hard-eng version-only: yes, this change only moves versions\n  {workflow}: flutter 3.47.9 -> 3.50.0\n  hard-eng.json: flutter 3.47.9 -> 3.50.0\n"
    );
    assert_eq!(said(&judged()?), wanted);
    let weaker = moved.replace("sha256sum -c -", "cat");
    assert_ne!(weaker, moved);
    ground.write(workflow, &weaker)?;
    let out = judged()?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    Ok(())
}
