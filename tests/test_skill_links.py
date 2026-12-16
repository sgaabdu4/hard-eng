"""Keep distributed skills loadable: readable frontmatter, whole bodies, resolvable links."""

import json
import os
import re
import shlex
import shutil
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import doc_checks
import pytest
from conftest import SOURCE, commit, init, skill_folders
from doc_checks import skill_lines
from rule_files import REFERENCE_BYTES, SKILL_BYTES, skill_size
from test_setup import repository
from whole_project import validate_whole_project


def skill_paths(root: Path) -> set[str]:
    """Case-exact installed paths; symlinked skills keep their .agents/skills path."""
    found = {".agents/skills"}
    for skill in skill_folders(root):
        for directory, names, files in os.walk(skill, followlinks=True):
            relative = Path(directory).relative_to(root)
            found.add(relative.as_posix())
            found.update((relative / name).as_posix() for name in names + files)
    return found


def skill_documents(root: Path) -> list[Path]:
    """The Markdown files of the skills in a checkout's own tree: a linked skill belongs to its submodule, and a folder that is not a skill is never opened."""
    return [
        document
        for skill in skill_folders(root)
        if not skill.is_symlink()
        for document in sorted(skill.glob("**/*.md"))
    ]


def link_failures(root: Path) -> list[str]:
    """Hard Eng's own skills, linked submodule skills too, resolved against the case-exact installed paths."""
    failures = [
        f"{skill.name}: SKILL.md is missing; is its submodule initialized?"
        for skill in skill_folders(root)
        if not (skill / "SKILL.md").is_file()
    ]
    paths = skill_paths(root)
    documents = sorted(name for name in paths if name.endswith(".md"))
    return failures + doc_checks.link_failures(root, documents, paths.__contains__)


def frontmatter_failures(root: Path) -> list[str]:
    return doc_checks.frontmatter_failures(root, skill_folders(root))


def size_failures(root: Path) -> list[str]:
    """Symlinked skills come from submodules that own their own size."""
    return [
        failure
        for skill in skill_folders(root)
        if not skill.is_symlink()
        for document in sorted(skill.rglob("*.md"))
        for failure in skill_size(
            root, document.relative_to(root).as_posix(), document.stat().st_size
        )
    ]


SCRIPT_CALL = re.compile(r"\b(?:bun|node|python3|bash|sh)\s+(?:\./)?scripts/[\w./-]*")


def script_call_failures(root: Path) -> list[str]:
    """Codex starts each shell call in the project root, so a call relative to the skill folder fails."""
    return [
        f"{source}:{number} {call.group()}: name the script by its path from the skill"
        for source in sorted(n for n in skill_paths(root) if n.endswith(".md"))
        for number, line, _ in skill_lines((root / source).read_text())
        for call in SCRIPT_CALL.finditer(line)
    ]


COMMAND = re.compile(r"hard-eng\.py ([a-z][a-z0-9-]*)([^`\n|]*)")


