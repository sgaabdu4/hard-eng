//! Faults that an old file of another language has already: they stop no edit beside them, and a new one still does.

mod command;
mod language_repo;
mod scratch;
mod support;

use language_repo::{Repo, git, has, project, said, workflow};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};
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
    let neat = "print(1)\nprint(2)\n";
    let repo = project("old-python-neat", &[MANIFEST, ("tool.py", neat)])?;
    write(&repo.root, "tool.py", "print(1)\n\n\n\n\nprint(2)\n")?;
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
fn a_workflow_moved_away_for_a_new_file_at_its_place_keeps_its_old_faults_old() -> Tested {
    let ci = ".github/workflows/ci.yml";
    let own = ".github/workflows/project.yml";
    let switched = "echo two\n          # shellcheck disable=SC2015\n          echo three\n";
    let old = WORKFLOW.replace("echo two\n", switched);
    let repo = project("old-workflow-moved", &[(ci, &old)])?;
    git(&repo.root, &["mv", ci, own])?;
    let neat = workflow("run: echo one", "ubuntu-latest");
    write(&repo.root, ci, &neat)?;
    let heard = said(&repo, "check", 0)?;
    has(&heard, &["0 failed", "old findings", "project.yml:"]);
    edit(&repo, own, "echo one", "cat $HOME/c d")?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["SC2086"]);
    lacks(
        &heard,
        &["dangerous-triggers:", "unpinned-uses:", "switch-off"],
    );
    write(&repo.root, ci, &old)?;
    write(&repo.root, own, &old)?;
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &["project.yml:2 dangerous-triggers", "switches a check off"],
    );
    Ok(())
}

/// The old place then holds more new lines than old ones, and the new file has most of the old ones.
#[test]
fn a_script_that_is_split_keeps_its_old_fault_and_a_second_one_is_new() -> Tested {
    let steps: String = (1..9)
        .map(|step| format!("step_{step}() {{ printf '%s\\n' \"part {step} of the work\"; }}\n"))
        .collect();
    let start = "#!/usr/bin/env bash\nset -euo pipefail\n";
    let fault = "target=$1\nrm $target\n";
    let repo = project("old-split", &[("a.sh", &format!("{start}{steps}{fault}"))])?;
    write(&repo.root, "b.sh", &format!("{start}{steps}"))?;
    let calls: String = (1..7)
        .map(|call| format!("printf '%s' 'call {call}'\n"))
        .collect();
    write(&repo.root, "a.sh", &format!("{start}{calls}{fault}"))?;
    has(
        &said(&repo, "check", 0)?,
        &["1 old finding", "a.sh:10 SC2086"],
    );
    // The new file has the old fault too now, and only one of the two is old.
    write(&repo.root, "b.sh", &format!("{start}{steps}{fault}"))?;
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &["a.sh:10 SC2086: Double quote", "left out: b.sh:12"],
    );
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

/// A turn end needs the instructions of Hard Eng and a main branch.
fn with_main(repo: &Repo) -> Tested {
    write(&repo.root, "AGENTS.md", &hard_eng::install::marked_block())?;
    let main = "refs/remotes/origin/main";
    git(&repo.root, &["remote", "add", "origin", "../remote.git"])?;
    git(&repo.root, &["update-ref", main, &repo.base])?;
    git(
        &repo.root,
        &["symbolic-ref", "refs/remotes/origin/HEAD", main],
    )?;
    Ok(())
}

fn turn_end(repo: &Repo, session: &str) -> Result<String, Box<dyn Error>> {
    let mut child = command::program()?
        .arg("hook")
        .current_dir(&repo.root)
        .env("CLAUDE_PROJECT_DIR", &repo.root)
        .env("XDG_DATA_HOME", &repo.data)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let input = serde_json::json!({
        "session_id": session,
        "transcript_path": "/transcripts/one.jsonl",
        "cwd": repo.root,
        "permission_mode": "default",
        "hook_event_name": "Stop",
        "stop_hook_active": false,
        "last_assistant_message": "Done.",
        "background_tasks": [],
        "session_crons": [],
    });
    let mut stdin = child.stdin.take().ok_or("stdin")?;
    stdin.write_all(input.to_string().as_bytes())?;
    drop(stdin);
    let out = child.wait_with_output()?;
    let heard = String::from_utf8([out.stdout, out.stderr].concat())?;
    Ok(heard)
}

/// How many answers of the shell job stand in the records of the turn ends.
fn shell_records(repo: &Repo) -> Result<usize, Box<dyn Error>> {
    let mut count = 0;
    for state in fs::read_dir(repo.data.join("hard-eng/records"))? {
        count += usize::from(state?.path().join("shell.json").is_file());
    }
    Ok(count)
}

