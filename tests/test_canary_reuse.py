"""`release_canary.py`: a push or a release PR follows the passed new-project jobs of a merged PR."""

import json
import os
import subprocess
from pathlib import Path

import pytest
import yaml

import release_canary

PUSHED = "a" * 40
MERGED_HEAD = "c" * 40


def all_passed() -> list[str]:
    return [
        f"new project ({release_canary.folder(' '.join(target))}, {os_name})\tsuccess"
        for target in release_canary.CI_TARGETS
        for os_name in ("ubuntu-latest", "macos-latest")
    ]


def merged_pr_world(
    monkeypatch: pytest.MonkeyPatch,
    head_rows: list[str],
    pulls: list[str] | None = None,
    head_tree: str = "t1",
    breaks: tuple[str, Exception] | None = None,
) -> None:
    def output(command: list[str]) -> str:
        text = " ".join(command)
        if breaks and breaks[0] in text:
            raise breaks[1]
        if command[0] == "git" and command[1] == "diff":
            return "setup.py"
        if command[0] == "git":
            return "t1"
        if "check-runs" in text:
            return "\n".join(head_rows) if MERGED_HEAD in text else ""
        if text.endswith("/pulls") or "/pulls " in text:
            return "\n".join([MERGED_HEAD] if pulls is None else pulls)
        assert f"git/commits/{MERGED_HEAD}" in text
        return head_tree

    monkeypatch.setattr(release_canary, "output", output)


def test_a_develop_push_reuses_the_new_project_jobs_of_the_merged_pr(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    merged_pr_world(monkeypatch, all_passed())
    assert release_canary.ci_failures(PUSHED) == []
    assert release_canary.push_outputs(["setup.py"], PUSHED) == (
        f"targets=[]\ncovered={MERGED_HEAD}"
    )
    assert release_canary.push_outputs(["README.md"], PUSHED) == "targets=[]"
    workflow = yaml.safe_load(
        (release_canary.SOURCE / ".github/workflows/canary.yml").read_text()
    )
    job = workflow["jobs"]["targets"]
    assert job["permissions"] == {
        "contents": "read",
        "checks": "read",
        "pull-requests": "read",
    }
    assert "covered" in job["outputs"]
    assert "os" in job["outputs"]
    assert release_canary.PUSH_LOOKUP_SECONDS * 2 <= job["timeout-minutes"] * 60
    matrix = workflow["jobs"]["new-project"]["strategy"]["matrix"]
    assert matrix["os"] == "${{ fromJSON(needs.targets.outputs.os) }}"
    assert matrix["exclude"] == [{"os": "macos-latest", "target": "update-python"}]
    summary = workflow["jobs"]["canary"]["steps"][0]["run"]
    assert (
        "passed every new project on these exact files; not repeating them." in summary
    )


@pytest.mark.parametrize(
    "case",
    [
        "no runs at the head",
        "a failed job",
        "other files",
        "no merged pull request",
        "no macOS runs at the head",
        "a failed run beside a passed run of one job",
        "a failed lookup",
        "a failed check-runs lookup",
        "a lookup that timed out",
    ],
)
def test_a_push_runs_the_new_projects_when_the_pr_did_not_prove_them(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str], case: str
) -> None:
    failed = [*all_passed()[1:], all_passed()[0][:-7] + "failure"]
    linux = [row for row in all_passed() if "ubuntu" in row]
    rows = {
        "no runs at the head": [],
        "a failed job": failed,
        "no macOS runs at the head": linux,
        "a failed run beside a passed run of one job": [*all_passed(), failed[-1]],
    }.get(case, all_passed())
    fault = subprocess.CalledProcessError(1, "gh")
    breaks = {
        "a failed lookup": ("/pulls", fault),
        "a failed check-runs lookup": (f"{MERGED_HEAD}/check-runs", fault),
        "a lookup that timed out": (
            f"{PUSHED}/check-runs",
            subprocess.TimeoutExpired("gh", 60),
        ),
    }
    merged_pr_world(
        monkeypatch,
        rows,
        pulls=[] if case == "no merged pull request" else None,
        head_tree="t2" if case == "other files" else "t1",
        breaks=breaks.get(case),
    )
    listed = [release_canary.folder(" ".join(t)) for t in release_canary.CI_TARGETS]
    got = release_canary.push_outputs(["setup.py"], PUSHED)
    seen = capsys.readouterr()
    assert got == "targets=" + json.dumps(listed)
    assert (seen.out, "merged PR failed" in seen.err) == ("", case in breaks)
    if case not in breaks or case == "a failed lookup":
        assert release_canary.ci_failures(PUSHED)


