"""Which old or shared text the private-text checks leave alone, and which commits a plan may name (#1618, #1399)."""

import json
from pathlib import Path

import pytest
from comments import validate_suppressions
from conftest import commit, default_policy, git
from test_comments import switch_root
from test_private_text import commit_message, git_starts, plan_refusal

HOME = "/home/" + "sample/brief.md"
PLAIN = "holds a home-folder path; write the path relative to the project, or as `~/…`"
DOCUMENT = (
    f"{PLAIN} or `/home/user/…`, and a web route with its host, as `example.com/home/…`"
)
MESSAGE = f"{DOCUMENT}; reword the commit to fix it"
TEMP = "holds a temp-folder path; write the path relative to the project, or as `$TMPDIR/…`"


def lost_words(word: str) -> str:
    return (
        f"names commit {word}, which no base branch, release branch or tag in this clone holds; "
        "cite a commit that one of them holds, or name the change in words, as `on the final code, 212 tests passed`"
    )


def shipping_block(root: Path, base: str) -> None:
    block = {**default_policy(), "base": base}
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": block}))


@pytest.mark.parametrize("published", ["develop", "main"])
def test_a_published_commit_message_is_not_judged(
    tmp_path: Path, published: str
) -> None:
    from commit_attribution import validate_attribution

    root = switch_root(tmp_path, ".claude/settings.json", "{}\n")
    base = git(root, "rev-parse", "HEAD")
    settings = root / ".claude/settings.json"
    settings.write_text('{"attribution": {"commit": ""}}\n')
    shipping_block(root, "develop")
    commit(root, "Turn attribution off")
    old = commit_message(root, f"Old\n\nBrief: {HOME}")
    git(root, "update-ref", f"refs/remotes/origin/{published}", old)
    validate_attribution(root, base)
    validate_attribution(root, "0" * 40)

    new = commit_message(root, f"New\n\nBrief: {HOME}")[:7]
    refusal = [f"Commit {new} message:3 {MESSAGE}"]
    with pytest.raises(ValueError) as error:
        validate_attribution(root, base)
    assert str(error.value).splitlines() == refusal
    git(root, "switch", "-q", "--detach")
    with pytest.raises(ValueError) as error:
        validate_attribution(root, base)
    assert str(error.value).splitlines() == refusal
    git(root, "update-ref", f"refs/remotes/origin/{published}", "HEAD")
    validate_attribution(root, base)
    git(root, "update-ref", f"refs/remotes/origin/{published}", base)
    with pytest.raises(ValueError) as error:
        validate_attribution(root, base)
    assert str(error.value).splitlines() == [
        f"Commit {new} message:3 {MESSAGE}",
        f"Commit {old[:7]} message:3 {MESSAGE}",
    ]
    with pytest.raises(ValueError, match="Cannot verify commit attribution"):
        validate_attribution(root, "gone")


def test_a_published_claude_commit_is_still_refused(tmp_path: Path) -> None:
    from commit_attribution import validate_attribution

    root = switch_root(tmp_path, ".claude/settings.json", "{}\n")
    base = git(root, "rev-parse", "HEAD")
    (root / ".claude/settings.json").write_text('{"attribution": {"commit": ""}}\n')
    commit(root, "Turn attribution off")
    git(
        root,
        "-c",
        "user.email=noreply@" + "anthropic.com",
        "commit",
        "--allow-empty",
        "-qm",
        "Old",
    )
    git(root, "update-ref", "refs/remotes/origin/main", "HEAD")
    with pytest.raises(ValueError, match="has a Claude author or committer"):
        validate_attribution(root, base)


NORMAL = [
    "/home/linuxbrew/.linuxbrew/bin",
    "/home/node/.n8n",
    "/home/runner/work",
    "/Users/Shared",
    "C:\\Users\\Public",
    "[Start](/home/getting-started)",
    "[Start](</home/getting-started>)",
    "[start]: /home/getting-started",
    '<a href="/home/pricing">',
    "<img src='/home/logo.png'>",
    "${baseUrl}/home/about",
    "{{ site.url }}/home/about",
    "{base}/home/about",
    "$(site)/home/about",
    "%BASE%/home/about",
    "~/notes /home/user/notes",
]


