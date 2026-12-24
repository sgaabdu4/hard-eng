"""One run owns staging from its deploy to the end of its test: the staging deploy jobs of a project's GitHub workflows and GitLab pipeline, judged by the group that holds each one, and by one group for them all (#1665)."""

import re
from dataclasses import dataclass

from release_deploys import cut_points, environment_words, production
from release_staging import (
    Document,
    Unread,
    and_arms,
    environment,
    events_of,
    field,
    flat,
    github_needs,
    names,
    needed_jobs,
    refs,
    staged,
)

PER_RUN = ("github.run_id", "github.run_number", "github.run_attempt", "github.sha")
PER_RUN += ("github.event.after", "github.event.head_commit")
PER_PIPELINE = ("CI_COMMIT_SHA", "CI_COMMIT_SHORT_SHA", "CI_JOB_ID")
PER_PIPELINE += ("CI_PIPELINE_ID", "CI_PIPELINE_IID")
PULL_EVENTS = frozenset(("pull_request", "pull_request_target"))
# Each expression that is false on a push to `develop`, with the pull request events it cancels for.
NO_CANCEL_ON_DEVELOP = {
    "${{ github.event_name == 'pull_request' }}": frozenset(("pull_request",)),
    "${{ github.event_name != 'push' }}": PULL_EVENTS,
    "${{ github.ref != 'refs/heads/develop' }}": PULL_EVENTS,
}
# A part of a group that differs between a push run and a pull request run. The ref of a `pull_request_target` run is a branch, so it can be the ref of a push.
APART = re.compile(
    r"github\.(?:head_ref|event_name|event\.number|event\.pull_request\.number)\b"
)
OWN_REF = re.compile(r"github\.(?:ref|ref_name)\b")
BY_BRANCH = re.compile(r"github\.(?:ref|ref_name|head_ref)\b")
ONE_BRANCH = re.compile(r"github\.ref(?:_name)?\s*==\s*'(?:refs/heads/)?([^']+)'")
# An environment name that one branch test picks: the branch, the name on it, the name elsewhere.
PICKED = re.compile(
    r"\$\{\{\s*github\.ref(?:_name)?\s*==\s*'(?:refs/heads/)?([^']+)'"
    r"\s*&&\s*'([^']*)'\s*\|\|\s*'([^']*)'\s*\}\}"
)
OF_A_REQUEST = re.compile(
    r"github\.event_name\s*==\s*'pull_request(?:_target)?'"
    r"|github\.(?:base_ref|event\.pull_request\.base\.ref)\s*==\s*'[^']+'"
)
MERGE_REQUEST = re.compile(r"""\$CI_PIPELINE_SOURCE == (["'])merge_request_event\1""")
GITHUB_FIX = (
    "Give the workflow a `concurrency` group that every such run shares, with no "
    "`cancel-in-progress: true`; a deploy and its test in one job may hold it on the job"
)
OWN_CHECK = "In the test, first compare the served revision with its own commit"


@dataclass
class Deploy:
    """A staging deploy job: where its job line is, the group that holds staging, the tests after it, and the branches that deploy."""

    file: str
    line: int
    job: str
    tests: list[str]
    group: str | None
    fix: str
    branches: set[str] | None

    def finding(self, why: str) -> str:
        return (
            f"{self.file}:{self.line}: job `{self.job}` deploys to staging, and no one run "
            f"owns staging{why}. {OWN_CHECK}"
        )


def job_lines(text: str, github: bool) -> dict[str, int]:
    """The line of each job's key in the file."""
    import yaml

    try:
        document = list(yaml.compose_all(text, Loader=yaml.SafeLoader))[-1]
    except (yaml.YAMLError, IndexError):
        return {}
    pairs = document.value if isinstance(document, yaml.MappingNode) else []
    if github:
        jobs = next((v for k, v in pairs if k.value == "jobs"), None)
        pairs = jobs.value if isinstance(jobs, yaml.MappingNode) else []
    return {str(k.value): k.start_mark.line + 1 for k, _ in pairs}


def is_staging_deploy(job: dict[object, object]) -> bool:
    """A preview alone is a copy of its own request, so it is not the one staging environment."""
    return "staging" in environment_words(environment(job))


def after_it(needs: dict[str, list[str] | None], deploy: str) -> list[str]:
    """The jobs that run after the deploy job, directly or through other jobs."""
    readable: dict[str, list[str] | None] = {j: n or [] for j, n in needs.items()}
    return [job for job in staged(readable, [deploy]) if job != deploy]


