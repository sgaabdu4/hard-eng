"""The refusal of `--gate` for a gate that reads coverage, and the rerun line of such a gate: only the whole check runs the tests gates that write it, in their order and with their test filters."""

import shlex
from contextlib import AbstractContextManager
from pathlib import Path

import process_group
from gate_config import GateConfig, config_groups
from gate_schedule import reads_coverage
from project_files import keep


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


def print_reader_rerun(output_lock: AbstractContextManager[object], note: str) -> None:
    """The whole-check command for a failed coverage reader, with the run's base and its `--full`."""
    base = keep("references", ("freshness base",), lambda: (Path(), ""))[1]
    suffix = f" --base {shlex.quote(base)}" if base else ""
    full = keep("references", ("full check",), lambda: "")
    with output_lock:
        print(f"Rerun: {process_group.CHECK_CMD}{full}{suffix}", flush=True)
        if note:
            print(note, flush=True)
