use std::error::Error;
use std::fs;
use std::path::Path;

use super::ws::{self, git, repo, text};

type Fine = Result<(), Box<dyn Error>>;

const PYTHON_TEST: &str = "def test_size():\n    assert 1\n";
const NEXT: &str = "This is a [Next.js](https://nextjs.org) project bootstrapped with [`create-next-app`](https://example.test).\n";

/// The findings of `whole` that name something missing, in a project of only these files.
fn missing(name: &str, files: &[(&str, &str)]) -> Result<Vec<String>, Box<dyn Error>> {
    let repo = repo(name, false)?;
    fs::remove_dir_all(repo.root.join("packages"))?;
    for old in ["package.json", "README.md"] {
        if repo.root.join(old).exists() {
            fs::remove_file(repo.root.join(old))?;
        }
    }
    for (file, content) in files {
        let path = repo.root.join(file);
        fs::create_dir_all(path.parent().unwrap_or(Path::new("")))?;
        fs::write(path, content)?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "all"])?;
    let out = ws::program()?
        .args([
            "whole",
            "--records",
            hard_eng::git::path_text(&repo.records)?,
        ])
        .env("XDG_DATA_HOME", &repo.xdg)
        .current_dir(&repo.root)
        .output()?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let is_told = said
        .lines()
        .any(|line| line.starts_with("hard-eng whole: "));
    assert!(is_told, "{said}");
    let found = said.lines().filter(|line| line.contains(" missing "));
    Ok(found
        .filter(|line| !line.starts_with("count: "))
        .map(str::to_owned)
        .collect())
}

#[test]
fn a_readme_that_still_starts_with_the_text_of_a_starter_is_named() -> Fine {
    let found = missing(
        "missing-readme",
        &[
            ("README.md", "# app\n\nA new Flutter project.\n"),
            ("web/package.json", "{}\n"),
            ("web/README.md", NEXT),
            ("admin/pubspec.yaml", "name: admin\n"),
            (
                "admin/readme.md",
                "# React + TypeScript + Vite\n\nThis template provides a minimal setup to get React working in Vite with HMR.\n",
            ),
        ],
    )?;
    assert_eq!(
        found,
        [
            "README.md:3 missing starter-readme",
            "admin/readme.md:3 missing starter-readme",
            "web/README.md:1 missing starter-readme",
        ]
    );
    Ok(())
}

#[test]
fn a_readme_of_the_project_itself_is_not_named() -> Fine {
    let own = format!("# Shop\n\nSells bread.\n\n## Run\n\nbun dev\n\n## Thanks\n\n{NEXT}");
    let found = missing(
        "missing-readme-own",
        &[
            ("README.md", &own),
            ("docs/README.md", NEXT),
            ("web/package.json", "{}\n"),
            (
                "web/README.md",
                "# Web\n\nA new Flutter project. It replaces the old shop.\n",
            ),
            (".agents/skills/one/package.json", "{}\n"),
            (".agents/skills/one/README.md", NEXT),
        ],
    )?;
    assert_eq!(found, [""; 0]);
    Ok(())
}

#[test]
fn a_python_or_shell_test_that_no_command_names_is_told() -> Fine {
    let found = missing(
        "missing-run",
        &[
            ("tests/board/test_board.py", PYTHON_TEST),
            ("tools/server_test.py", "class TestServer:\n    pass\n"),
            ("scripts/test_release.sh", "exit 0\n"),
            ("scripts/login.bats", "exit 0\n"),
            (
                ".github/workflows/ci.yml",
                "on: push\njobs:\n  one:\n    runs-on: ubuntu-latest\n    steps:\n      - run: ./latest_board.sh my_test_board.py\n",
            ),
            (
                "pyproject.toml",
                "[tool.pytest.ini_options]\naddopts = '-q'\n",
            ),
            (
                "README.md",
                "# Board\n\nRun pytest tests/board/test_board.py\n",
            ),
        ],
    )?;
    assert_eq!(
        found,
        [
            "scripts/login.bats missing test-not-run",
            "scripts/test_release.sh missing test-not-run",
            "tests/board/test_board.py missing test-not-run",
            "tools/server_test.py missing test-not-run",
        ]
    );
    Ok(())
}

