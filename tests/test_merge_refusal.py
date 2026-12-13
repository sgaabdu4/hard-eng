"""A merge goes through ship: the shell hook and the Codex rule file refuse every other route."""

import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path
from unittest.mock import Mock

import merge_guard
import pytest
import ship_actions
import shipping
from conftest import SOURCE, git, init
from test_ship_routes import develop_policy
from test_shipping import (
    _PR_URL,
    FakeGitHub,
    Fixture,
    _check,
    _contexts,
    _fixture,
    _patch_gh,
    _pull,
    _review,
    _run,
)

HOOK = SOURCE / ".hooks/polling.py"
HEAD = "d" * 40


def hook(payload: dict[str, object]) -> str:
    return subprocess.run(
        [sys.executable, str(HOOK)],
        input=json.dumps(payload),
        capture_output=True,
        text=True,
        check=True,
    ).stdout


def bash(repo: Path, command: str, **extra: object) -> dict[str, object]:
    return {
        "tool_name": "Bash",
        "cwd": str(repo),
        "tool_input": {"command": command, **extra},
    }


def record_ship(repo: Path, number: int, head: str, method: str) -> None:
    folder = repo / ".git/hard-eng/ship"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / f"{number}.json").write_text(
        json.dumps(
            {
                "head": head,
                "method": method,
                "result": "passed",
                "time": "2026-11-17T10:00:00Z",
            }
        )
    )


@pytest.fixture
def repo(tmp_path: Path) -> Path:
    root = tmp_path / "project"
    init(root)
    (root / "a.txt").write_text("a\n")
    git(root, "add", ".")
    git(root, "commit", "-qm", "first")
    return root


