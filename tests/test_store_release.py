"""A store release from codemagic.yaml starts only from the release branch (#1204)."""

from pathlib import Path

import pytest
import whole_project
from release_deploys import RELEASE_HEADER
from release_fixture import WORKFLOW, gates, released_root

released = pytest.fixture(released_root)

IOS = "app_store_connect:\n        submit_to_app_store: true"
TESTFLIGHT = "app_store_connect:\n        submit_to_testflight: true"


def play(track: str, extra: str = "") -> str:
    return f"google_play:\n        track: {track}{extra}"


def guard(condition: str) -> str:
    return f"    when:\n      condition: {condition}\n"


def codemagic(
    publishing: str = IOS,
    events: str = "[push]",
    patterns: tuple[str, ...] = (),
    when: str = "",
) -> str:
    listed = "".join(
        f"        - pattern: {pattern!r}\n          include: {include}\n"
        for pattern, include in (
            (p.removeprefix("!"), "false" if p.startswith("!") else "true")
            for p in patterns
        )
    )
    branches = f"      branch_patterns:\n{listed}" if patterns else ""
    return (
        "workflows:\n  ship:\n    triggering:\n"
        f"      events: {events}\n{branches}{when}"
        f"    scripts:\n      - ./build.sh\n    publishing:\n      {publishing}\n"
    )


def found(root: Path, text: str, base: str = "develop") -> list[str]:
    texts = {"codemagic.yaml": text, "hard-eng.gates.json": gates(base)}
    return [
        hit
        for header, hits in whole_project.workflow_kinds(root, texts, set())
        if header == RELEASE_HEADER
        for hit in hits
    ]


def refusal(way: str) -> str:
    return f"codemagic.yaml: workflow `ship` releases to a store on {way}; only a push to `main` may start it"


@pytest.mark.parametrize(
    ("text", "way"),
    [
        (codemagic(patterns=("develop",)), "a push to `develop`"),
        (codemagic(play("production"), patterns=("develop",)), "a push to `develop`"),
        (codemagic(patterns=("release/*",)), "a push to `release/*`"),
        (codemagic(), "a push to any branch"),
        (codemagic(patterns=("!develop",)), "a push to any branch"),
        (codemagic(events="[pull_request]"), "a pull request"),
        (codemagic(events="[pull_request_labeled]"), "a labeled pull request"),
        (codemagic(events="[tag]"), "a tag"),
        (
            codemagic(
                play(
                    "internal",
                    "\n        release_promotion:\n          track: production",
                ),
                patterns=("develop",),
            ),
            "a push to `develop`",
        ),
        (codemagic(patterns=("*", "!develop")), "a push to any branch but `develop`"),
        (
            codemagic(patterns=("develop",), when=guard('env.CM_BRANCH == "develop"')),
            "a push to `develop`",
        ),
    ],
    ids=[
        "app-store",
        "google-play",
        "glob",
        "no-pattern",
        "only-excludes",
        "request",
        "labeled-request",
        "tag",
        "promotion",
        "all-but-one",
        "another-condition",
    ],
)
def test_a_store_release_from_another_branch_is_a_finding(
    released: Path, text: str, way: str
) -> None:
    assert found(released, text) == [refusal(way)]
    first, move = found(released, text, "main")
    assert first == refusal(way)
    assert "Move to the release flow" in move


def test_a_store_release_with_the_release_branch_as_base_names_the_move(
    released: Path,
) -> None:
    [line] = found(released, codemagic(patterns=("main",)), "main")
    assert line.startswith(
        "codemagic.yaml: workflow `ship` deploys to production, and `shipping.base` is `main`"
    )
    assert "Move to the release flow" in line


def test_a_production_job_and_a_store_release_name_the_move_once(
    released: Path,
) -> None:
    texts = {
        WORKFLOW: (
            "on:\n  push:\n    branches: [main]\njobs:\n  web:\n"
            "    runs-on: ubuntu-latest\n    environment: production\n"
        ),
        "codemagic.yaml": codemagic(patterns=("main",)),
        "hard-eng.gates.json": gates("main"),
    }
    kinds = whole_project.workflow_kinds(released, texts, set())
    lines = [hit for header, hits in kinds if header == RELEASE_HEADER for hit in hits]
    assert [("Move to the release flow" in line) for line in lines] == [True]


@pytest.mark.parametrize(
    "text",
    [
        codemagic(patterns=("main",)),
        codemagic(patterns=("main", "!develop")),
        codemagic(TESTFLIGHT, patterns=("develop",)),
        codemagic(play("internal"), patterns=("develop",)),
        codemagic(play("production", "\n        submit_as_draft: true")),
        codemagic(patterns=("develop",), when=guard('env.CM_BRANCH == "main"')),
        codemagic(events="[tag, pull_request]", when=guard('env.CM_BRANCH == "main"')),
        codemagic(patterns=("*", "!*", "main")),
        codemagic(
            play(
                "internal",
                "\n        release_promotion:\n          track: production"
                "\n          promote_as_draft: true",
            ),
            patterns=("develop",),
        ),
        codemagic().split("    triggering:")[0] + f"    publishing:\n      {IOS}\n",
        "workflows:\n  build:\n    triggering:\n      events: [push]\n    scripts:\n      - ./t.sh\n",
        "workflows: [",
    ],
    ids=[
        "release-from-main",
        "main-with-an-exclude",
        "testflight",
        "internal-track",
        "production-draft",
        "guard-of-main",
        "guard-of-main-on-each-event",
        "a-later-exclude-of-all",
        "promotion-as-draft",
        "started-by-hand",
        "no-publishing",
        "a-file-that-does-not-load",
    ],
)
def test_a_right_store_set_up_passes(released: Path, text: str) -> None:
    assert found(released, text) == []


def test_a_guard_that_is_one_part_of_the_condition_stops_the_other_ways(
    released: Path,
) -> None:
    for condition in (
        'env.CM_BRANCH == "main" && env.CM_PULL_REQUEST != "true"',
        'env.SHIP == "yes" and env.CM_BRANCH == "main"',
    ):
        text = codemagic(events="[tag]", when=guard(condition))
        assert found(released, text) == []
    for condition in (
        'env.CM_BRANCH == "main" || env.SHIP == "yes"',
        'env.CM_BRANCH == "main" && env.SHIP == "a" or env.SHIP == "b"',
        'env.CM_BRANCH != "main" && env.SHIP == "yes"',
    ):
        text = codemagic(events="[tag]", when=guard(condition))
        assert found(released, text) == [refusal("a tag")]


def test_a_guarded_release_with_the_release_branch_as_base_names_the_move(
    released: Path,
) -> None:
    for text in (
        codemagic(when=guard('env.CM_BRANCH == "main"')),
        codemagic(patterns=("*", "!develop")),
    ):
        lines = found(released, text, "main")
        assert "Move to the release flow" in lines[-1]
