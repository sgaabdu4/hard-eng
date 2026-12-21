"""Production keeps the raw CI verdict and adds findings from folded conditions and inline triggers or rules. Staging shares the YAML load."""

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
type Deploys = dict[str, list[str]]
ARMS = "||"


def outline(text: str) -> Node:
    """Each key's inline value under '', its list items under '-' and the mappings among them under '-:', nested by indent; enough of YAML for triggers, jobs and conditions."""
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
        result = clause_ways(clause, release)
        if result is UNREADABLE:
            unknown = True
        elif result == []:
            limited = True
        elif result:
            ways.extend(result)
    if ways:
        return list(dict.fromkeys(ways))
    return [] if limited else UNREADABLE if unknown else None


def clause_ways(clause: str, release: str) -> list[str] | None:
    op = "!=" if "!=" in clause else "==" if "==" in clause else ""
    left, _, right = clause.partition(op) if op else (clause, "", "")
    sides = {unquoted(left).removeprefix("!"), unquoted(right)}
    branch = bool(sides & BRANCH_SIDES) or any(s.endswith("ref_name") for s in sides)
    names = [
        s.removeprefix("refs/heads/")
        for s in sides - BRANCH_SIDES - RELEASE_SIDES
        if not s.endswith("ref_name")
    ]
    release_side = bool(sides & RELEASE_SIDES) or (branch and release in names)
    quoted = {unquoted(s) for s in (left.strip(), right.strip()) if s[:1] in ("'", '"')}
    if branch and any(
        f"refs/heads/{n}" not in quoted and n not in quoted for n in names
    ):
        return UNREADABLE
    if op == "==" and release_side and not set(names) - {release}:
        return []
    if op == "==" and branch:
        return [f"a push to `{n}`" for n in names if n != release] or None
    if op == "!=" and release_side:
        return [ANY]
    if op == "!=" and branch or any(word in clause for word in NARROWING):
        return UNREADABLE
    return None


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


def push_alternative(arm: str) -> bool:
    from release_staging import Unread, and_arms, unwrapped

    try:
        terms = and_arms(unwrapped(arm))
    except Unread:
        return False
    for term in terms:
        left, _, right = term.partition("==")
        if left.strip() == "$CI_PIPELINE_SOURCE" and right.strip() in (
            '"push"',
            "'push'",
        ):
            return True
    return False


def condition_ways(
    gate: Node | None, release: str, event: str = ""
) -> list[str] | None:
    arms = gate.get(ARMS) if gate else None
    if not isinstance(arms, list):
        return judged(inline(gate), release)
    found: list[str] = []
    unknown = False
    for arm in arms:
        if event and push_only([arm], {event}):
            continue
        ways = judged(arm, release)
        if ways is None:
            return None
        if ways is UNREADABLE:
            unknown = True
            if not event and push_alternative(arm):
                return None
        else:
            found.extend(ways)
    return list(dict.fromkeys(found)) if found or not unknown else UNREADABLE


def github_ways(
    gates: list[Node | None],
    picks: list[str] | None,
    reached: list[str],
    events: set[str],
    release: str,
) -> list[str]:
    conditions = [inline(gate) for gate in gates]
    split = any(gate and ARMS in gate for gate in gates)
    found: list[str] = []
    for event in ["push", *sorted(events)] if split else [""]:
        reach = [
            way
            for way in reached
            if not event or (event == "push") == (way != "a pull request")
        ]
        if push_only(conditions, {event} if event else events):
            reach = [w for w in reach if w != "a pull request"]
        own, *needed = (condition_ways(g, release, event) for g in gates)
        ways = all_of([own, picks, *needed])
        found.extend(reach if ways is None else within(ways, reach))
    return list(dict.fromkeys(found)) if split else found


