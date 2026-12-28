//! `verify` on Python projects, with the real pytest and coverage of `tests/fixtures/python`.

mod scratch;
mod support;
mod ws;

use hard_eng::record::Outcome;
use hard_eng::verify::Reports;
use std::collections::BTreeSet;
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

#[test]
fn a_file_of_data_with_the_name_of_a_test_is_no_test_until_it_has_one() -> Tested {
    let data = "def first() -> int:\n    return 1\n";
    let mut repo = project("py-data", &[("fixtures/test_data.py", data)])?;
    let use_it = "\n\ndef test_data() -> None:\n    assert add(first(), 2) == 3\n";
    repo.edit("test_money.py", |text| {
        format!("from fixtures.test_data import first\n{text}{use_it}")
    })?;
    verify(&repo, 0)?;
    let hidden =
        "\n\nclass Hidden:\n    def test_first(self) -> None:\n        assert first() == 1\n";
    repo.append("fixtures/test_data.py", hidden)?;
    let wanted = "fixtures/test_data.py test-not-run: pytest ran no test of this file";
    has(&verify(&repo, 1)?, &[wanted]);
    // Its last test is taken out.
    commit(&mut repo)?;
    repo.edit("fixtures/test_data.py", |text| text.replace(hidden, ""))?;
    has(&verify(&repo, 1)?, &[wanted]);
    Ok(())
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
fn a_turn_end_names_the_python_tests_that_no_run_has_passed() -> Tested {
    let repo = project("py-turn-end", &[])?;
    let remote = repo.xdg.join("remote.git");
    let remote = hard_eng::git::path_text(&remote)?;
    git(&repo.root, &["branch", "-M", "main"])?;
    git(&repo.root, &["init", "-q", "--bare", "-b", "main", remote])?;
    git(&repo.root, &["remote", "add", "origin", remote])?;
    git(&repo.root, &["push", "-q", "origin", "main"])?;
    git(&repo.root, &["remote", "set-head", "origin", "main"])?;
    let installed = ws::hard_eng(&repo.root, &["install", "--root", "."])?;
    assert!(installed.status.success(), "{installed:?}");
    repo.edit("money.py", |text| text.replace("one + two", "one - two"))?;
    let data = repo.xdg.join("hard-eng");
    ws::command::link_tools(&data.join("tools"))?;
    let scanner = Path::new(ws::command::SCANNERS.1).join("kingfisher");
    let rules = hard_eng::secrets::rules_folder(&data, &scanner);
    fs::create_dir_all(&rules)?;
    fs::write(rules.join("rules.vscdb"), "")?;
    let input = serde_json::json!({
        "session_id": "python",
        "cwd": repo.root,
        "hook_event_name": "Stop",
        "stop_hook_active": false,
        "background_tasks": [],
    });
    let stored = repo.xdg.join("input.json");
    fs::write(&stored, input.to_string())?;
    let out = ws::program()?
        .arg("hook")
        .current_dir(&repo.root)
        .env("XDG_DATA_HOME", &repo.xdg)
        .env("CLAUDE_PROJECT_DIR", &repo.root)
        .stdin(fs::File::open(&stored)?)
        .output()?;
    has(
        &text(&out.stdout),
        &["Still owed: py-test, py-covered. Next step: run `hard-eng verify"],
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
    // No result counts beside a link that points at nothing, and the findings are told all the same.
    std::os::unix::fs::symlink("nowhere", repo.root.join("lost"))?;
    let said = verify(&repo, 1)?;
    has(&said, &["test_money.py:4 test-failed", "digest-refused"]);
    assert!(!said.contains("found nothing"), "{said}");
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
            "4 passed here, 1 failed: py-covered",
        ],
    );
    write(
        &repo.root,
        "tools/money.py",
        &format!("{MONEY}\n\nLIMIT = 3\n"),
    )?;
    has(&verify(&repo, 0)?, &["(5 jobs, "]);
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
    let repo = project("py-missing", &[("requirements.txt", "pytest\ncoverage\n")])?;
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
        &["a file changed while the tests ran, so nothing is recorded"],
    );
    let folder = ws::single_entry(&repo.records)?.ok_or("no folder of the state")?;
    assert!(!folder.join("py-test.json").exists());
    Ok(())
}

#[test]
fn what_a_python_test_writes_into_its_own_folder_is_gone_after_the_run() -> Tested {
    let repo = project("py-own-files", &[])?;
    let told = repo.records.with_file_name("told.txt");
    let writes = format!(
        "from pathlib import Path\n\n\ndef test_writes(tmp_path: Path) -> None:\n    (tmp_path / \"big\").write_text(\"a\")\n    Path({told:?}).write_text(str(tmp_path))\n"
    );
    write(&repo.root, "test_writes.py", &writes)?;
    verify(&repo, 0)?;
    let own = fs::read_to_string(&told)?;
    assert!(!Path::new(&own).exists(), "{own}");
    Ok(())
}

