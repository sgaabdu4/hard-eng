"""A picture whose file name occurs twice in its run or in its deciding record gets no design-delta read; every step of its run gives what develop gives, in each order of the arguments and of the record entries, with and without routes. The expected rows are develop 8458e1c52's results of the same steps (`fixtures/look_ties/develop.json`). A picture whose name occurs once on both sides keeps its design-delta read."""

import json
from collections.abc import Callable
from pathlib import Path
from typing import cast

import pytest
from conftest import commit
from plans import usability_rules
from test_look import (
    PNG,
    good_answer,
    install_agent,
    look_project,
    prompt_text,
    run_look,
)

project = pytest.fixture(look_project)

EXPECTED = Path(__file__).parent / "fixtures/look_ties/develop.json"
BASE = (
    "# Design\n\n## Overview\nBrand navy on every header bar.\nAll icons have labels.\n"
)
ADDED = "Every card shows its status chip at the top right."
SECOND = "Rows keep their filler number."
POINT = f'status chip [judgement] breaks "{ADDED}"'
Step = dict[str, object]


def design(project: Path, *lines: str) -> None:
    (project / ".gitignore").write_text(".hard-eng/\n")
    (project / "DESIGN.md").write_text(BASE + "".join(f"{line}\n" for line in lines))
    commit(project, f"design {len(lines)}")


def other_head(project: Path) -> None:
    count = len(list(project.glob("head-*.txt")))
    (project / f"head-{count}.txt").write_text("another head\n")
    commit(project, f"head {count}")


def files(project: Path, *names: str) -> dict[str, Path]:
    found = {}
    for name in names:
        folder, _, file = name.partition("/")
        (project / folder).mkdir(exist_ok=True)
        found[folder] = project / folder / file
    return found


def answer(images: int, frame: int, recheck: bool) -> str:
    point = f"image-{frame}.png: {POINT}"
    rules = [
        f"- {name}: Fail — {point} Fix: change it."
        if name == "Alignment"
        else f"- {name}: Pass — looked at it"
        for name, _ in usability_rules()
    ]
    details = [f"Image image-{n}.png: a card" for n in range(1, images + 1)]
    still = [f"Recheck R1: still shown. {point}"] if recheck else []
    return "\n".join([*rules, *details, *still, "VERDICT: findings"])


def read(
    tmp_path: Path, project: Path, images: list[Path], text: str, reads: int
) -> Step:
    log = install_agent(tmp_path, "claude", reads, text)
    log.unlink(missing_ok=True)
    record = run_look(project, "claude", images)
    prompt = prompt_text(log) if log.exists() else ""
    lines = prompt.splitlines()
    return {
        "outcome": record["outcome"],
        "fails": [
            line
            for line in cast(list[str], record.get("rules", []))
            if ": Fail" in line
        ],
        "not_counted": [
            [entry["rule"], entry["item"], entry["reason"]]
            for entry in cast(list[dict[str, str]], record.get("not_counted", []))
        ],
        "rechecks": [line for line in lines if line[:1] == "R" and line[1:2].isdigit()],
        "notes": [
            line
            for line in lines
            if "already had their open read" in line
            or "This is a design-delta read" in line
        ],
    }


def twins(project: Path, first: str) -> tuple[dict[str, Path], list[Path]]:
    """phone/settings.png and tablet/settings.png with other bytes, `first` first."""
    design(project)
    images = files(project, "phone/settings.png", "tablet/settings.png")
    for folder, image in images.items():
        image.write_bytes(PNG + folder.encode())
    return images, [images[first], *(p for name, p in images.items() if name != first)]


def point_on_tablet(
    tmp_path: Path, project: Path, first: str
) -> tuple[dict[str, Path], Step]:
    images, order = twins(project, first)
    step = read(
        tmp_path, project, order, answer(2, order.index(images["tablet"]) + 1, False), 2
    )
    return images, step


def alone(tmp_path: Path, project: Path, first: str, change: str) -> list[Step]:
    images, step = point_on_tablet(tmp_path, project, first)
    images["tablet"].write_bytes(PNG + b"tablet again")
    if change == "design":
        design(project, SECOND)
    else:
        other_head(project)
    return [step, read(tmp_path, project, [images["tablet"]], answer(1, 1, True), 1)]


