"""Select regression proofs for a check and collect their results."""

import hashlib
import json
import os
import platform
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable, Collection, Iterator, Sequence
from dataclasses import dataclass, field
from functools import partial
from pathlib import Path, PurePosixPath
from typing import NamedTuple, cast

import run_recap
from branch_cache import branch_blobs
from change_size import judged_point
from gate_cache import (
    UNNAMED as UNREADABLE,
)
from gate_cache import (
    digest,
    environment_values,
    file_entry,
    listed_files,
    read_entry,
    verdict_code,
    write_entry,
)
from gate_config import Gate, Group, changed_files, config_groups, parse_config
from gate_schedule import CI_LEAVES, Check
from gate_times import gate_budget, gate_key, known_store
from generated_marks import held_listing, listing_pairs
from plan_order import (
    Branch,
    RegressionCandidate,
    order_problem,
    read_history,
    same_cause,
)
from plan_order_full import OrderedRow, _added, full_ordered_rows, row_first_change
from plan_parent import fault_entries
from plans import _parse_sections, default_branch_point, is_plan_path
from process_group import INSTALLS, STOPPED, install_key
from project_files import KEPT, is_ci_env, keeping
from project_setup import project_scripts
from proof_packages import (
    BUN_LOCKS,
    PackageReader,
    Unnamed,
    _checked_out,
    _held_packages,
    _need,
    _packages,
    _program,
    row_packages,
)
from regression_commands import (
    PY_JUNIT_FILE,
    build_run,
    setup_overlay_paths,
)
from regression_js_dart import BUN_JUNIT_FILE, bun_parts
from regression_red import (
    SUPPORTED_LANGUAGES,
    NoResult,
    Target,
    _all_test_groups,
    _git,
    _is_test_input,
    _parent_commit,
    _test_language,
    overlay_paths,
    regression_candidates,
    regression_red_problems,
    run_proof,
    run_targets,
    swift_lock,
    xcode_summary,
)
from regression_reports import (
    UNNAMED,
    UnnamedTest,
    py_source_selector,
    report_names_file,
    resolve_head_node,
)
from regression_swift import XCODE_RESULT_BUNDLE
from retry_forms import PYTEST_FILES

SETTINGS = frozenset(
    {*PYTEST_FILES, *BUN_LOCKS, "uv.lock", "uv.toml", "poetry.lock", "package.json"}
    | {"bunfig.toml", "pubspec.yaml", "pubspec.lock", "build.yaml", "l10n.yaml"}
)
DART_RECORDS = ("package_config.json", "package_graph.json", "build/asset_graph.json")
NAMED_VARIABLE = re.compile(r"\$\{?(\w+)")
START_SCRIPT = re.compile(
    r"(?:#!(?:/bin/|/usr/bin/env )(?:ba)?sh\n)?\n*"
    r"""exec (?:"(/[^"$`\\\n]+)"|(/[A-Za-z0-9_./+@%:,=-]+)) "\$@"\n*"""
)
TOOL_VARIABLES = tuple(
    f"{tool}_" for tool in ("UV", "PYTEST", "BUN", "NODE", "DART", "FLUTTER", "PUB")
)

NARROW_FLAGS = (
    "--without-dependents",
    "--related-tests",
    "--only-language",
    "--skip-language",
)


def _load_full_cache(key: tuple[Path, str]) -> list[RegressionCandidate] | None:
    try:
        raw = json.loads(key[0].with_name(key[1] + ".full").read_text())
    except (OSError, ValueError):
        return None
    if not isinstance(raw, list):
        return None
    return [
        RegressionCandidate(
            str(p), str(leaf), str(node), frozenset(str(f) for f in files), str(sha)
        )
        for p, leaf, node, files, sha in raw
    ]


def _save_full_cache(
    key: tuple[Path, str], candidates: Sequence[RegressionCandidate]
) -> None:
    path = key[0].with_name(key[1] + ".full")
    path.parent.mkdir(parents=True, exist_ok=True)
    rows = [[c.path, c.leaf, c.node, sorted(c.files), c.fix_sha] for c in candidates]
    path.write_text(json.dumps(rows) + "\n")


