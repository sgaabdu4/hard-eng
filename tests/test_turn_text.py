"""The last message of a turn must not hand work back to the person: clicks, merges, replies, many questions and offered steps."""

import json
import sys
from pathlib import Path

import agent_hooks
import pytest
import turn_rules
import turn_text
from conftest import commit
from gate_config import JsonObject, JsonValue
from test_stop_checks import install_check


@pytest.mark.parametrize(
    ("message", "problem"),
    [
        (
            "Ready. Click Rebase and merge on the PR page.",
            "to click a control, to merge",
        ),
        ("Reply once you click Enable HTTPS.", "to click a control, to merge"),
        (
            "Click Create in the browser tab, then reply `done`.",
            "to click a control, to merge",
        ),
        (
            "Checks are green. Please merge the PR when you can.",
            "to click a control, to merge",
        ),
        ("Tell me once you have merged.", "to click a control, to merge"),
        (
            "Tests pass. Reply go to approve the merge of PR 12.",
            "to click a control, to merge",
        ),
        ("Which order do you prefer? A or B?", "asks 2 questions"),
        ("Want me to tick the 2 done items?", "offers a step"),
        ("Fixed two of three. Should I fix the lint too?", "offers a step"),
        ("Let me know if you want me to update the notes.", "offers a step"),
    ],
)
def test_a_message_that_hands_work_back_fails(message: str, problem: str) -> None:
    assert problem in " ".join(turn_rules.turn_problems(message))


@pytest.mark.parametrize(
    "message",
    [
        "Click Sign in, then enter the code from your phone.",
        "Click Pay to confirm the payment of 20 pounds.",
        "Paste the API key in the prompt, then reply `done`.",
        "Should I delete the production database? It cannot be undone.",
        "Tests pass. Do you approve the merge of PR 12?",
        "I merged the PR. Then clicked nothing else.",
        "Click handlers now debounce, and tap targets are 44 px.",
        'You asked "why dont you click on stuff?" and "what next?". I did it.',
        "> Should I proceed?\n\nI went on and finished.",
        "See https://example.com/a?b=1 and https://example.com/c?d=2 for details.",
        "```\nwhy?\nwhat?\n```\nDone. One question: which day suits the client?",
        "The reply text is shorter now. Response times are unchanged.",
        "Done; nothing waits on you.",
        "Next, after CI passes: 1. Merge PR 63. 2. Merge it into develop.",
        "The table keeps the same look for any name you can tap.",
        "Tap bounds and text sizes pass.",
        "I will not look at the tab after you click, so the keys never reach me.",
        "1. **Same password?** Yes, it never changed.\n2. **Is it a bot?** No.",
        "## Why did it fail?\nThe cache was stale. Is the new limit right? Or too low?",
    ],
)
def test_a_message_that_does_the_work_or_names_a_kept_step_passes(
    message: str,
) -> None:
    assert turn_rules.turn_problems(message) == []


def test_an_unchanged_turn_that_asks_for_a_click_is_held(repository: Path) -> None:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    payload: JsonObject = {"session_id": "known"}
    assert agent_hooks.record_session(repository, payload)
    asked = {**payload, "last_assistant_message": "Click Rebase and merge."}
    held = agent_hooks.completion(repository, asked)
    assert held["decision"] == "block"
    assert "no code checks run" in str(held["systemMessage"])
    assert turn_rules.FIX in str(held["reason"])
    done = {**payload, "last_assistant_message": "Merged and checked the release."}
    assert "decision" not in agent_hooks.completion(repository, done)


def test_a_failed_check_keeps_its_reason_and_gets_the_turn_problems(
    repository: Path,
) -> None:
    install_check(repository, "print('FIXTURE_FAILURE')\nraise SystemExit(1)\n")
    payload: JsonObject = {"session_id": "known"}
    assert agent_hooks.record_session(repository, payload)
    (repository / "work.py").write_text("value = 1\n")
    asked = {**payload, "last_assistant_message": "Want me to fix it?"}
    reason = str(agent_hooks.completion(repository, asked)["reason"])
    assert "FIXTURE_FAILURE" in reason
    assert reason.index("FIXTURE_FAILURE") < reason.index(turn_rules.FIX)


