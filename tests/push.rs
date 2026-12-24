mod scratch;
mod support;
mod ws;

use hard_eng::record::Outcome;
use scratch::scratch;
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use support::write;
use ws::command::{SCANNERS, bun_dir, link_tree};
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const NONE: &str = "0000000000000000000000000000000000000000";
const PLANTED: &str = "token = \"PLANTED-not-a-real-value\"\n";

/// A project with a bare remote, its records in the place where the program looks for them, and the
/// program on `PATH`.
struct Project(Repo);

impl std::ops::Deref for Project {
    type Target = Repo;

    fn deref(&self) -> &Repo {
        &self.0
    }
}

fn at_the_default_records(root: PathBuf, xdg: PathBuf) -> Result<Repo, Box<dyn Error>> {
    link_tree(&bun_dir()?, &xdg.join("hard-eng/tools/bun"))?;
    Ok(Repo {
        root,
        records: xdg.join("hard-eng/records"),
        xdg,
        base: EMPTY_TREE.to_owned(),
    })
}

fn said(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

fn has(out: &Output, passes: bool, needles: &[&str]) {
    let all = said(out);
    assert_eq!(out.status.success(), passes, "{all}");
    for needle in needles {
        assert!(all.contains(needle), "no {needle} in:\n{all}");
    }
}

impl Project {
    fn command(&self, program: &str) -> Result<Command, Box<dyn Error>> {
        let mut command = Command::new(program);
        command
            .current_dir(&self.root)
            .env("XDG_DATA_HOME", &self.xdg)
            .env(SCANNERS.0, SCANNERS.1)
            .env_remove("CI");
        for (name, _) in std::env::vars_os() {
            if name.as_encoded_bytes().starts_with(b"GITHUB_") {
                command.env_remove(name);
            }
        }
        Ok(command)
    }

    fn passed(&self, command: &str) -> Fine {
        has(&self.run(command)?, true, &[]);
        Ok(())
    }

    /// The ref lines as Git writes them to the pre-push hook.
    fn push_lines(&self, lines: &str) -> Result<Output, Box<dyn Error>> {
        let mut child = self
            .command(env!("CARGO_BIN_EXE_hard-eng"))?
            .args(["push", "origin", "../origin.git"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        stdin.write_all(lines.as_bytes())?;
        drop(stdin);
        Ok(child.wait_with_output()?)
    }

    /// A push of `HEAD` to a branch that the remote does not have.
    fn push(&self, branch: &str) -> Result<Output, Box<dyn Error>> {
        let head = self.head()?;
        self.push_lines(&format!("HEAD {head} refs/heads/{branch} {NONE}\n"))
    }

    fn head(&self) -> Result<String, Box<dyn Error>> {
        git(&self.root, &["rev-parse", "HEAD"])
    }

    fn commit(&self, file: &str, content: &str) -> Result<String, Box<dyn Error>> {
        write(&self.root, file, content)?;
        self.commit_all(file)
    }

    fn commit_all(&self, message: &str) -> Result<String, Box<dyn Error>> {
        git(&self.root, &["add", "-A"])?;
        git(&self.root, &["commit", "-q", "-m", message])?;
        self.head()
    }

    /// The compiled rules that the secret scanner needs, as `tools install` leaves them.
    fn compiled_rules(&self) -> Fine {
        let scanner = Path::new(SCANNERS.1).join("kingfisher");
        let rules = hard_eng::secrets::rules_folder(&self.xdg.join("hard-eng"), &scanner);
        fs::create_dir_all(&rules)?;
        Ok(fs::write(rules.join("rules.vscdb"), "")?)
    }

    /// A bare repository beside the project, as the remote `origin`.
    fn remote(&self) -> Fine {
        let bare = ["init", "-q", "--bare", "-b", "main", "../origin.git"];
        git(&self.root, &bare)?;
        git(&self.root, &["remote", "add", "origin", "../origin.git"])?;
        Ok(())
    }

    /// The present commit is the default branch of the remote. The work goes on in `feature`.
    fn publish_main(&mut self) -> Result<String, Box<dyn Error>> {
        git(&self.root, &["checkout", "-q", "-B", "main"])?;
        git(&self.root, &["push", "-q", "origin", "main"])?;
        git(&self.root, &["remote", "set-head", "origin", "main"])?;
        git(&self.root, &["switch", "-q", "-c", "feature"])?;
        self.0.base = self.head()?;
        Ok(self.0.base.clone())
    }
}

/// A project with no package, and an empty remote.
fn plain(name: &str) -> Result<Project, Box<dyn Error>> {
    let top = scratch(name)?;
    let project = Project(at_the_default_records(top.join("work"), top.join("xdg"))?);
    write(&project.root, "README.md", "# Shop\n")?;
    write(&project.root, "src/app.py", "def price():\n    return 1\n")?;
    git(&project.root, &["init", "-q", "-b", "main"])?;
    project.commit_all("base")?;
    project.remote()?;
    Ok(project)
}

/// The TypeScript workspace of the tests with its packages installed.
fn workspace(name: &str) -> Result<(Project, String), Box<dyn Error>> {
    let Repo { root, .. } = ready(name)?;
    let xdg = root.with_file_name("xdg");
    let mut project = Project(at_the_default_records(root, xdg)?);
    project.remote()?;
    let base = project.publish_main()?;
    Ok((project, base))
}

/// A source change with a test that leaves a file when it runs.
fn change_with_a_marking_test(project: &Project) -> Result<PathBuf, Box<dyn Error>> {
    let marker = project.root.with_file_name("test-ran");
    let at = hard_eng::git::path_text(&marker)?;
    let mut line = format!("const MARKER = \"{at}\";");
    if line.len() > 100 {
        line = format!("const MARKER =\n  \"{at}\";");
    }
    write(
        &project.root,
        "packages/shared/src/marker.test.ts",
        &format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ negateCents }} from \"./money\";\n\n{line}\n\n\
             test(\"a negated amount changes its sign\", async () => {{\n  await Bun.write(MARKER, \"ran\");\n  \
             expect(negateCents(1)).toBe(-1);\n}});\n"
        ),
    )?;
    let added = "\nexport function negateCents(value: Cents): Cents {\n  return -value;\n}\n";
    project.append("packages/shared/src/money.ts", added)?;
    project.commit_all("negate")?;
    Ok(marker)
}

