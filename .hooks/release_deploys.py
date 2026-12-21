"""Only a push to the release branch starts a production deploy job, and no request into the release branch starts a staging deploy job, in a GitHub workflow or a GitLab pipeline; read by indent, as the CI gate job has no YAML library."""

from collections.abc import Callable
from fnmatch import fnmatchcase
from pathlib import Path

RELEASE_HEADER = (
    "CI production deploy: only the release merge deploys to production, and a request into "
    "the release branch starts no staging deploy. Gate each production job on "
    "the release branch, or move it to a workflow that only a push to that branch starts; "
    "work merges to `develop`; each staging line names its fix "
    "(.agents/skills/he/references/integrations.md, Release flow)"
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
STATUS_CALLS = ("always()", "cancelled()", "failure()", "!success()")
UNREADABLE = ["a limit the reader cannot follow"]
ANY = "a push to any branch"
ITEMS = "-"
NODES = "-:"
VALUE = ""
BLOCK_MARKS = {"|", "|-", "|+", ">", ">-", ">+"}

Node = dict[str, object]


def outline(text: str) -> Node:
    """Each key's inline value under '', its list items under '-' and the mappings among them under '-:', nested by indent; enough of YAML for triggers, jobs and conditions. When PyYAML loads the text, its document in that shape, so a folded value or an inline mapping arrives whole."""
    if (document := parsed(text)) is not None:
        return node_of(document[0])
    root: Node = {}
    stack: list[tuple[int, Node]] = [(-1, root)]
    block: tuple[int, Node] | None = None
    owner: tuple[int, Node] | None = None
    for depth, stripped in content_lines(text):
        if block and depth > block[0]:
            block[1][VALUE] = f"{block[1][VALUE]} {stripped}".strip()
            continue
        item = stripped.startswith("- ")
        owner = None if owner and not item and depth <= owner[0] else owner
        unwind(stack, depth, owner if item else None)
        if item:
            block = None
            add_item(stack, stack[-1][1], depth, stripped[2:].strip())
            continue
        block, opened = add_key(stack, depth, stripped)
        owner = opened or owner
    return root


def parsed(text: str) -> tuple[object] | None:
    """The document that PyYAML loads from the text; None without PyYAML or when the text does not load."""
    try:
        import yaml

        from gitlab_ci import load_ci_yaml
    except ImportError:
        return None
    try:
        return (load_ci_yaml(text),)
    except yaml.YAMLError:
        return None


def node_of(value: object) -> Node:
    """A parsed YAML value in the shape that `outline` builds: a mapping's keys (YAML 1.1 reads the key `on` as true), a list's items as text with the mappings among them but for `!reference` items, a scalar as its text on one line."""
    if isinstance(value, dict):
        return {
            VALUE: "",
            **{
                ("on" if key is True else str(key)): node_of(v)
                for key, v in value.items()
            },
        }
    if isinstance(value, list):
        return {
            VALUE: "",
            ITEMS: [item_text(item) for item in value],
            NODES: [
                {str(key): node_of(v) for key, v in item.items()}
                for item in value
                if isinstance(item, dict) and "!reference" not in item
            ],
        }
    return {VALUE: item_text(value)}


def item_text(value: object) -> str:
    if isinstance(value, dict):
        key, item = next(iter(value.items()), ("", ""))
        return f"{key}: {item_text(item)}".strip() if key != "!reference" else key
    if isinstance(value, bool):
        return str(value).lower()
    return (
        ""
        if value is None or isinstance(value, list)
        else str(value).replace("\n", " ").strip()
    )


def content_lines(text: str) -> list[tuple[int, str]]:
    """The indent and text of each line that holds more than a comment."""
    found: list[tuple[int, str]] = []
    for raw in text.split("\n"):
        line = raw.split(" #")[0].rstrip()
        stripped = line.lstrip()
        if stripped and not stripped.startswith("#"):
            found.append((len(line) - len(stripped), stripped))
    return found


def add_key(
    stack: list[tuple[int, Node]], depth: int, text: str
) -> tuple[tuple[int, Node] | None, tuple[int, Node] | None]:
    """Add a `key: value` line under the open node; return the block it starts and, for a key with no value, the owner of the `- ` items at its indent."""
    key, value = split_key(text)
    value = value.strip()
    node: Node = {VALUE: "" if value in BLOCK_MARKS else value}
    stack[-1][1][unquoted(key)] = node
    opened = (depth, node)
    stack.append(opened)
    return (opened if value in BLOCK_MARKS else None), (None if value else opened)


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
    key, value = split_key(text)
    if key != text and not text.startswith(("'", '"')):
        entry: Node = {unquoted(key): {VALUE: value.strip()}}
        nodes = parent.setdefault(NODES, [])
        if isinstance(nodes, list):
            nodes.append(entry)
        stack.append((depth, entry))


def split_key(text: str) -> tuple[str, str]:
    """A YAML key and its value: the key ends at the first `: ` or a final `:` after any quoted name, so jobs named `deploy:production` and `"deploy: production"` keep their names."""
    start = text.find(text[0], 1) + 1 if text[:1] in ("'", '"') else 0
    if ": " in text[start:]:
        cut = text.index(": ", start)
        return text[:cut], text[cut + 2 :]
    return (text[:-1], "") if text.endswith(":") else (text, "")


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


def environment_words(node: Node | None) -> list[str]:
    """The words of an environment's name; none for an environment action that deploys nothing."""
    if unquoted(inline(child(node, "action"))) in NOT_DEPLOYS:
        return []
    target = inline(node)
    if target.startswith("{"):
        action = target.partition("action:")[2].split(",")[0].strip(" }'\"")
        if action in NOT_DEPLOYS:
            return []
        target = target.partition("name:")[2].split(",")[0].rstrip("}")
    target = target or inline(child(node, "name"))
    return "".join(c if c.isalpha() else " " for c in target.lower()).split()


def production(node: Node | None) -> bool:
    return "production" in environment_words(node)


def staging(node: Node | None) -> bool:
    return bool({"staging", "preview"}.intersection(environment_words(node)))


def judged(condition: str, release: str) -> list[str] | None:
    """Each other way the condition admits; [] when it limits the job to the release branch; UNREADABLE when it may limit the branch in a way the reader cannot follow; None when it sets no branch limit."""
    text = condition.replace("${{", " ").replace("}}", " ")
    clauses = "".join(
        "\n" if c == ")" or c == "(" and not text[i - 1 : i].isidentifier() else c
        for i, c in enumerate(text)
    )
    for joint in ("&&", "||"):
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
        quoted = {
            unquoted(s) for s in (left.strip(), right.strip()) if s[:1] in ("'", '"')
        }
        if branch and any(
            f"refs/heads/{n}" not in quoted and n not in quoted for n in names
        ):
            unknown = True
        elif op == "==" and release_side and not set(names) - {release}:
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


def pushed_branches(triggers: Node | None, release: str) -> tuple[list[str], set[str]]:
    """How a workflow's triggers run it on another branch than the release branch, and the workflow's pull request event names."""
    events = listed(triggers) or keys(triggers)
    found: list[str] = []
    if "push" in events:
        push = child(triggers, "push")
        branches = child(push, "branches")
        if branches is not None:
            found += [
                f"a push to `{b}`"
                for b in listed(branches)
                if b != release and not b.startswith("!")
            ]
        elif child(push, "tags") is None or child(push, "branches-ignore") is not None:
            found.append(ANY)
    pr_events = {"pull_request", "pull_request_target"} & set(events)
    if pr_events:
        found.append("a pull request")
    return found, pr_events


def findings(name: str, job_id: str, ways: list[str], release: str) -> list[str]:
    return [
        f"{name}: job `{job_id}` deploys to production on {way}; only a push to `{release}` may start it"
        for way in ways
    ]


def within(ways: list[str], reach: list[str]) -> list[str]:
    """The ways that the workflow or pipeline also lets run; a job open to any push runs wherever the pipeline does."""
    if ANY in ways:
        return reach
    return [w for w in ways if w in reach or (ANY in reach and w.startswith("a push"))]


def github_hits(name: str, doc: Node, release: str) -> tuple[list[str], str]:
    """The findings, and the first production job, of one workflow."""
    reached, events = pushed_branches(child(doc, "on"), release)
    hits: list[str] = []
    jobs = child(doc, "jobs")
    deploying = [
        j for j in keys(jobs) if production(child(child(jobs, j), "environment"))
    ]
    for job_id in deploying:
        job = child(jobs, job_id)
        own = inline(child(job, "if"))
        picks, skips = chosen(child(job, "environment"), release)
        results = [judged(own, release), picks]
        gates = [own]
        needed = listed(child(job, "needs"))
        if needed and not runs_after_a_skip(own):
            gates += [inline(child(child(jobs, n), "if")) for n in needed]
            results += [judged(gate, release) for gate in gates[1:]]
        reach = [
            w for w in reached if w != "a pull request" or not push_only(gates, events)
        ]
        ways = all_of(results)
        ways = reach if ways is None else within(ways, reach)
        hits += findings(name, job_id, [w for w in ways if w not in skips], release)
    return hits, next(iter(deploying), "")


def runs_after_a_skip(condition: str) -> bool:
    """Whether a job condition can run the job after a needed job was skipped: a status call other than a plain `success()`, or `success()` only inside a negation."""
    compact = condition.replace(" ", "")
    return any(s in compact for s in STATUS_CALLS) or (
        "success()" in compact and "success()" not in outside_negations(compact)
    )


def push_only(conditions: list[str], events: set[str]) -> bool:
    """True when every pull request event of the workflow is ruled out by at least one condition's every `||` arm."""
    arms_by_cond = [
        outside_negations(c).replace('"', "'").split("||") for c in conditions
    ]
    return all(
        any(all(excludes_event(arm, event) for arm in arms) for arms in arms_by_cond)
        for event in events
    )


def excludes_event(arm: str, event: str) -> bool:
    if f"event_name != '{event}'" in arm:
        return True
    return any(
        not named.startswith(f"{event}'") for named in arm.split("event_name == '")[1:]
    )


def outside_negations(text: str) -> str:
    """The text without its `!( ... )` groups, as an event test inside one no longer rules a pull request out."""
    text = " ".join(text.split()).replace("! (", "!(")
    start = text.find("!(")
    while start >= 0:
        depth, quoted, end = 0, False, start + 1
        for end in range(start + 1, len(text)):
            quoted ^= text[end] == "'"
            depth += 0 if quoted else {"(": 1, ")": -1}.get(text[end], 0)
            if depth == 0:
                break
        text = text[:start] + text[end + 1 :]
        start = text.find("!(", start)
    return text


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
    """The ways a GitLab `rules` list admits, read in order as GitLab does: the first rule that matches decides, so a `when: never` rule closes what it names to the rules after it, and a rule with no `if` decides the rest."""
    ways: list[str] = []
    closed: list[str] = []
    for rule in mappings(rules):
        condition = inline(child(rule, "if"))
        found = judged(condition, release) if condition else None
        never = unquoted(inline(child(rule, "when"))) == "never"
        partial = child(rule, "changes") or child(rule, "exists")
        if found is UNREADABLE or never and partial is not None:
            continue
        if found is None or never and ANY in found:
            ways += [] if never else [w for w in open_ways if w not in closed]
            break
        if never:
            closed += found
        else:
            ways += [w for w in found if w not in closed]
    return list(dict.fromkeys(ways))


def gitlab_reach(doc: Node, release: str) -> list[str]:
    """The pushes that the pipeline's `workflow` rules let run, as a job with no rules of its own runs."""
    rules = child(child(doc, "workflow"), "rules")
    return [ANY] if rules is None else rule_ways(rules, release, [ANY])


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
                if r not in GITLAB_REFS and r != release and not r.startswith("/")
            ]
        )
    elif child(job, "rules") is not None:
        ways = rule_ways(child(job, "rules"), release, reach)
    else:
        ways = reach
    excepted = refs_of(child(job, "except"))
    if "branches" in excepted:
        return []
    return [
        w
        for w in within(ways, reach)
        if w not in (f"a push to `{r}`" for r in excepted)
    ]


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


