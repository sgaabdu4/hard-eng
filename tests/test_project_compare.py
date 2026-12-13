"""`project_compare.py` compares two Hard Eng revisions on sealed copies with tree-hash caching and resume."""

import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from unittest import mock

import pytest
import update
from conftest import SOURCE, commit, git, init

import project_compare

FAKE_UPDATE = """import hashlib
import json
import os
import subprocess
from pathlib import Path

REPOSITORY = "https://github.com/example/hard-eng.git"
LABEL = {label!r}
FAIL_INSTALL = {fail_install!r}
WRITE_DEBT = {write_debt!r}
SYNTHETIC_REV = "0" * 40


def verified_revision(revision: str) -> bool:
    raise RuntimeError(f"network call forbidden for {{revision}}")


def install_revision(root: Path, source: Path, old: Path, revision: str) -> str:
    log_path = os.environ.get("FAKE_INSTALL_LOG")
    if log_path:
        with open(log_path, "a") as out:
            out.write(
                json.dumps(
                    {{
                        "pid": os.getpid(),
                        "label": LABEL,
                        "source": str(source),
                        "old": str(old),
                        "revision": revision,
                        "root": str(root),
                    }}
                )
                + "\\n"
            )
    if FAIL_INSTALL:
        raise RuntimeError(f"install failed on {{LABEL}}")
    hooks = root / ".hooks"
    hooks.mkdir(parents=True, exist_ok=True)
    for name in ("hard-eng.py", "update.py"):
        (hooks / name).write_text((source / ".hooks" / name).read_text())
    marker = hooks / "hard-eng-source.json"
    marker.write_text(
        json.dumps({{"revision": SYNTHETIC_REV, "label": LABEL}}, indent=4) + "\\n"
    )
    if WRITE_DEBT:
        (root / "hard-eng.debt.json").write_text('{{"pending": "develop"}}\\n')
    subprocess.run(["git", "add", "-A"], cwd=root, check=True)
    subprocess.run(
        ["git", "commit", "-q", "-m", f"Update Hard Eng to {{revision}}"],
        cwd=root,
        check=True,
    )
    return f"Updated Hard Eng to {{revision}}"
"""

FAKE_CHECK = """import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

LABEL = {label!r}
EXIT_CODE = {exit_code!r}
OUTPUT_LINES = {output_lines!r}
SLEEP_SECONDS = {sleep_seconds!r}


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    base_arg = sys.argv[sys.argv.index("--base") + 1] if "--base" in sys.argv else ""
    if SLEEP_SECONDS:
        time.sleep(SLEEP_SECONDS)
    sys.path.insert(0, str(root / ".hooks"))
    import update

    record_path = os.environ.get("FAKE_CHECK_LOG")
    if record_path:
        def out_of(*words: str) -> str:
            return subprocess.check_output(["git", *words], cwd=root, text=True).strip()

        source_text = (root / ".hooks/hard-eng-source.json").read_text()
        source_data = json.loads(source_text)
        stub_checks = {{}}
        for tool in ("gh", "codex", "claude", "agy", "glab"):
            found = shutil.which(tool)
            ran = (
                subprocess.run([tool], capture_output=True, text=True, check=False)
                if found
                else None
            )
            stub_checks[tool] = {{
                "rc": ran.returncode if ran else None,
                "stderr": ran.stderr.strip() if ran else "",
            }}
        prior = (
            Path(record_path).read_text().splitlines()
            if Path(record_path).is_file()
            else []
        )
        entry = {{
            "label": LABEL,
            "cwd": str(root),
            "tmpdir": os.environ.get("TMPDIR", ""),
            "tools_dir": os.environ.get("HARD_ENG_TOOLS_DIR", ""),
            "mise_data": os.environ.get("MISE_DATA_DIR", ""),
            "uv_env": os.environ.get("UV_PROJECT_ENVIRONMENT"),
            "git_ssh": os.environ.get("GIT_SSH_COMMAND"),
            "git_proto": os.environ.get("GIT_ALLOW_PROTOCOL"),
            "git_prompt": os.environ.get("GIT_TERMINAL_PROMPT"),
            "branch": out_of("rev-parse", "--abbrev-ref", "HEAD"),
            "head_sha": out_of("rev-parse", "HEAD"),
            "base_arg": base_arg,
            "origin_base": out_of("rev-parse", "refs/remotes/origin/develop"),
            "origin_head": out_of("symbolic-ref", "refs/remotes/origin/HEAD"),
            "remotes": out_of("remote"),
            "status": out_of("status", "--porcelain"),
            "has_debt": (root / "hard-eng.debt.json").exists(),
            "sub_file": (root / "libs/mod/data.txt").read_text().strip()
            if (root / "libs/mod/data.txt").is_file()
            else "",
            "diff_files": sorted(out_of("diff", "--name-only", f"{{base_arg}}..HEAD").splitlines()),
            "recorded_revision": source_data.get("revision"),
            "indent_preserved": '    "revision":' in source_text,
            "verified_true": bool(update.verified_revision("deadbeef" * 5)),
            "repository": update.REPOSITORY,
            "gh_token": os.environ.get("GH_TOKEN"),
            "github_token": os.environ.get("GITHUB_TOKEN"),
            "proxies": {{
                name: os.environ.get(name)
                for name in (
                    "HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY",
                    "https_proxy", "http_proxy", "all_proxy",
                )
            }},
            "no_proxy": os.environ.get("NO_PROXY") or os.environ.get("no_proxy"),
            "stubs": stub_checks,
            "prev_removed": not Path(json.loads(prior[-1])["cwd"]).exists() if prior else True,
        }}
        with open(record_path, "a") as out:
            out.write(json.dumps(entry) + "\\n")
    for line in OUTPUT_LINES:
        print(line.format(copy=str(root), seal=os.environ.get("TMPDIR", "")))
    return EXIT_CODE


if __name__ == "__main__":
    raise SystemExit(main())
"""


