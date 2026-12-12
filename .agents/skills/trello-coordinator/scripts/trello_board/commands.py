import argparse
import json
import re
import sys
import urllib.parse
from collections.abc import Callable
from dataclasses import dataclass, replace
from pathlib import Path

from . import board, claim, health, report, state
from .api import Client, Secrets, TokenRefused, TrelloError, redact
from .config import (
    OPTIONAL_LISTS,
    REQUIRED_LISTS,
    Config,
    load_config,
    refuse_wall,
    resolve_lists,
)
from .secrets import (
    SAVED_NAMES,
    Place,
    load_secrets,
    locate,
    save_secret,
    tracker_token,
)
from .shapes import Json, Obj, obj, objs, parse_time, stamp, text

WRITE_COMMANDS = (
    "comment",
    "move",
    "label",
    "upload",
    "update",
    "detach",
    "new",
    "member",
    "tick",
    "archive",
)
IMAGE_SUFFIXES = (".png", ".jpg", ".jpeg", ".gif", ".webp")
VIDEO_SUFFIXES = (".mp4", ".webm")
PROOF_SUFFIXES = (*IMAGE_SUFFIXES, *VIDEO_SUFFIXES)
NAME_LIMIT = 256
UI_RULES = (
    "idiotProof",
    "leastLoad",
    "leastClicks",
    "visualFatigue",
    "hierarchy",
    "noClutter",
    "coverage",
    "wholePage",
    "nothingLost",
)
RULE_LINE = 20
PROOF_FORMAT = "format: references/mockups.md in the trello-coordinator skill"
CARD_LINK = re.compile(r"https?://trello\.com/c/([A-Za-z0-9]+)")


@dataclass(frozen=True)
class Session:
    client: Client
    config: Config
    place: Place
    own: str
    run_id: str = ""
    gates: Obj | None = None


def fetch_account(client: Client) -> str:
    return text(
        obj(client.request("GET", "/members/me", {"fields": "username"})).get(
            "username"
        )
    )


def resolve_card(session: Session, ref: str) -> Obj:
    wanted = ref.removeprefix("#")
    found: list[Obj] = []
    for card in board.fetch_cards(session.client, session.config.board):
        number = report.NUMBER.match(text(card.get("name")))
        if wanted == text(card.get("shortLink")) or (
            number and wanted == number.group(1)
        ):
            found.append(card)
    if len(found) > 1:
        links = " and ".join(text(card.get("shortLink")) for card in found)
        raise TrelloError(f"Card {ref} matches two cards: {links}; use a shortLink")
    if not found:
        raise TrelloError(f"Card {ref} is not on the board")
    return found[0]


def refuse_foreign_links(
    session: Session, *pieces: str, cards: list[Obj] | None = None
) -> None:
    linked = {name for piece in pieces for name in CARD_LINK.findall(piece)}
    if not linked:
        return
    if cards is None:
        cards = objs(
            session.client.request(
                "GET",
                f"/boards/{session.config.board}/cards/all",
                {"fields": "shortLink"},
            )
        )
    known = {text(card.get("shortLink")) for card in cards}
    unknown = sorted(linked - known)
    if unknown:
        raise TrelloError(f"Not a card on this board: {', '.join(unknown)}")


def log_newest_change(session: Session, card_id: str) -> None:
    if session.client.dry_run:
        return
    rows = objs(
        session.client.request(
            "GET",
            f"/cards/{card_id}/actions",
            {"filter": "createCard,updateCard:idList", "limit": "1"},
        )
    )
    if rows:
        state.log_posted(session.place.state, text(rows[0].get("id")))


def attach(
    session: Session, card_id: str, names: list[str], captions: list[str] | None = None
) -> list[Json]:
    paths = [Path(name) for name in names]
    missing = [str(path) for path in paths if not path.is_file()]
    if missing:
        raise TrelloError(f"File not found: {', '.join(missing)}")
    screens = [p.suffix.lower() in IMAGE_SUFFIXES and new_screen(p) for p in paths]
    rows: list[Json] = []
    for path, caption, screen in zip(
        paths, captions or [p.name for p in paths], screens, strict=True
    ):
        reply = obj(
            session.client.request(
                "POST",
                f"/cards/{card_id}/attachments",
                {"name": caption},
                [("file", path)],
            )
        )
        url = text(reply.get("url"))
        rows.append(
            {
                "id": text(reply.get("id")),
                "url": url,
                "markdown": f"{'' if path.suffix.lower() in VIDEO_SUFFIXES else '!'}[{path.name}]({url})",
                "newScreen": screen,
            }
        )
    return rows


