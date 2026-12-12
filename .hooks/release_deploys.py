"""Only a push to the release branch starts a production deploy job, in a GitHub workflow or a GitLab pipeline; read by indent, as the CI gate job has no YAML library."""

from pathlib import Path

RELEASE_HEADER = (
    "CI production deploy: only the release merge deploys to production. Gate each job on "
    "the release branch, or move it to a workflow that only a push to that branch starts; "
    "work merges to `develop` (.agents/skills/he/references/integrations.md, Release flow)"
)
GITLAB_KEYS = {
    "stages",
    "variables",
    "workflow",
    "default",
    "include",
    "image",
    "services",
}
GITLAB_REFS = {
    "tags",
    "merge_requests",
    "schedules",
    "web",
    "api",
    "triggers",
    "pipelines",
    "external",
    "chat",
}
NOT_DEPLOYS = {"verify", "prepare", "access", "stop"}
BRANCH_SIDES = {"github.ref", "$CI_COMMIT_BRANCH", "$CI_COMMIT_REF_NAME"}
RELEASE_SIDES = {"github.event.repository.default_branch", "$CI_DEFAULT_BRANCH"}
NARROWING = ("ref", "needs.", "inputs.", "vars.", "env.", "steps.", "$CI_", "$")
STATUS_CALLS = ("always()", "cancelled()", "failure()")
UNREADABLE = ["a limit the reader cannot follow"]
ANY = "a push to any branch"
ITEMS = "-"
NODES = "-:"
VALUE = ""
BLOCK_MARKS = {"|", "|-", "|+", ">", ">-", ">+"}

Node = dict[str, object]


def outline(text: str) -> Node:
    """Each key's inline value under '', its list items under '-' and the mappings among them under '-:', nested by indent; enough of YAML for triggers, jobs and conditions."""
    root: Node = {}
    stack: list[tuple[int, Node]] = [(-1, root)]
    block: tuple[int, Node] | None = None
    owner: tuple[int, Node] | None = None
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
        item = stripped.startswith("- ")
        owner = None if owner and not item and depth <= owner[0] else owner
        unwind(stack, depth, owner if item else None)
        parent = stack[-1][1]
        if item:
            add_item(stack, parent, depth, stripped[2:].strip())
            continue
        key, _, value = stripped.partition(":")
        node: Node = {VALUE: value.strip()}
        if value.strip() in BLOCK_MARKS:
            node[VALUE], block = "", (depth, node)
        parent[unquoted(key)] = node
        stack.append((depth, node))
        if not value.strip():
            owner = (depth, node)
    return root


def unwind(
    stack: list[tuple[int, Node]], depth: int, owner: tuple[int, Node] | None
) -> None:
    """Close the nodes this line leaves; a `- ` item at its key's own indent stays under that key."""
    if owner and owner[0] == depth:
        while stack[-1][1] is not owner[1]:
            stack.pop()
        return
    while len(stack) > 1 and stack[-1][0] >= depth:
        stack.pop()


def add_item(
    stack: list[tuple[int, Node]], parent: Node, depth: int, text: str
) -> None:
    """Keep a `- ` item as text, and a `- key: value` item also as a mapping that later lines extend."""
    items = parent.setdefault(ITEMS, [])
    if isinstance(items, list):
        items.append(text)
    key, colon, value = text.partition(":")
    if colon and not text.startswith(("'", '"')):
        entry: Node = {unquoted(key): {VALUE: value.strip()}}
        nodes = parent.setdefault(NODES, [])
        if isinstance(nodes, list):
            nodes.append(entry)
        stack.append((depth, entry))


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
    return [unquoted(str(item)) for item in items] if isinstance(items, list) else []


def mappings(node: Node | None) -> list[Node]:
    found = node.get(NODES) if node else None
    return [n for n in found if isinstance(n, dict)] if isinstance(found, list) else []


def keys(node: Node | None) -> list[str]:
    return [k for k in node or {} if k not in (VALUE, ITEMS, NODES)]


def production(node: Node | None) -> bool:
    if unquoted(inline(child(node, "action"))) in NOT_DEPLOYS:
        return False
    target = inline(node)
    if target.startswith("{"):
        target = target.partition("name:")[2].split(",")[0].rstrip("}")
    target = target or inline(child(node, "name"))
    return (
        "production"
        in "".join(c if c.isalpha() else " " for c in target.lower()).split()
    )


