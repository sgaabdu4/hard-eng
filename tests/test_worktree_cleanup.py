"""Cleanup removes each removed worktree's own local stack, merged worktrees that no session uses, and old image tags of this project that nothing uses; any doubt keeps the thing and names why."""

from __future__ import annotations

import os
import re
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

import browser_engine
import pytest
import ship_actions
import worktree_cleanup
from conftest import OLD, add_origin, commit, git, init
from shipping import Shipment
from tool_setup import SHELL_VERSION
from worktree_cleanup import Ran, apply_plan, plan_tidy, stop_stack, tidy
from worktree_repos import (
    NOW,
    REAL_RUN,
    idle,
    land_by_rebase,
    plan_for,
    project,
    runner,
    why_kept,
    worktree,
)
from worktree_repos import idle as _idle

TASK_NAME = "lsab12cd34"
MAIN_NAME = "ls00000000"
SCRIPT = "#!/bin/sh\nsupabase start\n"
COMPOSE_SCRIPT = "#!/bin/sh\ndocker compose -f appwrite/docker-compose.yml up -d\n"
DIGEST = "sha256:" + "a" * 64


class FakeDocker:
    """Docker and lsof answers served at the command boundary; git commands run for real."""

    def __init__(self) -> None:
        self.objects: dict[str, dict[str, dict[str, str]]] = {
            "container": {},
            "volume": {},
            "network": {},
        }
        self.images: list[tuple[str, str, str, str]] = []
        self.used: set[str] = set()
        self.busy: list[Path] = []
        self.down = False
        self.calls: list[list[str]] = []

    def stack(
        self, name: str, folder: Path, label: str = "com.supabase.cli.project"
    ) -> None:
        workdir = {
            "com.supabase.cli.project": "com.supabase.cli.workdir",
            "com.docker.compose.project": "com.docker.compose.project.working_dir",
        }[label]
        self.objects["container"][f"c-{name}"] = {label: name, workdir: str(folder)}
        self.objects["volume"][f"v-{name}"] = {label: name}
        self.objects["network"][f"n-{name}"] = {label: name}

    def names(self, kind: str) -> set[str]:
        return set(self.objects[kind])

    def run(self, command: list[str], cwd: Path) -> Ran:
        if command[0] not in {"docker", "lsof"}:
            return REAL_RUN(command, cwd)
        self.calls.append(command)
        if command[0] == "lsof":
            return Ran(0, "".join(f"p1\nn{folder}\n" for folder in self.busy))
        if self.down:
            return Ran(1, "Cannot connect to the Docker daemon")
        return self._docker(command[1:])

    def _matching(self, kind: str, args: list[str]) -> list[str]:
        label = args[args.index("--filter") + 1].removeprefix("label=")
        key, _, value = label.partition("=")
        return [
            ident
            for ident, labels in self.objects[kind].items()
            if labels.get(key) == value
        ]

    def _ps(self, args: list[str]) -> Ran:
        if "--filter" not in args:
            return Ran(0, "".join(f"{image}\n" for image in sorted(self.used)))
        folder = args[-1].split('"')[1]
        return Ran(
            0,
            "".join(
                f"{ident}\t{self.objects['container'][ident].get(folder, '')}\n"
                for ident in self._matching("container", args)
            ),
        )

    def _docker(self, args: list[str]) -> Ran:
        if args[0] == "ps":
            return self._ps(args)
        if args[0] in {"volume", "network"} and args[1] == "ls":
            return Ran(
                0, "".join(f"{ident}\n" for ident in self._matching(args[0], args))
            )
        if args[:1] == ["rm"]:
            for ident in args[3:]:
                del self.objects["container"][ident]
            return Ran(0, "")
        if args[0] in {"volume", "network"} and args[1] == "rm":
            for ident in args[2:]:
                del self.objects[args[0]][ident]
            return Ran(0, "")
        if args[:2] == ["image", "ls"]:
            return Ran(
                0,
                "".join(
                    f"{repository}\t{tag}\t{digest}\t{ident}\t10MB\n"
                    for repository, tag, digest, ident in self.images
                ),
            )
        if args[:2] == ["image", "rm"]:
            if args[2] in self.used:
                return Ran(1, "conflict: a container is using its referenced image")
            self.images = [
                image
                for image in self.images
                if args[2] not in {f"{image[0]}:{image[1]}", image[3]}
            ]
            return Ran(0, "")
        raise AssertionError(f"unexpected docker {args}")