REFUSED = [
    "gh pr merge 12 --rebase",
    "gh pr merge 12 --rebase --match-head-commit " + "e" * 40,
    "gh pr merge --rebase",
    "gh pr merge feature-branch --rebase --match-head-commit " + HEAD,
    "gh pr merge 12 --rebase && echo done",
    "cd /tmp && gh pr merge 12 --rebase",
    "bash -c 'gh pr merge 12 --rebase'",
    "/opt/homebrew/bin/gh pr merge https://github.com/o/r/pull/12 --rebase",
    "gh api -X PUT repos/o/r/pulls/12/merge",
    "gh api --method PUT /repos/o/r/pulls/12/merge -f merge_method=rebase",
    "gh api graphql -f query='mutation { mergePullRequest(input: {pullRequestId: \"x\"}) { clientMutationId } }'",
    "gh -R o/r pr merge 12 --rebase",
    "gh --repo o/r pr merge 12 --rebase",
    "gh pr --repo o/r merge 12 --rebase",
    "gh pr -R o/r merge 12 --rebase",
    "N=12; gh api -X PUT repos/o/r/pulls/$N/merge",
    "gh api graphql -F query=@m.graphql",
    "gh api graphql -F query=@- < m.graphql",
    "gh api graphql -f query=@m.graphql",
    "gh api graphql --input q.json",
    "GH pr merge 12 --rebase",
    "gh pr mer\\\nge 12 --rebase",
    "gh pr mer{g..g}e 12 --rebase",
    "gh pr $'\\x6d'erge 12 --rebase",
    "gh api -X POST repos/o/r/merges -f base=develop -f head=feature",
    "gh api graphql -f query='mutation { mergeBranch(input: {}) { clientMutationId } }'",
    "gh api graphql -f query='mutation { enqueuePullRequest(input: {}) { clientMutationId } }'",
    "gh alias set ship-it 'pr merge' && gh ship-it 12",
    "echo 12 | xargs gh pr merge --rebase",
    "eval 'gh pr merge 12 --rebase'",
    "python3 -c \"import subprocess; subprocess.run(['gh', 'pr', 'merge', '12'])\"",
    "node -e \"require('child_process').execSync('gh pr merge 12')\"",
    "f(){ gh pr merge 12 --rebase; }; f",
    "{ gh pr merge 12 --rebase; }",
    "if true; then gh pr merge 12 --rebase; fi",
    "for n in 12; do gh pr merge $n --rebase; done",
    "! gh pr merge 12 --rebase",
    "G=gh; $G pr merge 12 --rebase",
    "echo 'gh pr merge 12 --rebase' | bash",
    "command gh pr merge 12 --rebase --match-head-commit " + HEAD,
    'sh -c "gh pr merge 12 --rebase"',
    'bash -c "gh pr merge 12 --rebase"',
    "env gh pr merge 12 --rebase --match-head-commit " + HEAD,
    "gh --repo=o/r pr merge 12 --rebase --match-head-commit " + HEAD,
    "gh pr 'me'rge 12 --rebase",
    'gh pr "mer"ge 12 --rebase',
    "g'h' pr merge 12 --rebase",
    "gh pr me\\rge 12 --rebase",
    "bash <<< 'gh pr merge 12 --rebase'",
    "bash -c -- 'gh pr merge 12 --rebase'",
    "echo `gh pr merge 12`",
    "nice gh pr merge 12 --rebase",
    "timeout 60 gh pr merge 12 --rebase",
    "caffeinate -i gh pr merge 12 --rebase",
    "xargs -n1 gh pr merge --rebase < f",
    "echo 12 | xargs -I{} gh pr merge {} --rebase",
    "P=pulls/12/merge; gh api -X PUT repos/o/r/$P",
    "gh alias import merge-aliases.yml",
    "gh pr merge 12 --rebase --admin --match-head-commit " + HEAD,
    "gh pr merge 12 --rebase --auto --match-head-commit " + HEAD,
    "GH_REPO=o/r gh pr merge 12 --rebase --match-head-commit " + HEAD,
    "gh pr merge 12 --rebase --match-head-commit " + HEAD + " && echo ok",
    "gh pr $(echo merge) 12 --rebase",
    "gh pr `echo merge` 12 --rebase",
    "gh $(echo pr) merge 12 --rebase",
    "gh api -X PUT repos/o/r/pulls/12/$(echo merge)",
    "$(which gh) pr merge 12 --rebase",
    "`which gh` pr merge 12 --rebase",
    '"$(which gh)" pr merge 12 --rebase',
    "$(command -v gh) pr merge 12 --rebase",
    "find . -maxdepth 0 -exec gh pr merge 12 --rebase \\;",
    "arch -arm64 gh pr merge 12 --rebase",
    "script -q /dev/null gh pr merge 12 --rebase",
    "git -c alias.x='!gh pr merge 12 --rebase' x",
    "source <(echo gh pr merge 12 --rebase)",
    "alias m='gh pr merge'\nm 12 --rebase",
    "shopt -s expand_aliases; alias m='gh pr merge'\nm 12 --rebase",
    'gh api graphql -f query="$(cat m.graphql)"',
    'gh api graphql -F query="$(<m.graphql)"',
    "Q='mutation{mergePullRequest(x)}'; gh api graphql -f query=\"$Q\"",
    "echo gh pr merge 12",
    "/usr/bin/time gh pr merge 12 --rebase",
    "gh api repos/o/r/pulls/12/$(echo merge) -X PUT",
    'gh api graphql --field=query="$(cat m.graphql)"',
    'gh api graphql -fquery="$(cat m.graphql)"',
    "Q='mutation{mergePullRequest(x)}'; gh api graphql --field=query=\"$Q\"",
    "git config alias.m '!gh pr merge'",
    "git config --global alias.m '!gh pr merge'",
    "git config alias.m '!gh pr merge'; git m 12 --rebase",
    'gh api graphql -f a="x\\"\'" -f query="$Q"',
    "echo $'\\'' ; gh pr merge 12 --rebase\necho '",
    "$'\\x67'h pr merge 12 --rebase",
    'echo "$(gh pr merge 12 --rebase)"',
    "bash <<'EOF'\ngh pr merge 12 --rebase\nEOF",
    "echo \"$($'\\x67h' pr $'\\x6derge' 12)\"",
    "echo \"`$'\\x67h' pr merge 12`\"",
    "cat <<EOF\n$($'\\x67h' pr merge 12)\nEOF",
    'echo "$(echo \\) ; gh pr merge 12)"',
    'echo "$(case x in x) gh pr merge 12;; esac)"',
    'echo "$(echo hi # )\ngh pr merge 12)"',
    'x=a; echo "$(echo ${x%)} ; gh pr merge 12)"',
    "cat <<EOF\n\\\"'$(gh pr merge 12)'\\\"\nEOF",
    'gh api --hostname github.com "$EP" --input body.json',
    'gh api --input body.json "$EP"',
]
ALLOWED = [
    "gh pr view 12",
    "git merge main",
    'git commit -m "merge notes"',
    "gh api repos/o/r/pulls/12",
    "gh pr view 12 --json mergeStateStatus,mergeCommit",
    'gh pr create --dry-run --body "Undo: revert the merge commit"',
    "gh pr comment 12 --body-file ready-to-merge.md",
    "rg -n 'gh pr merge' .hooks",
    "gh pr checks 12; git merge --ff-only origin/develop",
    "gh run list --branch merge-queue",
    'gh pr view 12 --json "mergeStateStatus"',
    "ls",
    "gh -R o/r pr view 12",
    "gh api graphql -f query='query { viewer { login } }'",
    "python3 -c 'print(1)'",
    "gh alias list",
    "echo 12 | xargs echo",
    'gh pr create --dry-run --title "Merge the guard" --body-file body.md',
    "gh pr view 12 --json mergeStateStatus,mergeable",
    "grep -rn 'gh pr merge' docs",
    "gh pr list --search 'merge guard'",
    "gh issue create --title 'merge guard misses a form' --body 'see the merge hook'",
    "gh pr edit 12 --title 'Merge with ship'",
    'gh pr create --dry-run --base develop --head feature/merge-guard --title "x" --body "y"',
    "gh pr view 12 --json title -q .title",
    "gh api repos/o/r/pulls/12 --jq '.mergeable'",
    "gh pr checks 12 --watch=false",
    "git log --oneline | grep -i merge; gh pr view 12",
    "gh pr view 12 > merge.txt",
    "gh run view 123 --log | grep merge",
    'git commit -m "$(cat msg.txt)" && gh pr view 12',
    "gh search prs 'merge' --repo o/r",
    "python3 .hooks/hard-eng.py ship --pr https://github.com/o/r/pull/12 --stage merge",
    'gh run view "$RUN" --log-failed',
    'gh pr view "$PR" --json state',
    'gh release create "v${VERSION}" dist/app.zip --notes-file notes.md',
    'gh api graphql -f query=\'query{repository(owner:"o",name:"r"){pullRequest(number:1){mergeable merged}}}\'',
    "gh api repos/o/r/pulls/12 --jq .merged",
    "man gh",
    "which gh",
    "gh api repos/{owner}/{repo}/pulls/12/comments",
    'gh api "repos/$REPO/pulls/$PR" --jq .body',
    "gh api repos/o/r/pulls/$PR/reviews",
    "gh api graphql -F owner=o -F name=r -f query='query($owner:String!,$name:String!){repository(owner:$owner,name:$name){name}}'",
    "gh api graphql -f query='mutation($id:ID!){resolveReviewThread(input:{threadId:$id}){thread{isResolved}}}' -f id=T1",
    'gh api graphql -f query=\'query($n:Int!){repository(owner:"o",name:"r"){pullRequest(number:$n){title}}}\' -F n=12',
    "gh api repos/{owner}/{repo}/releases",
    "gh api repos/{owner}/{repo}/issues/123/comments -F body=@hi.md",
    'gh api repos/{owner}/{repo}/issues/12/comments -F body=@"$(pwd)/reply.md"',
    'gh api -X PATCH repos/{owner}/{repo}/pulls/12 -f body="$BODY"',
    "gh api repos/{owner}/{repo}/pulls/12/comments -F body=@fixed.md -F in_reply_to=99",
    'gh api repos/o/r/issues/12/comments -F body=@"$MSG_FILE"',
    'gh api repos/o/r/issues/12/labels -f labels[]="$LABEL"',
    "echo $'don\\'t' ; gh pr view 12",
    "cat > n.md <<'EOF'\nnever gh pr merge 12, don't\nEOF",
    'cat > n.json <<EOF\n{"note": "never gh pr merge 12", "say": "6\\" wide"}\nEOF',
    "cat > n.md <<EOF\nnever gh pr merge 12 \\\nEOF",
]