def beside(
    tmp_path: Path, project: Path, first: str, again: str, args: str
) -> list[Step]:
    images, step = point_on_tablet(tmp_path, project, first)
    for folder in {"both": ("phone", "tablet"), "none": ()}.get(again, (again,)):
        images[folder].write_bytes(PNG + f"{folder} again".encode())
    design(project, SECOND)
    pair = [images[name] for name in args.split("-")]
    frame = pair.index(images["tablet"]) + 1
    return [step, read(tmp_path, project, pair, answer(2, frame, True), 2)]


def copy(tmp_path: Path, project: Path, name: str, args: str) -> list[Step]:
    design(project)
    images = files(project, "en/settings.png", f"fr/{name}")
    images["en"].write_bytes(PNG + b"english")
    step = read(tmp_path, project, [images["en"]], answer(1, 1, False), 1)
    images["fr"].write_bytes(images["en"].read_bytes())
    design(project, SECOND)
    pair = [images[folder] for folder in args.split("-")]
    frame = pair.index(images["en"]) + 1
    return [step, read(tmp_path, project, pair, answer(2, frame, True), 2)]


def record(tmp_path: Path, project: Path, args: str) -> list[Step]:
    design(project)
    images = files(project, "en/settings.png", "fr/settings.png")
    for image in images.values():
        image.write_bytes(PNG + b"english")
    pair = [images[folder] for folder in args.split("-")]
    step = read(
        tmp_path, project, pair, answer(2, pair.index(images["en"]) + 1, False), 2
    )
    design(project, SECOND)
    return [step, read(tmp_path, project, [images["en"]], answer(1, 1, True), 1)]


def held(tmp_path: Path, project: Path, args: str) -> list[Step]:
    design(project)
    images = files(project, "phone/settings.png", "tablet/settings.png")
    images["phone"].write_bytes(PNG + b"phone")
    install_agent(tmp_path, "claude", 1, good_answer(1))
    run_look(project, "claude", [images["phone"]])
    images["tablet"].write_bytes(PNG + b"tablet")
    other_head(project)
    pair = [images[name] for name in args.split("-")]
    return [read(tmp_path, project, pair, answer(1, 1, False), 1)]


def folders(tmp_path: Path, project: Path, first: str) -> list[Step]:
    images, order = twins(project, first)
    install_agent(tmp_path, "claude", 2, good_answer(2))
    run_look(project, "claude", order)
    design(project, ADDED)
    return [read(tmp_path, project, [images["tablet"]], answer(1, 1, False), 1)]


def captured(project: Path, image: Path, route: str) -> None:
    """A browser capture of this picture's name and bytes at the head, at this route; a phone capture is 390 wide, any other 1280."""
    import ui_measure

    folder = project / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    width = 390 if image.parent.name == "phone" else 1280
    ui_measure.write_record(project, image, width, [], route).replace(
        folder / f"{image.parent.name}-{image.stem}.json"
    )


ROUTES: dict[str, dict[str, str]] = {
    "none": {},
    "phone": {"phone": "/settings"},
    "same": {"phone": "/settings", "tablet": "/settings"},
    "two": {"phone": "/settings", "tablet": "/account"},
}


def routes(
    tmp_path: Path, project: Path, kind: str, sides: str, again: str, args: str
) -> list[Step]:
    """Twins with the routes of `kind`: the first read fails the first of `sides`, the second read the other or the same side."""
    images, pair = twins(project, args.split("-")[0])
    for folder, route in ROUTES[kind].items():
        captured(project, images[folder], route)
    found, said = (images[side] for side in sides.split("-"))
    step = read(tmp_path, project, pair, answer(2, pair.index(found) + 1, False), 2)
    if again != "none":
        images[again].write_bytes(PNG + f"{again} again".encode())
    design(project, SECOND)
    for folder, route in ROUTES[kind].items():
        captured(project, images[folder], route)
    return [
        step,
        read(tmp_path, project, pair, answer(2, pair.index(said) + 1, True), 2),
    ]


