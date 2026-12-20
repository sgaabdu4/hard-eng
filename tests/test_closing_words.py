"""A closing word before an issue reference acts only in a pull request into the default branch, so each PR text check names the reference form for another base."""

import json
import subprocess
from pathlib import Path

import pr_create_check
import pytest
import shipping
from pr_text import event_problem, pr_text_command, ready_problem
from test_pr_text import _VALID, _project


def _closing_problems(
    tmp_path: Path, body: str, base: str, capsys: pytest.CaptureFixture[str]
) -> list[str]:
    """What CI, `ship` and the local `pr-text --body-file` say about a body of a pull request into `base`, where the default branch is main."""
    root = _project(tmp_path)
    gates = root / "hard-eng.gates.json"
    payload = json.loads(gates.read_text())
    payload["shipping"]["base"] = base
    gates.write_text(json.dumps(payload))
    ref = "refs/remotes/origin/main"
    subprocess.run(
        ["git", "symbolic-ref", "refs/remotes/origin/HEAD", ref], cwd=root, check=True
    )
    if base != "main":
        subprocess.run(["git", "branch", base], cwd=root, check=True)
    repo = {"full_name": "acme/widget", "default_branch": "main"}
    event = tmp_path / "event.json"
    head = {"ref": "task", "sha": "c" * 40, "repo": {"full_name": "acme/widget"}}
    pull = {"number": 1, "body": body, "user": {"login": "pat"}, "head": head}
    event.write_text(
        json.dumps({"pull_request": pull | {"base": {"ref": base, "repo": repo}}})
    )
    request = shipping._PullRequest(
        "open",
        False,
        "task",
        "c" * 40,
        "acme/widget",
        base,
        "acme/widget",
        body,
        True,
        "clean",
        False,
        None,
        None,
        1,
        True,
        default_branch="main",
    )
    file = tmp_path / "body.md"
    file.write_text(body)
    capsys.readouterr()
    code = pr_text_command(root, body_file=str(file), base=base)
    local = capsys.readouterr().err if code else ""
    found = [event_problem(str(event), root), ready_problem(request, root, 1), local]
    return [problem or "" for problem in found]


@pytest.mark.parametrize(
    ("line", "reference"),
    [
        ("Closes #12", "#12"),
        ("- fixes: #7 and the rest", "#7"),
        ("RESOLVED acme/widget#30", "acme/widget#30"),
    ],
)
def test_a_closing_word_into_a_base_that_is_not_the_default_branch_is_refused(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], line: str, reference: str
) -> None:
    """GitHub closes an issue from a closing word only when the pull request merges into the default branch, so each check names the reference form."""
    problems = _closing_problems(tmp_path, f"{_VALID}{line}\n", "develop", capsys)
    for problem in problems:
        assert f"Refs {reference}" in problem
        assert "default branch" in problem


@pytest.mark.parametrize(
    ("line", "base"),
    [
        ("Closes the gap that the old check left.", "develop"),
        ("Refs #12", "develop"),
        ("Closes #12", "main"),
    ],
    ids=["no-number", "reference", "default-base"],
)
def test_a_closing_line_that_github_ignores_or_that_reaches_the_default_branch_passes(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], line: str, base: str
) -> None:
    assert _closing_problems(tmp_path, f"{_VALID}{line}\n", base, capsys) == [""] * 3


WORDS = [
    "close",
    "closes",
    "closed",
    "fix",
    "fixes",
    "fixed",
    "resolve",
    "resolves",
    "resolved",
]
CASES = ["CLOSES", "Fixes", "rEsOlVeD"]


def _rule_problems(body: str) -> list[str]:
    """The rule module is read at call time, so this file loads on the code before that module."""
    from closing_words import closing_problems

    return closing_problems(body, "develop", lambda: "main")


@pytest.mark.parametrize("word", WORDS + CASES)
def test_each_closing_word_of_github_is_refused_in_any_case(word: str) -> None:
    """GitHub's nine closing words, in lower, upper and mixed case, each name the reference form."""
    (problem,) = _rule_problems(f"{word} #12\n")
    assert f"`{word} #12`" in problem
    assert "Refs #12" in problem


