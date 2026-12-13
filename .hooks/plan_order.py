"""The order of a branch's commits: a plan's acceptance rows come before the tests they name, and a recorded, approved mock comes before screen code. One `git log` read per check."""

import codecs
import os
import re
import subprocess
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field
from datetime import datetime
from fnmatch import fnmatchcase
from pathlib import Path, PurePosixPath

from gate_config import SOURCE_FILE, changed_files
from plans import (
    CHECKBOX_LABEL,
    CHECKBOX_REST,
    PLACEHOLDERS,
    acceptance_references,
    line_references,
    plan_files,
    plan_sections,
    plan_status,
)

RULE_FILE = ".hooks/plan_order.py"
PROPOSED = re.compile(r"^Proposed: *!\[[^\]\n]*\]\((\S[^)\n]*)\)")
MOCK_APPROVAL = re.compile(
    r"^Mock approval: (Human-loop|Autonomous) — .*?"
    r'(?:"(?!<[^"\n]*>")[^"\n]*\w[^"\n]*"|“(?!<[^”\n]*>”)[^”\n]*\w[^”\n]*”)'
)
MOCK_FORM = (
    "add two lines to the ux_reference section of one of those plans. First "
    "`Proposed: ![Proposed](<image path>)`; keep the image file in a git-ignored "
    "folder of this worktree. "
    "Then one of these. Human-loop: `Mock approval: Human-loop — \"<the person's "
    'answer, word for word>" (<place>)`. Autonomous: `Mock approval: Autonomous — '
    '"<the user\'s words that grant autonomous work>" (<place>)`. For Autonomous, '
    "run `look` on the image until it passes; for a web screen, the image must be "
    "the capture file that `browser measure` writes, with no finding"
)
REWRITE = "rebuild the branch so that this commit comes first, then push it again"
REGRESSION_ROW = "- [ ] Regression:"
ROW_SEARCH = "-S" + REGRESSION_ROW
REGRESSION_FORM = (
    f"that starts `{REGRESSION_ROW}` and names, each in backticks, the test as "
    "`<test path>::<test>` and each file that the fix changes"
)
PIN_ROW = "- [ ] Pin:"
PIN_FORM = (
    f"that starts `{PIN_ROW}` and names, each in backticks, the test as "
    "`<test path>::<test>` and each file that the refactor changes"
)
Regression = tuple[tuple[str, str], frozenset[str]]
OrderedRows = tuple[list[Regression], bool]


@dataclass
class Touch:
    status: str
    added: list[str] = field(default_factory=list)
    patch: list[str] = field(default_factory=list)


@dataclass
class Commit:
    sha: str
    date: str
    files: dict[str, Touch]


def _unquote(text: str) -> str:
    if len(text) > 1 and text[0] == text[-1] == '"':
        return codecs.escape_decode(text[1:-1].encode())[0].decode(errors="replace")
    return text


def _commit(chunk: str) -> Commit:
    head, _, body = chunk.partition("\n")
    sha, _, date = head.partition(" ")
    files: dict[str, Touch] = {}
    current: Touch | None = None
    patches = hunk = False
    for line in body.split("\n"):
        if line.startswith("diff --git "):
            current, patches, hunk = None, True, False
        elif not patches:
            if line.startswith(":"):
                meta, _, name = line.partition("\t")
                files[_unquote(name)] = Touch(meta.split()[-1][:1])
        elif hunk or line.startswith("@@"):
            if current is not None and (
                line.startswith("@@") or line[:1] in {"+", "-"}
            ):
                current.patch.append(line)
                if line[0] == "+":
                    current.added.append(line[1:])
            hunk = True
        elif line.startswith(("--- a/", "+++ b/", '--- "a/', '+++ "b/')):
            current = files.get(
                _unquote(line[4:].removesuffix("\t"))
                .removeprefix("a/")
                .removeprefix("b/")
            )
    return Commit(sha, date, files)