def judged(condition: str, release: str) -> list[str] | None:
    """Each other way the condition admits; [] when it limits the job to the release branch; UNREADABLE when it may limit the branch in a way the reader cannot follow; None when it sets no branch limit."""
    clauses = condition.replace("${{", " ").replace("}}", " ")
    for joint in ("&&", "||", "(", ")"):
        clauses = clauses.replace(joint, "\n")
    ways: list[str] = []
    limited = unknown = False
    for clause in clauses.split("\n"):
        op = "!=" if "!=" in clause else "==" if "==" in clause else ""
        left, _, right = clause.partition(op) if op else (clause, "", "")
        sides = {unquoted(left).removeprefix("!"), unquoted(right)}
        branch = bool(sides & BRANCH_SIDES) or any(
            s.endswith("ref_name") for s in sides
        )
        names = [
            s.removeprefix("refs/heads/")
            for s in sides - BRANCH_SIDES - RELEASE_SIDES
            if not s.endswith("ref_name")
        ]
        release_side = bool(sides & RELEASE_SIDES) or (branch and release in names)
        if op == "==" and release_side and not set(names) - {release}:
            limited = True
        elif op == "==" and branch:
            ways += [f"a push to `{n}`" for n in names if n != release]
        elif op == "!=" and release_side:
            ways.append(ANY)
        elif op == "!=" and branch or any(word in clause for word in NARROWING):
            unknown = True
    if ways:
        return list(dict.fromkeys(ways))
    return [] if limited else UNREADABLE if unknown else None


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
        own = inline(child(job, "if"))
        picks, skips = chosen(child(job, "environment"), release)
        results = [judged(own, release), picks]
        if not any(s in own for s in STATUS_CALLS):
            for needed in listed(child(job, "needs")):
                results.append(
                    judged(inline(child(child(jobs, needed), "if")), release)
                )
        ways = all_of(results)
        ways = reached if ways is None else ways
        hits += findings(name, job_id, [w for w in ways if w not in skips], release)
    return hits


def chosen(
    environment: Node | None, release: str
) -> tuple[list[str] | None, list[str]]:
    """Where an expression such as `${{ cond && 'production' || 'staging' }}` picks production, and the ways where `${{ cond && 'staging' || 'production' }}` picks the other name; a choice the reader cannot split is a limit it cannot read."""
    value = inline(environment) or inline(child(environment, "name"))
    if "${{" not in value:
        return None, []
    for quote in "'\"":
        if f"&& {quote}production{quote}" in value:
            condition = value.partition(f"&& {quote}production{quote}")[0]
            return judged(condition.rpartition("||")[2], release), []
        if f"|| {quote}production{quote}" in value:
            condition = value.partition(f"|| {quote}production{quote}")[0]
            other = judged(condition.rpartition("&&")[0], release)
            return None, [] if other is None or other is UNREADABLE else other
    return UNREADABLE, []


def all_of(results: list[list[str] | None]) -> list[str] | None:
    """Conditions that must all hold: a limit to the release branch wins; else the ways every readable limit admits; else a limit the reader cannot follow passes."""
    limits = [r for r in results if r is not None and r is not UNREADABLE]
    if any(not r for r in limits):
        return []
    if limits:
        return [w for w in limits[0] if all(w in other for other in limits[1:])]
    return [] if any(r is UNREADABLE for r in results) else None


def rule_ways(rules: Node | None, release: str, open_ways: list[str]) -> list[str]:
    """The ways a GitLab `rules` list admits, read in order: a `when: never` rule excludes what it names, a rule with no `if` admits the rest."""
    ways: list[str] = []
    excluded: list[str] = []
    for rule in mappings(rules):
        condition = inline(child(rule, "if"))
        found = judged(condition, release) if condition else None
        if unquoted(inline(child(rule, "when"))) == "never":
            excluded += [] if found is None or found is UNREADABLE else found
            continue
        if found is None:
            ways += open_ways
            break
        if found is not UNREADABLE:
            ways += found
    return [w for w in dict.fromkeys(ways) if w not in excluded]


