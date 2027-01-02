//! `check` on the usual text of Python, shell and workflow projects: what must stop and what must not.

mod command;
mod language_repo;
mod scratch;
mod support;

use language_repo::{Repo, git, has, project, run, said, workflow};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const OWN: &str = "[project]\nname = \"a\"\nversion = \"1\"\nrequires-python = \">=3.12\"\ndependencies = [\"paint\"]\n";
const SITE: &str = ".venv/lib/python3.12/site-packages";

/// The answer for one changed file, which is gone again afterwards.
fn of_file(repo: &Repo, file: &str, text: &str) -> Result<(bool, String), Box<dyn Error>> {
    write(&repo.root, file, text)?;
    let out = run(repo, "check")?;
    fs::remove_file(repo.root.join(file))?;
    let heard = String::from_utf8([out.stdout, out.stderr].concat())?;
    Ok((out.status.success(), heard))
}

fn stops(repo: &Repo, file: &str, text: &str, wanted: &str) -> Tested {
    let (passed, heard) = of_file(repo, file, text)?;
    assert!(
        !passed && heard.contains(wanted),
        "{file}: no {wanted}: {heard}"
    );
    Ok(())
}

fn passes(repo: &Repo, file: &str, text: &str) -> Result<String, Box<dyn Error>> {
    let (passed, heard) = of_file(repo, file, text)?;
    assert!(passed, "{file}: {text}: {heard}");
    Ok(heard)
}

fn with_packages(name: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = project(name, &[(".gitignore", ".venv\n"), ("pyproject.toml", OWN)])?;
    write(&repo.root, ".venv/pyvenv.cfg", "version_info = 3.12\n")?;
    write(&repo.root, &format!("{SITE}/paint/py.typed"), "")?;
    Ok(repo)
}

#[test]
fn a_parent_class_that_is_generic_in_its_stub_only_needs_no_brackets() -> Tested {
    let repo = with_packages("faults-stub")?;
    let generic = "from typing import Generic, TypeVar\n\nM = TypeVar(\"M\")\n\nclass Admin(Generic[M]): ...\n";
    let init = format!("{SITE}/paint/__init__.py");
    write(&repo.root, &init, "class Admin:\n    pass\n")?;
    write(&repo.root, &format!("{init}i"), generic)?;
    let missing = "implicit-any-type-argument";
    for text in [
        "from paint import Admin\n\n\nclass Orders(Admin):\n    extra = 0\n\n\nprint(Orders.extra)\n",
        "import paint\n\n\nclass Orders(paint.Admin):\n    extra = 0\n\n\nprint(Orders.extra)\n",
        "from paint import Admin as Base\n\n\nclass Orders(Base):\n    extra = 0\n\n\nprint(Orders.extra)\n",
    ] {
        passes(&repo, "app.py", text)?;
    }
    let list = "class Names(list):\n    extra = 0\n";
    stops(&repo, "app.py", list, missing)?;
    let used = "from paint import Admin\n\n\ndef show(one: Admin) -> None:\n    print(one)\n";
    stops(&repo, "app.py", used, missing)?;
    fs::remove_file(repo.root.join(format!("{init}i")))?;
    write(&repo.root, &init, generic)?;
    let own = "from paint import Admin\n\n\nclass Orders(Admin):\n    extra = 0\n";
    stops(&repo, "app.py", own, missing)
}

#[test]
fn django_without_its_stubs_gets_the_package_named_that_brings_them() -> Tested {
    let repo = with_packages("faults-django")?;
    write(&repo.root, &format!("{SITE}/django/__init__.py"), "")?;
    let wrong = "SIZE: int = \"\"\n";
    let step = "Next step: add django-stubs";
    stops(&repo, "app.py", wrong, step)?;
    assert!(!passes(&repo, "app.py", "print(1)\n")?.contains(step));
    write(&repo.root, &format!("{SITE}/django-stubs/__init__.pyi"), "")?;
    assert!(!of_file(&repo, "app.py", wrong)?.1.contains(step));
    Ok(())
}

#[test]
fn the_usual_text_of_django_and_fastapi_has_no_lint_finding() -> Tested {
    let repo = with_packages("faults-usual")?;
    let api = "from typing import Any\n\ndef Depends(one: object) -> Any: ...\n";
    write(&repo.root, &format!("{SITE}/fastapi/__init__.py"), api)?;
    write(&repo.root, &format!("{SITE}/fastapi/py.typed"), "")?;
    let class =
        "class Session:\n    pass\n\n\ndef session() -> Session:\n    return Session()\n\n\n";
    passes(
        &repo,
        "app.py",
        "class Admin:\n    shown = [\"name\", \"made\"]\n\n\nprint(Admin.shown)\n",
    )?;
    let open = "from typing import Any\n\n\ndef told(*args: Any, **kwargs: Any) -> None:\n    print(args, kwargs)\n\n\ntold()\n";
    passes(&repo, "app.py", open)?;
    let read = "def read(db: Session = Depends(session)) -> None:\n    print(db)\n\n\nread()\n";
    passes(
        &repo,
        "app.py",
        &format!("from fastapi import Depends\n\n\n{class}{read}"),
    )?;
    let any = "from typing import Any\n\n\ndef told(one: Any) -> None:\n    print(one)\n";
    stops(&repo, "app.py", any, "ANN401")?;
    let call = format!("{class}{}", read.replace("Depends(session)", "session()"));
    stops(&repo, "app.py", &call, "B008")
}

