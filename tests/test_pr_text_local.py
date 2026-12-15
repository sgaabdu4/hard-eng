"""The local `pr-text --body-file` command: text rules always, the UI evidence form only for a PR into the shipping base."""

import io
import subprocess
import sys
from pathlib import Path

import gitlab_ship
import pytest
import shipping
from pr_text import body_problem, event_problem, pr_text_command, ready_problem
from test_pr_text import _GOOD, _VALID, _command, _event, _project
from test_shipping import _SUMMARY, _native


def test_local_body_file_for_another_base_checks_text_but_not_ui_evidence(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path, ui_paths=["src/**"])
    subprocess.run(["git", "branch", "develop"], cwd=root, check=True)
    (root / "src").mkdir()
    (root / "src/App.tsx").write_text("export const A = () => <div/>;\n")
    body = tmp_path / "body.md"
    body.write_text(_VALID)
    assert pr_text_command(root, body_file=str(body), base="develop") == 0
    assert "PASS pr-text:" in capsys.readouterr().out
    body.write_text(_GOOD)
    assert pr_text_command(root, body_file=str(body), base="develop") == 1
    assert "Not checked:" in capsys.readouterr().err
    body.write_text(_VALID)
    head = subprocess.run(
        ["git", "rev-parse", "HEAD"],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    for name in ("origin/develop", "origin/main", "origin/HEAD"):
        subprocess.run(
            ["git", "update-ref", f"refs/remotes/{name}", head], cwd=root, check=True
        )
    subprocess.run(["git", "branch", "-D", "develop"], cwd=root, check=True)
    for remote_only in ("develop", "origin/develop"):
        assert pr_text_command(root, body_file=str(body), base=remote_only) == 0
    capsys.readouterr()
    subprocess.run(["git", "checkout", "-qb", "hotfix/repair"], cwd=root, check=True)
    assert pr_text_command(root, body_file=str(body), base="origin/develop") == 1
    assert "UI changes require distinct Before and After" in capsys.readouterr().err
    subprocess.run(["git", "checkout", "-q", "-"], cwd=root, check=True)
    for shipping_base in (
        "main",
        "HEAD",
        head,
        "origin/main",
        "origin/HEAD",
        "refs/heads/main",
        "refs/remotes/origin/main",
    ):
        assert pr_text_command(root, body_file=str(body), base=shipping_base) == 1
        assert "UI changes require distinct Before and After" in capsys.readouterr().err


def test_a_body_that_does_not_open_with_summary_fails() -> None:
    from pr_text import body_problems

    summary = "## Summary\n\n- One change.\n\n"
    rest = _VALID.removeprefix(_SUMMARY)
    for opening in (summary, f"\n\n{summary}", "## Summary  \n\n- One change.\n\n"):
        assert body_problems(opening + rest) == []
    for opening in (
        "",
        "# Summary\n\n",
        "Intro.\n\n" + summary,
        "## Summary of it\n\n",
        "    ## Summary\n\n",
    ):
        assert any("`## Summary`" in found for found in body_problems(opening + rest))


def _no_block_problem(*_arguments: object) -> None:
    return None


def test_a_local_picture_path_counts_in_a_body_file_not_sent_yet(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    import look
    from test_pr_text import _ui_problem

    monkeypatch.setattr(look, "block_problem", _no_block_problem)
    root = _project(tmp_path, ui_paths=["src/**"])
    (root / "src").mkdir()
    (root / "src/App.ts").write_text("export const a = 2;\n")
    folder = tmp_path / "pictures"
    folder.mkdir()
    for name in ("before.png", "after.png"):
        (folder / name).write_bytes(b"png")
    body = folder / "body.md"
    pair = "Before: ![before](before.png)\n\nAfter: ![after](after.png)\n"
    body.write_text(_VALID + pair)
    assert pr_text_command(root, body_file=str(body), base="HEAD") == 0
    assert "PASS pr-text:" in capsys.readouterr().out
    (folder / "after.png").unlink()
    assert pr_text_command(root, body_file=str(body), base="HEAD") == 1
    assert "after.png" in capsys.readouterr().err
    (tmp_path / "remote").mkdir()
    problem, _ = _ui_problem(
        tmp_path / "remote",
        monkeypatch,
        _VALID + pair,
        [{"filename": "src/App.ts", "patch": "+export const a = 2;"}],
    )
    assert problem is not None
    assert problem.startswith("UI changes require distinct Before and After")
    (folder / "after.png").write_bytes(b"png")
    monkeypatch.chdir(folder)
    monkeypatch.setattr(sys, "stdin", io.StringIO(_VALID + pair))
    assert pr_text_command(root, body_file="-", base="HEAD") == 1
    assert "UI changes require distinct Before and After" in capsys.readouterr().err


def test_a_local_body_check_ignores_screen_changes_made_on_the_base_after_the_fork(
    tmp_path: Path,
) -> None:
    from pr_text import local_body_problems

    root = _project(tmp_path, ui_paths=["src/**"])
    _native(root, "switch", "-q", "main")
    (root / "src").mkdir()
    (root / "src/App.ts").write_text("export const a = 2;\n")
    _native(root, "add", "--all")
    _native(root, "commit", "-qm", "screen on the base")
    _native(root, "switch", "-q", "feature/shipping")
    assert local_body_problems(root, _VALID, "main", None) == []


_LONG = (
    "The new check reads each sentence of the body and refuses any "
    "that runs longer than the limit of twenty words.\n"
)
_FIVE = "One fact.\nTwo facts here. Three now. Four more. Five end.\n"


def _body_file(tmp_path: Path, prose: str) -> str:
    body = tmp_path / "body.md"
    body.write_text(f"{_VALID}\n{prose}")
    return str(body)


def test_a_written_body_refuses_a_sentence_over_twenty_words(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    long = _body_file(tmp_path, _LONG)
    assert pr_text_command(root, body_file=long, base="HEAD") == 1
    err = capsys.readouterr().err
    assert 'sentence has 21 words (it starts "The new check reads each' in err
    assert "the limit is 20" in err
    split = _body_file(tmp_path, _LONG.replace("body and refuses", "body. It refuses"))
    assert pr_text_command(root, body_file=split, base="HEAD") == 0


def test_a_written_body_refuses_a_paragraph_over_four_sentences(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    five = _body_file(tmp_path, _FIVE)
    assert pr_text_command(root, body_file=five, base="HEAD") == 1
    err = capsys.readouterr().err
    assert 'paragraph has 5 sentences (it starts "One fact. Two facts here.' in err
    assert "the limit is 4" in err
    split = _body_file(tmp_path, _FIVE.replace(" Five end.", "\n\nFive end."))
    assert pr_text_command(root, body_file=split, base="HEAD") == 0
    broken = _body_file(tmp_path, _LONG.replace(" any ", "\nany "))
    assert pr_text_command(root, body_file=broken, base="HEAD") == 1
    assert "sentence has 21 words" in capsys.readouterr().err


def _words(count: int) -> str:
    return " ".join(["word"] * count)


_SKIPPED = (
    "\n".join(f"- `.hooks/module_{number}.py`" for number in range(25))
    + f"\n\n| {_words(30)} |\n|---|\n\n## {_words(30)}\n\n> {_words(30)}\n\n"
    + f"Undo: {_words(30)}.\nNot checked: {_words(30)}.\n"
    + ", ".join(f"closes #{number}" for number in range(11)).capitalize()
    + f"\n\n~~~text\n{_words(30)}\n~~~\n\n    {_words(30)}\n\n"
    + f"<details>\n<summary>More</summary>\n\n{_words(30)}\n\n</details>\n\n"
    + "~~~mermaid\nflowchart TD\n"
    + "".join(f"  A{number} --> B{number}\n" for number in range(11))
    + "~~~\n\n"
)


def test_the_sentence_measure_skips_lists_tables_headings_and_form_lines(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    beside = _body_file(tmp_path, _SKIPPED + _LONG)
    assert pr_text_command(root, body_file=beside, base="HEAD") == 1
    err = capsys.readouterr().err
    assert err.count("PR body sentence has") == 1
    assert 'it starts "The new check' in err
    assert "PR body paragraph has" not in err
    skipped = _body_file(tmp_path, _SKIPPED)
    assert pr_text_command(root, body_file=skipped, base="HEAD") == 0


_VERSIONED = (
    "The hook in `.hooks/pr_text.py` now reads 3.12.1 and v1.2.3 bodies, see "
    ".hooks/sentence_measure.py and docs/adr/0003.md for each new plain rule today.\n\n"
    "Python 3.12. Node 22.1.0 works. Use v1.2.3 now. Read .hooks/a.py first.\n"
)


def test_paths_and_versions_count_as_one_word() -> None:
    from pr_text import written_body_problems

    assert written_body_problems(f"{_VALID}\n{_VERSIONED}") == []
    longer = _VERSIONED.replace("plain rule", "plain short rule")
    assert written_body_problems(f"{_VALID}\n{longer}") == [
        (
            'PR body sentence has 21 words (it starts "The hook in `.hooks/pr_text.py` now reads"); '
            "the limit is 20. Split it into shorter sentences or a list"
        )
    ]
    more = _VERSIONED.replace("first.", "first. Then stop.")
    found = written_body_problems(f"{_VALID}\n{more}")
    assert [problem.split(" (")[0] for problem in found] == [
        "PR body paragraph has 5 sentences"
    ]


@pytest.mark.parametrize(
    ("prose", "refused"),
    [
        (_LONG.replace("The new check", "**The new check**"), True),
        (f"In practice: {_LONG}", True),
        (
            (
                "Fix the help text for #1122 so an agent can find the exact file "
                "and command to run before opening a pull request.\n"
            ),
            True,
        ),
        (
            (
                "Fix C# project setup so new contributors can install the required "
                "tools and run the first check before opening a pull request.\n"
            ),
            True,
        ),
        (
            "The hook reads **each write.** Two more. Three now. Four here. Five end.\n",
            True,
        ),
        (
            "The hook reads _each write._ Two more. Three now. Four here. Five end.\n",
            True,
        ),
        ("Run `echo hello. World` now. Two more. Three here. Four end.\n", False),
        (
            (
                "The guide at `docs/Upgrade Guide.md` covers each new step that an agent "
                "needs before it opens a pull request here today.\n"
            ),
            False,
        ),
        (f"- item\n{_words(30)}\n", False),
        (f"- item\n  {_words(30)}\n", False),
        (f"a | b\n--- | ---\n{_words(30)} | x\n", False),
        (f"{_words(30)}\n===\n", False),
        (
            (
                "The guide at ``docs/Upgrade Guide.md`` covers each new step that an agent "
                "needs before it opens a pull request here today.\n"
            ),
            False,
        ),
        ("Show `已保存。请继续` here. Then sync. Run tests. Open the PR.\n", False),
        ("One fact. Two facts here. Three now. Four end.\n***\nFive end.\n", False),
        (f"{_LONG}- - -\n", True),
        (
            (
                "The hook reads `config.json`'s shipping policy before it decides whether "
                "to attach screenshots to the pull request body on create.\n"
            ),
            False,
        ),
        (
            (
                "The Markdown reader now keeps a literal \\` before the command name so it "
                "can show the delimiter to writers who use `gh pr edit` in examples.\n"
            ),
            True,
        ),
        (f"| a | b |\n|---|---|\n### Proof\n{_LONG}", True),
        (f"> A quote.\n### Proof\n{_LONG}", True),
        (f"1. Run the local check.\n\n  {_LONG}", True),
        (f"### Proof\n1.\t{_words(21)}\n", False),
        (f"- Run the local check.\n  ### Expected output\n  {_LONG}", False),
        (f"- Run the local check.\n  ***\n  {_LONG}", False),
        (f"<pre>\n# Migration output\necho {_words(25)}\n\n{_LONG}</pre>\n", False),
        (f"<pre>{_words(25)}</pre>\n", False),
        (f"1. Run the local check.\n  ### Proof\n{_LONG}", True),
        (f"1.\tRun the local check.\n2. Save the log.\n\n   {_LONG}", False),
        (f"<pre>Migration output</pre>\n### Proof\n{_LONG}", True),
        (f'    <pre class="output">\n\n{_LONG}', True),
        (
            f"<https://github.com/acme/widget/actions/runs/123>\n### Proof\n{_LONG}",
            True,
        ),
        (f"1.\tRun the local check.\n\n   {_LONG}", True),
        (f"- item\n\n  {_words(30)}\n", False),
        (f"- Install prerequisites.\n-     npm ci\n\n  {_LONG}", False),
        (
            (
                f"Before: ![{_words(25)}](https://example.com/before.png)\n"
                f"After: ![{_words(25)}](https://example.com/after.png)\n"
            ),
            False,
        ),
        (f"#1122 tracks {_words(20)}.\n", True),
        (f"### Proof\n{_LONG}", True),
        (f"    code line\n{_LONG}", True),
        (
            (
                "Fix #1122 by keeping the old files in place until the new reader "
                "has finished and the follow-up job has passed.\n"
            ),
            True,
        ),
    ],
    ids=[
        "bold lead",
        "colon opening",
        "issue in prose",
        "hash in a name",
        "bold sentence end",
        "underscore sentence end",
        "period in code",
        "space in code",
        "lazy list line",
        "indented list line",
        "bare table",
        "underlined heading",
        "double backtick code",
        "CJK in code",
        "thematic break",
        "spaced break under prose",
        "possessive after code",
        "escaped backtick",
        "heading under a table",
        "heading under a quote",
        "paragraph outside a numbered list",
        "tab after a list number",
        "heading inside a list item",
        "break inside a list item",
        "lines inside pre",
        "one-line pre",
        "heading left of a list item's text",
        "second list item after a tab item",
        "heading after a one-line pre",
        "indented pre tag is code",
        "heading after an autolink",
        "paragraph outside a tab list item",
        "list item paragraph",
        "code first in a list item",
        "picture lines",
        "issue number lead",
        "prose under a heading",
        "prose after indented code",
        "closing word in prose",
    ],
)
def test_markdown_forms_are_read_as_prose_or_skipped(prose: str, refused: bool) -> None:
    from pr_text import written_body_problems

    assert bool(written_body_problems(f"{_VALID}\n{prose}")) is refused


@pytest.mark.parametrize("prose", [_LONG, _FIVE], ids=["sentence", "paragraph"])
def test_ci_ship_and_gitlab_pass_an_open_pr_with_long_sentences(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, prose: str
) -> None:
    from pr_text import written_body_problems

    body = f"{_VALID}\n{prose}"
    root = _project(tmp_path)
    assert written_body_problems(body)
    assert event_problem(_event(tmp_path, body), root) is None
    pull = shipping._PullRequest(
        state="open",
        draft=False,
        head_ref="task",
        head_sha="c" * 40,
        head_repository="acme/widget",
        base_ref="main",
        base_repository="acme/widget",
        body=body,
        mergeable=True,
        mergeable_state="clean",
        merged=False,
        merged_at=None,
        merge_commit_sha=None,
        commits=1,
        rebaseable=True,
    )
    assert ready_problem(pull, root, 1) is None
    assert body_problem(body) is None
    host = ("gitlab.com", "acme/widget", 1)
    assert gitlab_ship.gitlab_mr_text_problem(pull, root, *host, []) is None
    (tmp_path / "live").mkdir()
    assert _command(tmp_path / "live", monkeypatch, body, [])[0] == 0
