"""Every decision about a picture is taken for one entry of the run, never for its bytes, and one function says whether a dispute still holds. The expected rows come from the rule tables of `features/backlog-batch-45/PLAN.md` (rules E and O), not from the code."""

import hashlib
import itertools
import json
from collections.abc import Callable, Iterator
from pathlib import Path
from types import SimpleNamespace
from typing import NamedTuple, cast

import look
import look_dispute
import look_passes
import look_pictures
import look_records
import look_repair
import look_reviewer
import native_ui
import pytest
from conftest import commit, git
from test_look import PNG, full_plan, look_project, usability_rules
from test_look_ends import branch_off
from test_look_facts import values

project = pytest.fixture(look_project)

Record = dict[str, object]
PLAN = "features/leads/PLAN.md"
LABEL = "the label"
PATTERNS = ("a", "aa", "ab", "aaa", "aab", "aba", "abb", "abc")
KEYS = [
    (pattern, same)
    for pattern in PATTERNS
    for same in (True, False)
    if same or len(set(pattern)) < len(pattern)
]
STATES = tuple(itertools.product(("none", "holds", "moved", "reused"), (False, True)))
State = tuple[str, bool]


class Row(NamedTuple):
    """What a run did with one entry: read it again or not, and its passes, the disputes that it rests on and `carried_from` in the new record."""

    sent: bool
    passes: list[str]
    disputes: list[str]
    carried_from: str | None


After = tuple[tuple[State, ...], Record, list[Row]]


def cases(count: int) -> list[tuple[State, ...]]:
    """Each combination of states for one or two entries; for three entries, each pair of states at each pair of places."""
    if count < 3:
        return list(itertools.product(STATES, repeat=count))
    size = len(STATES)
    return [
        (STATES[one], STATES[two], STATES[(one + two) % size])
        for one, two in itertools.product(range(size), repeat=2)
    ]


def holds(state: State) -> bool:
    return state[0] in ("none", "holds")


def covers(state: State) -> bool:
    return state[1] and holds(state)


def source(place: int) -> str:
    return f"src/part-{place}.ts"


def decision(name: str, answer: str) -> str:
    return f'Decision: `{name}` stays — the owner said "keep it: {answer}" 2026-12-01'


OWN = [decision(f"panel {n}", f"panel {n}") for n in range(6)]
REUSED = [
    decision(f"footer {n}", f"panel {n}").replace("stays", "goes") for n in range(3, 6)
]


class Reviewer:
    """Stands in for the reviewer program: it opens each picture, and on each picture of `repeat` it names the same label again."""

    def __init__(self) -> None:
        self.runs = 0
        self.repeat: set[bytes] = set()
        self.frames: dict[str, bytes] = {}

    def first(self, _host: str, folder: Path, *_: object) -> tuple[object, ...]:
        self.frames = {
            f"image-{n}.png": (folder / f"image-{n}.png").read_bytes()
            for n in range(1, len(list(folder.glob("image-*.png"))) + 1)
        }
        skipped: list[str] = []
        return "claude", False, SimpleNamespace(stdout=""), "", skipped

    def proof(self, *_: object) -> tuple[dict[str, str], str, str]:
        said = [
            f"{name}: {LABEL} [judgement]"
            for name, data in self.frames.items()
            if data in self.repeat
        ]
        rules = [
            f"- {name}: Fail — {'; '.join(said)} Fix: move it."
            if said and name == "Alignment"
            else f"- {name}: Pass — looked at it"
            for name, _ in usability_rules()
        ]
        shown = [f"Image {name}: a card" for name in self.frames]
        verdict = f"VERDICT: {'findings' if said else 'clean'}"
        times = dict.fromkeys(self.frames, f"run-{self.runs}")
        return times, "session", "\n".join([*rules, *shown, verdict])


