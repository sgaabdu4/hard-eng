"""A version move in a requirements text file or a Deno manifest keeps the debt exemption of a dependency update; any other change of the file does not."""

import json
from pathlib import Path

import debt
import debt_change
import pytest
import ship_scope
from change_size import dependency_bump_needs_no_plan, size_verdict
from conftest import commit, git, init
from test_debt_schedule import adopted, project, schedules

__all__ = ["project"]

PLAN = {"features/bump/PLAN.md": "# Plan\n\nStatus: Ready\n"}
DIGEST, NEXT = "sha256:" + "a" * 64, "sha256:" + "b" * 64
REQUIREMENTS = f"""# made by a tool
--index-url https://pypi.org/simple
-r other.txt
httpx==0.27.0 \\
    --hash={DIGEST} \\
    --hash=sha256:{"c" * 64}
    # via app
rich[jupyter] >=13.0,<14 ; python_version >= "3.12"  # keep
plain
tool @ https://example.invalid/tool-1.0.whl
git+https://example.invalid/repo@v1.0
./local/part==1
"""
DENO = json.dumps(
    {
        "version": "1.0.0",
        "tasks": {"dev": "deno run -A main.ts"},
        "imports": {
            "chalk": "npm:chalk@5.3.0",
            "@std/assert": "jsr:@std/assert@^1.0.0",
            "deep": "npm:/@scope/part@~2.1.0/sub/path",
            "bare": "npm:left-pad",
            "remote": "https://example.invalid/std@1.0.0/mod.ts",
            "own": "./own.ts",
        },
    },
    indent=2,
)
DENOC = "{\n  // the tasks\n  " + DENO[1:-2].strip() + ",\n}\n"
LOCK = '{"version": "4"}\n'
BASE = {
    "requirements.txt": REQUIREMENTS,
    "requirements-dev.txt": "pytest==8.0\n",
    "constraints.txt": "idna<4\n",
    "deno.json": DENO,
    "web/deno.jsonc": DENOC,
    "deno.lock": LOCK,
}
Edit = tuple[str, str, str]
NEW_HASH = (f"--hash={DIGEST}", f"--hash={NEXT}")
MOVES: dict[str, list[Edit]] = {
    "requirements version": [("requirements.txt", "httpx==0.27.0", "httpx==0.28.0")],
    "requirements version with its hash": [
        ("requirements.txt", "httpx==0.27.0", "httpx==0.28.0"),
        ("requirements.txt", *NEW_HASH),
    ],
    "requirements version with one hash fewer": [
        ("requirements.txt", "httpx==0.27.0", "httpx==0.28.0"),
        ("requirements.txt", f" \\\n    --hash=sha256:{'c' * 64}", ""),
    ],
    "requirements range beside extras and a marker": [
        ("requirements.txt", ">=13.0,<14", ">=14.1, <15")
    ],
    "requirements comment": [("requirements.txt", "# keep", "# held")],
    "other requirements name": [("requirements-dev.txt", "8.0", "8.1.2")],
    "constraints": [("constraints.txt", "idna<4", "idna<5")],
    "npm import": [("deno.json", "chalk@5.3.0", "chalk@5.4.1")],
    "jsr import": [("deno.json", "assert@^1.0.0", "assert@^1.0.2")],
    "import with a path": [("deno.json", "part@~2.1.0", "part@~2.2.0")],
    "deno manifest with its lock": [
        ("deno.json", "chalk@5.3.0", "chalk@5.4.1"),
        ("deno.lock", '"4"', '"5"'),
    ],
    "deno manifest with comments": [("web/deno.jsonc", "chalk@5.3.0", "chalk@5.4.1")],
}
OTHERS: dict[str, list[Edit]] = {
    "added package": [("requirements.txt", "plain\n", "plain\nnew==1.0\n")],
    "removed package": [("requirements.txt", "plain\n", "")],
    "renamed package": [("requirements.txt", "httpx==0.27.0", "httpy==0.27.0")],
    "changed extra": [("requirements.txt", "[jupyter]", "[all]")],
    "changed marker": [("requirements.txt", '>= "3.12"', '>= "3.13"')],
    "removed marker": [("requirements.txt", ' ; python_version >= "3.12"', "")],
    "changed index": [("requirements.txt", "pypi.org", "example.invalid")],
    "changed include": [("requirements.txt", "-r other.txt", "-r more.txt")],
    "hash at the same version": [("requirements.txt", *NEW_HASH)],
    "hash algorithm": [
        ("requirements.txt", "httpx==0.27.0", "httpx==0.28.0"),
        ("requirements.txt", f"--hash={DIGEST}", f"--hash=md5:{'a' * 32}"),
    ],
    "no hash": [
        ("requirements.txt", "httpx==0.27.0", "httpx==0.28.0"),
        (
            "requirements.txt",
            f" \\\n    --hash={DIGEST} \\\n    --hash=sha256:{'c' * 64}",
            "",
        ),
    ],
    "package that gains a version": [("requirements.txt", "plain\n", "plain==1.0\n")],
    "package that loses its version": [
        ("requirements-dev.txt", "pytest==8.0", "pytest")
    ],
    "package that becomes a URL": [
        (
            "requirements-dev.txt",
            "pytest==8.0",
            "pytest @ https://example.invalid/p.whl",
        )
    ],
    "option after the version": [
        ("requirements-dev.txt", "pytest==8.0", "pytest==8.1 --config-settings=a=b")
    ],
    "package file URL": [("requirements.txt", "tool-1.0", "tool-1.1")],
    "git source": [("requirements.txt", "@v1.0", "@v1.1")],
    "git host": [("requirements.txt", "git+https://example", "git+https://other")],
    "local path": [("requirements.txt", "part==1", "part==2")],
    "version in a comment made a line": [
        ("requirements.txt", "# made by a tool", "made==1.0")
    ],
    "deno own version": [("deno.json", '"1.0.0"', '"1.0.1"')],
    "deno task": [("deno.json", "deno run -A", "deno run")],
    "deno import name": [("deno.json", "npm:chalk@", "npm:chalk-next@")],
    "deno import key": [("deno.json", '"chalk":', '"paint":')],
    "deno registry": [("deno.json", "npm:chalk", "jsr:chalk")],
    "deno import path": [("deno.json", "/sub/path", "/sub/other")],
    "deno import that gains a version": [
        ("deno.json", "npm:left-pad", "npm:left-pad@1.3.0")
    ],
    "deno tag": [("deno.json", "chalk@5.3.0", "chalk@latest")],
    "deno remote import": [("deno.json", "std@1.0.0", "std@1.1.0")],
    "deno own file": [("deno.json", "./own.ts", "./other.ts")],
    "deno file that does not read": [("deno.json", '"imports": {', '"imports": ')],
    "deno manifest that is a list": [("deno.json", DENO, "[1,]")],
    "deno lock alone": [("deno.lock", '"4"', '"5"')],
    "added key beside comments": [
        ("web/deno.jsonc", "// the tasks", '"unstable": ["kv"],')
    ],
}


