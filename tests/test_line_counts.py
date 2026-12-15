"""HE-FILE-LENGTH reads only content that it has not counted before, and its verdict stays exact."""

import json
import os
import shutil
import sys
from functools import partial
from pathlib import Path
from types import ModuleType

import backend_queries
import env_config
import gate_config
import generated_marks
import pytest
from conftest import (
    commit,
    configure,
    copy_product_docs,
    count_hook_calls,
    gate,
    git,
    hook_files,
    init,
)
from gate_config import listed_names, load_groups, regular_files, validate_file_sizes
from generated_marks import ONE_COMMIT

OPENED: list[str] = []
LISTINGS: list[list[str]] = []
WATCHING: list[bool] = []


def record_opens(event: str, arguments: tuple[object, ...]) -> None:
    if WATCHING and event == "open":
        OPENED.append(os.fsdecode(str(arguments[0])))
    if WATCHING and event == "subprocess.Popen":
        command = arguments[1]
        if isinstance(command, list) and "ls-files" in command:
            LISTINGS.append([str(word) for word in command])


sys.addaudithook(record_opens)


@pytest.fixture(scope="module")
def template(tmp_path_factory: pytest.TempPathFactory) -> Path:
    root = tmp_path_factory.mktemp("template") / "repository"
    init(root)
    (root / ".hooks").mkdir()
    (root / ".hooks/big.py").write_text("line\n" * 1001)
    (root / "small.py").write_text("aaaaaaaaaa\n" * 100)
    (root / "notes.txt").write_text("text\n")
    commit(root, "Add files")
    return root


ONE_COMMIT_MARKS = (ONE_COMMIT, "GITHUB_ACTIONS", "GITLAB_CI")


