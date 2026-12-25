"""Old copies, merged cards, the error tracker and key files."""

from pathlib import Path
import shutil
import subprocess
import sys
from typing import ClassVar
import http.server
import json
import threading

from trello_board import claim, health
from fakes import ADD_ON, KEY, Project, Result, TOKEN, ago, checklist, make_card, move_action, modules, write_lease
from harness import Case, Patch, commit, git, origin_of, parametrize, serve_pulls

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
    project: Project, monkeypatch: Patch, issues: list[dict[str, str]]
) -> list[str]:
    project.configure(errorTracker=TRACKER)
    (project.main / ".env.trello.local").write_text(
        f"TRELLO_KEY={KEY}\nTRELLO_TOKEN={TOKEN}\nSENTRY_ACCESS_TOKEN=tracker-token\n"
    )
    asked: list[str] = []

    def fetch(url: str, _token: str) -> tuple[list[object], str]:
        asked.append(url)
        return list[object](issues), ""

    monkeypatch.setattr(health, "fetch_page", fetch)
    return asked


def down(_url: str, _token: str) -> tuple[list[object], str]:
    raise OSError("connection refused")


def endless(url: str, _token: str) -> tuple[list[object], str]:
    return [{"id": str(n)} for n in range(100)], f"{url}&cursor=next"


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


def count_calls(
    monkeypatch: Patch, target: object, name: str
) -> list[int]:
    real = getattr(target, name)
    seen = [0]

    def wrapped(*args: object, **kwargs: object) -> object:
        seen[0] += 1
        return real(*args, **kwargs)

    monkeypatch.setattr(target, name, wrapped)
    return seen


