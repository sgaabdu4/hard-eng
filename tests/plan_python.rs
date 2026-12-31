//! `hard-eng plan` with Python tests, which the pinned pytest starts.

#[path = "command/mod.rs"]
mod command;
mod scratch;

use scratch::scratch;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;

const CRITERIA: &str = "features/total/criteria.json";
const BROKEN: &str = "def add(a: int, b: int) -> int:\n    return a - b\n";
const FIXED: &str = "def add(a: int, b: int) -> int:\n    return a + b\n";
const TEST: &str = "from shop.total import add\n\n\nclass TestTotal:\n    def test_adds(self) -> None:\n        assert add(2, 3) == 5\n";
const NAME: &str = "TestTotal > test_adds";

struct Project {
    root: PathBuf,
    base: String,
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn row(kind: &str, name: &str) -> String {
    let more = if kind == "regression" {
        r#","fixes":["src/shop/total.py"],"same_cause":["other"]"#
    } else {
        ""
    };
    format!(
        r#"{{"schema_version":1,"outcome":"The total is right","scope":"total","undo":"revert","flow":"The same way","criteria":[{{"id":"total","text":"The total is the sum","proof":{{"kind":"{kind}","file":"tests/test_total.py","test":"{name}"{more}}}}}]}}"#
    )
}

impl Project {
    fn new(name: &str) -> Result<Project, Box<dyn Error>> {
        let root = scratch(name)?.join("repo");
        fs::create_dir_all(&root)?;
        git(&root, &["init", "-q", "-b", "main"])?;
        let mut project = Project {
            root,
            base: String::new(),
        };
        project.base = project.commit(&[
            (".gitignore", ".venv\nversion.py\n"),
            ("pyproject.toml", "[project]\nname = \"shop\"\n"),
            ("src/shop/__init__.py", ""),
            ("src/shop/total.py", BROKEN),
        ])?;
        Ok(project)
    }

    fn write(&self, files: &[(&str, &str)]) -> Tested {
        for (path, text) in files {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().ok_or("a file has a folder")?)?;
            fs::write(path, text)?;
        }
        Ok(())
    }

    fn commit(&self, files: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
        self.write(files)?;
        git(&self.root, &["add", "-A"])?;
        git(
            &self.root,
            &["commit", "-q", "--allow-empty", "-m", "change"],
        )?;
        git(&self.root, &["rev-parse", "HEAD"])
    }

    fn plan(&self, moment: &str) -> Result<(Option<i32>, String), Box<dyn Error>> {
        let out = command::program()?
            .args(["plan", "--base", &self.base, "--file", CRITERIA])
            .args(["--moment", moment])
            .current_dir(&self.root)
            .output()?;
        let said = String::from_utf8([out.stdout, out.stderr].concat())?;
        Ok((out.status.code(), said))
    }

    /// The test comes first, and the fix behind it.
    fn proved(
        &self,
        name: &str,
        test: &str,
        fix: &str,
    ) -> Result<(Option<i32>, String), Box<dyn Error>> {
        let row = row("regression", name);
        self.commit(&[(CRITERIA, &row), ("tests/test_total.py", test)])?;
        self.commit(&[("src/shop/total.py", fix)])?;
        self.plan("verify")
    }
}

fn says((code, said): &(Option<i32>, String), wanted: i32, texts: &[&str]) {
    assert_eq!(*code, Some(wanted), "{said}");
    for text in texts {
        assert!(said.contains(text), "no {text:?} in:\n{said}");
    }
}

#[test]
fn a_python_test_that_fails_on_the_old_code_and_passes_on_the_head_is_proved() -> Tested {
    let project = Project::new("python-proved")?;
    let told = project.proved(NAME, TEST, FIXED)?;
    let line = "row 1 (total): proved; the test of tests/test_total.py fails on the old code";
    says(&told, 0, &[line, "pass for 1 rows"]);
    says(&project.plan("verify")?, 0, &["This is the stored result"]);
    let raises = "import pytest\n\nfrom shop.total import add\n\n\n@pytest.mark.parametrize(\"b\", [0, 1])\ndef test_refuses(b: int) -> None:\n    if b == 0:\n        assert add(1, b) == 1\n        return\n    with pytest.raises(ValueError):\n        add(1, b)\n";
    let fix = "def add(a: int, b: int) -> int:\n    if b == 1:\n        raise ValueError\n    return a + b\n";
    let cases = Project::new("python-cases")?;
    says(
        &cases.proved("test_refuses", raises, fix)?,
        0,
        &["row 1 (total): proved"],
    );
    let joined = Project::new("python-one-commit")?;
    let row = row("regression", NAME);
    joined.commit(&[
        (CRITERIA, &row),
        ("tests/test_total.py", TEST),
        ("src/shop/total.py", FIXED),
    ])?;
    let line =
        "row 1 (total): proved; the test of tests/test_total.py fails with its text of the head";
    says(&joined.plan("verify")?, 0, &[line]);
    Ok(())
}

#[test]
fn each_other_end_of_a_python_test_on_the_old_code_is_told_and_proves_nothing() -> Tested {
    let stops = "the test stops on an error before its own check fails";
    let passes = "the test passes, so it does not catch the fault";
    let raising = "def add(a: int, b: int) -> int:\n    raise KeyError(a)\n";
    let missing = "def other() -> None: ...\n";
    for (name, old, fix, wanted) in [
        ("python-raises", raising, FIXED, stops),
        ("python-imports", missing, FIXED, stops),
        (
            "python-passes",
            FIXED,
            "def add(a: int, b: int) -> int:\n    return b + a\n",
            passes,
        ),
        (
            "python-head",
            BROKEN,
            "def add(a: int, b: int) -> int:\n    return b - a\n",
            "on the head the test fails",
        ),
    ] {
        let project = Project::new(name)?;
        project.commit(&[("src/shop/total.py", old)])?;
        says(&project.proved(NAME, TEST, fix)?, 1, &[wanted]);
    }
    Ok(())
}

#[test]
fn a_python_test_gets_a_copy_of_an_ignored_source_file_on_both_sides() -> Tested {
    let project = Project::new("python-ignored")?;
    project.write(&[("src/shop/version.py", "NUMBER = 1\n")])?;
    let with = |code: &str| format!("from shop.version import NUMBER as NUMBER\n\n\n{code}");
    project.commit(&[("src/shop/total.py", &with(BROKEN))])?;
    let copy = "Both runs had a copy of 1 file that Git ignores: src/shop/version.py";
    says(&project.proved(NAME, TEST, &with(FIXED))?, 0, &[copy]);
    Ok(())
}

#[test]
fn a_plan_reads_the_tests_of_a_python_file() -> Tested {
    let project = Project::new("python-plan")?;
    project.write(&[(CRITERIA, &row("test", NAME))])?;
    let waits = "waiting: proof.file names tests/test_total.py";
    says(&project.plan("plan")?, 0, &[waits]);
    project.write(&[("tests/test_total.py", TEST)])?;
    says(&project.plan("plan")?, 0, &["0 wait"]);
    project.commit(&[])?;
    says(&project.plan("verify")?, 0, &["pass for 1 rows"]);
    project.commit(&[(CRITERIA, &row("test", "test_subtracts"))])?;
    let none = "tests/test_total.py holds no test of this name";
    says(
        &project.plan("verify")?,
        1,
        &[none, "TestClass > test_name"],
    );
    Ok(())
}
