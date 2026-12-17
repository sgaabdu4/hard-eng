"""The embedded official skill folders match what their recorded upstream commit gives."""

import json
import re
from collections.abc import Mapping
from hashlib import sha256
from pathlib import Path

import pytest
from conftest import SOURCE, commit, git, seed_repo
from project_files import official_inventory_pin
from rule_files import REFERENCE_BYTES

import official_skills


def unformatted(_: Path) -> None:
    """Tests run offline; the shipped-format gate proves the real folders."""


def tree(folder: Path) -> dict[str, str]:
    return {
        path.relative_to(folder).as_posix(): path.read_text()
        for path in sorted(folder.rglob("*"))
        if path.is_file()
    }


def upstream(tmp_path: Path) -> tuple[str, str, str]:
    """Two commits, so a run can tell the recorded commit from the head."""
    root = seed_repo(
        tmp_path,
        {
            "LICENSE": "license one\n",
            "README.md": "repository readme\n",
            "skills/demo/SKILL.md": "---\nname: demo\nmetadata:\n  a: b\n---\n\n# Demo\n",
            "skills/demo/references/long.md": "---\ntitle: kept\n---\n"
            + "".join(f"## Part {n}\n{'x' * 9000}\n" for n in range(5)),
            "skills/demo/CHANGELOG.md": "# Changes\n",
            "skills/demo/references/rule.md": "rule one\n",
            "skills/demo/references/_template.md": "template\n",
            "skills/other/SKILL.md": "# Other\n",
        },
        name="upstream",
    )
    git(root, "config", "uploadpack.allowAnySHA1InWant", "true")
    first = git(root, "rev-parse", "HEAD")
    (root / "LICENSE").write_text("license two\n")
    (root / "skills/demo/references/rule.md").write_text("rule two\n")
    second = commit(root, "change")
    return root.as_uri(), first, second


def record(folder: Path, commit: str) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    text = json.dumps(
        {"repo": "owner/name", "path": "skills/demo", "commit": commit}, indent=2
    )
    (folder / "SOURCE.json").write_text(text + "\n")


def pinned_tree(folder: Path, expected: Mapping[str, object]) -> dict[str, str]:
    files = tree(folder)
    pin = json.loads(files.pop("SOURCE.json"))
    assert pin == {
        **expected,
        "inventory_pin": official_inventory_pin(expected),
        "files": {
            name: "sha256:" + sha256(text.encode()).hexdigest()
            for name, text in files.items()
        },
    }
    return files


def test_sync_rebuilds_the_folder_exactly_from_the_recorded_commit(
    tmp_path: Path,
) -> None:
    url, first, _ = upstream(tmp_path)
    folder = tmp_path / "official/demo"
    record(folder, first)
    (folder / "stray.md").write_text("left over\n")
    (folder / "references").mkdir()
    (folder / "references/rule.md").write_text("edited by hand\n")

    official_skills.sync(folder, url=url, formatter=unformatted)

    assert pinned_tree(
        folder, {"repo": "owner/name", "path": "skills/demo", "commit": first}
    ) == {
        "LICENSE": "license one\n",
        "guide.md": noted("# Demo\n"),
        "references/long.md": noted(
            "---\ntitle: kept\n---\n"
            + "".join(f"## Part {n}\n{'x' * 9000}\n" for n in range(3))
            + "\nContinued in [long-2.md](long-2.md).\n"
        ),
        "references/long-2.md": noted(
            "".join(f"## Part {n}\n{'x' * 9000}\n" for n in range(3, 5))
        ),
        "references/rule.md": noted("rule one\n"),
    }


def noted(text: str) -> str:
    """Apache-2.0 section 4(b): each changed file says it was changed."""
    return f"{text}\n{official_skills.NOTICE}\n"


