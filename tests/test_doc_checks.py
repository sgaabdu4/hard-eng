"""The full check keeps core docs true: no link to a missing file, no name of a file that the branch removed, no starter README."""

import re
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import doc_checks
import pytest
import update
from comments import validate_rules
from conftest import SOURCE, commit, configure, gate, git, init
from whole_project import validate_whole_project

HEADER = "HE-LIVING-DOCS"


def project(tmp_path: Path, files: dict[str, str], name: str = "repo") -> Path:
    root = tmp_path / name
    tmp_path.mkdir(parents=True, exist_ok=True)
    init(root)
    for path, text in {"README.md": "fixture\n", **files}.items():
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text(text)
    commit(root, "baseline")
    return root


def refusal(root: Path) -> str:
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    return str(error.value)


def test_a_core_doc_that_links_a_missing_file_fails_check(tmp_path: Path) -> None:
    """HE-LIVING-DOCS: a core doc that links a file the project lacks fails, old links too."""
    files = {
        "README.md": (
            "# App\n\n[guide](docs/guide.md)\n[gone](docs/missing.md)\n"
            "![shot](docs/shot.png)\n[src](src/)\n[arch](docs/ARCHITECTURE.md)\n"
            "[web](https://example.test/x.md)\n[top](#top)\n[root](/docs/guide.md)\n"
            "[named](docs/guide.md#part 'a title')\n\n"
            "```md\n[example](nowhere.md)\n```\n"
        ),
        "docs/guide.md": "[gone](../nope.md#part)\n",
        "docs/ARCHITECTURE.md": "[gone](./gone-too.md)\n[up](../README.md)\n",
        "src/app/main.py": "x = 1\n",
        "packages/web/README.md": "[gone](../../docs/missing-two.md)\n",
    }
    message = refusal(project(tmp_path, files))
    assert message.splitlines()[0].startswith(f"{HEADER}:")
    assert (
        "README.md:4 links docs/missing.md, which is no file of the project" in message
    )
    assert "README.md:5 links docs/shot.png, which is no file of the project" in message
    assert "docs/ARCHITECTURE.md:1 links docs/gone-too.md, which is no file" in message
    assert (
        "packages/web/README.md:1 links docs/missing-two.md, which is no file"
        in message
    )
    assert message.count(", which is no file") == 4
    assert "nope.md" not in message
    assert "nowhere.md" not in message