def _full_order_candidates(
    root: Path, point: str | None
) -> tuple[list[RegressionCandidate], list[str] | None]:
    if point is None or point == "HEAD":
        return [], None
    held = KEPT.get("references", {}).get(("regression_targets", str(root), point))
    if isinstance(held, list):
        return [c for c in held if isinstance(c, RegressionCandidate)], None
    from branch_cache import kept, passed, scoped, state_key
    from plans import plan_files

    plain = state_key(root, point, plan_files(root))
    key = plain if passed(plain) else scoped(root, plain)
    if key is not None and passed(key):
        if (cached := _load_full_cache(key)) is not None:
            return cached, None
        with keeping("references"):
            try:
                order_problem(root, point)
            except ValueError as error:
                return regression_candidates(root, point), fault_entries(error)
            cands = regression_candidates(root, point)
            held = kept(root, plain)
        if held is not None:
            _save_full_cache(held, cands)
        return cands, None
    return [], None


type TestName = tuple[str, str, str]
type BranchBlobs = list[tuple[str, dict[str, list[str]]]]


def _entry(path: Path) -> list[object] | None:
    found = file_entry(path)
    return [*found, path.lstat().st_mode] if found else None


def _dart_program(root: Path, check: Check, test: TestName, sdk: str) -> list[object]:
    """The program that the test run starts, from the one builder of its command; for a project with SDK packages it is proved to be the SDK of the record."""
    built = build_run(root, root, *check, *test)
    if built is None:
        raise Unnamed
    (program, *_), env, _ = built
    folders, here = os.get_exec_path(env), str(root.resolve())
    _need(all(map(os.path.isabs, [program, *folders])))
    # The run in the pre-fix tree gets that tree's path in place of this one.
    moved = folders != os.get_exec_path() and any(here in f for f in folders)
    _need(not moved)
    _need(not sdk or _starts_sdk(Path(program), Path(sdk).resolve()))
    return _program(program)


def _starts_sdk(program: Path, root: Path) -> bool:
    """The program is the SDK's own file, or a script whose only command starts that file."""
    if program.resolve() == root / "bin" / program.name:
        return True
    text = "" if program.is_symlink() else program.read_bytes().decode()
    start = START_SCRIPT.fullmatch(text)
    if start is None:
        return False
    named = Path(start[1] or start[2])
    in_bin = named.parts[-2:] == ("bin", program.name)
    return in_bin and named.parent.parent.resolve() == root


def _dart_files(root: Path) -> Iterator[Path]:
    """Each file that the generator rules compare with the pre-fix tree, also when Git ignores it."""
    for folder, folders, names in os.walk(root):
        folders[:] = [n for n in folders if n != "node_modules" and n[0] != "."]
        for name in names:
            if name in SETTINGS or name.endswith((".dart", ".arb")):
                yield Path(folder, name)
        if "pubspec.yaml" in names:
            yield from (Path(folder, ".dart_tool", record) for record in DART_RECORDS)


def _settings(root: Path, checks: Sequence[tuple[Check, str]]) -> list[object]:
    """Each settings, lock and generator file that a proof reads outside its own tree: in the folders from its test and its package up to the top of the disk."""
    paths: set[Path] = set()
    for (group, gate), test in checks:
        for start in ((root / test).parent, root / group["path"]):
            folders = (start.resolve(), *start.resolve().parents)
            paths.update(folder / name for folder in folders for name in SETTINGS)
        paths.update(root / name for name in setup_overlay_paths(root, group, gate))
        if group.get("language") == "dart":
            paths.update(_dart_files(root.resolve()))
    top = root.resolve()
    return [
        (os.path.relpath(path, top), entry)
        for path in sorted(paths)
        if (entry := file_entry(path)) is not None
    ]