def tests_of(
    jobs: dict[str, dict[object, object]],
    needs: dict[str, list[str] | None],
    deploy: str,
    requests: set[str],
) -> list[str]:
    """The jobs after the deploy that can test it: no job of requests alone, no job of production alone, and no job after one."""
    live = {
        j
        for j, b in jobs.items()
        if production(environment(b)) and not is_staging_deploy(b)
    }
    live |= {after for job in live for after in after_it(needs, job)}
    return [j for j in after_it(needs, deploy) if j not in live | requests]


def github_of_requests(job: dict[object, object]) -> bool:
    """Whether the job runs only for a pull request, or never."""
    if job.get("if") is False:
        return True
    try:
        condition = field(job, "if", str)
        arms: list[str] = [] if condition is None else and_arms(condition)
    except Unread:
        return False
    return any(OF_A_REQUEST.fullmatch(arm) for arm in arms)


def cancels(concurrency: object, events: set[str]) -> bool:
    """Whether a newer run can stop a push to `develop` that holds this group."""
    if not isinstance(concurrency, dict):
        return False
    cancel = concurrency.get("cancel-in-progress", False)
    if cancel is False:
        return False
    if not isinstance(cancel, str) or cancel not in NO_CANCEL_ON_DEVELOP:
        return True
    group = str(concurrency.get("group"))
    by_ref = OWN_REF.search(group) is not None and "github.base_ref" not in group
    return any(
        not (APART.search(group) or (by_ref and event == "pull_request"))
        for event in NO_CANCEL_ON_DEVELOP[cancel] & events
    )


def group_of(concurrency: object, events: set[str]) -> str | None:
    """The group of a `concurrency` value that two runs share and that keeps the running one; None when it has none."""
    group = concurrency.get("group") if isinstance(concurrency, dict) else concurrency
    if not isinstance(group, str) or any(word in group for word in PER_RUN):
        return None
    return None if cancels(concurrency, events) else group


def deploying_branches(
    job: dict[object, object], triggers: dict[object, object]
) -> set[str] | None:
    """The branches whose runs deploy; None when they are not a list of names."""
    try:
        condition = field(job, "if", str)
        arms: list[str] = [] if condition is None else and_arms(condition)
    except Unread:
        arms = []
    for arm in arms:
        if found := ONE_BRANCH.fullmatch(arm):
            return {found[1]}
    named = job.get("environment")
    named = named.get("name") if isinstance(named, dict) else named
    picked = PICKED.fullmatch(str(named).strip())
    if picked and "staging" in picked[2]:
        return {picked[1]}
    if "push" not in triggers:
        return set()
    push = triggers["push"]
    branches = push.get("branches") if isinstance(push, dict) else None
    try:
        listed = names(branches)
    except Unread:
        return None
    if any(set("*?[+!") & set(b) for b in listed):
        return None
    return set(listed) - ({picked[1]} if picked else set())


def github_deploys(name: str, loaded: Document, lines: dict[str, int]) -> list[Deploy]:
    """The staging deploy jobs of a workflow. GitHub frees a job's group when the job ends, so a later job needs the workflow's group."""
    document, jobs = loaded
    try:
        triggers = events_of(document)
        events = {str(event) for event in triggers}
    except Unread:
        triggers, events = dict[object, object](), {"push", *PULL_EVENTS}
    if events and events <= PULL_EVENTS | {"workflow_call"}:
        return []
    top = document.get("concurrency")
    needs = github_needs(jobs)
    requests = {j for j, b in jobs.items() if github_of_requests(b)}
    found: list[Deploy] = []
    for job, body in jobs.items():
        if job in requests or not is_staging_deploy(body):
            continue
        tests = tests_of(jobs, needs, job, requests)
        own = body.get("concurrency")
        group = group_of(top, events)
        if group is None and not tests and not cancels(top, events):
            group = group_of(own, events)
        branches = deploying_branches(body, triggers)
        found.append(
            Deploy(name, lines.get(job, 1), job, tests, group, GITHUB_FIX, branches)
        )
    return found


def merge_request_if(condition: object) -> bool:
    """Whether a rule's `if` holds only in a merge request pipeline."""
    if not isinstance(condition, str) or cut_points(condition, "||") != []:
        return False
    cuts = cut_points(condition, "&&")
    if cuts is None:
        return False
    ends = [0, *(c + 2 for c in cuts)], [*cuts, len(condition)]
    return any(
        MERGE_REQUEST.fullmatch(condition[a:b].strip())
        for a, b in zip(*ends, strict=True)
    )