def gitlab_reach(doc: Node, release: str) -> list[str]:
    """The pushes that the pipeline's `workflow` rules let run, as a job with no rules of its own runs."""
    workflow = child(doc, "workflow")
    return (
        [ANY]
        if workflow is None
        else rule_ways(child(workflow, "rules"), release, [ANY])
    )


def gitlab_ways(job: Node | None, release: str, reach: list[str]) -> list[str]:
    only = child(job, "only")
    if only is not None:
        refs = refs_of(only)
        ways = (
            reach
            if "branches" in refs
            else [
                f"a push to `{r}`"
                for r in refs
                if r not in GITLAB_REFS and r != release
            ]
        )
    elif child(job, "rules") is not None:
        ways = rule_ways(child(job, "rules"), release, reach)
    else:
        ways = reach
    excluded = [f"a push to `{r}`" for r in refs_of(child(job, "except"))]
    return [w for w in ways if w not in excluded]


def refs_of(node: Node | None) -> list[str]:
    return listed(child(node, "refs")) if child(node, "refs") else listed(node)


def inherited(
    doc: Node, job: Node | None, seen: frozenset[str] = frozenset()
) -> tuple[Node, bool]:
    """The job with the keys its local `extends` templates give it; False when a template is not in this file."""
    merged: Node = {}
    complete = True
    for name in listed(child(job, "extends")):
        template = child(doc, name)
        if template is None or name in seen:
            complete = False
            continue
        inner, whole = inherited(doc, template, seen | {name})
        merged.update(inner)
        complete = complete and whole
    merged.update(job or {})
    return merged, complete


def gitlab_hits(name: str, doc: Node, release: str) -> list[str]:
    reach = gitlab_reach(doc, release)
    hits: list[str] = []
    for job_id in keys(doc):
        if job_id in GITLAB_KEYS or job_id.startswith("."):
            continue
        job, complete = inherited(doc, child(doc, job_id))
        if not production(child(job, "environment")):
            continue
        if not complete and not {"rules", "only", "except"} & job.keys():
            continue
        hits += findings(name, job_id, gitlab_ways(job, release, reach), release)
    return hits


def production_jobs(name: str, doc: Node) -> list[str]:
    if name != ".gitlab-ci.yml":
        jobs = child(doc, "jobs")
        return [
            j for j in keys(jobs) if production(child(child(jobs, j), "environment"))
        ]
    return [
        j
        for j in keys(doc)
        if j not in GITLAB_KEYS
        and not j.startswith(".")
        and production(child(inherited(doc, child(doc, j))[0], "environment"))
    ]


def shipping_base(root: Path) -> str:
    from shipping import ShippingError, load_policy

    try:
        policy = load_policy(root, required=False)
    except ShippingError:
        return ""
    return policy["base"] if policy else ""


def move_steps(where: str, release: str) -> str:
    return (
        f"{where} deploys to production, and `shipping.base` is `{release}`, so each merge releases. "
        f"Move to the release flow: 1. run `git push origin {release}:develop`; "
        "2. on a branch from `develop`, set `shipping.base` to `develop` in hard-eng.gates.json, "
        f"gate each production job on `{release}`, add the PR check on `{release}` "
        "(.agents/skills/he/references/integrations.md, Release flow), and merge it into `develop`; "
        f"3. open a release PR from `develop` into `{release}` and merge it with `ship --stage merge`"
    )


def release_hits(root: Path, ci: dict[str, str]) -> list[str]:
    """Each production deploy job that another branch than the release branch starts, in the GitHub workflows and GitLab pipeline among `ci`; and, for a project whose shipping base is the release branch, the steps to move to `develop`."""
    from forge import release_branch

    release = release_branch(root) or "main"
    docs = {name: outline(text) for name, text in sorted(ci.items())}
    hits = [
        hit
        for name, doc in docs.items()
        for hit in (gitlab_hits if name == ".gitlab-ci.yml" else github_hits)(
            name, doc, release
        )
    ]
    if shipping_base(root) == release:
        jobs = [(n, j) for n, doc in docs.items() for j in production_jobs(n, doc)]
        hits += [move_steps(f"{n}: job `{j}`", release) for n, j in jobs[:1]]
    return hits
