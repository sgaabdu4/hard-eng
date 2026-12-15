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


@pytest.fixture(autouse=True)
def isolate_xdg_cache(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    xdg = tmp_path / "xdg-cache"
    monkeypatch.setenv("XDG_CACHE_HOME", str(xdg))
    return xdg


FAKE_UPDATE = """import json, os, subprocess
from pathlib import Path
REPOSITORY = "https://github.com/example/hard-eng.git"
LABEL, FAIL_INSTALL, WRITE_DEBT = {label!r}, {fail_install!r}, {write_debt!r}
SYNTHETIC_REV = "0" * 40
def verified_revision(revision: str) -> bool:
    raise RuntimeError(f"network call forbidden for {{revision}}")
def install_revision(root: Path, source: Path, old: Path, revision: str) -> str:
    if log_path := os.environ.get("FAKE_INSTALL_LOG"):
        rec = {{"pid": os.getpid(), "label": LABEL, "source": str(source), "old": str(old), "revision": revision, "root": str(root)}}
        with open(log_path, "a") as out: out.write(json.dumps(rec) + "\\n")
    if FAIL_INSTALL: raise RuntimeError(f"install failed on {{LABEL}}")
    hooks = root / ".hooks"
    hooks.mkdir(parents=True, exist_ok=True)
    for name in ("hard-eng.py", "update.py", "tool_setup.py"):
        if (source / ".hooks" / name).is_file():
            (hooks / name).write_text((source / ".hooks" / name).read_text())
    (hooks / "hard-eng-source.json").write_text(json.dumps({{"revision": SYNTHETIC_REV, "label": LABEL}}, indent=4) + "\\n")
    if WRITE_DEBT: (root / "hard-eng.debt.json").write_text('{{"pending": "develop"}}\\n')
    subprocess.run(["git", "add", "-A"], cwd=root, check=True)
    subprocess.run(["git", "commit", "-q", "-m", f"Update Hard Eng to {{revision}}"], cwd=root, check=True)
    return f"Updated Hard Eng to {{revision}}"
"""

FAKE_CHECK = """import hashlib, json, os, shutil, subprocess, sys, time
from pathlib import Path
LABEL, EXIT_CODE, OUTPUT_LINES, SLEEP_SECONDS = {label!r}, {exit_code!r}, {output_lines!r}, {sleep_seconds!r}
def main() -> int:
    root = Path(__file__).resolve().parents[1]
    base_arg = sys.argv[sys.argv.index("--base") + 1] if "--base" in sys.argv else ""
    if SLEEP_SECONDS: time.sleep(SLEEP_SECONDS)
    sys.path.insert(0, str(root / ".hooks"))
    import update
    if record_path := os.environ.get("FAKE_CHECK_LOG"):
        def out_of(*words: str) -> str:
            return subprocess.check_output(["git", *words], cwd=root, text=True).strip()
        source_text = (root / ".hooks/hard-eng-source.json").read_text()
        stubs = {{}}
        for tool in ("gh", "codex", "claude", "agy", "glab"):
            ran = subprocess.run([tool], capture_output=True, text=True, check=False) if shutil.which(tool) else None
            stubs[tool] = {{"rc": ran.returncode if ran else None, "stderr": ran.stderr.strip() if ran else ""}}
        prior = Path(record_path).read_text().splitlines() if Path(record_path).is_file() else []
        tmp = Path(os.environ.get("TMPDIR", ""))
        ch = hashlib.sha256(str(root.resolve()).encode()).hexdigest()[:16]
        sub_url = subprocess.run(["git", "config", "--get", "submodule.libs/mod.url"], cwd=root, capture_output=True, text=True, check=False).stdout.strip()
        read = lambda p: (root / p).read_text().strip() if (root / p).is_file() else ""
        uv_from_mise = False
        if real_hooks := os.environ.get("FAKE_REAL_HOOKS"):
            sys.path.insert(0, real_hooks)
            import tool_setup as _ts
            uv_from_mise = bool(_ts._uv_from_mise())
        entry = {{
            "label": LABEL, "cwd": str(root), "tmpdir": str(tmp),
            "runner_temp": os.environ.get("RUNNER_TEMP"),
            "mise_state": os.environ.get("MISE_STATE_DIR"),
            "mise_data": os.environ.get("MISE_DATA_DIR"),
            "native_data": os.environ.get("HARD_ENG_NATIVE_DATA_DIR"),
            "uv_from_mise": uv_from_mise,
            "uv_offline": os.environ.get("UV_OFFLINE"),
            "uv_cache": os.environ.get("UV_CACHE_DIR"),
            "scanner_uv": os.environ.get("HE_COMPARE_SCANNER_UV_CACHE"),
            "bun_cache": os.environ.get("BUN_INSTALL_CACHE_DIR"),
            "uv_env": os.environ.get("UV_PROJECT_ENVIRONMENT"), "virtual_env": os.environ.get("VIRTUAL_ENV"),
            "git_tpl": os.environ.get("GIT_TEMPLATE_DIR"), "git_ssh": os.environ.get("GIT_SSH_COMMAND"),
            "git_proto": os.environ.get("GIT_ALLOW_PROTOCOL"), "git_prompt": os.environ.get("GIT_TERMINAL_PROMPT"),
            "forge_host": os.environ.get("HE_COMPARE_FORGE_HOST"),
            "leaked_secret": any("secret-tok" in v for v in os.environ.values()),
            "pack_seen": (tmp / "hard-eng-packs/p/ok.json").is_file(),
            "uv_seen": (tmp / "hard-eng-tools/uv-cache/ok").is_file(),
            "dep_uv_seen": (tmp / "hard-eng-tools/dep-uv-cache/dep-only").is_file(),
            "bun_seen": (tmp / "hard-eng-tools/bun/cache/ok").is_file(),
            "shared_data_seen": (tmp / "hard-eng-tools/shared/mise/data/ok").is_file(),
            "shared_native_seen": (tmp / "hard-eng-tools/shared/mise/data/installs/gitleaks/1.0.0/ok").is_file(),
            "shared_launcher_seen": (tmp / "hard-eng-tools/shared/pinned-mise-launcher/1.0.0/ok").is_file(),
            "legacy_seen": (tmp / "hard-eng-tools/checkouts" / ch / "mise/data/ok").is_file(),
            "launcher_seen": (tmp / "hard-eng-tools/checkouts" / ch / "mise-launcher/1.0.0/ok").is_file(),
            "branch": out_of("rev-parse", "--abbrev-ref", "HEAD"), "head_sha": out_of("rev-parse", "HEAD"),
            "base_arg": base_arg, "origin_base": out_of("rev-parse", "refs/remotes/origin/develop"),
            "origin_head": out_of("symbolic-ref", "refs/remotes/origin/HEAD"),
            "remotes": out_of("remote"), "status": out_of("status", "--porcelain"),
            "has_debt": (root / "hard-eng.debt.json").exists(),
            "sub_file": read("libs/mod/data.txt"), "sub_nested": read("libs/mod/inner/leaf.txt"),
            "sub_remotes": out_of("-C", "libs/mod", "remote") if (root / "libs/mod/.git").exists() else "",
            "sub_url_cfg": sub_url,
            "diff_files": sorted(out_of("diff", "--name-only", f"{{base_arg}}..HEAD").splitlines()),
            "recorded_revision": json.loads(source_text).get("revision"),
            "indent_preserved": '    "revision":' in source_text,
            "verified_true": bool(update.verified_revision("deadbeef" * 5)),
            "repository": update.REPOSITORY,
            "gh_token": os.environ.get("GH_TOKEN"), "github_token": os.environ.get("GITHUB_TOKEN"),
            "proxies": {{k: os.environ.get(k) for k in ("HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY", "https_proxy", "http_proxy", "all_proxy")}},
            "no_proxy": os.environ.get("NO_PROXY") or os.environ.get("no_proxy"), "stubs": stubs,
            "prev_removed": not Path(json.loads(prior[-1])["cwd"]).exists() if prior else True,
        }}
        with open(record_path, "a") as out: out.write(json.dumps(entry) + "\\n")
        if os.environ.get("FAKE_PRUNE_CACHE") == "1":
            for rel in ("hard-eng-tools/shared/pinned-mise-launcher/1.0.0", f"hard-eng-tools/checkouts/{{ch}}/mise-launcher/1.0.0", "hard-eng-tools/shared/mise/data/ok", "hard-eng-tools/shared/mise/data/installs/gitleaks/1.0.0/ok", "hard-eng-tools/bun/cache/ok", "hard-eng-tools/uv-cache/ok", "hard-eng-tools/dep-uv-cache/dep-only", "hard-eng-packs/p/ok.json"):
                v = tmp / rel
                shutil.rmtree(v, ignore_errors=True) if v.is_dir() and not v.is_symlink() else v.unlink(missing_ok=True)
    if os.environ.get("FAKE_BUN_OK") == "1":
        print("PASS lint (exit 0; elapsed 0.1s) @ .")
        return 0
    for line in OUTPUT_LINES:
        print(line.format(copy=str(root), seal=os.environ.get("TMPDIR", "")))
    return EXIT_CODE
if __name__ == "__main__": raise SystemExit(main())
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
    legacy_layout: bool = False,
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
    marker = (
        "mise-launcher\n"
        if legacy_layout
        else "pinned-mise-launcher\nHARD_ENG_NATIVE_DATA_DIR\n"
    )
    (hooks / "tool_setup.py").write_text(f'"""{marker}"""\n')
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


def add_submodule(repo: Path, target: Path, rel: str) -> None:
    git(
        repo,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        str(target),
        rel,
    )


def run_cli(base: str, head: str, projects: Path, out: Path, source: Path) -> int:
    return project_compare.main(cli_args(base, head, projects, out), source=source)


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


def add_nested_submodule(tmp_path: Path, proj_a: Path) -> str:
    inner, sub = tmp_path / "proj-sub-inner", tmp_path / "proj-sub"
    init(inner)
    (inner / "leaf.txt").write_text("from-inner\n")
    commit(inner, "inner v1")
    init(sub)
    (sub / "data.txt").write_text("from-sub\n")
    allow = ("-c", "protocol.file.allow=always", "submodule")
    git(sub, *allow, "add", "-q", str(inner), "inner")
    commit(sub, "sub v1")
    git(proj_a, "switch", "-q", "develop")
    git(proj_a, *allow, "add", "-q", str(sub), "libs/mod")
    git(proj_a, *allow, "update", "--init", "--recursive", "-q")
    sha = commit(proj_a, "add project submodule")
    git(proj_a, "update-ref", "refs/remotes/origin/develop", sha)
    git(proj_a, "submodule", "deinit", "-f", "libs/mod")
    git(proj_a, "switch", "-q", "feature/wip")
    return sha


def test_each_project_gets_one_result_named_by_both_trees_and_its_base_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source, prev, base, head = make_he_repo(tmp_path)
    proj_a, _ = make_project(
        tmp_path, "proj-a", prev, extra_feature_branch=True, with_origin_ref=True
    )
    base_a = add_nested_submodule(tmp_path, proj_a)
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
    assert "tag" not in data_a and data_a["project_head"] == base_a
    assert data_a["base_tree"] == bt and data_a["head_tree"] == ht
    records = [json.loads(line) for line in check_log.read_text().splitlines()]
    assert len(records) == 6
    for record in records[:2]:
        assert record["branch"] == "hard-eng/update" and record["base_arg"] == base_a
        assert record["origin_base"] == base_a
        assert record["origin_head"] == "refs/remotes/origin/develop"
        assert record["sub_file"] == "from-sub" and record["sub_nested"] == "from-inner"
        assert record["sub_remotes"] == "" and record["sub_url_cfg"] == ""
        assert "wip.txt" not in record["diff_files"]
        assert ".hooks/hard-eng-source.json" in record["diff_files"]
    check_log.write_text("")
    git(proj_b, "remote", "add", "origin", "https://gitlab.example.com/team/b.git")
    assert (
        project_compare.main(cli_args(base, head, reordered, out), source=source) == 0
    )
    migrated = [json.loads(line) for line in check_log.read_text().splitlines()]
    assert len(migrated) == 2 and all(
        r["forge_host"] == "gitlab.example.com" for r in migrated
    )
    assert json.loads(res_b.read_text())["origin_host"] == "gitlab.example.com"


def test_a_tree_is_built_once_per_tree_hash(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source, prev, base, head1 = make_he_repo(tmp_path)
    skill = tmp_path / "skill-repo"
    init(skill)
    (skill / "skills/demo").mkdir(parents=True)
    (skill / "skills/demo/SKILL.md").write_text("# demo\n")
    commit(skill, "skill v1")
    add_submodule(source, skill, ".agents/skill-sources/demo")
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
    assert run_cli(base, head_with_sub, projects, out, source) == 0
    assert spy.call_count == 3
    bt, ht = tree_of(source, base), tree_of(source, head_with_sub)
    cached_head = out / "trees" / ht
    assert (
        cached_head / ".agents/skill-sources/demo/skills/demo/SKILL.md"
    ).read_text() == "# demo\n"
    assert run_cli(base, head_same_tree, projects, out, source) == 0
    assert spy.call_count == 3
    saved = json.loads(result_path(out, proj_a, bt, ht, sha_a).read_text())
    assert saved["head"] == head_same_tree and head1 != head_with_sub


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
    assert run_cli(base, missing_cli, projects, out_cli, source) != 0
    assert missing_cli in capsys.readouterr().err
    assert not (out_cli / "done.json").exists() and not (out_cli / "trees").exists()
    bad_list = tmp_path / "bad.tsv"
    bad_list.write_text(f"# comment\n{proj_ok}\tdevelop\n")
    assert run_cli(base, head, bad_list, tmp_path / "out-bad", source) != 0
    missing_dir_list = write_list(
        tmp_path / "missing-dir.tsv", [(tmp_path / "no-such-repo", "develop")]
    )
    assert run_cli(base, head, missing_dir_list, tmp_path / "out-nodir", source) != 0
    assert not (tmp_path / "out-nodir" / "done.json").exists()
    skill = tmp_path / "skill-missing"
    init(skill)
    (skill / "README.md").write_text("v1\n")
    commit(skill, "v1")
    add_submodule(source, skill, ".agents/skill-sources/sub")
    head_sub = commit(source, "pin sub")
    shutil.rmtree(source / ".agents/skill-sources/sub")
    out_sub = tmp_path / "out-sub"
    assert run_cli(base, head_sub, projects, out_sub, source) != 0
    assert ".agents/skill-sources/sub" in capsys.readouterr().err
    assert not (out_sub / "done.json").exists()
    out_proj = tmp_path / "out-proj"
    assert run_cli(base, head, projects, out_proj, source) == 0
    bt, ht = tree_of(source, base), tree_of(source, head)
    miss_res = json.loads(
        result_path(out_proj, proj_missing, bt, ht, sha_missing).read_text()
    )
    ok_res = json.loads(result_path(out_proj, proj_ok, bt, ht, sha_ok).read_text())
    assert miss_res["row"] == "not run"
    assert missing_installed in miss_res["sides"]["base"]["error"]
    assert ok_res["row"] == "same"


def side(
    rc: int, lines: list[str], *, fail_install: bool = False, sleep: float = 0.0
) -> tuple[int, list[str], bool, float]:
    return (rc, lines, fail_install, sleep)


PASS_LINT = ["PASS lint (exit 0; elapsed 0.1s) @ ."]
FAIL_LINT = ["FAIL lint (exit 1; elapsed 0.1s) @ ."]
PROV_ERR = [
    "Prepare native tools: gitleaks@latest",
    "Hard Eng: Tools are not installed yet and cannot be fetched now: offline",
]
TABLE_CASES = [
    (
        "same-normalized",
        side(
            0,
            [
                "Hard Eng: checked deadbeef1 in 1.2s at {copy}",
                "\x1b[32mPASS unit tests (exit 0; elapsed 0.2s) @ iOS App\x1b[0m",
            ],
        ),
        side(
            0,
            [
                "Hard Eng: checked cafe12345 in 4.9s at {copy}",
                "PASS unit tests (exit 0; elapsed 0.8s) @ iOS App",
            ],
        ),
        "same",
    ),
    (
        "text-only-diagnostic",
        side(1, ["FAIL types: reason A; elapsed 0.2s; limit 60s per command @ ."]),
        side(1, ["FAIL types: reason B; elapsed 0.5s; limit 60s per command @ ."]),
        "text only",
    ),
    (
        "new-pass-exception-form",
        side(1, ["FAIL unit tests: refused; elapsed 0.2s; limit 60s @ iOS App"]),
        side(0, ["PASS unit tests (exit 0; elapsed 0.2s; limit 60s) @ iOS App"]),
        "new pass",
    ),
    (
        "new-failure-debt-to-fail",
        side(
            1,
            [
                "FAIL other (exit 1; elapsed 0.1s) @ .",
                *FAIL_LINT,
                "DEBT lint @ .: the failure above holds only recorded lines",
            ],
        ),
        side(
            1,
            [
                "FAIL other (exit 1; elapsed 0.1s) @ .",
                *FAIL_LINT,
                "FAIL lint @ .: findings beyond hard-eng.debt.json:",
            ],
        ),
        "new failure",
    ),
    (
        "new-failure-exception-form",
        side(1, FAIL_LINT),
        side(1, [*FAIL_LINT, "FAIL types: bad config; elapsed 0.2s; limit 60s @ ."]),
        "new failure",
    ),
    (
        "precedence-failure-beats-pass",
        side(1, ["PASS alpha (exit 0; elapsed 0.1s) @ .", "FAIL beta (exit 1) @ ."]),
        side(1, ["FAIL alpha (exit 1; elapsed 0.1s) @ .", "PASS beta (exit 0) @ ."]),
        "new failure",
    ),
    (
        "not-run-install-error",
        side(0, PASS_LINT),
        side(0, PASS_LINT, fail_install=True),
        "not run",
    ),
    ("not-run-timeout", side(0, PASS_LINT), side(0, PASS_LINT, sleep=10.0), "not run"),
    ("not-run-provision-failure", side(1, PROV_ERR), side(1, PROV_ERR), "not run"),
    (
        "not-run-missing-bun",
        side(1, ["Hard Eng: Hard Eng installs its tools with Bun: install Bun"]),
        side(1, ["Hard Eng: Hard Eng installs its tools with Bun: install Bun"]),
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
    monkeypatch: pytest.MonkeyPatch,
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
    limit = 2.0 if name == "not-run-timeout" else 600.0
    args = cli_args(base, head, projects, out)
    assert project_compare.main(args, source=repo, timeout=limit) == 0
    res_path = result_path(out, proj, tree_of(repo, base), tree_of(repo, head), sha)
    saved = json.loads(res_path.read_text())
    assert saved["row"] == expected_row
    if name == "not-run-missing-bun":
        assert saved["complete"] is False, saved["sides"]
        assert not (out / "done.json").exists()
        monkeypatch.setenv("FAKE_BUN_OK", "1")
        assert project_compare.main(args, source=repo, timeout=limit) == 0
        recovered = json.loads(res_path.read_text())
        assert recovered["row"] == "same" and recovered["complete"] is True
        assert (out / "done.json").is_file()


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
        roots: list[Path],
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


def check_runner_and_hidden_caches(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    source: Path,
    base: str,
    head: str,
    projects: Path,
    check_log: Path,
) -> None:
    rt = tmp_path / "runner-tmp"
    tools = rt / "hard-eng-tools"
    dep_uv = tmp_path / "donor-uv-cache"
    fake_uv = tools / "mise/data/installs/uv/0.12.0/bin/uv"
    r_sentinels = [
        tools / "pinned-mise-launcher/1.0.0/ok",
        tools / "native/mise/data/installs/gitleaks/1.0.0/ok",
        tools / "bun/cache/ok",
        tools / "uv-cache/ok",
        dep_uv / "dep-only",
        fake_uv,
    ]
    for path in r_sentinels:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("#!/bin/sh\nexit 0\n")
    fake_uv.chmod(0o755)
    for k, v in (
        ("CI", "true"),
        ("PATH", f"{fake_uv.parent}{os.pathsep}{os.environ.get('PATH', '')}"),
        ("RUNNER_TEMP", str(rt)),
        ("HARD_ENG_NATIVE_DATA_DIR", str(tools / "native/mise/data")),
        ("MISE_DATA_DIR", str(tools / "mise/data")),
        ("MISE_CACHE_DIR", str(tools / "mise/cache")),
        ("MISE_STATE_DIR", str(tools / "mise/state")),
        ("BUN_INSTALL_CACHE_DIR", str(tools / "bun/cache")),
        ("UV_CACHE_DIR", str(dep_uv)),
    ):
        monkeypatch.setenv(k, v)
    check_log.write_text("")
    out_r = tmp_path / "out-runner"
    assert run_cli(base, head, projects, out_r, source) == 0
    rb, rh = [json.loads(line) for line in check_log.read_text().splitlines()]
    th = Path(rh["tmpdir"]) / "hard-eng-tools"
    assert all(s.is_file() for s in r_sentinels)
    assert rb["runner_temp"] is None and rb["mise_data"] is None
    assert rb["native_data"] is None and rb["uv_from_mise"]
    assert rb["launcher_seen"] and not rb["shared_launcher_seen"]
    assert rh["runner_temp"] is None and rh["mise_state"] is None
    assert rh["mise_data"] is None and rh["native_data"] is None and rh["uv_from_mise"]
    assert rh["shared_launcher_seen"] and rh["shared_native_seen"]
    assert not rh["launcher_seen"]
    assert rh["bun_seen"] and rh["bun_cache"] == str(th / "bun/cache")
    assert rh["dep_uv_seen"] and rh["uv_offline"] == "1"
    assert rh["uv_cache"] == str(th / "dep-uv-cache")
    assert rh["scanner_uv"] == str(th / "dep-uv-cache")
    hidden_tmp = tmp_path / ".hidden/tmp"
    hidden_tmp.mkdir(parents=True)
    monkeypatch.delenv("RUNNER_TEMP", raising=False)
    monkeypatch.setenv("TMPDIR", str(hidden_tmp))
    check_log.write_text("")
    out_h = tmp_path / "out-hidden"
    assert run_cli(base, head, projects, out_h, source) == 0
    h_recs = [json.loads(line) for line in check_log.read_text().splitlines()]
    assert len(h_recs) == 2
    assert all(
        not any(p.startswith(".") for p in Path(r["tmpdir"]).resolve().parts)
        for r in h_recs
    )


def test_each_side_runs_in_a_sealed_copy_that_is_removed_after(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, isolate_xdg_cache: Path
) -> None:
    source = tmp_path / "hard-eng-src"
    init(source)
    prev = write_he_revision(source, "prev", legacy_layout=True)
    base = write_he_revision(source, "base", legacy_layout=True)
    head = write_he_revision(source, "head", legacy_layout=False)
    proj, _ = make_project(tmp_path, "proj-a", prev)
    projects = write_list(tmp_path / "projects.tsv", [(proj, "develop")])
    check_log = tmp_path / "sealed.jsonl"
    tpl_hooks = tmp_path / "bad-template/hooks"
    tpl_hooks.mkdir(parents=True)
    hook_file = tpl_hooks / "post-checkout"
    hook_file.write_text("#!/bin/sh\necho leaked-template-hook >&2\nexit 9\n")
    hook_file.chmod(0o755)
    for key, value in (
        ("FAKE_CHECK_LOG", str(check_log)),
        ("FAKE_REAL_HOOKS", str(SOURCE / ".hooks")),
        ("FAKE_PRUNE_CACHE", "1"),
        ("GH_TOKEN", "sealed-test-token"),
        ("GITHUB_TOKEN", "sealed-test-token"),
        ("NO_PROXY", "github.com"),
        ("UV_PROJECT_ENVIRONMENT", str(tmp_path / "caller-venv")),
        ("VIRTUAL_ENV", str(tmp_path / "caller-venv")),
        ("GIT_TEMPLATE_DIR", str(tmp_path / "bad-template")),
    ):
        monkeypatch.setenv(key, value)
    cleared = "RUNNER_TEMP HARD_ENG_TOOLS_DIR HARD_ENG_NATIVE_DATA_DIR MISE_STATE_DIR MISE_DATA_DIR MISE_CACHE_DIR BUN_INSTALL_CACHE_DIR UV_CACHE_DIR CI __MISE_DIFF"
    for key in cleared.split():
        monkeypatch.delenv(key, raising=False)
    host_tmp = tmp_path / "host-tmp"
    dh = hashlib.sha256(str(proj.resolve()).encode()).hexdigest()[:16]
    sentinels = [
        host_tmp / "hard-eng-packs/p/ok.json",
        host_tmp / "hard-eng-tools/uv-cache/ok",
        host_tmp / "hard-eng-tools/bun/cache/ok",
        host_tmp / "hard-eng-tools/shared/mise/data/ok",
        host_tmp / "hard-eng-tools/shared/pinned-mise-launcher/1.0.0/ok",
        host_tmp / "hard-eng-tools/checkouts" / dh / "mise/data/ok",
        isolate_xdg_cache / "uv/dep-only",
    ]
    for s in sentinels:
        s.parent.mkdir(parents=True, exist_ok=True)
        s.write_text("ok\n")
    monkeypatch.setenv("TMPDIR", str(host_tmp))
    assert run_cli(base, head, projects, tmp_path / "out", source) == 0
    b, h = [json.loads(line) for line in check_log.read_text().splitlines()]
    assert h["prev_removed"] and b["cwd"] != h["cwd"] and b["tmpdir"] != h["tmpdir"]
    assert b["legacy_seen"] and b["launcher_seen"]
    assert not b["shared_data_seen"] and not b["shared_launcher_seen"]
    assert h["shared_data_seen"] and h["shared_launcher_seen"]
    assert not h["legacy_seen"] and not h["launcher_seen"]
    for r in (b, h):
        t = Path(r["tmpdir"]) / "hard-eng-tools"
        assert (
            r["remotes"] == "" and r["gh_token"] is None and r["github_token"] is None
        )
        assert r["no_proxy"] is None and r["uv_env"] is None
        assert r["virtual_env"] is None and r["git_tpl"] is None
        assert r["uv_offline"] == "1" and r["uv_cache"] == str(t / "dep-uv-cache")
        assert r["dep_uv_seen"] and not r["uv_from_mise"] and r["mise_data"] is None
        assert r["scanner_uv"] == str(t / "uv-cache")
        assert r["bun_cache"] == str(t / "bun/cache")
        assert r["pack_seen"] and r["uv_seen"] and r["bun_seen"]
        assert r["git_ssh"] == "false" and r["git_proto"] == "file"
        assert r["git_prompt"] == "0"
        assert all(v == project_compare.DEAD_PORT for v in r["proxies"].values())
        for tool in project_compare.STUBS:
            assert r["stubs"][tool]["rc"] == 1
            assert "stub in a sealed copy" in r["stubs"][tool]["stderr"]
        assert not Path(r["cwd"]).exists() and not Path(r["tmpdir"]).exists()
    assert all(s.is_file() for s in sentinels)
    check_runner_and_hidden_caches(
        tmp_path, monkeypatch, source, base, head, projects, check_log
    )


def test_each_side_installs_and_checks_offline_with_its_own_tree(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    source = tmp_path / "hard-eng-debt"
    init(source)
    base = write_he_revision(source, "base", write_debt=True)
    head = write_he_revision(source, "head", write_debt=True)
    proj, _ = make_project(tmp_path, "proj-a", base)
    git(
        proj,
        "remote",
        "add",
        "origin",
        "https://user:secret-tok@gitlab.example.com/team/app.git",
    )
    projects = write_list(tmp_path / "projects.tsv", [(proj, "develop")])
    install_log, check_log = tmp_path / "install.jsonl", tmp_path / "check.jsonl"
    monkeypatch.setenv("FAKE_INSTALL_LOG", str(install_log))
    monkeypatch.setenv("FAKE_CHECK_LOG", str(check_log))
    assert run_cli(base, head, projects, tmp_path / "out", source) == 0
    installs = [json.loads(line) for line in install_log.read_text().splitlines()]
    checks = [json.loads(line) for line in check_log.read_text().splitlines()]
    assert [e["label"] for e in installs] == ["base", "head"]
    assert all(e["pid"] != os.getpid() for e in installs)
    assert installs[0]["source"] != installs[1]["source"]
    assert [e["recorded_revision"] for e in checks] == [base, head]
    assert checks[0]["has_debt"] is False and checks[1]["has_debt"] is True
    assert checks[1]["indent_preserved"] is True
    assert all(
        e["forge_host"] == "gitlab.example.com" and not e["leaked_secret"]
        for e in checks
    )
    assert all(e["status"] == "" and e["verified_true"] for e in checks)
    assert all(e["repository"] == source.resolve().as_uri() for e in checks)
    site_dir = tmp_path / "real-site"
    site_dir.mkdir()
    project_compare.write_sitecustomize(site_dir)
    isolated_cfg = tmp_path / "isolated-gitconfig"
    isolated_cfg.write_text(project_compare.GITCONFIG_BODY)
    sc_uv, dep_uv = str(tmp_path / "sc-uv"), str(tmp_path / "dep-uv")
    probe = f"""import os, sys, tempfile
from pathlib import Path
sys.path.insert(0, {str(SOURCE / ".hooks")!r})
import forge, gate_cache, tool_setup as real_ts, update
assert update.verified_revision('deadbeef' * 5) is True
assert update.REPOSITORY == {source.resolve().as_uri()!r}
assert '--cache-dir' not in real_ts.managed_command(['ruff', 'check', '.'])
sg = real_ts.managed_command(['semgrep', 'scan', '.'])
assert gate_cache.semgrep_launcher(sg, sg.index('scan')) is not None
assert real_ts.scanner_uv_env()['UV_CACHE_DIR'] == {sc_uv!r} and real_ts.scanner_uv_env()['UV_OFFLINE'] == '1'
assert os.environ['UV_CACHE_DIR'] == {dep_uv!r}
with tempfile.TemporaryDirectory() as td:
    p = Path(td)
    (p / '.gitlab-ci.yml').write_text('stages: [test]\\n')
    (p / '.github/workflows').mkdir(parents=True)
    (p / '.github/workflows/README.md').write_text('migrated\\n')
    assert forge.detect_forge(p) == 'gitlab'
    s, o = update.fetch_sources(p, {head!r}, {base!r})
    assert (s / '.hooks/update.py').is_file() and (o / '.hooks/update.py').is_file()
    assert os.environ['GIT_CONFIG_GLOBAL'] == {str(isolated_cfg)!r}
    (p / 'tool_setup.py').write_text('called = []\\ndef use_installed_tools(b, s, e, t): called.append(b); return True\\ndef provision_latest(b, s, e, t): raise RuntimeError("bun")\\ndef managed_command(c, d=None): return ["uvx", f"{{c[0]}}@latest", *c[1:]] if c[:1] == ["ruff"] else c\\n')
    sys.modules.pop('tool_setup', None); sys.path.insert(0, td)
    import tool_setup
    tool_setup.provision_latest(['gitleaks'], p, {{}}, 5.0)
    assert tool_setup.called == [['gitleaks']]
    assert tool_setup.managed_command(['ruff', 'check', '.'])[:4] == ['uvx', '--offline', '--cache-dir', {sc_uv!r}]
    assert tool_setup.managed_command(['uv', 'sync', '--locked']) == ['uv', 'sync', '--locked']
"""
    env = {
        **os.environ,
        "PYTHONPATH": str(site_dir),
        "HE_COMPARE_MIRROR": str(source.resolve()),
        "HE_COMPARE_FORGE_HOST": "git.custom.example",
        "HE_COMPARE_SCANNER_UV_CACHE": sc_uv,
        "UV_CACHE_DIR": dep_uv,
        "GIT_CONFIG_GLOBAL": str(isolated_cfg),
        **dict.fromkeys(project_compare.PROXIES, project_compare.DEAD_PORT),
    }
    real_check = subprocess.run(
        [sys.executable, "-c", probe],
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    assert real_check.returncode == 0, real_check.stderr


def test_no_shipped_hook_file_is_the_project_compare_command() -> None:
    shipped = update.scaffold_files(SOURCE)
    assert not {name for name in shipped if name.endswith("project_compare.py")}
    script = SOURCE / "project_compare.py"
    assert script.is_file()
    assert len(script.read_text().splitlines()) < 1000
    parsed = project_compare.parser()
    options = {opt for action in parsed._actions for opt in action.option_strings}
    assert options == {"-h", "--help", "--base", "--head", "--projects", "--out"}
    gates_text = (SOURCE / "hard-eng.gates.json").read_text()
    for line in gates_text.splitlines():
        if "hook_work.py" in line:
            assert "project_compare.py" in line