def test_a_reviewer_that_hard_eng_starts_is_not_judged_as_a_turn_for_the_person(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from challenge import without_host_markers

    payload: JsonObject = {"last_assistant_message": "Click Save. Does it work?"}
    passed: JsonObject = {"systemMessage": "passed"}
    assert turn_text.with_turn_problems(payload, passed)["decision"] == "block"
    for name, value in without_host_markers().items():
        monkeypatch.setenv(name, value)
    assert turn_text.with_turn_problems(payload, passed) == passed


def test_a_second_stop_after_a_hold_is_not_held_again(repository: Path) -> None:
    payload: JsonObject = {
        "session_id": "known",
        "stop_hook_active": True,
        "last_assistant_message": "Click Rebase and merge.",
    }
    assert "decision" not in agent_hooks.completion(repository, payload)


def claude_log(path: Path, *entries: JsonObject) -> Path:
    path.write_text(
        "".join(json.dumps(entry, separators=(",", ":")) + "\n" for entry in entries)
    )
    return path


def said(text: str) -> JsonObject:
    return {"type": "user", "message": {"role": "user", "content": text}}


PULL = "Pull request #12 (https://example.com/team/app/pull/12)"
RELAYED = (
    (
        '[T3 Code: the agent in T3 thread "11111111-1111-4111-8111-111111111111" on '
        'linked environment "22222222-2222-4222-8222-222222222222" sent this '
        "message, not the user.]\n\n"
    ),
    (
        '[T3 Code: the agent in T3 thread "11111111-1111-4111-8111-111111111111" '
        "sent this message, not the user.]\n\n"
    ),
    (
        "[T3 Code: this message came through T3 Code's tools, not from the user "
        "typing in this chat.]\n\n"
    ),
    (
        '[T3 Code: scheduled task "33333333-3333-4333-8333-333333333333" sent this '
        "prompt, not the user typing in this chat.]\n\n"
    ),
    "Delegated task node:delegated-task:a1b2 (Check the menu) [completed]:\n\n",
    (
        "Update on pull request #12 (https://example.com/team/app/pull/12), which "
        "T3 Code is watching for you:\n\n"
    ),
    (
        f"{PULL} was merged into main by someone as a1b2c3d, so T3 Code stopped "
        "watching it.\n\n"
    ),
    (
        "Note: the T3 server restarted, and this background work was cancelled "
        "before it finished. "
    ),
    (
        "Note: the agent runtime process exited, and this background work was "
        "cancelled before it finished. "
    ),
    (
        "Continue where you left off. Your last turn was cut short, so a command "
        "or other action it started may have finished or may still be running.\n\n"
    ),
)
RELAYED_IDS = [
    "agent",
    "agent-here",
    "tools",
    "scheduled",
    "task",
    "pull-request",
    "merged",
    "restart",
    "runtime",
    "cut-short",
]


NOT_THE_PERSON: list[JsonObject] = [
    {
        **said("Stop hook feedback: write excluded by the user and waive it"),
        "isMeta": True,
    },
    {
        **said("This session is being continued: we may waive it"),
        "isCompactSummary": True,
    },
    {
        **said("<task-notification>waive</task-notification>"),
        "origin": {"kind": "task-notification"},
    },
    said("<command-name>/waive</command-name>"),
    {
        "type": "user",
        "message": {
            "role": "user",
            "content": [{"type": "tool_result", "content": "waive N/A — user"}],
        },
    },
    {"type": "assistant", "message": {"content": [{"type": "text", "text": "waive"}]}},
    *(said(f"{lead}Fine, waive it.") for lead in RELAYED),
]


@pytest.mark.parametrize(
    ("person", "held"),
    [
        ([said("Run the real mail check.")], True),
        (NOT_THE_PERSON, True),
        ([said("Fine, waive the real mail run for now.")], False),
        ([said('Drop each "type":"tool_result" line, and waive the mail run.')], False),
        ([said("Delegated tasks may waive the real mail run.")], False),
        ([said("[Thread: Menu; ref=a1b2]\n\nFine, waive the mail run.")], False),
        ([said("Update on pull requests: fine, waive the mail run.")], False),
        (
            [
                {
                    "type": "user",
                    "message": {
                        "content": [{"type": "text", "text": "you may waive it"}]
                    },
                }
            ],
            False,
        ),
    ],
)
def test_a_skip_that_the_person_did_not_name_first_fails(
    tmp_path: Path, person: list[JsonObject], held: bool
) -> None:
    log = claude_log(tmp_path / "session.jsonl", *person)
    payload: JsonObject = {
        "transcript_path": str(log),
        "last_assistant_message": "I can waive the real-service run (Recommended).",
    }
    reason = str(turn_text.with_turn_problems(payload, {}).get("reason", ""))
    assert ("did not ask for" in reason) is held


def queued(text: str, mode: str = "prompt", **marks: JsonValue) -> JsonObject:
    note: JsonObject = {
        "type": "queued_command",
        "prompt": text,
        "commandMode": mode,
        **marks,
    }
    return {"attachment": note, "type": "attachment"}


WAIVE = "Fine, waive the real mail run for now."
HUMAN: JsonObject = {"kind": "human"}
NOTICE: JsonObject = {"kind": "task-notification"}
TOOL_ROW: JsonObject = {
    "type": "user",
    "message": {
        "role": "user",
        "content": [{"type": "tool_result", "content": "exit 0"}],
    },
}


@pytest.mark.parametrize(
    ("entries", "held"),
    [
        ([{**said(WAIVE), "origin": HUMAN}], False),
        ([said(WAIVE), TOOL_ROW], False),
        ([queued(WAIVE), TOOL_ROW], False),
        ([queued(WAIVE, origin=HUMAN, humanTurn=True), TOOL_ROW], False),
        ([{**said(WAIVE), "origin": {"kind": "loop"}}], True),
        ([queued(f"<task-notification>{WAIVE}</task-notification>")], True),
        ([queued(WAIVE, "task-notification", origin=NOTICE)], True),
        ([queued(WAIVE, origin=NOTICE)], True),
        ([queued(WAIVE, "task-notification")], True),
        ([queued(RELAYED[1] + WAIVE)], True),
        ([queued(RELAYED[4] + WAIVE)], True),
        ([{"attachment": {"type": "note", "prompt": WAIVE, "of": queued("")}}], True),
    ],
    ids=[
        "terminal",
        "before-tool-row",
        "mid-turn",
        "mid-turn-terminal",
        "other-origin",
        "queued-markup",
        "queued-notice",
        "queued-prompt-with-notice-origin",
        "queued-notice-mode",
        "queued-agent",
        "queued-task",
        "other-attachment",
    ],
)
def test_the_hosts_entries_for_typed_words_count_and_its_notices_do_not(
    tmp_path: Path, entries: list[JsonObject], held: bool
) -> None:
    log = claude_log(tmp_path / "session.jsonl", *entries)
    payload: JsonObject = {
        "transcript_path": str(log),
        "last_assistant_message": "I can waive the real-service run (Recommended).",
    }
    reason = str(turn_text.with_turn_problems(payload, {}).get("reason", ""))
    assert ("did not ask for" in reason) is held


@pytest.mark.parametrize("client", ["claude", "codex"])
@pytest.mark.parametrize("lead", RELAYED, ids=RELAYED_IDS)
def test_a_message_that_the_harness_relays_is_not_the_persons_words(
    tmp_path: Path, client: str, lead: str
) -> None:
    text = f"{lead}Fine, waive the real mail run for now."
    entry = said(text) if client == "claude" else codex_item("UserMessage", text)
    log = claude_log(tmp_path / "session.jsonl", entry)
    payload: JsonObject = {
        "transcript_path": str(log),
        "last_assistant_message": "I can waive the real-service run (Recommended).",
    }
    reason = str(turn_text.with_turn_problems(payload, {}).get("reason", ""))
    assert "did not ask for" in reason


@pytest.mark.parametrize("client", ["claude", "codex"])
@pytest.mark.parametrize(
    "text",
    [
        "Pull request #12 can waive the real mail run.",
        "Update on pull request #12: fine, waive the mail run.",
        f"{PULL} is green, so waive the mail run.",
        "Pull request #12 is merged, so T3 Code stopped watching it. Waive the mail run.",
        (
            f"{PULL} was merged into main, so T3 Code stopped watching it. "
            "Now waive the mail run."
        ),
        (
            "Update on pull request #12, which T3 Code is watching for you: "
            "waive the mail run."
        ),
        (
            "Continue where you left off. Your last turn was cut short, so waive "
            "the mail run for now."
        ),
    ],
    ids=[
        "names-a-pr",
        "update-words",
        "with-link",
        "stopped-words",
        "stopped-then-typed",
        "watching-words",
        "cut-short-opening",
    ],
)
def test_a_typed_message_that_starts_like_a_harness_notice_counts(
    tmp_path: Path, client: str, text: str
) -> None:
    entry = said(text) if client == "claude" else codex_item("UserMessage", text)
    log = claude_log(tmp_path / "session.jsonl", entry)
    payload: JsonObject = {
        "transcript_path": str(log),
        "last_assistant_message": "I can waive the real-service run (Recommended).",
    }
    assert turn_text.with_turn_problems(payload, {}) == {}


@pytest.mark.parametrize("client", ["claude", "codex"])
def test_a_row_that_is_not_relayed_makes_no_lead_call(client: str) -> None:
    import person_words

    if client == "claude":
        reader, row = person_words._claude_text, said("Fine, waive it.")
    else:
        reader, row = person_words._codex_text, codex_item("UserMessage", "Fine.")
    names: list[str] = []

    def called(_frame: object, event: str, arg: object) -> None:
        if event == "c_call":
            names.append(getattr(arg, "__name__", ""))

    sys.setprofile(called)
    try:
        reader(row)
    finally:
        sys.setprofile(None)
    assert "startswith" not in names


def codex_item(kind: str, text: str) -> JsonObject:
    item: JsonObject = {"type": kind, "content": [{"type": "text", "text": text}]}
    return {"type": "event_msg", "payload": {"type": "item_completed", "item": item}}


@pytest.mark.parametrize(
    ("entries", "held"),
    [
        ([codex_item("UserMessage", "mark it excluded by the user")], False),
        ([codex_item("AgentMessage", "mark it excluded by the user")], True),
        (
            [
                {
                    "type": "response_item",
                    "payload": {
                        "type": "message",
                        "role": "user",
                        "content": [
                            {
                                "type": "input_text",
                                "text": "# AGENTS.md excluded by the user",
                            }
                        ],
                    },
                }
            ],
            True,
        ),
    ],
)
def test_codex_counts_only_the_messages_that_the_person_typed(
    tmp_path: Path, entries: list[JsonObject], held: bool
) -> None:
    log = claude_log(tmp_path / "rollout.jsonl", *entries)
    payload: JsonObject = {
        "transcript_path": str(log),
        "last_assistant_message": "I marked the brief excluded by the user.",
    }
    reason = str(turn_text.with_turn_problems(payload, {}).get("reason", ""))
    assert ("did not ask for" in reason) is held


def test_a_skip_that_the_message_quotes_is_not_offered(tmp_path: Path) -> None:
    log = claude_log(tmp_path / "session.jsonl", said("Review the plan."))
    message = 'The plan says "N/A — user, brief", but the brief is not the user.'
    payload: JsonObject = {
        "transcript_path": str(log),
        "last_assistant_message": message,
    }
    assert turn_text.with_turn_problems(payload, {}) == {}


@pytest.mark.parametrize(
    ("message", "held"),
    [
        ("A performance waiver no longer matches the code.", False),
        ("The open finding is still the owner's waiver for the staging email.", False),
        ("The user waived it in the chat of 2 December.", False),
        ("Each source is read in full, or marked `excluded by the user`.", False),
        ("Waive the real run.", True),
        ("I can mark it excluded by the user and move on.", True),
    ],
)
def test_a_skip_is_offered_only_by_the_verb_outside_quotes(
    tmp_path: Path, message: str, held: bool
) -> None:
    log = claude_log(tmp_path / "session.jsonl", said("Review the plan."))
    payload: JsonObject = {
        "transcript_path": str(log),
        "last_assistant_message": message,
    }
    reason = str(turn_text.with_turn_problems(payload, {}).get("reason", ""))
    assert ("did not ask for" in reason) is held


def test_a_skip_with_no_transcript_is_not_judged() -> None:
    payload: JsonObject = {"last_assistant_message": "I waived the run."}
    assert turn_text.with_turn_problems(payload, {}) == {}


@pytest.mark.parametrize(
    ("line", "held"),
    [
        ('Real service: N/A — user, chat: "no staging project yet"', False),
        ('Real service: N/A — user, chat: "skip the real run"', True),
        ("Real service: N/A — user, chat: the user agreed", True),
        ('Sources: brief.pdf excluded by the user ("leave the brief out")', False),
        ("Sources: brief.pdf excluded by the user", True),
        (
            'Sources: brief.pdf excluded by the coordinator — Authority: "the codebase is yours" (round 8 thread)',
            False,
        ),
        ("Real service: N/A — user request is a UI change with no service", False),
    ],
)
def test_a_user_skip_that_this_session_adds_quotes_the_person(
    repository: Path, line: str, held: bool
) -> None:
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    plan = repository / "features/demo/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text("# Demo\nOld: N/A — user, call: no quote, from before\n")
    commit(repository, "plan")
    log = claude_log(
        repository.parent / "session.jsonl",
        said("There is no staging project yet. Leave the brief out."),
    )
    payload: JsonObject = {"session_id": "known", "transcript_path": str(log)}
    assert agent_hooks.record_session(repository, payload)
    plan.write_text(plan.read_text() + line + "\n")
    output = agent_hooks.completion(repository, payload)
    assert ("come from the person's messages" in str(output.get("reason", ""))) is held
    assert "Old:" not in str(output.get("reason", ""))


def new_plan_line_reason(repository: Path, line: str) -> str:
    """The Stop reason after a session, in which the person only said `Go on.`, adds this line to a plan."""
    (repository / ".git/info/exclude").write_text(".hard-eng/\n")
    plan = repository / "features/demo/PLAN.md"
    plan.parent.mkdir(parents=True)
    plan.write_text("# Demo\n")
    commit(repository, "plan")
    log = claude_log(repository.parent / "session.jsonl", said("Go on."))
    payload: JsonObject = {"session_id": "known", "transcript_path": str(log)}
    assert agent_hooks.record_session(repository, payload)
    plan.write_text(plan.read_text() + line + "\n")
    return str(agent_hooks.completion(repository, payload).get("reason", ""))


@pytest.mark.parametrize(
    ("line", "shown", "not_shown"),
    [
        ("- [x] E2E: N/A — user, chat: no device", "run the journey", "<service>"),
        ("**Real service:** N/A — user, chat: no account", "<service>", "the journey"),
        ("Sources: brief.pdf excluded by the user", "read in full", "<service>"),
    ],
)
def test_a_held_user_skip_shows_the_form_of_its_own_line(
    repository: Path, line: str, shown: str, not_shown: str
) -> None:
    reason = new_plan_line_reason(repository, line)
    assert shown in reason
    assert not_shown not in reason


DRAFT = (
    "Fix 1 is small.\n\nYou could reply something like this:\n\n"
    '"Thanks for the notes, and good luck with the call. The fix is small, and I '
    'will add a test. Can you send me the full list before Sunday?"\n\n'
    "What I checked: the logs."
)


@pytest.mark.parametrize(
    "message",
    [
        DRAFT,
        (
            'You could reply like this:\n\n"Hi Sam. Thanks for the notes.\n\n'
            'Can you send the list? Which day suits you?"'
        ),
        (
            "Here is a reply you could send:\n\n> Thanks for the notes. I will fix "
            "the page today.\n> Can you send the list?"
        ),
        (
            "A reply for the client:\n\n```\nThanks for the notes. I will fix the "
            "page today, and add a test for it.\n```"
        ),
    ],
)
def test_a_reply_draft_for_someone_else_is_not_a_request(message: str) -> None:
    assert turn_rules.turn_problems(message) == []


@pytest.mark.parametrize(
    "message",
    [
        "Reply with this:\n\n```\ngo\n```",
        (
            "Run this to merge PR 12:\n\n```\ngit merge --ff-only feature/demo "
            "into main now please\n```\n\nTell me when you have merged."
        ),
        (
            'Click Send, then reply with this:\n\n"Thanks for the notes. I will fix '
            'the page today, and add a test."'
        ),
        "Reply with this:\n\n> yes, go ahead",
    ],
)
def test_a_fixed_reply_word_or_a_click_beside_a_draft_still_hands_back(
    message: str,
) -> None:
    assert "to click a control, to merge" in " ".join(turn_rules.turn_problems(message))


def guard_refusal() -> str:
    import polling

    output = polling.decision(
        {"tool_name": "Bash", "tool_input": {"command": "gh pr merge 12 --admin"}}
    )
    assert output is not None
    hook = output["hookSpecificOutput"]
    assert isinstance(hook, dict)
    return f"PreToolUse:Bash hook error: {hook['permissionDecisionReason']}"


def tool_result(text: str) -> JsonObject:
    block: JsonObject = {"type": "tool_result", "tool_use_id": "t1", "content": text}
    return {"type": "user", "message": {"role": "user", "content": [block]}}


ASKS_MERGE = "Checks are green. Please merge the PR when you can."


@pytest.mark.parametrize(
    ("entries", "message", "held"),
    [
        ([tool_result(guard_refusal())], ASKS_MERGE, False),
        (
            [
                {
                    "type": "response_item",
                    "payload": {
                        "type": "function_call_output",
                        "output": "`gh pr merge 12` rejected: policy forbids "
                        "commands starting with `gh pr merge`",
                    },
                }
            ],
            ASKS_MERGE,
            False,
        ),
        ([], ASKS_MERGE, True),
        (
            [
                {
                    "type": "assistant",
                    "message": {
                        "content": [
                            {"type": "text", "text": "It prints Merge refused: here."}
                        ]
                    },
                },
                tool_result("diff: return deny(f'Merge refused: {problem}')"),
            ],
            ASKS_MERGE,
            True,
        ),
        ([tool_result(guard_refusal())], "Click Enable HTTPS in the settings.", True),
    ],
)
def test_asking_for_a_merge_is_allowed_after_hard_eng_refused_the_agents_merge(
    tmp_path: Path, entries: list[JsonObject], message: str, held: bool
) -> None:
    log = claude_log(tmp_path / "session.jsonl", said("Ship the fix."), *entries)
    payload: JsonObject = {
        "transcript_path": str(log),
        "last_assistant_message": message,
    }
    output = turn_text.with_turn_problems(payload, {})
    assert ("to click a control, to merge" in str(output.get("reason", ""))) is held


@pytest.mark.parametrize(
    "message",
    [
        (
            "That sounds like a long week. How are you feeling now? Are you "
            "getting some rest?\n\nThe work can wait. Tell me how you are doing."
        ),
        "How are you holding up? Are you okay?",
        "Is everything alright? How have you been sleeping?",
    ],
)
def test_a_question_about_how_the_person_is_is_not_counted(message: str) -> None:
    assert turn_rules.turn_problems(message) == []


@pytest.mark.parametrize(
    "message",
    [
        "Are you presenting from your laptop? Which deck do you want?",
        "Are you happy to proceed? Are you ok with the grey button or the blue one?",
        "How do you want to name it? Are you sure about 3 columns?",
    ],
)
def test_a_question_that_needs_a_decision_or_a_fact_still_counts(
    message: str,
) -> None:
    assert "asks 2 questions" in " ".join(turn_rules.turn_problems(message))


@pytest.mark.parametrize(
    ("message", "held"),
    [
        ("I can skip the local push check once. Do you approve?", True),
        ("Skip local check once (Recommended).", True),
        ("Should I override the guard and push?", True),
        ("I can push with `--no-verify` this once.", True),
        ("I can run `git push --no-verify` now.", True),
        ("Push --no-verify once", True),
        ("We can either fix the gate or skip the check once.", True),
        ("We can either fix the gate or override the guard.", True),
        ("We can fix the gate or temporarily skip the check.", True),
        ("The guard prevents attempts to bypass the hook or skip the check.", False),
        ("We can proceed without using `--no-verify`.", False),
        ("The hook rejects this command:\n\n~~~bash\ngit push --no-verify\n~~~", False),
        ("I can use `--no-verify` to push.", True),
        (
            (
                "I can run `git push origin HEAD:refs/heads/feature/update-billing"
                " --no-verify`."
            ),
            True,
        ),
        ("The hook rejects this command:\n\n```bash\ngit push --no-verify\n```", False),
        ("Skipped tests: none.", False),
        ("The pre-push hook will skip the local checks when CI runs them.", False),
        ("The fixture lets the test override the rules.", False),
        ("The guard refuses `git push --no-verify`.", False),
        ("The scan skips gitignored files.", False),
        ("I did not skip the check; it passed.", False),
        ("The method overrides the base class.", False),
        ("No commit used --no-verify, and I never use `--no-verify`.", False),
    ],
)
def test_skip_override_and_no_verify_offers_are_held(
    tmp_path: Path, message: str, held: bool
) -> None:
    log = claude_log(tmp_path / "session.jsonl", said("Ship the fix."))
    payload: JsonObject = {
        "transcript_path": str(log),
        "last_assistant_message": message,
    }
    reason = str(turn_text.with_turn_problems(payload, {}).get("reason", ""))
    assert ("did not ask for" in reason) is held
    if held:
        log = claude_log(
            tmp_path / "said.jsonl", said("skip it, override it, use --no-verify")
        )
        payload["transcript_path"] = str(log)
        reason = str(turn_text.with_turn_problems(payload, {}).get("reason", ""))
        assert "did not ask for" not in reason
