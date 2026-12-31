import re
from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import UTC, datetime, timedelta, tzinfo

from .board import CARD_NUMBER as NUMBER
from .board import TAG, Event, Snapshot, asks, questions_in, tags_in
from .config import Config
from .shapes import Obj, obj, parse_time, stamp, text

REAL_CASE = "Waiting for real case"
OPEN_WORK = frozenset({"todo", "doing", "urgent"})
TRELLO_ID = re.compile(r"[0-9a-f]{24}")
TOUCHES = frozenset({"comment", "move", "created"})
WORKING = r"\b(?:I(?: am|['’]m) (?:fixing|building|changing)|I will fix|being built|waits for the #\d+ fix)\b"
INTENT = (
    r"\bI(?: am|['’]m) (?:fixing|building|changing|adding|checking|making|watching|writing|looking"
    r"|testing|updating|sending|posting|going to)\b"
    r"|\bI (?:check|post|make|fix|send|add|update|tell|share|reply|look|watch|test)\b"
    r"|\bbeing (?:built|fixed)\b"
)
PROMISE = re.compile(
    rf"\bI will\b|\bI['’]ll\b|\bNext:|{WORKING}|{INTENT}", re.IGNORECASE
)
CONDITION = re.compile(
    r"\b(?:when|once|after|until|before|if)\b[^.!?\n]*|[^.!?\n,;]*\?",
    re.IGNORECASE,
)
FINISHED = re.compile(
    r"\b(?:(?:is|are) (?:now |already )?(?:live|done)|went live)\b", re.IGNORECASE
)
OPEN_PR = (
    r"\b(?:in|waits? for|waiting for) (?:an? |the )?(?:open )?(?:PR|pull request)\b"
)
WAITS = re.compile(rf"next release|not built yet|{WORKING}|{OPEN_PR}", re.IGNORECASE)
WAITS_IN_DOING = re.compile(OPEN_PR, re.IGNORECASE)
LIVE = re.compile(r"\b(?:(?:is|are) (?:now |already )?live|went live)\b", re.IGNORECASE)
ACK_WORD = r"(?:ok(?:ay)?|thanks?(?: you)?|works?|done)"
ACK = re.compile(rf"{ACK_WORD}(?:[\s,.!]+{ACK_WORD})*[\s,.!]*", re.IGNORECASE)
SPECIAL_TAGS = frozenset({"card", "board"})
EXCERPT = 120

type Item = Obj


@dataclass(frozen=True)
class Context:
    config: Config
    snapshot: Snapshot
    posted: set[str]
    own: str
    now: datetime
    first_check: datetime
    zones: Obj
    # The time of the read that each of our replies answers.
    reads: dict[str, str] = field(default_factory=dict[str, str])


def due_zone(zones: Obj, card_id: str, due: datetime) -> tuple[tzinfo, str]:
    """The zone that the due date was given in, or UTC, with its name."""
    saved = obj(zones.get(card_id))
    offset = text(saved.get("zone"))
    if offset and parse_time(text(saved.get("due"))) == due:
        zone = datetime.fromisoformat(f"2000-01-01T00:00{offset}").tzinfo
        if zone:
            return zone, f"UTC{offset}"
    return UTC, "UTC"


@dataclass(frozen=True)
class View:
    card: Obj
    ref: str
    name: str
    list: str
    role: str
    labels: frozenset[str]
    last_ours: Event | None
    after: tuple[Event, ...]
    questions: tuple[tuple[Event, str], ...]
    owed: frozenset[str]


def clean(value: str) -> str:
    return " ".join(value.split())[:EXCERPT]


def plain(body: str) -> str:
    return CONDITION.sub(lambda found: " " * len(found.group()), body)


def says(pattern: re.Pattern[str], body: str) -> bool:
    return pattern.search(plain(body)) is not None


def after_finished(body: str) -> str:
    hidden = plain(body)
    ends = [found.end() for found in FINISHED.finditer(hidden)]
    return hidden[ends[-1] :] if ends else hidden


def is_own(ctx: Context, event: Event) -> bool:
    return event.author.lower() == ctx.own.lower()


def hours_since(now: datetime, date: str) -> float:
    return (now - parse_time(date)).total_seconds() / 3600


def event_excerpt(event: Event) -> str:
    match event.kind:
        case "image":
            return clean(f"[image] {event.text}")
        case "desc":
            return "[description edited]"
        case "move":
            return clean(f"[moved to {event.text}]")
        case "created":
            return "[made the card]"
    return clean(event.text)


