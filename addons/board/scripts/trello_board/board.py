import re
import urllib.parse
from collections.abc import Callable, Collection
from dataclasses import asdict, dataclass, replace
from datetime import datetime, timedelta
from email.utils import parsedate_to_datetime

from .api import Client, TrelloError, redact
from .config import BULLET_BREAK, LINK, PARAGRAPH_BREAK, Config
from .shapes import Json, Obj, obj, objs, parse_time, stamp, text

CARD_FIELDS = (
    "idList,name,due,dueComplete,idLabels,idMembers,shortLink,dateLastActivity"
)
ALL_CARD_FIELDS = "name,desc,shortLink,closed,dateLastActivity"
RECENT_ARCHIVE = timedelta(days=30)
CARD_NUMBER = re.compile(r"^\s*#(\d+)")
WORD = re.compile(r"[^\W_]+")
QUESTION_SENTENCE = re.compile(r"(?:[^.!?]|\.(?=\S))+\?")
HEADING_LINE = re.compile(r"^\s*#{1,6}(?:\s|$)")
MD_LINK = re.compile(
    r"""\[([^\]\n]*)\]\((https?://(?:[^\s()]|\([^\s()]*\))+)(?:\s+(?:"[^"\n]*"|'[^'\n]*'))?\)"""
)
TRAILING_PUNCT = ".,;:?\"'`]"
STRIP_TRAILING = TRAILING_PUNCT + "!)*~_"
OPEN_BEFORE = "([{<\"'*~_"
STOP_WORDS = frozenset(
    {
        "a",
        "an",
        "and",
        "are",
        "as",
        "at",
        "be",
        "by",
        "for",
        "from",
        "has",
        "in",
        "is",
        "it",
        "of",
        "on",
        "or",
        "that",
        "the",
        "to",
        "with",
    }
)
PAGE = 1000
# This machine's clock and Trello's differ; events are merged by id, so reading some twice is free.
SINCE_OVERLAP = timedelta(minutes=10)
TAG = re.compile(r"(?<![\w@])@(\w+)")
QUESTION = re.compile(
    r"\?|\b(please|reply|can you|could you|let me know)\b", re.IGNORECASE
)
CLOSING = (
    "**IF YOU NEED ANY CHANGES, PLEASE SEND SCREENSHOTS"
    " AND PUT ALL OF YOUR ISSUES IN ONE COMMENT.**"
)


def asks(text: str) -> bool:
    return bool(QUESTION.search(strip_links(text.replace(CLOSING, ""))))


def tags_in(value: str) -> list[str]:
    return TAG.findall(strip_links(value))


@dataclass(frozen=True)
class Event:
    id: str
    card: str
    kind: str
    date: str
    author: str
    text: str


@dataclass
class Snapshot:
    cards: list[Obj]
    lists: dict[str, str]
    labels: dict[str, str]
    members: dict[str, str]
    threads: dict[str, list[Event]]
    moves: dict[str, str]
    # Trello's time when the actions were asked for, and the newest comment among them.
    server_time: datetime | None
    newest_comment: datetime | None


def questions_in(
    events: list[Event], members: frozenset[str], also: Collection[str] = ()
) -> list[tuple[int, Event, str]]:
    found: list[tuple[int, Event, str]] = []
    for index, event in enumerate(events):
        if event.kind != "comment":
            continue
        if not asks(event.text) and event.id not in also:
            continue
        asked = {name.lower() for name in tags_in(event.text)} & members
        for person in sorted(asked - {event.author.lower()}):
            replied = any(
                e.kind == "comment" and e.author.lower() == person
                for e in events[index + 1 :]
            )
            if not replied:
                found.append((index, event, person))
    return found


def fetch_cards(client: Client, board: str) -> list[Obj]:
    return objs(
        client.request("GET", f"/boards/{board}/cards/open", {"fields": CARD_FIELDS})
    )


def fetch_all_cards(client: Client, board: str, fields: str = ALL_CARD_FIELDS) -> list[Obj]:
    return objs(client.request("GET", f"/boards/{board}/cards/all", {"fields": fields}))


def comment_rows(actions: list[Obj], members: dict[str, str]) -> list[Json]:
    ordered = sorted(actions, key=lambda a: parse_time(text(a.get("date"))))
    rows: list[Json] = []
    for action in ordered:
        who = text(action.get("idMemberCreator"))
        data = obj(action.get("data"))
        rows.append(
            {
                "id": text(action.get("id")),
                "author": members.get(who, who),
                "date": text(action.get("date")),
                "text": text(data.get("text")),
            }
        )
    return rows