@pytest.fixture
def reviewer(monkeypatch: pytest.MonkeyPatch) -> Reviewer:
    stand_in = Reviewer()

    def refused(*_: object, **__: object) -> None:
        raise AssertionError("a model program was started")

    monkeypatch.setattr(look, "run_first_reviewer", stand_in.first)
    monkeypatch.setattr(look, "folder_proof", stand_in.proof)
    for module in (look_repair, look_reviewer):
        monkeypatch.setattr(module, "run_reviewer", refused)
    return stand_in


class Scene:
    """A branch with pictures of one byte pattern, and the record of their one clean read."""

    def __init__(
        self, project: Path, reviewer: Reviewer, pattern: str, same: bool
    ) -> None:
        self.project, self.reviewer = project, reviewer
        (project / ".gitignore").write_text(".hard-eng/\n")
        branch_off(project)
        (project / "src").mkdir()
        self.old = {n: f"export const part = {n};\n" for n in range(3)}
        for n, text in self.old.items():
            (project / source(n)).write_text(text)
        plan = full_plan(
            "A lead page.",
            "Surface: Existing — /leads, rendered by app\nRules:\n- No clutter: Pass — ok\n\n"
            + "\n".join(OWN),
        )
        (project / PLAN).parent.mkdir(parents=True)
        (project / PLAN).write_text(plan)
        self.lines = [plan.splitlines().index(line) + 1 for line in OWN]
        self.head = commit(project, "start")
        folder = project / ".hard-eng/browser"
        folder.mkdir(parents=True)
        self.images = [folder / f"part-{n}.png" for n in range(len(pattern))]
        self.findings: dict[Path, list[Record]] = {image: [] for image in self.images}
        self.pixels = {
            image: 6 if same else 6 + n for n, image in enumerate(self.images)
        }
        for image, letter in zip(self.images, pattern, strict=True):
            image.write_bytes(PNG + letter.encode())

    def change(self) -> None:
        """A new head that moves each cited source line and quotes three owner answers again."""
        for n, text in self.old.items():
            (self.project / source(n)).write_text(f"// a new first line\n{text}")
        other = self.project / "features/other/PLAN.md"
        other.parent.mkdir(parents=True)
        other.write_text(full_plan("Another page.", "\n".join(REUSED)))
        self.head = commit(self.project, "move the lines and use the answers again")

    def capture(self, changed: int | None = None) -> None:
        """The capture record of each picture at the head; `changed` is the place of the one with another measured value."""
        for n, (image, pixels) in enumerate(self.pixels.items()):
            own = 99 if n == changed else pixels
            corner = {"at": "Chip", "px": own, "corners": [own] * 4, "clamped": False}
            record = {
                "image": image.name,
                "sha256": hashlib.sha256(image.read_bytes()).hexdigest(),
                "route": f"/{image.stem}",
                "width": 1280,
                "findings": self.findings.get(image, []),
                "commit": self.head,
                "measured": values(radii=[corner]),
            }
            image.with_suffix(".json").write_text(json.dumps(record))

    def path(self, images: list[Path]) -> Path:
        digests = [look.sha256(image.read_bytes()) for image in images]
        return look.record_path(self.project, self.head, digests)

    def run(self, images: list[Path]) -> Record:
        self.reviewer.runs += 1
        look.look_command(self.project, ["--host", "codex", *map(str, images)])
        return cast(Record, json.loads(self.path(images).read_text()))

    def dispute(self, place: int, kind: str) -> Record:
        """A dispute that cleared the label on this entry, in the form that every release reads: by the frame of its own run."""
        item = f"image-{place + 1}.png: {LABEL} [judgement]"
        found: Record = {"item": item, "items": [item], "rules": ["Alignment"]}
        if kind == "moved":
            data = self.old[place].encode()
            cite = {"path": source(place), "from": 1, "to": 1}
            relied, verdict = f"{source(place)}:1", "disproved"
        else:
            number = place + (3 if kind == "reused" else 0)
            line = self.lines[number]
            data = f"{OWN[number]}\n".encode()
            cite = {"path": PLAN, "from": line, "to": line}
            relied, verdict = f"{PLAN}:{line}", "decision"
            found["decisions"] = [f"{relied} {OWN[number]}"]
        cites = [{**cite, "sha256": hashlib.sha256(data).hexdigest()}]
        return {**found, "cites": cites, "verdict": verdict, "relied": relied}

    def relied(self, place: int, state: State) -> list[str]:
        kind = state[0]
        return [] if kind == "none" else [str(self.dispute(place, kind)["relied"])]

    def stated(self, record: Record, states: tuple[State, ...]) -> Record:
        """The record of the clean read, with these states of its entries."""
        entries = cast(list[Record], record["images"])
        return {
            **record,
            "images": [
                {**entry, "passes": [record["head"]] if passed else []}
                for entry, (_, passed) in zip(entries, states, strict=True)
            ],
            "disputes": [
                self.dispute(place, kind)
                for place, (kind, _) in enumerate(states)
                if kind != "none"
            ],
        }

    def rows(self, record: Record) -> list[Row]:
        now = f"run-{self.reviewer.runs}"
        return [
            Row(
                entry["read_at"] == now,
                cast(list[str], entry["passes"]),
                [str(d["relied"]) for d in look_passes.entry_disputes(record, entry)],
                cast(str | None, entry.get("carried_from")),
            )
            for entry in cast(list[Record], record["images"])
        ]


