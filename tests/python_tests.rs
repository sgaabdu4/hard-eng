//! `verify` on Python projects, with the real pytest and coverage of `tests/fixtures/python`.

mod scratch;
mod support;
mod ws;

use hard_eng::record::Outcome;
use hard_eng::verify::Reports;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use support::write;
use ws::{Repo, git, text};

type Tested = Result<(), Box<dyn Error>>;

const INSTALLED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/python/.venv");
const INSTALL: &str = "run python3 -m venv --without-pip .venv && python3 -m pip --python .venv install --require-hashes --only-binary :all: --no-compile -r requirements.txt in tests/fixtures/python";
const MANIFEST: &str = "[project]\nname = \"shop\"\nversion = \"1\"\n";
const MONEY: &str = "def add(one: int, two: int) -> int:\n    return one + two\n";
const TEST: &str =
    "from money import add\n\n\ndef test_add() -> None:\n    assert add(1, 2) == 3\n";

fn project(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    assert!(
        Path::new(INSTALLED).join("bin/python").exists(),
        "the packages of the Python fixture are not installed. Next step: {INSTALL}"
    );
    let top = scratch::scratch(name)?;
    let mut repo = Repo {
        root: top.join("project"),
        records: top.join("records"),
        xdg: top.join("xdg"),
        base: String::new(),
    };
    fs::create_dir_all(&repo.root)?;
    git(&repo.root, &["init", "-q"])?;
    let usual = [
        (".gitignore", ".venv\n"),
        ("pyproject.toml", MANIFEST),
        ("money.py", MONEY),
        ("test_money.py", TEST),
    ];
    for (file, content) in usual.iter().chain(files) {
        write(&repo.root, file, content)?;
    }
    install(&repo)?;
    commit(&mut repo)?;
    Ok(repo)
}

fn commit(repo: &mut Repo) -> Tested {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

/// A link out of the project is refused, so each project gets its own copy.
fn install(repo: &Repo) -> Tested {
    ws::copy_tree(Path::new(INSTALLED), &repo.root.join(".venv"), true)
}

fn verify(repo: &Repo, code: i32) -> Result<String, Box<dyn Error>> {
    let out = repo.run("verify")?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(code), "{said}");
    Ok(said)
}

fn has(said: &str, parts: &[&str]) {
    for part in parts {
        assert!(said.contains(part), "no {part:?} in {said}");
    }
}

const SUBTRACT: &str = "\n\ndef subtract(one: int, two: int) -> int:\n    return one - two\n";

#[test]
fn a_changed_line_that_no_python_test_reaches_is_a_finding_until_a_test_runs_it() -> Tested {
    let old = "def old() -> int:\n    return 1\n";
    let repo = project("py-covered", &[("old.py", old)])?;
    repo.append("money.py", SUBTRACT)?;
    let heard = verify(&repo, 1)?;
    has(
        &heard,
        &["money.py:6 not-covered: no test reaches this line (py-covered)"],
    );
    assert!(
        !heard.contains("money.py:5 ") && !heard.contains("old.py"),
        "{heard}"
    );
    let more = "\n\ndef test_subtract() -> None:\n    from money import subtract\n\n    assert subtract(3, 2) == 1\n";
    repo.append("test_money.py", more)?;
    fs::remove_dir_all(&repo.records)?;
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    let records = repo.records(&["py-test", "py-covered"])?;
    assert!(records.len() == 2 && records.values().all(|one| one.result == Outcome::Success));
    write(&repo.root, "tax.py", "RATE = 2\n")?;
    has(
        &verify(&repo, 1)?,
        &["tax.py:1 not-covered: no test reaches this line (py-covered)"],
    );
    Ok(())
}