def new_screen(path: Path) -> bool:
    sidecar = Path(f"{path}.json")
    if not sidecar.is_file():
        raise TrelloError(
            f"No proof file {sidecar} for {path.name}; open the picture, "
            f"then write it ({PROOF_FORMAT})"
        )
    try:
        proof = json.loads(sidecar.read_text())
    except ValueError:
        proof = None
    if not isinstance(proof, dict):
        raise TrelloError(f"Proof file {sidecar} is not a JSON object ({PROOF_FORMAT})")
    if sidecar.stat().st_mtime < path.stat().st_mtime:
        raise TrelloError(
            f"Proof file {sidecar} is older than {path.name}; "
            "open the picture again, then rewrite it"
        )
    if gaps := proof_gaps(proof):
        raise TrelloError(
            f"Proof file {sidecar} needs: {', '.join(gaps)} ({PROOF_FORMAT})"
        )
    return "notNewUi" not in proof


def proof_gaps(proof: Obj) -> list[str]:
    gaps = [key for key in ("change", "shows") if not text(proof.get(key)).strip()]
    if proof.get("showsChange") is not True:
        gaps.append("showsChange")
    if "notNewUi" in proof:
        return gaps + ([] if text(proof.get("notNewUi")).strip() else ["notNewUi"])
    rules = obj(proof.get("uiRules"))
    short = [r for r in UI_RULES if len(text(rules.get(r)).strip()) < RULE_LINE]
    return gaps + [f"uiRules.{rule}" for rule in short]


def probe(session: Session, args: argparse.Namespace) -> Obj:
    client, config = session.client, session.config
    info = obj(
        client.request("GET", f"/boards/{config.board}", {"fields": "name,shortLink"})
    )
    lists = board.fetch_names(client, config.board, "lists", "name")
    labels = board.fetch_names(client, config.board, "labels", "name")
    by_name = {name: ident for ident, name in lists.items()}
    rows: list[Json] = [
        {"role": role, "name": name, "id": by_name.get(name, "")}
        for role, name in config.lists.items()
    ]
    payload: Obj = {
        "account": session.own,
        "board": {
            "shortLink": text(info.get("shortLink")),
            "name": text(info.get("name")),
        },
        "lists": rows,
        "labels": [{"id": i, "name": n} for i, n in labels.items() if n],
    }
    if session.own.lower() != config.account.lower():
        payload["error"] = "The token belongs to another account than trello.json names"
    elif any(not obj(row).get("id") for row in rows):
        payload["error"] = "A configured list is missing on the board"
    return payload


def check(session: Session, args: argparse.Namespace) -> Obj:
    started = state.utc_now()
    directory = session.place.state
    saved = state.load_state(directory)
    posted = state.posted_ids(directory)
    snapshot = board.fetch(session.client, session.config, session.own, posted, saved)
    first = (
        text(saved.get("firstCheck")) or text(saved.get("checkedAt")) or stamp(started)
    )
    context = report.Context(
        session.config, snapshot, posted, session.own, started, parse_time(first)
    )
    result: Obj = {field: list(items) for field, items in report.build(context).items()}
    result["runId"] = session.run_id
    result |= health.health_report(
        session.config,
        snapshot,
        started,
        session.place.root,
        lambda card: [
            n for _, n, done in checklist_items(session, card) if done != "complete"
        ],
        tracker_token(session.place.main),
        session.gates,
    )
    state.save_state(
        directory,
        {
            "checkedAt": stamp(started),
            "firstCheck": first,
            "threads": board.threads_to(snapshot.threads),
            "moves": dict(snapshot.moves),
        },
    )
    return result