def test_normal_markdown_passes(tmp_path: Path) -> None:
    from secret_text import home_paths

    root = switch_root(tmp_path, "README.md", "")
    (root / "README.md").write_text("\n".join(NORMAL) + "\n")
    validate_suppressions(root, "HEAD")
    assert home_paths("m", enumerate(NORMAL, 1), True) == []
    real = [
        "[Start](file:///home/" + "sample/x)",
        "(see) /home/" + "sample",
        "/home/" + "node-sample/x",
    ]
    assert plan_refusal(root, "README.md", "\n".join(real) + "\n") == [
        f"README.md:{number} {DOCUMENT}" for number in (1, 2, 3)
    ]


def test_plans_and_pr_bodies_get_no_weaker(tmp_path: Path) -> None:
    from secret_text import home_paths

    refused = [line for line in NORMAL[:-1] if "Public" not in line]
    lines = [*refused, "/home/user/notes", "C:/Users/Public"]
    assert home_paths("p", enumerate(lines, 1)) == [
        f"p:{number} {PLAIN}" for number in range(1, len(lines) + 1)
    ]
    public = ["C:\\Users\\Public", "/c/Users/Public", "/mnt/c/Users/Public"]
    assert home_paths("p", enumerate(public, 1)) == []


@pytest.mark.parametrize("mount", ["/c", "/mnt/c"])
def test_the_drive_mount_forms_are_refused(tmp_path: Path, mount: str) -> None:
    from source_scan import text_home_paths

    path = f"{mount}/Users/" + "sample/brief.md"
    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    (root / "PLAN.md").write_text(f"Title\n{path}\n")
    assert plan_refusal(root, "README.md", f"Brief: `{path}`\n") == [
        f"PLAN.md:2 {PLAIN}",
        f"README.md:1 {DOCUMENT}",
    ]
    assert text_home_paths("PR body", path) == [f"PR body:1 {PLAIN}"]
    assert text_home_paths("m", f"app{path} {mount}/Users/user/x", True) == []


def test_a_moved_old_line_passes(tmp_path: Path) -> None:
    line = f"Brief: {HOME}\n"
    log = "Log: /tmp/build-7\n"
    root = switch_root(tmp_path, "docs/old.md", f"Title\n{line}")
    (root / "PLAN.md").write_text(f"Title\n{log}")
    commit(root, "Old lines")
    (root / "docs/old.md").write_text("Title\n")
    (root / "docs/new.md").write_text(line)
    (root / "PLAN.md").write_text(f"{log}Title\n")
    validate_suppressions(root, "HEAD")
    assert plan_refusal(root, "docs/new.md", line * 2) == [f"docs/new.md:2 {DOCUMENT}"]


@pytest.mark.parametrize("path", ["${ROOT}/tmp/x", "$HOME/tmp/x", "{root}/var/tmp/x"])
def test_a_temp_path_after_a_variable_passes(tmp_path: Path, path: str) -> None:
    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    (root / "PLAN.md").write_text(f"Title\nLog: `{path}`\n")
    validate_suppressions(root, "HEAD")
    assert plan_refusal(root, "PLAN.md", "Title\nLog: (/tmp/x)\n") == [
        f"PLAN.md:2 {TEMP}"
    ]


def branch_root(tmp_path: Path) -> tuple[Path, str, str]:
    """A repository on a task branch: its start, and one commit that only the branch holds."""
    root = switch_root(tmp_path, "PLAN.md", "Title\n")
    start = git(root, "rev-parse", "HEAD")
    git(root, "switch", "-qc", "task")
    return root, start, commit_message(root, "Only on the branch")


