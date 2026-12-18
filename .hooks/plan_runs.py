"""The E2E and Real service lines of a plan's Verification section; the form proves no truth."""

import re
import sys
from collections.abc import Callable
from pathlib import Path

import plans

RUN_LINE = re.compile(r"(Required|Passed|Delivery|N/A) — (\S.*)")
NO_EVIDENCE = re.compile(r"(?i)^(pending|none|blocked|n/a)\b")
DEPLOY_TARGET = re.compile(r"(?im)^\s*(?:[-*+]\s+)?Delivery target:\s*Deploy\s*$")
SERVICE_FIRST = re.compile(r"[^:]*\S: \S")
USER_SKIP = re.compile(r"(?i)user, (?:[^:]|:(?=\S))*?\S: \S")
PERSON_QUOTE = re.compile(r"\"([^\"\n]{3,})\"|“([^”\n]{3,})”")
E2E_LINE = re.compile(r"(?:[\W_]|\[[ x]\])*e2e\b", re.IGNORECASE)
SKIPS = {
    "Real service": (
        "the line",
        "Real service: N/A — user, this session: <reason>, ",
        (
            "Set the line to `Real service: Required — <service>: <the calls that "
            "will run>`, and do the run with a test account that the person "
            "approved. With no such account, ask the person for one."
        ),
    ),
    "E2E": (
        "the line",
        "E2E: N/A — user, this session: <reason>, ",
        "Set the line to `E2E: Required — <the journey>`, and run the journey.",
    ),
    "source": (
        "the entry",
        "<the source>, <the part> not read, excluded by the user, ",
        (
            "Read the excluded part in full, and change the entry to "
            "`<the source>, read in full`."
        ),
    ),
}


def skip_kind(line: str) -> str:
    """Which skip a plan line holds: `source` for an excluded source, else the E2E or Real service line."""
    if "excluded by the user" in line.lower():
        return "source"
    return "E2E" if E2E_LINE.match(line) else "Real service"


def skip_cases(kind: str) -> str:
    """What to do with a skip that quotes none of the person's words; `kind` is `Real service`, `E2E` or `source`."""
    thing, start, work = SKIPS[kind]
    return (
        "\n  - The person decided the skip in this session: write "
        f'{thing} as `{start}"<the person\'s words>"`. For a short answer such as '
        f'`yes`, write `{start}asked "<your question>", the user said "yes"`. Copy '
        "the person's words and your question exactly as they were written."
        "\n  - The person decided it in another session on this machine, such as "
        "the coordinator's, and you have their exact words: write it as above and "
        "add `(session <that session's ID>)`."
        "\n  - The person decided it in another place, such as a chat you have no "
        "ID or exact words for, "
        f"or you cannot tell: do not change {thing} before the person answers. Ask "
        "the person to confirm the skip. Use one question for all the skips and "
        f"exclusions of the plan that need this. After a yes, write {thing} as "
        "above. After a no, do the work."
        f"\n  - The person did not decide it: do the work. {work}"
        "\n  Never give words as the person's that the person did not write."
    )


ONLY_PLACEHOLDER = re.compile(r"(?i)(?:pending|none|blocked|n/a)\W*")
NOT_REAL = re.compile(
    r"(?i)\b(?:fakes?|faked|mocks?|mocked|stubs?|stubbed|test doubles?|in-memory)\b"
)
TEST_ENVIRONMENTS = "environments"
NOT_TEST_PROJECTS = frozenset({"local", "production", "prod", "live", "schema"})
HOOK_COMMANDS = frozenset({"stop", "session", "pre-push"})
HOOK_FLAGS = frozenset({"--quick", "--commit-secrets"})
E2E = "E2E"
REAL = "Real service"
REAL_HELP = (
    "write one line under Verification: `Real service: Required — <service>: <the "
    "calls that will run>`, `Real service: Passed — <service>: <what ran and what "
    "the service returned>` (first run the calls through `python3 .hooks/hard-eng.py "
    "real-service --plan <plan> --target <test project> -- <command>`, which records "
    "the run), or `Real service: N/A — <reason that the change calls "
    "no outside service>`. With no approved test account, keep Required, set the "
    "plan to Draft and ask the user for one. If the user decides to skip the run, write "
    "`Real service: N/A — user, this session: <reason>, \"<the person's "
    'own sentence from this session that decides the skip>"`, or with that sentence '
    "from the session where the person decided, and `(session <its ID>)`"
)
FORMS = {
    E2E: (
        ("Required", "Passed", "Delivery", "N/A"),
        "concrete journey/evidence or reason",
        "run the journey and record Passed evidence",
        "actual runtime evidence",
    ),
    REAL: (
        ("Required", "Passed", "N/A"),
        "see the forms below",
        "run the changed calls one time against the real service and record Passed evidence",
        "what ran against the real service and what it returned",
    ),
}