#[test]
fn only_lines_with_code_need_a_python_test_and_no_name_of_a_class_frees_its_lines() -> Tested {
    let total =
        "def total(one: int, two: int) -> int:\n    return sum(\n        (one, two)\n    )\n";
    let repo = project("py-lines", &[("old.py", total)])?;
    write(&repo.root, "old.py", &format!("# Sums.\n\n{total}"))?;
    verify(&repo, 0)?;
    fs::remove_dir_all(&repo.records)?;
    let echo = "import asyncio\n\n\nclass Echo(asyncio.Protocol):\n    \"\"\"Sends it back.\"\"\"\n\n    def sent(self) -> int:\n        # Once.\n        return max(\n            1,\n            2,\n        )\n";
    write(&repo.root, "echo.py", echo)?;
    write(&repo.root, "old.py", &total.replace("two)", "two, 1)"))?;
    let imports = "import echo\nimport old\n\n\ndef test_loads() -> None:\n    assert echo.Echo and old.total\n";
    write(&repo.root, "test_loads.py", imports)?;
    let heard = verify(&repo, 1)?;
    has(
        &heard,
        &[
            "echo.py:9 not-covered: no test reaches this line",
            "echo.py:10 not-covered",
            "old.py:3 not-covered: no test reaches this line",
        ],
    );
    assert!(
        !["echo.py:5", "echo.py:7", "echo.py:8", "old.py:1 "]
            .iter()
            .any(|free| heard.contains(free)),
        "{heard}"
    );
    Ok(())
}

#[test]
fn a_python_test_that_fails_or_cannot_be_read_is_a_finding_at_its_place() -> Tested {
    let repo = project("py-fails", &[])?;
    write(
        &repo.root,
        "money.py",
        "def add(one: int, two: int) -> int:\n    return one - two\n",
    )?;
    write(&repo.root, "test_broken.py", "import nothing_like_this\n")?;
    has(
        &verify(&repo, 1)?,
        &[
            "test_money.py:4 test-failed: test_add: assert -1 == 3 (py-test)",
            "test_broken.py test-failed: ",
            "No module named 'nothing_like_this'",
        ],
    );
    Ok(())
}

#[test]
fn the_cases_of_one_python_test_give_one_finding() -> Tested {
    let cases = "import pytest\n\n\n@pytest.mark.parametrize(\"one\", range(40))\ndef test_many(one: int) -> None:\n    assert one < 1\n";
    let repo = project("py-cases", &[])?;
    write(&repo.root, "test_many.py", cases)?;
    let heard = verify(&repo, 1)?;
    has(
        &heard,
        &[
            "test_many.py:4 test-failed: test_many[1]: assert 1 < 1 (and 38 more cases of this test)",
        ],
    );
    assert_eq!(heard.matches("test-failed").count(), 1, "{heard}");
    Ok(())
}

#[test]
fn no_setting_of_the_project_leaves_a_python_test_out() -> Tested {
    let fails = "def test_fails() -> None:\n    assert False\n";
    for (name, file, content) in [
        (
            "addopts-k",
            "pytest.ini",
            "[pytest]\naddopts = -k nothing\n",
        ),
        (
            "addopts-ignore",
            "pytest.ini",
            "[pytest]\naddopts = --ignore=test_fails.py --deselect=test_fails.py\n",
        ),
        (
            "addopts-collect",
            "pytest.ini",
            "[pytest]\naddopts = --collect-only\n",
        ),
        (
            "addopts-m",
            "pyproject.toml",
            "[project]\nname = \"shop\"\n[tool.pytest.ini_options]\naddopts = \"-m slow\"\nmarkers = [\"slow\"]\n",
        ),
        (
            "functions",
            "pytest.ini",
            "[pytest]\npython_functions = check_*\n",
        ),
        (
            "ignore",
            "conftest.py",
            "collect_ignore = [\"test_fails.py\"]\n",
        ),
        (
            "hook",
            "conftest.py",
            "def pytest_collection_modifyitems(items):\n    items[:] = [item for item in items if \"fails\" not in item.name]\n",
        ),
        (
            "hook-around",
            "conftest.py",
            "import pytest\n\n\n@pytest.hookimpl(wrapper=True, tryfirst=True)\ndef pytest_collection_modifyitems(items):\n    yield\n    items[:] = [item for item in items if \"fails\" not in item.name]\n",
        ),
        (
            "setup-only",
            "pytest.ini",
            "[pytest]\naddopts = --setup-only\n",
        ),
        (
            "setup-plan",
            "pytest.ini",
            "[pytest]\naddopts = --setup-plan\n",
        ),
        (
            "another-try",
            "conftest.py",
            "import pytest\n\n\n@pytest.hookimpl(wrapper=True)\ndef pytest_runtest_makereport():\n    report = yield\n    if report.failed:\n        report.outcome = \"rerun\"\n    return report\n",
        ),
    ] {
        let repo = project(&format!("py-settings-{name}"), &[("test_fails.py", fails)])?;
        write(&repo.root, file, content)?;
        let heard = verify(&repo, 1)?;
        assert!(heard.contains("test_fails.py"), "{name}: {heard}");
    }
    Ok(())
}