@pytest.fixture
def scene(project: Path, reviewer: Reviewer) -> Iterator[Callable[[str, bool], Scene]]:
    yield lambda pattern, same: Scene(project, reviewer, pattern, same)


def carries(scene: Scene, record: Record) -> bool:
    found = look_records.carried_record(scene.project, scene.head, record)
    return found is not None


@pytest.mark.parametrize(("pattern", "same"), KEYS)
def test_each_entry_of_a_run_is_decided_by_its_own_read_at_a_later_head(
    scene: Callable[[str, bool], Scene], pattern: str, same: bool
) -> None:
    at = scene(pattern, same)
    at.capture()
    first = at.run(at.images)
    old, path = at.head, at.path(at.images)
    at.reviewer.repeat = {image.read_bytes() for image in at.images}
    at.change()
    at.capture()
    wrong: list[object] = []
    after: list[After] = []
    for states in cases(len(pattern)):
        record = at.stated(first, states)
        path.write_text(json.dumps(record))
        wanted = [
            Row(False, [old], at.relied(place, state), old)
            if covers(state)
            else Row(
                True,
                [*([old] if state[1] else []), at.head],
                at.relied(place, state),
                None,
            )
            for place, state in enumerate(states)
        ]
        if carries(at, record) != all(map(holds, states)):
            wrong.append((states, "carried_record"))
        found = at.run(at.images)
        if at.rows(found) != wanted:
            wrong.append((states, wanted, at.rows(found)))
        after.append((states, found, wanted))
        at.path(at.images).unlink()
    path.unlink()
    if len(pattern) < 3:
        wrong += wrong_at_the_next_head(at, after)
    assert wrong == []


def wrong_at_the_next_head(at: Scene, after: list[After]) -> list[object]:
    """The rows that differ from the table when each of these records backs one more head; runs of three pictures skip it, since a second head asks each entry the same question."""
    wrong: list[object] = []
    second, path = at.head, at.path(at.images)
    (at.project / "notes.txt").write_text("a change that no picture shows\n")
    at.head = commit(at.project, "notes")
    at.capture()
    for states, record, rows in after:
        path.write_text(json.dumps(record))
        wanted = [
            row._replace(sent=False, carried_from=second)
            if holds(state)
            else row._replace(sent=True, passes=[*row.passes, at.head])
            for state, row in zip(states, rows, strict=True)
        ]
        if carries(at, record) != all(map(holds, states)):
            wrong.append((states, "carried_record of the second record"))
        found = at.run(at.images)
        if at.rows(found) != wanted:
            wrong.append((states, "second", wanted, at.rows(found)))
        at.path(at.images).unlink()
    return wrong


def at_one_head(at: Scene) -> tuple[Record, Path, list[object]]:
    """The clean read at a head where the cited lines moved and the answers are used again before it, with its file and an empty list of wrong rows."""
    at.change()
    at.capture()
    first = at.run(at.images)
    at.reviewer.repeat = {image.read_bytes() for image in at.images}
    return first, at.path(at.images), []


