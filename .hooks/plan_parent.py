"""A step plan names its parent plan; the parent closes only after every step."""

import json
import re
from collections.abc import Callable, Mapping
from pathlib import Path, PurePosixPath

from gate_config import JsonObject

GATES_FILE = "hard-eng.gates.json"
ASKS_COMPLETE = "; this check requires Complete"
NEWER_CHECK = "Hard Eng: a check that started after your last edit holds this checkout's lock, so it checks these changes. Read its exit notice + fix its findings. Don't claim done before it passes."
PARENT_LINE = re.compile(r"(?m)^Parent:[ \t]*(.*?)[ \t]*$")


def header(path: Path) -> str:
    return path.read_text().split("\n## ", 1)[0]


def parent_name(path: Path) -> str | None:
    found = PARENT_LINE.findall(header(path))
    if len(found) > 1:
        raise ValueError("plan needs one 'Parent:' line at most")
    if found and not found[0]:
        raise ValueError("'Parent:' needs the parent plan's path")
    return found[0] if found else None


def find_plan(root: Path, name: str) -> Path | None:
    from plans import plan_files

    wanted = PurePosixPath(name).as_posix().lower()
    return next(
        (
            path
            for path in plan_files(root)
            if path.relative_to(root).as_posix().lower() == wanted
        ),
        None,
    )


def parent_problem(root: Path, path: Path, changed: set[str], base: str) -> None:
    """Raise when the plan's Parent line is wrong, or when a parent closes before its steps. `changed` holds the files that differ from `base`."""
    from plans import header_status

    name = parent_name(path)
    if name is None:
        return close_problem(root, path)
    parent = find_plan(root, name)
    if parent is None or parent == path:
        raise ValueError(f"Parent {name} is not a plan; name an existing plan")
    if not path.parent.is_relative_to(parent.parent) or path.parent == parent.parent:
        raise ValueError(f"Parent {name} must sit above this plan's folder")
    if parent_name(parent) is not None:
        raise ValueError(f"Parent {name} has its own Parent; steps have one level")
    if not no_screen_step(root, name, (parent, path), (changed, base)):
        status_problem(
            name, header_status(parent.read_text()), header_status(path.read_text())
        )


class MissingJourneys(ValueError):
    """A changed plan with no `Journeys:` line; one plan check names every such plan."""


def each_stage(
    paths: list[Path], stage: Callable[[Path], str], note: str
) -> dict[Path, str]:
    """The stage of each plan; every plan with no `Journeys:` line is named, and of the other faults only the first; a hook run, which never reads that line, stops at its first fault."""
    from plan_runs import plan_rules_run

    stages: dict[Path, str] = {}
    faults: list[str] = []
    other = False
    for path in paths:
        try:
            stages[path] = stage(path)
        except ValueError as error:
            journeys = isinstance(error.__cause__, MissingJourneys)
            if journeys or not other:
                faults.append(f"{error}{note}")
            other = other or not journeys
            if other and not plan_rules_run():
                break
    if faults:
        raise ValueError("\n".join(faults))
    return stages


def scope_problem(root: Path, path: Path, changed: set[str], base: str) -> None:
    """The checks that read the files the change touches: the Parent line, and with a local stack the `Journeys:` line."""
    from plan_runs import plan_rules_run

    parent_problem(root, path, changed, base)
    if plan_rules_run():
        from local_stack_layout import plan_stack_root

        if plan_stack_root(path):
            from plan_e2e import journey_line_problem

            journey_line_problem(root, path, changed)


def waits_on_design_only(root: Path, parent: Path) -> bool:
    """A Draft plan that would be Ready but for its design proof: judged as a Ready plan, its every fault is a `ux_reference` fault."""
    from plan_runs import active_plan_errors
    from plans import _parse_sections, _validate_ready_shipping, header_status

    content = parent.read_text()
    try:
        if header_status(content) != "Draft":
            return False
        sections, errors = _parse_sections(content)
        errors += active_plan_errors(parent, content, sections, "Ready", changed=True)
        _validate_ready_shipping(root, parent)
    except (ValueError, KeyError):
        return False
    return bool(errors) and all(error.startswith("ux_reference:") for error in errors)


