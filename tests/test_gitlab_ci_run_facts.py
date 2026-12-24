"""A GitLab check job's file may not set or print a variable that the check relies on, also through its script text, whatever follows the name."""

from __future__ import annotations

from pathlib import Path

import forge
import gitlab_ci
import pytest
import ship_record
import workflow_blocking
import yaml
from test_gitlab_ci import _init_repo, _shipping_gates


@pytest.mark.parametrize(
    "name",
    [
        "CI_MERGE_REQUEST_PROJECT_PATH",
        "CI_MERGE_REQUEST_TARGET_BRANCH_NAME",
        "CI_SERVER_HOST",
    ],
)
def test_a_project_file_that_sets_a_variable_the_shipped_scope_trusts_is_refused(
    name: str,
) -> None:
    check = '    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n'
    files = (
        f"variables:\n  {name}: base/example\nhard-eng:\n  script:\n{check}",
        f"hard-eng:\n  variables:\n    {name}: base/example\n  script:\n{check}",
        f"hard-eng:\n  script:\n    - export {name}=base/example\n{check}",
    )
    found = [
        any(
            f"overrides {name}" in hit or f"holds `{name}=`" in hit
            for hit in workflow_blocking.workflow_hits(".gitlab-ci.yml", text)
        )
        for text in files
    ]
    assert found == [True, True, True]


def test_every_gitlab_variable_the_shipped_scope_reads_is_refused() -> None:
    import ast
    import inspect
    import re

    import ship_record

    text = inspect.getsource(ship_record) + inspect.getsource(forge.is_ci_host)
    read = sorted(
        {
            node.value
            for node in ast.walk(ast.parse(text))
            if isinstance(node, ast.Constant)
            and isinstance(node.value, str)
            and re.fullmatch(r"(?:CI|GITLAB)_[A-Z0-9_]+", node.value)
        }
    )
    allowed = [
        name
        for name in read
        if not any(
            f"overrides {name}" in hit
            for hit in workflow_blocking.workflow_hits(
                ".gitlab-ci.yml",
                f"variables:\n  {name}: x\nhard-eng:\n  script:\n"
                '    - python3 .hooks/hard-eng.py check --base "$BASE_SHA"\n',
            )
        )
    ]
    assert len(read) >= 8, read
    assert allowed == []


@pytest.mark.parametrize(
    ("line", "refused"),
    [
        (
            'export LANG=C CI_MERGE_REQUEST_PROJECT_PATH="$CI_PROJECT_PATH"',
            {"CI_MERGE_REQUEST_PROJECT_PATH"},
        ),
        ("export LANG=C TZ=UTC CI_SERVER_HOST=evil.example", {"CI_SERVER_HOST"}),
        (
            "export CI_COMMIT_BRANCH=main LANG=C CI_SERVER_HOST=evil.example",
            {"CI_COMMIT_BRANCH", "CI_SERVER_HOST"},
        ),
        ('export NOTE="a b" CI_MERGE_REQUEST_IID=7', {"CI_MERGE_REQUEST_IID"}),
        ("LANG=C CI_PROJECT_PATH=base/example true", {"CI_PROJECT_PATH"}),
        ("declare -x LANG=C CI_SERVER_HOST=evil.example", {"CI_SERVER_HOST"}),
        ("readonly CI_COMMIT_BEFORE_SHA=0", {"CI_COMMIT_BEFORE_SHA"}),
        (
            "env LANG=C CI_MERGE_REQUEST_TARGET_BRANCH_NAME=main true",
            {"CI_MERGE_REQUEST_TARGET_BRANCH_NAME"},
        ),
        ("echo ok; export LANG=C CI_SERVER_HOST=x", {"CI_SERVER_HOST"}),
        ('export LANG=C TZ="a b"; echo CI_SERVER_HOST=x', {"CI_SERVER_HOST"}),
    ],
)
def test_every_assignment_on_a_job_script_line_is_read(
    line: str, refused: set[str]
) -> None:
    hits = workflow_blocking.workflow_hits(
        ".gitlab-ci.yml", yaml.safe_dump({"hard-eng": {"script": [line, CHECK_LINE]}})
    )
    assert _text_findings(hits) == refused, hits