def gitlab_hits(name: str, doc: Node, release: str) -> tuple[list[str], str]:
    """The findings, and the first production job, of the pipeline."""
    reach = gitlab_reach(doc, release)
    hits: list[str] = []
    first = ""
    for job_id in keys(doc):
        if job_id in GITLAB_KEYS or job_id.startswith("."):
            continue
        job, complete = inherited(doc, child(doc, job_id))
        if not production(child(job, "environment")):
            continue
        first = first or job_id
        if not complete and not {"rules", "only", "except"} & job.keys():
            continue
        hits += findings(name, job_id, gitlab_ways(job, release, reach), release)
    return hits, first


def top_level(text: str, joint: str) -> list[str]:
    """The parts of a condition between the `joint`s that stand outside brackets and quotes."""
    parts: list[str] = []
    depth, quote, start, at = 0, "", 0, 0
    while at < len(text):
        c = text[at]
        if quote or c in "'\"":
            quote = "" if c == quote else quote or c
        elif c in "([" or c in ")]":
            depth += 1 if c in "([" else -1
        elif depth == 0 and text.startswith(joint, at):
            parts.append(text[start:at].strip())
            start = at = at + len(joint)
            continue
        at += 1
    return [*parts, text[start:].strip()]


def bare(condition: str) -> str:
    """A condition without its `${{ }}` and without the quotes around the whole of it."""
    text = condition.replace("${{", " ").replace("}}", " ").strip()
    return (
        text[1:-1]
        if len(text) > 1 and text[0] == text[-1] and text[0] in "'\""
        else text
    )