#[test]
fn a_python_with_no_override_is_not_asked_for_it() -> Tested {
    let repo = project("faults-override", &[])?;
    let class = "class Counter(threading.Thread):\n    def run(self) -> None:\n        print(1)\n\n\nCounter().start()\n";
    let text = format!("import threading\n\n\n{class}");
    let named = |version: &str| {
        format!("[project]\nname = \"a\"\nversion = \"1\"\nrequires-python = \">={version}\"\n")
    };
    write(&repo.root, "pyproject.toml", &named("3.11"))?;
    passes(&repo, "app.py", &text)?;
    write(&repo.root, "pyproject.toml", &named("3.12"))?;
    stops(&repo, "app.py", &text, "missing-override-decorator")
}

#[test]
fn a_module_that_only_the_type_checker_has_is_no_installed_one() -> Tested {
    let repo = with_packages("faults-extensions")?;
    let wanted = "app.py:1 missing-import: typing_extensions is not among the installed packages";
    let import = "from typing_extensions import TypedDict\n\nprint(TypedDict)\n";
    stops(&repo, "app.py", import, wanted)?;
    let guarded = "from typing import TYPE_CHECKING\n\nif TYPE_CHECKING:\n    from typing_extensions import Buffer\n\n\ndef size(one: \"Buffer\") -> int:\n    return len(memoryview(one))\n";
    assert!(
        !of_file(&repo, "app.py", guarded)?
            .1
            .contains("missing-import")
    );
    for other in [
        "if TYPE_CHECKING:\n    pass\nelse:\n    from typing_extensions import Buffer\n",
        "if not TYPE_CHECKING:\n    from typing_extensions import Buffer\n",
    ] {
        let text = format!("from typing import TYPE_CHECKING\n\n{other}\nprint(Buffer)\n");
        stops(&repo, "app.py", &text, "missing-import: typing_extensions")?;
    }
    write(&repo.root, &format!("{SITE}/typing_extensions.py"), "")?;
    assert!(
        !of_file(&repo, "app.py", import)?
            .1
            .contains("missing-import")
    );
    Ok(())
}

#[test]
fn setuptools_is_known_in_the_file_that_builds_a_package_only() -> Tested {
    let repo = project("faults-setup", &[])?;
    let text = "from setuptools import setup\n\nsetup(name=\"shop\", version=\"1\")\n";
    passes(&repo, "setup.py", text)?;
    stops(&repo, "build.py", text, "build.py:1 missing-import")?;
    let other = "from setuptool import setup\n\nsetup(name=\"shop\", version=\"1\")\n";
    stops(&repo, "setup.py", other, "setup.py:1 missing-import")
}

#[test]
fn a_python_file_is_judged_by_its_types_under_each_name() -> Tested {
    let repo = project("faults-names", &[])?;
    let wrong = "SIZE: int = \"\"\n";
    write(&repo.root, "ok.py", "SIZE = 1\n")?;
    for file in [
        "api/[slug].py",
        "tools/venv/x.py",
        "venv/x.py",
        "a/__pycache__/x.py",
        "a*b?.py",
        "APP.PY",
        "tool.pyw",
    ] {
        stops(&repo, file, wrong, &format!("{file}:1 bad-assignment"))?;
    }
    Ok(())
}

#[test]
fn a_member_of_a_workspace_in_a_folder_is_judged_with_the_others() -> Tested {
    let member = |name: &str| format!("[project]\nname = \"{name}\"\nversion = \"1\"\n");
    let (one, two) = (member("one"), member("two"));
    let source = "def double(size: int) -> int:\n    return size * 2\n";
    let repo = project(
        "faults-workspace",
        &[
            (".gitignore", ".venv\n"),
            (
                "python/pyproject.toml",
                "[tool.uv.workspace]\nmembers = [\"libs/*\"]\n",
            ),
            ("python/libs/one/pyproject.toml", &one),
            ("python/libs/two/pyproject.toml", &two),
            ("other/pyproject.toml", &member("other")),
            ("other/old.py", "SIZE: int = \"\"\nprint(SIZE)\n"),
            ("python/libs/one/src/one/__init__.py", source),
            (
                "python/libs/two/src/two/__init__.py",
                "from one import double\n\nWIDE: int = double(4)\n",
            ),
        ],
    )?;
    write(
        &repo.root,
        "python/.venv/pyvenv.cfg",
        "version_info = 3.12\n",
    )?;
    let link = repo.root.join("python/libs/one/src");
    write(
        &repo.root,
        &format!("python/{SITE}/_one.pth"),
        link.to_str().ok_or("text")?,
    )?;
    write(
        &repo.root,
        "python/libs/one/src/one/__init__.py",
        &source.replace("int", "str"),
    )?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["two/__init__.py:3 bad-argument-type"]);
    assert!(!heard.contains("other/"), "{heard}");
    Ok(())
}

#[test]
fn a_stub_beside_its_own_source_is_a_finding() -> Tested {
    let repo = project(
        "faults-hidden",
        &[
            ("m.py", "def size() -> int:\n    return 1\n"),
            ("m.pyi", "def size() -> int: ...\n"),
            ("user.py", "from m import size\n\nprint(size() + 1)\n"),
        ],
    )?;
    passes(&repo, "other.py", "print(1)\n")?;
    write(&repo.root, "m.py", "def length() -> int:\n    return 1\n")?;
    has(
        &said(&repo, "check", 1)?,
        &["m.pyi:1 stub-beside-source: this stub hides m.py"],
    );
    fs::remove_file(repo.root.join("m.pyi"))?;
    has(
        &said(&repo, "check", 1)?,
        &["user.py:1 missing-module-attribute"],
    );
    Ok(())
}

