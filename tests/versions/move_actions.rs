use super::fake_host::{Reply, Seen, serve};
use super::ground::{DAY, Fine, READ, said, stamp, text};
use super::moves::hold;
use super::registry::{Shop, shop};
use serde_json::json;
use std::error::Error;
use std::fs;
use std::process::Output;

const OLD: &str = "1111111111111111111111111111111111111111";
const NEW: &str = "2222222222222222222222222222222222222222";
const MANIFEST: &str = "{ \"dependencies\": { \"a\": \"^1.0.0\" } }\n";
const WORKFLOW: &str = "name: ci\r
jobs:
  build:
    steps:
      # - uses: o/late@1111111111111111111111111111111111111111 # v1.0.0
      - uses: o/late@1111111111111111111111111111111111111111 # v1.0.0
      - {name: x, uses: \"o/late/deep@1111111111111111111111111111111111111111\"}   #v1.0.0 (kept v1.0.0)
      - run: |
          - uses: o/late@1111111111111111111111111111111111111111 # v1.0.0
      - uses: o/lost@1111111111111111111111111111111111111111 # v1.0.0
      - uses: o/new@1111111111111111111111111111111111111111 # v1.0.0
";

/// The tag of the last release of `o/lost` has no commit, and `o/new` has no later release.
fn host(seen: &Seen, now: u64) -> Reply {
    let release = |tag: &str, days: u64| json!({ "tag_name": tag, "draft": false, "prerelease": false, "published_at": stamp(now - days * DAY) });
    let Some(rest) = seen.target.strip_prefix("/repos/o/") else {
        return Reply::missing();
    };
    let is_new = rest.starts_with("new/");
    let commit = |sha: &str| Reply::json(&json!({ "object": { "type": "commit", "sha": sha } }));
    match rest.split_once('/').map(|(_, rest)| rest) {
        Some("releases/latest") if is_new => Reply::json(&release("v1.0.0", 90)),
        Some("releases/latest") => Reply::json(&release("v2.0.0", 9)),
        Some("releases?per_page=100&page=1") if is_new => {
            Reply::json(&json!([release("v1.0.0", 90)]))
        }
        Some("releases?per_page=100&page=1") => {
            Reply::json(&json!([release("v2.0.0", 9), release("v1.0.0", 90)]))
        }
        Some("git/ref/tags/v1.0.0") => commit(OLD),
        Some("git/ref/tags/v2.0.0") if rest.starts_with("late/") => commit(NEW),
        _ => Reply::missing(),
    }
}

#[test]
fn packages_and_actions_move_apart_and_a_pin_changes_on_its_line_only() -> Fine {
    let shop = shop("move-actions", &[("package.json", MANIFEST)])?;
    let file = ".github/workflows/ci.yml";
    shop.ground.write(file, WORKFLOW)?;
    shop.ground.commit("workflow")?;
    let now = shop.now;
    let host = serve(move |seen: &Seen, _| host(seen, now))?;
    let out = shop
        .command(&["refresh"])?
        .env("NO_PROXY", "127.0.0.1")
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", host.address())
        .env("GITHUB_TOKEN", "test-token")
        .output()?;
    assert!(
        said(&out).contains("4 of 4 names are known"),
        "{}",
        said(&out)
    );
    let count = host.targets().len();

    let out = shop.run(&["move"])?;
    let all = text(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert!(all.contains("moved package a 1.0.0 -> 2.0.0"), "{all}");
    assert!(all.contains("2 actions are due too"), "{all}");
    assert!(all.contains("hard-eng versions move --actions"), "{all}");
    assert_eq!(shop.read(file)?, WORKFLOW);
    shop.ground.git(&["reset", "-q", "--hard"])?;

    let out = shop.run(&["move", "--actions"])?;
    let all = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    let mut lines: Vec<String> = WORKFLOW.split_inclusive('\n').map(str::to_owned).collect();
    for at in [5, 6] {
        let line = lines.get_mut(at).ok_or("no line")?;
        *line = line.replace(OLD, NEW).replacen("v1.0.0", "v2.0.0", 1);
    }
    assert_eq!(shop.read(file)?, lines.concat());
    assert_eq!(shop.changed()?, [file]);
    for words in [
        "moved action o/late v1.0.0 -> v2.0.0 in .github/workflows/ci.yml:6, .github/workflows/ci.yml:7",
        "cannot move action o/lost v1.0.0 -> v2.0.0 in .github/workflows/ci.yml:10:",
        "  the commit of v2.0.0 is not known",
        "decide keeps a change of a workflow for a person",
        "  git add -- .github/workflows/ci.yml",
    ] {
        assert!(all.contains(words), "{words}: {all}");
    }
    assert_eq!(host.targets().len(), count);
    Ok(())
}

#[test]
fn with_no_action_due_the_files_stay() -> Fine {
    let shop = shop("move-no-action", &[("package.json", MANIFEST)])?;
    shop.refreshed()?;
    let out = shop.run(&["move", "--actions"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert!(said(&out).contains("no action is due"), "{}", said(&out));
    assert!(shop.changed()?.is_empty());
    let out = shop.ground.run(&["move", "--action"], READ)?;
    assert_eq!(out.status.code(), Some(2));
    assert!(fs::exists(shop.ground.root.join("package.json"))?);
    Ok(())
}

fn refresh(shop: &Shop, address: String) -> Result<Output, Box<dyn Error>> {
    Ok(shop
        .command(&["refresh"])?
        .env("NO_PROXY", "127.0.0.1")
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_API_URL", address)
        .env("GITHUB_TOKEN", "test-token")
        .output()?)
}

/// `o/steps` has the releases v1.0.0, v1.1.0 and v1.2.0, and each has a commit.
fn steps(seen: &Seen, now: u64) -> Reply {
    let release = |tag: &str, days: u64| json!({ "tag_name": tag, "draft": false, "prerelease": false, "published_at": stamp(now - days * DAY) });
    let commit = |sha: &str| Reply::json(&json!({ "object": { "type": "commit", "sha": sha } }));
    match seen.target.strip_prefix("/repos/o/steps/") {
        Some("releases/latest") => Reply::json(&release("v1.2.0", 9)),
        Some("releases?per_page=100&page=1") => Reply::json(&json!([
            release("v1.2.0", 9),
            release("v1.1.0", 12),
            release("v1.0.0", 90)
        ])),
        Some("git/ref/tags/v1.0.0") => commit(OLD),
        Some("git/ref/tags/v1.1.0") => commit(NEW),
        Some("git/ref/tags/v1.2.0") => commit(OLD),
        _ => Reply::missing(),
    }
}

#[test]
fn an_action_with_a_held_release_moves_to_the_one_before_and_a_higher_pin_stays() -> Fine {
    let shop = shop("move-held-action", &[("package.json", MANIFEST)])?;
    let file = ".github/workflows/ci.yml";
    let high = "3333333333333333333333333333333333333333";
    let workflow = format!(
        "jobs:\n  a:\n    steps:\n      - uses: o/steps@{OLD} # v1.0.0\n      - uses: o/steps@{high} # v1.3.0\n"
    );
    shop.ground.write(file, &workflow)?;
    shop.ground.commit("workflow")?;
    let now = shop.now;
    let host = serve(move |seen: &Seen, _| steps(seen, now))?;
    let out = refresh(&shop, host.address())?;
    assert!(out.status.success(), "{}", said(&out));
    // The hold came after the refresh, and the commit is known all the same.
    hold(&shop, "action", "o/steps", "v1.2.0")?;
    let out = shop.run(&["move", "--actions"])?;
    let all = said(&out);
    assert_eq!(out.status.code(), Some(0), "{all}");
    let line = "moved action o/steps v1.0.0 -> v1.1.0 in .github/workflows/ci.yml:4";
    assert!(all.lines().any(|own| own == line), "{all}");
    let moved = workflow.replace(&format!("{OLD} # v1.0.0"), &format!("{NEW} # v1.1.0"));
    assert_eq!(shop.read(file)?, moved);
    Ok(())
}
