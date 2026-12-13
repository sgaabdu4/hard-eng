"""The merge guards read the local file that an API call sends instead of refusing every file argument."""

from __future__ import annotations

import re
from pathlib import Path

import gitlab_merge
import merge_guard
import pytest
from ship_evidence import attachment_urls


def test_api_file_arguments_are_read(tmp_path: Path) -> None:
    (tmp_path / "note.json").write_text('{"body": "Looks good"}')
    (tmp_path / "accept.json").write_text('{"merge_when_pipeline_succeeds": true}')
    (tmp_path / "query.graphql").write_text("query { viewer { login } }")
    (tmp_path / "merge.graphql").write_text("mutation { mergePullRequest(input: {}) }")
    (tmp_path / "escaped.json").write_text(
        '{"\\u006derge_when_pipeline_succeeds": true}'
    )
    cwd = str(tmp_path)
    note = "glab api -X POST projects/:id/issues/3/notes --input note.json"
    assert gitlab_merge.glab_merge_problem(note, cwd) is None
    assert (
        gitlab_merge.glab_merge_problem(note.replace("--input ", "-F body=@"), cwd)
        is None
    )
    graphql = "glab api graphql -F query=@query.graphql"
    assert gitlab_merge.glab_merge_problem(graphql, cwd) is None
    assert (
        merge_guard.merge_problem("gh api graphql -F query=@query.graphql", cwd) is None
    )
    assert (
        merge_guard.merge_problem("gh api graphql --input query.graphql", cwd) is None
    )
    refused = [
        note.replace("note.json", "accept.json"),
        note.replace("note.json", "missing.json"),
        note.replace("note.json", "escaped.json"),
        note.replace("note.json", "-"),
        "printf x > note.json; " + note,
    ]
    for command in refused:
        assert gitlab_merge.glab_merge_problem(command, cwd), command
    for command in (
        "gh api graphql -F query=@merge.graphql",
        "gh api graphql --input missing.graphql",
        "gh api graphql -F query=@-",
        "printf x > query.graphql; gh api graphql --input query.graphql",
    ):
        assert merge_guard.merge_problem(command, cwd), command


def test_the_upload_hint_passes_the_guard(tmp_path: Path) -> None:
    (tmp_path / "shot.png").write_bytes(b"\x89PNG\r\n\x1a\n\xff\xfe merge")
    with pytest.raises(ValueError) as refused:
        attachment_urls(
            "No evidence", ["app/page.tsx"], ["app/**"], gitlab=("gitlab.com", "g/a")
        )
    found = re.search(r"`(glab api [^`]*uploads[^`]*)`", str(refused.value))
    assert found is not None
    command = found[1].replace("<path>", "shot.png")
    assert "--form file=@shot.png" in command
    assert gitlab_merge.glab_merge_problem(command, str(tmp_path)) is None


def test_a_refused_file_argument_names_the_file() -> None:
    command = "glab api -X POST projects/:id/issues/3/notes --input missing.json"
    assert "sends a file" in str(gitlab_merge.glab_merge_problem(command, "/nowhere"))
    gh = "gh api graphql --input missing.graphql"
    assert "sends a file" in str(merge_guard.merge_problem(gh, "/nowhere"))


def test_a_call_with_no_file_argument_reads_no_file() -> None:
    arguments = ["-X", "POST", "projects/1/issues/3/notes", "-f", "body=hi"]
    assert merge_guard.sent_words(None, arguments) == set()
    command = "glab api -X POST projects/1/issues/3/notes -f body=hi"
    assert gitlab_merge.glab_merge_problem(command, "/nowhere") is None


def test_the_guards_read_the_file_the_tool_sends(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    (tmp_path / "Note.json").write_text('{"body": "Caf\\u00e9 looks good"}')
    (tmp_path / "query.graphql").write_text("query { viewer { login } }")
    (tmp_path / "merge.png").write_bytes(b"\x89PNG")
    (tmp_path / "projects/1").mkdir(parents=True)
    (tmp_path / "projects/1/uploads").write_text('{"merge_when_pipeline_succeeds": 1}')
    opened: list[str] = []

    def spy(path: str) -> object:
        opened.append(path)
        return open(path)

    monkeypatch.setattr(merge_guard, "open", spy, raising=False)
    cwd = str(tmp_path)
    note = "glab api -X POST projects/1/issues/3/notes --input Note.json"
    assert gitlab_merge.glab_merge_problem(note, cwd) is None
    rest = "gh api -X POST repos/o/r/issues/3/comments --input Note.json"
    assert merge_guard.merge_problem(rest, cwd) is None
    assert opened == [f"{cwd}/Note.json"]
    assert gitlab_merge.glab_merge_problem(f"{note} | jq .id", cwd) is None
    graphql = "gh api graphql --input query.graphql | jq .data"
    assert merge_guard.merge_problem(graphql, cwd) is None
    written = f'{note} --jq "$(printf x > Note.json)"'
    assert gitlab_merge.glab_merge_problem(written, cwd)
    upload = "glab api -X POST projects/:id/uploads --form file=@merge.png"
    assert gitlab_merge.glab_merge_problem(upload, cwd) is None
    hidden = "glab api --input projects/1/uploads -X POST projects/1/issues/3/notes"
    assert gitlab_merge.glab_merge_problem(hidden, cwd)
    assert merge_guard.merge_problem(
        "echo x | gh api graphql --input query.graphql", cwd
    )


def test_the_uploads_endpoint_passes_by_its_path() -> None:
    upload = "glab api -X POST projects/:id/uploads --form file=@missing.png"
    assert gitlab_merge.glab_merge_problem(upload, "/nowhere") is None
    notes = upload.replace("uploads", "issues/3/notes")
    assert gitlab_merge.glab_merge_problem(notes, "/nowhere")


def test_the_guards_read_only_the_file_the_tool_reads(tmp_path: Path) -> None:
    (tmp_path / "merge.graphql").write_text("query { viewer { login } }")
    (tmp_path / "merge.json").write_text('{"body": "Looks good"}')
    (tmp_path / "upper.json").write_text(
        '{"query": "mutation { \\u004DergePullRequest(input: {}) }"}'
    )
    (tmp_path / "other").mkdir()
    (tmp_path / "other/merge.graphql").write_text("mutation { mergePullRequest }")
    cwd = str(tmp_path)
    passed = (
        "gh api graphql --input merge.graphql",
        "gh api graphql -F query=@merge.graphql",
    )
    for command in passed:
        assert merge_guard.merge_problem(command, cwd) is None, command
    note = "glab api -X POST projects/1/issues/3/notes --input merge.json"
    assert gitlab_merge.glab_merge_problem(note, cwd) is None
    refused = (
        "gh api graphql --input upper.json",
        "env -C other gh api graphql --input merge.graphql",
        "gh api graphql --input /dev/stdin",
    )
    for command in refused:
        assert merge_guard.merge_problem(command, cwd), command
    assert gitlab_merge.glab_merge_problem(f"env -C other {note}", cwd)