def changes(count: int) -> Iterator[int | None]:
    """The place of the capture record that changed before the rerun, or none, in turn."""
    return itertools.cycle([*range(count), None])


@pytest.mark.parametrize(("pattern", "same"), KEYS)
def test_a_rerun_at_the_same_head_keeps_no_carried_entry_of_that_head(
    scene: Callable[[str, bool], Scene], pattern: str, same: bool
) -> None:
    at = scene(pattern, same)
    first, path, wrong = at_one_head(at)
    for states, changed in zip(cases(len(pattern)), changes(len(pattern))):
        path.write_text(json.dumps(at.stated(first, states)))
        at.capture(changed)
        before = [[at.head] if state[1] else [] for state in states]
        wanted = [
            Row(False, before[place], at.relied(place, state), None)
            if changed is None and covers(state)
            else Row(
                True,
                [*(before[place] if place != changed else []), at.head],
                at.relied(place, state),
                None,
            )
            for place, state in enumerate(states)
        ]
        found = at.run(at.images)
        if at.rows(found) != wanted:
            wrong.append((states, changed, wanted, at.rows(found)))
    assert wrong == []


@pytest.mark.parametrize(("pattern", "same"), KEYS)
def test_each_entry_of_a_run_is_decided_by_its_own_read_beside_a_new_picture(
    scene: Callable[[str, bool], Scene], pattern: str, same: bool
) -> None:
    at = scene(pattern, same)
    first, path, wrong = at_one_head(at)
    new = at.images[0].with_name("new.png")
    new.write_bytes(PNG + b"new")
    at.pixels[new] = 6
    both = [new, *at.images]
    for states, changed in zip(cases(len(pattern)), changes(len(pattern))):
        path.write_text(json.dumps(at.stated(first, states)))
        at.capture(changed)
        wanted = [Row(True, [at.head], [], None)]
        for place, state in enumerate(states):
            held = place != changed and covers(state)
            before = [at.head] if state[1] and place != changed else []
            passes = before if held else [*before, at.head]
            wanted.append(Row(not held, passes, at.relied(place, state), None))
        found = at.run(both)
        if at.rows(found) != wanted:
            wrong.append((states, changed, wanted, at.rows(found)))
        names = [str(e["name"]) for e in cast(list[Record], found["images"])]
        if len(set(names)) != len(names):
            wrong.append((states, changed, names))
        at.path(both).unlink()
    assert wrong == []


def test_a_redrawn_picture_does_not_take_the_dispute_of_its_equal_picture(
    scene: Callable[[str, bool], Scene],
) -> None:
    at = scene("aa", True)
    at.capture()
    first = at.run(at.images)
    states = (("none", True), ("holds", True))
    at.path(at.images).write_text(json.dumps(at.stated(first, states)))
    old = at.head
    at.images[0].write_bytes(PNG + b"drawn again")
    at.reviewer.repeat = {at.images[0].read_bytes()}
    at.change()
    at.capture()
    assert at.rows(at.run(at.images)) == [
        Row(True, [at.head], [], None),
        Row(False, [old], at.relied(1, states[1]), old),
    ]


def test_a_capture_that_changes_back_at_the_same_head_is_sent(
    scene: Callable[[str, bool], Scene],
) -> None:
    at = scene("ab", True)
    at.capture()
    at.run(at.images)
    at.change()
    at.capture(0)
    at.run(at.images)
    at.capture()
    again = [at.images[0]]
    assert [row.sent for row in at.rows(at.run(again))] == [True]
    rows = at.rows(at.run(at.images))
    assert [(row.sent, row.carried_from) for row in rows] == [(True, None)] * 2