def screen_patterns(root: Path, scope: tuple[set[str], str], waits: str) -> list[str]:
    """The patterns that name the screen files, now and at the base when the change edits them: a change cannot take a screen file out of the list that judges it."""
    from capture_fresh import ui_patterns
    from shipping import ShippingError, git

    patterns = ui_patterns(root)
    if not patterns:
        raise ValueError(
            f"{waits}; a step may go ahead of that proof only when shipping.ui_paths "
            "in hard-eng.gates.json names the screen files, so the check can see "
            "that the step shows no screen"
        )
    changed, base = scope
    if GATES_FILE not in changed:
        return patterns
    try:
        earlier = git(root, "show", f"{base}:{GATES_FILE}")
    except ShippingError:
        return patterns
    try:
        shipping = json.loads(earlier).get("shipping", {})
        return patterns + [str(item) for item in shipping.get("ui_paths", [])]
    except (ValueError, AttributeError, TypeError):
        raise ValueError(
            f"{waits}; the list of screen files at the base cannot be read, "
            "so the check cannot see that the step shows no screen"
        ) from None


def no_screen_step(
    root: Path, name: str, plans: tuple[Path, Path], scope: tuple[set[str], str]
) -> bool:
    """Whether the step may go ahead of its parent's design proof: the step claims no screen and the change touches no screen file. A change that touches one, and a project that names no screen files, are refused here."""
    from plans import NOT_APPLICABLE_WITH_REASON, plan_sections
    from ui_proof import matches

    parent, step = plans
    try:
        claim = plan_sections(step.read_text(), allow_placeholders=True)["ux_reference"]
    except (ValueError, KeyError):
        return False
    if not NOT_APPLICABLE_WITH_REASON.fullmatch(
        claim.strip()
    ) or not waits_on_design_only(root, parent):
        return False
    waits = f"Parent {name} is Draft and waits on its design proof"
    patterns = screen_patterns(root, scope, waits)
    shown = sorted(
        item
        for item in scope[0]
        if matches(item, patterns)
        or PurePosixPath(item).name.startswith("tailwind.config.")
    )
    if shown:
        raise ValueError(
            f"{waits}; this change changes what users see ({shown[0]}), so it "
            "waits for that proof too"
        )
    return True


def rides_on_steps(root: Path, path: Path) -> bool:
    """A Draft plan that waits only on its design proof while one of its steps is Ready or Complete: the steps carry the work, so the plan holds no turn and no build."""
    from plans import header_status

    try:
        return waits_on_design_only(root, path) and any(
            header_status(step.read_text()) in {"Ready", "Complete"}
            for step in steps(root, path)
        )
    except ValueError:
        return False


def carried_by_steps(
    root: Path, paths: list[Path], building: Callable[[str], bool]
) -> dict[Path, str]:
    """The plan texts that stand for the work in hand: a Draft parent that rides on its steps gives way to those of them that are in the middle of their build."""
    carried: dict[Path, str] = {}
    for path in paths:
        if not rides_on_steps(root, path):
            carried[path] = path.read_text()
            continue
        for step in steps(root, path):
            if building(text := step.read_text()):
                carried[step] = text
    return carried


def design_notice(
    root: Path, path: Path, errors: list[str], stuck: bool
) -> tuple[str, bool]:
    """The notice of a Draft plan, and whether it holds the turn. A plan whose only fault is its design proof says what need not wait."""
    notice = "; ".join(errors)
    only_design = all(error.startswith("ux_reference:") for error in errors)
    if not stuck or not only_design or not waits_on_design_only(root, path):
        return notice, stuck
    if rides_on_steps(root, path):
        return f"{notice} (its steps that show no screen go on)", False
    hint = (
        "steps that show no screen need not wait: give each a step plan "
        "with a `Parent:` line and `ux_reference: N/A — <reason>`"
    )
    return f"{notice} ({hint})", True


