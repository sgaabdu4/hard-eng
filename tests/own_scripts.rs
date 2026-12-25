mod command;
mod scratch;

use hard_eng::work::tool_command;
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;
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

/// `consumer` needs `app-one`, which needs `shared`. Each script writes its name into a file beside the project.
fn project(name: &str, scripts: &[(&str, &str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let root = scratch::scratch(name)?.join("project");
    let needs = [
        ("shared", None),
        ("app-one", Some("shared")),
        ("app-two", None),
        ("consumer", Some("app-one")),
    ];
    let top = json!({"name": "top", "private": true, "workspaces": ["packages/*"]});
    fs::create_dir_all(&root)?;
    fs::write(root.join("package.json"), top.to_string())?;
    for (package, needed) in needs {
        let own = scripts.iter().filter(|(of, ..)| *of == package);
        let own: Map<String, Value> = own
            .map(|(_, script, ends)| {
                let line = format!("echo {package} {script} >>../../../log && exit {ends}");
                ((*script).to_owned(), line.into())
            })
            .collect();
        let needed = needed.map(|name| (format!("@t/{name}"), Value::from("workspace:*")));
        let needed: Map<String, Value> = needed.into_iter().collect();
        let text = json!({"name": format!("@t/{package}"), "scripts": own, "dependencies": needed});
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
    let mut program = command::program()?;
    let out = program
        .args(["scripts", "--base", &repo.base])
        .current_dir(&repo.root)
        .output()?;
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
