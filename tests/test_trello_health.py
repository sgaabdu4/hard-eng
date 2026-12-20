"""`check` refuses a stale checkout, lists merged cards left in Doing, and is never healthy while the error tracker holds unresolved issues."""

import http.server
import json
import threading
from pathlib import Path
from typing import ClassVar

import pytest
from conftest import commit, git
from test_trello_coordinator import first_cells, sections
from trello_fakes import (
    KEY,
    SKILL,
    TOKEN,
    Project,
    Result,
    ago,
    checklist,
    make_card,
    move_action,
    write_lease,
)
from trello_fixtures import (
    load_claim,
    load_health,
    load_mods,
    make_project,
    origin_of,
    serve_pulls,
)

mods = pytest.fixture(load_mods)
project = pytest.fixture(make_project)
TRACKER = {"url": "https://sentry.example", "organization": "acme", "project": "web"}


def pull(branch: str, hours: float, body: str = "") -> dict[str, object]:
    return {
        "number": 7,
        "url": "https://github.com/acme/web/pull/7",
        "title": "Fix the sign-in screen",
        "body": body,
        "headRefName": branch,
        "mergedAt": ago(hours),
    }


def test_check_refuses_hooks_older_than_the_base_branch(
    project: Project, tmp_path: Path
) -> None:
    (project.main / "hard-eng.gates.json").write_text(
        json.dumps({"shipping": {"base": "main"}})
    )
    (project.main / ".hooks").mkdir()
    (project.main / ".hooks/hard-eng.py").write_text("old = 1\n")
    commit(project.main, "Hard Eng release one")
    git(project.main, "push", "-q", "origin", "main")
    other = tmp_path / "other"
    git(tmp_path, "clone", "-q", str(origin_of(project)), str(other))
    (other / "notes.txt").write_text("not a hook\n")
    git(other, "-c", "user.name=O", "-c", "user.email=o@example.invalid", "add", ".")
    git(
        other,
        "-c",
        "user.name=O",
        "-c",
        "user.email=o@example.invalid",
        "commit",
        "-qm",
        "notes",
    )
    git(other, "push", "-q", "origin", "main")
    assert project.run("check").code == 0
    project.finish()

    (other / ".hooks/hard-eng.py").write_text("new = 2\n")
    git(
        other,
        "-c",
        "user.name=O",
        "-c",
        "user.email=o@example.invalid",
        "commit",
        "-qam",
        "release two",
    )
    git(other, "push", "-q", "origin", "main")
    refused = project.run("check")
    assert refused.code == 1
    assert ".hooks in this checkout is older than on origin/main" in str(
        refused.payload["error"]
    )
    git(project.main, "pull", "-q", "--no-rebase", "origin", "main")
    assert project.run("check").code == 0


def test_check_lists_cards_in_doing_whose_pr_merged_over_an_hour_ago(
    project: Project, monkeypatch: pytest.MonkeyPatch
) -> None:
    project.fake.cards = [
        make_card(4, "#4 Sign-in fix", "l-doing"),
        make_card(5, "#5 Menu", "l-doing"),
        make_card(6, "#6 Report", "l-doing"),
        make_card(8, "#8 Badge", "l-testing"),
        make_card(9, "#9 Reworked", "l-doing"),
    ]
    project.fake.actions = [
        move_action("a4", 4, "l-doing", 5),
        move_action("a9", 9, "l-doing", 1),
    ]
    project.fake.checklists = {
        "card4": checklist(
            ("i1", "Button shows", "complete"), ("i2", "Tested on phone", "incomplete")
        )
    }
    pulls = [
        pull("card4-sign-in", 2),
        pull("card5-menu", 0.5),
        pull("fix-report", 3, "Card: https://trello.com/c/sl6"),
        pull("card8-badge", 5),
        pull("card9-rework", 3),
    ]
    monkeypatch.setattr(load_health(), "merged_pulls", serve_pulls(pulls))
    result = project.run("check")
    assert result.code == 0, result.text
    merged = result.payload["mergedInDoing"]
    assert isinstance(merged, list)
    assert [(row["card"], row["openItems"]) for row in merged] == [
        ("4", ["Tested on phone"]),
        ("6", []),
    ]
    assert merged[0]["pull"] == "https://github.com/acme/web/pull/7"
    assert result.payload["healthy"] is False


