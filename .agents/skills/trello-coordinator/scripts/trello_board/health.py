import json
import re
import stat
import subprocess
import urllib.parse
import urllib.request
from collections.abc import Callable
from datetime import datetime, timedelta
from pathlib import Path

from .api import OPENER, TrelloError
from .board import CARD_NUMBER, Snapshot
from .config import Config, check_key_file_path
from .secrets import TRACKER_TOKEN, Place, git
from .shapes import Json, Obj, obj, objs, parse_time, text

GATES = "hard-eng.gates.json"
MERGED_FOR = timedelta(hours=1)
CARD_BRANCH = re.compile(r"(?:^|/)card(\d+)(?:[-/_.]|$)")
NEXT_PAGE = re.compile(r'<([^>]+)>;\s*rel="next";\s*results="true"')
PULL_FIELDS = "number,url,title,body,headRefName,mergedAt"
PAGE_LIMIT = 100
SECONDS = 120


def read_gates(root: Path) -> Obj:
    try:
        return obj(json.loads((root / GATES).read_text()))
    except (OSError, ValueError, AttributeError):
        return {}


def base_branch(root: Path, gates: Obj | None = None) -> str:
    loaded = read_gates(root) if gates is None else gates
    policy = obj(loaded.get("shipping"))
    if base := text(policy.get("base")):
        return base
    head = git(root, "symbolic-ref", "--short", "refs/remotes/origin/HEAD")
    return head.stdout.strip().removeprefix("origin/") if head.returncode == 0 else ""


def browser_role_env_files(gates: Obj) -> list[tuple[str, str]]:
    roles = obj(obj(gates.get("browser")).get("roles"))
    files: list[tuple[str, str]] = []
    for name, entry in roles.items():
        role = obj(entry)
        if "env_file" in role:
            raw = role["env_file"]
            files.append((name, raw if isinstance(raw, str) else ""))
    return files


def key_file_problem(root: Path, base: Path, rel: str) -> str:
    target = root / rel
    try:
        resolved = target.resolve()
    except OSError:
        return f"Key file: {rel} could not be read"
    if not resolved.is_relative_to(base):
        return f"Key file: {rel} points outside the repository"
    try:
        info = target.stat()
    except (FileNotFoundError, NotADirectoryError):
        return f"Key file: {rel} is missing"
    except OSError:
        return f"Key file: {rel} could not be read"
    if not stat.S_ISREG(info.st_mode):
        return f"Key file: {rel} is missing"
    try:
        if not target.read_bytes().strip():
            return f"Key file: {rel} is empty"
    except OSError:
        return f"Key file: {rel} could not be read"
    return ""


def missing_key_files(
    root: Path, configured: tuple[str, ...], gates: Obj | None = None
) -> list[str]:
    """Report each configured key file or browser role env_file that is invalid, missing, unreadable or empty in root."""
    loaded = read_gates(root) if gates is None else gates
    findings: list[str] = []
    seen: set[str] = set()
    base = root.resolve()
    items = [*browser_role_env_files(loaded), *(("", raw) for raw in configured)]
    for role, raw in items:
        try:
            rel = check_key_file_path(raw)
        except ValueError:
            source = (
                f"browser.roles.{role}.env_file ({raw or 'empty'})"
                if role
                else (raw or "<empty>")
            )
            if source not in seen:
                seen.add(source)
                findings.append(f"Key file: {source} must be a repo-relative path")
            continue
        if rel in seen:
            continue
        seen.add(rel)
        if problem := key_file_problem(root, base, rel):
            findings.append(problem)
    return findings


def in_main_checkout(place: Place) -> bool:
    return place.root.resolve() == place.main.resolve()


def main_checkout_only(place: Place, command: str, then: str) -> None:
    if not in_main_checkout(place):
        raise TrelloError(
            f"{command} runs only in the main checkout, not in a worktree; {then}"
        )


def refuse_stale_checkout(place: Place) -> Obj:
    """`check` runs only in the main checkout, with `.hooks` at least as new as the base branch's; returns parsed `hard-eng.gates.json`."""
    main_checkout_only(place, "check", f"start the coordinator in {place.main}")
    gates = read_gates(place.root)
    base = base_branch(place.root, gates)
    if not base:
        return gates
    fetched = git(place.root, "fetch", "--quiet", "origin", base, timeout=SECONDS)
    if fetched.returncode:
        raise TrelloError(
            f"Cannot fetch origin/{base} to compare .hooks: {fetched.stderr.strip()}"
        )
    newest = git(
        place.root, "log", "-1", "--format=%H", "FETCH_HEAD", "--", ".hooks"
    ).stdout.strip()
    if (
        not newest
        or git(place.root, "merge-base", "--is-ancestor", newest, "HEAD").returncode
        == 0
    ):
        return gates
    trees = [
        git(place.root, "rev-parse", f"{ref}:.hooks").stdout.strip()
        for ref in ("HEAD", "FETCH_HEAD")
    ]
    if trees[0] and trees[0] == trees[1]:
        return gates
    raise TrelloError(
        f".hooks in this checkout is older than on origin/{base}; "
        f"in the main checkout, switch to {base} and pull it, then run check again"
    )


def merged_pulls(root: Path) -> list[Obj]:
    done = subprocess.run(
        [
            "gh",
            "pr",
            "list",
            "--state",
            "merged",
            "--limit",
            "200",
            "--json",
            PULL_FIELDS,
        ],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
        timeout=SECONDS,
    )
    if done.returncode:
        raise TrelloError(f"gh could not list merged PRs: {done.stderr.strip()}")
    return objs(json.loads(done.stdout))


