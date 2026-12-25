//! Faults that an old file of another language has already: they stop no edit beside them, and a new one still does.

mod command;
mod language_repo;
mod scratch;
mod support;

use language_repo::{Repo, git, has, project, said, workflow};
use std::error::Error;
use std::fs;
use support::write;

type Tested = Result<(), Box<dyn Error>>;

/// Lint, format and type faults on lines 1, 5, 8 and 10.
const SCRIPT: &str = "import json, os\n\n\ndef load(path):\n    return eval(open( path ).read())\n\n\nRATE: int = \"one\"\nMORE = 1\nNAMES = { 'a':1 }\n";
const MANIFEST: (&str, &str) = (
    "pyproject.toml",
    "[project]\nname = \"shop\"\nversion = \"1\"\nrequires-python = \">=3.12\"\n",
);

fn old(name: &str) -> Result<Repo, Box<dyn Error>> {
    project(name, &[MANIFEST, ("tool.py", SCRIPT)])
}

fn edit(repo: &Repo, file: &str, from: &str, to: &str) -> Tested {
    let text = fs::read_to_string(repo.root.join(file))?;
    assert!(text.contains(from), "no {from:?} in {text}");
    write(&repo.root, file, &text.replacen(from, to, 1))
}

fn lacks(said: &str, parts: &[&str]) {
    for part in parts {
        assert!(!said.contains(part), "{part:?} in {said}");
    }
}

#[test]
fn old_faults_of_a_python_file_stop_no_edit_and_are_counted() -> Tested {
    let repo = old("old-python")?;
    edit(&repo, "tool.py", "MORE = 1", "MORE = 2")?;
    let heard = said(&repo, "check", 0)?;
    has(
        &heard,
        &[
            "0 failed",
            "py-lint: 6 old findings",
            "py-types: 2 old findings",
            "py-format: 1 old finding",
            "tool.py:1 F401",
        ],
    );
    edit(
        &repo,
        "tool.py",
        "import json",
        "# One more line.\nimport json",
    )?;
    has(&said(&repo, "check", 0)?, &["py-lint: 6 old findings"]);
    Ok(())
}

#[test]
fn a_fault_on_a_changed_line_of_an_old_python_file_stops() -> Tested {
    let repo = old("old-python-new")?;
    edit(&repo, "tool.py", "MORE = 1", "MORE: str = eval( \"1\" )")?;
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &["tool.py:9 S307", "tool.py:9 unformatted", "hard-eng format"],
    );
    lacks(&heard, &["tool.py:5 S307:", "tool.py:8 bad-assignment:"]);
    said(&repo, "format", 0)?;
    let text = fs::read_to_string(repo.root.join("tool.py"))?;
    let wanted = SCRIPT.replace("MORE = 1", "MORE: str = eval(\"1\")");
    assert_eq!(text, wanted, "only the changed line gets the format");
    lacks(&said(&repo, "check", 1)?, &["unformatted: "]);
    edit(&repo, "tool.py", "MORE: str = eval(\"1\")", "MORE: str = 1")?;
    has(&said(&repo, "check", 1)?, &["tool.py:9 bad-assignment"]);
    Ok(())
}

#[test]
fn a_fault_that_the_change_causes_in_an_old_line_stops() -> Tested {
    let text = "import json\n\n\ndef load(text: str) -> object:\n    return json.loads(text)\n\n\nSIZE: object = load(\"1\")\n";
    let repo = project("old-python-cause", &[MANIFEST, ("tool.py", text)])?;
    edit(&repo, "tool.py", "json.loads(text)", "text")?;
    has(&said(&repo, "check", 1)?, &["tool.py:1 F401"]);
    edit(&repo, "tool.py", "import json\n\n\n", "")?;
    edit(&repo, "tool.py", "text: str", "text: int")?;
    has(&said(&repo, "check", 1)?, &["tool.py:5 bad-argument-type"]);
    Ok(())
}

#[test]
fn one_more_equal_fault_and_a_copied_line_with_a_fault_stop() -> Tested {
    let text = "def one(text: str) -> object:\n    return eval(text)\n\n\nSIZE = 1\n";
    let repo = project("old-python-copy", &[MANIFEST, ("tool.py", text)])?;
    let copied =
        format!("{text}\n\ndef two(text: str) -> object:\n    return eval(text)\n\n\nMORE = 1\n");
    write(&repo.root, "tool.py", &copied)?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["tool.py:9 S307", "py-lint: 1 old finding"]);
    lacks(&heard, &["tool.py:2 S307:"]);
    Ok(())
}