#[test]
fn each_file_that_names_the_python_of_a_project_counts() -> Tested {
    let newer = "def valid(kind: int) -> bool:\n    match kind:\n        case 1:\n            return True\n        case _:\n            return False\n\n\nvalid(1)\n";
    let repo = project("faults-version", &[])?;
    let unknown = "no file names the lowest Python of the project root";
    has(&passes(&repo, "app.py", newer)?, &[unknown]);
    for (file, text) in [
        (
            "setup.cfg",
            "[metadata]\nname = a\n[options]\ninstall_requires =\n    one\n    two\npython_requires = >=3.8\n",
        ),
        ("ruff.toml", "target-version = \"py38\"\n"),
        (".ruff.toml", "target-version = \"py38\"\n"),
        (".tool-versions", "nodejs 22.1.0\npython 3.8.20 3.9.1\n"),
        ("backend/setup.cfg", "[options]\npython_requires = >=3.8\n"),
    ] {
        write(&repo.root, file, text)?;
        let app = file
            .rsplit_once('/')
            .map_or("app.py".to_owned(), |(folder, _)| {
                format!("{folder}/app.py")
            });
        let (passed, heard) = of_file(&repo, &app, newer)?;
        assert!(!passed && !heard.contains(unknown), "{file}: {heard}");
        fs::remove_file(repo.root.join(file))?;
    }
    write(&repo.root, ".tool-versions", "nodejs 22.1.0\n")?;
    fs::remove_dir_all(repo.data.join("hard-eng/tools/pyrefly"))?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn an_ordinary_workflow_passes_and_an_old_one_stops_no_other() -> Tested {
    let old = "name: Old\non: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n";
    let repo = project("faults-workflow", &[(".github/workflows/old.yml", old)])?;
    let file = ".github/workflows/new.yml";
    let head = "name: T\non: push\npermissions: {}\njobs:\n  t:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n";
    for rest in [
        "    strategy:\n      matrix:\n        python: [\"3.12\", \"3.13\"]\n    steps:\n      - run: echo \"Python ${{ matrix.python }}\"\n",
        "    permissions:\n      contents: write\n    steps:\n      - run: echo hi\n",
        "    steps:\n      - run: ./upload.sh\n        env:\n          TOKEN: ${{ secrets.TOKEN }}\n",
    ] {
        passes(&repo, file, &format!("{head}{rest}"))?;
    }
    let run = "    steps:\n      - run: echo hi\n";
    for wide in ["permissions: write-all", "permissions:\n  contents: write"] {
        let text = format!("{head}{run}").replace("permissions: {}", wide);
        stops(&repo, file, &text, "excessive-permissions")?;
    }
    let step = "    steps:\n      - run: echo \"${{ github.event.issue.title }}\"\n";
    stops(
        &repo,
        file,
        &format!("{head}{step}"),
        "new.yml:9 template-injection",
    )?;
    write(
        &repo.root,
        ".github/workflows/old.yml",
        &format!("{old}      - run: echo hi\n"),
    )?;
    has(&said(&repo, "check", 0)?, &["old.yml:7 unpinned-uses"]);
    let more =
        "      - uses: actions/cache@v4\n        with:\n          path: a\n          key: a\n";
    write(
        &repo.root,
        ".github/workflows/old.yml",
        &format!("{old}{more}"),
    )?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["old.yml:8 unpinned-uses: "]);
    assert!(!heard.contains("old.yml:7 unpinned-uses: "), "{heard}");
    Ok(())
}

