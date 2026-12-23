"""HE-TEST-RUNS: refuses a test file that no CI file and no gate runs, and names the nearest suite that can take it."""

import json
import re
from collections.abc import Iterable, Mapping
from dataclasses import replace
from pathlib import Path, PurePosixPath

from ci_cache import workflow_parts
from e2e_ports import manifest_scripts
from e2e_workflow_scope import (
    defaults_working_dir,
    job_steps,
    step_working_dir,
)
from local_stack import ci_file
from project_files import UNOWNED
from suite_reach import PROGRAM_RUNS, Walk
from suite_select import DART, JS, KINDS, PY, ROOT, Project, placed, spread, unclear
from suite_settings import Settings, folder_of, join
from suite_shell import (
    ROOT_VARIABLES,
    Place,
    Values,
    either,
    expressions,
    filled,
    with_values,
    words_of,
)
from workflow_shell import ShellSegment

GATES = "hard-eng.gates.json"
HEADER = "HE-TEST-RUNS: A test file that nothing runs proves nothing"
HIT = "is run by no workflow and no gate"
PLAN_HEADER = f"{HEADER}: run each file that this plan cites in a workflow or a gate, or cite a test that runs."
CITED = re.compile(r"([\w./@()\[\]-]+)::")
NO_TESTS = frozenset(
    {"fixtures", "__fixtures__", "testdata", "node_modules", "vendor", "third_party"}
)
HOLDS_TEST = {
    JS: re.compile(
        r"(?i)\b\w*(?:test|describe|suite|scenario)\w*(?:\.\w+)*\s*(?:<[^()]*>\s*)?[(`]|\bit(?:\.\w+)*\s*[(`]"
    ),
    PY: re.compile(r"(?m)^\s*(?:async\s+)?def\s+test|^class\s+Test"),
}
HOLDS_TEST[DART] = HOLDS_TEST[JS]
COMMAND_INPUT = re.compile(r"(?i)(?:command|cmd|run|script)s?$|^publish$")
OTHER_WORK = re.compile(
    r"(?i)release|publish|deploy|lock|stale|label|slsa|codeql|scorecard|sponsor|depend|docs|pages|notify|triage|changelog|provenance|security|audit|lint|format|sast|scan"
)
TEST_WORK = re.compile(r"(?i)test|e2e|check|verify|quality|(?<![a-z])ci(?![a-z])")
JOB_ENV = re.compile(
    r"""\becho\s+["']?(\w+)=([^"'\n]*?)["']?\s*>>\s*["']?\$\{?GITHUB_ENV\b"""
)
PART_LINE = re.compile(r"(?m)^---.*$")
EXPORT_LINE = re.compile(r"(?m)^export\b")
PLAIN_NAME = re.compile(r"\.(?:spec|test)\.")
TEST_CALL = re.compile(
    r"""(?m)^(?:(?:test|it|describe|suite)(?:\.\w+)*|Deno\.test)\s*\(\s*["'`]"""
)
LOCKS = {"pnpm-lock.yaml": "pnpm", "yarn.lock": "yarn", "package-lock.json": "npm"}
Loose = dict[object, object]


def mapping(value: object) -> Loose:
    return value if isinstance(value, dict) else {}


def test_files(texts: Mapping[str, str]) -> dict[str, list[str]]:
    """The test files of the project by kind: the name of one, outside a fixture folder, and a test inside."""
    found: dict[str, list[str]] = {kind: [] for kind in KINDS}
    for name, text in texts.items():
        kind = next((kind for kind, named in KINDS.items() if named.search(name)), None)
        if kind is None or name.startswith(UNOWNED):
            continue
        held = HOLDS_TEST[kind]
        if kind == JS and not PLAIN_NAME.search(name):
            if EXPORT_LINE.search(text):
                continue
            held = TEST_CALL
        if not NO_TESTS.intersection(name.split("/")) and held.search(text):
            found[kind].append(name)
    return found


