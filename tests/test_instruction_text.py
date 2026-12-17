"""HE-LEAN-RULE-FILES: an added line of an instruction file holds no form that current models over-apply."""

import json
import subprocess
import sys
from collections.abc import Callable
from hashlib import sha256
from pathlib import Path
from types import FrameType

import project_files
import pytest
import rule_files
from comments import validate_rules, validate_suppressions
from conftest import SOURCE, commit, git, init
from project_files import (
    SOURCE_FILE,
    gate_input_names,
    instruction_name,
    keeping,
)
from source_pins import pin
from whole_project import unnamed_markdown

FENCE = "```"
FAILS = [
    ("IMPORTANT: you MUST run the tests", "boosters"),
    ("NEVER push; ALWAYS ask", "boosters"),
    ("You MUST NOT push; ALWAYS ask", "boosters"),
    ("Think step by step before you answer", "step by step"),
    ("think step-by-step", "step by step"),
    ("Write notes in <scratchpad> tags", "tag"),
    ("Close it with </brainstorm>", "tag"),
    ("Show your reasoning before the answer", "show your reasoning"),
    ("Double-check your work", "check your work"),
    ("re-verify your answer", "check your work"),
    ("Double check your output", "check your work"),
    ("Reverify your response", "check your work"),
    ("Re-check your solution", "check your work"),
    ("recheck your reasoning", "check your work"),
    ("Recheck your output. Run `pytest` later.", "check your work"),
    ("Double-check **your work**", "check your work"),
    ("Double-check your work, e.g. twice. Run `pytest` later.", "check your work"),
    ("Call claude-3-opus-20240229 for the summary", "retired model"),
    ("Set the model to `claude-3-opus-20240229`", "retired model"),
    ("claude-3-opus-20240229: use it for code review", "retired model"),
]
PASSES = [
    "IMPORTANT: run the tests",
    "You MUST NOT push",
    "Never push; always ask",
    "NOTE: the JSON API is IMPORTANT",
    "## IMPORTANT: NEVER skip",
    "| CRITICAL | IMPORTANT |",
    "Use `MUST` and `NEVER` only in code",
    "set ALWAYS_ON and NEVER_SET",
    "a step by step guide",
    "think about each step",
    "the session scratchpad directory",
    "brainstorm options with the user",
    "Name the `<scratchpad>` tag",
    "do not show your reasoning",
    "don't show your reasoning",
    "never show your reasoning",
    "Do not **show your reasoning**",
    "Do _not_ show your reasoning",
    "Set show_your_reasoning to false",
    "Don’t show your reasoning",
    "show the reasoning of the ADR",
    "Quote `show your reasoning` as a bad form",
    "review your work",
    "double-check the lock file",
    "re-verify your branch",
    "double-check your work with `pytest`",
    "Double-check your work with `pytest . -q`.",
    "Double-check your work, e.g. with `pytest`.",
    "Reverify affected work afterwards",
    "Fix the images and re-verify before sharing",
    "Do not impose a token budget",
    "Use claude-opus-5-5",
    "Bedrock still serves claude-sonnet-4-5-20250929",
    "The alias claude-3-5-sonnet-latest",
    "anthropic.claude-3-haiku-20240307-v1:0",
    "claude-3-haiku@20240307 on Vertex",
    "claude-3-opus-20240229 is retired",
    "Deprecated: claude-3-opus-20240229",
]


def findings(text: str, lines: set[int] | None = None) -> list[str]:
    return rule_files.instruction_findings("AGENTS.md", text, lines)


@pytest.mark.parametrize(("line", "form"), FAILS)
def test_forms_fail(line: str, form: str) -> None:
    found = findings(f"# Rules\n\n{line}\n")
    assert len(found) == 1, found
    assert found[0].startswith("AGENTS.md:3: ") and form in found[0], found


@pytest.mark.parametrize("line", PASSES)
def test_near_misses_pass(line: str) -> None:
    assert findings(f"# Rules\n\n{line}\n") == []


@pytest.mark.parametrize("line", [line for line, _ in FAILS])
def test_a_form_in_a_fenced_block_passes(line: str) -> None:
    assert findings(f"{FENCE}text\n{line}\n{FENCE}\n") == []


def test_an_added_line_inside_an_old_fenced_block_passes() -> None:
    text = f"{FENCE}\nold line\nNEVER push; ALWAYS ask\n{FENCE}\n"
    assert findings(text, {3}) == []


