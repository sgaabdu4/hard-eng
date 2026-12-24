"""A UI file that only the project's formatter rewrote shows users nothing new; any changed text in it still does (#1414)."""

import json
import os
import sys
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
from unittest.mock import Mock

import local_ui_proof
import pytest
from conftest import commit, git
from gate_config import JsonValue
from test_local_ui_proof import (
    DESIGN,
    NO_UX,
    clear_ci,
    looked_at_clean_capture,
)
from test_shipping import _fixture
from ui_proof import Described

BASE_APP = (
    "type Tone =\n"
    "  | 'calm'\n"
    "  | 'loud';\n"
    "export const App = ({ tone }: { tone: Tone }) => <p className='note'>Old {tone}</p>;\n"
)
FORMATTED_APP = (
    'type Tone = "calm" | "loud";\n'
    "export const App = ({ tone }: { tone: Tone }) => (\n"
    '\t<p className="note">Old {tone}</p>\n'
    ");\n"
)
OLD_CONFIG = (
    '{"javascript":{"formatter":{"quoteStyle":"single","jsxQuoteStyle":"single"}},'
    '"formatter":{"indentStyle":"space"}}\n'
)
OLD_FORMATTED_APP = (
    "type Tone = 'calm' | 'loud';\n"
    "export const App = ({ tone }: { tone: Tone }) => (\n"
    "  <p className='note'>Old {tone}</p>\n"
    ");\n"
)
BASE_LESS = ".a{ b: c }\n"
SPACED_LESS = ".a {\n\tb: c;\n}\n"
FAKE_BIOME = """
import json, sys
from pathlib import Path

here = Path(__file__).parent
with (here / "calls.log").open("a") as log:
    log.write(json.dumps(sys.argv[1:]) + "\\n")
outputs = json.loads((here / "outputs.json").read_text())
if "--write" in sys.argv:
    for name in sys.argv[sys.argv.index("--") + 1 :]:
        path = Path(name)
        known = outputs.get(Path("biome.json").read_text(), {})
        path.write_text(known.get(path.read_text(), path.read_text()))
"""


def fake_biome(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """Biome 2.6.11 output for these inputs and configs, recorded from the real tool: it joins the union, writes the configured quotes and indent, and leaves `.less` alone."""
    folder = tmp_path / "bin"
    folder.mkdir(parents=True)
    (folder / "outputs.json").write_text(
        json.dumps(
            {
                "{}\n": {BASE_APP: FORMATTED_APP},
                OLD_CONFIG: {BASE_APP: OLD_FORMATTED_APP},
            }
        )
    )
    script = folder / "biome"
    script.write_text(f"#!{sys.executable}\n{FAKE_BIOME}")
    script.chmod(0o755)
    from tool_setup import TOOL_VERSIONS

    store = tmp_path / "tool-store"
    pinned = store / "installs/npm-biomejs-biome" / TOOL_VERSIONS["biome"]
    pinned.mkdir(parents=True)
    (pinned / "bin").symlink_to(folder)
    monkeypatch.setenv("HARD_ENG_NATIVE_DATA_DIR", str(store))
    monkeypatch.setenv("PATH", f"{folder}{os.pathsep}{os.environ['PATH']}")
    monkeypatch.setattr("tool_setup.provision_batch", Mock())
    return folder / "calls.log"


def commit_base(root: Path, files: Mapping[str, str]) -> None:
    """Write these files and make their commit the main branch, here and on the remote."""
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "base")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "main"))


def reformat_repo(
    tmp_path: Path, base: dict[str, str], head: dict[str, str], config: str = "{}\n"
) -> Path:
    root = _fixture(tmp_path, ui_paths=["src/**"]).root
    (root / ".git/info/exclude").write_text(".hard-eng/\n")
    gates = json.loads((root / "hard-eng.gates.json").read_text())
    gates["packages"] = [
        {"path": ".", "checks": [{"name": "format", "command": ["biome", "ci", "src"]}]}
    ]
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    (root / "biome.json").write_text(config)
    commit_base(root, base)
    (root / "biome.json").write_text("{}\n")
    for name, text in head.items():
        (root / name).write_text(text)
    plan = (root / "PLAN.md").read_text()
    assert NO_UX in plan
    (root / "PLAN.md").write_text(plan.replace("no product release", "a reformat"))
    commit(root, "formatter update")
    return root


