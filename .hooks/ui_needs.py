"""What a visible web change still needs before the push: each route group's clean capture, then the drift and look checks; read only past the local UI proof's fast path."""

import hashlib
import re
from collections import Counter
from dataclasses import dataclass
from functools import partial
from pathlib import Path

from local_ui_proof import (
    VisibleContext,
    _active_plan_texts,
    _dirty_ui_mtime_ns,
    _local_browser_proof,
    _local_look_problem,
    _opened_sets_problem,
    _unchanged_plans_problem,
    _unchanged_routes,
    evidence_root,
    local_visible_context,
)
from native_ui import is_native_metadata
from project_files import keeping
from ui_plan_owner import (
    owner_lines,
    plans_reference_problem,
    surface_line,
    surface_routes_or_problem,
)
from ui_proof import (
    ROUTE_PARAM,
    UNCHANGED_LINE,
    NewFindings,
    guideline_problem,
    is_native,
    reference_problem,
    reference_section,
)

NOT_SLUG = re.compile(r"[^A-Za-z0-9]+")


@dataclass(frozen=True)
class RouteGroup:
    """One route group that the active plans need a capture of: the clean capture sets of the head with their image hashes, or why there is none."""

    routes: tuple[str, ...]
    name: str
    plans: tuple[str, ...]
    clean: dict[str, set[str]]
    problem: str | None


@dataclass(frozen=True)
class UiEvidence:
    """The route groups of a web change, then the drift and look problems, judged only once every group has a clean capture."""

    head: str
    groups: tuple[RouteGroup, ...]
    drift: str | None = None
    look: str | None = None
    saved_sign_ins: tuple[str, ...] = ()


def saved_sign_ins(evidence: Path) -> tuple[str, ...]:
    """The sign-in states that `browser signin` saved, as paths in the checkout."""
    folder = evidence / ".hard-eng/browser/state"
    return tuple(
        f".hard-eng/browser/state/{path.name}" for path in sorted(folder.glob("*.json"))
    )


def _slug(routes: tuple[str, ...]) -> str:
    if not routes:
        return "after"
    return NOT_SLUG.sub("-", group_page(routes, {}) or routes[0]).strip("-") or "home"


def capture_names(keys: list[tuple[str, ...]]) -> list[str]:
    """The capture name that `look prepare` gives each route group: the page it opens as a slug, with a hash of the group's routes when two groups share that slug."""
    slugs = [_slug(routes) for routes in keys]
    shared = Counter(slugs)
    return [
        slug
        if shared[slug] == 1
        else f"{slug}-{hashlib.sha256(chr(10).join(routes).encode()).hexdigest()[:8]}"
        for slug, routes in zip(slugs, keys, strict=True)
    ]


def group_page(routes: tuple[str, ...], given: dict[str, str]) -> str | None:
    """The page that `look prepare` opens for a group: its first route with no `[name]` part, else the real page given for one of its routes."""
    if not routes:
        return ""
    if plain := [route for route in routes if not ROUTE_PARAM.search(route)]:
        return plain[0]
    return next((given[route] for route in routes if route in given), None)


def prepare_command(groups: list[RouteGroup], saved: tuple[str, ...] = ()) -> str:
    routes = [
        group.routes[0]
        for group in groups
        if group.routes and group_page(group.routes, {}) is None
    ]
    real = "".join(
        f" --route '{route}={ROUTE_PARAM.sub('<value>', route)}'" for route in routes
    )
    state = (
        f" --state {saved[0]}" if len(saved) == 1 else " --state <file>" * bool(saved)
    )
    note = (
        "; a route with a `[name]` part needs a real page, so replace each `<value>`"
        if routes
        else ""
    )
    if len(saved) > 1:
        note += f"; `<file>` is the saved sign-in of the role that sees these pages: {', '.join(saved)}"
    return (
        f"Run `python3 .hooks/hard-eng.py look prepare --url <base url>{state}{real}`: it takes each capture at HEAD, "
        f"then runs `look` once on the set{note}"
    )


def missing_text(
    head: str, missing: list[RouteGroup], saved: tuple[str, ...] = ()
) -> str:
    """Every route group with no clean capture and the look record they need, in one refusal with the command that makes them."""
    from browser import WIDTHS

    widths = f"{', '.join(map(str, WIDTHS[:-1]))} and {WIDTHS[-1]} px"
    lines = [
        f"{number}. Route group {', '.join(group.routes) or 'any page'} ({', '.join(group.plans) or 'no plan names a route'}): "
        f"a clean measured capture at {widths} under one name, `{group.name}`. Now: {group.problem}"
        for number, group in enumerate(missing, start=1)
    ]
    lines.append(
        f"{len(missing) + 1}. A `look` record at {head[:12]} of the new captures."
    )
    return "\n".join(
        [
            f"{len(lines)} items are missing at {head[:12]}:",
            *lines,
            prepare_command(missing, saved),
        ]
    )


