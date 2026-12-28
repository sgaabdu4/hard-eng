//! `check` on Python, shell scripts and workflow files, with the real pinned programs.

mod command;
mod language_repo;
mod scratch;
mod support;

use language_repo::{Repo, git, has, project, run, said, workflow};
use std::error::Error;
use std::fs;
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const NEAT: &str = "def valid(text: str) -> bool:\n    return bool(text)\n\n\nvalid(\"\")\n";

#[test]
fn an_unformatted_python_file_is_a_finding_and_the_format_command_repairs_it() -> Tested {
    let repo = project("lang-format", &[])?;
    write(
        &repo.root,
        "app.py",
        "def valid(text: str) -> bool:\n    return  bool( text )\n\n\nvalid(\"\")\n",
    )?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["app.py:2 unformatted", "hard-eng format"]);
    has(
        &said(&repo, "format", 0)?,
        &["1 Python files changed (1 files judged)"],
    );
    assert_eq!(fs::read_to_string(repo.root.join("app.py"))?, NEAT);
    said(&repo, "check", 0)?;
    let user = "\nprint(ast, sys)\n";
    write(
        &repo.root,
        "app.py",
        &format!("import sys\nimport ast\n{user}"),
    )?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["app.py:1 I001", "hard-eng format"]);
    said(&repo, "format", 0)?;
    let sorted = format!("import ast\nimport sys\n{user}");
    assert_eq!(fs::read_to_string(repo.root.join("app.py"))?, sorted);
    write(&repo.root, "app.py", "def broken(:\n")?;
    has(&said(&repo, "format", 1)?, &["app.py"]);
    Ok(())
}

