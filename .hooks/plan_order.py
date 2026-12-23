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
from typing import NamedTuple, Protocol

from gate_config import SOURCE_FILE, changed_files
from plans import (
    CHECKBOX_LABEL,
    CHECKBOX_REST,
    PLACEHOLDERS,
    acceptance_references,
    judged_text,
    line_references,
    plain_path,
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
CAUSE_FIELD = "Same cause:"
REGRESSION_FORM = (
    f"that starts `{REGRESSION_ROW}` and names, each in backticks, the test as "
    "`<test path>::<test>` and each file that the fix changes"
)
Regression = tuple[tuple[str, str], frozenset[str]]


class RegressionCandidate(NamedTuple):
    path: str
    leaf: str
    node: str
    files: frozenset[str]
    fix_sha: str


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


def read_history(
    root: Path, point: str, paths: set[str], head: str = "HEAD"
) -> list[Commit]:
    """The branch's commits, oldest first, with what each did to these paths, and each merge that brought such a commit, with no files."""
    return _path_history(root, f"{point}..{head}", paths, "--show-pulls")


def _path_history(
    root: Path, revision: str, paths: set[str], *options: str
) -> list[Commit]:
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
            *options,
            revision,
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


def _commit_date(root: Path, name: str, *only: str, head: str = "HEAD") -> str:
    done = subprocess.run(
        ["git", "log", "-1", "--format=%cI", *only, head, "--", name],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return done.stdout.strip()


class Branch:
    """A branch's history and the facts that a finding needs, each read once."""

    def __init__(
        self, root: Path, point: str, commits: list[Commit], head: str = "HEAD"
    ) -> None:
        self.root, self.point, self.commits, self.head = root, point, commits, head
        self.at = () if head == "HEAD" else (head,)
        self.updated: list[datetime | None] = []
        self.held: dict[str, list[str]] = {}
        self.fresh: list[Branch] = []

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
                self.root, RULE_FILE, "--diff-filter=A", head=self.head
            ) or _commit_date(self.root, SOURCE_FILE, head=self.head)
            self.updated.append(datetime.fromisoformat(text) if text else None)
        updated = self.updated[0]
        return (
            updated is not None
            and datetime.fromisoformat(self.commits[index].date) < updated
        )

    def unshipped(self) -> "Branch":
        """This range without the commits that the base repository's shipping base holds: each came in through a PR whose own range was judged, and a rebase merge keeps their order. A filtered range marks its scope, so only a run with the same target and ref reuses its pass."""
        if not self.fresh:
            from project_files import KEPT
            from ship_record import shipped_scope, unshipped_commits

            scope = shipped_scope(self.root)
            shas = (
                unshipped_commits(self.root, self.point, scope[1], self.head)
                if scope
                else None
            )
            kept = [c for c in self.commits if shas is None or c.sha in shas]
            same = len(kept) == len(self.commits)
            fresh = self if same else Branch(self.root, self.point, kept, self.head)
            self.fresh.append(fresh)
            if not same and (held := KEPT.get("references")) is not None:
                held[("filtered", str(self.root))] = "\0".join(scope or ())
        return self.fresh[0]

    def only(self, shas: set[str]) -> "Branch":
        kept = [c for c in self.commits if c.sha in shas]
        return Branch(self.root, self.point, kept, self.head)

    def own_shas(self, unlanded: set[str] | None) -> set[str] | None:
        """The commits that neither the default branch nor the shipping base holds; None when that is the whole range (#1549)."""
        if (fresh := self.unshipped()) is self:
            return unlanded
        kept = {c.sha for c in fresh.commits}
        return kept if unlanded is None else kept & unlanded

    def place(self, part: "Branch", index: int) -> int:
        """The index here of a commit of `part`, which holds some of this range's commits."""
        return index if part is self else self.commits.index(part.commits[index])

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


def _plan_first_problems(
    branch: Branch,
    plans: dict[str, list[tuple[str, str]]],
    added: dict[str, int],
) -> list[str]:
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
    for plan, mark in rows.items():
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


def plan_first(
    branch: Branch,
    plans: dict[str, list[tuple[str, str]]],
    own: Branch | None = None,
) -> list[str]:
    """Each test is judged against the first plan whose rows name it: a later plan may name a test that an earlier plan's work added. With `own`, only the tests that its commits add are judged, and the rows count from the whole range."""
    judged = own or branch
    added: dict[str, int] = {}
    for path, name in {ref for refs in plans.values() for ref in refs}:
        if (index := first(judged.commits, path, _test_line(name))) is not None:
            added[f"{path}::{name}"] = branch.place(judged, index)
    return _plan_first_problems(branch, plans, added)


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


class ScreenChange(Protocol):
    def __call__(
        self, commit: Commit, formatted: frozenset[str] = frozenset()
    ) -> str | None: ...


def _screen_change(
    root: Path, patterns: list[str], commits: Sequence[Commit]
) -> ScreenChange:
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

    def shown(commit: Commit, formatted: frozenset[str] = frozenset()) -> str | None:
        sha = commit.sha
        return next(
            (
                name
                for name, touch in sorted(commit.files.items())
                if matches(name, patterns)
                and name not in formatted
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


def _unchanged(root: Path, plans: list[str], head: str) -> bool:
    """A plan that records `N/A — unchanged:` claims no visible change; ship proves it with equal Before and After captures, so no mock is due."""
    from ui_proof import UNCHANGED_LINE, reference_section

    return any(
        UNCHANGED_LINE.match(reference_section(judged_text(root, plan, head)))
        for plan in plans
        if head != "HEAD" or (root / plan).is_file()
    )


def mock_first(
    branch: Branch,
    plans: list[str],
    patterns: list[str],
    screens: set[str],
    landed: set[str],
    unlanded: set[str] | None = None,
) -> str | None:
    """The first commit that touches a screen file bounds the search: a plan whose mock comes before it settles the branch without the visible-change test. With `unlanded`, only the screen changes of those commits are judged."""
    touched = next(
        (
            n
            for n, c in enumerate(branch.commits)
            if _screen_files(c, patterns, unlanded)
        ),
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

    def first_screen(formatted: frozenset[str]) -> tuple[int, str] | None:
        return next(
            (
                (n, name)
                for n, c in enumerate(branch.commits[: mark + 1])
                if shown
                and _screen_files(c, patterns, unlanded)
                and (name := shown(c, formatted))
                and not branch.before_update(n)
            ),
            None,
        )

    screen = first_screen(frozenset())
    if _unchanged(branch.root, plans, branch.head):
        return None
    if screen is not None:
        from local_ui_proof import format_only_names

        head = None if branch.head == "HEAD" else branch.head
        formatted = format_only_names(branch.root, branch.point, sorted(screens), head)
        if screen[1] in formatted:
            screen = first_screen(formatted)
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


def _screen_files(
    commit: Commit, patterns: list[str], unlanded: set[str] | None
) -> bool:
    if unlanded is not None and commit.sha not in unlanded:
        return False
    return any(fnmatchcase(name, item) for name in commit.files for item in patterns)


def same_cause(sections: dict[str, str]) -> str:
    return next(
        (
            line.removeprefix(CAUSE_FIELD).strip()
            for line in sections.get("Repository context", "").splitlines()
            if line.startswith(CAUSE_FIELD)
        ),
        "N/A",
    )


def regressions(sections: dict[str, str]) -> list[Regression] | None:
    """Each `Regression:` row's test and fixed files; None when the Same cause line says `N/A`, as the plan fixes no bug."""
    if same_cause(sections).startswith("N/A"):
        return None
    found: list[Regression] = []
    for rest in CHECKBOX_REST.findall(sections.get("Acceptance + steps", "")):
        if not rest.strip().startswith("Regression:"):
            continue
        tests = line_references(rest)
        files = frozenset(word for word in rest.split("`")[1::2] if "::" not in word)
        found += [(test, files) for test in tests]
    return found


def _judged(
    root: Path, changed: set[str]
) -> tuple[
    dict[str, list[tuple[str, str]]],
    dict[str, list[Regression]],
    dict[str, str],
]:
    """Each changed plan with a Status, the `path::test` names of its rows, its Regression rows, and its text."""
    found: dict[str, list[tuple[str, str]]] = {}
    fixes: dict[str, list[Regression]] = {}
    texts: dict[str, str] = {}
    for path in plan_files(root):
        name = path.relative_to(root).as_posix()
        text = path.read_text() if name in changed else ""
        if plan_status(text) is None:
            continue
        texts[name] = text
        try:
            sections = plan_sections(text, allow_placeholders=True)
        except (ValueError, KeyError):
            found[name] = []
            continue
        found[name] = acceptance_references(sections)
        if (rows := regressions(sections)) is not None:
            fixes[name] = rows
    return found, fixes, texts


def _late_regression(
    branch: Branch,
    plan: str,
    test: tuple[str, str],
    files: frozenset[str],
    tests: dict[tuple[str, str], int | None],
) -> str | None:
    path, name = test
    added = tests[test]
    here = {index for (where, _), index in tests.items() if where == path}
    # A Rust unit test lives in the file it fixes, so a commit that adds a test to that file is not the fix.
    fixed = next(
        (
            index
            for index, commit in enumerate(branch.commits)
            if not (files - {path}).isdisjoint(commit.files)
            or (path in files and path in commit.files and index not in here)
        ),
        None,
    )
    if fixed is None or added is None or added < fixed or branch.before_update(fixed):
        return None
    from plan_order_full import push_row_passes

    if push_row_passes(branch, plan, test, files, added, fixed):
        return None
    return (
        f"{plan}: regression first — `{path}::{name}` was added in "
        f"{branch.short(added)}, with or after the fix in {branch.short(fixed)}; "
        f"commit the failing test first: {REWRITE}"
    )


def changed_cause(touch: Touch) -> str | None:
    before = [line[1:] for line in touch.patch if line.startswith("-" + CAUSE_FIELD)]
    after = [line for line in touch.added if line.startswith(CAUSE_FIELD)]
    if before == after:
        return None
    return next(iter(after), "").removeprefix(CAUSE_FIELD).strip()


def _regression_history(
    root: Path, plans: set[str], head: str = "HEAD"
) -> tuple[datetime | None, dict[str, tuple[Commit, str]]]:
    row_pattern = REGRESSION_ROW.replace("[", r"\[").replace("]", r"\]")
    history = _path_history(
        root,
        head,
        plans | {RULE_FILE},
        "--format=%x01%H %aI %cI",
        f"-G(^{CAUSE_FIELD}|{row_pattern})",
    )
    rule = None
    causes: dict[str, tuple[Commit, str]] = {}
    for change in history:
        if (
            rule is None
            and (hook := change.files.get(RULE_FILE)) is not None
            and any(REGRESSION_ROW in line for line in hook.added)
        ):
            rule = datetime.fromisoformat(change.date.split()[1])
        for plan in change.files.keys() & plans:
            if (cause := changed_cause(change.files[plan])) is not None:
                causes[plan] = (change, cause)
    return rule, causes


def old_fix_plans(
    branch: Branch, plans: set[str], parsed: dict[str, str] | None = None
) -> set[str]:
    if not plans:
        return set()
    first = {
        plan: c.sha if c.files[plan].status == "A" else ""
        for c in reversed(branch.commits)
        for plan in c.files.keys() & plans
    }
    if not first:
        return set()
    rule, causes = _regression_history(branch.root, set(first), *branch.at)
    if rule is None:
        return set()
    on_branch = {c.sha for c in branch.commits}
    return {
        plan
        for plan, (written, cause) in causes.items()
        if datetime.fromisoformat(written.date.split()[0]) < rule
        and (written.sha not in on_branch or written.sha == first[plan])
        and cause
        == (
            parsed[plan]
            if parsed is not None
            else same_cause(
                plan_sections((branch.root / plan).read_text(), allow_placeholders=True)
            )
        )
    }


def regression_first(branch: Branch, fixes: dict[str, list[Regression]]) -> list[str]:
    """A fix plan names a Regression test, which lands before the first commit that changes a file the row names; a plan written before the rule is not judged."""
    problems: list[str] = []
    missing = {
        plan for plan, rows in fixes.items() if not rows or not all(f for _, f in rows)
    }
    exempt = old_fix_plans(branch, missing)
    for plan, rows in fixes.items():
        if plan in missing:
            if plan not in exempt:
                problems.append(
                    f"{plan}: the Same cause line names a fix, so it needs an "
                    f"acceptance row {REGRESSION_FORM}; the test fails before the "
                    "fix. A change that fixes no bug writes `Same cause: N/A — <reason>`"
                )
            continue
        problems += _late_rows(branch, plan, rows)
    return problems


def _added(branch: Branch, rows: list[Regression]) -> dict[tuple[str, str], int | None]:
    return {
        (path, name): first(branch.commits, path, _test_line(name))
        for (path, name), _ in rows
    }


def _late_rows(branch: Branch, plan: str, rows: list[Regression]) -> list[str]:
    """Each late row, judged again on the commits that the shipping base lacks; a row that passes keeps the whole range's verdict."""
    added = _added(branch, rows)
    again: dict[tuple[str, str], int | None] | None = None
    late: list[str] = []
    for test, files in rows:
        problem = _late_regression(branch, plan, test, files, added)
        if problem and (fresh := branch.unshipped()) is not branch:
            again = _added(fresh, rows) if again is None else again
            problem = _late_regression(fresh, plan, test, files, again)
        late += [problem] if problem else []
    return late


def _parents(
    root: Path, plans: dict[str, list[tuple[str, str]]], head: str = "HEAD"
) -> set[str]:
    """The parent plans of the changed steps: a step's screens may rest on its parent's mock."""
    from plan_parent import find_plan, parent_name

    found: set[str] = set()
    for name in plans:
        try:
            text = None if head == "HEAD" else judged_text(root, name, head)
            parent = parent_name(root / name, text)
        except ValueError:
            continue
        if parent and (path := find_plan(root, parent, head)):
            found.add(path.relative_to(root).as_posix())
    return found


def _landed(
    branch: Branch,
    texts: dict[str, str],
) -> tuple[set[str], set[str] | None]:
    """The plans that the branch brings unchanged from the default branch, and the commits that the default branch lacks; None when the whole range is judged, as for a branch with no merge and no Hotfix plan."""
    from plan_hotfix import carried, is_hotfix_text, unlanded_commits

    if not any(map(is_hotfix_text, texts.values())) and all(
        c.files for c in branch.commits
    ):
        return set(), None
    found_base = unlanded_commits(branch.root, branch.point, branch.head)
    if found_base is None:
        return set(), None
    merged, unlanded = found_base
    if all(c.sha in unlanded for c in branch.commits):
        return set(), None
    found = {
        name
        for name, text in texts.items()
        if carried(branch.root, merged, name, text)
        and not any(c.sha in unlanded and name in c.files for c in branch.commits)
    }
    return found, unlanded


def _mock_issues(
    branch: Branch,
    mocks: list[str],
    patterns: list[str],
    screens: set[str],
    landed: set[str],
    unlanded: set[str] | None = None,
) -> list[str]:
    if not screens:
        return []
    problem = mock_first(branch, mocks, patterns, screens, landed, unlanded)
    return [problem] if problem else []


def _judged_fixes(
    fixes: dict[str, list[Regression]], landed: set[str]
) -> dict[str, list[Regression]]:
    return {
        k: v
        for k, v in fixes.items()
        if k not in landed or (v and all(f for _, f in v))
    }


def _order_problems(
    branch: Branch,
    plans: dict[str, list[tuple[str, str]]],
    fixes: dict[str, list[Regression]],
    texts: dict[str, str],
    mocks: list[str],
    patterns: list[str],
    screens: set[str],
) -> list[str]:
    plan_issues = plan_first(branch, plans)
    fix_issues = regression_first(branch, fixes)
    mock_issues = _mock_issues(branch, mocks, patterns, screens, set())
    if not (plan_issues or fix_issues or mock_issues):
        return []
    landed, unlanded = _landed(branch, texts)
    if unlanded is not None:
        extra = branch.only(unlanded)
        fix_issues = regression_first(extra, _judged_fixes(fixes, landed))
    if (own := branch.own_shas(unlanded)) is None:
        return plan_issues + fix_issues + mock_issues
    if plan_issues:
        plan_issues = plan_first(branch, plans, branch.only(own))
    if mock_issues:
        mock_issues = _mock_issues(branch, mocks, patterns, screens, landed, own)
    return plan_issues + fix_issues + mock_issues


def order_problem(root: Path, point: str | None, head: str = "HEAD") -> None:
    """Raise when the branch's history shows code or screen code before the plan that covers it."""
    if point is None or point == "HEAD":
        return
    if head != "HEAD" or not os.environ.get("HARD_ENG_PUSH_REF"):
        from plan_order_full import full_order_problem

        full_order_problem(root, point, head)
        return
    changed = changed_files(root, point) or set()
    plans, fixes, texts = _judged(root, changed)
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
    if not tests and not screens and not features and not fixes:
        return
    mocks = set(plans) | (_parents(root, plans) if screens or features else set())
    fixed = {
        name
        for rows in fixes.values()
        for (path, _), files in rows
        for name in (path, *files)
    }
    paths = {p for p in mocks | tests | screens | features | fixed if plain_path(p)}
    branch = Branch(root, point, read_history(root, point, paths))
    problems = _order_problems(
        branch, plans, fixes, texts, sorted(mocks), patterns, screens
    )
    if features:
        problems += unplanned_features(branch, sorted(mocks), features, patterns, texts)
    if problems:
        from plan_parent import PlanFaults

        raise PlanFaults(problems, separator="; ")


def unplanned_features(
    branch: Branch,
    plans: list[str],
    features: set[str],
    patterns: list[str],
    texts: dict[str, str],
) -> list[str]:
    """The new routes, screens and message flows that the branch's commits add and no row of its plans or their parents names; one that the default branch landed is not new."""
    from plan_features import routed_screens, rows_text, unplanned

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
    text = "\n".join(rows_text(judged_text(root, plan, branch.head)) for plan in plans)
    if not unplanned(sorted(added), text, root, routed):
        return []
    moved = _moved(root, branch.point, branch.head)
    kept = [
        name
        for name in sorted(added)
        if name not in moved and not branch.before_update(added[name])
    ]
    problems = unplanned(kept, text, root, routed)
    unlanded = _landed(branch, texts)[1] if problems else None
    if unlanded is None:
        return problems
    own = [name for name in kept if branch.commits[added[name]].sha in unlanded]
    return unplanned(own, text, root, routed)


def _moved(root: Path, point: str, head: str = "HEAD") -> set[str]:
    """The new paths of files that the branch only moves or renames; a moved screen is no new feature."""
    done = subprocess.run(
        ["git", "-c", "core.quotepath=off", "diff", "--name-status", "-M"]
        + ["--diff-filter=R", "--no-color", "--no-ext-diff", point, head, "--"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return {line.split("\t")[-1] for line in done.stdout.splitlines() if "\t" in line}
