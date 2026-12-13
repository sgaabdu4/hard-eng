"""Check that the updated hooks accept the project's gates file, and skip freshness on the update branch."""

import subprocess
import sys
from pathlib import Path

from gate_config import LANGUAGES, LOCKFILES, Group, JsonValue, changed_files

GATE_CHECK = """import sys
sys.path.insert(0, sys.argv[1])
from gate_config import parse_config
from gitleaks_scan import validate_current_files_gate
config = parse_config(sys.stdin.read())
gates = config['shared'] + [gate for group in config['packages'] for gate in group['checks']]
for gate in gates:
    validate_current_files_gate(gate.get('role'), gate['command'])
"""


def validate_gates(root: Path, source: Path, changes: dict[str, str | None]) -> None:
    """Upstream CI proved the hooks; pre-push and CI run the project's gates on the commit."""
    name = "hard-eng.gates.json"
    result = subprocess.run(
        [sys.executable, "-I", "-c", GATE_CHECK, str(source / ".hooks")],
        input=changes.get(name) or (root / name).read_text(),
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
        timeout=120,
    )
    if result.returncode:
        sys.stderr.write(result.stderr)
        reason = (result.stderr.strip().splitlines() or [f"exit {result.returncode}"])[
            -1
        ]
        raise ValueError(f"the updated hooks reject {name}: {reason}")


def without_freshness_for_update(
    root: Path, base: str, groups: list[Group]
) -> list[Group]:
    """The Hard Eng update branch, judged from the default branch as CI does, skips freshness."""
    from plans import default_branch_point
    from update import installed_update_paths, is_sibling_workflow

    point = default_branch_point(root)
    judged = base
    installed = installed_update_paths(root, base)
    if not installed and point is not None and point != base:
        judged = point
        installed = installed_update_paths(root, point)
    if not installed:
        return groups
    names = changed_files(root, judged)
    if names is None:
        return groups
    extra = names - installed
    manifests = set(LANGUAGES) | {name for v in LOCKFILES.values() for name in v}
    if any(Path(name).name in manifests for name in extra):
        return groups
    if any(is_sibling_workflow(name) for name in extra):
        from ci_mise_cache import is_caller_workflow

        if any(is_caller_workflow(root, judged, name) for name in extra):
            return groups
    print("Hard Eng update matches its verified release; skipping freshness.")
    return [
        {**x, "checks": [g for g in x["checks"] if g.get("role") != "freshness"]}
        for x in groups
    ]


def _changed_gates(tree: Path, tip: str, non_debt: set[str]) -> set[str]:
    from debt_update import changed_gate_keys

    if not (tree / "hard-eng.gates.json").is_file():
        return set()
    try:
        return changed_gate_keys(tree, tip, non_debt)
    except (OSError, ValueError, subprocess.SubprocessError):
        return set()


def _debt_edits_match_changed(
    tree: Path,
    tip: str,
    non_debt: set[str],
    before_gates: dict[str, object],
    current_gates: dict[str, object],
) -> bool:
    changed = _changed_gates(tree, tip, non_debt)
    return all(
        before_gates.get(key) == current_gates.get(key) or key in changed
        for key in before_gates.keys() | current_gates.keys()
    )


def _valid_update_debt(
    tree: Path, tip: str, non_debt: set[str], rev_base: str, rev_update: str
) -> bool:
    import debt
    from gate_config import DEBT_FILE, WAITING_HEAD

    if rev_update == rev_base:
        return False
    before = debt.base_record(tree, tip)
    current_path = tree / DEBT_FILE
    hooks_changed = any(name.startswith(".hooks/") for name in non_debt)
    if not current_path.is_file():
        return before is None or (
            set(before.gates) <= _changed_gates(tree, tip, non_debt)
            and (not before.rules or hooks_changed)
        )
    if current_path.read_text(errors="replace").startswith(WAITING_HEAD):
        return False
    try:
        current = debt.load_record(tree)
    except ValueError:
        return False
    if current is None or current.pending:
        return False
    if before is None:
        return current.lines() > 0 and current.schedules == [(current.lines(), 0)]
    return (
        current.schedules == debt.added_schedule(current, before)
        and _debt_edits_match_changed(
            tree,
            tip,
            non_debt,
            dict(before.gates),
            dict(current.gates),
        )
        and (hooks_changed or current.rules == before.rules)
    )