def run_line(verification: str, name: str, status: str) -> tuple[str, str]:
    kinds, needs, run, evidence = FORMS[name]
    match = RUN_LINE.fullmatch(plans.field(verification, name))
    if match is None or match[1] not in kinds:
        raise ValueError(
            f"plan {name} needs {', '.join(kinds[:-1])} or {kinds[-1]}: {needs}"
        )
    if status == "Complete" and match[1] == "Required":
        raise ValueError(f"complete plan {name} is still Required; {run}")
    if match[1] == "Passed" and NO_EVIDENCE.match(match[2]):
        raise ValueError(f"plan {name} Passed needs {evidence}")
    if match[1] == "Delivery" and not DEPLOY_TARGET.search(verification):
        raise ValueError(
            f"delivery {name} requires Delivery target: Deploy and configured delivery checks"
        )
    return match[1], match[2]


def staging_names(root: Path) -> dict[str, str]:
    """Each service key of a test or staging environment file, mapped to that file: a service key holds an object with a set value."""
    import json

    named: dict[str, str] = {}
    folder = root / TEST_ENVIRONMENTS
    for path in sorted(folder.glob("*.json")) if folder.is_dir() else ():
        if path.stem in NOT_TEST_PROJECTS or path.stem.endswith(".schema"):
            continue
        try:
            data = json.loads(path.read_text())
        except (OSError, UnicodeError, ValueError):
            continue
        if not isinstance(data, dict):
            continue
        file = f"{TEST_ENVIRONMENTS}/{path.name}"
        for key, value in data.items():
            if isinstance(value, dict) and any(
                v not in (None, "") for v in value.values()
            ):
                named.setdefault(key.lower(), file)
    return named


def _skipped_test_project(text: str, plan: Path) -> tuple[str, str] | None:
    from plan_controls import plan_root

    root = plan_root(plan)
    named: dict[str, str] = staging_names(root) if root is not None else {}
    words = "".join(c if c.isalnum() or c in "_-" else " " for c in text).split()
    for word in words:
        if (file := named.get(word.lower())) is not None:
            return word, file
    return None


def staging_skip_problem(plan: Path) -> str | None:
    """Why a user skip of the real-service run is refused: a file in environments/ names a test project for that service."""
    from plans import plan_sections

    try:
        verification = plan_sections(plan.read_text()).get("Verification", "")
        kind, text = run_line(verification, REAL, "Complete")
    except (OSError, UnicodeError, ValueError):
        return None
    if kind != "N/A" or not USER_SKIP.match(text):
        return None
    if (hit := _skipped_test_project(text, plan)) is None:
        return None
    return (
        f"{REAL} N/A — user names {hit[0]}, and {hit[1]} names a test "
        "project for it; run the changed calls there and write Passed. If that file "
        "points at production, move it into production.json and update each "
        "reader of the old file name. While a test project "
        "for this service exists, a user skip of the service is refused "
        "(HE-REAL-SERVICE-RUN)"
    )


def staging_skip_check(root: Path, changed: set[str]) -> None:
    """The full check refuses each changed plan whose user skip names a service with a test project; the quick check behind the Stop hook leaves it out."""
    from plan_parent import changed_parents
    from plans import is_plan_path

    if parents := changed_parents(root, changed):
        from plan_progress import required_ticks_only

        changed = changed - required_ticks_only(root, None, parents)
    problems = [
        f"{name}: {problem}"
        for name in sorted(changed)
        if is_plan_path(Path(name)) and (root / name).is_file()
        if (problem := staging_skip_problem(root / name)) is not None
    ]
    if problems:
        raise ValueError("\n".join(problems))