def stalled_lookups(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, limit: str
) -> None:
    """A `gh` that waits past the named time limit; Git answers at once."""
    (tmp_path / "gh").write_text("#!/bin/sh\nexec sleep 2\n")
    (tmp_path / "gh").chmod(0o755)
    monkeypatch.setenv("PATH", f"{tmp_path}:{os.environ['PATH']}")
    run = release_canary.output

    def output(command: list[str]) -> str:
        if command[0] != "git":
            return run(command)
        return "setup.py" if command[1] == "diff" else "t1"

    monkeypatch.setattr(release_canary, "output", output)
    monkeypatch.setattr(release_canary, limit, 0.2)


def test_a_push_runs_the_new_projects_when_a_lookup_stalls(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    stalled_lookups(tmp_path, monkeypatch, "PUSH_LOOKUP_SECONDS")
    listed = [release_canary.folder(" ".join(t)) for t in release_canary.CI_TARGETS]
    got = release_canary.push_outputs(["setup.py"], PUSHED)
    assert got == "targets=" + json.dumps(listed)
    assert "merged PR failed" in capsys.readouterr().err


DEVELOP_TIP, FEATURE_HEAD = "d" * 40, "f" * 40
UNEXPANDED = "new project (${{ matrix.target }}, ${{ matrix.os }})\tskipped"


def release_chain_world(monkeypatch: pytest.MonkeyPatch, case: str) -> list[str]:
    """The real shape of a main push: the release merge, then develop's tip whose canary the feature PR covered, then the feature PR head that ran every new project."""
    trees = {PUSHED: "t1", DEVELOP_TIP: "t1", FEATURE_HEAD: "t1"}
    trees.update(
        {"other files at the feature head": {FEATURE_HEAD: "t2"}}.get(case, {})
    )
    trees.update({"other files at the develop tip": {DEVELOP_TIP: "t2"}}.get(case, {}))
    failed = [*all_passed()[1:], all_passed()[0][:-7] + "failure"]
    runs = {
        PUSHED: [],
        DEVELOP_TIP: [UNEXPANDED, UNEXPANDED],
        FEATURE_HEAD: failed
        if case == "a failed job at the feature head"
        else all_passed(),
    }
    pulls = {PUSHED: [DEVELOP_TIP], DEVELOP_TIP: [FEATURE_HEAD], FEATURE_HEAD: []}
    asked: list[str] = []

    def output(command: list[str]) -> str:
        text = " ".join(command)
        asked.append(text)
        if command[0] == "git":
            return trees[PUSHED]
        sha = text.split("/commits/")[1][:40]
        if (
            case == "a failed lookup at the develop tip"
            and f"{DEVELOP_TIP}/pulls" in text
        ):
            raise subprocess.CalledProcessError(1, "gh")
        if "check-runs" in text:
            return "\n".join(runs[sha])
        if text.endswith("/pulls"):
            return "\n".join(pulls[sha])
        assert "/git/commits/" in text
        return trees[sha]

    monkeypatch.setattr(release_canary, "output", output)
    return asked


@pytest.mark.parametrize(
    "case",
    [
        "a covered develop push",
        "other files at the feature head",
        "other files at the develop tip",
        "a failed job at the feature head",
        "a failed lookup at the develop tip",
    ],
)
def test_a_main_push_follows_a_covered_develop_push_to_the_pr_that_ran_the_new_projects(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str], case: str
) -> None:
    asked = release_chain_world(monkeypatch, case)
    listed = [release_canary.folder(" ".join(t)) for t in release_canary.CI_TARGETS]
    got = release_canary.push_outputs(["setup.py"], PUSHED)
    if case == "a covered develop push":
        assert got == f"targets=[]\ncovered={FEATURE_HEAD}"
        assert len(asked) == 9
        assert release_canary.ci_failures(PUSHED) == []
    else:
        assert got == "targets=" + json.dumps(listed)
        assert release_canary.ci_failures(PUSHED)
    failed_lookup = "merged PR failed" in capsys.readouterr().err
    assert failed_lookup == (case == "a failed lookup at the develop tip")


