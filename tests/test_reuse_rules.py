import json
import sys
import time
from collections import Counter
from collections.abc import Iterator
from itertools import product
from pathlib import Path
from textwrap import indent
from unittest.mock import Mock

import debt
import debt_rules
import gate_runner
import pytest
import reuse_evidence
import shipping
import tool_setup
import yaml
from agent_doc_text import REUSE_CONTROLS
from whole_project import workflow_kinds

REFERENCES = Path(__file__).resolve().parents[1] / ".agents/skills/he/references"
WORKFLOW = ".github/workflows/tests.yml"


def _example() -> str:
    return (
        (REFERENCES / "ci-reuse.md").read_text().split("```yaml\n")[1].split("```")[0]
    )


def test_example(tmp_path: Path) -> None:
    line = next(
        line
        for line in (REFERENCES / "integrations.md").read_text().splitlines()
        if "Release flow =" in line
    )
    assert "](ci-reuse.md)" in line
    block = _example()
    assert "hard-eng.py reuse --job " in block
    note = "      # Install uv here, as this project's Hard Eng job does.\n"
    assert block.index("      - uses: actions/checkout@") < block.index(note)
    assert block.index(note) < block.index("      - id: prior")
    assert yaml.safe_load(block)["jobs"]["tests"]["permissions"]["checks"] == "read"
    assert workflow_kinds(tmp_path, {WORKFLOW: block}, set()) == []


@pytest.mark.parametrize(
    "words",
    [
        "`ubuntu-latest` has the GitHub CLI and not uv: install uv before the reuse step, as the project's Hard Eng job does.",
        "Steps before the reuse step have no `if`.",
        "Give the reuse step an `id`.",
        "`if: steps.<id>.outputs.reused != 'true'`",
        "Omit the job `name`, or set it to the job key.",
        "Read no secret except `secrets.GITHUB_TOKEN`",
        "Write each `hard-eng.py` command as plain text.",
        "Skip work only through the step's `if`",
    ],
)
def test_guidance_actions(words: str) -> None:
    assert words in (REFERENCES / "ci-reuse.md").read_text()


@pytest.mark.parametrize("name", sorted(REUSE_CONTROLS))
def test_judge_controls_agree_with_the_check(tmp_path: Path, name: str) -> None:
    job, expected = REUSE_CONTROLS[name]
    text = "on: push\njobs:\n" + indent(job, "  ")
    assert (workflow_kinds(tmp_path, {WORKFLOW: text}, set()) == []) is expected


def test_link_line_says_when() -> None:
    line = next(
        line
        for line in (REFERENCES / "integrations.md").read_text().splitlines()
        if "Release flow =" in line
    )
    assert "To skip a heavy job when this tree already passed, see [CI reuse]" in line


HEADER = "CI reuse: Keep the steps that did the work visible in the job record."
JOB = f"{WORKFLOW} job tests"
SETUP = f"{JOB} step 1"
ASK = f"{JOB} step 2"
WORK = f"{JOB} step 3"
UV = "uv run --no-project --with pyyaml python"
CALL = ".hooks/hard-eng.py reuse --job tests"
COMMAND = f"{UV} {CALL}"
GATE = "steps.prior.outputs.reused != 'true'"
TEST = "./scripts/test.sh"
LAST = f"      - if: {GATE}\n        run: {TEST}\n"
PLAIN = (
    f"{ASK}: write the reuse command in a step's `run`, "
    "exactly as in ci-reuse.md, with only `--job <job key>`."
)
ONLY = f"{WORK}: set this step's `if` to exactly `{GATE}`."
BEFORE = f"{SETUP}: remove the `if` key: steps before the reuse step always run."
AFTER = (
    f"{ASK}: add a work step after the reuse step. Set its `if` to exactly "
    "`steps.<id>.outputs.reused != 'true'`, with the `id` of the reuse step."
)
OTHER = "move the step that names hard-eng.py to a job without reuse."
SECRET = "use no secret except `secrets.GITHUB_TOKEN`, or run this job without reuse."


def _change(old: str, new: str) -> str:
    block = _example()
    assert block.count(old) == 1
    return block.replace(old, new)