def status_problem(name: str, parent: str, step: str) -> None:
    if parent not in {"Ready", "Complete"}:
        raise ValueError(f"Parent {name} is {parent}; it must be Ready or Complete")
    if parent == "Complete" and step != "Complete":
        raise ValueError(
            f"Parent {name} is Complete; this step is {step} and must not be open"
        )


def steps(root: Path, parent: Path) -> list[Path]:
    """The plans below the parent's folder whose Parent line names it."""
    from plans import plan_files

    return [
        step
        for step in plan_files(root)
        if step.is_relative_to(parent.parent)
        and step.parent != parent.parent
        and (named := parent_name(step))
        and find_plan(root, named) == parent
    ]


def may_ride_along(
    root: Path, path: Path, status: str, judged: Mapping[Path, str], stage: str
) -> bool:
    """A Draft claims no implementation; a Ready parent holds the open steps."""
    from plans import STAGES

    return status == "Draft" or (
        status == "Ready"
        and any(
            STAGES.index(judged[step]) >= STAGES.index(stage)
            for step in steps(root, path)
            if step in judged
        )
    )


def named_parents(texts: Mapping[str, str]) -> set[str]:
    """The plans among the texts that another plan below their folder names as its parent."""
    from plans import is_plan_path

    held = {PurePosixPath(name).as_posix().lower(): name for name in texts}
    found: set[str] = set()
    for name, text in texts.items():
        if not is_plan_path(Path(name)):
            continue
        for line in PARENT_LINE.findall(text.split("\n## ", 1)[0]):
            parent = held.get(PurePosixPath(line).as_posix().lower())
            if (
                parent
                and parent != name
                and PurePosixPath(name).parent.is_relative_to(
                    PurePosixPath(parent).parent
                )
            ):
                found.add(parent)
    return found


def changed_parents(root: Path, changed: set[str]) -> set[str]:
    """The changed plans that another changed plan names as its parent: only a changed step makes the tick rule ask its parent for ticks. A step sits below its parent's folder, so a change with no changed plan below another's folder reads no plan text."""
    from plans import is_plan_path

    names = [
        name
        for name in changed
        if name[-7:].lower() == "plan.md" and is_plan_path(Path(name))
    ]
    folders = {name.rpartition("/")[0] for name in names}
    for folder in folders:
        while folder:
            folder = folder.rpartition("/")[0]
            if folder in folders:
                return named_parents(
                    {
                        name: (root / name).read_text()
                        for name in names
                        if (root / name).is_file()
                    }
                )
    return set()


def close_problem(root: Path, path: Path) -> None:
    from plans import header_status

    if header_status(path.read_text()) != "Complete":
        return
    for step in steps(root, path):
        status = header_status(step.read_text())
        if status != "Complete":
            raise ValueError(
                f"step {step.relative_to(root)} is {status}; "
                "a parent closes after every step is Complete"
            )


def building(text: str) -> bool:
    from plans import field, header_status, plan_sections

    sections = plan_sections(text, allow_placeholders=True)
    return (
        header_status(text) == "Ready"
        and field(sections["Verification"], "Result") == "Pending"
    )


def waits_outside(text: str) -> bool:
    """A Ready plan whose open checkbox lines, the ones a Complete plan refuses, each name an issue, PR or merge request."""
    from plans import CHECKBOX_LABEL, header_status

    open_lines = [
        line
        for line in text.splitlines()
        if (box := CHECKBOX_LABEL.match(line)) and box[1].lower() != "x"
    ]
    return (
        header_status(text) == "Ready"
        and bool(open_lines)
        and all(names_outside(line) for line in open_lines)
    )