@pytest.mark.parametrize("block", [False, True])
def test_a_commit_that_only_the_branch_holds_is_refused(
    tmp_path: Path, block: bool
) -> None:
    from plan_private import plan_refusals

    root, start, own = branch_root(tmp_path)
    if block:
        shipping_block(root, "develop")
        git(root, "update-ref", "refs/remotes/origin/develop", start)
    plans = {"PLAN.md": [(2, f"Red at {own}.")]}
    assert plan_refusals(root, plans, start) == [f"PLAN.md:2 {lost_words(own)}"]


@pytest.mark.parametrize("holder", ["origin/main", "tag"])
def test_a_commit_that_main_or_a_tag_holds_passes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, holder: str
) -> None:
    from plan_private import plan_refusals

    root, start, own = branch_root(tmp_path)
    shipping_block(root, "develop")
    git(root, "update-ref", "refs/remotes/origin/develop", start)
    if holder == "tag":
        git(root, "tag", "v1", own)
    else:
        git(root, "update-ref", "refs/remotes/origin/main", own)
    git(root, "reset", "-q", "--soft", start)
    starts = git_starts(monkeypatch)
    assert plan_refusals(root, {"PLAN.md": [(2, own)]}, start) == []
    assert starts == ["rev-list"]


@pytest.mark.parametrize(
    "event",
    [
        {"GITHUB_EVENT_NAME": "push", "GITHUB_REF": "refs/heads/develop"},
        {"GITHUB_EVENT_NAME": "push", "GITHUB_REF": "refs/heads/main"},
        {"CI_PIPELINE_SOURCE": "push", "CI_COMMIT_BRANCH": "develop"},
    ],
)
def test_a_push_to_the_base_or_release_branch_skips_the_commit_rule(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, event: dict[str, str]
) -> None:
    from plan_private import plan_refusals

    root, start, own = branch_root(tmp_path)
    shipping_block(root, "develop")
    git(root, "update-ref", "refs/remotes/origin/develop", start)
    for name, value in event.items():
        monkeypatch.setenv(name, value)
    starts = git_starts(monkeypatch)
    plans = {"PLAN.md": [(2, own)]}
    assert plan_refusals(root, plans, start) == []
    assert starts == []
    for name, value in event.items():
        if name in ("GITHUB_REF", "CI_COMMIT_BRANCH"):
            monkeypatch.setenv(name, value.replace(value.rsplit("/")[-1], "task"))
    assert plan_refusals(root, plans, start) == [f"PLAN.md:2 {lost_words(own)}"]


def test_the_commit_of_a_cited_ci_run_passes(tmp_path: Path) -> None:
    from plan_private import plan_refusals

    root, start, own = branch_root(tmp_path)
    run = "CI https://github.com/sample/app/actions/runs/7 on "
    plans = {"PLAN.md": [(2, f"E2E: Passed — {run}{own}: checkout works")]}
    assert plan_refusals(root, plans, start) == []
    plans = {"PLAN.md": [(2, f"E2E: Passed — {run}{own}: red at {own}")]}
    assert len(plan_refusals(root, plans, start)) == 1


ROUTES = [
    '<Link to="/home/pricing">',
    '<a href={"/home/pricing"}>',
    "<a href={`/home/pricing`}>",
    '<form action="/home/search">',
    "https://example.com/#/home/settings",
    "https://example.com/login?next=/home/about",
    "https://example.com/Users/42/edit and example.com/home/about",
    "GET /Users/{id} and GET /Users/42 and `POST /home/feed/items`",
    "| `GET` | `/Users/ab12/orders` |",
    "/Users/42/edit",
    r"^/home/[^/]+/x$ and /home/(\w+)/x and /home/.*",
    "[Intro](/home/docs/intro) and [Logo](/home/docs/logo.svg)",
    "[Page](/home/docs/intro.html?tab=a.py#top)",
    "[Release](/home/docs/v1.2)",
]
SYSTEM = [
    "C:\\Users\\Default\\x",
    "C:\\Users\\Default User",
    "C:\\Users\\All Users",
    "C:\\Users\\runneradmin\\x",
    "C:\\Users\\ContainerUser",
    "/c/Users/Administrator/x",
]
ACCOUNTS = ["/home/site/wwwroot", "/home/app/x", "/home/vscode/.x", "/home/ubuntu/x"]