def denied(output: str) -> bool:
    if not output:
        return False
    decision = json.loads(output)["hookSpecificOutput"]
    assert decision["hookEventName"] == "PreToolUse"
    return bool(decision["permissionDecision"] == "deny")


@pytest.mark.parametrize("command", REFUSED)
@pytest.mark.parametrize(
    "extra", [{}, {"run_in_background": True}], ids=["foreground", "background"]
)
@pytest.mark.parametrize("agent", [None, "agent-1"], ids=["main", "subagent"])
def test_direct_merge_needs_a_passed_ship_record(
    repo: Path, command: str, extra: dict[str, object], agent: str | None
) -> None:
    record_ship(repo, 12, HEAD, "rebase")
    payload = bash(repo, command, **extra)
    if agent:
        payload["agent_id"] = agent
    assert denied(hook(payload)), command


@pytest.mark.parametrize("command", ALLOWED)
def test_near_misses_and_a_recorded_merge_stay_allowed(
    repo: Path, command: str
) -> None:
    record_ship(repo, 12, HEAD, "rebase")
    assert not denied(hook(bash(repo, command)))


@pytest.mark.parametrize("number", ["12", "https://github.com/o/r/pull/12"])
def test_turning_auto_merge_off_passes_with_no_ship_record(
    repo: Path, number: str
) -> None:
    assert not denied(hook(bash(repo, f"gh pr merge {number} --disable-auto")))