def stops(condition: str, stop: Callable[[str], bool]) -> bool:
    """Whether every `||` arm of the condition has an `&&` arm that `stop` reads as false for the request; a bracketed arm is read inside."""
    text = bare(condition)
    return bool(text) and all(
        any(
            stops(arm[1:-1], stop)
            if arm.startswith("(") and arm.endswith(")")
            else stop(arm)
            for arm in top_level(either, "&&")
        )
        for either in top_level(text, "||")
    )


def compared(arm: str, release: str) -> list[tuple[str, str, str | None]]:
    """The operator, each side and the branch or word that the other side names: a quoted word, or the release branch for a default-branch name."""
    op = "!=" if "!=" in arm else "==" if "==" in arm else ""
    left, _, right = (
        (part.strip() for part in arm.partition(op)) if op else ("", "", "")
    )
    return [
        (
            op,
            side,
            release
            if other in RELEASE_SIDES
            else unquoted(other)
            if other[:1] in ("'", '"')
            else None,
        )
        for side, other in ((left, right), (right, left))
        if op
    ]


def github_stop(arm: str, event: str, release: str, default: str) -> bool:
    """Whether a condition arm is false for a pull request into the release branch: a target branch test, an event test, or a `github.ref` test on a branch that such a request never has."""
    if arm.startswith("!"):
        return False
    if excludes_event(arm.replace('"', "'"), event):
        return True
    for op, side, name in compared(arm, release):
        if (
            name is not None
            and op == "!="
            and side in ("github.base_ref", "github.event.pull_request.base.ref")
        ):
            return name == release
        if (
            name is not None
            and op == "=="
            and side in ("github.ref", "github.ref_name")
        ):
            held = {release, default} if event == "pull_request_target" else {release}
            return name.removeprefix("refs/heads/") not in held
    return False