#[test]
fn a_python_project_beside_javascript_packages_is_tested_with_them() -> Tested {
    let mut repo = ws::ready("py-beside")?;
    write(&repo.root, "tools/pyproject.toml", MANIFEST)?;
    write(&repo.root, "tools/money.py", MONEY)?;
    write(&repo.root, "tools/test_money.py", TEST)?;
    repo.append(".gitignore", "\n.venv\n")?;
    ws::copy_tree(Path::new(INSTALLED), &repo.root.join("tools/.venv"), true)?;
    commit(&mut repo)?;
    repo.append("tools/money.py", SUBTRACT)?;
    repo.append("packages/shared/src/money.ts", "\nexport const more = 1;\n")?;
    let heard = verify(&repo, 1)?;
    has(
        &heard,
        &[
            "tools/money.py:6 not-covered",
            "3 passed here, 1 failed: py-covered",
        ],
    );
    write(
        &repo.root,
        "tools/money.py",
        &format!("{MONEY}\n\nLIMIT = 3\n"),
    )?;
    has(&verify(&repo, 0)?, &["(4 jobs, "]);
    repo.append(
        "tools/test_money.py",
        "\n\ndef test_more() -> None:\n    assert False\n",
    )?;
    let heard = verify(&repo, 1)?;
    has(
        &heard,
        &[
            "tools/test_money.py:8 test-failed",
            "py-covered (needs-job py-test)",
        ],
    );
    Ok(())
}

#[test]
fn a_skipped_python_test_is_a_finding_in_each_form() -> Tested {
    let skips = r#"import pytest


@pytest.mark.skip
def test_never() -> None:
    assert False


@pytest.mark.skipif("True", reason="slow")
def test_sometimes() -> None:
    assert False


@pytest.mark.xfail
def test_known() -> None:
    assert False


@pytest.mark.xfail
def test_well() -> None:
    assert True


def test_inside() -> None:
    pytest.skip("later")
"#;
    let whole = "import pytest\n\npytest.skip(\"off\", allow_module_level=True)\n";
    let repo = project("py-skips", &[])?;
    write(&repo.root, "test_skips.py", skips)?;
    write(&repo.root, "test_whole.py", whole)?;
    let heard = verify(&repo, 1)?;
    for name in ["never", "sometimes", "known", "well", "inside"] {
        let told = format!("test-skipped: test_{name}");
        assert!(heard.contains(&told), "{name}: {heard}");
    }
    has(&heard, &["test_whole.py test-skipped: "]);
    assert_eq!(heard.matches("test-skipped").count(), 6, "{heard}");
    Ok(())
}

#[test]
fn a_python_project_that_loses_its_last_test_is_a_finding() -> Tested {
    for (name, manifest) in [("named", MANIFEST), ("plain", "")] {
        let repo = project(&format!("py-lost-{name}"), &[("pyproject.toml", manifest)])?;
        fs::remove_file(repo.root.join("test_money.py"))?;
        has(
            &verify(&repo, 1)?,
            &[
                "test_money.py test-lost: this project had tests at the base and has none now (py-test)",
            ],
        );
    }
    Ok(())
}