#[test]
fn python_tests_that_run_side_by_side_keep_their_own_files() -> Tested {
    let repo = project("py-side-files", &[])?;
    let keeps = "import time\nfrom pathlib import Path\n\n\ndef test_keeps(tmp_path: Path) -> None:\n    (tmp_path / \"a\").write_text(\"a\")\n    time.sleep(3)\n    assert (tmp_path / \"a\").read_text() == \"a\"\n";
    let later = "import time\n\nimport note\nimport pytest\n\n\ndef test_later(request: pytest.FixtureRequest) -> None:\n    assert note.A >= 0\n    time.sleep(1)\n    assert request.getfixturevalue(\"tmp_path\").exists()\n";
    write(&repo.root, "test_keeps.py", keeps)?;
    write(&repo.root, "test_later.py", later)?;
    // The first run measures the tests with one worker, and the next one gives each file a part of its own.
    for round in 0..2 {
        write(&repo.root, "note.py", &format!("A = {round}\n"))?;
        verify(&repo, 0)?;
    }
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

const FAILS: &str = "def test_fails() -> None:\n    assert False\n";

#[test]
fn a_change_in_one_member_of_a_workspace_starts_the_tests_of_each_other_member() -> Tested {
    let member = |name: &str| format!("[project]\nname = \"{name}\"\nversion = \"1\"\n");
    let (one, two) = (member("one"), member("two"));
    let files = [
        ("one/pyproject.toml", one.as_str()),
        ("one/rate.py", "RATE = 1\n"),
        ("two/pyproject.toml", two.as_str()),
        ("two/test_two.py", FAILS),
    ];
    let alone = project("py-members-alone", &files)?;
    write(&alone.root, "one/rate.py", "RATE = 1\n# Same.\n")?;
    verify(&alone, 0)?;
    let joined = format!("{MANIFEST}[tool.uv.workspace]\nmembers = [\"one\", \"two\"]\n");
    let files = [&files[..], &[("pyproject.toml", joined.as_str())]].concat();
    let repo = project("py-members", &files)?;
    write(&repo.root, "one/rate.py", "RATE = 1\n# Same.\n")?;
    has(&verify(&repo, 1)?, &["two/test_two.py:1 test-failed"]);
    Ok(())
}

#[test]
fn a_new_line_in_a_file_that_no_python_test_loads_is_a_finding_and_a_comment_is_none() -> Tested {
    let repo = project("py-unloaded", &[("tools/run.py", "RATE = 1\n")])?;
    write(&repo.root, "tools/run.py", "# The rate.\nRATE = 1\n")?;
    verify(&repo, 0)?;
    write(&repo.root, "tools/run.py", "RATE = 1\nMORE = 2\n")?;
    let wanted = "tools/run.py:2 not-covered: no test loads this file";
    has(&verify(&repo, 1)?, &[wanted]);
    Ok(())
}

#[test]
fn a_python_run_that_does_not_end_well_proves_nothing_and_judges_no_line() -> Tested {
    for (name, conftest, why) in [
        (
            "code",
            "import os\n\n\ndef pytest_unconfigure() -> None:\n    os._exit(7)\n",
            "pytest did not end well for",
        ),
        (
            "no-fault",
            "import pytest\n\n\n@pytest.hookimpl(tryfirst=True, wrapper=True)\ndef pytest_runtestloop(session):\n    yield\n    session.testsfailed = 1\n    return True\n",
            "pytest ended with 1 and names no fault",
        ),
    ] {
        let repo = project(&format!("py-ends-{name}"), &[])?;
        write(&repo.root, "conftest.py", conftest)?;
        repo.append("money.py", SUBTRACT)?;
        let heard = verify(&repo, 1)?;
        has(&heard, &[why, "so no line is judged"]);
        assert!(!heard.contains("money.py:6"), "{name}: {heard}");
    }
    Ok(())
}

#[test]
fn a_setting_that_stops_at_the_first_fault_hides_no_second_one() -> Tested {
    let two = format!("{FAILS}\n\ndef test_second() -> None:\n    assert False\n");
    let repo = project("py-first", &[("test_fails.py", &two)])?;
    write(&repo.root, "pytest.ini", "[pytest]\naddopts = -x\n")?;
    has(
        &verify(&repo, 1)?,
        &["test_fails.py:1 test-failed", "test_fails.py:5 test-failed"],
    );
    Ok(())
}

const TOOL: &str = "def add(one: int, two: int) -> int:\n    return one + two\n";
const UNIT: &str = "import subprocess\nimport sys\nimport unittest\n\nfrom tool import add\n\n\nclass Adds(unittest.TestCase):\n    def test_adds(self) -> None:\n        self.assertEqual(add(1, 2), 3)\n\n    def test_starts(self) -> None:\n        subprocess.run([sys.executable, \"scripts/start.py\"], check=True)\n";

/// A project with scripts and no Python package of its own.
fn bare(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = project(name, files)?;
    fs::remove_dir_all(repo.root.join(".venv"))?;
    for file in ["pyproject.toml", "money.py", "test_money.py"] {
        fs::remove_file(repo.root.join(file))?;
    }
    commit(&mut repo)?;
    Ok(repo)
}

#[test]
fn a_project_with_no_package_runs_its_python_tests_with_the_pinned_pytest() -> Tested {
    let files = [("scripts/tool.py", TOOL), ("scripts/test_tool.py", UNIT)];
    let repo = bare("py-bare", &files)?;
    write(&repo.root, "scripts/start.py", "SIZE = 1\nprint(SIZE)\n")?;
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    repo.append("scripts/tool.py", SUBTRACT)?;
    let wanted = "scripts/tool.py:6 not-covered: no test reaches this line";
    has(&verify(&repo, 1)?, &[wanted]);
    write(&repo.root, "scripts/tool.py", &TOOL.replace("+", "-"))?;
    has(&verify(&repo, 1)?, &["scripts/test_tool.py:9 test-failed"]);
    write(&repo.root, "scripts/tool.py", TOOL)?;
    write(&repo.root, ".python-version", "3.8\n")?;
    let wanted = "need Python 3.8, the lowest that it names, and this machine has none";
    has(&verify(&repo, 1)?, &[wanted]);
    Ok(())
}

const STARTED: &str = "SIZE = 1\nprint(SIZE)\n";

#[test]
fn a_package_of_another_project_on_the_machine_is_none_of_a_project_without_one() -> Tested {
    let files = [
        ("scripts/start.py", STARTED),
        ("scripts/tool.py", TOOL),
        ("scripts/test_tool.py", UNIT),
    ];
    let repo = bare("py-machine", &files)?;
    let other = repo.root.join("../other");
    let made = std::process::Command::new("python3")
        .args(["-m", "venv", "--without-pip"])
        .arg(&other)
        .status()?;
    assert!(made.success());
    let library = fs::read_dir(other.join("lib"))?.next().ok_or("no lib")??;
    let packages = library.path().join("site-packages");
    fs::write(packages.join("paint.py"), "RED = 1\n")?;
    let path = std::env::var("PATH")?;
    let start = || -> Result<String, Box<dyn Error>> {
        let path = format!("{}/bin:{path}", hard_eng::git::path_text(&other)?);
        let out = repo.run_with_env("verify", &[("PATH", &path)])?;
        Ok(format!("{}{}", text(&out.stdout), text(&out.stderr)))
    };
    write(&repo.root, "scripts/tool.py", &format!("# Adds.\n{TOOL}"))?;
    has(&start()?, &["0 failed"]);
    write(
        &repo.root,
        "scripts/test_tool.py",
        &format!("import paint  # noqa\n{UNIT}"),
    )?;
    has(&start()?, &["No module named 'paint'"]);
    Ok(())
}

#[test]
fn a_list_with_no_package_asks_for_no_install_and_a_plug_in_does() -> Tested {
    let files = [
        ("requirements.txt", "# nothing is needed\n\n"),
        ("scripts/start.py", STARTED),
        ("scripts/tool.py", TOOL),
        ("scripts/test_tool.py", UNIT),
        (".gitignore", ".venv\n"),
    ];
    let repo = bare("py-empty-list", &files)?;
    write(&repo.root, "scripts/tool.py", &format!("# Adds.\n{TOOL}"))?;
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    let made = std::process::Command::new("python3")
        .args(["-m", "venv", "--without-pip", ".venv"])
        .current_dir(&repo.root)
        .status()?;
    assert!(made.success());
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    write(&repo.root, "requirements-dev.txt", "pytest-asyncio==1\n")?;
    has(
        &verify(&repo, 1)?,
        &["pytest is not installed for the project root"],
    );
    Ok(())
}

#[test]
fn a_folder_of_scripts_with_its_own_list_gets_its_packages_and_the_pinned_pytest() -> Tested {
    let test = "import unittest\n\nimport paint\n\n\nclass Mixes(unittest.TestCase):\n    def test_mixes(self) -> None:\n        self.assertEqual(paint.mix(1), 2)\n";
    let files = [
        ("scripts/requirements.txt", "paint==1\n"),
        ("scripts/tool.py", TOOL),
        ("scripts/test_paint.py", test),
        (".gitignore", ".venv\n"),
    ];
    let repo = bare("py-scripts", &files)?;
    write(&repo.root, "scripts/tool.py", &format!("# Adds.\n{TOOL}"))?;
    let wanted = "the Python packages of scripts are not installed. Next step: run python3 -m venv .venv && echo '*' > .venv/.gitignore && .venv/bin/pip install -r requirements.txt in scripts";
    has(&verify(&repo, 1)?, &[wanted]);
    let place = repo.root.join("scripts");
    let made = std::process::Command::new("python3")
        .args(["-m", "venv", "--without-pip", ".venv"])
        .current_dir(&place)
        .status()?;
    assert!(made.success());
    let library = fs::read_dir(place.join(".venv/lib"))?
        .next()
        .ok_or("no library")??;
    let paint = library.path().join("site-packages/paint");
    fs::create_dir_all(&paint)?;
    fs::write(
        paint.join("__init__.py"),
        "def mix(one: int) -> int:\n    return one + 1\n",
    )?;
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    write(&repo.root, "scripts/requirements.txt", "paint==1\npytest\n")?;
    has(
        &verify(&repo, 1)?,
        &["pytest is not installed for scripts. Next step: run python3 -m venv"],
    );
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

#[test]
fn a_python_change_with_stored_results_is_pushed() -> Tested {
    let mut repo = project("py-push", &[])?;
    repo.records = repo.xdg.join("hard-eng/records");
    git(
        &repo.root,
        &["init", "-q", "--bare", "-b", "main", "../origin.git"],
    )?;
    git(&repo.root, &["remote", "add", "origin", "../origin.git"])?;
    git(&repo.root, &["push", "-q", "origin", "HEAD:main"])?;
    git(&repo.root, &["remote", "set-head", "origin", "main"])?;
    git(&repo.root, &["switch", "-q", "-c", "task"])?;
    write(
        &repo.root,
        "money.py",
        &MONEY.replace("one + two", "two + one"),
    )?;
    git(&repo.root, &["commit", "-q", "-a", "-m", "change"])?;
    for command in ["check", "verify"] {
        let out = repo.run(command)?;
        assert!(
            out.status.success(),
            "{}{}",
            text(&out.stdout),
            text(&out.stderr)
        );
    }
    let head = git(&repo.root, &["rev-parse", "HEAD"])?;
    let line = format!("HEAD {head} refs/heads/task {}\n", "0".repeat(40));
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["push", "origin", "../origin.git"])
        .current_dir(&repo.root)
        .env("XDG_DATA_HOME", &repo.xdg)
        .env_remove("GIT_EXEC_PATH")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    std::io::Write::write_all(&mut child.stdin.take().ok_or("no stdin")?, line.as_bytes())?;
    let out = child.wait_with_output()?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(out.status.success(), "{said}");
    has(&said, &["task: pass"]);
    Ok(())
}

/// A new file, verified, with the finding that it must bring or none. It is gone again afterwards.
fn judge(repo: &Repo, file: &str, text: &str, wanted: Option<&str>) -> Tested {
    write(&repo.root, file, text)?;
    let said = verify(repo, i32::from(wanted.is_some()))?;
    match wanted {
        Some(finding) => has(&said, &[finding]),
        None => assert!(!said.contains("not-covered"), "{file}: {said}"),
    }
    fs::remove_file(repo.root.join(file))?;
    Ok(())
}

#[test]
fn a_file_beside_the_two_manifests_of_one_folder_starts_the_python_tests() -> Tested {
    let page = "from pathlib import Path\n\n\ndef test_page() -> None:\n    assert \"Hello\" in Path(\"page.html\").read_text()\n";
    let repo = project(
        "py-two-manifests",
        &[
            ("test_page.py", page),
            ("page.html", "Hello\n"),
            ("package.json", "{\"private\": true}\n"),
            ("web/package.json", "{\"private\": true}\n"),
            ("web/page.html", "Hello\n"),
        ],
    )?;
    write(&repo.root, "page.html", "Bye\n")?;
    has(&verify(&repo, 1)?, &["test_page.py:4 test-failed"]);
    write(&repo.root, "page.html", "Hello\n")?;
    write(&repo.root, "web/page.html", "Bye\n")?;
    let said = verify(&repo, 0)?;
    assert!(!said.contains("py-test"), "{said}");
    Ok(())
}

#[test]
fn settings_of_a_tool_and_steps_of_a_migration_need_no_python_test_and_own_code_beside_them_does()
-> Tested {
    let repo = project("py-tools", &[])?;
    let own = "def workers() -> int:\n    return 2\n";
    for file in ["docs/source/conf.py", "gunicorn.conf.py"] {
        judge(&repo, file, own, None)?;
    }
    for (file, first) in [
        ("noxfile.py", "import nox"),
        ("setup.py", "from setuptools import setup"),
        ("alembic/env.py", "from alembic import context"),
        (
            "manage.py",
            "from django.core.management import execute_from_command_line",
        ),
    ] {
        judge(&repo, file, &format!("{first}\n\n\n{own}"), None)?;
        let other = format!("app/{}", file.rsplit('/').next().unwrap_or(file));
        judge(&repo, &other, own, Some(&format!("{other}:1 not-covered")))?;
    }
    judge(&repo, "app/conf.py", own, Some("app/conf.py:1 not-covered"))?;
    let alembic = "\"\"\"Add a table.\"\"\"\n\nfrom alembic import op\n\nrevision: str = \"1\"\ndown_revision = None\n\n\ndef upgrade() -> None:\n    op.execute(\"create table a (b int)\")\n\n\ndef downgrade() -> None:\n    op.execute(\"drop table a\")\n";
    let step = "alembic/versions/1_add.py";
    judge(&repo, step, alembic, None)?;
    let with_own = format!("{alembic}\n\n{own}");
    judge(
        &repo,
        step,
        &with_own,
        Some("alembic/versions/1_add.py:17 not-covered"),
    )?;
    let django = "from django.db import migrations\n\n\nclass Migration(migrations.Migration):\n    operations = [migrations.RunSQL(\"select 1\")]\n";
    judge(&repo, "shop/migrations/0001_add.py", django, None)?;
    let with_own = format!("{own}\n\n{django}");
    judge(
        &repo,
        "shop/migrations/0001_add.py",
        &with_own,
        Some("0001_add.py:1 not-covered"),
    )?;
    judge(
        &repo,
        "shop/other/0001_add.py",
        django,
        Some("0001_add.py:1 not-covered"),
    )
}

#[test]
fn a_python_file_with_types_only_needs_no_test_and_one_that_does_something_does() -> Tested {
    let repo = project("py-types-only", &[])?;
    let types = "\"\"\"Types.\"\"\"\n\nfrom __future__ import annotations\n\nfrom dataclasses import dataclass\nfrom typing import Literal, Protocol, TypedDict, TypeVar\n\nT = TypeVar(\"T\")\nMode = Literal[\"a\", \"b\"]\nKey = int | str | None\nRows = dict[str, int]\n\n\nclass Order(TypedDict, total=False):\n    \"\"\"One.\"\"\"\n\n    a: int\n\n\n@dataclass(frozen=True)\nclass Place:\n    line: int\n\n\nclass Reader(Protocol):\n    def read(self) -> str: ...\n\n\nclass Color(StrEnum):\n    RED = \"red\"\n    BLUE = auto()\n\n\n__all__ = [\"Color\", \"Reader\"]\n";
    judge(&repo, "kinds.py", types, None)?;
    for more in [
        "LIMIT = 5\n",
        "NAMES = LIST[0]\n",
        "class Shop:\n    size = compute()\n",
        "def one() -> int:\n    return 1\n",
        "print(1)\n",
        "class Pay:\n    def charge(self) -> None:\n        \"\"\"Take the money.\"\"\"\n",
        "class Shade(StrEnum):\n    RED = find()\n",
        "__all__ = find()\n",
        "@register\nclass Hook:\n    name: str\n",
    ] {
        judge(
            &repo,
            "kinds.py",
            &format!("{types}\n\n{more}"),
            Some("kinds.py:"),
        )?;
    }
    Ok(())
}

#[test]
fn a_moved_python_file_owes_a_test_for_its_new_lines_only() -> Tested {
    let tool = "import sys\n\n\ndef main() -> int:\n    return len(sys.argv)\n";
    let repo = project("py-moved", &[("tool.py", tool)])?;
    git(&repo.root, &["mv", "tool.py", "tool_two.py"])?;
    let said = verify(&repo, 0)?;
    assert!(!said.contains("not-covered"), "{said}");
    fs::remove_dir_all(&repo.records)?;
    repo.append("tool_two.py", "\n\ndef more() -> int:\n    return 1\n")?;
    let said = verify(&repo, 1)?;
    has(&said, &["tool_two.py:8 not-covered"]);
    assert!(!said.contains("tool_two.py:1 "), "{said}");
    Ok(())
}

#[test]
fn a_line_that_runs_in_a_worker_process_counts_as_reached() -> Tested {
    let repo = project("py-workers", &[])?;
    let work = "from concurrent.futures import ProcessPoolExecutor\nfrom multiprocessing import Pool\n\n\ndef square(one: int) -> int:\n    return one * one\n\n\ndef cube(one: int) -> int:\n    return one * one * one\n\n\ndef never(one: int) -> int:\n    return one\n\n\ndef all_of(many: list[int]) -> list[int]:\n    with ProcessPoolExecutor(2) as pool:\n        squares = list(pool.map(square, many))\n    with Pool(2) as pool:\n        return squares + pool.map(cube, many)\n";
    let test = "from work import all_of\n\n\ndef test_all_of() -> None:\n    assert all_of([1, 2]) == [1, 4, 1, 8]\n";
    write(&repo.root, "work.py", work)?;
    write(&repo.root, "test_work.py", test)?;
    let said = verify(&repo, 1)?;
    has(&said, &["work.py:14 not-covered"]);
    assert_eq!(said.matches("not-covered").count(), 1, "{said}");
    Ok(())
}

#[test]
fn a_worker_that_loses_the_first_word_to_end_is_told_again() -> Tested {
    let repo = project("py-lost-stop", &[])?;
    let work = r#"import signal
import time
from multiprocessing import Pipe, Process
from multiprocessing.connection import Connection


def lose_one(*_: object) -> None:
    signal.signal(signal.SIGTERM, signal.SIG_DFL)


def worker(ready: Connection) -> None:
    signal.signal(signal.SIGTERM, lose_one)
    ready.send(1)
    while True:
        time.sleep(0.01)


def ended() -> int | None:
    here, there = Pipe()
    one = Process(target=worker, args=(there,))
    one.start()
    here.recv()
    one.terminate()
    one.join()
    return one.exitcode
"#;
    let test = "import sys\n\nfrom work import ended\n\n\ndef test_ended() -> None:\n    sys.modules[\"hard_eng_cover\"].AGAIN_SECONDS = 0.1\n    assert ended() == -15\n";
    write(&repo.root, "work.py", work)?;
    write(&repo.root, "test_work.py", test)?;
    let said = verify(&repo, 1)?;
    has(&said, &["not-covered"]);
    assert!(!said.contains("was stopped by the limit"), "{said}");
    Ok(())
}

#[test]
fn a_worker_that_needs_some_seconds_to_clean_up_is_told_to_end_once() -> Tested {
    let repo = project("py-slow-end", &[])?;
    let work = r#"import signal
import sys
import time
from multiprocessing import Pipe, Process
from multiprocessing.connection import Connection


def leave(*_: object) -> None:
    sys.exit(3)


def worker(ready: Connection) -> None:
    signal.signal(signal.SIGTERM, leave)
    try:
        ready.send(1)
        while True:
            time.sleep(0.01)
    finally:
        time.sleep(2)
        ready.send(2)


def cleaned() -> bool:
    here, there = Pipe()
    one = Process(target=worker, args=(there,))
    one.start()
    here.recv()
    one.terminate()
    one.join()
    return here.poll() and one.exitcode == 3
"#;
    let test = "from work import cleaned\n\n\ndef test_cleaned() -> None:\n    assert cleaned()\n";
    write(&repo.root, "work.py", work)?;
    write(&repo.root, "test_work.py", test)?;
    let said = repo.run("verify")?;
    let said = format!("{}{}", text(&said.stdout), text(&said.stderr));
    assert!(!said.contains("test-failed"), "{said}");
    has(&said, &["passed here"]);
    Ok(())
}

#[test]
fn a_name_with_signs_of_a_pattern_has_its_own_cover() -> Tested {
    let repo = project("py-signs", &[])?;
    write(
        &repo.root,
        "api/[slug].py",
        "def one() -> int:\n    return 1\n\n\ndef two() -> int:\n    return 2\n",
    )?;
    let test = "import runpy\n\n\ndef test_one() -> None:\n    assert runpy.run_path(\"api/[slug].py\")[\"one\"]() == 1\n";
    write(&repo.root, "test_api.py", test)?;
    let said = verify(&repo, 1)?;
    has(&said, &["api/[slug].py:6 not-covered: no test reaches"]);
    assert_eq!(said.matches("not-covered").count(), 1, "{said}");
    Ok(())
}

#[test]
fn a_script_outside_the_named_test_folders_is_not_started_and_a_test_there_is() -> Tested {
    let settings = "[pytest]\ntestpaths = tests\npythonpath = .\n";
    let script = "from pathlib import Path\n\nPath(\"sent\").write_text(\"mail\")\n";
    let repo = project(
        "py-script",
        &[
            ("pytest.ini", settings),
            ("tests/test_more.py", TEST),
            ("scripts/test_email.py", script),
        ],
    )?;
    repo.append("money.py", "\n\nprint(2)\n")?;
    verify(&repo, 0)?;
    assert!(!repo.root.join("sent").exists());
    fs::remove_dir_all(&repo.records)?;
    write(
        &repo.root,
        "scripts/test_email.py",
        &format!("{script}# More.\n"),
    )?;
    let heard = repo.run("check")?;
    has(&text(&heard.stdout), &["not judged by tests: Python"]);
    let fails = "def test_two() -> None:\n    assert False\n";
    write(&repo.root, "scripts/test_two.py", fails)?;
    has(&verify(&repo, 1)?, &["scripts/test_two.py:1 test-failed"]);
    assert!(!repo.root.join("sent").exists());
    Ok(())
}

/// #1967
#[test]
fn a_test_file_with_a_name_of_the_projects_own_runs() -> Tested {
    let settings = "[pytest]\npython_files = test_*.py spec_*.py\n";
    let good =
        "from money import double\n\n\ndef test_four() -> None:\n    assert double(4) == 8\n";
    let code = "\n\ndef double(number: int) -> int:\n    return number + number\n";
    let repo = project(
        "py-own-names",
        &[("pytest.ini", settings), ("specs/spec_more.py", good)],
    )?;
    repo.append("money.py", code)?;
    verify(&repo, 0)?;
    repo.append(
        "money.py",
        "\n\ndef same(number: int) -> int:\n    return double(number) - number\n",
    )?;
    write(
        &repo.root,
        "specs/spec_more.py",
        &good.replace("== 8", "== 9"),
    )?;
    has(&verify(&repo, 1)?, &["specs/spec_more.py:4 test-failed"]);
    Ok(())
}

/// Many projects name each file, and pytest then looks for tests in all of them.
#[test]
fn a_pattern_for_each_file_makes_no_test_of_the_code() -> Tested {
    let settings = "[pytest]\npython_files = *.py\n";
    let cart =
        "def test_link(host: str) -> str:\n    return host\n\n\ndef more() -> int:\n    return 2\n";
    let used = "from cart import test_link as link\n\n\ndef test_cart() -> None:\n    assert link(\"a\") == \"a\"\n";
    let repo = project(
        "py-each-name",
        &[("pytest.ini", settings), ("tests/cart_cases.py", used)],
    )?;
    write(&repo.root, "cart.py", cart)?;
    let said = verify(&repo, 1)?;
    has(&said, &["cart.py:6 not-covered"]);
    assert!(!said.contains("test-failed"), "{said}");
    Ok(())
}

#[test]
fn code_with_the_name_of_a_test_file_still_needs_a_test() -> Tested {
    let asks = "def test_client(app: str) -> str:\n    return app\n";
    let settings = "[pytest]\ntestpaths = tests\npython_files = *.py\n";
    let repo = project(
        "py-outside",
        &[("pytest.ini", settings), ("tests/test_more.py", TEST)],
    )?;
    write(&repo.root, "app/testing/client.py", asks)?;
    let said = verify(&repo, 1)?;
    has(&said, &["app/testing/client.py:1 not-covered"]);
    assert!(!said.contains("test-failed"), "{said}");
    let settings = "[pytest]\npython_files = test_*.py check_*.py\n";
    let repo = project("py-code-name", &[("pytest.ini", settings)])?;
    write(
        &repo.root,
        "check_age.py",
        "def is_old(age: int) -> bool:\n    return age > 9\n",
    )?;
    has(&verify(&repo, 1)?, &["check_age.py:1 not-covered"]);
    Ok(())
}

#[test]
fn a_test_class_that_pytest_does_not_collect_is_a_finding_and_a_shared_one_is_none() -> Tested {
    let class = |name: &str, more: &str| {
        format!("class {name}:\n    def test_two(self) -> None:\n        assert True\n{more}")
    };
    let repo = project("py-classes", &[])?;
    let file = "test_cart.py";
    judge(&repo, file, &class("TestCart", ""), None)?;
    let used = "\n\nclass TestMore(CartTests):\n    extra = 1\n";
    judge(&repo, file, &class("CartTests", used), None)?;
    let one = "\n\ndef test_one() -> None:\n    assert True\n";
    judge(&repo, file, &class("CartBaseTests", one), None)?;
    judge(&repo, file, &class("FakeClient", one), None)?;
    let wanted = "test_cart.py:2 test-left-out: CartTests is no test class for pytest";
    judge(&repo, file, &class("CartTests", one), Some(wanted))?;
    let parent = "class CartBase:\n    def test_two(self) -> None:\n        assert True\n\n\nclass CartTests(CartBase):\n    extra = 1\n";
    let wanted_child = "test-left-out: CartTests is no test class for pytest";
    judge(&repo, file, &format!("{parent}{one}"), Some(wanted_child))?;
    let inside = "class TestCart:\n    def test_one(self) -> None:\n        assert True\n\n    class EmptyTests:\n        def test_two(self) -> None:\n            assert True\n";
    let wanted_inside = "test_cart.py:6 test-left-out: EmptyTests is no test class";
    judge(&repo, file, inside, Some(wanted_inside))?;
    let helper = "class ServiceUnderTest:\n    def test_connection(self) -> bool:\n        return True\n\n\ndef test_service() -> None:\n    assert ServiceUnderTest().test_connection()\n";
    judge(&repo, file, helper, None)?;
    write(&repo.root, "test_shop.py", &class("ShopTests", one))?;
    for number in 0..9 {
        let child =
            "from test_shop import ShopTests\n\n\nclass TestChild(ShopTests):\n    extra = 1\n";
        write(&repo.root, &format!("test_child_{number}.py"), child)?;
    }
    verify(&repo, 0)?;
    Ok(())
}

#[test]
fn a_plug_in_that_the_project_switches_off_does_not_break_the_python_tests() -> Tested {
    let site = fs::read_dir(Path::new(INSTALLED).join("lib"))?
        .next()
        .ok_or("no lib")??
        .file_name();
    let site = format!(
        ".venv/lib/{}/site-packages",
        site.to_str().ok_or("no text")?
    );
    let xdist = "def pytest_addoption(parser):\n    parser.addoption(\"--numprocesses\", default=\"4\")\n\n\ndef pytest_configure(config):\n    assert config.option.numprocesses == \"0\"\n";
    let randomly = "def pytest_addoption(parser):\n    parser.addoption(\"--randomly-seed\")\n    parser.addoption(\"--keep\", dest=\"randomly_reorganize\", action=\"store_false\")\n\n\ndef pytest_collection_modifyitems(config, items):\n    if config.option.randomly_reorganize:\n        items.reverse()\n";
    let order = "SEEN = []\n\n\ndef test_first() -> None:\n    SEEN.append(1)\n\n\ndef test_second() -> None:\n    assert SEEN == [1]\n";
    let repo = project("py-plug-ins", &[("test_order.py", order)])?;
    for (name, module, text) in [
        ("xdist", "xdist", xdist),
        ("randomly", "pytest_randomly", randomly),
    ] {
        write(&repo.root, &format!("{site}/{module}/__init__.py"), text)?;
        let info = format!("{site}/{module}-1.dist-info");
        let start = format!("[pytest11]\n{name} = {module}\n");
        write(&repo.root, &format!("{info}/entry_points.txt"), &start)?;
        let about = format!("Metadata-Version: 2.1\nName: {module}\nVersion: 1\n");
        write(&repo.root, &format!("{info}/METADATA"), &about)?;
    }
    for options in ["-ra", "--randomly-seed=1", "-p no:xdist", "-p no:randomly"] {
        let text = format!("[pytest]\naddopts = {options}\n");
        write(&repo.root, "pytest.ini", &text)?;
        has(&verify(&repo, 0)?, &["(1 jobs)"]);
    }
    Ok(())
}

#[test]
fn folders_with_files_of_one_name_run_their_tests_apart() -> Tested {
    let main = |name: &str| format!("def name() -> str:\n    return \"{name}\"\n");
    let test = |name: &str| {
        format!(
            "import unittest\n\nimport main\n\n\nclass Tests(unittest.TestCase):\n    def test_name(self) -> None:\n        self.assertEqual(main.name(), \"{name}\")\n"
        )
    };
    let (one, two) = (main("one"), main("two"));
    let (test_one, test_two) = (test("one"), test("two"));
    let repo = bare(
        "py-same-names",
        &[
            ("pyproject.toml", MANIFEST),
            ("jobs/one/main.py", &one),
            ("jobs/one/test_main.py", &test_one),
            ("jobs/two/main.py", &two),
            ("jobs/two/test_main.py", &test_two),
        ],
    )?;
    write(&repo.root, "jobs/two/main.py", &two.replace("two", "2"))?;
    let heard = verify(&repo, 1)?;
    has(&heard, &["jobs/two/test_main.py:7 test-failed"]);
    assert!(!heard.contains("jobs/one/"), "{heard}");
    write(&repo.root, "jobs/two/main.py", &format!("# Two.\n{two}"))?;
    verify(&repo, 0)?;
    Ok(())
}

#[test]
fn cases_that_only_unittest_would_start_are_a_finding() -> Tested {
    let test = "import unittest\n\n\nclass Tests(unittest.TestCase):\n    def test_one(self) -> None:\n        self.assertTrue(True)\n";
    let more = "\n\ndef load_tests(loader, tests, pattern):\n    return tests\n";
    let repo = bare(
        "py-load-tests",
        &[("pyproject.toml", MANIFEST), ("test_a.py", test)],
    )?;
    let wanted = "test_a.py:9 test-left-out: only unittest starts load_tests";
    judge(&repo, "test_a.py", &format!("{test}{more}"), Some(wanted))?;
    judge(&repo, "test_a.py", &format!("{test}# One.\n"), None)
}

const TOLD: &str =
    "these removed tests fail against the new code, and they ran no changed line of code: ";
const UNRUN: &str =
    "it fails against the new code, and no new or changed test runs the changed line";
const MINUS: &str =
    "from money import add\n\n\ndef test_minus() -> None:\n    assert add(-1, -1) == -2\n";
const BROKEN: &str = "def add(one: int, two: int) -> int:\n    return abs(one) + abs(two)\n";

/// A change of the project: each file with its new text, or `None` for a deleted one.
fn change(repo: &Repo, files: &[(&str, Option<&str>)]) -> Tested {
    for (file, now) in files {
        match now {
            Some(now) => write(&repo.root, file, now)?,
            None => fs::remove_file(repo.root.join(file))?,
        }
    }
    Ok(())
}

#[test]
fn a_removed_python_test_that_the_new_code_breaks_is_a_finding() -> Tested {
    let rows = |rows: &str| {
        format!(
            "import pytest\n\nfrom money import add\n\n\n@pytest.mark.parametrize(\"one\", [{rows}])\ndef test_twice(one: int) -> None:\n    assert add(one, one) == one * 2\n"
        )
    };
    let (both, fewer) = (rows("1, -1"), rows("1"));
    let class = "from money import add\n\n\nclass TestAdd:\n    def test_plus(self) -> None:\n        assert add(1, 1) == 2\n\n    def test_minus(self) -> None:\n        assert add(-1, -1) == -2\n";
    let (kept, _) = class
        .split_once("\n    def test_minus")
        .ok_or("no second test")?;
    let same_lines = MINUS
        .replace("test_minus", "test_other")
        .replace("-1, -1) == -2", "5, 5) == 10");
    let repo = project(
        "py-removed",
        &[
            ("test_minus.py", MINUS),
            ("test_rows.py", &both),
            ("test_class.py", class),
        ],
    )?;
    let cases: [(&str, Option<&str>, &str); 3] = [
        (
            "test_minus.py",
            None,
            "test_minus.py:4 removed-test: test_minus",
        ),
        (
            "test_rows.py",
            Some(&fewer),
            "test_rows.py:6 removed-test: test_twice",
        ),
        (
            "test_class.py",
            Some(kept),
            "test_class.py:8 removed-test: test_minus",
        ),
    ];
    for (file, now, wanted) in cases {
        git(&repo.root, &["checkout", "-q", "--", "."])?;
        let clean = [
            ("test_minus.py", None),
            ("test_rows.py", Some(fewer.as_str())),
            ("test_class.py", Some(kept)),
        ];
        change(&repo, &clean)?;
        git(&repo.root, &["checkout", "-q", "--", file])?;
        change(&repo, &[("money.py", Some(BROKEN))])?;
        has(&verify(&repo, 1)?, &[&format!("{file}:"), "test-failed"]);
        change(&repo, &[(file, now)])?;
        has(
            &verify(&repo, 1)?,
            &[&format!("{wanted}: {UNRUN} money.py:2")],
        );
    }
    change(&repo, &[("test_new.py", Some(&same_lines))])?;
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    Ok(())
}

/// The old text of a helper goes into a copy of the project, and never through a link that the helper is now.
#[test]
fn a_test_helper_that_is_a_link_now_keeps_the_file_that_it_leads_to() -> Tested {
    let old = MINUS.replace(
        "import add\n",
        "import add\nfrom tests.samples import SMALL\n",
    );
    let old = old.replace("-1, -1", "SMALL, SMALL");
    let repo = project(
        "py-removed-link",
        &[
            ("tests/samples.py", "SMALL = -1\n"),
            ("test_minus.py", &old),
        ],
    )?;
    // The same way leads out of the copy, because both folders stand in one folder for temporary files.
    let shared = scratch::scratch("py-shared")?;
    let mine = "SMALL = -1\nMINE = \"written by hand, in no commit\"\n";
    fs::write(shared.join("samples.py"), mine)?;
    let name = shared
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("no name")?;
    let top = repo
        .root
        .parent()
        .and_then(Path::parent)
        .ok_or("no folder above")?;
    assert_eq!(Some(top), shared.parent());
    let helper = repo.root.join("tests/samples.py");
    fs::remove_file(&helper)?;
    std::os::unix::fs::symlink(format!("../../{name}/samples.py"), &helper)?;
    change(
        &repo,
        &[("test_minus.py", None), ("money.py", Some(BROKEN))],
    )?;
    let top = top.to_str().ok_or("the folder is no text")?;
    let out = repo.run_with_env("verify", &[("TMPDIR", top)])?;
    assert_eq!(
        fs::read_to_string(shared.join("samples.py"))?,
        mine,
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
    Ok(())
}

#[test]
fn a_deleted_name_in_the_imports_frees_only_the_python_tests_that_use_it() -> Tested {
    let more = format!("{MONEY}{SUBTRACT}");
    let old = "import extra\nfrom money import add, subtract as less\nfrom samples import SMALL\n\n\ndef test_less() -> None:\n    assert less(3, 1) == 2\n\n\ndef test_extra() -> None:\n    assert extra.SIZE == 1\n\n\ndef test_minus() -> None:\n    assert add(SMALL, SMALL) == -2\n";
    let repo = project(
        "py-removed-import",
        &[
            ("money.py", &more),
            ("extra.py", "SIZE = 1\n"),
            ("shop.py", "import extra\n\nSIZE = extra.SIZE\n"),
            ("samples.py", "SMALL = -1\n"),
            ("test_old.py", old),
        ],
    )?;
    let gone = [
        ("extra.py", None),
        ("shop.py", Some("SIZE = 1\n")),
        ("samples.py", None),
        ("test_old.py", None),
        (
            "test_shop.py",
            Some("import shop\n\n\ndef test_size() -> None:\n    assert shop.SIZE == 1\n"),
        ),
    ];
    change(&repo, &gone)?;
    change(&repo, &[("money.py", Some(MONEY))])?;
    assert!(!verify(&repo, 0)?.contains("removed-test"));
    change(&repo, &[("money.py", Some(BROKEN))])?;
    let heard = verify(&repo, 1)?;
    has(&heard, &["test_old.py:14 removed-test: test_minus"]);
    for freed in ["test_less", "test_extra"] {
        assert!(!heard.contains(freed), "{freed} in {heard}");
    }
    Ok(())
}

#[test]
fn a_python_test_that_pytest_finds_no_more_or_that_only_shares_its_name_is_removed() -> Tested {
    let repo = project("py-removed-hidden", &[("test_minus.py", MINUS)])?;
    let one = "\n\n\ndef test_one() -> None:\n    assert add(1, 0) == 1\n";
    let slow = format!(
        "import os\n\nfrom money import add\n\nif os.environ.get(\"SLOW\"):\n\n    def test_minus() -> None:\n        assert add(-1, -1) == -2{one}"
    );
    let class = format!(
        "from money import add\n\n\nclass Minus:\n    def test_minus(self) -> None:\n        assert add(-1, -1) == -2{one}"
    );
    let root = "from math import sqrt\n\n\ndef test_minus() -> None:\n    assert sqrt(4) == 2\n";
    let wanted = ["test_minus.py:4 removed-test: test_minus"];
    change(&repo, &[("money.py", Some(BROKEN))])?;
    for (hidden, line) in [(&slow, 7), (&class, 5)] {
        change(&repo, &[("test_minus.py", Some(hidden))])?;
        has(
            &verify(&repo, 1)?,
            &[&format!(
                "test_minus.py:{line} test-left-out: test_minus: the change moved it"
            )],
        );
    }
    change(
        &repo,
        &[("test_minus.py", None), ("test_root.py", Some(root))],
    )?;
    has(&verify(&repo, 1)?, &wanted);
    // The same test in a class that pytest reads is only moved.
    let moved = MINUS.replace(
        "def test_minus() -> None:\n    assert",
        "class TestMinus:\n    def test_minus(self) -> None:\n        assert",
    );
    let right = "def add(one: int, two: int) -> int:\n    return two + one\n";
    let files = [
        ("money.py", Some(right)),
        ("test_root.py", Some(moved.as_str())),
    ];
    change(&repo, &files)?;
    assert!(!verify(&repo, 0)?.contains("removed-test"));
    Ok(())
}

#[test]
fn a_python_test_that_loses_rows_in_any_form_is_removed() -> Tested {
    let test = |before: &str, rows: &str| {
        format!(
            "import pytest\n\nfrom money import add\n\n{before}\n@pytest.mark.parametrize(\"one\", {rows})\ndef test_twice(one: int) -> None:\n    assert add(one, one) == one * 2\n"
        )
    };
    let named = |rows: &str| test(&format!("ROWS = {rows}\n\n"), "ROWS");
    let cases = [
        (test("", "[1, 2, -1]"), test("", "[1, 3]"), 6),
        (test("", "(1, 2, -1)"), test("", "(1, 2)"), 6),
        (named("[1, 2, -1]"), named("[1, 2]"), 8),
        (test("", "[1, 2, -1]"), test("", "[1, 2, 2]"), 6),
        (
            test("", "ids=[\"a\", \"b\"], argvalues=[1, -1]"),
            test("", "ids=[\"a\"], argvalues=[1]"),
            6,
        ),
        (
            test("", "{\"a\": 1, \"b\": -1}.values()"),
            test("", "{\"a\": 1}.values()"),
            6,
        ),
        (
            test("", "{\"a\": [1, 2, -1]}[\"a\"]"),
            test("", "{\"a\": [1, 2]}[\"a\"]"),
            6,
        ),
        (
            test("", "[a + b for a, b in zip([1, -1], [0, 0])]"),
            test("", "[a + b for a, b in zip([1], [0])]"),
            6,
        ),
    ];
    let mut repo = project("py-removed-rows", &[])?;
    let start = repo.base.clone();
    for (old, now, line) in cases {
        git(&repo.root, &["reset", "-q", "--hard", &start])?;
        write(&repo.root, "test_twice.py", &old)?;
        commit(&mut repo)?;
        change(
            &repo,
            &[("money.py", Some(BROKEN)), ("test_twice.py", Some(&now))],
        )?;
        let wanted = format!("test_twice.py:{line} removed-test: test_twice");
        has(&verify(&repo, 1)?, &[&wanted]);
        change(&repo, &[("money.py", Some(MONEY))])?;
        assert!(!verify(&repo, 0)?.contains("removed-test"));
    }
    Ok(())
}

#[test]
fn a_removed_python_test_of_a_parent_class_or_below_an_own_decorator_is_found() -> Tested {
    let parent = "from money import add\n\n\nclass Contract:\n    def test_plus(self) -> None:\n        assert add(1, 1) == 2\n\n    def test_minus(self) -> None:\n        assert add(-1, -1) == -2\n\n\nclass TestAdd(Contract):\n    pass\n";
    let kept = parent.replace(
        "\n    def test_minus(self) -> None:\n        assert add(-1, -1) == -2\n",
        "",
    );
    let again = "def again(test):\n    def run() -> None:\n        test()\n\n    return run\n";
    let below = MINUS
        .replace("from money", "from again import again\nfrom money")
        .replace("def test_minus", "@again\ndef test_minus");
    let repo = project(
        "py-removed-places",
        &[
            ("test_parent.py", parent),
            ("again.py", again),
            ("test_below.py", &below),
        ],
    )?;
    let files = [
        ("money.py", Some(BROKEN)),
        ("test_parent.py", Some(kept.as_str())),
        ("test_below.py", None),
    ];
    change(&repo, &files)?;
    has(
        &verify(&repo, 1)?,
        &[
            "test_parent.py:8 removed-test: test_minus",
            "test_below.py:5 removed-test: test_minus",
        ],
    );
    Ok(())
}

#[test]
fn a_removed_python_test_whose_function_gives_nothing_now_is_a_finding() -> Tested {
    let old = "class Cart:\n    total = 3\n\n\ndef cart(size: int) -> Cart | None:\n    if size > 1:\n        return Cart()\n    found = Cart()\n    found.total = size\n    return found\n";
    let new = "class Cart:\n    count = 3\n\n\ndef cart(size: int) -> Cart | None:\n    if size > 1:\n        return None\n    return Cart()\n";
    let gone =
        "from cart import cart\n\n\ndef test_big() -> None:\n    assert cart(2).total == 3\n";
    let kept = "from cart import cart\n\n\ndef test_small() -> None:\n    assert cart(1)\n";
    let files = [
        ("cart.py", old),
        ("test_big.py", gone),
        ("test_small.py", kept),
    ];
    let repo = project("py-removed-none", &files)?;
    change(&repo, &[("cart.py", Some(new)), ("test_big.py", None)])?;
    has(
        &verify(&repo, 1)?,
        &["test_big.py:4 removed-test: test_big"],
    );
    Ok(())
}

#[test]
fn a_removed_python_test_can_go_with_its_code_or_when_it_failed_before() -> Tested {
    let more = format!("{MONEY}{SUBTRACT}");
    let old =
        "import money\n\n\ndef test_subtract() -> None:\n    assert money.subtract(3, 1) == 2\n";
    let wrong =
        "from money import add\n\n\ndef test_wrong() -> None:\n    assert add(-1, -1) == 7\n";
    let repo = project(
        "py-removed-gone",
        &[
            ("money.py", &more),
            ("test_subtract.py", old),
            ("test_wrong.py", wrong),
        ],
    )?;
    let gone = [
        ("money.py", Some(MONEY)),
        ("test_subtract.py", None),
        ("test_wrong.py", None),
    ];
    change(&repo, &gone)?;
    let said = verify(&repo, 0)?;
    for word in ["removed-test", TOLD, "not judged"] {
        assert!(!said.contains(word), "{word} in {said}");
    }
    Ok(())
}

#[test]
fn a_removed_python_test_that_ran_no_changed_line_is_named() -> Tested {
    let prices = "import json\nfrom pathlib import Path\n\n\ndef price() -> int:\n    return int(json.loads(Path(\"prices.json\").read_text())[\"tea\"])\n";
    let least = "from prices import price\n\n\ndef test_least() -> None:\n    assert price() > 0\n";
    let tea = "from prices import price\n\n\ndef test_tea() -> None:\n    assert price() == 3\n";
    let repo = project(
        "py-removed-told",
        &[
            ("prices.py", prices),
            ("prices.json", "{\"tea\": 3}\n"),
            ("test_least.py", least),
            ("test_tea.py", tea),
        ],
    )?;
    change(
        &repo,
        &[
            ("prices.json", Some("{\"tea\": 4}\n")),
            ("test_tea.py", None),
        ],
    )?;
    has(
        &verify(&repo, 0)?,
        &[&format!("{TOLD}test_tea.py:4 test_tea")],
    );
    Ok(())
}

#[test]
fn a_removed_python_test_that_does_not_end_any_more_is_a_finding() -> Tested {
    let repo = project("py-removed-endless", &[("test_minus.py", MINUS)])?;
    let slow = "import time\n\n\ndef add(one: int, two: int) -> int:\n    while one < 0:\n        time.sleep(1)\n    return one + two\n";
    let new = "import money\n\n\ndef test_ends(monkeypatch) -> None:\n    monkeypatch.setattr(money.time, \"sleep\", lambda _: 1 / 0)\n    try:\n        money.add(-1, 1)\n    except ZeroDivisionError:\n        assert money.add(1, 1) == 2\n";
    change(
        &repo,
        &[
            ("money.py", Some(slow)),
            ("test_minus.py", None),
            ("test_ends.py", Some(new)),
        ],
    )?;
    has(
        &verify(&repo, 1)?,
        &[
            "test_minus.py:4 removed-test: test_minus: it, or another removed case of its file, does not end against the new code",
        ],
    );
    Ok(())
}

#[test]
fn a_removed_python_test_goes_with_what_the_change_took_away() -> Tested {
    let files = [
        (
            "cli.py",
            "def main(args: list[str]) -> str:\n    known = {\"list\": \"all\"}\n    if args[0] == \"export\":\n        return \"csv\"\n    return known.get(args[0], \"none\")\n",
        ),
        (
            "test_cli.py",
            "from cli import main\n\n\ndef test_list() -> None:\n    assert main([\"list\"]) == \"all\"\n    assert main([\"x\"]) == \"none\"\n",
        ),
        (
            "test_export.py",
            "from cli import main\n\n\ndef test_export() -> None:\n    assert main([\"export\"]) == \"csv\"\n",
        ),
        (
            "item.py",
            "class Item:\n    def __init__(self, **named: int) -> None:\n        for name in named:\n            if name not in {\"price\", \"size\"}:\n                raise TypeError(f\"Item() got unexpected keyword arguments: '{name}'\")\n        self.price = named[\"price\"]\n",
        ),
        (
            "test_item.py",
            "from item import Item\n\n\ndef test_price() -> None:\n    assert Item(price=1).price == 1\n    try:\n        Item(other=1)\n    except TypeError:\n        return\n    raise AssertionError\n",
        ),
        (
            "test_size.py",
            "from item import Item\n\n\ndef test_size() -> None:\n    assert Item(price=1, size=2).price == 1\n",
        ),
        (
            "share.py",
            "try:\n    from fast_sum import total\nexcept ImportError:\n    total = sum\n\n\ndef share(parts: list[int]) -> int:\n    return total(parts) // len(parts)\n",
        ),
        (
            "test_share.py",
            "from share import share\n\n\ndef test_whole() -> None:\n    assert share([2, 4]) == 3\n",
        ),
        (
            "test_half.py",
            "from share import share\n\n\ndef test_half() -> None:\n    assert share([1, 2]) == 1\n",
        ),
        (
            "doors.py",
            "class Shop:\n    def close(self) -> int:\n        return 1\n\n\nclass Door:\n    def close(self) -> int:\n        return 2\n\n    def lock(self) -> int:\n        return 3\n",
        ),
        (
            "test_shop.py",
            "from doors import Door, Shop\n\n\ndef test_shop() -> None:\n    assert Shop().close() == 1\n    assert Door().lock() == 3\n",
        ),
        (
            "test_door.py",
            "from doors import Door\n\n\ndef test_door() -> None:\n    assert Door().close() == 2\n",
        ),
        ("luck.py", "def luck() -> int:\n    return 1 + 1\n"),
        (
            "test_same.py",
            "from luck import luck\n\n\ndef test_same() -> None:\n    assert luck() == 2\n",
        ),
        (
            "test_luck.py",
            "from pathlib import Path\n\nfrom luck import luck\n\nSEEN = Path(\"seen.log\")\nIS_BASE = \"1 + 1\" in Path(\"luck.py\").read_text()\n\n\ndef test_luck() -> None:\n    is_first = not SEEN.exists()\n    SEEN.write_text(\"one\")\n    assert luck() == 2\n    assert IS_BASE or not is_first\n",
        ),
    ];
    let repo = project("py-removed-with", &files)?;
    let gone = [
        (
            "cli.py",
            Some(
                "def main(args: list[str]) -> str:\n    known = {\"list\": \"all\"}\n    return known.get(args[0], \"none\")\n",
            ),
        ),
        ("test_export.py", None),
        (
            "item.py",
            Some(
                "class Item:\n    def __init__(self, **named: int) -> None:\n        for name in named:\n            if name not in {\"price\"}:\n                raise TypeError(f\"Item() got unexpected keyword arguments: '{name}'\")\n        self.price = named[\"price\"]\n",
            ),
        ),
        ("test_size.py", None),
        (
            "share.py",
            Some(
                "try:\n    from fast_sum import total\nexcept ImportError:\n    total = sum\n\n\ndef share(parts: list[int]) -> float:\n    return total(parts) / len(parts)\n",
            ),
        ),
        (
            "test_half.py",
            Some(
                "from share import share\n\n\ndef test_exact() -> None:\n    assert share([1, 2]) == 1.5\n",
            ),
        ),
        (
            "doors.py",
            Some(
                "class Shop:\n    def close(self) -> int:\n        return 1\n\n\nclass Door:\n    def lock(self) -> int:\n        return 3\n",
            ),
        ),
        ("test_door.py", None),
        ("luck.py", Some("def luck() -> int:\n    return 2 * 1\n")),
        ("test_luck.py", None),
    ];
    change(&repo, &gone)?;
    let heard = verify(&repo, 0)?;
    has(
        &heard,
        &[
            "because the change took away the lines with the text that they ask for: test_export.py:4 test_export",
        ],
    );
    assert!(!heard.contains(TOLD), "{heard}");
    let other = "def main(args: list[str]) -> str:\n    known = {\"list\": \"all\"}\n    if args[0] == \"export\":\n        return \"none\"\n    return known.get(args[0], \"none\")\n";
    change(&repo, &[("cli.py", Some(other))])?;
    has(&verify(&repo, 1)?, &["test_export.py:4 removed-test"]);
    Ok(())
}

#[test]
fn a_gone_name_a_same_title_or_a_comment_does_not_free_a_removed_python_test() -> Tested {
    let files = [
        (
            "sum_one.py",
            "def plus(one: int, two: int) -> int:\n    return one + two\n\n\ndef old() -> int:\n    return 1\n",
        ),
        (
            "test_one_kept.py",
            "from sum_one import plus\n\n\ndef test_kept_one() -> None:\n    assert plus(1, 1) == 2\n",
        ),
        (
            "sum_two.py",
            "def plus(one: int, two: int) -> int:\n    return one + two\n",
        ),
        (
            "test_two_kept.py",
            "from sum_two import plus\n\n\ndef test_kept_two() -> None:\n    assert plus(1, 1) == 2\n",
        ),
        (
            "sum_three.py",
            "def plus(one: int, two: int) -> int:\n    return one + two\n",
        ),
        (
            "test_three_kept.py",
            "from sum_three import plus\n\n\ndef test_kept_three() -> None:\n    assert plus(1, 1) == 2\n    assert plus(2, 2) == 4\n",
        ),
        (
            "test_one.py",
            "from sum_one import old, plus\n\n\ndef test_one() -> None:\n    assert plus(-1, -1) == -2\n\n\ndef test_old() -> None:\n    assert old() == 1\n",
        ),
        (
            "test_two.py",
            "from sum_two import plus\n\n\ndef test_both() -> None:\n    assert plus(-1, -1) == -2\n",
        ),
        (
            "test_three.py",
            "from sum_three import plus\n\n\ndef test_three() -> None:\n    assert plus(-1, -1) == -2\n",
        ),
    ];
    let repo = project("py-removed-free", &files)?;
    let broken = [
        (
            "sum_one.py",
            Some("def plus(one: int, two: int) -> int:\n    return abs(one) + abs(two)\n"),
        ),
        (
            "sum_two.py",
            Some("def plus(one: int, two: int) -> int:\n    return abs(one) + abs(two)\n"),
        ),
        (
            "sum_three.py",
            Some("def plus(one: int, two: int) -> int:\n    return abs(one) + abs(two)\n"),
        ),
        ("test_one.py", None),
        ("test_two.py", None),
        (
            "test_other.py",
            Some("import json\n\n\ndef test_both() -> None:\n    assert json.loads(\"1\") == 1\n"),
        ),
        ("test_three.py", None),
        (
            "test_three_kept.py",
            Some(
                "from sum_three import plus\n\n\ndef test_kept_three() -> None:\n    assert plus(1, 1) == 2\n    assert plus(2, 2) == 4\n    # and no more\n",
            ),
        ),
    ];
    change(&repo, &broken)?;
    let heard = verify(&repo, 1)?;
    has(
        &heard,
        &[
            "test_one.py:4 removed-test: test_one",
            "test_two.py:4 removed-test: test_both",
            "test_three.py:4 removed-test: test_three",
        ],
    );
    assert!(!heard.contains("test_old:"), "{heard}");
    Ok(())
}

#[test]
fn a_removed_python_test_of_code_that_still_calls_a_function_the_old_way_is_a_finding() -> Tested {
    let rate = |takes: &str, name: &str, given: &str| {
        format!(
            "def {name}(kind: str{takes}) -> int:\n    return 2 if kind == \"vip\" else 1\n\n\ndef price(one: int) -> int:\n    return one * {given}\n"
        )
    };
    let test = |name: &str, asks: &str| {
        format!("from shop import {name}\n\n\ndef test_{name}() -> None:\n    assert {asks}\n")
    };
    let price = test("price", "price(2) == 4");
    let files = [
        ("shop.py", rate("", "rate", "rate(\"vip\")")),
        ("test_price.py", price),
        ("test_rate.py", test("rate", "rate(\"a\") == 1")),
        (
            "test_word.py",
            "def test_word() -> None:\n    assert \"rate\"\n".to_owned(),
        ),
    ];
    let files = files.each_ref().map(|(path, text)| (*path, text.as_str()));
    let repo = project("py-removed-caller", &files)?;
    let year = ", year: int";
    let new = "rate(\"vip\", 1) + rate(\"a\", 1) == 3";
    let change_to = |code: &str, name: &str, asks: &str| {
        change(
            &repo,
            &[
                ("shop.py", Some(code)),
                ("test_new.py", Some(&test(name, asks))),
            ],
        )
    };
    change(&repo, &[("test_price.py", None), ("test_rate.py", None)])?;
    change_to(&rate(year, "rate", "rate(\"vip\")"), "rate", new)?;
    let heard = verify(&repo, 1)?;
    has(&heard, &["test_price.py:4 removed-test: test_price"]);
    assert!(!heard.contains("test_rate.py"), "{heard}");
    let fee = "fee(\"vip\") + fee(\"a\") == 3";
    change_to(&rate("", "fee", "rate(\"vip\")"), "fee", fee)?;
    let heard = verify(&repo, 1)?;
    has(&heard, &["test_price.py:4 removed-test: test_price"]);
    assert!(!heard.contains("test_rate.py"), "{heard}");
    Ok(())
}

#[test]
fn the_finding_of_a_removed_python_test_names_no_deleted_helper() -> Tested {
    let files = [
        ("money.py", MONEY),
        ("extra.py", "def give(one: int) -> int:\n    return one\n"),
        (
            "test_minus.py",
            "from extra import give\nfrom money import add\n\n\ndef test_minus() -> None:\n    assert add(give(-1), -1) == -2\n",
        ),
    ];
    let repo = project("py-removed-helper", &files)?;
    change(
        &repo,
        &[
            ("money.py", Some(BROKEN)),
            ("extra.py", None),
            ("test_minus.py", None),
        ],
    )?;
    let heard = verify(&repo, 1)?;
    has(
        &heard,
        &["test_minus.py:5 removed-test: test_minus", "money.py:"],
    );
    assert!(!heard.contains("extra.py"), "{heard}");
    Ok(())
}

#[test]
fn removed_python_tests_that_start_in_no_copy_are_named_and_stop_nothing() -> Tested {
    let shared = "import pytest\n\nfrom money import add\n\n\n@pytest.fixture\ndef two() -> int:\n    return add(1, 1)\n";
    let old =
        "from money import add\n\n\ndef test_two(two: int) -> None:\n    assert add(two, 1) == 3\n";
    let files = [
        (".gitignore", ".venv\n__pycache__\nlocal.txt\n"),
        ("conftest.py", shared),
        ("test_two.py", old),
        ("test_money.py", &old.replace("test_two", "test_kept")),
    ];
    let repo = project("py-removed-copy", &files)?;
    let renamed = |text: &str| text.replace("add", "plus");
    let new = renamed(&old.replace("test_two", "test_three"));
    let changes = [
        ("money.py", renamed(MONEY)),
        ("conftest.py", renamed(shared)),
        (
            "test_money.py",
            renamed(&old.replace("test_two", "test_kept")),
        ),
        ("test_two.py", new),
    ];
    for (file, text) in &changes {
        write(&repo.root, file, text)?;
    }
    let heard = verify(&repo, 0)?;
    assert!(!heard.contains("removed-test"), "{heard}");
    git(&repo.root, &["checkout", "-q", "--", "."])?;
    write(&repo.root, "local.txt", "1\n")?;
    let read = "from pathlib import Path\n\nONE = Path(\"local.txt\").read_text()\n";
    write(&repo.root, "conftest.py", &format!("{read}{shared}"))?;
    git(&repo.root, &["commit", "-qam", "read a local file"])?;
    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let repo = Repo {
        base: base.trim().to_owned(),
        ..repo
    };
    let new = MONEY.replace("one + two", "two + one");
    change(&repo, &[("money.py", Some(&new)), ("test_two.py", None)])?;
    has(
        &verify(&repo, 0)?,
        &[
            "these removed tests are not judged, because they do not start in a copy of the project with only the files that Git has: test_two.py:4 test_two",
        ],
    );
    Ok(())
}

#[test]
fn a_folder_with_its_own_list_that_takes_code_from_the_root_is_tested_with_it() -> Tested {
    let main =
        "from common.util import double\n\n\ndef price(one: int) -> int:\n    return double(one)\n";
    let test = "from services.api.main import price\n\n\ndef test_price() -> None:\n    assert price(2) == 4\n";
    let own = "import start\n\n\ndef test_start() -> None:\n    assert start.SIZE == 2\n";
    let util = "def double(one: int) -> int:\n    return one * 2\n";
    let page =
        "from services.web.page import WIDE\n\n\ndef test_page() -> None:\n    assert WIDE\n";
    let files = [
        ("common/util.py", util),
        ("deploy.py", "SIZE = 1\n"),
        ("services/web/requirements.txt", "# none\n"),
        (
            "services/web/page.py",
            "from common.util import double\n\nWIDE = double(2)\n",
        ),
        ("services/web/test_page.py", page),
        ("services/api/requirements.txt", "# none\n"),
        ("services/api/main.py", main),
        ("services/api/test_main.py", test),
        ("services/alone/requirements.txt", "# none\n"),
        ("services/alone/start.py", "SIZE = 1\n"),
        ("services/alone/test_start.py", own),
    ];
    let repo = bare("py-shared", &files)?;
    let script = "def deploy() -> int:\n    return 1\n";
    write(&repo.root, "deploy.py", script)?;
    let heard = verify(&repo, 0)?;
    has(
        &heard,
        &["not judged by tests: Python, 1 changed file, first deploy.py"],
    );
    git(&repo.root, &["checkout", "-q", "--", "deploy.py"])?;
    let more = format!("{util}\n\n{script}");
    write(&repo.root, "common/util.py", &more)?;
    has(&verify(&repo, 1)?, &["common/util.py:6 not-covered"]);
    write(&repo.root, "common/util.py", &util.replace("* 2", "+ one"))?;
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    write(&repo.root, "common/util.py", &util.replace("* 2", "* 3"))?;
    let wanted = "services/api/test_main.py:4 test-failed";
    has(&verify(&repo, 1)?, &[wanted]);
    fs::remove_file(repo.root.join("services/api/test_main.py"))?;
    let kept = test.replace("price(2) == 4", "price(0) == 0");
    write(
        &repo.root,
        "services/api/test_zero.py",
        &kept.replace("test_price", "test_zero"),
    )?;
    let new =
        "from services.api.main import price\n\n\ndef test_other() -> None:\n    assert price\n";
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    write(&repo.root, "services/api/test_zero.py", new)?;
    let heard = verify(&repo, 1)?;
    has(
        &heard,
        &["services/api/test_main.py:4 removed-test: test_price"],
    );
    assert_eq!(heard.matches("removed-test").count(), 1, "{heard}");
    Ok(())
}

/// Puts a package into the environment of the project.
fn install_package(repo: &Repo, files: &[(&str, &str)]) -> Tested {
    let library = fs::read_dir(repo.root.join(".venv/lib"))?
        .next()
        .ok_or("no library")??;
    for (file, content) in files {
        write(&library.path().join("site-packages"), file, content)?;
    }
    Ok(())
}

fn without_packages(repo: &Repo) -> Tested {
    fs::remove_dir_all(repo.root.join(".venv"))?;
    let made = std::process::Command::new("python3")
        .args(["-m", "venv", "--without-pip", ".venv"])
        .current_dir(&repo.root)
        .status()?;
    assert!(made.success());
    Ok(())
}

#[test]
fn an_old_package_of_the_project_does_not_stop_the_pinned_pytest() -> Tested {
    let repo = project("py-old-pluggy", &[])?;
    without_packages(&repo)?;
    let old = "raise ImportError('too old')\n";
    install_package(
        &repo,
        &[("pluggy/__init__.py", old), ("coverage/__init__.py", old)],
    )?;
    write(
        &repo.root,
        "money.py",
        &MONEY.replace("one + two", "two + one"),
    )?;
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    Ok(())
}

/// The part of Django that starts its tests.
const DJANGO: [(&str, &str); 7] = [
    (
        "django/__init__.py",
        "import os\n\nREADY = []\n\n\ndef setup():\n    READY.append(os.environ[\"DJANGO_SETTINGS_MODULE\"])\n",
    ),
    ("django/conf/__init__.py", "settings = object()\n"),
    (
        "django/db/__init__.py",
        "class Creation:\n    def _get_test_db_name(self):\n        return \"test_shop\"\n\n\nclass Server:\n    vendor = \"postgresql\"\n    creation = Creation()\n    settings_dict = {\"TEST\": {}}\n\n\nconnections = {\"default\": Server()}\n",
    ),
    (
        "django/test/__init__.py",
        "import unittest\n\n\nclass SimpleTestCase(unittest.TestCase):\n    databases = set()\n\n\nclass TransactionTestCase(SimpleTestCase):\n    databases = {\"default\"}\n\n\nclass TestCase(TransactionTestCase):\n    pass\n",
    ),
    ("django/test/runner.py", ""),
    (
        "django/test/utils.py",
        "from pathlib import Path\n\nfrom django.db import connections\n\nMADE = []\n\n\nclass Runner:\n    def __init__(self, verbosity, interactive):\n        pass\n\n    def setup_test_environment(self):\n        MADE.append(\"environment\")\n\n    def setup_databases(self, aliases):\n        MADE.append(connections[\"default\"].settings_dict[\"TEST\"][\"NAME\"])\n        return sorted(aliases)\n\n    def teardown_databases(self, databases):\n        Path(\"gone.log\").write_text(\" \".join(databases))\n\n    def teardown_test_environment(self):\n        pass\n\n\ndef get_runner(settings):\n    return Runner\n",
    ),
    ("django/py.typed", ""),
];

#[test]
fn a_django_project_that_names_no_pytest_is_tested_like_its_own_command_does_it() -> Tested {
    let manage = "import os\n\nos.environ.setdefault('DJANGO_SETTINGS_MODULE', 'site1.settings')\n";
    let tests = "import django\nfrom django.test import SimpleTestCase, TestCase, TransactionTestCase\nfrom django.test.utils import MADE\n\nfrom money import add\n\nORDER = []\n\n\nclass EmptiesTest(TransactionTestCase):\n    def test_goes_last(self):\n        self.assertEqual(ORDER, [\"add\", \"plain\"])\n\n\nclass AddTest(TestCase):\n    def test_add(self):\n        ORDER.append(\"add\")\n        self.assertEqual(django.READY, [\"site1.settings\"])\n        self.assertEqual(MADE[0], \"environment\")\n        self.assertRegex(MADE[1], r\"^test_shop_\\d+$\")\n        self.assertEqual(add(1, 2), 3)\n\n\nclass PlainTest(SimpleTestCase):\n    def test_plain(self):\n        ORDER.append(\"plain\")\n";
    let repo = project(
        "py-django",
        &[
            (".gitignore", ".venv\n*.log\n"),
            ("manage.py", manage),
            ("test_money.py", tests),
        ],
    )?;
    without_packages(&repo)?;
    install_package(&repo, &DJANGO)?;
    write(
        &repo.root,
        "money.py",
        &MONEY.replace("one + two", "two + one"),
    )?;
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    assert_eq!(fs::read_to_string(repo.root.join("gone.log"))?, "default");
    write(&repo.root, "money.py", &MONEY.replace('+', "-"))?;
    has(&verify(&repo, 1)?, &["test_money.py:16 test-failed"]);
    write(&repo.root, "money.py", MONEY)?;
    let app = "from django.test import TestCase\n\n# Create your tests here.\n";
    write(&repo.root, "shop/tests.py", app)?;
    write(&repo.root, "shop/sums.py", MONEY)?;
    let wanted = "shop/sums.py:1 not-covered";
    has(&verify(&repo, 1)?, &[wanted]);
    let test = "\nfrom shop.sums import add\n\n\nclass SumsTests(TestCase):\n    def test_add(self):\n        self.assertEqual(add(1, 2), 3)\n";
    repo.append("shop/tests.py", test)?;
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    write(&repo.root, "shop/sums.py", &MONEY.replace('+', "-"))?;
    has(&verify(&repo, 1)?, &["shop/tests.py:9 test-failed"]);
    Ok(())
}

#[test]
fn a_django_project_in_a_folder_below_its_list_of_packages_is_tested() -> Tested {
    let manage = "import os\n\nfrom site1 import ready\n\nready.SEEN.append(1)\n\nif __name__ == \"__main__\":\n    os.environ.setdefault(\"DJANGO_SETTINGS_MODULE\", \"site1.settings\")\n";
    let test = "from django.test import SimpleTestCase\n\nfrom site1.ready import SEEN\nfrom site1.sums import add\n\n\nclass AddTest(SimpleTestCase):\n    def test_add(self):\n        self.assertEqual(add(1, 2), 3)\n        self.assertEqual(SEEN, [1])\n";
    let files = [
        ("mysite/manage.py", manage),
        ("mysite/site1/__init__.py", ""),
        ("mysite/site1/ready.py", "SEEN = []\n"),
        ("mysite/site1/sums.py", MONEY),
        ("mysite/site1/tests.py", test),
    ];
    let repo = project("py-django-below", &files)?;
    without_packages(&repo)?;
    install_package(&repo, &DJANGO)?;
    let sums = "mysite/site1/sums.py";
    write(&repo.root, sums, &MONEY.replace("one + two", "two + one"))?;
    has(&verify(&repo, 0)?, &["(2 jobs)"]);
    write(&repo.root, sums, &MONEY.replace('+', "-"))?;
    has(&verify(&repo, 1)?, &["mysite/site1/tests.py:8 test-failed"]);
    Ok(())
}

const OPS: &str = "OPS = {\n    \"double\": lambda one: one * 2,\n    \"half\": lambda one: one // 0,\n}\n\n\ndef price(one: int, vip: bool) -> int:\n    return (\n        one // 0\n        if vip\n        else one\n    )\n\n\ndef name(one: int) -> str:\n    return \"a\" if one else \"b\"\n";
const TEST_OPS: &str = "from ops import OPS, name, price\n\n\ndef test_ops() -> None:\n    assert OPS[\"double\"](2) == 4\n    assert price(2, False) == 2\n    assert name(1) == \"a\"\n";

#[test]
fn a_part_of_a_long_statement_that_never_ran_is_a_finding() -> Tested {
    parts_of_a_statement(&project("py-arms", &[])?)
}

#[test]
fn a_part_of_a_long_statement_counts_with_the_pinned_coverage_too() -> Tested {
    parts_of_a_statement(&bare("py-arms-pinned", &[])?)
}

fn parts_of_a_statement(repo: &Repo) -> Tested {
    write(&repo.root, "ops.py", OPS)?;
    write(&repo.root, "test_ops.py", TEST_OPS)?;
    let said = verify(repo, 1)?;
    has(&said, &["ops.py:3 not-covered", "ops.py:9 not-covered"]);
    assert_eq!(said.matches("not-covered").count(), 2, "{said}");
    write(&repo.root, "ops.py", &OPS.replace("// 0", "// 1"))?;
    let more = "    assert OPS[\"half\"](2) == 2\n    assert price(2, True) == 2\n";
    write(&repo.root, "test_ops.py", &format!("{TEST_OPS}{more}"))?;
    has(&verify(repo, 0)?, &["(2 jobs)"]);
    Ok(())
}

#[test]
fn an_edited_row_of_a_python_test_is_a_new_row_also_with_a_value_that_another_row_has() -> Tested {
    let code = |last: &str| {
        format!(
            "{MONEY}\n\ndef price(plan: str) -> object:\n    if plan == \"free\":\n        return 0\n    return {last}\n"
        )
    };
    let test = |marks: &str| {
        format!(
            "import pytest\n\nfrom money import price\n\nFREE = [(\"free\", 0)]\n\n\n{marks}def test_price(plan: str, cost: object) -> None:\n    assert price(plan) == cost\n"
        )
    };
    let one = |rows: &str| {
        test(&format!(
            "@pytest.mark.parametrize((\"plan\", \"cost\"), {rows})\n"
        ))
    };
    let two = |costs: &str| {
        test(&format!(
            "@pytest.mark.parametrize(\"plan\", [\"pro\", \"team\"])\n@pytest.mark.parametrize(\"cost\", [{costs}])\n"
        ))
    };
    let free = "(\"free\", 0)";
    let cases = [
        (
            one(&format!("[{free}, (\"pro\", 10)]")),
            one(&format!("[{free}, (\"pro\", 0)]")),
            "0",
        ),
        (
            one("[(\"free\", False), (\"pro\", True)]"),
            one("[(\"free\", False), (\"pro\", False)]"),
            "False",
        ),
        (
            one("[*FREE, (\"pro\", 10)]"),
            one("[*FREE, (\"pro\", 0)]"),
            "0",
        ),
        (
            one("FREE + [(\"pro\", 10)]"),
            one("FREE + [(\"pro\", 0)]"),
            "0",
        ),
        (two("10"), two("\"pro\""), "\"pro\""),
        (
            one("{\"a\": (\"free\", 0), \"b\": (\"pro\", 10)}.values()"),
            one("{\"a\": (\"free\", 0), \"b\": (\"pro\", 0)}.values()"),
            "0",
        ),
        (
            one("zip([\"free\", \"pro\"], [0, 10], strict=True)"),
            one("zip([\"free\", \"pro\"], [0, 0], strict=True)"),
            "0",
        ),
    ];
    let mut repo = project("py-edited-rows", &[])?;
    let start = repo.base.clone();
    for (old, now, last) in cases {
        git(&repo.root, &["reset", "-q", "--hard", &start])?;
        let before = if old.contains("True") { "True" } else { "10" };
        write(&repo.root, "money.py", &code(before))?;
        write(&repo.root, "test_price.py", &old)?;
        commit(&mut repo)?;
        let files = [
            ("money.py", Some(code(last))),
            ("test_price.py", Some(now.clone())),
        ];
        for (file, text) in &files {
            change(&repo, &[(file, text.as_deref())])?;
        }
        let heard = verify(&repo, 0).map_err(|why| format!("{now}: {why}"))?;
        assert!(!heard.contains("removed-test"), "{now}: {heard}");
    }
    Ok(())
}

#[test]
fn the_start_of_a_python_script_needs_no_test_when_it_only_calls_one_function() -> Tested {
    let code = "import asyncio\nimport sys\n\n\ndef main(words: object = None) -> int:\n    return 0\n\n\nasync def later() -> int:\n    return 0\n\n\n";
    let named = "if __name__ == \"__main__\":\n";
    let free = [
        "    main()\n",
        "    sys.exit(main())\n",
        "    raise SystemExit(main(sys.argv[1:]))\n",
        "    # Starts it.\n    asyncio.run(later())\n",
        "    sys.stdout.write(str(main(words=[sys.argv[0], \"b\", -1])))\n",
        "    sys.exit(\n        main(\n            sys.argv[1],\n        )\n    )\n",
        "    main(\"a\" 'b')\n",
        "    main({\"a\": 1, \"b\": sys.argv})\n",
        "    main({1, 2})\n",
        "    main(...)\n",
        "    \"\"\"Starts it.\"\"\"\n    main()\n",
    ];
    let mut starts: Vec<(String, Vec<u32>)> = free
        .iter()
        .map(|body| (format!("{named}{body}"), Vec::new()))
        .collect();
    let others = [
        "if '__main__' == __name__: main()\n",
        "if (__name__ == \"__main__\"):\n    main()\n",
    ];
    starts.extend(others.map(|start| (start.to_owned(), Vec::new())));
    let owed = [
        ("    words = sys.argv\n    main(words)\n", vec![14, 15]),
        ("    main(1 if sys.argv else 2)\n", vec![14]),
        ("    main() or main()\n", vec![14]),
        ("    main(lambda: 1)\n", vec![14]),
        ("    main([one for one in sys.argv])\n", vec![14]),
        ("    main(f\"{sys.argv}\")\n", vec![14]),
        ("    main(*sys.argv)\n", vec![14]),
        ("    if sys.argv:\n        main()\n", vec![14, 15]),
        ("    raise ValueError(main())\n", vec![14]),
        ("    main({**sys.modules})\n", vec![14]),
        ("    main({\"a\": 1 if sys.argv else 2})\n", vec![14]),
        ("    main(\"a\" f\"{sys.argv}\")\n", vec![14]),
        ("    main\n", vec![14]),
        ("    main()\nelse:\n    main()\n", vec![14]),
    ];
    starts.extend(
        owed.into_iter()
            .map(|(body, lines)| (format!("{named}{body}"), lines)),
    );
    let more = [
        (
            "if __name__ == \"__main__\" and sys.argv:\n    main()\n",
            14,
        ),
        ("if __name__ == \"__mp_main__\":\n    main()\n", 14),
        ("if main():\n    main()\n", 14),
    ];
    starts.extend(more.map(|(start, line)| (start.to_owned(), vec![line])));

    let repo = project("py-start", &[])?;
    let mut test = String::from("import asyncio\n");
    for number in 0..starts.len() {
        test.push_str(&format!("\nimport run_{number}\n"));
    }
    test.push_str("\n\ndef test_all() -> None:\n");
    for (number, (start, _)) in starts.iter().enumerate() {
        write(
            &repo.root,
            &format!("run_{number}.py"),
            &format!("{code}{start}"),
        )?;
        test.push_str(&format!(
            "    assert run_{number}.main() == asyncio.run(run_{number}.later())\n"
        ));
    }
    write(&repo.root, "test_run.py", &test)?;
    let said = verify(&repo, 1)?;
    let told: BTreeSet<&str> = said
        .lines()
        .filter_map(|line| line.split_once(" not-covered").map(|(place, _)| place))
        .collect();
    let places = starts.iter().enumerate().flat_map(|(number, (_, lines))| {
        lines
            .iter()
            .map(move |line| format!("run_{number}.py:{line}"))
    });
    let wanted: BTreeSet<String> = places.collect();
    assert_eq!(told, wanted.iter().map(String::as_str).collect(), "{said}");
    Ok(())
}

#[test]
fn a_python_start_that_no_test_loads_is_free_and_the_code_beside_it_is_not() -> Tested {
    let start = "\n\nif __name__ == \"__main__\":\n    main()\n";
    let main = "def main() -> int:\n    return 0\n";
    let repo = project("py-start-alone", &[("run.py", main)])?;
    write(&repo.root, "run.py", &format!("{main}{start}"))?;
    verify(&repo, 0)?;
    let changed = main.replace('0', "1");
    write(&repo.root, "run.py", &format!("{changed}{start}"))?;
    let wanted = "run.py:2 not-covered: no test reaches this line";
    has(&verify(&repo, 1)?, &[wanted]);
    Ok(())
}

#[test]
fn a_file_of_another_language_starts_the_python_tests_that_name_its_path() -> Tested {
    let plain = "from pathlib import Path\n\n\ndef test_kinds() -> None:\n    assert \"a\" in Path(\"../web/src/kinds.ts\").read_text()\n";
    let parted = "from pathlib import Path\n\nROOT = Path(__file__).resolve().parents[2]\n\n\ndef test_kinds() -> None:\n    assert \"a\" in (ROOT / \"web\" / \"src\" / \"kinds.ts\").read_text()\n";
    let own = "from pathlib import Path\n\nHERE = Path(__file__).parent\n\n\ndef test_web() -> None:\n    assert HERE.name != \"web\"\n";
    let manifest = "[project]\nname = \"tool\"\nversion = \"1\"\n";
    for (name, text, code) in [("plain", plain, 1), ("parted", parted, 1), ("own", own, 0)] {
        let files = [
            ("web/package.json", "{\"name\":\"web\"}\n"),
            ("web/src/kinds.ts", "export const kinds = [\"a\"];\n"),
            ("tool/pyproject.toml", manifest),
            ("tool/tests/test_kinds.py", text),
        ];
        let mut repo = project(&format!("py-reads-{name}"), &files)?;
        fs::remove_file(repo.root.join("pyproject.toml"))?;
        fs::remove_file(repo.root.join("money.py"))?;
        fs::remove_file(repo.root.join("test_money.py"))?;
        commit(&mut repo)?;
        write(
            &repo.root,
            "web/src/kinds.ts",
            "export const kinds = [\"b\"];\n",
        )?;
        let said = verify(&repo, code)?;
        let wanted = "tool/tests/test_kinds.py";
        assert_eq!(said.contains(wanted), code == 1, "{name}: {said}");
    }
    Ok(())
}

/// The host reads the plan in a clean checkout, and the packages of the project stand beside the real one alone.
#[test]
fn a_run_of_the_host_proves_a_python_regression_row_with_the_packages_of_the_project() -> Tested {
    let manifest =
        "[project]\nname = \"shop\"\nversion = \"1\"\ndependencies = [\"coverage\", \"pytest\"]\n";
    let wrong = MONEY.replace('+', "-");
    let files = [
        ("pyproject.toml", manifest),
        ("money.py", &wrong),
        (
            "test_money.py",
            "def test_none() -> None:\n    assert True\n",
        ),
    ];
    let plan = "features/add/criteria.json";
    let row = r#"{"schema_version":1,"outcome":"The sum is right","scope":"money","undo":"revert","criteria":[{"id":"sum","text":"Two numbers are added","proof":{"kind":"regression","file":"test_money.py","test":"test_add","fixes":["money.py"],"same_cause":["other"]}}]}"#;
    let mut repo = project("py-host-proof", &files)?;
    let base = repo.base.clone();
    write(&repo.root, plan, row)?;
    write(&repo.root, "test_money.py", TEST)?;
    commit(&mut repo)?;
    write(&repo.root, "money.py", MONEY)?;
    commit(&mut repo)?;
    let head = std::mem::replace(&mut repo.base, base);
    let payload = repo.root.with_file_name("event.json");
    fs::write(&payload, r#"{"repository":{"default_branch":"main"}}"#)?;
    let host = [
        ("GITHUB_ACTIONS", "true"),
        ("GITHUB_EVENT_NAME", "pull_request"),
        ("GITHUB_EVENT_PATH", hard_eng::git::path_text(&payload)?),
        (
            "GITHUB_WORKFLOW_REF",
            "shop/shop/.github/workflows/ci.yml@refs/pull/7/merge",
        ),
        ("GITHUB_RUN_ID", "100"),
        ("GITHUB_RUN_ATTEMPT", "1"),
        ("GITHUB_SHA", &head),
    ];
    let out = repo.run_with_env("verify", &host)?;
    let said = format!("{}{}", text(&out.stdout), text(&out.stderr));
    has(&said, &[&format!("proof: the criteria file {plan} holds")]);
    Ok(())
}

/// The answer of `verify` about the plans needs no test, whatever the language of a row is.
#[test]
fn a_python_regression_row_with_no_stored_run_starts_no_test_more_in_a_verify_here() -> Tested {
    let manifest =
        "[project]\nname = \"shop\"\nversion = \"1\"\ndependencies = [\"coverage\", \"pytest\"]\n";
    let wrong = MONEY.replace('+', "-");
    let files = [
        ("pyproject.toml", manifest),
        ("money.py", &wrong),
        (
            "test_money.py",
            "def test_none() -> None:\n    assert True\n",
        ),
    ];
    let mut repo = project("py-here-proof", &files)?;
    let base = repo.base.clone();
    ws::git(
        &repo.root,
        &["update-ref", "refs/remotes/origin/main", &base],
    )?;
    let marker = repo.root.with_file_name("runs");
    let at = hard_eng::git::path_text(&marker)?;
    let test = format!(
        "from pathlib import Path\n\nfrom money import add\n\n\ndef test_add() -> None:\n    with Path(\"{at}\").open(\"a\") as runs:\n        runs.write(\"x\")\n    assert add(1, 2) == 3\n"
    );
    let row = r#"{"schema_version":1,"outcome":"The sum is right","scope":"money","undo":"revert","criteria":[{"id":"sum","text":"Two numbers are added","proof":{"kind":"regression","file":"test_money.py","test":"test_add","fixes":["money.py"],"same_cause":["other"]}}]}"#;
    write(&repo.root, "features/add/criteria.json", row)?;
    write(&repo.root, "test_money.py", &test)?;
    commit(&mut repo)?;
    write(&repo.root, "money.py", MONEY)?;
    commit(&mut repo)?;
    repo.base = base;
    let said = verify(&repo, 0)?;
    assert!(!said.contains("proof-failed"), "{said}");
    assert_eq!(fs::read_to_string(&marker)?, "x", "{said}");
    Ok(())
}