@pytest.mark.parametrize("later", [False, True], ids=["same-head", "later-head"])
def test_two_equal_pictures_that_swap_their_captures_are_both_sent(
    scene: Callable[[str, bool], Scene], later: bool
) -> None:
    at = scene("aa", False)
    at.capture()
    at.run(at.images)
    if later:
        at.change()
    one, two = at.images
    at.pixels = {one: at.pixels[two], two: at.pixels[one]}
    at.capture()
    assert [row.sent for row in at.rows(at.run(at.images))] == [True, True]


NOT_COUNTED = ("image-1.png: the label [judgement]", "new in a closing read")
LATER_ON_DEVELOP = ("clean", [NOT_COUNTED])


@pytest.mark.parametrize("rerun", [False, True], ids=["no-rerun", "rerun"])
def test_a_rerun_after_a_disproved_dispute_changes_no_later_verdict(
    scene: Callable[[str, bool], Scene], rerun: bool
) -> None:
    """Invariant R of the plan: develop at `aa1445486` gives the pinned value when no rerun comes before the later head."""
    at = scene("ab", True)
    at.capture()
    disproved: tuple[State, ...] = (("none", True), ("moved", False))
    record = at.stated(at.run(at.images), disproved)
    at.path(at.images).write_text(json.dumps(record))
    if rerun:
        at.run(at.images)
    at.images[0].write_bytes(PNG + b"drawn again")
    at.reviewer.repeat = {at.images[0].read_bytes()}
    (at.project / "notes.txt").write_text("a change that no picture shows\n")
    at.head = commit(at.project, "notes")
    at.capture()
    later = at.run(at.images)
    moved = cast(list[dict[str, str]], later.get("not_counted", []))
    found = [(entry["item"], entry["reason"]) for entry in moved]
    assert (later["outcome"], found) == LATER_ON_DEVELOP
    assert "[judgement]" not in "".join(cast(list[str], later["rules"]))


def develop_record(at: Scene, keys: list[str]) -> Record:
    """The record of a clean read of these pictures as develop writes it at `aa1445486`: these fields and no other."""
    return {
        "reviewer": "claude",
        "fresh_same_agent": False,
        "images": [
            {
                "name": f"image-{n}.png",
                "file": image.name,
                "sha256": look.sha256(image.read_bytes()),
                "read": True,
                "read_at": "2026-12-22T01:29:37Z",
                "inputs": key,
                "picture": f"{image.name} /{image.stem}",
                "passes": [at.head],
            }
            for n, (image, key) in enumerate(zip(at.images, keys, strict=True), 1)
        ],
        "outcome": "clean",
        "rules": [f"{name}: Pass — ok" for name, _ in usability_rules()],
        "details": {f"image-{n}.png": "a card" for n in (1, 2)},
        "session": "session",
        "head": at.head,
        "tree": git(at.project, "rev-parse", "HEAD^{tree}").strip(),
    }


@pytest.mark.parametrize("form", ["own", "develop"])
@pytest.mark.parametrize("swapped", [False, True], ids=["keys", "keys-swapped"])
@pytest.mark.parametrize("changed", [0, 1], ids=["first", "second"])
def test_of_two_equal_pictures_only_the_one_whose_key_changed_is_sent(
    scene: Callable[[str, bool], Scene], form: str, swapped: bool, changed: int
) -> None:
    at = scene("aa", False)
    if swapped:
        one, two = at.images
        at.pixels = {one: at.pixels[two], two: at.pixels[one]}
    at.capture()
    first = at.run(at.images)
    if form == "develop":
        keys = [str(entry["inputs"]) for entry in cast(list[Record], first["images"])]
        at.path(at.images).write_text(json.dumps(develop_record(at, keys)))
    old = at.head
    at.change()
    at.capture(changed)
    assert at.rows(at.run(at.images)) == [
        Row(True, [at.head], [], None)
        if place == changed
        else Row(False, [old], [], old)
        for place in (0, 1)
    ]