def github(walk: Walk, texts: Mapping[str, str], names: list[str]) -> None:
    """Follow each step of each workflow; the trigger does not matter."""
    parsed = {name: workflow_parts(texts[name]) for name in names}
    passed: dict[str, list[Values]] = {}
    for _, jobs in parsed.values():
        for job in map(mapping, jobs.values()):
            if str(job.get("uses", "")).startswith("./"):
                matrix = matrix_values(mapping(job.get("strategy")).get("matrix"))
                given = with_values(matrix, job.get("with"), "ci:inputs.")
                passed.setdefault(str(job["uses"])[2:], []).append(given)
    for name, (data, jobs) in parsed.items():
        start = {one: (ROOT,) for one in ROOT_VARIABLES}
        values = with_values(start, data.get("env"))
        values |= trigger_inputs(data, passed.get(name, []))
        if not jobs:
            walk.doubt(
                Place(None, {}, name, text="a file that does not read as a workflow")
            )
        for job in map(mapping, jobs.values()):
            github_job(walk, job, defaults_working_dir(data), Place("", values, name))


def trigger_inputs(data: Loose, passed: list[Values]) -> Values:
    """The inputs of a workflow: each default and choice, and what the other workflows give."""
    found: dict[str, list[str]] = {}
    triggers = mapping(data.get("on", data.get(True)))
    for trigger in ("workflow_call", "workflow_dispatch"):
        for key, one in mapping(mapping(triggers.get(trigger)).get("inputs")).items():
            given = mapping(one)
            for listed in (given.get("default"), given.get("options")):
                found.setdefault(f"ci:inputs.{key}", []).extend(words_of(listed))
    for given in passed:
        for key, values in given.items():
            if key.startswith("ci:inputs."):
                found.setdefault(key, []).extend(values)
    return {
        key: ()
        if any(map(unclear, items))
        else tuple(dict.fromkeys(filter(None, items)))
        for key, items in found.items()
    }


def matrix_values(matrix: object) -> Values:
    """The values of each matrix key, with the keys of an object value below it."""
    found: dict[str, list[str]] = {}

    def add(name: str, value: object) -> None:
        for one in value if isinstance(value, list) else [value]:
            if isinstance(one, dict):
                for key, inner in one.items():
                    add(f"{name}.{key}", inner)
            else:
                found.setdefault(name, []).extend(words_of(one))

    for key, value in mapping(matrix).items():
        if key == "include":
            for extra in map(mapping, value if isinstance(value, list) else []):
                for name, one in extra.items():
                    add(f"ci:matrix.{name}", one)
        elif key != "exclude":
            add(f"ci:matrix.{key}", value)
    return {
        name: () if any(map(unclear, items)) else tuple(dict.fromkeys(items))
        for name, items in found.items()
    }


def off(part: Loose) -> bool:
    return str(part.get("if", "")).strip().lower() in {"false", "${{ false }}"}


def github_job(walk: Walk, job: Loose, folder: str, place: Place) -> None:
    if off(job):
        return
    if uses := str(job.get("uses", "")):
        if not uses.startswith("./") and may_test(uses.partition("@")[0]):
            walk.doubt(place_for(place, f"uses: {uses}"))
        return
    values = {
        **place.values,
        **matrix_values(mapping(job.get("strategy")).get("matrix")),
    }
    values = with_values(values, job.get("env"))
    for step in job_steps(job):
        for name, text in JOB_ENV.findall(str(step.get("run", ""))):
            old = values.get(name, (text,))
            values[name] = () if unclear(text) else either(old, (text,))
    place = Place("", values, place.source)
    folder = defaults_working_dir(job) or folder
    for step in job_steps(job):
        if not off(step):
            github_step(walk, step, folder, place, ())


def may_test(address: str) -> bool:
    """A file outside the project may run tests, unless its name speaks only of other work."""
    name = address.rstrip("/").rpartition("/")[2]
    return not OTHER_WORK.search(name) or bool(TEST_WORK.search(name))