#[test]
fn an_action_that_cannot_run_is_a_finding_at_its_step() -> Tested {
    let repo = project("faults-action", &[("tools/run.js", "")])?;
    let file = ".github/actions/a/action.yml";
    let action = |rest: &str| {
        format!(
            "name: A\ndescription: A\ninputs:\n  who:\n    description: Who\noutputs:\n  told:\n    description: Told\n    value: ${{{{ steps.one.outputs.told }}}}\nruns:\n  using: {rest}"
        )
    };
    let first = "composite\n  steps:\n    - id: one\n      run: echo \"told=1\" >> \"$GITHUB_OUTPUT\"\n      shell: bash\n";
    let steps = |step: &str| action(&format!("{first}    - {step}\n"));
    for step in [
        "run: echo \"$WHO\"\n      shell: bash\n      env:\n        WHO: ${{ inputs.who }}",
        "run: echo \"$WHO\"\n      shell: bash\n      env:\n        WHO: ${{ matrix.os }}${{ github.action_path }}",
    ] {
        passes(&repo, file, &steps(step))?;
    }
    for (step, wanted) in [
        (
            "run: echo hi\n      shell: bash\n      env:\n        WHO: ${{ inputs.whom }}",
            "action.yml:16 expression: property \"whom\"",
        ),
        (
            "run: echo hi\n      shell: bash\n      if: ${{ nothing.x == }}",
            "action.yml:16 expression",
        ),
        (
            "run: rm $HOME/$1\n      shell: bash",
            "action.yml:16 shellcheck",
        ),
        (
            "run: echo hi",
            "action.yml:16 syntax-check: a step of an action with run needs its own shell",
        ),
    ] {
        stops(&repo, file, &steps(step), wanted)?;
    }
    let old = "    deprecationMessage: Use whom\n";
    let text = steps("run: echo one\n      shell: bash");
    passes(&repo, file, &text.replace("Who\n", &format!("Who\n{old}")))?;
    let chosen = steps("run: echo one\n      shell: ${{ inputs.who }}");
    passes(&repo, file, &chosen)?;
    let timed = steps("run: echo one\n      shell: bash\n      timeout-minutes: 3");
    let wanted = "action.yml:16 syntax-check: a step of an action cannot have timeout-minutes";
    stops(&repo, file, &timed, wanted)?;
    let secret =
        "run: echo \"$KEY\"\n      shell: bash\n      env:\n        KEY: ${{ secrets.KEY }}";
    let wanted = "action.yml:19 expression: an action has no secrets";
    stops(&repo, file, &steps(secret), wanted)?;
    let label = "run: echo one\n      shell: bash\n      if: ${{ github.event.label.name == 'status needs review' }}";
    passes(&repo, file, &steps(label))?;
    let script = |using: &str, main: &str| {
        format!("name: A\ndescription: A\nruns:\n  using: {using}\n  main: {main}\n")
    };
    passes(&repo, file, &script("node24", "../../../tools/run.js"))?;
    stops(
        &repo,
        file,
        &script("node24", "run.js"),
        "action.yml:3 action: file \"run.js\" does not exist",
    )?;
    write(&repo.root, "tools/.gitignore", "made.js\n")?;
    write(&repo.root, "tools/made.js", "")?;
    stops(
        &repo,
        file,
        &script("node24", "../../../tools/made.js"),
        "made.js\" does not exist",
    )?;
    stops(
        &repo,
        file,
        &script("node12", "../../../tools/run.js"),
        "action.yml:3 action: invalid runner name",
    )
}

#[test]
fn a_pattern_in_the_settings_makes_no_runner_label_known() -> Tested {
    let repo = project("faults-label", &[])?;
    let file = ".github/workflows/tests.yml";
    let text = workflow("run: echo hello", "ubuntu-lates");
    for (label, is_known) in [
        ("*", false),
        ("ubuntu-*", false),
        ("ubuntu-late?", false),
        ("ubuntu-lates", true),
    ] {
        let settings = format!("self-hosted-runner:\n  labels: [\"{label}\"]\n");
        write(&repo.root, ".github/actionlint.yaml", &settings)?;
        if is_known {
            passes(&repo, file, &text)?;
        } else {
            stops(&repo, file, &text, "tests.yml:10 runner-label")?;
        }
    }
    Ok(())
}

#[test]
fn a_script_is_known_by_its_first_line_and_a_shell_that_nobody_reads_is_named() -> Tested {
    let repo = project("faults-first-line", &[])?;
    for file in [
        "bin/deploy.prod",
        "bin/release-1.2",
        "RUN.SH",
        "run.command",
    ] {
        stops(
            &repo,
            file,
            "#!/bin/bash\nrm $1\n",
            &format!("{file}:2 SC2086"),
        )?;
        let heard = passes(&repo, file, "#!/bin/bash\necho one\n")?;
        has(&heard, &["not judged by types or tests: Shell"]);
    }
    for (file, first) in [
        ("setup.sh", "#!/bin/zsh"),
        ("setup", "#!/usr/bin/env zsh"),
        ("setup.fish.sh", "#!/usr/bin/fish"),
    ] {
        let heard = passes(&repo, file, &format!("{first}\necho $1\n"))?;
        has(
            &heard,
            &["not judged by any job for its language: Shell, 1 changed file"],
        );
    }
    let heard = passes(&repo, ".claude/hooks/guard", "#!/bin/bash\ncat $1\n")?;
    has(
        &heard,
        &[
            "not judged by any job for its language: Shell, 1 changed file, first .claude/hooks/guard",
        ],
    );
    Ok(())
}

#[test]
fn a_file_of_one_machine_that_a_script_reads_changes_no_answer() -> Tested {
    let repo = project("faults-machine", &[(".gitignore", ".env\n")])?;
    let script = |line: &str| format!("#!/usr/bin/env bash\nset -eu\n{line}\necho \"$API_URL\"\n");
    let own = script("source .env");
    passes(&repo, "run.sh", &own)?;
    write(&repo.root, ".env", "export API_URL=https://a.example\n")?;
    passes(&repo, "run.sh", &own)?;
    fs::remove_file(repo.root.join(".env"))?;
    passes(&repo, "run.sh", &script(". \"$HOME/.nvm/nvm.sh\""))?;
    passes(&repo, "run.sh", &script(". /etc/os-release-of-another"))?;
    let nvm = |home: &str| {
        script(&format!(
            "export NVM_DIR=\"{home}/.nvm\"\n[ -s \"$NVM_DIR/nvm.sh\" ] && . \"$NVM_DIR/nvm.sh\""
        ))
    };
    passes(&repo, "run.sh", &nvm("$HOME"))?;
    stops(&repo, "run.sh", &nvm("tools"), "run.sh:4 SC1091")?;
    let line = "cd \"$HOME/x\" && source ./none.sh";
    stops(&repo, "run.sh", &script(line), "run.sh:3 SC1091")?;
    stops(
        &repo,
        "run.sh",
        &script("source lib/none.sh"),
        "run.sh:3 SC1091",
    )
}

