mod command;
mod scratch;

use hard_eng::work::tool_command;
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;

struct Repo {
    root: PathBuf,
    base: String,
}

fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let named = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
    let mut command = tool_command(Path::new("git"), root);
    let out = command.args(named).args(args).output()?;
    if !out.status.success() {
        return Err(String::from_utf8(out.stderr)?.into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn scripts_of(package: &str, scripts: &[(&str, &str, &str)]) -> Map<String, Value> {
    let up = if package == "." { ".." } else { "../../.." };
    let own = scripts.iter().filter(|(of, ..)| *of == package);
    own.map(|(_, script, ends)| {
        let line = format!("echo {package} {script} >>{up}/log && exit {ends}");
        ((*script).to_owned(), line.into())
    })
    .collect()
}

/// `consumer` needs `app-one`, which needs `shared`. Each script writes its name into a file beside the project.
fn project(name: &str, scripts: &[(&str, &str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let root = scratch::scratch(name)?.join("project");
    let needs = [
        ("shared", None),
        ("app-one", Some("shared")),
        ("app-two", None),
        ("consumer", Some("app-one")),
        ("journeys", None),
    ];
    let top = scripts_of(".", scripts);
    let top = json!({"name": "top", "private": true, "workspaces": ["packages/*"], "scripts": top});
    fs::create_dir_all(&root)?;
    fs::write(root.join("package.json"), top.to_string())?;
    for (package, needed) in needs {
        let own = scripts_of(package, scripts);
        let needed = needed.map(|name| (format!("@t/{name}"), Value::from("workspace:*")));
        let needed: Map<String, Value> = needed.into_iter().collect();
        let mut text =
            json!({"name": format!("@t/{package}"), "scripts": own, "dependencies": needed});
        if package == "journeys" {
            text["devDependencies"] = json!({"playwright": "1.0.0"});
        }
        let folder = root.join("packages").join(package);
        fs::create_dir_all(&folder)?;
        fs::write(folder.join("package.json"), text.to_string())?;
        fs::write(folder.join("index.ts"), "export const one = 1;\n")?;
    }
    git(&root, &["init", "-q"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-qm", "base"])?;
    let base = git(&root, &["rev-parse", "HEAD"])?;
    let changed = root.join("packages/app-one/index.ts");
    fs::write(changed, "export const one = 2;\n")?;
    Ok(Repo { root, base })
}

fn scripts(repo: &Repo) -> Result<(Option<i32>, String, String), Box<dyn Error>> {
    started(repo, false)
}

fn started(repo: &Repo, is_hosted: bool) -> Result<(Option<i32>, String, String), Box<dyn Error>> {
    let mut program = command::program()?;
    program
        .args(["scripts", "--base", &repo.base])
        .current_dir(&repo.root);
    if is_hosted {
        program.env("CI", "true");
    } else {
        program.env_remove("CI");
    }
    let out = program.output()?;
    let told = String::from_utf8([out.stdout, out.stderr].concat())?;
    let started = fs::read_to_string(repo.root.with_file_name("log")).unwrap_or_default();
    Ok((out.status.code(), told, started))
}

#[test]
fn a_build_and_the_browser_tests_of_the_packages_that_a_change_reaches_start_in_order() -> Tested {
    let repo = project(
        "own-scripts-order",
        &[
            ("shared", "build", "0"),
            ("shared", "test:ui", "0"),
            ("app-one", "build", "0"),
            ("app-one", "test:integration", "0"),
            ("app-two", "build", "1"),
            ("consumer", "test:ui", "0"),
            ("consumer", "check:generated", "0"),
            ("consumer", "deploy", "1"),
        ],
    )?;
    let (code, told, started) = scripts(&repo)?;
    assert_eq!(code, Some(0), "{told}");
    let wanted = "consumer check:generated\nshared build\napp-one build\napp-one test:integration\nconsumer test:ui\n";
    assert_eq!(started, wanted, "{told}");
    assert!(
        told.contains("hard-eng scripts: pass (packages/consumer: check:generated; "),
        "{told}"
    );
    Ok(())
}

#[test]
fn a_build_that_does_not_end_well_is_named_and_the_others_still_start() -> Tested {
    let repo = project(
        "own-scripts-broken",
        &[("app-one", "build", "3"), ("consumer", "build", "0")],
    )?;
    let (code, told, started) = scripts(&repo)?;
    assert_eq!(code, Some(1), "{told}");
    assert_eq!(started, "app-one build\nconsumer build\n");
    assert!(
        told.contains("packages/app-one: build did not end well"),
        "{told}"
    );
    assert!(told.contains("scripts --base"), "{told}");
    Ok(())
}

#[test]
fn a_change_that_reaches_no_such_script_says_so() -> Tested {
    let repo = project("own-scripts-none", &[("app-two", "build", "1")])?;
    let (code, told, started) = scripts(&repo)?;
    assert_eq!((code, started.as_str()), (Some(0), ""), "{told}");
    assert!(told.contains("reaches no package with a script"), "{told}");
    Ok(())
}

#[test]
fn a_browser_test_under_another_name_is_named_as_not_run() -> Tested {
    let mut repo = project("own-scripts-unstarted", &[("app-one", "build", "0")])?;
    let file = repo.root.join("packages/journeys/package.json");
    let mut text: Value = serde_json::from_str(&fs::read_to_string(&file)?)?;
    let write = |scripts: Value, text: &mut Value| {
        text["scripts"] = scripts;
        fs::write(&file, text.to_string())
    };
    write(
        json!({
            "e2e": "TZ=UTC playwright test --project=phone",
            "e2e:live": "node --env-file=.env node_modules/@playwright/test/cli.js test",
            "browsers": "playwright install chromium",
            "e2e:env": "dotenv -e .env -- playwright test",
            "e2e:pinned": "bunx playwright@1.50.0 test",
            "e2e:short": "npx --yes @playwright/test -c other.ts test",
            "report": "playwright show-report test",
            "help": "echo playwright test",
        }),
        &mut text,
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-qm", "names"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::write(
        repo.root.join("packages/app-one/index.ts"),
        "export const one = 3;\n",
    )?;
    let (code, told, _) = scripts(&repo)?;
    assert_eq!(code, Some(0), "{told}");
    let line = "not run: packages/journeys: browser tests of the script e2e, e2e:env, e2e:live, e2e:pinned, e2e:short. hard-eng scripts starts only check:generated, build, test:integration, test:ui";
    assert!(told.contains(line), "{told}");

    write(
        json!({
            "e2e": "playwright test",
            "ci": "true || bun run e2e",
            "test:ui": "true || bun run ci",
        }),
        &mut text,
    )?;
    let (code, told, _) = scripts(&repo)?;
    assert_eq!(code, Some(0), "{told}");
    assert!(!told.contains("not run"), "{told}");

    write(
        json!({
            "e2e:one": "playwright test one",
            "posttest:ui": "true || playwright test two",
            "test:ui": "true || run-s e2e:*",
        }),
        &mut text,
    )?;
    let (_, told, _) = scripts(&repo)?;
    assert!(!told.contains("not run"), "{told}");

    write(
        json!({
            "e2e": "playwright test",
            "test:ui": "true || concurrently 'bun run e2e' 'bun run dev'",
        }),
        &mut text,
    )?;
    let (_, told, _) = scripts(&repo)?;
    assert!(!told.contains("not run"), "{told}");

    for starts in [
        "echo e2e",
        "true || vitest run e2e",
        "true || bunx vitest run e2e",
    ] {
        write(
            json!({"e2e": "playwright test", "test:ui": starts}),
            &mut text,
        )?;
        let (_, told, _) = scripts(&repo)?;
        assert!(told.contains("browser tests of the script e2e. "), "{told}");
    }
    Ok(())
}

#[test]
fn every_change_reaches_the_top_folder_and_the_journeys() -> Tested {
    let repo = project(
        "own-scripts-top",
        &[
            (".", "build", "7"),
            ("app-one", "build", "0"),
            ("app-two", "build", "0"),
            ("journeys", "build", "0"),
            ("journeys", "test:ui", "0"),
        ],
    )?;
    let (code, told, started) = scripts(&repo)?;
    assert_eq!(code, Some(1), "{told}");
    let wanted = "app-two build\njourneys build\napp-one build\n. build\njourneys test:ui\n";
    assert_eq!(started, wanted, "{told}");
    assert!(
        told.contains("the project root: build did not end well"),
        "{told}"
    );
    Ok(())
}

#[test]
fn a_change_of_a_journey_builds_the_app_that_it_opens_and_does_not_name() -> Tested {
    let journeys = "packages/journeys/package.json";
    let alone = json!({"devDependencies": {"playwright": "1.0.0"}});
    let helped = json!({"devDependencies": {"playwright": "1.0.0", "@t/shared": "workspace:*"}});
    let bare = json!({"devDependencies": {}});
    let tool = json!({"devDependencies": {"@playwright/test": "1.0.0"}});
    let none = json!({});
    let cases = [
        ("alone", &alone, &none),
        ("helped", &helped, &none),
        ("tool-at-the-top", &bare, &tool),
    ];
    for (name, of_journeys, of_top) in cases {
        let mut repo = project(
            &format!("own-scripts-{name}"),
            &[
                ("app-one", "build", "0"),
                ("app-two", "build", "0"),
                ("journeys", "test:ui", "0"),
            ],
        )?;
        git(&repo.root, &["checkout", "-q", "--", "."])?;
        for (path, more) in [(journeys, of_journeys), ("package.json", of_top)] {
            let file = repo.root.join(path);
            let mut text: Map<String, Value> = serde_json::from_str(&fs::read_to_string(&file)?)?;
            text.extend(more.as_object().cloned().unwrap_or_default());
            fs::write(file, Value::from(text).to_string())?;
        }
        git(&repo.root, &["commit", "-qam", "needs", "--allow-empty"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
        fs::write(
            repo.root.join("packages/journeys/index.ts"),
            "export const one = 2;\n",
        )?;
        let (code, told, started) = scripts(&repo)?;
        assert_eq!(code, Some(0), "{name}: {told}");
        let builds = started.strip_suffix("journeys test:ui\n");
        let builds = builds.ok_or_else(|| format!("{name}: no journey at the end: {told}"))?;
        assert!(builds.contains("app-one build\n"), "{name}: {told}");
        assert!(builds.contains("app-two build\n"), "{name}: {told}");
    }
    Ok(())
}

#[test]
fn a_hosted_run_gets_the_browsers_before_the_first_journey() -> Tested {
    let repo = project("own-scripts-hosted", &[("journeys", "test:ui", "0")])?;
    let bin = repo.root.join("packages/journeys/node_modules/.bin");
    fs::create_dir_all(&bin)?;
    let tool = bin.join("playwright");
    fs::write(&tool, "#!/bin/sh\necho \"$@\" >>../../../log\n")?;
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o755))?;
    let (code, told, log) = started(&repo, true)?;
    assert_eq!(code, Some(0), "{told}");
    assert_eq!(log, "install --with-deps\njourneys test:ui\n", "{told}");
    Ok(())
}

/// A change that reaches `app-one`, whose build is `script`, with a data folder of its own that holds bun
/// and no bunx.
fn with_bun(name: &str, script: &str) -> Result<(Repo, PathBuf), Box<dyn Error>> {
    let repo = project(name, &[])?;
    let file = repo.root.join("packages/app-one/package.json");
    let mut text: Value = serde_json::from_str(&fs::read_to_string(&file)?)?;
    text["scripts"] = json!({"build": script});
    fs::write(&file, text.to_string())?;
    let data = repo.root.with_file_name("data");
    let tools = data.join("hard-eng/tools/bun");
    command::link_tree(&command::bun_dir()?, &tools)?;
    for entry in fs::read_dir(&tools)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_str().is_some_and(|name| name.starts_with("bin-")) {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok((repo, data))
}

fn with_data(
    repo: &Repo,
    data: &Path,
    words: &[&str],
) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let mut program = command::program()?;
    program
        .args(words)
        .current_dir(&repo.root)
        .env("XDG_DATA_HOME", data)
        .env_remove("CI");
    let out = program.output()?;
    let told = String::from_utf8([out.stdout, out.stderr].concat())?;
    Ok((out.status.code(), told))
}

#[test]
fn an_own_script_finds_bunx_beside_bun_and_runs_a_program_of_the_project() -> Tested {
    let (repo, data) = with_bun(
        "own-scripts-bunx",
        "command -v bunx >../../../log && bunx --no-install hello one >>../../../log && echo \"$PATH\" >../../../path",
    )?;
    let program = repo.root.join("node_modules/.bin/hello");
    fs::create_dir_all(repo.root.join("node_modules/.bin"))?;
    fs::write(&program, "#!/bin/sh\necho \"ran $1\"\n")?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
    fs::write(repo.root.join(".git/info/exclude"), "node_modules\n")?;
    let (code, told) = with_data(&repo, &data, &["scripts", "--base", &repo.base])?;
    assert_eq!(code, Some(0), "{told}");
    let log = fs::read_to_string(repo.root.with_file_name("log"))?;
    let (found, ran) = log.split_once('\n').ok_or("one line")?;
    // A bunx of the machine is not the one that the program brings.
    assert!(
        found.starts_with(data.to_str().ok_or("no text")?) && found.contains("/tools/bun/bin-"),
        "{found}"
    );
    assert_eq!(ran, "ran one\n", "{told}");
    // A `bun` put beside `bunx` never comes before the checked one.
    let path = fs::read_to_string(repo.root.with_file_name("path"))?;
    let place = |part: fn(&str) -> bool| path.split(':').position(part);
    let bun = place(|folder| folder.contains("/tools/bun/") && !folder.contains("/bin-"));
    let beside = place(|folder| folder.contains("/tools/bun/bin-"));
    assert!(bun.is_some() && bun < beside, "{path}");
    Ok(())
}

#[test]
fn a_store_that_cannot_be_written_leaves_bunx_out_and_goes_on_with_bun() -> Tested {
    let (repo, data) = with_bun("own-scripts-read-only", "echo built >../../../log")?;
    let tools = data.join("hard-eng/tools/bun");
    let mode = |folder: &Path, mode| fs::set_permissions(folder, fs::Permissions::from_mode(mode));
    let left_out = "bunx is left out, because it cannot be written beside bun";
    // Root writes into a read-only folder, so then this test would say nothing.
    let can_write = |folder: &Path| fs::write(folder.join("new"), "").is_ok();
    mode(&tools, 0o555)?;
    let is_writable = can_write(&tools);
    let installed = with_data(&repo, &data, &["tools", "install", "bun"]);
    let ran = with_data(&repo, &data, &["scripts", "--base", &repo.base]);
    mode(&tools, 0o755)?;
    assert!(
        !is_writable,
        "this user can still write into a read-only folder"
    );
    let (code, told) = installed?;
    assert_eq!(code, Some(0), "{told}");
    assert!(told.contains(left_out), "{told}");
    let (code, told) = ran?;
    assert_eq!(code, Some(0), "{told}");
    assert_eq!(told.matches(left_out).count(), 1, "{told}");
    assert_eq!(
        fs::read_to_string(repo.root.with_file_name("log"))?,
        "built\n"
    );

    // A folder that cannot be cleared would go on PATH with what a restored cache put there.
    let pin = hard_eng::tools::embedded_lock()?;
    let pin = &pin.tools.get("bun").ok_or("no pin")?.version;
    let beside = tools.join(format!("bin-{pin}"));
    let install = || with_data(&repo, &data, &["tools", "install", "bun"]);
    let (code, told) = install()?;
    assert_eq!(code, Some(0), "{told}");
    // Another account could add a program to a folder that the group can write.
    mode(&beside, 0o775)?;
    // And one that can write the folder of bun could swap it.
    mode(&tools, 0o775)?;
    let (code, told) = install()?;
    assert_eq!(code, Some(0), "{told}");
    assert_eq!(fs::metadata(&beside)?.permissions().mode() & 0o7777, 0o755);
    assert_eq!(fs::metadata(&tools)?.permissions().mode() & 0o7777, 0o755);

    let refused = |told_of: &str| -> Tested {
        mode(&beside, 0o555)?;
        let is_writable = can_write(&beside);
        let installed = install();
        mode(&beside, 0o755)?;
        assert!(
            !is_writable,
            "this user can still write into a read-only folder"
        );
        let (code, told) = installed?;
        assert_ne!(code, Some(0), "{told_of}: {told}");
        let step = "Remove it, or ask its owner to, then run hard-eng tools install bun again.";
        let named = format!(
            "{} is not safe to put on PATH",
            hard_eng::git::shown(&beside)
        );
        assert!(
            told.contains(&named) && told.contains(step),
            "{told_of}: {told}"
        );
        Ok(())
    };
    // The right text in a file that others can write, or that does not run, is not the script.
    let bunx = beside.join("bunx");
    for (bits, told_of) in [(0o777, "open to all"), (0o644, "does not run")] {
        mode(&bunx, bits)?;
        // The folder stays closed and the store too, so nothing can write the script again.
        mode(&tools, 0o555)?;
        let checked = refused(told_of);
        mode(&tools, 0o755)?;
        checked?;
        mode(&bunx, 0o755)?;
    }
    fs::write(beside.join("git"), "#!/bin/sh\n")?;
    refused("another file")?;
    Ok(())
}

#[test]
fn a_script_of_a_store_that_cannot_be_written_gets_no_bad_folder_on_path() -> Tested {
    let (repo, data) = with_bun(
        "own-scripts-bad-folder",
        "command -v git >../../../log && { command -v bunx >>../../../log || true; }",
    )?;
    let tools = data.join("hard-eng/tools/bun");
    let pin = hard_eng::tools::embedded_lock()?;
    let pin = &pin.tools.get("bun").ok_or("no pin")?.version;
    let beside = tools.join(format!("bin-{pin}"));
    let mode = |folder: &Path, mode| fs::set_permissions(folder, fs::Permissions::from_mode(mode));
    let program = |name: &str| -> Tested {
        fs::write(beside.join(name), "#!/bin/sh\necho planted\n")?;
        mode(&beside.join(name), 0o755)?;
        Ok(())
    };
    // A wrong bunx alone, then beside a program of another name.
    for planted in ["bunx", "git"] {
        fs::create_dir_all(&beside)?;
        program(planted)?;
        mode(&beside, 0o555)?;
        mode(&tools, 0o555)?;
        let is_writable = fs::write(tools.join("new"), "").is_ok();
        let ran = with_data(&repo, &data, &["scripts", "--base", &repo.base]);
        mode(&tools, 0o755)?;
        mode(&beside, 0o755)?;
        assert!(
            !is_writable,
            "this user can still write into a read-only folder"
        );
        let (code, told) = ran?;
        assert_eq!(code, Some(0), "{planted}: {told}");
        assert!(told.contains("bunx is left out"), "{planted}: {told}");
        let found = fs::read_to_string(repo.root.with_file_name("log"))?;
        assert!(!found.contains("/tools/bun/bin-"), "{planted}: {found}");
    }
    Ok(())
}