#[test]
fn a_python_fault_is_a_finding_with_its_message_and_a_comment_does_not_hide_it() -> Tested {
    let repo = project("lang-lint", &[])?;
    let faults = [
        ("import os\n", "app.py:1 F401"),
        ("import os  # noqa: F401\n", "app.py:1 F401"),
        ("import os  # noqa: F401\n", "app.py:1 switch-off"),
        ("def valid(text):\n    return text\n", "app.py:1 ANN"),
        ("KEYS = [1]\nprint(KEY)\n", "app.py:2 F821"),
        ("def broken(:\n", "app.py:1 "),
        (
            "import subprocess\n\nsubprocess.run(\"ls\", shell=True, check=True)\n",
            "app.py:3 S602",
        ),
        ("X = 1  # type: ignore\n", "app.py:1 switch-off"),
    ];
    for (text, wanted) in faults {
        write(&repo.root, "app.py", text)?;
        has(&said(&repo, "check", 1)?, &[wanted]);
    }
    write(&repo.root, "app.py", "import os\n")?;
    has(&said(&repo, "check", 1)?, &["`os` imported but unused"]);
    write(
        &repo.root,
        "app.py",
        "print(\"# noqa and # type: ignore\")\n",
    )?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn settings_of_the_project_do_not_loosen_the_python_rules() -> Tested {
    let loose = "[tool.ruff]\nexclude = [\"*.py\"]\n[tool.ruff.lint]\nignore = [\"F401\"]\n";
    let repo = project(
        "lang-loose",
        &[
            ("pyproject.toml", loose),
            ("ruff.toml", "exclude = [\"*\"]\n"),
        ],
    )?;
    write(&repo.root, "app.py", "import os\n")?;
    has(&said(&repo, "check", 1)?, &["app.py:1 F401"]);
    Ok(())
}

const MATCH: &str = "def valid(kind: int) -> bool:\n    match kind:\n        case 1:\n            return True\n        case _:\n            return False\n\n\nvalid(1)\n";

#[test]
fn a_file_is_judged_by_the_lowest_python_that_its_nearest_project_names() -> Tested {
    let old = "[project]\nname = \"old\"\nversion = \"1\"\nrequires-python = \">=3.9\"\n";
    let new = old.replace("3.9", "3.12");
    let poetry = "[tool.poetry.dependencies]\npython = \"^3.9\"\n";
    let files = [
        ("old/pyproject.toml", old),
        ("new/pyproject.toml", new.as_str()),
        ("poetry/pyproject.toml", poetry),
        ("pinned/.python-version", "3.9.2\n"),
        ("wrong/pyproject.toml", "[project\n"),
    ];
    let repo = project("lang-version", &files)?;
    write(&repo.root, "new/src/app.py", MATCH)?;
    said(&repo, "check", 0)?;
    for folder in ["old", "poetry", "pinned"] {
        let file = format!("{folder}/app.py");
        write(&repo.root, &file, MATCH)?;
        has(&said(&repo, "check", 1)?, &[&format!("{file}:2 ")]);
        fs::remove_file(repo.root.join(&file))?;
    }
    write(&repo.root, "wrong/app.py", NEAT)?;
    has(
        &said(&repo, "check", 1)?,
        &["wrong/pyproject.toml is not TOML"],
    );
    Ok(())
}

const UNQUOTED: &str = "#!/bin/sh\nrm $1\n";

#[test]
fn a_shell_fault_is_a_finding_in_a_script_with_and_without_an_ending() -> Tested {
    let repo = project("lang-shell", &[(".shellcheckrc", "shell=sh\n")])?;
    for file in ["run.sh", "tools/run"] {
        write(&repo.root, file, UNQUOTED)?;
        has(&said(&repo, "check", 1)?, &[&format!("{file}:2 SC2086")]);
        let hidden = "#!/bin/sh\n# shellcheck disable=SC2086\nrm $1\n";
        write(&repo.root, file, hidden)?;
        has(
            &said(&repo, "check", 1)?,
            &[&format!("{file}:2 switch-off")],
        );
        write(&repo.root, file, "#!/bin/sh\nrm \"$1\"\n")?;
        said(&repo, "check", 0)?;
    }
    write(&repo.root, "notes", "rm $1\n")?;
    write(&repo.root, "run.zsh", "#!/bin/zsh\nrm $1\n")?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn a_stylesheet_with_a_syntax_error_is_a_finding_and_words_of_a_tool_and_another_format_pass()
-> Tested {
    const OLD: &str = ".old {\n  color red;\n}\n";
    let repo = project("lang-styles", &[("old.css", OLD)])?;
    write(
        &repo.root,
        "web/theme.css",
        "@import \"tailwindcss\";\n@theme { --color-brand: #123456 }\n@utility tab-4 { tab-size: 4 }\n.a{@apply p-4 hover:bg-red-500/50;margin:--spacing(4)}\n",
    )?;
    write(
        &repo.root,
        "web/mix.scss",
        "$gap: 4px;\n// note\n.a { @include m($gap...); &:hover { gap: $gap } }\n",
    )?;
    write(
        &repo.root,
        "web/mix.less",
        "@gap: 4px;\n.b() { gap: @gap }\n.a { .b(); }\n",
    )?;
    write(
        &repo.root,
        "old.css",
        &format!("{OLD}.new {{\n  gap: 0;\n}}\n"),
    )?;
    has(
        &said(&repo, "check", 0)?,
        &["styles: 1 old finding", "old.css:2 syntax"],
    );
    for (file, text, told) in [
        ("web/open one.css", ".a {\n  color: red;\n", ":1 syntax"),
        ("web/more.scss", ".a {\n  gap: 0;\n}\n}\n", ":4 syntax"),
        ("web/colon.less", ".a {\n  gap 0;\n}\n", ":2 syntax"),
    ] {
        write(&repo.root, file, text)?;
        has(
            &said(&repo, "check", 1)?,
            &[&format!("{file}{told}"), "(styles)"],
        );
        fs::remove_file(repo.root.join(file))?;
    }
    Ok(())
}

const PINNED: &str = "de0fac2e4500dabe0009e67214ff5f5447ce83dd";

#[test]
fn a_workflow_fault_is_a_finding_of_the_program_that_knows_it() -> Tested {
    let repo = project("lang-workflow", &[])?;
    let file = ".github/workflows/tests.yml";
    let good = workflow("run: echo hello", "ubuntu-latest");
    write(&repo.root, file, &good)?;
    said(&repo, "check", 0)?;
    let faults = [
        ("run: echo ${{ matrix.none }}", "tests.yml:14 expression"),
        ("run: rm $HOME/$1", "tests.yml:14 shellcheck"),
        ("uses: actions/checkout@v4", "tests.yml:14 unpinned-uses"),
        (
            "run: echo ${{ github.event.issue.title }}",
            "template-injection",
        ),
        ("runs: echo", "tests.yml:14 syntax-check"),
    ];
    for (step, wanted) in faults {
        write(&repo.root, file, &workflow(step, "ubuntu-latest"))?;
        has(&said(&repo, "check", 1)?, &[wanted]);
    }
    let kept = format!(
        "uses: actions/checkout@{PINNED} # v6.0.2\n        with:\n          persist-credentials: false"
    );
    write(&repo.root, file, &workflow(&kept, "ubuntu-latest"))?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn the_files_that_install_writes_for_a_pinned_program_have_no_finding() -> Tested {
    let digest = hard_eng::tools::sha256_hex(&fs::read(env!("CARGO_BIN_EXE_hard-eng"))?);
    let line = |name| format!("{name} {digest} {digest} https://example.invalid/{name}.gz\n");
    let lock = [
        "hard-eng-lock 1\n".into(),
        line("darwin-arm64"),
        line("linux-x64"),
    ]
    .concat();
    let map = "{ \"schema_version\": 1, \"base_branch\": \"main\" }\n";
    let files = [(".he/hard-eng.lock", lock.as_str()), ("hard-eng.json", map)];
    let repo = project("lang-pinned", &files)?;
    git(&repo.root, &["config", "core.hooksPath", ".githooks"])?;
    let out = command::program()?
        .arg("install")
        .current_dir(&repo.root)
        .output()?;
    assert!(out.status.success(), "{out:?}");
    for name in [
        ".githooks/pre-push",
        ".he/fetch.sh",
        ".github/workflows/ci.yml",
    ] {
        assert!(repo.root.join(name).exists(), "{name}: {out:?}");
    }
    has(
        &said(&repo, "check", 0)?,
        &["5 passed here, 0 failed, 0 owed"],
    );
    Ok(())
}

#[test]
fn an_action_is_judged_and_a_workflow_that_breaks_with_it_too() -> Tested {
    let action = |input: &str| {
        format!(
            "name: greet\ndescription: Greets\ninputs:\n  {input}:\n    description: Who\n    required: true\nruns:\n  using: composite\n  steps:\n    - run: echo hello\n      shell: bash\n"
        )
    };
    let calls = workflow(
        "uses: ./.github/actions/greet\n        with:\n          who: you",
        "ubuntu-latest",
    );
    let before = action("who");
    let files = [
        (".github/actions/greet/action.yml", before.as_str()),
        (".github/workflows/tests.yml", calls.as_str()),
    ];
    let repo = project("lang-action", &files)?;
    let file = ".github/actions/greet/action.yml";
    write(&repo.root, file, &action("name"))?;
    has(&said(&repo, "check", 1)?, &["tests.yml:16 action"]);
    write(
        &repo.root,
        file,
        &before.replace("echo hello", "echo ${{ inputs.who }}"),
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["action.yml:10 template-injection"],
    );
    write(&repo.root, file, &before.replace("hello", "hi"))?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn a_runner_of_the_project_needs_its_label_in_the_settings_and_they_hide_nothing_else() -> Tested {
    let repo = project("lang-runner", &[])?;
    let file = ".github/workflows/tests.yml";
    let known = "[self-hosted, linux]";
    write(&repo.root, file, &workflow("run: echo hello", known))?;
    said(&repo, "check", 0)?;
    let title = "run: echo ${{ github.event.pull_request.title }}";
    write(&repo.root, file, &workflow(title, known))?;
    has(
        &said(&repo, "check", 1)?,
        &["tests.yml:14 template-injection"],
    );
    write(&repo.root, file, &workflow("run: echo hello", "my-box"))?;
    has(&said(&repo, "check", 1)?, &["tests.yml:10 runner-label"]);
    let settings = "self-hosted-runner:\n  labels:\n    - my-box\npaths:\n  .github/workflows/**/*.yml:\n    ignore:\n      - .*\n";
    write(&repo.root, ".github/actionlint.yaml", settings)?;
    said(&repo, "check", 0)?;
    write(&repo.root, file, &workflow("run: rm $HOME/$1", "my-box"))?;
    has(&said(&repo, "check", 1)?, &["tests.yml:14 shellcheck"]);
    Ok(())
}

#[test]
fn a_tool_that_is_not_installed_is_owed_with_the_command_that_installs_it() -> Tested {
    let repo = project("lang-missing", &[])?;
    write(&repo.root, "app.py", NEAT)?;
    said(&repo, "check", 0)?;
    fs::remove_dir_all(repo.data.join("hard-eng/tools/ruff"))?;
    has(
        &said(&repo, "check", 1)?,
        &[
            "py-format (no-tool)",
            "py-lint (no-tool)",
            "py-whole (no-tool) run hard-eng tools install ruff",
        ],
    );
    Ok(())
}

#[test]
fn a_script_that_gradle_or_maven_writes_is_named_and_an_own_script_beside_it_is_judged() -> Tested {
    let repo = project("lang-written", &[])?;
    let rest =
        "\n\n# This is normally unused\n# shellcheck disable=SC2034\nAPP_BASE_NAME=${0##*/}\n";
    let script = |line: &str| format!("#!/bin/sh\n\n#\n# Copyright\n#\n{line}{rest}");
    let new = "#   Gradle start up script for POSIX generated by Gradle.";
    let old = "##  Gradle start up script for UN*X";
    let maven = "# Apache Maven Wrapper startup batch script, version 3.3.2";
    write(&repo.root, "android/gradlew", &script(new))?;
    write(&repo.root, "gradlew", &script(old))?;
    write(&repo.root, "mvnw", &script(maven))?;
    has(
        &said(&repo, "check", 0)?,
        &["shell: 3 files not judged, written by a tool: android/gradlew, gradlew, mvnw"],
    );
    for (file, text) in [
        ("run.sh", script(new)),
        ("gradlew", script("# Starts Gradle")),
        ("mvnw", format!("#!/bin/sh\nset -e\n{maven}{rest}")),
    ] {
        write(&repo.root, file, &text)?;
        has(&said(&repo, "check", 1)?, &[&format!("{file}:"), "(shell)"]);
        fs::remove_file(repo.root.join(file))?;
    }
    Ok(())
}

#[test]
fn files_of_an_agent_pack_and_generated_files_are_named_and_not_judged() -> Tested {
    let repo = project("lang-left", &[])?;
    write(&repo.root, ".hooks/own.py", "import os\n")?;
    write(&repo.root, ".claude/skills/a/run.sh", UNQUOTED)?;
    write(&repo.root, ".codex/skills/a/own.py", "import os\n")?;
    write(&repo.root, "docs/.agents/skills/a/own.py", "import os\n")?;
    write(
        &repo.root,
        "api_pb2.py",
        "# Generated by the protocol buffer compiler.  DO NOT EDIT!\nimport os\n",
    )?;
    let heard = said(&repo, "check", 0)?;
    has(
        &heard,
        &["1 file not judged, written by a tool: api_pb2.py"],
    );
    write(&repo.root, "app.py", "import os\n")?;
    has(
        &said(&repo, "check", 1)?,
        &[
            "app.py:1 F401",
            "in a folder of an agent pack: .codex/skills/a/own.py, .hooks/own.py, docs/.agents/skills/a/own.py",
        ],
    );
    Ok(())
}

const TYPED: &str = "def double(size: int) -> int:\n    return size * 2\n";

#[test]
fn a_type_fault_of_python_is_a_finding_in_each_file_that_the_change_breaks() -> Tested {
    let user = "from shop.sizes import double\n\nWIDE: int = double(4)\n";
    let files = [
        ("src/shop/__init__.py", ""),
        ("src/shop/sizes.py", TYPED),
        ("src/shop/user.py", user),
        (
            ".tools/run.py",
            "from shop.sizes import double\n\nprint(double(2))\n",
        ),
    ];
    let repo = project("types-python", &files)?;
    write(&repo.root, "src/shop/sizes.py", &TYPED.replace("2", "3"))?;
    let heard = said(&repo, "check", 0)?;
    has(
        &heard,
        &["not judged by tests: Python, 1 changed file, first src/shop/sizes.py"],
    );
    let other = "def double(size: str) -> str:\n    return size * 2\n";
    write(&repo.root, "src/shop/sizes.py", other)?;
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &[
            "src/shop/user.py:3 bad-assignment",
            ".tools/run.py:3 bad-argument-type",
            "(py-types)",
        ],
    );
    fs::remove_file(repo.root.join("src/shop/sizes.py"))?;
    has(
        &said(&repo, "check", 1)?,
        &["src/shop/user.py:1 missing-import"],
    );
    Ok(())
}

#[test]
fn an_old_type_fault_in_a_file_that_the_change_does_not_touch_stops_nothing_and_a_new_one_does()
-> Tested {
    let old = "from shop.sizes import double\n\nWIDE: str = double(4)\nLONG: int = double(5)\n";
    let files = [
        (
            "pyproject.toml",
            "[project]\nname = \"shop\"\nversion = \"1\"\n",
        ),
        ("src/shop/__init__.py", ""),
        ("src/shop/sizes.py", TYPED),
        ("src/shop/old.py", old),
    ];
    let repo = project("types-python-old", &files)?;
    write(&repo.root, "src/shop/sizes.py", &TYPED.replace("2", "3"))?;
    let note =
        "py-types: 1 old fault in files that the change does not touch, left out: src/shop/old.py";
    has(&said(&repo, "check", 0)?, &["0 failed", note]);
    let other = "def double(size: int) -> bytes:\n    return bytes(size)\n";
    write(&repo.root, "src/shop/sizes.py", other)?;
    let new = [
        "src/shop/old.py:3 bad-assignment",
        "src/shop/old.py:4 bad-assignment",
    ];
    has(&said(&repo, "check", 1)?, &new);
    write(&repo.root, "src/shop/sizes.py", TYPED)?;
    write(&repo.root, "src/shop/old.py", &format!("{old}\nprint(1)\n"))?;
    let note =
        "1 old finding on lines that this change does not touch, left out: src/shop/old.py:3";
    has(&said(&repo, "check", 0)?, &[note]);
    write(&repo.root, "src/shop/old.py", old)?;
    write(&repo.root, "src/shop/new.py", "print(1)\n")?;
    // No list pins a release, because a new package asks for the list of known faults.
    let list = |place: &str, text: &str| -> Tested {
        write(&repo.root, place, text)?;
        has(&said(&repo, "check", 0)?, &["1 old fault in files"]);
        Ok(fs::remove_file(repo.root.join(place))?)
    };
    for (place, text) in [
        ("pyproject.toml", ""),
        ("requirements/prod.txt", "paint>=2\n"),
        ("constraints.txt", "paint==2\n"),
        ("Pipfile.lock", "{\"default\": {}}\n"),
        ("pdm.lock", "[metadata]\nlock_version = \"4.5\"\n"),
        ("setup.cfg", "paint==2\n"),
    ] {
        if place == "pyproject.toml" {
            let newer = "[project]\nname = \"shop\"\nversion = \"2\"\n";
            write(&repo.root, place, newer)?;
            has(&said(&repo, "check", 0)?, &["1 old fault in files"]);
            git(&repo.root, &["checkout", "-q", "--", place])?;
        } else {
            list(place, text)?;
        }
    }
    Ok(())
}

#[test]
fn a_deleted_link_to_a_module_is_a_new_fault_in_each_file_that_imports_it() -> Tested {
    let mut repo = project("types-python-link", &[("lib/common.py", TYPED)])?;
    let old = "from common import double\n\nWIDE: int = double(4)\n";
    write(&repo.root, "old.py", old)?;
    std::os::unix::fs::symlink("lib/common.py", repo.root.join("common.py"))?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "link"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    fs::remove_file(repo.root.join("common.py"))?;
    write(&repo.root, "new.py", "SIZE: int = 1\n")?;
    has(&said(&repo, "check", 1)?, &["old.py:1 missing-import"]);
    Ok(())
}

#[test]
fn a_deleted_compiled_module_is_a_new_fault_in_each_file_that_imports_it() -> Tested {
    let user = "import fast\n\nprint(fast)\n";
    let repo = project("types-compiled", &[("fast.pyx", ""), ("user.py", user)])?;
    write(&repo.root, "app.py", "print(1)\n")?;
    said(&repo, "check", 0)?;
    fs::remove_file(repo.root.join("fast.pyx"))?;
    has(&said(&repo, "check", 1)?, &["user.py:1 missing-import"]);
    Ok(())
}

#[test]
fn neither_a_comment_nor_a_setting_of_the_project_hides_a_type_fault() -> Tested {
    let loose = "[tool.pyrefly]\npreset = \"off\"\nproject-excludes = [\"**\"]\n[tool.pyrefly.errors]\nbad-assignment = false\n";
    let files = [
        ("pyproject.toml", loose),
        ("old.py", "SIZE: int = \"\"  # type: ignore\n"),
    ];
    let repo = project("types-loose", &files)?;
    write(
        &repo.root,
        "old.py",
        "SIZE: int = \"\"  # type: ignore\nLAST = 1\n",
    )?;
    write(&repo.root, "app.py", "A: int = \"\"  # pyrefly: ignore\n")?;
    has(
        &said(&repo, "check", 1)?,
        &["app.py:1 bad-assignment", "old.py:1 bad-assignment"],
    );
    Ok(())
}

fn install(repo: &Repo, folder: &str) -> Tested {
    let environment = format!("{folder}.venv");
    write(
        &repo.root,
        &format!("{environment}/pyvenv.cfg"),
        "version_info = 3.12\n",
    )?;
    let packages = format!("{environment}/lib/python3.12/site-packages");
    write(
        &repo.root,
        &format!("{packages}/paint/__init__.py"),
        "def mix(one: int) -> int: ...\n",
    )?;
    write(&repo.root, &format!("{packages}/paint/py.typed"), "")
}

#[test]
fn the_installed_packages_give_the_types_and_a_project_without_them_gets_no_pass() -> Tested {
    let files = [
        (".gitignore", ".venv\n"),
        (
            "pyproject.toml",
            "[project]\nname = \"a\"\nversion = \"1\"\ndependencies = [\"paint\"]\n",
        ),
        ("uv.lock", "version = 1\n"),
    ];
    let repo = project("types-installed", &files)?;
    write(
        &repo.root,
        "app.py",
        "from paint import mix\n\nprint(mix(1))\n",
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["the Python packages of . are not installed. Next step: run uv sync"],
    );
    install(&repo, "")?;
    said(&repo, "check", 0)?;
    write(
        &repo.root,
        "app.py",
        "from paint import mix\n\nprint(mix(\"red\"))\n",
    )?;
    has(&said(&repo, "check", 1)?, &["app.py:3 bad-argument-type"]);
    Ok(())
}

#[test]
fn an_installed_git_dependency_is_judged_with_its_source_gone_and_nothing_fetches_it() -> Tested {
    // Stands for the host of the source, which gives no repository and counts who asks.
    let host = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}/paint.git", host.local_addr()?);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    thread::spawn(move || {
        for _ in host.incoming() {
            count.fetch_add(1, Ordering::SeqCst);
        }
    });
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let manifest = format!(
        "[project]\nname = \"a\"\nversion = \"1\"\ndependencies = [\"paint\"]\n\n[tool.uv.sources]\npaint = {{ git = \"{url}\" }}\n"
    );
    let lock = format!(
        "version = 1\n\n[[package]]\nname = \"a\"\nversion = \"1\"\nsource = {{ virtual = \".\" }}\ndependencies = [{{ name = \"paint\" }}]\n\n[[package]]\nname = \"paint\"\nversion = \"1.0.0\"\nsource = {{ git = \"{url}#{commit}\" }}\n"
    );
    let files = [
        (".gitignore", ".venv\n"),
        ("pyproject.toml", manifest.as_str()),
        ("uv.lock", lock.as_str()),
    ];
    let repo = project("types-git-source", &files)?;
    install(&repo, "")?;
    write(
        &repo.root,
        "app.py",
        "from paint import mix\n\nprint(mix(1))\n",
    )?;
    said(&repo, "check", 0)?;
    write(
        &repo.root,
        "app.py",
        "from paint import mix\n\nprint(mix(\"red\"))\n",
    )?;
    has(&said(&repo, "check", 1)?, &["app.py:3 bad-argument-type"]);
    assert_eq!(asked.load(Ordering::SeqCst), 0, "the source was asked");
    Ok(())
}

