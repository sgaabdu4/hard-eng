"""The refusal of `--gate` for a gate that reads coverage: only the whole check runs the tests gates that write it, in their order and with their test filters."""

import io
from contextlib import redirect_stdout
from pathlib import Path

import ci_jobs
import gate_config
import process_group
from gate_schedule import STATIC_RUN, reads_coverage
from reports import quick_groups


def refuse_reader(
    root: Path,
    name: str,
    languages: ci_jobs.LanguageFilter,
    mode: tuple[bool, bool, bool],
) -> None:
    """Refuse `--gate` of a gate that reads coverage in this run, with the whole-check command that runs it; the name resolves as the run resolves it, through the language filter, the quick or static selection and the selector, and a name that is not one gate is left to the run's selector. It counts no install as done, so a lockfiles or generated gate with a coverage report is refused even where the quick run would skip it as installed."""
    quick, static, combined = mode
    try:
        config = gate_config.parse_config(
            gate_config.kept_text(root / "hard-eng.gates.json")
        )
        every = gate_config.config_groups(config)
        ci_owned = process_group.leaves_full_check_to_ci(root, quick, False, None, name)
        with redirect_stdout(io.StringIO()):
            chosen = ci_jobs.language_groups(every, languages, config["packages"])
            selection = quick_groups(
                root, chosen, quick, frozenset(), static, ci_owned, combined
            )
        kept = process_group.select_gate(selection, name, None, config["packages"])
    except ValueError:
        return
    for group in kept:
        for gate in group["checks"]:
            if reads_coverage(gate) and not STATIC_RUN.is_set():
                ci = process_group.leaves_full_check_to_ci(root, False, False, None)
                whole = process_group.replay([], ci)
                raise ValueError(
                    f"--gate {group['path']}/{gate['name']} reads the coverage that "
                    "the tests gates of the whole check write, so only the whole "
                    f"check judges it. Run `{whole}`."
                )