def item(view: View, at: str, author: str, excerpt: str) -> Item:
    card = text(view.card.get("shortLink"))
    return {
        "card": view.ref,
        "name": view.name,
        "list": view.list,
        "url": f"https://trello.com/c/{card}",
        "at": at,
        "author": author,
        "excerpt": excerpt,
    }


def from_event(view: View, event: Event) -> Item:
    return item(view, event.date, event.author, event_excerpt(event))


def fresh(ctx: Context, view: View) -> list[Event]:
    """Each event after our last comment, so that no later one hides it; past the Done grace window, only comments newer than the move to Done that their author has not closed with thanks."""
    if view.role != "done":
        return list(view.after)
    moved = ctx.snapshot.moves.get(text(view.card.get("id")))
    if moved is not None and hours_since(ctx.now, moved) <= ctx.config.done_grace_hours:
        return list(view.after)
    late: list[Event] = []
    for event in view.after:
        if event.kind != "comment" or (moved and parse_time(event.date) <= parse_time(moved)):
            continue
        if thanks(event):
            late = [kept for kept in late if kept.author != event.author]
        else:
            late.append(event)
    return late


def may_request(ctx: Context, event: Event) -> bool:
    allowed = ctx.config.allowed
    if allowed is None:
        allowed = frozenset(name.lower() for name in ctx.snapshot.members.values())
    return event.author.lower() in allowed


def thanks(event: Event) -> bool:
    return ACK.fullmatch(TAG.sub("", event.text).strip()) is not None


def requests(ctx: Context, view: View) -> list[Item]:
    return [
        from_event(view, event)
        for event in fresh(ctx, view)
        if not is_own(ctx, event)
        and may_request(ctx, event)
        and not (view.role == "done" and event.kind == "comment" and thanks(event))
    ]


def information(ctx: Context, view: View) -> list[Item]:
    return [
        from_event(view, event)
        for event in fresh(ctx, view)
        if not is_own(ctx, event) and not may_request(ctx, event)
    ]


def owner(ctx: Context, view: View) -> list[Item]:
    return [
        from_event(view, event)
        for event in view.after
        if is_own(ctx, event) and parse_time(event.date) > ctx.first_check
    ]


def promise_due(ctx: Context, view: View) -> datetime | None:
    ours = view.last_ours
    if not ours or view.role == "done" or not PROMISE.search(after_finished(ours.text)):
        return None
    return parse_time(ours.date) + timedelta(hours=ctx.config.promise_hours)


def promises(ctx: Context, view: View) -> list[Item]:
    due = promise_due(ctx, view)
    if due is None or view.last_ours is None or ctx.now <= due:
        return []
    return [from_event(view, view.last_ours)]


def label_people(ctx: Context, view: View) -> set[str]:
    return {
        person.lower()
        for person, label in ctx.config.needs.items()
        if label in view.labels
    }


def answered(view: View, person: str) -> bool:
    asked = view.last_ours
    return any(
        event.kind == "comment"
        and event.author.lower() == person
        # A request from before our question is listed beside it and answers nothing.
        and (asked is None or parse_time(event.date) >= parse_time(asked.date))
        for event in view.after
    )


def our_questions(ctx: Context, view: View) -> list[tuple[Event, str]]:
    found = [(e, person) for e, person in view.questions if e.id in ctx.posted]
    ours = view.last_ours
    if ours and asks(ours.text):
        found += [
            (ours, person)
            for person in label_people(ctx, view)
            if not answered(view, person)
        ]
    return found


def oldest_unanswered(ctx: Context, view: View) -> Event | None:
    if view.role == "done":
        return None
    testers = label_people(ctx, view) if view.role == "testing" else set()
    newest: dict[str, Event] = {}
    for event, person in our_questions(ctx, view):
        known = newest.get(person)
        if person not in testers and (
            known is None or parse_time(event.date) > parse_time(known.date)
        ):
            newest[person] = event
    return min(newest.values(), key=lambda e: parse_time(e.date)) if newest else None


def silent(ctx: Context, view: View) -> list[Item]:
    oldest = oldest_unanswered(ctx, view)
    if oldest is None or hours_since(ctx.now, oldest.date) < ctx.config.chase_hours:
        return []
    return [from_event(view, oldest)]