def place_for(place: Place, text: str) -> Place:
    return Place(None, place.values, place.source, text, text)


def github_step(
    walk: Walk, step: Loose, folder: str, place: Place, above: tuple[str, ...]
) -> None:
    """Follow a `run` step, the command that an action takes as an input, or an action of the project."""
    values = with_values(place.values, step.get("env"))
    given = mapping(step.get("with"))
    uses = str(step.get("uses", ""))
    texts = [step.get("run")] if not uses else []
    if uses and "github-script" not in uses:
        texts = [one for key, one in given.items() if COMMAND_INPUT.search(str(key))]
    where = given.get("working-directory") or step_working_dir(step, folder) or "."
    for cwd in filled(str(where), values):
        at = None if unclear(cwd) else placed("", cwd)
        for text in texts:
            if isinstance(text, str):
                walk.script_text(expressions(text), Place(at, values, place.source))
    if uses.startswith("./") and uses not in above:
        for end in ("action.yml", "action.yaml"):
            if text := walk.project.texts.get(join(uses, end)):
                action(
                    walk, text, Place("", values, place.source), given, (*above, uses)
                )
    outside_action(walk, uses, given, place_for(place, f"uses: {uses}"))


def outside_action(walk: Walk, uses: str, given: Loose, place: Place) -> None:
    """The actions of others that build an image, run a program of the step, or run tests themselves."""
    if uses.startswith("docker/"):
        walk.images(["build"], place)
    if "github-script" in uses:
        kinds = [kind for kind, runs in PROGRAM_RUNS.items() if runs.search(str(given))]
        walk.doubt(place, kinds)
    for name, kind in {"cypress-io/github-action": JS, "pypa/cibuildwheel": PY}.items():
        if uses.startswith(name):
            walk.doubt(place, [kind])


def action(
    walk: Walk, text: str, place: Place, given: Loose, above: tuple[str, ...]
) -> None:
    import yaml

    try:
        data = mapping(yaml.safe_load(text))
    except yaml.YAMLError:
        return
    inputs = {
        str(key): mapping(one).get("default")
        for key, one in mapping(data.get("inputs")).items()
    }
    values = with_values(place.values, {**inputs, **given}, "ci:inputs.")
    for step in job_steps(mapping(data.get("runs"))):
        if not off(step):
            github_step(walk, step, "", Place("", values, place.source), above)


def included(value: object) -> list[object]:
    """The local paths of an `include`, and the entry of each file that stands outside the project."""
    found: list[object] = []
    for one in value if isinstance(value, list) else [value]:
        local = mapping(one).get("local", one)
        for path in words_of(local):
            outside = path.startswith("http")
            found.append({"remote": path} if outside else path.lstrip("/"))
        if {"project", "remote", "component"} & mapping(one).keys():
            found.append(one)
    return found


def local_files(walk: Walk, entries: list[object]) -> list[str]:
    paths = [one for one in entries if isinstance(one, str)]
    for path in paths:
        if unclear(path):
            walk.doubt(Place(None, {}, "", text=f"include: {path}"))
    return [
        name
        for path in paths
        for name in spread(walk.project, "", path)
        if name in walk.project.texts
    ]


def pipeline_texts(walk: Walk, name: str, above: tuple[str, ...] = ()) -> list[str]:
    """A pipeline file behind the local files that it includes, so that its own keys win."""
    from gitlab_ci import gitlab_pipeline

    text = PART_LINE.sub("", walk.project.texts[name])
    pipeline = gitlab_pipeline(text)
    entries = included(pipeline[0].get("include")) if pipeline else []
    return [
        *(
            each
            for path in local_files(walk, entries)
            if path not in (*above, name)
            for each in pipeline_texts(walk, path, (*above, name))
        ),
        text,
    ]