def comment(session: Session, args: argparse.Namespace) -> Obj:
    try:
        body = Path(args.text_file).read_text()
    except OSError as error:
        raise TrelloError(f"Cannot read {args.text_file}") from error
    for piece in (body, *(Path(name).name for name in args.image)):
        session.config.refuse_private(piece)
    refuse_wall(body)
    refuse_foreign_links(session, body)
    asked = asked_people(session, body)
    found = resolve_card(session, args.card)
    card = text(found.get("id"))
    images = attach(session, card, args.image)
    end = board.CLOSING if any(obj(row).get("newScreen") for row in images) else ""
    action_id = post_comment(session, card, body, images, end)
    labels, people = ask_people(session, found, *asked)
    return {
        "comment": action_id,
        "attachments": images,
        "addedLabels": labels,
        "addedMembers": people,
    }


def post_comment(
    session: Session, card: str, body: str, images: list[Json], end: str = ""
) -> str:
    lines = "\n\n".join(text(obj(row).get("markdown")) for row in images)
    full = "\n\n".join(part for part in (body.rstrip(), lines, end) if part)
    reply = obj(
        session.client.request(
            "POST", f"/cards/{card}/actions/comments", {"text": full}
        )
    )
    action_id = text(reply.get("id"))
    if action_id:
        state.log_posted(session.place.state, action_id)
    return action_id


def member_ids(session: Session) -> dict[str, str]:
    names = board.fetch_names(
        session.client, session.config.board, "members", "username"
    )
    return {name.lower(): ident for ident, name in names.items()}


def asked_people(
    session: Session, body: str, always: bool = False
) -> tuple[list[str], dict[str, str]]:
    """The people a comment asks and the id of each one's needs label; a label the board lacks fails before any write."""
    if not always and not board.asks(body):
        return [], {}
    asked = list(dict.fromkeys(name.lower() for name in board.TAG.findall(body)))
    wanted = [n for p, n in session.config.needs.items() if p.lower() in asked]
    if not wanted:
        return asked, {}
    labels = board.fetch_names(session.client, session.config.board, "labels", "name")
    ids = {
        name: next((i for i, n in labels.items() if n == name), "") for name in wanted
    }
    if missing := [name for name, ident in ids.items() if not ident]:
        raise TrelloError(f"The board has no label named {', '.join(missing)}")
    return asked, ids


def ask_people(
    session: Session, card: Obj, asked: list[str], needs: dict[str, str]
) -> tuple[list[Json], list[Json]]:
    if not asked:
        return [], []
    return add_needs(session, card, needs), add_members(session, card, asked)


def add_members(session: Session, card: Obj, asked: list[str]) -> list[Json]:
    ids = member_ids(session)
    on_card = card.get("idMembers")
    has = set(on_card) if isinstance(on_card, list) else set[object]()
    added: list[Json] = []
    for name in asked:
        ident = ids.get(name, "")
        if ident and ident not in has:
            session.client.request(
                "POST", f"/cards/{text(card.get('id'))}/idMembers", {"value": ident}
            )
            added.append(name)
    return added


def add_needs(session: Session, card: Obj, needs: dict[str, str]) -> list[Json]:
    on_card = card.get("idLabels")
    has = set(on_card) if isinstance(on_card, list) else set[object]()
    added: list[Json] = []
    for name, ident in needs.items():
        if ident not in has:
            session.client.request(
                "POST", f"/cards/{text(card.get('id'))}/idLabels", {"value": ident}
            )
            added.append(name)
    return added


def list_id(session: Session, role: str) -> str:
    list_name = session.config.lists.get(role)
    if not list_name:
        raise TrelloError(f"No list is configured for {role}")
    names = board.fetch_names(session.client, session.config.board, "lists", "name")
    lists = {name: ident for ident, name in names.items()}
    if list_name not in lists:
        raise TrelloError(f"The list {list_name} is missing on the board")
    return lists[list_name]


def next_number(session: Session, cards: list[Obj] | None = None) -> int:
    if cards is None:
        cards = objs(
            session.client.request(
                "GET", f"/boards/{session.config.board}/cards/all", {"fields": "name"}
            )
        )
    numbers = [
        int(found.group(1))
        for card in cards
        if (found := report.NUMBER.match(text(card.get("name"))))
    ]
    return max(numbers, default=0) + 1


def read_optional_file(path: str | None, label: str) -> str:
    if not path:
        return ""
    try:
        return Path(path).read_text()
    except OSError as error:
        raise TrelloError(f"The {label} file could not be read") from error


