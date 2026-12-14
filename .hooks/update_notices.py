"""What ship says about a Hard Eng release that is newer than the installed one."""

from pathlib import Path

from update_runner import (
    LOG_FILE,
    UPDATE_BRANCH,
    UPDATE_COMMAND,
    UpdateNeeded,
    last_result,
    update_running,
)

UNFINISHED = (
    f"Hard Eng update branch {UPDATE_BRANCH} holds unfinished work; finish it with "
    f"`{UPDATE_COMMAND}`, or commit any edits in its worktree, keep it on its own branch "
    f"with `git branch <name> {UPDATE_BRANCH}`, "
    "then run `python3 .hooks/hard-eng.py update`, before a newer update is prepared."
)


def _git_changed_paths(root: Path, tip: str, head: str) -> set[str] | None:
    import subprocess

    done = subprocess.run(
        ["git", "diff", "--name-only", "--no-renames", "-z", tip, head],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        return None
    return set(done.stdout.split("\0")) - {""}


def _linear_commits(
    root: Path, tip: str, head: str
) -> list[tuple[str, str, list[str], set[str]]] | None:
    import subprocess

    from update_pr import generated_commits

    span = f"{tip}..{head}"
    merges = subprocess.run(
        ["git", "rev-list", "--merges", span],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if merges.returncode != 0 or merges.stdout.strip():
        return None
    done = subprocess.run(
        [
            "git",
            "-c",
            "core.quotepath=off",
            "log",
            "--reverse",
            "--topo-order",
            "--no-renames",
            "--format=%x01%H%x1f%s",
            "--name-only",
            span,
        ],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        return None
    out: list[tuple[str, str, list[str], set[str]]] = []
    for sha, subject, files in generated_commits(done.stdout.splitlines()):
        names = [name for name in files if name]
        out.append((sha, subject, names, {name for name in names}))
    return out


def _valid_waiting_commit(tree: Path, tip: str, sha: str) -> bool:
    import debt
    import debt_change
    from gate_config import DEBT_FILE, WAITING_HEAD

    if debt_change.git_blob_mode(tree, sha, DEBT_FILE) not in debt_change.REGULAR_MODES:
        return False
    raw = debt.git_file(tree, sha, DEBT_FILE)
    if raw is None or not raw.startswith(WAITING_HEAD):
        return False
    record = debt.base_record(tree, sha)
    if record is None or not record.pending:
        return False
    before = debt.base_record(tree, tip)
    if before is None:
        return not record.gates and not record.rules and not record.schedules
    return (
        record.gates == before.gates
        and record.rules == before.rules
        and record.schedules == before.schedules
    )


def _commit_zero_valid(
    subject: str, files: set[str], rev_base: str, rev_update: str
) -> bool:
    from gate_config import SOURCE_FILE
    from update_runner import REPAIR_SUBJECT, UPDATE_SUBJECT

    if rev_update != rev_base:
        return SOURCE_FILE in files and subject.startswith(UPDATE_SUBJECT)
    return subject == REPAIR_SUBJECT


def _valid_debt_commits(
    tree: Path,
    tip: str,
    changed: set[str],
    debt_commits: list[tuple[int, str, str, set[str]]],
) -> bool:
    from gate_config import DEBT_FILE
    from update_pr import RECORD_SUBJECT

    if not debt_commits:
        return True
    if len(debt_commits) > 2 or DEBT_FILE not in changed:
        return False
    if len(debt_commits) == 1:
        return True
    first_idx, first_sha, _, _ = debt_commits[0]
    _, _, second_subject, second_files = debt_commits[1]
    return (
        first_idx == 0
        and _valid_waiting_commit(tree, tip, first_sha)
        and second_subject == RECORD_SUBJECT
        and second_files == {DEBT_FILE}
    )


def _commits_pure(
    tree: Path,
    tip: str,
    head: str,
    rev_base: str,
    rev_update: str,
    changed: set[str],
    non_debt: set[str],
    deleted_refs: set[str],
) -> bool:
    from gate_config import DEBT_FILE
    from update_pr import RECORD_SUBJECT, generated

    commits = _linear_commits(tree, tip, head)
    if not commits:
        return False
    if not _commit_zero_valid(commits[0][1], commits[0][3], rev_base, rev_update):
        return False
    non_debt_seen: set[str] = set()
    debt_commits: list[tuple[int, str, str, set[str]]] = []
    debt_only = {DEBT_FILE}
    for index, (sha, subject, files, file_set) in enumerate(commits):
        if not file_set or not file_set <= changed:
            return False
        if index > 0 and (
            generated(subject, files)
            or not (
                (subject == RECORD_SUBJECT and file_set == debt_only)
                or file_set <= deleted_refs
            )
        ):
            return False
        commit_non_debt = file_set - debt_only
        if commit_non_debt & non_debt_seen or not commit_non_debt <= non_debt:
            return False
        non_debt_seen |= commit_non_debt
        if DEBT_FILE in file_set:
            debt_commits.append((index, sha, subject, file_set))
    return non_debt_seen == non_debt and _valid_debt_commits(
        tree, tip, changed, debt_commits
    )


def _recordable_entries(tree: Path) -> bool:
    import debt
    import debt_rules
    import debt_update

    current = debt.load_record(tree)
    if current is None or current.pending:
        return False
    table = debt_update.gate_table((tree / "hard-eng.gates.json").read_text())
    for key, lines in current.gates.items():
        gate = table.get(key)
        if gate is None or not debt.recordable(gate) or debt.never_recorded(lines):
            return False
    for rule, lines in current.rules.items():
        if any(debt_rules.never_recorded(rule, hit) for hit in lines):
            return False
    return True


def _valid_update_debt(
    tree: Path, tip: str, rev_base: str, rev_update: str, non_debt: set[str]
) -> bool:
    import debt
    import debt_change
    import debt_update
    from gate_config import DEBT_FILE

    mode = debt_change.git_blob_mode(tree, "HEAD", DEBT_FILE)
    before = debt.base_record(tree, tip)
    changed_gates = debt_update.changed_gate_keys(tree, tip, non_debt)
    hook_changed = any(name.startswith(".hooks/") for name in non_debt)
    if mode is None:
        return (
            before is not None
            and set(before.gates) <= changed_gates
            and (not before.rules or hook_changed)
        )
    if mode not in debt_change.REGULAR_MODES:
        return False
    if before is None and rev_update == rev_base:
        return False
    if not _recordable_entries(tree):
        return False
    current = debt.load_record(tree)
    if current is None:
        return False
    if before is None:
        debt_change.refuse_new_debt(tree, tip)
        return current.lines() > 0 and current.schedules == [(current.lines(), 0)]
    if any(
        current.gates.get(key) != before.gates.get(key) and key not in changed_gates
        for key in current.gates.keys() | before.gates.keys()
    ):
        return False
    if not hook_changed and any(
        current.rules.get(rule) != before.rules.get(rule)
        for rule in current.rules.keys() | before.rules.keys()
    ):
        return False
    return current.schedules == debt.added_schedule(current, before)


def _required_checks(root: Path, tree: Path, tip: str) -> list[str]:
    import debt
    from project_files import parse_project_text
    from shipping import _policy_block, load_policy

    checks: set[str] = set()
    for folder in (root, tree):
        policy = load_policy(folder, required=False)
        if policy:
            checks.update(policy["checks"])
    base_text = debt.git_file(tree, tip, "hard-eng.gates.json")
    if base_text is not None:
        base_policy = _policy_block(
            parse_project_text(base_text, "hard-eng.gates.json"), False
        )
        if base_policy:
            checks.update(base_policy["checks"])
    return sorted(checks)


def _verified_update_tree(
    root: Path, tip: str, head_sha: str, is_gitlab: bool
) -> tuple[str, str, list[str], tuple[frozenset[str], frozenset[str]] | None] | None:
    import debt_change
    from gate_config import DEBT_FILE
    from shipping import _sha
    from update_pr import fetch_update_branch, git_lines, holds
    from update_runner import candidate_worktree, installed_revision, revision_at

    head = _sha(head_sha, "update head")
    if not fetch_update_branch(root):
        return None
    remote_ref = f"refs/remotes/origin/{UPDATE_BRANCH}"
    remote_tip = (
        git_lines(root, "rev-parse", "--verify", "--quiet", remote_ref) or [""]
    )[0]
    if remote_tip.lower() != head or not holds(root, tip, head):
        return None
    installed, rev_base = installed_revision(root), revision_at(root, tip)
    if installed is None or rev_base is None or rev_base != installed:
        return None
    changed = _git_changed_paths(root, tip, head)
    if not changed:
        return None
    with candidate_worktree(root, head) as tree:
        non_debt = changed - {DEBT_FILE}
        proven = debt_change.verified_update_files(tree, tip, non_debt)
        if proven is None:
            return None
        rev_update, base_rev, deleted_refs = proven
        if base_rev != rev_base or not _commits_pure(
            tree, tip, head, rev_base, rev_update, changed, non_debt, deleted_refs
        ):
            return None
        if DEBT_FILE in changed and not _valid_update_debt(
            tree, tip, rev_base, rev_update, non_debt
        ):
            return None
        required = _required_checks(root, tree, tip)
        sharded: tuple[frozenset[str], frozenset[str]] | None = None
        if is_gitlab:
            from gitlab_tools import gitlab_sharded_hard_eng_prereqs

            sharded = gitlab_sharded_hard_eng_prereqs(tree)
        return rev_base, rev_update, required, sharded


def _github_blocked_pr(root: Path, task: str, base: str) -> tuple[str, str, str] | None:
    import json

    from shipping import _pr_url, _sha, gh, git, origin_repository

    repository = origin_repository(git(root, "remote", "get-url", "origin").strip())
    task_owner, task_repo, task_number = _pr_url(task)
    if f"{task_owner}/{task_repo}".lower() != repository:
        return None
    rows = json.loads(
        gh(
            root,
            "pr",
            "list",
            "-R",
            repository,
            "--head",
            UPDATE_BRANCH,
            "--state",
            "open",
            "--json",
            "url,number,headRefOid,headRefName,isCrossRepository,baseRefName",
        )
    )
    if not isinstance(rows, list) or not all(isinstance(row, dict) for row in rows):
        return None
    pull = next(
        (
            row
            for row in rows
            if row.get("isCrossRepository") is False
            and row.get("baseRefName") == base
            and row.get("headRefName") == UPDATE_BRANCH
        ),
        None,
    )
    if pull is None or not isinstance(url := pull.get("url"), str) or not url:
        return None
    up_owner, up_repo, up_number = _pr_url(url)
    if f"{up_owner}/{up_repo}".lower() != repository or up_number == task_number:
        return None
    viewed = json.loads(
        gh(
            root,
            "pr",
            "view",
            str(task_number),
            "-R",
            repository,
            "--json",
            "baseRefName,headRefName,isCrossRepository",
        )
    )
    if (
        not isinstance(viewed, dict)
        or viewed.get("baseRefName") != base
        or viewed.get("headRefName") == UPDATE_BRANCH
        or viewed.get("isCrossRepository") is not False
    ):
        return None
    return url, repository, _sha(pull.get("headRefOid"), "update PR head")


def _github_update_failed_checks(
    root: Path, repository: str, head: str, required: list[str]
) -> set[str] | None:
    from gate_config import JsonValue
    from shipping import _api_items, _check_revision, newest_run
    from update_pr import FAILED, SKIPPED

    endpoint = f"repos/{repository}/commits/{head}/check-runs?per_page=100&filter=all"
    listed = _api_items(root, endpoint, "check_runs", "update checks")
    by_name: dict[str, list[dict[str, JsonValue]]] = {}
    for run in listed:
        name = run.get("name")
        if not isinstance(name, str) or not name:
            return None
        _check_revision(run, head)
        by_name.setdefault(name, []).append(run)
    latest = {name: newest_run(runs) for name, runs in by_name.items()}
    req_set = set(required)
    if not req_set <= set(latest):
        return None
    blocked_outcomes = SKIPPED | {"CANCELLED"}
    for name in req_set:
        run = latest[name]
        if (
            str(run.get("status") or "").lower() != "completed"
            or str(run.get("conclusion") or "").upper() in blocked_outcomes
        ):
            return None
    real_failures = FAILED - {"CANCELLED"}
    failed = {
        name
        for name, run in latest.items()
        if str(run.get("status") or "").lower() == "completed"
        and str(run.get("conclusion") or "").upper() in real_failures
    }
    return failed or None


def _github_base_failed_checks(
    root: Path, repository: str, base: str, tip: str
) -> set[str]:
    from gate_config import JsonValue
    from shipping import _api_items, _check_revision, _push_runs, newest_run
    from update_pr import FAILED

    push_runs = _push_runs(root, repository, tip, base)
    suites = {
        suite
        for run in push_runs
        if isinstance(suite := run.get("check_suite_id"), int)
        and not isinstance(suite, bool)
    }
    if not suites:
        return set()
    endpoint = f"repos/{repository}/commits/{tip}/check-runs?per_page=100&filter=all"
    listed = _api_items(root, endpoint, "check_runs", "base checks")
    by_name: dict[str, list[dict[str, JsonValue]]] = {}
    for run in listed:
        name = run.get("name")
        suite = run.get("check_suite")
        if (
            isinstance(name, str)
            and name
            and isinstance(suite, dict)
            and suite.get("id") in suites
        ):
            by_name.setdefault(name, []).append(run)
    real_failures = FAILED - {"CANCELLED"}
    failed: set[str] = set()
    for name, candidates in by_name.items():
        latest = newest_run(candidates)
        _check_revision(latest, tip)
        if (
            str(latest.get("status") or "").lower() == "completed"
            and str(latest.get("conclusion") or "").upper() in real_failures
        ):
            failed.add(name)
    return failed


def _block_reason(
    root: Path,
    tip: str,
    rev_base: str,
    rev_update: str,
    failed: set[str],
    on_base: set[str],
) -> str | None:
    import debt_change
    from gate_config import DEBT_FILE

    if failed <= on_base:
        return "base"
    if rev_base != rev_update:
        return "upgrade"
    if debt_change.git_blob_mode(root, tip, DEBT_FILE) is None:
        return "first_debt"
    return None


def _base_blocked_detail(root: Path, task: str) -> tuple[str, str, str] | None:
    """Return `(url, base, reason)` when a failing verified update PR/MR needs a base repair first."""
    import subprocess

    from forge import detect_forge
    from update_runner import fetch_base, update_base

    is_gitlab = detect_forge(root) == "gitlab"
    try:
        base = update_base(root)
        tip = fetch_base(root, base)
        if is_gitlab:
            from gitlab_tools import (
                gitlab_base_failed_jobs,
                gitlab_blocked_mr,
                gitlab_mr_failed_jobs,
            )

            blocked_mr = gitlab_blocked_mr(root, task, base, UPDATE_BRANCH)
            if blocked_mr is None:
                return None
            url, head, mr = blocked_mr
            verified = _verified_update_tree(root, tip, head, True)
            if verified is None:
                return None
            rev_base, rev_update, required, sharded = verified
            failed = gitlab_mr_failed_jobs(root, mr, required, sharded)
            if not failed:
                return None
            on_base = gitlab_base_failed_jobs(root, base, tip)
        else:
            blocked_pr = _github_blocked_pr(root, task, base)
            if blocked_pr is None:
                return None
            url, repository, head = blocked_pr
            verified = _verified_update_tree(root, tip, head, False)
            if verified is None:
                return None
            rev_base, rev_update, required, _ = verified
            failed = _github_update_failed_checks(root, repository, head, required)
            if not failed:
                return None
            on_base = _github_base_failed_checks(root, repository, base, tip)
    except (OSError, ValueError, TypeError, subprocess.SubprocessError):
        return None
    reason = _block_reason(root, tip, rev_base, rev_update, failed, on_base)
    return (url, base, reason) if reason is not None else None


def base_blocked(root: Path, task: str) -> tuple[str, str] | None:
    """The update PR/MR and its base when a repair PR/MR at `task` targeting the update base may ship ahead of a failing verified `hard-eng/update` PR/MR."""
    detail = _base_blocked_detail(root, task)
    return (detail[0], detail[1]) if detail is not None else None


def base_first_note(root: Path, revision: str, task: str) -> str | None:
    """Ship goes on for the task PR/MR at `task` when it targets the update base and a failing verified update needs a base repair first."""
    if update_running(root):
        return None
    if (blocked := _base_blocked_detail(root, task)) is None:
        return None
    url, base, reason = blocked
    follow = (
        f"After it merges, run `{UPDATE_COMMAND}`. "
        f"If `{UPDATE_BRANCH}` is behind `origin/{base}` with no extra commits, "
        f"detach its worktree, delete `{UPDATE_BRANCH}`, and rerun `{UPDATE_COMMAND}`. "
        f"If it holds extra commits, back up `origin/{UPDATE_BRANCH}` first: "
        f"`git push origin origin/{UPDATE_BRANCH}:refs/heads/<backup>`. "
        f"Then rebase `{UPDATE_BRANCH}` onto `origin/{base}` and rerun `{UPDATE_COMMAND}`."
    )
    if reason == "base":
        return (
            f"Hard Eng: newer verified revision {revision} came before this PR opened, but the update "
            f"PR {url} fails only on checks that also fail on origin/{base}, so this PR ships first. "
            f"{follow}"
        )
    if reason == "upgrade":
        return (
            f"Hard Eng: newer verified revision {revision} came before this PR opened. "
            f"The verified update {url} fails checks on the newer Hard Eng revision, "
            f"so this repair ships first. {follow}"
        )
    from gate_config import DEBT_FILE

    return (
        f"Hard Eng: newer verified revision {revision} came before this PR opened. "
        f"The verified update {url} fails checks while origin/{base} has no {DEBT_FILE} yet, "
        f"so this repair ships first. {follow}"
    )


def stale_error(root: Path, revision: str) -> ValueError:
    if update_running(root):
        return ValueError(
            f"Hard Eng update to newer verified revision {revision} is still running in the "
            f"background ({LOG_FILE}). Wait for it to finish without starting another update, "
            "then reverify before shipping or claiming completion."
        )
    from update_pr import next_step

    return UpdateNeeded(
        f"Hard Eng freshness check found newer verified revision {revision}, published "
        f"before this PR was opened. Last update result: {last_result(root).rstrip('.')}. "
        f"{next_step(root)} "
        "Shipping stays blocked until this branch contains the current Hard Eng; then reverify."
    )


def newer_notice(root: Path, revision: str) -> str:
    if update_running(root):
        return (
            f"Hard Eng notice: an update to newer verified revision {revision} is running "
            f"in the background ({LOG_FILE}); this ship goes on with the installed revision."
        )
    return (
        f"Hard Eng notice: newer verified revision {revision} exists; this ship goes on with "
        f"the installed revision. To update, run `{UPDATE_COMMAND}`, then reverify."
    )
