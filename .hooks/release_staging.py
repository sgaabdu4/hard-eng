"""No request into the release branch starts a staging deploy job, or a job that needs one, in a GitHub workflow or a GitLab pipeline: read from the document that PyYAML loads, with only exact pass forms, and a value of another shape refused as unread."""

import re
from collections.abc import Callable

from release_deploys import VALUE, Node, staging

GLOB_MARKS = set("*?[+!")
COMPARISON = re.compile(r"\s*([A-Za-z_][\w.-]*)\s*(==|!=)\s*'((?:[^']|'')*)'\s*")
BRANCH_RULE = re.compile(r'\$CI_COMMIT_BRANCH == "[^"$\s]+"')


class Unread(Exception):
    """A value the staging reader cannot judge, at the place where it reaches it."""


def ci_document(
    name: str, text: str
) -> tuple[dict[object, object], dict[str, dict[object, object]]] | None:
    """The parsed workflow or pipeline and its jobs, GitLab jobs with their `extends` merged and `!reference` values resolved; None when the file does not load as one."""
    if name == ".gitlab-ci.yml":
        from gitlab_ci import gitlab_pipeline

        return gitlab_pipeline(text)
    import yaml

    try:
        document = yaml.safe_load(text)
    except yaml.YAMLError:
        return None
    if not isinstance(document, dict):
        return None
    jobs = document.get("jobs")
    return document, {
        str(k): v
        for k, v in (jobs.items() if isinstance(jobs, dict) else [])
        if isinstance(v, dict)
    }


def is_staging(job: dict[object, object]) -> bool:
    """Whether the job's environment names staging or preview, read by the environment reader that the production rule uses."""
    value = job.get("environment")
    node: Node = (
        {VALUE: "", **{str(k): {VALUE: str(v)} for k, v in value.items()}}
        if isinstance(value, dict)
        else {VALUE: "" if value is None else str(value)}
    )
    return staging(node)


def names(value: object) -> list[str]:
    """A list of names written as one name or as a list; Unread for any other shape."""
    found = [value] if isinstance(value, str) else value
    if not isinstance(found, list) or not all(isinstance(n, str) for n in found):
        raise Unread
    return found


def admits(event: object, release: str) -> bool | None:
    """Whether a pull request event's branch filters let a request into the release branch start the workflow; None for a filter of another shape or with a pattern."""
    if event is None:
        return True
    if not isinstance(event, dict) or {"branches", "branches-ignore"} <= event.keys():
        return None
    listing = "branches" in event
    patterns = event.get("branches", event.get("branches-ignore"))
    if patterns is None:
        return True
    try:
        literal = names(patterns) if isinstance(patterns, list) else []
    except Unread:
        return None
    if not literal:
        return None
    if not listing and release in literal:
        return False
    if any(set(p) & GLOB_MARKS for p in literal):
        return None
    return not listing or release.casefold() in {p.casefold() for p in literal}


def request_events(
    document: dict[object, object], release: str
) -> dict[str, bool | None]:
    """Each pull request event of the workflow, with whether it can start on a request into the release branch."""
    on = document.get(True, document.get("on"))
    try:
        triggers = on if isinstance(on, dict) else dict.fromkeys(names(on))
    except Unread:
        return {"pull_request": None}
    return {
        event: admits(triggers[event], release)
        for event in ("pull_request", "pull_request_target")
        if event in triggers
    }


def and_arms(condition: str) -> list[str]:
    """The top-level `&&` parts of a GitHub condition without its `${{ }}`, each without the brackets around the whole of it; the whole condition when a top-level `||` joins it; Unread when its quotes, brackets or `${{ }}` do not close."""
    text = condition.strip()
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2]
    if "${{" in text or "}}" in text:
        raise Unread
    cuts: list[int] = []
    either, depth, quoted = False, 0, False
    for at, c in enumerate(text):
        if c == "'":
            quoted = not quoted
        elif not quoted and c in "()[]":
            depth += 1 if c in "([" else -1
        elif not quoted and depth == 0 and text[at : at + 2] in ("&&", "||"):
            either = either or c == "|"
            cuts += [at] if c == "&" and at - 1 not in cuts else []
        if depth < 0:
            raise Unread
    if depth or quoted:
        raise Unread
    bounds = cuts if not either else []
    parts = [
        text[a:b]
        for a, b in zip(
            [0, *(c + 2 for c in bounds)], [*bounds, len(text)], strict=True
        )
    ]
    return [unwrapped(part.strip()) for part in parts]


