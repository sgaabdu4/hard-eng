"""The PR text rules have one owner that `ship` and CI both call."""

import json
import os
import shutil
import subprocess
from pathlib import Path

import gitlab_ship
import pytest
import shipping
import yaml
from conftest import SOURCE
from pr_text import (
    body_problem,
    event_problem,
    pr_text_command,
    ready_problem,
    written_body_problems,
)
from test_shipping import (
    _DIAGRAM,
    _SUMMARY,
    _UI_BODY,
    FakeGitHub,
    _check,
    _fixture,
    _patch_gh,
    _pull,
    _ready_outcome,
)

_GOOD = _SUMMARY + "Undo: revert the commits.\n" + _DIAGRAM * 2
_VALID = _GOOD + "Not checked: the Mac canary\n"


@pytest.mark.parametrize(
    ("line", "passes"),
    [
        (None, False),
        ("Not checked:", False),
        ("Not checked: None", False),
        ("Not checked: nothing.", False),
        ("Not checked: N/A", False),
        ("Not checked: n/a", False),
        ("Not checked: -", False),
        ("Not checked: None —", False),
        ("Not checked: None -", False),
        ("**Not checked:** the Mac canary", False),
        ("Not checked: the Mac canary", True),
        ("  Not checked: the Mac canary", True),
        ("- Not checked: the Mac canary", True),
        ("* Not checked: the Mac canary", True),
        ("- Not checked: N/A", False),
        ("Not checked:\n- the Mac canary", False),
        ("Not checked: None — docs only, CI ran every check", True),
    ],
)
def test_not_checked_needs_what_was_not_checked_or_a_reason_for_none(
    line: str | None, passes: bool
) -> None:
    body = _GOOD if line is None else f"{_GOOD}{line}\n"
    assert (body_problem(body) is None) is passes
    assert (body_problem(body.replace("\n", "\r\n")) is None) is passes


def test_mermaid_blocks_in_tilde_fences_count_like_backtick_fences() -> None:
    tilde, head = _DIAGRAM.replace("```", "~~~"), _SUMMARY + "Undo: revert.\n"
    assert body_problem(head + tilde * 2 + "Not checked: x\n") is None
    assert body_problem(head + tilde + "Not checked: x\n") is not None


def _flow(*lines: str, head: str = "flowchart TD") -> str:
    body = "\n".join(f"    {line}" for line in lines)
    return f"```mermaid\n{head}\n{body}\n```\n"


def _with(diagram: str) -> str:
    return _SUMMARY + "Undo: revert.\n" + _DIAGRAM + diagram + "Not checked: x\n"


_FORMS = [
    'A["{}"] --> B["ok"]',
    "A[{}] --> B[ok]",
    "A({}) --> B(ok)",
    "A([{}]) --> B([ok])",
    "A{{{}}} --> B{{ok}}",
    "A{{{{{}}}}} --> B{{{{ok}}}}",
    "A[({})] --> B[(ok)]",
    "A(({})) --> B((ok))",
    "A[[{}]] --> B[[ok]]",
    "A[ok] -->|{}| B[ok]",
    'A[ok] -->|"{}"| B[ok]',
    "A[ok] -- {} --> B[ok]",
    "A[ok] -.-> B({})",
    "A[ok] ==> B[ok] --> C[{}]",
]
_TOO_LONG = "Tidy the pantry shelves"


@pytest.mark.parametrize("form", _FORMS)
def test_a_mermaid_label_line_over_13_characters_is_refused_by_name(
    form: str,
) -> None:
    problem = body_problem(_with(_flow(form.format(_TOO_LONG))))
    assert problem is not None
    assert f'"{_TOO_LONG}"' in problem
    assert "<br>" in problem


@pytest.mark.parametrize("form", _FORMS)
def test_mermaid_labels_of_13_characters_or_fewer_pass_in_every_form(
    form: str,
) -> None:
    assert body_problem(_with(_flow(form.format("Tidy shelves!")))) is None


def test_a_label_of_14_characters_is_refused() -> None:
    assert body_problem(_with(_flow('A["Tidy shelves!!"]'))) is not None


@pytest.mark.parametrize("tag", ["<br>", "<br/>", "<br />", "<BR>"])
def test_each_line_of_a_label_split_by_a_break_counts_alone(tag: str) -> None:
    ok = _with(_flow(f'A["Tidy shelves{tag}Wipe jars{tag}Sweep up"]'))
    assert body_problem(ok) is None
    bad = _with(_flow(f'A["Tidy shelves{tag}Wipe the counters"]'))
    problem = body_problem(bad)
    assert problem is not None
    assert '"Wipe the counters"' in problem


def test_an_entity_code_counts_as_one_character() -> None:
    assert body_problem(_with(_flow('A["Sort #quot;jars#quot;"]'))) is None
    problem = body_problem(_with(_flow('A["Sort #quot;jars#quot; now"]')))
    assert problem is not None


def test_a_long_label_in_a_later_block_is_refused() -> None:
    body = _with(_flow("A[ok] --> B[ok]") + _flow(f'C["{_TOO_LONG}"]'))
    assert body_problem(body) is not None