def names_outside(line: str) -> bool:
    links = line.translate(str.maketrans("()<>`", "     ")).split()
    return any(part[:1].isdigit() for part in line.split("#")[1:]) or any(
        names_issue(link) for link in links if link.startswith("https://")
    )


def names_issue(link: str) -> bool:
    """A GitHub `host/owner/repo/issues|pull/N` link, or a GitLab `.../-/issues|merge_requests/N` one."""
    parts = link.partition("#")[0].partition("?")[0].rstrip("/.,;:").split("/")
    if len(parts) < 7 or not parts[-1].isdigit():
        return False
    github = len(parts) == 7 and parts[-2] in {"issues", "pull"}
    return github or (parts[-3] == "-" and parts[-2] in {"issues", "merge_requests"})


def judged_scope(root: Path, base: str) -> set[str]:
    """The plans that the check judges against this base, picked as the check picks them."""
    from change_size import judged_plans
    from gate_config import changed_files

    changed = changed_files(root, base) or set()
    return {
        str(path.relative_to(root)) for path in judged_plans(root, base, changed)[2]
    }


def mid_build(text: str) -> bool:
    return building(text) or waits_outside(text)


def stop_stage(root: Path, changed: set[str], history: bool = False) -> str | None:
    """The lowest stage of the unfinished plans when each is mid-build, waits outside or, with `history`, came unchanged with the branch; None asks for Complete."""
    from plans import STAGES, header_status, plan_files, plan_status

    paths = plan_files(root)
    if not paths:
        return None
    selected = [path for path in paths if str(path.relative_to(root)) in changed]
    try:
        carried = carried_by_steps(root, selected or paths, mid_build)
        active = {
            path: text
            for path, text in carried.items()
            if plan_status(text) not in {None, "Complete"}
        }
        if not active:
            return None
        rest = [path for path, text in active.items() if not mid_build(text)]
        if rest and history:
            from plan_waits import inherited

            rest = sorted(set(rest) - inherited(root, rest))
        if rest:
            return None
        return min(map(header_status, active.values()), key=STAGES.index)
    except (OSError, ValueError, KeyError):
        return None


def own_stage_rerun(
    scope: tuple[Path, str],
    run: Callable[[Path, str, str | None], tuple[int, str]],
    first: tuple[int, str],
) -> tuple[str | None, int, str]:
    """After a Complete refusal, plans that the branch took unchanged run the check again at their own stage."""
    if stage := stop_stage(scope[0], judged_scope(*scope), history=True):
        return stage, *run(*scope, stage)
    return None, *first


def check_after_edits(root: Path, lock: str, names: list[str]) -> bool:
    """The check that holds the lock started after the last change of each changed file, its mode too; a deleted file's last change is its folder's."""
    from process_group import lock_time

    if (started := lock_time(lock)) is None or not names:
        return False
    for name in names:
        path = root / name
        while not path.exists(follow_symlinks=False) and path != root:
            path = path.parent
        if path.lstat().st_ctime_ns >= started:
            return False
    return True


def held_lock_reply(
    root: Path,
    held: tuple[str, list[str], Path | None],
    building: str | None,
    decisions: Callable[[Path, list[str], Path | None], str],
) -> JsonObject:
    """The Stop's reply while another check holds the lock: a pass when that check started after each edit, else a block naming the check to start."""
    lock, names, state = held
    if check_after_edits(root, lock, names):
        if shown := decisions(root, names, state):
            return {"decision": "block", "reason": NEWER_CHECK + shown}
        return {"systemMessage": NEWER_CHECK}
    step = f"check --plan-stage {building}" if building else "check"
    return {
        "decision": "block",
        "reason": f"Hard Eng: another Hard Eng check holds this checkout's lock, and it may have started before your last edit, so this turn's changes are not checked. Start `python3 .hooks/hard-eng.py {step}` in the background (it waits its turn) + read its exit notice. Don't claim done.",
    }