@pytest.fixture
def repository(template: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    for name in ONE_COMMIT_MARKS:
        monkeypatch.delenv(name, raising=False)
    generated_marks.reset()
    root = tmp_path / "repository"
    shutil.copytree(template, root, symlinks=True)
    git(root, "update-index", "--refresh")
    return root


EXCEPTION = {".hooks/big.py": {"reason": "fixture", "evidence": "exact-file test"}}


def run(root: Path, *, exempt: bool = False) -> str:
    try:
        validate_file_sizes(root, EXCEPTION if exempt else {})
    except ValueError as error:
        return str(error)
    return ""


def opened_sources(root: Path) -> list[str]:
    WATCHING.append(True)
    OPENED.clear()
    LISTINGS.clear()
    try:
        run(root)
    finally:
        WATCHING.clear()
    resolved = str(root.resolve())
    return [
        path
        for path in OPENED
        if path.endswith(".py") and (path.startswith((str(root), resolved)))
    ]


def store_of(root: Path) -> Path:
    return root / ".git/hard-eng/line-counts"


@pytest.mark.parametrize("odd", ["plain.py", "with\ttab.py"])
def test_the_listing_keeps_each_path_and_clean_blob(odd: str) -> None:
    sha = "a" * 40
    listed = f"H 100644 {sha} 0\t{odd}\0M 100644 {sha} 0\tedited.py\0? new.txt\0"

    assert generated_marks.listed_paths(listed) == {odd, "edited.py", "new.txt"}
    assert generated_marks.clean_blobs(listed) == {odd: sha}


def test_an_unchanged_tree_opens_no_sized_source_on_the_second_run(
    repository: Path,
) -> None:
    assert "big.py: 1001 lines" in run(repository)
    assert opened_sources(repository) == []


def test_a_stored_count_over_the_limit_still_fails(repository: Path) -> None:
    first = run(repository)
    assert first == run(repository)
    assert first.startswith(
        "HE-FILE-LENGTH: Handwritten files exceed 1000 physical lines: .hooks/big.py: 1001 lines."
    )


def test_session_skips_scan_rules_before_checking_file_types(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    copy_product_docs(repository)
    configure(repository, [gate("suite", "pass")])
    config_path = repository / "hard-eng.gates.json"
    config = json.loads(config_path.read_text())
    pack = repository / ".agents/skills/he/semgrep/send-limit.yaml"
    pack.parent.mkdir(parents=True)
    pack.write_text("rules: []\n")
    chart = repository / "Chart.yaml"
    chart.write_text("name: fixture\n")
    commit(repository, "Add rule and project configuration")
    checked: set[Path] = set()
    regular_file = gate_config.regular_file

    def check_file_type(path: str | Path) -> bool:
        checked.add(Path(path))
        return regular_file(path)

    monkeypatch.setattr(gate_config, "regular_file", check_file_type)
    with pytest.raises(ValueError, match=r"\.hooks/big\.py: 1001 lines"):
        load_groups(repository, starting=True)
    config["file_size_exceptions"] = {
        pack.relative_to(repository).as_posix(): EXCEPTION[".hooks/big.py"]
    }
    config_path.write_text(json.dumps(config))
    with pytest.raises(ValueError, match="exact existing file, reason and evidence"):
        load_groups(repository, starting=True)
    config["file_size_exceptions"] = EXCEPTION
    config_path.write_text(json.dumps(config))
    assert load_groups(repository, starting=True)[0]["checks"][0]["name"] == "suite"
    assert {repository / ".hooks/big.py", chart} <= checked
    assert pack not in checked


def test_installed_hooks_fit_the_project_file_limit(tmp_path: Path) -> None:
    root = tmp_path / "project"
    init(root)
    hooks = root / ".hooks"
    hooks.mkdir()
    for source in hook_files():
        shutil.copyfile(source, hooks / source.name)
    commit(root, "Install hooks")

    validate_file_sizes(root, {})


def test_an_edit_is_counted_again(repository: Path) -> None:
    assert run(repository, exempt=True) == ""
    (repository / "small.py").write_text("x\n" * 1001)
    assert "small.py: 1001 lines" in run(repository, exempt=True)
    (repository / "small.py").write_text("x\n" * 10)
    assert run(repository, exempt=True) == ""


def test_a_same_second_edit_of_the_same_size_is_counted_again(
    repository: Path,
) -> None:
    git(repository, "config", "core.trustctime", "false")
    small = repository / "small.py"
    seen = small.stat()
    git(repository, "update-index", "--refresh")
    assert run(repository, exempt=True) == ""
    small.write_text("\n" * seen.st_size)
    for path in (small, repository / ".git/index"):
        os.utime(path, ns=(seen.st_atime_ns, seen.st_mtime_ns))
    assert f"small.py: {seen.st_size} lines" in run(repository)


def test_a_new_untracked_file_is_counted(repository: Path) -> None:
    assert run(repository, exempt=True) == ""
    (repository / "new.py").write_text("x\n" * 1001)
    assert "new.py: 1001 lines" in run(repository)


def test_a_rename_and_a_branch_switch_keep_the_verdict(repository: Path) -> None:
    assert "big.py: 1001 lines" in run(repository)
    git(repository, "mv", ".hooks/big.py", ".hooks/moved.py")
    assert opened_sources(repository) == []
    assert ".hooks/moved.py: 1001 lines" in run(repository)
    commit(repository, "Move")
    git(repository, "switch", "-qc", "short")
    (repository / ".hooks/moved.py").write_text("line\n" * 900)
    commit(repository, "Shorten")
    assert run(repository) == ""
    git(repository, "switch", "-q", "-")
    assert [Path(path).name for path in opened_sources(repository)] == ["moved.py"]
    assert ".hooks/moved.py: 1001 lines" in run(repository)


def test_the_store_drops_unlisted_blobs(repository: Path) -> None:
    run(repository)
    before = store_of(repository).read_text().splitlines()
    assert len(before) == 2
    (repository / "small.py").write_text("y\n" * 5)
    commit(repository, "Change")
    run(repository)
    after = store_of(repository).read_text().splitlines()
    blob = git(repository, "rev-parse", "HEAD:small.py")
    assert len(after) == 2
    assert f"{blob} 5" in after
    assert not set(after) - set(before) - {f"{blob} 5"}


@pytest.mark.parametrize(
    "damage", [b"broken\n", b"\xff\xfe 3\n", b"{big} -1\n{small} 100\n"]
)
def test_a_damaged_store_reads_every_file(repository: Path, damage: bytes) -> None:
    run(repository)
    blobs = {
        name: git(repository, "rev-parse", f"HEAD:{path}").encode()
        for name, path in (("big", ".hooks/big.py"), ("small", "small.py"))
    }
    store_of(repository).write_bytes(
        damage.replace(b"{big}", blobs["big"]).replace(b"{small}", blobs["small"])
    )
    assert len(opened_sources(repository)) == 2
    assert "big.py: 1001 lines" in run(repository)


def test_a_cold_run_reads_each_blob_once(repository: Path) -> None:
    for name in ("one", "two"):
        (repository / name).mkdir()
        (repository / name / "__init__.py").write_text("")
    commit(repository, "Add two empty packages")
    store_of(repository).unlink(missing_ok=True)
    names = sorted(Path(path).parent.name for path in opened_sources(repository))
    assert names.count("one") + names.count("two") == 1


def test_listing_readers_get_untracked_names(repository: Path) -> None:
    (repository / "appwrite.json").write_text("{}\n")
    names = listed_names(repository)
    assert "appwrite.json" in names
    assert not [name for name in names if name.startswith("? ")]
    top = generated_marks.repository_top(repository)
    blob = git(repository, "rev-parse", "HEAD:small.py")
    assert generated_marks.tracked_index(top)["small.py"] == blob
    assert "appwrite.json" not in generated_marks.tracked_index(top)
    assert "appwrite.json" in (env_config._cached_repo_names(repository, set()) or [])
    assert backend_queries._schema_names(repository, True, False) == ["appwrite.json"]


def test_a_new_linked_work_tree_reuses_the_shared_counts(
    repository: Path, tmp_path: Path
) -> None:
    run(repository)
    linked = tmp_path / "linked"
    git(repository, "worktree", "add", "-q", "--detach", str(linked))
    assert opened_sources(linked) == []
    assert ".hooks/big.py: 1001 lines" in run(linked)
    assert not (repository / ".git/worktrees/linked/hard-eng").exists()


def one_commit_checkout(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, mark: str
) -> Path:
    run(repository)
    (repository / "added.py").write_text("x\n" * 3)
    commit(repository, "Add a file")
    checkout = tmp_path / "checkout"
    git(repository, "worktree", "add", "-q", "--detach", str(checkout))
    workspace = str(tmp_path)
    marks = {
        "github": {"GITHUB_ACTIONS": "true", "GITHUB_WORKSPACE": workspace},
        "gitlab": {"GITLAB_CI": "true", "CI_PROJECT_DIR": workspace},
    }
    for name, value in marks[mark].items():
        monkeypatch.setenv(name, value)
    return checkout


def test_a_pre_push_snapshot_reads_only_blobs_with_no_saved_count(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from ship_actions import snapshot, snapshot_environment

    run(repository)
    (repository / "added.py").write_text("x\n" * 3)
    commit(repository, "Add a file")
    environment = snapshot_environment(repository)
    with snapshot(repository, "HEAD", environment, False) as checkout:
        assert environment[ONE_COMMIT] == str(checkout.resolve())
        monkeypatch.setenv(ONE_COMMIT, environment[ONE_COMMIT])
        opened = [Path(path).name for path in opened_sources(checkout)]
        assert opened == ["added.py"]
        assert LISTINGS
        assert not [words for words in LISTINGS if "--modified" in words]
        assert ".hooks/big.py: 1001 lines" in run(checkout)


@pytest.mark.parametrize("mark", ["github", "gitlab"])
def test_a_ci_job_checkout_reads_its_files_and_saves_no_count(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch, mark: str
) -> None:
    checkout = one_commit_checkout(repository, tmp_path, monkeypatch, mark)
    saved = store_of(repository).read_bytes()
    (checkout / ".hooks/big.py").write_text("line\n" * 900)
    assert len(opened_sources(checkout)) == 3
    assert LISTINGS and not [words for words in LISTINGS if "--modified" in words]
    assert store_of(repository).read_bytes() == saved
    git(checkout, "checkout", "--", ".hooks/big.py")
    assert ".hooks/big.py: 1001 lines" in run(checkout)


def test_a_ci_job_judges_any_checkout_from_disk(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    run(repository)
    saved = store_of(repository).read_bytes()
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    monkeypatch.setenv("GITHUB_WORKSPACE", str(repository.parent / "elsewhere"))
    (repository / "small.py").write_text("x\n" * 1001)
    assert len(opened_sources(repository)) == 2
    assert LISTINGS and not [words for words in LISTINGS if "--modified" in words]
    assert "small.py: 1001 lines" in run(repository)
    assert store_of(repository).read_bytes() == saved


def test_a_snapshot_inside_a_ci_job_saves_no_count(
    repository: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    run(repository)
    saved = store_of(repository).read_bytes()
    monkeypatch.setenv("GITLAB_CI", "true")
    monkeypatch.setenv(ONE_COMMIT, str(repository.resolve()))
    (repository / "small.py").write_text("x\n" * 1001)
    assert len(opened_sources(repository)) == 2
    assert "small.py: 1001 lines" in run(repository)
    assert store_of(repository).read_bytes() == saved


@pytest.mark.parametrize("installed", [True, False])
def test_an_install_lists_no_hooks_or_installed_skill_file(
    tmp_path: Path, installed: bool
) -> None:
    root = tmp_path / "project"
    init(root)
    hard_eng = {".hooks/tool.py", ".agents/skills/he/SKILL.md"}
    own = {
        ".agents/skills/own/run.sh",
        ".agents/models.json",
        ".claude/hook.py",
        "app.py",
    }
    for name in hard_eng | own:
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text("")
    if installed:
        (root / ".hooks/hard-eng-source.json").write_text('{"skills": ["he"]}')
    commit(root, "Add files")
    every = set(listed_names(root))
    assert set(regular_files(root)[1]) == (own if installed else every)
    assert set(regular_files(root, listed_names(root))[1]) == every


def unrecorded_project(
    installer: ModuleType, root: Path, long_file: str | None = None
) -> Path:
    init(root)
    (root / "calc.py").write_text("value = 1\n")
    if long_file:
        (root / long_file).parent.mkdir(parents=True)
        (root / long_file).write_text("value = 1\n" * 1001)
    commit(root, "Add the code")
    installer.install(root)
    (root / ".hooks/hard-eng-source.json").unlink()
    copy_product_docs(root)
    commit(root, "Add the product documents")
    return root


@pytest.mark.parametrize(
    ("code", "record"),
    [
        ("docs/references/official/big.py", ""),
        (".agents/skills/deploy/references/official/tools/big.py", ""),
        (".agents/skills/deploy/references/official/tools/big.py", "kept"),
        (".agents/skills/deploy/references/official/big.py", "kept"),
        (".agents/skills/deploy/references/official/tools/big.py", "deleted"),
    ],
)
def test_a_project_file_in_a_folder_named_official_keeps_its_checks(
    installer: ModuleType, tmp_path: Path, code: str, record: str
) -> None:
    root = unrecorded_project(installer, tmp_path / "project", code)
    if record:
        source = (root / code).parent / "SOURCE.json"
        source.write_text("{}\n")
        commit(root, "Add a source record")
        if record == "deleted":
            source.unlink()

    with pytest.raises(ValueError, match="HE-FILE-LENGTH") as refused:
        load_groups(root, starting=True)
    assert f"{code}: 1001 lines" in str(refused.value)


def test_a_config_load_with_no_install_record_walks_no_official_copy(
    installer: ModuleType, tmp_path: Path
) -> None:
    root = unrecorded_project(installer, tmp_path / "project")
    load = partial(load_groups, root, starting=True)
    copy = root / ".agents/skills/e2e/references/official/demo"
    copy.mkdir(parents=True)
    (copy / "SOURCE.json").write_text("{}\n")
    (copy / "guide-0.md").write_text("# Guide 0\n")
    commit(root, "Add an official copy")
    before = count_hook_calls(load)
    for number in range(1, 50):
        (copy / f"guide-{number}.md").write_text(f"# Guide {number}\n")
    commit(root, "Add more official guides")
    assert count_hook_calls(load) == before
