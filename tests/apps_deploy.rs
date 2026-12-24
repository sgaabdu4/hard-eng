mod command;
mod scratch;

use serde_json::Value;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

type Tested = Result<(), Box<dyn Error>>;

/// Each version serves its own chunk alone, and one answer that never ends.
const SERVER: &str = r#"
const version = "BASE";
Bun.serve({
  hostname: "127.0.0.1",
  port: Number(process.argv[2]),
  idleTimeout: 0,
  async fetch(request) {
    const path = new URL(request.url).pathname;
    if (path === "/") return new Response(version);
    if (path === `/chunk-${version}.js`) return new Response("chunk");
    if (path === "/old") return new Response((await Bun.file("built.txt").exists()) ? "old" : "clean");
    if (path === "/open") return new Response(new ReadableStream({ start: (out) => out.enqueue("first") }));
    if (path === "/large") return new Response("x".repeat(3_000_000));
    if (path === "/echo") return new Response(await request.text());
    return new Response("page", { status: 404 });
  },
});
"#;
const JUDGE: &str = r#"
const [live, deploy, base] = process.argv.slice(2);
const text = async (url: string, body?: string) =>
  (await fetch(url, body ? { method: "POST", body } : {})).text();
const status = async (url: string) => (await fetch(url)).status;
const seen: Record<string, unknown> = {};
seen.before = await text(live);
seen.own_chunk = await status(live + "/chunk-BASE.js");
seen.output = await text(live + "/old");
seen.large = (await text(live + "/large")).length;
seen.echo = (await text(live + "/echo", "y".repeat(2_000_000))).length;
const open = (await fetch(live + "/open")).body!.getReader();
await open.read();
const ended = open.read().then((next) => (next.done ? "ended" : "more"), () => "cut");
seen.deploy = [await status(deploy), await status(deploy)];
seen.open = await Promise.race([ended, Bun.sleep(5_000).then(() => "still open")]);
seen.after = await text(live);
seen.old_chunk = await status(live + "/chunk-BASE.js");
seen.base = await text(base);
console.log(JSON.stringify(seen));
process.exit(0);
"#;

fn git(dir: &Path, args: &[&str]) -> Tested {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    assert!(out.status.success(), "git {args:?}: {:?}", out.stderr);
    Ok(())
}

fn project(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch::scratch(name)?.join("repo");
    fs::create_dir_all(&root)?;
    git(&root, &["init", "-q", "-b", "main"])?;
    for (file, text) in [
        (".gitignore", "node_modules\nbuilt.txt\n"),
        ("package.json", "{\"name\":\"t\",\"private\":true}\n"),
        ("judge.ts", JUDGE),
    ] {
        fs::write(root.join(file), text)?;
    }
    for version in ["BASE", "HEAD"] {
        let text = SERVER.replace("BASE", version);
        fs::write(root.join("server.ts"), text)?;
        git(&root, &["add", "-A"])?;
        git(&root, &["commit", "-q", "-m", version])?;
    }
    fs::write(root.join("built.txt"), "output of an older build")?;
    Ok(root)
}

fn run(root: &Path, words: &[&str]) -> Result<Output, Box<dyn Error>> {
    // Beside each version stands a file with the time of its last use.
    let bun = fs::read_dir(command::bun_dir()?)?
        .filter_map(|entry| Some(entry.ok()?.path().join("bun")))
        .find(|path| path.is_file())
        .ok_or("no Bun")?;
    let mut command = command::program()?;
    command
        .args(["apps", "--base", "HEAD~1", "--start", "server.ts {port}"])
        .arg("--")
        .arg(bun)
        .arg("judge.ts")
        .args(words)
        .current_dir(root);
    Ok(command.output()?)
}

#[test]
fn an_open_page_of_the_old_version_meets_the_new_one_at_the_same_address() -> Tested {
    let root = project("apps-deploy")?;
    let out = run(&root, &["{live-url}", "{deploy-url}", "{base-url}"])?;
    let told = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(0), "{told}");
    let seen: Value = serde_json::from_slice(&out.stdout)?;
    for (name, expected) in [
        ("before", Value::from("BASE")),
        ("own_chunk", 200.into()),
        ("large", 3_000_000.into()),
        ("echo", 2_000_000.into()),
        ("deploy", vec![200, 200].into()),
        ("after", "HEAD".into()),
        ("old_chunk", 404.into()),
        ("base", "BASE".into()),
    ] {
        assert_eq!(seen[name], expected, "{name} in {seen}");
    }
    assert_ne!(seen["open"], "still open", "{seen}");
    Ok(())
}

#[test]
fn an_older_build_output_in_the_folder_does_not_reach_an_app() -> Tested {
    let root = project("apps-old-output")?;
    let out = run(&root, &["{base-url}", "{head-url}", "{base-url}"])?;
    let seen: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(seen["output"], "clean", "{seen}");
    Ok(())
}