#[test]
fn a_script_that_reads_a_deleted_or_moved_one_is_a_finding() -> Tested {
    let caller = "#!/usr/bin/env bash\nset -eu\n# shellcheck source=lib.sh\nsource \"$(dirname \"$0\")/lib.sh\"\nlog hi\n";
    let library = "#!/usr/bin/env bash\nlog() { echo \"$1\"; }\n";
    let other = "#!/usr/bin/env bash\nrm $1 # lib.sh\n";
    let files = [("lib.sh", library), ("run.sh", caller), ("other.sh", other)];
    let repo = project("faults-moved", &files)?;
    git(&repo.root, &["mv", "lib.sh", "log.sh"])?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["run.sh:4 SC1091"]);
    assert!(!heard.contains("other.sh:"), "{heard}");
    fs::remove_file(repo.root.join("run.sh"))?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn a_switch_off_that_came_with_a_moved_file_is_old() -> Tested {
    let old = "#!/bin/sh\n# shellcheck disable=SC2086\ncat $1\necho one\necho two\n";
    let python = "import os  # noqa: F401\n\nONE = 1\nTWO = 2\nTHREE = 3\n";
    let repo = project("faults-renamed", &[("a.sh", old), ("a.py", python)])?;
    git(&repo.root, &["mv", "a.sh", "b.sh"])?;
    said(&repo, "check", 0)?;
    git(&repo.root, &["mv", "a.py", "b.py"])?;
    has(
        &said(&repo, "check", 0)?,
        &["py-lint: 1 old finding", "b.py:1 F401"],
    );
    git(&repo.root, &["mv", "b.py", "a.py"])?;
    write(
        &repo.root,
        "b.sh",
        &format!("{old}# shellcheck disable=SC2162\nread -r x; echo \"$x\"\n"),
    )?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["b.sh:6 switch-off"]);
    assert!(!heard.contains("b.sh:2"), "{heard}");
    Ok(())
}

#[test]
fn a_comment_that_asks_for_more_or_only_names_a_tool_is_no_switch_off() -> Tested {
    let repo = project("faults-words", &[])?;
    let kept = [
        "pyright: strict",
        "pyright: reportMissingImports=error",
        "mypy: strict",
        "mypy: disallow-untyped-defs, warn-return-any",
        "mypy: ignore-errors=false",
        "mypy: no-implicit-optional",
        "Ruff: this file keeps the usual names.",
        "mypy: this file is easy to read, with no trick",
    ];
    let stopped = [
        "pyright: basic",
        "pyright: ignore",
        "pyright: strict, reportMissingImports=false",
        "pyright: ignore[reportMissingImports]",
        "mypy: ignore-errors",
        "mypy: disallow_untyped_defs = False",
        "mypy: disable-error-code=\"misc\"",
        "mypy: allow-untyped-defs",
        "ruff: noqa",
        "ruff: isort: skip_file",
        "ruff: disable[F401]",
        "flake8: noqa",
    ];
    for (at, words) in kept.iter().enumerate() {
        write(
            &repo.root,
            &format!("kept{at}.py"),
            &format!("# {words}\nprint(1)\n"),
        )?;
    }
    said(&repo, "check", 0)?;
    let mut wanted = BTreeSet::new();
    for (at, words) in stopped.iter().enumerate() {
        let file = format!("stopped{at}.py");
        write(&repo.root, &file, &format!("# {words}\nprint(1)\n"))?;
        wanted.insert(file);
    }
    let heard = said(&repo, "check", 1)?;
    let named = heard.lines().filter_map(|line| {
        let (file, _) = line.split_once(":1 switch-off")?;
        Some(file.to_owned())
    });
    assert_eq!(named.collect::<BTreeSet<_>>(), wanted, "{heard}");
    Ok(())
}

#[test]
fn a_template_of_a_script_is_named_and_not_judged() -> Tested {
    let repo = project("faults-template", &[])?;
    let text = "#!/usr/bin/env bash\n%{ for name in names }\necho \"${name}\"\n%{ endfor }\n";
    for file in [
        "user-data.sh.tftpl",
        "entry.sh.j2",
        "run.tmpl",
        "a.sh.template",
        "a.sh.gotmpl",
        "a.sh.liquid",
        "a.sh.njk",
        "a.sh.snap",
    ] {
        let heard = passes(&repo, file, text)?;
        has(&heard, &["not judged by any job for its language: Shell"]);
    }
    stops(&repo, "run.prod", text, "run.prod:2 SC1083")
}

#[test]
fn packages_beside_a_list_count_for_the_code_in_a_folder_below() -> Tested {
    let site = "backend/.venv/lib/python3.12/site-packages/paint";
    let files = [
        (".gitignore", ".venv\n"),
        ("backend/requirements.txt", "paint\n"),
        ("backend/app/__init__.py", ""),
    ];
    let repo = project("faults-app", &files)?;
    write(
        &repo.root,
        "backend/.venv/pyvenv.cfg",
        "version_info = 3.12\n",
    )?;
    write(
        &repo.root,
        &format!("{site}/__init__.py"),
        "def draw() -> int:\n    return 1\n",
    )?;
    write(&repo.root, &format!("{site}/py.typed"), "")?;
    let file = "backend/app/main.py";
    passes(&repo, file, "from paint import draw\n\nprint(draw())\n")?;
    stops(
        &repo,
        file,
        "from pain import draw\n\nprint(draw())\n",
        "missing-import",
    )
}

