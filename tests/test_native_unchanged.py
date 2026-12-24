"""The `N/A — unchanged:` pair of a native project: two tracked pictures with equal bytes, the Before at the base and the After from the head (#1468)."""

import os
import subprocess
from pathlib import Path

import local_ui_proof
import pytest
import ui_proof
from conftest import commit, git
from test_local_ui_proof import clear_ci, flutter_app_root
from test_shipping import _fixture
from test_ui_quality import GUIDELINE_TEST, NO_UX

BEFORE = "app/test/goldens/card.png"
AFTER = "shots/card-after.png"
PAIR = f"N/A — unchanged: ![Before]({BEFORE}) ![After]({AFTER}) — the card at rest"
CARD = "app/lib/ui/card.dart"
PIXELS = b"\x89PNG\r\n\x1a\n\0card"


def write(root: Path, name: str, data: bytes | str) -> None:
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data.encode() if isinstance(data, str) else data)


def native_repo(tmp_path: Path, extra: dict[str, str] | None = None) -> Path:
    """A Flutter repository on a task branch whose base holds a golden picture, with the pair in its plan and one screen edit."""
    root = flutter_app_root(tmp_path)
    write(root, "app/test/card_test.dart", GUIDELINE_TEST)
    write(root, BEFORE, PIXELS)
    for name, text in (extra or {}).items():
        write(root, name, text)
    commit(root, "base")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "main"))
    write(root, "PLAN.md", (root / "PLAN.md").read_text().replace(NO_UX, PAIR))
    write(root, CARD, "Widget card() => Text('Old', key: null);\n")
    commit(root, "a screen edit")
    return root


def rendered(root: Path, name: str = AFTER, data: bytes = PIXELS) -> None:
    write(root, name, data)
    commit(root, "render the card")


def local(root: Path) -> str | None:
    return local_ui_proof.local_ui_proof_problem(root, "origin/main")


def shipped(root: Path, pair: str = PAIR) -> str | None:
    head = git(root, "rev-parse", "HEAD")
    names = git(root, "diff", "--name-only", "origin/main", head).splitlines()
    return ui_proof.ship_problem(
        root,
        head,
        pair,
        [{"filename": name, "status": "modified"} for name in names],
        ["app/**", "server/**"],
        f"## ux_reference\n{pair}\n",
        [],
        "main",
    )


def test_a_native_pair_of_tracked_pictures_proves_an_unchanged_screen(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    rendered(root)
    assert local(root) is None
    assert shipped(root) is None


def test_a_stale_or_different_picture_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)

    problem = local(root) or ""
    assert f"After picture {AFTER}" in problem and "tracked" in problem
    write(root, AFTER, PIXELS)
    assert f"After picture {AFTER}" in (local(root) or "")

    rendered(root, data=PIXELS + b"moved")
    assert "differs" in (local(root) or "")
    assert "differs" in (shipped(root) or "")
    rendered(root)
    assert local(root) is None

    write(root, CARD, "Widget card() => Text('New');\n")
    assert "uncommitted" in (local(root) or "")
    commit(root, "a later screen edit")
    for problem in (local(root) or "", shipped(root) or ""):
        assert f"{AFTER} was committed with or before" in problem and CARD in problem
    rendered(root, "shots/card-again.png")
    plan = (root / "PLAN.md").read_text().replace(AFTER, "shots/card-again.png")
    write(root, "PLAN.md", plan)
    commit(root, "link the new picture")
    assert local(root) is None

    write(root, "PLAN.md", plan.replace("shots/card-again.png", BEFORE))
    commit(root, "one golden as both pictures")
    assert f"{BEFORE} was not written on this branch" in (local(root) or "")