@pytest.mark.parametrize(
    "lines",
    [
        ("subgraph The whole pantry cleanup", "A[ok]", "end"),
        ("A[ok]", "style A fill:#ffffff,stroke:#333333,stroke-width:2px"),
        ("A[ok]", "classDef important fill:#f9f,stroke:#333333"),
        ("A[ok]", "%% a long comment line that nobody draws"),
        ("A[ok] --> B[ok]", "linkStyle 0 stroke:#ff3,stroke-width:4px"),
        ("direction LR", "A[ok]:::important"),
    ],
)
def test_lines_that_are_not_labels_are_not_counted(lines: tuple[str, ...]) -> None:
    assert body_problem(_with(_flow(*lines))) is None


def test_front_matter_is_not_counted() -> None:
    front = "---\ntitle: A long title for the whole picture\n---\n"
    diagram = f"```mermaid\n{front}flowchart TD\n    A[ok] --> B[ok]\n```\n"
    assert body_problem(_with(diagram)) is None


def test_a_graph_block_is_counted_like_a_flowchart() -> None:
    diagram = _flow(f'A["{_TOO_LONG}"]', head="graph TD")
    assert body_problem(_with(diagram)) is not None


def test_a_compact_link_between_short_labels_passes() -> None:
    assert body_problem(_with(_flow('Pick["Open"]-->Pack["Check"]'))) is None


def test_a_compact_link_with_one_long_label_names_that_label() -> None:
    problem = body_problem(_with(_flow(f'Pick["Open"]-->Pack["{_TOO_LONG}"]')))
    assert problem is not None
    assert f'"{_TOO_LONG}"' in problem


@pytest.mark.parametrize(
    "line",
    [
        "TidyThePantryShelves --> B[ok]",
        "A>Tidy the pantry shelves]",
        'A["ok"]; B["Tidy the pantry shelves"]',
    ],
)
def test_a_long_node_id_or_asymmetric_or_second_statement_label_is_refused(
    line: str,
) -> None:
    assert body_problem(_with(_flow(line))) is not None


def test_an_asymmetric_node_of_13_characters_passes() -> None:
    assert body_problem(_with(_flow("A>Tidy shelves!] --> B[ok]"))) is None


@pytest.mark.parametrize(
    "preamble",
    [
        "\n",
        '%%{init: {"theme": "base"}}%%\n',
        "%% a note\n\n",
    ],
)
def test_a_blank_line_or_directive_before_the_header_does_not_hide_labels(
    preamble: str,
) -> None:
    diagram = f'```mermaid\n{preamble}flowchart TD\n    A["{_TOO_LONG}"]\n```\n'
    assert body_problem(_with(diagram)) is not None


def test_a_label_after_a_semicolon_on_the_header_line_is_checked() -> None:
    diagram = f'```mermaid\nflowchart TD; A["{_TOO_LONG}"]\n```\n'
    assert body_problem(_with(diagram)) is not None


def test_a_four_backtick_block_is_checked() -> None:
    diagram = f'````mermaid\nflowchart TD\n    A["{_TOO_LONG}"]\n````\n'
    assert body_problem(_with(diagram)) is not None


def test_a_mermaid_example_inside_another_fence_or_comment_is_not_checked() -> None:
    bad = f'```mermaid\nflowchart TD\n    A["{_TOO_LONG}"]\n```\n'
    wrapped = "````markdown\n" + bad + "````\n"
    assert body_problem(_with(_flow("A[ok]")) + wrapped) is None
    assert body_problem(_with(_flow("A[ok]")) + f"<!--\n{bad}-->\n") is None


def test_a_literal_mermaid_opener_inside_a_markdown_fence_does_not_end_it() -> None:
    example = "```markdown\n```mermaid\nflowchart TD\n```\n"
    body = _SUMMARY + "Undo: x\n" + _DIAGRAM + example + _DIAGRAM + "Not checked: x\n"
    assert body_problem(body) is None


def test_a_closing_fence_longer_than_its_opener_ends_the_block() -> None:
    longer, undo = _DIAGRAM.replace("```\n", "````\n"), _SUMMARY + "Undo: x\n"
    assert body_problem(undo + _DIAGRAM + longer + "Not checked: x\n") is None
    swallowed = "```text\nnote\n````\n" + _flow(f'A["{_TOO_LONG}"]')
    assert body_problem(undo + _DIAGRAM * 2 + swallowed + "Not checked: x\n")


def test_a_triple_round_node_of_13_characters_passes_and_14_is_refused() -> None:
    assert body_problem(_with(_flow("A(((abcdefghijklm)))"))) is None
    assert body_problem(_with(_flow("A(((abcdefghijklmn)))"))) is not None


def test_the_refusal_explains_entity_codes_and_gives_a_bare_id_example() -> None:
    entity = body_problem(_with(_flow('A["Sort #quot;jars#quot; now"]')))
    assert entity is not None
    assert "entity code" in entity
    bare = body_problem(_with(_flow("PullRequestOpened --> Done")))
    assert bare is not None
    assert 'A["Pull request<br>opened"]' in bare


