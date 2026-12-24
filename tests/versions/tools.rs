use super::fake_host::{Fake, Reply, Seen, serve};
use super::ground::{DAY, Fine, Ground, MIDNIGHT, READ, ground, said, stamp, text};
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::process::Output;

fn host(seen: &Seen, _: u16) -> Reply {
    let release = |tag: &str, age: u64| json!({ "tag_name": tag, "draft": false, "prerelease": false, "published_at": stamp(MIDNIGHT - age * DAY) });
    match seen.target.as_str() {
        "/repos/o/runner/releases/latest" => Reply::json(&release("runner-v1.10.0", 4)),
        "/repos/o/runner/releases?per_page=100&page=1" => Reply::json(&json!([
            release("canary", 1),
            release("other-v9.0.0", 1),
            release("runner-v1.10.0", 4),
            release("runner-v1.9.0", 90),
        ])),
        _ => Reply::missing(),
    }
}

fn tool(version: &str, addresses: &[(&str, &str)]) -> Value {
    let platforms: serde_json::Map<String, Value> = addresses
        .iter()
        .map(|(platform, address)| {
            let artifact = json!({
                "url": address,
                "sha256": "0".repeat(64),
                "root": "",
                "binary": "x",
                "content_sha256": "0".repeat(64),
            });
            ((*platform).to_owned(), artifact)
        })
        .collect();
    json!({ "version": version, "platforms": platforms })
}

fn tools(name: &str) -> Result<Ground, Box<dyn Error>> {
    let ground = ground(name)?;
    let lock = json!({ "schema": 1, "tools": {
        "runner": tool("1.9.0", &[
            ("darwin-arm64", "https://github.com/o/runner/releases/download/runner-v1.9.0/mac.zip"),
            ("linux-x64", "https://github.com/o/runner/releases/download/runner-v1.9.0/linux.zip"),
        ]),
        "scan": tool("1.0.0", &[
            ("darwin-arm64", "https://registry.npmjs.org/@scan/mac/-/mac-1.0.0.tgz"),
            ("linux-x64", "https://registry.npmjs.org/@scan/linux/-/linux-1.0.0.tgz"),
        ]),
        "far": tool("1.0.0", &[("linux-x64", "https://far.test/far-1.0.0.zip")]),
    }});
    ground.write("tools.lock.json", &lock.to_string())?;
    ground.write("other/tools.lock.json", r#"{"tools": []}"#)?;
    // The newest release is not there for each platform.
    let old = ("1.0.0", MIDNIGHT - 90 * DAY);
    let mac = [
        old,
        ("1.1.0", MIDNIGHT - 9 * DAY),
        ("1.2.0", MIDNIGHT - 8 * DAY),
    ];
    ground.answers("@scan/mac", "1.2.0", &mac)?;
    ground.answers(
        "@scan/linux",
        "1.1.0",
        &[old, ("1.1.0", MIDNIGHT - 6 * DAY)],
    )?;
    Ok(ground)
}

fn refresh(ground: &Ground, host: &Fake) -> Result<Output, Box<dyn Error>> {
    Ok(ground
        .command(&["refresh"], READ)?
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", host.address())
        .env("GITHUB_TOKEN", "test-token")
        .output()?)
}

#[test]
fn each_tool_is_judged_by_the_releases_of_its_address() -> Fine {
    let ground = tools("tools")?;
    let host = serve(host)?;
    let out = refresh(&ground, &host)?;
    assert!(
        said(&out).contains("2 of 2 names are known"),
        "{}",
        said(&out)
    );
    let out = ground.run(&[], READ)?;
    let wanted = "\
due tool runner in tools.lock.json: 1.9.0 -> 1.10.0, due since 2026-12-23
due tool scan in tools.lock.json: 1.0.0 -> 1.1.0, due since 2026-12-21
not read other/tools.lock.json: it has not the form of this program
not read tools.lock.json: far comes from https://far.test/far-1.0.0.zip, and the program knows no list of its releases
hard-eng versions: by the copy of 2026-12-24: 2 due
";
    assert_eq!(text(&out.stdout), wanted, "{}", said(&out));
    assert_eq!(out.status.code(), Some(0));
    Ok(())
}

#[test]
fn a_tool_of_the_public_registry_is_not_asked_at_another_one() -> Fine {
    let ground = tools("tools-elsewhere")?;
    fs::write(ground.tools.join("host"), "npm.acme.test:443")?;
    let host = serve(host)?;
    refresh(&ground, &host)?;
    assert_eq!(ground.asked()?, Vec::<String>::new());
    let out = ground.run(&[], READ)?;
    let all = text(&out.stdout);
    for part in [
        "not known tool scan in tools.lock.json: it comes from registry.npmjs.org:443, and the Bun settings here ask npm.acme.test:443 for @scan/linux",
        "due tool runner",
    ] {
        assert!(all.contains(part), "no {part}: {all}");
    }
    Ok(())
}