def unwrapped(arm: str) -> str:
    """An arm without the brackets that open at its start and close at its end."""
    while arm.startswith("("):
        depth = 0
        for at, c in enumerate(arm):
            depth += 1 if c == "(" else -1 if c == ")" else 0
            if depth == 0:
                break
        if at != len(arm) - 1:
            return arm
        arm = arm[1:-1].strip()
    return arm


def github_guard(arm: str, release: str, target: bool) -> bool:
    """Whether a condition arm is exactly one that a request into the release branch makes false; the event tests count only in a workflow with no `pull_request_target` event."""
    found = COMPARISON.fullmatch(arm)
    if found is None:
        return False
    side, op, value = found[1], found[2], found[3].replace("''", "'").casefold()
    if op == "!=" and side in ("github.base_ref", "github.event.pull_request.base.ref"):
        return value == release.casefold()
    return not target and (side, op, value) in (
        ("github.event_name", "!=", "pull_request"),
        ("github.event_name", "==", "push"),
    )


def github_stopped(
    jobs: dict[str, dict[object, object]],
    job: str,
    release: str,
    target: bool,
    seen: frozenset[str],
) -> bool | None:
    """Whether no request into the release branch starts the job: its own condition has a guard arm, or it has no condition and needs a stopped job; None when the reader cannot tell."""
    body = jobs.get(job)
    if body is None:
        return None
    try:
        if (condition := body.get("if")) is not None:
            if not isinstance(condition, str):
                raise Unread
            return any(
                github_guard(arm, release, target) for arm in and_arms(condition)
            )
        needed = names(body.get("needs") or [])
    except Unread:
        return None
    after = [
        github_stopped(jobs, n, release, target, seen | {job})
        for n in needed
        if n not in seen
    ]
    return True if True in after else None if None in after else False


def github_staging(
    name: str,
    text: str,
    loaded: tuple[dict[object, object], dict[str, dict[object, object]]],
    release: str,
    done: str,
) -> list[str]:
    """The staging deploy jobs, and the jobs that need them, that a pull request into the release branch starts in one workflow."""
    document, jobs = loaded
    events = request_events(document, release)
    if all(way is False for way in events.values()):
        return []
    target = "pull_request_target" in events
    needs: dict[str, list[str] | None] = {}
    for job, body in jobs.items():
        try:
            needs[job] = names(body.get("needs") or [])
        except Unread:
            needs[job] = None
    hits: list[str] = []
    for job, deploy in staged(
        needs, [j for j, body in jobs.items() if is_staging(body)]
    ).items():
        stop = github_stopped(jobs, job, release, target, frozenset())
        if stop:
            continue
        unread = stop is None and not unsure(job, deploy, needs)
        unread = unread or None in events.values()
        way = f"a pull request into `{release}`"
        fix = done + github_fix(text, job, jobs[job], release)
        hits.append(staging_finding(name, job, deploy, way, unread, fix, needs))
    return hits


def flat(rules: object) -> list[object]:
    """A rules list with the lists that a resolved `!reference` leaves inside it opened; Unread when it is not a list."""
    if not isinstance(rules, list):
        raise Unread
    return [
        item
        for rule in rules
        for item in (flat(rule) if isinstance(rule, list) else [rule])
    ]


def branch_rule(rule: object) -> bool:
    """A rule whose `if` is exactly one that a merge request pipeline never meets: a branch by name or a push."""
    condition = rule.get("if") if isinstance(rule, dict) else None
    return isinstance(condition, str) and (
        BRANCH_RULE.fullmatch(condition) is not None
        or condition == '$CI_PIPELINE_SOURCE == "push"'
    )