#[test]
fn stored_passes_let_the_push_go_and_no_test_starts() -> Fine {
    let (project, base) = workspace("push-stored")?;
    let marker = change_with_a_marking_test(&project)?;
    project.passed("check")?;
    project.passed("verify")?;
    fs::remove_file(&marker)?;
    let records = project.records(&["js-test"])?;
    assert_eq!(records["js-test"].result, Outcome::Success);

    let out = project.push("feature")?;
    has(&out, true, &["hard-eng push: feature: pass"]);
    assert!(!marker.exists(), "a test started: {}", said(&out));

    project.append("packages/shared/src/list.ts", "\n")?;
    has(
        &project.push("feature")?,
        false,
        &[
            "the working tree differs from HEAD",
            "packages/shared/src/list.ts",
        ],
    );
    git(
        &project.root,
        &["checkout", "-q", "--", "packages/shared/src/list.ts"],
    )?;
    has(&project.push("feature")?, true, &[]);

    project.edit("packages/shared/src/money.ts", |money| {
        money.replace("return -value;", "return 0 - value;")
    })?;
    project.commit_all("another body")?;
    has(
        &project.push("feature")?,
        false,
        &[
            "(no-record)",
            &format!("hard-eng check --base {base}"),
            &format!("hard-eng verify --base {base}"),
        ],
    );
    assert!(!marker.exists());
    Ok(())
}

#[test]
fn without_a_stored_verify_the_push_is_refused_with_the_command() -> Fine {
    let (project, base) = workspace("push-no-verify")?;
    change_with_a_marking_test(&project)?;
    project.passed("check")?;

    let out = project.push("feature")?;
    has(
        &out,
        false,
        &[
            "hard-eng push: feature: refused",
            "js-test (no-record)",
            &format!("hard-eng verify --base {base}"),
        ],
    );
    assert!(!said(&out).contains("hard-eng check --base"), "{out:?}");
    Ok(())
}

#[test]
fn a_change_of_documents_only_passes_and_a_secret_in_one_does_not() -> Fine {
    let mut project = plain("push-documents")?;
    project.compiled_rules()?;
    project.publish_main()?;
    project.commit("README.md", "# Shop\n\nSells bread.\n")?;

    let out = project.push("feature")?;
    has(&out, true, &["only documents changed"]);
    assert_eq!(said(&out).lines().count(), 1, "{}", said(&out));

    project.commit("docs/setup.md", PLANTED)?;
    has(
        &project.push("feature")?,
        false,
        &["docs/setup.md", "test.planted"],
    );
    Ok(())
}

