use super::fake_host::{Fake, Reply, Seen, serve};
use super::ground::{DAY, Fine, Ground, MIDNIGHT, READ, ground, project, said, stamp, text};
use serde_json::{Value, json};
use std::error::Error;
use std::net::TcpListener;
use std::process::Output;
use std::time::Duration;

const IN_USE: &str = "1111111111111111111111111111111111111111";
const NEWER: &str = "2222222222222222222222222222222222222222";
const OTHER: &str = "3333333333333333333333333333333333333333";

fn release(tag: &str, at: u64) -> Value {
    json!({ "tag_name": tag, "draft": false, "prerelease": false, "published_at": stamp(at) })
}

/// A host with the actions `o/late` and `o/young`. The tag of the last release of `o/late` is
/// an annotated one, so it names its commit in a second step.
fn host(seen: &Seen, _: u16) -> Reply {
    let commit = |sha: &str| Reply::json(&json!({ "object": { "type": "commit", "sha": sha } }));
    match seen.target.as_str() {
        "/repos/o/late/releases/latest" => Reply::json(&release("v2.0.0", MIDNIGHT - 9 * DAY)),
        "/repos/o/late/releases?per_page=100&page=1" => {
            let mut draft = release("v2.1.0", MIDNIGHT - 8 * DAY);
            draft["draft"] = json!(true);
            let mut early = release("v1.9.0", MIDNIGHT - 8 * DAY);
            early["prerelease"] = json!(true);
            let whole = [
                draft,
                early,
                release("v2.0.0", MIDNIGHT - 9 * DAY),
                release("v1", MIDNIGHT - 20 * DAY),
            ];
            let mut reply = Reply::json(&json!(whole));
            reply.links = vec!["<http://127.0.0.1/x?page=2>; rel=\"next\"".into()];
            reply
        }
        "/repos/o/late/releases?per_page=100&page=2" => {
            Reply::json(&json!([release("v1.0.0", MIDNIGHT - 90 * DAY)]))
        }
        "/repos/o/late/git/ref/tags/v1.0.0" | "/repos/o/young/git/ref/tags/v1.0.0" => {
            commit(IN_USE)
        }
        "/repos/o/late/git/ref/tags/v2.0.0" => {
            Reply::json(&json!({ "object": { "type": "tag", "sha": OTHER } }))
        }
        "/repos/o/late/git/tags/3333333333333333333333333333333333333333" => commit(NEWER),
        "/repos/o/young/releases/latest" => Reply::json(&release("v1.1.0", MIDNIGHT)),
        "/repos/o/young/releases?per_page=100&page=1" => Reply::json(&json!([
            release("v1.1.0", MIDNIGHT),
            release("v1.0.0", MIDNIGHT - 90 * DAY),
        ])),
        "/repos/o/young/git/ref/tags/v1.1.0" => commit(NEWER),
        "/repos/o/moved/releases?per_page=100&page=1" => {
            Reply::redirect("https://elsewhere.test/".into())
        }
        "/repos/o/odd/releases?per_page=100&page=1" => Reply::bytes(b"{}".to_vec()),
        _ => Reply::missing(),
    }
}

fn refresh(ground: &Ground, host: &Fake) -> Result<Output, Box<dyn Error>> {
    Ok(ground
        .command(&["refresh"], READ)?
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", host.address())
        .env("GITHUB_TOKEN", "test-token")
        .output()?)
}

const WORKFLOW: &str = r#"name: ci
on: push
jobs:
  build:
    runs-on: x
    steps:
      # - uses: o/in-a-comment@1111111111111111111111111111111111111111 # v1.0.0
      - uses: o/late@1111111111111111111111111111111111111111 # v1.0.0
      - run: |
          - uses: o/in-a-script@1111111111111111111111111111111111111111 # v1.0.0
      - name: "uses: o/in-a-name@1111111111111111111111111111111111111111 # v1.0.0"
        uses: "o/young/deep/path@1111111111111111111111111111111111111111"   # v1.0.0 (kept)
        with:
          uses: o/an-input@1111111111111111111111111111111111111111 # v1.0.0
      - uses: ./own
      - {uses: o/late@3333333333333333333333333333333333333333} # v1.0.0
      - uses: o/tag@v4
      - uses: o/bare@1111111111111111111111111111111111111111
      - uses: o/major@1111111111111111111111111111111111111111 # v4
      - uses: docker://alpine:3
  call:
    uses: o/late/.github/workflows/x.yml@1111111111111111111111111111111111111111 # v1.0.0