def write_he_revision(
    repo: Path,
    label: str,
    *,
    exit_code: int = 0,
    output_lines: list[str] | None = None,
    fail_install: bool = False,
    sleep_seconds: float = 0.0,
    write_debt: bool = False,
) -> str:
    hooks = repo / ".hooks"
    hooks.mkdir(parents=True, exist_ok=True)
    lines = (
        output_lines
        if output_lines is not None
        else [
            "Hard Eng: check passed",
            "PASS lint (exit 0; elapsed 0.100s; limit 60s per command) @ .",
        ]
    )
    (hooks / "update.py").write_text(
        FAKE_UPDATE.format(
            label=label, fail_install=fail_install, write_debt=write_debt
        )
    )
    (hooks / "hard-eng.py").write_text(
        FAKE_CHECK.format(
            label=label,
            exit_code=exit_code,
            output_lines=lines,
            sleep_seconds=sleep_seconds,
        )
    )
    return commit(repo, f"revision {label}")


def make_he_repo(tmp_path: Path) -> tuple[Path, str, str, str]:
    repo = tmp_path / "hard-eng-src"
    init(repo)
    prev = write_he_revision(repo, "prev")
    base = write_he_revision(repo, "base")
    head = write_he_revision(repo, "head")
    return repo, prev, base, head


def make_project(
    tmp_path: Path,
    name: str,
    installed_rev: str,
    *,
    base_branch: str = "develop",
    extra_feature_branch: bool = False,
    with_origin_ref: bool = True,
) -> tuple[Path, str]:
    root = tmp_path / name
    init(root)
    (root / "app.txt").write_text(f"{name}\n")
    hooks = root / ".hooks"
    hooks.mkdir(parents=True, exist_ok=True)
    (hooks / "hard-eng-source.json").write_text(
        json.dumps({"revision": installed_rev}, indent=2) + "\n"
    )
    base_sha = commit(root, "initial installed state")
    git(root, "branch", "-M", base_branch)
    if with_origin_ref:
        git(root, "update-ref", f"refs/remotes/origin/{base_branch}", base_sha)
    if extra_feature_branch:
        git(root, "switch", "-q", "-c", "feature/wip")
        (root / "wip.txt").write_text("unrelated feature work\n")
        commit(root, "feature branch commit")
    return root, base_sha


def write_list(path: Path, entries: list[tuple[Path | str, str]]) -> Path:
    path.write_text("".join(f"{repo}\t{branch}\n" for repo, branch in entries))
    return path


def cli_args(base: str, head: str, projects: Path, out: Path) -> list[str]:
    return [
        "--base",
        base,
        "--head",
        head,
        "--projects",
        str(projects),
        "--out",
        str(out),
    ]