def read_history(root: Path, point: str, paths: set[str]) -> list[Commit]:
    """The branch's commits, oldest first, with what each did to these paths."""
    done = subprocess.run(
        [
            "git",
            "-c",
            "core.quotepath=off",
            "log",
            "--reverse",
            "--no-renames",
            "--no-color",
            "--no-ext-diff",
            "--format=%x01%H %aI",
            "--raw",
            "-p",
            "-U0",
            f"{point}..HEAD",
            "--",
            *(f":(literal){name}" for name in sorted(paths)),
        ],
        cwd=root,
        capture_output=True,
        text=True,
        errors="replace",
        check=False,
    )
    if done.returncode:
        return []
    return [_commit(chunk) for chunk in done.stdout.split("\x01")[1:]]


def first(
    commits: list[Commit], name: str, test: Callable[[Touch], bool]
) -> int | None:
    return next(
        (n for n, c in enumerate(commits) if name in c.files and test(c.files[name])),
        None,
    )


def _held(root: Path, point: str, name: str) -> str | None:
    blob = f"{point}:{name}"
    done = subprocess.run(
        ["git", "cat-file", "blob", blob],
        cwd=root,
        capture_output=True,
        text=True,
        errors="replace",
        check=False,
    )
    return done.stdout if done.returncode == 0 else None