def gitlab_of_requests(job: dict[object, object]) -> bool:
    """Whether only a merge request pipeline gets the job."""
    try:
        if "rules" in job:
            live = [
                rule
                for rule in flat(job["rules"])
                if not (isinstance(rule, dict) and rule.get("when") == "never")
            ]
            return bool(live) and all(
                isinstance(rule, dict) and merge_request_if(rule.get("if"))
                for rule in live
            )
        return "only" in job and set(refs(job["only"])) == {"merge_requests"}
    except Unread:
        return False


def stage_needs(
    data: dict[object, object], jobs: dict[str, dict[object, object]]
) -> dict[str, list[str] | None]:
    """The jobs that each job runs after: those it needs, or, with no `needs`, each job of an earlier stage."""
    try:
        listed = names(data.get("stages", ["build", "test", "deploy"]))
    except Unread:
        listed: list[str] = []
    order = [".pre", *(s for s in listed if s not in (".pre", ".post")), ".post"]
    at = {
        job: order.index(stage)
        for job, body in jobs.items()
        if isinstance(stage := body.get("stage", "test"), str) and stage in order
    }
    needs = needed_jobs(jobs)
    for job, body in jobs.items():
        if job in at and "needs" not in body and needs[job] == []:
            needs[job] = [other for other in at if at[other] < at[job]]
    return needs


def gitlab_deploys(name: str, loaded: Document, lines: dict[str, int]) -> list[Deploy]:
    """The staging deploy jobs of the pipeline; the group is the `resource_group` that the job shares with each job after it, none of them `interruptible`."""
    data, jobs = loaded
    default = data.get("default")
    stops = isinstance(default, dict) and default.get("interruptible") is True
    needs = stage_needs(data, jobs)
    requests = {j for j, b in jobs.items() if gitlab_of_requests(b)}
    found: list[Deploy] = []
    for job, body in jobs.items():
        if job in requests or not is_staging_deploy(body):
            continue
        tests = tests_of(jobs, needs, job, requests)
        group = body.get("resource_group")
        held = (
            isinstance(group, str)
            and not any(word in group for word in PER_PIPELINE)
            and all(
                jobs[j].get("resource_group") == group
                and jobs[j].get("interruptible", stops) is not True
                for j in [job, *tests]
            )
        )
        fix = (
            f"Give `{job}` and each job after it the same `resource_group` and no "
            "`interruptible: true`; set its process mode to `oldest_first` through the GitLab API"
        )
        owned = group if held else None
        found.append(Deploy(name, lines.get(job, 1), job, tests, owned, fix, set()))
    return found


def shared_key(deploy: Deploy) -> str:
    """The group as the host compares it: no case or spaces, and `github.workflow` differs for each file."""
    key = "".join(str(deploy.group).split()).casefold()
    return f"{key} {deploy.file}" if "github.workflow" in key else key


def judged(deploys: list[Deploy]) -> list[str]:
    """The findings of one host's deploys: each one that no run owns; else each one when they hold different groups, or a group for each branch while more than one branch deploys."""
    hits: list[str] = []
    for deploy in deploys:
        if deploy.group is None:
            listed = ", ".join(f"`{test}`" for test in deploy.tests)
            end = f"{listed} ends" if listed else "its test ends"
            hits.append(deploy.finding(f" until {end}; {deploy.fix}"))
    owned = [d for d in deploys if d.group is not None]
    if len({shared_key(d) for d in owned}) > 1:
        held = ", ".join(f"`{d.file}` job `{d.job}` holds `{d.group}`" for d in owned)
        why = f", as the deploy jobs hold different groups: {held}; give each the same group"
        return hits + [d.finding(why) for d in owned]
    branches = [d.branches for d in owned]
    many = None in branches or len(set().union(*(b or set() for b in branches))) > 1
    for deploy in owned if many else []:
        if BY_BRANCH.search(str(deploy.group)):
            why = (
                f", as `{deploy.group}` is another group for each branch and more than one "
                "branch deploys; use one group with no branch name"
            )
            hits.append(deploy.finding(why))
    return hits


def owner_hits(files: list[tuple[str, str, Document]]) -> list[str]:
    """The staging owner findings of the CI files, each given with its text and its loaded document; the groups of one host are compared across its files."""
    github: list[Deploy] = []
    gitlab: list[Deploy] = []
    for name, text, loaded in files:
        workflow = name != ".gitlab-ci.yml"
        if not any(is_staging_deploy(job) for job in loaded[1].values()):
            continue
        lines = job_lines(text, workflow)
        if workflow:
            github += github_deploys(name, loaded, lines)
        else:
            gitlab += gitlab_deploys(name, loaded, lines)
    return judged(github) + judged(gitlab)