def card_detail(client: Client, board_id: str, card_id: str) -> Obj:
    detail = obj(
        client.request(
            "GET",
            f"/cards/{card_id}",
            {"fields": "name,desc,due,idList,idLabels,idMembers"},
        )
    )
    lists = fetch_names(client, board_id, "lists", "name")
    labels = fetch_names(client, board_id, "labels", "name")
    members = fetch_names(client, board_id, "members", "username")
    actions = paged(client, f"/cards/{card_id}/actions", {"filter": "commentCard"})
    files = objs(
        client.request(
            "GET", f"/cards/{card_id}/attachments", {"fields": "id,name,url,date"}
        )
    )
    ids = detail.get("idLabels")
    who = detail.get("idMembers")
    return {
        "name": text(detail.get("name")),
        "list": lists.get(text(detail.get("idList")), ""),
        "labels": [labels.get(text(i), "") for i in ids]
        if isinstance(ids, list)
        else [],
        "members": [members.get(text(i), "") for i in who]
        if isinstance(who, list)
        else [],
        "checklists": [
            {
                "name": text(found.get("name")),
                "items": [
                    {"name": text(item.get("name")), "state": text(item.get("state"))}
                    for item in objs(found.get("checkItems"))
                ],
            }
            for found in objs(client.request("GET", f"/cards/{card_id}/checklists"))
        ],
        "due": detail.get("due"),
        "description": text(detail.get("desc")),
        "comments": comment_rows(actions, members),
        "attachments": [
            {key: f.get(key) for key in ("id", "name", "url", "date")} for f in files
        ],
    }


def card_number(card: Obj) -> str:
    found = CARD_NUMBER.match(text(card.get("name")))
    return found.group(1) if found else ""


def card_numbers(cards: list[Obj]) -> set[int]:
    return {int(n) for card in cards if (n := card_number(card))}


def ambiguous_numbers(cards: list[Obj]) -> frozenset[str]:
    counts: dict[str, int] = {}
    for card in cards:
        if number := card_number(card):
            counts[number] = counts.get(number, 0) + 1
    return frozenset(number for number, count in counts.items() if count > 1)


def card_ref(card: Obj, ambiguous: frozenset[str]) -> tuple[str, str]:
    number = card_number(card)
    if number and number not in ambiguous:
        return number, f"#{number}"
    short = text(card.get("shortLink"))
    return short, short


def strip_links(value: str) -> str:
    without_md = MD_LINK.sub(r"\1", value)
    return LINK.sub(
        lambda found: found.group(0)[len(found.group(0).rstrip(STRIP_TRAILING)) :],
        without_md,
    )


def normalize_url(raw: str) -> str:
    try:
        parts = urllib.parse.urlsplit(raw)
    except ValueError:
        return ""
    path = parts.path.rstrip("/")
    if not parts.netloc or not (path or parts.query):
        return ""
    parts_out: tuple[str, str, str, str, str] = (
        parts.scheme.lower(),
        parts.netloc.lower(),
        path,
        parts.query,
        parts.fragment,
    )
    return urllib.parse.urlunsplit(parts_out)


def _pop_emphasis(stack: list[int], length: int) -> int:
    while length and stack:
        take = min(length, stack[-1])
        stack[-1] -= take
        length -= take
        if not stack[-1]:
            stack.pop()
    return length


def open_emphasis(prefix: str, char: str) -> int:
    line = prefix.rsplit("\n", 1)[-1]
    stack: list[int] = []
    pos, size = 0, len(line)
    while pos < size:
        if line[pos] != char:
            pos += 1
            continue
        start = pos
        while pos < size and line[pos] == char:
            pos += 1
        before = line[start - 1] if start > 0 else ""
        if before == "\\":
            continue
        after = line[pos] if pos < size else "h"
        left = not after.isspace() and (char != "_" or not before.isalnum())
        right = (
            bool(before)
            and not before.isspace()
            and (char != "_" or not after.isalnum())
        )
        length = pos - start
        if right and stack and (not left or stack[-1] == length):
            if (rest := _pop_emphasis(stack, length)) and left:
                stack.append(rest)
        elif left and (not right or before in OPEN_BEFORE):
            stack.append(length)
    return sum(stack)


def trim_bare_url(prefix: str, raw: str) -> str:
    opened = {char: open_emphasis(prefix, char) for char in "*~_"}
    while raw:
        last = raw[-1]
        if last in TRAILING_PUNCT:
            raw = raw[:-1]
            continue
        if last == ")" and raw.count(")") > raw.count("("):
            raw = raw[:-1]
            continue
        if last in opened and opened[last] > 0:
            opened[last] -= 1
            raw = raw[:-1]
            continue
        break
    return raw


