"""What ship says about a Hard Eng release that is newer than the installed one."""

from __future__ import annotations

from pathlib import Path
from typing import TYPE_CHECKING

from update_runner import (
    LOG_FILE,
    UPDATE_BRANCH,
    UPDATE_COMMAND,
    UpdateNeeded,
    last_result,
    update_running,
)

if TYPE_CHECKING:
    from gate_config import JsonValue

UNFINISHED = (
    f"Hard Eng update branch {UPDATE_BRANCH} holds unfinished work; finish it with "
    f"`{UPDATE_COMMAND}`, or commit any edits in its worktree, keep it on its own branch "
    f"with `git branch <name> {UPDATE_BRANCH}`, "
    "then run `python3 .hooks/hard-eng.py update`, before a newer update is prepared."
)


def _pure_update_commit(subject: str, files: list[str]) -> bool:
    from gate_config import DEBT_FILE
    from update_pr import RECORD_SUBJECT, generated

    return generated(subject, files) or (
        subject == RECORD_SUBJECT and set(files) == {DEBT_FILE}
    )


def _valid_update_debt(root: Path, tip: str, head: str) -> bool:
    import json
    import subprocess

    import debt
    from gate_config import DEBT_FILE, WAITING_HEAD

    shown = subprocess.run(
        ["git", "show", f"{head}:{DEBT_FILE}"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if shown.returncode != 0 or shown.stdout.startswith(WAITING_HEAD):
        return False
    try:
        payload = json.loads(shown.stdout)
        if not isinstance(payload, dict) or payload.get("pending"):
            return False
        current = debt.parse(payload)
    except ValueError:
        return False
    base_shown = subprocess.run(
        ["git", "show", f"{tip}:{DEBT_FILE}"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    if base_shown.returncode != 0:
        return current.schedules == [(current.lines(), 0)]
    try:
        before = debt.parse(json.loads(base_shown.stdout))
    except ValueError:
        return False
    return current.schedules == debt.added_schedule(current, before)


def _pure_update_diff(
    root: Path, tip: str, head: str
) -> tuple[list[tuple[str, str, list[str]]], set[str]] | None:
    import subprocess

    import update_pr
    from gate_config import DEBT_FILE
    from local_edits import setup_may_write
    from update import maybe_installed

    if not update_pr.holds(root, tip, head) or update_pr.git_lines(
        root, "rev-list", "--merges", f"{tip}..{head}"
    ):
        return None
    listed = update_pr.branch_commits(root, tip, head)
    if (
        not listed
        or update_pr.project_commits(listed)
        or not all(_pure_update_commit(subject, files) for _, subject, files in listed)
    ):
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
    if (
        not non_debt
        or not any(maybe_installed(name) for name in non_debt)
        or not all(setup_may_write(name) for name in non_debt)
        or (DEBT_FILE in names and not _valid_update_debt(root, tip, head))
    ):
        return None
    return listed, non_debt


def _verified_update_head(
    root: Path, tip: str, head_sha: object
) -> tuple[str, str] | None:
    import update_pr
    from release_history import COMMIT_ID
    from update import update_wrote
    from update_runner import (
        REPAIR_SUBJECT,
        candidate_worktree,
        installed_revision,
        revision_at,
    )

    if not isinstance(head_sha, str) or not COMMIT_ID.fullmatch(head_sha.lower()):
        return None
    head = head_sha.lower()
    if not update_pr.fetch_update_branch(root):
        return None
    remote_ref = f"refs/remotes/origin/{UPDATE_BRANCH}"
    remote_tip = update_pr.git_lines(
        root, "rev-parse", "--verify", "--quiet", remote_ref
    )
    if not remote_tip or remote_tip[0].lower() != head:
        return None
    checked = _pure_update_diff(root, tip, head)
    if checked is None:
        return None
    listed, non_debt = checked
    rev_base = revision_at(root, tip)
    rev_update = revision_at(root, head)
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
    with candidate_worktree(root, head, hooks=False) as tree:
        written = update_wrote(tree, tip, non_debt, (rev_update, rev_base), whole=True)
    return (rev_base, rev_update) if written == non_debt else None


def _github_failed_checks(root: Path, pull: dict[str, JsonValue]) -> set[str] | None:
    import update_pr

    policy = update_pr.load_policy(root, required=False)
    required = set(policy["checks"]) if policy else set()
    real_failed = update_pr.FAILED - {"CANCELLED"}
    failed: set[str] = set()
    for entry in update_pr.rollup_entries(pull):
        name, outcome = (
            entry.get("name") or entry.get("context"),
            entry.get("conclusion") or entry.get("state"),
        )
        if outcome in update_pr.SKIPPED and name in required:
            return None
        if outcome in real_failed:
            if not isinstance(name, str) or not name:
                return None
            failed.add(name)
    return failed or None


def _github_blocked_input(
    root: Path, task: str, base: str
) -> tuple[str, object, set[str]] | None:
    import json

    import update_pr
    from forge import pr_address

    pull = update_pr.open_pull(root)
    if pull is None or pull.get("baseRefName") != base:
        return None
    url = pull.get("url")
    if not isinstance(url, str) or not url:
        return None
    if pr_address(root, task).rstrip("/") == url.rstrip("/"):
        return None
    failed = _github_failed_checks(root, pull)
    if not failed:
        return None
    viewed = json.loads(
        update_pr.gh(root, "pr", "view", task, "--json", "baseRefName,headRefName,url")
    )
    if (
        not isinstance(viewed, dict)
        or viewed.get("baseRefName") != base
        or viewed.get("headRefName") == UPDATE_BRANCH
    ):
        return None
    viewed_url = viewed.get("url")
    if isinstance(viewed_url, str) and viewed_url.rstrip("/") == url.rstrip("/"):
        return None
    return url, pull.get("headRefOid"), failed


def _gitlab_blocked_input(
    root: Path, task: str, base: str
) -> tuple[str, object, set[str]] | None:
    import update_pr
    from forge import gitlab_mr, gitlab_origin, parse_gitlab_mr_url, pr_address
    from gitlab_tools import gitlab_mr_failed_jobs, gitlab_open_mr
    from shipping import git

    resolved_task = pr_address(root, task)
    parsed = parse_gitlab_mr_url(resolved_task)
    if parsed is None:
        return None
    host, project, task_iid = parsed
    origin_host, origin_project = gitlab_origin(
        git(root, "remote", "get-url", "origin").strip()
    )
    if origin_host != host or origin_project != project.lower():
        return None
    mr = gitlab_open_mr(root, UPDATE_BRANCH, base)
    if mr is None or mr.get("target_branch") != base:
        return None
    if (
        not isinstance(mr.get("source_project_id"), int)
        or isinstance(mr.get("source_project_id"), bool)
        or mr.get("source_project_id") != mr.get("target_project_id")
        or mr.get("source_branch", UPDATE_BRANCH) != UPDATE_BRANCH
    ):
        return None
    url = mr.get("web_url")
    if not isinstance(url, str) or not url:
        return None
    if mr.get("iid") == task_iid or url.rstrip("/") == resolved_task.rstrip("/"):
        return None
    policy = update_pr.load_policy(root, required=False)
    failed = gitlab_mr_failed_jobs(root, mr, policy["checks"] if policy else None)
    if not failed:
        return None
    task_mr = gitlab_mr(root, host, project, task_iid)
    if (
        not isinstance(task_mr, dict)
        or task_mr.get("target_branch") != base
        or not isinstance(task_mr.get("source_project_id"), int)
        or isinstance(task_mr.get("source_project_id"), bool)
        or task_mr.get("source_project_id") != task_mr.get("target_project_id")
        or task_mr.get("source_branch") == UPDATE_BRANCH
    ):
        return None
    return url, mr.get("sha"), failed


def _base_failed_checks(root: Path, is_gitlab: bool, base: str, tip: str) -> set[str]:
    import update_pr
    from shipping import _api_items

    if is_gitlab:
        from gitlab_tools import gitlab_base_failed_jobs

        return gitlab_base_failed_jobs(root, base, tip)
    runs = f"repos/{{owner}}/{{repo}}/commits/{tip}/check-runs"
    listed = _api_items(root, f"{runs}?per_page=100", "check_runs", "base checks")
    latest: dict[str, dict[str, JsonValue]] = {}
    for run in listed:
        name = run.get("name")
        if not isinstance(name, str) or not name:
            continue
        prev = latest.get(name)
        run_id = run.get("id")
        prev_id = prev.get("id") if prev is not None else None
        if (
            prev is None
            or not (
                isinstance(run_id, int)
                and not isinstance(run_id, bool)
                and isinstance(prev_id, int)
                and not isinstance(prev_id, bool)
            )
            or run_id > prev_id
        ):
            latest[name] = run
    real_failed = update_pr.FAILED - {"CANCELLED"}
    return {
        name
        for name, run in latest.items()
        if str(run.get("conclusion")).upper() in real_failed
    }


def base_blocked_detail(root: Path, task: str) -> tuple[str, str, str] | None:
    """The update PR/MR, its base, and the reason when a repair PR/MR targeting `base` may ship ahead of a failing verified `hard-eng/update`."""
    import subprocess

    import update_pr
    from forge import detect_forge
    from gate_config import DEBT_FILE

    is_gitlab = detect_forge(root) == "gitlab"
    try:
        base = update_pr.update_base(root)
        found = (
            _gitlab_blocked_input(root, task, base)
            if is_gitlab
            else _github_blocked_input(root, task, base)
        )
        if found is None:
            return None
        url, head_sha, failed = found
        tip = update_pr.fetch_base(root, base)
        revisions = _verified_update_head(root, tip, head_sha)
        if revisions is None:
            return None
        rev_base, rev_update = revisions
        no_base_debt = (
            update_pr.git_lines(root, "cat-file", "-e", f"{tip}:{DEBT_FILE}") is None
        )
        older_base = rev_base != rev_update
        try:
            on_base = _base_failed_checks(root, is_gitlab, base, tip)
        except (OSError, ValueError, subprocess.SubprocessError):
            if not (no_base_debt or older_base):
                return None
            on_base = set()
    except (OSError, ValueError, subprocess.SubprocessError):
        return None
    if failed <= on_base:
        return url, base, "base"
    if older_base and no_base_debt:
        return url, base, "upgrade_first_debt"
    if older_base:
        return url, base, "upgrade"
    if no_base_debt:
        return url, base, "first_debt"
    return None


def base_first_note(root: Path, revision: str, task: str) -> str | None:
    """Ship goes on for the task PR/MR at `task` when it targets the update base and a failing verified update needs a base repair first."""
    if update_running(root):
        return None
    if (blocked := base_blocked_detail(root, task)) is None:
        return None
    url, base, reason = blocked
    if reason == "base":
        return (
            f"Hard Eng: newer verified revision {revision} came before this PR opened, but the update "
            f"PR {url} fails only on checks that also fail on origin/{base}, so this PR ships first. "
            f"After it merges, run `{UPDATE_COMMAND}`."
        )
    from gate_config import DEBT_FILE

    if reason == "upgrade_first_debt":
        return (
            f"Hard Eng: newer verified revision {revision} came before this PR opened. "
            f"The verified update {url} fails checks on the newer Hard Eng revision and "
            f"origin/{base} has no {DEBT_FILE} yet. This repair ships first. "
            f"After it merges, run `{UPDATE_COMMAND}`."
        )
    if reason == "upgrade":
        return (
            f"Hard Eng: newer verified revision {revision} came before this PR opened. "
            f"The verified update {url} fails checks on the newer Hard Eng revision, "
            f"so this repair ships first. After it merges, run `{UPDATE_COMMAND}`."
        )
    return (
        f"Hard Eng: newer verified revision {revision} came before this PR opened. "
        f"The verified update {url} fails checks while origin/{base} has no {DEBT_FILE} yet, "
        f"so this repair ships first. After it merges, run `{UPDATE_COMMAND}`."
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
