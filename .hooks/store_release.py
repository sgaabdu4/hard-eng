"""The release check of a project's CI files, and of the store releases that its `codemagic.yaml` starts: only a push to the release branch may start one (#1204)."""

from pathlib import Path

from dependency_graph import is_workflow

CODEMAGIC = "codemagic.yaml"
STORES = ("app_store_connect", "google_play")


def release_kinds(root: Path, texts: dict[str, str]) -> list[tuple[str, list[str]]]:
    """The production and staging findings under their header; nothing loads for a project with no production job and no store publishing."""
    ci = {
        name: text.lower()
        for name, text in texts.items()
        if is_workflow(name) or name == ".gitlab-ci.yml"
    }
    gates = texts.get("hard-eng.gates.json", "")
    store = texts.get(CODEMAGIC, "")
    production = any("production" in text for text in ci.values())
    if not production and not any(word in store for word in STORES):
        return []
    from release_deploys import RELEASE_HEADER, release_hits

    hits: list[str] = []
    if production:
        deploys = {
            name: texts[name]
            for name, text in ci.items()
            if "production" in text or "staging" in text or "preview" in text
        }
        hits = release_hits(root, deploys, gates)
    moved = any("Move to the release flow" in hit for hit in hits)
    hits += codemagic_hits(root, store, gates, moved)
    return [(RELEASE_HEADER, hits)] if hits else []


def releases(publishing: object) -> bool:
    """Whether the publishing sends the build to the App Store or to the Google Play production track; TestFlight, the other tracks and a draft are tests."""
    if not isinstance(publishing, dict):
        return False
    apple, play = (publishing.get(store) for store in STORES)
    return (isinstance(apple, dict) and apple.get("submit_to_app_store") is True) or (
        isinstance(play, dict)
        and play.get("track") == "production"
        and play.get("submit_as_draft") is not True
    )


def started(triggering: object, release: str) -> tuple[list[str], bool]:
    """How the triggers start a workflow from another place than the release branch, and whether a push to that branch starts it."""
    if not isinstance(triggering, dict):
        return [], False
    events = triggering.get("events")
    events = events if isinstance(events, list) else []
    patterns = triggering.get("branch_patterns")
    listed = [
        p
        for p in (patterns if isinstance(patterns, list) else [])
        if isinstance(p, dict)
    ]
    included = [str(p.get("pattern")) for p in listed if p.get("include") is not False]
    ways: list[str] = []
    from_release = False
    if "push" in events:
        ways = [f"a push to `{branch}`" for branch in included if branch != release]
        ways = ways if included else ["a push to any branch"]
        from_release = not included or release in included
    if "pull_request" in events:
        ways.append("a pull request")
    return ways, from_release


def codemagic_hits(root: Path, text: str, gates: str, moved: bool) -> list[str]:
    """Each store release that another branch than the release branch starts; and, with the release branch as `shipping.base`, the steps to move to `develop` when no line gives them yet. None without PyYAML, as the check run that has it judges the file, and none for a file that does not load, as Codemagic cannot run it."""
    from importlib.util import find_spec

    if not any(word in text for word in STORES) or find_spec("yaml") is None:
        return []
    import yaml

    try:
        data = yaml.safe_load(text)
    except yaml.YAMLError:
        return []
    workflows = data.get("workflows") if isinstance(data, dict) else None
    if not isinstance(workflows, dict):
        return []
    from forge import release_branch
    from release_deploys import move_steps, shipping_base

    default = release_branch(root)
    release = "main" if default in ("", "develop") else default
    hits: list[str] = []
    first = ""
    for key, body in workflows.items():
        if not isinstance(body, dict) or not releases(body.get("publishing")):
            continue
        ways, from_release = started(body.get("triggering"), release)
        hits += [
            f"{CODEMAGIC}: workflow `{key}` releases to a store on {way}; only a push to `{release}` may start it"
            for way in ways
        ]
        if ways or from_release:
            first = first or f"{CODEMAGIC}: workflow `{key}`"
    if first and not moved and shipping_base(gates) == release:
        hits.append(move_steps(first, release))
    return hits