@pytest.mark.parametrize(
    "command",
    [
        "gh pr merge 12 --disable-auto --rebase",
        "gh pr merge 12 --disable-auto --auto",
        "gh pr merge 12 --disable-auto --admin",
        "gh pr merge 12 13 --disable-auto",
        "gh pr merge --disable-auto 12",
        "gh pr merge [-]* --disable-auto",
        "gh pr merge */pull/12 --disable-auto",
        "gh pr merge feature-branch --disable-auto",
        "gh pr merge 12 --disable-auto && gh pr merge 12 --rebase",
    ],
)
def test_auto_merge_off_beside_a_merge_word_stays_refused(
    repo: Path, command: str
) -> None:
    assert denied(hook(bash(repo, command)))


@pytest.mark.parametrize(
    "command",
    [
        "gh pr view 12",
        "gh api repos/o/r/pulls/12/comments",
        "gh pr view 12 --json mergeStateStatus,mergeable",
    ],
)
def test_a_gh_command_that_is_not_a_merge_loads_no_module(
    command: str,
) -> None:
    script = (
        "import json, sys; sys.path.insert(0, sys.argv[1]); import polling; "
        "before = set(sys.modules); "
        "polling.decision({'tool_name': 'Bash', 'cwd': '.', "
        "'tool_input': {'command': sys.argv[2]}}); "
        "print(json.dumps(sorted(set(sys.modules) - before)))"
    )
    done = subprocess.run(
        [sys.executable, "-c", script, str(SOURCE / ".hooks"), command],
        capture_output=True,
        text=True,
        check=True,
    )
    loaded = set(json.loads(done.stdout))
    assert {"merge_guard", "shlex", "subprocess", "pathlib"}.isdisjoint(loaded)


def test_a_merge_with_no_record_or_another_method_is_refused_even_with_the_flag(
    repo: Path,
) -> None:
    command = "gh pr merge 12 --rebase --match-head-commit " + HEAD
    assert denied(hook(bash(repo, command)))
    record_ship(repo, 12, HEAD, "merge")
    assert denied(hook(bash(repo, command)))
    record_ship(repo, 12, HEAD, "squash")
    assert denied(hook(bash(repo, command)))


@pytest.mark.parametrize("flag", ["--merge", "-m"])
def test_a_typed_merge_of_a_join_is_refused_and_names_the_ship_merge_command(
    repo: Path, flag: str
) -> None:
    record_ship(repo, 12, HEAD, "join")
    output = hook(bash(repo, f"gh pr merge 12 {flag} --match-head-commit {HEAD}"))
    assert denied(output)
    assert "ship --stage merge --pr <PR URL> --plan <plan>" in output
    assert "lifts" in output


@pytest.mark.parametrize("flag", ["--rebase", "-r"])
@pytest.mark.parametrize("number", ["12", "https://github.com/o/r/pull/12"])
def test_a_typed_rebase_merge_with_a_passed_record_is_refused_and_names_the_ship_merge_command(
    repo: Path, flag: str, number: str
) -> None:
    record_ship(repo, 12, HEAD, "rebase")
    output = hook(bash(repo, f"gh pr merge {number} {flag} --match-head-commit {HEAD}"))
    assert denied(output)
    assert (
        "python3 .hooks/hard-eng.py ship --stage merge --merge-method rebase "
        "--pr <PR URL> --plan <plan>"
    ) in output