def _project(tmp_path: Path, script: str = SCRIPT) -> Path:
    main = tmp_path / "main"
    init(main)
    git(main, "branch", "-M", "main")
    (main / "scripts").mkdir()
    (main / "scripts/local-stack.sh").write_text(script)
    (main / ".gitignore").write_text(".local-stack/\n")
    (main / "app.txt").write_text("app\n")
    commit(main, "base")
    _named(main, MAIN_NAME)
    return main


def _named(root: Path, name: str) -> None:
    (root / ".local-stack").mkdir(exist_ok=True)
    (root / ".local-stack/name").write_text(name + "\n")


def _worktree(main: Path, name: str, *, change: str | None = "x") -> Path:
    path = main.parent / name
    git(main, "worktree", "add", "-qb", name, str(path), "main")
    if change is not None:
        (path / f"{name}.txt").write_text(change)
        commit(path, f"work on {name}")
    return path


def _land(main: Path, branch: str) -> str:
    """A rebase merge: the branch's patches reach main as new commits."""
    git(main, "cherry-pick", "-x", f"main..{branch}")
    return git(main, "rev-parse", "HEAD")


def test_the_task_stack_goes_and_the_main_stack_stays(tmp_path: Path) -> None:
    main = _project(tmp_path)
    task = _worktree(main, "task")
    _named(task, TASK_NAME)
    docker = FakeDocker()
    docker.stack(MAIN_NAME, main)
    docker.stack(TASK_NAME, task)
    docker.stack(TASK_NAME + "0", tmp_path / "elsewhere")
    stop_stack(task, main, docker.run)
    for kind in ("container", "volume", "network"):
        assert not any(
            TASK_NAME == labels.get("com.supabase.cli.project")
            for labels in docker.objects[kind].values()
        )
        assert len(docker.objects[kind]) == 2


def _docker_down(docker: FakeDocker, task: Path, main: Path) -> None:
    docker.down = True


def _same_name_as_main(docker: FakeDocker, task: Path, main: Path) -> None:
    _named(task, MAIN_NAME)


def _foreign_name(docker: FakeDocker, task: Path, main: Path) -> None:
    _named(task, "shared-name")


def _stack_of_another_folder(docker: FakeDocker, task: Path, main: Path) -> None:
    docker.stack(TASK_NAME, main.parent / "other")


@pytest.mark.parametrize(
    ("setup", "reason"),
    [
        (_docker_down, "Docker did not answer"),
        (_same_name_as_main, "another checkout uses"),
        (_foreign_name, "not one the start script makes"),
        (_stack_of_another_folder, "runs from"),
    ],
    ids=["docker-down", "same-name-as-main", "foreign-name", "stack-of-another-folder"],
)
def test_doubt_about_the_stack_keeps_the_worktree(
    tmp_path: Path, setup: Callable[[FakeDocker, Path, Path], object], reason: str
) -> None:
    main = _project(tmp_path)
    task = _worktree(main, "task")
    _named(task, TASK_NAME)
    docker = FakeDocker()
    docker.stack(MAIN_NAME, main)
    setup(docker, task, main)
    before = {kind: docker.names(kind) for kind in docker.objects}
    with pytest.raises(
        ValueError, match=f"Cleanup keeps {re.escape(str(task))}: .*{reason}"
    ):
        stop_stack(task, main, docker.run)
    assert {kind: docker.names(kind) for kind in docker.objects} == before