def gitlab_rules(rules: object, release: str, default: str) -> bool | None:
    """How a rules list meets a merge request into the release branch: False when its first rule is the exact release exclusion or every rule is a branch or push rule, True when a rule may match, None when an item is not one the reader can read."""
    items = flat(rules)
    never = {f'$CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "{release}"'}
    never |= (
        {"$CI_MERGE_REQUEST_TARGET_BRANCH_NAME == $CI_DEFAULT_BRANCH"}
        if default == release
        else set()
    )
    first = items[0] if items else None
    if (
        isinstance(first, dict)
        and first.keys() == {"if", "when"}
        and first["when"] == "never"
        and first["if"] in never
    ):
        return False
    if items and all(branch_rule(item) for item in items):
        return False
    readable = all(
        isinstance(item, dict)
        and "!reference" not in item
        and isinstance(item.get("if", ""), str)
        for item in items
    )
    return True if readable else None


def refs(value: object) -> list[str]:
    """The refs that an `only` or `except` value lists; Unread for a mapping with no `refs`, as the reader does not judge its other keys."""
    found = value.get("refs") if isinstance(value, dict) else value
    return names(found)


def gitlab_met(
    job: dict[object, object], release: str, default: str, made: bool | None
) -> bool | None:
    """Whether a merge request into the release branch starts the job by its own rules, `only` or `except`; `made` for a job with none, as GitLab adds such a job only to the merge request pipelines that the `workflow` rules make."""
    limits = {"rules", "only", "except"} & job.keys()
    if "rules" in limits:
        return None if len(limits) > 1 else gitlab_rules(job["rules"], release, default)
    if "except" in limits and "merge_requests" in refs(job["except"]):
        return False
    if "only" in limits:
        return "merge_requests" in refs(job["only"])
    return made


def gitlab_needs(job: dict[object, object]) -> list[tuple[str, bool]]:
    """Each job of this pipeline that this one needs, and whether that need is optional, from its `needs` and from each readable rule that can match a merge request; a need of another pipeline or project names none; Unread for a `needs` that is not a list of names and `job:` mappings."""
    lists = [
        job.get("needs"),
        *(
            r.get("needs")
            for r in readable_rules(job.get("rules"))
            if isinstance(r, dict) and not branch_rule(r)
        ),
    ]
    found: list[tuple[str, bool]] = []
    for value in (v for v in lists if v is not None):
        if not isinstance(value, list):
            raise Unread
        for need in value:
            if isinstance(need, dict) and {"project", "pipeline"} & need.keys():
                continue
            if isinstance(need, dict) and isinstance(need.get("job"), str):
                found.append((need["job"], need.get("optional") is True))
            elif isinstance(need, str):
                found.append((need, False))
            else:
                raise Unread
    return found


def readable_rules(rules: object) -> list[object]:
    """The rule items of a rules value; none when there is none or it is not a list, as the job's own judge reads that."""
    try:
        return flat(rules) if rules is not None else []
    except Unread:
        return []


def templates(
    data: dict[object, object], job: object, seen: frozenset[str] = frozenset()
) -> list[dict[object, object]] | None:
    """The templates that the job extends, directly or through other templates; None when one is not in the file."""
    if not isinstance(job, dict) or job.get("extends") is None:
        return []
    try:
        parents = names(job["extends"])
    except Unread:
        return None
    found: list[dict[object, object]] = []
    for name in parents:
        parent = data.get(name)
        above = (
            templates(data, parent, seen | {name})
            if isinstance(parent, dict) and name not in seen
            else []
        )
        if not isinstance(parent, dict) or above is None:
            return None
        found += [parent, *above]
    return found


def gitlab_stopped(
    jobs: dict[str, dict[object, object]],
    job: str,
    judge: Callable[[str], bool | None],
    seen: frozenset[str],
) -> bool | None:
    """Whether no merge request into the release branch starts the job: by its own limits, or, with none, through a job it needs without `optional`; None when the reader cannot tell."""
    met = judge(job)
    if met is False:
        return True
    if {"rules", "only", "except"} & jobs[job].keys():
        return False if met else None
    try:
        needed = gitlab_needs(jobs[job])
    except Unread:
        return None
    after = [
        gitlab_stopped(jobs, n, judge, seen | {job})
        for n, optional in needed
        if not optional and n in jobs and n not in seen
    ]
    return True if True in after else None if met is None or None in after else False