def command_failures(root: Path, documents: list[Path]) -> list[str]:
    """A command or flag that docs name but the CLI lacks sends agents into a usage error."""
    script = [sys.executable, str(root / ".hooks/hard-eng.py")]
    usage: dict[str, str] = {}
    failures: list[str] = []
    for document in documents:
        for name, rest in COMMAND.findall(document.read_text()):
            if name not in usage:
                shown = subprocess.run(
                    [*script, name, "--help"],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                usage[name] = shown.stdout if shown.returncode == 0 else ""
            missing = [
                flag
                for flag in re.findall(r"--[a-z][a-z-]*", rest)
                if not re.search(re.escape(flag) + "(?![a-z-])", usage[name])
            ]
            if not usage[name] or missing:
                failures.append(
                    f"{document.relative_to(root)}: hard-eng.py {name} {' '.join(missing)}".rstrip()
                )
    return failures


def skill(root: Path, name: str, text: str) -> None:
    (root / name).mkdir(parents=True)
    (root / name / "SKILL.md").write_text(text)


def test_documented_commands_and_flags_exist() -> None:
    documents = [
        SOURCE / "AGENTS.md",
        SOURCE / "README.md",
        *skill_documents(SOURCE),
    ]
    assert command_failures(SOURCE, documents) == []


def test_documented_time_limit_command_fails_on_a_missing_program() -> None:
    text = (SOURCE / ".agents/skills/he-build/SKILL.md").read_text()
    (limit,) = re.findall(r"`(perl -e '[^'`]*') <s> <cmd>`", text)
    run = subprocess.run(
        [*shlex.split(limit), "5", "hard-eng-no-such-program"], check=False
    )
    assert run.returncode == 127


def test_an_unknown_command_or_flag_in_docs_fails(tmp_path: Path) -> None:
    shutil.copytree(SOURCE / ".hooks", tmp_path / ".hooks")
    doc = tmp_path / "doc.md"
    doc.write_text(
        "Run `hard-eng.py check --base x`, `hard-eng.py chek` and `hard-eng.py ship --merge`.\n"
    )
    assert command_failures(tmp_path, [doc]) == [
        "doc.md: hard-eng.py chek",
        "doc.md: hard-eng.py ship --merge",
    ]


def test_distributed_skill_links_resolve() -> None:
    assert link_failures(SOURCE) == []


def test_a_leftover_folder_that_git_ignores_is_not_a_skill_and_a_broken_link_still_is(
    tmp_path: Path,
) -> None:
    root = tmp_path / "project"
    init(root)
    skills = root / ".agents/skills"
    (skills / "kept").mkdir(parents=True)
    (skills / "kept/SKILL.md").write_text("---\nname: kept\n---\n")
    (skills / ".gitignore").write_text("/removed/\n")
    package = skills / "removed/node_modules/tool"
    package.mkdir(parents=True)
    (package / "README.md").write_text("[guide](CONTRIBUTING.md)\n")
    (skills / "linked").symlink_to("../skill-sources/missing")
    assert [entry.name for entry in skill_folders(root)] == ["kept", "linked"]
    assert link_failures(root) == [
        "linked: SKILL.md is missing; is its submodule initialized?"
    ]
    assert skill_documents(root) == [skills / "kept/SKILL.md"]


def test_installed_skill_links_resolve_without_stack_skills(
    installer: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("APPWRITE_ENDPOINT", raising=False)
    repository(tmp_path)
    installer.install(tmp_path)
    assert not (tmp_path / ".agents/skills/appwrite-backend").exists()
    assert not (tmp_path / ".agents/skills/building-flutter-apps").exists()
    assert link_failures(tmp_path) == []


def test_broken_links_fail_and_valid_equivalents_pass(tmp_path: Path) -> None:
    skills = tmp_path / ".agents/skills"
    source = tmp_path / ".agents/skill-sources/canonical/skills"
    skill(skills, "he", "# Plan checks\n\n## Plan checks\n")
    skill(skills, "local", "# Local\n")
    (skills / "local/references").mkdir()
    (skills / "local/references/guide.md").write_text("# Guide\n")
    skill(
        source,
        "canonical",
        "# Canonical\n\n"
        "[ok](../he/SKILL.md#plan-checks-1) [ok](#canonical) [web](https://x.test/) [here](#nowhere)\n"
        "[gone](../he/MISSING.md) [anchor](../he/SKILL.md#absent) [case](../HE/SKILL.md)\n"
        "`[code](absent.md)`\n\n"
        "```text\n[example](generated/PLAN.md)\n```\n\n"
        "```mermaid\nflowchart LR\n"
        "  A --> B[../local/references/guide.md]\n"
        "  A --> C[../local/references/lost.md]\n"
        "  A --> D[Compact PLAN.md]\n"
        '  click B "../local/references/guide.md#guide"\n'
        '  click C "../local/references/guide.md#lost"\n'
        "```\n",
    )
    (skills / "canonical").symlink_to(source / "canonical", target_is_directory=True)
    (skills / "uninitialized").symlink_to(source / "absent", target_is_directory=True)

    assert link_failures(tmp_path) == [
        "uninitialized: SKILL.md is missing; is its submodule initialized?",
        ".agents/skills/canonical/SKILL.md:3 #nowhere: missing section",
        ".agents/skills/canonical/SKILL.md:4 ../he/MISSING.md: missing file",
        ".agents/skills/canonical/SKILL.md:4 ../he/SKILL.md#absent: missing section",
        ".agents/skills/canonical/SKILL.md:4 ../HE/SKILL.md: missing file",
        ".agents/skills/canonical/SKILL.md:14 ../local/references/lost.md: missing file",
        (
            ".agents/skills/canonical/SKILL.md:17 ../local/references/guide.md#lost: "
            "missing section"
        ),
    ]


def test_distributed_skills_call_scripts_by_path_from_any_folder() -> None:
    assert script_call_failures(SOURCE) == []


def test_a_script_call_relative_to_the_skill_folder_fails(tmp_path: Path) -> None:
    skill(
        tmp_path / ".agents/skills",
        "video",
        "# Video\n\n"
        "```bash\nbun scripts/record.mjs --out /tmp/x\n```\n\n"
        "Then `python3 ./scripts/review.py`.\n\n"
        "```bash\nbun <skill>/scripts/record.mjs\n"
        "python3 .agents/skills/video/scripts/review.py\n"
        "ls scripts/\n```\n",
    )

    assert script_call_failures(tmp_path) == [
        ".agents/skills/video/SKILL.md:4 bun scripts/record.mjs: name the script by its path from the skill",
        ".agents/skills/video/SKILL.md:7 python3 ./scripts/review.py: name the script by its path from the skill",
    ]


def test_distributed_skill_frontmatter_loads() -> None:
    assert frontmatter_failures(SOURCE) == []


def test_unreadable_frontmatter_fails_and_valid_equivalent_passes(
    tmp_path: Path,
) -> None:
    skills = tmp_path / ".agents/skills"
    skill(
        skills,
        "valid",
        '---\nname: valid\ndescription: "Use when: quoted colon"\n---\n',
    )
    skill(
        skills, "unquoted", "---\nname: unquoted\ndescription: Use when: colon\n---\n"
    )
    skill(skills, "late", "\n---\nname: late\ndescription: Late opener.\n---\n")
    skill(skills, "unclosed", "---\nname: unclosed\ndescription: No closer.\n")
    skill(skills, "renamed", "---\nname: other\ndescription: Wrong name.\n---\n")
    skill(skills, "silent", "---\nname: silent\n---\n")
    skill(skills, "long", f"---\nname: long\ndescription: {'x' * 1025}\n---\n")
    skill(skills, "hashed", "---\nname: hashed\ndescription: Use for C #1 work.\n---\n")
    skill(
        skills, "quoted", '---\nname: quoted\ndescription: "Use for C #1 work."\n---\n'
    )
    skill(
        skills,
        "manual",
        "---\nname: manual\ndescription: Manual.\ndisable-model-invocation: true\n---\n",
    )
    skill(skills, "implicit", "---\nname: implicit\ndescription: Implicit.\n---\n")
    for name, implicit in (("manual", "true"), ("implicit", "false")):
        (skills / name / "agents").mkdir()
        (skills / name / "agents/openai.yaml").write_text(
            f"policy:\n  allow_implicit_invocation: {implicit}\n"
        )

    assert frontmatter_failures(tmp_path) == [
        ".agents/skills/hashed: description must be quoted: ' #' starts a YAML comment",
        ".agents/skills/implicit: disable-model-invocation and Codex allow_implicit_invocation disagree",
        ".agents/skills/late: frontmatter must open on line 1 and close",
        ".agents/skills/long: description must be 1-1024 characters",
        ".agents/skills/manual: disable-model-invocation and Codex allow_implicit_invocation disagree",
        ".agents/skills/renamed: name must match its directory",
        ".agents/skills/silent: description must be 1-1024 characters",
        ".agents/skills/unclosed: frontmatter must open on line 1 and close",
        ".agents/skills/unquoted: invalid YAML: mapping values are not allowed here",
    ]


def test_distributed_skills_fit_the_codex_skill_limit() -> None:
    assert size_failures(SOURCE) == []


def test_an_oversized_skill_fails_unless_a_submodule_owns_it(tmp_path: Path) -> None:
    skills = tmp_path / ".agents/skills"
    skill(skills, "full", "x" * SKILL_BYTES)
    skill(skills, "over", "x" * (SKILL_BYTES + 1))
    skill(tmp_path / "submodule", "linked", "x" * (SKILL_BYTES + 1))
    (skills / "linked").symlink_to(tmp_path / "submodule/linked")

    assert size_failures(tmp_path) == [
        (
            f".agents/skills/over/SKILL.md has {SKILL_BYTES + 1} bytes; "
            f"Codex may cut it at {SKILL_BYTES}"
        )
    ]


def test_an_oversized_reference_fails_unless_a_submodule_owns_it(
    tmp_path: Path,
) -> None:
    skills = tmp_path / ".agents/skills"
    skill(skills, "local", "# Local\n")
    skill(tmp_path / "submodule", "linked", "# Linked\n")
    for owner in (skills / "local", tmp_path / "submodule/linked"):
        (owner / "references").mkdir()
        (owner / "references/full.md").write_text("x" * REFERENCE_BYTES)
        (owner / "references/over.md").write_text("x" * (REFERENCE_BYTES + 1))
    (skills / "linked").symlink_to(tmp_path / "submodule/linked")

    assert size_failures(tmp_path) == [
        (
            f".agents/skills/local/references/over.md has {REFERENCE_BYTES + 1} bytes; "
            f"Codex may cut it at {REFERENCE_BYTES}"
        )
    ]


FRONT = "---\nname: {}\ndescription: A skill.\n---\n"


def project_skill(root: Path, folder: str, name: str, text: str) -> None:
    (root / folder / name).mkdir(parents=True)
    (root / folder / name / "SKILL.md").write_text(text)


def full_check_refusal(root: Path) -> str:
    with pytest.raises(ValueError) as refused:
        validate_whole_project(root)
    return str(refused.value)


def guided_project(tmp_path: Path) -> Path:
    root = tmp_path / "project"
    init(root)
    (root / ".hooks").mkdir()
    (root / ".hooks/hard-eng-source.json").write_text('{"revision": "a", "skills": []}')
    (root / "docs").mkdir()
    (root / "docs/guide.md").write_text("# Guide\n")
    return root


def test_a_project_skill_with_a_dead_link_or_bad_frontmatter_fails_the_full_check(
    tmp_path: Path,
) -> None:
    root = guided_project(tmp_path)
    mine = (
        FRONT.format("mine") + "\n[guide](../../../docs/guide.md) [gone](missing.md)\n"
        "[hidden](references/hidden.md#hidden)\n"
    )
    project_skill(root, ".agents/skills", "mine", mine)
    (root / ".agents/skills/mine/references").mkdir()
    (root / ".agents/skills/mine/references/hidden.md").write_text(
        "<!--\n# Hidden\n-->\n"
    )
    project_skill(root, ".claude/skills", "notes", FRONT.format("other"))
    project_skill(root, ".codex/skills", "bad", "No frontmatter.\n")
    message = full_check_refusal(root)
    assert ".agents/skills/mine/SKILL.md:6 missing.md: missing file" in message
    assert "guide.md" not in message
    assert "references/hidden.md#hidden: missing section" in message
    assert ".claude/skills/notes: name must match its directory" in message
    assert ".codex/skills/bad: frontmatter must open on line 1 and close" in message


def test_installed_hard_eng_skills_are_not_checked_again(tmp_path: Path) -> None:
    root = tmp_path / "project"
    init(root)
    (root / ".hooks").mkdir()
    (root / ".hooks/hard-eng-source.json").write_text(
        json.dumps({"revision": "a" * 40, "skills": ["he"]})
    )
    project_skill(root, ".agents/skills", "he", "No frontmatter.\n[gone](lost.md)\n")
    (root / ".claude/skills").mkdir(parents=True)
    (root / ".claude/skills/he").symlink_to("../../.agents/skills/he")
    project_skill(root, ".codex/skills", "he", FRONT.format("he") + "[x](codex.md)\n")
    project_skill(root, ".agents/skills", "mine", FRONT.format("mine") + "[x](y.md)\n")
    message = full_check_refusal(root)
    assert ".agents/skills/mine/SKILL.md:5 y.md: missing file" in message
    assert "lost.md" not in message
    assert ".agents/skills/he" not in message
    assert ".codex/skills/he/SKILL.md:5 codex.md: missing file" in message
    (root / ".hooks/hard-eng-source.json").unlink()
    validate_whole_project(root)


def test_a_project_skill_fails_only_for_what_a_host_cannot_load(tmp_path: Path) -> None:
    root = guided_project(tmp_path)
    head = FRONT.format("mine").replace("A skill.", "Make fixtures. # keep it short")
    links = (
        "[g](/docs/guide.md) [s](references/Setup%20Guide.md#setup)\n"
        "<!-- [old](retired.md) -->\n"
    )
    chart = "```mermaid\nflowchart LR\n  A[build/report.json] --> B\n```\n"
    project_skill(root, ".agents/skills", "mine", f"{head}\n{links}\n{chart}")
    skill = root / ".agents/skills/mine"
    (skill / "references").mkdir()
    (skill / "references/Setup Guide.md").write_text("Setup\n-----\n\nSteps.\n")
    (root / ".agents/skills/templates").mkdir()
    (root / ".agents/skills/templates/example.md").write_text("[x](missing.md)\n")
    (skill / "references/old.md").write_text("# Old\n")
    (skill / "agents").mkdir()
    (skill / "agents/openai.yaml").write_text("policy: [\n")
    commit(root, "Add a project skill")
    (skill / "references/old.md").unlink()
    validate_whole_project(root)