def test_a_trailing_slash_in_a_plain_square_label_is_text() -> None:
    assert body_problem(_with(_flow("A[Moved to src/]"))) is None
    problem = body_problem(_with(_flow("A[Also moved under src/]")))
    assert problem is not None
    assert '"Also moved under src/"' in problem


def test_a_semicolon_inside_an_unquoted_bracket_label_stays_in_the_label() -> None:
    problem = body_problem(_with(_flow("A[done; later releases come]")))
    assert problem is not None
    assert '"done; later releases come"' in problem
    assert body_problem(_with(_flow("A[a; b]; B[c; d]"))) is None


def test_accessibility_text_is_not_a_label() -> None:
    lines = ('accTitle: "A long title for the whole picture"', "A[ok] --> B[ok]")
    assert body_problem(_with(_flow(*lines))) is None


@pytest.mark.parametrize(
    "line",
    [
        'A["Draft; check; send"]',
        'A["Fix | lint | type"]',
        'A --> |"Draft; check; send"| B',
        'title["Publish the pull request"]',
        'A@{ shape: rect, label: "Publish the pull request" }',
        'A[/"Publish the pull request"/]',
    ],
)
def test_a_long_label_in_a_quote_a_title_node_or_attribute_form_is_refused(
    line: str,
) -> None:
    assert body_problem(_with(_flow(line))) is not None


@pytest.mark.parametrize(
    "lines",
    [
        ('A["Check A | B"]-->B["Check X | Y"]',),
        ('CheckoutValidation["Check"]', "CheckoutValidation --> B[Pay]"),
        ("B[Pay]", "CheckoutValidation --> B", 'CheckoutValidation["Check"]'),
        ('A["Open"]; classDef completedPayment fill:#f96',),
        ("accDescr {", "Waiting for reauthentication", "}", "A[ok]"),
        ('A[/"Confirm order"/]',),
        ('A@{ shape: rect, label: "Pay now" }',),
    ],
)
def test_valid_short_labels_in_these_forms_stay_valid(lines: tuple[str, ...]) -> None:
    assert body_problem(_with(_flow(*lines))) is None


def test_a_one_line_description_with_a_brace_does_not_hide_later_labels() -> None:
    lines = ("accDescr: Show the { symbol", f'A["{_TOO_LONG}"]')
    assert body_problem(_with(_flow(*lines))) is not None


def test_a_bare_node_id_that_was_never_given_a_label_is_checked() -> None:
    assert body_problem(_with(_flow("Checkout-validation --> B[ok]"))) is not None


def test_a_diagram_nested_in_a_list_item_is_checked() -> None:
    nested = (
        "1. **After**\n\n    "
        + _flow(f'A["{_TOO_LONG}"]').replace("\n", "\n    ")
        + "\n"
    )
    assert body_problem(_with(_flow("A[ok]")) + nested) is not None


@pytest.mark.parametrize(
    "line",
    [
        'A -->|"Fix | lint | type"| B',
        'A -->|"Call validate(x)"| B',
        "A@{ shape: rect, label: 'Publish the pull request' }",
        "A(/api/checkouts/)",
    ],
)
def test_a_long_quoted_edge_single_quote_attribute_or_slash_label_is_refused(
    line: str,
) -> None:
    assert body_problem(_with(_flow(line))) is not None


def _lines(count: int, width: int = 49) -> str:
    return ("a" * width + "\n") * count


def _fold(text: str) -> str:
    return f"<details>\n{text}</details>\n"


def test_a_wall_of_visible_text_is_refused_but_folded_text_does_not_count() -> None:
    wall = _VALID + _lines(133)
    problem = body_problem(wall)
    assert problem is not None
    assert "limit is 6,000" in problem
    assert "<details>" in problem
    assert body_problem(_VALID + _lines(72) + _fold(_lines(61))) is None


def test_a_line_over_the_limit_is_refused_with_its_number_and_start() -> None:
    long = "start of a long line " + "b" * 700
    body = _VALID + "short\n" + long + "\n"
    problem = body_problem(body)
    lines = body.split("\n")
    assert problem is not None
    assert f"line {lines.index(long) + 1} " in problem
    assert '(it starts "start of a long line bbbbbbbbbbbbbbbbbbb")' in problem
    assert "the limit is 600" in problem


@pytest.mark.parametrize(
    "hidden",
    [
        "```\n{}\n```\n",
        "~~~\n{}\n~~~\n",
        "<details>\n{}\n</details>\n",
        "<details>\n<details>\n{}\n</details>\n</details>\n",
        "<details>\n{}\n",
        "<!-- {} -->\n",
        "[x](https://example.com/{})\n",
    ],
)
def test_long_text_in_a_code_block_fold_comment_or_link_target_is_not_visible(
    hidden: str,
) -> None:
    assert body_problem(_VALID + hidden.format("c" * 700)) is None


def test_text_after_an_unclosed_details_block_does_not_count() -> None:
    assert body_problem(_VALID + "<details>\n" + _lines(200)) is None