"#;

const TOLD: &str = "\
overdue action o/late in .github/workflows/ci.yml:8, .github/workflows/ci.yml:16, .github/workflows/ci.yml:22: v1.0.0 -> v2.0.0 (2222222222222222222222222222222222222222), due since 2026-12-18
soon action o/young in .github/workflows/ci.yml:12: v1.0.0 -> v1.1.0 (2222222222222222222222222222222222222222), due from 2026-12-27
pin and comment differ action o/late in .github/workflows/ci.yml:16: v1.0.0 is the commit 1111111111111111111111111111111111111111, and the pin is 3333333333333333333333333333333333333333
not a full pin .github/workflows/ci.yml:17: o/tag@v4
not a full pin .github/workflows/ci.yml:18: o/bare@1111111111111111111111111111111111111111
not a full pin .github/workflows/ci.yml:19: o/major@1111111111111111111111111111111111111111
not a full pin .github/workflows/ci.yml:20: docker://alpine:3
hard-eng versions: by the copy of 2026-12-24: 1 overdue, 1 soon, 1 pin and comment differ
";

#[test]
fn each_pin_of_a_workflow_is_judged_and_text_that_is_no_pin_is_not() -> Fine {
    let ground = ground("pins")?;
    ground.write(".github/workflows/ci.yml", WORKFLOW)?;
    ground.write("docs/other.yml", "jobs: {a: {uses: o/x@v1}}\n")?;
    ground.commit("base")?;
    let host = serve(host)?;
    let out = refresh(&ground, &host)?;
    assert!(
        said(&out).contains("2 of 2 names are known"),
        "{}",
        said(&out)
    );
    let out = ground.run(&[], READ)?;
    assert_eq!(text(&out.stdout), TOLD, "{}", said(&out));
    assert_eq!(out.status.code(), Some(1));
    for call in host.targets() {
        assert_eq!(call.authorization.as_deref(), Some("Bearer test-token"));
        let is_own = ["/repos/o/late/", "/repos/o/young/"]
            .iter()
            .any(|start| call.target.starts_with(start));
        assert!(is_own, "{}", call.target);
    }
    Ok(())
}

#[test]
fn the_pins_of_an_action_file_are_read_and_a_broken_file_is_named() -> Fine {
    let ground = ground("action-file")?;
    let step = format!("runs:\n  steps:\n    - uses: o/late@{NEWER} # v2.0.0\n");
    ground.write("deploy/action.yml", &step)?;
    ground.write("bad/action.yaml", "runs: [}\n")?;
    let host = serve(host)?;
    refresh(&ground, &host)?;
    let out = ground.run(&[], READ)?;
    let all = text(&out.stdout);
    assert!(
        all.contains("not read bad/action.yaml: it cannot be read as YAML"),
        "{all}"
    );
    assert!(all.contains("1 newest"), "{all}");
    assert_eq!(out.status.code(), Some(0));
    Ok(())
}

#[test]
fn with_no_token_the_actions_are_not_known_with_the_step_and_the_packages_go_on() -> Fine {
    let ground = project("no-token", &[("late", "1.0.0")])?;
    ground.write(".github/workflows/ci.yml", WORKFLOW)?;
    let releases = [
        ("1.0.0", MIDNIGHT - 90 * DAY),
        ("1.1.0", MIDNIGHT - 9 * DAY),
    ];
    ground.answers("late", "1.1.0", &releases)?;
    let out = ground.refresh()?;
    assert!(out.status.success(), "{}", said(&out));
    assert!(
        said(&out).contains("1 of 3 names are known"),
        "{}",
        said(&out)
    );
    let out = ground.run(&[], READ)?;
    let all = text(&out.stdout);
    for part in [
        "overdue package late in package.json: 1.0.0 -> 1.1.0",
        "not known action o/young in .github/workflows/ci.yml:12: GITHUB_TOKEN is not set. Next step:",
    ] {
        assert!(all.contains(part), "no {part}: {all}");
    }
    Ok(())
}