def renamed(tmp_path: Path, project: Path, route: str, args: str) -> list[Step]:
    """app/settings.png read at /settings, then its bytes as app/account.png beside a new app/settings.png."""
    design(project)
    images = {
        "old": project / "app/settings.png",
        "moved": project / "app/account.png",
    }
    images["old"].parent.mkdir()
    images["old"].write_bytes(PNG + b"settings")
    captured(project, images["old"], "/settings")
    step = read(tmp_path, project, [images["old"]], answer(1, 1, False), 1)
    images["moved"].write_bytes(images["old"].read_bytes())
    images["old"].write_bytes(PNG + b"new settings")
    design(project, SECOND)
    (project / ".hard-eng/browser/app-settings.json").unlink()
    captured(project, images["moved"], "/settings")
    if route:
        captured(project, images["old"], route)
    pair = [images["moved"], images["old"]][:: 1 if args == "moved-old" else -1]
    frame = pair.index(images["moved"]) + 1
    return [step, read(tmp_path, project, pair, answer(2, frame, True), 2)]


CASES: dict[str, Callable[[Path, Path], list[Step]]] = {
    **{
        f"alone-{first}-{change}": lambda t, p, f=first, c=change: alone(t, p, f, c)
        for first in ("phone", "tablet")
        for change in ("design", "same")
    },
    **{
        f"beside-{first}-{again}-{args}": lambda t, p, f=first, a=again, o=args: beside(
            t, p, f, a, o
        )
        for first in ("phone", "tablet")
        for again in ("none", "tablet", "phone", "both")
        for args in ("phone-tablet", "tablet-phone")
    },
    **{
        f"copy-{name}-{args}": lambda t, p, n=name, o=args: copy(t, p, n, o)
        for name in ("settings.png", "reglages.png")
        for args in ("en-fr", "fr-en")
    },
    **{
        f"record-{args}": lambda t, p, o=args: record(t, p, o)
        for args in ("en-fr", "fr-en")
    },
    **{
        f"held-{args}": lambda t, p, o=args: held(t, p, o)
        for args in ("phone-tablet", "tablet-phone")
    },
    **{
        f"folders-{first}": lambda t, p, f=first: folders(t, p, f)
        for first in ("phone", "tablet")
    },
    **{
        f"route-{kind}-{sides}-{again}-{args}": lambda t, p, k=kind, s=sides, a=again, o=args: (
            routes(t, p, k, s, a, o)
        )
        for kind in ROUTES
        for sides in ("phone-phone", "phone-tablet", "tablet-tablet", "tablet-phone")
        for again in ("none", "phone", "tablet")
        for args in ("phone-tablet", "tablet-phone")
        if (kind, sides) != ("none", "tablet-tablet")
    },
    **{
        f"renamed-{'routed' if route else 'none'}-{args}": lambda t, p, r=route, o=args: (
            renamed(t, p, r, o)
        )
        for route in ("", "/settings")
        for args in ("moved-old", "old-moved")
    },
}


@pytest.mark.parametrize("case", list(CASES))
def test_a_picture_with_its_name_or_bytes_twice_gets_the_read_that_develop_gives(
    tmp_path: Path, project: Path, case: str
) -> None:
    expected = json.loads(EXPECTED.read_text())[case]
    assert CASES[case](tmp_path, project) == expected


@pytest.mark.parametrize(
    "names", [("settings.png",), ("settings.png", "account.png")], ids=["alone", "two"]
)
def test_a_name_once_in_the_run_and_in_its_record_keeps_the_design_delta_read(
    tmp_path: Path, project: Path, names: tuple[str, ...]
) -> None:
    design(project)
    images = [project / "phone" / name for name in names]
    images[0].parent.mkdir()
    for image in images:
        image.write_bytes(PNG + image.stem.encode())
    count = len(images)
    read(tmp_path, project, images, answer(count, 1, False), count)
    design(project, SECOND)
    step = read(tmp_path, project, images, answer(count, 1, True), count)
    shown = ", ".join(f"image-{n}.png" for n in range(1, count + 1))
    (note,) = cast(list[str], step["notes"])
    assert f"{shown}. This is a design-delta read of them." in note