def workflow_made(
    data: dict[object, object], release: str, default: str
) -> tuple[bool | None, bool]:
    """Whether the `workflow` rules make a merge request pipeline into the release branch, for the jobs with no limits of their own, and whether they close it to every job; an `include` may hold those rules."""
    workflow = data.get("workflow")
    rules = workflow.get("rules") if isinstance(workflow, dict) else None
    if rules is None:
        return (
            None
            if "include" in data
            or workflow is not None
            and not isinstance(workflow, dict)
            else False
        ), False
    try:
        made = gitlab_rules(rules, release, default)
    except Unread:
        return None, False
    return made, made is False


def gitlab_staging(
    name: str,
    loaded: tuple[dict[object, object], dict[str, dict[object, object]]],
    release: str,
    default: str,
    done: str,
) -> list[str]:
    """The staging deploy jobs, and the jobs that need them, that a merge request into the release branch starts in the pipeline."""
    data, jobs = loaded
    made, closed = workflow_made(data, release, default)
    if closed:
        return []

    def judge(job: str) -> bool | None:
        try:
            met = gitlab_met(jobs[job], release, default, made)
        except Unread:
            return None
        return None if met and templates(data, data.get(job)) is None else met

    needs: dict[str, list[str] | None] = {}
    for job, body in jobs.items():
        try:
            needs[job] = [n for n, _ in gitlab_needs(body)]
        except Unread:
            needs[job] = None
    found: dict[str, str] = {}
    for job, deploy in staged(
        needs, [j for j, body in jobs.items() if is_staging(body)]
    ).items():
        stop = gitlab_stopped(jobs, job, judge, frozenset())
        if not stop:
            way = f"a merge request into `{release}`"
            fix = done + gitlab_fix(data, job, jobs[job], release)
            unread = stop is None and not unsure(job, deploy, needs)
            found[job] = staging_finding(name, job, deploy, way, unread, fix, needs)
    joined = chains(found, needs)
    return [hit + together(joined[job]) for job, hit in found.items()]


def chains(
    found: dict[str, str], needs: dict[str, list[str] | None]
) -> dict[str, list[str]]:
    """Each refused job with the refused jobs that one `needs` chain joins it to, in the order of the refusals."""
    groups = {job: {job} for job in found}
    for job in found:
        for need in needs[job] or []:
            if need in groups and groups[need] is not groups[job]:
                joined = groups[job] | groups[need]
                groups.update(dict.fromkeys(joined, joined))
    return {job: [j for j in found if j in groups[job]] for job in found}


def together(jobs: list[str]) -> str:
    if len(jobs) < 2:
        return ""
    listed = ", ".join(f"`{job}`" for job in jobs[:-1])
    return f". Change {listed} and `{jobs[-1]}` together, as a job whose needed job is absent from the pipeline is an error"


def staged(needs: dict[str, list[str] | None], deploys: list[str]) -> dict[str, str]:
    """Each staging deploy job, and each job that needs one directly or through other jobs, with the deploy job it runs after; a job whose `needs` the reader cannot read may run after the first one."""
    found = {job: job for job in deploys}
    found |= {
        job: deploys[0]
        for job, wanted in needs.items()
        if wanted is None and deploys and job not in found
    }
    grew = True
    while grew:
        grew = False
        for job, wanted in needs.items():
            reached = next((found[n] for n in wanted or [] if n in found), "")
            if reached and job not in found:
                found[job] = reached
                grew = True
    return found


def unsure(job: str, deploy: str, needs: dict[str, list[str] | None]) -> bool:
    """Whether the job is refused only because the reader cannot read its `needs`, so it may run after a staging deploy."""
    return job != deploy and needs[job] is None


