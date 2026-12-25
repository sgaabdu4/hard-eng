"""What travels in the claim and what a refused push shows."""

import importlib
import subprocess

from trello_board import claim
from fakes import Project
from harness import CLAIM_REF, Case, claim_commit, drop_claim, enter, git, origin_of, private_remote, run_and_remember, second_machine

def refuse_pushes(project: Project) -> None:
    hook = origin_of(project) / "hooks/pre-receive"
    hook.write_text(
        "#!/bin/sh\necho 'error: File check.log exceeds the file size limit' >&2\n"
        "exit 1\n"
    )
    hook.chmod(0o755)


def add_old_files(project: Project, files: dict[str, str]) -> None:
    origin = origin_of(project)
    rows = git(origin, "ls-tree", CLAIM_REF).splitlines()
    for name, content in files.items():
        blob = subprocess.check_output(
            ["git", "hash-object", "-w", "--stdin"],
            cwd=origin,
            input=content,
            text=True,
        ).strip()
        rows.append(f"100644 blob {blob}\t{name}")
    tree = subprocess.check_output(
        ["git", "mktree"], cwd=origin, input="\n".join(rows) + "\n", text=True
    ).strip()
    identity = ("-c", "user.name=Old Holder", "-c", "user.email=old@invalid")
    old = git(origin, *identity, "commit-tree", tree, "-m", "Coordinator claim")
    git(origin, "update-ref", CLAIM_REF, old)


class ClaimFiles(Case):
    def test_only_the_named_memory_files_travel_in_the_claim(self):
        monkeypatch = self.patch
        tmp_path = self.tmp
        project = self.project
        monkeypatch.setattr(claim, "is_private", private_remote)
        drop_claim(project)
        (project.state / "check.log").write_text("worker check output\n" * 100_000)
        (project.state / "worker-notes.md").write_text("a worker's own note\n")
        run_and_remember(self, project)
        names = git(origin_of(project), "ls-tree", "--name-only", CLAIM_REF).split()
        assert sorted(names) == ["handover.md", "holder", "posted.log", "state.json"]

        add_old_files(project, {"worker-notes.md": "old note\n", "old.log": "old\n"})
        other = enter(monkeypatch, second_machine(project))
        other.state.mkdir(parents=True)
        (other.state / "worker-notes.md").write_text("this machine's note\n")
        moved = other.run("takeover")
        assert moved.code == 0, moved.text
        assert moved.payload["memoryRestored"] is True
        for name in ("handover.md", "posted.log", "state.json"):
            assert (other.state / name).read_text() == (project.state / name).read_text()
        assert (other.state / "worker-notes.md").read_text() == "this machine's note\n"
        assert not (other.state / "old.log").exists()
        names = git(origin_of(project), "ls-tree", "--name-only", CLAIM_REF).split()
        assert sorted(names) == ["handover.md", "holder", "posted.log", "state.json"]

    def test_a_refused_claim_push_shows_the_git_refusal(self):
        monkeypatch = self.patch
        tmp_path = self.tmp
        project = self.project
        monkeypatch.setattr(claim, "is_private", private_remote)
        drop_claim(project)
        run_and_remember(self, project)
        held = claim_commit(project)
        refuse_pushes(project)
        assert project.run("check").code == 0
        (project.state / "handover.md").write_text("a newer note\n")
        refused = project.finish()
        assert refused.code == 1
        error = str(refused.payload["error"])
        assert "origin refused the claim push" in error
        assert "exceeds the file size limit" in error
        assert claim_commit(project) == held

    def test_a_refused_first_claim_shows_the_git_refusal(self):
        project = self.project
        drop_claim(project)
        refuse_pushes(project)
        refused = project.run("check")
        assert refused.code == 1
        error = str(refused.payload["error"])
        assert "The coordinator claim could not be taken" in error
        assert "exceeds the file size limit" in error

    def test_a_failed_claim_read_shows_the_git_text(self):
        project = self.project
        place = importlib.import_module("trello_board.secrets").locate(project.main)
        with self.raises(claim.TrelloError, match="claim commit: fatal: .*1{40}"):
            claim.plumbing(place, "cat-file", "blob", "1" * 40)
        drop_claim(project)
        with self.raises(claim.TrelloError, match="couldn't find remote ref"):
            claim.fetch_commit(place, "1" * 40)
