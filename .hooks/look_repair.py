"""The one correction of a look answer that code refuses for its form: the same reviewer gets its own answer and the refusal back, with no picture, and gives the answer again."""

import tempfile
from collections.abc import Callable
from pathlib import Path

from look_answer import FRAME, answer_lines
from look_reviewer import folder_proof, run_reviewer

type Judged = tuple[str, list[str], dict[str, str]]

ITEM_REFUSAL = "not done: `"
PROMPT = (
    "Your answer to a design review was refused by a code check, and no image is "
    "available now. Do not open any file. The refusal was:\n{refusal}\n\nYour answer was:\n"
    "{answer}\n\nGive the whole answer again, with the same rule lines, Image lines and "
    "VERDICT line. Change only what the refusal names; keep every other line as it is."
)


def repaired(
    reviewer: str,
    root: Path | None,
    answer: str,
    judged: Callable[[str], Judged],
) -> tuple[str, Judged]:
    """The answer and its judgement. After a refusal of the answer's form, not of unopened images, one corrected answer of the same reviewer, judged the same way; the refusal of that answer stands when it fails too."""
    first = judged(answer)
    if not first[0].startswith("not done") or "did not open" in first[0]:
        return answer, first
    with tempfile.TemporaryDirectory(prefix="hard-eng-look-fix-") as temporary:
        folder = Path(temporary).resolve()
        prompt = PROMPT.format(refusal=first[0], answer=answer)
        result, _, failed = run_reviewer(reviewer, folder, prompt, root)
        text = (
            ""
            if failed or result is None
            else folder_proof(reviewer, result.stdout, folder)[2]
        )
    return (text, judged(text)) if text.strip() else (answer, first)


def kept_frames(
    refusal: str, answer: str, names: list[str], earlier: list[tuple[str, str]]
) -> list[str]:
    """The frames that a refused answer leaves unnamed: none unless the refusal is about one item, and then each frame that no Fail line of the answer and no earlier Fail names. A refusal of the whole answer, such as a skipped rule, keeps none."""
    if not refusal.startswith(ITEM_REFUSAL):
        return []
    named = {
        frame
        for line in (
            *answer_lines(answer.strip().splitlines()),
            *(t for _, t in earlier),
        )
        if "Fail" in line
        for frame in FRAME.findall(line)
    }
    return [name for name in names if name not in named]