def test_the_after_pictures_of_two_pairs_do_not_refuse_each_other(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    write(root, "shots/list-after.png", PIXELS)
    rendered(root)
    assert local(root) is None
    rendered(root, "shots/menu-after.png")
    assert local(root) is None
    rendered(root, "shots/other.png", PIXELS + b"new")
    assert "shots/other.png" in (local(root) or "")


def test_a_picture_in_one_commit_with_a_screen_change_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """No later commit renders the After again, so the Before's bytes beside a real change prove nothing."""
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    write(root, AFTER, PIXELS)
    write(root, CARD, "Widget card() => Text('New');\n")
    commit(root, "a screen change with the old picture")
    for problem in (local(root) or "", shipped(root) or ""):
        assert f"After picture {AFTER} was committed with or before" in problem
        assert (
            CARD in problem and "commit it alone after the last code change" in problem
        )
    rendered(root, "shots/card-again.png")
    plan = (root / "PLAN.md").read_text().replace(AFTER, "shots/card-again.png")
    write(root, "PLAN.md", plan)
    commit(root, "link the new picture")
    assert local(root) is None


@pytest.mark.parametrize(
    "web", ["app/web/index.html", "site/package.json", "site/styles.css"]
)
def test_a_project_with_web_code_keeps_the_browser_route(
    tmp_path: Path, web: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path, {web: "{}\n"})
    rendered(root)
    for problem in (local(root) or "", shipped(root) or ""):
        assert "must name captures in .hard-eng/browser" in problem


def test_web_code_only_at_the_base_keeps_the_browser_route(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path, {"site/package.json": "{}\n"})
    git(root, "rm", "-q", "site/package.json")
    commit(root, "drop the web code")
    rendered(root)
    for problem in (local(root) or "", shipped(root) or ""):
        assert "must name captures in .hard-eng/browser" in problem


def relink(root: Path, old: str, new: str) -> None:
    write(root, "PLAN.md", (root / "PLAN.md").read_text().replace(old, new))
    commit(root, "link the new picture")


def test_a_new_app_asset_with_the_bytes_of_a_base_file_is_a_screen_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    extra = {"app/assets/logo.png": "old logo", "app/assets/new.png": "new logo"}
    root = native_repo(tmp_path, extra)
    rendered(root)
    assert local(root) is None
    write(root, "app/assets/2.0x/logo.png", "new logo")
    commit(root, "the sharp logo now shows the new one")
    for problem in (local(root) or "", shipped(root) or ""):
        assert "app/assets/2.0x/logo.png" in problem


def test_an_after_older_than_a_rewrite_of_its_history_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    for name in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"):
        monkeypatch.setenv(name, "2001-01-01T00:00:00Z")
    root = native_repo(tmp_path)
    rendered(root)

    monkeypatch.setenv("GIT_COMMITTER_DATE", "2002-01-01T00:00:00Z")
    git(root, "commit", "-q", "--amend", "--no-edit")
    assert local(root) is None
    assert shipped(root) is None

    git(root, "rebase", "-q", "--force-rebase", "HEAD~2")
    for problem in (local(root) or "", shipped(root) or ""):
        assert "history was rewritten after the picture was made" in problem
        assert "render it from the head into a new file" in problem

    monkeypatch.delenv("GIT_AUTHOR_DATE")
    monkeypatch.delenv("GIT_COMMITTER_DATE")
    rendered(root, "shots/card-again.png")
    relink(root, AFTER, "shots/card-again.png")
    assert local(root) is None


@pytest.mark.parametrize("cleanup", [("rm", AFTER), ("mv", AFTER, "shots/kept.png")])
def test_an_older_after_picture_can_be_removed_or_moved(
    tmp_path: Path, cleanup: tuple[str, ...], monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    rendered(root)
    write(root, CARD, "Widget card() => Text('New');\n")
    commit(root, "a later screen edit")
    rendered(root, "shots/card-again.png")
    relink(root, AFTER, "shots/card-again.png")
    git(root, *cleanup)
    commit(root, "tidy the stale picture")
    assert local(root) is None


def test_a_change_of_the_file_mode_does_not_write_the_after(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    rendered(root)
    write(root, CARD, "Widget card() => Text('New');\n")
    commit(root, "a later screen edit")
    (root / AFTER).chmod(0o755)
    commit(root, "mode only")
    for problem in (local(root) or "", shipped(root) or ""):
        assert f"{AFTER} was committed with or before" in problem and CARD in problem


def test_an_after_name_with_a_star_is_not_read_as_a_pattern(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    relink(root, AFTER, "shots/a*.png")
    rendered(root, "shots/a*.png")
    write(root, CARD, "Widget card() => Text('New');\n")
    commit(root, "a later screen edit")
    rendered(root, "shots/ab.png")
    assert "shots/a*.png was committed with or before" in (local(root) or "")


def test_a_shallow_clone_is_told_to_fetch_the_merge_base(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    rendered(root)
    shallow = tmp_path / "shallow"
    subprocess.run(
        ["git", "clone", "-q", "--no-single-branch", "--depth=1"]
        + [root.as_uri(), str(shallow)],
        check=True,
    )
    for problem in (local(shallow) or "", shipped(shallow) or ""):
        assert "merge base" in problem and "git fetch --unshallow" in problem
    git(shallow, "fetch", "-q", "--unshallow")
    assert local(shallow) is None


def test_a_merged_screen_change_is_named_after_a_merge_of_the_base_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    rendered(root)
    git(root, "switch", "-qc", "moved", "main")
    write(root, "app/lib/ui/other.dart", "Widget other() => Text('o');\n")
    commit(root, "the base branch moves")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "HEAD"))
    git(root, "switch", "-q", "-")
    git(root, "merge", "-q", "--no-edit", "moved")
    problem = local(root) or ""
    assert "committed with or before" in problem and "app/lib/ui/other.dart" in problem


def test_a_later_change_of_the_file_mode_keeps_a_good_pair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    rendered(root)
    (root / AFTER).chmod(0o755)
    commit(root, "mode only")
    assert local(root) is None
    assert shipped(root) is None


def test_a_picture_with_only_a_new_file_mode_is_named_so(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    relink(root, AFTER, BEFORE)
    (root / BEFORE).chmod(0o755)
    commit(root, "mode only")
    assert f"{BEFORE} was not written on this branch, where only its file mode" in (
        local(root) or ""
    )


def start_merge(root: Path, name: str) -> None:
    """Merge a moved base branch that holds the named file, and leave the merge open."""
    git(root, "switch", "-qc", "moved", "main")
    write(root, name, "Widget other() => Text('o');\n")
    commit(root, "the base branch moves")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "HEAD"))
    git(root, "switch", "-q", "-")
    git(root, "merge", "-q", "--no-ff", "--no-commit", "moved")


def test_an_after_committed_in_a_merge_commit_is_judged_from_the_branch(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    start_merge(root, "docs/note.md")
    rendered(root)
    assert local(root) is None
    assert shipped(root) is None


def test_an_after_in_a_merge_commit_with_a_screen_change_is_refused(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    start_merge(root, "app/lib/ui/other.dart")
    rendered(root)
    for problem in (local(root) or "", shipped(root) or ""):
        assert f"{AFTER} was committed with or before" in problem
        assert "app/lib/ui/other.dart" in problem


def test_a_new_file_mode_in_a_merge_commit_does_not_write_the_after(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    rendered(root)
    write(root, CARD, "Widget card() => Text('New');\n")
    commit(root, "a later screen edit")
    start_merge(root, "docs/note.md")
    (root / AFTER).chmod(0o755)
    commit(root, "merge and mode")
    for problem in (local(root) or "", shipped(root) or ""):
        assert f"{AFTER} was committed with or before" in problem and CARD in problem


def test_a_merge_that_keeps_the_old_after_with_a_new_mode_is_judged_from_its_writer(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The merged branch changed the screen and committed another picture; that commit did not write the After of the head."""
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    task = git(root, "branch", "--show-current")
    git(root, "branch", "side")
    rendered(root)
    later = int(git(root, "log", "-1", "--format=%ct")) + 5
    for name in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"):
        monkeypatch.setenv(name, f"@{later} +0000")
    git(root, "switch", "-q", "side")
    write(root, CARD, "Widget card() => Text('New');\n")
    commit(root, "a screen edit on another branch")
    rendered(root, data=PIXELS + b"new look")
    git(root, "switch", "-q", task)
    git(root, "merge", "-q", "--no-commit", "-s", "ours", "side")
    git(root, "checkout", "side", "--", CARD)
    (root / AFTER).chmod(0o755)
    commit(root, "merge the other branch")
    for problem in (local(root) or "", shipped(root) or ""):
        assert f"{AFTER} was committed with or before" in problem and CARD in problem


def test_a_merge_that_takes_the_after_of_the_other_branch_does_not_write_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The branch changed the screen; the merge brings a picture of the old one, with a new file mode."""
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    task = git(root, "branch", "--show-current")
    git(root, "switch", "-qc", "side")
    rendered(root)
    git(root, "switch", "-q", task)
    write(root, CARD, "Widget card() => Text('New');\n")
    commit(root, "a screen edit")
    git(root, "merge", "-q", "--no-ff", "--no-commit", "side")
    (root / AFTER).chmod(0o755)
    commit(root, "merge the other branch")
    for problem in (local(root) or "", shipped(root) or ""):
        assert f"{AFTER} was committed with or before" in problem and CARD in problem


def test_a_shallow_clone_without_the_parent_of_the_after_is_told_to_fetch_it(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    rendered(root)
    start_merge(root, "docs/note.md")
    commit(root, "merge the base branch")
    shallow = tmp_path / "shallow"
    subprocess.run(
        ["git", "clone", "-q", "--no-single-branch", "--depth=2"]
        + [root.as_uri(), str(shallow)],
        check=True,
    )
    for problem in (local(shallow) or "", shipped(shallow) or ""):
        assert "has no parent here" in problem and "git fetch --unshallow" in problem
    git(shallow, "fetch", "-q", "--unshallow")
    assert local(shallow) is None
    assert shipped(shallow) is None


def test_an_after_from_a_commit_with_no_parent_asks_for_a_new_render(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    branch = git(root, "branch", "--show-current")
    git(root, "switch", "-q", "--orphan", "alone")
    rendered(root)
    git(root, "switch", "-q", branch)
    git(root, "merge", "-q", "--allow-unrelated-histories", "--no-edit", "alone")
    for problem in (local(root) or "", shipped(root) or ""):
        assert "has no parent, so no earlier screen" in problem
        assert "render it from the head into a new file" in problem
        assert "unshallow" not in problem
    rendered(root, "shots/card-again.png")
    relink(root, AFTER, "shots/card-again.png")
    assert local(root) is None


def test_two_pairs_in_a_test_folder_under_the_app_do_not_refuse_each_other(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    after = "app/test/goldens/card-after.png"
    relink(root, AFTER, after)
    rendered(root, after)
    rendered(root, "app/test/goldens/list-after.png")
    assert local(root) is None
    assert shipped(root, PAIR.replace(AFTER, after)) is None
    rendered(root, "app/test/goldens/other.png", PIXELS + b"new")
    assert "app/test/goldens/other.png" in (local(root) or "")


@pytest.mark.parametrize(
    "after", ["app/test/goldens/card-after.png", "app/shots/card-after.png"]
)
def test_a_link_with_a_leading_dot_does_not_refuse_itself(
    tmp_path: Path, after: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    relink(root, AFTER, f"./{after}")
    rendered(root, after)
    assert local(root) is None
    assert shipped(root, PAIR.replace(AFTER, f"./{after}")) is None


def test_a_git_log_that_follows_renames_keeps_a_good_pair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    rendered(root)
    git(root, "config", "log.follow", "true")
    assert local(root) is None
    assert shipped(root) is None


SIGNER = """#!/bin/sh
cat >/dev/null
case "$*" in
*--verify*) echo "gpg: Good signature" >&2; echo "[GNUPG:] GOODSIG 0 a" ;;
*) echo "[GNUPG:] SIG_CREATED " >&2; printf -- '-----BEGIN PGP SIGNATURE-----\\nx\\n-----END PGP SIGNATURE-----\\n' ;;
esac
"""


def test_a_git_log_that_shows_signatures_keeps_a_good_pair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = native_repo(tmp_path)
    signer = tmp_path / "bin/gpg"
    write(tmp_path, "bin/gpg", SIGNER)
    signer.chmod(0o755)
    monkeypatch.setenv("PATH", f"{signer.parent}{os.pathsep}{os.environ['PATH']}")
    git(root, "config", "gpg.format", "openpgp")
    git(root, "config", "log.showSignature", "true")
    for name in ("shots/first.png", AFTER):
        rendered(root, name)
        git(root, "commit", "-q", "--amend", "--no-edit", "-S")
    assert git(root, "log", "-2").count("Good signature") == 2
    assert local(root) is None
    assert shipped(root) is None


ACCENT = "app/src/main/java/shop/ui/theme/Color.kt"
MANIFEST = "app/src/main/AndroidManifest.xml"
LIBRARY = "app/design/build.gradle.kts"
SHOT = "app/src/test/snapshots/card.png"
ANDROID_PAIR = (
    f"N/A — unchanged: ![Before]({SHOT}) ![After]({AFTER}) — the card at rest"
)


def android_repo(
    tmp_path: Path, files: dict[str, str] | None = None, screens: tuple[str, ...] = ()
) -> Path:
    """A Gradle repository on a task branch whose base holds a golden picture, with the pair in its plan, a renamed colour and the rendered After."""
    root = _fixture(tmp_path, ui_paths=["app/**", "server/**"]).root
    screens = screens or (ACCENT,)
    write(root, SHOT, PIXELS)
    for name, text in (files or {MANIFEST: "<manifest />\n"}).items():
        write(root, name, text)
    for name in screens:
        write(root, name, "val Accent = 0xFF102030\n")
    commit(root, "base")
    git(root, "branch", "-f", "main", "HEAD")
    git(root, "update-ref", "refs/remotes/origin/main", git(root, "rev-parse", "main"))
    plan = (root / "PLAN.md").read_text().replace(NO_UX, ANDROID_PAIR)
    write(root, "PLAN.md", plan)
    for name in screens:
        write(root, name, "val Brand = 0xFF102030\n")
    commit(root, "rename the colour")
    rendered(root)
    return root


@pytest.mark.parametrize(
    ("files", "screen"),
    [
        ({MANIFEST: "<manifest />\n"}, ACCENT),
        (
            {"app/src/androidMain/AndroidManifest.xml": "<manifest />\n"},
            "app/src/commonMain/kotlin/shop/theme/Color.kt",
        ),
        (
            {
                MANIFEST: "<manifest />\n",
                LIBRARY: 'android {\n  namespace = "shop"\n}\n',
            },
            "app/design/src/main/kotlin/shop/theme/Color.kt",
        ),
        (
            {
                MANIFEST: "<manifest />\n",
                LIBRARY: 'kotlin {\n  androidLibrary {\n    namespace = "shop"\n  }\n}\n',
            },
            "app/design/src/commonMain/kotlin/shop/theme/Color.kt",
        ),
    ],
    ids=[
        "an app module",
        "a multiplatform module",
        "a library with no manifest",
        "a multiplatform library with no manifest",
    ],
)
def test_a_native_android_project_uses_the_tracked_pair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, files: dict[str, str], screen: str
) -> None:
    clear_ci(monkeypatch)
    root = android_repo(tmp_path, files, (screen,))
    assert local(root) is None
    assert shipped(root, ANDROID_PAIR) is None


@pytest.mark.parametrize(
    ("files", "screens"),
    [
        ({"app/build.gradle.kts": "plugins {}\n"}, ()),
        ({MANIFEST: "<manifest />\n"}, (ACCENT, "server/theme/Color.kt")),
        ({MANIFEST: "<manifest />\n", "web/index.html": "<p>Shop</p>\n"}, ()),
        ({MANIFEST: "<manifest />\n", "site/package.json": "{}\n"}, ()),
        ({"docs/AndroidManifest.xml": "<manifest />\n"}, ()),
        ({MANIFEST: "<manifest />\n"}, ("app/src/jsMain/kotlin/theme/Color.kt",)),
        ({MANIFEST: "<manifest />\n"}, ("app/src/wasmJsMain/kotlin/theme/Color.kt",)),
        ({MANIFEST: "<manifest />\n", "site/src/webMain/kotlin/Main.kt": "\n"}, ()),
        (
            {
                MANIFEST: "<manifest />\n",
                "server/build.gradle.kts": "// android {\nplugins {}\n",
            },
            ("server/src/main/kotlin/theme/Color.kt",),
        ),
    ],
    ids=[
        "no Android module",
        "a screen file outside the module",
        "a web page",
        "a web package",
        "a manifest that is in no source set",
        "a JavaScript source set of the module",
        "a WebAssembly source set of the module",
        "a web source set of another module",
        "a server module beside the app",
    ],
)
def test_other_kotlin_and_java_projects_keep_the_browser_route(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    files: dict[str, str],
    screens: tuple[str, ...],
) -> None:
    clear_ci(monkeypatch)
    root = android_repo(tmp_path, files, screens)
    assert "must name captures in .hard-eng/browser" in (local(root) or "")
    assert "must name captures in .hard-eng/browser" in (
        shipped(root, ANDROID_PAIR) or ""
    )
