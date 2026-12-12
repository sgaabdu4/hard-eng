"""HE-RELEASE-BRANCH: only a push to the release branch starts a production deploy job, in a GitHub workflow or a GitLab pipeline."""

import re
from pathlib import Path

RELEASE_HEADER = (
    "HE-RELEASE-BRANCH: only the release merge deploys to production. Gate each job on "
    "the release branch, or move it to a workflow that only a push to that branch starts; "
    "work merges to `develop` (.agents/skills/he/references/integrations.md, Hosting)"
)
GITHUB_BRANCH = re.compile(r"refs/heads/([\w./-]+)|ref_name\s*==\s*['\"]([^'\"]+)['\"]")
GITLAB_BRANCH = re.compile(r"CI_COMMIT_(?:BRANCH|REF_NAME)\s*==\s*['\"]([^'\"]+)['\"]")
RELEASE_WORDS = ("default_branch", "CI_DEFAULT_BRANCH", "CI_COMMIT_TAG")
GITLAB_KEYS = {
    "stages",
    "variables",
    "workflow",
    "default",
    "include",
    "image",
    "services",
}
ANY = "a push to any branch"


def production(target: object) -> bool:
    if isinstance(target, dict):
        target = target.get("name")
    if not isinstance(target, str):
        return False
    return (
        "production"
        in "".join(c if c.isalpha() else " " for c in target.lower()).split()
    )


def pushed_branches(triggers: object, release: str) -> list[str]:
    """How a workflow's triggers run it on another branch than the release branch, as a finding names each way."""
    listed = [triggers] if isinstance(triggers, str) else triggers
    events: dict[object, object] = (
        triggers
        if isinstance(triggers, dict)
        else dict.fromkeys(listed if isinstance(listed, list) else [])
    )
    found: list[str] = []
    if "push" in events:
        push = events["push"] if isinstance(events["push"], dict) else {}
        branches = push.get("branches")
        if isinstance(branches, list):
            found += [f"a push to `{b}`" for b in branches if b != release]
        elif "tags" not in push or "branches-ignore" in push:
            found.append(ANY)
    if {"pull_request", "pull_request_target"} & set(events):
        found.append("a pull request")
    return found


def job_ways(
    condition: str, names: list[str], release: str, open_ways: list[str]
) -> list[str]:
    """How a production job runs on another branch than the release branch: each other branch its condition names; with no condition, each way its triggers open; a condition that names no branch is not read."""
    if release in names or any(word in condition for word in RELEASE_WORDS):
        return []
    if names:
        return [f"a push to `{n}`" for n in names]
    return [] if condition else open_ways


def findings(name: str, job_id: object, ways: list[str], release: str) -> list[str]:
    return [
        f"{name}: job `{job_id}` deploys to production on {way}; only a push to `{release}` may start it"
        for way in ways
    ]


def github_hits(name: str, doc: object, release: str) -> list[str]:
    from ci_jobs import workflow_jobs

    triggers = doc.get("on", doc.get(True)) if isinstance(doc, dict) else None
    reached = pushed_branches(triggers, release)
    hits: list[str] = []
    for job_id, job in workflow_jobs(doc).items():
        if not isinstance(job, dict) or not production(job.get("environment")):
            continue
        condition = str(job.get("if") or "")
        names = [a or b for a, b in GITHUB_BRANCH.findall(condition)]
        hits += findings(
            name, job_id, job_ways(condition, names, release, reached), release
        )
    return hits


def gitlab_hits(name: str, doc: object, release: str) -> list[str]:
    hits: list[str] = []
    for job_id, job in doc.items() if isinstance(doc, dict) else ():
        if (
            job_id in GITLAB_KEYS
            or str(job_id).startswith(".")
            or not isinstance(job, dict)
            or not production(job.get("environment"))
        ):
            continue
        rules = [job.get(key) for key in ("only", "except") if key in job] + [
            rule["if"]
            for rule in job.get("rules") or ()
            if isinstance(rule, dict) and "if" in rule
        ]
        only = job.get("only")
        listed = only.get("refs") if isinstance(only, dict) else only
        refs: list[str] = (
            [r for r in listed if isinstance(r, str)]
            if isinstance(listed, list)
            else []
        )
        if "tags" in refs:
            continue
        condition = str(rules) if rules else ""
        names = GITLAB_BRANCH.findall(condition) + refs
        hits += findings(
            name, job_id, job_ways(condition, names, release, [ANY]), release
        )
    return hits


def release_hits(root: Path, texts: dict[str, str]) -> list[str]:
    """Each production deploy job that another branch than the release branch starts, in the CI files among `texts`."""
    from ci_jobs import parse_workflows
    from dependency_graph import is_workflow
    from forge import release_branch

    ci = {
        n: t
        for n, t in sorted(texts.items())
        if (is_workflow(n) or n == ".gitlab-ci.yml") and "production" in t
    }
    if not ci:
        return []
    release = release_branch(root) or "main"
    return [
        hit
        for name, doc in parse_workflows(ci).items()
        for hit in (gitlab_hits if name == ".gitlab-ci.yml" else github_hits)(
            name, doc, release
        )
    ]