def test_sync_points_guide_lookups_and_heading_ids_at_local_files(
    tmp_path: Path,
) -> None:
    root = seed_repo(
        tmp_path,
        {
            "LICENSE": "license\n",
            "guides/css/grid.md": "# Grid\n\nSee [the part](#part) and `drag` "
            '(via `npx -y tool@latest retrieve "drag"`); skip `secret` '
            '(via `npx -y tool@latest retrieve "secret"`).\n\n'
            "## A part { #part }\n\n### Next {: #next }\n",
            "guides/ui/drag.md": "# Drag\n",
            "guides/ui/secret.md": "# Flagged\n",
        },
        name="upstream",
    )
    folder = tmp_path / "official/demo"
    folder.mkdir(parents=True)
    source = {
        "repo": "owner/name",
        "path": "guides",
        "commit": git(root, "rev-parse", "HEAD"),
        "drop": ["ui/secret.md"],
    }
    (folder / "SOURCE.json").write_text(json.dumps(source, indent=2) + "\n")

    official_skills.sync(folder, url=root.as_uri(), formatter=unformatted)

    assert pinned_tree(folder, source) == {
        "LICENSE": "license\n",
        "css/grid.md": noted(
            "# Grid\n\nSee [the part](#a-part) and `drag` "
            "([guide](../ui/drag.md)); skip `secret`.\n\n## A part\n\n### Next\n"
        ),
        "ui/drag.md": noted("# Drag\n"),
    }


def test_a_lookup_of_a_guide_that_upstream_lacks_stops_the_sync() -> None:
    with pytest.raises(ValueError, match="no local guide: gone"):
        official_skills.local_guides(
            {"a/b.md": b'`gone` (via `npx -y tool retrieve "gone"`)\n'}, set()
        )


def test_bump_moves_the_recorded_commit_to_the_upstream_head(tmp_path: Path) -> None:
    url, first, second = upstream(tmp_path)
    folder = tmp_path / "official/demo"
    record(folder, first)

    official_skills.sync(folder, url=url, bump=True, formatter=unformatted)

    assert json.loads((folder / "SOURCE.json").read_text())["commit"] == second
    assert (folder / "LICENSE").read_text() == "license two\n"
    assert (folder / "references/rule.md").read_text() == noted("rule two\n")


def test_a_bump_whose_rebuild_fails_keeps_the_old_pin_and_guides(
    tmp_path: Path,
) -> None:
    url, first, _ = upstream(tmp_path)
    folder = tmp_path / "official/demo"
    record(folder, first)
    official_skills.sync(folder, url=url, formatter=unformatted)
    before = tree(folder)

    def broken(_: Path) -> None:
        raise RuntimeError("formatter failed")

    with pytest.raises(RuntimeError):
        official_skills.sync(folder, url=url, bump=True, formatter=broken)

    assert tree(folder) == before
    assert [path.name for path in folder.parent.iterdir()] == ["demo"]