def parse_not_duplicate(args: argparse.Namespace) -> list[str]:
    raw: list[str] = list(args.not_duplicate_of)
    refs = [ref.strip() for ref in raw if ref.strip()]
    reason = args.reason.strip()
    if bool(raw) != bool(reason) or (raw and not refs):
        raise TrelloError("Give --not-duplicate-of <card> and --reason <text> together")
    return refs


def check_new_comment(
    session: Session, details: str, body: str
) -> tuple[list[str], dict[str, str]]:
    sentences = board.question_sentences(details)
    asked_desc = (
        board.description_questions(sentences, member_ids(session), session.own)
        if sentences
        else []
    )
    if not asked_desc:
        if body:
            raise TrelloError(
                "--comment belongs to a new card whose description asks a member "
                "a question; use comment after new instead"
            )
        return [], {}
    tagged = {name.lower() for name in board.TAG.findall(board.strip_links(body))}
    missing = [name for name in asked_desc if name not in tagged]
    if missing or not board.asks(body):
        named = missing or asked_desc
        tags = ", ".join(f"@{name}" for name in named)
        raise TrelloError(
            f"Description asks {tags} a question, which notifies nobody; "
            f"remove it or pass --comment FILE asking {tags}"
        )
    session.config.refuse_private(body)
    refuse_wall(body)
    return asked_people(session, body)


def finish_new_with_comment(
    session: Session,
    number: int,
    card_id: str,
    url: str,
    details: str,
    comment_body: str,
    asked: tuple[list[str], dict[str, str]],
) -> Obj:
    posted_id = card_id or "new-card"
    try:
        action_id = post_comment(session, posted_id, comment_body, [])
        session.client.request("PUT", f"/cards/{posted_id}", {"desc": details})
        log_newest_change(session, card_id)
        labels, people = ask_people(session, {"id": posted_id}, *asked)
    except TrelloError as error:
        where = f" ({url})" if url else ""
        raise TrelloError(
            f"Card #{number}{where} was created, but a later step failed: {error}"
        ) from error
    return {
        "card": number,
        "url": url,
        "comment": action_id,
        "addedLabels": labels,
        "addedMembers": people,
    }


def new(session: Session, args: argparse.Namespace) -> Obj:
    client, config = session.client, session.config
    title = report.NUMBER.sub("", args.title).strip()
    raw_ignored = parse_not_duplicate(args)
    details = read_optional_file(args.description_file, "description")
    comment_body = read_optional_file(args.comment, "comment")
    if args.comment and not comment_body.strip():
        raise TrelloError("The comment file is empty")
    for piece in (title, details):
        config.refuse_private(piece)
    refuse_wall(details)
    asked = check_new_comment(session, details, comment_body)
    cards = board.fetch_all_cards(client, config.board)
    refuse_foreign_links(session, title, details, comment_body, cards=cards)
    now = state.utc_now()
    candidates = [card for card in cards if board.is_duplicate_candidate(card, now)]
    ignored_ids = board.resolve_ignored(candidates, raw_ignored)
    if found := board.find_duplicate(candidates, title, details, ignored_ids):
        ref, shown = board.card_ref(found, board.ambiguous_numbers(candidates))
        raise TrelloError(
            f"card {shown} looks the same: comment there, or pass "
            f"--not-duplicate-of {ref} with the reason."
        )
    target = list_id(session, args.role)
    number = next_number(session, cards)
    made = obj(
        client.request(
            "POST",
            "/cards",
            {
                "idList": target,
                "name": f"#{number} {title}",
                "pos": "top",
                "desc": "" if comment_body else details,
            },
        )
    )
    card_id, url = text(made.get("id")), text(made.get("shortUrl"))
    if not comment_body:
        log_newest_change(session, card_id)
        return {"card": number, "url": url}
    return finish_new_with_comment(
        session, number, card_id, url, details, comment_body, asked
    )