#[test]
fn a_turn_end_reads_a_very_large_shell_script_quickly_and_the_check_reads_it_in_full() -> Tested {
    let dead = "stop() {\n  exit 1\n  echo never\n}\nstop\n";
    let words = "# a line of words\n".repeat(12_000);
    let large = format!("#!/bin/bash\n{words}echo one\n");
    let files = [
        ("big.sh", large.as_str()),
        ("reads.sh", "#!/bin/bash\n. ./big.sh\necho one\n"),
        (
            "far.sh",
            "#!/bin/bash\nsource \"$(cd \"$(dirname \"$0\")\" && pwd)/reads.sh\"\necho one\n",
        ),
        ("small.sh", "#!/bin/bash\n# goes with big.sh\necho one\n"),
        (
            "find.sh",
            "#!/bin/bash\n. /etc/big.sh\n. ./small.sh && find . -name big.sh # big.sh\necho one\n",
        ),
        (
            "none.sh",
            "#!/bin/bash\n# shellcheck source=/dev/null\n. ./big.sh\necho one\n",
        ),
        ("sub/lib.sh", "#!/bin/bash\necho two\n"),
        ("sub/beside.sh", "#!/bin/bash\n. ./lib.sh\necho one\n"),
        ("lib.sh", large.as_str()),
        (
            "own.sh",
            "#!/bin/bash\n# shellcheck extended-analysis=false\necho one\n",
        ),
    ];
    let repo = project("large-shell", &files)?;
    let edited = files.iter().filter(|(file, _)| !file.ends_with("lib.sh"));
    for (file, _) in edited {
        edit(&repo, file, "echo one\n", dead)?;
    }
    with_main(&repo)?;
    let heard = turn_end(&repo, "one")?;
    let small = ["small.sh:5 SC2317", "find.sh:8 SC2317", "none.sh:6 SC2317"];
    has(&heard, &small);
    has(&heard, &["sub/beside.sh:5 SC2317"]);
    let far = "far.sh:5 SC2317";
    lacks(&heard, &["big.sh:", "reads.sh:", far, "own.sh:"]);
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["big.sh:12004 SC2317", "reads.sh:7 SC2317"]);
    for (file, _) in &files {
        let text = fs::read_to_string(repo.root.join(file))?;
        write(&repo.root, file, &text.replace(dead, "echo one\n"))?;
    }
    // A plain number needs no quotes, and a turn end does not know that it is one.
    let number = "count=1\necho $count\n: ${count:=2}\n";
    edit(&repo, "big.sh", "echo one\n", number)?;
    let heard = turn_end(&repo, "two")?;
    has(&heard, &["Still owed: shell. Next step: run"]);
    lacks(&heard, &["SC2", "\"block\""]);
    // The quick reading is no proof for a push.
    assert_eq!(shell_records(&repo)?, 1, "{heard}");
    said(&repo, "check", 0)?;
    edit(&repo, "big.sh", "count=1\n", "count=`date`\nread count\n")?;
    has(&turn_end(&repo, "three")?, &["big.sh:12003 SC2162"]);
    has(&said(&repo, "check", 1)?, &["big.sh:12004 SC2086"]);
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
        ("distances.txt", "one.rule 5\nother.rule 40\n"),
        ("requirements.txt", "paint==1\n"),
        ("lib/one.py", "ONE = 1\n"),
        (".tools/ruff.toml", "line-length = 90\n"),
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
    git(&repo.root, &["mv", "distances.txt", "reach.txt"])?;
    edit(&repo, "pyproject.toml", "\"1\"", "\"2\"")?;
    fs::remove_file(repo.root.join(".tools/ruff.toml"))?;
    write(&repo.root, ".program/tool.lock", "version 1\n")?;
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
        "import json\nimport bisect\n\nprint(json, bisect)\nONE = { 'a':1 }\nprint({ 'b':2 })\n";
    write(&repo.root, "tool.py", now)?;
    said(&repo, "format", 0)?;
    let text =
        "import bisect\nimport json\n\nprint(json, bisect)\nONE = { 'a':1 }\nprint({\"b\": 2})\n";
    assert_eq!(fs::read_to_string(repo.root.join("tool.py"))?, text);
    said(&repo, "check", 0)?;
    Ok(())
}

/// The bytes and the time of the last write of each file and folder, without those of Git.
type Held = BTreeMap<PathBuf, (Option<Vec<u8>>, SystemTime)>;