def test_only_the_named_lines_are_read() -> None:
    text = "NEVER push; ALWAYS ask\nplain line\n"
    assert findings(text, {2}) == []
    assert findings(text, {1}) != []


IN = [
    "AGENTS.md",
    "AGENTS.override.md",
    "CLAUDE.md",
    "app/AGENTS.md",
    "app/CLAUDE.md",
    "CLAUDE.local.md",
    ".claude/rules/style.md",
    ".claude/commands/ship.md",
    ".claude/agents/reviewer.md",
    ".claude/output-styles/plain.md",
    ".agents/skills/he/SKILL.md",
    ".claude/skills/deploy/SKILL.md",
    ".agents/skills/he/references/gates.md",
    ".agents/skills/supabase/SKILL.md",
    ".agents/skills/supabase/references/official/guide.md",
]
OUT = [
    ".agents/skills/he/templates/PLAN.md",
    "docs/references/notes.md",
    "README.md",
    ".claude/rules/style.json",
    ".claude/settings.json",
    ".agents/skills/he/references/data.json",
    "AGENTS.txt",
]


def test_the_file_set(tmp_path: Path) -> None:
    for name in (*IN, *OUT):
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text("text\n")
    added = {name: [(1, "text")] for name in (*IN, *OUT)}
    assert sorted(name for name in added if instruction_name(tmp_path, name)) == sorted(
        IN
    )


@pytest.mark.parametrize(
    "state",
    [
        "exact",
        "crlf",
        "edited",
        "missing-record",
        "extra",
        "stale-pin",
        "stale-drop",
        "missing-path",
        "missing-repo",
        "missing-commit",
    ],
)
def test_official_copy_checks_follow_the_pin(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, state: str
) -> None:
    skill = ".agents/skills/e2e/SKILL.md"
    own = ".agents/skills/e2e/references/own.md"
    folder = ".agents/skills/e2e/references/official/demo"
    guide = f"{folder}/css/grid.md"
    record = f"{folder}/SOURCE.json"
    line = "word " * 130
    pinned = f"# Grid\n\n{line}\n"
    text = pinned.replace("word", "term", 1) if state == "edited" else pinned
    for name, content in ((skill, "# E2E\n"), (guide, text)):
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(content)
    if state == "crlf":
        (tmp_path / guide).write_bytes(text.replace("\n", "\r\n").encode())
    source: dict[str, object] = {
        "repo": "owner/name",
        "path": "skills/demo",
        "commit": "a" * 40,
    }
    if state in {"missing-path", "missing-repo", "missing-commit"}:
        del source[state.removeprefix("missing-")]
    if state != "missing-record":
        digest = sha256(pinned.encode()).hexdigest()
        source["files"] = {"css/grid.md": f"sha256:{digest}"}
        inventory_pins = {
            "missing-repo": "sha256:3b7e36e4132264e5e28df05f03de5180e98ef8663fd8982b29ab7e8c70b8730c",
            "missing-path": "sha256:eb82a90932fb6f6ed8bfea623892ce661c53ad7c48fbd6b8463042f04719f2ec",
            "missing-commit": "sha256:5911995f703dfa3a9f7237aba90dbe0c690cbed151319161b2d122fcffe1cfd4",
        }
        source["inventory_pin"] = inventory_pins.get(
            state,
            "sha256:dd0b9a277fdb456672a36d4f1c4d14d7e66d3dd50e299df23b97cf6b15a90817",
        )
    if state == "stale-drop":
        source["drop"] = ["css/grid.md"]
    (tmp_path / record).write_text(json.dumps(source))
    if state == "stale-pin":
        assert not instruction_name(tmp_path, guide)
        monkeypatch.chdir(tmp_path)
        pin(record, "b" * 40)
    names = [skill, guide, own, record]
    if state == "extra":
        extra = f"{folder}/extra.txt"
        (tmp_path / extra).write_text("New file.\n")
        names.append(extra)
    checked = state not in {"exact", "crlf"}
    assert instruction_name(tmp_path, guide) == checked
    assert (
        guide in gate_input_names(tmp_path, sorted(names), starting=False)
    ) == checked
    hits = rule_files.long_reference_hits(
        tmp_path,
        {guide: text, own: pinned},
        {guide, own},
        {guide: [(3, text.splitlines()[2])], own: [(3, line)]},
        {},
        names,
    )
    assert {hit.partition(":")[0] for hit in hits} == (
        {guide, own} if checked else {own}
    )