def _check(root: Path, text: str, *expected: str, name: str = WORKFLOW) -> None:
    result = workflow_kinds(root, {name: text}, set())
    assert result == ([(HEADER, list(expected))] if expected else [])


@pytest.mark.parametrize(
    "text",
    [
        "on: push\njobs: {}",
        "name: reuse\njobs: {}",
        "name: reusable\njobs: {}",
        "jobs: {a: {steps: [{run: hard-eng.py check}]}}",
        "jobs: {a: {steps: [{run: echo reuse}]}}",
    ],
)
def test_no_load(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, text: str) -> None:
    def unexpected_load(_: str) -> None:
        pytest.fail("parsed unrelated YAML")

    monkeypatch.setitem(sys.modules, "reuse_rules", None)
    monkeypatch.setattr(yaml, "safe_load", unexpected_load)
    _check(tmp_path, text)


@pytest.mark.parametrize(
    "text",
    [
        "name: hard-eng.py reuse\njobs: {}",
        "# hard-eng.py reuse --job tests\njobs: {}",
        "# hard-eng.py reuse --job tests\njobs: {a: {steps: [{run: echo hello}]}}",
        "jobs:\n  a:\n    steps:\n      - name: hard-eng.py reuse\n        run: echo ready",
        "jobs:\n  a:\n    steps:\n      - run: hard-eng.py check\n      - run: echo reuse",
        "jobs: {a: {steps: [{run: echo hello}]}}\n  # hard-eng.py reuse",
        "jobs: {a: {steps: [{run: echo reuse hard-eng.py}]}}",
        "jobs: {a: {steps: [{run: hard-eng.py reusable}]}}",
        "jobs: {a: {steps: [{run: hard-eng.py reuse-later}]}}",
    ],
)
def test_unrelated_words(tmp_path: Path, text: str) -> None:
    _check(tmp_path, text)


@pytest.mark.parametrize("key", ["name", "shell", "working-directory"])
def test_trigger(tmp_path: Path, key: str) -> None:
    text = _change(f"run: {COMMAND}", f"{key}: {COMMAND}\n        run: echo hello")
    _check(tmp_path, text, *([] if key == "name" else [PLAIN]))