def moved(tmp_path: Path, edits: list[Edit]) -> tuple[Path, str]:
    """A branch with the edits and a plan of its own, not yet committed."""
    root = tmp_path / "repo"
    init(root)
    write(root, BASE)
    base = commit(root, "base").strip()
    git(root, "switch", "-qc", "bump")
    for name, old, new in edits:
        text = (root / name).read_text()
        assert text.count(old) == 1, (name, old)
        (root / name).write_text(text.replace(old, new))
    write(root, PLAN)
    return root, base


def write(root: Path, files: dict[str, str]) -> None:
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)


@pytest.mark.parametrize("edits", MOVES.values(), ids=MOVES)
def test_a_version_move_with_its_plan_owes_no_debt_fix(
    tmp_path: Path, edits: list[Edit]
) -> None:
    root, base = moved(tmp_path, edits)
    assert debt_change.dependency_bump(root, base, planned=True)


@pytest.mark.parametrize("edits", OTHERS.values(), ids=OTHERS)
def test_any_other_change_still_owes_the_debt_fix(
    tmp_path: Path, edits: list[Edit]
) -> None:
    root, base = moved(tmp_path, edits)
    assert not debt_change.dependency_bump(root, base, planned=True)


@pytest.mark.parametrize("edits", MOVES.values(), ids=MOVES)
def test_a_version_move_still_needs_a_plan(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, edits: list[Edit]
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    root, base = moved(tmp_path, edits)
    names = {name for name, _, _ in edits}
    (root / next(iter(PLAN))).unlink()
    commit(root, "bump")
    assert not dependency_bump_needs_no_plan(root, base, names)
    small = names == {"constraints.txt"}
    assert (ship_scope.ship_size(root)[0], size_verdict(root)[0]) == (small, small)


@pytest.mark.parametrize(
    ("name", "old", "new"),
    [
        ("requirements.txt", "httpx==0.27.0", "httpx==0.28.0"),
        ("deno.json", "chalk@5.3.0", "chalk@5.4.1"),
    ],
)
def test_the_debt_schedule_skips_a_planned_version_move(
    project: Path, name: str, old: str, new: str
) -> None:
    write(project, {name: BASE[name], "deno.lock": LOCK})
    adopted(project)
    main = commit(project, "Update Hard Eng")
    git(project, "switch", "-qc", "bump")
    changed = BASE[name].replace(old, new)
    write(project, {name: changed, "deno.lock": '{"version": "5"}\n', **PLAN})
    commit(project, "bump with its plan")
    debt.require_shrink(project, main)
    assert debt.record(project, [], set(), {}) == 0
    assert schedules(project) == [(2, 0)]
    write(project, {"module.py": "value = 1\n"})
    commit(project, "other work beside the update")
    with pytest.raises(ValueError, match="does not count this PR"):
        debt.require_shrink(project, main)