def test_a_formatter_only_reformat_is_not_a_visible_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    calls = fake_biome(tmp_path, monkeypatch)
    root = reformat_repo(
        tmp_path, {"src/App.tsx": BASE_APP}, {"src/App.tsx": FORMATTED_APP}
    )
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    assert len(calls.read_text().splitlines()) == 1
    assert git(root, "worktree", "list", "--porcelain").count("worktree ") == 1


def test_a_reformat_with_changed_jsx_text_is_still_visible(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    fake_biome(tmp_path, monkeypatch)
    edited = FORMATTED_APP.replace("Old {tone}", "Olds {tone}")
    root = reformat_repo(tmp_path, {"src/App.tsx": BASE_APP}, {"src/App.tsx": edited})
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "ux_reference says N/A" in problem
    assert "src/App.tsx" in problem


def test_a_file_that_biome_does_not_format_stays_visible(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    fake_biome(tmp_path, monkeypatch)
    root = reformat_repo(
        tmp_path,
        {"src/App.tsx": BASE_APP, "src/app.less": BASE_LESS},
        {"src/App.tsx": FORMATTED_APP, "src/app.less": SPACED_LESS},
    )
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "ux_reference says N/A" in problem
    assert "src/app.less" in problem and "src/App.tsx" not in problem


def test_a_passing_check_never_runs_the_formatter(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    calls = fake_biome(tmp_path / "tool", monkeypatch)
    root, _, _ = looked_at_clean_capture(tmp_path / "work", design=DESIGN)
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    assert not calls.exists()
    from tool_setup import provision_batch

    assert isinstance(provision_batch, Mock) and not provision_batch.called


def test_the_base_text_is_formatted_with_the_heads_formatter_config(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    fake_biome(tmp_path, monkeypatch)
    root = reformat_repo(
        tmp_path,
        {"src/App.tsx": BASE_APP},
        {"src/App.tsx": FORMATTED_APP},
        config=OLD_CONFIG,
    )
    assert git(root, "show", "origin/main:biome.json") == OLD_CONFIG.strip()
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None


def format_only_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, head_app: str = FORMATTED_APP
) -> tuple[Path, Path]:
    clear_ci(monkeypatch)
    calls = fake_biome(tmp_path, monkeypatch)
    root = reformat_repo(tmp_path, {"src/App.tsx": BASE_APP}, {"src/App.tsx": head_app})
    return root, calls


def test_the_challenge_start_asks_for_no_look_on_a_format_only_branch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    import challenge_host

    root, _ = format_only_branch(tmp_path, monkeypatch)
    challenge_host.look_notice(root, None)
    assert "Look still has to pass" not in capsys.readouterr().out


def test_a_text_change_in_a_reformat_still_asks_for_look_at_the_challenge_start(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import challenge_host

    edited = FORMATTED_APP.replace("Old {tone}", "Olds {tone}")
    root, _ = format_only_branch(tmp_path, monkeypatch, edited)
    assert "src/App.tsx" in challenge_host.look_first(root, None)


def test_ship_status_lists_no_look_step_on_a_format_only_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ship_status

    root, _ = format_only_branch(tmp_path, monkeypatch)
    assert "look" not in ship_status.steps_left(root, git(root, "rev-parse", "HEAD"))


def test_look_prepare_asks_for_no_route_on_a_format_only_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import look_prepare

    root, _ = format_only_branch(tmp_path, monkeypatch)
    with pytest.raises(ValueError, match="no visible UI change needs a capture"):
        look_prepare._evidence(root)


def test_every_reader_reuses_one_formatter_run(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import challenge_host
    import ship_status
    import ui_needs

    root, calls = format_only_branch(tmp_path, monkeypatch)
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    assert challenge_host.look_first(root, None) == ""
    assert "look" not in ship_status.steps_left(root, git(root, "rev-parse", "HEAD"))
    assert ui_needs.head_evidence(root) is None
    assert len(calls.read_text().splitlines()) == 1


def test_mock_first_skips_a_format_only_reformat(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from plan_order import order_problem

    root, _ = format_only_branch(tmp_path, monkeypatch)
    order_problem(root, git(root, "rev-parse", "origin/main"))


def test_mock_first_still_judges_a_reformat_with_changed_jsx_text(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from plan_order import order_problem

    edited = FORMATTED_APP.replace("Old {tone}", "Olds {tone}")
    root, _ = format_only_branch(tmp_path, monkeypatch, edited)
    with pytest.raises(ValueError, match="mock first .*src/App.tsx"):
        order_problem(root, git(root, "rev-parse", "origin/main"))


def local_body(root: Path, note: str = "") -> list[str]:
    from pr_text import local_body_problems
    from test_pr_text import _VALID

    return local_body_problems(root, _VALID + note, "origin/main", None)


def test_local_pr_text_asks_no_screen_evidence_for_a_format_only_reformat(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _ = format_only_branch(tmp_path, monkeypatch)
    assert local_body(root) == []


def test_local_pr_text_still_asks_screen_evidence_for_changed_jsx_text(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    edited = FORMATTED_APP.replace("Old {tone}", "Olds {tone}")
    root, _ = format_only_branch(tmp_path, monkeypatch, edited)
    assert local_body(root)


def ship_evidence(root: Path, note: str = "") -> None:
    from conftest import default_policy
    from pr_text import _attach_local_patches, _local_changed_files
    from ship_scope import _ui_evidence
    from shipping import _PullRequest
    from test_pr_text import _VALID

    base = git(root, "rev-parse", "origin/main")
    files = _local_changed_files(root, base, None)
    _attach_local_patches(root, base, files, ["src/**"], None)
    pull = _PullRequest(
        state="open",
        draft=False,
        head_ref="feature",
        head_sha=git(root, "rev-parse", "HEAD"),
        head_repository="o/r",
        base_ref="main",
        base_repository="o/r",
        body=_VALID + note,
        mergeable=True,
        mergeable_state="clean",
        merged=False,
        merged_at=None,
        merge_commit_sha=None,
        commits=1,
        rebaseable=True,
        base_sha=base,
    )
    policy = default_policy()
    policy["ui_paths"] = ["src/**"]
    _ui_evidence(root, pull, files, policy, root / "PLAN.md", None)


def test_ship_asks_no_screen_evidence_for_a_format_only_reformat(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, _ = format_only_branch(tmp_path, monkeypatch)
    ship_evidence(root)


def test_ship_still_asks_screen_evidence_for_changed_jsx_text(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from shipping import ShippingError

    edited = FORMATTED_APP.replace("Old {tone}", "Olds {tone}")
    root, _ = format_only_branch(tmp_path, monkeypatch, edited)
    with pytest.raises(ShippingError):
        ship_evidence(root)


def formatter_runs(calls: Path) -> int:
    return len(calls.read_text().splitlines()) if calls.exists() else 0


def test_a_point_equal_to_the_head_finds_no_format_only_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, calls = format_only_branch(tmp_path, monkeypatch)
    head = git(root, "rev-parse", "HEAD")
    found = local_ui_proof.format_only_names(root, head, ["src/App.tsx"], head)
    assert found == frozenset() and formatter_runs(calls) == 0


@pytest.mark.parametrize("point", ["", "no-such-ref"])
def test_a_point_that_names_no_commit_finds_no_format_only_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, point: str
) -> None:
    root, calls = format_only_branch(tmp_path, monkeypatch)
    assert local_ui_proof.format_only_names(root, point, ["src/App.tsx"]) == frozenset()
    assert formatter_runs(calls) == 0


def test_a_file_unchanged_since_the_point_is_not_format_only(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from local_ui_proof import format_only

    root, _ = format_only_branch(tmp_path, monkeypatch)
    reformatted = git(root, "rev-parse", "HEAD")
    (root / "notes.txt").write_text("later\n")
    commit(root, "later work")
    assert format_only(root, reformatted, ["src/App.tsx"], "HEAD") == set()


def test_a_file_added_on_the_branch_stays_visible(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    fake_biome(tmp_path, monkeypatch)
    root = reformat_repo(
        tmp_path, {"src/keep.txt": "kept\n"}, {"src/App.tsx": FORMATTED_APP}
    )
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None and "src/App.tsx" in problem


def test_the_local_readers_keep_every_file_when_the_point_is_the_head(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, calls = format_only_branch(tmp_path, monkeypatch)
    context = local_ui_proof.local_visible_context(root, "origin/main")
    assert context is not None
    head = git(root, "rev-parse", "HEAD")
    assert local_ui_proof.shown_context(root, head, context) == context
    assert formatter_runs(calls) == 0


@dataclass(frozen=True)
class Pull:
    head_sha: str
    base_ref: str = "main"
    body: str = ""


def retried(root: Path, pull: Pull, reason: str = "") -> tuple[list[int], str]:
    from pr_text import _attach_local_patches, _local_changed_files

    base = git(root, "rev-parse", "origin/main")
    files = _local_changed_files(root, base, None)
    _attach_local_patches(root, base, files, ["src/**"], None)
    seen: list[int] = []

    def judge(
        root: Path,
        pull: Described,
        files: list[dict[str, JsonValue]],
        patterns: list[str],
    ) -> None:
        seen.append(len(files))
        raise ValueError(reason or f"refusal {len(seen)}")

    with pytest.raises(ValueError) as raised:
        local_ui_proof.format_only_retry(judge)(root, pull, files, ["src/**"])
    return seen, str(raised.value)


def beside_a_real_change(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    clear_ci(monkeypatch)
    fake_biome(tmp_path, monkeypatch)
    return reformat_repo(
        tmp_path,
        {"src/App.tsx": BASE_APP},
        {"src/App.tsx": FORMATTED_APP, "src/Note.tsx": "export const N = 1;\n"},
    )


def test_the_retry_refusal_is_raised_when_the_retry_also_fails(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = beside_a_real_change(tmp_path, monkeypatch)
    seen, text = retried(root, Pull(git(root, "rev-parse", "HEAD")))
    assert len(seen) == 2 and seen[1] == seen[0] - 1 and text == "refusal 2"


def test_a_refusal_about_no_file_reads_the_same_after_the_retry(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = beside_a_real_change(tmp_path, monkeypatch)
    reason = "the PR base has no capture"
    seen, text = retried(root, Pull(git(root, "rev-parse", "HEAD")), reason)
    assert len(seen) == 2 and text == reason


def test_ship_and_local_pr_text_name_only_the_really_changed_file(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from shipping import ShippingError

    root = beside_a_real_change(tmp_path, monkeypatch)
    note = "\nUI appearance: unchanged — the note only moved\n"
    with pytest.raises(ShippingError) as raised:
        ship_evidence(root, note)
    local = "\n".join(local_body(root, note))
    named = [
        {name for name in ("src/App.tsx", "src/Note.tsx") if name in text}
        for text in (str(raised.value), local)
    ]
    assert named == [{"src/Note.tsx"}, {"src/Note.tsx"}]


def test_a_missing_base_keeps_every_file_and_starts_no_formatter(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, calls = format_only_branch(tmp_path, monkeypatch)
    seen, text = retried(root, Pull(git(root, "rev-parse", "HEAD"), "no-such-branch"))
    assert len(seen) == 1 and text == "refusal 1" and formatter_runs(calls) == 0
