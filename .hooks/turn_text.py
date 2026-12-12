"""The end of a turn: a last message that asks the person to click, merge or reply, asks more than one question, offers a step it can do or offers a skip the person did not name hands work back to the person; so does a plan line that this session adds with a user skip that quotes none of the person's words. The rules load only when a word that they need is there."""

import os
from functools import partial
from pathlib import Path

from gate_config import JsonObject

REVIEWER = "HARD_ENG_REVIEWER"
HANDS = ("click", "tap", "merge", "reply", "respond")
WORDS = (*HANDS, "let me know", "waiv", "n/a", "excluded by")
OFFERS = (
    "want me",
    "want us",
    "like me",
    "should i",
    "should we",
    "shall i",
    "shall we",
    "ok if",
    "ok to",
    "okay if",
    "okay to",
    "can i go",
)


def judged(lowered: str) -> bool:
    """True when the message holds a word that a rule needs: more than one question mark, a click, merge or reply word, a skip word, or a question with an offer."""
    return (
        lowered.count("?") > 1
        or any(word in lowered for word in WORDS)
        or ("?" in lowered and any(word in lowered for word in OFFERS))
    )


def last_message(payload: JsonObject) -> str:
    for key in ("last_assistant_message", "lastAssistantMessage", "finalModelOutput"):
        if isinstance(value := payload.get(key), str):
            return value
    return ""


def with_turn_problems(
    payload: JsonObject,
    output: JsonObject,
    root: Path | None = None,
    session: tuple[str, list[str]] | None = None,
) -> JsonObject:
    """The Stop response with the problems of the turn added: a block keeps its reason and gets these after it; a pass becomes a block. A reviewer that Hard Eng starts reports to Hard Eng, not to the person. `session` is the session base and the files the session changed."""
    if os.environ.get(REVIEWER):
        return output
    message = last_message(payload)
    lowered = message.lower()
    plans = (
        [name for name in session[1] if name.lower().endswith("plan.md")]
        if session
        else []
    )
    asked = judged(lowered)
    if not plans and not asked:
        return output
    from person_words import cited_words, person_in, refused_in
    from turn_rules import FIX, plan_problems, turn_problems

    person = partial(person_in, payload)
    problems = (
        turn_problems(message, person, partial(refused_in, payload)) if asked else []
    )
    if root is not None and session is not None and plans:
        problems += plan_problems(
            root, session[0], plans, person, partial(cited_words, payload)
        )
    if not problems:
        return output
    text = FIX + "\n" + "\n".join(f"- {problem}" for problem in problems)
    if output.get("decision") == "block":
        return {**output, "reason": f"{output.get('reason', '')}\n\n{text}"}
    return {**output, "decision": "block", "reason": text}