#[test]
fn a_change_in_one_member_of_a_workspace_is_judged_in_the_others() -> Tested {
    let member = |name: &str| format!("[project]\nname = \"{name}\"\nversion = \"1\"\n");
    let (one, two) = (member("one"), member("two"));
    let files = [
        (".gitignore", ".venv\n"),
        (
            "pyproject.toml",
            "[tool.uv.workspace]\nmembers = [\"libs/*\"]\n",
        ),
        ("uv.lock", "version = 1\n"),
        ("libs/one/pyproject.toml", one.as_str()),
        ("libs/one/src/one/__init__.py", TYPED),
        ("libs/two/pyproject.toml", two.as_str()),
        (
            "libs/two/src/two/__init__.py",
            "from one import double\n\nWIDE: int = double(4)\n",
        ),
    ];
    let repo = project("types-workspace", &files)?;
    install(&repo, "")?;
    let link = repo.root.join("libs/one/src");
    let link = hard_eng::git::path_text(&link)?;
    write(
        &repo.root,
        ".venv/lib/python3.12/site-packages/_one.pth",
        &format!("{link}\n"),
    )?;
    let file = "libs/one/src/one/__init__.py";
    write(&repo.root, file, &TYPED.replace("2", "3"))?;
    said(&repo, "check", 0)?;
    write(
        &repo.root,
        file,
        "def double(size: str) -> str:\n    return size * 2\n",
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["libs/two/src/two/__init__.py:3 bad-argument-type"],
    );
    Ok(())
}