def buried(ctx: Context, view: View) -> list[Item]:
    ours = view.last_ours
    if not ours or view.role == "done":
        return []
    tagged = {name.lower() for name in tags_in(ours.text)}
    testers = label_people(ctx, view) if view.role == "testing" else set()
    hidden: dict[str, Event] = {}
    for event, person in our_questions(ctx, view):
        if event.id != ours.id and person not in tagged | testers:
            hidden.setdefault(person, event)
    return [
        item(view, event.date, person, clean(event.text))
        for person, event in hidden.items()
    ]


def bad_tags(ctx: Context, view: View) -> list[Item]:
    ours = view.last_ours
    if not ours:
        return []
    known = {name.lower() for name in ctx.snapshot.members.values()} | SPECIAL_TAGS
    return [
        item(view, ours.date, ours.author, f"@{name}")
        for name in dict.fromkeys(tags_in(ours.text))
        if name.lower() not in known
    ]


def label_gap(ctx: Context, view: View, person: str, label: str) -> str:
    has = label in view.labels
    asked = person.lower() in {name for _, name in view.questions}
    asked = asked or (view.role == "testing" and person.lower() in view.owed)
    asked = asked and view.role != "done"
    if has and not asked:
        return f"{label} is set with no open question to @{person}"
    if asked and not has:
        return f"open question to @{person} without the {label} label"
    return ""


def labels(ctx: Context, view: View) -> list[Item]:
    at = (
        view.last_ours.date
        if view.last_ours
        else text(view.card.get("dateLastActivity"))
    )
    gaps = [
        (person, label_gap(ctx, view, person, label))
        for person, label in ctx.config.needs.items()
    ]
    return [item(view, at, person, gap) for person, gap in gaps if gap]


def waits_on_us(ctx: Context, view: View) -> list[Item]:
    ours = view.last_ours
    pattern = {"testing": WAITS, "doing": WAITS_IN_DOING}.get(view.role)
    if not ours or pattern is None:
        return []
    body = plain(ours.text)
    ends = [found.end() for found in LIVE.finditer(body)]
    if pattern.search(body[ends[-1] if ends else 0 :]):
        return [from_event(view, ours)]
    return []


def duplicate_ids(cards: list[Obj]) -> set[str]:
    by_number: dict[str, list[Obj]] = {}
    for card in cards:
        if found := NUMBER.match(text(card.get("name"))):
            by_number.setdefault(found.group(1), []).append(card)
    ids = (text(card.get("id")) for same in by_number.values() for card in same)
    older = {
        min((text(card.get("id")) for card in same), key=lambda i: (len(i), i))
        for same in by_number.values()
    }
    return set(ids) - older


def test_queue(ctx: Context, view: View) -> list[Item]:
    if view.role != "testing":
        return []
    since = ctx.snapshot.moves.get(text(view.card.get("id")))
    at = since or text(view.card.get("dateLastActivity"))
    return [item(view, at, person, "") for person in sorted(label_people(ctx, view))]


def queues(items: list[Item]) -> list[Item]:
    by_person: dict[str, list[Item]] = {}
    for found in items:
        by_person.setdefault(text(found["author"]), []).append(found)
    result: list[Item] = []
    for rows in by_person.values():
        oldest = min(rows, key=lambda row: parse_time(text(row["at"])))
        summary = f"{len(rows)} cards in testing, oldest is #{oldest['card']}"
        result.append({**oldest, "excerpt": summary})
    return result


def client_duplicates(ctx: Context) -> dict[str, str]:
    """Card id → client number for each open card that is not the oldest of its client and is not marked checked."""
    pattern = ctx.config.client
    if pattern is None:
        return {}
    snapshot = ctx.snapshot
    finished = {name for role, name in ctx.config.lists.items() if role == "done"}
    by_client: dict[str, list[Obj]] = {}
    for card in snapshot.cards:
        found = pattern.search(text(card.get("name")))
        if found and snapshot.lists.get(text(card.get("idList"))) not in finished:
            by_client.setdefault(found.group(1), []).append(card)
    mark = ctx.config.checked_label
    checked = {i for i, name in snapshot.labels.items() if mark and name == mark}
    duplicates: dict[str, str] = {}
    for client, same in by_client.items():
        older = min(
            same, key=lambda card: (len(text(card.get("id"))), text(card.get("id")))
        )
        for card in same:
            labels = card.get("idLabels")
            marked = isinstance(labels, list) and any(
                text(i) in checked for i in labels
            )
            if card is not older and not marked:
                duplicates[text(card.get("id"))] = client
    return duplicates