def source_links(*pieces: str) -> set[str]:
    found: set[str] = set()
    for piece in pieces:
        for match in MD_LINK.finditer(piece):
            if normalized := normalize_url(match.group(2)):
                found.add(normalized)
        plain = MD_LINK.sub("x", piece)
        for match in LINK.finditer(plain):
            if normalized := normalize_url(
                trim_bare_url(plain[: match.start()], match.group(0))
            ):
                found.add(normalized)
    return found


def title_words(title: str) -> frozenset[str]:
    plain = strip_links(CARD_NUMBER.sub("", title))
    tokens = WORD.findall(plain.casefold())
    kept = frozenset(word for word in tokens if word not in STOP_WORDS)
    return kept or frozenset(tokens)


def same_title(first: frozenset[str], second: frozenset[str]) -> bool:
    if not first or not second:
        return False
    if first == second:
        return True
    shared = len(first & second)
    return shared >= 2 and shared * 5 >= 3 * len(first | second)


def is_duplicate_candidate(card: Obj, now: datetime) -> bool:
    if not card.get("closed"):
        return True
    active = text(card.get("dateLastActivity"))
    if not active:
        return False
    try:
        return now - parse_time(active) <= RECENT_ARCHIVE
    except ValueError:
        return False


def find_card(cards: list[Obj], ref: str) -> Obj | None:
    wanted = ref.strip().removeprefix("#")
    if not wanted:
        return None
    found = [
        card
        for card in cards
        if wanted in (text(card.get("shortLink")), card_number(card))
    ]
    if len(found) > 1:
        links = " and ".join(text(card.get("shortLink")) for card in found)
        raise TrelloError(f"Card {ref} matches two cards: {links}; use a shortLink")
    return found[0] if found else None


def resolve_ignored(cards: list[Obj], refs: list[str]) -> frozenset[str]:
    ignored: set[str] = set()
    for ref in refs:
        if (found := find_card(cards, ref)) is not None:
            ignored.add(text(found.get("id")))
    return frozenset(ignored)


def find_duplicate(
    candidates: list[Obj],
    title: str,
    details: str,
    ignored_ids: frozenset[str],
) -> Obj | None:
    wanted_words = title_words(title)
    wanted_links = source_links(title, details)
    for card in sorted(candidates, key=lambda item: bool(item.get("closed"))):
        if text(card.get("id")) in ignored_ids:
            continue
        name, desc = text(card.get("name")), text(card.get("desc"))
        if (wanted_links and wanted_links & source_links(name, desc)) or same_title(
            wanted_words, title_words(name)
        ):
            return card
    return None


def split_headings(block: str) -> list[str]:
    segments: list[str] = []
    current: list[str] = []
    for line in block.splitlines():
        if HEADING_LINE.match(line):
            if current:
                segments.append("\n".join(current))
                current = []
            segments.append(line)
        else:
            current.append(line)
    if current:
        segments.append("\n".join(current))
    return segments


def question_sentences(details: str) -> list[str]:
    found: list[str] = []
    for block in PARAGRAPH_BREAK.split(strip_links(details)):
        for segment in split_headings(block):
            for item in BULLET_BREAK.split("\n" + segment):
                collapsed = " ".join(item.split())
                found.extend(QUESTION_SENTENCE.findall(collapsed))
    return found


def description_questions(
    sentences: list[str], members: Collection[str], own: str
) -> list[str]:
    others = sorted(
        {name.lower() for name in members if name and name.lower() != own.lower()}
    )
    return [
        name
        for name in others
        if any(
            re.search(rf"(?<!\w)@?{re.escape(name)}(?!\w)", sentence, re.IGNORECASE)
            for sentence in sentences
        )
    ]


def fetch_names(client: Client, board: str, kind: str, name: str) -> dict[str, str]:
    rows = objs(client.request("GET", f"/boards/{board}/{kind}", {"fields": name}))
    return {text(row.get("id")): text(row.get(name)) for row in rows}


def paged(
    client: Client, path: str, params: dict[str, str], dated: list[str] | None = None
) -> list[Obj]:
    """Every page, newest first; `dated` takes the Date of the first page's answer."""
    found: list[Obj] = []
    before = ""
    while True:
        query = {**params, "limit": str(PAGE)}
        if before:
            query["before"] = before
        page = objs(client.request("GET", path, query))
        if dated is not None and not before:
            dated.append(client.answered)
        found += page
        if len(page) < PAGE:
            return found
        last = text(page[-1].get("id"))
        if not last or last == before:
            raise TrelloError("Trello paging did not advance")
        before = last


