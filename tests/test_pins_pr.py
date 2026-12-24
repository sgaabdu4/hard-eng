"""The daily job moves each due pin of an official copy and opens one pull request, which a person starts and merges."""

import io
import json
import os
import urllib.request
from pathlib import Path

import dependency_bump
import pytest
import yaml
from conftest import SOURCE, commit, git, init
from gate_config import Gate, Group
from pr_text import body_problem
from test_submodule_sync import allow_file_protocol

import official_skills

OLD, TARGET, YOUNG = "a" * 40, "b" * 40, "c" * 40
SKILL = ".agents/skill-sources/skill"
SKILL_URL = "https://github.com/example/skill.git"
COPY = ".agents/skills/backend/references/official/vendor-x"
GATE: Gate = {
    "name": "source-freshness",
    "role": "freshness",
    "command": [
        "git",
        "ls-files",
        "--stage",
        "--",
        ".agents/skill-sources",
        ":(glob).agents/skills/*/references/official/**/SOURCE.json",
    ],
    "report": {"type": "freshness", "path": "coverage/sources.txt", "stdout": True},
}
OTHER: Gate = {**GATE, "name": "freshness", "command": ["false"]}
REBUILD = f"""import json, sys
from pathlib import Path
for record in sorted(Path(".").glob(".agents/skills/*/references/official/*/SOURCE.json")):
    if json.loads(record.read_text())["commit"] == "{TARGET}":
        if record.parent.name == "vendor-large":
            sys.exit("one section is too large")
        record.with_name("guide.md").write_text(record.read_text())
        record.with_name("added.md").write_text("new guide\\n")
"""
LISTING = (
    "api --paginate --slurp repos/owner/name/pulls?state=open&per_page=100"
    "&head=owner:pins/official-copies"
)
REFUSAL = "pull request create failed: GraphQL: GitHub Actions is not permitted to create or approve pull requests (createPullRequest)"
Pull = dict[str, object]


def pull(number: int, repository: str | None) -> Pull:
    """An open pull request of the pin branch, as GitHub lists it; the head repository is null after its owner deletes it."""
    return {
        "html_url": f"https://github.com/owner/name/pull/{number}",
        "head": {"repo": {"full_name": repository} if repository else None},
    }


OWN = [pull(7, "owner/name")]
FORK = [pull(8, "stranger/name"), pull(9, None)]


def add_copy(root: Path, folder: str, repository: str) -> None:
    (root / folder).mkdir(parents=True)
    record = {"repo": repository, "path": "skills/x", "commit": OLD}
    (root / folder / "SOURCE.json").write_text(json.dumps(record) + "\n")
    (root / folder / "guide.md").write_text("old guide\n")


def github_says(
    monkeypatch: pytest.MonkeyPatch, answers: dict[str, tuple[str, str, str]]
) -> None:
    """GitHub's saved answer for the pin of each repository: its pin, its status, and one commit past the cutoff before one that is too young."""

    def reply(request: urllib.request.Request, timeout: float) -> io.BytesIO:
        assert timeout
        owner, name, _, compared = request.full_url.split("/repos/")[1].split("/")
        pinned, status, target = answers[f"{owner}/{name}"]
        assert compared == f"{pinned}...HEAD"
        dates = {target: "2026-12-01T00:00:00Z", YOUNG: "2099-01-01T00:00:00Z"}
        commits = [
            {"sha": sha, "commit": {"committer": {"date": date}}}
            for sha, date in dates.items()
            if status == "ahead"
        ]
        return io.BytesIO(json.dumps({"status": status, "commits": commits}).encode())

    def groups(_root: Path) -> list[Group]:
        return [{"path": ".", "checks": [OTHER, GATE]}]

    monkeypatch.setenv("GH_TOKEN", "test-token")
    monkeypatch.setattr("https_open.open_https", reply)
    monkeypatch.setattr("gate_config.load_groups", groups)


def copy_project(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, status: str) -> Path:
    """A repository with one official copy whose pin has this status."""
    root = tmp_path / "project"
    init(root)
    add_copy(root, COPY, "example/x")
    (root / "official_skills.py").write_text(REBUILD)
    (root / ".hooks").mkdir()
    for name in ("source_pins.py", "project_files.py"):
        (root / ".hooks" / name).write_text((SOURCE / ".hooks" / name).read_text())
    commit(root, "pin the old commit")
    github_says(monkeypatch, {"example/x": (OLD, status, TARGET)})
    return root