def test_unreadable(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    _check(tmp_path, _example() + "[", f"{WORKFLOW}: fix the YAML before using reuse.")
    monkeypatch.setitem(sys.modules, "yaml", None)
    _check(tmp_path, _example())
    _check(tmp_path, _change("id: prior", "name: prior"))
    _check(
        tmp_path,
        _change(f"run: {COMMAND}", f"name: {COMMAND}\n        run: echo hello"),
    )
    _check(
        tmp_path,
        f"build:\n  script: {COMMAND}",
        f".gitlab-ci.yml:2: {GITLAB}",
        name=".gitlab-ci.yml",
    )


def test_job_key(tmp_path: Path) -> None:
    _check(
        tmp_path,
        _change("  tests:", "  off:"),
        f"{WORKFLOW} job False: quote the job key so YAML reads it as text.",
    )
    _check(
        tmp_path,
        _change("jobs:", "jobs:\n  off: {}"),
        f"{WORKFLOW} job False: quote the job key so YAML reads it as text.",
    )
    _check(tmp_path, _change("jobs:", "jobs:\n  'off': {}"))


LAUNCHERS = [
    "python3",
    "python3 -B",
    UV,
    *[
        f"{cache}{mise} --no-config exec {tools} -- {UV}"
        for cache, mise, tools in product(
            ("", "MISE_FETCH_REMOTE_VERSIONS_CACHE=1h "),
            ('bun x --package="$MISE_PACKAGE" mise', '"${mise_command[@]}"'),
            ("uv@0.14.0", '"${tools[@]}"'),
        )
    ],
]


@pytest.mark.parametrize(
    "command,valid",
    [(f"{launcher} {CALL}", True) for launcher in LAUNCHERS]
    + [
        (command, False)
        for command in (
            CALL,
            f"python {CALL}",
            f"python3 -I {CALL}",
            f" {COMMAND}",
            f"{COMMAND} ",
            f"uv run python {CALL}",
            f"echo {COMMAND}",
            f"if true; then {COMMAND}; fi",
            f"true && {COMMAND}",
            f"{COMMAND} | cat",
            f'{COMMAND} >> "$GITHUB_OUTPUT"',
            f"{COMMAND} || true",
            f"{COMMAND} --base abc",
            f"{COMMAND}; {COMMAND}",
            COMMAND.replace("reuse", "'reuse'"),
            COMMAND.replace(".hooks/hard-eng.py", '"./.hooks/hard-eng.py"'),
            COMMAND.replace(" reuse", " \\\n  reuse"),
        )
    ],
)
def test_launch(tmp_path: Path, command: str, valid: bool) -> None:
    script = command.replace("\n", "\n          ")
    text = _change(f"run: {COMMAND}", f"run: |2\n          {script}")
    if "mise" in command:
        text = text.replace(
            "GH_TOKEN:", "GITHUB_TOKEN: ${{ github.token }}\n          GH_TOKEN:"
        )
    _check(tmp_path, text, *([] if valid else [PLAIN]))


@pytest.mark.parametrize(
    "args",
    [
        "",
        "--job other",
        "--job tests --job tests",
        "--job $GITHUB_JOB",
        "--job ${{ github.job }}",
        "--job tests --job=other",
    ],
)
def test_asked_job(tmp_path: Path, args: str) -> None:
    _check(
        tmp_path,
        _change("--job tests", args),
        f"{ASK}: pass --job tests exactly once as a literal.",
    )


@pytest.mark.parametrize(
    "old,new,repair",
    [
        ("id: prior", "name: prior", f"{ASK}: give the reuse step an id."),
        (
            "id: prior",
            "id: prior\n        if: success()",
            f"{ASK}: remove the `if` key: the reuse step always runs.",
        ),
        ("- uses:", "- if: false\n        uses:", BEFORE),
        (LAST, "", AFTER),
        (LAST, f"      - run: {COMMAND}\n{LAST}", f"{WORK}: keep only one reuse step."),
        (LAST, f"      - run: {TEST}\n", ONLY),
        (LAST, f"{LAST}      - run: another\n", ONLY.replace(WORK, f"{JOB} step 4")),
    ],
)
def test_step(tmp_path: Path, old: str, new: str, repair: str) -> None:
    _check(tmp_path, _change(old, new), repair)
    _check(tmp_path, _example())


def _gates() -> Iterator[str]:
    for space, braces, quote in product(
        ("", " ", "   "), (False, True), ("", "'", '"')
    ):
        condition = f"steps.prior.outputs.reused{space}!={space}'true'"
        if braces:
            condition = "${{" + space + condition + space + "}}"
        if quote == "'":
            condition = condition.replace("'", "''")
        yield quote + condition + quote


@pytest.mark.parametrize("gate", list(_gates()))
def test_gate(tmp_path: Path, gate: str) -> None:
    _check(tmp_path, _change(GATE, gate))


def test_gate_uses_the_given_id(tmp_path: Path) -> None:
    _check(tmp_path, _example().replace("prior", "unit-job"))
    _check(tmp_path, _change(LAST, LAST + LAST))


BAD_GATES = [
    f"{GATE} && true",
    f"{GATE} || false",
    f"!({GATE})",
    *[f"{status}() && {GATE}" for status in ("always", "failure", "success")],
    GATE.replace("prior", "other"),
    GATE.replace("reused", "result"),
    GATE.replace("!=", "=="),
    GATE.replace("true", "false"),
    GATE.replace("'true'", "true"),
    GATE.replace("'true'", '"true"'),
    GATE + " }}",
    "${{ " + GATE,
]


@pytest.mark.parametrize("bad", BAD_GATES)
@pytest.mark.parametrize("braces", [False, True])
def test_near_gate(tmp_path: Path, bad: str, braces: bool) -> None:
    condition = "${{ " + bad + " }}" if braces else bad
    _check(tmp_path, _change(GATE, json.dumps(condition)), ONLY)


JOB_KEYS = {
    "name": "tests",
    "runs-on": "ubuntu-latest",
    "needs": "prepare",
    "permissions": "read-all",
    "timeout-minutes": 10,
    "env": {"K": "v"},
    "defaults": {"run": {"shell": "bash"}},
    "concurrency": "unit",
    "outputs": {"result": "${{ steps.prior.outputs.reused }}"},
    "container": "image",
    "services": {"db": {"image": "db"}},
    "steps": None,
}
STEP_KEYS = {
    "name": "work",
    "id": "work",
    "uses": "actions/checkout@v4",
    "with": {"fetch-depth": 0},
    "run": TEST,
    "shell": "bash",
    "working-directory": ".",
    "env": {"K": "v"},
    "timeout-minutes": 10,
    "if": GATE,
}
BAD_JOB = (
    "if strategy uses with secrets continue-on-error environment snapshot cache-mode"
)
BAD_STEP = "continue-on-error background wait wait-all cancel parallel"


@pytest.mark.parametrize(
    "scope,key,valid",
    [
        (scope, key, key in accepted)
        for scope, accepted, refused in (
            ("job", JOB_KEYS, BAD_JOB),
            ("step", STEP_KEYS, BAD_STEP),
        )
        for key in [*accepted, *refused.split(), "unknown"]
    ],
)
def test_keys(tmp_path: Path, scope: str, key: str, valid: bool) -> None:
    workflow = yaml.safe_load(_example())
    job = workflow["jobs"]["tests"]
    if scope == "job":
        if key != "steps":
            job[key] = JOB_KEYS.get(key, "staging" if key == "environment" else True)
        where = JOB
    else:
        step = job["steps"][0 if key in ("uses", "with") else 2]
        step[key] = STEP_KEYS.get(key, True)
        where = WORK
    repair = f"{where}: remove the `{key}` key or run this job without reuse."
    _check(tmp_path, yaml.safe_dump(workflow), *([] if valid else [repair]))


@pytest.mark.parametrize("name", ["other", "true", "${{ github.job }}"])
def test_name(tmp_path: Path, name: str) -> None:
    _check(
        tmp_path,
        _change("name: tests", f"name: {name}"),
        f"{JOB}: omit name or set it to tests as plain text.",
    )
    _check(tmp_path, _change("    name: tests\n", ""))


@pytest.mark.parametrize(
    "command",
    [
        "python3 .hooks/hard-eng.py check",
        "hard-eng.py impact --base HEAD",
        '"./hard-eng.py" ship',
    ],
)
def test_other_command(tmp_path: Path, command: str) -> None:
    _check(tmp_path, _change(TEST, json.dumps(command)), f"{WORK}: {OTHER}")
    setup = _example().split("    steps:\n")[1].split("      - id:")[0]
    text = _change(setup, f"      - run: {json.dumps(command)}\n")
    _check(tmp_path, text, f"{SETUP}: {OTHER}")


@pytest.mark.parametrize(
    "old,new,where",
    [
        ("jobs:", "env: {KEY: 'VALUE'}\njobs:", JOB),
        ("runs-on:", "env: {KEY: 'VALUE'}\n    runs-on:", JOB),
        ("runs-on:", "container: {env: {KEY: 'VALUE'}}\n    runs-on:", JOB),
        (
            "runs-on:",
            "services: {db: {credentials: {password: 'VALUE'}}}\n    runs-on:",
            JOB,
        ),
        ("fetch-depth: 0", "token: VALUE", SETUP),
        ("github.token", "secrets.DB_URL", ASK),
        (TEST, "echo VALUE", WORK),
    ],
)
def test_secret(tmp_path: Path, old: str, new: str, where: str) -> None:
    value = new.replace("VALUE", "${{ secrets.DB_URL }}")
    _check(tmp_path, _change(old, value), f"{where}: {SECRET}")
    _check(tmp_path, _change(old, value.replace("DB_URL", "GITHUB_TOKEN")))


@pytest.mark.parametrize(
    "read", ["secrets['KEY']", "secrets[env.KEY]", "toJSON(secrets)", "SECRETS.KEY"]
)
def test_secret_forms(tmp_path: Path, read: str) -> None:
    _check(tmp_path, _change("github.token", read), f"{ASK}: {SECRET}")


@pytest.mark.parametrize(
    "text",
    [
        """${{ format('{{"key":"{0}"}}', secrets.DB_URL) }}""",
        "secrets['GITHUB_TOKEN']",
        "toJSON(secrets)",
        "SeCrEtS",
        "secrets.GITHUB_TOKEN_EXTRA",
        "secrets.GITHUB_TOKEN and secrets.DB_URL",
    ],
)
@pytest.mark.parametrize("place", ["workflow", "job", "step", "with", "run"])
def test_raw_secret(tmp_path: Path, text: str, place: str) -> None:
    document = yaml.safe_load(_example())
    job = document["jobs"]["tests"]
    setup, _, work = job["steps"]
    if place == "with":
        setup["with"]["token"] = text
        where = SETUP
    elif place == "run":
        work["run"] = f"echo {text}"
        where = WORK
    else:
        owner = {"workflow": document, "job": job, "step": work}[place]
        owner["env"] = {"CONFIG": text}
        where = WORK if place == "step" else JOB
    _check(tmp_path, yaml.safe_dump(document), f"{where}: {SECRET}")


def test_token_and_nonwords(tmp_path: Path) -> None:
    _check(tmp_path, _change(TEST, "echo nonsecrets secrets_dir secrets.GITHUB_TOKEN"))
    _check(tmp_path, _change("jobs:", "jobs:\n  other: {env: {KEY: secrets.DB_URL}}"))


@pytest.mark.parametrize("recorded", [False, True])
@pytest.mark.parametrize("secret", [False, True])
def test_no_reuse_debt(
    repository: Path, monkeypatch: pytest.MonkeyPatch, recorded: bool, secret: bool
) -> None:
    for name in ("CI", "GITHUB_ACTIONS", "GITLAB_CI", "CI_MERGE_REQUEST_EVENT_TYPE"):
        monkeypatch.delenv(name, raising=False)
    file = repository / WORKFLOW
    file.parent.mkdir(parents=True)
    old = _change("github.token", "secrets.FIRST") if secret else _change(GATE, "false")
    file.write_text(old)
    if not recorded:
        monkeypatch.setattr(gate_runner, "ROOT", repository)
        monkeypatch.setattr(tool_setup, "ensure_python_runtime", Mock())
        monkeypatch.setattr(
            gate_runner.gate_config, "load_groups", Mock(return_value=[])
        )
        monkeypatch.setattr(gate_runner, "provision_tools", Mock())
        monkeypatch.setattr(gate_runner, "run_gates", Mock())
        monkeypatch.setattr(gate_runner, "FAILED_GATES", [])
        assert gate_runner.adopt() == 0
        record = debt.load_record(repository)
        assert record is None or "CI reuse" not in record.rules
        return
    [(header, [hit])] = workflow_kinds(repository, {WORKFLOW: old}, set())
    stale = debt.Record({}, {"CI reuse": Counter([debt.DIGIT_RUN.sub("N", hit)])})
    (repository / debt.DEBT_FILE).write_text(stale.text())
    new = old.replace("FIRST", "SECOND") if secret else _change(GATE, "always()")
    file.write_text(new)
    kinds = workflow_kinds(repository, {WORKFLOW: new}, set())
    added = [
        (i, line)
        for i, line in enumerate(new.splitlines(), 1)
        if line not in old.splitlines()
    ]
    remaining = debt_rules.recorded_rules(
        repository, kinds, {WORKFLOW: added}, None, {WORKFLOW}
    )
    assert (header, [hit]) in remaining


@pytest.mark.parametrize(
    "trigger", ["workflow_call", "[push, workflow_call]", "{workflow_call: {}}"]
)
def test_called(tmp_path: Path, trigger: str) -> None:
    _check(
        tmp_path,
        _change("[push, pull_request]", trigger),
        f"{ASK}: move reuse to a workflow without workflow_call.",
    )


def test_gitlab(tmp_path: Path) -> None:
    name = ".gitlab-ci.yml"
    text = f"tests:\n  environment: staging\n  rules: [{{when: always}}]\n  script:\n    - {COMMAND}\n"
    _check(
        tmp_path,
        text + f"    - {CALL}\n",
        f"{name}:5: {GITLAB}",
        name=name,
    )
    _check(tmp_path, text.replace("reuse", "reusable"), name=name)
    _check(
        tmp_path,
        f"before_script:\n  - {COMMAND}\n",
        f"{name}:2: {GITLAB}",
        name=name,
    )
    _check(
        tmp_path,
        f"tests:\n  run: [{{name: prior, script: '{COMMAND}'}}]",
        f"{name}:2: {GITLAB}",
        name=name,
    )
    _check(tmp_path, f"# {COMMAND}\ntests:\n  script: echo ready", name=name)
    _check(tmp_path, f"odd: !reference [{COMMAND}]", f"{name}:1: {GITLAB}", name=name)


BREAKS = {
    "single": ("", COMMAND),
    "backslash": ("|-", COMMAND.replace(" reuse", " \\\nreuse")),
    "backtick": ("|-", COMMAND.replace(" reuse", " `\nreuse")),
    "folded": (">-", COMMAND.replace(" reuse", "\nreuse")),
    "script": ("|", "echo setup\n" + COMMAND + "\necho done"),
}
PLACES = [
    "run",
    "step env",
    "job env",
    "step name",
    "yaml comment",
    "shell comment",
    "script",
    "before_script",
    "step list",
]
COMMENT = f"{ASK}: remove the commented reuse command."
GITLAB = "remove reuse. It works only on GitHub Actions."


def _scalar(style: str, body: str, spaces: int) -> str:
    return style + "\n" + indent(body, " " * spaces) if style else body


def _table_workflow(place: str, shell: str, style: str, body: str) -> str:
    setting = "" if not shell else f"shell: {shell}\n        "
    inert = f"{setting}run: echo ready"
    if place == "yaml comment":
        return indent(body, "# ") + "\n" + _change(f"run: {COMMAND}", inert)
    if place == "job env":
        return _change(f"run: {COMMAND}", inert).replace(
            "runs-on:", f"env:\n      TASK: {_scalar(style, body, 8)}\n    runs-on:"
        )
    if place == "step env":
        return _change(f"run: {COMMAND}", inert).replace(
            "GH_TOKEN:", f"TASK: {_scalar(style, body, 12)}\n          GH_TOKEN:"
        )
    if place == "step name":
        value = f"name: {_scalar(style, body, 10)}\n        {inert}"
    elif place == "shell comment":
        value = f"{setting}run: |\n{indent(body, '          # ')}\n          echo ready"
    else:
        value = f"{setting}run: {_scalar(style, body, 10)}"
    return _change(f"run: {COMMAND}", value)


REVIEW_COMMAND = f"python3 {CALL}"
LABELS = {
    "after id": f"id: greet\n        name: {REVIEW_COMMAND}\n        run: echo hello",
    "after run": f"run: echo hello\n        name: {REVIEW_COMMAND}",
    "folded label": f"name: >-\n          {REVIEW_COMMAND}\n        run: echo hello",
    "inline comment": f"run: echo hello # {REVIEW_COMMAND}",
    "split env": "run: echo .hooks/hard-eng.py\n        env: {MODE: reuse}",
    "split id": "run: echo .hooks/hard-eng.py\n        id: reuse",
    "split jobs": "run: echo .hooks/hard-eng.py\n  build:\n    runs-on: ubuntu-latest\n    steps: [{run: echo reuse}]",
}
SEPARATORS = {"hex": r"\x20", "short unicode": r"\u0020", "long unicode": r"\U00000020"}
VARIABLES = {
    "CHECK": ("python3 .hooks/hard-eng.py check --base", "$CHECK"),
    "HE": ("python3 .hooks/hard-eng.py", "$HE check --base"),
    "PY": (".hooks/hard-eng.py", 'python3 "$PY" check --base'),
}


def _review_case(case: str) -> tuple[str, list[str]]:
    if case in LABELS:
        return (
            "on: push\njobs:\n  tests:\n    runs-on: ubuntu-latest\n    steps:\n      - "
            + LABELS[case]
            + "\n",
            [],
        )
    if case in SEPARATORS:
        value = REVIEW_COMMAND.replace(" reuse", SEPARATORS[case] + "reuse")
        return _change(COMMAND, f'"{value}"').replace(GATE, "always()"), [ONLY]
    if case in VARIABLES:
        value, run = VARIABLES[case]
        replacement = (
            "env:\n"
            "          GH_TOKEN: ${{ github.token }}\n"
            "          BASE_SHA: ${{ github.event.pull_request.base.sha || github.event.before }}\n"
            f"          {case}: {value}\n"
            f'        run: {run} "$BASE_SHA"'
        )
        return _change(f"run: {TEST}", replacement), [f"{WORK}: {OTHER}"]
    key = "cases" if case == "cases" else "include"
    version = "\n            version: 3.12" if case == "version" else ""
    value = "${{ matrix.cases.name }}" if case == "cases" else "${{ matrix.name }}"
    text = _change(
        "    steps:",
        f"    strategy:\n      matrix:\n        {key}:\n          - name: {REVIEW_COMMAND}{version}\n    steps:",
    )
    return text.replace(COMMAND, value), [PLAIN.replace(ASK, JOB)]


def _compare(root: Path, text: str, *expected: str, name: str = WORKFLOW) -> None:
    from whole_project import workflow_reuse_hits

    from reuse_rules import reuse_hits

    filtered = workflow_reuse_hits({name: text})
    assert filtered == reuse_hits(name, text)
    _check(root, text, *expected, name=name)


@pytest.mark.parametrize(
    "form,shell,place",
    [
        *product(BREAKS, ["", "bash", "pwsh"], PLACES),
        *(
            (case, "", "review")
            for case in [
                *LABELS,
                *SEPARATORS,
                "include",
                "version",
                "cases",
                *VARIABLES,
            ]
        ),
    ],
)
def test_command_table(tmp_path: Path, form: str, shell: str, place: str) -> None:
    if place == "review":
        text, findings = _review_case(form)
        _compare(tmp_path, text, *findings)
        return
    style, body = BREAKS[form]
    if place in ("script", "before_script", "step list"):
        prefix = f"tests:\n  variables:\n    SHELL: {shell or 'default'}\n"
        if place == "step list":
            text = (
                prefix
                + "  run:\n    - name: prior\n      script: "
                + _scalar(style, body, 8)
            )
        else:
            text = prefix + f"  {place}: " + _scalar(style, body, 4)
        line = next(
            i for i, row in enumerate(text.splitlines(), 1) if "hard-eng.py" in row
        )
        _compare(
            tmp_path, text, f".gitlab-ci.yml:{line}: {GITLAB}", name=".gitlab-ci.yml"
        )
        return
    text = _table_workflow(place, shell, style, body)
    if place in ("yaml comment", "step name"):
        _compare(tmp_path, text)
    elif place == "run" and form in ("single", "folded"):
        _compare(tmp_path, text)
        _compare(tmp_path, text.replace(GATE, "always()"), ONLY)
    elif place == "shell comment":
        _compare(tmp_path, text, COMMENT)
    else:
        _compare(
            tmp_path, text, PLAIN.replace(ASK, JOB) if place == "job env" else PLAIN
        )


def test_file_mention(tmp_path: Path) -> None:
    _check(tmp_path, _change(TEST, "sha256sum .hooks/hard-eng.py"), f"{WORK}: {OTHER}")
    _check(
        tmp_path,
        _change(TEST, json.dumps(f"echo ready # {COMMAND}")),
        COMMENT.replace(ASK, WORK),
    )


@pytest.mark.parametrize(
    "old,new,where",
    [
        ("fetch-depth: 0", "path: .hooks/hard-eng.py", SETUP),
        ("GH_TOKEN:", "ENTRY: .hooks/hard-eng.py\n          GH_TOKEN:", ASK),
        (f"run: {TEST}", f"name: inspect hard-eng.py\n        run: {TEST}", WORK),
        (
            f"run: {TEST}",
            f"shell: python3 .hooks/hard-eng.py\n        run: {TEST}",
            WORK,
        ),
    ],
)
def test_other_step_values(tmp_path: Path, old: str, new: str, where: str) -> None:
    _compare(tmp_path, _change(old, new), f"{where}: {OTHER}")


@pytest.mark.parametrize(
    "old,new,where",
    [
        ("fetch-depth: 0", f"task: {COMMAND}", SETUP),
        ("github.token", COMMAND, ASK),
        (TEST, "hard-eng.py check --name reuse", WORK),
    ],
)
def test_other_ask(tmp_path: Path, old: str, new: str, where: str) -> None:
    _check(tmp_path, _change(old, new), PLAIN.replace(ASK, where))


def test_command_in_job_without_run(tmp_path: Path) -> None:
    text = f"jobs:\n  tests:\n    env:\n      TASK: {COMMAND}\n    steps: [{{uses: local}}]"
    _check(tmp_path, text, PLAIN.replace(ASK, JOB))


@pytest.mark.parametrize("separator", ["\n", "\t", " `\n  ", " \\\n  "])
def test_quoted_yaml_break(tmp_path: Path, separator: str) -> None:
    value = json.dumps(COMMAND.replace(" reuse", separator + "reuse"))
    _check(tmp_path, _change(COMMAND, value), PLAIN)


@pytest.mark.parametrize("separator", ["\n- name: ", "\n- ", "+", " \\"])
def test_script_tokens(tmp_path: Path, separator: str) -> None:
    value = _scalar("|", COMMAND.replace(" reuse", separator + "reuse"), 10)
    _check(tmp_path, _change(COMMAND, value), PLAIN)


def test_command_alias(tmp_path: Path) -> None:
    label = f"- name: &task {COMMAND}\n        id: prior"
    text = _change("- id: prior", label).replace(f"run: {COMMAND}", "run: *task")
    _check(tmp_path, text.replace(GATE, "always()"), ONLY)


@pytest.mark.parametrize(
    "old,new,conclusions,finding",
    [
        (TEST, TEST, "SSS", ""),
        (TEST, TEST, "SSK", ""),
        (
            "      - id: prior",
            (
                "      - if: github.event_name == 'pull_request'\n"
                "        run: echo setup\n"
                "      - id: prior"
            ),
            "SKSS",
            BEFORE.replace(SETUP, ASK),
        ),
        (GATE, GATE + " && false", "SSK", ONLY),
        (
            LAST,
            (
                "      - env:\n"
                "          COVERED: ${{ steps.prior.outputs.reused }}\n"
                '        run: if [ "$COVERED" != true ]; then ./scripts/test.sh; fi\n'
            ),
            "SSS",
            ONLY,
        ),
        (LAST, "", "SS", AFTER),
        (
            f"run: {TEST}",
            f"continue-on-error: true\n        run: {TEST}",
            "SSS",
            f"{WORK}: remove the `continue-on-error` key or run this job without reuse.",
        ),
        (
            f"run: {TEST}",
            (
                "env:\n"
                "          BASE_SHA: ${{ github.event.pull_request.base.sha || github.event.before }}\n"
                "          GH_TOKEN: ${{ github.token }}\n"
                f'        run: {UV} .hooks/hard-eng.py check --base "$BASE_SHA"'
            ),
            "SSS",
            f"{WORK}: {OTHER}",
        ),
    ],
    ids=[
        "real",
        "covered",
        "setup-skipped",
        "extra-condition",
        "internal-skip",
        "no-work",
        "continued-failure",
        "gate-job",
    ],
)
def test_records(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    old: str,
    new: str,
    conclusions: str,
    finding: str,
) -> None:
    text = _change(old, new)
    job = yaml.safe_load(text)["jobs"]["tests"]
    assert job["permissions"]["checks"] == "read"
    steps = job["steps"]
    results = [
        {
            "name": step.get("id") or step.get("uses") or step["run"],
            "status": "completed",
            "conclusion": "success" if result == "S" else "skipped",
        }
        for step, result in zip(steps, conclusions, strict=True)
    ]
    run: reuse_evidence.Record = {
        "id": 7,
        "run_attempt": 1,
        "status": "completed",
        "conclusion": "success",
    }
    record = {
        **run,
        "name": "tests",
        "steps": results,
        "completed_at": "2026-01-01T00:00:00Z",
    }

    def jobs(root: Path, *args: str) -> str:
        assert args[-1] == "repos/org/repo/actions/runs/7/attempts/1/jobs?per_page=100"
        return json.dumps([{"total_count": 1, "jobs": [record]}])

    monkeypatch.setattr(shipping, "gh", jobs)
    monkeypatch.setattr(time, "time", lambda: 1767225601)
    done, _, back = reuse_evidence._judged(tmp_path, "org/repo", run, "tests", "head")
    assert (done, back) == ("K" not in conclusions, "K" in conclusions)
    _check(tmp_path, text, *([finding] if finding else []))