def _environment(root: Path, group: Group, gate: Gate) -> list[tuple[str, str]]:
    """The variables of the test tools and those that the gate's own command names."""
    homes = {root / group["path"]}
    if group.get("language") == "javascript":
        homes.add(bun_parts(gate["command"], root / group["path"])[2])
    scripts = [text for home in homes for text in project_scripts(home).values()]
    text = " ".join([*gate["command"], *map(str, scripts)])
    return environment_values("PYTHON", *TOOL_VARIABLES, *NAMED_VARIABLE.findall(text))


def _inputs(
    root: Path, checks: Sequence[tuple[Check, TestName]], packages: PackageReader
) -> list[object]:
    installed = [packages(root, *check) for check, _ in checks]
    return [
        verdict_code(),
        platform.system(),
        platform.machine(),
        installed,
        [
            _dart_program(root, check, test, str(found[0]))
            for (check, test), found in zip(checks, installed, strict=True)
            if check[0].get("language") == "dart"
        ],
        _settings(root, [(check, test[0]) for check, test in checks]),
        [
            (
                group["path"],
                group.get("language"),
                gate,
                _environment(root, group, gate),
            )
            for (group, gate), _ in checks
        ],
    ]


def _proof_key(
    root: Path,
    pre_fix: str,
    items: list[Target],
    packages: PackageReader = _held_packages,
) -> str | None:
    """A digest of everything that can change the result of these proofs, made with no process start of its own; None when an input has no name."""
    try:
        checks = [((i.group, i.gate), (i.path, i.name, i.node)) for i in items]
        inputs = _inputs(root, checks, packages)
        return digest(
            "proof",
            inputs,
            pre_fix,
            [
                (status, rel, None if status == "D" else _entry(root / rel))
                for status, rel in overlay_paths(root, pre_fix, items)
            ],
            [
                (i.path, i.name, i.node, sorted(i.files), i.on_missing is None)
                for i in items
            ],
            [(_entry(root / i.path), i.fix_sha) for i in items if i.path in i.files],
        )
    except UNREADABLE:
        return None


def _kept_proof(
    root: Path,
    tally: run_recap.Tally,
    pre_fix: str,
    items: list[Target],
    run: Callable[[], list[str]],
) -> list[str]:
    """Run the proofs of one tree, or take their result from an earlier check with the same inputs; only proofs that all passed are kept."""
    folder = known_store(root)
    if folder is None or (key := _proof_key(root, pre_fix, items)) is None:
        return run()
    path = folder / f"proof-{key}.json"
    if read_entry(path, key) is not None:
        tally.kept += len(items)
        return []
    ran = tally.ran
    problems = run()
    proved = not problems and tally.ran == ran and not STOPPED.is_set()
    if proved and _proof_key(root, pre_fix, items, _packages) == key:
        write_entry(path, {"key": key})
    return problems


def _checkout(root: Path) -> str | None:
    """Every file that Git lists but the plans, with the commit of each submodule, from the listing that this check already holds; None when it holds none."""
    from plans import is_plan_path

    held = held_listing(root)
    if held is None:
        return None
    listed = [(facts, name) for facts, name in listing_pairs(held) if name]
    names = {name for _, name in listed if not is_plan_path(Path(name))}
    files, _ = listed_files(root, sorted(names))
    links = sorted({pair for pair in listed if " 160000 " in pair[0]})
    return digest(sorted(files.items()), links)


@dataclass
class Heads:
    """The tests that passed at the head, kept while the whole checkout is the same."""

    root: Path
    folder: Path | None
    checkout: str | None = None
    fresh: dict[str, str] = field(default_factory=dict)

    def key(self, owner: Check, cand: RegressionCandidate) -> str | None:
        try:
            test = (cand.path, cand.leaf, cand.node)
            inputs = _inputs(self.root, [(owner, test)], _held_packages)
            self.checkout = self.checkout or _checkout(self.root)
            if self.checkout is None:
                return None
            return digest(
                "head", inputs, self.checkout, cand.path, cand.leaf, cand.node
            )
        except UNREADABLE:
            return None

    def node(
        self, owner: Check, cand: RegressionCandidate, run: Callable[[], str | None]
    ) -> str | None:
        if self.folder is None or (key := self.key(owner, cand)) is None:
            return run()
        entry = read_entry(self.folder / f"head-{key}.json", key) or {}
        if isinstance(node := entry.get("node"), str):
            return node
        if node := run():
            self.fresh[key] = node
        return node

    def save(self) -> None:
        if self.folder and self.fresh and _checkout(self.root) == self.checkout:
            for key, node in self.fresh.items():
                entry: dict[str, object] = {"key": key, "node": node}
                write_entry(self.folder / f"head-{key}.json", entry)