@pytest.fixture(params=[False, True], ids=["first-read", "older-read"])
def rerun(
    scene: Callable[[str, bool], Scene], request: pytest.FixtureRequest
) -> tuple[Scene, Record, str]:
    """A second run at one head that holds the first picture back and sends the second one, whose Fail a dispute disproved; the head that read the first picture is this one or an older one."""
    at = scene("ab", True)
    at.capture()
    first = at.run(at.images)
    read = at.head
    if request.param:
        passed: tuple[State, ...] = (("none", True), ("none", False))
        at.path(at.images).write_text(json.dumps(at.stated(first, passed)))
        at.change()
        at.capture()
        first = at.run(at.images)
    entries = cast(list[Record], first["images"])
    unread: list[str] = []
    entries[1]["passes"] = unread
    at.path(at.images).write_text(json.dumps(first))
    record = at.run(at.images)
    assert [row.sent for row in at.rows(record)] == [False, True]
    return at, record, read


def test_a_picture_held_at_its_own_head_keeps_the_pass_of_its_read(
    rerun: tuple[Scene, Record, str],
) -> None:
    at, record, read = rerun
    held, _ = cast(list[Record], record["images"])
    assert look_passes.entry_passes(record, held) == [read]
    old_form = {key: value for key, value in held.items() if key != "passes"}
    own = [read] if read == at.head else []
    assert look_passes.entry_passes(record, old_form) == own
    look_passes.with_cleared(record, at.head, {str(held["name"])})
    assert held["passes"] == [read]


def test_a_picture_held_at_its_own_head_is_an_entry_of_that_head(
    rerun: tuple[Scene, Record, str],
) -> None:
    at, record, read = rerun
    held, sent = cast(list[Record], record["images"])
    assert look_pictures.carried(held) == (read != at.head)
    fail = f"Alignment: Fail — {sent['name']}: the card is cramped Fix: move it."
    failed = {**record, "outcome": "findings", "rules": [fail]}
    assert look_records.failing_images(failed) == {sent["sha256"]}


@pytest.mark.parametrize("opening", ["", "the cards are uneven; "])
def test_a_later_fail_asks_the_same_recheck_with_and_without_a_rerun(
    scene: Callable[[str, bool], Scene], opening: str
) -> None:
    at = scene("ab", True)
    at.capture()
    first = at.run(at.images)
    at.path(at.images).write_text(
        json.dumps(at.stated(first, (("none", True), ("none", False))))
    )
    asked = []
    for record in (first, at.run(at.images)):
        entries = cast(list[Record], record["images"])
        fail = f"{opening}{entries[1]['name']}: {LABEL} [judgement]"
        rules = [f"Alignment: Fail — {fail} Fix: move it."]
        pairs = [
            (f"image-{n}.png", str(entry["file"]), str(entry["sha256"]))
            for n, entry in enumerate(entries, 1)
        ]
        items, _ = look_records.earlier_findings(
            pairs,
            ["Alignment"],
            {},
            look_pictures.Pictures.read(at.project),
            records=[{**record, "outcome": "findings", "rules": rules}],
        )
        asked.append(items)
    frames = "image-1.png, image-2.png" if opening else "image-2.png"
    assert [text.partition(" (frames: ")[2] for _, text in asked[0]] == [f"{frames})"]
    assert asked[1] == asked[0]


def test_a_picture_held_at_its_own_head_is_known_by_its_own_file_name(
    rerun: tuple[Scene, Record, str],
) -> None:
    at, record, read = rerun
    held = cast(list[Record], record["images"])[0]
    known = look_pictures.Pictures.read(at.project)
    assert known.entry(held) == ("part-0.png", "/part-0")
    renamed = {**held, "file": "new.png", "carried_from": at.head}
    [[(_, picture)], _] = known.held([{"images": [renamed]}, record])
    own = "part-0.png" if read == at.head else "part-0.png /part-0"
    assert picture[0] == own


def test_a_dispute_at_a_head_can_name_a_picture_held_from_its_first_run(
    rerun: tuple[Scene, Record, str],
) -> None:
    at, record, read = rerun
    held, sent = cast(list[Record], record["images"])
    passed = [(image, look.sha256(image.read_bytes())) for image in at.images]
    assert look_dispute.image_of(record, str(sent["name"]), passed) == passed[1]
    if read == at.head:
        assert look_dispute.image_of(record, str(held["name"]), passed) == passed[0]
    items = [f"{held['name']}: {LABEL}"]
    entry = {"items": items, "rules": ["Alignment"], "carried_from": at.head}
    disputed = {**record, "disputes": [entry]}
    assert look_dispute.decided_rules(disputed, items) == set()