@pytest.mark.parametrize(
    ("method", "flag"), [("merge", "--merge"), ("squash", "--squash")]
)
def test_release_and_squash_only_merges_stay_possible(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, repo: Path, method: str, flag: str
) -> None:
    record_ship(repo, 7, HEAD, method)
    allowed = f"gh pr merge 7 {flag} --match-head-commit {HEAD}"
    assert not denied(hook(bash(repo, allowed)))
    other = "--rebase" if method != "rebase" else "--merge"
    assert denied(hook(bash(repo, f"gh pr merge 7 {other} --match-head-commit {HEAD}")))

    (tmp_path / "ship").mkdir()
    fixture = _fixture(tmp_path / "ship")
    fake = FakeGitHub(_pull(fixture, rebaseable=False), [_check(fixture.head)])
    fake.rebase_merge_allowed = False
    fake.squash_merge_allowed = method == "squash"
    fake.merge_commit_allowed = method == "merge"
    _patch_gh(monkeypatch, fake)
    shipment = shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")
    assert shipment.method == method
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(return_value=None))
    ship_actions.pass_review(shipment)
    written = json.loads((fixture.root / ".git/hard-eng/ship/1.json").read_text())
    assert written["head"] == fixture.head
    assert written["method"] == method
    assert written["result"] == "passed"


@pytest.mark.parametrize(
    ("method", "flag"), [("merge", "--merge"), ("squash", "--squash")]
)
def test_an_upper_case_repo_flag_is_not_read_as_a_rebase(
    repo: Path, method: str, flag: str
) -> None:
    record_ship(repo, 7, HEAD, method)
    named = f"gh pr merge 7 -R o/r {flag} --match-head-commit {HEAD}"
    assert not denied(hook(bash(repo, named)))
    typed = f"gh pr merge 7 -r --match-head-commit {HEAD}"
    assert "A typed rebase merge" in hook(bash(repo, typed))


@pytest.mark.parametrize(
    "comment",
    ["# '", f"# --squash --match-head-commit {HEAD}"],
    ids=["open-quote", "flags-in-comment"],
)
def test_a_comment_after_a_plain_merge_is_not_read_as_its_flags(
    repo: Path, comment: str
) -> None:
    record_ship(repo, 7, HEAD, "squash")
    assert denied(hook(bash(repo, f"gh pr merge 7 {comment}")))
    named = f"gh pr merge 7 --squash --match-head-commit {HEAD} {comment}"
    assert not denied(hook(bash(repo, named)))


def test_ship_ready_records_a_rebase_by_default(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = _fixture(tmp_path)
    _patch_gh(monkeypatch, FakeGitHub(_pull(fixture), [_check(fixture.head)]))
    shipment = shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")
    assert shipment.method == "rebase"
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(return_value=None))
    ship_actions.pass_review(shipment)
    record = json.loads((fixture.root / ".git/hard-eng/ship/1.json").read_text())
    assert (record["head"], record["method"]) == (fixture.head, "rebase")


HOMES = ("/opt/homebrew/bin", "/usr/local/bin", "/usr/bin")


def test_setup_installs_the_codex_merge_rule(tmp_path: Path) -> None:
    import setup

    root = tmp_path / "project"
    init(root)
    changes: dict[str, str] = {}
    setup.configure_hooks(root, changes)
    rules = changes[".codex/rules/hard-eng.rules"]
    patterns = [
        pattern
        for m in re.findall(r"pattern = (\[.*\]),", rules)
        if (pattern := json.loads(m))[-1] == "merge"
    ]
    wanted = [["gh", "pr", "merge"]]
    wanted += [
        [word, "gh", "pr", "merge"] for word in ("env", "command", "xargs", "exec")
    ]
    wanted += [[f"{folder}/gh", "pr", "merge"] for folder in HOMES]
    assert sorted(map(str, patterns)) == sorted(map(str, wanted))
    assert rules.count("--stage merge") == len(wanted)