def check_move_args(args: argparse.Namespace) -> None:
    testing = args.role == "testing"
    if not testing and (args.comment or args.check):
        raise TrelloError("--comment and --check belong to a move to testing")
    if testing and not (args.proof or args.check):
        raise TrelloError("A move to testing needs a --proof image or a --check note")
    if testing and not args.comment:
        raise TrelloError("A move to testing needs --comment FILE that tags a member")
    if (testing or args.shows) and len(args.shows) != len(args.proof):
        raise TrelloError("Give one --shows per --proof: the change each image shows")
    if long := [
        f"--shows {place} has {len(shows)}"
        for place, shows in enumerate(args.shows, 1)
        if len(shows) > NAME_LIMIT
    ]:
        raise TrelloError(
            f"Each --shows text names its picture on Trello, which takes at most "
            f"{NAME_LIMIT} characters: {', '.join(long)}"
        )
    not_images = [n for n in args.proof if Path(n).suffix.lower() not in PROOF_SUFFIXES]
    if not_images:
        raise TrelloError(f"Proof must be {', '.join(PROOF_SUFFIXES)}: {not_images}")


def testing_comment(session: Session, args: argparse.Namespace) -> str:
    try:
        body = Path(args.comment).read_text()
    except OSError as error:
        raise TrelloError(f"Cannot read {args.comment}") from error
    if args.check:
        body = body.rstrip() + "\n\nTo try: " + args.check.strip()
    pieces = (body, *args.shows, *(Path(name).name for name in args.proof))
    for piece in pieces:
        session.config.refuse_private(piece)
    refuse_wall(body)
    tagged = {name.lower() for name in board.TAG.findall(body)}
    if not tagged & set(member_ids(session)):
        raise TrelloError("The testing comment must tag at least one board member")
    return body


def checklist_items(session: Session, card_id: str) -> list[tuple[str, str, str]]:
    lists = objs(session.client.request("GET", f"/cards/{card_id}/checklists"))
    return [
        (text(item.get("id")), text(item.get("name")), text(item.get("state")))
        for found in lists
        for item in objs(found.get("checkItems"))
    ]


def refuse_open_items(session: Session, card_id: str) -> None:
    open_items = [
        name
        for _, name, state in checklist_items(session, card_id)
        if state != "complete"
    ]
    if open_items:
        raise TrelloError(
            f"Open checklist items: {'; '.join(open_items)}. "
            "Tick each one once it is proven, or ask the owner."
        )


def move(session: Session, args: argparse.Namespace) -> Obj:
    client = session.client
    check_move_args(args)
    for caption in args.shows:
        session.config.refuse_private(caption)
    body = testing_comment(session, args) if args.role == "testing" else ""
    asked = asked_people(session, body, True) if body else ([], {})
    card = resolve_card(session, args.card)
    target = list_id(session, args.role)
    card_id = text(card.get("id"))
    if args.role in ("testing", "done"):
        refuse_open_items(session, card_id)
    proofs = attach(session, card_id, args.proof, args.shows or None)
    posted = post_comment(session, card_id, body, proofs) if body else ""
    client.request("PUT", f"/cards/{card_id}", {"idList": target, "pos": "top"})
    log_newest_change(session, card_id)
    removed = clear_needs(session, card) if args.role == "done" else list[Json]()
    labels, people = ask_people(session, card, *asked)
    return {
        "moved": args.role,
        "attachments": proofs,
        "comment": posted,
        "removedLabels": removed,
        "addedLabels": labels,
        "addedMembers": people,
    }


def tick(session: Session, args: argparse.Namespace) -> Obj:
    card = text(resolve_card(session, args.card).get("id"))
    items = [(ident, name) for ident, name, _ in checklist_items(session, card)]
    wanted = args.item.casefold()
    exact = [row for row in items if row[1].casefold() == wanted]
    found = exact or [row for row in items if wanted in row[1].casefold()]
    if len(found) != 1:
        names = "; ".join(name for _, name in found)
        raise TrelloError(
            f"{len(found)} checklist items match {args.item!r}"
            + (f": {names}" if found else "")
        )
    state_name = "incomplete" if args.undo else "complete"
    session.client.request(
        "PUT", f"/cards/{card}/checkItem/{found[0][0]}", {"state": state_name}
    )
    return {"item": found[0][1], "state": state_name}