def test_a_quiet_board_is_healthy_and_says_no_tracker_is_named(
    project: Project,
) -> None:
    result = project.run("check")
    assert result.code == 0, result.text
    assert result.payload["healthy"] is True
    assert result.payload["notChecked"] == ["Error tracker: trello.json names none"]
    assert result.payload["unresolvedErrors"] == []


@pytest.mark.parametrize(
    ("pages", "total", "healthy"),
    [([100, 4], 104, False), ([0], 0, True)],
    ids=["unresolved", "none-open"],
)
def test_unresolved_tracker_issues_block_a_healthy_report(
    project: Project,
    monkeypatch: pytest.MonkeyPatch,
    pages: list[int],
    total: int,
    healthy: bool,
) -> None:
    project.configure(errorTracker=TRACKER)
    (project.main / ".env.trello.local").write_text(
        f"TRELLO_KEY={KEY}\nTRELLO_TOKEN={TOKEN}\nSENTRY_ACCESS_TOKEN=tracker-token\n"
    )
    asked: list[str] = []

    def fetch(url: str, token: str) -> tuple[list[object], str]:
        assert token == "tracker-token"
        asked.append(url)
        size = pages[len(asked) - 1]
        following = f"{url}&cursor={len(asked)}" if len(asked) < len(pages) else ""
        return [{"id": str(n)} for n in range(size)], following

    monkeypatch.setattr(load_health(), "fetch_page", fetch)
    result = project.run("check")
    assert result.code == 0, result.text
    row = tracker_row(result)
    assert (row["project"], row["unresolved"], len(listed(row))) == (
        "acme/web",
        total,
        pages[0],
    )
    assert result.payload["healthy"] is healthy
    assert asked[0] == (
        "https://sentry.example/api/0/projects/acme/web/issues/?query=is%3Aunresolved&limit=100"
    )
    assert "tracker-token" not in result.text


def tracker_row(result: Result) -> dict[str, object]:
    rows = result.payload["unresolvedErrors"]
    assert isinstance(rows, list) and len(rows) == 1
    assert isinstance(rows[0], dict)
    return rows[0]


def listed(row: dict[str, object]) -> list[dict[str, object]]:
    issues = row["issues"]
    assert isinstance(issues, list)
    kept = [issue for issue in issues if isinstance(issue, dict)]
    assert len(kept) == len(issues)
    return kept


REGRESSED = {
    "id": "4501",
    "shortId": "WEB-3F",
    "title": "TypeError: checkout total is undefined",
    "firstSeen": "2026-11-02T09:00:00Z",
    "lastSeen": "2026-12-12T08:40:00Z",
    "count": "65",
    "substatus": "regressed",
}
ONGOING = REGRESSED | {
    "id": "4502",
    "shortId": "WEB-3G",
    "title": "Page stuck loading",
    "count": "3",
    "substatus": "ongoing",
}


def serve_issues(
    project: Project, monkeypatch: pytest.MonkeyPatch, issues: list[dict[str, str]]
) -> list[str]:
    project.configure(errorTracker=TRACKER)
    (project.main / ".env.trello.local").write_text(
        f"TRELLO_KEY={KEY}\nTRELLO_TOKEN={TOKEN}\nSENTRY_ACCESS_TOKEN=tracker-token\n"
    )
    asked: list[str] = []

    def fetch(url: str, _token: str) -> tuple[list[object], str]:
        asked.append(url)
        return list[object](issues), ""

    monkeypatch.setattr(load_health(), "fetch_page", fetch)
    return asked


def test_check_lists_each_open_issue_and_whether_it_came_back(
    project: Project, monkeypatch: pytest.MonkeyPatch
) -> None:
    asked = serve_issues(project, monkeypatch, [REGRESSED, ONGOING])
    result = project.run("check")
    assert result.code == 0, result.text
    assert result.payload["unresolvedErrors"] == [
        {
            "project": "acme/web",
            "unresolved": 2,
            "issues": [
                {
                    "id": "WEB-3F",
                    "title": "TypeError: checkout total is undefined",
                    "firstSeen": "2026-11-02T09:00:00Z",
                    "lastSeen": "2026-12-12T08:40:00Z",
                    "events": 65,
                    "cameBack": True,
                },
                {
                    "id": "WEB-3G",
                    "title": "Page stuck loading",
                    "firstSeen": "2026-11-02T09:00:00Z",
                    "lastSeen": "2026-12-12T08:40:00Z",
                    "events": 3,
                    "cameBack": False,
                },
            ],
        }
    ]
    assert len(asked) == 1


