"""The link check and the removed-name check read each link and path token the way a fresh checkout resolves it."""

from pathlib import Path

import doc_checks
from conftest import commit, git, init
from doc_fixtures import branch_refusal, git_branch, project, refusal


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


def test_a_link_leads_to_one_path_or_to_none_and_a_brace_link_is_a_link(
    tmp_path: Path,
) -> None:
    """HE-LIVING-DOCS: a link destination is decoded once into one project path, none for a page, a mail address or the same file; a destination that starts with a brace names a path too, so a missing one fails."""
    assert doc_checks.local_path("docs/a.md", "../x.md#top") == "x.md"
    assert doc_checks.local_path("docs/a.md", "/b/") == "b/"
    assert doc_checks.local_path("docs/a.md", "{root}/x.md") == "docs/{root}/x.md"
    for target in ("https://example.test/x", "mailto:a@b.test", "#top", "//cdn/x.js"):
        assert doc_checks.local_path("docs/a.md", target) is None
    message = refusal(project(tmp_path, {"README.md": "[x]({root}/a.md)\n"}))
    assert "README.md:1 links {root}/a.md, which is no file" in message
    assert message.count(", which is no file") == 1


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
    """HE-LIVING-DOCS: a listed file that a plain `rm` deleted opens on no fresh checkout, so a link to it, to a folder whose only listed file it was, below it, and into an unstaged folder that replaced it fails; a folder with one surviving listed file and a submodule pass."""
    library = tmp_path / "library"
    init(library)
    (library / "x.txt").write_text("x\n")
    commit(library, "library")
    files = {
        "README.md": (
            "[file](docs/guide.txt)\n[folder](docs/)\n[below](docs/guide.txt/x.txt)\n"
            "[kept](kept/)\n[lib](vendor/lib/x.txt)\n[moved](notes/intro.md)\n"
        ),
        "docs/guide.txt": "guide\n",
        "notes": "notes\n",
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
    (root / "notes").unlink()
    (root / "notes").mkdir()
    message = refusal(root)
    assert "README.md:1 links docs/guide.txt, which is no file" in message
    assert "README.md:2 links docs/, which is no file" in message
    assert "README.md:3 links docs/guide.txt/x.txt, which is no file" in message
    assert "README.md:6 links notes/intro.md, which is no file" in message
    assert message.count(", which is no file") == 4


def test_a_link_below_a_file_that_replaced_a_submodule_fails(tmp_path: Path) -> None:
    """HE-LIVING-DOCS: a `.gitmodules` entry left after the submodule became a regular file opens no folder, so a link below that file fails."""
    files = {
        "README.md": "[intro](docs/manual/intro.md)\n",
        ".gitmodules": '[submodule "manual"]\n\tpath = docs/manual\n\turl = ../manual\n',
        "docs/manual": "a local manual\n",
    }
    message = refusal(project(tmp_path, files))
    assert "README.md:1 links docs/manual/intro.md, which is no file" in message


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
    assert (
        "README.md:3 names src/app/old/page.tsx, which this branch removed" in message
    )
    assert message.count(", which this branch removed") == 2
