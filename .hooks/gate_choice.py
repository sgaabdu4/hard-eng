"""Choose the gates a check run starts: the quick and static sets, and the gates left to CI."""

from collections.abc import Callable
from pathlib import Path

from gate_config import Gate, Group
from gate_schedule import (
    CI_LEAVES,
    QUICK_ROLES,
    STATIC_ROLES,
    left_to_ci,
    needs_coverage,
)


def quick_groups(
    root: Path,
    groups: list[Group],
    quick: bool = True,
    installed: frozenset[str] = frozenset(),
    static: bool = False,
    ci_owned: bool = False,
) -> list[Group]:
    (CI_LEAVES.set if ci_owned else CI_LEAVES.clear)()
    if not quick:
        return leave_to_ci(groups) if ci_owned else groups
    from process_group import INSTALL_ROLES, install_key

    roles = STATIC_ROLES if static else QUICK_ROLES

    chosen: list[Group] = [
        {
            **group,
            "checks": [
                gate
                for gate in group["checks"]
                if gate.get("role") in roles
                or (
                    gate.get("role") in INSTALL_ROLES
                    and install_key(group) not in installed
                )
            ],
        }
        for group in groups
    ]
    if not static:
        return chosen
    kept, left = leave_out(
        chosen, lambda group, gate: needs_coverage(gate, root, root / group["path"])
    )
    if left:
        print(
            "Hard Eng: --static left out "
            + ", ".join(f"{group['path']}/{gate['name']}" for group, gate in left)
            + ": each needs the coverage that the tests gate writes. "
            "Run `check --full` to run them.",
            flush=True,
        )
    return kept


def leave_out(
    groups: list[Group], leaves: Callable[[Group, Gate], bool]
) -> tuple[list[Group], list[tuple[Group, Gate]]]:
    """The groups without the gates that `leaves` matches, and those gates."""
    left: list[tuple[Group, Gate]] = []
    kept: list[Group] = []
    for group in groups:
        stays = []
        for gate in group["checks"]:
            if leaves(group, gate):
                left.append((group, gate))
            else:
                stays.append(gate)
        kept.append({**group, "checks": stays})
    return kept, left


def leave_to_ci(groups: list[Group]) -> list[Group]:
    """The groups without the gates that CI runs; one printed line names those gates."""
    kept, left = leave_out(groups, lambda _, gate: left_to_ci(gate))
    if left:
        print(
            "Hard Eng: the full check is left to CI. These gates did not run here: "
            f"{', '.join(dict.fromkeys(gate['name'] for _, gate in left))}. CI runs them on the PR. "
            "Use --full to run them here.",
            flush=True,
        )
    return kept