def board_actions(
    client: Client, board: str, since: str, dated: list[str] | None = None
) -> list[Obj]:
    params = {"filter": "all"}
    if since:
        params["since"] = stamp(parse_time(since) - SINCE_OVERLAP)
    return paged(client, f"/boards/{board}/actions", params, dated)


def edited_comments(client: Client, cards: list[Obj], since: str) -> list[Obj]:
    if not since:
        return []
    found: list[Obj] = []
    floor = parse_time(since) - SINCE_OVERLAP
    for card in cards:
        active = text(card.get("dateLastActivity"))
        if not active or parse_time(active) <= floor:
            continue
        path = f"/cards/{text(card.get('id'))}/actions"
        for action in paged(client, path, {"filter": "commentCard"}):
            edited = text(obj(action.get("data")).get("dateLastEdited"))
            if edited and parse_time(edited) > floor:
                found.append(action)
    return found


def updated(data: Obj) -> tuple[str, str]:
    if "desc" in obj(data.get("old")):
        return "desc", ""
    if "listAfter" in data:
        return "move", text(obj(data["listAfter"]).get("name"))
    return "", ""


def describe(kind: str, data: Obj) -> tuple[str, str]:
    match kind:
        case "commentCard":
            return "comment", text(data.get("text"))
        case (
            "createCard"
            | "copyCard"
            | "convertToCardFromCheckItem"
            | "moveCardToBoard"
            | "emailCard"
        ):
            return "created", ""
        case "addAttachmentToCard":
            return "image", text(obj(data.get("attachment")).get("name"))
        case "updateCard":
            return updated(data)
    return "", ""


def to_event(
    action: Obj, members: dict[str, str], own: str, posted: Collection[str] = ()
) -> Event | None:
    data = obj(action.get("data"))
    card = text(obj(data.get("card")).get("id"))
    kind, body = describe(text(action.get("type")), data)
    if not card or not kind:
        return None
    # An upload of ours is logged by the id of its attachment, not of its action.
    if kind == "image" and text(obj(data.get("attachment")).get("id")) in posted:
        return None
    creator = text(action.get("idMemberCreator"))
    mine = members.get(creator, creator).lower() == own.lower()
    # Our own reply keeps its place; a comment typed by hand counts from its edit.
    ours = mine and text(action.get("id")) in posted
    edited = text(data.get("dateLastEdited")) if kind == "comment" and not ours else ""
    return Event(
        text(action.get("id")),
        card,
        kind,
        edited or text(action.get("date")),
        members.get(creator, creator),
        body,
    )


def event_from(row: Obj) -> Event:
    return Event(
        text(row.get("id")),
        text(row.get("card")),
        text(row.get("kind")),
        text(row.get("date")),
        text(row.get("author")),
        text(row.get("text")),
    )


def threads_from(saved: Json) -> dict[str, list[Event]]:
    return {
        card: [event_from(row) for row in objs(rows)]
        for card, rows in obj(saved).items()
    }


def threads_to(threads: dict[str, list[Event]]) -> Obj:
    return {
        card: [dict(asdict(event)) for event in events]
        for card, events in threads.items()
    }


def unread_by(
    earlier: list[Event], reply: Event, reads: dict[str, str], ours: Callable[[Event], bool]
) -> list[Event]:
    """The comments before our reply that came after the read which it answers."""
    if not (read := reads.get(reply.id)):
        return []
    return [
        e
        for e in earlier
        if e.kind == "comment" and not ours(e) and parse_time(e.date) > parse_time(read)
    ]


def merge_threads(
    saved: dict[str, list[Event]],
    fresh: list[Event],
    own: str,
    posted: set[str],
    members: frozenset[str],
    reads: dict[str, str] | None = None,
) -> dict[str, list[Event]]:
    def ours(event: Event) -> bool:
        return (
            event.kind == "comment"
            and event.author.lower() == own.lower()
            and event.id in posted
        )

    def kept(event: Event) -> bool:
        if event.kind == "comment" or event.author.lower() != own.lower():
            return True
        return event.kind in ("move", "created", "image", "desc") and event.id not in posted

    reads = reads or {}
    by_card: dict[str, dict[str, Event]] = {}
    for event in [e for events in saved.values() for e in events] + fresh:
        if kept(event):
            by_card.setdefault(event.card, {})[event.id] = event
    merged: dict[str, list[Event]] = {}
    for card, found in by_card.items():
        ordered = sorted(found.values(), key=lambda e: parse_time(e.date))
        last = max((i for i, e in enumerate(ordered) if ours(e)), default=0)
        tagged = questions_in(ordered, members, posted)
        oldest = min((i for i, _, _ in tagged), default=last)
        start = min(last, oldest)
        unread = unread_by(ordered[:start], ordered[last], reads, ours)
        merged[card] = unread + ordered[start:]
    return merged