def gitlab(walk: Walk, name: str, above: tuple[str, ...] = ()) -> None:
    """Follow each job of a pipeline file and of the pipelines that it starts."""
    from ci_secret_upload import effective, gitlab_default
    from gitlab_ci import gitlab_pipeline, gitlab_script

    pipeline = gitlab_pipeline(*pipeline_texts(walk, name))
    start: Values = {one: (ROOT,) for one in ROOT_VARIABLES}
    if pipeline is None:
        walk.doubt(
            Place(None, {}, name, text="a file that does not read as a pipeline")
        )
        return
    data, jobs = pipeline
    default = gitlab_default(data)
    for one in included(data.get("include")):
        if isinstance(one, Mapping) and may_test("/".join(map(str, one.values()))):
            walk.doubt(place_for(Place("", {}, name), f"include: {json.dumps(one)}"))
    values = with_values(start, data.get("variables"))
    for job in jobs.values():
        own = with_values(values, job.get("variables"))
        rules = job.get("rules")
        for rule in map(mapping, rules if isinstance(rules, list) else []):
            for key, value in with_values({}, rule.get("variables")).items():
                own[key] = either(own.get(key, value), value)
        child = included(mapping(job.get("trigger")).get("include"))
        for path in local_files(walk, child):
            if path not in (*above, name):
                gitlab(walk, path, (*above, name))
        for row in gitlab_rows(job):
            own |= {f"{key}": words_of(value) for key, value in row.items()}
        scripts = [
            effective(job, default, key)
            for key in ("before_script", "script", "after_script")
        ]
        walk.script_text(gitlab_script(*scripts), Place("", own, name))


def gitlab_rows(job: Loose) -> Iterable[Loose]:
    """One row that holds each value of each `parallel: matrix` row of a GitLab job."""
    rows = mapping(job.get("parallel")).get("matrix")
    joined: dict[object, list[object]] = {}
    for row in map(mapping, rows if isinstance(rows, list) else []):
        for key, value in row.items():
            joined.setdefault(key, []).extend(
                value if isinstance(value, list) else [value]
            )
    return [{**joined}] if joined else []


def gates(walk: Walk, text: str) -> None:
    try:
        config = mapping(json.loads(text))
    except ValueError:
        return
    packages = config.get("packages")
    groups = [("", config.get("shared"))]
    groups += [
        (join("", str(group.get("path", "."))), group.get("checks"))
        for group in map(mapping, packages if isinstance(packages, list) else [])
    ]
    for folder, checks in groups:
        for check in map(mapping, checks if isinstance(checks, list) else []):
            words = [*words_of(check.get("command"))]
            place, before = Place(folder, {}, GATES), walk.selections
            walk.segment(ShellSegment("", words), place, named=True)
            if check.get("role") == "tests" and walk.selections == before:
                walk.doubt(replace(place, text=" ".join(words)), folder=folder)


def follow(root: Path, texts: Mapping[str, str]) -> Walk:
    """Follow every CI file and every gate."""
    packages = {
        folder_of(name): manifest_scripts(text)
        for name, text in texts.items()
        if PurePosixPath(name).name == "package.json" and "node_modules" not in name
    }
    walk = Walk(Project(root, texts, test_files(texts), Settings(texts)), packages)
    names = sorted(name for name in texts if ci_file(name))
    github(walk, texts, [name for name in names if name.startswith(".github/")])
    for name in names:
        if not name.startswith(".github/"):
            gitlab(walk, name)
    gates(walk, texts.get(GATES, ""))
    return walk


def scripts_that_run(walk: Walk, missing: set[str]) -> dict[str, str]:
    """For each file that nothing runs, a package script that would run it and that nothing starts."""
    tool = next(
        (one for lock, one in LOCKS.items() if lock in walk.project.texts), "bun"
    )
    found: dict[str, str] = {}
    for folder, scripts in walk.packages.items():
        for name in scripts:
            if (folder, name) in walk.started or missing <= found.keys():
                continue
            trial = Walk(walk.project, walk.packages, picks=walk.picks)
            trial.script(folder, name, [], Place(folder, {}, ""))
            where = join(folder, "package.json")
            for each in missing & trial.reached.keys():
                found.setdefault(each, f"`{tool} run {name}` ({where})")
    return found