#[test]
fn a_test_that_a_command_can_run_is_not_named() -> Fine {
    let commands = [
        (
            ".github/workflows/ci.yml",
            "jobs: {a: {steps: [{run: python -m pytest}]}}\n",
        ),
        (
            ".gitlab-ci.yml",
            "test:\n  script: python3 -m unittest discover -s tests\n",
        ),
        ("Makefile", "test:\n\tpython3 tests/test_board.py\n"),
        (
            "package.json",
            "{\"scripts\": {\"test\": \"python3 -m tests.test_board\"}}\n",
        ),
        (
            "scripts/check.sh",
            "for one in tests/test_*.py; do python3 $one; done\n",
        ),
        ("tools/check", "#!/bin/sh\npytest\n"),
        ("noxfile.py", "session.run('pytest')\n"),
        ("tox.ini", "commands = pytest\n"),
        ("pyproject.toml", "[tool.poe.tasks]\ntest = 'pytest'\n"),
        ("tools/all.py", "import test_board\n"),
        (
            ".github/workflows/ci.yml",
            include_str!("../../text/ci.yml"),
        ),
        (
            ".github/workflows/main.yml",
            "run: .he/hard-eng verify --base main\n",
        ),
        (".gitlab-ci.yml", include_str!("../../text/gitlab-ci.yml")),
        (
            "package.json",
            "{\"scripts\": {\"test\": \"sh .he/hard-eng verify --base main\"}}\n",
        ),
        ("ci.yaml", "run: python manage.py test\n"),
        (".mise.toml", "[tasks]\ntest = 'hatch test'\n"),
        ("scripts/unit_test.sh", "#!/bin/sh\npytest\n"),
        ("tools/check.py", "import pytest\npytest.main()\n"),
        (
            "run_tests.py",
            "unittest.defaultTestLoader.discover('tests')\n",
        ),
        ("tasks.py", "c.run('uv run pytest')\n"),
        ("tasks.py", "c.run(\"python manage.py test\")\n"),
        ("tasks.py", "c.run('python -m pytest -q')\n"),
        ("scripts/test.mjs", "spawnSync(\"pytest\", []);\n"),
    ];
    for (at, (file, command)) in commands.into_iter().enumerate() {
        let files = [("tests/test_board.py", PYTHON_TEST), (file, command)];
        let mut found = missing(&format!("missing-run-by-{at}"), &files)?;
        found.retain(|line| line.starts_with("tests/"));
        assert_eq!(found, [""; 0], "{file}");
    }
    // `verify` starts no test in shell.
    let shell = [
        ("tests/test_release.sh", "exit 0\n"),
        ("Makefile", "test:\n\t.he/hard-eng verify\n"),
    ];
    let named = ["tests/test_release.sh missing test-not-run"];
    assert_eq!(missing("missing-run-verify-shell", &shell)?, named);
    let shell = [
        ("tests/test_release.sh", "exit 0\n"),
        (
            "Makefile",
            "test:\n\tfor one in tests/*.sh; do sh $$one; done\n",
        ),
    ];
    assert_eq!(missing("missing-run-shell", &shell)?, [""; 0]);
    Ok(())
}

#[test]
fn a_plain_word_or_a_test_with_the_same_start_of_its_name_starts_no_test() -> Fine {
    let files = [
        ("tests/login.bats", "exit 0\n"),
        ("tests/logout.bats", "exit 0\n"),
        ("src/a.ts", "export const login = 1;\n"),
        ("tests/test_a.sh", "exit 0\n"),
        ("tests/test_a.py", PYTHON_TEST),
        ("tests/one_test.sh", "exit 0\n"),
        (
            "tests/test_shell.py",
            "def test_one():\n    run(['sh', 'tests/one_test.sh'])\n",
        ),
        (
            "Makefile",
            "test:\n\tsh tests/test_a.sh\n\ttests/logout.bats\n\tpython3 tests/test_shell.py\n",
        ),
    ];
    assert_eq!(
        missing("missing-same-name", &files)?,
        [
            "tests/login.bats missing test-not-run",
            "tests/test_a.py missing test-not-run",
        ]
    );
    let files = [
        ("a/test_x.py", PYTHON_TEST),
        ("b/test_x.py", PYTHON_TEST),
        ("c/test_x.py", PYTHON_TEST),
        ("d/login.bats", "exit 0\n"),
        ("d/logout.bats", "exit 0\n"),
        ("run.mjs", "spawnSync(\"d/logout.bats\", []);\n"),
        (
            "Makefile",
            "test:\n\tpython3 -m a.test_x\n\tpython3 -m b.test_x\n",
        ),
    ];
    assert_eq!(
        missing("missing-same-name-module", &files)?,
        [
            "c/test_x.py missing test-not-run",
            "d/login.bats missing test-not-run",
        ]
    );
    Ok(())
}

#[test]
fn a_file_that_holds_no_test_of_the_project_is_not_named() -> Fine {
    let found = missing(
        "missing-no-test",
        &[
            ("tests/test_data.py", "ROWS = [1]\n"),
            ("tests/fixtures/test_old.py", PYTHON_TEST),
            (".hooks/test_hook.py", PYTHON_TEST),
            ("vendor/one/test_one.py", PYTHON_TEST),
            ("src/latest.py", PYTHON_TEST),
        ],
    )?;
    assert_eq!(found, [""; 0]);
    Ok(())
}

#[test]
fn a_word_that_starts_no_test_leaves_the_test_named() -> Fine {
    for (at, (file, text)) in [
        (
            "tests/conftest.py",
            "import pytest\npytest_plugins = ['one']\n",
        ),
        ("setup.py", "setup(tests_require=['pytest'])\n"),
        (
            "tools/make.py",
            "\"\"\"Not for pytest.\"\"\"\n# It doesn't start pytest\nimport pytest\n",
        ),
        ("Makefile", "lint:\n\tshellcheck scripts/*.sh\n"),
        (
            "Makefile",
            "# hard-eng verify\nverify:\n\t.he/hard-eng check\n",
        ),
        (
            "scripts/check.sh",
            ".he/hard-eng \"$COMMAND\"\n.he/hard-eng.lock check\n",
        ),
        ("Makefile", "push:\n\tdocker rmi one:latest*\n"),
        (
            "tests/test_other.py",
            "import test_board\n\ndef test_two():\n    assert 1\n",
        ),
        ("scripts/test_build.sh", "echo test_build\n"),
    ]
    .into_iter()
    .enumerate()
    {
        let files = [("tests/test_board.py", PYTHON_TEST), (file, text)];
        let found = missing(&format!("missing-no-run-{at}"), &files)?;
        let named = |test: &str| found.contains(&format!("{test} missing test-not-run"));
        assert!(named("tests/test_board.py"), "{file}: {found:?}");
        assert_eq!(named(file), file.contains("/test_"), "{file}: {found:?}");
    }
    Ok(())
}