def merge_moves(saved: Json, fresh: list[Event]) -> dict[str, str]:
    moves = {card: text(date) for card, date in obj(saved).items()}
    for event in fresh:
        known = moves.get(event.card)
        if event.kind == "move" and (
            known is None or parse_time(event.date) > parse_time(known)
        ):
            moves[event.card] = event.date
    return moves


def deleted_comments(client: Client, actions: list[Obj], events: list[Event]) -> set[str]:
    """Comments that left a card where one was deleted, told by all the comments it holds now."""
    touched = {
        text(obj(obj(action.get("data")).get("card")).get("id"))
        for action in actions
        if text(action.get("type")) == "deleteComment"
    }
    known: dict[str, set[str]] = {}
    for event in events:
        if event.kind == "comment" and event.card in touched:
            known.setdefault(event.card, set()).add(event.id)
    gone: set[str] = set()
    for card, idents in known.items():
        rows = paged(client, f"/cards/{card}/actions", {"filter": "commentCard"})
        gone |= idents - {text(row.get("id")) for row in rows}
    return gone


def own_change(rows: list[Obj], own: str, after: str, seen: Collection[str]) -> str:
    """Our move to a list, or without a list our new card: the oldest that was not seen."""
    kind = "updateCard" if after else "createCard"
    for row in reversed(rows):
        ident = text(row.get("id"))
        if ident in seen or text(row.get("type")) != kind:
            continue
        # A card that was just made has one such action, so only a move asks who made it.
        moved = text(obj(obj(row.get("data")).get("listAfter")).get("id"))
        if not after or (moved == after and text(row.get("idMemberCreator")) == own):
            return ident
    return ""


def server_time(header: str) -> datetime | None:
    """The time in a Date header, or none when the header cannot be read."""
    try:
        moment = parsedate_to_datetime(header)
    except (TypeError, ValueError):
        return None
    return moment if moment.tzinfo else None


def fetch(
    client: Client,
    config: Config,
    own: str,
    posted_now: Callable[[], set[str]],
    saved: Obj,
    reads_now: Callable[[], dict[str, str]],
) -> Snapshot:
    board = config.board
    members = fetch_names(client, board, "members", "username")
    cards = fetch_cards(client, board)
    lists = fetch_names(client, board, "lists", "name")
    labels = fetch_names(client, board, "labels", "name")
    since = text(saved.get("checkedAt"))
    asked = client.answered
    dated: list[str] = []
    listed = board_actions(client, board, since, dated)
    actions = [*listed, *edited_comments(client, cards, since)]
    # Only what one answer showed: later pages and card reads can hold edits made after a
    # comment that none of them lists.
    said = [
        parse_time(text(obj(a.get("data")).get("dateLastEdited")) or text(a.get("date")))
        for a in listed[:PAGE]
        if text(a.get("type")) == "commentCard"
    ]
    # Asked after the actions were read, so that each comment among them can be known as ours.
    posted = posted_now()
    fresh = [
        replace(e, text=redact(e.text, client.secrets))
        for a in actions
        if (e := to_event(a, members, own, posted))
    ]
    open_ids = {text(card.get("id")) for card in cards}
    people = frozenset(name.lower() for name in members.values())
    kept = threads_from(saved.get("threads"))
    events = [e for found in kept.values() for e in found] + fresh
    gone = deleted_comments(client, actions, [e for e in events if e.card in open_ids])
    threads = merge_threads(
        {card: [e for e in found if e.id not in gone] for card, found in kept.items()},
        [e for e in fresh if e.id not in gone],
        own,
        posted,
        people,
        reads_now(),
    )
    newest = max(said, default=None)
    answered = server_time(dated[0])
    if newest and answered:
        newest = min(newest, answered)
    return Snapshot(
        cards,
        lists,
        labels,
        members,
        {card: events for card, events in threads.items() if not cards or card in open_ids},
        merge_moves(saved.get("moves"), fresh),
        server_time(asked),
        newest,
    )