def test_a_project_with_no_local_stack_sees_no_docker_call(tmp_path: Path) -> None:
    main = tmp_path / "main"
    init(main)
    git(main, "branch", "-M", "main")
    (main / "app.txt").write_text("app\n")
    commit(main, "base")
    task = _worktree(main, "task")
    docker = FakeDocker()
    stop_stack(task, main, docker.run)
    plan_tidy(main, "main", docker.run, NOW)
    assert [call for call in docker.calls if call[0] == "docker"] == []


def test_only_a_merged_idle_clean_worktree_goes(tmp_path: Path) -> None:
    main = _project(tmp_path)
    done = _worktree(main, "done")
    _named(done, TASK_NAME)
    dirty = _worktree(main, "dirty")
    busy = _worktree(main, "busy")
    recent = _worktree(main, "recent")
    locked = _worktree(main, "locked")
    open_work = _worktree(main, "open")
    fresh = _worktree(main, "fresh", change=None)
    partial = _worktree(main, "partial")
    for branch in ("done", "dirty", "busy", "recent", "locked", "partial"):
        _land(main, branch)
    (partial / "more.txt").write_text("not landed")
    commit(partial, "a commit that main never got")
    base = git(main, "rev-parse", "HEAD")
    git(main, "worktree", "lock", str(locked))
    (dirty / "notes.txt").write_text("unsaved")
    detached = main.parent / "detached"
    git(main, "worktree", "add", "-q", "--detach", str(detached), "main")
    for path in (done, dirty, busy, locked, open_work, fresh, partial, detached):
        _idle(path)
    _idle(recent, NOW - 3600)
    docker = FakeDocker()
    docker.busy = [busy / "sub"]
    docker.stack(TASK_NAME, done)
    plan = plan_tidy(main, base, docker.run, NOW)
    assert sorted(action.what for action in plan.actions) == sorted(
        f"merged worktree {path}" for path in (done, fresh, detached)
    )
    reasons = dict(line.split(": ", 1) for line in plan.kept)
    for path, why in [
        (dirty, "uncommitted or ignored work"),
        (busy, "running process"),
        (recent, "last 24 hours"),
        (locked, "locked"),
        (open_work, "not merged"),
        (partial, "not merged"),
    ]:
        assert why in reasons[str(path)]
    gone = next(a for a in plan.actions if a.what == f"merged worktree {done}")
    assert gone.commands[-1] == ["git", "worktree", "remove", str(done)]
    report = apply_plan(plan, main, docker.run)
    assert f"Cleanup removed merged worktree {done}" in report
    assert not any(path.exists() for path in (done, fresh, detached))
    assert not docker.objects["volume"]
    assert all(
        path.exists() for path in (dirty, busy, recent, locked, open_work, partial)
    )


def test_a_worktree_with_clean_submodules_goes_with_its_stack(
    tmp_path: Path,
) -> None:
    module = tmp_path / "module"
    init(module)
    (module / "part.txt").write_text("part\n")
    commit(module, "part")
    main = _project(tmp_path)
    git(
        main,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        str(module),
        "part",
    )
    commit(main, "add the part")
    done = _worktree(main, "done")
    _named(done, TASK_NAME)
    git(done, "-c", "protocol.file.allow=always", "submodule", "update", "--init", "-q")
    base = _land(main, "done")
    _idle(done)
    docker = FakeDocker()
    docker.busy = [tmp_path / "elsewhere"]
    docker.stack(TASK_NAME, done)
    plan = plan_tidy(main, base, docker.run, NOW)
    assert [action.what for action in plan.actions] == [f"merged worktree {done}"]
    assert plan.actions[0].commands[-1] == [
        "git",
        "worktree",
        "remove",
        "--force",
        str(done),
    ]
    apply_plan(plan, main, docker.run)
    assert not done.exists()
    assert all(not docker.objects[kind] for kind in ("container", "volume", "network"))