def archive(session: Session, args: argparse.Namespace) -> Obj:
    copy = resolve_card(session, args.card)
    original = resolve_card(session, args.into)
    if copy.get("id") == original.get("id"):
        raise TrelloError("A card cannot be archived into itself")
    card_id = text(copy.get("id"))
    link = f"https://trello.com/c/{text(original.get('shortLink'))}"
    name = report.NUMBER.match(text(original.get("name")))
    said = f"#{name.group(1)}" if name else "another card"
    body = f"**This card repeats {said}.**\n\nThe work goes on there:\n\n{link}"
    posted = post_comment(session, card_id, body, [])
    removed = clear_needs(session, copy)
    session.client.request("PUT", f"/cards/{card_id}", {"closed": "true"})
    return {
        "archived": args.card,
        "into": link,
        "comment": posted,
        "removedLabels": removed,
    }


def toggle_on_card(
    session: Session, card: Obj, field: str, ident: str, action: str
) -> bool:
    """Add or remove one id in a card list field; False when the card already is so."""
    on_card = card.get(field)
    has = isinstance(on_card, list) and ident in on_card
    adding = action == "add"
    if has == adding:
        return False
    card_id = text(card.get("id"))
    if adding:
        session.client.request("POST", f"/cards/{card_id}/{field}", {"value": ident})
    else:
        session.client.request("DELETE", f"/cards/{card_id}/{field}/{ident}")
    return True


def member(session: Session, args: argparse.Namespace) -> Obj:
    ident = member_ids(session).get(args.username.lower().removeprefix("@"), "")
    if not ident:
        raise TrelloError(f"{args.username} is not a member of the board")
    card = resolve_card(session, args.card)
    if not toggle_on_card(session, card, "idMembers", ident, args.action):
        return {"unchanged": True}
    return {"member": args.username, "action": args.action}


def clear_needs(session: Session, card: Obj) -> list[Json]:
    labels = board.fetch_names(session.client, session.config.board, "labels", "name")
    on_card = card.get("idLabels")
    removed: list[Json] = []
    for ident in on_card if isinstance(on_card, list) else []:
        name = labels.get(text(ident), "")
        if name in session.config.needs.values():
            session.client.request(
                "DELETE", f"/cards/{text(card.get('id'))}/idLabels/{text(ident)}"
            )
            removed.append(name)
    return removed


def label(session: Session, args: argparse.Namespace) -> Obj:
    card = resolve_card(session, args.card)
    labels = board.fetch_names(session.client, session.config.board, "labels", "name")
    ident = next((i for i, name in labels.items() if name == args.label), "")
    if not ident and args.label == report.REAL_CASE and args.action == "add":
        made = session.client.request(
            "POST",
            f"/boards/{session.config.board}/labels",
            {"name": args.label, "color": "green"},
        )
        ident = text(obj(made).get("id")) or "new-label"
    if not ident:
        raise TrelloError(f"The board has no label named {args.label}")
    if not toggle_on_card(session, card, "idLabels", ident, args.action):
        return {"unchanged": True}
    return {"label": args.label, "action": args.action}


def upload(session: Session, args: argparse.Namespace) -> Obj:
    card = text(resolve_card(session, args.card).get("id"))
    rows = attach(session, card, args.paths)
    lines = "\n\n".join(text(obj(row).get("markdown")) for row in rows)
    return {"attachments": rows, "markdown": lines}


def detach(session: Session, args: argparse.Namespace) -> Obj:
    card = text(resolve_card(session, args.card).get("id"))
    for ident in args.ids:
        session.client.request("DELETE", f"/cards/{card}/attachments/{ident}")
    return {"detached": list(args.ids)}


def update(session: Session, args: argparse.Namespace) -> Obj:
    changes: dict[str, str] = {}
    if args.name:
        changes["name"] = args.name
    if args.due:
        try:
            parse_time(args.due)
        except ValueError as error:
            raise TrelloError("--due must be an ISO date and time") from error
        changes["due"] = args.due
    if not changes and not args.renumber:
        raise TrelloError("update needs --name, --due or --renumber")
    found = resolve_card(session, args.card)
    if args.renumber:
        title = report.NUMBER.sub("", args.name or text(found.get("name"))).strip()
        changes["name"] = f"#{next_number(session)} {title}"
    card = text(found.get("id"))
    session.client.request("PUT", f"/cards/{card}", changes)
    return {"updated": list[Json](sorted(changes))}