#[test]
fn a_workflow_that_starts_a_deleted_or_moved_file_is_a_finding() -> Tested {
    let action = "name: A\ndescription: A\nruns:\n  using: node24\n  main: dist/index.js\n";
    let flow = "name: T\non:\n  push:\n    paths: [scripts/other.sh]\njobs:\n  t:\n    steps:\n      - uses: ./.github/actions/a\n      # scripts/deploy.sh\n      - run: ./scripts/deploy.sh one\n";
    let script = "#!/usr/bin/env bash\necho hi\n";
    let files = [
        (".github/actions/a/action.yml", action),
        (".github/actions/a/dist/index.js", "// one\n"),
        (".github/workflows/t.yml", flow),
        ("scripts/deploy.sh", script),
        ("scripts/other.sh", script),
    ];
    let repo = project("faults-started", &files)?;
    let lost = |line: &str, file: &str| {
        format!("{line} lost-file: this starts {file}, which the change took away")
    };
    let flow = ".github/workflows/t.yml";
    for (file, wanted) in [
        (".github/actions/a/action.yml", format!("{flow}:8")),
        (
            ".github/actions/a/dist/index.js",
            ".github/actions/a/action.yml:5".to_owned(),
        ),
        ("scripts/deploy.sh", format!("{flow}:10")),
    ] {
        let text = fs::read(repo.root.join(file))?;
        fs::remove_file(repo.root.join(file))?;
        let heard = said(&repo, "check", 1)?;
        has(&heard, &[&lost(&wanted, file)]);
        assert_eq!(heard.matches("lost-file").count(), 1, "{heard}");
        fs::write(repo.root.join(file), text)?;
    }
    fs::remove_file(repo.root.join("scripts/other.sh"))?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn a_deleted_file_that_a_build_writes_or_that_a_command_only_names_is_not_lost() -> Tested {
    let flow = "name: T\non: push\npermissions: {}\njobs:\n  t:\n    runs-on: ubuntu-24.04\n    steps:\n      - run: |\n          echo \"no scripts/a.sh here\"\n          if [ -e scripts/a.sh ]; then exit 1; fi\n          test ! -e scripts/a.sh\n          make build\n          node tools/x.js\n          node dist/y.js\n      - run: node make.js > note.txt && echo A=1 > .env && . .env\n      - run: npx eslint . -o report.json && node report.json\n      - run: npm run tools\n      - run: rm -f note.txt\n";
    let repo = project(
        "faults-built",
        &[
            (".github/workflows/t.yml", flow),
            ("scripts/a.sh", "#!/usr/bin/env bash\necho hi\n"),
            ("tools/x.js", "// one\n"),
            ("dist/y.js", "// one\n"),
            (".env", "A=1\n"),
            ("report.json", "{}\n"),
            ("note.txt", "one\n"),
        ],
    )?;
    for file in [
        "scripts/a.sh",
        "tools/x.js",
        "dist/y.js",
        ".env",
        "report.json",
        "note.txt",
    ] {
        fs::remove_file(repo.root.join(file))?;
    }
    let lost = ".github/workflows/t.yml:13 lost-file: this starts tools/x.js";
    let heard = said(&repo, "check", 1)?;
    has(&heard, &[lost]);
    assert_eq!(heard.matches("lost-file").count(), 1, "{heard}");
    let hidden = fs::read_to_string(repo.root.join(".gitignore")).unwrap_or_default();
    write(&repo.root, ".gitignore", &format!("{hidden}tools/\n"))?;
    said(&repo, "check", 0)?;
    Ok(())
}

#[test]
fn a_file_that_a_step_starts_is_known_by_each_usual_way_to_name_it() -> Tested {
    let step = |run: &str| {
        format!(
            "name: T\non: push\npermissions: {{}}\njobs:\n  t:\n    runs-on: ubuntu-24.04\n    steps:\n      - {run}\n"
        )
    };
    let action = |run: &str| {
        format!(
            "name: A\ndescription: A\nruns:\n  using: composite\n  steps:\n    - shell: bash\n      run: {run}\n"
        )
    };
    let flow = ".github/workflows/t.yml";
    let own = ".github/actions/a/action.yml";
    let cases = [
        (
            flow,
            step("run: bash \"$GITHUB_WORKSPACE/tools/a.sh\""),
            "tools/a.sh",
        ),
        (
            flow,
            step("run: ${{ github.workspace }}/tools/a.sh"),
            "tools/a.sh",
        ),
        (flow, step("run: cd tools && ./a.sh"), "tools/a.sh"),
        (flow, step("run: '! ./tools/a.sh'"), "tools/a.sh"),
        (
            flow,
            step("run: A=1 sudo bash tools/a.sh one"),
            "tools/a.sh",
        ),
        (flow, step("run: chmod +x tools/a.sh"), "tools/a.sh"),
        (flow, step("run: X=$(./tools/a.sh)"), "tools/a.sh"),
        (
            flow,
            step("run: node --import tsx tools/a.ts"),
            "tools/a.ts",
        ),
        (
            flow,
            step("run: python -m pip install -r tools/a.txt"),
            "tools/a.txt",
        ),
        (
            flow,
            step("run: ./a.sh\n        working-directory: tools"),
            "tools/a.sh",
        ),
        (flow, step("uses: ./"), "action.yml"),
        (
            own,
            action("${{ github.action_path }}/run.sh"),
            ".github/actions/a/run.sh",
        ),
        (
            own,
            action("bash \"$GITHUB_ACTION_PATH/run.sh\""),
            ".github/actions/a/run.sh",
        ),
    ];
    let mut repo = project("faults-ways", &[])?;
    for (file, text, lost) in &cases {
        let base = repo.base.clone();
        let content = if *lost == "action.yml" {
            action("echo hi")
        } else {
            "echo hi\n".to_owned()
        };
        write(&repo.root, file, text)?;
        write(&repo.root, lost, &content)?;
        git(&repo.root, &["add", "-A"])?;
        git(&repo.root, &["commit", "-qm", "one"])?;
        repo.base = git(&repo.root, &["rev-parse", "HEAD"])?.trim().to_owned();
        fs::remove_file(repo.root.join(lost))?;
        let heard = said(&repo, "check", 1)?;
        assert!(heard.contains("lost-file"), "{text}: {heard}");
        git(&repo.root, &["reset", "-q", "--hard", &base])?;
        repo.base = base;
    }
    Ok(())
}

#[test]
fn a_program_before_the_one_that_starts_a_deleted_file_hides_nothing() -> Tested {
    let started = [
        "poetry run python tools/1.py",
        "pipenv run python tools/2.py",
        "timeout 60 bash tools/3.sh",
        "sudo -E bash tools/4.sh",
        "xvfb-run -a npx tsx tools/5.ts",
        "retry 3 ./tools/6.sh",
        "coverage run tools/7.py",
        "pnpm tsx tools/8.ts",
        "pnpm exec tsx tools/9.ts",
        "npm exec tsx tools/10.ts",
        "python3.12 tools/11.py",
        "uv run --with x python tools/12.py",
        "bash -euo pipefail tools/13.sh",
        "dart run tools/14.dart",
        "dart tools/15.dart",
        "go run ./tools/16.go",
        "swift tools/17.swift",
        "python -m pytest tools/18.py",
        "pytest tools/19.py",
        "bash tools/build/20.sh",
        "./build/21.sh",
    ];
    let named = [
        "echo run ./tools/30.sh",
        "deploy --log ./tools/31.log",
        "npx eslint tools/32.js",
        "node tools/keep.js tools/33.js",
        "test -f ./tools/34.sh",
    ];
    let mut flow = "name: T\non: push\npermissions: {}\njobs:\n  t:\n    runs-on: ubuntu-24.04\n    steps:\n      - uses: ./.github/actions/build\n".to_owned();
    let file_of = |run: &str| {
        let words = run.split_whitespace();
        let last = words.last().unwrap_or_default();
        last.trim_start_matches("./").to_owned()
    };
    let action = ".github/actions/build/action.yml";
    let mut files = vec![action.to_owned(), "tools/keep.js".to_owned()];
    for run in started.iter().chain(&named) {
        flow.push_str(&format!("      - run: {run}\n"));
        files.push(file_of(run));
    }
    let flow_file = ".github/workflows/t.yml";
    let mut project_files: Vec<(&str, &str)> =
        files.iter().map(|file| (&**file, "one\n")).collect();
    project_files.push((flow_file, &flow));
    let repo = project("faults-before", &project_files)?;
    for file in files.iter().filter(|file| !file.contains("keep")) {
        fs::remove_file(repo.root.join(file))?;
    }
    let heard = said(&repo, "check", 1)?;
    let lost =
        |line: usize, file: &str| format!("{flow_file}:{line} lost-file: this starts {file},");
    has(&heard, &[&lost(8, action)]);
    for (run, line) in started.iter().zip(9..) {
        assert!(heard.contains(&lost(line, &file_of(run))), "{run}: {heard}");
    }
    let count = heard.matches("lost-file").count();
    assert_eq!(count, started.len() + 1, "{heard}");
    Ok(())
}

#[test]
fn a_script_that_finds_its_source_from_a_folder_above_is_right() -> Tested {
    let library = "#!/usr/bin/env bash\necho hi\n";
    let caller = |file: &str| {
        format!(
            "#!/usr/bin/env bash\nAPP=\"$(cd \"$(dirname \"$0\")/..\" && pwd)\"\nsource \"$APP/{file}\"\n"
        )
    };
    let own = caller("util.sh");
    let files = [
        ("old/util.sh", library),
        ("apps/x/util.sh", library),
        ("apps/x/scripts/run.sh", own.as_str()),
        ("caller.sh", "#!/usr/bin/env bash\nsource old/util.sh\n"),
    ];
    let repo = project("faults-near", &files)?;
    passes(&repo, "apps/x/scripts/new.sh", &own)?;
    let missing = "apps/x/scripts/new.sh:3 SC1091";
    stops(&repo, "apps/x/scripts/new.sh", &caller("none.sh"), missing)?;
    fs::remove_file(repo.root.join("old/util.sh"))?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["caller.sh:2 SC1091"]);
    assert!(!heard.contains("run.sh:"), "{heard}");
    Ok(())
}