class NeedsXcode(Exception):
    """Only macOS can run an Xcode test."""


def _head_node(
    root: Path,
    group: Group,
    gate: Gate,
    cand: RegressionCandidate,
    scratch: Path,
    timeout: float,
) -> str | None:
    lang = group.get("language")
    node = cand.node
    if lang == "python":
        selector = py_source_selector(root / cand.path, node)
        if selector is None:
            return None
        node = selector
    built = build_run(
        root, root, group, gate, cand.path, cand.leaf, node, scratch=scratch
    )
    if built is None:
        return None
    cmd, env, cwd = built
    report = scratch / (BUN_JUNIT_FILE if lang == "javascript" else PY_JUNIT_FILE)
    xcode = lang == "swift" and "xcodebuild" in " ".join(cmd)
    if xcode and sys.platform != "darwin":
        raise NeedsXcode
    if lang == "swift" and not xcode:
        cmd.extend(["--xunit-output", str(report)])
    ran = run_proof(
        cmd, cwd, env, timeout, scratch / XCODE_RESULT_BUNDLE if xcode else report, lang
    )
    check: Gate = {
        **gate,
        "command": cmd,
        "report": {**gate.get("report", {}), "tests": str(report)},
    }
    if lang == "dart":
        report.write_text(ran.stdout)
    if xcode:
        summary = xcode_summary(scratch / XCODE_RESULT_BUNDLE, cwd, env, timeout)
        if summary.returncode:
            raise UnnamedTest
        check["report"]["type"] = "xcode-tests"
        report.write_text(summary.stdout)
    resolved = resolve_head_node(root, group, check, cand.path, node, cwd=cwd)
    return None if ran.returncode else resolved


def _head_target(
    root: Path,
    owner: Check,
    cand: RegressionCandidate,
    timeout: float,
    tally: run_recap.Tally,
    heads: Heads,
) -> Target | str | None:
    group, gate = owner
    name = f"`{cand.path}::{cand.node}`"
    if swift_lock(group, cand.files):
        return _refused(tally, cand, run_recap.SWIFT_LOCK)
    try:
        with tempfile.TemporaryDirectory(prefix="hard-eng-head-") as directory:
            scratch = Path(directory)
            run = partial(_head_node, root, group, gate, cand, scratch, timeout)
            node = heads.node(owner, cand, run)
    except (subprocess.TimeoutExpired, OSError):
        node = None
    if node is None and tally.building:
        tally.owe(run_recap.HEAD_FAILS, cand)
        return None
    if node is None:
        return (
            f"{name} fails at the head, so it cannot prove the fix; "
            "make it pass at the head first."
        )
    parent = _parent_commit(root, cand.fix_sha) if cand.fix_sha else _checked_out(root)
    if parent is None:
        return _refused(tally, cand, run_recap.no_parent(cand.fix_sha))

    def missing(detail: str) -> None:
        tally.owe(f"its tests gate {gate_key(group, gate, None)} {detail}", cand)
        tally.ran -= 1

    return Target(
        cand.path,
        cand.leaf,
        node,
        cand.files,
        parent,
        group,
        gate,
        cand.fix_sha,
        # A quick run judges the code before the fix as the full check in CI does.
        None if tally.quick else missing,
    )


def _refused(
    tally: run_recap.Tally, cand: RegressionCandidate, reason: str
) -> str | None:
    """The failure of a row that this check cannot prove; a quick run owes it to the full check."""
    if tally.quick:
        tally.owe(reason, cand)
        return None
    return f"`{cand.path}::{cand.node}`: {reason}."