def gitlab_arm(arm: str, release: str) -> bool | None:
    """Whether a rule arm holds for a merge request into the release branch, where GitLab sets no `$CI_COMMIT_BRANCH`; None when the reader cannot tell."""
    for op, side, name in compared(arm, release):
        if side == "$CI_COMMIT_BRANCH" and op == "==":
            return False
        if name is not None and side == "$CI_PIPELINE_SOURCE":
            return (op == "==") == (name == "merge_request_event")
        if name is not None and side == "$CI_MERGE_REQUEST_TARGET_BRANCH_NAME":
            return (op == "==") == (name == release)
    return None


def mr_rules(rules: Node | None, release: str) -> bool | None:
    """How a `rules` list meets a merge request into the release branch, read in order as GitLab does: False when no rule can match it or a `when: never` rule that surely matches comes first, True when a rule that surely matches runs it, None when a rule may or an item is not a rule the reader can read, such as `!reference`."""
    if len(listed(rules)) != len(mappings(rules)):
        return None
    for rule in mappings(rules):
        condition = inline(child(rule, "if"))
        if stops(condition, lambda arm: gitlab_arm(arm, release) is False):
            continue
        text = bare(condition)
        sure = not text or (
            len(top_level(text, "||")) == 1
            and all(gitlab_arm(arm, release) for arm in top_level(text, "&&"))
        )
        if unquoted(inline(child(rule, "when"))) != "never":
            return True if sure else None
        if sure and child(rule, "changes") is None and child(rule, "exists") is None:
            return False
    return False