def test_no_lsof_answer_keeps_every_other_worktree(tmp_path: Path) -> None:
    main = _project(tmp_path)
    done = _worktree(main, "done")
    base = _land(main, "done")
    _idle(done)
    docker = FakeDocker()
    plan = plan_tidy(
        main,
        base,
        lambda command, cwd: (
            Ran(1, "") if command[0] == "lsof" else docker.run(command, cwd)
        ),
        NOW,
    )
    assert plan.actions == []
    assert plan.kept[0] == f"{done}: `lsof` gave no answer, so its use is unknown"


OLD_DIGEST = "sha256:" + "b" * 64
COMPOSE = "services:\n  server:\n    image: zzfake/server:{server}\n  db:\n    image: docker.io/zzfake/db@{db}\n"
USED = frozenset({"zzfake/server:1.8.0", f"zzfake/db@{DIGEST}"})


def _compose_history(main: Path) -> None:
    (main / "appwrite").mkdir()
    compose = main / "appwrite/docker-compose.yml"
    queue = "  queue:\n    image: zzold/queue:1.0\n"
    for server, db, extra in (
        ("1.4.0", OLD_DIGEST, queue),
        ("1.5.0", OLD_DIGEST, queue),
        ("1.6.0", OLD_DIGEST, queue),
        ("1.8.0", DIGEST, ""),
    ):
        compose.write_text(COMPOSE.format(server=server, db=db) + extra)
        commit(main, f"server {server}")


def test_only_old_tags_this_project_pinned_go_when_nothing_uses_them(
    tmp_path: Path,
) -> None:
    main = _project(tmp_path, COMPOSE_SCRIPT)
    _compose_history(main)
    other = _worktree(main, "upgrade", change=None)
    (other / "appwrite/docker-compose.yml").write_text(
        COMPOSE.format(server="1.5.0", db=DIGEST)
    )
    docker = FakeDocker()
    docker.images = [
        ("zzfake/server", "1.8.0", "<none>", "i1"),
        ("zzfake/server", "1.5.0", "<none>", "i2"),
        ("zzfake/server", "1.6.0", "<none>", "i3"),
        ("zzfake/server", "1.4.0", "<none>", "i4"),
        ("zzfake/db", "<none>", DIGEST, "i5"),
        ("zzfake/db", "<none>", OLD_DIGEST, "i6"),
        ("zzfake/db", "10.6", "<none>", "i7"),
        ("zzold/queue", "1.0", "<none>", "i8"),
    ]
    docker.used = {"zzfake/server:1.4.0"}
    plan = plan_tidy(main, "main", docker.run, used=USED)
    assert [action.what for action in plan.actions] == [
        "image zzfake/server:1.6.0 (10MB)",
        "image i6 (10MB)",
    ]
    report = apply_plan(plan, main, docker.run)
    assert report[:2] == [
        "Cleanup removed image zzfake/server:1.6.0 (10MB)",
        "Cleanup removed image i6 (10MB)",
    ]
    assert sorted(image[3] for image in docker.images) == [
        "i1",
        "i2",
        "i4",
        "i5",
        "i7",
        "i8",
    ]


def test_no_task_images_means_no_image_listing(tmp_path: Path) -> None:
    main = _project(tmp_path, COMPOSE_SCRIPT)
    _compose_history(main)
    docker = FakeDocker()
    assert plan_tidy(main, "main", docker.run) == worktree_cleanup.Plan(
        [], [], (main.resolve(),)
    )
    assert docker.calls == []


def test_a_supabase_project_reports_its_image_limit_without_a_docker_call(
    tmp_path: Path,
) -> None:
    main = _project(tmp_path)
    docker = FakeDocker()
    plan = plan_tidy(main, "main", docker.run)
    assert plan.kept == [worktree_cleanup.SUPABASE_LIMIT]
    assert docker.calls == []