def _ci_owners(
    root: Path, gates: list[Check], path: str, since: float | None
) -> list[Check]:
    language = _test_language(path)
    if language is None:
        return []
    languages = {"javascript", "deno"} if language == "javascript" else {language}
    rel = PurePosixPath(path)
    candidates = [
        (group, gate)
        for group, gate in gates
        if group.get("language") in languages and rel.is_relative_to(group["path"])
    ]
    depth = max((len(PurePosixPath(g["path"]).parts) for g, _ in candidates), default=0)
    nearest = [
        (g, t) for g, t in candidates if len(PurePosixPath(g["path"]).parts) == depth
    ]
    if len(nearest) > 1 and since is not None:
        found: list[Check] = []
        for group, gate in nearest:
            match = report_names_file(root, group, gate, path, since)
            if match is None:
                return nearest
            if match:
                found.append((group, gate))
        if len(found) == 1:
            return found
    return nearest


def _ci_target(
    root: Path,
    gates: list[Check],
    cand: RegressionCandidate,
    timeout: float,
    tally: run_recap.Tally,
    since: float | None,
    heads: Heads,
) -> Target | str | None:
    owners = _ci_owners(root, gates, cand.path, since)
    if not owners:
        return _refused(tally, cand, run_recap.NO_OWNER)
    if len(owners) > 1:
        keys = ", ".join(gate_key(g, t, None) for g, t in owners)
        tally.owe(
            f"no single report from this check identifies its tests gate among {keys}",
            cand,
        )
        return None
    group, gate = owners[0]
    if group.get("language") not in SUPPORTED_LANGUAGES:
        tally.owe(run_recap.blocked("language", group, gate), cand)
        return None
    if INSTALLS.get(install_key(group)) is False:
        return _refused(tally, cand, run_recap.blocked("install", group, gate))
    key = gate_key(group, gate, None)
    try:
        return _head_target(root, owners[0], cand, timeout, tally, heads)
    except NeedsXcode:
        tally.owe(f"its tests gate {key} needs Xcode on macOS", cand)
    except UnnamedTest:
        tally.owe(f"its tests gate {key} at the head: {UNNAMED}", cand)
    except NoResult as error:
        tally.owe(f"its tests gate {key} gave no result at the head {error}", cand)
    return None


def _tests_gates(root: Path) -> list[Check]:
    config = root / "hard-eng.gates.json"
    return _all_test_groups(config_groups(parse_config(config.read_text())))


def _ci_proofs(
    root: Path,
    candidates: list[RegressionCandidate],
    tally: run_recap.Tally,
    since: float | None,
    proved: list[RegressionCandidate] | None = None,
    head_only: Collection[RegressionCandidate] = (),
) -> list[str]:
    """`proved` gets each candidate whose proof passed; `head_only` holds those whose proof before the fix is kept."""
    gates = _tests_gates(root)
    timeout = gate_budget(root)
    targets: list[Target] = []
    judged: list[RegressionCandidate] = []
    problems: list[str] = []
    again: list[RegressionCandidate] = []
    heads = Heads(root, known_store(root))
    for cand in dict.fromkeys(candidates):
        result = _ci_target(root, gates, cand, timeout, tally, since, heads)
        if isinstance(result, str):
            print(f"FAIL {result}", flush=True)
            problems.append(result)
        elif result is not None and cand in head_only:
            again.append(cand)
        elif result is not None:
            targets.append(result)
            judged.append(cand)
    heads.save()
    tally.ran = len(targets) + len(problems) + len(again)
    tally.kept += len(again)
    failed = run_targets(root, targets, partial(_kept_proof, root, tally))
    if proved is not None:
        proved += again
        starts = tuple(f"`{cand.path}::{cand.leaf}`" for cand in judged)
        if all(problem.startswith(starts) for problem in failed):
            text = "\n".join(failed)
            proved += [c for c in judged if f"`{c.path}::{c.leaf}`" not in text]
    return problems + failed