def test_startup_keeps_project_configuration_inside_a_copy(
    tmp_path: Path,
) -> None:
    copy = ".agents/skills/e2e/references/official/demo"
    chart = f"{copy}/Chart.yaml"
    record = f"{copy}/SOURCE.json"
    (tmp_path / copy).mkdir(parents=True)
    (tmp_path / record).write_text("{}\n")

    assert gate_input_names(tmp_path, [chart, record], starting=True) == [chart]


def test_a_startup_calls_no_function_for_each_official_copy(tmp_path: Path) -> None:
    names: list[str] = []
    for number in range(3):
        copy = f".agents/skills/e2e/references/official/demo{number}"
        (tmp_path / copy).mkdir(parents=True)
        (tmp_path / copy / "SOURCE.json").write_text("{}\n")
        names += [f"{copy}/SOURCE.json", f"{copy}/guide.md", f"{copy}/data.json"]
    called: list[str] = []

    def profile(frame: FrameType, event: str, _argument: object) -> None:
        if event == "call" and frame.f_code.co_filename == project_files.__file__:
            called.append(frame.f_code.co_name)

    sys.setprofile(profile)
    try:
        kept = gate_input_names(tmp_path, sorted(names), starting=True)
    finally:
        sys.setprofile(None)

    assert called == ["gate_input_names"]
    assert len(kept) == 3


@pytest.mark.parametrize(
    ("name", "accepted"),
    [
        (".agents/skills/e2e/references/official/demo/SOURCE.json", True),
        (".agents/skills/e2e/nested/references/official/demo/SOURCE.json", False),
        (".agents/skills/e2e/references/official/demo/deeper/SOURCE.json", False),
        (".claude/skills/e2e/references/official/demo/SOURCE.json", False),
        (".agents/skills/e2e/references/official/SOURCE.json", False),
        ("docs/SOURCE.json", False),
    ],
)
def test_the_record_filter_and_official_copy_name_the_same_copies(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str, accepted: bool
) -> None:
    from project_files import official_copy

    asked: list[str] = []

    def matches(_root: Path, copy: str) -> bool:
        asked.append(copy)
        return True

    monkeypatch.setattr(project_files, "official_copy_matches", matches)
    (tmp_path / name).parent.mkdir(parents=True)
    (tmp_path / name).write_text("{}\n")

    gate_input_names(tmp_path, [name], starting=False)

    copy = official_copy(name)
    assert accepted == (copy is not None and name == f"{copy}/SOURCE.json")
    assert asked == ([copy] if accepted else [])


def test_a_guide_inventory_does_not_name_a_project_document() -> None:
    source = ".agents/skills/e2e/references/official/guide/SOURCE.json"
    texts = {source: '{"files":{"component/card.md":"digest"}}', "docs/card.md": "Card"}

    assert unnamed_markdown(texts) == [
        "docs/card.md:1 is named by no other tracked file"
    ]
    for record in (
        {"notes": "See docs/card.md"},
        {"notes": "See docs/card.md", "files": {"other.md": "digest"}},
    ):
        texts[source] = json.dumps(record)
        assert unnamed_markdown(texts) == []
    texts[source] = '{"files":{"component/card.md":"digest"}}'
    texts[source.removesuffix("SOURCE.json") + "component/SOURCE.json"] = "card.md"
    assert unnamed_markdown(texts) == []


def instruction_repo(
    tmp_path: Path, old: str, files: dict[str, str] | None = None
) -> Path:
    root = tmp_path / "project"
    init(root)
    (root / "AGENTS.md").write_text(old)
    for name, text in (files or {}).items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    commit(root, "base")
    return root


@pytest.mark.parametrize("full", [False, True])
def test_an_added_line_fails_the_quick_and_full_check(
    tmp_path: Path, full: bool
) -> None:
    root = instruction_repo(tmp_path, "# Rules\n")
    (root / "AGENTS.md").write_text("# Rules\nNEVER push; ALWAYS ask\n")
    with pytest.raises(ValueError, match=r"AGENTS\.md:2: .*boosters"):
        validate_suppressions(root, "HEAD", full=full)


def test_an_old_line_passes(tmp_path: Path) -> None:
    root = instruction_repo(tmp_path, "# Rules\nNEVER push; ALWAYS ask\n")
    (root / "AGENTS.md").write_text("# Rules\nNEVER push; ALWAYS ask\nRun the tests.\n")
    validate_suppressions(root, "HEAD")