def github_deploys(doc: Node, release: str) -> Deploys:
    """Each production job and the starts the workflow permits."""
    reached, events = pushed_branches(child(doc, "on"), release)
    deploys: Deploys = {}
    jobs = child(doc, "jobs")
    deploying = [
        j for j in keys(jobs) if production(child(child(jobs, j), "environment"))
    ]
    for job_id in deploying:
        job = child(jobs, job_id)
        own = child(job, "if")
        picks, skips = chosen(child(job, "environment"), release)
        gates = [own]
        needed = listed(child(job, "needs"))
        if needed and not runs_after_a_skip(inline(own)):
            gates += [child(child(jobs, n), "if") for n in needed]
        ways = github_ways(gates, picks, reached, events, release)
        deploys[job_id] = [w for w in ways if w not in skips]
    return deploys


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
        found = condition_ways(child(rule, "if"), release)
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


def gitlab_deploys(doc: Node, release: str) -> Deploys:
    """Each production job and the starts the pipeline permits."""
    reach = gitlab_reach(doc, release)
    deploys: Deploys = {}
    for job_id in keys(doc):
        if job_id in GITLAB_KEYS or job_id.startswith("."):
            continue
        job, complete = inherited(doc, child(doc, job_id))
        if not production(child(job, "environment")):
            continue
        deploys[job_id] = []
        if not complete and not {"rules", "only", "except"} & job.keys():
            continue
        deploys[job_id] = gitlab_ways(job, release, reach)
    return deploys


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


def with_default(text: str, default: str) -> str:
    if default == "develop":
        return text.replace("$CI_DEFAULT_BRANCH", '"develop"').replace(
            "github.event.repository.default_branch", "'develop'"
        )
    return text


def or_cuts(text: str) -> list[int] | None:
    """Offsets of unquoted alternatives outside groups, or None for an unbalanced condition."""
    stack: list[str] = []
    cuts: list[int] = []
    quote = ""
    escaped = False
    for at, char in enumerate(text):
        if quote:
            if char == quote and not escaped:
                quote = ""
            escaped = char == "\\" and quote == '"' and not escaped
        elif char in "'\"":
            quote = char
        elif char in "([":
            stack.append(")" if char == "(" else "]")
        elif char in ")]":
            if not stack or stack.pop() != char:
                return None
        elif not stack and text.startswith("||", at):
            cuts.append(at)
    return None if stack or quote else cuts


def alternatives(text: str) -> list[str]:
    text = text.strip()
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()
    while (
        text.startswith("(") and text.endswith(")") and or_cuts(text[1:-1]) is not None
    ):
        text = text[1:-1].strip()
    cuts = or_cuts(text)
    if not cuts:
        return []
    arms = [
        text[a:b].strip()
        for a, b in zip([0, *(c + 2 for c in cuts)], [*cuts, len(text)], strict=True)
    ]
    if not all(arms):
        return []
    return [part for arm in arms for part in alternatives(arm) or [arm]]


def restore_condition(node: Node | None, value: object, default: str) -> bool:
    if node is None or not isinstance(value, str):
        return False
    text = with_default(value.replace("\n", " ").strip(), default)
    raw = inline(node)
    folded = raw in BLOCK_MARKS or text.startswith(raw.lstrip("'\"") + " ")
    try:
        arms = alternatives(text) if "||" in text else []
    except RecursionError:
        return False
    if arms:
        node[ARMS] = arms
    if arms or folded or with_default(raw, default) != raw:
        node[VALUE] = text
        return True
    return False


def rule_entries(job: Node, rules: list[object]) -> tuple[list[Node], bool]:
    node = child(job, "rules")
    if not (
        inline(job).startswith("{")
        or inline(node).startswith("[")
        or any(v.startswith("{") for v in listed(node))
    ):
        return mappings(node), False
    rebuilt: list[Node] = [
        {str(k): {VALUE: str(v)} for k, v in rule.items()}
        for rule in rules
        if isinstance(rule, dict)
    ]
    if len(rebuilt) != len(rules):
        return [], False
    job["rules"] = {NODES: rebuilt}
    return rebuilt, True


