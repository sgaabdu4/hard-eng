"""The refusal of `--gate` for a gate that reads coverage: only the whole check runs the tests gates that write it, in their order and with their test filters."""

import io
from contextlib import redirect_stdout
from pathlib import Path

import ci_jobs
import gate_config
import process_group
from gate_schedule import reads_coverage


def refuse_reader(root: Path, name: str, languages: ci_jobs.LanguageFilter) -> None:
    """Refuse `--gate` of a coverage reader with the whole-check command that runs it; the name resolves as the run resolves it, after the language filter, and a name that is not one gate is left to the run's selector."""
    try:
        config = gate_config.parse_config(
            gate_config.kept_text(root / "hard-eng.gates.json")
        )
        every = gate_config.config_groups(config)
        with redirect_stdout(io.StringIO()):
            chosen = ci_jobs.language_groups(every, languages, config["packages"])
        kept = process_group.select_gate(chosen, name, None, config["packages"])
    except ValueError:
        return
    for group in kept:
        for gate in group["checks"]:
            if reads_coverage(gate):
                ci = process_group.leaves_full_check_to_ci(root, False, False, None)
                whole = process_group.replay([], ci)
                raise ValueError(
                    f"--gate {group['path']}/{gate['name']} reads the coverage that "
                    "the tests gates of the whole check write, so only the whole "
                    f"check judges it. Run `{whole}`."
                )