class Health(Case):
    def test_check_refuses_an_add_on_older_than_the_base_branch(self):
        project = self.project
        copy = project.main / ".agents/skills/trello-coordinator"
        shutil.copytree(ADD_ON / "scripts", copy / "scripts")
        commit(project.main, "add-on release one")
        git(project.main, "push", "-q", "origin", "main")
        self.patch.setattr(health, "add_on_folder", lambda: copy.resolve())
        other = self.tmp / "other"
        git(self.tmp, "clone", "-q", str(origin_of(project)), str(other))
        git(other, "config", "user.name", "O")
        git(other, "config", "user.email", "o@example.invalid")
        (other / "notes.txt").write_text("not the add-on\n")
        commit(other, "notes")
        git(other, "push", "-q", "origin", "main")
        assert project.run("check").code == 0
        project.finish()

        (other / ".agents/skills/trello-coordinator/scripts/trello.py").write_text("new = 2\n")
        commit(other, "add-on release two")
        git(other, "push", "-q", "origin", "main")
        refused = project.run("check")
        assert refused.code == 1
        assert (
            ".agents/skills/trello-coordinator in this checkout is older than on origin/main"
            in str(refused.payload["error"])
        )
        installed = subprocess.run(
            [sys.executable, "-I", "-B", str(copy / "scripts/trello.py"), "check"],
            cwd=project.main,
            capture_output=True,
            text=True,
            check=False,
        )
        assert installed.returncode == 1, installed.stderr
        assert "is older than on origin/main" in json.loads(installed.stdout)["error"]
        git(project.main, "pull", "-q", "--no-rebase", "origin", "main")
        assert project.run("check").code == 0

    def test_check_refuses_when_the_base_branch_is_unknown(self):
        project = self.project
        self.patch.setattr(health, "add_on_folder", lambda: project.main.resolve())
        git(project.main, "remote", "set-head", "origin", "--delete")
        refused = project.run("check")
        assert refused.code == 1
        assert "name the base branch" in str(refused.payload["error"])
        project.configure(base="main")
        assert project.run("check").code == 0

    def test_check_lists_cards_in_doing_whose_pr_merged_over_an_hour_ago(self):
        monkeypatch = self.patch
        project = self.project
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
        monkeypatch.setattr(health, "merged_pulls", serve_pulls(pulls))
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

    def test_a_quiet_board_is_healthy_and_says_no_tracker_is_named(self):
        project = self.project
        result = project.run("check")
        assert result.code == 0, result.text
        assert result.payload["healthy"] is True
        assert result.payload["notChecked"] == ["Error tracker: trello.json names none"]
        assert result.payload["unresolvedErrors"] == []

    @parametrize(
        ("pages", "total", "healthy"),
        [([100, 4], 104, False), ([0], 0, True)],
        ids=["unresolved", "none-open"],
    )
    def test_unresolved_tracker_issues_block_a_healthy_report(self, pages, total, healthy):
        monkeypatch = self.patch
        project = self.project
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

        monkeypatch.setattr(health, "fetch_page", fetch)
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

    def test_check_lists_each_open_issue_and_whether_it_came_back(self):
        monkeypatch = self.patch
        project = self.project
        asked = serve_issues(project, monkeypatch, [REGRESSED, ONGOING])
        result = project.run("check")
        assert result.code == 0, result.text
        assert result.payload["unresolvedErrors"] == [
            {
                "project": "acme/web",
                "unresolved": 2,
                "unowned": 2,
                "issues": [
                    {
                        "id": "WEB-3F",
                        "title": "TypeError: checkout total is undefined",
                        "firstSeen": "2026-11-02T09:00:00Z",
                        "lastSeen": "2026-12-12T08:40:00Z",
                        "events": 65,
                        "cameBack": True,
                        "owner": "",
                        "reopen": False,
                    },
                    {
                        "id": "WEB-3G",
                        "title": "Page stuck loading",
                        "firstSeen": "2026-11-02T09:00:00Z",
                        "lastSeen": "2026-12-12T08:40:00Z",
                        "events": 3,
                        "cameBack": False,
                        "owner": "",
                        "reopen": False,
                    },
                ],
            }
        ]
        assert len(asked) == 1

    def test_an_unchanged_count_still_lists_each_open_issue(self):
        monkeypatch = self.patch
        project = self.project
        serve_issues(project, monkeypatch, [ONGOING])
        ids: list[list[object]] = []
        for _ in range(2):
            result = project.run("check")
            assert result.code == 0, result.text
            ids.append([issue["id"] for issue in listed(tracker_row(result))])
            assert project.run("finish", project.run_id).payload == {"finished": True}
        assert ids == [["WEB-3G"], ["WEB-3G"]]

    def test_an_open_issue_with_no_owner_stays_listed_while_the_count_is_unchanged(self):
        project = self.project
        project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        serve_issues(project, self.patch, [REGRESSED, ONGOING])
        (project.state / "handover.md").write_text("- WEB-3F card 1: worker running\n")
        for _ in range(2):
            result = project.run("check")
            assert result.code == 0, result.text
            row = tracker_row(result)
            assert (row["unresolved"], row["unowned"]) == (2, 1)
            assert [(i["id"], i["owner"]) for i in listed(row)] == [("WEB-3F", "1"), ("WEB-3G", "")]
            assert result.payload["healthy"] is False
            project.finish()

    @parametrize(
        "line, owner, reopen",
        [
            ("WEB-3F card 1: worker running", "1", True),
            ("WEB-3F card 1: worker running; seen 2026-12-12T08:40:00Z", "1", False),
            ("WEB-3F → card 1: resolved, seen 2026-12-01T00:00:00Z", "1", True),
            ("WEB-3F card #1: fix is live, waits for the resolve", "1", True),
            ("WEB-3F card 9: worker running", "", False),
            ("WEB-3F waits for capacity", "", False),
            ("WEB-3FF card 1: another issue", "", False),
        ],
    )
    def test_a_returning_issue_reopens_the_card_of_its_owner(self, line, owner, reopen):
        project = self.project
        project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        serve_issues(project, self.patch, [REGRESSED])
        (project.state / "handover.md").write_text(f"{line}\n")
        result = project.run("check")
        assert result.code == 0, result.text
        (issue,) = listed(tracker_row(result))
        self.assertEqual((issue["owner"], issue["reopen"]), (owner, reopen))

    def test_an_issue_that_never_came_back_is_not_reopened(self):
        project = self.project
        project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        serve_issues(project, self.patch, [ONGOING])
        (project.state / "handover.md").write_text("WEB-3G card 1: worker running\n")
        (issue,) = listed(tracker_row(project.run("check")))
        self.assertEqual((issue["owner"], issue["reopen"]), ("1", False))

    def test_a_named_tracker_without_its_token_stops_check(self):
        project = self.project
        project.configure(errorTracker=TRACKER)
        result = project.run("check")
        assert result.code == 1
        assert "SENTRY_ACCESS_TOKEN" in str(result.payload["error"])

    @parametrize(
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
    def test_an_unreadable_tracker_is_listed_and_never_healthy(self, fetch, line):
        monkeypatch = self.patch
        project = self.project
        project.configure(errorTracker=TRACKER)
        (project.main / ".env.trello.local").write_text(
            f"TRELLO_KEY={KEY}\nTRELLO_TOKEN={TOKEN}\nSENTRY_ACCESS_TOKEN=tracker-token\n"
        )
        monkeypatch.setattr(health, "fetch_page", fetch)
        result = project.run("check")
        assert result.code == 0, result.text
        assert result.payload["healthy"] is False
        assert result.payload["notChecked"] == [line]

    def test_a_tracker_page_reads_rows_and_next_link_and_a_redirect_to_another_host_drops_the_token(self):
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Recorder)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        port = server.server_address[1]
        Recorder.seen.clear()
        Recorder.target = ""
        try:
            rows, following = health.fetch_page(
                f"http://127.0.0.1:{port}/page", "tracker-token"
            )
            assert (len(rows), following) == (2, "https://tracker.example/next")
            assert Recorder.seen == ["Bearer tracker-token"]
            Recorder.seen.clear()
            Recorder.target = f"http://localhost:{port}/moved"
            health.fetch_page(f"http://127.0.0.1:{port}/start", "tracker-token")
            assert Recorder.seen == ["Bearer tracker-token", None]
        finally:
            server.shutdown()
            server.server_close()

    def test_check_refuses_a_linked_worktree(self):
        project = self.project
        assert project.run("check").code == 0
        project.finish()
        self.patch.chdir(linked_worktree(project, self.tmp))
        refused = project.run("check")
        assert refused.code == 1
        assert f"start the coordinator in {project.main}" in str(refused.payload["error"])

    def test_board_writes_refuse_a_linked_worktree(self):
        monkeypatch = self.patch
        tmp_path = self.tmp
        project = self.project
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

    def test_check_reports_missing_or_empty_key_files_before_workers_start(self):
        project = self.project
        project.configure(keyFiles=[".env.app.local", ".env.staff.local", ".env.app.local"])
        (project.main / ".env.app.local").write_text("   \n")
        first = project.run("check")
        assert first.code == 0, first.text
        assert first.payload["healthy"] is False
        lines = [line for line in first.payload["notChecked"] if "Key file" in line]
        assert lines == [
            "Key file: .env.app.local is empty",
            "Key file: .env.staff.local is missing",
        ]
        (project.main / ".env.staff.local").write_text("STAFF_USER=a\n")
        (project.main / ".env.app.local").write_text("API_KEY=1\n")
        project.finish()
        clean = project.run("check")
        assert clean.code == 0, clean.text
        assert clean.payload["healthy"] is True
        project.finish()
        for bad in (None, "not-a-list", [""], ["/etc/passwd"], ["../escape.env"]):
            project.configure(keyFiles=bad)
            refused = project.run("check")
            assert refused.code == 1, bad
            assert "keyFiles" in str(refused.payload["error"]), bad

    def test_a_key_file_that_cannot_be_read_or_leaves_the_repository_is_reported(self):
        project = self.project
        (project.main / "loop.env").symlink_to("loop.env")
        (self.tmp / "outside.env").write_text("A=1\n")
        (project.main / "out.env").symlink_to(self.tmp / "outside.env")
        project.configure(keyFiles=["loop.env", "out.env"])
        checked = project.run("check")
        assert checked.code == 0, checked.text
        assert checked.payload["healthy"] is False
        lines = [line for line in checked.payload["notChecked"] if "Key file" in line]
        assert lines == [
            "Key file: loop.env could not be read",
            "Key file: out.env points outside the repository",
        ]

    def test_board_writes_require_a_live_run_id_in_the_main_checkout(self):
        monkeypatch = self.patch
        tmp_path = self.tmp
        project = self.project
        worktree = linked_worktree(project, tmp_path)
        project.fake.cards = [
            make_card(1, "#1 Card", "l-doing"),
            make_card(2, "#2 Other", "l-doing"),
        ]
        remote_calls = count_calls(monkeypatch, claim, "remote_sha")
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

    def test_schedule_config_defaults_accepts_manual_and_refuses_invalid(self):
        project = self.project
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
            with self.raises(
                project.mods.api.TrelloError, match="schedule must be 'timer' or 'manual'"
            ):
                project.mods.config.load_config(project.main)

    def test_probe_reports_schedule_and_trigger_registration(self):
        monkeypatch = self.patch
        tmp_path = self.tmp
        project = self.project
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

    @parametrize("seen", ["2026-13-45T10:00Z", "2026-12-12T25:00Z", "2026-02-30T10:00"])
    def test_a_bad_time_in_the_handover_reads_as_no_time(self, seen):
        project = self.project
        serve_issues(project, self.patch, [REGRESSED])
        project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        project.state.mkdir(parents=True, exist_ok=True)
        (project.state / "handover.md").write_text(f"WEB-3F card 1: waits for the resolve, seen {seen}\n")
        result = project.run("check")
        self.assertEqual(result.code, 0, result.text)
        self.assertTrue(listed(tracker_row(result))[0]["reopen"])

    def test_a_handover_that_is_no_text_stops_check_and_ends_the_lease(self):
        project = self.project
        serve_issues(project, self.patch, [REGRESSED])
        project.state.mkdir(parents=True, exist_ok=True)
        (project.state / "handover.md").write_bytes(b"card 1 \xff\xfe\n")
        result = project.run("check")
        self.assertEqual(result.code, 1, result.text)
        self.assertIn("handover.md", str(result.payload["error"]))
        self.assertFalse((project.state / "lease").exists())