/// GitHub lets a job with no limit run for 6 hours, then cancels it with no word.
#[test]
fn a_new_job_with_no_time_limit_stops_and_an_old_one_or_a_called_workflow_does_not() -> Tested {
    let old = "name: Old\non: push\npermissions: {}\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo a\n";
    let repo = project("faults-job-limit", &[(".github/workflows/old.yml", old)])?;
    let file = ".github/workflows/new.yml";
    let head = "name: T\non: push\npermissions: {}\njobs:\n  t:\n    runs-on: ubuntu-latest\n";
    let run = "    steps:\n      - run: echo hi\n";
    stops(
        &repo,
        file,
        &format!("{head}{run}"),
        "new.yml:5 job-time-limit: this job has no `timeout-minutes`; GitHub waits 6 hours (workflows)",
    )?;
    passes(&repo, file, &format!("{head}    timeout-minutes: 5\n{run}"))?;
    let other = "name: C\non: workflow_call\npermissions: {}\njobs:\n  c:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps:\n      - run: echo c\n";
    write(&repo.root, ".github/workflows/called.yml", other)?;
    let called = "name: T\non: push\npermissions: {}\njobs:\n  t:\n    uses: ./.github/workflows/called.yml\n";
    passes(&repo, file, called)?;
    write(
        &repo.root,
        ".github/workflows/old.yml",
        &format!("{old}      - run: echo b\n"),
    )?;
    let heard = said(&repo, "check", 0)?;
    assert!(!heard.contains("new.yml"), "{heard}");
    // An old job is no finding, so it is not named as an old finding left out either.
    assert!(!heard.contains("job-time-limit"), "{heard}");
    let second = "  b:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo b\n";
    write(
        &repo.root,
        ".github/workflows/old.yml",
        &format!("{old}{second}"),
    )?;
    has(&said(&repo, "check", 1)?, &["old.yml:9 job-time-limit: "]);
    Ok(())
}