def _lockfile_failed(groups: list[Group], failed: set[str]) -> bool:
    return any(
        gate_key(g, gt, None) in failed
        for g in groups
        for gt in g["checks"]
        if gt.get("role") == "lockfiles"
    )


def _fixed_rows(plans: list[Path], changed: set[str]) -> list[OrderedRow]:
    """The `Regression:` rows of these plans that name a changed file."""
    found: list[OrderedRow] = []
    for path in plans:
        sections, _ = _parse_sections(path.read_text(), allow_placeholders=True)
        if not same_cause(sections).startswith("N/A"):
            rows, _ = full_ordered_rows(sections, "Regression:")
            found += [row for row in rows if not changed.isdisjoint(row[3])]
    return list(dict.fromkeys(found))


class FixedRow(NamedTuple):
    """A row with its fix; an open fix has no commit yet. `code` holds the blob ids before the fix, and `heads` those of its files at the last commit."""

    cand: RegressionCandidate
    code: dict[str, str]
    heads: dict[str, str]


type Search = tuple[list[str], list[FixedRow]]


def _in_tests(cand: OrderedRow | RegressionCandidate, name: str) -> bool:
    """The tree before the fix takes this file from the checkout."""
    path, files = cand[0], cand[3]
    return name == path or (_is_test_input(name) and name not in files)


def _code_before(row: OrderedRow, commits: BranchBlobs, stop: int) -> dict[str, str]:
    """The blob id of each code file that these commits had changed before `stop`, and of each changed file of the row."""
    first: dict[str, str] = {}
    state: dict[str, str] = {}
    for at, (_, blobs) in enumerate(commits):
        for name, (old, new) in blobs.items():
            first.setdefault(name, old)
            if at < stop:
                state[name] = new
    return {
        name: state.get(name, old)
        for name, old in sorted(first.items())
        if name in row[3]
        or (
            state.get(name, old) != old
            and not is_plan_path(Path(name))
            and not _in_tests(row, name)
        )
    }


def _open_rows(
    root: Path, point: str, rows: list[OrderedRow], commits: BranchBlobs
) -> list[FixedRow]:
    """The rows whose test a commit of the branch adds and whose files no commit changes yet."""
    if not rows:
        return []
    paths = {name for path, _, _, files in rows for name in (path, *files)}
    branch = Branch(root, point, read_history(root, point, paths))
    tests = _added(branch, rows)
    waiting = [
        row
        for row in rows
        if tests[(row[0], row[2])] is not None
        and row_first_change(branch, row[0], row[3], tests) is None
    ]
    return [
        FixedRow(
            RegressionCandidate(*row, ""), _code_before(row, commits, len(commits)), {}
        )
        for row in waiting
    ]


def _with_heads(root: Path, found: list[FixedRow]) -> list[FixedRow]:
    """The rows with the blob id of each of their files at the last commit."""
    names = sorted({name for row in found for name in row.cand.files})
    if not names:
        return found
    listed = _git(root, "ls-tree", "-r", "-z", "HEAD", "--", *names).stdout
    pairs = (entry.partition("\t") for entry in listed.split("\0") if entry)
    held = {name: facts.split()[2] for facts, _, name in pairs}
    return [
        row._replace(heads={name: held.get(name, "") for name in row.cand.files})
        for row in found
    ]


def _searched(root: Path, point: str, rows: list[OrderedRow]) -> Search:
    """The order faults of the branch and each row with its fix, from the history."""
    faults: list[str] = []
    try:
        order_problem(root, point)
    except ValueError as error:
        faults = fault_entries(error)
    commits = branch_blobs(root, point)
    places = {sha: at for at, (sha, _) in enumerate(commits)}
    fixed = [
        FixedRow(cand, _code_before(cand[:4], commits, places[cand.fix_sha]), {})
        for cand in dict.fromkeys(regression_candidates(root, point))
        if cand[:4] in rows and cand.fix_sha in places
    ]
    known = {row.cand[:4] for row in fixed}
    left = [row for row in rows if row not in known]
    waiting = _open_rows(root, point, left, commits)
    # The commit of an open fix ends this fault of a ticked row; its proof judges it until then.
    early = [
        f"the ticked Regression row of `{row.cand.path}::{row.cand.node}` names no file"
        for row in waiting
    ]
    kept = [fault for fault in faults if not any(text in fault for text in early)]
    return kept, _with_heads(root, fixed + waiting)