def _route_groups(
    root: Path,
    evidence: Path,
    head: str,
    plan_routes: dict[str, tuple[str, ...]],
    dirty_ui: bool,
    min_mtime_ns: int,
    split: bool,
    new_findings: NewFindings,
) -> tuple[RouteGroup, ...]:
    """Each route group with the plans that name it, judged on its own, so one refusal can name every group that lacks a clean capture; a shared library change makes each listed route its own group, as the library rule needs a capture of each."""
    keys: list[tuple[str, ...]]
    if split:
        listed = dict.fromkeys(
            route for found in plan_routes.values() for route in found
        )
        keys = [(route,) for route in listed]
    else:
        keys = [group for group in dict.fromkeys(plan_routes.values()) if group] or [()]
    groups: list[RouteGroup] = []
    for routes, name in zip(keys, capture_names(keys), strict=True):
        clean, problem = _local_browser_proof(
            root,
            evidence,
            head,
            list(routes),
            dirty_ui,
            min_mtime_ns,
            name,
            new_findings,
        )
        plans = tuple(
            plan
            for plan, found in plan_routes.items()
            if found == routes or (split and routes[0] in found)
        )
        groups.append(RouteGroup(routes, name, plans, clean, problem))
    return tuple(groups)


def _native_only_plan(
    root: Path,
    name: str,
    text: str,
    vis_owners: dict[str, list[str]],
    visible: list[str],
    candidates: list[str],
) -> bool:
    if not vis_owners:
        return False
    owned_vis = vis_owners[name]
    vis_set = set(owned_vis)
    owned = list(dict.fromkeys((*owned_vis, *owner_lines(text, candidates))))
    checked = [
        file for file in owned if file in vis_set or not is_native_metadata(file, root)
    ]
    if not checked or not is_native(checked, root):
        return False
    covered = {
        file for other, files in vis_owners.items() if other != name for file in files
    }
    uncovered = [file for file in visible if file not in covered]
    return not uncovered or uncovered == checked or is_native(uncovered, root)


def _web_plan_routes(
    root: Path,
    active: dict[str, str],
    plan_routes: dict[str, tuple[str, ...]],
    visible: list[str],
    candidates: list[str],
) -> tuple[dict[str, tuple[str, ...]], str | None]:
    if all(plan_routes.values()):
        return plan_routes, None
    vis_owners = (
        {name: list(owner_lines(text, visible)) for name, text in active.items()}
        if len(active) > 1
        else {}
    )
    web: dict[str, tuple[str, ...]] = {}
    unread: list[str] = []
    for name, routes in plan_routes.items():
        if not routes and _native_only_plan(
            root, name, active[name], vis_owners, visible, candidates
        ):
            continue
        web[name] = routes
        if not routes and (line := surface_line(active[name])) is not None:
            unread.append(f"{name}: `{line}`")
    if not unread:
        return web, None
    return (
        web,
        "these Surface lines name no route: "
        + "; ".join(unread)
        + "; put each route right after the surface kind, starting with `/`, "
        "as in `Surface: Existing — /settings, rendered by ...`",
    )


def _web_evidence(
    root: Path,
    evidence: Path,
    head: str,
    active: dict[str, str],
    plan_routes: dict[str, tuple[str, ...]],
    visible: list[str],
    candidates: list[str],
    dirty_ui: bool,
    min_mtime_ns: int,
    new_findings: NewFindings,
    point: partial[str],
) -> tuple[UiEvidence | str | None, tuple[RouteGroup, ...], dict[str, tuple[str, ...]]]:
    from ui_drift import library_file, screens_problem
    from ui_regress import regress_problem

    web_routes, problem = _web_plan_routes(
        root, active, plan_routes, visible, candidates
    )
    if problem:
        if (library := library_file(root, visible)) is not None:
            problem += f"; {library} is in the shared UI library, so the plan's Surface must name 2 or more routes"
        return problem, (), web_routes
    if not web_routes and plan_routes:
        return None, (), web_routes
    library = library_file(root, visible) if web_routes else None
    groups = _route_groups(
        root,
        evidence,
        head,
        web_routes,
        dirty_ui,
        min_mtime_ns,
        library is not None,
        new_findings,
    )
    if any(group.problem for group in groups):
        return (
            UiEvidence(head, groups, saved_sign_ins=saved_sign_ins(evidence)),
            groups,
            web_routes,
        )
    routes = sorted({route for group in web_routes.values() for route in group})
    screens = [(list(group.clean), group.plans) for group in groups]
    if drift := screens_problem(
        root,
        head,
        evidence,
        library,
        routes if web_routes else None,
        allow_dirty=dirty_ui,
    ) or regress_problem(root, evidence, screens, active, point):
        return UiEvidence(head, groups, drift=drift), groups, web_routes
    return None, groups, web_routes