def unnumbered(ctx: Context, view: View) -> list[Item]:
    at = text(view.card.get("dateLastActivity"))
    if not NUMBER.match(view.name):
        return [item(view, at, "", "")]
    if text(view.card.get("id")) in duplicate_ids(ctx.snapshot.cards):
        return [item(view, at, "", f"another card also has #{view.ref}")]
    if client := client_duplicates(ctx).get(text(view.card.get("id"))):
        return [item(view, at, "", f"another open card also names client {client}")]
    return []


def card_due(view: View) -> str:
    due = text(view.card.get("due"))
    if not due or view.role == "done" or view.card.get("dueComplete") is True:
        return ""
    return due


def overdue(ctx: Context, view: View) -> list[Item]:
    due = card_due(view)
    if not due or parse_time(due) >= ctx.now:
        return []
    moment = parse_time(due)
    zone, name = due_zone(ctx.zones, text(view.card.get("id")), moment)
    day = moment.astimezone(zone).date()
    days = (ctx.now.astimezone(zone).date() - day).days
    late = f"missed by {days} day{'s' if days > 1 else ''}" if days else "missed today"
    excerpt = f"due {day} ({name}), {late}; tell the owner the cause; the date stays"
    return [item(view, due, "", excerpt)]


def real_cases(ctx: Context, view: View) -> list[Item]:
    if view.role == "done" or REAL_CASE not in view.labels:
        return []
    return [item(view, text(view.card.get("dateLastActivity")), "", "")]


def last_touch(ctx: Context, view: View) -> str:
    card = text(view.card.get("id"))
    events = ctx.snapshot.threads.get(card, [])
    dates = [e.date for e in events if e.kind in TOUCHES]
    if moved := ctx.snapshot.moves.get(card):
        dates.append(moved)
    if TRELLO_ID.fullmatch(card):
        dates.append(stamp(datetime.fromtimestamp(int(card[:8], 16), UTC)))
    if not dates:
        return text(view.card.get("dateLastActivity"))
    return max(dates, key=parse_time)


def idle(ctx: Context, view: View) -> list[Item]:
    if view.role not in OPEN_WORK:
        return []
    at = last_touch(ctx, view)
    hours = hours_since(ctx.now, at)
    if hours <= ctx.config.chase_hours:
        return []
    excerpt = f"{hours:.0f} hours in {view.list} with no comment or move"
    return [item(view, at, "", excerpt)]


CHECKS: dict[str, Callable[[Context, View], list[Item]]] = {
    "requests": requests,
    "information": information,
    "owner": owner,
    "promises": promises,
    "silent": silent,
    "buried": buried,
    "badTags": bad_tags,
    "labels": labels,
    "waitsOnUs": waits_on_us,
    "testQueue": test_queue,
    "unnumbered": unnumbered,
    "overdue": overdue,
    "realCases": real_cases,
    "idle": idle,
}


def view_of(ctx: Context, card: Obj) -> View:
    snapshot = ctx.snapshot
    list_name = snapshot.lists.get(text(card.get("idList")), "")
    roles = {name: role for role, name in ctx.config.lists.items()}
    events = snapshot.threads.get(text(card.get("id")), [])
    marks = [
        i for i, e in enumerate(events) if e.kind == "comment" and e.id in ctx.posted
    ]
    last = marks[-1] if marks else -1
    late: list[Event] = []
    if last >= 0 and (read := ctx.reads.get(events[last].id)):
        late = [
            e
            for e in events[:last]
            if e.kind == "comment"
            and e.id not in ctx.posted
            and parse_time(e.date) > parse_time(read)
        ]
    name = text(card.get("name"))
    number = NUMBER.match(name)
    label_ids = card.get("idLabels")
    people = frozenset(person.lower() for person in snapshot.members.values())
    found = questions_in(events, people, ctx.posted)
    names = (
        {snapshot.labels.get(text(i), "") for i in label_ids}
        if isinstance(label_ids, list)
        else set()
    )
    return View(
        card,
        number.group(1) if number else text(card.get("shortLink")),
        name,
        list_name,
        roles.get(list_name, ""),
        frozenset(names),
        events[last] if last >= 0 else None,
        (*late, *events[last + 1 :]),
        tuple((e, p) for _, e, p in found if asks(e.text)),
        frozenset(p for _, e, p in found if e.id in ctx.posted),
    )


def build(ctx: Context) -> dict[str, list[Item]]:
    views = [view_of(ctx, card) for card in ctx.snapshot.cards]
    found = {field: [i for v in views for i in CHECKS[field](ctx, v)] for field in CHECKS}
    found["testQueue"] = queues(found["testQueue"])
    return found