def test_an_unchanged_count_still_lists_each_open_issue(
    project: Project, monkeypatch: pytest.MonkeyPatch
) -> None:
    serve_issues(project, monkeypatch, [ONGOING])
    ids: list[list[object]] = []
    for _ in range(2):
        result = project.run("check")
        assert result.code == 0, result.text
        ids.append([issue["id"] for issue in listed(tracker_row(result))])
        assert project.run("finish", project.run_id).payload == {"finished": True}
    assert ids == [["WEB-3G"], ["WEB-3G"]]


def test_a_named_tracker_without_its_token_stops_check(project: Project) -> None:
    project.configure(errorTracker=TRACKER)
    result = project.run("check")
    assert result.code == 1
    assert "SENTRY_ACCESS_TOKEN" in str(result.payload["error"])


def down(_url: str, _token: str) -> tuple[list[object], str]:
    raise OSError("connection refused")


def endless(url: str, _token: str) -> tuple[list[object], str]:
    return [{"id": str(n)} for n in range(100)], f"{url}&cursor=next"


@pytest.mark.parametrize(
    ("fetch", "line"),
    [
        (down, "Error tracker: connection refused"),
        (
            endless,
            "Error tracker: The error tracker has more than 10000 unresolved issues",
        ),
    ],
    ids=["down", "past-the-page-limit"],
)
def test_an_unreadable_tracker_is_listed_and_never_healthy(
    project: Project, monkeypatch: pytest.MonkeyPatch, fetch: object, line: str
) -> None:
    project.configure(errorTracker=TRACKER)
    (project.main / ".env.trello.local").write_text(
        f"TRELLO_KEY={KEY}\nTRELLO_TOKEN={TOKEN}\nSENTRY_ACCESS_TOKEN=tracker-token\n"
    )
    monkeypatch.setattr(load_health(), "fetch_page", fetch)
    result = project.run("check")
    assert result.code == 0, result.text
    assert result.payload["healthy"] is False
    assert result.payload["notChecked"] == [line]


def test_the_health_reference_names_every_health_field(project: Project) -> None:
    result = project.run("check")
    reference = (SKILL / "references/commands.md").read_text()
    documented = first_cells(sections(reference)["`check` health"])
    assert documented == ["mergedInDoing", "unresolvedErrors", "notChecked", "healthy"]
    assert set(documented) <= set(result.payload)


class Recorder(http.server.BaseHTTPRequestHandler):
    seen: ClassVar[list[str | None]] = []
    target: ClassVar[str] = ""

    def do_GET(self) -> None:
        Recorder.seen.append(self.headers.get("Authorization"))
        if Recorder.target and self.path.startswith("/start"):
            self.send_response(302)
            self.send_header("Location", Recorder.target)
            self.end_headers()
            return
        body = json.dumps([{"id": "1"}, {"id": "2"}]).encode()
        self.send_response(200)
        self.send_header(
            "Link", '<https://tracker.example/next>; rel="next"; results="true"'
        )
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def test_a_tracker_page_reads_rows_and_next_link_and_a_redirect_to_another_host_drops_the_token(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    load_mods(monkeypatch)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Recorder)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    port = server.server_address[1]
    Recorder.seen.clear()
    Recorder.target = ""
    try:
        rows, following = load_health().fetch_page(
            f"http://127.0.0.1:{port}/page", "tracker-token"
        )
        assert (len(rows), following) == (2, "https://tracker.example/next")
        assert Recorder.seen == ["Bearer tracker-token"]
        Recorder.seen.clear()
        Recorder.target = f"http://localhost:{port}/moved"
        load_health().fetch_page(f"http://127.0.0.1:{port}/start", "tracker-token")
        assert Recorder.seen == ["Bearer tracker-token", None]
    finally:
        server.shutdown()
        server.server_close()