def staged(needs: dict[str, list[str]], deploys: list[str]) -> dict[str, str]:
    """Each staging deploy job, and each job that needs one directly or through other jobs, with the deploy job it runs after."""
    found = {job: job for job in deploys}
    grew = True
    while grew:
        grew = False
        for job, wanted in needs.items():
            reached = next((found[n] for n in wanted if n in found), "")
            if reached and job not in found:
                found[job] = reached
                grew = True
    return found


def staging_finding(
    name: str, job: str, deploy: str, way: str, unread: bool, fix: str
) -> str:
    what = (
        "deploys to staging"
        if job == deploy
        else f"runs after the staging deploy job `{deploy}`"
    )
    return f"{name}: job `{job}` {what} on {way}{unread and ', and the reader cannot read its trigger or condition as one that stops such a request' or ''}; {fix}"


def admitted(triggers: Node | None, event: str, release: str) -> bool | None:
    """Whether the event's branch filters let a request into the release branch start the workflow; None for a pattern the reader cannot follow."""
    node = child(triggers, event)
    for key, listing in (("branches", True), ("branches-ignore", False)):
        if (found := child(node, key)) is not None:
            patterns = listed(found)
            if any(p.startswith("!") or "+" in p for p in patterns):
                return None
            return any(fnmatchcase(release, p) for p in patterns) == listing
    return True


def github_staging(
    name: str, doc: Node, release: str, default: str, done: str
) -> list[str]:
    """The staging deploy jobs, and the jobs that need them, that a pull request into the release branch starts in one workflow."""
    triggers = child(doc, "on")
    named = listed(triggers) or keys(triggers)
    events = {
        e: admitted(triggers, e, release)
        for e in ("pull_request", "pull_request_target")
        if e in named
    }
    jobs = child(doc, "jobs")
    needs = {j: listed(child(child(jobs, j), "needs")) for j in keys(jobs)}
    deploys = [j for j in keys(jobs) if staging(child(child(jobs, j), "environment"))]

    def stopped(job: str, event: str, seen: frozenset[str]) -> bool:
        own = inline(child(child(jobs, job), "if"))
        if stops(own, lambda arm: github_stop(arm, event, release, default)):
            return True
        return not runs_after_a_skip(own) and any(
            n not in seen and stopped(n, event, seen | {job})
            for n in needs[job]
            if n in needs
        )

    hits: list[str] = []
    for job, deploy in staged(needs, deploys).items():
        own = inline(child(child(jobs, job), "if"))
        if not any(
            way is not False and not stopped(job, e, frozenset())
            for e, way in events.items()
        ):
            continue
        text = bare(own)
        line = (
            f"if: ${{{{ ({text}) && github.base_ref != '{release}' }}}}"
            if text
            else f"if: github.base_ref != '{release}'"
        )
        way = f"a pull request into `{release}`"
        fix = f"{done}Set the job's condition to `{line}`"
        unread = bool(own) or None in events.values()
        hits.append(staging_finding(name, job, deploy, way, unread, fix))
    return hits


def gitlab_staging(name: str, doc: Node, release: str, done: str) -> list[str]:
    """The staging deploy jobs, and the jobs that need them, that a merge request into the release branch starts in the pipeline; a job with no `rules` and no `only` runs in a merge request pipeline only when the `workflow` rules make one."""
    workflow = child(child(doc, "workflow"), "rules")
    made = False if workflow is None else mr_rules(workflow, release)
    if workflow is not None and made is False:
        return []
    jobs = {
        j: inherited(doc, child(doc, j))
        for j in keys(doc)
        if j not in GITLAB_KEYS and not j.startswith(".")
    }
    needs = {
        j: [
            unquoted(split_key(n)[1]) if split_key(n)[0] == "job" else n
            for n in listed(child(job, "needs"))
        ]
        for j, (job, _) in jobs.items()
    }
    deploys = [j for j, (job, _) in jobs.items() if staging(child(job, "environment"))]
    hits: list[str] = []
    for job_id, deploy in staged(needs, deploys).items():
        job, complete = jobs[job_id]
        if child(job, "only") is not None:
            met: bool | None = "merge_requests" in refs_of(
                child(job, "only")
            ) and "merge_requests" not in refs_of(child(job, "except"))
        elif child(job, "rules") is not None:
            met = mr_rules(child(job, "rules"), release)
        else:
            met = made if complete else None
        if met is False:
            continue
        own = child(doc, job_id)
        first = f'`- if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == "{release}"`'
        if child(own, "rules") is not None:
            form = (
                f"Put these lines first under its `rules:`: {first} and `  when: never`"
            )
        elif complete and not {"rules", "only", "except"} & job.keys():
            form = (
                "Give it these `rules:` lines in place of any `only` or `except`: "
                f"{first}, `  when: never` and `- when: on_success`"
            )
        else:
            form = (
                f"Give it its own `rules:` with these lines first: {first} and `  when: never`, "
                "then rules for the pipelines that its only, except or template rules allow now"
            )
        way = f"a merge request into `{release}`"
        unread = met is None or made is None
        hits.append(staging_finding(name, job_id, deploy, way, unread, done + form))
    return hits