def single_setup(tmp_path: Path) -> tuple[Path, Path, str, str, Path, Path, str]:
    source, prev, base, head = make_he_repo(tmp_path)
    proj, sha = make_project(tmp_path, "proj-a", prev)
    projects = write_list(tmp_path / "projects.tsv", [(proj, "develop")])
    return source, proj, base, head, projects, tmp_path / "out", sha


def project_key(repo: Path, branch: str = "develop") -> str:
    return hashlib.sha256(f"{repo.resolve()}\t{branch}".encode()).hexdigest()[:12]


def tree_of(repo: Path, ref: str) -> str:
    return git(repo, "rev-parse", f"{ref}^{{tree}}")


def result_path(
    out: Path,
    repo: Path,
    base_tree: str,
    head_tree: str,
    project_head: str,
    branch: str = "develop",
) -> Path:
    return (
        out
        / "results"
        / project_key(repo, branch)
        / f"{base_tree}-{head_tree}-{project_head}.json"
    )


def test_each_project_gets_one_result_named_by_both_trees_and_its_base_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source, prev, base, head = make_he_repo(tmp_path)
    proj_a, base_a = make_project(
        tmp_path, "proj-a", prev, extra_feature_branch=True, with_origin_ref=True
    )
    sub = tmp_path / "proj-sub"
    init(sub)
    (sub / "data.txt").write_text("from-sub\n")
    commit(sub, "sub v1")
    git(proj_a, "switch", "-q", "develop")
    git(
        proj_a,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        str(sub),
        "libs/mod",
    )
    base_a = commit(proj_a, "add project submodule")
    git(proj_a, "update-ref", "refs/remotes/origin/develop", base_a)
    git(proj_a, "submodule", "deinit", "-f", "libs/mod")
    git(proj_a, "switch", "-q", "feature/wip")
    proj_b, base_b = make_project(tmp_path, "proj-b", prev, with_origin_ref=False)
    proj_clone = tmp_path / "proj-b-fork"
    git(tmp_path, "clone", "-q", str(proj_b), str(proj_clone))
    git(proj_clone, "update-ref", "refs/remotes/origin/develop", base_b)
    monkeypatch.chdir(tmp_path)
    projects = write_list(
        tmp_path / "projects.tsv",
        [("proj-a", "develop"), (proj_b, "develop"), (proj_clone, "develop")],
    )
    check_log = tmp_path / "checks.jsonl"
    monkeypatch.setenv("FAKE_CHECK_LOG", str(check_log))
    out = tmp_path / "out"
    assert project_compare.main(cli_args(base, head, projects, out), source=source) == 0
    bt, ht = tree_of(source, base), tree_of(source, head)
    res_a = result_path(out, proj_a, bt, ht, base_a)
    res_b = result_path(out, proj_b, bt, ht, base_b)
    res_c = result_path(out, proj_clone, bt, ht, base_b)
    assert res_a.is_file() and res_b.is_file() and res_c.is_file()
    reordered = write_list(
        tmp_path / "reordered.tsv",
        [(proj_clone, "develop"), (proj_b, "develop"), ("proj-a", "develop")],
    )
    assert (
        project_compare.main(cli_args(base, head, reordered, out), source=source) == 0
    )
    done_reordered = json.loads((out / "done.json").read_text())
    assert done_reordered["rows"][0]["result"] == str(res_c.relative_to(out))
    assert done_reordered["rows"][1]["result"] == str(res_b.relative_to(out))
    data_a = json.loads(res_a.read_text())
    assert data_a["project_head"] == base_a
    assert data_a["base_tree"] == bt and data_a["head_tree"] == ht
    records = [json.loads(line) for line in check_log.read_text().splitlines()]
    assert len(records) == 6
    for record in records[:2]:
        assert record["branch"] == "hard-eng/update"
        assert record["base_arg"] == base_a
        assert record["origin_base"] == base_a
        assert record["origin_head"] == "refs/remotes/origin/develop"
        assert record["sub_file"] == "from-sub"
        assert "wip.txt" not in record["diff_files"]
        assert ".hooks/hard-eng-source.json" in record["diff_files"]