#[test]
fn a_function_that_crosses_a_limit_stops_and_one_that_was_over_it_does_not() -> Tested {
    let branches = |count: usize| {
        let mut text = "def pick(size: int) -> int:\n".to_owned();
        for number in 0..count {
            text.push_str(&format!(
                "    if size == {number}:\n        return {number}\n"
            ));
        }
        text + "    return size\n"
    };
    let repo = project("old-python-worse", &[MANIFEST, ("tool.py", &branches(14))])?;
    for count in [13, 15] {
        write(&repo.root, "tool.py", &branches(count))?;
        has(&said(&repo, "check", 0)?, &["left out: tool.py:1 C901"]);
    }
    let repo = project("old-python-limit", &[MANIFEST, ("tool.py", &branches(9))])?;
    write(&repo.root, "tool.py", &branches(10))?;
    has(&said(&repo, "check", 1)?, &["tool.py:1 C901"]);
    Ok(())
}

#[test]
fn an_old_python_file_that_only_got_the_format_or_a_new_place_stops_nothing() -> Tested {
    let repo = old("old-python-format")?;
    let tidy = "import json, os\n\n\ndef load(path):\n    return eval(open(path).read())\n\n\nRATE: int = \"one\"\nMORE = 2\nNAMES = {\"a\": 1}\n";
    write(&repo.root, "tool.py", tidy)?;
    has(&said(&repo, "check", 0)?, &["py-lint: 6 old findings"]);
    write(&repo.root, "tool.py", SCRIPT)?;
    git(&repo.root, &["mv", "tool.py", "script.py"])?;
    has(&said(&repo, "check", 0)?, &["script.py:1 F401"]);
    fs::copy(repo.root.join("script.py"), repo.root.join("tool.py"))?;
    has(&said(&repo, "check", 1)?, &["script.py:1 F401: "]);
    Ok(())
}

#[test]
fn a_new_file_and_a_file_that_was_in_the_format_get_no_old_faults() -> Tested {
    let neat = "ONE = 1\nTWO = 2\n";
    let repo = project("old-python-neat", &[MANIFEST, ("tool.py", neat)])?;
    write(&repo.root, "tool.py", "ONE = 1\n\n\n\n\nTWO = 2\n")?;
    has(&said(&repo, "check", 1)?, &["tool.py", "unformatted"]);
    write(&repo.root, "tool.py", neat)?;
    write(&repo.root, "new.py", SCRIPT)?;
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &["new.py:1 F401", "new.py:5 S307", "new.py:8 bad-assignment"],
    );
    lacks(&heard, &["old finding"]);
    Ok(())
}

const WORKFLOW: &str = "name: tests\non: pull_request_target\njobs:\n  tests:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: |\n          echo one\n          cat $HOME/a b\n          echo two\n";

#[test]
fn old_faults_of_a_workflow_stop_no_edit_and_a_new_one_does() -> Tested {
    let file = ".github/workflows/tests.yml";
    let action = "name: own\ndescription: Own steps\nruns:\n  using: composite\n  steps:\n    - run: cat $HOME/a b\n      shell: bash\n    - run: echo one\n      shell: bash\n";
    let own = ".github/actions/own/action.yml";
    let repo = project("old-workflow", &[(file, WORKFLOW), (own, action)])?;
    edit(&repo, file, "echo two", "echo three")?;
    edit(&repo, own, "echo one", "echo two")?;
    has(
        &said(&repo, "check", 0)?,
        &["0 failed", "workflows: ", "old findings"],
    );
    edit(&repo, file, "echo one", "cat $HOME/c d")?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["SC2086"]);
    lacks(&heard, &["dangerous-triggers:", "unpinned-uses:"]);
    edit(&repo, file, "cat $HOME/c d", "echo one")?;
    edit(
        &repo,
        file,
        "      - run: |",
        "      - uses: actions/cache@v4\n      - run: |",
    )?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["tests.yml:8 unpinned-uses"]);
    lacks(&heard, &["tests.yml:7 unpinned-uses:"]);
    write(&repo.root, file, WORKFLOW)?;
    let neat = workflow("run: echo one", "ubuntu-latest");
    write(&repo.root, ".github/workflows/new.yml", &neat)?;
    has(&said(&repo, "check", 0)?, &["0 failed"]);
    Ok(())
}

#[test]
fn old_faults_of_a_shell_script_stop_no_edit_and_a_new_one_does() -> Tested {
    let text = "#!/bin/bash\ncat $1\necho one\n";
    let repo = project("old-shell", &[("tool.sh", text)])?;
    edit(&repo, "tool.sh", "echo one", "echo two")?;
    has(&said(&repo, "check", 0)?, &["shell: 1 old finding"]);
    edit(&repo, "tool.sh", "echo two", "cat $2")?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["tool.sh:3 SC2086", "shell: 1 old finding"]);
    Ok(())
}