/// A job with no limit that only moved into a new workflow is no new job.
#[test]
fn a_job_moved_unchanged_into_a_new_workflow_stays_old() -> Tested {
    let head = "name: C\non: push\npermissions: {}\njobs:\n";
    let lint = "  lint:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps:\n      - run: echo lint\n";
    let build = "  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo build\n";
    let old = format!("{head}{lint}{build}");
    let repo = project("faults-job-split", &[(".github/workflows/ci.yml", &old)])?;
    write(
        &repo.root,
        ".github/workflows/ci.yml",
        &format!("{head}{lint}"),
    )?;
    write(
        &repo.root,
        ".github/workflows/build.yml",
        &format!("{head}{build}"),
    )?;
    let heard = said(&repo, "check", 0)?;
    assert!(!heard.contains("job-time-limit"), "{heard}");
    // The whole old file moved away, and a new one stands at its path.
    fs::remove_file(repo.root.join(".github/workflows/build.yml"))?;
    write(&repo.root, ".github/workflows/old.yml", &old)?;
    let new = "name: New\non: pull_request\npermissions:\n  contents: read\njobs:\n  n:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps:\n      - run: echo n\n";
    write(&repo.root, ".github/workflows/ci.yml", new)?;
    let heard = said(&repo, "check", 0)?;
    assert!(!heard.contains("job-time-limit"), "{heard}");
    // A job of the same name with other steps is a new one.
    fs::remove_file(repo.root.join(".github/workflows/old.yml"))?;
    write(
        &repo.root,
        ".github/workflows/ci.yml",
        &format!("{head}{lint}"),
    )?;
    let other = build.replace("echo build", "echo other");
    write(
        &repo.root,
        ".github/workflows/build.yml",
        &format!("{head}{other}"),
    )?;
    has(&said(&repo, "check", 1)?, &["build.yml:5 job-time-limit: "]);
    Ok(())
}

/// A job that is copied, and still stands in the workflow it came from, is a new job.
#[test]
fn a_job_copied_into_a_new_workflow_is_a_new_one() -> Tested {
    let head = "name: C\non: push\npermissions: {}\njobs:\n";
    let test = "  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo test\n";
    let old = format!("{head}{test}");
    let repo = project("faults-job-copied", &[(".github/workflows/ci.yml", &old)])?;
    let edited = old.replace("on: push", "on: pull_request");
    write(&repo.root, ".github/workflows/ci.yml", &edited)?;
    write(&repo.root, ".github/workflows/nightly.yml", &old)?;
    has(
        &said(&repo, "check", 1)?,
        &["nightly.yml:5 job-time-limit: "],
    );
    // A limit on the job that stays does not make the copy an old one.
    let limited = format!("{edited}    timeout-minutes: 5\n");
    write(&repo.root, ".github/workflows/ci.yml", &limited)?;
    has(
        &said(&repo, "check", 1)?,
        &["nightly.yml:5 job-time-limit: "],
    );
    Ok(())
}

/// A workflow moved aside for a new one at its path keeps its old jobs old.
#[test]
fn a_workflow_moved_aside_for_a_new_one_keeps_its_old_jobs_old() -> Tested {
    let old = "name: Old\non: push\npermissions: {}\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo a\n";
    let repo = project("faults-job-moved", &[(".github/workflows/a.yml", old)])?;
    write(&repo.root, ".github/workflows/b.yml", old)?;
    let new = "name: New\non: pull_request\npermissions:\n  contents: read\njobs:\n  n:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo n\n";
    write(&repo.root, ".github/workflows/a.yml", new)?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["a.yml:6 job-time-limit: "]);
    assert!(!heard.contains("b.yml"), "{heard}");
    Ok(())
}