def test_a_big_mermaid_block_does_not_count() -> None:
    big = "```mermaid\nflowchart TD\n" + "    A --> B\n" * 900 + "```\n"
    assert body_problem(_VALID + big) is None


def test_a_long_undo_line_is_refused_as_a_long_line() -> None:
    body = _SUMMARY + "Undo: " + "revert the commits, " * 100 + "\n" + _DIAGRAM * 2
    problem = body_problem(body + "Not checked: the Mac canary\n")
    assert problem is not None
    assert "line 5 " in problem


def test_crlf_line_ends_give_the_same_line_number() -> None:
    body = _VALID + "d" * 700 + "\n"
    assert body_problem(body.replace("\n", "\r\n")) == body_problem(body)


def test_a_missing_undo_line_is_named_before_a_wall() -> None:
    problem = body_problem(_lines(200))
    assert problem is not None
    assert "Undo:" in problem


def test_event_problem_ends_a_wall_refusal_with_the_edit_hint(tmp_path: Path) -> None:
    root = _project(tmp_path)
    problem = event_problem(_event(tmp_path, _VALID + "e" * 700), root)
    assert problem is not None
    assert "the limit is 600" in problem
    assert "Edit the PR text" in problem


def test_not_checked_refusal_says_the_answer_goes_on_the_line_that_starts_it() -> None:
    problem = body_problem(f"{_GOOD}Not checked:\n- the Mac canary\n")
    assert problem is not None
    assert "a line that starts `Not checked:`, with the answer on that line" in problem


def test_ready_refuses_a_pr_body_without_a_not_checked_line(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path)
    fake = FakeGitHub(_pull(fixture, body=_GOOD), [_check(fixture.head)])
    _ready_outcome(fixture, fake, monkeypatch, "Not checked")


def _event(
    tmp_path: Path,
    body: str | None,
    *,
    head: str = "task",
    base: str = "main",
    repo: str = "acme/widget",
    author: str = "pat",
) -> str:
    event = {
        "pull_request": {
            "number": 1,
            "body": body,
            "user": {"login": author},
            "head": {"ref": head, "sha": "c" * 40, "repo": {"full_name": repo}},
            "base": {"ref": base, "repo": {"full_name": "acme/widget"}},
        }
    }
    path = tmp_path / "event.json"
    path.write_text(json.dumps(event))
    return str(path)


def _project(
    tmp_path: Path,
    *,
    shipping: bool = True,
    bad_shipping: bool = False,
    ui_paths: list[str] | None = None,
) -> Path:
    root = _fixture(tmp_path, ui_paths=ui_paths).root
    if not shipping or bad_shipping:
        gates = root / "hard-eng.gates.json"
        payload = json.loads(gates.read_text())
        del payload["shipping"]
        if bad_shipping:
            payload["shipping"] = "develop"
        gates.write_text(json.dumps(payload))
    return root


@pytest.mark.parametrize(
    ("body", "head", "base", "shipping", "refused"),
    [
        (None, "task", "main", True, True),
        ("", "task", "main", True, True),
        (_GOOD, "task", "main", True, True),
        (_GOOD, "task", "main", False, True),
        (_VALID, "task", "main", True, False),
        (_VALID, "task", "main", False, False),
        ("", "hard-eng/update", "main", True, False),
        ("", "task", "develop", True, False),
    ],
)
def test_event_problem_exempts_only_the_update_pr_and_other_bases(
    tmp_path: Path,
    body: str | None,
    head: str,
    base: str,
    shipping: bool,
    refused: bool,
) -> None:
    root = _project(tmp_path, shipping=shipping)
    problem = event_problem(_event(tmp_path, body, head=head, base=base), root)
    assert (problem is not None) is refused
    if problem:
        assert "Edit the PR text" in problem


@pytest.mark.parametrize(
    ("author", "refused"),
    [
        ("dependabot[bot]", False),
        ("renovate[bot]", False),
        ("pat", True),
        ("helper[bot]", True),
    ],
)
def test_event_problem_skips_a_dependency_bot_pr_and_checks_each_other_author(
    tmp_path: Path, author: str, refused: bool
) -> None:
    root = _project(tmp_path)
    problem = event_problem(_event(tmp_path, "", author=author), root)
    assert (problem is not None) is refused


def test_event_problem_checks_a_fork_pr_even_on_the_update_branch_name(
    tmp_path: Path,
) -> None:
    root = _project(tmp_path)
    (tmp_path / "fork").mkdir()
    (tmp_path / "own").mkdir()
    fork = _event(tmp_path / "fork", "", head="hard-eng/update", repo="outsider/widget")
    problem = event_problem(fork, root)
    assert problem is not None
    assert "Edit the PR text" in problem
    own = _event(tmp_path / "own", "", head="hard-eng/update")
    assert event_problem(own, root) is None


def test_event_problem_treats_a_gates_file_with_a_bad_shipping_value_as_no_shipping(
    tmp_path: Path,
) -> None:
    root = _project(tmp_path, bad_shipping=True)
    refused = event_problem(_event(tmp_path, _GOOD, base="develop"), root)
    assert refused is not None
    assert event_problem(_event(tmp_path, _VALID, base="develop"), root) is None