@pytest.mark.parametrize(
    ("line", "reference"),
    [
        ("Closes #12", "#12"),
        ("Closes: #12", "#12"),
        ("Closes\t#12", "#12"),
        ("Closes  #12", "#12"),
        ("Closes acme/widget#12", "acme/widget#12"),
    ],
    ids=["space", "colon", "tab", "spaces", "other-repository"],
)
def test_what_may_follow_a_closing_word_is_refused(line: str, reference: str) -> None:
    """The closed list after a closing word: an optional colon, then spaces or tabs, then `#N` or `owner/repo#N`."""
    (problem,) = _rule_problems(f"{line}\n")
    assert f"Refs {reference}" in problem


@pytest.mark.parametrize(
    "line",
    [
        "Closes - #12",
        "Closes issue #12",
        "Closes #x12",
        "Closes:: #12",
        "Closes#12",
        "Fixes `parse()` #12",
    ],
    ids=["dash", "word", "no-digit", "two-colons", "no-space", "code-between"],
)
def test_a_thing_just_outside_the_closed_list_passes(line: str) -> None:
    assert _rule_problems(f"{line}\n") == []


@pytest.mark.parametrize(
    "body",
    [
        "A check now reads `Closes #12` as a closing line.\n",
        "```\nCloses #12\n```\n",
        "<!-- Closes #12 -->\n",
        "Write `Refs #12,\nnot Closes #12` in the body.\n",
        "The parser now accepts `<!--`.\nFixes #12\n",
    ],
    ids=["inline-code", "fence", "comment", "wrapped-span", "quoted-comment-opener"],
)
def test_a_closing_word_is_refused_anywhere_in_the_body(body: str) -> None:
    """The check reads the raw body, not Markdown; a quoted example writes `#N`, not a real issue number."""
    (problem,) = _rule_problems(body)
    assert "Refs #12" in problem


def _unsent_problems(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    base: str,
    ui_paths: list[str] | None = None,
    origin: str = "https://github.com/acme/widget.git",
) -> list[str]:
    """What the `pr-text` command, the create hook and the host create tool say about one body that is not sent yet, into `base`, where the default branch is main."""
    root = _project(tmp_path, ui_paths=ui_paths)
    subprocess.run(["git", "branch", "develop"], cwd=root, check=True)
    subprocess.run(["git", "remote", "set-url", "origin", origin], cwd=root, check=True)
    ref = "refs/remotes/origin/main"
    subprocess.run(
        ["git", "symbolic-ref", "refs/remotes/origin/HEAD", ref], cwd=root, check=True
    )
    body = f"{_VALID}Closes #12\n"
    file = tmp_path / "body.md"
    file.write_text(body)
    capsys.readouterr()
    code = pr_text_command(root, body_file=str(file), base=base)
    command = capsys.readouterr().err if code else ""
    hook = pr_create_check.pr_write_problem(
        f"gh pr create --title T --base {base} --body-file {file}", str(root), root
    )
    tool = pr_create_check.pr_tool_problem(
        "mcp__t3-code__pull_request_create",
        {"title": "T", "body": body, "base": base},
        root,
        str(root),
    )
    return [command, hook or "", tool or ""]


@pytest.mark.parametrize("ui_paths", [None, ["src/**"]], ids=["no-screens", "screens"])
def test_every_path_for_an_unsent_body_gives_the_same_closing_word_result(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], ui_paths: list[str] | None
) -> None:
    """The command, the create hook and the host create tool refuse the closing word into develop and pass it into main, with or without screen paths."""
    (tmp_path / "develop").mkdir()
    (tmp_path / "main").mkdir()
    into = _unsent_problems(tmp_path / "develop", capsys, "develop", ui_paths)
    assert all("Refs #12" in problem for problem in into), into
    assert _unsent_problems(tmp_path / "main", capsys, "main", ui_paths) == [""] * 3


def test_a_gitlab_body_keeps_its_closing_word(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """The rule is GitHub's; a GitLab merge request with a closing word into develop passes the local command."""
    gitlab = "https://gitlab.com/acme/widget.git"
    problems = _unsent_problems(tmp_path, capsys, "develop", origin=gitlab)
    assert "Refs #12" not in problems[0]