def staging_finding(
    name: str,
    job: str,
    deploy: str,
    way: str,
    unread: bool,
    fix: str,
    needs: dict[str, list[str] | None],
) -> str:
    what = (
        "deploys to staging"
        if job == deploy
        else f"may run after the staging deploy job `{deploy}`, as the reader cannot read its `needs`,"
        if unsure(job, deploy, needs)
        else f"runs after the staging deploy job `{deploy}`"
    )
    return f"{name}: job `{job}` {what} on {way}{unread and ', and the reader cannot read its trigger or condition as one that stops such a request' or ''}; {fix}"


def condition_style(text: str, job: str) -> str | None:
    """How the job's `if` is written in the file: None for a plain value, else its quote or block mark."""
    import yaml

    node = yaml.compose(text, Loader=yaml.SafeLoader)
    for key in ("jobs", job, "if"):
        node = (
            next((v for k, v in node.value if k.value == key), None)
            if isinstance(node, yaml.MappingNode)
            else None
        )
    return node.style if isinstance(node, yaml.ScalarNode) else "?"


def github_fix(text: str, job_id: str, job: dict[object, object], release: str) -> str:
    """The exact condition line for a job with no condition or a plain one, when YAML loads it as the wanted condition; else the rule in words."""
    import yaml

    guard = f"github.base_ref != '{release}'"
    condition = job.get("if")
    inner = condition.strip() if isinstance(condition, str) else ""
    if inner.startswith("${{") and inner.endswith("}}"):
        inner = inner[3:-2].strip()
    wanted = f"${{{{ ({inner}) && {guard} }}}}" if inner else guard
    line = f"if: {wanted}"
    try:
        exact = (condition is None or condition_style(text, job_id) is None) and (
            yaml.safe_load(line) == {"if": wanted}
        )
    except yaml.YAMLError:
        exact = False
    fix = (
        f"Set the job's condition to `{line}`"
        if exact
        else f"Make `{guard}` one top-level `&&` part of the job's whole condition, in a form that YAML loads"
    )
    return f"{fix}. If the job also runs checks that the release request needs, move the deploy steps to a job of their own first"


def gitlab_fix(
    data: dict[object, object], job_id: str, job: dict[object, object], release: str
) -> str:
    """Exact lines only for a job whose limits are its own readable `rules`, or that has no limits and no template; else the rule in words."""
    rule = f'if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "{release}"'
    own = data.get(job_id)
    own = own if isinstance(own, dict) else {}
    limits = {"rules", "only", "except", "when"}
    above = templates(data, own)
    if above is not None and not any(limits & t.keys() for t in above):
        if limits & job.keys() == {"rules"} and readable(own.get("rules")):
            return f"Put these lines first under its `rules:`: `- {rule}` and `  when: never`"
        if not limits & job.keys() and "extends" not in own:
            return f"Give it these `rules:` lines: `- {rule}`, `  when: never` and `- when: on_success`"
    return (
        f"Give it `rules:` whose first item is `{rule}` with `when: never`, then rules that keep "
        "the pipelines it runs in and the `when` it runs with now, and remove its `only` and `except`, "
        "also those it takes from a template"
    )


def readable(rules: object) -> bool:
    try:
        return all(isinstance(r, dict) and "!reference" not in r for r in flat(rules))
    except Unread:
        return False


def staging_hits(
    name: str, text: str, release: str, default: str, done: str
) -> list[str]:
    """The staging lines of one CI file; one line for a file that names a staging or preview environment and does not load; none without PyYAML, as the check run that has it judges the file."""
    from importlib.util import find_spec

    if find_spec("yaml") is None:
        return []
    loaded = ci_document(name, text)
    if loaded is None:
        lower = text.lower()
        return (
            [
                f"{name}: the reader cannot load this file, so it cannot tell which jobs a request into `{release}` starts; make the file load as YAML"
            ]
            if "staging" in lower or "preview" in lower
            else []
        )
    if name == ".gitlab-ci.yml":
        return gitlab_staging(name, loaded, release, default, done)
    return github_staging(name, text, loaded, release, done)