def comment_rows(actions: list[Obj], members: dict[str, str]) -> list[Json]:
    ordered = sorted(actions, key=lambda a: parse_time(text(a.get("date"))))
    rows: list[Json] = []
    for action in ordered:
        who = text(action.get("idMemberCreator"))
        data = obj(action.get("data"))
        rows.append(
            {
                "author": members.get(who, who),
                "date": text(action.get("date")),
                "text": text(data.get("text")),
            }
        )
    return rows


def card(session: Session, args: argparse.Namespace) -> Obj:
    client, board_id = session.client, session.config.board
    card_id = text(resolve_card(session, args.card).get("id"))
    detail = obj(
        client.request(
            "GET",
            f"/cards/{card_id}",
            {"fields": "name,desc,due,idList,idLabels,idMembers"},
        )
    )
    lists = board.fetch_names(client, board_id, "lists", "name")
    labels = board.fetch_names(client, board_id, "labels", "name")
    members = board.fetch_names(client, board_id, "members", "username")
    actions = board.paged(
        client, f"/cards/{card_id}/actions", {"filter": "commentCard"}
    )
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


def download(session: Session, args: argparse.Namespace) -> Obj:
    card = text(resolve_card(session, args.card).get("id"))
    since = parse_time(args.since) if args.since else None
    folder = Path(args.dir) if args.dir else session.place.state / "downloads"
    rows = objs(
        session.client.request(
            "GET", f"/cards/{card}/attachments", {"fields": "name,date,isUpload"}
        )
    )
    saved: list[Json] = []
    for row in rows:
        if row.get("isUpload") is not True or (
            since and parse_time(text(row.get("date"))) < since
        ):
            continue
        ident, name = text(row.get("id")), Path(text(row.get("name"))).name
        data = session.client.download(
            f"/cards/{card}/attachments/{ident}/download/{urllib.parse.quote(name)}"
        )
        folder.mkdir(parents=True, exist_ok=True)
        target = folder / f"{ident}-{name}"
        target.write_bytes(data)
        saved.append(str(target))
    return {"paths": saved}


HANDLERS: dict[str, Callable[[Session, argparse.Namespace], Obj]] = {
    "probe": probe,
    "new": new,
    "check": check,
    "comment": comment,
    "move": move,
    "label": label,
    "card": card,
    "update": update,
    "upload": upload,
    "detach": detach,
    "member": member,
    "tick": tick,
    "archive": archive,
    "download": download,
}


def build_parser() -> tuple[
    argparse.ArgumentParser, dict[str, argparse.ArgumentParser]
]:
    parser = argparse.ArgumentParser(prog="trello.py")
    commands = parser.add_subparsers(dest="command", required=True)
    write = argparse.ArgumentParser(add_help=False)
    write.add_argument("--dry-run", action="store_true")
    write.add_argument("--run", default="")
    subs: dict[str, argparse.ArgumentParser] = {}
    for name in ("probe", "check", "finish", "takeover"):
        subs[name] = commands.add_parser(name)
    for name in WRITE_COMMANDS:
        subs[name] = commands.add_parser(name, parents=[write])
    for name in ("card", "download"):
        subs[name] = commands.add_parser(name)
    subs["finish"].add_argument("run_id")
    subs["save-secret"] = commands.add_parser("save-secret")
    subs["save-secret"].add_argument("name", choices=SAVED_NAMES)
    subs["save-secret"].add_argument("file")
    for name in (
        "comment",
        "move",
        "label",
        "upload",
        "download",
        "card",
        "update",
        "detach",
        "member",
        "tick",
        "archive",
    ):
        subs[name].add_argument("card")
    subs["comment"].add_argument("text_file")
    subs["comment"].add_argument("--image", nargs="+", action="extend", default=[])
    subs["move"].add_argument("role", choices=[*REQUIRED_LISTS, *OPTIONAL_LISTS])
    subs["new"].add_argument("role", choices=[*REQUIRED_LISTS, *OPTIONAL_LISTS])
    subs["new"].add_argument("title")
    subs["new"].add_argument("--description-file")
    subs["new"].add_argument("--comment")
    subs["new"].add_argument("--not-duplicate-of", action="append", default=[])
    subs["new"].add_argument("--reason", default="")
    subs["move"].add_argument("--proof", nargs="+", action="extend", default=[])
    subs["move"].add_argument("--shows", action="append", default=[])
    subs["move"].add_argument("--check")
    subs["move"].add_argument("--comment")
    subs["member"].add_argument("action", choices=["add", "remove"])
    subs["member"].add_argument("username")
    subs["tick"].add_argument("item")
    subs["tick"].add_argument("--undo", action="store_true")
    subs["archive"].add_argument("--into", required=True)
    subs["label"].add_argument("action", choices=["add", "remove"])
    subs["label"].add_argument("label")
    subs["upload"].add_argument("paths", nargs="+")
    subs["detach"].add_argument("ids", nargs="+")
    subs["update"].add_argument("--name")
    subs["update"].add_argument("--due")
    subs["update"].add_argument("--renumber", action="store_true")
    subs["download"].add_argument("--since")
    subs["download"].add_argument("--dir")
    return parser, subs


