"""A verified update is proven from its tree, even when the base held edited scaffold files."""

import json
import shutil
import subprocess
from pathlib import Path
from unittest.mock import Mock

import change_size
import gate_config
import local_edits
import plans
import pytest
import shipping
import tool_setup
import update
from conftest import (
    SOURCE,
    assert_skill_removed,
    commit,
    default_policy,
    git,
    load_module,
)
from coverage_sources import require_listed_sources
from gate_config import parse_config, repository_files
from test_update_pr_refusal import loading_project
from test_updates import fixed_revision
from ui_whole import add_ui_library

SKILL_FILE = ".agents/skills/client-report/assets/starter.html"
WORKFLOW = ".github/workflows/hard-eng.yml"
GENERATED_RUNNER = (
    "${{ vars.CI_RUNS_ON && fromJSON(vars.CI_RUNS_ON) || 'ubuntu-latest' }}"
)


def edited_base(target: Path) -> tuple[str, str]:
    """A base that carries a project's own copy of a shipped file and an older workflow."""
    workflow = target / WORKFLOW
    original = workflow.read_text()
    assert GENERATED_RUNNER in original
    workflow.write_text(original.replace(GENERATED_RUNNER, "ubuntu-latest"))
    copy = target / SKILL_FILE
    shipped = copy.read_text()
    copy.write_text(shipped.replace("1.", "2.", 1))
    assert copy.read_text() != shipped
    return commit(target, "project copy of a skill file"), shipped