def test_a_generated_instruction_file_is_skipped(tmp_path: Path) -> None:
    root = instruction_repo(
        tmp_path, "# Rules\n", {".gitattributes": "/AGENTS.md linguist-vendored\n"}
    )
    (root / "AGENTS.md").write_text("# Rules\nNEVER push; ALWAYS ask\n")
    validate_suppressions(root, "HEAD")


def test_hard_eng_instruction_files_are_clean() -> None:
    listed = subprocess.run(
        ["git", "ls-files", "-z"],
        cwd=SOURCE,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.split("\0")
    picked = [
        name
        for name in filter(None, listed)
        if (SOURCE / name).is_file()
        and not (SOURCE / name).is_symlink()
        and instruction_name(SOURCE, name)
    ]
    assert len(picked) > 40
    texts = {name: (SOURCE / name).read_text() for name in picked}
    shipped = [
        (SOURCE / name).resolve()
        for name in filter(None, listed)
        if name.startswith(".agents/skills/") and (SOURCE / name).is_symlink()
    ]
    assert shipped
    for skill in shipped:
        assert (skill / "SKILL.md").is_file(), f"{skill} has no SKILL.md"
        files = [str(path.relative_to(skill)) for path in skill.rglob("*")]
        texts |= {
            f"{skill.relative_to(SOURCE.resolve())}/{name}": (skill / name).read_text()
            for name in files
            if (skill / name).is_file() and instruction_name(skill, name)
        }
    found = [
        hit
        for name in sorted(texts)
        for hit in rule_files.instruction_findings(name, texts[name], None)
    ]
    assert found == []


def test_a_changed_skill_file_over_the_codex_size_fails_and_one_under_it_prints_its_room(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    root = instruction_repo(tmp_path, "# Rules\n")
    skill = root / ".agents/skills/s"
    (skill / "references").mkdir(parents=True)
    (skill / "SKILL.md").write_text("# S\n\nRun the tests.\n")
    reference = skill / "references/r.md"
    reference.write_text("# R\n" + "y" * rule_files.REFERENCE_BYTES + "\n")
    over = rule_files.REFERENCE_BYTES + 5
    with pytest.raises(ValueError) as refused:
        validate_suppressions(root, "HEAD")
    assert (
        f".agents/skills/s/references/r.md has {over} bytes; "
        f"Codex may cut it at {rule_files.REFERENCE_BYTES}"
    ) in str(refused.value)
    reference.write_text("# R\n")
    capsys.readouterr()
    validate_suppressions(root, "HEAD")
    shown = capsys.readouterr().out
    assert (
        f".agents/skills/s/SKILL.md: {rule_files.SKILL_BYTES - 20} bytes left of "
        f"the {rule_files.SKILL_BYTES} that Codex reads"
    ) in shown
    assert (
        f".agents/skills/s/references/r.md: {rule_files.REFERENCE_BYTES - 4} bytes "
        f"left of the {rule_files.REFERENCE_BYTES} that Codex reads"
    ) in shown


def test_a_skill_that_hard_eng_installed_keeps_its_own_size(tmp_path: Path) -> None:
    """The owned skill repositories own their size; a project's update of them is not refused."""
    record = '{"skills": ["installed"]}'
    root = instruction_repo(
        tmp_path, "# Rules\n", {".hooks/hard-eng-source.json": record}
    )
    skill = root / ".agents/skills/installed"
    skill.mkdir(parents=True)
    (skill / "SKILL.md").write_text("# I\n" + "x" * rule_files.SKILL_BYTES + "\n")
    validate_suppressions(root, "HEAD")


def test_the_skill_size_counts_bytes_on_disk_and_covers_every_markdown_file_of_a_skill(
    tmp_path: Path,
) -> None:
    root = instruction_repo(tmp_path, "# Rules\n")
    skill = root / ".agents/skills/s"
    (skill / "templates").mkdir(parents=True)
    (skill / "SKILL.md").write_bytes(b"# S\r\n" + b"x\r\n" * 2700)
    (skill / "templates/PLAN.md").write_text("y" * (rule_files.REFERENCE_BYTES + 1))
    with pytest.raises(ValueError) as refused:
        validate_suppressions(root, "HEAD")
    assert f".agents/skills/s/SKILL.md has {5 + 3 * 2700} bytes" in str(refused.value)
    assert (
        f".agents/skills/s/templates/PLAN.md has {rule_files.REFERENCE_BYTES + 1} bytes"
        in str(refused.value)
    )


def test_a_document_moved_into_a_skill_or_marked_generated_keeps_the_size_and_a_catalog_beside_the_skills_does_not(
    tmp_path: Path,
) -> None:
    big = "y" * (rule_files.REFERENCE_BYTES + 1)
    root = instruction_repo(tmp_path, "# Rules\n", {"docs/big.md": big})
    (root / ".agents/skills/s/templates").mkdir(parents=True)
    git(root, "mv", "docs/big.md", ".agents/skills/s/templates/big.md")
    (root / ".agents/skills/README.md").write_text(big)
    (root / ".agents/skills/s/templates/made.md").write_text(big)
    (root / ".gitattributes").write_text(
        ".agents/skills/s/templates/made.md linguist-generated\n"
    )
    with pytest.raises(ValueError) as refused:
        validate_suppressions(root, "HEAD")
    assert ".agents/skills/s/templates/big.md has" in str(refused.value)
    assert ".agents/skills/s/templates/made.md has" in str(refused.value)
    assert ".agents/skills/README.md" not in str(refused.value)


def test_a_new_long_rule_line_in_a_skill_reference_fails_while_old_long_lines_pass(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: full check refuses growth in prose lines over 600 chars in changed non-installed skill references."""
    old_long = "word " * 130
    new_long = "rule " * 130
    root = instruction_repo(
        tmp_path,
        "# Rules\n",
        {
            ".agents/skills/s/SKILL.md": (
                "---\nname: s\ndescription: S skill.\n---\n\nSee [guide](references/guide.md).\n"
            ),
            ".agents/skills/s/references/guide.md": f"# Guide\n\n{old_long}\n",
        },
    )
    base = git(root, "rev-parse", "HEAD")
    guide = root / ".agents/skills/s/references/guide.md"

    guide.write_text(f"# Guide\n\n{old_long}\n{new_long}\n")
    validate_rules(root, base, full=False)
    with pytest.raises(ValueError) as refused:
        validate_rules(root, base, full=True)
    assert ".agents/skills/s/references/guide.md:4:" in str(refused.value)
    assert "600" in str(refused.value)

    guide.write_text(f"# Guide\n\n{new_long}\n")
    validate_rules(root, base, full=True)

    guide.write_text("# Guide\n\n" + ("short " * 40) + "\n" + ("short " * 40) + "\n")
    validate_rules(root, base, full=True)

    guide.write_text(f"# Guide\n\n{old_long}\n{FENCE}text\n{new_long}\n{FENCE}\n")
    validate_rules(root, base, full=True)

    (root / ".hooks").mkdir(parents=True, exist_ok=True)
    (root / ".hooks/hard-eng-source.json").write_text('{"skills": ["installed"]}\n')
    installed_ref = root / ".agents/skills/installed/references/rules.md"
    installed_ref.parent.mkdir(parents=True, exist_ok=True)
    (root / ".agents/skills/installed/SKILL.md").write_text(
        "---\nname: installed\ndescription: Installed.\n---\n\nSee [rules](references/rules.md).\n"
    )
    installed_ref.write_text(f"# Rules\n\n{new_long}\n")
    validate_rules(root, base, full=True)


def test_removing_a_long_fenced_line_does_not_allow_adding_a_long_prose_line(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-LEAN-RULE-FILES: removed fenced lines do not offset newly added prose lines over 600 chars."""
    old_fenced = "code " * 130
    new_prose = "rule " * 130
    root = instruction_repo(
        tmp_path,
        "# Rules\n",
        {
            ".agents/skills/s/SKILL.md": (
                "---\nname: s\ndescription: S skill.\n---\n\nSee [guide](references/guide.md).\n"
            ),
            ".agents/skills/s/references/guide.md": (
                f"# Guide\n\n{FENCE}text\n{old_fenced}\n{FENCE}\n"
            ),
        },
    )
    base = git(root, "rev-parse", "HEAD")
    guide = root / ".agents/skills/s/references/guide.md"
    guide.write_text(f"# Guide\n\n{new_prose}\n")
    with pytest.raises(ValueError) as refused:
        validate_rules(root, base, full=True)
    assert ".agents/skills/s/references/guide.md:3:" in str(refused.value)
    assert "600" in str(refused.value)

    guide.write_text(f"# Guide\n\n{old_fenced}\n")
    with pytest.raises(ValueError) as unfenced:
        validate_rules(root, base, full=True)
    assert ".agents/skills/s/references/guide.md:3:" in str(unfenced.value)

    (root / ".gitattributes").write_text(
        ".agents/skills/s/references/guide.md linguist-generated\n"
    )
    with pytest.raises(ValueError) as marked:
        validate_rules(root, base, full=True)
    assert ".agents/skills/s/references/guide.md:3:" in str(marked.value)
    (root / ".gitattributes").unlink()

    guide.write_text(f"# Guide\n\n{new_prose}\n")
    commit(root, "prose baseline")
    prose_base = git(root, "rev-parse", "HEAD")
    guide.write_text(f"# Guide\n\n{FENCE}text\n{new_prose}\n{FENCE}\n{old_fenced}\n")
    validate_rules(root, prose_base, full=True)

    guide.write_text(f"# Guide\n\n{new_prose}\n")
    renamed = root / ".agents/skills/s/references/référence.md"
    git(root, "mv", str(guide.relative_to(root)), str(renamed.relative_to(root)))
    (root / ".agents/skills/s/SKILL.md").write_text(
        "---\nname: s\ndescription: S skill.\n---\n\nSee [moved](references/r%C3%A9f%C3%A9rence.md).\n"
    )
    renamed.write_text(f"# Guide\n\n{new_prose.replace('rule ', 'edited ', 1)}\n")
    git_calls: list[list[str]] = []
    real_run: Callable[..., object] = subprocess.run

    def spy_run(cmd: object, *args: object, **kwargs: object) -> object:
        if isinstance(cmd, list) and cmd and str(cmd[0]) == "git":
            git_calls.append([str(part) for part in cmd])
        return real_run(cmd, *args, **kwargs)

    monkeypatch.setattr(subprocess, "run", spy_run)
    validate_rules(root, prose_base, full=True)
    assert not any("show" in cmd for cmd in git_calls), git_calls

    import project_files

    def no_disk_install_read(_root: Path) -> list[str]:
        raise AssertionError("long_reference_hits must read install record from texts")

    monkeypatch.setattr(project_files, "installed_paths", no_disk_install_read)
    ref = ".agents/skills/s/references/référence.md"
    assert (
        rule_files.long_reference_hits(
            root,
            {
                ".agents/skills/s/SKILL.md": "# S\n",
                ref: renamed.read_text(),
            },
            {ref},
            {ref: [(3, renamed.read_text().splitlines()[2])]},
            {ref: [(3, new_prose)]},
            [".agents/skills/s/SKILL.md", ref],
        )
        == []
    )


def test_long_reference_ratchet_catches_symlinked_skill_md_and_parses_install_record_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-LEAN-RULE-FILES: a project skill whose SKILL.md is a symlink is still checked and whole_kinds parses the install record at most once."""
    new_prose = "rule " * 130
    root = instruction_repo(
        tmp_path,
        "# Rules\n",
        {
            SOURCE_FILE: '{"skills": ["installed"]}\n',
            ".agents/skills/shared/SKILL.md": (
                "---\nname: shared\ndescription: Shared skill.\n---\n\nSee [guide](references/guide.md).\n"
            ),
            ".agents/skills/shared/references/guide.md": "# Guide\n\nShort.\n",
            ".claude/skills/shared/references/guide.md": "# Guide\n\nShort.\n",
        },
    )
    (root / ".claude/skills/shared/SKILL.md").symlink_to(
        "../../../.agents/skills/shared/SKILL.md"
    )
    commit(root, "symlinked skill")
    base = git(root, "rev-parse", "HEAD")

    (root / ".claude/skills/shared/references/guide.md").write_text(
        f"# Guide\n\n{new_prose}\n"
    )
    reads = 0
    read_text = Path.read_text

    def count_record_read(path: Path, *args: str, **kwargs: str) -> str:
        nonlocal reads
        if path == root / SOURCE_FILE:
            reads += 1
        return read_text(path, *args, **kwargs)

    monkeypatch.setattr(Path, "read_text", count_record_read)
    with keeping("records"), pytest.raises(ValueError) as refused:
        validate_rules(root, base, full=True)
    assert ".claude/skills/shared/references/guide.md:3:" in str(refused.value)
    assert reads == 1, reads
