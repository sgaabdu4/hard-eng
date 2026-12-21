"""Which gates a narrowed check keeps: a gate that reads coverage keeps the tests gates of its group, which write that coverage in the same run."""

import process_group
from gate_config import Gate, Group
from gate_schedule import STATIC_RUN, reads_coverage


def select_gate(
    groups: list[Group],
    name: str | None,
    shard: str | None = None,
    all_groups: list[Group] | None = None,
) -> list[Group]:
    """The named gate with its installs, and the tests gates of its group when it reads coverage, then the shard filter; a static run reads no coverage."""
    kept = process_group.select_gate(groups, name, None, all_groups)
    reader = next(
        (
            (group, gate)
            for group in kept
            for gate in group["checks"]
            if reads_coverage(gate)
        ),
        None,
    )
    if name and reader and not STATIC_RUN.is_set():
        if shard:
            home = reader[0]["path"]
            raise ValueError(
                f"--gate {home}/{reader[1]['name']} reads coverage, so it runs with "
                f"the tests gates of {home}, which --shard can leave out. Run it "
                "without --shard."
            )
        kept = [
            with_tests(groups, group, reader[1]) if group is reader[0] else group
            for group in kept
        ]
    return process_group.select_gate(kept, None, shard)


def single_gate_judges(group: Group, gate: Gate) -> bool:
    """`--gate` can judge this gate: it reads no coverage, or its group has a tests gate that writes the coverage in the same run."""
    return not reads_coverage(gate) or any(
        other.get("role") == "tests" for other in group["checks"]
    )


def with_tests(groups: list[Group], kept: Group, reader: Gate) -> Group:
    home = next(g for g in groups if any(gate is reader for gate in g["checks"]))
    tests = [gate for gate in home["checks"] if gate.get("role") == "tests"]
    where = f"{home['path']}/{reader['name']}"
    if not single_gate_judges(home, reader):
        raise ValueError(
            f"--gate {where} reads coverage, but {home['path']} has no tests gate "
            "that writes it in this run. Run python3 .hooks/hard-eng.py check to "
            "judge it in the whole check."
        )
    names = " and ".join(f"{home['path']}/{gate['name']}" for gate in tests)
    print(
        f"Hard Eng: --gate {where} reads coverage, so this run also runs {names} first.",
        flush=True,
    )
    chosen = [*tests, *kept["checks"]]
    return {
        **kept,
        "checks": [g for g in home["checks"] if any(g is c for c in chosen)],
    }