def restore_rules(doc: Node, data: dict[object, object], default: str) -> bool:
    changed = False
    for key, body in data.items():
        job = child(doc, str(key))
        if job is None or not isinstance(body, dict):
            continue
        rules = body.get("rules")
        if not isinstance(rules, list):
            continue
        entries, rebuilt = rule_entries(job, rules)
        changed |= rebuilt
        if len(entries) == len(rules):
            for entry, rule in zip(entries, rules, strict=True):
                if isinstance(rule, dict):
                    changed |= restore_condition(
                        child(entry, "if"), rule.get("if"), default
                    )
    return changed


def inline_triggers(raw: Node | None, triggers: object) -> Node | None:
    push = child(raw, "push")
    branches = inline(child(push, "branches"))
    if inline(raw).startswith("[") and isinstance(triggers, list):
        return {ITEMS: triggers}
    if not isinstance(triggers, dict):
        return None
    if inline(raw).startswith("{"):
        events: Node = {
            str(k): {}
            for k, v in triggers.items()
            if not (isinstance(v, dict) and "types" in v)
        }
    elif inline(push).startswith("{") or (
        branches.startswith("[") and not branches.endswith("]")
    ):
        events = dict(raw or {})
    else:
        return None
    filters = triggers.get("push")
    if isinstance(filters, dict):
        events["push"] = {
            str(k): {ITEMS: v} if isinstance(v, list) else {VALUE: str(v)}
            for k, v in filters.items()
        }
    return events


def restore_workflow(doc: Node, data: dict[object, object], default: str) -> bool:
    triggers = inline_triggers(child(doc, "on"), data.get(True, data.get("on")))
    if triggers is not None:
        doc["on"] = triggers
    changed = triggers is not None
    jobs = data.get("jobs")
    if isinstance(jobs, dict):
        for key, job in jobs.items():
            if isinstance(job, dict):
                changed |= restore_condition(
                    child(child(child(doc, "jobs"), str(key)), "if"),
                    job.get("if"),
                    default,
                )
    return changed


def deploy_starts(
    name: str,
    source: str,
    data: dict[object, object] | None,
    default: str,
    release: str,
) -> Deploys:
    read, restore = (
        (gitlab_deploys, restore_rules)
        if name == ".gitlab-ci.yml"
        else (github_deploys, restore_workflow)
    )
    doc = outline(with_default(source, default))
    raw = read(doc, release)
    if data is not None and raw and restore(doc, data, default):
        for job, ways in read(doc, release).items():
            previous = raw[job]
            for way in ways:
                if way not in previous and not (
                    ANY in previous and way.startswith("a push to ")
                ):
                    previous.append(way)
    return raw


def release_hits(root: Path, ci: dict[str, str], gates: str = "") -> list[str]:
    """Each production deploy job that another branch than the release branch starts, in the GitHub workflows and GitLab pipeline among `ci`; and, for a project whose shipping base in the `gates` text is the release branch, the steps to move to `develop`. A default branch named `develop` is the work branch, so the release branch is then `main`."""
    from importlib.util import find_spec

    from forge import release_branch
    from release_staging import ci_document, staging_hits

    has_yaml = find_spec("yaml") is not None

    default = release_branch(root)
    release = "main" if default in ("", "develop") else default
    hits: list[str] = []
    staged_hits: list[str] = []
    first = ""
    base = shipping_base(gates)
    done = f"that commit already deployed to staging and ran its journeys on the `{base}` push. "
    for name, source in sorted(ci.items()):
        loaded = ci_document(name, source) if has_yaml else None
        jobs = deploy_starts(
            name, source, loaded[0] if loaded else None, default, release
        )
        for job, ways in jobs.items():
            hits += findings(name, job, ways, release)
            first = first or f"{name}: job `{job}`"
        if has_yaml and base and base != release:
            staged_hits += staging_hits(name, source, loaded, release, default, done)
    if first and base == release:
        hits.append(move_steps(first, release, owed_cut(root, release)))
    return hits + staged_hits