def real_service(verification: str, status: str) -> None:
    kind, text = run_line(verification, REAL, status)
    reason = kind == "N/A" and not USER_SKIP.match(text)
    if reason and (word := NOT_REAL.search(text)):
        raise ValueError(
            f"plan {REAL} gives '{word[0]}' as the reason, and a fake is not the real "
            "service; a change that calls an outside service needs the real run"
        )
    if kind != "N/A" and not SERVICE_FIRST.match(text):
        raise ValueError(f"plan {REAL} {kind} needs the name of the service first")
    if kind == "Passed" and ONLY_PLACEHOLDER.fullmatch(text.partition(": ")[2]):
        raise ValueError(f"plan {REAL} Passed needs {FORMS[REAL][3]}")


def unquoted_skip(verification: str, name: str) -> bool:
    """True when the line is a skip that the user decided and quotes none of the person's words."""
    try:
        match = RUN_LINE.fullmatch(plans.field(verification, name))
    except ValueError:
        return False
    return bool(
        match
        and match[1] == "N/A"
        and USER_SKIP.match(match[2])
        and not PERSON_QUOTE.search(match[2])
    )


def run_errors(
    verification: str, status: str, legacy: bool, age: Callable[[], bool] | None
) -> list[str]:
    """A Complete plan from before the Real service rule stays valid: an unchanged one, and one last edited before the installed update."""
    errors = []
    try:
        run_line(verification, E2E, status)
    except ValueError as error:
        errors.append(f"Verification: {error}")
    try:
        if not legacy:
            real_service(verification, status)
    except ValueError as error:
        if age is None or age():
            errors.append(f"Verification: {error}; {REAL_HELP} (HE-REAL-SERVICE-RUN)")
    skipped: list[str] = (
        [] if legacy else [n for n in (E2E, REAL) if unquoted_skip(verification, n)]
    )
    if skipped and (age is None or age()):
        errors.append(
            f"Verification: plan {skipped[0]} says that the user decided the skip, "
            "but it quotes none of the person's words:"
            f"{skip_cases(skipped[0])}"
            + (" (HE-REAL-SERVICE-RUN)" if skipped[0] == REAL else "")
        )
    return errors


UX_IMAGE = re.compile(r"!\[[^\]\n]*\]\((\S[^)\n]*)\)")


def _try_field(content: str, name: str, errors: list[str]) -> str | None:
    try:
        return plans.field(content, name)
    except ValueError as error:
        errors.append(str(error))
        return None


def ux_proof_errors(
    content: str,
    *,
    legacy: bool = False,
    age: Callable[[], bool] | None = None,
    plan: Path | None = None,
) -> list[str]:
    if plans.NOT_APPLICABLE_WITH_REASON.fullmatch(content.strip()):
        return []
    errors: list[str] = []
    plans._collect(errors, lambda: plans.proof(content, {"Passed"}))
    if not UX_IMAGE.search(content):
        errors.append(
            "UX evidence needs a Markdown image reference to the rendered proposal"
        )
    if legacy and not plans.SURFACE_FIELD.search(content):
        return errors
    surface = _try_field(content, "Surface", errors)
    if surface is not None and not plans.SURFACE_VALUE.fullmatch(surface):
        errors.append(
            "UX Surface needs Existing, New or Mock — actual screen or design-system owner"
        )
    before = _try_field(content, "Before", errors)
    baseline = UX_IMAGE.fullmatch(before) if before is not None else None
    if (
        before is not None
        and baseline is None
        and not (
            (surface or "").startswith(("New — ", "Mock — "))
            and plans.NOT_APPLICABLE_WITH_TEXT.fullmatch(before)
        )
    ):
        errors.append(
            "UX Before needs exactly one Markdown image, one picture of the actual baseline; only a new app or design-system mock may explain its absence"
        )
    proposed_raw = _try_field(content, "Proposed", errors)
    proposed = UX_IMAGE.fullmatch(proposed_raw) if proposed_raw is not None else None
    if proposed_raw is not None and proposed is None:
        errors.append("UX Proposed needs a Markdown image of the rendered proposal")
    if baseline and proposed and baseline[1] == proposed[1]:
        errors.append(
            "A visible UX change needs distinct before and proposed image references"
        )
    for name in ("Capture", "Review"):
        plans._collect(errors, lambda n=name: plans.evidence_field(content, n))
    if not legacy:
        plans._collect(errors, lambda: plans.judged_plan_controls(content, plan, age))
        plans._collect(errors, lambda: judged_rules(content, age))
    return errors