def test_a_picture_held_at_its_own_head_names_each_head_that_read_or_carried_it(
    rerun: tuple[Scene, Record, str],
) -> None:
    at, record, read = rerun
    held, _ = cast(list[Record], record["images"])
    digest, heads = str(held["sha256"]), list(dict.fromkeys([read, at.head]))
    earlier = [head for head in heads if read != at.head]
    assert held.get("carried_from") == (None if read == at.head else at.head)
    hop = (at.head, digest, held["read_at"])
    assert look_records.legacy_carried_heads(at.project, [hop]) == earlier
    origins = native_ui._record_origins(at.project, record, {digest})
    assert origins == heads[::-1]
    (at.project / "notes.txt").write_text("a change that no picture shows\n")
    at.head = commit(at.project, "notes")
    at.capture()
    later = cast(list[Record], at.run(at.images)["images"])[0]
    assert (later["carried_from"], later["carried_heads"]) == (heads[-1], heads)


def test_the_findings_of_one_capture_do_not_refuse_its_equal_picture(
    scene: Callable[[str, bool], Scene],
) -> None:
    at = scene("aa", True)
    at.findings[at.images[0]] = [{"rule": "text-size", "at": "Chip"}]
    at.capture()
    record = at.run(at.images)
    assert record["outcome"] == "findings"
    assert at.rows(record) == [
        Row(False, [], [], None),
        Row(True, [at.head], [], None),
    ]


def test_each_equal_picture_keeps_its_own_items_that_did_not_count(
    scene: Callable[[str, bool], Scene],
) -> None:
    at = scene("aab", True)
    at.capture()
    first = at.run(at.images)
    items = [
        {"rule": "Alignment", "item": f"image-{n}.png: part {n}", "reason": "old"}
        for n in (1, 2, 3)
    ]
    at.path(at.images).write_text(json.dumps({**first, "not_counted": items}))
    at.change()
    at.capture()
    found = at.run([at.images[place] for place in (2, 1, 0)])
    assert found["not_counted"] == [
        {**items[place], "item": f"image-{n}.png: part {place + 1}"}
        for n, place in enumerate((2, 1, 0), 1)
    ]


@pytest.mark.parametrize("kind", ["none", "holds", "moved", "reused"])
def test_pictures_with_one_name_and_equal_bytes_are_held_back_only_together(
    scene: Callable[[str, bool], Scene], kind: str
) -> None:
    at = scene("a", True)
    at.capture()
    folder = at.images[0].parent
    pair = [folder / name / at.images[0].name for name in ("phone", "tablet")]
    for image in pair:
        image.parent.mkdir()
        image.write_bytes(at.images[0].read_bytes())
    states: tuple[State, ...] = (("none", True), (kind, True))
    first = at.run(pair)
    at.path(pair).write_text(json.dumps(at.stated(first, states)))
    at.change()
    at.capture()
    held = holds(states[1])
    rows = at.rows(at.run(pair))
    assert [row.sent for row in rows] == [not held] * 2
    if held:
        assert [row.disputes for row in rows] == [[], at.relied(1, states[1])]


def test_two_records_of_one_commit_print_one_carry_line(
    scene: Callable[[str, bool], Scene], capsys: pytest.CaptureFixture[str]
) -> None:
    at = scene("ab", True)
    at.capture()
    for image in at.images:
        at.run([image])
    old = at.head
    git(at.project, "commit", "-q", "--allow-empty", "-m", "the same tree")
    at.head = git(at.project, "rev-parse", "HEAD")
    capsys.readouterr()
    at.run(at.images)
    said = capsys.readouterr().out
    line = f"look: carried across an equal tree from {old}: the code is the same."
    assert said.count(line) == 1
