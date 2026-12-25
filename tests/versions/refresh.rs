use super::ground::{DAY, Fine, Ground, MIDNIGHT, READ, ground, lock_of, project, said};
use serde_json::json;
use std::fs;

/// The real answer of the pinned Bun 1.5.0 for `bun info ms --json --no-cache` on 24 December
/// 2026, without the fields that name people.
const RECORDED: &str = include_str!("info/ms.json");

#[test]
fn the_recorded_answer_of_bun_gives_each_stable_release_with_its_date() -> Fine {
    let ground = project("recorded", &[("ms", "2.1.2")])?;
    ground.answer("ms", RECORDED)?;
    let out = ground.refresh()?;
    assert!(out.status.success(), "{}", said(&out));
    let copy = ground.stored()?;
    assert_eq!(copy.read, READ);
    let known = copy.names.get("package ms").ok_or("ms is not stored")?;
    let known = known.clone()?;
    assert_eq!(known.latest.as_deref(), Some("2.1.3"));
    assert_eq!(known.releases.len(), 19);
    assert!(known.releases.keys().all(|one| !one.contains('-')));
    // 2020-12-08T13:54:35.223Z
    assert_eq!(known.releases.get("2.1.3"), Some(&Some(1_607_435_675)));
    Ok(())
}

#[test]
fn each_direct_package_is_asked_one_time_and_no_other() -> Fine {
    let ground = ground("direct")?;
    let root = json!({
        "name": "root",
        "workspaces": { "packages": ["apps/*"], "catalog": { "by-catalog": "^1.0.0" } },
        "dependencies": { "plain": "^1.0.0", "other-name": "npm:real-name@^1.0.0", "at-git": "github:o/n" },
        "overrides": { "forced": "1.0.0" },
    });
    let app = json!({
        "name": "app",
        "dependencies": { "plain": "^1.0.0", "by-catalog": "catalog:", "lib": "workspace:*" },
        "devDependencies": { "@scope/dev": "^1.0.0" },
        "peerDependencies": { "peer": "^1.0.0" },
    });
    ground.write("package.json", &root.to_string())?;
    ground.write("apps/app/package.json", &app.to_string())?;
    ground.write("apps/lib/package.json", r#"{"name": "lib"}"#)?;
    let mut app_in_lock = app.clone();
    app_in_lock["name"] = json!("app");
    let spaces = json!({
        "": { "name": "root", "dependencies": root["dependencies"] },
        "apps/app": app_in_lock,
        "apps/lib": { "name": "lib" },
    });
    let further = json!({
        "overrides": root["overrides"],
        "catalog": root["workspaces"]["catalog"],
    });
    let lock = lock_of(
        spaces,
        further,
        &[
            ("plain", "plain@1.0.0", ""),
            ("app/plain", "plain@1.5.0", ""),
            ("other-name", "real-name@1.0.0", ""),
            ("at-git", "at-git@github:o/n#abc", ""),
            ("by-catalog", "by-catalog@1.0.0", ""),
            ("forced", "forced@1.0.0", ""),
            ("@scope/dev", "@scope/dev@1.0.0", ""),
            ("peer", "peer@1.0.0", ""),
            ("transitive", "transitive@1.0.0", ""),
            ("lib", "lib@workspace:apps/lib", ""),
            ("app", "app@workspace:apps/app", ""),
        ],
    );
    ground.write("bun.lock", &lock)?;
    ground.commit("base")?;
    let names = ["@scope/dev", "by-catalog", "forced", "plain", "real-name"];
    for name in names {
        ground.answers(name, "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    }
    let out = ground.refresh()?;
    assert!(out.status.success(), "{}", said(&out));
    assert!(
        said(&out).contains("5 of 5 names are known"),
        "{}",
        said(&out)
    );
    assert_eq!(ground.asked()?, names);
    Ok(())
}

#[test]
fn a_package_of_an_installed_skill_is_not_one_of_the_project() -> Fine {
    let ground = project("skill", &[("own", "1.0.0")])?;
    let manifest = r#"{"name": "one", "dependencies": {"foreign": "1.0.0"}}"#;
    for folder in [".agents", ".claude", "docs/.codex"] {
        ground.write(&format!("{folder}/skills/one/package.json"), manifest)?;
    }
    ground.commit("skills")?;
    ground.answers("own", "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    let out = ground.refresh()?;
    assert!(out.status.success(), "{}", said(&out));
    let told = said(&ground.run(&[], READ)?);
    assert!(!(said(&out) + &told).contains("skills"), "{told}");
    let names: Vec<String> = ground.stored()?.names.into_keys().collect();
    assert_eq!(names, ["package own"]);
    Ok(())
}

#[test]
fn a_package_that_only_the_default_branch_holds_is_asked_too() -> Fine {
    let ground = project("default", &[("old", "1.0.0"), ("both", "1.0.0")])?;
    ground.git(&["update-ref", "refs/remotes/origin/main", "HEAD"])?;
    ground.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ])?;
    ground.holds(&[("both", "1.0.0"), ("new", "1.0.0")])?;
    for name in ["old", "both", "new"] {
        ground.answers(name, "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    }
    let out = ground.refresh()?;
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(ground.asked()?, ["both", "new", "old"]);
    Ok(())
}

#[test]
fn a_private_name_is_asked_only_where_the_settings_send_it() -> Fine {
    let ground = ground("private")?;
    let manifest = json!({ "dependencies": { "@acme/tool": "^1.0.0", "plain": "^1.0.0" } });
    ground.write("package.json", &manifest.to_string())?;
    let address = "https://npm.acme.test/@acme/tool/-/tool-1.0.0.tgz";
    let lock = super::ground::lock(
        &manifest,
        &[
            ("@acme/tool", "@acme/tool@1.0.0", address),
            ("plain", "plain@1.0.0", ""),
        ],
    );
    ground.write("bun.lock", &lock)?;
    ground.commit("base")?;
    for name in ["@acme/tool", "plain"] {
        ground.answers(name, "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    }
    let out = ground.refresh()?;
    assert!(out.status.success(), "{}", said(&out));
    assert_eq!(ground.asked()?, ["plain"]);
    let line = said(&out);
    for word in [
        "not known: package @acme/tool",
        "npm.acme.test",
        "Next step",
    ] {
        assert!(line.contains(word), "no {word}: {line}");
    }
    let copy = ground.stored()?;
    assert!(matches!(copy.names.get("package @acme/tool"), Some(Err(_))));

    fs::write(ground.tools.join("host"), "npm.acme.test:443")?;
    let out = ground.refresh()?;
    assert!(
        said(&out).contains("2 of 2 names are known"),
        "{}",
        said(&out)
    );
    assert_eq!(ground.asked()?, ["@acme/tool", "plain", "plain"]);
    Ok(())
}

#[test]
fn one_name_that_fails_stops_no_other_and_is_told_with_its_cause() -> Fine {
    let ground = project(
        "one-fails",
        &[("bad", "1.0.0"), ("good", "1.0.0"), ("odd", "1.0.0")],
    )?;
    ground.answers("good", "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    let words = "\n404 Not \u{1b}[31mFound: https://user:planted-password@npm.test/bad\n";
    ground.fails("bad", words)?;
    ground.answers("odd", "1.0.0", &[])?;
    ground.answer(
        "odd",
        r#"{"name": "another", "versions": [], "dist-tags": {}}"#,
    )?;
    let out = ground.refresh()?;
    let line = said(&out);
    assert!(out.status.success(), "{line}");
    assert!(line.contains("1 of 3 names are known"), "{line}");
    assert!(
        line.contains("not known: package bad: the registry gave no answer: 404 Not  [31mFound"),
        "{line}"
    );
    assert!(
        line.contains("not known: package odd: the registry answered for another name"),
        "{line}"
    );
    assert!(
        !line.contains("planted-password") && !line.contains('\u{1b}'),
        "{line}"
    );
    let copy = ground.stored()?;
    assert!(matches!(copy.names.get("package good"), Some(Ok(_))));
    assert!(matches!(copy.names.get("package bad"), Some(Err(_))));
    Ok(())
}

#[test]
fn a_refresh_that_learns_nothing_leaves_the_old_copy() -> Fine {
    let ground = project("nothing", &[("only", "1.0.0")])?;
    ground.answers("only", "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    assert!(ground.refresh()?.status.success());
    let old = ground.stored()?;
    ground.fails("only", "ConnectionRefused")?;
    let out = ground.run(&["refresh"], READ + 60)?;
    assert_eq!(out.status.code(), Some(2), "{}", said(&out));
    assert!(said(&out).contains("ConnectionRefused"), "{}", said(&out));
    assert_eq!(ground.stored()?, old);
    Ok(())
}

#[test]
fn at_most_eight_requests_run_at_once() -> Fine {
    let names: Vec<String> = (0..24).map(|number| format!("p{number}")).collect();
    let held: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "1.0.0")).collect();
    let ground = project("eight", &held)?;
    for name in &names {
        ground.answers(name, "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    }
    let out = ground.refresh()?;
    assert!(
        said(&out).contains("24 of 24 names are known"),
        "{}",
        said(&out)
    );
    let mut most = 0;
    for line in fs::read_to_string(ground.tools.join("at-once"))?.lines() {
        most = most.max(line.trim().parse::<u32>()?);
    }
    assert!((2..=8).contains(&most), "{most} at once");
    Ok(())
}

#[test]
fn the_stored_list_of_known_faults_judges_the_version_in_use_and_the_newest_ones() -> Fine {
    let ground = project("faults", &[("holed", "1.0.0")])?;
    let releases: Vec<(String, u64)> = (0..14)
        .map(|minor| (format!("1.{minor}.0"), MIDNIGHT - (90 - minor) * DAY))
        .collect();
    let releases: Vec<(&str, u64)> = releases
        .iter()
        .map(|(one, at)| (one.as_str(), *at))
        .collect();
    ground.answers("holed", "1.12.0", &releases)?;
    ground.list(
        "holed@1.0.0 GHSA-1 CWE-1\nholed@1.12.0 MAL-2 CWE-506\nother@1.0.0 X CWE-1\n",
        0,
    )?;
    let out = ground.refresh()?;
    assert!(out.status.success(), "{}", said(&out));
    let copy = ground.stored()?;
    assert_eq!(copy.no_faults, None);
    let known = copy
        .names
        .get("package holed")
        .ok_or("not stored")?
        .clone()?;
    let judged: Vec<&str> = known.judged.iter().map(String::as_str).collect();
    let wanted = [
        "1.0.0", "1.10.0", "1.11.0", "1.12.0", "1.3.0", "1.4.0", "1.5.0", "1.6.0", "1.7.0",
        "1.8.0", "1.9.0",
    ];
    assert_eq!(judged, wanted);
    assert_eq!(known.faults.len(), 2);
    assert_eq!(known.faults["1.0.0"], ["GHSA-1".to_owned()].into());
    assert_eq!(known.malware, ["1.12.0".to_owned()].into());
    Ok(())
}

#[test]
fn a_list_of_known_faults_that_is_too_old_is_told_and_stops_no_name() -> Fine {
    let ground = project("old-list", &[("only", "1.0.0")])?;
    ground.answers("only", "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    ground.list("a@1.0.0 X CWE-1\n", DAY + 1)?;
    let out = ground.refresh()?;
    assert!(out.status.success(), "{}", said(&out));
    for word in [
        "known faults are not read",
        "hard-eng packages refresh",
        "1 of 1",
    ] {
        assert!(said(&out).contains(word), "no {word}: {}", said(&out));
    }
    assert!(ground.stored()?.no_faults.is_some());
    Ok(())
}

/// All that is in the folder of the stored copies.
fn on_disk(ground: &Ground) -> Result<String, Box<dyn std::error::Error>> {
    let mut all = String::new();
    for file in fs::read_dir(ground.xdg.join("hard-eng/versions"))? {
        all += &fs::read_to_string(file?.path())?;
    }
    Ok(all)
}

#[test]
fn a_login_in_an_address_of_the_lock_is_not_printed_and_not_stored() -> Fine {
    let ground = ground("login")?;
    let far = "https://me:planted-password@files.test/far.tgz?key=planted-key";
    let names = ["@acme/tool", "own", "plain", "slash", "twice"];
    let mut manifest = json!({ "dependencies": { "far": far } });
    let mut packages = json!({ "far": [format!("far@{far}"), {}, "sha512-far"] });
    for (name, address) in [
        (
            "@acme/tool",
            "https://bob:planted-password@npm.acme.test/@acme/tool/-/tool-1.0.0.tgz",
        ),
        (
            "own",
            "https://bob:planted-password@registry.npmjs.org/own/-/own-1.0.0.tgz",
        ),
        ("plain", ""),
        (
            "slash",
            "https://bob:planted/password@npm.acme.test/slash/-/slash-1.0.0.tgz",
        ),
        (
            "twice",
            "https://bob:planted@password@npm.acme.test/twice/-/twice-1.0.0.tgz",
        ),
    ] {
        manifest["dependencies"][name] = json!("^1.0.0");
        packages[name] = json!([format!("{name}@1.0.0"), address, {}, "sha512-x"]);
        ground.answers(name, "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    }
    let lock = json!({
        "lockfileVersion": 1,
        "workspaces": { "": { "dependencies": manifest["dependencies"] } },
        "packages": packages,
    });
    ground.write("package.json", &manifest.to_string())?;
    ground.write("bun.lock", &lock.to_string())?;
    ground.commit("base")?;
    let refreshed = ground.refresh()?;
    let told = ground.run(&[], READ)?;
    let all = said(&refreshed) + &said(&told);
    let stored = on_disk(&ground)?;
    for text in [&all, &stored] {
        assert!(!text.contains("planted"), "{text}");
        assert!(!text.contains("bob"), "{text}");
        for name in names {
            assert!(
                text.contains(name) || name == "own" || name == "plain",
                "no {name}: {text}"
            );
        }
        assert!(
            text.contains("bun.lock takes it from npm.acme.test, and"),
            "{text}"
        );
    }
    assert!(
        all.contains("far comes from https://files.test/far.tgz, and no registry"),
        "{all}"
    );
    assert_eq!(ground.asked()?, ["own", "plain"]);
    Ok(())
}

#[test]
fn the_cause_is_the_error_and_not_a_warning_before_it() -> Fine {
    let ground = project(
        "cause",
        &[("busy", "1.0.0"), ("good", "1.0.0"), ("odd", "1.0.0")],
    )?;
    ground.answers("good", "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    // The words of the pinned Bun 1.5.0 for a registry that answers 429 with `Retry-After`.
    let wait = "warn: registry asked to wait 1s before retrying\n".repeat(5);
    ground.fails(
        "busy",
        &format!("{wait}\n429 Too Many Requests: https://me:planted@npm.test/busy\n"),
    )?;
    ground.fails("odd", &wait)?;
    let all = said(&ground.refresh()?);
    for line in [
        "not known: package busy: the registry gave no answer: 429 Too Many Requests: https://npm.test/busy",
        "not known: package odd: the registry gave no answer: warn: registry asked to wait 1s before retrying",
    ] {
        assert!(all.lines().any(|own| own == line), "{line}: {all}");
    }
    Ok(())
}

#[test]
fn a_name_that_starts_like_a_flag_is_not_given_to_bun() -> Fine {
    let ground = project("flag", &[("-g", "1.0.0"), ("good", "1.0.0")])?;
    for name in ["-g", "good"] {
        ground.answers(name, "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    }
    let all = said(&ground.refresh()?);
    assert!(
        all.contains("not known: package -g: its name starts like a flag"),
        "{all}"
    );
    assert_eq!(ground.asked()?, ["good"]);
    Ok(())
}
