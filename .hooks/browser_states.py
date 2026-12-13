"""The pages of one `browser capture`: a URL, a states file or a record's replay; the click and wait steps of each page; and one summary line for each page."""

import argparse
import json
from collections import Counter
from pathlib import Path
from typing import NamedTuple

STEP_VERBS = frozenset({"click", "wait"})


class Page(NamedTuple):
    name: str
    url: str
    steps: list[list[str]]


def read_steps(steps: object, where: str) -> list[list[str]]:
    from browser import MAX_NOTED_STEPS

    if not isinstance(steps, list) or len(steps) > MAX_NOTED_STEPS:
        raise ValueError(
            f"{where}: steps must be a list of at most {MAX_NOTED_STEPS} steps"
        )
    for step in steps:
        if not (
            isinstance(step, list)
            and len(step) == 2
            and step[0] in STEP_VERBS
            and isinstance(step[1], str)
            and step[1]
        ):
            raise ValueError(
                f'{where}: a step is click or wait with one selector, such as ["click", "#open"] '
                f'or ["wait", "#dialog"], not {json.dumps(step)}'
            )
    return steps


def read_json(path: str, kind: str) -> object:
    try:
        return json.loads(Path(path).read_text())
    except json.JSONDecodeError as error:
        raise ValueError(f"{path} is not a {kind}: {error}") from None


def read_states(path: str) -> list[Page]:
    from browser_notes import SESSION_NAME

    entries = read_json(path, "states file")
    if not isinstance(entries, list) or not entries:
        raise ValueError(f"{path}: a states file is a list of pages")
    pages: list[Page] = []
    for entry in entries:
        found = entry if isinstance(entry, dict) else {}
        name, url = found.get("name"), found.get("url")
        if not isinstance(name, str) or not SESSION_NAME.fullmatch(name):
            raise ValueError(
                f"{path}: each page needs a name of letters, digits, _ and -, as it names "
                f"the image files, not {json.dumps(name)}"
            )
        if name in {page.name for page in pages}:
            raise ValueError(f"{path}: two pages have the name {name}")
        if not isinstance(url, str) or not url:
            raise ValueError(f"{path}: page {name} needs a url")
        pages.append(
            Page(name, url, read_steps(found.get("steps", []), f"{path}: page {name}"))
        )
    return pages


def replay_page(path: str) -> Page:
    record = read_json(path, "capture record")
    replay = record.get("replay") if isinstance(record, dict) else None
    if not isinstance(replay, dict) or not isinstance(url := replay.get("url"), str):
        raise TypeError(
            f"{path} has no replay: only a `browser capture` record keeps one; "
            "capture the page again with its url or a states file"
        )
    name, _, width = Path(path).stem.rpartition("-")
    if not name or not width.isdigit():
        raise ValueError(f"{path} is not named <name>-<width>.json")
    return Page(name, url, read_steps(replay.get("steps", []), path))


def pages_of(args: argparse.Namespace) -> list[Page]:
    if args.states:
        return read_states(args.states)
    if args.again:
        return [replay_page(args.again)]
    return [Page(args.name, args.url, [])]


def take_steps(tool: str, folder: Path, session: str, steps: list[list[str]]) -> None:
    from browser import require, run_tool
    from browser_notes import record_action

    for step in steps:
        record_action(folder, ["--session", session, *step])
        require(run_tool(tool, folder, session, *step))


def keep_replay(images: list[Path], page: Page) -> None:
    from ui_measure import recorded_route

    for image in images:
        record = image.with_suffix(".json")
        payload = json.loads(record.read_text())
        payload["replay"] = {"url": recorded_route(page.url), "steps": page.steps}
        record.write_text(json.dumps(payload, indent=2) + "\n")


def page_line(name: str, images: list[Path]) -> tuple[str, bool]:
    records = [json.loads(image.with_suffix(".json").read_text()) for image in images]
    found = [
        f"{record['width']} px "
        + ", ".join(
            f"{rule} x{count}"
            for rule, count in Counter(
                item["rule"] for item in record["findings"]
            ).items()
        )
        for record in records
        if record["findings"]
    ]
    first = records[0]
    commit = str(first.get("commit") or "no commit")[:12]
    dirty = ", uncommitted screen changes" if first.get("dirty") else ""
    line = (
        f"browser: {name} at {first['route']}: {'; '.join(found) or 'clean'} "
        f"(commit {commit}{dirty})"
    )
    return line, bool(found)