def publish_moves(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, root: Path, work: Path
) -> tuple[Path, int]:
    """The second job: a clean checkout of the same commit, with only the folder of the first job."""
    git(root, "reset", "-q", "--hard")
    remote = tmp_path / "remote.git"
    git(tmp_path, "init", "-q", "--bare", str(remote))
    git(root, "remote", "add", "origin", str(remote))
    saved_gh(tmp_path, monkeypatch, [])
    return remote, official_skills.publish(root, work, "owner/name")


def test_a_due_copy_moves_and_the_patch_holds_the_move(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = copy_project(tmp_path, monkeypatch, "ahead")
    work = tmp_path / "work"
    work.mkdir()

    assert official_skills.move_due(root, work) == 0

    assert json.loads((root / COPY / "SOURCE.json").read_text())["commit"] == TARGET
    assert (work / "steps.txt").read_text() == (
        f".: python3 .hooks/source_pins.py pin {COPY}/SOURCE.json {TARGET}\n"
        ".: python3 official_skills.py\n"
    )
    git(root, "reset", "-q", "--hard")
    git(root, "apply", "--index", str(work / "pins.patch"))
    assert git(root, "diff", "--cached", "--name-only").splitlines() == [
        f"{COPY}/SOURCE.json",
        f"{COPY}/added.md",
        f"{COPY}/guide.md",
    ]


@pytest.mark.parametrize(("status", "code"), [("identical", 0), ("diverged", 1)])
def test_nothing_due_and_a_manual_pin_give_no_patch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, status: str, code: int
) -> None:
    root = copy_project(tmp_path, monkeypatch, status)
    work = tmp_path / "work"
    work.mkdir()

    assert official_skills.move_due(root, work) == code

    assert not (work / "pins.patch").exists()
    assert git(root, "status", "--porcelain") == ""


def test_a_pin_for_a_person_does_not_hold_back_the_others(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capfd: pytest.CaptureFixture[str]
) -> None:
    """One copy cannot be rebuilt, one moves and one is off its branch; the first and the last need a person."""
    root = copy_project(tmp_path, monkeypatch, "ahead")
    official = Path(COPY).parent
    large, off = f"{official}/vendor-large", f"{official}/vendor-y"
    add_copy(root, large, "example/large")
    add_copy(root, off, "example/y")
    commit(root, "two more copies")
    github_says(
        monkeypatch,
        {
            "example/x": (OLD, "ahead", TARGET),
            "example/large": (OLD, "ahead", TARGET),
            "example/y": (OLD, "diverged", TARGET),
        },
    )
    work = tmp_path / "work"
    work.mkdir()

    assert official_skills.move_due(root, work) == 0

    output = capfd.readouterr().out
    left = output.partition("Not moved; a person must look at each of these:\n")[2]
    first, second = left.splitlines()
    assert first.startswith(f"{large}/SOURCE.json: the move failed: ")
    assert second.startswith(
        f"{off}/SOURCE.json: .: Outdated direct dependencies: {off}/SOURCE.json {OLD} → "
        "a commit not on its default branch. Move each pin to its target by hand"
    )
    assert "Every direct dependency" not in output
    assert "Nothing is due" not in output
    remote, code = publish_moves(tmp_path, monkeypatch, root, work)
    assert code == 0
    branch = official_skills.PINS_BRANCH
    assert git(remote, "diff", "--name-only", f"{branch}~1", branch).splitlines() == [
        f"{COPY}/SOURCE.json",
        f"{COPY}/added.md",
        f"{COPY}/guide.md",
    ]
    body = (work / "body.md").read_text()
    assert (
        f"This change does not move these pins. A person must look at each one:\n\n```text\n{left}```\n"
        in body
    )
    assert body_problem(body) is None
    assert f"pin {large}" not in body