def card_ref(card: Obj) -> str:
    number = CARD_NUMBER.match(text(card.get("name")))
    return number.group(1) if number else text(card.get("shortLink"))


def pull_of(card: Obj, pulls: list[Obj]) -> Obj | None:
    """The newest merged PR whose branch is `card<N>-…` or whose text links the card."""
    number = CARD_NUMBER.match(text(card.get("name")))
    link = f"trello.com/c/{text(card.get('shortLink'))}"
    found = [
        pull
        for pull in pulls
        if link in text(pull.get("title")) + text(pull.get("body"))
        or (
            number is not None
            and (branch := CARD_BRANCH.search(text(pull.get("headRefName"))))
            and branch.group(1) == number.group(1)
        )
    ]
    return max(found, key=lambda pull: text(pull.get("mergedAt")), default=None)


def merged_in_doing(
    config: Config,
    snapshot: Snapshot,
    now: datetime,
    pulls: Callable[[], list[Obj]],
    open_items: Callable[[str], list[str]],
) -> list[Obj]:
    """Each card still in Doing whose PR merged more than an hour ago and that has not moved since, with its open checklist items."""
    doing = config.lists.get("doing")
    cards = [
        c for c in snapshot.cards if snapshot.lists.get(text(c.get("idList"))) == doing
    ]
    if not cards:
        return []
    merged = pulls()
    rows: list[Obj] = []
    for card in cards:
        pull = pull_of(card, merged)
        if pull is None:
            continue
        merged_at = parse_time(text(pull.get("mergedAt")))
        moved = snapshot.moves.get(text(card.get("id")))
        if now - merged_at <= MERGED_FOR or (moved and parse_time(moved) > merged_at):
            continue
        items: list[Json] = list(open_items(text(card.get("id"))))
        rows.append(
            {
                "card": card_ref(card),
                "name": text(card.get("name")),
                "url": f"https://trello.com/c/{text(card.get('shortLink'))}",
                "pull": text(pull.get("url")),
                "mergedAt": text(pull.get("mergedAt")),
                "openItems": items,
            }
        )
    return rows


def fetch_page(url: str, token: str) -> tuple[list[Json], str]:
    request = urllib.request.Request(url, headers={"Authorization": f"Bearer {token}"})
    with OPENER.open(request, timeout=SECONDS) as response:
        rows = json.load(response)
        following = NEXT_PAGE.search(response.headers.get("Link", ""))
    return (rows if isinstance(rows, list) else []), (
        following.group(1) if following else ""
    )


def listed_issue(row: Json) -> Obj:
    issue = obj(row)
    events = text(issue.get("count"))
    return {
        "id": text(issue.get("shortId")),
        "title": text(issue.get("title")),
        "firstSeen": text(issue.get("firstSeen")),
        "lastSeen": text(issue.get("lastSeen")),
        "events": int(events) if events.isdigit() else 0,
        "cameBack": issue.get("substatus") == "regressed",
    }


def unresolved_issues(
    tracker: dict[str, str],
    token: str,
    fetch: Callable[[str, str], tuple[list[Json], str]],
) -> tuple[int, list[Json]]:
    """The unresolved issues in the tracker's project: their count over every page, and the first page's issues as the tracker sorts them."""
    organization = urllib.parse.quote(tracker["organization"], safe="")
    project = urllib.parse.quote(tracker["project"], safe="")
    url = (
        f"{tracker['url'].rstrip('/')}/api/0/projects/{organization}/{project}/issues/"
        "?query=is%3Aunresolved&limit=100"
    )
    total = 0
    listed: list[Json] = []
    for page in range(PAGE_LIMIT):
        rows, url = fetch(url, token)
        total += len(rows)
        if page == 0:
            listed = [listed_issue(row) for row in rows]
        if not url:
            return total, listed
    raise TrelloError(
        f"The error tracker has more than {PAGE_LIMIT * 100} unresolved issues"
    )


def health_report(
    config: Config,
    snapshot: Snapshot,
    now: datetime,
    root: Path,
    open_items: Callable[[str], list[str]],
    token: str,
    gates: Obj | None = None,
) -> Obj:
    """Merged cards left in Doing, the tracker's unresolved issues and what was not read; healthy only when none is left, each read worked and nothing is unresolved."""
    not_checked: list[Json] = []
    unread = False
    try:
        merged = merged_in_doing(
            config, snapshot, now, lambda: merged_pulls(root), open_items
        )
    except (TrelloError, OSError, ValueError, subprocess.TimeoutExpired) as error:
        merged, unread = [], True
        not_checked.append(f"Merged cards in Doing: {error}")
    errors: list[Json] = []
    tracker = config.error_tracker
    if not tracker:
        not_checked.append("Error tracker: trello.json names none")
    elif not token:
        raise TrelloError(
            f".env.trello.local does not set {TRACKER_TOKEN}, which errorTracker in trello.json needs"
        )
    else:
        try:
            count, issues = unresolved_issues(tracker, token, fetch_page)
        except (TrelloError, OSError, ValueError) as error:
            unread = True
            not_checked.append(f"Error tracker: {error}")
        else:
            name = f"{tracker['organization']}/{tracker['project']}"
            errors.append({"project": name, "unresolved": count, "issues": issues})
    if key_gaps := missing_key_files(root, config.key_files, gates):
        unread = True
        not_checked.extend(key_gaps)
    unresolved = sum(int(obj(row).get("unresolved") or 0) for row in errors)
    quiet = not merged and not unread and unresolved == 0
    return {
        "mergedInDoing": list[Json](merged),
        "unresolvedErrors": errors,
        "notChecked": not_checked,
        "healthy": quiet,
    }