def test_a_web_route_and_a_system_account_pass_in_a_document() -> None:
    from secret_text import home_paths

    lines = [*ROUTES, *SYSTEM, *ACCOUNTS]
    assert home_paths("m", enumerate(lines, 1), True) == []
    assert home_paths("p", enumerate(SYSTEM, 1)) == []
    assert len(home_paths("p", enumerate(ACCOUNTS, 1))) == len(ACCOUNTS)


@pytest.mark.parametrize(
    "line",
    [
        "[Code](/home/" + "sample/app/main.py:12)",
        "[Notes](/home/" + "sample/notes.md)",
        "[Key](/home/" + "sample/.ssh/id)",
        "[Brief](/home/" + "sample/Documents/brief)",
        "[Brief](/Users/" + "sample/brief)",
        "[brief]: /Users/" + "sample/brief",
        '<a href="/home/' + 'sample/app/main.py">',
        "${ROOT}/home/" + "sample/app/main.py",
        "https://example.com/?file=/home/" + "sample/main.py",
        "https://example.com, /home/" + "sample",
        "C:\\Users\\All",
        "TARGET /home/" + "sample",
    ],
)
def test_a_private_path_in_a_link_target_is_refused(line: str) -> None:
    from secret_text import home_paths

    assert home_paths("m", [(1, line)], True) == [f"m:1 {DOCUMENT}"]


@pytest.mark.parametrize(
    "line",
    [
        "src/app/[locale]/home/page.tsx",
        "app/(tabs)/home/index.tsx",
        "import Hero from '@/home/hero'",
        "src/*/home/page.tsx",
        "src/[team]/tmp/page.tsx",
    ],
)
def test_a_folder_with_a_sign_before_home_is_a_project_path(line: str) -> None:
    from secret_text import home_paths

    from plan_private import marked_lines

    assert home_paths("m", [(1, line)], True) == []
    assert marked_lines("m", [(1, line)]) == []


@pytest.mark.parametrize("source", ["PLAN.md", "docs/old.md", "notes.txt"])
def test_a_moved_home_path_in_a_plan_is_still_refused(
    tmp_path: Path, source: str
) -> None:
    line = f"Brief: {HOME}\n"
    kept = "One\nTwo\nThree\n"
    root = switch_root(tmp_path, "PLAN.md", kept)
    (root / source).parent.mkdir(exist_ok=True)
    (root / source).write_text(f"{line}{kept}")
    commit(root, "Old line")
    (root / source).write_text(kept)
    assert plan_refusal(root, "PLAN.md", f"{kept}{line}") == [f"PLAN.md:4 {PLAIN}"]


@pytest.mark.parametrize("path", ["$(pwd)/tmp/x", "%ROOT%/tmp/x"])
def test_a_temp_path_after_a_command_or_windows_variable_passes(path: str) -> None:
    from plan_private import marked_lines

    assert marked_lines("PLAN.md", [(1, f"Log: `{path}`")]) == []
    assert len(marked_lines("PLAN.md", [(1, "log >/tmp/x"), (2, "LOG=/tmp/x")])) == 2


def test_a_clean_message_reads_no_branch_name_and_starts_no_more_git(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import commit_attribution

    root = switch_root(tmp_path, ".claude/settings.json", "{}\n")
    (root / ".claude/settings.json").write_text('{"attribution": {"commit": ""}}\n')
    commit(root, "Turn attribution off")
    commit_message(root, "Change\n\nBrief: /home/user/brief.md")
    starts = git_starts(monkeypatch)

    def named(_: Path) -> list[str]:
        raise AssertionError("a clean message needs no branch name")

    monkeypatch.setattr(commit_attribution, "published_branches", named)
    commit_attribution.validate_attribution(root, "0" * 40)
    assert "rev-list" not in starts