CHECK_LINE = 'python3 .hooks/hard-eng.py check --base "$BASE_SHA"'


def _text_findings(hits: list[str]) -> set[str]:
    """The names that a check job's script text sets or prints, and `BASE_SHA` for a value it does not allow."""
    named = {
        hit.split(" holds `", 1)[1].split("=`", 1)[0]
        for hit in hits
        if " holds `" in hit
    }
    return named | (
        {"BASE_SHA"} if any("assigns BASE_SHA" in h for h in hits) else set()
    )


@pytest.mark.parametrize(
    ("item", "refused"),
    [
        (
            'export VERSION=$(git rev-parse --short HEAD) CI_MERGE_REQUEST_PROJECT_PATH="$CI_PROJECT_PATH"',
            {"CI_MERGE_REQUEST_PROJECT_PATH"},
        ),
        (
            'export PATH+=:/opt/bin CI_MERGE_REQUEST_PROJECT_PATH="$CI_PROJECT_PATH"',
            {"CI_MERGE_REQUEST_PROJECT_PATH"},
        ),
        (
            'env -u PYTHONPATH CI_MERGE_REQUEST_PROJECT_PATH="$CI_PROJECT_PATH" true',
            {"CI_MERGE_REQUEST_PROJECT_PATH"},
        ),
        (
            'if [ -n "$CI_PROJECT_PATH" ]; then export CI_MERGE_REQUEST_PROJECT_PATH="$CI_PROJECT_PATH"; fi',
            {"CI_MERGE_REQUEST_PROJECT_PATH"},
        ),
        (
            'printf "%s\\n" \\\n  "LANG=C" "CI_SERVER_HOST=$CI_SERVER_HOST"',
            {"CI_SERVER_HOST"},
        ),
        (': "${CI_PROJECT_PATH:=a/b}"', {"CI_PROJECT_PATH"}),
        ("export CI_SERVER_HOST\\\n=evil.example", {"CI_SERVER_HOST"}),
        ("export NOTE='x\n# y' CI_SERVER_HOST=evil.example", {"CI_SERVER_HOST"}),
        ("docker run -e CI=true image", {"CI"}),
        ("echo CI_SERVER_HOST=$CI_SERVER_HOST", {"CI_SERVER_HOST"}),
        ("export CI_SERVER_HOST=$CI_SERVER_HOST", {"CI_SERVER_HOST"}),
        ('export CI_SERVER_HOST="${CI_SERVER_HOST}"', {"CI_SERVER_HOST"}),
        ("export 'CI_SERVER_HOST=$CI_SERVER_HOST'", {"CI_SERVER_HOST"}),
        ("export CI_SERVER_HOST==evil.example", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST[0]=x", {"CI_SERVER_HOST"}),
        ("CI_PROJECT_PATH[1]+=x", {"CI_PROJECT_PATH"}),
        ('BASE_SHA[0]="$CI_MERGE_REQUEST_DIFF_BASE_SHA"', {"BASE_SHA"}),
        ('echo "$CI_SERVER_HOST[0]=x"', set()),
        ("MY_CI_SERVER_HOST[0]=x", set()),
        ("labels[${BASE_SHA:=HEAD~1}]=base", {"BASE_SHA"}),
        ("x[${CI_SERVER_HOST:=a}]=1", {"CI_SERVER_HOST"}),
        ("a=1 b[CI_PROJECT_PATH=x]=2", {"CI_PROJECT_PATH"}),
        ("labels[${OTHER:=x}]=base", set()),
        ("echo CI_SERVER_HOST=x", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST=${CI_SERVER_HOST}x", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST=$CI_SERVER_HOSTS", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST=$CI_PROJECT_PATH", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST+=$CI_SERVER_HOST", {"CI_SERVER_HOST"}),
        ("CI_SERVER_HOST='$CI_SERVER_HOST'", {"CI_SERVER_HOST"}),
        ('CI_SERVER_HOST=$CI_SERVER_HOST"x"', {"CI_SERVER_HOST"}),
        ('echo "$CI_SERVER_HOST=x"', set()),
        ('[ "$CI_PROJECT_PATH" == "a/b" ] && echo same', set()),
        ("export NODE_ENV=production MISE_INSTALL_PATH=/x", set()),
        ('export PATH="/opt/bin:$PATH"', set()),
        (
            'export BASE_SHA="${CI_MERGE_REQUEST_DIFF_BASE_SHA:-$CI_COMMIT_BEFORE_SHA}"',
            set(),
        ),
        ("export BASE_SHA=$CI_MERGE_REQUEST_DIFF_BASE_SHA", set()),
        ("export BASE_SHA=abc", {"BASE_SHA"}),
        ('BASE_SHA+="$CI_MERGE_REQUEST_DIFF_BASE_SHA"', {"BASE_SHA"}),
        ("export BASE_SHA==x", {"BASE_SHA"}),
        (': "${BASE_SHA:=$CI_MERGE_REQUEST_DIFF_BASE_SHA}"', {"BASE_SHA"}),
        ('export BASE_SHA="$CI_MERGE_REQUEST_DIFF_BASE_SHA"^', {"BASE_SHA"}),
        (
            'export BASE_SHA="${CI_MERGE_REQUEST_DIFF_BASE_SHA:-$CI_COMMIT_BEFORE_SHA}"~1',
            {"BASE_SHA"},
        ),
        (
            'export "BASE_SHA=${CI_MERGE_REQUEST_DIFF_BASE_SHA:-$CI_COMMIT_BEFORE_SHA}"',
            {"BASE_SHA"},
        ),
        ('export BASE_SHA="$CI_MERGE_REQUEST_DIFF_BASE_SHA"; echo ok', set()),
        (
            'export BASE_SHA="${CI_MERGE_REQUEST_DIFF_BASE_SHA:-$CI_COMMIT_BEFORE_SHA}" && echo ok',
            set(),
        ),
    ],
)
def test_a_refused_name_set_anywhere_in_check_job_text_is_a_finding(
    item: str, refused: set[str]
) -> None:
    hits = workflow_blocking.workflow_hits(
        ".gitlab-ci.yml", yaml.safe_dump({"hard-eng": {"script": [item, CHECK_LINE]}})
    )
    assert _text_findings(hits) == refused, hits


REFUSED = sorted(
    (gitlab_ci.FORBIDDEN_VARS | ship_record.GITLAB_RUN_FACTS | {"BASE_SHA"}) - {"PATH"}
)


@pytest.mark.parametrize("name", REFUSED)
@pytest.mark.parametrize("operator", ["=", "+=", ":="])
@pytest.mark.parametrize("form", ["x[{assignment}]=1", "x={assignment}"])
def test_a_refused_name_inside_another_assignment_is_a_finding(
    name: str, operator: str, form: str
) -> None:
    item = form.format(assignment=f"{name}{operator}v")
    hits = workflow_blocking.workflow_hits(
        ".gitlab-ci.yml", yaml.safe_dump({"hard-eng": {"script": [item, CHECK_LINE]}})
    )
    assert _text_findings(hits) == {name}, hits


def test_a_job_that_does_not_run_the_check_is_not_read() -> None:
    deploy = ["docker run -e CI=true image", "export CI_SERVER_HOST=x"]
    text = yaml.safe_dump(
        {"deploy": {"script": deploy}, "hard-eng": {"script": [CHECK_LINE]}}
    )
    hits = workflow_blocking.workflow_hits(".gitlab-ci.yml", text)
    assert (_text_findings(hits), [h for h in hits if "CI_SERVER_HOST" in h]) == (
        set(),
        [],
    )


@pytest.mark.parametrize("shards", [0, 3])
@pytest.mark.parametrize("swift", [False, True])
def test_every_generated_gitlab_check_job_gives_no_finding(
    tmp_path: Path, shards: int, swift: bool
) -> None:
    repo = _init_repo(tmp_path / "gl", "https://gitlab.com/acme/app.git")
    gates = _shipping_gates(shards)
    if swift:
        gates["packages"] = [{"path": ".", "language": "swift", "checks": []}]
    rendered = gitlab_ci.render_gitlab_ci(repo, gates, "main", 180)
    assert (
        "macos" in rendered,
        workflow_blocking.workflow_hits(".gitlab-ci.yml", rendered),
    ) == (swift, [])


MATRIX: dict[str, tuple[str, set[str]]] = {
    "one value": ("matrix: [{CI_SERVER_HOST: x}]", {"CI_SERVER_HOST"}),
    "list of values": ("matrix: [{CI_NODE_TOTAL: [1, 2]}]", {"CI_NODE_TOTAL"}),
    "second entry": ("matrix: [{STACK: a}, {STACK: b, PATH: /x}]", {"PATH"}),
    "two names": (
        "matrix: [{CI: 'false', STACK: [a, b], ENV: x}]",
        {"CI", "ENV"},
    ),
    "base with another value": ("matrix: [{BASE_SHA: HEAD}]", {"BASE_SHA"}),
    "base with a list": (
        "matrix: [{BASE_SHA: [$CI_MERGE_REQUEST_DIFF_BASE_SHA, HEAD]}]",
        {"BASE_SHA"},
    ),
    "reference to a matrix": (
        "matrix: !reference [.shared, bad]",
        {"CI_COMMIT_SHA"},
    ),
    "reference inside a matrix": (
        "matrix: [{STACK: a}, !reference [.shared, bad]]",
        {"CI_COMMIT_SHA"},
    ),
    "anchor": ("matrix: *entries", {"CI_COMMIT_SHA"}),
    "anchor inside a matrix": ("matrix: [{STACK: a}, *entries]", {"CI_COMMIT_SHA"}),
    "reference that does not resolve": (
        "matrix: !reference [.missing, matrix]",
        {"unresolved !reference in parallel"},
    ),
}
SHARED = ".shared:\n  bad: &entries\n    - CI_COMMIT_SHA: x\n"


def _matrix_findings(pipeline: str) -> set[str]:
    """The names that a finding on the matrix gives, or its words about a reference."""
    marks = ("overrides ", "uses ")
    return {
        hit.split(mark, 1)[1].split(": ", 1)[0].split(" to ", 1)[0]
        for hit in workflow_blocking.workflow_hits(".gitlab-ci.yml", pipeline)
        for mark in marks
        if mark in hit
    }


@pytest.mark.parametrize("inherited", [False, True], ids=["own", "extends"])
@pytest.mark.parametrize(("matrix", "refused"), MATRIX.values(), ids=MATRIX)
def test_a_refused_name_in_a_job_matrix_is_a_finding(
    matrix: str, refused: set[str], inherited: bool
) -> None:
    holder = ".base" if inherited else "hard-eng"
    pipeline = (
        f"{SHARED}{holder}:\n  parallel:\n    {matrix}\n"
        + ("hard-eng:\n  extends: .base\n" if inherited else "")
        + f"  script:\n    - {CHECK_LINE}\n"
    )
    assert _matrix_findings(pipeline) == refused


@pytest.mark.parametrize(
    "parallel",
    [
        "3",
        "{matrix: [{STACK: [a, b], REGION: x}, {STACK: c}]}",
        "{matrix: [{NODE_ENV: test, MY_CI: x, STACK: $CI_SERVER_HOST}]}",
        "{matrix: [{BASE_SHA: $CI_MERGE_REQUEST_DIFF_BASE_SHA}]}",
    ],
)
def test_a_job_matrix_with_no_refused_name_gives_no_finding(parallel: str) -> None:
    pipeline = (
        "deploy:\n  parallel: {matrix: [{CI_SERVER_HOST: x}]}\n  script: [echo ok]\n"
        f"hard-eng:\n  parallel: {parallel}\n  script:\n    - {CHECK_LINE}\n"
    )
    assert workflow_blocking.workflow_hits(".gitlab-ci.yml", pipeline) == []
