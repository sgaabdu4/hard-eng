"""Only a push to the release branch starts a production deploy job, in a GitHub workflow or a GitLab pipeline; read by indent, as the CI gate job has no YAML library."""

import re
from pathlib import Path

RELEASE_HEADER = (
    "CI production deploy: only the release merge deploys to production. Gate each job on "
    "the release branch, or move it to a workflow that only a push to that branch starts; "
    "work merges to `develop` (.agents/skills/he/references/integrations.md, Release flow)"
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
ITEMS = "-"
VALUE = ""
BLOCK_MARKS = {"|", "|-", "|+", ">", ">-", ">+"}

Node = dict[str, "Node | str | list[str]"]


def outline(text: str) -> Node:
    """Each key's inline value under '' and its list items under '-', nested by indent; enough of YAML for triggers, jobs and conditions."""
    root: Node = {}
    stack: list[tuple[int, Node]] = [(-1, root)]
    block: tuple[int, Node] | None = None
    for raw in text.split("\n"):
        line = raw.split(" #")[0].rstrip()
        stripped = line.lstrip()
        if not stripped or stripped.startswith("#"):
            continue
        depth = len(line) - len(stripped)
        if block and depth > block[0]:
            block[1][VALUE] = f"{block[1][VALUE]} {stripped}".strip()
            continue
        block = None
        while len(stack) > 1 and stack[-1][0] >= depth:
            stack.pop()
        parent = stack[-1][1]
        if stripped.startswith("- "):
            items = parent.setdefault(ITEMS, [])
            if isinstance(items, list):
                items.append(stripped[2:].strip())
            continue
        key, _, value = stripped.partition(":")
        node: Node = {VALUE: value.strip()}
        if value.strip() in BLOCK_MARKS:
            node[VALUE], block = "", (depth, node)
        parent[unquoted(key)] = node
        stack.append((depth, node))
    return root


def unquoted(text: str) -> str:
    return text.strip().strip("'\"")


def child(node: object, key: str) -> Node | None:
    found = node.get(key) if isinstance(node, dict) else None
    return found if isinstance(found, dict) else None


def inline(node: Node | None) -> str:
    value = node.get(VALUE) if node else None
    return value if isinstance(value, str) else ""


def listed(node: Node | None) -> list[str]:
    """A list written inline (`[a, b]`), as one word, or as `- ` items."""
    value = inline(node)
    if value:
        return [unquoted(v) for v in value.strip("[]").split(",") if unquoted(v)]
    items = node.get(ITEMS) if node else None
    return [unquoted(item) for item in items] if isinstance(items, list) else []


def keys(node: Node | None) -> list[str]:
    return [k for k in node or {} if k not in (VALUE, ITEMS)]


def production(node: Node | None) -> bool:
    target = inline(node) or inline(child(node, "name"))
    return (
        "production"
        in "".join(c if c.isalpha() else " " for c in target.lower()).split()
    )


def pushed_branches(triggers: Node | None, release: str) -> list[str]:
    """How a workflow's triggers run it on another branch than the release branch, as a finding names each way."""
    events = listed(triggers) or keys(triggers)
    found: list[str] = []
    if "push" in events:
        push = child(triggers, "push")
        branches = child(push, "branches")
        if branches is not None:
            found += [f"a push to `{b}`" for b in listed(branches) if b != release]
        elif child(push, "tags") is None or child(push, "branches-ignore") is not None:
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


def findings(name: str, job_id: str, ways: list[str], release: str) -> list[str]:
    return [
        f"{name}: job `{job_id}` deploys to production on {way}; only a push to `{release}` may start it"
        for way in ways
    ]


def github_hits(name: str, doc: Node, release: str) -> list[str]:
    reached = pushed_branches(child(doc, "on"), release)
    hits: list[str] = []
    jobs = child(doc, "jobs")
    for job_id in keys(jobs):
        job = child(jobs, job_id)
        if not production(child(job, "environment")):
            continue
        needed = listed(child(job, "needs"))
        if any(child(child(jobs, n), "if") is not None for n in needed):
            continue
        condition = inline(child(job, "if"))
        names = [a or b for a, b in GITHUB_BRANCH.findall(condition)]
        hits += findings(
            name, job_id, job_ways(condition, names, release, reached), release
        )
    return hits


def gitlab_hits(name: str, doc: Node, release: str) -> list[str]:
    if child(doc, "workflow") is not None:
        return []
    hits: list[str] = []
    for job_id in keys(doc):
        job = child(doc, job_id)
        if (
            job_id in GITLAB_KEYS
            or job_id.startswith(".")
            or child(job, "extends") is not None
            or not production(child(job, "environment"))
        ):
            continue
        only = child(job, "only")
        refs = listed(child(only, "refs")) if child(only, "refs") else listed(only)
        if "tags" in refs:
            continue
        written = (child(job, "rules") or {}).get(ITEMS)
        rules = [
            r
            for r in (written if isinstance(written, list) else [])
            if r.startswith("if:")
        ]
        condition = " ".join([*rules, *refs, *listed(child(job, "except"))])
        names = GITLAB_BRANCH.findall(condition) + refs
        hits += findings(
            name, job_id, job_ways(condition, names, release, [ANY]), release
        )
    return hits


def release_hits(root: Path, texts: dict[str, str]) -> list[str]:
    """Each production deploy job that another branch than the release branch starts, in the CI files among `texts`."""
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
        for name, text in ci.items()
        for hit in (gitlab_hits if name == ".gitlab-ci.yml" else github_hits)(
            name, outline(text), release
        )
    ]