def _kept_search(root: Path, folder: Path | None, rows: list[OrderedRow]) -> Search:
    """The search of this commit, from an earlier quick run that found no fault."""
    point = default_branch_point(root)
    try:
        head = _checked_out(root)
        asked = [(*row[:3], sorted(row[3])) for row in rows]
        key = digest("search", verdict_code(), head, point, asked)
    except UNREADABLE:
        folder, key = None, ""
    path = folder / f"search-{key}.json" if folder else None
    if path and (entry := read_entry(path, key)):
        held = cast(
            list[tuple[list[str], list[str], str, dict[str, str], dict[str, str]]],
            entry["rows"],
        )
        return [], [
            FixedRow(
                RegressionCandidate(
                    names[0], names[1], names[2], frozenset(files), sha
                ),
                code,
                heads,
            )
            for names, files, sha, code, heads in held
        ]
    if (judged := judged_point(root)) is None:
        return [], []
    with keeping("listings"):
        faults, found = _searched(root, judged, rows)
    if path and not faults:
        kept = [
            (cand[:3], sorted(cand.files), cand.fix_sha, code, heads)
            for cand, code, heads in found
        ]
        write_entry(path, {"key": key, "rows": kept})
    return faults, found


def _blob_id(path: Path, like: str) -> str:
    """The id that Git gives to the bytes of this file, in the hash of `like`."""
    if not path.is_file():
        return ""
    body = path.read_bytes()
    name = "sha256" if len(like) == 64 else "sha1"
    return hashlib.new(
        name, b"blob %d\0" % len(body) + body, usedforsecurity=False
    ).hexdigest()


def _changed_now(root: Path, row: FixedRow, changed: set[str]) -> bool:
    """The work tree holds the open fix: a file of the row differs from the last commit."""
    return bool(row.cand.fix_sha) or any(
        _blob_id(root / name, blob) != blob
        for name, blob in row.heads.items()
        if name in changed
    )


def _row_key(root: Path, row: FixedRow, changed: set[str]) -> str:
    """The content of a row: its tests as they are now and the code before its fix, so an edit or the commit of an open fix changes nothing."""
    cand = row.cand
    tests = sorted({cand.path, *(n for n in changed if _in_tests(cand, n))})
    return digest(
        "row",
        (cand.path, cand.leaf, cand.node, sorted(cand.files)),
        [(name, file_entry(root / name)) for name in tests],
        row.heads | row.code,
    )


def _head_moved(row: FixedRow, present: dict[str, str], proved: object) -> bool:
    """A file of the row with no open edit has other content than when its test last passed at the head."""
    held = cast(dict[str, str], proved)
    return any(
        present[name] == blob != held.get(name) for name, blob in row.heads.items()
    )


def _row_inputs(
    root: Path, gates: list[Check], cand: RegressionCandidate, read: PackageReader
) -> str | None:
    """What a proof takes from outside the branch; None when a part of it has no name."""
    test = (cand.path, cand.leaf, cand.node)
    owners = [(owner, test) for owner in _ci_owners(root, gates, cand.path, None)]
    try:
        return digest(_inputs(root, owners, partial(row_packages, read)))
    except UNREADABLE:
        return None


class Judged(NamedTuple):
    """A row with its key, its inputs and the blob ids of its files before its proof runs."""

    row: FixedRow
    key: str
    inputs: str | None
    present: dict[str, str]