def test_an_oversized_reference_splits_at_headings_the_same_way_every_time() -> None:
    limit = REFERENCE_BYTES
    fenced = "```bash\n## a shell comment, not a heading\n```\n"
    text = (
        "# Title\n"
        + "## One\n"
        + "a" * (limit // 2)
        + "\n"
        + fenced
        + "## Two\n"
        + "b" * (limit // 2)
        + "\n## Three\nc\n"
    )

    parts = official_skills.split("references/big.md", text)

    assert parts == official_skills.split("references/big.md", text)
    assert list(parts) == ["references/big.md", "references/big-2.md"]
    assert parts["references/big.md"].endswith(
        "\n\nContinued in [big-2.md](big-2.md).\n"
    )
    assert parts["references/big-2.md"].startswith("## Two\n")
    assert fenced in parts["references/big.md"]
    assert all(len(part.encode()) <= limit for part in parts.values())
    small = "# Title\n## One\nshort\n"
    assert official_skills.split("a.md", small) == {"a.md": small}


def test_a_link_to_a_section_that_the_split_moved_follows_it() -> None:
    half = "a" * (REFERENCE_BYTES // 2)
    text = (
        "# Title\n- [Two](#two)\n- [One](#one)\n"
        f"## One\n{half}\n## Two\n{half}\nBack to [One](#one) and [Two](#two).\n"
    )

    parts = official_skills.split("references/big.md", text)

    assert "- [Two](big-2.md#two)\n- [One](#one)\n" in parts["references/big.md"]
    assert "Back to [One](big.md#one) and [Two](#two)." in parts["references/big-2.md"]


@pytest.mark.parametrize(
    "last_section_big", [False, True], ids=["first-part-full", "last-section-big"]
)
def test_each_part_fits_the_limit_with_its_link_and_notice(
    tmp_path: Path, last_section_big: bool
) -> None:
    text = (
        "# Title\n## One\na\n## Two\n"
        + "b" * (REFERENCE_BYTES - official_skills.NOTICE_BYTES - 8)
        + "\n"
        if last_section_big
        else "# Title\n" + "## a\nbcde\n" * 4000
    )
    name = "a-long-guide-name-that-makes-the-continuation-link-long.md"
    (tmp_path / name).write_text(text)

    official_skills.split_oversized(tmp_path)

    sizes = {path.name: path.stat().st_size for path in tmp_path.glob("*.md")}
    assert len(sizes) == 2, sizes
    assert max(sizes.values()) <= REFERENCE_BYTES, sizes


def test_one_section_over_the_limit_stops_the_sync() -> None:
    with pytest.raises(ValueError, match="one section is over"):
        official_skills.split("big.md", "## One\n" + "a" * REFERENCE_BYTES)


def test_a_linked_skill_syncs_in_its_own_repository(tmp_path: Path) -> None:
    skills = tmp_path / ".agents/skills"
    record(skills / "local/references/official/demo", "0" * 40)
    record(tmp_path / "submodule/linked/references/official/demo", "0" * 40)
    (skills / "linked").symlink_to(tmp_path / "submodule/linked")

    assert official_skills.folders(tmp_path) == [
        skills / "local/references/official/demo"
    ]


def test_each_embedded_folder_records_its_source_and_license() -> None:
    found = official_skills.folders(SOURCE)
    assert [folder.name for folder in found] == [
        "modern-web-guidance",
        "supabase",
        "supabase-postgres-best-practices",
    ]
    for folder in found:
        source = json.loads((folder / "SOURCE.json").read_text())
        assert list(source) in (
            ["repo", "path", "commit", "files", "inventory_pin"],
            ["repo", "path", "commit", "drop", "files", "inventory_pin"],
        )
        pinned_tree(
            folder,
            {
                key: value
                for key, value in source.items()
                if key not in {"files", "inventory_pin"}
            },
        )
        assert source["path"].startswith(f"skills/{folder.name}")
        assert re.fullmatch(r"[0-9a-f]{40}", source["commit"])
        assert (folder / "LICENSE").is_file()
        assert not list(folder.rglob("SKILL.md"))
        fetched = [
            guide
            for guide in folder.rglob("*.md")
            if folder.name == "modern-web-guidance"
            and re.search(r"\b(?:npx|pnpx)\b", guide.read_text())
        ]
        assert not fetched, fetched


def routed(text: str) -> set[str]:
    return {
        "/".join(target.split("/")[:3])
        for target in re.findall(r"\]\((references/official/[^)#\s]+)[^)]*\)", text)
    }


def test_each_official_row_names_its_folder_and_the_differences_ours_keeps() -> None:
    skill = SOURCE / ".agents/skills/supabase-backend"
    text = (skill / "SKILL.md").read_text()
    route = text.split("## Route", 1)[1].split("\n## ", 1)[0]
    embedded = {
        folder.relative_to(skill).as_posix()
        for folder in official_skills.folders(SOURCE)
        if skill in folder.parents
    }
    assert routed(route) == embedded
    official_rows = [row for row in route.splitlines() if routed(row)]
    assert all("; ours: " in row for row in official_rows), official_rows
    assert "wins on conflict" not in route
    assert "](references/official-differences.md)" in route
    assert routed("[x](references/official/demo/guide.md#part)") == {
        "references/official/demo"
    }
    assert routed("[x](references/demo.md)") == set()
