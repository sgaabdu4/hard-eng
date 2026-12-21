"""The refusal of `--gate` for a gate that reads coverage: only the whole check runs the tests gates that write it, in their order and with their test filters."""

from pathlib import Path

import process_group
from gate_config import Gate, GateConfig, Group, config_groups
from gate_schedule import reads_coverage


def refuse_reader(root: Path, config: GateConfig, name: str) -> None:
    """Refuse `--gate` of a coverage reader with the whole-check command that runs it; a name that is not one gate is left to the selector."""
    try:
        kept = process_group.select_gate(config_groups(config), name)
    except ValueError:
        return
    for group in kept:
        for gate in group["checks"]:
            if reads_coverage(gate):
                ci = process_group.leaves_full_check_to_ci(root, False, False, None)
                raise ValueError(
                    f"--gate {group['path']}/{gate['name']} reads the coverage that "
                    "the tests gates of the whole check write, so only the whole "
                    f"check judges it. Run `{process_group.CHECK_CMD}"
                    f"{' --full' if ci else ''}`."
                )


def single_gate_judges(group: Group, gate: Gate) -> bool:
    """`--gate` can judge this gate: it reads no coverage, or its group has a tests gate that writes the coverage in the same run."""
    return not reads_coverage(gate) or any(
        other.get("role") == "tests" for other in group["checks"]
    )