def _commits_pure(
    listed: list[tuple[str, str, list[str]]],
    deleted_refs: set[str],
    record_subject: str,
    repair_subject: str,
) -> bool:
    from gate_config import DEBT_FILE, SOURCE_FILE
    from local_edits import setup_may_write
    from update import maybe_installed

    for _, subject, files in listed:
        changed = [name for name in files if name]
        if not all(
            name == DEBT_FILE
            or maybe_installed(name)
            or setup_may_write(name)
            or name in deleted_refs
            for name in changed
        ):
            return False
        is_generated = SOURCE_FILE in changed or subject == repair_subject
        is_record = subject == record_subject and set(changed) == {DEBT_FILE}
        is_ref_cleanup = bool(changed) and set(changed) <= deleted_refs
        if not (is_generated or is_record or is_ref_cleanup):
            return False
    return True


def _fetch_linear_head(root: Path, tip: str, head_sha: object) -> str | None:
    from release_history import COMMIT_ID
    from update_runner import UPDATE_BRANCH

    if not isinstance(head_sha, str) or not COMMIT_ID.fullmatch(head_sha.lower()):
        return None
    head = head_sha.lower()
    remote_ref = f"refs/remotes/origin/{UPDATE_BRANCH}"
    fetched = subprocess.run(
        [
            "git",
            "fetch",
            "--quiet",
            "origin",
            f"+refs/heads/{UPDATE_BRANCH}:{remote_ref}",
        ],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if fetched.returncode != 0:
        return None
    remote_tip = subprocess.run(
        ["git", "rev-parse", "--verify", "--quiet", remote_ref],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()
    is_anc = subprocess.run(
        ["git", "merge-base", "--is-ancestor", tip, head],
        cwd=root,
        capture_output=True,
        check=False,
    ).returncode
    merges = subprocess.run(
        ["git", "rev-list", "--merges", f"{tip}..{head}"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()
    return head if remote_tip.lower() == head and is_anc == 0 and not merges else None


def _update_revisions(
    root: Path,
    tip: str,
    head: str,
    listed: list[tuple[str, str, list[str]]],
) -> tuple[str, str] | None:
    from release_history import COMMIT_ID
    from update_runner import REPAIR_SUBJECT, installed_revision, revision_at

    rev_base, rev_update = revision_at(root, tip), revision_at(root, head)
    if (
        not isinstance(rev_base, str)
        or not isinstance(rev_update, str)
        or not COMMIT_ID.fullmatch(rev_base)
        or not COMMIT_ID.fullmatch(rev_update)
        or rev_base != installed_revision(root)
    ):
        return None
    if rev_update == rev_base and not any(
        subject == REPAIR_SUBJECT for _, subject, _ in listed
    ):
        return None
    return rev_base, rev_update


def verified_update_tree(
    root: Path,
    tip: str,
    head_sha: object,
    list_commits: object,
    record_subject: str,
    policy_loader: object,
) -> tuple[str, str, list[str] | None] | None:
    """Fetch origin/hard-eng/update, confirm linear purity on `tip`, verify bytes and debt, and return `(rev_base, rev_update, required_checks)` or None."""
    from debt_change import deleted_path_edits
    from gate_config import DEBT_FILE
    from local_edits import setup_may_write
    from update import maybe_installed, update_wrote
    from update_runner import REPAIR_SUBJECT, candidate_worktree

    head = _fetch_linear_head(root, tip, head_sha)
    if head is None:
        return None
    listed = list_commits(root, tip, head) if callable(list_commits) else None
    if not isinstance(listed, list) or not listed:
        return None
    diff = subprocess.run(
        ["git", "diff", "--name-only", "--no-renames", "-z", tip, head],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if diff.returncode != 0:
        return None
    names = {name for name in diff.stdout.split("\0") if name}
    non_debt = names - {DEBT_FILE}
    if not non_debt or not any(maybe_installed(name) for name in non_debt):
        return None
    revisions = _update_revisions(root, tip, head, listed)
    if revisions is None:
        return None
    rev_base, rev_update = revisions
    with candidate_worktree(root, head, hooks=False) as tree:
        own = {
            name
            for name in non_debt
            if not (maybe_installed(name) or setup_may_write(name))
        }
        deleted_refs = deleted_path_edits(tree, tip, own, non_debt) if own else set()
        if own - deleted_refs or not _commits_pure(
            listed, deleted_refs, record_subject, REPAIR_SUBJECT
        ):
            return None
        rest = non_debt - deleted_refs
        if update_wrote(tree, tip, rest, (rev_update, rev_base), whole=True) != rest:
            return None
        if DEBT_FILE in names and not _valid_update_debt(
            tree, tip, non_debt, rev_base, rev_update
        ):
            return None
        policy = (
            policy_loader(tree, required=False) if callable(policy_loader) else None
        )
    checks = (
        policy["checks"] if isinstance(policy, dict) and "checks" in policy else None
    )
    return rev_base, rev_update, checks if isinstance(checks, list) else None


def judge_base_blocked(
    root: Path,
    base: str,
    is_gitlab: bool,
    head_sha: object,
    item: object,
    *,
    list_commits: object,
    record_subject: str,
    policy_loader: object,
    entries_for_github: object,
    failed_states: set[str],
    skipped_states: set[str],
) -> str | None:
    """Return 'base', 'upgrade', or 'first_debt' when a failing verified update needs a base repair first."""
    from gate_config import DEBT_FILE
    from update_runner import fetch_base

    tip = fetch_base(root, base)
    verified = verified_update_tree(
        root, tip, head_sha, list_commits, record_subject, policy_loader
    )
    if verified is None:
        return None
    rev_base, rev_update, required = verified
    if is_gitlab:
        from gitlab_tools import gitlab_base_failed_jobs, gitlab_mr_failed_jobs

        if not isinstance(item, dict):
            return None
        failed = gitlab_mr_failed_jobs(root, item, required)
        if not failed:
            return None
        on_base = gitlab_base_failed_jobs(root, base, tip)
    else:
        entries = entries_for_github(item) if callable(entries_for_github) else []
        failed = github_failed_checks(
            entries if isinstance(entries, list) else [],
            required,
            failed_states,
            skipped_states,
        )
        if not failed:
            return None
        on_base = github_base_failed_checks(root, base, tip, failed_states)
    if failed <= on_base:
        return "base"
    if rev_base != rev_update:
        return "upgrade"
    has_debt = (
        subprocess.run(
            ["git", "cat-file", "-e", f"{tip}:{DEBT_FILE}"],
            cwd=root,
            capture_output=True,
            check=False,
        ).returncode
        == 0
    )
    return None if has_debt else "first_debt"


def github_blocked_pr(
    root: Path,
    task: str,
    base: str,
    pull: dict[str, JsonValue] | None,
    gh_fn: object,
) -> tuple[str, object, dict[str, JsonValue]] | None:
    """Validate an open same-repo update PR targeting `base` and a distinct task PR targeting `base`."""
    import json

    from update_runner import UPDATE_BRANCH

    if pull is None or pull.get("baseRefName") != base:
        return None
    url = pull.get("url")
    if not isinstance(url, str) or not url or not callable(gh_fn):
        return None
    raw = gh_fn(root, "pr", "view", task, "--json", "baseRefName,headRefName")
    viewed = json.loads(raw) if isinstance(raw, str) else None
    if (
        not isinstance(viewed, dict)
        or viewed.get("baseRefName") != base
        or viewed.get("headRefName") == UPDATE_BRANCH
    ):
        return None
    return url, pull.get("headRefOid"), pull


def github_failed_checks(
    entries: list[dict[str, JsonValue]],
    required: list[str] | None,
    failed_states: set[str],
    skipped_states: set[str],
) -> set[str] | None:
    """Failed (not canceled) check names on the update PR; None if none failed or any required check is missing, skipped, or canceled."""
    req_set = set(required or [])
    seen: set[str] = set()
    failed: set[str] = set()
    for entry in entries:
        name = entry.get("name") or entry.get("context")
        outcome = entry.get("conclusion") or entry.get("state")
        if isinstance(name, str) and name:
            seen.add(name)
        if outcome in skipped_states | {"CANCELLED"} and name in req_set:
            return None
        if outcome in failed_states:
            if not isinstance(name, str) or not name:
                return None
            failed.add(name)
    return failed if failed and req_set <= seen else None


def github_base_failed_checks(
    root: Path, base: str, tip: str, failed_states: set[str]
) -> set[str]:
    """Failed check-run names on `tip`'s base-branch push suites, choosing each check's newest run."""
    from shipping import _api_items, _from_push, _push_runs, newest_run

    push_runs = _push_runs(root, "{owner}/{repo}", tip, base)
    suites = {
        suite
        for run in push_runs
        if isinstance(suite := run.get("check_suite_id"), int)
        and not isinstance(suite, bool)
    }
    runs = f"repos/{{owner}}/{{repo}}/commits/{tip}/check-runs"
    listed = _api_items(root, f"{runs}?per_page=100", "check_runs", "base checks")
    by_name: dict[str, list[dict[str, JsonValue]]] = {}
    for run in listed:
        name = run.get("name")
        if isinstance(name, str) and name:
            by_name.setdefault(name, []).append(run)
    failed: set[str] = set()
    for name, candidates in by_name.items():
        latest = newest_run(_from_push(candidates, suites))
        if str(latest.get("conclusion")).upper() in failed_states:
            failed.add(name)
    return failed