#[test]
fn a_python_project_that_cannot_run_its_tests_gets_the_command_that_repairs_it() -> Tested {
    let repo = project("py-missing", &[("requirements.txt", "pytest\n")])?;
    repo.append("money.py", SUBTRACT)?;
    fs::remove_dir_all(repo.root.join(".venv"))?;
    has(
        &verify(&repo, 1)?,
        &[
            "py-test: the result cannot be trusted: the Python packages of the project root are not installed. Next step: run python3 -m venv .venv",
        ],
    );
    fs::create_dir_all(repo.root.join(".venv/lib/python3.12/site-packages/pytest"))?;
    write(&repo.root, ".venv/pyvenv.cfg", "version_info = 3.12\n")?;
    has(
        &verify(&repo, 1)?,
        &["coverage is not installed for the project root"],
    );
    fs::remove_dir_all(repo.root.join(".venv"))?;
    install(&repo)?;
    write(
        &repo.root,
        "pyproject.toml",
        &format!("{MANIFEST}requires-python = \">=3.8\"\n"),
    )?;
    has(
        &verify(&repo, 1)?,
        &["the lowest Python that it names is 3.8"],
    );
    Ok(())
}

#[test]
fn a_python_test_that_changes_a_file_of_the_project_leaves_no_record() -> Tested {
    let writes = "from pathlib import Path\n\n\ndef test_writes() -> None:\n    Path(\"money.py\").write_text(\"\")\n";
    let repo = project("py-writes", &[])?;
    write(&repo.root, "test_writes.py", writes)?;
    has(
        &verify(&repo, 1)?,
        &["a file changed while the tests of Python ran, so nothing is recorded"],
    );
    let folder = ws::single_entry(&repo.records)?.ok_or("no folder of the state")?;
    assert!(!folder.join("py-test.json").exists());
    Ok(())
}

#[test]
fn a_line_that_a_started_program_runs_counts_as_reached() -> Tested {
    let starts = "import subprocess\nimport sys\n\n\ndef test_starts() -> None:\n    subprocess.run([sys.executable, \"tool.py\"], check=True)\n";
    let repo = project("py-started", &[])?;
    write(
        &repo.root,
        "tool.py",
        "import money\n\nprint(money.add(1, 1))\n",
    )?;
    write(&repo.root, "test_tool.py", starts)?;
    verify(&repo, 0)?;
    Ok(())
}

#[test]
fn a_change_of_a_text_starts_no_python_test_and_a_deleted_source_starts_them() -> Tested {
    let repo = project("py-reach", &[("spare.py", "SIZE = 1\n")])?;
    write(&repo.root, "README.md", "# Shop\n")?;
    has(&verify(&repo, 0)?, &["no test ran"]);
    fs::remove_file(repo.root.join("spare.py"))?;
    has(&verify(&repo, 0)?, &["(1 jobs)"]);
    fs::remove_file(repo.root.join("money.py"))?;
    has(&verify(&repo, 1)?, &["test_money.py test-failed: "]);
    Ok(())
}

#[test]
fn a_push_finds_the_stored_pass_of_the_python_tests_and_of_the_covered_lines() -> Tested {
    let repo = project("py-keys", &[])?;
    let more = "\n\ndef test_subtract() -> None:\n    assert subtract(3, 2) == 1\n";
    repo.append("money.py", SUBTRACT)?;
    let test = format!(
        "{}{more}",
        TEST.replace("import add", "import add, subtract")
    );
    write(&repo.root, "test_money.py", &test)?;
    verify(&repo, 0)?;
    let options = || hard_eng::work::Options {
        root: repo.root.clone(),
        base: repo.base.clone(),
        records: repo.records.clone(),
        tools: hard_eng::check::Tools {
            bun: PathBuf::from("/absent/bun").into(),
            store: None,
            is_turn_end: false,
        },
    };
    let names = ["py-test", "py-covered"];
    let written = repo.records(&names)?;
    let now = hard_eng::verify::keys(&options(), &Reports::new())?.jobs;
    assert_eq!(now.len(), names.len(), "{now:?}");
    for (name, key) in now {
        assert_eq!(key, Ok(written[&name].inputs.clone()), "{name}");
    }
    write(
        &repo.root,
        "money.py",
        &format!("{MONEY}{SUBTRACT}# more\n"),
    )?;
    let now = hard_eng::verify::keys(&options(), &Reports::new())?.jobs;
    assert_ne!(now["py-test"], Ok(written["py-test"].inputs.clone()));
    Ok(())
}