#[test]
fn the_types_are_those_of_the_lowest_python_of_the_project() -> Tested {
    let settings = |version: &str| {
        format!("[project]\nname = \"a\"\nversion = \"1\"\nrequires-python = \"{version}\"\n")
    };
    let repo = project(
        "types-version",
        &[("pyproject.toml", &settings(">=3.11,<4"))],
    )?;
    write(
        &repo.root,
        "app.py",
        "from typing import override\n\nprint(override)\n",
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["app.py:1 missing-module-attribute"],
    );
    write(&repo.root, "pyproject.toml", &settings("==3.12.*"))?;
    said(&repo, "check", 0)?;
    for old in ["2.7", ">=2.7,<3", "new"] {
        write(&repo.root, "pyproject.toml", &settings(old))?;
        has(&said(&repo, "check", 1)?, &["names no version of Python 3"]);
    }
    Ok(())
}

#[test]
fn each_usual_text_of_a_version_gives_an_answer() -> Tested {
    let project_line = |version: &str| format!("[project]\nrequires-python = \"{version}\"\n");
    let poetry = |version: &str| format!("[tool.poetry.dependencies]\npython = \"{version}\"\n");
    let repo = project("types-texts", &[])?;
    write(&repo.root, "app.py", MATCH)?;
    // `match` came with 3.10, so a lower version is a finding of the format and the lint job.
    let old = [
        project_line(">=3"),
        project_line("==3.*"),
        project_line(">=2.7"),
        project_line(">=2.7, !=3.0.*, !=3.1.*"),
        poetry("^3.9 || ^3.11"),
        poetry("~2.7 || ^3.6"),
        poetry(">=3.8 <4.0"),
    ];
    for text in old {
        write(&repo.root, "pyproject.toml", &text)?;
        let heard = said(&repo, "check", 1)?;
        has(&heard, &["app.py:2 "]);
        assert!(!heard.contains("cannot be trusted"), "{text}: {heard}");
    }
    let new = [
        project_line("<4"),
        project_line(">=3.99"),
        poetry("*"),
        poetry("^3.11 || ^3.12"),
        poetry(">=3.8,>=3.10"),
    ];
    for text in new {
        write(&repo.root, "pyproject.toml", &text)?;
        said(&repo, "check", 0)?;
    }
    Ok(())
}

#[test]
fn a_started_script_finds_what_its_own_folder_holds_and_a_package_does_not() -> Tested {
    let helper = "def size() -> int:\n    return 1\n";
    let files = [
        ("scripts/helper.py", helper),
        ("backend/app/__init__.py", ""),
        ("backend/app/core.py", helper),
    ];
    let repo = project("types-started", &files)?;
    let run = "from helper import size\n\nprint(size())\n";
    let manage = "from app.core import size\n\nprint(size())\n";
    write(&repo.root, "scripts/run.py", run)?;
    write(&repo.root, "backend/manage.py", manage)?;
    write(&repo.root, "backend/app/views.py", manage)?;
    said(&repo, "check", 0)?;
    let wrong = "from helper import size\n\nWIDE: str = size()\n";
    write(&repo.root, "scripts/run.py", wrong)?;
    has(
        &said(&repo, "check", 1)?,
        &["scripts/run.py:3 bad-assignment"],
    );
    write(
        &repo.root,
        "scripts/run.py",
        "import nowhere\n\nprint(nowhere)\n",
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["scripts/run.py:1 missing-import"],
    );
    write(&repo.root, "scripts/run.py", run)?;
    write(
        &repo.root,
        "backend/app/views.py",
        "from core import size\n\nprint(size())\n",
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["backend/app/views.py:1 missing-import"],
    );
    Ok(())
}