def _keep_proofs(
    root: Path,
    folder: Path,
    gates: list[Check],
    changed: set[str],
    point: str,
    passed: list[Judged],
) -> None:
    """Record each proved row whose content and inputs are still those that its proof ran on."""
    for row, key, inputs, present in passed:
        same = _row_key(root, row, changed) == key and all(
            _blob_id(root / name, point) == blob for name, blob in present.items()
        )
        if inputs and same and _row_inputs(root, gates, row.cand, _packages) == inputs:
            record: dict[str, object] = {"key": key, "inputs": inputs, "heads": present}
            write_entry(folder / f"row-{key}.json", record)


def _quick_proofs(root: Path, stage: str, since: float | None) -> list[str]:
    """Prove each fixed `Regression:` row that the plan checks of this quick run noted, once for its content and inputs."""
    plans, noted = cast(
        tuple[list[Path], set[str] | None],
        KEPT["references"][("regression rows", str(root))],
    )
    point = default_branch_point(root)
    if point is None:
        return []
    changed = noted or changed_files(root, point) or set()
    if not (rows := _fixed_rows(plans, changed)):
        return []
    folder = known_store(root)
    faults, found = _kept_search(root, folder, rows)
    for fault in faults:
        print(f"FAIL {fault}", flush=True)
    tally = run_recap.Tally(quick=True, building=stage == "Ready")
    gates = _tests_gates(root)
    facts: dict[RegressionCandidate, Judged] = {}
    moved: set[RegressionCandidate] = set()
    kept = 0
    for row in found:
        if not _changed_now(root, row, changed):
            continue
        key = _row_key(root, row, changed)
        inputs = _row_inputs(root, gates, row.cand, _held_packages)
        present = {n: _blob_id(root / n, point) for n in row.cand.files}
        entry = read_entry(folder / f"row-{key}.json", key) if folder else None
        if entry and inputs and entry.get("inputs") == inputs:
            if not _head_moved(row, present, entry["heads"]):
                kept += 1
                continue
            moved.add(row.cand)
        facts[row.cand] = Judged(row, key, inputs, present)
    proved: list[RegressionCandidate] = []
    problems = (
        _ci_proofs(root, list(facts), tally, since, proved, moved) if facts else []
    )
    if folder is not None and not STOPPED.is_set():
        passed = [facts[cand] for cand in proved]
        _keep_proofs(root, folder, gates, changed, point, passed)
    tally.ran += kept
    tally.kept += kept
    tally.report(len(problems))
    return [*faults, *problems]


def check_regressions(
    root: Path,
    base: str | None,
    groups: list[Group],
    failed_gates: Sequence[str],
    shard: str | None,
    since: float | None = None,
    quick: str | None = None,
) -> list[str]:
    """The entry point called from `process_group.finish_check` after scope gating; `quick` is the plan stage of a quick run."""
    if shard == "merge" or STOPPED.is_set():
        return []
    cut = 2 if os.environ.get("CI") or is_ci_env() else 4
    if any(arg.startswith(NARROW_FLAGS[:cut]) for arg in sys.argv[1:]):
        return []
    if quick is not None:
        return _quick_proofs(root, quick, since)
    point = base or judged_point(root)
    cands, faults = _full_order_candidates(root, point)
    if faults and CI_LEAVES.is_set():
        order_err = "; ".join(faults)
        print(f"FAIL {order_err}", flush=True)
        return [order_err]
    for fault in faults or ():
        print(f"FAIL {fault}", flush=True)
    tally = run_recap.Tally()
    if cands and CI_LEAVES.is_set():
        if _lockfile_failed(groups, set(failed_gates)):
            for cand in cands:
                tally.owe(run_recap.LOCKFILE, cand)
            tally.report(0)
            return []
        problems = _ci_proofs(root, cands, tally, since)
    else:
        problems = regression_red_problems(
            root,
            point,
            groups,
            failed_gates,
            shard=shard,
            installs=INSTALLS,
            candidates=cands,
            since=since,
            tally=tally,
            kept=partial(_kept_proof, root, tally),
        )
    tally.report(len(problems))
    return [*faults, *problems] if faults else problems
