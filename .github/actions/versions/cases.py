"""The cases of the comparison: those of the judge, those that a change adds, and those that a person took out."""

from __future__ import annotations

from typing import NotRequired, TypedDict


class Trial(Exception):
    pass


class Repository(TypedDict):
    name: str
    language: str
    url: str
    tag: str
    changes: int
    prepare: NotRequired[list[str]]
    commit: NotRequired[str]


class Fault(TypedDict):
    id: str
    languages: list[str]
    rules: list[str]
    file: str
    text: str
    is_added: NotRequired[bool]
    renamed: NotRequired[list[str]]


class Cases(TypedDict):
    repositories: list[Repository]
    faults: list[Fault]
    refused: list[str]
    allowed: list[str]


def added(held: list[str], more: list[str]) -> list[str]:
    if gone := [one for one in held if one not in more]:
        raise Trial(f"the change takes away the command {gone[0]!r}")
    return held + [one for one in more if one not in held]


def with_more(held: Cases, more: Cases) -> Cases:
    """The cases of the judge with those that a change adds. It takes none away. A project that it adds is judged from the next version on, because a project comes with commands."""
    for one in held["repositories"]:
        if one not in more["repositories"]:
            raise Trial(
                f"the change takes away or alters the repository {one['name']}. It can only add one"
            )
    own = {fault["id"]: fault for fault in more["faults"]}
    faults: list[Fault] = []
    for fault in held["faults"]:
        now = own.pop(fault["id"], None)
        if (
            now is None
            or now | {"rules": fault["rules"]} != fault
            or not set(fault["rules"]) <= set(now["rules"])
        ):
            raise Trial(
                f"the change takes away or alters the planted fault {fault['id']}. It can only add cases and names of a rule"
            )
        faults.append(
            {**fault, "renamed": [rule for rule in now["rules"] if rule not in fault["rules"]]}
        )
    faults += [{**fault, "is_added": True} for fault in own.values()]
    refused, allowed = (
        added(held["refused"], more["refused"]),
        added(held["allowed"], more["allowed"]),
    )
    return {**held, "faults": faults, "refused": refused, "allowed": allowed}


def without(cases: Cases, retired: list[str]) -> Cases:
    return {
        **cases,
        "faults": [fault for fault in cases["faults"] if fault["id"] not in retired],
        "refused": [one for one in cases["refused"] if one not in retired],
        "allowed": [one for one in cases["allowed"] if one not in retired],
    }