#[test]
fn a_file_with_settings_of_a_tool_only_makes_no_project_of_its_folder() -> Tested {
    let files = [
        (
            "pyproject.toml",
            "[project]\nname = \"a\"\nrequires-python = \">=3.9\"\n",
        ),
        ("pkg/__init__.py", ""),
        ("pkg/sizes.py", TYPED),
        ("tests/pyproject.toml", "[tool.black]\nline-length = 90\n"),
    ];
    let repo = project("types-tool-only", &files)?;
    let user = "from pkg.sizes import double\n\nprint(double(2))\n";
    write(&repo.root, "tests/use.py", user)?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn listed_packages_that_are_not_installed_are_told_without_a_lock_file_too() -> Tested {
    let listed = "[project]\nname = \"a\"\nversion = \"1\"\ndependencies = [\"paint\"]\n";
    let files = [(".gitignore", ".venv\n"), ("pyproject.toml", listed)];
    let repo = project("types-listed", &files)?;
    let user = "from paint import mix\n\nprint(mix(1))\n";
    write(&repo.root, "app.py", user)?;
    has(
        &said(&repo, "check", 1)?,
        &["not installed. Next step: run python3 -m venv .venv"],
    );
    install(&repo, "")?;
    said(&repo, "check", 0)?;
    // An editable install names the folder from its own place.
    write(&repo.root, "libs/own.py", TYPED)?;
    write(
        &repo.root,
        "app.py",
        "from own import double\n\nprint(double(2))\n",
    )?;
    has(&said(&repo, "check", 1)?, &["app.py:1 missing-import"]);
    let list = ".venv/lib/python3.12/site-packages/_own.pth";
    write(&repo.root, list, "../../../../libs\n")?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn only_whole_words_of_a_comment_switch_a_check_off() -> Tested {
    let repo = project("lang-words", &[])?;
    let plain = [
        "No seconds are shown here.",
        "no secrets in here",
        "nosecond",
        "type: ignored values are left out",
        "pragma: no covers",
    ];
    for words in plain {
        write(&repo.root, "app.py", &format!("print(1)  # {words}\n"))?;
        said(&repo, "check", 0)?;
    }
    let marks = [
        "nosec",
        "nosec B101",
        "nosecB101",
        "nosec: B101",
        "NOSEC",
        "noqa",
        "noqa:F401",
        "type:ignore[misc]",
        "a reason # type: ignore",
        "pylint: disable=all",
        "pylint: skip-file",
        "pragma: no cover",
        "pragma no cover",
        "isort: off",
        "isort: skip_file",
        "fmt: off",
        "fmt:skip",
    ];
    for words in marks {
        write(&repo.root, "app.py", &format!("print(1)  # {words}\n"))?;
        let heard = said(&repo, "check", 1)?;
        assert!(heard.contains("app.py:1 switch-off"), "{words}: {heard}");
    }
    Ok(())
}

#[test]
fn a_shell_switch_off_is_seen_behind_another_word_and_inside_a_workflow_step() -> Tested {
    let old = workflow(
        "run: |\n          # shellcheck disable=SC2086\n          echo $HOME/$OLD",
        "ubuntu-latest",
    );
    let files = [(".github/workflows/old.yml", old.as_str())];
    let repo = project("lang-shell-words", &files)?;
    let hidden = [
        "shell=bash disable=SC2086",
        "disable=all",
        "extended-analysis=false",
        "source=/dev/null  disable=SC2086",
    ];
    for words in hidden {
        let line = format!("# shellcheck {words}");
        write(
            &repo.root,
            "run.sh",
            &format!("#!/bin/bash\n{line}\necho hello\n"),
        )?;
        let heard = said(&repo, "check", 1)?;
        assert!(heard.contains("run.sh:2 switch-off"), "{words}: {heard}");
        fs::remove_file(repo.root.join("run.sh"))?;
        let step = format!("run: |\n          {line}\n          echo hello");
        let file = ".github/workflows/tests.yml";
        write(&repo.root, file, &workflow(&step, "ubuntu-latest"))?;
        let heard = said(&repo, "check", 1)?;
        assert!(
            heard.contains("tests.yml:15 switch-off"),
            "{words}: {heard}"
        );
        assert!(!heard.contains("old.yml"), "{heard}");
        fs::remove_file(repo.root.join(file))?;
    }
    let plain = "#!/bin/bash\n# shellcheck shell=bash\n# the disable= of shellcheck is not used\necho hello\n";
    write(&repo.root, "run.sh", plain)?;
    said(&repo, "check", 0)?;
    Ok(())
}

const SERVER: &str = "import express from \"express\";\n\nexport const app = express();\napp.get(\"/go\", (request, response) => {\n  response.redirect(request.query.to);\n});\n";
const FLASK: &str = "from flask import Flask, request\n\napp = Flask(__name__)\n\n\n@app.route(\"/go\")\ndef go() -> str:\n    name = request.args[\"name\"]\n    return \"<b>\" + name + \"</b>\"\n";

#[test]
fn input_that_reaches_a_risky_place_is_a_finding_and_nothing_in_the_project_hides_it() -> Tested {
    let repo = project("lang-risky", &[])?;
    write(&repo.root, "app.py", FLASK)?;
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &[
            "app.py:9 python.flask.security.injection.raw-html-format",
            "(risky-code)",
        ],
    );
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &["app.py:9 python.flask.security.injection.raw-html-format"],
    );
    fs::remove_file(repo.root.join("app.py"))?;
    let wanted = "server/[id]/a b.ts:5 javascript.express.security.audit.express-open-redirect";
    write(&repo.root, "server/[id]/a b.ts", SERVER)?;
    has(&said(&repo, "check", 1)?, &[wanted]);
    for (file, text) in [
        (".semgrepignore", "server/\n*.ts\n"),
        (".opengrepignore", "server/\n*.ts\n"),
        (".semgrep.yml", "rules: []\n"),
    ] {
        write(&repo.root, file, text)?;
        has(&said(&repo, "check", 1)?, &[wanted]);
        fs::remove_file(repo.root.join(file))?;
    }
    let hidden = SERVER.replace("query.to);", "query.to); // nosemgrep");
    write(&repo.root, "server/[id]/a b.ts", &hidden)?;
    has(&said(&repo, "check", 1)?, &[wanted]);
    let safe = SERVER.replace("request.query.to", "\"/home\"");
    write(&repo.root, "server/[id]/a b.ts", &safe)?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn a_header_of_a_tool_hides_no_risky_code_and_a_header_on_old_code_hides_nothing() -> Tested {
    let own = "import os\n\n\ndef first(names: list[str]) -> str:\n    return names[0]\n";
    let repo = project("lang-claimed", &[("old.py", own)])?;
    for mark in ["# @generated", "# @generated by a tool"] {
        write(&repo.root, "app.py", &format!("{mark}\n{FLASK}"))?;
        has(
            &said(&repo, "check", 1)?,
            &["app.py:10 python.flask.security.injection.raw-html-format"],
        );
    }
    fs::remove_file(repo.root.join("app.py"))?;
    let claimed = format!("# @generated by a tool\nimport json\n{own}");
    write(&repo.root, "old.py", &claimed)?;
    has(&said(&repo, "check", 1)?, &["old.py:2 F401"]);
    fs::remove_file(repo.root.join("old.py"))?;
    write(&repo.root, "bare.py", "# @generated\nimport json\n")?;
    has(&said(&repo, "check", 1)?, &["bare.py:2 F401"]);
    fs::remove_file(repo.root.join("bare.py"))?;
    write(
        &repo.root,
        "made.py",
        "# @generated by a tool\nimport json\n",
    )?;
    let line = "written by a tool: made.py";
    let heard = said(&repo, "check", 0)?;
    has(&heard, &[line]);
    Ok(())
}

#[test]
fn a_test_can_hold_risky_code_and_code_that_the_scanner_cannot_read_is_named() -> Tested {
    let repo = project("lang-risky-part", &[])?;
    write(&repo.root, "tests/helper.py", FLASK)?;
    let heard = said(&repo, "check", 1)?;
    assert!(!heard.contains("raw-html-format"), "{heard}");
    fs::remove_dir_all(repo.root.join("tests"))?;
    let newer = "from collections.abc import Iterator\n\n\ndef pairs(rest: list[int]) -> Iterator[tuple[int, ...]]:\n    yield 1, *rest\n\n\npairs([])\n";
    write(&repo.root, "app.py", newer)?;
    has(
        &said(&repo, "check", 0)?,
        &["risky-code: opengrep could not read the code at app.py:5\n"],
    );
    let pickled =
        "import pickle\n\n\ndef load(data: bytes) -> object:\n    return pickle.loads(data)\n";
    write(&repo.root, "load.py", pickled)?;
    let heard = run(&repo, "check")?.stdout;
    let heard = String::from_utf8(heard)?;
    assert!(!heard.contains("avoid-pickle"), "{heard}");
    fs::remove_file(repo.root.join("load.py"))?;
    write(&repo.root, "app.py", &format!("{newer}\n\n{FLASK}"))?;
    has(
        &said(&repo, "check", 1)?,
        &["app.py:19 python.flask.security.injection.raw-html-format"],
    );
    Ok(())
}

#[test]
fn a_file_that_the_scanner_knows_is_not_read_again_and_one_with_a_change_is() -> Tested {
    let repo = project("lang-risky-stored", &[])?;
    write(&repo.root, "server.ts", SERVER)?;
    write(&repo.root, "copy.ts", SERVER)?;
    let wanted = [
        "copy.ts:5 javascript.express.security.audit.express-open-redirect",
        "server.ts:5 javascript.express.security.audit.express-open-redirect",
    ];
    has(&said(&repo, "check", 1)?, &wanted);
    let tool = repo.data.join("hard-eng/tools/opengrep");
    let away = repo.data.join("away");
    fs::rename(&tool, &away)?;
    has(&said(&repo, "check", 1)?, &wanted);
    write(&repo.root, "copy.ts", &format!("\n{SERVER}"))?;
    let missing = "risky-code (no-tool) run hard-eng tools install opengrep";
    has(&said(&repo, "check", 1)?, &[missing]);
    fs::rename(&away, &tool)?;
    let moved = [
        "copy.ts:6 javascript.express.security.audit.express-open-redirect",
        wanted[1],
    ];
    has(&said(&repo, "check", 1)?, &moved);
    Ok(())
}

#[test]
fn rules_of_one_name_all_run_and_another_file_of_the_change_takes_none_away() -> Tested {
    let repo = project("lang-risky-names", &[])?;
    let page = "import express, { type Request, type Response } from \"express\";\n\nconst app = express();\napp.get(\"/\", (request: Request, response: Response) => {\n  response.send(\"<b>\" + request.query.name + \"</b>\");\n});\n";
    write(&repo.root, "server.ts", page)?;
    let html = "server.ts:5 javascript.express.security.injection.raw-html-format";
    has(&said(&repo, "check", 1)?, &[html]);
    let shop = "import hashlib\nimport sqlite3\n\nfrom flask import Flask, request\n\napp = Flask(__name__)\n\n\n@app.route(\"/\")\ndef find() -> str:\n    name = request.args.get(\"name\", \"\")\n    sqlite3.connect(\"shop\").execute(\"SELECT * FROM shop WHERE name = '\" + name + \"'\")\n    return hashlib.md5(name.encode()).hexdigest()\n";
    write(&repo.root, "shop.py", shop)?;
    write(&repo.root, "server.ts", &format!("\n{page}"))?;
    has(
        &said(&repo, "check", 1)?,
        &[
            "server.ts:6 javascript.express.security.injection.raw-html-format",
            "shop.py:12 python.flask.security.injection.tainted-sql-string",
            "shop.py:13 python.lang.security.insecure-hash-algorithm-md5",
        ],
    );
    Ok(())
}

#[test]
fn a_risky_setup_of_a_server_is_a_finding_in_each_kind_of_file() -> Tested {
    let repo = project("lang-deploy", &[])?;
    let docker = "FROM alpine:3.20\nUSER root\nCMD [\"sh\"]\n";
    let bucket = "resource \"aws_s3_bucket\" \"logs\" {\n  bucket = \"logs\"\n  acl    = \"public-read\"\n}\n";
    let pod = "apiVersion: v1\nkind: Pod\nmetadata:\n  name: web\nspec:\n  hostNetwork: true\n  containers:\n    - name: web\n      image: nginx:1.27\n      securityContext:\n        privileged: true\n";
    for (file, text, wanted) in [
        (
            "Dockerfile",
            docker,
            "Dockerfile:2 dockerfile.security.last-user-is-root",
        ),
        (
            "web/Dockerfile.dev",
            docker,
            "web/Dockerfile.dev:2 dockerfile.security.last-user-is-root",
        ),
        (
            "web/api.dockerfile",
            docker,
            "web/api.dockerfile:2 dockerfile.security.last-user-is-root",
        ),
        (
            "web/Containerfile",
            docker,
            "web/Containerfile:2 dockerfile.security.last-user-is-root",
        ),
        (
            "cloud/main.tf",
            bucket,
            "cloud/main.tf:3 terraform.lang.security.s3-public-read-bucket",
        ),
        (
            "cloud/web.yml",
            pod,
            "cloud/web.yml:6 yaml.kubernetes.security.hostnetwork-pod",
        ),
    ] {
        write(&repo.root, file, text)?;
        has(&said(&repo, "check", 1)?, &[wanted, "(risky-code)"]);
        fs::remove_file(repo.root.join(file))?;
    }
    let safe = docker.replace("USER root", "USER nobody");
    write(&repo.root, "Dockerfile", &safe)?;
    write(&repo.root, "docs/kinds.yml", "kind: Pod\nimage: x\n")?;
    write(&repo.root, "Dockerfiles.txt", docker)?;
    has(
        &said(&repo, "check", 0)?,
        &["4 passed here, 0 failed, 0 owed"],
    );
    Ok(())
}

fn route(line: &str) -> String {
    format!(
        "import {{ exec }} from \"node:child_process\";\nimport * as cp from \"child_process\";\nimport {{ promisify }} from \"node:util\";\nimport express from \"express\";\nimport {{ db, sql }} from \"./db\";\n\nconst run = promisify(exec);\nexport const app = express();\napp.get(\"/a\", async (req, res) => {{\n  const {{ name }} = req.query;\n  {line}\n  res.json({{ name }});\n}});\n"
    )
}

#[test]
fn a_request_that_reaches_a_shell_or_a_database_command_is_a_finding() -> Tested {
    let repo = project("lang-request", &[])?;
    let shell = "server.js:11 request-in-shell";
    let query = "server.js:11 request-in-query";
    for (line, wanted) in [
        ("exec(`ls ${req.query.name}`);", shell),
        ("await run(\"ls \" + name);", shell),
        ("cp.execSync(`ls ${req.params.id}`);", shell),
        ("cp.spawn(\"sh\", [\"-c\", `ls ${name}`]);", shell),
        ("cp.spawn(`ls ${name}`, { shell: true });", shell),
        (
            "await db.query(`SELECT a FROM t WHERE id = ${name}`);",
            query,
        ),
        (
            "const text = \"delete from t where id = \" + name; await db.query(text);",
            query,
        ),
        ("await db.$queryRawUnsafe(name);", query),
        (
            "res.json({ message: \"ok\", rows: await db.query(`SELECT a FROM t WHERE id = ${name}`) });",
            query,
        ),
        (
            "process.env.NODE_TLS_REJECT_UNAUTHORIZED = \"0\";",
            "server.js:11 certificate-check-off",
        ),
    ] {
        write(&repo.root, "server.js", &route(line))?;
        let heard = said(&repo, "check", 1)?;
        assert!(heard.contains(wanted), "{line}: {heard}");
    }
    for line in [
        "exec(\"ls\");",
        "cp.spawn(\"ls\", [String(name)]);",
        "exec(`ls ${Number(name)}`);",
        "exec(COMMANDS[name]);",
        "await db.query(\"SELECT a FROM t WHERE id = $1\", [name]);",
        "await sql`SELECT a FROM t WHERE id = ${name}`;",
        "db.log(`Select one from ${name} of all`);",
        "res.json({ error: `select one from ${name} failed`, code: 1 });",
        "db.note = /a(b)/.exec(req.url);",
        "process.env.NODE_TLS_REJECT_UNAUTHORIZED = \"1\";",
    ] {
        write(&repo.root, "server.js", &route(line))?;
        let out = run(&repo, "check")?;
        let heard = String::from_utf8([out.stdout, out.stderr].concat())?;
        assert!(heard.contains("5 passed here"), "{line}: {heard}");
        assert!(!heard.contains("(risky-code)"), "{line}: {heard}");
    }
    fs::remove_file(repo.root.join("server.js"))?;
    let page = "import { exec } from \"node:child_process\";\n\nexport async function POST(request: Request): Promise<Response> {\n  const { name } = await request.json();\n  exec(`ls ${name}`);\n  return Response.json({});\n}\n";
    write(&repo.root, "app/api/route.ts", page)?;
    has(
        &said(&repo, "check", 1)?,
        &["app/api/route.ts:5 request-in-shell"],
    );
    Ok(())
}

#[test]
fn a_checksum_that_is_not_for_security_and_a_file_for_its_owner_are_no_finding() -> Tested {
    let repo = project("lang-risky-right", &[])?;
    let hash = "import hashlib\n\n\ndef digest(data: bytes) -> str:\n    return hashlib.sha1(data).hexdigest()\n\n\ndigest(b\"\")\n";
    let mode = "import os\n\n\ndef ready(path: str) -> None:\n    os.chmod(path, 0o755)\n    print(path)\n\n\nready(\"\")\n";
    for (text, bad, good, wanted) in [
        (
            hash,
            "(data)",
            "(data, usedforsecurity=False)",
            "app.py:5 python.lang.security.insecure-hash-algorithm-sha1",
        ),
        (
            mode,
            "0o755",
            "0o700",
            "app.py:5 python.lang.security.audit.insecure-file-permissions",
        ),
    ] {
        write(&repo.root, "app.py", text)?;
        has(&said(&repo, "check", 1)?, &[wanted]);
        write(&repo.root, "app.py", &text.replace(bad, good))?;
        said(&repo, "check", 0)?;
    }
    Ok(())
}

/// Each line of a program that `risky-code` names, with the last word of the rule.
fn risky(repo: &Repo, file: &str, text: &str) -> Result<Vec<String>, Box<dyn Error>> {
    write(&repo.root, file, text)?;
    let out = run(repo, "check")?;
    fs::remove_file(repo.root.join(file))?;
    let heard = String::from_utf8([out.stdout, out.stderr].concat())?;
    assert!(heard.contains(" passed here"), "{heard}");
    let mut found = Vec::new();
    for line in heard.lines().filter(|line| line.ends_with("(risky-code)")) {
        let rest = line.strip_prefix(&format!("{file}:")).ok_or("file")?;
        let (place, _) = rest.split_once(": ").ok_or("place")?;
        let (number, rule) = place.split_once(' ').ok_or("rule")?;
        let rule = rule.rsplit('.').next().ok_or("name")?;
        found.push(format!("{number} {rule}"));
    }
    Ok(found)
}

/// The places of the lines that end with `// RULE` or `# RULE`.
fn marked(text: &str) -> Vec<String> {
    let lines = text.lines().zip(1..);
    let marks = lines.filter_map(|(line, number)| {
        let (_, rule) = line.rsplit_once("// ").or(line.rsplit_once("  # "))?;
        Some(format!("{number} {rule}"))
    });
    marks.collect()
}

#[test]
fn a_request_in_a_script_is_followed_to_a_shell_a_database_an_address_and_a_page() -> Tested {
    let repo = project("lang-followed", &[])?;
    let bad = include_str!("fixtures/risky/bad.ts.txt");
    assert_eq!(risky(&repo, "server.ts", bad)?, marked(bad));
    let good = include_str!("fixtures/risky/good.ts.txt");
    assert_eq!(risky(&repo, "server.ts", good)?, Vec::<String>::new());
    let parts = include_str!("fixtures/risky/parts.ts.txt");
    assert_eq!(risky(&repo, "server.ts", parts)?, marked(parts));
    let line = "export async function a(req: Req, db: Db): Promise<void> {\n  await db.query(`SELECT a FROM t ORDER BY ${req.query.name}`);\n}\n";
    write(&repo.root, "server.ts", line)?;
    has(
        &said(&repo, "check", 1)?,
        &[
            "server.ts:2 request-in-query: A value of a request is written into the text of a database command, so the sender can change the command. Write a `?` in its place and give the value beside the text, in the list that the driver takes. (risky-code)",
        ],
    );
    Ok(())
}

#[test]
fn only_a_part_of_the_address_of_a_route_is_a_value_of_the_request() -> Tested {
    let repo = project("lang-route", &[])?;
    let route = include_str!("fixtures/risky/route.ts.txt");
    assert_eq!(risky(&repo, "app/route.ts", route)?, marked(route));
    Ok(())
}

#[test]
fn a_flutter_app_that_trusts_each_certificate_or_starts_a_shell_is_a_finding() -> Tested {
    let repo = project("lang-risky-dart", &[])?;
    let bad = include_str!("fixtures/risky/bad.dart.txt");
    assert_eq!(risky(&repo, "lib/open.dart", bad)?, marked(bad));
    let good = include_str!("fixtures/risky/good.dart.txt");
    assert_eq!(risky(&repo, "lib/open.dart", good)?, Vec::<String>::new());
    let own = marked(bad);
    assert_eq!(risky(&repo, "lib/test_connection.dart", bad)?, own);
    for test in [
        "test/open.dart",
        "integration_test/open.dart",
        "lib/open_test.dart",
    ] {
        assert_eq!(risky(&repo, test, bad)?, Vec::<String>::new(), "{test}");
    }
    Ok(())
}

#[test]
fn an_iphone_app_with_open_trust_weak_ciphers_or_a_secret_in_the_open_is_a_finding() -> Tested {
    let repo = project("lang-risky-swift", &[])?;
    let bad = include_str!("fixtures/risky/bad.swift.txt");
    assert_eq!(risky(&repo, "ios/Runner/Open.swift", bad)?, marked(bad));
    let good = include_str!("fixtures/risky/good.swift.txt");
    assert_eq!(
        risky(&repo, "ios/Runner/Open.swift", good)?,
        Vec::<String>::new()
    );
    for app in [
        "ios/Runner/LabTests/Open.swift",
        "ios/Runner/test_api.swift",
    ] {
        assert_eq!(risky(&repo, app, bad)?, marked(bad), "{app}");
    }
    let test = format!("{bad}import XCTest\n");
    let mocks = format!("@testable import Runner\n{bad}");
    for (path, text) in [
        ("ios/RunnerTests/Open.swift", test.as_str()),
        ("ios/RunnerTests/Mocks.swift", mocks.as_str()),
        ("Tests/Shop/Open.swift", bad),
    ] {
        assert_eq!(risky(&repo, path, text)?, Vec::<String>::new(), "{path}");
    }
    Ok(())
}

#[test]
fn an_iphone_app_that_allows_plain_http_is_a_finding_and_a_local_network_is_none() -> Tested {
    let repo = project("lang-risky-plist", &[])?;
    let list = |keys: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n<key>NSAppTransportSecurity</key>\n<dict>\n{keys}</dict>\n</dict>\n</plist>\n"
        )
    };
    let wanted = vec!["6 swift-ats-allows-insecure-loads".to_owned()];
    for key in [
        "NSAllowsArbitraryLoads",
        "NSAllowsArbitraryLoadsInWebContent",
        "NSAllowsArbitraryLoadsForMedia",
        "NSExceptionAllowsInsecureHTTPLoads",
    ] {
        let text = list(&format!("<key>{key}</key>\n<true/>\n"));
        assert_eq!(
            risky(&repo, "ios/Runner/Info.plist", &text)?,
            wanted,
            "{key}"
        );
        let text = list(&format!("<key>{key}</key>\n<false/>\n"));
        let found = risky(&repo, "ios/Runner/Info.plist", &text)?;
        assert_eq!(found, Vec::<String>::new(), "{key}");
    }
    let local = list("<key>NSAllowsLocalNetworking</key>\n<true/>\n");
    let found = risky(&repo, "ios/Runner/Info.plist", &local)?;
    assert_eq!(found, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_flutter_app_with_its_fast_renderer_turned_off_is_a_finding() -> Tested {
    let repo = project("lang-impeller", &[])?;
    let android = "<meta-data\n  android:name=\"io.flutter.embedding.android.EnableImpeller\"\n  android:value=\"false\" />\n";
    let manifest = "android/app/src/main/AndroidManifest.xml";
    let list = "<key>FLTEnableImpeller</key>\n<false/>\n";
    let linux = "fl_dart_project_set_enable_impeller(FL_DART_PROJECT(one), FALSE);\n";
    let windows = "one.set_impeller_switch(flutter::ImpellerSwitch::Disabled);\n";
    let comment = |text: &str| format!("<!-- {text} -->\n");
    for (path, off, line, on) in [
        (manifest, android, 2, android.replace("false", "true")),
        (manifest, android, 2, comment(android)),
        (
            "ios/Runner/Info.plist",
            list,
            1,
            list.replace("false", "true"),
        ),
        ("ios/Runner/Info.plist", list, 1, comment(list)),
        (
            "linux/runner/app.cc",
            linux,
            1,
            linux.replace("FALSE", "TRUE"),
        ),
        ("linux/runner/app.cc", linux, 1, format!("// {linux}")),
        (
            "windows/runner/main.cpp",
            windows,
            1,
            windows.replace("Disabled", "Enabled"),
        ),
    ] {
        let wanted = vec![format!("{line} flutter-impeller-off")];
        assert_eq!(risky(&repo, path, off)?, wanted, "{path}");
        assert_eq!(risky(&repo, path, &on)?, Vec::<String>::new(), "{on}");
    }
    Ok(())
}

#[test]
fn app_code_with_no_word_of_a_security_rule_owes_no_scan() -> Tested {
    let repo = project("lang-risky-quiet", &[])?;
    let quiet = [
        ("lib/twice.dart", "int twice(int one) => one * 2;\n"),
        ("ios/Runner/Size.swift", "let size = 1\n"),
        ("ios/Runner/Info.plist", "<plist version=\"1.0\"></plist>\n"),
    ];
    for (path, text) in quiet {
        write(&repo.root, path, text)?;
    }
    let owed = || -> Result<String, Box<dyn Error>> {
        let out = run(&repo, "verify")?;
        Ok(String::from_utf8([out.stdout, out.stderr].concat())?)
    };
    let heard = owed()?;
    assert!(heard.contains("secrets (no-record)"), "{heard}");
    assert!(!heard.contains("risky-code"), "{heard}");
    let open = "final open = 'badCertificateCallback';\n";
    write(&repo.root, "lib/twice.dart", open)?;
    has(&owed()?, &["risky-code (no-record)"]);
    Ok(())
}

#[test]
fn a_request_in_python_is_followed_to_a_shell_a_redirect_and_a_page() -> Tested {
    let repo = project("lang-followed-python", &[])?;
    let bad = include_str!("fixtures/risky/bad.py.txt");
    assert_eq!(risky(&repo, "server.py", bad)?, marked(bad));
    // A page for laboratory tests, with no test in it.
    assert_eq!(risky(&repo, "lab/tests.py", bad)?, marked(bad));
    let good = include_str!("fixtures/risky/good.py.txt");
    assert_eq!(risky(&repo, "server.py", good)?, Vec::<String>::new());
    let parts = include_str!("fixtures/risky/parts.py.txt");
    assert_eq!(risky(&repo, "server.py", parts)?, marked(parts));
    Ok(())
}

#[test]
fn a_page_whose_values_are_all_escaped_is_no_open_html() -> Tested {
    let repo = project("lang-escaped", &[])?;
    let page = |text: &str| {
        format!(
            "const app = express();\napp.get(\"/a\", (req, res) => {{\n  const page = {text};\n  res.json(page);\n}});\n"
        )
    };
    for good in [
        "`<b>${escapeHtml(req.query.name)}</b>`",
        "`<b>${he.encode(req.query.name)}</b>`",
        "`<a href=\"/x?q=${encodeURIComponent(req.query.name)}\">x</a>`",
    ] {
        let found = risky(&repo, "page.js", &page(good))?;
        assert_eq!(found, Vec::<String>::new(), "{good}");
    }
    for bad in [
        "`<b>${req.query.name}</b>`",
        "`<b>${show(req.query.name)}</b>`",
        "`<b>${escapeHtml(req.query.name)} ${req.query.two}</b>`",
        "`<b>${escapeHtml(req.query.name)}` + req.query.two + \"</b>\"",
    ] {
        let found = risky(&repo, "page.js", &page(bad))?;
        assert_eq!(found, ["3 raw-html-format"], "{bad}");
    }
    Ok(())
}

#[test]
fn a_very_long_file_is_judged_function_by_function_and_named() -> Tested {
    let repo = project("lang-long", &[])?;
    let filler = "// A line of a long file that holds no code at all.\n".repeat(2_100);
    let own = "export async function a(req, res) {\n  await fetch(req.query.url);\n  ask(req.query.url);\n}\nasync function ask(url) {\n  await fetch(url);\n}\n";
    let wanted = "server.js:2 request-in-address";
    let other = "server.js:6 request-in-address";
    let long = "each function is judged alone: server.js";
    write(&repo.root, "server.js", own)?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &[wanted, other]);
    assert!(!heard.contains(long), "{heard}");
    write(&repo.root, "server.js", &format!("{own}{filler}"))?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &[wanted, long]);
    assert!(!heard.contains(other), "{heard}");
    Ok(())
}