WRITES = {
    "comment": ("c1", "note.md"),
    "move": ("c1", "doing"),
    "label": ("c1", "add", "bug"),
    "upload": ("c1", "note.md"),
    "update": ("c1", "--name", "New"),
    "detach": ("c1", "a1"),
    "new": ("doing", "A card"),
    "member": ("c1", "add", "someone"),
    "tick": ("c1", "item"),
    "archive": ("c1", "--into", "c2"),
}
WORKER = "a worker reports to the coordinator"


def linked_worktree(project: Project, tmp_path: Path) -> Path:
    worktree = tmp_path / "worktree"
    git(project.main, "worktree", "add", "-q", str(worktree))
    for folder in (project.main, worktree):
        (folder / "note.md").write_text("Done.\n")
    return worktree


def test_board_writes_refuse_a_linked_worktree(
    project: Project, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.chdir(linked_worktree(project, tmp_path))
    assert set(WRITES) == set(project.mods.commands.WRITE_COMMANDS)
    for command, arguments in WRITES.items():
        refused = project.run(command, *arguments)
        assert refused.code == 1
        assert WORKER in str(refused.payload["error"]), command
        assert "main checkout, live --run id from check" in str(
            refused.payload["error"]
        )
    assert project.fake.calls == []
    project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
    for allowed in (("comment", "1", "note.md", "--dry-run"), ("card", "1")):
        assert project.run(*allowed).code == 0, allowed
    monkeypatch.chdir(project.main)
    assert project.write("comment", "1", "note.md").code == 0


def count_calls(
    monkeypatch: pytest.MonkeyPatch, target: object, name: str
) -> list[int]:
    real = getattr(target, name)
    seen = [0]

    def wrapped(*args: object, **kwargs: object) -> object:
        seen[0] += 1
        return real(*args, **kwargs)

    monkeypatch.setattr(target, name, wrapped)
    return seen


def test_check_reports_missing_or_empty_key_files_before_workers_start(
    project: Project,
) -> None:
    gates = {
        "browser": {
            "roles": {
                "staff": {
                    "url": "https://app.example/login",
                    "username_env": "STAFF_USER",
                    "password_env": "STAFF_PASS",
                    "env_file": ".env.staff.local",
                },
                "guest": {
                    "url": "https://app.example/login",
                    "username_env": "GUEST_USER",
                    "password_env": "GUEST_PASS",
                },
                "escaped": {
                    "url": "https://app.example/login",
                    "username_env": "BAD_USER",
                    "password_env": "BAD_PASS",
                    "env_file": "../outside.env",
                },
            }
        }
    }
    (project.main / "hard-eng.gates.json").write_text(json.dumps(gates))
    project.configure(keyFiles=[".env.app.local", ".env.staff.local"])
    (project.main / ".env.app.local").write_text("   \n")

    first = project.run("check")
    assert first.code == 0, first.text
    assert first.payload["healthy"] is False
    not_checked = first.payload["notChecked"]
    assert isinstance(not_checked, list)
    key_lines = [
        line for line in not_checked if isinstance(line, str) and "Key file" in line
    ]
    assert any(".env.staff.local" in line for line in key_lines), key_lines
    assert sum(".env.staff.local" in line for line in key_lines) == 1, key_lines
    assert any(".env.app.local" in line for line in key_lines), key_lines
    assert any("../outside.env" in line for line in key_lines), key_lines
    assert not any("guest" in line.lower() for line in key_lines), key_lines

    del gates["browser"]["roles"]["escaped"]
    (project.main / "hard-eng.gates.json").write_text(json.dumps(gates))
    (project.main / ".env.staff.local").write_text("STAFF_USER=a\nSTAFF_PASS=b\n")
    (project.main / ".env.app.local").write_text("API_KEY=1\n")
    project.finish()
    clean = project.run("check")
    assert clean.code == 0, clean.text
    assert clean.payload["healthy"] is True
    clean_not_checked = clean.payload["notChecked"]
    assert isinstance(clean_not_checked, list)
    assert not any(
        isinstance(line, str) and "Key file" in line for line in clean_not_checked
    )
    project.finish()

    for bad in (None, "not-a-list", [""], ["/etc/passwd"], ["../escape.env"]):
        project.configure(keyFiles=bad)
        refused = project.run("check")
        assert refused.code == 1, bad
        assert "keyFiles" in str(refused.payload["error"]), bad

    health_section = sections((SKILL / "references/commands.md").read_text())[
        "`check` health"
    ]
    assert "keyFiles" in health_section
    assert "browser.roles" in health_section


def test_check_key_file_permissions_role_names_and_single_gates_read(
    project: Project, monkeypatch: pytest.MonkeyPatch
) -> None:
    health_mod = load_health()
    real_read = health_mod.read_gates
    reads: list[Path] = []

    def counting_read(root: Path) -> dict[str, object]:
        reads.append(root)
        return dict(real_read(root))

    monkeypatch.setattr(health_mod, "read_gates", counting_read)
    locked_dir = project.main / "locked_dir"
    locked_dir.mkdir()
    locked_file = locked_dir / ".env.locked"
    locked_file.write_text("SECRET=1\n")
    gates = {
        "browser": {
            "roles": {
                "blank": {
                    "url": "https://app.example/login",
                    "username_env": "A",
                    "password_env": "B",
                    "env_file": "",
                },
                "null_role": {
                    "url": "https://app.example/login",
                    "username_env": "C",
                    "password_env": "D",
                    "env_file": None,
                },
            }
        }
    }
    (project.main / "hard-eng.gates.json").write_text(json.dumps(gates))
    project.configure(keyFiles=["locked_dir/.env.locked"])
    locked_dir.chmod(0o000)
    try:
        checked = project.run("check")
    finally:
        locked_dir.chmod(0o700)
    assert checked.code == 0, checked.text
    assert checked.payload["healthy"] is False
    assert len(reads) == 1
    not_checked = checked.payload["notChecked"]
    assert isinstance(not_checked, list)
    lines = [line for line in not_checked if isinstance(line, str)]
    assert any("browser.roles.blank.env_file" in line for line in lines), lines
    assert any("browser.roles.null_role.env_file" in line for line in lines), lines
    assert any("locked_dir/.env.locked could not be read" in line for line in lines), (
        lines
    )


def test_board_writes_require_a_live_run_id_in_the_main_checkout(
    project: Project, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    worktree = linked_worktree(project, tmp_path)
    project.fake.cards = [
        make_card(1, "#1 Card", "l-doing"),
        make_card(2, "#2 Other", "l-doing"),
    ]
    remote_calls = count_calls(monkeypatch, load_claim(), "remote_sha")
    assert set(WRITES) == set(project.mods.commands.WRITE_COMMANDS)
    for command, arguments in WRITES.items():
        want = (
            f"{command} runs only in the coordinator's run "
            "(main checkout, live --run id from check); "
            "a worker reports to the coordinator instead."
        )
        refused = project.run(command, *arguments)
        assert refused.code == 1, command
        assert str(refused.payload["error"]) == want
    assert project.run("comment", "1", "note.md", "--run", "missing-lease").code == 1
    assert project.fake.calls == []
    assert remote_calls[0] == 0

    assert project.run("check").code == 0
    run_id = project.run_id
    before_remote = remote_calls[0]
    assert project.run("comment", "1", "note.md", "--run", "wrong-id").code == 1
    assert remote_calls[0] == before_remote

    monkeypatch.chdir(worktree)
    calls = len(project.fake.calls)
    in_wt = project.run("comment", "1", "note.md", "--run", run_id)
    assert in_wt.code == 1
    assert "live --run id from check" in str(in_wt.payload["error"])
    assert len(project.fake.calls) == calls
    assert remote_calls[0] == before_remote
    for allowed in (
        ("probe",),
        ("card", "1"),
        ("download", "1"),
        ("comment", "1", "note.md", "--dry-run"),
    ):
        assert project.run(*allowed).code == 0, allowed

    monkeypatch.chdir(project.main)
    lease_reads = count_calls(monkeypatch, project.mods.state, "live_lease")
    assert project.run("comment", "1", "note.md", "--run", run_id).code == 0
    assert lease_reads[0] == 1

    write_lease(project, run_id, 31)
    before_remote = remote_calls[0]
    assert project.run("comment", "1", "note.md", "--run", run_id).code == 1
    assert remote_calls[0] == before_remote

    write_lease(project, run_id, 1)
    assert project.finish().payload == {"finished": True}
    before_remote = remote_calls[0]
    assert project.run("comment", "1", "note.md", "--run", run_id).code == 1
    assert remote_calls[0] == before_remote


def test_schedule_config_defaults_accepts_manual_and_refuses_invalid(
    project: Project,
) -> None:
    default_cfg = project.mods.config.load_config(project.main)
    assert default_cfg.schedule == "timer"
    assert default_cfg.schedule_configured is False

    for valid in ("manual", "timer"):
        project.configure(schedule=valid)
        loaded = project.mods.config.load_config(project.main)
        assert loaded.schedule == valid
        assert loaded.schedule_configured is True

    for invalid in (None, "daily", "", True, 42):
        project.configure(schedule=invalid)
        with pytest.raises(
            project.mods.api.TrelloError, match="schedule must be 'timer' or 'manual'"
        ):
            project.mods.config.load_config(project.main)


def test_probe_reports_schedule_and_trigger_registration(
    project: Project, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fake_home = tmp_path / "home"
    fake_home.mkdir()
    monkeypatch.setenv("HOME", str(fake_home))

    absent = project.run("probe")
    assert absent.code == 0, absent.text
    assert absent.payload["schedule"] == "timer"
    assert absent.payload["scheduleConfigured"] is False
    assert absent.payload["trigger"] == {"installed": False}

    descriptor = fake_home / ".config" / "trello-coordinator" / "trigger.json"
    descriptor.parent.mkdir(parents=True)
    descriptor.write_text("{broken json")
    assert project.run("probe").payload["trigger"] == {"installed": False}
    descriptor.write_text("[]")
    assert project.run("probe").payload["trigger"] == {"installed": False}

    app_dir = tmp_path / "trello-trigger"
    app_dir.mkdir()
    descriptor.write_text(
        json.dumps(
            {
                "name": "trello-trigger",
                "appDir": str(app_dir),
                "register": f"node {app_dir}/scripts/register-target.mjs",
                "appUrl": "https://trigger.example.test",
            }
        )
    )
    (app_dir / "targets.json").write_text("{bad")
    unregistered = project.run("probe")
    assert unregistered.payload["trigger"] == {
        "installed": True,
        "registered": False,
        "register": f"node {app_dir}/scripts/register-target.mjs",
        "appUrl": "https://trigger.example.test",
    }

    (app_dir / "targets.json").write_text(json.dumps({"not": "a list"}))
    assert project.run("probe").payload["trigger"] == {
        "installed": True,
        "registered": False,
        "register": f"node {app_dir}/scripts/register-target.mjs",
        "appUrl": "https://trigger.example.test",
    }

    descriptor.write_text(json.dumps({"appDir": str(app_dir)}))
    assert project.run("probe").payload["trigger"] == {"installed": False}

    descriptor.write_text(
        json.dumps(
            {
                "appDir": str(app_dir),
                "register": f"node {app_dir}/scripts/register-target.mjs",
            }
        )
    )
    assert project.run("probe").payload["trigger"] == {
        "installed": True,
        "registered": False,
        "register": f"node {app_dir}/scripts/register-target.mjs",
    }

    descriptor.write_text(
        json.dumps(
            {
                "name": "trello-trigger",
                "appDir": str(app_dir),
                "register": f"node {app_dir}/scripts/register-target.mjs",
                "appUrl": "https://trigger.example.test",
            }
        )
    )
    (app_dir / "targets.json").write_text(
        json.dumps(
            [
                {"id": "skip", "projectPath": "   "},
                {"id": "other", "projectPath": str(tmp_path / "other-repo")},
                {"id": "this", "projectPath": str(project.main)},
            ]
        )
    )
    project.configure(schedule="manual")
    commit(project.main, "manual schedule")
    worktree = linked_worktree(project, tmp_path)
    monkeypatch.chdir(worktree)
    registered = project.run("probe")
    assert registered.code == 0, registered.text
    assert registered.payload["schedule"] == "manual"
    assert registered.payload["scheduleConfigured"] is True
    assert registered.payload["trigger"] == {
        "installed": True,
        "registered": True,
        "register": f"node {app_dir}/scripts/register-target.mjs",
        "appUrl": "https://trigger.example.test",
    }