def test_a_due_skill_submodule_moves_and_its_pin_is_published(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    upstream = tmp_path / "upstream"
    init(upstream)
    (upstream / "SKILL.md").write_text("first\n")
    first = commit(upstream, "first")
    (upstream / "SKILL.md").write_text("second\n")
    second = commit(upstream, "second")
    root = copy_project(tmp_path, monkeypatch, "identical")
    allow_file_protocol(monkeypatch)
    git(root, "submodule", "add", "-q", str(upstream), SKILL)
    git(root, "-C", SKILL, "checkout", "-q", first)
    git(root, "config", "--file", ".gitmodules", f"submodule.{SKILL}.url", SKILL_URL)
    commit(root, "pin the first commit")
    github_says(
        monkeypatch,
        {
            "example/x": (OLD, "identical", TARGET),
            "example/skill": (first, "ahead", second),
        },
    )
    work = tmp_path / "work"
    work.mkdir()

    assert official_skills.move_due(root, work) == 0

    assert git(root, "-C", SKILL, "rev-parse", "HEAD") == second
    remote, code = publish_moves(tmp_path, monkeypatch, root, work)
    assert code == 0
    branch = official_skills.PINS_BRANCH
    assert git(remote, "diff", "--name-only", f"{branch}~1", branch) == SKILL
    pinned = git(remote, "ls-tree", branch, "--", SKILL)
    assert pinned == f"160000 commit {second}\t{SKILL}"
    body = (work / "body.md").read_text()
    assert f"git -C {SKILL} checkout --quiet {second}" in body
    assert "A person must look" not in body


def saved_gh(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    pulls: list[Pull],
    refusal: str = "",
) -> None:
    """A `gh` that gives these pull requests in pages and opens a new one, or refuses to."""
    tools = tmp_path / "tools"
    tools.mkdir()
    (tmp_path / "pulls.json").write_text(
        json.dumps([pulls[at : at + 100] for at in range(0, len(pulls), 100)])
    )
    (tools / "gh").write_text(
        f'#!/bin/sh\necho "$@" >> {tmp_path}/asked.txt\n'
        f'if [ "$1" = api ]; then cat {tmp_path}/pulls.json; exit 0; fi\n'
        + (
            f"echo '{refusal}' >&2; exit 1\n"
            if refusal
            else "echo https://github.com/owner/name/pull/9\n"
        )
    )
    (tools / "gh").chmod(0o755)
    monkeypatch.setenv("PATH", f"{tools}:{os.environ['PATH']}")


def ready_to_publish(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    pulls: list[Pull],
    refusal: str = "",
    changed: str = f"{COPY}/guide.md",
) -> tuple[Path, Path, Path]:
    """A checkout with a remote that holds an older pin branch, a patch of one file, and a `gh` that gives saved answers."""
    remote = tmp_path / "remote.git"
    root = tmp_path / "checkout"
    init(root)
    (root / changed).parent.mkdir(parents=True)
    (root / changed).write_text("old\n")
    commit(root, "old")
    git(tmp_path, "init", "-q", "--bare", str(remote))
    git(root, "remote", "add", "origin", str(remote))
    git(root, "checkout", "-qb", "left")
    (root / "left.txt").write_text("a branch of an earlier day\n")
    commit(root, "earlier move")
    git(root, "push", "-q", "origin", f"HEAD:{official_skills.PINS_BRANCH}")
    git(root, "checkout", "-q", "-")
    git(root, "checkout", "-q", "HEAD~0")
    git(root, "reset", "-q", "--hard", "left~1")
    work = tmp_path / "work"
    work.mkdir()
    (root / changed).write_text("new\n")
    (work / "pins.patch").write_text(git(root, "diff", "--binary") + "\n")
    git(root, "checkout", "-q", "--", ".")
    (work / "steps.txt").write_text(".: python3 official_skills.py\n")
    (work / "left.txt").write_text("")
    saved_gh(tmp_path, monkeypatch, pulls, refusal)
    return root, work, remote


@pytest.mark.parametrize(
    ("pulls", "refusal", "pushed", "code", "said"),
    [
        pytest.param(
            OWN,
            "",
            False,
            0,
            "Nothing pushed: https://github.com/owner/name/pull/7 is open. "
            "Later moves wait until a person merges or closes it.\n",
            id="open",
        ),
        pytest.param(
            [], "", True, 0, "https://github.com/owner/name/pull/9\n", id="none"
        ),
        pytest.param(
            FORK, "", True, 0, "https://github.com/owner/name/pull/9\n", id="fork"
        ),
        pytest.param([], REFUSAL, True, 1, REFUSAL, id="refused"),
    ],
)
def test_the_publish_step_gives_the_result_of_the_table(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
    pulls: list[Pull],
    refusal: str,
    pushed: bool,
    code: int,
    said: str,
) -> None:
    root, work, remote = ready_to_publish(tmp_path, monkeypatch, pulls, refusal)
    branch = official_skills.PINS_BRANCH
    before = git(remote, "rev-parse", branch)

    assert official_skills.publish(root, work, "owner/name") == code

    assert said in capfd.readouterr().out
    assert (git(remote, "rev-parse", branch) != before) is pushed
    asked = (tmp_path / "asked.txt").read_text()
    assert asked.splitlines()[0] == LISTING
    assert ("pr create" in asked) is pushed
    assert "merge" not in asked
    if pushed:
        assert git(remote, "show", f"{branch}:{COPY}/guide.md") == "new"
        assert git(remote, "rev-parse", f"{branch}~1") == git(
            root, "rev-parse", "left~1"
        )
        assert git(remote, "log", "-1", "--format=%an %s", branch) == (
            f"github-actions[bot] {official_skills.PINS_TITLE}"
        )
        assert (
            f"pr create --repo owner/name --base develop --head {branch} "
            f"--title {official_skills.PINS_TITLE} --body-file" in asked
        )


def test_forks_cannot_hide_or_fake_the_own_pull_request(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capfd: pytest.CaptureFixture[str]
) -> None:
    forks = [pull(number, "stranger/name") for number in range(100, 230)]
    root, work, remote = ready_to_publish(tmp_path, monkeypatch, [*forks, *OWN])
    before = git(remote, "rev-parse", official_skills.PINS_BRANCH)

    assert official_skills.publish(root, work, "owner/name") == 0

    assert "https://github.com/owner/name/pull/7 is open" in capfd.readouterr().out
    assert git(remote, "rev-parse", official_skills.PINS_BRANCH) == before
    assert (tmp_path / "asked.txt").read_text() == f"{LISTING}\n"


def test_a_refused_pull_request_prints_what_a_person_can_do(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, capfd: pytest.CaptureFixture[str]
) -> None:
    root, work, _ = ready_to_publish(tmp_path, monkeypatch, [], REFUSAL)
    assert official_skills.publish(root, work, "owner/name") == 1
    assert capfd.readouterr().out.endswith(
        f"GitHub did not open the pull request: {REFUSAL}\n"
        "The branch pins/official-copies is pushed. If GitHub does not permit Actions to create "
        'pull requests, turn on "Allow GitHub Actions to create and approve pull requests" in '
        "Settings > Actions > General, then run this workflow again.\n"
        "Or open it by hand at "
        "https://github.com/owner/name/compare/develop...pins/official-copies?expand=1 "
        "with this text:\n\n"
        + official_skills.pins_body(".: python3 official_skills.py\n")
        + "\n"
    )


def stage(root: Path, mode: str, name: str, text: str = "new\n") -> None:
    """One entry of the index, of any mode; a submodule entry names a commit."""
    (root / "blob.txt").write_text(text)
    blob = git(root, "hash-object", "-w", "blob.txt")
    value = TARGET if mode == "160000" else blob
    git(root, "update-index", "--add", "--cacheinfo", f"{mode},{value},{name}")


HOOK = ".hooks/guard.py"
CHANGES = [
    pytest.param("160000", SKILL, True, id="submodule"),
    pytest.param("160000", f"{COPY}/guide.md", False, id="submodule-in-a-copy"),
    pytest.param("160000", "other", False, id="submodule-elsewhere"),
    pytest.param("100644", SKILL, False, id="file-as-submodule"),
    pytest.param("100644", f"{COPY}/guide.md", True, id="file"),
    pytest.param("100644", ".agents/skills/backend/SKILL.md", False, id="skill-file"),
    pytest.param("000000", SKILL, False, id="deleted-submodule"),
    pytest.param("000000", f"{COPY}/guide.md", True, id="deleted-file"),
    pytest.param("000000", HOOK, False, id="deleted-hook"),
    pytest.param("100755", f"{COPY}/run.sh", False, id="executable"),
    pytest.param("120000", f"{COPY}/link.md", False, id="symlink"),
    pytest.param("120000", SKILL, False, id="symlink-as-submodule"),
    pytest.param("rename", HOOK, False, id="rename-out-of-the-hooks"),
]


@pytest.mark.parametrize(("mode", "name", "pushed"), CHANGES)
def test_a_change_outside_the_table_is_refused(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
    mode: str,
    name: str,
    pushed: bool,
) -> None:
    root, work, remote = ready_to_publish(tmp_path, monkeypatch, [])
    long = "".join(f"line {number}\n" for number in range(40))
    if mode in {"000000", "rename"}:
        stage(root, "160000" if name == SKILL else "100644", name, long)
        git(root, "commit", "-qm", "the path is there")
    if mode == "rename":
        stage(root, "100644", f"{COPY}/moved.md", long)
    if mode in {"000000", "rename"}:
        git(root, "update-index", "--force-remove", name)
    else:
        stage(root, mode, name)
    patch = git(root, "diff", "--cached", "--binary", "--find-renames")
    assert ("rename from" in patch) is (mode == "rename")
    (work / "pins.patch").write_text(patch + "\n")
    git(root, "reset", "-q")
    before = git(remote, "rev-parse", official_skills.PINS_BRANCH)

    assert official_skills.publish(root, work, "owner/name") == (0 if pushed else 1)

    shown = "000000" if mode == "rename" else mode
    refused = (
        "Refused: the patch holds a change that is not a pin move or a plain file of "
        f"an official copy: {name} (mode {shown})\n"
    )
    said = "https://github.com/owner/name/pull/9\n" if pushed else refused
    assert capfd.readouterr().out == said
    moved = git(remote, "rev-parse", official_skills.PINS_BRANCH) != before
    assert moved is pushed
    assert ("pr create" in (tmp_path / "asked.txt").read_text()) is pushed


@pytest.mark.parametrize("name", ["steps.txt", "left.txt"])
def test_text_that_ends_its_code_block_is_refused(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
    name: str,
) -> None:
    root, work, remote = ready_to_publish(tmp_path, monkeypatch, [])
    before = git(remote, "rev-parse", official_skills.PINS_BRANCH)
    (work / name).write_text(".: python3 official_skills.py\n```\n# Title\n")
    assert official_skills.publish(root, work, "owner/name") == 1
    assert capfd.readouterr().out == (
        "Refused: the text for the pull request has three backticks, "
        "which can end its code block.\n"
    )
    assert git(remote, "rev-parse", official_skills.PINS_BRANCH) == before
    assert "pr create" not in (tmp_path / "asked.txt").read_text()


def test_the_pull_request_text_passes_the_text_rules() -> None:
    body = official_skills.pins_body(".: python3 official_skills.py\n")
    assert body_problem(body) is None
    assert (
        "If GitHub holds the checks, select **Approve workflows to run** in the merge box."
        in body
    )
    assert "If the check asks for a plan, add one to this branch." in body
    assert ".: python3 official_skills.py" in body


def test_the_two_jobs_have_only_the_permissions_they_need() -> None:
    text = (SOURCE / ".github/workflows/tool-pins.yml").read_text()
    workflow = yaml.safe_load(text)
    move, publish = (
        workflow["jobs"][name] for name in ("official-copies", "official-copies-pr")
    )
    assert workflow["permissions"] == {}
    assert move["permissions"] == {"contents": "read"}
    assert publish["permissions"] == {"contents": "write", "pull-requests": "write"}
    assert move["if"] == "github.repository == 'sgaabdu4/hard-eng'"
    assert publish["needs"] == "official-copies"
    assert publish["if"] == "needs.official-copies.outputs.moved == 'true'"
    for job in (move, publish):
        checkout = job["steps"][0]["with"]
        assert checkout == {"ref": "develop", "persist-credentials": False}
    assert "secrets." not in text
    assert "merge" not in text
    assert dependency_bump.GATE_SECONDS <= move["timeout-minutes"] * 60


def test_two_due_copies_list_each_command_that_ran(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = copy_project(tmp_path, monkeypatch, "ahead")
    second = f"{Path(COPY).parent}/vendor-z"
    add_copy(root, second, "example/x")
    commit(root, "a second copy of the same repository")
    work = tmp_path / "work"
    work.mkdir()

    assert official_skills.move_due(root, work) == 0

    pin = ".: python3 .hooks/source_pins.py pin"
    assert (work / "steps.txt").read_text() == (
        f"{pin} {COPY}/SOURCE.json {TARGET}\n"
        ".: python3 official_skills.py\n"
        f"{pin} {second}/SOURCE.json {TARGET}\n"
        ".: python3 official_skills.py\n"
    )