def test_no_docker_answer_reports_the_images_as_not_checked(tmp_path: Path) -> None:
    main = _project(tmp_path, COMPOSE_SCRIPT)
    _compose_history(main)
    docker = FakeDocker()
    docker.down = True
    plan = plan_tidy(main, "main", docker.run, used=USED)
    assert plan.actions == []
    assert plan.kept[-1].startswith(
        "images: not checked, because Docker did not answer"
    )


def _browsers(browsers: Path) -> tuple[Path, Path]:
    pinned = browsers / f"chrome-headless-shell-{SHELL_VERSION}"
    old = browsers / "chrome-headless-shell-157.0.8000.1"
    for folder in (pinned, old):
        folder.mkdir(parents=True)
    return pinned, old


def test_cleanup_removes_old_browser_copies_and_names_each(
    tmp_path: Path,
    own_browsers: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    pinned, old = _browsers(own_browsers)
    monkeypatch.setattr(browser_engine, "running_commands", list)
    tidy(_project(tmp_path), "main", run=FakeDocker().run)
    assert pinned.is_dir()
    assert not old.exists()
    assert f"Cleanup removed old browser copy {old}" in capsys.readouterr().out


def test_cleanup_keeps_old_browsers_when_the_running_processes_are_unknown(
    tmp_path: Path,
    own_browsers: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _, old = _browsers(own_browsers)
    monkeypatch.setattr(browser_engine, "running_commands", lambda: None)
    tidy(_project(tmp_path), "main", run=FakeDocker().run)
    assert old.is_dir()
    assert (
        "Cleanup kept old browser copies: the running processes could not be listed"
        in capsys.readouterr().out
    )


def _merged_task(tmp_path: Path) -> tuple[Path, Path, str]:
    main = project(tmp_path)
    task = worktree(main, "task")
    base = land_by_rebase(main, "task")
    idle(task)
    return main, task, base


def test_uncommitted_work_keeps_the_worktree(tmp_path: Path) -> None:
    main, task, base = _merged_task(tmp_path)
    (task / "notes.txt").write_text("unsaved")
    plan = plan_for(main, base)
    assert plan.actions == []
    assert why_kept(plan, task) == "it holds uncommitted or ignored work: notes.txt"


def test_a_running_process_keeps_the_worktree(tmp_path: Path) -> None:
    main, task, base = _merged_task(tmp_path)
    plan = plan_for(main, base, busy=(task / "sub",))
    assert plan.actions == []
    assert why_kept(plan, task) == "a running process works in it"


HOLD_A_FILE = (
    "import sys; held = open(sys.argv[1]); print('open', flush=True); sys.stdin.read()"
)


def test_a_process_that_holds_a_file_open_keeps_the_worktree(tmp_path: Path) -> None:
    main, task, base = _merged_task(tmp_path)
    holder = subprocess.Popen(
        [sys.executable, "-c", HOLD_A_FILE, str(task / "app.txt")],
        cwd=tmp_path,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
    )
    try:
        assert holder.stdout is not None
        assert holder.stdout.readline().strip() == "open"
        plan = plan_tidy(main, base, now=NOW)
    finally:
        holder.kill()
        holder.wait()
    assert plan.actions == []
    assert why_kept(plan, task) == "a running process works in it"


def test_a_recent_session_keeps_the_worktree(tmp_path: Path) -> None:
    main, task, base = _merged_task(tmp_path)
    marks = task / ".hard-eng/sessions"
    marks.mkdir(parents=True)
    (marks / "now.json").write_text("{}")
    os.utime(marks / "now.json", (NOW - 3600, NOW - 3600))
    plan = plan_for(main, base)
    assert plan.actions == []
    assert why_kept(plan, task) == "a session used it in the last 24 hours"


def test_a_closed_problem_leaves_no_kept_file(tmp_path: Path) -> None:
    import failures

    main = project(tmp_path, ignore=".hard-eng/\n")
    task = worktree(main, "task")
    base = land_by_rebase(main, "task")
    failures.add_problem(task, "credential", "no signing key")
    idle(task)
    plan = plan_for(main, base)
    assert plan.actions == []
    assert why_kept(plan, task) == "it holds uncommitted or ignored work: .hard-eng/"
    failures.close_problem(task, 1)
    idle(task)
    assert [action.what for action in plan_for(main, base).actions] == [
        f"merged worktree {task}"
    ]


def test_a_locked_worktree_stays(tmp_path: Path) -> None:
    main, task, base = _merged_task(tmp_path)
    git(main, "worktree", "lock", str(task))
    plan = plan_for(main, base)
    assert plan.actions == []
    assert why_kept(plan, task) == "it is locked or gone"


def test_the_plan_names_what_stayed_and_why(tmp_path: Path) -> None:
    main, task, base = _merged_task(tmp_path)
    open_work = worktree(main, "open")
    idle(open_work)
    plan = plan_for(main, base)
    assert [action.what for action in plan.actions] == [f"merged worktree {task}"]
    assert plan.kept == [f"{open_work}: its branch is not merged"]
    lines = apply_plan(plan, main, FakeDocker().run)
    assert f"Cleanup kept {open_work}: its branch is not merged" in lines


def test_the_unattended_sweep_plans_no_image_removal(tmp_path: Path) -> None:
    main = _project(tmp_path, COMPOSE_SCRIPT)
    _compose_history(main)
    task = _worktree(main, "task", change=None)
    idle(task)
    docker = FakeDocker()
    docker.images = [("zzfake/server", "1.6.0", "<none>", "i3")]
    docker.busy = [tmp_path / "elsewhere"]
    with_images = plan_tidy(main, "main", docker.run, now=NOW)
    assert [action.what for action in with_images.actions] == [
        f"merged worktree {task}",
        "image zzfake/server:1.6.0 (10MB)",
    ]
    sweep = plan_tidy(main, "main", docker.run, now=NOW, images=False)
    assert [action.what for action in sweep.actions] == [f"merged worktree {task}"]


@pytest.mark.parametrize("dirty", [False, True], ids=["clean", "dirty"])
def test_the_unattended_sweep_protects_edits_in_the_update_checkout(
    tmp_path: Path, dirty: bool
) -> None:
    main = project(tmp_path)
    parked = tmp_path / "update"
    git(main, "worktree", "add", "-qb", "hard-eng/update", str(parked))
    if dirty:
        (parked / "edit.txt").write_text("Keep this edit\n")
    idle(parked)

    plan = plan_tidy(main, "main", runner(), now=NOW, images=False)
    expected: list[str] = [] if dirty else [f"merged worktree {parked}"]
    assert [action.what for action in plan.actions] == expected


def _make_ns_dir(root: Path, name: str, *, age_old: bool = False) -> Path:
    folder = root / name
    (folder / "run").mkdir(parents=True)
    if age_old:
        os.utime(folder / "run", (OLD, OLD))
        os.utime(folder, (OLD, OLD))
    return folder


def test_cleanup_sweeps_removed_worktree_and_stale_namespaces_and_keeps_staying(
    tmp_path: Path,
    own_browsers: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    del own_browsers
    main, task, base = _merged_task(tmp_path)
    idle(task, OLD)
    stay = worktree(main, "stay")
    (stay / "wip.txt").write_text("wip\n")
    locked_off = worktree(main, "locked-off")
    git(main, "worktree", "lock", str(locked_off))
    import shutil

    shutil.rmtree(locked_off)
    ns_root = tmp_path / "sock/namespaces"
    monkeypatch.setenv("AGENT_BROWSER_SOCKET_DIR", str(tmp_path / "sock"))
    monkeypatch.setattr(browser_engine, "running_commands", list)

    main_ns = _make_ns_dir(
        ns_root,
        browser_engine.checkout_namespace(main / ".hard-eng/browser"),
        age_old=True,
    )
    stay_ns = _make_ns_dir(
        ns_root,
        browser_engine.checkout_namespace(stay / ".hard-eng/browser"),
        age_old=True,
    )
    locked_ns = _make_ns_dir(
        ns_root,
        browser_engine.checkout_namespace(locked_off / ".hard-eng/browser"),
        age_old=True,
    )
    task_ns = _make_ns_dir(
        ns_root, browser_engine.checkout_namespace(task / ".hard-eng/browser")
    )
    stale_ns = _make_ns_dir(ns_root, "he-dead000002", age_old=True)

    real_worktrees = ship_actions.worktrees
    calls: list[Path] = []

    def spy_worktrees(root: Path) -> list[dict[str, str]]:
        calls.append(root)
        return real_worktrees(root)

    monkeypatch.setattr(ship_actions, "worktrees", spy_worktrees)
    docker = FakeDocker()
    docker.busy = [tmp_path / "elsewhere"]
    tidy(main, base, run=docker.run)
    assert calls.count(main) == 1
    out = capsys.readouterr().out
    assert main_ns.is_dir() and stay_ns.is_dir() and locked_ns.is_dir()
    assert not task_ns.exists() and not stale_ns.exists()
    assert f"Cleanup removed stale browser namespace {task_ns}" in out
    assert f"Cleanup removed stale browser namespace {stale_ns}" in out

    ps_calls: list[int] = []
    monkeypatch.setattr(
        browser_engine, "running_commands", lambda: ps_calls.append(1) or []
    )
    _make_ns_dir(ns_root, "he-dead000003", age_old=True)
    assert worktree_cleanup.tidy_worktrees(main, base) == 0
    assert ps_calls == []

    task2 = worktree(main, "task2")
    base2 = land_by_rebase(main, "task2")
    idle(task2, OLD)
    task2_ns = _make_ns_dir(
        ns_root, browser_engine.checkout_namespace(task2 / ".hard-eng/browser")
    )
    calls.clear()
    assert worktree_cleanup.tidy_worktrees(main, base2) == 1
    assert calls.count(main) == 1
    assert not task2_ns.exists()
    assert main_ns.is_dir() and stay_ns.is_dir() and locked_ns.is_dir()


def test_ship_cleanup_immediately_removes_task_worktree_recent_namespace(
    tmp_path: Path,
    own_browsers: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    del own_browsers
    root, task = tmp_path / "checkout", tmp_path / "task"
    init(root)
    (root / "app.txt").write_text("base\n")
    commit(root, "baseline")
    remote = add_origin(root)
    git(root, "worktree", "add", "-qb", "feature/ship", str(task))
    git(task, "push", "-q", "origin", "feature/ship")
    ns_root = tmp_path / "sock/namespaces"
    monkeypatch.setenv("AGENT_BROWSER_SOCKET_DIR", str(tmp_path / "sock"))
    monkeypatch.setattr(browser_engine, "running_commands", list)
    root_ns = _make_ns_dir(
        ns_root,
        browser_engine.checkout_namespace(root / ".hard-eng/browser"),
        age_old=True,
    )
    task_ns = _make_ns_dir(
        ns_root, browser_engine.checkout_namespace(task / ".hard-eng/browser")
    )
    head = git(task, "rev-parse", "HEAD").strip()
    ship_actions.cleanup(
        root,
        Shipment(
            task,
            task / "PLAN.md",
            "https://github.com/org/repo/pull/9",
            "org/repo",
            "origin",
            str(remote),
            "feature/ship",
            head,
            "main",
            head,
            "Merge",
        ),
    )
    assert not task.exists()
    assert not task_ns.exists()
    assert root_ns.is_dir()