def name_end(name: str) -> str:
    return name.rpartition("/")[2].partition(".")[2]


def above(name: str) -> list[str]:
    return [str(one) for one in PurePosixPath(name).parents]


def suites(walk: Walk, kind: str) -> dict[tuple[str, str], tuple[str, str]]:
    """The command that runs files of this kind below each folder, for each name end and for any."""
    found: dict[tuple[str, str], tuple[str, str]] = {}
    for name in walk.project.tests[kind]:
        if name in walk.reached:
            for folder in above(name):
                for end in ("", name_end(name)):
                    found.setdefault((folder, end), walk.reached[name])
    return found


def advice(walk: Walk, missing: set[str]) -> dict[str, list[str]]:
    """The files that nothing runs, by the advice that fits them."""
    scripts = scripts_that_run(walk, missing)
    groups: dict[str, list[str]] = {}
    kinds = {name: kind for kind, names in walk.project.tests.items() for name in names}
    nearest = {kind: suites(walk, kind) for kind in walk.project.tests}
    for name in sorted(missing):
        near = nearest[kinds[name]]
        keys = [(one, end) for one in above(name) for end in (name_end(name), "")]
        if name in scripts:
            text = f"start {scripts[name]}, which runs each file below, in a workflow or a gate"
        elif suite := next((near[key] for key in keys if key in near), None):
            text = f"add each file below to the nearest suite, `{short(suite[0])}` ({suite[1]})"
        else:
            text = (
                "no suite of its kind runs; run each file below in a workflow or a gate"
            )
        groups.setdefault(f"{HEADER}: {text}, or delete it.", []).append(name)
    return groups


def short(text: str) -> str:
    return f"{text[:97]}..." if len(text) > 100 else text


def unclear_line(walk: Walk) -> str:
    """One line with the commands that alone may run a file, or nothing."""
    held = {
        place: names - walk.reached.keys()
        for place, names in walk.doubts.items()
        if names - walk.reached.keys()
    }
    if not held:
        return ""
    commands = "; ".join(f"`{short(text)}` ({source})" for text, source in held)
    count = len(set().union(*held.values()))
    noun = "test file is" if count == 1 else "test files are"
    return (
        f"HE-TEST-RUNS: not known whether {count} {noun} run, because the text of these commands does not show it: "
        f"{commands}. Write the files, folders and settings there as plain words."
    )


def cited_files(
    texts: Mapping[str, str], changed: set[str] | None, missing: set[str]
) -> list[str]:
    """Each line of a changed plan that names a test of a file that nothing runs."""
    return [
        f"{name}:{number} cites {cited} as proof, and no workflow and no gate runs it"
        for name in sorted(changed or ())
        if PurePosixPath(name).name.upper() == "PLAN.MD" and name in texts
        for number, line in enumerate(texts[name].splitlines(), 1)
        for cited in dict.fromkeys(CITED.findall(line))
        if cited in missing
    ]


def unrun_kinds(
    root: Path, texts: Mapping[str, str], changed: set[str] | None
) -> list[tuple[str, list[str]]]:
    """The findings of the rule, one group for each suite; the hit does not name the suite, so a debt record outlives a change of it."""
    if GATES not in texts:
        return []
    walk = follow(root, texts)
    known = walk.reached.keys() | set().union(*walk.doubts.values())
    missing = {
        name
        for names in walk.project.tests.values()
        for name in names
        if name not in known
    }
    if line := unclear_line(walk):
        print(line, flush=True)
    if not missing:
        return []
    kinds = [
        (header, [f"{name}:1 {HIT}" for name in names])
        for header, names in advice(walk, missing).items()
    ]
    if cited := cited_files(texts, changed, missing):
        kinds.append((PLAN_HEADER, cited))
    return kinds