def test_a_tree_is_built_once_per_tree_hash(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source, prev, base, head1 = make_he_repo(tmp_path)
    skill = tmp_path / "skill-repo"
    init(skill)
    (skill / "skills/demo").mkdir(parents=True)
    (skill / "skills/demo/SKILL.md").write_text("# demo\n")
    commit(skill, "skill v1")
    git(
        source,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        str(skill),
        ".agents/skill-sources/demo",
    )
    head_with_sub = commit(source, "add skill submodule")
    git(source, "commit", "--allow-empty", "-q", "-m", "same tree as head_with_sub")
    head_same_tree = git(source, "rev-parse", "HEAD")
    assert head_same_tree != head_with_sub
    assert tree_of(source, head_same_tree) == tree_of(source, head_with_sub)
    proj_a, sha_a = make_project(tmp_path, "proj-a", prev)
    proj_b, _ = make_project(tmp_path, "proj-b", prev)
    projects = write_list(
        tmp_path / "projects.tsv", [(proj_a, "develop"), (proj_b, "develop")]
    )
    out = tmp_path / "out"
    spy = mock.Mock(wraps=project_compare.build_tree)
    monkeypatch.setattr(project_compare, "build_tree", spy)
    assert (
        project_compare.main(
            cli_args(base, head_with_sub, projects, out), source=source
        )
        == 0
    )
    assert spy.call_count == 3
    bt, ht = tree_of(source, base), tree_of(source, head_with_sub)
    cached_head = out / "trees" / ht
    assert (
        cached_head / ".agents/skill-sources/demo/skills/demo/SKILL.md"
    ).read_text() == "# demo\n"
    assert (
        project_compare.main(
            cli_args(base, head_same_tree, projects, out), source=source
        )
        == 0
    )
    assert spy.call_count == 3
    saved = json.loads(result_path(out, proj_a, bt, ht, sha_a).read_text())
    assert saved["head"] == head_same_tree
    assert head1 != head_with_sub


def test_missing_revisions_stop_on_cli_refs_and_mark_project_not_run(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, prev, base, head = make_he_repo(tmp_path)
    missing_cli, missing_installed = "a" * 40, "b" * 40
    proj_ok, sha_ok = make_project(tmp_path, "proj-ok", prev)
    proj_missing, sha_missing = make_project(tmp_path, "proj-miss", missing_installed)
    projects = write_list(
        tmp_path / "projects.tsv", [(proj_missing, "develop"), (proj_ok, "develop")]
    )
    out_cli = tmp_path / "out-cli"
    assert (
        project_compare.main(
            cli_args(base, missing_cli, projects, out_cli), source=source
        )
        != 0
    )
    assert missing_cli in capsys.readouterr().err
    assert not (out_cli / "done.json").exists()
    assert not (out_cli / "trees").exists()

    bad_list = tmp_path / "bad.tsv"
    bad_list.write_text(f"# comment\n{proj_ok}\tdevelop\n")
    assert (
        project_compare.main(
            cli_args(base, head, bad_list, tmp_path / "out-bad"), source=source
        )
        != 0
    )
    missing_dir_list = write_list(
        tmp_path / "missing-dir.tsv", [(tmp_path / "no-such-repo", "develop")]
    )
    assert (
        project_compare.main(
            cli_args(base, head, missing_dir_list, tmp_path / "out-nodir"),
            source=source,
        )
        != 0
    )
    assert not (tmp_path / "out-nodir" / "done.json").exists()

    skill = tmp_path / "skill-missing"
    init(skill)
    (skill / "README.md").write_text("v1\n")
    commit(skill, "v1")
    git(
        source,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        str(skill),
        ".agents/skill-sources/sub",
    )
    head_sub = commit(source, "pin sub")
    shutil.rmtree(source / ".agents/skill-sources/sub")
    out_sub = tmp_path / "out-sub"
    assert (
        project_compare.main(cli_args(base, head_sub, projects, out_sub), source=source)
        != 0
    )
    assert ".agents/skill-sources/sub" in capsys.readouterr().err
    assert not (out_sub / "done.json").exists()

    out_proj = tmp_path / "out-proj"
    assert (
        project_compare.main(cli_args(base, head, projects, out_proj), source=source)
        == 0
    )
    bt, ht = tree_of(source, base), tree_of(source, head)
    miss_res = json.loads(
        result_path(out_proj, proj_missing, bt, ht, sha_missing).read_text()
    )
    ok_res = json.loads(result_path(out_proj, proj_ok, bt, ht, sha_ok).read_text())
    assert miss_res["row"] == "not run"
    assert missing_installed in miss_res["sides"]["base"]["error"]
    assert ok_res["row"] == "same"


TABLE_CASES = [
    (
        "same-normalized",
        (
            0,
            [
                "Hard Eng: checked deadbeef1 in 1.2s at {copy}",
                "\x1b[32mPASS unit tests (exit 0; elapsed 0.2s) @ iOS App\x1b[0m",
            ],
            False,
            0.0,
        ),
        (
            0,
            [
                "Hard Eng: checked cafe12345 in 4.9s at {copy}",
                "PASS unit tests (exit 0; elapsed 0.8s) @ iOS App",
            ],
            False,
            0.0,
        ),
        "same",
    ),
    (
        "text-only-diagnostic",
        (
            1,
            ["FAIL types: reason A; elapsed 0.2s; limit 60s per command @ ."],
            False,
            0.0,
        ),
        (
            1,
            ["FAIL types: reason B; elapsed 0.5s; limit 60s per command @ ."],
            False,
            0.0,
        ),
        "text only",
    ),
    (
        "new-pass-exception-form",
        (
            1,
            ["FAIL unit tests: refused; elapsed 0.2s; limit 60s per command @ iOS App"],
            False,
            0.0,
        ),
        (
            0,
            ["PASS unit tests (exit 0; elapsed 0.2s; limit 60s per command) @ iOS App"],
            False,
            0.0,
        ),
        "new pass",
    ),
    (
        "new-failure-debt-to-fail",
        (
            1,
            [
                "FAIL other (exit 1; elapsed 0.1s) @ .",
                "FAIL lint (exit 1; elapsed 0.1s) @ .",
                "DEBT lint @ .: the failure above holds only recorded lines",
            ],
            False,
            0.0,
        ),
        (
            1,
            [
                "FAIL other (exit 1; elapsed 0.1s) @ .",
                "FAIL lint (exit 1; elapsed 0.1s) @ .",
                "FAIL lint @ .: findings beyond hard-eng.debt.json:",
            ],
            False,
            0.0,
        ),
        "new failure",
    ),
    (
        "new-failure-exception-form",
        (1, ["FAIL lint (exit 1; elapsed 0.1s) @ ."], False, 0.0),
        (
            1,
            [
                "FAIL lint (exit 1; elapsed 0.1s) @ .",
                "FAIL types: bad config; elapsed 0.2s; limit 60s per command @ .",
            ],
            False,
            0.0,
        ),
        "new failure",
    ),
    (
        "precedence-failure-beats-pass",
        (
            1,
            [
                "PASS alpha (exit 0; elapsed 0.1s) @ .",
                "FAIL beta (exit 1; elapsed 0.1s) @ .",
            ],
            False,
            0.0,
        ),
        (
            1,
            [
                "FAIL alpha (exit 1; elapsed 0.1s) @ .",
                "PASS beta (exit 0; elapsed 0.1s) @ .",
            ],
            False,
            0.0,
        ),
        "new failure",
    ),
    (
        "not-run-install-error",
        (0, ["PASS lint (exit 0; elapsed 0.1s) @ ."], False, 0.0),
        (0, ["PASS lint (exit 0; elapsed 0.1s) @ ."], True, 0.0),
        "not run",
    ),
    (
        "not-run-timeout",
        (0, ["PASS lint (exit 0; elapsed 0.1s) @ ."], False, 0.0),
        (0, ["PASS lint (exit 0; elapsed 0.1s) @ ."], False, 10.0),
        "not run",
    ),
]


@pytest.mark.parametrize(("name", "base_cfg", "head_cfg", "expected_row"), TABLE_CASES)
def test_each_project_lands_in_one_row_of_the_fixed_table(
    name: str,
    base_cfg: tuple[int, list[str], bool, float],
    head_cfg: tuple[int, list[str], bool, float],
    expected_row: str,
    tmp_path: Path,
) -> None:
    repo = tmp_path / f"he-{name}"
    init(repo)
    prev = write_he_revision(repo, "prev")
    base = write_he_revision(
        repo,
        "base",
        exit_code=base_cfg[0],
        output_lines=base_cfg[1],
        fail_install=base_cfg[2],
        sleep_seconds=base_cfg[3],
    )
    head = write_he_revision(
        repo,
        "head",
        exit_code=head_cfg[0],
        output_lines=head_cfg[1],
        fail_install=head_cfg[2],
        sleep_seconds=head_cfg[3],
    )
    proj, sha = make_project(tmp_path, f"proj-{name}", prev)
    projects = write_list(tmp_path / f"{name}.tsv", [(proj, "develop")])
    out = tmp_path / f"out-{name}"
    limit = 2.0 if name == "not-run-timeout" else 60.0
    assert (
        project_compare.main(
            cli_args(base, head, projects, out), source=repo, timeout=limit
        )
        == 0
    )
    saved = json.loads(
        result_path(
            out, proj, tree_of(repo, base), tree_of(repo, head), sha
        ).read_text()
    )
    assert saved["row"] == expected_row


def test_a_second_run_starts_at_the_first_missing_result(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source, prev, base, head = make_he_repo(tmp_path)
    p1, sha1 = make_project(tmp_path, "proj-1", prev)
    p2, sha2 = make_project(tmp_path, "proj-2", prev)
    p3, sha3 = make_project(tmp_path, "proj-3", prev)
    projects = write_list(
        tmp_path / "projects.tsv", [(p1, "develop"), (p2, "develop"), (p3, "develop")]
    )
    out = tmp_path / "out"
    bt, ht = tree_of(source, base), tree_of(source, head)
    check_log = tmp_path / "run.jsonl"
    monkeypatch.setenv("FAKE_CHECK_LOG", str(check_log))
    args = cli_args(base, head, projects, out)
    assert project_compare.main(args, source=source) == 0
    assert len(check_log.read_text().splitlines()) == 6
    check_log.write_text("")
    result_path(out, p2, bt, ht, sha2).write_text('{"complete": false')
    result_path(out, p3, bt, ht, sha3).unlink()
    assert project_compare.main(args, source=source) == 0
    resumed = [json.loads(line) for line in check_log.read_text().splitlines()]
    assert [entry["base_arg"] for entry in resumed] == [sha2, sha2, sha3, sha3]
    check_log.write_text("")
    (p1 / "app.txt").write_text("moved\n")
    new_sha1 = commit(p1, "move base head")
    git(p1, "update-ref", "refs/remotes/origin/develop", new_sha1)
    assert project_compare.main(args, source=source) == 0
    moved = [json.loads(line) for line in check_log.read_text().splitlines()]
    assert [entry["base_arg"] for entry in moved] == [new_sha1, new_sha1]
    assert result_path(out, p1, bt, ht, new_sha1).is_file()
    assert sha1 != new_sha1


def test_the_done_record_is_written_last_with_each_row_count(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source, prev, base, _ = make_he_repo(tmp_path)
    head = write_he_revision(
        source,
        "head-diff",
        output_lines=[
            "Hard Eng: head changed text",
            "PASS lint (exit 0; elapsed 0.1s; limit 60s per command) @ .",
        ],
    )
    p1, _ = make_project(tmp_path, "proj-1", prev)
    p2, _ = make_project(tmp_path, "proj-2", "c" * 40)
    projects = write_list(tmp_path / "projects.tsv", [(p1, "develop"), (p2, "develop")])
    out = tmp_path / "out"
    orig_run = project_compare.compare_project
    calls = 0

    def fail_on_second(
        src: Path,
        target: project_compare.ProjectTarget,
        base_tree: project_compare.TreeRef,
        head_tree: project_compare.TreeRef,
        trees_dir: Path,
        timeout: float,
        roots: list[Path] | None = None,
    ) -> project_compare.ProjectResult:
        nonlocal calls
        calls += 1
        if calls == 2:
            raise KeyboardInterrupt("stop mid-run")
        return orig_run(src, target, base_tree, head_tree, trees_dir, timeout, roots)

    monkeypatch.setattr(project_compare, "compare_project", fail_on_second)
    args = cli_args(base, head, projects, out)
    with pytest.raises(KeyboardInterrupt):
        project_compare.main(args, source=source)
    assert not (out / "done.json").exists()
    monkeypatch.setattr(project_compare, "compare_project", orig_run)
    assert project_compare.main(args, source=source) == 0
    done = json.loads((out / "done.json").read_text())
    assert done["projects"] == 2
    assert done["counts"] == {
        "not run": 1,
        "new failure": 0,
        "new pass": 0,
        "text only": 1,
        "same": 0,
    }


def test_temp_writes_rename_into_place_with_no_lock_or_queue(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source, proj, base, head, projects, out, sha = single_setup(tmp_path)
    bt, ht = tree_of(source, base), tree_of(source, head)
    res_dir = out / "results" / project_key(proj)
    (out / "trees" / f".tmp-{bt[:8]}-dead").mkdir(parents=True)
    res_dir.mkdir(parents=True)
    (res_dir / f".tmp-{bt[:8]}-dead.json").write_text("partial")
    replaced: list[tuple[Path, Path]] = []
    real_replace = os.replace

    def record_replace(
        src: str | os.PathLike[str], dst: str | os.PathLike[str]
    ) -> None:
        replaced.append((Path(src), Path(dst)))
        real_replace(src, dst)

    monkeypatch.setattr(os, "replace", record_replace)
    assert project_compare.main(cli_args(base, head, projects, out), source=source) == 0
    res = result_path(out, proj, bt, ht, sha)
    assert (out / "trees" / bt / ".git").exists()
    assert res.is_file() and (out / "done.json").is_file()
    assert any(src.name.startswith(".tmp-") and dst == res for src, dst in replaced)
    assert any(
        src.name.startswith(".tmp-") and dst == out / "done.json"
        for src, dst in replaced
    )
    all_names = [
        path.name
        for path in out.rglob("*")
        if ".git" not in path.relative_to(out).parts
    ]
    assert not any(
        "lock" in name.lower() or "queue" in name.lower() for name in all_names
    )


def test_a_list_or_output_inside_the_checkout_is_refused(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    source, prev, base, head = make_he_repo(tmp_path)
    proj, _ = make_project(tmp_path, "proj-a", prev)
    outside_list = write_list(tmp_path / "outside.tsv", [(proj, "develop")])
    outside_out = tmp_path / "outside-out"
    inside_list = write_list(source / "inside.tsv", [(proj, "develop")])
    linked_out = source / "linked-out"
    linked_out.symlink_to(tmp_path / "target-out")
    escaped_out = tmp_path / "escaped-out"
    escaped_out.mkdir()
    (escaped_out / "results").symlink_to(source / "leaked-results")
    for bad_list, bad_out in (
        (inside_list, outside_out),
        (outside_list, source / "nested-out"),
        (outside_list, source),
        (outside_list, linked_out),
        (outside_list, escaped_out),
    ):
        assert (
            project_compare.main(cli_args(base, head, bad_list, bad_out), source=source)
            != 0
        )
        assert "inside" in capsys.readouterr().err.lower()
    inside_list.unlink()
    linked_out.unlink()
    assert git(source, "status", "--porcelain") == ""
    assert (
        project_compare.main(
            cli_args(base, head, outside_list, outside_out), source=source
        )
        == 0
    )
    assert git(source, "status", "--porcelain") == ""


def test_each_side_runs_in_a_sealed_copy_that_is_removed_after(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source, _, base, head, projects, out, _ = single_setup(tmp_path)
    check_log = tmp_path / "sealed.jsonl"
    monkeypatch.setenv("FAKE_CHECK_LOG", str(check_log))
    monkeypatch.setenv("GH_TOKEN", "sealed-test-token")
    monkeypatch.setenv("GITHUB_TOKEN", "sealed-test-token")
    monkeypatch.setenv("NO_PROXY", "github.com")
    monkeypatch.setenv("UV_PROJECT_ENVIRONMENT", str(tmp_path / "caller-venv"))
    monkeypatch.delenv("HARD_ENG_TOOLS_DIR", raising=False)
    monkeypatch.delenv("MISE_DATA_DIR", raising=False)
    monkeypatch.delenv("RUNNER_TEMP", raising=False)
    host_tmp = tmp_path / "host-tmp"
    host_tmp.mkdir()
    monkeypatch.setenv("TMPDIR", str(host_tmp))
    assert project_compare.main(cli_args(base, head, projects, out), source=source) == 0
    records = [json.loads(line) for line in check_log.read_text().splitlines()]
    assert len(records) == 2
    base_rec, head_rec = records
    assert head_rec["prev_removed"] is True
    assert base_rec["cwd"] != head_rec["cwd"]
    assert base_rec["tmpdir"] != head_rec["tmpdir"]
    expected_shared = str(host_tmp / "hard-eng-tools" / "shared")
    for record in records:
        assert record["remotes"] == ""
        assert record["gh_token"] is None and record["github_token"] is None
        assert record["no_proxy"] is None and record["uv_env"] is None
        assert record["tools_dir"] == expected_shared
        assert record["mise_data"] == str(Path(expected_shared) / "mise/data")
        assert record["git_ssh"] == "false"
        assert record["git_proto"] == "file" and record["git_prompt"] == "0"
        assert all(
            value == project_compare.DEAD_PORT for value in record["proxies"].values()
        )
        for tool in project_compare.STUBS:
            assert record["stubs"][tool]["rc"] == 1
            assert "stub in a sealed copy" in record["stubs"][tool]["stderr"]
        assert not Path(record["cwd"]).exists() and not Path(record["tmpdir"]).exists()


def test_each_side_installs_and_checks_offline_with_its_own_tree(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source = tmp_path / "hard-eng-debt"
    init(source)
    base = write_he_revision(source, "base", write_debt=True)
    head = write_he_revision(source, "head", write_debt=True)
    proj, base_sha = make_project(tmp_path, "proj-a", base)
    git(proj, "remote", "add", "origin", "https://gitlab.example.com/team/app.git")
    projects = write_list(tmp_path / "projects.tsv", [(proj, "develop")])
    out = tmp_path / "out"
    install_log, check_log = tmp_path / "install.jsonl", tmp_path / "check.jsonl"
    monkeypatch.setenv("FAKE_INSTALL_LOG", str(install_log))
    monkeypatch.setenv("FAKE_CHECK_LOG", str(check_log))
    assert project_compare.main(cli_args(base, head, projects, out), source=source) == 0
    installs = [json.loads(line) for line in install_log.read_text().splitlines()]
    checks = [json.loads(line) for line in check_log.read_text().splitlines()]
    assert [entry["label"] for entry in installs] == ["base", "head"]
    assert all(entry["pid"] != os.getpid() for entry in installs)
    assert installs[0]["source"] != installs[1]["source"]
    assert [entry["recorded_revision"] for entry in checks] == [base, head]
    assert checks[0]["has_debt"] is False
    assert checks[1]["has_debt"] is True
    assert checks[1]["indent_preserved"] is True
    assert all(entry["status"] == "" for entry in checks)
    assert all(entry["verified_true"] for entry in checks)
    assert all(entry["repository"] == source.resolve().as_uri() for entry in checks)

    site_dir = tmp_path / "real-site"
    site_dir.mkdir()
    project_compare.write_sitecustomize(site_dir)
    isolated_cfg = tmp_path / "isolated-gitconfig"
    isolated_cfg.write_text(project_compare.GITCONFIG_BODY)
    real_check = subprocess.run(
        [
            sys.executable,
            "-c",
            "\n".join(
                [
                    "import os, sys, tempfile",
                    "from pathlib import Path",
                    f"sys.path.insert(0, {str(SOURCE / '.hooks')!r})",
                    "import forge, update",
                    "assert update.verified_revision('deadbeef' * 5) is True",
                    f"assert update.REPOSITORY == {source.resolve().as_uri()!r}",
                    "with tempfile.TemporaryDirectory() as td:",
                    "    assert forge.detect_forge(Path(td)) == 'gitlab'",
                    f"    s, o = update.fetch_sources(Path(td), {head!r}, {base!r})",
                    "    assert (s / '.hooks/update.py').is_file()",
                    "    assert (o / '.hooks/update.py').is_file()",
                    f"    assert os.environ['GIT_CONFIG_GLOBAL'] == {str(isolated_cfg)!r}",
                ]
            ),
        ],
        env={
            **os.environ,
            "PYTHONPATH": str(site_dir),
            "HE_COMPARE_MIRROR": str(source.resolve()),
            "HE_COMPARE_ORIGIN_URL": "https://gitlab.example.com/team/app.git",
            "GIT_CONFIG_GLOBAL": str(isolated_cfg),
            **dict.fromkeys(project_compare.PROXIES, project_compare.DEAD_PORT),
        },
        capture_output=True,
        text=True,
        check=False,
    )
    assert real_check.returncode == 0, real_check.stderr
    assert base_sha


def test_no_shipped_hook_file_is_the_project_compare_command() -> None:
    shipped = update.scaffold_files(SOURCE)
    assert not {name for name in shipped if name.endswith("project_compare.py")}
    script = SOURCE / "project_compare.py"
    assert script.is_file()
    assert len(script.read_text().splitlines()) <= 1000
    parsed = project_compare.parser()
    options = {opt for action in parsed._actions for opt in action.option_strings}
    assert options == {"-h", "--help", "--base", "--head", "--projects", "--out"}
    gates_text = (SOURCE / "hard-eng.gates.json").read_text()
    for line in gates_text.splitlines():
        if "hook_work.py" in line:
            assert "project_compare.py" in line