def _plan_routes(
    active: dict[str, str], visible: list[str]
) -> tuple[dict[str, tuple[str, ...]], str | None]:
    plan_routes: dict[str, tuple[str, ...]] = {}
    for name, text in active.items():
        if (
            reference_section(text)
            and not UNCHANGED_LINE.match(reference_section(text))
            and reference_problem(text, visible, "", False) is None
        ):
            routes, problem = surface_routes_or_problem(text)
            if problem:
                return {}, f"{name}: {problem}"
            plan_routes[name] = tuple(routes)
    return plan_routes, None


def ui_evidence(
    root: Path, base: str | None, context: VisibleContext | None
) -> UiEvidence | str | None:
    """What the visible UI change still needs: None when nothing, a text for a problem that no capture fixes, else the route groups and the drift and look problems."""
    if context is None:
        return None
    with keeping("records"):
        return _ui_evidence_kept(root, base, context)


def _ui_evidence_kept(
    root: Path, base: str | None, context: VisibleContext
) -> UiEvidence | str | None:
    head, base_branch, patterns, changed, visible, candidates = context
    active = _active_plan_texts(root, base, changed)
    if problem := plans_reference_problem(active, visible):
        return problem
    if problem := guideline_problem(
        root, [name for name in visible if (root / name).is_file()]
    ):
        return problem
    evidence = evidence_root(root)
    dirty_ui, min_mtime_ns = _dirty_ui_mtime_ns(root, patterns, visible)
    unchanged = [
        (ref, _unchanged_routes(text, ref))
        for text in active.values()
        if UNCHANGED_LINE.match(ref := reference_section(text))
    ]
    plan_routes, syntax_problem = _plan_routes(active, visible)
    if syntax_problem:
        return syntax_problem
    if unchanged:
        if problem := _unchanged_plans_problem(
            root, evidence, unchanged, head, base_branch, dirty_ui, min_mtime_ns
        ):
            return problem
        if not plan_routes:
            return None
    from ui_regress import branch_base, old_finder

    point = partial(branch_base, root, base_branch, head)
    new_findings = old_finder(root, evidence, point)
    groups: tuple[RouteGroup, ...] = ()
    if not is_native(list(dict.fromkeys((*visible, *candidates))), root):
        early, groups, plan_routes = _web_evidence(
            root,
            evidence,
            head,
            active,
            plan_routes,
            visible,
            candidates,
            dirty_ui,
            min_mtime_ns,
            new_findings,
            point,
        )
        if early is not None:
            return early
    scopes = [*plan_routes.values(), *(routes for _, routes in unchanged)]
    listed = [route for scope in scopes for route in scope] if all(scopes) else []
    look = _local_look_problem(
        root,
        evidence,
        head,
        [set[str]().union(*group.clean.values()) for group in groups],
        not groups,
        min_mtime_ns,
        lambda opened: _opened_sets_problem(
            root,
            evidence,
            head,
            listed,
            dirty_ui,
            min_mtime_ns,
            opened,
            new_findings,
        ),
    )
    return UiEvidence(head, groups, look=look)


def needs_problem(root: Path, base: str | None, context: VisibleContext) -> str | None:
    """The one refusal for what the change still needs: every route group with no clean capture and the look record, then drift, then the look problem."""
    found = ui_evidence(root, base, context)
    if not isinstance(found, UiEvidence):
        return found
    if missing := [group for group in found.groups if group.problem]:
        return missing_text(found.head, missing, found.saved_sign_ins)
    if found.look and found.groups:
        return f"{found.look}\n{prepare_command([])}"
    return found.drift or found.look


def head_evidence(root: Path) -> UiEvidence | str | None:
    """What the change still needs at HEAD against the base branch, for `look prepare`."""
    return ui_evidence(root, None, local_visible_context(root, None))