def test_ship_merge_uses_the_recorded_method(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for method in ("merge", "squash", "rebase"):
        (tmp_path / method).mkdir()
        fixture = _fixture(tmp_path / method)
        shipment = shipping.Shipment(
            root=fixture.root,
            plan=fixture.plan,
            pr_url=_PR_URL,
            repository="acme/widget",
            remote="origin",
            remote_url="https://github.com/acme/widget.git",
            branch="feature/shipping",
            head_sha=fixture.head,
            base="main",
            merged_sha=None,
            delivery_target="Merge",
            method=method,
        )
        calls: list[tuple[str, ...]] = []

        def gh(_root: Path, *args: str, sink: list[tuple[str, ...]] = calls) -> str:
            sink.append(args)
            return ""

        def delivered(
            _root: Path, _plan: Path | None, found: shipping.Shipment, _stage: str
        ) -> shipping.Shipment:
            return found

        monkeypatch.setattr(ship_actions, "gh", gh)
        monkeypatch.setattr(ship_actions, "verify", delivered)
        ship_actions.merge(fixture.root, fixture.plan, shipment, shipment.method)
        assert f"--{method}" in calls[0]
        assert calls[0][-2:] == ("--match-head-commit", fixture.head)


@pytest.mark.parametrize("behind", [0, 3], ids=["current", "three-commits-behind"])
def test_a_release_pull_request_records_a_merge_commit(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, behind: int
) -> None:
    fixture = develop_policy(tmp_path, "develop", big=False)
    head = git(fixture.root, "rev-parse", "HEAD")
    pull = _pull(
        fixture,
        head={"ref": "develop", "sha": head, "repo": {"full_name": "acme/widget"}},
    )
    pull["base"] = {
        "ref": "main",
        "sha": "a" * 40,
        "repo": {"full_name": "acme/widget"},
    }
    fake = FakeGitHub(pull, [_check(head)])
    fake.comparison = {"behind_by": behind}
    _patch_gh(monkeypatch, fake)
    shipment = shipping.verify(fixture.root, fixture.plan, _PR_URL, "ready")
    assert shipment.method == "merge"
    monkeypatch.setattr(ship_actions, "shipping_note", Mock(return_value=None))
    ship_actions.pass_review(shipment)
    record = json.loads((fixture.root / ".git/hard-eng/ship/1.json").read_text())
    assert (record["head"], record["method"]) == (head, "merge")


OUTSIDE = f"gh pr merge 12 -R acme/widget --rebase --match-head-commit {HEAD}"


def outside_fake(
    monkeypatch: pytest.MonkeyPatch, repo: Path, **review: object
) -> FakeGitHub:
    fake = FakeGitHub(_pull(Fixture(repo, repo / "PLAN.md", HEAD)), [])
    fake.review = _review(HEAD, **review)
    _patch_gh(monkeypatch, fake)
    return fake


@pytest.mark.parametrize("flag", ["--rebase", "-r", "--squash", "-s", "--merge", "-m"])
def test_a_ready_plain_merge_in_a_repo_with_no_hard_eng_passes_the_guard(
    monkeypatch: pytest.MonkeyPatch, repo: Path, flag: str
) -> None:
    fake = outside_fake(monkeypatch, repo)
    command = f"gh pr merge 12 --repo acme/widget {flag} --match-head-commit {HEAD}"
    assert merge_guard.merge_problem(command, str(repo)) is None
    marker_reads = [c for c in fake.calls if any(".hooks/hard-eng.py" in a for a in c)]
    assert len(marker_reads) == 1


def test_a_plain_merge_in_a_repo_with_no_hard_eng_is_refused_with_its_reason(
    monkeypatch: pytest.MonkeyPatch, repo: Path
) -> None:
    outside_fake(monkeypatch, repo, rollup="FAILURE")
    failed = str(merge_guard.merge_problem(OUTSIDE, str(repo)))
    assert "a check has not passed: build" in failed
    assert "ship" not in failed

    fake = outside_fake(monkeypatch, repo)
    fake.comparison = {"behind_by": 2}
    assert "2 commit(s) behind main" in str(
        merge_guard.merge_problem(OUTSIDE, str(repo))
    )

    fake = outside_fake(monkeypatch, repo)
    fake.rebase_merge_allowed = False
    assert "does not allow rebase" in str(merge_guard.merge_problem(OUTSIDE, str(repo)))

    outside_fake(monkeypatch, repo)
    moved = OUTSIDE.replace(HEAD, "e" * 40)
    assert "not the typed" in str(merge_guard.merge_problem(moved, str(repo)))

    outside_fake(monkeypatch, repo, contexts=_contexts())
    assert "no checks" in str(merge_guard.merge_problem(OUTSIDE, str(repo)))


def test_a_base_with_required_checks_judges_only_those_checks(
    monkeypatch: pytest.MonkeyPatch, repo: Path
) -> None:
    required = {
        "rules": _contexts(),
        "branchProtectionRule": {"requiredStatusCheckContexts": ["build"]},
    }
    lint = _run(2, "FAILURE", name="lint", workflow=2)
    outside_fake(monkeypatch, repo, baseRef=required, contexts=_contexts(_run(), lint))
    assert merge_guard.merge_problem(OUTSIDE, str(repo)) is None

    outside_fake(monkeypatch, repo, baseRef=required, contexts=_contexts(lint))
    assert "build" in str(merge_guard.merge_problem(OUTSIDE, str(repo)))


@pytest.mark.parametrize(
    "marker", ["installed", "unreadable"], ids=["installed", "unreadable"]
)
def test_a_plain_merge_in_a_repo_with_hard_eng_still_needs_ship(
    monkeypatch: pytest.MonkeyPatch, repo: Path, marker: str
) -> None:
    fake = outside_fake(monkeypatch, repo)
    if marker == "installed":
        fake.ref_files[(".hooks/hard-eng.py", "main")] = '".hooks/hard-eng.py"'
    else:
        real = shipping.gh

        def broken(root: Path, *args: str) -> str:
            if "/contents/" in args[-1]:
                raise shipping.ShippingError("gh query failed: gh: HTTP 502")
            return real(root, *args)

        monkeypatch.setattr(shipping, "gh", broken)
    problem = str(merge_guard.merge_problem(OUTSIDE, str(repo)))
    assert "A typed rebase merge" in problem
    assert "ship --stage merge" in problem


@pytest.mark.parametrize(
    "command",
    [
        f"gh pr merge https://github.com/acme/widget/pull/12 --rebase --match-head-commit {HEAD}",
        f"gh pr merge 12 --repo=acme/widget --rebase --match-head-commit {HEAD}",
        f"gh pr merge 12 -R acme/widget --rebase --match-head-commit {HEAD} --delete-branch",
        f"gh pr merge 12 -R acme/widget -R acme/widget --rebase --match-head-commit {HEAD}",
        f"gh pr merge 12 -R acme/widget --rebase --squash --match-head-commit {HEAD}",
        "gh pr merge 12 -R acme/widget --rebase",
        f"gh pr merge 12 --rebase --match-head-commit {HEAD}",
        f"gh pr merge 12 -R acme/widget --match-head-commit {HEAD}",
        f"gh pr merge 12 -R github.com/acme/widget --rebase --match-head-commit {HEAD}",
        f"gh pr merge 12 -R acme/widget --rebase --match-head-commit {HEAD[:12]}",
        f"gh pr merge 12 -R acme/widget --rebase --match-head-commit {'g' * 40}",
        f"gh pr merge 012 -R acme/widget --rebase --match-head-commit {HEAD}",
        f"gh pr merge 12 -R acme/wid+get --rebase --match-head-commit {HEAD}",
    ],
)
def test_any_other_merge_form_keeps_the_ship_rule_and_reads_nothing(
    monkeypatch: pytest.MonkeyPatch, repo: Path, command: str
) -> None:
    fake = outside_fake(monkeypatch, repo)
    problem = merge_guard.merge_problem(command, str(repo))
    assert problem is not None
    assert "ship" in problem
    assert (fake.calls, fake.setting_reads) == ([], [])


def test_a_slow_github_read_is_refused_before_the_hook_time_limit(
    tmp_path: Path, repo: Path
) -> None:
    folder = tmp_path / "bin"
    folder.mkdir()
    started_read = tmp_path / "read-started"
    (folder / "gh").write_text(f"#!/bin/sh\ntouch '{started_read}'\nexec sleep 10\n")
    (folder / "gh").chmod(0o755)
    env = os.environ | {"PATH": f"{folder}{os.pathsep}{os.environ['PATH']}"}
    started = time.monotonic()
    done = subprocess.run(
        [sys.executable, str(HOOK)],
        input=json.dumps(bash(repo, OUTSIDE)),
        capture_output=True,
        text=True,
        check=True,
        env=env,
    )
    assert time.monotonic() - started < 4.5
    assert denied(done.stdout)
    assert started_read.exists()