fn held(root: &Path) -> Result<Held, Box<dyn Error>> {
    let mut found = Held::new();
    let mut left = vec![root.to_path_buf()];
    while let Some(folder) = left.pop() {
        for entry in fs::read_dir(&folder)? {
            let place = entry?.path();
            if place.ends_with(".git") {
                continue;
            }
            let about = fs::symlink_metadata(&place)?;
            let bytes = about.is_file().then(|| fs::read(&place)).transpose()?;
            if about.is_dir() {
                left.push(place.clone());
            }
            found.insert(place, (bytes, about.modified()?));
        }
    }
    Ok(found)
}

/// Old faults in each language, in changed files and in files that the change does not touch.
fn mixed(name: &str) -> Result<Repo, Box<dyn Error>> {
    let far = "from lib import size\n\nWIDE: int = size( )\nNAME: int = \"a\"\n";
    let files = [
        MANIFEST,
        ("lib.py", "def size() -> int:\n    return 1\n"),
        ("pkg/far.py", far),
        ("tool.py", SCRIPT),
        ("run/tool.sh", "#!/bin/bash\ncat $1\necho one\n"),
        (".github/workflows/tests.yml", WORKFLOW),
        (".github/workflows/other.yml", WORKFLOW),
    ];
    let repo = project(name, &files)?;
    edit(&repo, "tool.py", "MORE = 1", "MORE = 2")?;
    edit(&repo, "lib.py", "return 1", "return 2")?;
    edit(&repo, "run/tool.sh", "echo one", "echo two")?;
    edit(
        &repo,
        ".github/workflows/tests.yml",
        "echo two",
        "echo three",
    )?;
    Ok(repo)
}

#[test]
fn a_check_and_a_turn_end_change_no_file_of_the_project_and_no_time() -> Tested {
    let repo = mixed("old-times")?;
    let before = held(&repo.root)?;
    has(&said(&repo, "check", 0)?, &["py-lint: 6 old", "2 old"]);
    assert_eq!(held(&repo.root)?, before, "check");
    write(
        &repo.root,
        "lib.py",
        "def size() -> str:\n    return \"1\"\n",
    )?;
    with_main(&repo)?;
    let before = held(&repo.root)?;
    // The types are judged here with no limit, so that a busy machine does not end the turn end below at its ten seconds.
    has(&said(&repo, "check", 1)?, &["pkg/far.py:3 bad-assignment"]);
    assert_eq!(held(&repo.root)?, before, "check with a finding");
    let heard = turn_end(&repo, "one")?;
    has(&heard, &["pkg/far.py:3 bad-assignment"]);
    assert_eq!(held(&repo.root)?, before, "turn end");
    Ok(())
}

#[test]
fn a_check_that_is_killed_in_the_middle_leaves_the_project_as_it_was() -> Tested {
    let repo = mixed("old-killed")?;
    let before = held(&repo.root)?;
    let mut stopped = 0;
    for step in 1..=12 {
        let mut run = command::program()?
            .args(["check", "--base", &repo.base, "--records"])
            .arg(repo.records.join(step.to_string()))
            .env("XDG_DATA_HOME", &repo.data)
            .current_dir(&repo.root)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        std::thread::sleep(Duration::from_millis(60 * step));
        stopped += usize::from(run.try_wait()?.is_none());
        run.kill()?;
        run.wait()?;
        // A program that the check started can live a moment longer.
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(held(&repo.root)?, before, "killed after step {step}");
    }
    assert!(stopped > 3, "{stopped} runs were killed before their end");
    Ok(())
}

#[test]
fn an_old_long_line_stays_old_beside_lines_like_those_of_its_format() -> Tested {
    let long = "        self.report.fail(\"contract\", \"department_memberships\", identifier, \"a cause that is long enough\")\n";
    let wide = "        self.report.fail(\n            \"contract\",\n            \"departments\",\n            identifier,\n        )\n";
    let text = format!(
        "class Tool:\n    def one(self, identifier: str) -> None:\n{long}{wide}{long}{wide}\n\nMORE = 1\n"
    );
    let repo = project("old-long-line", &[MANIFEST, ("tool.py", &text)])?;
    edit(&repo, "tool.py", "MORE = 1", "MORE = 2")?;
    has(&said(&repo, "check", 0)?, &["py-types: 4 old findings"]);
    Ok(())
}