/// Commits the present files as the base.
fn based(repo: &mut Repo) -> Tested {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "more"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

#[test]
fn an_old_type_fault_stays_old_beside_lists_and_links_and_one_of_a_package_does_not() -> Tested {
    let text = "from paint import mix\n\nNAME: str = mix(1)\nPLAIN: int = \"a\"\nMORE = 1\n";
    let files = [
        MANIFEST,
        (".gitignore", ".venv\n"),
        ("tool.py", text),
        ("notes.txt", "One note for all of us.\n"),
        ("requirements.txt", "paint==1\n"),
        ("lib/one.py", "ONE = 1\n"),
    ];
    let mut repo = project("old-types-lists", &files)?;
    std::os::unix::fs::symlink("lib", repo.root.join("linked"))?;
    based(&mut repo)?;
    write(&repo.root, ".venv/pyvenv.cfg", "version_info = 3.12\n")?;
    let package = ".venv/lib/python3.12/site-packages/paint";
    let mix = "def mix(one: int) -> int: ...\n";
    write(&repo.root, &format!("{package}/__init__.py"), mix)?;
    write(&repo.root, &format!("{package}/py.typed"), "")?;
    edit(&repo, "tool.py", "MORE = 1", "MORE = 2")?;
    edit(&repo, "notes.txt", "One note", "Two notes")?;
    edit(&repo, "pyproject.toml", "\"1\"", "\"2\"")?;
    has(&said(&repo, "check", 0)?, &["py-types: 2 old findings"]);
    edit(&repo, "requirements.txt", "1", "2")?;
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &["tool.py:3 bad-assignment: ", "py-types: 1 old finding"],
    );
    lacks(&heard, &["tool.py:4 bad-assignment: "]);
    Ok(())
}

#[test]
fn a_check_writes_no_file_of_the_project() -> Tested {
    let size = "def size() -> int:\n    return 1\n";
    let far = "from lib import size\n\nWIDE: int = size( )\n";
    let files = [
        MANIFEST,
        (".gitignore", "/data\n"),
        ("lib.py", size),
        ("pkg/far.py", far),
        ("tool.py", SCRIPT),
        ("other/x.txt", "own\n"),
        ("place", "a file\n"),
    ];
    let mut repo = project("old-untouched", &files)?;
    write(&repo.root, "data/x.txt", "text of the base\n")?;
    git(&repo.root, &["add", "-f", "data/x.txt"])?;
    based(&mut repo)?;
    let place = repo.root.join("pkg/far.py");
    let since = fs::metadata(&place)?.modified()?;
    fs::remove_dir_all(repo.root.join("data"))?;
    std::os::unix::fs::symlink("other", repo.root.join("data"))?;
    fs::remove_file(repo.root.join("place"))?;
    write(&repo.root, "place/one.txt", "a folder now\n")?;
    edit(&repo, "tool.py", "MORE = 1", "MORE = 2")?;
    has(
        &said(&repo, "check", 0)?,
        &["py-lint: 6 old findings", "py-types: 2 old"],
    );
    write(
        &repo.root,
        "lib.py",
        "def size() -> str:\n    return \"1\"\n",
    )?;
    has(&said(&repo, "check", 1)?, &["pkg/far.py:3 bad-assignment"]);
    assert_eq!(fs::read_to_string(&place)?, far);
    assert_eq!(fs::metadata(&place)?.modified()?, since);
    assert_eq!(fs::read_to_string(repo.root.join("other/x.txt"))?, "own\n");
    Ok(())
}

#[test]
fn the_format_of_a_change_leaves_the_old_function_beside_it_alone() -> Tested {
    let old = "def load( path ):\n    return path\nLAST = 1\n";
    let base = format!("FIRST = 1\n{old}");
    let repo = project("old-format-part", &[MANIFEST, ("tool.py", &base)])?;
    let list = "FIRST = [\n 1,\n 2]\n";
    write(&repo.root, "tool.py", &format!("{list}{old}"))?;
    has(&said(&repo, "check", 1)?, &["tool.py:1 unformatted: "]);
    said(&repo, "format", 0)?;
    let text = fs::read_to_string(repo.root.join("tool.py"))?;
    assert!(text.starts_with("FIRST = [1, 2]\n"), "{text}");
    assert!(text.contains(old), "{text}");
    has(&said(&repo, "check", 0)?, &["py-lint: 2 old findings"]);
    let half = format!("{base}\n\ndef more(path):\n    return path\n");
    write(&repo.root, "tool.py", &half)?;
    git(&repo.root, &["add", "-A"])?;
    let tidy = half.replace("load( path )", "load(path)");
    write(&repo.root, "tool.py", &tidy)?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["ANN001", "more", "py-lint: 2 old findings"]);
    Ok(())
}

#[test]
fn the_imports_that_a_change_adds_move_no_line_of_the_format() -> Tested {
    let base = "import json\n\nprint(json)\nONE = { 'a':1 }\n";
    let repo = project("old-format-imports", &[MANIFEST, ("tool.py", base)])?;
    let now =
        "import json\nimport bisect\n\nprint(json, bisect)\nONE = { 'a':1 }\nTWO = { 'b':2 }\n";
    write(&repo.root, "tool.py", now)?;
    said(&repo, "format", 0)?;
    let text =
        "import bisect\nimport json\n\nprint(json, bisect)\nONE = { 'a':1 }\nTWO = {\"b\": 2}\n";
    assert_eq!(fs::read_to_string(repo.root.join("tool.py"))?, text);
    said(&repo, "check", 0)?;
    Ok(())
}