def test_a_link_into_an_ignored_folder_a_submodule_or_a_symlink_passes(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a link into a folder that Git ignores, a submodule or a symbolic link opens on a real checkout, so it passes."""
    library = tmp_path / "library"
    init(library)
    (library / "docs").mkdir()
    (library / "docs/guide.md").write_text("guide\n")
    commit(library, "library")
    links = (
        "[report](build/report.html)\n[notes](private/notes.md)\n"
        "[lib](vendor/lib/docs/guide.md)\n[shared](shared/guide.md)\n"
    )
    files = {
        ".gitignore": "build/\nprivate/\n",
        "README.md": links,
        "docs/guide.md": "guide\n",
    }
    root = project(tmp_path, files)
    (root / "shared").symlink_to("docs")
    git(
        root,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        str(library),
        "vendor/lib",
    )
    commit(root, "links")
    validate_whole_project(root)
    (root / "README.md").write_text(links + "[other](other/docs/x.md)\n")
    message = refusal(root)
    assert "README.md:5 links other/docs/x.md, which is no file" in message
    assert message.count(", which is no file") == 1


def git_branch(root: Path, *commands: list[str]) -> str:
    base = git(root, "rev-parse", "HEAD")
    for command in commands:
        git(root, *command)
    return base


def branch_refusal(root: Path, base: str) -> str:
    with pytest.raises(ValueError) as error:
        validate_rules(root, base, True, True)
    return str(error.value)


def test_a_core_doc_that_names_a_file_this_branch_removed_fails_check(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a core doc that names a file the branch deleted or renamed fails, and the same branch passes once the doc stops naming it."""
    files = {
        "README.md": (
            "# App\n"
            "Run `scripts/old.sh` to build.\n"
            "Code lives in `lib/old.py` and `lib/keep.py`.\n"
            "The `tool.sh` helper stays in scripts.\n"
            "Also `docs/gone.md`, `my-scripts/old.sh` and `logs/out.txt`.\n"
            "See docs/guide.md.\n"
        ),
        "PRODUCT.md": "Uses `scripts/dropped.sh`.\n",
        "CHANGELOG.md": "Removed `scripts/old.sh`.\n",
        "docs/guide.md": "Run `scripts/old.sh`.\n",
        ".github/copilot-instructions.md": "Edit `lib/old.py` only.\n",
        "features/x/README.md": "Run `scripts/old.sh`.\n",
        "scripts/old.sh": "a\n",
        "scripts/dropped.sh": "a\n",
        "scripts/tool.sh": "a\n",
        "tool.sh": "a\n",
        "lib/old.py": "a = 1\n",
        "lib/keep.py": "b = 2\n",
        "docs/gone.md": "gone\n",
        "logs/out.txt": "out\n",
    }
    root = project(tmp_path, files)
    base = git_branch(
        root,
        ["rm", "-q", "scripts/old.sh", "tool.sh", "docs/gone.md", "scripts/dropped.sh"],
        ["mv", "lib/old.py", "lib/new.py"],
        ["rm", "-q", "--cached", "logs/out.txt"],
    )
    (root / ".gitignore").write_text("logs/\n")
    (root / "PRODUCT.md").write_text("Uses the build script.\n")
    message = branch_refusal(root, base)
    assert message.splitlines()[0].startswith(f"{HEADER}:")
    assert "README.md:2 names scripts/old.sh, which this branch removed" in message
    assert "README.md:3 names lib/old.py, which this branch removed" in message
    assert (
        ".github/copilot-instructions.md:1 names lib/old.py, which this branch removed"
        in message
    )
    assert message.count(", which this branch removed") == 3
    (root / "README.md").write_text("# App\nSee docs/guide.md.\n")
    (root / ".github/copilot-instructions.md").write_text("Edit `lib/new.py` only.\n")
    validate_rules(root, base, True, True)
    commit(root, "branch")
    validate_rules(root, git(root, "rev-parse", "HEAD"), True, True)


CALLS: list[list[str]] = []
RECORDING = [False]


def no_hits(*_: object) -> list[str]:
    return []


def record_git_starts(event: str, arguments: tuple[object, ...]) -> None:
    if RECORDING[0] and event == "subprocess.Popen":
        command = arguments[1]
        if isinstance(command, list) and command and command[0] == "git":
            CALLS.append([str(part) for part in command])


sys.addaudithook(record_git_starts)


def git_commands(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    name: str,
    deleting: bool,
    checks: bool,
) -> list[list[str]]:
    files = {
        "README.md": "# App\nSee `lib/a.py` and [guide](docs/guide.md).\n",
        "lib/a.py": "a = 1\n",
        "lib/b.py": "b = 1\n",
        "docs/guide.md": "guide\n",
    }
    root = project(tmp_path, files, name)
    base = git(root, "rev-parse", "HEAD")
    (root / "lib/a.py").write_text("a = 2\n")
    if deleting:
        git(root, "rm", "-q", "lib/b.py")
    CALLS.clear()
    RECORDING[0] = True
    try:
        with monkeypatch.context() as patch:
            if not checks:
                patch.setattr(doc_checks, "doc_hits", no_hits)
            validate_rules(root, base, True, True)
    finally:
        RECORDING[0] = False
    return [
        [part.replace(str(root), "ROOT").replace(base, "BASE") for part in call]
        for call in CALLS
    ]


def test_a_branch_that_deletes_no_file_makes_no_extra_git_call(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-LIVING-DOCS: the doc checks add no git call to a branch that deletes no file, and none to a branch that deletes a file that no doc names."""
    for deleting in (False, True):
        with_checks = git_commands(
            tmp_path, monkeypatch, f"on-{deleting}", deleting, True
        )
        without = git_commands(
            tmp_path, monkeypatch, f"off-{deleting}", deleting, False
        )
        assert with_checks
        assert with_checks == without


def test_a_quick_check_runs_none_of_the_doc_checks(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """HE-LIVING-DOCS: the quick check, which the Stop hook runs, leaves every doc check to the full check."""
    configure(tmp_path, [gate("suite", "pass", role="lint", parallel=True)])
    (tmp_path / "README.md").write_text("[gone](missing.md)\n")

    def refuse(*_: object) -> list[str]:
        raise AssertionError("a doc check ran in the quick check")

    with monkeypatch.context() as patch:
        patch.setattr(doc_checks, "doc_hits", refuse)
        assert runner.check(quick=True) == 0
    with pytest.raises(ValueError, match=r"README\.md:1 links missing\.md"):
        runner.check(quick=False)


def starter_lines(count: int) -> str:
    lines = [
        line
        for line, name in doc_checks.starter_data()[0].items()
        if name == "create-next-app"
    ]
    return "".join(f"{line}\n" for line in lines[:count])


def test_a_readme_that_keeps_two_starter_lines_fails_check(tmp_path: Path) -> None:
    """HE-LIVING-DOCS: a README at the root or beside a package manifest that keeps two lines of a starter README fails; one line, or a folder with no manifest, passes."""
    files = {
        "README.md": f"# Mine\n{starter_lines(2)}",
        "apps/web/README.md": f"# Web\n{starter_lines(3)}",
        "apps/web/package.json": "{}\n",
        "apps/app/README.md": f"# App\n{starter_lines(2)}",
        "apps/app/pubspec.yaml": "name: app\n",
        "apps/one/README.md": f"# One\n{starter_lines(1)}{starter_lines(1)}",
        "apps/one/package.json": "{}\n",
        "docs/README.md": f"# Docs\n{starter_lines(5)}",
    }
    message = refusal(project(tmp_path, files))
    assert message.splitlines()[0].startswith(f"{HEADER}:")
    assert "README.md:1 keeps 2 lines of a starter README (create-next-app)" in message
    assert "apps/web/README.md:1 keeps 3 lines of a starter README" in message
    assert "apps/app/README.md:1 keeps 2 lines of a starter README" in message
    assert message.count("lines of a starter README") == 3
    (root := tmp_path / "other").mkdir()
    own = project(root, {"README.md": "# Mine\nRun the tests with `make test`.\n"})
    validate_whole_project(own)


def test_plans_adrs_changelogs_handovers_and_dot_folders_other_than_the_copilot_rule_file_are_never_read(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: plans, decision records, changelogs, handovers and dot-folders hold history or tool files, so no doc check reads them; the Copilot rule file is read."""
    stale = f"[gone](nope.md)\n`scripts/old.sh`\n{starter_lines(3)}"
    history = {
        "features/a/README.md": stale,
        "features/a/package.json": "{}\n",
        "docs/plans/ARCHITECTURE.md": stale,
        "docs/planning/README.md": stale,
        "docs/adr/0001-first.md": stale,
        "CHANGELOG.md": stale,
        "HANDOVER.md": stale,
        ".vscode/README.md": stale,
        ".github/PULL_REQUEST_TEMPLATE.md": stale,
        ".github/copilot-instructions.md": "Rules.\n",
    }
    files = {
        "README.md": "# App\nSee HANDOVER.md and docs/plans/ARCHITECTURE.md.\n",
        "scripts/old.sh": "a\n",
        **history,
    }
    root = project(tmp_path, files)
    base = git_branch(root, ["rm", "-q", "scripts/old.sh"])
    validate_rules(root, base, True, True)
    (root / ".github/copilot-instructions.md").write_text(stale)
    message = branch_refusal(root, base)
    assert ".github/copilot-instructions.md:1 links .github/nope.md" in message
    assert ".github/copilot-instructions.md:2 names scripts/old.sh" in message
    hits = [line for line in message.splitlines() if line.startswith("  ")]
    assert [line.strip().split(":")[0] for line in hits] == [
        ".github/copilot-instructions.md"
    ] * 2


def test_the_starter_lines_ship_with_every_install_and_update() -> None:
    """HE-LIVING-DOCS: an installed project holds the starter lines beside the check that reads them."""
    assert ".hooks/doc_starters.txt" in update.scaffold_files(SOURCE)


def test_a_link_with_an_encoded_hash_or_space_opens_the_file_it_names(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: the link is split at its fragment and query before its path is decoded, so `C%23.md` opens the tracked `C#.md`."""
    files = {
        "README.md": (
            "[sharp](docs/C%23.md)\n[spaced](docs/a%20b.md#part)\n"
            "[query](docs/guide.md?plain=1#top)\n[gone](docs/D%23.md)\n"
        ),
        "docs/C#.md": "sharp\n",
        "docs/a b.md": "spaced\n",
        "docs/guide.md": "guide\n",
    }
    message = refusal(project(tmp_path, files))
    assert message.count(", which is no file") == 1
    assert "README.md:4 links docs/D#.md, which is no file" in message


def test_a_link_from_the_repository_root_opens_the_file_it_names_there(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a link that starts with a slash is read from the repository root, as GitHub and GitLab read it; a link to another host's address is no project path."""
    files = {
        "README.md": (
            "[guide](/docs/guide.md)\n[folder](/docs/)\n[cdn](//cdn.test/x.js)\n"
            "[gone](/docs/none.md)\n"
        ),
        "docs/guide.md": "guide\n",
        "apps/web/README.md": "[guide](/docs/guide.md#top)\n[gone](/apps/none.md)\n",
    }
    message = refusal(project(tmp_path, files))
    assert message.count(", which is no file") == 2
    assert "README.md:4 links docs/none.md, which is no file" in message
    assert "apps/web/README.md:2 links apps/none.md, which is no file" in message


def test_a_link_to_an_ignored_folder_opens_when_it_ends_with_a_slash(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: the folder mark of a link stays for the ignore lookup, so `build/` in the ignore file covers the link `build/`, which a fresh checkout lacks."""
    files = {
        ".gitignore": "build/\n",
        "README.md": "[output](build/)\n[nested](build/deep/)\n[gone](other/)\n",
    }
    message = refusal(project(tmp_path, files))
    assert message.count(", which is no file") == 1
    assert "README.md:3 links other/, which is no file" in message


def test_a_link_to_an_ignored_folder_opens_without_a_slash_too(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a link that may name a folder is asked about both as `build` and as `build/`, so the ignore rule `build/` covers the link `build`."""
    files = {
        ".gitignore": "build/\n",
        "README.md": "[output](build)\n[nested](build/deep)\n[gone](other)\n",
    }
    message = refusal(project(tmp_path, files))
    assert message.count(", which is no file") == 1
    assert "README.md:3 links other, which is no file" in message


def test_a_link_outside_the_repository_fails_and_hides_no_ignored_link(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a link that leaves the repository opens on no fresh checkout, so it fails by itself; it stays out of the ignore lookup, so a later link into an ignored folder still passes."""
    files = {
        ".gitignore": "build/\n",
        "README.md": (
            "[sibling](../another-repo/README.md)\n[output](build/report.html)\n"
            "[top](../../x.md)\n"
        ),
    }
    message = refusal(project(tmp_path, files))
    assert message.count(", which is no file") == 2
    assert "README.md:1 links ../another-repo/README.md, which is no file" in message
    assert "README.md:3 links ../../x.md, which is no file" in message


def test_an_ignore_lookup_that_git_cannot_run_is_an_error_not_an_empty_answer(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: when Git cannot read the ignore rules, the check stops with Git's reason instead of reporting every missed link as dead."""
    folder = tmp_path / "plain"
    folder.mkdir()
    with pytest.raises(subprocess.SubprocessError, match="ignore rules"):
        doc_checks.ignored_paths(folder, ["build/"])
    assert doc_checks.ignored_paths(folder, ["../x"]) == set()


def ignore_lookups(root: Path, refused: bool) -> int:
    CALLS.clear()
    RECORDING[0] = True
    try:
        if refused:
            with pytest.raises(ValueError):
                validate_whole_project(root)
        else:
            validate_whole_project(root)
    finally:
        RECORDING[0] = False
    return sum("check-ignore" in call for call in CALLS)


def test_the_dead_link_check_asks_git_about_ignored_paths_once_and_only_after_a_miss(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: links that hit a listed file, folder, submodule or symlink cost no Git call; when some miss, one batched lookup covers them all."""
    hits = "[a](docs/a.md)\n[folder](docs/)\n[c](CONTRIBUTING.md)\n"
    files = {
        "README.md": hits,
        "CONTRIBUTING.md": "[a](/docs/a.md)\n",
        "docs/a.md": "a\n",
    }
    assert ignore_lookups(project(tmp_path, files, "hits"), False) == 0
    missing = {
        **files,
        "README.md": f"{hits}[x](none.md)\n[y](none/)\n",
        "CONTRIBUTING.md": "[a](/docs/a.md)\n[z](nope/z.md)\n",
    }
    assert ignore_lookups(project(tmp_path, missing, "misses"), True) == 1


def test_a_link_in_a_nested_doc_names_the_file_below_that_doc_not_one_at_the_root(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a link destination is read from the folder of its doc, so `src/config.ts` in a nested README means the file beside it; deleting the root file of that name is no stale mention."""
    files = {
        "src/config.ts": "a\n",
        "tool.sh": "a\n",
        "apps/web/src/config.ts": "b\n",
        "apps/web/README.md": "[config](src/config.ts#L3)\n[up](../../tool.sh)\n",
        "README.md": "See [web](apps/web/README.md).\n",
    }
    root = project(tmp_path, files)
    base = git_branch(root, ["rm", "-q", "src/config.ts"])
    validate_rules(root, base, True, True)
    commit(root, "root config")
    base = git_branch(root, ["rm", "-q", "apps/web/src/config.ts", "tool.sh"])
    message = branch_refusal(root, base)
    assert (
        "apps/web/README.md:1 names apps/web/src/config.ts, which this branch removed"
        in message
    )
    assert "apps/web/README.md:2 names tool.sh, which this branch removed" in message
    assert message.count(", which this branch removed") == 2


def test_a_backticked_path_in_a_nested_doc_names_the_removed_file_it_can_mean(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a backticked name in a nested doc is read from the doc's folder first; the repository root counts only when no tracked file sits at the doc-relative reading, so a root file that is removed never makes a false finding."""
    files = {
        "src/config.ts": "a\n",
        "tool.sh": "a\n",
        "scripts/build.sh": "a\n",
        "apps/web/src/config.ts": "b\n",
        "apps/web/src/old.ts": "c\n",
        "apps/web/tool.sh": "d\n",
        "apps/web/README.md": (
            "Edit `src/config.ts` and `tool.sh`.\n"
            "Code is in `src/old.ts`.\n"
            "Run `scripts/build.sh`.\n"
            "Plain prose names src/config.ts too.\n"
        ),
        "README.md": "See [web](apps/web/README.md).\n",
    }
    root = project(tmp_path, files)
    base = git_branch(root, ["rm", "-q", "src/config.ts", "tool.sh"])
    validate_rules(root, base, True, True)
    commit(root, "root files")
    base = git_branch(root, ["rm", "-q", "apps/web/src/old.ts", "scripts/build.sh"])
    message = branch_refusal(root, base)
    assert (
        "apps/web/README.md:2 names apps/web/src/old.ts, which this branch removed"
        in message
    )
    assert (
        "apps/web/README.md:3 names scripts/build.sh, which this branch removed"
        in message
    )
    assert message.count(", which this branch removed") == 2


def test_only_the_plan_folders_at_the_root_and_the_history_folders_are_skipped(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: the plan folders of Hard Eng sit at the repository root, so a feature folder inside the source tree is read; handover and decision record folders are skipped wherever they are."""
    stale = "[gone](nope.md)\n"
    files = {
        "src/features/orders/README.md": stale,
        "apps/web/docs/plans/README.md": stale,
        "features/a/README.md": stale,
        "docs/plans/README.md": stale,
        "docs/handover/README.md": stale,
        "docs/handovers/README.md": stale,
        "docs/adr/README.md": stale,
        "packages/x/adrs/ARCHITECTURE.md": stale,
        "docs/changelog/README.md": stale,
    }
    message = refusal(project(tmp_path, files))
    hits = sorted(
        line.strip().split(" ")[0]
        for line in message.splitlines()
        if ", which is no file" in line
    )
    assert hits == [
        "apps/web/docs/plans/README.md:1",
        "src/features/orders/README.md:1",
    ]


OPENNEXT_README = """# OpenNext Starter

This is a [Next.js](https://nextjs.org) project bootstrapped with [`create-next-app`](https://nextjs.org/docs/app/api-reference/cli/create-next-app).

## Getting Started

Read the documentation at https://opennext.js.org/cloudflare.

## Develop

Run the Next.js development server:

```bash
npm run dev
# or similar package manager command
```

Open [http://localhost:3000](http://localhost:3000) with your browser to see the result.

You can start editing the page by modifying `app/page.tsx`. The page auto-updates as you edit the file.

## Preview

Preview the application locally on the Cloudflare runtime:

```bash
npm run preview
# or similar package manager command
```

## Deploy

Deploy the application to Cloudflare:

```bash
npm run deploy
# or similar package manager command
```

## Learn More

To learn more about Next.js, take a look at the following resources:

- [Next.js Documentation](https://nextjs.org/docs) - learn about Next.js features and API.
- [Learn Next.js](https://nextjs.org/learn) - an interactive Next.js tutorial.

You can check out [the Next.js GitHub repository](https://github.com/vercel/next.js) - your feedback and contributions are welcome!
"""

APPWRITE_BODY = """## 🧰 Usage

### GET /ping

- Returns a "Pong" message.

**Response**

Sample `200` Response:

```text
Pong
```

### GET, POST, PUT, PATCH, DELETE /

- Returns a "Learn More" JSON response.

**Response**

Sample `200` Response:

```json
{
  "motto": "Build like a team of hundreds_",
  "learn": "https://appwrite.io/docs",
  "connect": "https://appwrite.io/discord",
  "getInspired": "https://builtwith.appwrite.io"
}
```

## ⚙️ Configuration

| Setting           | Value           |
| ----------------- | --------------- |
| Runtime           | Dart (2.17)     |
| Entrypoint        | `lib/main.dart` |
| Build Commands    | `dart pub get`  |
| Permissions       | `any`           |
| Timeout (Seconds) | 15              |

## 🔒 Environment Variables

No environment variables required.
"""

GENERIC_README = """# Mine

Preview the application locally on the Cloudflare runtime:

Deploy the application to Cloudflare:

### GET, POST, PUT, PATCH, DELETE /

No environment variables required.

In the project directory, you can run:

Your app is ready to be deployed!
"""


def test_a_custom_readme_with_generic_headings_passes_and_an_untouched_starter_fails(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: stock headings that a real README keeps (preview, deploy, a route, an environment sentence) are no starter text; the starter READMEs that held them, an Appwrite one without its two title lines, still fail."""
    validate_whole_project(project(tmp_path, {"README.md": GENERIC_README}, "custom"))
    for name, readme in (("opennext", OPENNEXT_README), ("appwrite", APPWRITE_BODY)):
        files = {"README.md": readme}
        message = refusal(project(tmp_path, files, name))
        assert "README.md:1 keeps" in message
        assert "lines of a starter README" in message


RESOURCE_LINKS = """# Mine

Our own words about this project.

- [Next.js Documentation](https://nextjs.org/docs) - learn about Next.js features and API.
- [Learn Next.js](https://nextjs.org/learn) - an interactive Next.js tutorial.
- [Learn Flutter](https://docs.flutter.dev/get-started/learn-flutter)
- [Write your first Flutter app](https://docs.flutter.dev/get-started/codelab)
- [Flutter learning resources](https://docs.flutter.dev/reference/learning-resources)
Check out our [Next.js deployment documentation](https://nextjs.org/docs/app/building-your-application/deploying) for more details.
Learn more about IDE Support for Vue in the [Vue Docs Scaling up Guide](https://vuejs.org/guide/scaling-up/tooling.html#ide-support).
"""

NEXT_STARTER = """This is a [Next.js](https://nextjs.org) project bootstrapped with [`create-next-app`](https://nextjs.org/docs/app/api-reference/cli/create-next-app).

## Getting Started

You can start editing the page by modifying `app/page.tsx`. The page auto-updates as you edit the file.

This project uses [`next/font`](https://nextjs.org/docs/app/building-your-application/optimizing/fonts) to automatically optimize and load [Geist](https://vercel.com/font), a new font family for Vercel.

"""
NEXT_STARTER += (
    "## Learn More"
    + OPENNEXT_README.partition("## Learn More")[2].partition("You can check out")[0]
)

FLUTTER_STARTER = """# demo_app

A new Flutter project.

## Getting Started

This project is a starting point for a Flutter application.

A few resources to get you started if this is your first Flutter project:

- [Learn Flutter](https://docs.flutter.dev/get-started/learn-flutter)
- [Write your first Flutter app](https://docs.flutter.dev/get-started/codelab)

For help getting started with Flutter development, view the
[online documentation](https://docs.flutter.dev/), which offers tutorials,
samples, guidance on mobile development, and a full API reference.
"""


def test_a_custom_readme_with_framework_resource_links_passes_and_an_untouched_starter_fails(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: documentation, tutorial and deployment links to a framework are lines that a real README keeps, so they are no starter text; an untouched Next.js or Flutter starter README still fails on its own lines."""
    validate_whole_project(project(tmp_path, {"README.md": RESOURCE_LINKS}, "custom"))
    for name, readme in (("next", NEXT_STARTER), ("flutter", FLUTTER_STARTER)):
        message = refusal(project(tmp_path, {"README.md": readme}, name))
        assert "README.md:1 keeps" in message
        assert "lines of a starter README" in message


BUN_STARTER = """# bun-init

To install dependencies:

```bash
bun install
```

To run:

```bash
bun run index.ts
```

To type check:

```bash
bun check
```

This project was created using `bun init` in bun v1.4.3. [Bun](https://bun.com) is a fast all-in-one JavaScript runtime.
"""

BUN_OWN = """# Tracker

To install dependencies:

```bash
bun install
```

To run:

```bash
bun run index.ts
```
"""


def test_an_untouched_bun_init_readme_fails_and_a_readme_with_its_install_and_run_steps_passes(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: the `bun init` README holds its own type-check lines beside the generic install and run steps, so the untouched file fails and a project README with the common steps passes."""
    validate_whole_project(project(tmp_path, {"README.md": BUN_OWN}, "own"))
    message = refusal(project(tmp_path, {"README.md": BUN_STARTER}, "bun"))
    assert "README.md:1 keeps" in message
    assert "(bun init)" in message
    own_lines = {
        line.strip() for line in BUN_STARTER.splitlines() if line.strip()
    } & set(doc_checks.starter_data()[0])
    assert len(own_lines) >= 2


def test_the_starter_data_names_public_release_versions_and_no_commit_ids() -> None:
    """HE-LIVING-DOCS: a starter is named by its tool and public release, never by a commit of an upstream template repository."""
    headers = [
        block.strip().splitlines()[0]
        for block in doc_checks.STARTERS.read_text(encoding="utf-8").split("\n\n")
    ]
    for header in headers:
        _, _, versions = header.partition(" | ")
        for version in filter(None, versions.split(", ")):
            assert re.fullmatch(r"\d+(\.\d+)+", version), header


def test_no_starter_line_is_listed_under_two_starters() -> None:
    """HE-LIVING-DOCS: the check reads each line under the first starter that holds it, so a line listed again under a later starter is data that never counts."""
    owner: dict[str, str] = {}
    repeated: list[str] = []
    for block in doc_checks.STARTERS.read_text(encoding="utf-8").split("\n\n"):
        header, *lines = block.strip().splitlines()
        name = header.partition(" | ")[0]
        repeated += [
            f"{line} ({owner[line]}, {name})"
            for line in dict.fromkeys(lines)
            if line != "generic:" and owner.setdefault(line, name) != name
        ]
    assert repeated == []


def test_a_link_through_an_ignored_symlink_to_a_folder_opens_when_the_target_exists(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: Git cannot look up a path beyond a symbolic link, so such a link is decided by whether it opens: through a link to a folder it passes, through a broken link it fails, and neither aborts the check."""
    files = {
        "README.md": "[guide](vendor/guide.md)\n[gone](dead/guide.md)\n[none](vendor/none.md)\n",
        ".gitignore": "vendor\ndead\nbuild/\n",
        "ext/guide.md": "guide\n",
    }
    root = project(tmp_path, files)
    (root / "vendor").symlink_to("ext")
    (root / "dead").symlink_to("nowhere")
    message = refusal(root)
    assert message.count(", which is no file") == 2
    assert "README.md:2 links dead/guide.md, which is no file of the project" in message
    assert (
        "README.md:3 links vendor/none.md, which is no file of the project" in message
    )
    assert "cannot run" not in message


def test_a_link_inside_an_html_comment_is_no_link_and_line_numbers_stay(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: text in an HTML comment is not shown, so a link there never fails; the lines around it keep their numbers."""
    files = {
        "README.md": (
            "<!-- [one](missing.md) -->\n[kept](docs/guide.md) <!-- [two](gone.md) -->\n"
            "<!--\n[three](nope.md)\n-->\n[dead](dead.md)\n"
        ),
        "docs/guide.md": "guide\n",
    }
    message = refusal(project(tmp_path, files))
    assert message.count(", which is no file") == 1
    assert "README.md:6 links dead.md, which is no file of the project" in message


def test_a_link_with_escaped_punctuation_opens_the_file_it_names(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a backslash before punctuation in a link destination is no part of the path, so `user\\(guide\\).md` means `user(guide).md`."""
    files = {
        "README.md": "[Guide](docs/user\\(guide\\).md)\n[gone](docs/none\\(x\\).md)\n",
        "docs/user(guide).md": "guide\n",
    }
    message = refusal(project(tmp_path, files))
    assert message.count(", which is no file") == 1
    assert "README.md:2 links docs/none(x).md, which is no file" in message


def test_a_file_link_fails_and_an_encoded_link_is_read_by_its_decoded_path_only(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a `file:` link opens on one machine only, so it fails; an encoded link means its decoded path, so `manual%2Emd` is `manual.md` and never the file named `literal%2Emd`."""
    files = {
        "README.md": (
            "[manual](manual%2Emd)\n[local](file:///home/user/notes.md)\n"
            "[upper](FILE:///tmp/x.md)\n[literal](literal%2Emd)\n[plain](manual.md)\n"
        ),
        "manual.md": "manual\n",
        "literal%2Emd": "literal\n",
    }
    message = refusal(project(tmp_path, files))
    assert "README.md:2 links file:///home/user/notes.md, a path that opens" in message
    assert "README.md:3 links FILE:///tmp/x.md, a path that opens" in message
    assert "README.md:4 links literal.md, which is no file of the project" in message
    assert message.count("README.md:") == 3


def test_the_copilot_rule_file_gets_the_strict_link_check_of_a_rule_file(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: the Copilot instructions are an agent rule file, so a link there must open on a fresh checkout for every agent: a tracked target passes; an ignored, absolute or missing one fails."""
    files = {
        ".gitignore": "build/\n",
        "README.md": "fixture\n",
        ".github/copilot-instructions.md": (
            "[ok](../README.md)\n[ignored](../build/x.md)\n[abs](/README.md)\n"
            "[gone](../nope.md)\n"
        ),
    }
    message = refusal(project(tmp_path, files))
    lines = [line for line in message.splitlines() if "copilot-instructions" in line]
    assert len(lines) == 3, message
    assert "copilot-instructions.md:2 links build/x.md, which is no file" in message
    assert "copilot-instructions.md:3 links /README.md, an absolute path" in message
    assert "copilot-instructions.md:4 links nope.md, which is no file" in message


def test_a_git_error_in_the_ignore_lookup_fails_check_with_a_plain_message(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a lookup that Git itself cannot run ends as one refusal line that names the dead-link check and Git's error, not as an abort of the whole check."""
    root = project(tmp_path, {"README.md": "# App\n\n[guide](docs/guide.md)\n"})
    names = ["README.md"]
    texts = {"README.md": (root / "README.md").read_text()}
    git(root, "config", "core.bare", "maybe")
    lines = doc_checks.dead_link_hits(root, names, texts, ["README.md"])
    assert len(lines) == 1, lines
    assert lines[0].startswith("dead-link check cannot run: Git cannot read")
    assert "core.bare" in lines[0]


def test_a_link_through_a_tracked_symlink_passes_only_when_the_target_opens(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a tracked symbolic link to a version folder opens the files below that folder only, so a link below it to a missing file fails."""
    files = {
        "README.md": "[guide](docs/latest/guide.md)\n[gone](docs/latest/gone.md)\n",
        "docs/v1/guide.md": "guide\n",
    }
    root = project(tmp_path, files)
    (root / "docs/latest").symlink_to("v1")
    commit(root, "link")
    message = refusal(root)
    assert message.count(", which is no file") == 1
    assert "README.md:2 links docs/latest/gone.md, which is no file" in message


def test_the_copilot_rule_file_reads_a_query_a_fragment_and_an_encoded_hash_like_a_core_doc(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: the Copilot rule file splits a query and a fragment from a destination before it decodes the path, so a tracked file opens through `?plain=1` and `C%23.md`; an ignored or missing target still fails."""
    files = {
        ".gitignore": "build/\n",
        "README.md": "[sharp](docs/C%23.md)\n",
        "docs/C#.md": "x\n",
        ".github/copilot-instructions.md": (
            "[a](../README.md?plain=1)\n[b](../docs/C%23.md)\n[c](../docs/C%23.md#part)\n"
            "[d](../build/x.md?plain=1)\n[e](../docs/gone%23.md)\n"
        ),
    }
    message = refusal(project(tmp_path, files))
    lines = [line for line in message.splitlines() if "copilot-instructions" in line]
    assert len(lines) == 2, message
    assert "copilot-instructions.md:4 links build/x.md, which is no file" in message
    assert (
        "copilot-instructions.md:5 links docs/gone%23.md, which is no file" in message
    )


def test_a_readme_with_the_bun_type_check_lines_alone_passes_and_an_untouched_one_fails(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: `To type check:` and `bun check` are lines that any project may write, so they count only beside the sentence that only the `bun init` README holds."""
    own = BUN_OWN + "\nTo type check:\n\n```bash\nbun check\n```\n"
    validate_whole_project(project(tmp_path, {"README.md": own}, "own"))
    message = refusal(project(tmp_path, {"README.md": BUN_STARTER}, "bun"))
    assert "README.md:1 keeps 3 lines of a starter README (bun init)" in message


def test_a_readme_with_one_line_of_each_of_two_starters_passes_and_two_lines_of_one_fail(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a Bun-run Next.js README with one Next.js starter line and its own type check section passes, since no starter holds two of its lines; two lines of the Next.js starter still fail."""
    own = f"# Tracker\n{starter_lines(1)}\nTo type check:\n\n```bash\nbun check\n```\n"
    validate_whole_project(project(tmp_path, {"README.md": own}, "own"))
    message = refusal(
        project(tmp_path, {"README.md": f"# Tracker\n{starter_lines(2)}"}, "next")
    )
    assert "README.md:1 keeps 2 lines of a starter README (create-next-app)" in message


def test_a_direct_link_to_a_tracked_symlink_passes_only_when_the_target_opens(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a link to a tracked symbolic link opens when the link's target exists; a link to one whose target was removed fails."""
    files = {
        "README.md": "[now](docs/current)\n[old](docs/latest)\n",
        "docs/v2/guide.txt": "guide\n",
    }
    root = project(tmp_path, files)
    (root / "docs/current").symlink_to("v2")
    (root / "docs/latest").symlink_to("v1")
    commit(root, "links")
    message = refusal(root)
    assert message.count(", which is no file") == 1
    assert "README.md:2 links docs/latest, which is no file" in message


def test_a_core_doc_may_name_a_removed_file_that_git_now_ignores(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a doc that says a generated file is not in the repository names a file the branch removed from tracking and ignored, which is true; a removed file that is not ignored still fails."""
    files = {
        "README.md": (
            "# App\n"
            "`gen/firebase.json` is not in the repository; CI writes it.\n"
            "Run `scripts/old.sh`.\n"
        ),
        "gen/firebase.json": "{}\n",
        "scripts/old.sh": "x\n",
    }
    root = project(tmp_path, files)
    base = git_branch(root, ["rm", "-q", "gen/firebase.json", "scripts/old.sh"])
    (root / ".gitignore").write_text("gen/firebase.json\n")
    git(root, "add", ".gitignore")
    message = branch_refusal(root, base)
    assert "README.md:3 names scripts/old.sh, which this branch removed" in message
    assert message.count(", which this branch removed") == 1


def test_a_blank_line_in_gitignore_hides_no_removed_file_from_the_check(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: Git matches a whitespace-only ignore line against a path written as a folder, so the removed-name check asks about a removed file by its own path only and still finds the doc line that names it."""
    files = {
        ".gitignore": "build\n \nout\n",
        "README.md": "# App\nRun `scripts/old.sh`.\n",
        "scripts/old.sh": "x\n",
    }
    root = project(tmp_path, files)
    base = git_branch(root, ["rm", "-q", "scripts/old.sh"])
    message = branch_refusal(root, base)
    assert "README.md:2 names scripts/old.sh, which this branch removed" in message


def test_a_whitespace_only_gitignore_line_hides_no_dead_link(tmp_path: Path) -> None:
    """HE-LIVING-DOCS: Git matches a whitespace-only ignore line against a path written as a folder, so a dead file link must still fail, while a link into a folder that a real rule ignores passes."""
    files = {
        ".gitignore": "build\n \nout\n",
        "README.md": "[gone](docs/missing.md)\n[built](build/x.html)\n[out](out/)\n",
    }
    message = refusal(project(tmp_path, files))
    assert "README.md:1 links docs/missing.md, which is no file" in message
    assert message.count(", which is no file") == 1


def test_a_link_that_leaves_the_repository_through_a_symlink_fails(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a symbolic link to a folder beside the repository opens on this machine only, so a link through a tracked one, to a tracked one and through an ignored one fails, while a link through a symbolic link inside the repository passes."""
    shared = tmp_path / "shared"
    shared.mkdir()
    (shared / "guide.txt").write_text("guide\n")
    files = {
        ".gitignore": "vendor\n",
        "README.md": (
            "[through](docs/guide.txt)\n[direct](current)\n[ignored](vendor/guide.txt)\n"
            "[inside](inner/guide.txt)\n"
        ),
        "real/guide.txt": "guide\n",
    }
    root = project(tmp_path, files)
    (root / "docs").symlink_to("../shared")
    (root / "current").symlink_to("../shared")
    (root / "vendor").symlink_to("../shared")
    (root / "inner").symlink_to("real")
    commit(root, "links")
    message = refusal(root)
    assert "README.md:1 links docs/guide.txt, which is no file" in message
    assert "README.md:2 links current, which is no file" in message
    assert "README.md:3 links vendor/guide.txt, which is no file" in message
    assert message.count(", which is no file") == 3


def test_a_link_to_a_file_deleted_in_the_working_tree_fails_like_one_removed_from_git(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a listed file that a plain `rm` deleted opens on no fresh checkout, so a link to it, to a folder whose only listed file it was and below it fails; a folder with one surviving listed file and a submodule pass."""
    library = tmp_path / "library"
    init(library)
    (library / "x.txt").write_text("x\n")
    commit(library, "library")
    files = {
        "README.md": (
            "[file](docs/guide.txt)\n[folder](docs/)\n[below](docs/guide.txt/x.txt)\n"
            "[kept](kept/)\n[lib](vendor/lib/x.txt)\n"
        ),
        "docs/guide.txt": "guide\n",
        "kept/a.txt": "a\n",
        "kept/b.txt": "b\n",
    }
    root = project(tmp_path, files)
    git(
        root,
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "-q",
        str(library),
        "vendor/lib",
    )
    commit(root, "submodule")
    (root / "docs/guide.txt").unlink()
    (root / "kept/a.txt").unlink()
    message = refusal(root)
    assert "README.md:1 links docs/guide.txt, which is no file" in message
    assert "README.md:2 links docs/, which is no file" in message
    assert "README.md:3 links docs/guide.txt/x.txt, which is no file" in message
    assert message.count(", which is no file") == 3


def test_a_stale_path_with_a_folder_fails_when_a_file_of_that_name_remains_elsewhere(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a bare name in backticks may mean a file that another folder still holds, but a written path such as `./manage.py` names the removed root file."""
    files = {
        "README.md": "Run `python ./manage.py`.\nOr run `manage.py`.\nSee ./manage.py.\n",
        "manage.py": "a\n",
        "app/manage.py": "b\n",
    }
    root = project(tmp_path, files)
    base = git_branch(root, ["rm", "-q", "manage.py"])
    message = branch_refusal(root, base)
    assert "README.md:1 names manage.py, which this branch removed" in message
    assert "README.md:3 names manage.py, which this branch removed" in message
    assert message.count(", which this branch removed") == 2


def test_a_removed_next_route_path_with_group_and_param_segments_fails(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a path token in prose holds route segments such as `(auth)` and `[id]` whole, so the removed page is found, while a path in plain parentheses is read without them."""
    files = {
        "README.md": (
            "The page is src/app/(auth)/users/[id]/page.tsx in the app.\n"
            "The list (see src/app/users/page.tsx) stays.\n"
            "The old one (src/app/old/page.tsx) is gone.\n"
        ),
        "src/app/(auth)/users/[id]/page.tsx": "a\n",
        "src/app/users/page.tsx": "b\n",
        "src/app/old/page.tsx": "c\n",
    }
    root = project(tmp_path, files)
    base = git_branch(
        root, ["rm", "-q", "src/app/(auth)/users/[id]/page.tsx", "src/app/old/page.tsx"]
    )
    message = branch_refusal(root, base)
    assert (
        "README.md:1 names src/app/(auth)/users/[id]/page.tsx, which this branch removed"
        in message
    )
    assert "README.md:3 names src/app/old/page.tsx, which this branch removed" in message
    assert message.count(", which this branch removed") == 2
