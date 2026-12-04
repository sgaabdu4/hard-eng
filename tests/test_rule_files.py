"""A rule file loads whole into every session: its own text stays small, what Codex loads together fits what Codex reads, and its links open."""

import re
from pathlib import Path

import pytest
from rule_files import link_targets
from test_strict_refusals import project, refusal
from whole_project import linked_folder_hits, validate_whole_project

BLOCK = "<!-- hard-eng:start -->\n# Agent Rules\n\n" + "- rule\n" * 600
INSTALLED = BLOCK + "<!-- hard-eng:end -->\n"
HEADER = "HE-LEAN-RULE-FILES"


def own(size: int) -> str:
    return "\n# Project\n\n" + "x" * (size - 13) + "\n"


def test_a_rule_file_with_more_own_text_than_a_skill_holds_fails(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: own text over 8,000 bytes fails, and 8,000 bytes pass."""
    root = project(tmp_path, {"AGENTS.md": own(8001)})
    message = refusal(root)
    assert HEADER in message
    assert "AGENTS.md:1 holds 8001 bytes of its own rules; the limit is 8000" in message
    (root / "AGENTS.md").write_text(own(8000))
    validate_whole_project(root)


def test_the_block_that_hard_eng_installs_does_not_count(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: the installed block is no part of the project's own text."""
    assert len(INSTALLED.encode()) > 4000
    root = project(tmp_path, {"AGENTS.md": INSTALLED + own(8000)})
    validate_whole_project(root)
    (root / "AGENTS.md").write_text(INSTALLED + own(8001))
    assert "AGENTS.md:1 holds 8001 bytes of its own rules" in refusal(root)


@pytest.mark.parametrize(
    "name", ["packages/app/AGENTS.md", "AGENTS.override.md", "web/CLAUDE.md"]
)
def test_every_rule_file_in_every_folder_is_measured(tmp_path: Path, name: str) -> None:
    """HE-LEAN-RULE-FILES: a nested rule file, an override and a Claude file are rule files too."""
    root = project(tmp_path, {name: own(9000)})
    assert f"{name}:1 holds 9000 bytes of its own rules" in refusal(root)


def test_a_rule_file_that_hard_eng_installs_is_left_alone(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: the folders that Hard Eng installs are exempt."""
    root = project(tmp_path, {".agents/hard-eng/current/AGENTS.md": own(9000)})
    validate_whole_project(root)


def test_rule_files_that_codex_loads_together_fit_what_codex_reads(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: Codex drops what comes after 32,768 bytes, so a chain of folders over it fails."""
    files = {
        "AGENTS.md": INSTALLED + own(8000),
        "a/AGENTS.md": own(8000),
        "a/b/AGENTS.md": own(8000),
    }
    root = project(tmp_path, files)
    validate_whole_project(root)
    (root / "a/b/c").mkdir()
    (root / "a/b/c/AGENTS.md").write_text(own(8000))
    total = len(INSTALLED.encode()) + 4 * 8000
    message = refusal(root)
    assert (
        f"a/b/c/AGENTS.md:1 loads with the rule files above it as {total} bytes; "
        "Codex drops what comes after 32768"
    ) in message
    assert "a/b/AGENTS.md:1" not in message
    (root / "a/AGENTS.override.md").write_text(own(100))
    validate_whole_project(root)


LINKS = (
    "# Project\n\n"
    "- Payments → [payments](docs/agents/payments.md#refunds)\n"
    "- Site → [live](https://example.com/x.md), [top](#project), [mail](mailto:a@b.co)\n"
    "- Folder → [docs](docs/agents/)\n"
    "- Form of a route: `when → [topic](docs/agents/topic.md)`\n"
)


def test_a_route_to_a_file_that_does_not_exist_fails(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: a link in a rule file names a file of the project."""
    root = project(tmp_path, {"AGENTS.md": LINKS, "docs/agents/other.md": "x\n"})
    message = refusal(root)
    assert (
        "AGENTS.md:3 links docs/agents/payments.md, which is no file of the project"
        in message
    )
    assert "AGENTS.md:4" not in message and "AGENTS.md:5" not in message
    assert "topic.md" not in message
    (root / "docs/agents/payments.md").write_text("AGENTS.md other.md\n")
    validate_whole_project(root)


def test_a_route_through_a_linked_folder_and_a_link_of_the_installed_block_pass(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: a symbolic link to a folder of the project is followed, and Hard Eng owns the links of its block."""
    block = "<!-- hard-eng:start -->\n- [gone](.agents/skills/he/gone.md)\n<!-- hard-eng:end -->\n"
    files = {
        "AGENTS.md": block + "- [guide](linked/guide.md), [none](linked/none.md)\n",
        "docs/guide.md": "x\n",
    }
    root = project(tmp_path, files)
    (root / "linked").symlink_to("docs")
    message = refusal(root)
    assert "AGENTS.md:4 links linked/none.md, which is no file" in message
    assert "guide.md, which" not in message and "gone.md" not in message


def test_a_route_in_a_nested_rule_file_starts_at_its_own_folder(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: a relative link is read from the folder of its rule file."""
    files = {
        "AGENTS.md": "- [app](packages/app/AGENTS.md), [guide](guide.md)\n",
        "guide.md": "x\n",
        "packages/app/AGENTS.md": "- [guide](guide.md), [root](../../guide.md)\n",
    }
    root = project(tmp_path, files)
    message = refusal(root)
    assert (
        "packages/app/AGENTS.md:1 links packages/app/guide.md, which is no file of the project"
        in message
    )
    assert "which" not in message.replace("packages/app/guide.md, which", "")


def test_a_rule_file_that_is_a_link_is_measured_by_the_file_it_leads_to(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: a rule file that is a symbolic link to a file of the project counts the bytes of that file."""
    files = {
        "docs/big.txt": own(9000),
        "docs/app.txt": "- [gone](gone.md)\n",
        "docs/small.txt": own(100),
    }
    root = project(tmp_path, files)
    (root / "AGENTS.md").symlink_to("docs/big.txt")
    (root / "packages/app").mkdir(parents=True)
    (root / "packages/app/AGENTS.md").symlink_to("../../docs/app.txt")
    message = refusal(root)
    assert "AGENTS.md:1 holds 9000 bytes of its own rules" in message
    assert "packages/app/AGENTS.md:1 links packages/app/gone.md" in message
    (root / "AGENTS.md").unlink()
    (root / "AGENTS.md").symlink_to("docs/small.txt")
    (root / "packages/app/AGENTS.md").unlink()
    validate_whole_project(root)


def test_a_claude_file_that_links_to_the_agents_file_passes_when_that_file_passes(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: CLAUDE.md as a link to AGENTS.md leaves out the installed block, as AGENTS.md does."""
    root = project(tmp_path, {"AGENTS.md": INSTALLED + own(8000)})
    (root / "CLAUDE.md").symlink_to("AGENTS.md")
    validate_whole_project(root)
    (root / "AGENTS.md").write_text(INSTALLED + own(8001))
    message = refusal(root)
    assert "AGENTS.md:1 holds 8001 bytes of its own rules" in message
    assert "CLAUDE.md:1 holds 8001 bytes of its own rules" in message


def test_a_rule_file_link_that_leads_to_no_file_of_the_project_fails(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: a rule file link that dangles or leads outside the repository is a finding."""
    outside = tmp_path / "outside.md"
    outside.write_text("x\n")
    root = project(tmp_path, {"README.md": "x\n"})
    (root / "AGENTS.md").symlink_to("missing.md")
    (root / "web").mkdir()
    (root / "web/CLAUDE.md").symlink_to(outside)
    message = refusal(root)
    assert "AGENTS.md:1 is a link that leads to no file of the project" in message
    assert "web/CLAUDE.md:1 is a link that leads to no file of the project" in message


DOUBLE = INSTALLED + own(4000) + INSTALLED
AFTER_TEXT = "# Project\n" + INSTALLED + own(4000)


@pytest.mark.parametrize(
    ("name", "text", "size"),
    [
        ("packages/app/AGENTS.md", INSTALLED + own(4000), len(INSTALLED) + 4000),
        ("CLAUDE.md", INSTALLED + own(4000), len(INSTALLED) + 4000),
        ("AGENTS.md", DOUBLE, len(INSTALLED) + 4000),
        ("AGENTS.md", AFTER_TEXT, len(AFTER_TEXT)),
    ],
)
def test_only_one_block_at_the_start_of_a_root_agents_file_is_left_out(
    tmp_path: Path, name: str, text: str, size: int
) -> None:
    """HE-LEAN-RULE-FILES: the block is left out only at byte 0 of the root AGENTS.md and AGENTS.override.md, once."""
    root = project(tmp_path, {name: text})
    assert f"{name}:1 holds {size} bytes of its own rules" in refusal(root)


def test_a_marker_named_in_prose_removes_no_text_and_a_huge_block_is_a_finding(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: marker words in prose hide no link, and a leading block over the limit says the rules do not belong in it."""
    prose = "Never edit `<!-- hard-eng:start -->`.\n- [gone](gone.md)\nOr `<!-- hard-eng:end -->`.\n"
    root = project(tmp_path, {"AGENTS.md": prose})
    assert "AGENTS.md:2 links gone.md, which is no file of the project" in refusal(root)
    huge = "<!-- hard-eng:start -->\n" + "x" * 8000 + "\n<!-- hard-eng:end -->\n"
    (root / "AGENTS.md").write_text(huge)
    assert (
        f"AGENTS.md:1 holds a Hard Eng block of {len(huge)} bytes; the Hard Eng update "
        "writes that block, so project rules do not belong in it"
    ) in refusal(root)
    (root / "AGENTS.md").write_text("")
    (root / "AGENTS.override.md").write_text(
        "<!-- hard-eng:start -->\nRead and follow [shared](AGENTS.md).\n<!-- hard-eng:end -->\n"
        + own(8000)
    )
    validate_whole_project(root)


def test_a_link_that_starts_with_a_slash_is_a_finding(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: an absolute path opens on one machine only, so it fails even when the file exists."""
    root = project(tmp_path, {"docs/guide.md": "x\n"})
    (root / "AGENTS.md").write_text(
        f"- [a](/docs/guide.md), [b]({root}/docs/guide.md)\n"
    )
    message = refusal(root)
    assert "AGENTS.md:1 links /docs/guide.md, an absolute path" in message
    assert f"AGENTS.md:1 links {root}/docs/guide.md, an absolute path" in message


def test_a_link_through_a_link_that_leaves_the_project_or_dangles_fails(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: a path counts only when its real path is inside the repository and exists."""
    outside = tmp_path / "outside.md"
    outside.write_text("x\n")
    root = project(tmp_path, {"AGENTS.md": "- [a](out.md), [b](dangling.md)\n"})
    (root / "out.md").symlink_to(outside)
    (root / "dangling.md").symlink_to("missing.md")
    message = refusal(root)
    assert "AGENTS.md:1 links out.md, which is no file of the project" in message
    assert "AGENTS.md:1 links dangling.md, which is no file of the project" in message


def test_a_link_to_the_repository_folder_passes(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: a link to the folder of the repository itself, from the root or from a nested folder, passes."""
    files = {
        "AGENTS.md": "- [repo](./), [dot](.)\n",
        "packages/app/AGENTS.md": "- [repo](../..), [root](../../)\n",
    }
    validate_whole_project(project(tmp_path, files))


def test_a_link_with_a_title_is_checked(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: a link title does not hide a missing file."""
    text = '- [a](docs/x.md "Title"), [b](docs/gone.md "Title"), [c](docs/gone2.md \'t\')\n'
    root = project(tmp_path, {"AGENTS.md": text, "docs/x.md": "AGENTS.md\n"})
    message = refusal(root)
    assert "links docs/gone.md, which" in message
    assert "links docs/gone2.md, which" in message
    assert "docs/x.md, which" not in message


def test_a_link_with_brackets_or_parentheses_in_its_path_is_read_whole(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: parentheses in a path and a destination in angle brackets are read to their end."""
    text = "- [a](app/(auth)/page.tsx), [b](<docs/my guide.md>), [c](app/(auth)/gone.tsx)\n"
    files = {
        "AGENTS.md": text,
        "app/(auth)/page.tsx": "AGENTS.md\n",
        "docs/my guide.md": "AGENTS.md\n",
    }
    message = refusal(project(tmp_path, files))
    assert "AGENTS.md:1 links app/(auth)/gone.tsx, which" in message
    assert "page.tsx, which" not in message and "my guide.md, which" not in message


def test_code_spans_and_fences_hide_links_by_the_rules_of_markdown(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: a code span ends with the same number of backticks, and a fence ends with its own character at least as long."""
    text = (
        "- ``when → [topic](docs/a.md)`` and `` `x` [t](docs/b.md)``\n"
        "~~~\n[t](docs/c.md)\n```\n[t](docs/d.md)\n~~~\n"
        "````md\n```\n[t](docs/e.md)\n```\n````\n"
        "[real](docs/f.md)\n"
        "`unclosed [t](docs/g.md)\n"
    )
    message = refusal(project(tmp_path, {"AGENTS.md": text}))
    assert "AGENTS.md:12 links docs/f.md, which" in message
    assert "AGENTS.md:13 links docs/g.md, which" in message
    assert message.count(", which is no file") == 2


def test_the_size_of_a_rule_file_is_its_bytes_on_disk(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: a line end of two bytes counts for two bytes, as Codex counts raw bytes."""
    crlf = "xxxxxx\r\n" * 1001
    root = project(tmp_path, {"AGENTS.md": "x\n"})
    (root / "AGENTS.md").write_bytes(crlf.encode())
    assert "AGENTS.md:1 holds 8008 bytes of its own rules" in refusal(root)
    chain = "xxxxxx\r\n" * 875
    folder = ""
    for name in ("a", "b", "c", "d"):
        folder += f"{name}/"
        (root / folder).mkdir()
    (root / "AGENTS.md").write_bytes(chain.encode())
    for folder in ("a/", "a/b/", "a/b/c/", "a/b/c/d/"):
        (root / folder / "AGENTS.md").write_bytes(chain.encode())
    assert (
        "a/b/c/d/AGENTS.md:1 loads with the rule files above it as 35000 bytes"
        in refusal(root)
    )


@pytest.mark.parametrize(
    "held", ["AGENTS.md", "AGENTS.override.md", "deep/er/CLAUDE.md"]
)
def test_a_link_to_a_folder_that_holds_a_rule_file_is_a_finding(
    tmp_path: Path, held: str
) -> None:
    """HE-LEAN-RULE-FILES: a link to a folder of the repository that holds a rule file, at any depth, loads that file through the link, where nothing measures it."""
    root = project(tmp_path, {f"shared/{held}": own(100), "docs/guide.md": "x\n"})
    (root / "packages").mkdir()
    (root / "packages/app").symlink_to("../shared")
    (root / "packages/docs").symlink_to("../docs")
    message = refusal(root)
    assert (
        f"packages/app:1 is a link to a folder that holds shared/{held}, so that rule "
        "file loads through the link and is not measured there; make it a real folder"
    ) in message
    assert "packages/docs" not in message


@pytest.mark.parametrize(("link", "target"), [("sub", "."), ("a/b", "..")])
def test_a_folder_link_to_the_repository_folder_holds_every_file(
    tmp_path: Path, link: str, target: str
) -> None:
    """HE-LEAN-RULE-FILES: a link to the repository folder itself holds every rule file and every settings file of the project."""
    root = project(tmp_path, {"AGENTS.md": own(100), "a/keep.txt": "x\n"})
    (root / link).symlink_to(target)
    assert (
        f"{link}:1 is a link to a folder that holds AGENTS.md, so that rule file"
        in refusal(root)
    )
    settings = linked_folder_hits(root, link, [link, "ruff.toml"])
    assert len(settings) == 1
    assert f"{link}:1 is a link to a folder that holds ruff.toml" in settings[0]


def test_a_rule_file_link_to_a_file_that_git_ignores_or_to_git_metadata_fails(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: a rule file that is a link leads to a file that Git lists, so a clone has the same file."""
    root = project(tmp_path, {".gitignore": "local/\n", "local/rules.md": "x\n"})
    (root / "AGENTS.md").symlink_to("local/rules.md")
    (root / "web").mkdir()
    (root / "web/CLAUDE.md").symlink_to("../.git/HEAD")
    message = refusal(root)
    assert "AGENTS.md:1 is a link that leads to no file of the project" in message
    assert "web/CLAUDE.md:1 is a link that leads to no file of the project" in message


def test_a_link_to_a_file_url_or_with_many_leading_slashes_is_a_finding(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: a file URL and a path that starts with two or three slashes open on one machine only, as a path that starts with one slash does."""
    text = "- [a](file:///Users/x/a.md), [b](//etc/passwd), [c](///Users/x/b.md)\n"
    message = refusal(project(tmp_path, {"AGENTS.md": text}))
    for target in ("file:///Users/x/a.md", "//etc/passwd", "///Users/x/b.md"):
        assert (
            f"AGENTS.md:1 links {target}, an absolute path that opens on one machine only"
            in message
        )


def test_a_url_scheme_in_capitals_is_a_url(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: URL schemes are matched without regard to case, so a link in capitals is no path."""
    text = "- [a](HTTPS://example.com/x.md), [b](Mailto:a@b.co), [c](Https://example.com/#top)\n"
    validate_whole_project(project(tmp_path, {"AGENTS.md": text}))


def test_a_link_with_brackets_in_its_label_or_an_image_label_is_checked(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: a label may hold one level of square brackets or an image, and the destination of the label and of the image are both checked."""
    text = (
        "- [app/users/[id]/page.tsx](app/users/[id]/page.tsx), [gone](app/users/[id]/gone.tsx)\n"
        "- [![CI](https://example.com/ci.svg)](docs/gone.md), [![local](img/gone.png)](docs/x.md)\n"
        "- [guide [1]](docs/gone2.md)\n"
    )
    files = {"AGENTS.md": text, "app/users/[id]/page.tsx": "x\n", "docs/x.md": "x\n"}
    message = refusal(project(tmp_path, files))
    for gone in ("app/users/[id]/gone.tsx", "docs/gone.md", "img/gone.png"):
        assert f"links {gone}, which is no file of the project" in message
    assert "links docs/gone2.md, which is no file of the project" in message
    assert message.count(", which is no file of the project") == 4


def test_a_reference_definition_is_checked_like_a_link(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: the destination of a reference definition line outside code is checked, and a footnote or an indented code line is no definition."""
    text = (
        "- [payments][pay], [docs][d], a note[^1]\n\n"
        "[pay]: docs/gone.md\n"
        '[d]: <docs/my guide.md> "Title"\n'
        "[web]: https://example.com\n"
        "   [abs]: /Users/alice/local.md\n"
        "    [code]: docs/in-code.md\n"
        "[^1]: See the guide.\n"
        "```\n[fenced]: docs/in-fence.md\n```\n"
    )
    message = refusal(
        project(tmp_path, {"AGENTS.md": text, "docs/my guide.md": "AGENTS.md\n"})
    )
    assert "AGENTS.md:3 links docs/gone.md, which is no file of the project" in message
    assert "AGENTS.md:6 links /Users/alice/local.md, an absolute path" in message
    assert len(re.findall(r"AGENTS\.md:\d+ links", message)) == 2


def test_a_line_is_a_reference_definition_only_by_the_rules_of_markdown(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: after its destination a reference definition holds at most a title, so a `[Note]: ...` sentence is prose, and a code span in its label hides nothing."""
    text = (
        "[Note]: Keep rule files short.\n"
        "[IMPORTANT]: Never push directly to main.\n"
        "[api]: see [api docs](docs/api.md)\n"
        "[Route]: <when to read it> -> [topic](docs/api.md)\n"
        "[`payments`]: docs/missing.md\n"
        "[titled]: docs/gone.md 'Title'\n"
    )
    message = refusal(project(tmp_path, {"AGENTS.md": text, "docs/api.md": "x\n"}))
    assert "AGENTS.md:5 links docs/missing.md, which is no file" in message
    assert "AGENTS.md:6 links docs/gone.md, which is no file" in message
    assert len(re.findall(r"AGENTS\.md:\d+ links", message)) == 2


def test_a_fence_indented_in_a_nested_list_hides_its_links(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: a code fence may be indented by any number of spaces, and it closes by the same rule as any fence."""
    text = (
        "- Routing:\n  - Example:\n    ```markdown\n"
        "    - Topic → [topic](docs/agents/topic.md)\n    ```\n"
        "  - [real](docs/gone.md)\n"
        "      ~~~\n      [t](docs/deep.md)\n      ~~~\n"
    )
    message = refusal(project(tmp_path, {"AGENTS.md": text}))
    assert "AGENTS.md:6 links docs/gone.md, which is no file of the project" in message
    assert message.count(", which is no file of the project") == 1


def test_a_percent_encoded_path_finds_the_file_it_names(tmp_path: Path) -> None:
    """HE-LEAN-RULE-FILES: a path that is not found as written is tried once more percent-decoded, and the refusal of a leading slash applies to the decoded form."""
    text = (
        "- [a](docs/my%20guide.md), [b](docs/missing%20one.md), [c](%2Fdocs/guide.md)\n"
    )
    files = {"AGENTS.md": text, "docs/my guide.md": "AGENTS.md\n"}
    message = refusal(project(tmp_path, files))
    assert "links docs/missing%20one.md, which is no file of the project" in message
    assert "links %2Fdocs/guide.md, an absolute path" in message
    assert "my%20guide.md, which" not in message


PARITY_ROWS: list[tuple[str, list[str]]] = [
    (
        "- Payments → [payments](docs/agents/payments.md#refunds)",
        ["docs/agents/payments.md#refunds"],
    ),
    (
        "- Site → [live](https://example.com/x.md), [top](#project), [mail](mailto:a@b.co)",
        ["https://example.com/x.md", "#project", "mailto:a@b.co"],
    ),
    ("- Folder → [docs](docs/agents/)", ["docs/agents/"]),
    ("- Form of a route: `when → [topic](docs/agents/topic.md)`", []),
    (
        '- [a](docs/x.md "Title"), [b](docs/gone.md "Title"), [c](docs/gone2.md \'t\')',
        ["docs/x.md", "docs/gone.md", "docs/gone2.md"],
    ),
    (
        "- [a](app/(auth)/page.tsx), [b](<docs/my guide.md>), [c](app/(auth)/gone.tsx)",
        ["app/(auth)/page.tsx", "docs/my guide.md", "app/(auth)/gone.tsx"],
    ),
    (
        "- [app/users/[id]/page.tsx](app/users/[id]/page.tsx), [gone](app/users/[id]/gone.tsx)",
        ["app/users/[id]/page.tsx", "app/users/[id]/gone.tsx"],
    ),
    (
        "- [![CI](https://example.com/ci.svg)](docs/gone.md), [![local](img/gone.png)](docs/x.md)",
        ["docs/gone.md", "https://example.com/ci.svg", "docs/x.md", "img/gone.png"],
    ),
    ("- [guide [1]](docs/gone2.md)", ["docs/gone2.md"]),
    (
        "- [a](file:///Users/x/a.md), [b](//etc/passwd), [c](///Users/x/b.md)",
        ["file:///Users/x/a.md", "//etc/passwd", "///Users/x/b.md"],
    ),
    ("- ``when → [topic](docs/a.md)`` and `` `x` [t](docs/b.md)``", []),
    ("`unclosed [t](docs/g.md)", ["docs/g.md"]),
    ("- [payments][pay], [docs][d], a note[^1]", []),
    ("[pay]: docs/gone.md", ["docs/gone.md"]),
    ('[d]: <docs/my guide.md> "Title"', ["docs/my guide.md"]),
    ("[`payments`]: docs/missing.md", ["docs/missing.md"]),
    ("[titled]: docs/gone.md 'Title'", ["docs/gone.md"]),
    ("[Note]: Keep rule files short.", []),
    (
        "- [a](docs/my%20guide.md), [b](docs/missing%20one.md), [c](%2Fdocs/guide.md)",
        ["docs/my%20guide.md", "docs/missing%20one.md", "%2Fdocs/guide.md"],
    ),
]


@pytest.mark.parametrize(("line", "targets"), PARITY_ROWS)
def test_the_existing_rule_file_link_forms_keep_their_destinations(
    line: str, targets: list[str]
) -> None:
    """HE-LEAN-RULE-FILES: reading an escaped bracket as text changes no destination that the existing link forms give."""
    assert link_targets(line) == targets


@pytest.mark.parametrize(
    ("line", "targets"),
    [
        ("\\[example](missing.md)", []),
        ("see \\[a](x.md) and [b](y.md)", ["y.md"]),
        ("\\\\[real](docs/f.md)", ["docs/f.md"]),
        ("[real](docs/f.md) and \\[a](x.md)", ["docs/f.md"]),
        ("[a \\[b](c.md)", ["c.md"]),
    ],
)
def test_an_escaped_opening_bracket_is_text_and_an_escaped_backslash_is_not_an_escape(
    line: str, targets: list[str]
) -> None:
    """HE-LEAN-RULE-FILES: `\\[example](missing.md)` shows literal text, so its destination is no link; a backslash that is itself escaped leaves the bracket a link."""
    assert link_targets(line) == targets


def test_a_rule_file_link_opens_through_a_query_a_fragment_an_encoded_hash_or_an_escape(
    tmp_path: Path,
) -> None:
    """HE-LEAN-RULE-FILES: a rule file reads a destination as a core doc does: the query and fragment are cut before the path is decoded and a backslash escape is removed, so these open; a missing file still fails."""
    text = (
        "- [a](docs/guide.md?plain=1), [b](docs/C%23.md#part), "
        "[c](docs/user\\(guide\\).md), [d](docs/gone.md?plain=1)\n"
    )
    files = {
        "AGENTS.md": text,
        "docs/guide.md": "AGENTS.md\n",
        "docs/C#.md": "AGENTS.md\n",
        "docs/user(guide).md": "AGENTS.md\n",
    }
    message = refusal(project(tmp_path, files))
    assert "AGENTS.md:1 links docs/gone.md, which is no file of the project" in message
    assert message.count(", which is no file of the project") == 1