#[test]
fn a_host_that_fails_for_one_action_stops_no_other() -> Fine {
    let ground = ground("host-fails")?;
    let step = |name: &str| format!("    - uses: o/{name}@{IN_USE} # v1.0.0\n");
    let steps: String = ["gone", "late", "moved", "odd"].map(step).concat();
    ground.write("action.yml", &format!("runs:\n  steps:\n{steps}"))?;
    let host = serve(host)?;
    let out = refresh(&ground, &host)?;
    assert!(
        said(&out).contains("1 of 4 names are known"),
        "{}",
        said(&out)
    );
    let out = ground.run(&[], READ)?;
    let all = text(&out.stdout);
    let asked = "/releases?per_page=100&page=1: the";
    for part in [
        format!(
            "not known action o/gone in action.yml:3: GET /repos/o/gone{asked} host answered 404"
        ),
        format!(
            "not known action o/moved in action.yml:5: GET /repos/o/moved{asked} host answered 302"
        ),
        format!(
            "not known action o/odd in action.yml:6: GET /repos/o/odd{asked} answer is not in a shape"
        ),
        "overdue action o/late in action.yml:4: v1.0.0 -> v2.0.0".into(),
    ] {
        assert!(all.contains(&part), "no {part}: {all}");
    }
    Ok(())
}

#[test]
fn a_told_verdict_opens_no_connection_and_a_refresh_does() -> Fine {
    let ground = ground("connections")?;
    ground.write(
        "action.yml",
        &format!("runs:\n  steps:\n    - uses: o/late@{IN_USE} # v1.0.0\n"),
    )?;
    let host = serve(host)?;
    refresh(&ground, &host)?;
    assert!(!host.targets().is_empty());

    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let address = format!("http://{}", listener.local_addr()?);
    let run = |words: &[&str]| -> Result<(Output, bool), Box<dyn Error>> {
        let mut command = ground.command(words, READ)?;
        for name in [
            "HTTPS_PROXY",
            "https_proxy",
            "HTTP_PROXY",
            "http_proxy",
            "ALL_PROXY",
        ] {
            command.env(name, &address);
        }
        command
            .env("GITHUB_ACTIONS", "true")
            .env("GITHUB_API_URL", &address)
            .env("GITHUB_TOKEN", "test-token");
        let mut child = command
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?;
        // The listener answers nobody, so a connection would hold the run.
        let begun = std::time::Instant::now();
        let mut seen = false;
        while child.try_wait()?.is_none() && !seen && begun.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
            seen = listener.accept().is_ok();
        }
        seen = seen || listener.accept().is_ok();
        if child.try_wait()?.is_none() {
            child.kill()?;
        }
        Ok((child.wait_with_output()?, seen))
    };
    let (out, seen) = run(&[])?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert!(!seen, "{}", said(&out));
    assert!(run(&["refresh"])?.1, "the listener would have seen one");
    Ok(())
}

#[test]
fn a_tag_that_could_change_the_address_is_not_sent() -> Fine {
    let fake = serve(host)?;
    let own = hard_eng::host::Host::new(fake.address(), true, "test-token".into());
    for tag in [
        "",
        "../../../late/git/ref/tags/v1.0.0",
        "v1.0.0?x=1",
        "v1.0.0#x",
        "v1 .0",
    ] {
        let error = own.tag_commit("o/young", tag).err().ok_or("it was sent")?;
        assert!(error.0.contains("does not send"), "{tag}: {error:?}");
    }
    assert!(fake.targets().is_empty());
    assert_eq!(
        own.tag_commit("o/young", "v1.0.0")?.as_deref(),
        Some(IN_USE)
    );
    let asked = fake.targets();
    let each: std::collections::BTreeSet<&str> =
        asked.iter().map(|call| call.target.as_str()).collect();
    assert_eq!(asked.len(), each.len(), "one address was asked twice");
    Ok(())
}