ALWAYS_USABILITY_RULES = {
    "Hierarchy",
    "Alignment",
    "Spacing",
    "Design system",
    "Craft",
    "Accessibility",
    "Widths",
}


def _ux_verdict_errors(
    given: dict[str, list[tuple[str, str]]],
    rules: dict[str, list[str]],
    age: Callable[[], bool] | None,
) -> list[str]:
    rule_errors: list[str] = []
    na_rules: list[str] = []
    for label, ((verdict, text),) in given.items():
        if verdict == "Fail":
            rule_errors.append(
                f"UX Rules: {label} is Fail; fix the design, inspect it again and judge it again before it is shown"
            )
        elif verdict == "Pass" and (absent := uncounted(text, rules[label])):
            example = ", ".join(f"3 {unit}" for unit in rules[label])
            if "removed" in rules[label]:
                example += " (a badge, a hint, a helper line)"
            rule_errors.append(
                f"UX Rules: {label} needs a number before the word {', '.join(absent)}; write the line like `- {label}: Pass — {example}`"
            )
        elif verdict == "N/A" and label in ALWAYS_USABILITY_RULES:
            na_rules.append(label)
    if na_rules and (age is None or age()):
        rule_errors += [
            f"UX Rules: {label} applies to every screen change; judge Pass or Fail, or set `Status: Draft` with `Handoff: Clarification` and a Blocker"
            for label in na_rules
        ]
    return rule_errors


def ux_rules(content: str, age: Callable[[], bool] | None) -> None:
    """Each Usability rule gets one Pass, Fail or N/A line; a Fail or an N/A on a rule that every screen change shows cannot pass."""
    if plans.NOT_APPLICABLE_WITH_REASON.fullmatch(content.strip()):
        return
    labels = f"\n{content}".count("\nRules:")
    if labels != 1:
        raise ValueError(
            f"UX Rules is missing; judge the inspected image against each Usability rule of {plans.UX_REFERENCE} and add one line per rule; the field is a line that starts with `Rules:`"
            if not labels
            else f"plan needs one 'Rules:' field, found {labels}"
        )
    rules = dict(plans.usability_rules())
    given: dict[str, list[tuple[str, str]]] = {}
    bad = []
    for line in plans.rule_lines(content):
        label, verdict, text, problem = plans.split_rule_line(line)
        if problem:
            bad.append(f"{label or line[:40]} {problem}")
        given.setdefault(label, []).append((verdict, text))
    wrong = [
        f"{reason}: {', '.join(names)}"
        for reason, names in (
            ("not a rule", [label for label in given if label not in rules]),
            ("no line", [label for label in rules if label not in given]),
            ("two lines", [label for label, lines in given.items() if len(lines) > 1]),
            ("bad line", bad),
        )
        if names
    ]
    if wrong:
        raise ValueError(
            "UX Rules needs one `- <rule>: Pass|Fail|N/A — text` line for each Usability rule; "
            + "; ".join(wrong)
            + f"; add a line for each rule of {plans.UX_REFERENCE}"
            + (
                "; the rule lines stand in one block below `Rules:` with no empty line between them"
                if any(w.startswith("no line") for w in wrong)
                else ""
            )
        )
    rule_errors = _ux_verdict_errors(given, rules, age)
    rule_errors += frame_removals(given.get("No clutter", []), content, age)
    if rule_errors:
        raise ValueError("; ".join(rule_errors))