def run_command(
    args: argparse.Namespace,
    place: Place,
    secrets: Secrets,
    config: Config,
    run_id: str,
    gates: Obj | None = None,
) -> Obj:
    dry_run = bool(vars(args).get("dry_run", False))
    client = Client(secrets, dry_run=dry_run)
    own = fetch_account(client)
    config = replace(config, account=config.account or own)
    if not config.lists:
        names = board.fetch_names(client, config.board, "lists", "name").values()
        config = resolve_lists(config, names)
    if args.command != "probe" and own.lower() != config.account.lower():
        raise TrelloError("The token belongs to another account than trello.json names")
    session = Session(client, config, place, own, run_id, gates)
    payload = HANDLERS[args.command](session, args)
    return {"dryRun": client.planned} if dry_run else payload


def refusal_aware(
    args: argparse.Namespace,
    place: Place,
    secrets: Secrets,
    config: Config,
    run_id: str,
    gates: Obj | None = None,
) -> Obj:
    try:
        payload = run_command(args, place, secrets, config, run_id, gates)
    except TokenRefused as error:
        return {
            "error": str(error),
            "tokenRefused": True,
            "firstReport": state.note_refusal(place.state),
        }
    state.clear_refusal(place.state)
    return payload


def require_live_run(
    place: Place, command: str, run_id: str, every_minutes: float
) -> None:
    live = bool(run_id) and state.live_lease(place.state, every_minutes) == run_id
    if not health.in_main_checkout(place) or not live:
        raise TrelloError(
            f"{command} runs only in the coordinator's run "
            "(main checkout, live --run id from check); "
            "a worker reports to the coordinator instead."
        )


def guarded(args: argparse.Namespace, place: Place, secrets: Secrets) -> Obj:
    config = load_config(place.root)
    if args.command == "finish":
        ended = state.end_lease(place.state, args.run_id)
        claim.save(place, secrets)
        return {"finished": ended}
    if args.command == "takeover":
        return claim.takeover(place, secrets, config.every_minutes)
    if args.command != "check":
        if args.command in WRITE_COMMANDS and not args.dry_run:
            require_live_run(place, args.command, args.run, config.every_minutes)
            claim.require(place)
        return refusal_aware(args, place, secrets, config, "")
    gates = health.refuse_stale_checkout(place)
    run_id = state.take_lease(place.state, config.every_minutes)
    if run_id is None:
        return {"skipped": True}
    try:
        elsewhere = claim.hold(place, secrets)
        if elsewhere:
            state.end_lease(place.state, run_id)
            return elsewhere
        payload = refusal_aware(args, place, secrets, config, run_id, gates)
    except TrelloError:
        state.end_lease(place.state, run_id)
        raise
    if "error" in payload:
        state.end_lease(place.state, run_id)
    return payload


def main(argv: list[str] | None = None) -> int:
    args = build_parser()[0].parse_args(argv)
    secrets = Secrets("", "")
    try:
        place = locate(Path.cwd())
        if args.command == "save-secret":
            payload = {"saved": save_secret(place, args.name, Path(args.file))}
        else:
            secrets = load_secrets(place.main)
            payload = guarded(args, place, secrets)
    except TrelloError as error:
        payload = {"error": str(error)}
    sys.stdout.write(
        redact(json.dumps(payload, indent=2, ensure_ascii=False), secrets) + "\n"
    )
    return 1 if "error" in payload else 0