def test_update_that_restores_edited_skill_files_is_proven(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    base, shipped = edited_base(target)
    (target / SKILL_FILE).write_text(shipped)
    commit(target, "restore the shipped skill file")
    revision = commit(source, "verified update")
    monkeypatch.setattr(update, "latest_verified", fixed_revision(revision))
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    assert git(target, "diff", "--name-only", base, "--", SKILL_FILE) == SKILL_FILE
    assert update.check_scaffold_update(target, base)
    assert GENERATED_RUNNER in (target / WORKFLOW).read_text()


@pytest.mark.parametrize("reached", ["by its own path", "through a linked folder"])
def test_update_removes_a_skill_that_the_new_release_no_longer_ships(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, reached: str
) -> None:
    """The background update works in a temporary folder, and on macOS that folder is reached through a link (`/var` for `/private/var`)."""
    source, target, _ = release
    root = target
    if reached == "through a linked folder":
        alias = target.parent.with_name(target.parent.name + "-linked")
        alias.symlink_to(target.parent, target_is_directory=True)
        root = alias / target.name
    skill = ".agents/skills/client-report"
    link = ".claude/skills/client-report"
    installed = set(git(target, "ls-files", "--", skill, link).splitlines())
    assert link in installed
    assert skill + "/SKILL.md" in installed
    shutil.rmtree(source / skill)
    revision = commit(source, "release without the skill")
    monkeypatch.setattr(update, "latest_verified", fixed_revision(revision))
    update.update(root)
    assert_skill_removed(target, skill, installed)


@pytest.mark.parametrize(
    "changed", ["the skill link", "the skill folder", "a folder inside the skill"]
)
def test_a_skill_link_that_the_project_changed_still_stops_the_update(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, changed: str
) -> None:
    """A link that leads out of the checkout is the project's own: the update stops before it writes, and the files behind the link stay."""
    source, target, old = release
    skill = target / ".agents/skills/client-report"
    link = target / ".claude/skills/client-report"
    shared = target.parent / "shared/client-report"
    shared.parent.mkdir()
    if changed == "the skill link":
        shutil.copytree(skill, shared)
        link.unlink()
        link.symlink_to(shared, target_is_directory=True)
    elif changed == "the skill folder":
        skill.rename(shared)
        skill.symlink_to(shared, target_is_directory=True)
    else:
        (skill / "assets").rename(shared)
        (skill / "assets").symlink_to(shared, target_is_directory=True)
    commit(target, "project keeps the skill in a shared copy")
    kept = sorted(path.name for path in shared.rglob("*"))
    shutil.rmtree(source / ".agents/skills/client-report")
    revision = commit(source, "release without the skill")
    monkeypatch.setattr(update, "latest_verified", fixed_revision(revision))
    refusal = (
        "Local skill link differs"
        if changed == "the skill link"
        else "is reached through a linked folder"
    )
    with pytest.raises(ValueError, match=refusal):
        update.update(target)
    assert kept
    assert sorted(path.name for path in shared.rglob("*")) == kept
    assert json.loads((target / update.SOURCE_FILE).read_text())["revision"] == old


@pytest.mark.parametrize(
    "dropped",
    ["the whole skill", "the whole skill, cache absent", "one file of the skill"],
)
def test_an_update_never_deletes_in_the_cache_behind_a_retired_link(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, dropped: str
) -> None:
    """An old install linked each skill to a cache that checkouts shared. When the skill still ships, the update retires the link and writes real files; when the whole skill is dropped, nothing retires the link, so the update stops, also in a checkout where the cache is absent and the link leads nowhere. The cache keeps every file each way."""
    source, target, old = release
    skill = target / ".agents/skills/client-report"
    cache = target.parent / "main/.agents/hard-eng/skills/client-report"
    cache.parent.mkdir(parents=True)
    skill.rename(cache)
    skill.symlink_to(cache, target_is_directory=True)
    (target / ".claude/skills/client-report").unlink()
    commit(target, "old install: the skill is a link to the shared cache")
    assert (cache / "references/build.md").is_file()
    if dropped == "the whole skill, cache absent":
        shutil.rmtree(cache)
    kept = sorted(path.name for path in cache.rglob("*"))
    if dropped == "one file of the skill":
        (source / ".agents/skills/client-report/references/build.md").unlink()
    else:
        shutil.rmtree(source / ".agents/skills/client-report")
    revision = commit(source, "release that drops shipped files")
    monkeypatch.setattr(update, "latest_verified", fixed_revision(revision))
    if dropped != "one file of the skill":
        with pytest.raises(ValueError, match="is reached through a linked folder"):
            update.update(target)
        assert skill.is_symlink()
        assert json.loads((target / update.SOURCE_FILE).read_text())["revision"] == old
    else:
        update.update(target)
        assert not skill.is_symlink()
        assert (skill / "SKILL.md").is_file()
        assert not (skill / "references/build.md").exists()
    assert sorted(path.name for path in cache.rglob("*")) == kept


def test_files_that_a_removed_skill_hid_stay_hidden_after_the_update(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """The removed recorder skill had its own `.gitignore` for the packages and recordings that its setup made; the update that removes it keeps those files out of git."""
    source, target, _ = release
    skill = ".agents/skills/product-walkthrough-video"
    removed_ignore = source / ".agents/skills/.gitignore"
    shipped = removed_ignore.read_text()
    removed_ignore.unlink()
    (source / skill).mkdir()
    (source / skill / "SKILL.md").write_text("---\nname: recorder\n---\n")
    (source / skill / ".gitignore").write_text("node_modules/\nartifacts/\n")
    with_skill = commit(source, "earlier release that still ships the skill")
    monkeypatch.setattr(update, "latest_verified", fixed_revision(with_skill))
    update.update(target)
    package = target / skill / "node_modules/tool/index.js"
    video = target / skill / "artifacts/run.webm"
    for made in (package, video):
        made.parent.mkdir(parents=True)
        made.write_text("made by the skill's setup\n")
    assert git(target, "status", "--porcelain") == ""
    shutil.rmtree(source / skill)
    removed_ignore.write_text(shipped)
    without_skill = commit(source, "release without the skill")
    monkeypatch.setattr(update, "latest_verified", fixed_revision(without_skill))
    base = git(target, "rev-parse", "HEAD")
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    assert update.check_scaffold_update(target, base)
    assert not (target / skill / "SKILL.md").exists()
    assert not (target / ".claude/skills/product-walkthrough-video").is_symlink()
    assert package.is_file()
    assert video.is_file()
    assert git(target, "status", "--porcelain") == ""


COORDINATOR = ".agents/skills/trello-coordinator/"
RUN = COORDINATOR + "references/run.md"
SCRIPT = COORDINATOR + "scripts/trello_board/commands.py"
LOCAL_RULE = "- Project rule: reply in the card's language.\n"
LOCAL_CODE = "\n\ndef project_command() -> str:\n    return 'project'\n"


def release_now(source: Path, monkeypatch: pytest.MonkeyPatch, message: str) -> str:
    git(source, "add", ".")
    git(source, "commit", "-q", "--allow-empty", "-m", message)
    revision = git(source, "rev-parse", "HEAD")
    monkeypatch.setattr(update, "latest_verified", fixed_revision(revision))
    return revision


def verified_update(
    source: Path, target: Path, monkeypatch: pytest.MonkeyPatch, base: str
) -> set[str]:
    """Update the target to a new verified release; the paths changed since base."""
    release_now(source, monkeypatch, "release one")
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    changed = set(git(target, "diff", "--name-only", base).splitlines())
    assert all(map(local_edits.setup_may_write, changed))
    return changed


def edited_coordinator(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, Path]:
    """A project with the coordinator installed and its own committed lines in it."""
    source, target, _ = release
    (target / "trello.json").write_text('{"board": "https://trello.com/b/abc"}')
    commit(target, "connect the board")
    release_now(source, monkeypatch, "release one")
    update.update(target)
    with (target / RUN).open("a") as rules:
        rules.write(LOCAL_RULE)
    with (target / SCRIPT).open("a") as script:
        script.write(LOCAL_CODE)
    commit(target, "project coordinator edits")
    return source, target


def change_first_line(path: Path, line: str) -> None:
    lines = path.read_text().splitlines(keepends=True)
    path.write_text(line + "".join(lines[1:]))


def test_update_merges_local_coordinator_edits(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target = edited_coordinator(release, monkeypatch)
    base = git(target, "rev-parse", "HEAD")
    change_first_line(source / RUN, "# One coordinator run, release two\n")
    change_first_line(source / SCRIPT, 'import argparse\nRELEASE = "release two"\n')
    release_now(source, monkeypatch, "release two")
    update.update(target)
    for name, local, new in (
        (RUN, LOCAL_RULE, "release two"),
        (SCRIPT, LOCAL_CODE, "release two"),
    ):
        text = (target / name).read_text()
        assert local in text and new in text
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    assert update.check_scaffold_update(target, base)


def test_local_coordinator_edits_survive_two_releases(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target = edited_coordinator(release, monkeypatch)
    for number in ("two", "three"):
        change_first_line(source / RUN, f"# One coordinator run, release {number}\n")
        release_now(source, monkeypatch, f"release {number}")
        update.update(target)
        text = (target / RUN).read_text()
        assert text.startswith(f"# One coordinator run, release {number}\n")
        assert text.endswith(LOCAL_RULE)


def test_untouched_coordinator_file_keeps_local_edits(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target = edited_coordinator(release, monkeypatch)
    before = git(target, "rev-parse", "HEAD")
    release_now(source, monkeypatch, "release without coordinator changes")
    update.update(target)
    assert (target / RUN).read_text().endswith(LOCAL_RULE)
    assert RUN not in git(target, "diff", "--name-only", before, "HEAD").splitlines()


def test_overlapping_coordinator_edit_is_refused(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target = edited_coordinator(release, monkeypatch)
    change_first_line(target / RUN, "# Our coordinator run\n")
    commit(target, "project heading")
    head = git(target, "rev-parse", "HEAD")
    change_first_line(source / RUN, "# One coordinator run, release two\n")
    release_now(source, monkeypatch, "release two")
    with pytest.raises(ValueError, match=f"{RUN} has local edits on the same lines"):
        update.update(target)
    assert git(target, "rev-parse", "HEAD") == head
    assert git(target, "status", "--porcelain") == ""


def test_merged_coordinator_script_must_compile(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target = edited_coordinator(release, monkeypatch)
    head = git(target, "rev-parse", "HEAD")
    change_first_line(source / SCRIPT, "def broken(:\n")
    release_now(source, monkeypatch, "release two")
    with pytest.raises(ValueError, match=f"{SCRIPT} does not compile"):
        update.update(target)
    assert git(target, "rev-parse", "HEAD") == head


def update_beside_code_outside_the_sources(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, str]:
    source, target, _ = release
    for name in ("src/index.ts", "scripts/build.mjs"):
        (target / name).parent.mkdir(exist_ok=True)
        (target / name).write_text("export const a = 1;\n")
    manifest = target / "package.json"
    package = json.loads(manifest.read_text())
    package["scripts"] |= {
        "lint:boundaries": "bun run boundaries",
        "boundaries": "bun test boundaries",
    }
    manifest.write_text(json.dumps(package))
    commit(target, "code outside the listed sources")
    release_now(source, monkeypatch, "release one")
    update.update(target)
    assert '"sources": ["src"]' in (target / "hard-eng.gates.json").read_text()
    base = git(target, "rev-parse", "HEAD")
    release_now(source, monkeypatch, "release two")
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    return target, base


def after_the_gate_check(spy: Mock) -> list[str]:
    """The Git commands started after the last start that is not Git."""
    words = [call.args[0] for call in spy.call_args_list]
    last = max(
        (n for n, command in enumerate(words) if command[0] != "git"), default=-1
    )
    return [command[3 if command[1] == "-c" else 1] for command in words[last + 1 :]]


@pytest.mark.parametrize("hosted", [True, False])
def test_scaffold_update_check_refuses_code_outside_the_sources(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch, hosted: bool
) -> None:
    target, base = update_beside_code_outside_the_sources(release, monkeypatch)
    spy = Mock(side_effect=subprocess.Popen)
    monkeypatch.setattr(subprocess, "Popen", spy)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    if hosted:
        monkeypatch.setenv("GITHUB_ACTIONS", "true")
    with pytest.raises(ValueError, match="outside its sources: scripts"):
        update.check_scaffold_update(target, base)
    assert after_the_gate_check(spy) == ["ls-files", "check-attr"]


def test_a_quick_check_of_a_verified_update_leaves_the_sources_rule_to_the_full_check(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base = update_beside_code_outside_the_sources(release, monkeypatch)
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    monkeypatch.delenv("CI", raising=False)
    runner = load_module("runner", SOURCE / ".hooks/gate_runner.py")
    runner.__dict__["ROOT"] = target
    spy = Mock(side_effect=subprocess.Popen)
    monkeypatch.setattr(subprocess, "Popen", spy)
    assert runner.check(base=base, quick=True) == 0
    assert after_the_gate_check(spy) == []
    with pytest.raises(ValueError, match="outside its sources: scripts"):
        runner.check(base=base)


def test_the_step_of_the_update_refusal_works_on_the_update_branch(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base = update_beside_code_outside_the_sources(release, monkeypatch)
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    gates = target / "hard-eng.gates.json"
    gates.write_text(
        gates.read_text().replace('"sources": ["src"]', '"sources": ["scripts", "src"]')
    )
    commit(target, "list the scripts folder")
    assert not update.check_scaffold_update(target, base)
    packages = parse_config(gates.read_text())["packages"]
    require_listed_sources(
        target, packages, repository_files(target), python_only=False
    )


def test_an_update_adds_the_biome_entry_and_stays_an_update(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    (target / "biome.json").write_text(
        '{\n  "files": {\n    "includes": ["**"]\n  }\n}\n'
    )
    base = commit(target, "project Biome settings")
    release_now(source, monkeypatch, "release one")
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    assert '"!.hooks"' in (target / "biome.json").read_text()
    changed = set(git(target, "diff", "--name-only", base).splitlines())
    assert "biome.json" in changed
    assert change_size.update_only(target, base, changed)


def test_an_update_branch_with_no_plan_of_its_own_names_no_unrelated_draft_plan(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    capfd: pytest.CaptureFixture[str],
) -> None:
    source, target, _ = release
    other = target / "features/other-work/PLAN.md"
    other.parent.mkdir(parents=True)
    other.write_text("# Other work\nStatus: Draft\n")
    base = commit(target, "an unrelated Draft plan")
    changed = verified_update(source, target, monkeypatch, base)
    assert change_size.update_only(target, base, changed)
    capfd.readouterr()
    assert plans.validate_plans(target, base, "Complete") == "Complete"
    assert "other-work" not in capfd.readouterr().out


def test_an_update_branch_with_a_repair_commit_names_the_plan_it_read_and_why(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    other = target / "features/other-work/PLAN.md"
    other.parent.mkdir(parents=True)
    other.write_text("# Other work\nStatus: Draft\n")
    base = commit(target, "an unrelated Draft plan")
    git(target, "switch", "-qc", "hard-eng/update")
    release_now(source, monkeypatch, "release one")
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    (target / "repair.py").write_text(
        "".join(f"def repaired_{n}() -> int:\n    return {n}\n" for n in range(15))
    )
    commit(target, "repair the project for the new release")
    with pytest.raises(ValueError) as refusal:
        plans.validate_plans(target, base, "Complete")
    message = str(refusal.value)
    assert message.startswith("features/other-work/PLAN.md: ")
    assert message.endswith(
        "If that plan is for another task, add a plan for this change."
    )


def web_project(target: Path, **extra: object) -> str:
    """A project with screens in `src` and a shared folder `src/ui`, whose shipping policy has no `ui_library`."""
    gates = target / "hard-eng.gates.json"
    config = json.loads(gates.read_text())
    config["shipping"] = {
        key: value for key, value in default_policy().items() if key != "ui_library"
    } | {"ui_paths": ["src/**"], **extra}
    gates.write_text(json.dumps(config))
    (target / "src/ui").mkdir(parents=True)
    (target / "src/ui/Button.tsx").write_text(
        "export const Button = () => <button>Go</button>;\n"
    )
    (target / "src/App.tsx").write_text("export const App = () => <p>Hi</p>;\n")
    return commit(target, "a web project with no ui_library")


def test_an_update_leaves_the_ui_library_key_to_the_project(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """A release that does not read the key refuses a pushed policy that holds it, and a replay of the update must plan no change."""
    source, target, _ = release
    base = web_project(target)
    release_now(source, monkeypatch, "release one")
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    saved = json.loads((target / "hard-eng.gates.json").read_text())["shipping"]
    assert "ui_library" not in saved
    assert git(target, "rev-list", "--count", f"{base}..HEAD") == "1"
    changed = set(git(target, "show", "--name-only", "--format=", "HEAD").splitlines())
    assert "hard-eng.gates.json" not in changed
    assert change_size.update_only(target, base, changed)
    assert update.check_scaffold_update(target, base)
    policy = shipping.load_policy(target)
    assert policy is not None and policy["ui_library"] == []
    assert gate_config.load_groups(target)


def test_a_first_install_writes_the_ui_library_default(
    release: tuple[Path, Path, str],
) -> None:
    _, target, _ = release
    web_project(target)
    config = json.loads((target / "hard-eng.gates.json").read_text())
    add_ui_library(target, config)
    assert config["shipping"]["ui_library"] == ["src/ui/*"]


def test_a_first_install_takes_the_ui_library_that_ui_library_md_names(
    release: tuple[Path, Path, str],
) -> None:
    """#954: the index already names the shared folder, so the install writes that pattern, not a guess the index lacks."""
    _, target, _ = release
    web_project(target)
    (target / "UI-LIBRARY.md").write_text(
        "# UI library\n\n## `src/ui/**`\n\n### atom\n- `Button` — a part\n"
    )
    commit(target, "an index that names src/ui/**")
    config = json.loads((target / "hard-eng.gates.json").read_text())
    add_ui_library(target, config)
    assert config["shipping"]["ui_library"] == ["src/ui/**"]


def test_an_update_leaves_an_existing_ui_library_key_alone(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    base = web_project(target, ui_library=["src/shared/*"])
    release_now(source, monkeypatch, "release one")
    update.update(target)
    saved = json.loads((target / "hard-eng.gates.json").read_text())["shipping"]
    assert saved["ui_library"] == ["src/shared/*"]
    assert "hard-eng.gates.json" not in git(target, "diff", "--name-only", base)


def test_setup_writes_no_library_for_a_components_folder(
    release: tuple[Path, Path, str],
) -> None:
    """A folder named `components` holds screens too; a guessed library there hides every base element inside it."""
    _, target, _ = release
    web_project(target)
    (target / "src/ui/Button.tsx").rename(target / "src/Button.tsx")
    (target / "src/components").mkdir()
    (target / "src/components/Card.tsx").write_text(
        "export const Card = () => <button>Go</button>;\n"
    )
    commit(target, "a components folder")
    config = json.loads((target / "hard-eng.gates.json").read_text())
    add_ui_library(target, config)
    assert "ui_library" not in config["shipping"]


@pytest.mark.parametrize(
    "deployment", [["python3", "-c", "print('DEPLOY')"], ["trivy", "config", "."]]
)
def test_the_full_check_of_an_update_loads_the_gates_file_with_its_release(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    deployment: list[str],
) -> None:
    source, target, _ = release
    base = loading_project(target, deployment)
    revision = commit(source, "next release")
    monkeypatch.setattr(update, "latest_verified", fixed_revision(revision))
    assert revision in update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    monkeypatch.setitem(tool_setup.ROLE_TOOLS["shared"], "deployment", ("trivy",))

    assert update.check_scaffold_update(target, base, sources=False)
    if deployment[0] == "trivy":
        assert update.check_scaffold_update(target, base)
    else:
        with pytest.raises(ValueError, match="the deployment check must run `trivy`"):
            update.check_scaffold_update(target, base)


def test_an_update_that_adds_codex_rules_stays_a_verified_scaffold_update(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    rules = target / ".codex/rules/hard-eng.rules"
    assert rules.is_file()
    rules.unlink()
    base = commit(target, "installed before codex rules existed")
    release_now(source, monkeypatch, "next release")

    update.update(target)

    changed = set(git(target, "diff", "--name-only", base).splitlines())
    assert ".codex/rules/hard-eng.rules" in changed
    installed = changed - {update.DEBT_FILE}
    assert all(update.maybe_installed(name) for name in installed)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    assert update.check_scaffold_update(target, base)
    assert update.installed_update_paths(target, base) == installed
    assert change_size.update_only(target, base, changed)
    expected = rules.read_text()
    rules.write_text("# tampered\n")
    commit(target, "tampered codex rules")
    assert not update.check_scaffold_update(target, base)
    copy = target.parent / "elsewhere.rules"
    copy.write_text(expected)
    rules.unlink()
    rules.symlink_to(copy)
    commit(target, "symlinked codex rules")
    with pytest.raises(ValueError, match=r"\.codex/rules/hard-eng\.rules is a symlink"):
        update.check_scaffold_update(target, base)


def test_update_that_changes_the_project_rules_file_does_not_prove_the_project_checks(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """Escaped bug: a root AGENTS.md change in a verified update skipped every project check that reads that file."""
    source, target, _ = release
    base = git(target, "rev-parse", "HEAD")
    with (source / "AGENTS.md").open("a") as rules:
        rules.write("- A new shared rule.\n")
    release_now(source, monkeypatch, "release with a rule")
    update.update(target)
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    assert "AGENTS.md" in git(target, "diff", "--name-only", base).splitlines()
    assert update.check_scaffold_update(target, base)
    assert not update.check_scaffold_update(target, base, rules_proven=False)


def test_the_runner_takes_an_update_as_proof_unless_it_changes_the_rules_file(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    source, target, _ = release
    runner = load_module("runner_proof", SOURCE / ".hooks/gate_runner.py")
    runner.__dict__["ROOT"] = target
    monkeypatch.setattr(update, "verified_revision", Mock(return_value=True))
    base = git(target, "rev-parse", "HEAD")
    with (source / RUN).open("a") as extra:
        extra.write("- Release note.\n")
    release_now(source, monkeypatch, "release without a rule")
    update.update(target)
    assert "AGENTS.md" not in git(target, "diff", "--name-only", base).splitlines()
    assert runner.proven_elsewhere(base)
    later = git(target, "rev-parse", "HEAD")
    with (source / "AGENTS.md").open("a") as rules:
        rules.write("- Another shared rule.\n")
    release_now(source, monkeypatch, "release with a rule")
    update.update(target)
    assert "AGENTS.md" in git(target, "diff", "--name-only", later).splitlines()
    assert not runner.proven_elsewhere(later)


def start_script_update(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> tuple[Path, str, set[str]]:
    """A Supabase project with an E2E suite, updated to a release that writes its start script."""
    source, target, _ = release
    manifest = json.loads((target / "package.json").read_text())
    manifest["scripts"] |= {"dev": "vite", "test:e2e": "bun test e2e"}
    (target / "package.json").write_text(json.dumps(manifest))
    (target / "supabase").mkdir()
    (target / "supabase/config.toml").write_text('project_id = "app"\n')
    (target / "environments").mkdir()
    (target / "environments/local.json").write_text(
        '{"supabase": {"url": "http://127.0.0.1:54321"}}'
    )
    base = commit(target, "a Supabase project with an E2E suite")
    return target, base, verified_update(source, target, monkeypatch, base)


def test_a_setup_plan_timeout_leaves_the_update_unproven_and_names_why(
    release: tuple[Path, Path, str],
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    import ci_setup
    import source_trees
    from agent_hooks import HOOK_FILES

    target, base, changed = start_script_update(release, monkeypatch)
    owned = {".github/workflows/hard-eng.yml", ".gitlab-ci.yml", *HOOK_FILES.values()}
    names = changed - owned
    source_trees.forget_all()
    timeout = Mock(side_effect=subprocess.TimeoutExpired("git worktree", 120))
    monkeypatch.setattr(ci_setup, "base_plan", timeout)
    assert change_size.update_written(target, base, names) == set()
    assert not change_size.update_only(target, base, changed)
    assert not update.check_scaffold_update(target, base, rules_proven=False)
    assert timeout.called
    assert "could not prove the update" in capsys.readouterr().err
    source_trees.forget_all()


def test_one_check_plans_the_updated_and_the_base_tree_once_for_an_update_with_setup_files(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    from project_files import keeping

    target, base, changed = start_script_update(release, monkeypatch)
    plans = Mock(side_effect=update.update_plan)
    monkeypatch.setattr(update, "update_plan", plans)
    with keeping("references", "listings"):
        assert update.check_scaffold_update(target, base, rules_proven=False)
        assert change_size.update_only(target, base, changed)
        assert change_size.update_written(target, base, changed) == changed
    replaced = [call.kwargs.get("replace", False) for call in plans.call_args_list]
    assert sorted(replaced) == [False, True]


def test_an_update_that_writes_the_start_script_adds_its_shell_check_and_stays_an_update(
    release: tuple[Path, Path, str], monkeypatch: pytest.MonkeyPatch
) -> None:
    target, base, changed = start_script_update(release, monkeypatch)
    setup_files = {
        "scripts/local-stack.sh",
        "hard-eng.gates.json",
        ".gitignore",
        ".agents/mcp_config.json",
        ".codex/config.toml",
        ".mcp.json",
    }
    assert setup_files <= changed
    assert not any(update.maybe_installed(name) for name in setup_files)
    assert setup_files <= change_size.update_written(target, base, changed)
    shell = [
        gate
        for gate in json.loads((target / "hard-eng.gates.json").read_text())["shared"]
        if gate.get("role") == "shell"
    ]
    assert [gate["command"] for gate in shell] == [
        ["shellcheck", "--norc", "--", "scripts/local-stack.sh"]
    ]
    servers = json.loads((target / ".mcp.json").read_text())["mcpServers"]
    assert servers["supabase-local"]["url"] == "http://127.0.0.1:54321/mcp"
    assert gate_config.load_groups(target)
    assert change_size.update_only(target, base, changed)
    assert update.check_scaffold_update(target, base, rules_proven=False)
    gates = target / "hard-eng.gates.json"
    written = gates.read_text()
    gates.write_text(written.replace('"parallel": true', '"parallel": false', 1))
    commit(target, "hand edit to the gates file")
    assert not update.check_scaffold_update(target, base, rules_proven=False)
    gates.write_text(written)
    commit(target, "undo the hand edit")
    (target / "project.txt").write_text("a project edit beside the update\n")
    commit(target, "project edit")
    assert not change_size.update_only(
        target, base, set(git(target, "diff", "--name-only", base).splitlines())
    )
    assert not update.check_scaffold_update(target, base, rules_proven=False)