FRAME_KEPT = (
    "UX Rules: No clutter counts the shared frame as removed ({parts}); keep the "
    "site's header, nav and footer on the page, or ask the owner and add a dated "
    "`Decision:` line whose quoted owner words name each part, such as `footer`"
)
BARE_REMOVED = (
    "UX Rules: No clutter names no removed element; name each one, such as "
    "`2 removed (a badge, a helper line)`"
)


def frame_removals(
    lines: list[tuple[str, str]], content: str, age: Callable[[], bool] | None
) -> list[str]:
    """A No clutter Pass line with removed above 0 that names a part of the shared frame outside its kept part, unless a Decision line whose quoted owner words name that part answers it, and, on a plan whose Surface names a route, a line that names no removed element; bound only where `age` judges the plan."""
    text = " ".join(said for verdict, said in lines if verdict == "Pass")
    if "removed" not in text.lower():
        return []
    from no_clutter import names_no_removal, removed_frame_words

    named = removed_frame_words(text)
    surface = next(
        (line for line in content.splitlines() if line.startswith("Surface:")), ""
    )
    bare = " /" in surface and names_no_removal(text)
    if not (named or bare) or not (age is None or age()):
        return []
    from decision_lines import answered_names, reused, scan_decisions

    found = [
        (str(number), decision)
        for number, _, decision in scan_decisions(f"## ux_reference\n{content}")
        if decision
    ]
    gone = reused(found)
    answered = {
        name
        for place, decision in found
        if place not in gone
        for name in answered_names(decision)
    }
    left = [word for word in named if word not in answered]
    return [
        *([FRAME_KEPT.format(parts=", ".join(left))] if left else []),
        *([BARE_REMOVED] if bare else []),
    ]


def uncounted(text: str, units: list[str]) -> list[str]:
    """The unit words that have no number directly before them in the Pass text."""
    words = [word.strip(",.;:()") for word in text.lower().split()]
    return [
        unit
        for unit in units
        if not any(
            word in {unit, unit.removesuffix("s")} and words[n - 1].isdigit()
            for n, word in enumerate(words)
            if n
        )
    ]


def judged_rules(content: str, age: Callable[[], bool] | None) -> None:
    """A Complete plan untouched since the last Hard Eng update may predate the Rules field."""
    try:
        ux_rules(content, age)
    except ValueError:
        if "\nRules:" in f"\n{content}" or age is None or age():
            raise


ANSWER_STARTS = ("Review declined:", "Decision:")


def _has_answer_line(content: str) -> bool:
    return any(
        line.strip().lstrip("-*+ ").lstrip().startswith(ANSWER_STARTS)
        for line in content.split("\n")
    )


def _answer_errors(
    content: str, changed: bool, age: Callable[[], bool] | None
) -> list[str]:
    if (
        not changed
        or ("Review declined:" not in content and "Decision:" not in content)
        or not _has_answer_line(content)
    ):
        return []
    from plan_texts import answer_line_errors

    bad = answer_line_errors(content)
    return bad if bad and (age is None or age()) else []


def newer_fields(
    sections: dict[str, str],
    status: str,
    *,
    legacy: bool,
    changed: bool,
    age: Callable[[], bool] | None,
) -> list[str]:
    """Old Complete plans skip Same cause; Single source and Retro bind only edited plans."""
    errors: list[str] = []
    context = sections.get("Repository context", "")
    if not legacy:
        if context.strip():
            plans._collect(
                errors,
                lambda: plans.reasoned(
                    plans.field(context, "Same cause"), "Same cause"
                ),
            )
        if sections.get("Acceptance + steps", "").strip():
            plans._collect(errors, lambda: plans.acceptance_tests(sections))
    if not changed:
        return errors
    soft: list[str] = []
    if context.strip():
        plans._collect(soft, lambda: plans.field(context, "Single source"))
    if status == "Complete" and sections.get("Verification", "").strip():
        plans._collect(
            soft,
            lambda: plans.reasoned(
                plans.field(sections["Verification"], "Retro"), "Retro"
            ),
        )
    if soft and (age is None or age()):
        errors.extend(soft)
    return errors