_UNCHANGED = "UI appearance: unchanged \u2014 same screen before and after.\n"
_EDIT_HINT = "Edit the PR text; this check runs again on each edit."


def _ui_problem(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    body: str,
    files: list[dict[str, object]],
    ui_paths: list[str] | None = None,
) -> tuple[str | None, list[tuple[str, ...]]]:
    root = _project(tmp_path, ui_paths=["src/**"] if ui_paths is None else ui_paths)
    (tmp_path / "pull").mkdir()
    fake = FakeGitHub(_pull(_fixture(tmp_path / "pull")), [], files)
    _patch_gh(monkeypatch, fake)
    return event_problem(_event(tmp_path, body), root), fake.calls


def test_ship_reads_the_screen_part_of_the_pr_text_check_as_ci_does(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = _project(tmp_path, ui_paths=["src/**"])
    (tmp_path / "pull").mkdir()
    changed: dict[str, object] = {"filename": "src/App.tsx", "status": "modified"}
    fixture = _fixture(tmp_path / "pull")
    fake = FakeGitHub(_pull(fixture, body=_VALID), [], [changed])
    _patch_gh(monkeypatch, fake)
    from_ci = event_problem(_event(tmp_path, _VALID), root)
    assert from_ci is not None
    assert from_ci.startswith("UI changes require distinct Before and After")
    pull = shipping._pull(root, "acme", "widget", 1)
    assert ready_problem(pull, root, 1) == from_ci


def test_remote_check_reads_the_old_name_of_a_file_moved_out_of_ui_paths(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    moved: dict[str, object] = {
        "filename": "lib/App.tsx",
        "previous_filename": "src/App.tsx",
        "status": "renamed",
    }
    problem, _ = _ui_problem(tmp_path, monkeypatch, _VALID, [moved])
    assert problem is not None
    assert problem.startswith("UI changes require distinct Before and After")


def test_remote_check_reads_the_old_name_of_a_moved_file_beside_the_unchanged_note(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    moved: dict[str, object] = {
        "filename": "lib/App.tsx",
        "previous_filename": "src/App.tsx",
        "status": "renamed",
    }
    problem, _ = _ui_problem(tmp_path, monkeypatch, f"{_VALID}\n{_UNCHANGED}", [moved])
    assert "UI appearance: unchanged" in str(problem)


def test_remote_check_refuses_a_ui_change_without_pictures(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    problem, calls = _ui_problem(
        tmp_path, monkeypatch, _VALID, [{"filename": "src/App.tsx"}]
    )
    assert problem is not None
    assert problem.startswith("UI changes require distinct Before and After")
    assert problem.endswith(f". {_EDIT_HINT}")
    assert [call[-1] for call in calls] == [
        "repos/acme/widget/pulls/1/files?per_page=100"
    ]


def _look_block() -> str:
    import look

    record: dict[str, object] = {
        "reviewer": "codex",
        "session": "a" * 64,
        "images": [{"sha256": "b" * 64, "read_at": "2026-11-17T10:00:01Z"}],
        "rules": ["Hierarchy: Pass — one filled button"],
        "outcome": "clean",
    }
    return look.block_text(record)


@pytest.mark.parametrize(
    ("evidence", "changed"),
    [
        (_UI_BODY + "\n" + _look_block() + "\n", {"filename": "src/App.ts"}),
        (_UNCHANGED, {"filename": "src/App.ts", "patch": "-const a = 1\n+const a = 2"}),
        (
            f"{_UI_BODY}\nEvidence: ![Menu](https://github.com/user-attachments/assets/m)\n\n{_look_block()}\n",
            {"filename": "src/App.ts"},
        ),
    ],
    ids=["pictures", "unchanged-note-on-logic", "evidence-picture-with-no-look-line"],
)
def test_remote_check_accepts_a_ui_change_with_pictures_or_an_unchanged_note(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    evidence: str,
    changed: dict[str, object],
) -> None:
    problem, _ = _ui_problem(tmp_path, monkeypatch, _VALID + evidence, [changed])
    assert problem is None


@pytest.mark.parametrize(
    ("changed", "refused"),
    [
        ({"filename": "README.md"}, False),
        ({"filename": "lib/new.ts", "previous_filename": "src/old.ts"}, True),
    ],
)
def test_remote_check_matches_ui_paths_on_new_and_old_names(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    changed: dict[str, object],
    refused: bool,
) -> None:
    problem, _ = _ui_problem(tmp_path, monkeypatch, _VALID, [changed])
    assert (problem is not None) is refused


def test_remote_check_runs_no_files_query_without_ui_paths(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    problem, calls = _ui_problem(
        tmp_path, monkeypatch, _VALID, [{"filename": "src/App.tsx"}], ui_paths=[]
    )
    assert problem is None
    assert calls == []


def test_remote_check_fails_with_one_line_when_the_files_query_fails(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def broken(_root: Path, *_args: str) -> str:
        raise shipping.ShippingError("gh query failed")

    monkeypatch.setattr(shipping, "gh", broken)
    root = _project(tmp_path, ui_paths=["src/**"])
    problem = event_problem(_event(tmp_path, _VALID), root)
    assert problem is not None
    assert "\n" not in problem
    assert problem.startswith("The list of files that the PR changes is unavailable")
    assert "gh query failed" in problem
    assert problem.endswith(f". {_EDIT_HINT}")


def test_remote_check_reports_both_text_faults_and_missing_pictures(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    problem, calls = _ui_problem(
        tmp_path, monkeypatch, _GOOD, [{"filename": "src/App.tsx"}]
    )
    assert problem is not None
    assert "Not checked" in problem
    assert "UI changes require distinct Before and After" in problem
    assert len(calls) == 1


def _workflow_text() -> str:
    return (SOURCE / ".github/workflows/pr-text.yml").read_text()


def _run_step(
    tmp_path: Path, body: str, current: str | None = None
) -> subprocess.CompletedProcess[str]:
    steps = yaml.safe_load(_workflow_text())["jobs"]["pr-text"]["steps"]
    run = next(step["run"] for step in steps if "run" in step)
    work, tools, now, temp = (
        tmp_path / name for name in ("work", "tools", "now", "temp")
    )
    for folder in (work, tools, now, temp):
        folder.mkdir(parents=True)
    (work / ".hooks").symlink_to(SOURCE / ".hooks")
    shutil.copy(_project(tmp_path) / "hard-eng.gates.json", work)
    stand_in = tools / "gh"
    stand_in.write_text('#!/bin/sh\necho "$*" > "$GH_ASKED"\ncat "$GH_ANSWER"\n')
    stand_in.chmod(0o755)
    environment = {
        **os.environ,
        "PATH": f"{tools}{os.pathsep}{os.environ['PATH']}",
        "GITHUB_EVENT_PATH": _event(tmp_path, body),
        "GH_ANSWER": str(now / "none") if current is None else _event(now, current),
        "GH_ASKED": str(tmp_path / "asked"),
        "RUNNER_TEMP": str(temp),
        "PR": "1",
        "REPO": "acme/widget",
    }
    return subprocess.run(
        ["bash", "-c", run],
        check=False,
        cwd=work,
        env=environment,
        capture_output=True,
        text=True,
    )


def test_pr_text_workflow_step_fails_a_pr_whose_text_breaks_the_rules(
    tmp_path: Path,
) -> None:
    refused = _run_step(tmp_path / "bad", _GOOD)
    assert refused.returncode == 1
    assert "Not checked" in refused.stderr
    hostile = "$(touch pwned) `touch pwned` \"'\n" + _GOOD
    attack = _run_step(tmp_path / "attack", hostile)
    assert attack.returncode == 1
    assert not (tmp_path / "attack" / "work" / "pwned").exists()
    assert _run_step(tmp_path / "good", _VALID).returncode == 0


def test_the_step_judges_the_text_that_the_pr_has_now_not_the_text_of_the_event(
    tmp_path: Path,
) -> None:
    mended = _run_step(tmp_path / "mended", _GOOD, current=_VALID)
    assert mended.returncode == 0
    asked = (tmp_path / "mended" / "asked").read_text()
    assert asked == "api repos/acme/widget/pulls/1 --jq {pull_request: .}\n"
    broken = _run_step(tmp_path / "broken", _VALID, current=_GOOD)
    assert broken.returncode == 1
    assert "Not checked" in broken.stderr


def test_a_new_event_cancels_the_running_pr_text_job() -> None:
    job = yaml.safe_load(_workflow_text())["jobs"]["pr-text"]
    assert job["concurrency"] == {
        "group": "pr-text-check-${{ github.event.pull_request.number }}",
        "cancel-in-progress": True,
    }


def test_pr_text_check_runs_on_each_push_and_edit_and_the_footer_job_skips_pushes() -> (
    None
):
    workflow = yaml.safe_load(_workflow_text())
    types = workflow[True]["pull_request"]["types"]
    assert {"opened", "edited", "synchronize", "reopened"} <= set(types)
    assert "if" not in workflow["jobs"]["pr-text"]
    footer = workflow["jobs"]["remove-claude-footer"]["if"]
    assert "github.event.action != 'synchronize'" in footer


def test_each_job_holds_its_own_concurrency_group_so_a_push_cannot_cancel_the_footer() -> (
    None
):
    workflow = yaml.safe_load(_workflow_text())
    assert "concurrency" not in workflow
    assert workflow["jobs"]["remove-claude-footer"]["concurrency"] == {
        "group": (
            "pr-text-${{ github.event.pull_request.number }}-"
            "${{ github.event.action == 'synchronize' && github.run_id || 'footer' }}"
        ),
        "cancel-in-progress": False,
    }


def test_pr_text_job_reads_the_pr_files_with_the_workflow_token_and_nothing_more() -> (
    None
):
    job = yaml.safe_load(_workflow_text())["jobs"]["pr-text"]
    assert job["permissions"] == {"contents": "read", "pull-requests": "read"}
    check = next(step for step in job["steps"] if "run" in step)
    assert check["env"] == {
        "GH_TOKEN": "${{ github.token }}",
        "PR": "${{ github.event.pull_request.number }}",
        "REPO": "${{ github.repository }}",
    }


_COMMAND_PROBLEMS = [
    ("Undo", _VALID.replace("Undo: revert the commits.\n", "")),
    ("Mermaid", _VALID.replace("mermaid", "text")),
    ("Not checked", _GOOD),
]


def _command(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    body: str,
    files: list[dict[str, object]] | None = None,
    pr: str = "1",
) -> tuple[int, str]:
    root = _project(tmp_path, ui_paths=["src/**"])
    (tmp_path / "pull").mkdir()
    fake = FakeGitHub(_pull(_fixture(tmp_path / "pull"), body=body), [], files)
    _patch_gh(monkeypatch, fake)
    return pr_text_command(root, pr), fake.calls[0][-1]


@pytest.mark.parametrize(("part", "body"), _COMMAND_PROBLEMS)
def test_the_pr_text_command_refuses_a_body_that_lacks_a_part(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    part: str,
    body: str,
) -> None:
    code, asked = _command(tmp_path, monkeypatch, body)
    assert code == 1
    assert part in capsys.readouterr().err
    assert asked == "repos/acme/widget/pulls/1"


def test_the_pr_text_command_refuses_a_ui_change_with_no_pictures_or_note(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    code, _ = _command(tmp_path, monkeypatch, _VALID, [{"filename": "src/App.tsx"}])
    assert code == 1
    assert "UI changes require distinct Before and After" in capsys.readouterr().err


@pytest.mark.parametrize(
    "pr", ["1", "https://github.com/acme/widget/pull/1"], ids=["number", "url"]
)
def test_the_pr_text_command_passes_a_good_body(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    pr: str,
) -> None:
    logic: dict[str, object] = {
        "filename": "src/App.ts",
        "patch": "-const a = 1\n+const a = 2",
    }
    code, asked = _command(tmp_path, monkeypatch, _VALID + _UNCHANGED, [logic], pr)
    assert code == 0
    assert asked == "repos/acme/widget/pulls/1"
    assert "PASS pr-text" in capsys.readouterr().out


def test_ready_refuses_a_ui_change_without_pictures_or_a_note(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path, ui_paths=["src/**"])
    fake = FakeGitHub(
        _pull(fixture, body=_VALID, mergeable_state="unstable"),
        [_check(fixture.head, conclusion="failure")],
        [{"filename": "src/App.tsx"}],
    )
    _ready_outcome(fixture, fake, monkeypatch, "UI changes require distinct")


def test_the_pr_text_command_refuses_a_url_of_another_repository(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root = _project(tmp_path)
    (tmp_path / "other").mkdir()
    fake = FakeGitHub(_pull(_fixture(tmp_path / "other")), [])
    _patch_gh(monkeypatch, fake)
    assert pr_text_command(root, "https://github.com/other/widget/pull/1") == 1
    assert "does not match origin" in capsys.readouterr().err
    assert fake.calls == []


def test_body_problem_reports_all_faults_and_long_labels_in_one_pass() -> None:
    bad = _flow('A["First very long label"] --> B["Second very long label"]')
    problem = body_problem(bad)
    assert problem is not None
    for expected in (
        "Undo:",
        "Before and after",
        '"First very long label" has 21 characters',
        '"Second very long label" has 22 characters',
        "Not checked:",
    ):
        assert expected in problem


def test_pr_text_command_checks_local_body_file_without_github_api(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root = _project(tmp_path, ui_paths=["src/**"])
    (root / "src").mkdir()
    (root / "src/App.tsx").write_text("export const A = () => <div/>;\n")
    body = tmp_path / "body.md"
    body.write_text(_GOOD)

    def _no_gh(*_a: object, **_k: object) -> str:
        pytest.fail("gh must not be called")

    monkeypatch.setattr(shipping, "gh", _no_gh)
    assert pr_text_command(root, body_file=str(body), base="HEAD") == 1
    err = capsys.readouterr().err
    assert "Not checked:" in err
    assert "UI changes require distinct Before and After" in err
    body.write_text(_VALID)
    (root / "src/App.tsx").unlink()
    assert pr_text_command(root, body_file=str(body), base="HEAD") == 0
    assert "PASS pr-text:" in capsys.readouterr().out


_LONG = (
    "The new check reads each sentence of the body and refuses any "
    "that runs longer than the limit of twenty words.\n"
)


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
    short = _body_file(tmp_path, _LONG.replace("The new check", "The check"))
    assert pr_text_command(root, body_file=short, base="HEAD") == 0


_FIVE = "One fact.\nTwo facts here. Three now. Four more. Five end.\n"


def test_a_written_body_refuses_a_paragraph_over_four_sentences(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path)
    assert (
        pr_text_command(root, body_file=_body_file(tmp_path, _FIVE), base="HEAD") == 1
    )
    err = capsys.readouterr().err
    assert 'paragraph has 5 sentences (it starts "One fact. Two facts here.' in err
    assert "the limit is 4" in err
    four = _body_file(tmp_path, _FIVE.replace(" Five end.", ""))
    assert pr_text_command(root, body_file=four, base="HEAD") == 0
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
    + f"\n\n```text\n{_words(30)}\n```\n\n    {_words(30)}\n\n"
    + f"<details>\n<summary>More</summary>\n\n{_words(30)}\n\n</details>\n\n"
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
    assert (
        pr_text_command(root, body_file=_body_file(tmp_path, _SKIPPED), base="HEAD")
        == 0
    )


_VERSIONED = (
    "The hook in `.hooks/pr_text.py` now reads 3.12.1 and v1.2.3 bodies, see "
    ".hooks/sentence_measure.py and docs/adr/0003.md for each new plain rule today.\n\n"
    "Python 3.12. Node 22.1.0 works. Use v1.2.3 now. Read .hooks/a.py first.\n"
)


def test_paths_and_versions_count_as_one_word() -> None:
    assert written_body_problems(f"{_VALID}\n{_VERSIONED}") == []
    longer = _VERSIONED.replace("plain rule", "plain short rule")
    assert written_body_problems(f"{_VALID}\n{longer}") == [
        (
            'PR body sentence has 21 words (it starts "The hook in `.hooks/pr_text.py` now reads"); '
            "the limit is 20. Split it into shorter sentences or a list"
        )
    ]
    more = _VERSIONED.replace("first.", "first. Then stop.")
    assert [
        problem.split(" (")[0] for problem in written_body_problems(f"{_VALID}\n{more}")
    ] == ["PR body paragraph has 5 sentences"]


@pytest.mark.parametrize("prose", [_LONG, _FIVE], ids=["sentence", "paragraph"])
def test_ci_ship_and_gitlab_pass_an_open_pr_with_long_sentences(
    tmp_path: Path, prose: str
) -> None:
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


@pytest.mark.parametrize("prose", [_LONG, _FIVE], ids=["sentence", "paragraph"])
def test_pr_text_body_file_refuses_long_prose(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], prose: str
) -> None:
    root = _project(tmp_path)
    assert (
        pr_text_command(root, body_file=_body_file(tmp_path, prose), base="HEAD") == 1
    )
    err = capsys.readouterr().err
    limit = "the limit is 20" if prose == _LONG else "the limit is 4"
    assert limit in err
    assert f'it starts "{" ".join(prose.split()[:3])}' in err


def test_remove_claude_footer_skips_gh_api_when_event_body_has_no_footer(
    tmp_path: Path,
) -> None:
    steps = yaml.safe_load(_workflow_text())["jobs"]["remove-claude-footer"]["steps"]
    run = next(step["run"] for step in steps if "run" in step)
    work, tools, temp = (tmp_path / n for n in ("work", "tools", "temp"))
    for d in (work, tools, temp):
        d.mkdir()
    (work / ".hooks").symlink_to(SOURCE / ".hooks")
    asked = tmp_path / "asked"
    fake_gh = tools / "gh"
    fake_gh.write_text('#!/bin/sh\necho "$*" >> "$GH_ASKED"\n')
    fake_gh.chmod(0o755)
    env = {
        **os.environ,
        "PATH": f"{tools}{os.pathsep}{os.environ['PATH']}",
        "GITHUB_EVENT_PATH": _event(tmp_path, _VALID),
        "GH_ASKED": str(asked),
        "RUNNER_TEMP": str(temp),
        "PR": "1",
        "REPO": "acme/widget",
    }
    done = subprocess.run(
        ["bash", "-c", run],
        cwd=work,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    assert done.returncode == 0
    assert not asked.exists()


def test_local_body_file_fails_on_bad_base_and_treats_binary_ui_asset_as_visible(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = _project(tmp_path, ui_paths=["src/**"])
    (root / "src").mkdir()
    asset = root / "src/logo.png"
    asset.write_bytes(b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dold")
    subprocess.run(["git", "add", "src/logo.png"], cwd=root, check=True)
    subprocess.run(["git", "commit", "-q", "-m", "asset"], cwd=root, check=True)
    asset.write_bytes(b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dnew")
    body = tmp_path / "body.md"
    body.write_text(_VALID + _UNCHANGED)
    assert pr_text_command(root, body_file=str(body), base="no-such-ref") == 1
    assert "no-such-ref" in capsys.readouterr().err
    assert pr_text_command(root, body_file=str(body), base="HEAD") == 1
    assert "UI appearance: unchanged" in capsys.readouterr().err
    after_only = _VALID + "After: ![a](https://github.com/user-attachments/assets/a)\n"
    body.write_text(after_only)
    assert pr_text_command(root, body_file=str(body), base="HEAD") == 1
    err = capsys.readouterr().err
    assert "Before and After" in err and "Look review:" in err
    no_ui_dir = tmp_path / "no-ui"
    no_ui_dir.mkdir()
    no_ui = _project(no_ui_dir, ui_paths=[])
    body.write_text(_VALID)
    assert pr_text_command(no_ui, body_file=str(body), base="no-such-ref") == 1
    assert "no-such-ref" in capsys.readouterr().err