@pytest.mark.parametrize(
    ("release", "covered", "line"),
    [
        ("true", "", "the next step checks the push run of develop"),
        ("false", "", "No installed file changed; no new project to check."),
        ("false", MERGED_HEAD, "not repeating them."),
    ],
)
def test_the_canary_summary_says_no_installed_file_changed_only_when_none_changed(
    release: str, covered: str, line: str
) -> None:
    workflow = yaml.safe_load(
        (release_canary.SOURCE / ".github/workflows/canary.yml").read_text()
    )
    step = workflow["jobs"]["canary"]["steps"][0]
    assert "github.event.pull_request.head.ref == 'develop'" in step["env"]["RELEASE"]
    done = subprocess.run(
        ["bash", "-e", "-c", step["run"]],
        env={
            "PATH": os.environ["PATH"],
            "RELEASE": release,
            "LISTED": "[]",
            "COVERED": covered,
            "TARGETS": "success",
            "PROJECTS": "skipped",
        },
        capture_output=True,
        text=True,
        check=True,
    )
    printed = done.stdout.splitlines()
    assert len(printed) == 1
    assert line in printed[0]


def test_the_release_gate_ends_before_the_canary_job_limit(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    workflow = yaml.safe_load(
        (release_canary.SOURCE / ".github/workflows/canary.yml").read_text()
    )
    limit = workflow["jobs"]["canary"]["timeout-minutes"] * 60
    assert release_canary.RELEASE_GATE_SECONDS + 120 <= limit
    stalled_lookups(tmp_path, monkeypatch, "RELEASE_GATE_SECONDS")
    assert release_canary.release_pr_gate("b" * 40, PUSHED) == 1
    printed = capsys.readouterr().out
    assert "time limit" in printed
    assert "Rerun this job once the Canary run" in printed


def test_the_release_gate_follows_a_reused_push_to_the_pr_head(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    merged_pr_world(monkeypatch, all_passed())
    assert release_canary.release_pr_gate("b" * 40, PUSHED) == 0
    assert f"PR head {MERGED_HEAD}" in capsys.readouterr().out
    merged_pr_world(monkeypatch, all_passed()[2:])
    assert release_canary.release_pr_gate("b" * 40, PUSHED) == 1
    assert "Rerun this job" in capsys.readouterr().out


def release_gate(monkeypatch: pytest.MonkeyPatch, changed: str, rows: list[str]) -> int:
    def output(command: list[str]) -> str:
        return changed if command[0] == "git" else "\n".join(rows)

    monkeypatch.setattr(release_canary, "output", output)
    return release_canary.release_pr_gate("b" * 40, "a" * 40)


def test_a_release_pr_waits_for_develops_push_run_to_pass(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    passed = all_passed()
    assert release_gate(monkeypatch, "setup.py", passed) == 0
    assert release_gate(monkeypatch, "setup.py", passed[1:] + [passed[0][:-7]]) == 1
    assert "Rerun this job" in capsys.readouterr().out
    assert release_gate(monkeypatch, "setup.py", []) == 1
    assert release_gate(monkeypatch, "README.md", []) == 0


def test_a_release_pr_waits_while_develops_push_run_is_running(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    passed = all_passed()
    replies = [passed[1:] + [passed[0][:-7] + "null"], passed, passed, passed]
    waits: list[float] = []

    def output(command: list[str]) -> str:
        return "setup.py" if command[0] == "git" else "\n".join(replies.pop(0))

    monkeypatch.setattr(release_canary, "output", output)
    monkeypatch.setattr(release_canary.time, "sleep", waits.append)
    assert release_canary.release_pr_gate("b" * 40, "a" * 40) == 0
    assert waits == [30]


def pushed_branches(events: dict[str, object]) -> list[str]:
    """develop and main as a push trigger names them; only a plain branch list with no pattern counts, so no filter can hide a branch."""
    push = events.get("push")
    if not isinstance(push, dict) or set(push) != {"branches"}:
        return []
    names = push["branches"]
    if not isinstance(names, list) or not all(isinstance(n, str) for n in names):
        return []
    if any(set(name) & set("*?+[]!") for name in names):
        return []
    return [b for b in ("develop", "main") if b in names]


@pytest.mark.parametrize(
    ("push", "branches"),
    [
        ({"branches": ["main", "develop"]}, ["develop", "main"]),
        ({"branches": ["develop"]}, ["develop"]),
        (None, []),
        ({"branches-ignore": ["main+"]}, []),
        ({"tags": ["v*"]}, []),
        ({"branches": ["develop", "main"], "paths": ["src/**"]}, []),
        ({"branches": ["**", "!main"]}, []),
        ({"branches": ["develop", "main", "!main"]}, []),
        ({"branches": "develop-main"}, []),
    ],
)
def test_the_push_reader_counts_only_branches_named_in_a_plain_list(
    push: dict[str, list[str] | str] | None, branches: list[str]
) -> None:
    assert pushed_branches({"push": push}) == branches
    assert pushed_branches({"pull_request": None}) == []


def test_each_shipping_check_runs_on_a_push_to_each_branch_that_ship_delivers_to() -> (
    None
):
    """ship delivered reads each shipping check on the merge commit of develop and of main."""
    checks = json.loads((release_canary.SOURCE / "hard-eng.gates.json").read_text())
    pushed: dict[str, set[str]] = {}
    for path in (release_canary.SOURCE / ".github/workflows").glob("*.yml"):
        events = yaml.safe_load(path.read_text())[True]
        if not isinstance(events, dict):
            events = dict.fromkeys([events] if isinstance(events, str) else events)
        branches = pushed_branches(events)
        workflow = yaml.safe_load(path.read_text())
        for job in workflow["jobs"].values():
            pushed.setdefault(job.get("name", ""), set()).update(branches)
    assert {
        name: sorted(pushed.get(name, set()) & {"develop", "main"})
        for name in checks["shipping"]["checks"]
    } == {name: ["develop", "main"] for name in checks["shipping"]["checks"]}


@pytest.mark.parametrize(
    ("ref", "base"),
    [("refs/heads/main", "b" * 40), ("refs/heads/develop", "origin/main")],
)
def test_a_push_lists_the_files_since_the_tip_it_replaced_on_main(
    tmp_path: Path, ref: str, base: str
) -> None:
    """A push to main diffs from the main tip before it, because origin/main is the pushed commit itself."""
    workflow = yaml.safe_load(
        (release_canary.SOURCE / ".github/workflows/canary.yml").read_text()
    )
    step = workflow["jobs"]["targets"]["steps"][1]
    calls = tmp_path / "calls"
    for tool, answer in (("git", "setup.py"), ("python3", "targets=[]")):
        (tmp_path / tool).write_text(
            f'#!/bin/sh\necho "{tool} $*" >> {calls}\necho {answer}\n'
        )
        (tmp_path / tool).chmod(0o755)
    subprocess.run(
        ["bash", "-e", "-c", step["run"]],
        env={
            "PATH": f"{tmp_path}:{os.environ['PATH']}",
            "GITHUB_OUTPUT": str(tmp_path / "output"),
            "GITHUB_SHA": PUSHED,
            "EVENT": "push",
            "BASE": "origin/main",
            "BEFORE": "b" * 40,
            "REF": ref,
        },
        check=True,
    )
    assert f"git diff --name-only {base}...HEAD" in calls.read_text().splitlines()


def _expand_canary_matrix(
    tmp_path: Path, event: str, base_ref: str, head_ref: str, ref: str
) -> list[tuple[str, str]]:
    workflow = yaml.safe_load(
        (release_canary.SOURCE / ".github/workflows/canary.yml").read_text()
    )
    step = workflow["jobs"]["targets"]["steps"][1]
    matrix = workflow["jobs"]["new-project"]["strategy"]["matrix"]
    listed = [release_canary.folder(" ".join(t)) for t in release_canary.CI_TARGETS]
    bin_dir = tmp_path / f"{event}_{base_ref}_{head_ref}_{ref.replace('/', '_')}"
    bin_dir.mkdir(parents=True)
    (bin_dir / "git").write_text("#!/bin/sh\necho setup.py\n")
    (bin_dir / "git").chmod(0o755)
    (bin_dir / "python3").write_text(
        f"#!/bin/sh\nprintf 'targets=%s\\n' '{json.dumps(listed)}'\n"
    )
    (bin_dir / "python3").chmod(0o755)
    output_file = bin_dir / "github_output"
    subprocess.run(
        ["bash", "-e", "-c", step["run"]],
        env={
            "PATH": f"{bin_dir}:{os.environ['PATH']}",
            "GITHUB_OUTPUT": str(output_file),
            "GITHUB_SHA": PUSHED,
            "EVENT": event,
            "BASE": "origin/main",
            "BASE_REF": base_ref,
            "HEAD_REF": head_ref,
            "BEFORE": "b" * 40,
            "REF": ref,
        },
        check=True,
    )
    values = dict(
        line.split("=", 1)
        for line in output_file.read_text().splitlines()
        if "=" in line
    )
    systems = json.loads(values["os"])
    targets = json.loads(values["targets"])
    excluded = {(row["os"], row["target"]) for row in matrix["exclude"]}
    return [
        (os_name, target)
        for os_name in systems
        for target in targets
        if (os_name, target) not in excluded
    ]


def test_pull_requests_run_ubuntu_canary_only_while_develop_push_and_releases_run_all_thirteen(
    tmp_path: Path,
) -> None:
    pr_jobs = _expand_canary_matrix(
        tmp_path, "pull_request", "develop", "feature", "refs/pull/1/merge"
    )
    assert len(pr_jobs) == len(release_canary.CI_TARGETS)
    assert all(os_name == "ubuntu-latest" for os_name, _ in pr_jobs)
    assert not any(os_name == "macos-latest" for os_name, _ in pr_jobs)

    develop_jobs = _expand_canary_matrix(tmp_path, "push", "", "", "refs/heads/develop")
    assert len(develop_jobs) == 13
    assert sum(os_name == "ubuntu-latest" for os_name, _ in develop_jobs) == 7
    assert sum(os_name == "macos-latest" for os_name, _ in develop_jobs) == 6
    assert ("macos-latest", "update-python") not in develop_jobs

    hotfix_release_jobs = _expand_canary_matrix(
        tmp_path, "pull_request", "main", "hotfix/urgent", "refs/pull/2/merge"
    )
    assert hotfix_release_jobs == develop_jobs

    develop_release_jobs = _expand_canary_matrix(
        tmp_path, "pull_request", "main", "develop", "refs/pull/3/merge"
    )
    assert develop_release_jobs == []