#[test]
fn a_module_of_node_with_its_newer_name_is_judged_like_the_older_one() -> Tested {
    let repo = project("lang-node", &[])?;
    let text = |name: &str| {
        format!(
            "import express from \"express\";\nimport path from \"{name}\";\n\nconst app = express();\napp.get(\"/a\", (req, res) => {{\n  res.json(path.join(\"/data\", req.query.name));\n}});\n"
        )
    };
    let wanted = ["6 express-path-join-resolve-traversal"];
    assert_eq!(risky(&repo, "web/a.ts", &text("path"))?, wanted);
    assert_eq!(risky(&repo, "web/a.ts", &text("node:path"))?, wanted);
    Ok(())
}

#[test]
fn data_for_search_engines_with_each_bracket_escaped_is_no_open_html() -> Tested {
    let repo = project("lang-json-ld", &[])?;
    let page = |value: &str| {
        format!(
            "export function Data({{ data }}: {{ data: object }}) {{\n  return <script type=\"application/ld+json\" dangerouslySetInnerHTML={{{{ __html: {value} }}}} />;\n}}\n"
        )
    };
    let wanted = ["2 react-dangerouslysetinnerhtml"];
    for good in [
        r#"JSON.stringify(data).replace(/</g, "\\u003c")"#,
        r#"JSON.stringify(of(data)).replace(/</g, '\\u003c')"#,
    ] {
        let found = risky(&repo, "data.tsx", &page(good))?;
        assert_eq!(found, Vec::<String>::new(), "{good}");
    }
    for bad in [
        "String(data)",
        "JSON.stringify(data)",
        r#"JSON.stringify(data).replace(/</g, "\u003c")"#,
        r#"JSON.stringify(1) + data.replace(/</g, "\\u003c")"#,
        r#"JSON.stringify(1).replace(/</g, "\\u003c") + data"#,
    ] {
        assert_eq!(risky(&repo, "data.tsx", &page(bad))?, wanted, "{bad}");
    }
    Ok(())
}