def _commit_date(root: Path, name: str, *only: str) -> str:
    done = subprocess.run(
        ["git", "log", "-1", "--format=%cI", *only, "--", name],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return done.stdout.strip()


class Branch:
    """A branch's history and the facts that a finding needs, each read once."""

    def __init__(self, root: Path, point: str, commits: list[Commit]) -> None:
        self.root, self.point, self.commits = root, point, commits
        self.updated: list[datetime | None] = []
        self.rule: list[datetime | None] = []
        self.held: dict[str, list[str]] = {}

    def lines_before(self, name: str, stop: int) -> list[str]:
        """The plan's lines at the base, unless the branch adds the plan, then the lines that its commits before `stop` add."""
        if name not in self.held:
            start = first(self.commits, name, lambda _: True)
            added = start is not None and self.commits[start].files[name].status == "A"
            text = "" if added else _held(self.root, self.point, name) or ""
            self.held[name] = text.split("\n")
        seen = list(self.held[name])
        for commit in self.commits[:stop]:
            seen += commit.files[name].added if name in commit.files else []
        return seen

    def recorded(self, name: str, lines: Callable[[list[str]], bool]) -> int | None:
        """The index of the first commit after which the plan's lines hold, -1 when the base holds them, None when no commit does."""
        for index in range(-1, len(self.commits)):
            touched = index == -1 or name in self.commits[index].files
            if touched and lines(self.lines_before(name, index + 1)):
                return index
        return None

    def before_update(self, index: int) -> bool:
        """Whether the commit was written before the installed Hard Eng release, so the rule did not bind it."""
        if not self.updated:
            text = _commit_date(
                self.root, RULE_FILE, "--diff-filter=A"
            ) or _commit_date(self.root, SOURCE_FILE)
            self.updated.append(datetime.fromisoformat(text) if text else None)
        updated = self.updated[0]
        return (
            updated is not None
            and datetime.fromisoformat(self.commits[index].date) < updated
        )

    def short(self, index: int | None) -> str:
        return (
            "no commit yet"
            if index is None
            else f"commit {self.commits[index].sha[:12]}"
        )


def _rows(lines: list[str]) -> bool:
    return any(
        CHECKBOX_LABEL.match(line) and not PLACEHOLDERS.search(line) for line in lines
    )


def _test_line(name: str) -> Callable[[Touch], bool]:
    """A commit adds the test when it adds a line with its name and removes none: an edit of a test that the base holds is not new code."""
    found = re.compile(rf"(?<!\w){re.escape(name)}(?!\w)")

    def adds(touch: Touch) -> bool:
        signs = {
            line[0]
            for line in touch.patch
            if line[:1] in {"+", "-"} and found.search(line, 1)
        }
        return signs == {"+"}

    return adds


def plan_first(
    branch: Branch,
    plans: dict[str, list[tuple[str, str]]],
    skip: set[str] | None = None,
) -> list[str]:
    """Each test is judged against the first plan whose rows name it: a later plan may name a test that an earlier plan's work added."""
    added: dict[str, int] = {}
    for path, name in {ref for refs in plans.values() for ref in refs}:
        if (index := first(branch.commits, path, _test_line(name))) is not None:
            added[f"{path}::{name}"] = index
    naming = {
        plan: sorted(
            (added[ref], ref)
            for path, name in refs
            if (ref := f"{path}::{name}") in added
        )
        for plan, refs in plans.items()
    }
    rows = {
        plan: branch.recorded(plan, _rows) for plan, tests in naming.items() if tests
    }
    last = len(branch.commits)
    owner = {
        test: min(
            last if mark is None else mark
            for plan, mark in rows.items()
            if any(t == test for _, t in naming[plan])
        )
        for test in added
    }
    problems = []
    skipped = skip or set()
    for plan, mark in rows.items():
        if plan in skipped:
            continue
        late = [
            (code, test)
            for code, test in naming[plan]
            if (last if mark is None else mark) == owner[test]
            and (mark is None or code <= mark)
        ]
        judged = [(code, test) for code, test in late if not branch.before_update(code)]
        if not judged:
            continue
        code, test = judged[0]
        problems.append(
            f"{plan}: plan first — `{test}`, which a row names, was added in "
            f"{branch.short(code)}, and the plan's acceptance rows are in "
            f"{branch.short(mark)}; commit the rows in a commit before the code they "
            f"cover: {REWRITE}"
        )
    return problems


def _mocked(lines: list[str]) -> bool:
    real = [line for line in lines if not PLACEHOLDERS.search(line)]
    return any(PROPOSED.match(line) for line in real) and any(
        MOCK_APPROVAL.match(line) for line in real
    )


def _dart_history_texts(
    root: Path, commits: Sequence[Commit], name: str
) -> dict[str, str | None]:
    from native_ui import _reconstruct_old_lines

    cur: str | None = (
        (root / name).read_text(errors="replace") if (root / name).is_file() else None
    )
    out: dict[str, str | None] = {}
    touching = [commit for commit in commits if name in commit.files]
    for idx in range(len(touching) - 1, -1, -1):
        commit = touching[idx]
        touch = commit.files[name]
        out[commit.sha] = None if touch.status == "D" else cur
        if idx == 0:
            break
        new_lines: list[str] | None = (
            []
            if touch.status == "D"
            else (cur.splitlines() if cur is not None else None)
        )
        if new_lines is not None:
            prev = _reconstruct_old_lines("\n".join(touch.patch), new_lines)
            cur = "\n".join(prev) if prev is not None else None
    return out


def _screen_change(
    root: Path, patterns: list[str], commits: Sequence[Commit]
) -> Callable[[Commit], str | None]:
    from ui_proof import Change, is_visible, matches

    dart_cache: dict[str, dict[str, str | None]] = {}

    def text_for(commit: Commit, name: str) -> str | None:
        if name.endswith(".swift"):
            return (
                (root / name).read_text(errors="replace")
                if (root / name).is_file()
                else None
            )
        if not name.endswith(".dart"):
            return None
        if name not in dart_cache:
            dart_cache[name] = _dart_history_texts(root, commits, name)
        return dart_cache[name].get(commit.sha)

    def shown(commit: Commit) -> str | None:
        sha = commit.sha
        return next(
            (
                name
                for name, touch in sorted(commit.files.items())
                if matches(name, patterns)
                and is_visible(
                    Change(
                        name,
                        "\n".join(touch.patch) or None,
                        text_for(commit, name),
                    ),
                    root,
                    lambda rel: _held(root, sha, rel),
                )
            ),
            None,
        )

    return shown


def autonomous_problem(
    root: Path, plan: str, lines: list[str], screens: set[str]
) -> str | None:
    """An Autonomous mock needs the `look` record and a measure record with no finding; both are local files, so CI skips this."""
    if os.environ.get("GITHUB_ACTIONS") or os.environ.get("CI"):
        return None
    approvals = [m for line in lines if (m := MOCK_APPROVAL.match(line))]
    images = [m[1] for line in lines if (m := PROPOSED.match(line))]
    if not images or not approvals or approvals[-1][1] != "Autonomous":
        return None
    import hashlib

    from local_ui_proof import evidence_root
    from ui_proof import browser_record_files

    image = images[-1]
    home = evidence_root(root)
    found = [
        p
        for p in (home / image, home / PurePosixPath(plan).parent / image)
        if p.is_file()
    ]
    if not found:
        return f"{plan}: the Autonomous mock `{image}` is not on this machine; its `look` and measure records need it"
    from ui_tokens import WEB_SUFFIXES

    digest = hashlib.sha256(found[0].read_bytes()).hexdigest()
    fails = _look_fails(root, digest)
    if fails:
        return (
            f"{plan}: the Autonomous mock `{image}`'s `look` record has findings: "
            f"{', '.join(fails)}; fix the mock, then run `look` on it again"
        )
    if not any(n.endswith(WEB_SUFFIXES) for n in screens):
        if fails is not None:
            return None
        return f"{plan}: the Autonomous mock `{image}` needs a `look` record; run `look` on it"
    measured = [r for _, r in browser_record_files(home) if r.get("sha256") == digest]
    if fails is None or not measured or any(r.get("findings") for r in measured):
        return (
            f"{plan}: the Autonomous mock `{image}` needs a `look` record and a measure "
            "record with no finding; open the page that shows the mock, run `browser "
            "measure --session <name> --name <name>`, use that capture as the "
            "`Proposed:` image, then run `look` on it"
        )
    return None


def _look_fails(root: Path, digest: str) -> list[str] | None:
    """None when no `look` record opened the image; an empty list when one passes it; else the rules that a record fails it on."""
    import json

    from look_records import failing_images
    from plan_controls import look_folders
    from plans import split_rule_line

    fails: list[str] | None = None
    for folder in look_folders(root):
        for path in folder.glob("*.json"):
            try:
                record = json.loads(path.read_text())
                images = record["images"]
            except (OSError, ValueError, KeyError, TypeError):
                continue
            if not any(
                i.get("sha256") == digest and i.get("read") is True for i in images
            ):
                continue
            failing = (
                set() if record.get("outcome") == "clean" else failing_images(record)
            )
            if failing is not None and digest not in failing:
                return []
            lines = [*record.get("rules", []), *record.get("reviewer_fails", [])]
            fails = [
                split_rule_line(line)[0]
                for line in lines
                if split_rule_line(line)[1] == "Fail"
            ] or ["an unnamed rule"]
    return fails


def _redrawn(branch: Branch, plan: str) -> bool:
    """A branch that puts a new image or approval in a plan whose mock the branch point approved."""
    return any(
        PROPOSED.match(line) or MOCK_APPROVAL.match(line)
        for commit in branch.commits
        if plan in commit.files
        for line in commit.files[plan].added
    )


def _unchanged(root: Path, plans: list[str]) -> bool:
    """A plan that records `N/A — unchanged:` claims no visible change; ship proves it with equal Before and After captures, so no mock is due."""
    from ui_proof import UNCHANGED_LINE, reference_section

    return any(
        UNCHANGED_LINE.match(reference_section((root / plan).read_text()))
        for plan in plans
        if (root / plan).is_file()
    )


def mock_first(
    branch: Branch,
    plans: list[str],
    patterns: list[str],
    screens: set[str],
    landed: set[str],
) -> str | None:
    """The first commit that touches a screen file bounds the search: a plan whose mock comes before it settles the branch without the visible-change test."""
    touched = next(
        (n for n, c in enumerate(branch.commits) if _screen_files(c, patterns)),
        len(branch.commits),
    )
    mark, plan = len(branch.commits), ""
    for name in plans:
        found = branch.recorded(name, _mocked)
        if found is not None and found < mark:
            mark, plan = found, name
        if mark < touched:
            break
    shown = (
        _screen_change(branch.root, patterns, branch.commits)
        if touched <= mark
        else None
    )
    screen = next(
        (
            (n, name)
            for n, c in enumerate(branch.commits[: mark + 1])
            if shown and (name := shown(c)) and not branch.before_update(n)
        ),
        None,
    )
    if _unchanged(branch.root, plans):
        return None
    if screen is None:
        if not plan:
            return None
        judged = [n for n in plans if n not in landed and _redrawn(branch, n)]
        return next(
            (
                problem
                for name in judged
                if (
                    problem := autonomous_problem(
                        branch.root,
                        name,
                        branch.lines_before(name, len(branch.commits)),
                        screens,
                    )
                )
            ),
            None,
        )
    return (
        f"mock first — {branch.short(screen[0])} changes screen code ({screen[1]}), "
        f"and no earlier commit of {', '.join(plans)} records an approved mock. To "
        f"fix it, {MOCK_FORM}. Commit the two lines, then rebuild the branch so that "
        "their commit comes before the first screen change, and push it again. The "
        "mock is never skipped (he-plan references/branch-checks.md)"
    )


def _screen_files(commit: Commit, patterns: list[str]) -> bool:
    return any(fnmatchcase(name, item) for name in commit.files for item in patterns)


def _ordered_rows(sections: dict[str, str], label: str) -> OrderedRows:
    found: list[Regression] = []
    bad = False
    for rest in CHECKBOX_REST.findall(sections.get("Acceptance + steps", "")):
        if not rest.strip().startswith(label):
            continue
        tests = line_references(rest)
        files = frozenset(word for word in rest.split("`")[1::2] if "::" not in word)
        if not tests or not files:
            bad = True
            continue
        found += [(test, files) for test in tests]
    return found, bad


def regressions(sections: dict[str, str]) -> OrderedRows | None:
    """Each `Regression:` row's test and fixed files; None when the Same cause line says `N/A`, as the plan fixes no bug."""
    cause = next(
        (
            line.removeprefix("Same cause:").strip()
            for line in sections.get("Repository context", "").splitlines()
            if line.startswith("Same cause:")
        ),
        "N/A",
    )
    if cause.startswith("N/A"):
        return None
    return _ordered_rows(sections, "Regression:")


def pins(sections: dict[str, str]) -> OrderedRows | None:
    """Each `Pin:` row's test and refactored files; None when the plan has no `Pin:` row."""
    rows, bad = _ordered_rows(sections, "Pin:")
    return (rows, bad) if rows or bad else None


def _judged(
    root: Path, changed: set[str]
) -> tuple[
    dict[str, list[tuple[str, str]]],
    dict[str, OrderedRows],
    dict[str, OrderedRows],
    dict[str, str],
]:
    """Each changed plan with a Status, its `path::test` names, its Regression rows, any Pin rows, and any changed Hotfix plan text."""
    from plan_hotfix import is_hotfix_text

    found: dict[str, list[tuple[str, str]]] = {}
    fixes: dict[str, OrderedRows] = {}
    pin_rows: dict[str, OrderedRows] = {}
    hotfixes: dict[str, str] = {}
    for path in plan_files(root):
        name = path.relative_to(root).as_posix()
        text = path.read_text() if name in changed else ""
        if plan_status(text) is None:
            continue
        if is_hotfix_text(text):
            hotfixes[name] = text
        try:
            sections = plan_sections(text, allow_placeholders=True)
        except (ValueError, KeyError):
            found[name] = []
            continue
        found[name] = acceptance_references(sections)
        if (rows := regressions(sections)) is not None:
            fixes[name] = rows
        if (pinned := pins(sections)) is not None:
            pin_rows[name] = pinned
    return found, fixes, pin_rows, hotfixes


def first_change(
    commits: list[Commit],
    path: str,
    files: frozenset[str],
    test_commits: set[int],
) -> int | None:
    """Index of the first commit changing any file in `files`, skipping inline-test-only commits to `path`."""
    # A Rust unit test lives in the file it changes, so a commit that adds a test to that file is not the change.
    return next(
        (
            index
            for index, commit in enumerate(commits)
            if not (files - {path}).isdisjoint(commit.files)
            or (path in files and path in commit.files and index not in test_commits)
        ),
        None,
    )


def _late_ordered(
    branch: Branch,
    plan: str,
    test: tuple[str, str],
    files: frozenset[str],
    tests: dict[tuple[str, str], int | None],
    kind: str,
) -> str | None:
    path, name = test
    added = tests[test]
    here = {
        index
        for (where, _), index in tests.items()
        if where == path and index is not None
    }
    changed_at = first_change(branch.commits, path, files, here)
    if (
        changed_at is None
        or added is None
        or added < changed_at
        or branch.before_update(changed_at)
    ):
        return None
    action, wanted = (
        ("fix", "failing test") if kind == "regression" else ("refactor", "pin test")
    )
    return (
        f"{plan}: {kind} first — `{path}::{name}` was added in "
        f"{branch.short(added)}, with or after the {action} in "
        f"{branch.short(changed_at)}; commit the {wanted} first: {REWRITE}"
    )


def _rule_date(root: Path) -> datetime | None:
    """When the Regression rule reached this checkout: the oldest commit that added its row form."""
    done = subprocess.run(
        ["git", "log", "--format=%cI", ROW_SEARCH, "--", RULE_FILE],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    dates = done.stdout.split()
    return datetime.fromisoformat(dates[-1]) if dates else None


def _older_than_rule(branch: Branch, plan: str) -> bool:
    written = next((c.date for c in branch.commits if plan in c.files), None)
    if written and not branch.rule:
        branch.rule.append(_rule_date(branch.root))
    rule = branch.rule[0] if written else None
    return rule is not None and datetime.fromisoformat(written or "") < rule


def _row_order_problems(
    branch: Branch, plan: str, rows: list[Regression], kind: str
) -> list[str]:
    added = {
        (path, name): first(branch.commits, path, _test_line(name))
        for (path, name), _ in rows
    }
    return [
        problem
        for test, files in rows
        if (problem := _late_ordered(branch, plan, test, files, added, kind))
    ]


def regression_first(branch: Branch, fixes: dict[str, OrderedRows]) -> list[str]:
    """A fix plan names a Regression test, which lands before the first commit that changes a file the row names; a plan written before the rule is not judged."""
    problems: list[str] = []
    for plan, (rows, bad) in fixes.items():
        if bad or not rows:
            if not _older_than_rule(branch, plan):
                problems.append(
                    f"{plan}: the Same cause line names a fix, so it needs an "
                    f"acceptance row {REGRESSION_FORM}; the test fails before the "
                    "fix. A change that fixes no bug writes `Same cause: N/A — <reason>`"
                )
            continue
        problems += _row_order_problems(branch, plan, rows, "regression")
    return problems


def pin_first(branch: Branch, pin_rows: dict[str, OrderedRows]) -> list[str]:
    """A Pin row names a pin test that lands before the first commit changing any file the row names."""
    problems: list[str] = []
    for plan, (rows, bad) in pin_rows.items():
        if bad:
            problems.append(f"{plan}: a Pin row needs an acceptance row {PIN_FORM}")
            continue
        problems += _row_order_problems(branch, plan, rows, "pin")
    return problems


def _ordered_paths(*groups: dict[str, OrderedRows]) -> set[str]:
    return {
        name
        for group in groups
        for rows, _ in group.values()
        for (path, _), files in rows
        for name in (path, *files)
    }


def _parents(root: Path, plans: dict[str, list[tuple[str, str]]]) -> set[str]:
    """The parent plans of the changed steps: a step's screens may rest on its parent's mock."""
    from plan_parent import find_plan, parent_name

    found: set[str] = set()
    for name in plans:
        try:
            parent = parent_name(root / name)
        except ValueError:
            continue
        if parent and (path := find_plan(root, parent)):
            found.add(path.relative_to(root).as_posix())
    return found


def _landed(
    branch: Branch,
    hotfixes: dict[str, str],
) -> tuple[set[str], set[str] | None]:
    from plan_hotfix import carried, unlanded_commits

    if not hotfixes:
        return set(), None
    found_base = unlanded_commits(branch.root, branch.point)
    if found_base is None:
        return set(), None
    merged, unlanded = found_base
    if all(c.sha in unlanded for c in branch.commits):
        return set(), None
    found = {
        name
        for name, text in hotfixes.items()
        if carried(branch.root, branch.point, merged, name, text)
        and not any(c.sha in unlanded and name in c.files for c in branch.commits)
    }
    return found, unlanded


def _mock_issues(
    branch: Branch,
    mocks: list[str],
    patterns: list[str],
    screens: set[str],
    landed: set[str],
) -> list[str]:
    if not screens:
        return []
    problem = mock_first(branch, mocks, patterns, screens, landed)
    return [problem] if problem else []


def _judged_fixes(
    fixes: dict[str, OrderedRows], landed: set[str]
) -> dict[str, OrderedRows]:
    return {
        k: v
        for k, v in fixes.items()
        if k not in landed or (v[0] and not v[1])
    }


def _order_problems(
    branch: Branch,
    plans: dict[str, list[tuple[str, str]]],
    fixes: dict[str, OrderedRows],
    pin_rows: dict[str, OrderedRows],
    hotfixes: dict[str, str],
    mocks: list[str],
    patterns: list[str],
    screens: set[str],
) -> list[str]:
    plan_issues = plan_first(branch, plans)
    fix_issues = regression_first(branch, fixes)
    pin_issues = pin_first(branch, pin_rows)
    mock_issues = _mock_issues(branch, mocks, patterns, screens, set())
    if not (plan_issues or fix_issues or pin_issues or mock_issues):
        return []
    landed, unlanded = _landed(branch, hotfixes)
    if unlanded is None:
        return plan_issues + fix_issues + pin_issues + mock_issues
    extra = Branch(
        branch.root, branch.point, [c for c in branch.commits if c.sha in unlanded]
    )
    if landed and plan_issues:
        landed_plans = {k: v for k, v in plans.items() if k in landed}
        plan_issues = plan_first(branch, plans, skip=landed) + plan_first(
            extra, landed_plans
        )
    fix_issues = regression_first(extra, _judged_fixes(fixes, landed))
    if pin_issues:
        pin_issues = pin_first(extra, pin_rows)
    if landed and mock_issues:
        mock_issues = _mock_issues(branch, mocks, patterns, screens, landed)
    return plan_issues + fix_issues + pin_issues + mock_issues


def order_problem(root: Path, point: str | None) -> None:
    """Raise when the branch's history shows code or screen code before the plan that covers it."""
    if point is None or point == "HEAD":
        return
    changed = changed_files(root, point) or set()
    plans, fixes, pin_rows, hotfixes = _judged(root, changed)
    if not plans:
        return
    from capture_fresh import ui_patterns

    patterns = ui_patterns(root)
    tests = {path for refs in plans.values() for path, _ in refs} & changed
    screens: set[str] = set()
    if patterns:
        screens = {
            name for name in changed if any(fnmatchcase(name, p) for p in patterns)
        }
    from plan_features import feature, screen_key

    features = {name for name in changed if feature(name, root)}
    features |= {name for name in screens if screen_key(name)}
    if not (tests or screens or features or fixes or pin_rows):
        return
    mocks = set(plans) | (_parents(root, plans) if screens or features else set())
    paths = mocks | tests | screens | features | _ordered_paths(fixes, pin_rows)
    branch = Branch(root, point, read_history(root, point, paths))
    problems = _order_problems(
        branch, plans, fixes, pin_rows, hotfixes, sorted(mocks), patterns, screens
    )
    if features:
        problems += unplanned_features(branch, sorted(mocks), features, patterns)
    if problems:
        raise ValueError("; ".join(problems))


def unplanned_features(
    branch: Branch, plans: list[str], features: set[str], patterns: list[str]
) -> list[str]:
    """The new routes, screens and message flows that the branch's commits add and no row of its plans or their parents names."""
    from plan_features import routed_screens, unplanned

    root = branch.root

    added = {
        name: index
        for index, commit in reversed(list(enumerate(branch.commits)))
        for name, touch in commit.files.items()
        if name in features and touch.status == "A"
    }
    if not added:
        return []
    routed = routed_screens(root, set(added), patterns)
    text = "\n".join(_rows_text((root / plan).read_text()) for plan in plans)
    if not unplanned(sorted(added), text, root, routed):
        return []
    moved = _moved(root, branch.point)
    kept = [
        name
        for name in sorted(added)
        if name not in moved and not branch.before_update(added[name])
    ]
    return unplanned(kept, text, root, routed)


def _moved(root: Path, point: str) -> set[str]:
    """The new paths of files that the branch only moves or renames; a moved screen is no new feature."""
    done = subprocess.run(
        ["git", "-c", "core.quotepath=off", "diff", "--name-status", "-M"]
        + ["--diff-filter=R", "--no-color", "--no-ext-diff", point, "HEAD"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return {line.split("\t")[-1] for line in done.stdout.splitlines() if "\t" in line}


def _rows_text(text: str) -> str:
    """The parts of a plan that hold its rows: scope and journeys, source rows, acceptance rows and the design record with its decisions."""
    try:
        sections = plan_sections(text, allow_placeholders=True)
    except (ValueError, KeyError):
        return text
    return "\n".join(
        sections.get(name, "")
        for name in (
            "Outcome + scope",
            "Sources + coverage",
            "Acceptance + steps",
            "ux_reference",
        )
    )
