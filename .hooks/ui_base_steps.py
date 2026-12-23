"""The printed commands that take a capture again, for the base steps of the local proof."""

from collections.abc import Mapping
from typing import cast


def capture_step(
    head: Mapping[str, object],
    name: str,
    positional: bool,
    lead: int | None = None,
    *,
    ring: str = "",
) -> str:
    import shlex

    route = head.get("route")
    if positional:
        from ui_position import replay_opening

        opening = replay_opening(head)
        route = opening[0] if opening else head.get("manual_start") or route
    name = shlex.quote(name)
    same = "the same start scripts as the head capture"
    scripts = bool(head.get("start_scripts"))
    env = ""
    if scripts:
        from browser import INIT_SCRIPTS

        env = f"with `{INIT_SCRIPTS}` set to {same}, "
    replay = head.get("replay")
    if isinstance(replay, dict) and (replay.get("steps") or replay.get("steps_hash")):
        setup = "the same starting route and steps" if positional else "the same steps"
        if lead is not None:
            setup = (
                f"the same starting route and only the steps before click {lead + 1}"
            )
        return (
            f"{env}run `python3 .hooks/hard-eng.py browser capture --states <file> --session <fresh-name>{ring}` "
            f"using a states file entry named {name} with {setup}, "
            "with `--state <file>` when the page needs a sign-in"
        )
    if (
        head.get("steps")
        or head.get("viewport_height") not in (None, 900)
        or (positional and head.get("manual_start"))
    ):
        steps = ", ".join(map(str, cast(list[object], head.get("steps") or [])))
        actions = f", take the same steps ({steps})" if steps else ""
        opened = (
            f" with {same} (`--init-script <file>` for each, in the same order)"
            if scripts
            else ""
        )
        return (
            f"set a fresh session to {head.get('width')} x {head.get('viewport_height')}, open {route}{opened}{actions}, then run "
            f"`python3 .hooks/hard-eng.py browser measure --session <name> --name {name}{ring}`"
        )
    return (
        f"{env}run `python3 .hooks/hard-eng.py browser capture {shlex.quote(f'<url>{route}')} --session <fresh-name> --name {name}{ring}`, "
        "with `--state <file>` when the page needs a sign-in"
    )