#[test]
fn a_log_line_that_only_speaks_of_a_password_passes_and_one_that_shows_it_does_not() -> Tested {
    let repo = project("lang-log", &[])?;
    let text = "import logging\n\nlogger = logging.getLogger(__name__)\n\n\ndef told(user: str, password: str, given: str) -> None:\n    logger.info(\"password reset asked for user %s\", user)\n    logger.info(\"password reset asked for user %s\", password)  # python-logger-credential-disclosure\n    logger.info(\"the password: %s\", given)  # python-logger-credential-disclosure\n    logger.info(\"password for %s is %s\", user, given)  # python-logger-credential-disclosure\n    logger.info(\"password for %s: %s\", user, given)  # python-logger-credential-disclosure\n    logger.info(\"password for user %s is %s\", user, given)  # python-logger-credential-disclosure\n    logger.info(\"asked for the password of %s\", DATA[\"password\"])  # python-logger-credential-disclosure\n    logger.info(\"the api key: %s\", os.getenv(\"SHOP_API_KEY\"))  # python-logger-credential-disclosure\n    logger.info(\"password reset for %s, id=%s\", user, given)\n    logger.info(\"the token count for %s is %s\", user, given)\n";
    assert_eq!(risky(&repo, "app.py", text)?, marked(text));
    Ok(())
}