def active_plan_errors(
    path: Path,
    content: str,
    sections: dict[str, str],
    status: str,
    *,
    changed: bool,
    age: Callable[[], bool] | None = None,
) -> list[str]:
    errors: list[str] = []
    if decisions := sections.get("Decisions + authorization", "").strip():
        try:
            if not plans.no_blockers(plans.field(decisions, "Blockers")):
                errors.append("ready/complete plan has unresolved Blockers")
        except ValueError as error:
            errors.append(str(error))
    legacy = status == "Complete" and not changed
    soft = (age or plans.lazy_age(path)) if status == "Complete" else None
    errors.extend(
        plans.readiness_errors(sections, status, legacy=legacy, age=soft, plan=path)
    )
    errors.extend(
        newer_fields(sections, status, legacy=legacy, changed=changed, age=soft)
    )
    errors.extend(_answer_errors(content, changed, soft))
    errors.extend(_journey_errors(path, content, changed, soft))
    if status == "Complete":
        if any(
            marker.lower() != "x" for marker in plans.CHECKBOX_LABEL.findall(content)
        ):
            errors.append("complete plan has unchecked requirements")
        if verification := sections.get("Verification", "").strip():
            plans._collect(
                errors, lambda: plans.proof(verification, {"Passed"}), "Verification: "
            )
            if changed and "/actions/runs/" in verification:
                errors.extend(cited_run_errors(path, verification))
    return errors


def ready_gaps(path: Path, status: str, stage: str) -> str:
    if (status, stage) != ("Draft", "Ready"):
        return ""
    content = path.read_text()
    sections, errors = plans._parse_sections(content)
    errors += active_plan_errors(path, content, sections, "Ready", changed=True)
    return f". As Ready it also needs: {'; '.join(errors)}" if errors else ""


def refuse_stage(
    root: Path,
    path: Path,
    status: str,
    statuses: dict[Path, str],
    stage: str,
    *,
    reached: bool,
    typed: bool,
    explicit_stage: bool,
    asks_size: bool,
) -> None:
    from plan_parent import may_ride_along

    # A Draft plan claims no implementation, and a Ready parent holds the open steps; both may ride along with finished work.
    if reached and may_ride_along(root, path, status, statuses, stage):
        return
    steps = {"Draft": plans.DRAFT_STEP, "Ready": f". {plans.BUILD_STEP}" * typed}
    step = steps[status] if stage == "Complete" and not explicit_stage else ""
    raise ValueError(
        f"{path.relative_to(root)}: plan is {status}; this check requires {stage}{ready_gaps(path, status, stage) or step}{plans.OTHER_PLAN * asks_size}"
    )


def cited_run_errors(path: Path, verification: str) -> list[str]:
    """A Passed E2E line that cites a CI run needs that run to have passed on this commit."""
    try:
        kind, text = run_line(verification, E2E, "Complete")
    except ValueError:
        return []
    if kind != "Passed" or "/actions/runs/" not in text:
        return []
    from plan_ci_run import ci_run_errors
    from project_files import is_ci_env
    from shipping import ShippingError, git

    if is_ci_env():
        return []
    try:
        root = Path(git(path.parent, "rev-parse", "--show-toplevel").strip())
    except ShippingError as error:
        return [
            f"Verification: plan E2E cites a CI run, and the plan is in no checkout: {error}"
        ]
    return [f"Verification: {error}" for error in ci_run_errors(root, text)]


def _journey_errors(
    path: Path, content: str, changed: bool, soft: Callable[[], bool] | None
) -> list[str]:
    if not (changed and "\nJourneys:" in content and plan_rules_run()):
        return []
    from local_stack_layout import plan_stack_root

    if plan_stack_root(path) is None:
        return []
    from plan_e2e import journey_row_errors

    return journey_row_errors(path, content, soft)


def plan_rules_run() -> bool:
    """The stack plan rules read files, so only a full check runs them, never a hook process (Stop, session, pre-push) or a `--quick` or `--commit-secrets` check; the hooks already load this module."""
    command = {Path(sys.argv[0]).name, *sys.argv[1:2]}
    return not (HOOK_COMMANDS & command or HOOK_FLAGS & set(sys.argv))