/// The Git processes of one check of the project.
fn starts(repo: &Repo) -> Result<usize, Box<dyn Error>> {
    use std::os::unix::fs::PermissionsExt;
    let top = repo.root.parent().ok_or("no parent")?;
    let (bin, log) = (top.join("counted-git"), top.join("git.log"));
    fs::create_dir_all(&bin)?;
    let old = std::env::var("PATH")?;
    let program = bin.join("git");
    let text = format!(
        "#!/bin/sh\necho start >> '{}'\nPATH='{old}' exec git \"$@\"\n",
        hard_eng::git::path_text(&log)?
    );
    fs::write(&program, text)?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
    fs::write(&log, "")?;
    let path = format!("{}:{old}", hard_eng::git::path_text(&bin)?);
    let records = top.join("counted-records");
    let out = command::program()?
        .args(["check", "--base", &repo.base, "--records"])
        .arg(records)
        .current_dir(&repo.root)
        .env("PATH", path)
        .output()?;
    let told = String::from_utf8([out.stdout, out.stderr].concat())?;
    assert!(out.status.success(), "{told}");
    Ok(fs::read_to_string(&log)?.lines().count())
}

#[test]
fn the_old_files_are_read_one_time_for_all_jobs_and_for_all_files() -> Tested {
    // An unused import for py-lint, a wrong type for py-types, and a line that is not in the format.
    const OLD: &str = "import os\n\n\nSIZE: int = 'a'\nprint(SIZE)\n";
    const CLEAN: &str = "SIZE: int = 1\nprint(SIZE)\n";
    let mut counts = BTreeMap::new();
    for (files, text) in [(1, OLD), (20, OLD), (1, CLEAN)] {
        let is_old = text == OLD;
        let mut repo = project(&format!("old-git-starts-{files}-{is_old}"), &[MANIFEST])?;
        for number in 0..files {
            write(&repo.root, &format!("tools/part_{number}.py"), text)?;
        }
        based(&mut repo)?;
        for number in 0..files {
            let more = format!("{text}print(2)\n");
            write(&repo.root, &format!("tools/part_{number}.py"), &more)?;
        }
        counts.insert((is_old, files), starts(&repo)?);
    }
    assert_eq!(counts[&(true, 1)], counts[&(true, 20)], "{counts:?}");
    // The list and the texts of the base commit, its links, and the files that Git ignores.
    assert_eq!(counts[&(true, 1)], counts[&(false, 1)] + 4, "{counts:?}");
    Ok(())
}

#[test]
fn a_list_of_packages_of_another_language_changes_no_package_of_python() -> Tested {
    let mut repo = project(
        "old-types-other-lists",
        &[
            MANIFEST,
            (".gitignore", ".venv\n"),
            ("tool.py", "import paint\n\nprint(paint)\nMORE = 1\n"),
        ],
    )?;
    let others = [
        "app/bun.lock",
        "app/bunfig.toml",
        "app/yarn.lock",
        "app/wrangler.toml",
        "mobile/pubspec.lock",
        "mobile/ios/Podfile.lock",
        "engine/Cargo.lock",
        "engine/Cargo.toml",
    ];
    let own = [
        "uv.lock",
        "poetry.lock",
        "pdm.lock",
        "pylock.toml",
        "requirements/dev.lock",
        "Pipfile.lock",
    ];
    let text = |file: &str, name: &str| {
        if file.ends_with("bun.lock") {
            return format!(
                "{{\"lockfileVersion\": 1, \"workspaces\": {{\"\": {{\"name\": \"{name}\"}}}}, \"packages\": {{}}}}\n"
            );
        }
        if file.ends_with("Pipfile.lock") {
            return format!("{{\"_meta\": {{\"name\": \"{name}\"}}}}\n");
        }
        if file.ends_with("pubspec.lock") {
            return format!("packages: {{}}\nsdks:\n  dart: \"{name}\"\n");
        }
        format!("name = \"{name}\"\n")
    };
    for file in others.iter().chain(&own) {
        write(&repo.root, file, &text(file, "a"))?;
    }
    based(&mut repo)?;
    write(&repo.root, ".venv/pyvenv.cfg", "version_info = 3.12\n")?;
    fs::create_dir_all(repo.root.join(".venv/lib/python3.12/site-packages"))?;
    edit(&repo, "tool.py", "MORE = 1", "MORE = 2")?;
    for file in others {
        write(&repo.root, file, &text(file, "b"))?;
    }
    has(&said(&repo, "check", 0)?, &["py-types: 1 old finding"]);
    for file in own {
        write(&repo.root, file, &text(file, "b"))?;
        has(&said(&repo, "check", 1)?, &["tool.py:1 missing-import"]);
        write(&repo.root, file, &text(file, "a"))?;
    }
    Ok(())
}