#[test]
fn an_old_type_fault_is_known_with_written_code_and_submodules_and_stands_for_one_fault() -> Tested
{
    let manifest =
        "[project]\nname = \"shop\"\nversion = \"1\"\n\n[tool.pyrefly]\nsearch-path = [\"lib\"]\n";
    let show = "from sizes import left, right\nfrom version import MAIN\n\nWIDE: tuple[str, int] = (left(), right())\nLONG: str = MAIN\n";
    let sizes = |right: &str| {
        format!(
            "def left() -> int:\n    return 1\n\n\ndef right() -> {right}:\n    return {right}(1)\n"
        )
    };
    let mut repo = project(
        "types-python-written",
        &[
            ("pyproject.toml", manifest),
            (".gitignore", "version.py\n"),
            ("show.py", show),
            ("sizes.py", &sizes("int")),
        ],
    )?;
    write(&repo.root, "version.py", "MAIN: int = 1\n")?;
    write(&repo.root, "other.py", "print(1)\n")?;
    let note = "left out: show.py";
    has(&said(&repo, "check", 0)?, &["2 old faults", note]);

    let library = repo.root.join("../library");
    fs::create_dir_all(&library)?;
    git(&library, &["init", "-q"])?;
    write(&library, "rates.py", "RATE: int = 1\n")?;
    git(&library, &["add", "-A"])?;
    git(&library, &["commit", "-q", "-m", "one"])?;
    let from = library.to_str().ok_or("no path")?;
    let allow = "protocol.file.allow=always";
    git(
        &repo.root,
        &["-c", allow, "submodule", "add", "-q", from, "lib"],
    )?;
    write(
        &repo.root,
        "use.py",
        "from rates import RATE\n\nNAME: str = RATE\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "library"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    write(&repo.root, "other.py", "print(2)\n")?;
    has(&said(&repo, "check", 0)?, &["3 old faults"]);
    let place = repo.root.join("lib");
    git(&place, &["mv", "rates.py", "more.py"])?;
    git(&place, &["commit", "-q", "-m", "two"])?;
    has(&said(&repo, "check", 1)?, &["use.py:1 missing-import"]);
    Ok(())
}

#[test]
fn a_second_type_fault_on_the_line_of_an_old_equal_one_is_new() -> Tested {
    let text = "from sizes import left, right\n\nTEXT: str = f\"{left().title}{right().title}\"\n";
    let sizes = |right: &str| {
        format!(
            "class Named:\n    title: str = \"a\"\n\n\nclass Plain:\n    name: str = \"b\"\n\n\ndef left() -> Plain:\n    return Plain()\n\n\ndef right() -> {right}:\n    return {right}()\n"
        )
    };
    let repo = project(
        "types-python-two",
        &[("show.py", text), ("sizes.py", &sizes("Named"))],
    )?;
    write(
        &repo.root,
        "sizes.py",
        &format!("{}\n\nprint(1)\n", sizes("Named")),
    )?;
    has(&said(&repo, "check", 0)?, &["1 old fault in files"]);
    write(&repo.root, "sizes.py", &sizes("Plain"))?;
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &["show.py:3 missing-attribute", "1 old fault in files"],
    );
    Ok(())
}

#[test]
fn a_folder_with_its_own_list_that_takes_code_from_the_root_is_judged_with_it() -> Tested {
    let main =
        "from common.util import double\n\n\ndef price(one: int) -> int:\n    return double(one)\n";
    let util = "def double(one: int) -> int:\n    return one * 2\n";
    let back = "from services.api.main import price\n\nTEXT: int = price(1)\n";
    let repo = project(
        "types-python-shared",
        &[
            ("common/util.py", util),
            ("back.py", back),
            ("services/api/requirements.txt", "# none\n"),
            ("services/api/main.py", main),
        ],
    )?;
    let text = "def double(one: int) -> str:\n    return str(one)\n";
    write(&repo.root, "common/util.py", text)?;
    has(
        &said(&repo, "check", 1)?,
        &["services/api/main.py:5 bad-return"],
    );
    write(&repo.root, "common/util.py", util)?;
    let text = "def price(one: int) -> str:\n    return str(one)\n";
    write(&repo.root, "services/api/main.py", text)?;
    has(&said(&repo, "check", 1)?, &["back.py:3 bad-assignment"]);
    Ok(())
}