def shipping_base(gates: str) -> str:
    """The `shipping.base` that the gates file text names; empty when it names none, as the policy check reports a bad file."""
    import json

    try:
        shipping = json.loads(gates).get("shipping")
        base = shipping.get("base") if isinstance(shipping, dict) else None
    except (ValueError, AttributeError):
        return ""
    return base if isinstance(base, str) else ""


def owed_cut(root: Path, release: str) -> int:
    """The cut that the debt check asks of a PR into the release branch, read from that check's own answer, so a counted PR and a waiting mark count as there; none when it asks none or cannot judge."""
    import subprocess

    from debt import debt_point, shrink_problems

    try:
        point = debt_point(root, f"origin/{release}")
        asked = "\n".join(shrink_problems(root, point, True))
    except (ValueError, subprocess.CalledProcessError):
        return 0
    for part in asked.split("Fix ")[1:]:
        number, owed, _ = part.partition(" more recorded findings")
        if owed and number.isdecimal():
            return int(number)
    return 0


def move_steps(where: str, release: str, cut: int) -> str:
    update, branch = (
        (
            "merge a waiting Hard Eng update PR first, as it owes no cut, and run this check again; ",
            (
                f"`hotfix/<slug>` from `{release}` that also fixes the {cut} recorded findings "
                f"the next PR into `{release}` must cut from hard-eng.debt.json (HE-DEBT-SHRINK-ONLY)"
            ),
        )
        if cut
        else ("", f"`hotfix/release-flow` from `{release}`")
    )
    return (
        f"{where} deploys to production, and `shipping.base` is `{release}`, so each merge releases. "
        f"Move to the release flow: {update}1. create the branch `develop` from `{release}` "
        "on the forge, on its web page or with its API, as a local push runs this check; "
        f"2. on a branch {branch}, "
        f"set `shipping.base` to `develop` in hard-eng.gates.json, gate each production job on `{release}`, "
        "make every check named in `shipping.checks` run on `develop` pushes "
        "(workflow push branches and job conditions), "
        f"add the PR check on `{release}` (.agents/skills/he/references/integrations.md, Release flow), "
        f"and merge it into `{release}`; 3. join `{release}` into `develop` with a PR, then merge work into `develop` "
        f"and release with a PR from `develop` into `{release}`, merged with `ship --stage merge`"
    )


def release_hits(root: Path, ci: dict[str, str], gates: str = "") -> list[str]:
    """Each production deploy job that another branch than the release branch starts, in the GitHub workflows and GitLab pipeline among `ci`; and, for a project whose shipping base in the `gates` text is the release branch, the steps to move to `develop`. A default branch named `develop` is the work branch, so the release branch is then `main`."""
    from forge import release_branch

    default = release_branch(root)
    release = "main" if default in ("", "develop") else default
    hits: list[str] = []
    staged_hits: list[str] = []
    first = ""
    base = shipping_base(gates)
    done = f"that commit already deployed to staging and ran its journeys on the `{base}` push. "
    for name, text in sorted(ci.items()):
        read = gitlab_hits if name == ".gitlab-ci.yml" else github_hits
        if default == "develop":
            text = text.replace("$CI_DEFAULT_BRANCH", '"develop"').replace(
                "github.event.repository.default_branch", "'develop'"
            )
        doc = outline(text)
        found, job = read(name, doc, release)
        hits += found
        first = first or (f"{name}: job `{job}`" if job else "")
        if base and base != release:
            staged_hits += (
                gitlab_staging(name, doc, release, done)
                if name == ".gitlab-ci.yml"
                else github_staging(name, doc, release, default, done)
            )
    if first and base == release:
        hits.append(move_steps(first, release, owed_cut(root, release)))
    return hits + staged_hits