#[test]
fn an_empty_remote_is_judged_against_the_empty_tree() -> Fine {
    let project = plain("push-empty-remote")?;
    let refused = project.push("main")?;
    has(
        &refused,
        false,
        &[&format!("hard-eng check --base {EMPTY_TREE}")],
    );

    project.passed("check")?;
    has(&project.push("main")?, true, &[]);
    Ok(())
}

#[test]
fn a_remote_with_an_unknown_default_branch_is_refused_with_the_step() -> Fine {
    let project = plain("push-no-remote-head")?;
    git(&project.root, &["push", "-q", "origin", "main"])?;
    git(&project.root, &["switch", "-q", "-c", "feature"])?;
    project.commit("src/app.py", "def price():\n    return 2\n")?;
    has(
        &project.push("feature")?,
        false,
        &["git remote set-head origin --auto"],
    );
    Ok(())
}

#[test]
fn more_than_100_commits_since_the_base_are_refused_with_the_count() -> Fine {
    let mut project = plain("push-commits")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let mut readme = String::from("# Shop\n");
    for number in 0..100 {
        readme.push_str(&format!("\nLine {number}.\n"));
        project.commit("README.md", &readme)?;
    }
    has(&project.push("feature")?, true, &[]);

    project.commit("README.md", "# Shop\n")?;
    project.commit("README.md", "# Shop\n\nOne.\n")?;
    let out = project.push("feature")?;
    has(
        &out,
        false,
        &["102 commits", "git switch -c feature-part-1"],
    );
    Ok(())
}

#[test]
fn a_proto_branch_needs_no_result_and_its_added_secrets_are_still_refused() -> Fine {
    let mut project = plain("push-proto")?;
    project.publish_main()?;
    project.commit("src/app.py", "def price():\n    return 2\n")?;
    has(
        &project.push("proto/price")?,
        false,
        &["hard-eng tools install kingfisher"],
    );

    project.compiled_rules()?;
    has(
        &project.push("proto/price")?,
        true,
        &["hard-eng push: proto/price: pass", "secret scan"],
    );

    project.commit("src/key.py", PLANTED)?;
    has(
        &project.push("proto/price")?,
        false,
        &["src/key.py:1", "test.planted"],
    );

    fs::remove_file(project.root.join("src/key.py"))?;
    project.commit_all("remove the key")?;
    has(&project.push("proto/price")?, false, &["src/key.py:1"]);
    Ok(())
}

#[test]
fn only_the_first_part_proto_turns_the_rules_off() -> Fine {
    let mut project = plain("push-proto-names")?;
    project.compiled_rules()?;
    let base = project.publish_main()?;
    project.commit("src/app.py", "def price():\n    return 2\n")?;
    for branch in [
        "fix/proto-x",
        "feature/proto/x",
        "proto-x",
        "proto",
        "Proto/x",
    ] {
        has(
            &project.push(branch)?,
            false,
            &[
                &format!("hard-eng push: {branch}: refused"),
                &format!("hard-eng check --base {base}"),
            ],
        );
    }
    has(&project.push("proto/x")?, true, &[]);
    Ok(())
}

#[test]
fn a_deleted_ref_and_a_ref_that_is_no_branch_are_not_judged() -> Fine {
    let mut project = plain("push-no-branch")?;
    project.publish_main()?;
    let head = project.commit("src/app.py", "def price():\n    return 2\n")?;
    let lines =
        format!("(delete) {NONE} refs/heads/old {head}\nrefs/tags/v1 {head} refs/tags/v1 {NONE}\n");
    has(&project.push_lines(&lines)?, true, &["no branch"]);
    has(&project.push_lines("")?, true, &["no ref"]);
    has(&project.push_lines("one two\n")?, false, &["one two"]);
    Ok(())
}

#[test]
fn a_commit_that_is_not_checked_out_is_refused_with_the_step() -> Fine {
    let mut project = plain("push-other-branch")?;
    project.publish_main()?;
    let other = project.commit("src/app.py", "def price():\n    return 2\n")?;
    git(&project.root, &["switch", "-q", "main"])?;
    let line = format!("refs/heads/feature {other} refs/heads/feature {NONE}\n");
    has(
        &project.push_lines(&line)?,
        false,
        &["is not the checked-out commit", "git switch feature"],
    );
    Ok(())
}
