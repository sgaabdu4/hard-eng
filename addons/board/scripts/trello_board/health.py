import http.client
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
from .board import CARD_NUMBER, Snapshot, card_number
from .config import Config
from .secrets import TRACKER_TOKEN, Place, git
from .shapes import Json, Obj, obj, objs, parse_time, text

MERGED_FOR = timedelta(hours=1)
CARD_BRANCH = re.compile(r"(?:^|/)card(\d+)(?:[-/_.]|$)")
NEXT_PAGE = re.compile(r'<([^>]+)>;\s*rel="next";\s*results="true"')
PULL_FIELDS = "number,url,title,body,headRefName,mergedAt"
OWNER_CARD = re.compile(r"\bcard\s+#?(\d+)\b", re.IGNORECASE)
RESOLVED = re.compile(r"\bresolved?\b", re.IGNORECASE)
SEEN = re.compile(r"\bseen\s+(\d{4}-\d\d-\d\dT\d\d:\d\d(?::\d\d(?:\.\d+)?)?(?:Z|[+-]\d\d:?\d\d)?)")
PAGE_LIMIT = 100
SECONDS = 120


def add_on_folder() -> Path:
    return Path(__file__).resolve().parents[2]


def base_branch(root: Path, configured: str) -> str:
    if configured:
        return configured
    head = git(root, "symbolic-ref", "--short", "refs/remotes/origin/HEAD")
    return head.stdout.strip().removeprefix("origin/") if head.returncode == 0 else ""


def key_file_problem(root: Path, base: Path, rel: str) -> str:
    target = root / rel
    try:
        resolved = target.resolve()
    except (OSError, RuntimeError):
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


def missing_key_files(root: Path, configured: tuple[str, ...]) -> list[str]:
    """Each configured key file that is missing, empty, unreadable or outside the repository."""
    base = root.resolve()
    found = [key_file_problem(root, base, rel) for rel in dict.fromkeys(configured)]
    return [problem for problem in found if problem]


def in_main_checkout(place: Place) -> bool:
    return place.root.resolve() == place.main.resolve()


def main_checkout_only(place: Place, command: str, then: str) -> None:
    if not in_main_checkout(place):
        raise TrelloError(
            f"{command} runs only in the main checkout, not in a worktree; {then}"
        )


def refuse_stale_checkout(place: Place, configured_base: str) -> None:
    """`check` runs only in the main checkout, with an add-on at least as new as the base branch's."""
    main_checkout_only(place, "check", f"start the coordinator in {place.main}")
    root, folder = place.root.resolve(), add_on_folder()
    if not folder.is_relative_to(root):
        return
    where = folder.relative_to(root).as_posix()
    base = base_branch(root, configured_base)
    if not base:
        raise TrelloError(
            "Cannot tell whether this add-on is old: name the base branch as base in trello.json"
        )
    fetched = git(root, "fetch", "--quiet", "origin", base, timeout=SECONDS)
    if fetched.returncode:
        raise TrelloError(
            f"Cannot fetch origin/{base} to compare {where}: {fetched.stderr.strip()}"
        )
    newest = git(root, "log", "-1", "--format=%H", "FETCH_HEAD", "--", where)
    commit = newest.stdout.strip()
    if not commit or git(root, "merge-base", "--is-ancestor", commit, "HEAD").returncode == 0:
        return
    trees = [
        git(root, "rev-parse", f"{ref}:{where}").stdout.strip()
        for ref in ("HEAD", "FETCH_HEAD")
    ]
    if trees[0] and trees[0] == trees[1]:
        return
    raise TrelloError(
        f"{where} in this checkout is older than on origin/{base}; "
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


def known_time(value: str) -> datetime | None:
    try:
        return parse_time(value)
    except ValueError:
        return None


def with_owners(issues: list[Json], handover: str, cards: set[str]) -> list[Json]:
    """Each issue with the open card that handover.md names for it, and whether that card opens again."""
    found: list[Json] = []
    for issue in objs(issues):
        name = text(issue.get("id"))
        starts = re.compile(rf"[\s>*-]*{re.escape(name)}(?![\w-])")
        line = next((row for row in handover.splitlines() if name and starts.match(row)), "")
        card = OWNER_CARD.search(line)
        owner = card.group(1) if card and card.group(1) in cards else ""
        found_seen = SEEN.search(line)
        seen = known_time(found_seen.group(1)) if found_seen else None
        last = known_time(text(issue.get("lastSeen")))
        waiting = issue.get("cameBack") is True or bool(RESOLVED.search(line))
        newer = seen is None or (last is not None and last > seen)
        found.append({**issue, "owner": owner, "reopen": bool(owner) and waiting and newer})
    return found


def health_report(
    config: Config,
    snapshot: Snapshot,
    now: datetime,
    root: Path,
    open_items: Callable[[str], list[str]],
    token: str,
    handover: str,
) -> Obj:
    """Merged cards left in Doing, the tracker's unresolved issues and what was not read; healthy only when none is left, each read worked and nothing is unresolved."""
    not_checked: list[Json] = []
    unread = False
    try:
        merged = merged_in_doing(
            config, snapshot, now, lambda: merged_pulls(root), open_items
        )
    except (TrelloError, OSError, ValueError, subprocess.TimeoutExpired) as error:
        merged, unread = list[Obj](), True
        not_checked.append(f"Merged cards in Doing: {error}")
    errors: list[Json] = []
    unresolved = 0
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
        except (TrelloError, OSError, ValueError, http.client.HTTPException) as error:
            unread = True
            not_checked.append(f"Error tracker: {error}")
        else:
            unresolved = count
            name = f"{tracker['organization']}/{tracker['project']}"
            cards = {n for card in snapshot.cards if (n := card_number(card))}
            owned = with_owners(issues, handover, cards)
            unowned = count - sum(1 for row in objs(owned) if row.get("owner"))
            errors.append(
                {"project": name, "unresolved": count, "unowned": unowned, "issues": owned}
            )
    if key_gaps := missing_key_files(root, config.key_files):
        unread = True
        not_checked.extend(key_gaps)
    quiet = not merged and not unread and unresolved == 0
    return {
        "mergedInDoing": list[Json](merged),
        "unresolvedErrors": errors,
        "notChecked": not_checked,
        "healthy": quiet,
    }
