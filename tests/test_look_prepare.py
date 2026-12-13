"""`look prepare`: one command takes every capture the UI evidence check needs at HEAD, then runs `look` once."""

import argparse
import functools
import json
import os
import re
import sys
from pathlib import Path
from urllib.parse import urlparse

import browser
import local_ui_proof
import look
import pytest
import ui_measure
from conftest import commit
from test_local_ui_proof import (
    clear_ci,
    surface_ux,
    three_route_plans,
    web_change_repo,
)
from test_look import PNG, good_answer, install_agent
from test_push_text_checks import push_check
from test_ui_drift import library_repo, two_parts

SIGNED_IN = {"/staff"}


def fake_capture(
    root: Path,
    argv: list[str],
    opened: list[str],
    parts: tuple[list[dict[str, object]], ...] = (),
) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("url")
    parser.add_argument("--session")
    parser.add_argument("--name")
    parser.add_argument("--state")
    args = parser.parse_args(argv)
    opened.append(args.url)
    route = urlparse(args.url)._replace(scheme="", netloc="").geturl()
    if route in SIGNED_IN and not (args.state and Path(args.state).is_file()):
        route = "/login"
    folder = root / ".hard-eng/browser"
    folder.mkdir(parents=True, exist_ok=True)
    for width in browser.WIDTHS:
        image = folder / f"{args.name}-{width}.png"
        image.write_bytes(PNG + f"{args.name}-{width}".encode())
        measured: dict[str, object] | None = (
            {"parts": parts[len(opened) - 1]} if parts else None
        )
        ui_measure.write_record(root, image, width, [], route, measured=measured)
    return 0


def fake_browser(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """Fake captures on a host whose Chrome sandbox can start, so a CI runner's user namespace limit does not refuse them."""
    opened: list[str] = []
    monkeypatch.setattr(browser, "USERNS_LIMIT", tmp_path / "no-userns-limit")
    monkeypatch.setattr(
        browser, "capture", functools.partial(fake_capture, opened=opened)
    )
    return opened


def fake_reviewer(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, images: int) -> str:
    tools = os.environ["PATH"]
    (tmp_path / "bin").mkdir()
    monkeypatch.setenv(
        "PATH",
        os.pathsep.join(
            [
                str(tmp_path / "bin"),
                str(Path(sys.executable).parent),
                "/usr/bin",
                "/bin",
            ]
        ),
    )
    monkeypatch.setenv("XDG_CONFIG_HOME", str(tmp_path / "xdg"))
    for name in ("CODEX_THREAD_ID", "CLAUDECODE", "ANTIGRAVITY_AGENT"):
        monkeypatch.delenv(name, raising=False)
    install_agent(tmp_path, "claude", images, good_answer(images))
    return tools


def test_look_prepare_takes_every_missing_capture_and_the_look_so_the_push_check_passes(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    import gate_runner

    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path / "work")
    tools = fake_reviewer(tmp_path, monkeypatch, 9)
    opened = fake_browser(tmp_path, monkeypatch)
    command = ["prepare", "--url", "http://127.0.0.1:9/", "--host", "claude"]

    assert look.look_main(root, command) == 1
    assert "--route '/c/[id]=<page>'" in capsys.readouterr().out
    assert opened == []

    assert look.look_main(root, [*command, "--route", "/c/[id]=/c/abc"]) == 0
    assert opened == [
        "http://127.0.0.1:9/account",
        "http://127.0.0.1:9/settings",
        "http://127.0.0.1:9/c/abc",
    ]
    out = capsys.readouterr().out
    assert "the route groups name 3 plans" in out
    assert "reads no Decision or scope line of a plan" in out
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    monkeypatch.setenv("PATH", tools)
    assert push_check(gate_runner, root, monkeypatch) == 0


def test_look_prepare_takes_every_capture_when_a_page_has_findings(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    root = three_route_plans(tmp_path / "work")
    fake_reviewer(tmp_path, monkeypatch, 9)
    opened = fake_browser(tmp_path, monkeypatch)

    def found(given_root: Path, argv: list[str]) -> int:
        return fake_capture(given_root, argv, opened) or 1

    monkeypatch.setattr(browser, "capture", found)
    command = ["prepare", "--url", "http://127.0.0.1:9/", "--host", "claude"]

    assert look.look_main(root, [*command, "--route", "/c/[id]=/c/abc"]) == 0
    assert len(opened) == 3


def test_look_prepare_passes_the_saved_sign_in_so_a_signed_in_route_passes_the_push_check(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    import gate_runner

    clear_ci(monkeypatch)
    root = web_change_repo(tmp_path / "work", ux=surface_ux("/staff"))
    saved = root / ".hard-eng/browser/state/staff.json"
    saved.parent.mkdir(parents=True)
    saved.write_text("{}\n")
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    assert "--state .hard-eng/browser/state/staff.json`" in problem
    tools = fake_reviewer(tmp_path, monkeypatch, 3)
    opened = fake_browser(tmp_path, monkeypatch)
    command = ["prepare", "--url", "http://127.0.0.1:9", "--host", "claude"]

    assert look.look_main(root, command) == 1
    assert "/login" in capsys.readouterr().out

    assert look.look_main(root, [*command, "--state", str(saved)]) == 0
    assert opened == ["http://127.0.0.1:9/staff"] * 2
    monkeypatch.setenv("PATH", tools)
    assert push_check(gate_runner, root, monkeypatch) == 0


def prepared(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    root: Path,
    images: int,
    real: tuple[str, ...] = (),
) -> tuple[str, list[str]]:
    clear_ci(monkeypatch)
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main")
    assert problem is not None
    fake_reviewer(tmp_path, monkeypatch, images)
    opened = fake_browser(tmp_path, monkeypatch)
    routes = [part for route in real for part in ("--route", route)]
    command = ["prepare", "--url", "http://127.0.0.1:9", "--host", "claude", *routes]
    assert look.look_main(root, command) == 0
    assert local_ui_proof.local_ui_proof_problem(root, "origin/main") is None
    return problem, opened


def test_look_prepare_takes_every_route_of_a_library_change_and_looks_at_each(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = library_repo(
        tmp_path / "work", monkeypatch, surface_ux("/account, /settings, /c/[id]")
    )
    commit(root, "library change on three routes")
    problem, opened = prepared(tmp_path, monkeypatch, root, 9, ("/c/[id]=/c/abc",))
    assert problem.startswith("4 items are missing")
    for number, (route, name) in enumerate(
        (("/account", "account"), ("/settings", "settings"), ("/c/[id]", "c-id")),
        start=1,
    ):
        assert f"\n{number}. Route group {route} (PLAN.md):" in problem
        assert f"under one name, `{name}`" in problem
    assert "--route '/c/[id]=/c/<value>'" in problem
    assert opened == [
        "http://127.0.0.1:9/account",
        "http://127.0.0.1:9/settings",
        "http://127.0.0.1:9/c/abc",
    ]


def test_look_prepare_takes_one_capture_of_a_screen_change_on_two_routes(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = web_change_repo(tmp_path / "work", ux=surface_ux("/account, /settings"))
    problem, opened = prepared(tmp_path, monkeypatch, root, 3)
    assert problem.startswith("2 items are missing")
    assert "\n1. Route group /account, /settings (PLAN.md):" in problem
    assert opened == ["http://127.0.0.1:9/account"]


@pytest.mark.parametrize("case", ["plain", "library", "two-plans", "existing-capture"])
def test_look_prepare_stops_on_a_surface_line_that_names_no_route(
    case: str,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    clear_ci(monkeypatch)
    prose = "every `/console` route"
    if case == "library":
        root = library_repo(tmp_path / "work", monkeypatch, surface_ux(prose))
        commit(root, "library change with prose surface")
        expected_plan = "PLAN.md"
    elif case == "two-plans":
        root = route_plans(tmp_path / "work", ("/account", prose))
        expected_plan = "features/ui-1/PLAN.md"
    else:
        root = web_change_repo(tmp_path / "work", ux=surface_ux(prose))
        expected_plan = "PLAN.md"
    fake_reviewer(tmp_path, monkeypatch, 3)
    opened = fake_browser(tmp_path, monkeypatch)
    if case == "existing-capture":
        browser.dispatch(
            root, ["capture", "http://127.0.0.1:9", "--session", "s", "--name", "after"]
        )
        opened.clear()
    command = ["prepare", "--url", "http://127.0.0.1:9", "--host", "claude"]
    assert look.look_main(root, command) == 1
    out = capsys.readouterr().out
    assert f"{expected_plan}: `Surface: Existing — {prose}," in out
    assert "Surface: Existing — /settings, rendered by" in out
    assert "this change is native" not in out
    assert opened == []


def _mixed_web_swift_repo(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    swift_path: str = "ios/Toolbar.swift",
    swift_body: str = 'struct Toolbar: View { var body: some View { Text("New") } }\n',
) -> tuple[Path, str]:
    root = web_change_repo(tmp_path / "work")
    clear_ci(monkeypatch)
    gates = json.loads((root / "hard-eng.gates.json").read_text())
    gates["packages"].append({"path": "ios", "language": "swift", "checks": []})
    gates["shipping"]["ui_paths"] = ["src/**", "ios/**"]
    (root / "hard-eng.gates.json").write_text(json.dumps(gates))
    target = root / swift_path
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(swift_body)
    base_plan = (root / "PLAN.md").read_text()
    (root / "PLAN.md").unlink()
    return root, base_plan


def _write_surface_plan(root: Path, rel: str, base_plan: str, surface: str) -> None:
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        base_plan.replace(
            "Surface: Existing — /account, rendered by app/account/page.tsx",
            f"Surface: Existing — {surface}",
        )
    )


@pytest.mark.parametrize(
    ("swift_path", "swift_body", "extra_files", "surface"),
    [
        (
            "ios/Toolbar.swift",
            'struct Toolbar: View { var body: some View { Text("New") } }\n',
            {},
            "Settings toolbar in ios/Toolbar.swift",
        ),
        (
            "ios/SettingsModel.swift",
            'struct SettingsModel { let label = "New" }\n',
            {},
            "Settings model in ios/SettingsModel.swift",
        ),
        (
            "ios/Toolbar.swift",
            'struct Toolbar: View { var body: some View { Text("New") } }\n',
            {"ios/App.xcodeproj/project.pbxproj": "// !$*UTF8*$!\n{}\n"},
            "Settings toolbar in ios/Toolbar.swift and ios/App.xcodeproj/project.pbxproj",
        ),
        (
            "ios/SettingsModel.swift",
            'struct SettingsModel { let label = "New" }\n',
            {"ios/App.xcodeproj/project.pbxproj": "// !$*UTF8*$!\n{}\n"},
            "Settings model in ios/SettingsModel.swift and ios/App.xcodeproj/project.pbxproj",
        ),
    ],
    ids=[
        "visible-swift",
        "candidate-only-swift",
        "visible-swift-plus-pbxproj",
        "candidate-swift-plus-pbxproj",
    ],
)
def test_look_prepare_ignores_a_route_free_native_plan_on_a_mixed_branch(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    swift_path: str,
    swift_body: str,
    extra_files: dict[str, str],
    surface: str,
) -> None:
    root, base_plan = _mixed_web_swift_repo(
        tmp_path, monkeypatch, swift_path=swift_path, swift_body=swift_body
    )
    for rel, text in extra_files.items():
        (path := root / rel).parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    _write_surface_plan(
        root, "features/web/PLAN.md", base_plan, "/settings, rendered by src/App.tsx"
    )
    _write_surface_plan(root, "features/native/PLAN.md", base_plan, surface)
    commit(root, "mixed web and native plans")
    fake_reviewer(tmp_path, monkeypatch, 3)
    opened = fake_browser(tmp_path, monkeypatch)
    command = ["prepare", "--url", "http://127.0.0.1:9", "--host", "claude"]
    assert look.look_main(root, command) == 0
    assert opened == ["http://127.0.0.1:9/settings"]


def test_malformed_surface_with_candidate_only_swift_file_is_refused(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, base_plan = _mixed_web_swift_repo(
        tmp_path,
        monkeypatch,
        swift_path="ios/SettingsModel.swift",
        swift_body='struct SettingsModel { let label = "New" }\n',
    )
    _write_surface_plan(
        root,
        "features/dashboard/PLAN.md",
        base_plan,
        "/dashboard, rendered by src/App.tsx",
    )
    _write_surface_plan(
        root,
        "features/settings/PLAN.md",
        base_plan,
        "`/settings, rendered by ios/SettingsModel.swift",
    )
    commit(root, "malformed settings surface with candidate-only swift file")
    opened = fake_browser(tmp_path, monkeypatch)
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main") or ""
    assert "unclosed backtick" in problem
    command = ["prepare", "--url", "http://127.0.0.1:9", "--host", "claude"]
    assert look.look_main(root, command) == 1
    assert "unclosed backtick" in capsys.readouterr().out
    assert opened == []


def test_look_prepare_refuses_mixed_plan_naming_swift_view_and_web_ts_candidate(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, base_plan = _mixed_web_swift_repo(tmp_path, monkeypatch)
    (root / "src/settingsLabels.ts").write_text('export const TITLE = "Settings";\n')
    _write_surface_plan(
        root,
        "features/dashboard/PLAN.md",
        base_plan,
        "/dashboard, rendered by src/App.tsx",
    )
    _write_surface_plan(
        root,
        "features/settings/PLAN.md",
        base_plan,
        "Settings toolbar in ios/Toolbar.swift and src/settingsLabels.ts",
    )
    commit(root, "mixed plan naming swift view and non-visible ts file")
    opened = fake_browser(tmp_path, monkeypatch)
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main") or ""
    assert "features/settings/PLAN.md" in problem
    command = ["prepare", "--url", "http://127.0.0.1:9", "--host", "claude"]
    assert look.look_main(root, command) == 1
    assert "features/settings/PLAN.md" in capsys.readouterr().out
    assert opened == []


def test_mixed_multi_native_plan_branch_reads_gates_config_at_most_once(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from pathlib import PurePosixPath

    import native_ui
    import ui_needs

    root, base_plan = _mixed_web_swift_repo(tmp_path, monkeypatch)
    (root / "ios/Package.swift").write_text(
        '// swift-tools-version: 5.9\nimport PackageDescription\nlet package = Package(name: "App")\n'
    )
    (root / "ios/Other.swift").write_text(
        'struct Other: View { var body: some View { Text("Other") } }\n'
    )
    _write_surface_plan(
        root, "features/web/PLAN.md", base_plan, "/settings, rendered by src/App.tsx"
    )
    for folder, swift in (
        ("native-a", "ios/Toolbar.swift"),
        ("native-b", "ios/Other.swift"),
    ):
        _write_surface_plan(
            root, f"features/{folder}/PLAN.md", base_plan, f"Native screen in {swift}"
        )
    commit(root, "mixed branch with two route-free native plans")
    context = local_ui_proof.local_visible_context(root, "origin/main")
    assert context is not None
    package_file = root / "ios/Package.swift"
    package_reads = 0
    parses = 0
    ls_files_calls = 0
    real_read_text = Path.read_text
    real_parse = native_ui._parse_gate_ui_context
    real_listed = native_ui.listed_names

    def count_package_read(
        self: Path, encoding: str | None = None, errors: str | None = None
    ) -> str:
        nonlocal package_reads
        if self == package_file:
            package_reads += 1
        return real_read_text(self, encoding=encoding, errors=errors)

    def count_parse(
        text: str | None,
    ) -> tuple[list[tuple[PurePosixPath, str]], list[str]]:
        nonlocal parses
        parses += 1
        return real_parse(text)

    def count_listed(repo_root: Path) -> list[str]:
        nonlocal ls_files_calls
        ls_files_calls += 1
        return real_listed(repo_root)

    monkeypatch.setattr(Path, "read_text", count_package_read)
    monkeypatch.setattr(native_ui, "_parse_gate_ui_context", count_parse)
    monkeypatch.setattr(native_ui, "listed_names", count_listed)
    result = ui_needs.ui_evidence(root, "origin/main", context)
    assert isinstance(result, ui_needs.UiEvidence)
    assert [group.routes for group in result.groups] == [("/settings",)]
    assert parses == 1 and package_reads == 1 and ls_files_calls == 1


def test_routed_multi_plan_web_branch_skips_per_file_native_checks(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import ui_needs

    clear_ci(monkeypatch)
    root = route_plans(tmp_path / "work", ("/account", "/settings"))
    (root / "src/icon.svg").write_text("<svg viewBox='0 0 10 10'></svg>\n")
    commit(root, "add svg to routed multi-plan web branch")
    calls: list[list[str]] = []
    real_is_native = ui_needs.is_native

    def count_native(paths: list[str], repo_root: Path) -> bool:
        calls.append(list(paths))
        return real_is_native(paths, repo_root)

    monkeypatch.setattr(ui_needs, "is_native", count_native)
    context = local_ui_proof.local_visible_context(root, "origin/main")
    assert context is not None
    ui_needs.ui_evidence(root, "origin/main", context)
    assert len(calls) == 1


def test_local_complete_check_refuses_a_route_free_web_plan_directly(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    clear_ci(monkeypatch)
    prose = "every `/console` route"
    root = web_change_repo(tmp_path / "work", ux=surface_ux(prose))
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main") or ""
    assert f"PLAN.md: `Surface: Existing — {prose}," in problem
    assert "look prepare" not in problem


def test_look_prepare_refuses_cross_platform_route_free_plan_beside_backend_plan(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root, base_plan = _mixed_web_swift_repo(tmp_path, monkeypatch)
    (root / "features/settings").mkdir(parents=True)
    (root / "features/settings/PLAN.md").write_text(
        base_plan.replace(
            "Surface: Existing — /account, rendered by app/account/page.tsx",
            "Surface: Existing — Settings toolbar in ios/Toolbar.swift",
        )
    )
    (root / "features/backend").mkdir(parents=True)
    (root / "features/backend/PLAN.md").write_text(
        base_plan.split("## ux_reference\n")[0]
        + "## ux_reference\n\nN/A — backend only.\n\n## Verification\n"
        + base_plan.split("## Verification\n")[1]
    )
    commit(root, "cross-platform settings plan beside backend plan")
    opened = fake_browser(tmp_path, monkeypatch)
    problem = local_ui_proof.local_ui_proof_problem(root, "origin/main") or ""
    assert "features/settings/PLAN.md: `Surface: Existing — Settings toolbar" in problem
    command = ["prepare", "--url", "http://127.0.0.1:9", "--host", "claude"]
    assert look.look_main(root, command) == 1
    out = capsys.readouterr().out
    assert "features/settings/PLAN.md: `Surface: Existing — Settings toolbar" in out
    assert "this change is native" not in out
    assert opened == []


def route_plans(tmp_path: Path, surfaces: tuple[str, ...]) -> Path:
    root = web_change_repo(tmp_path)
    base_plan = (root / "PLAN.md").read_text()
    (root / "PLAN.md").unlink()
    for number, surface in enumerate(surfaces):
        (root / f"features/ui-{number}").mkdir(parents=True)
        (root / f"features/ui-{number}/PLAN.md").write_text(
            base_plan.replace("Existing — /account,", f"Existing — {surface},")
        )
    commit(root, "route plans")
    return root


@pytest.mark.parametrize(
    "surfaces",
    [
        ("/", "/home"),
        ("/c/[id]", "/c/[id], /settings"),
        ("/account/billing", "/account-billing"),
        ("/reports?view=a", "/reports?view=b"),
        ("/#/users", "/#/orders"),
    ],
)
def test_look_prepare_gives_each_route_group_its_own_capture_name(
    surfaces: tuple[str, ...], tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = route_plans(tmp_path / "work", surfaces)
    problem, opened = prepared(tmp_path, monkeypatch, root, 6, ("/c/[id]=/c/abc",))
    names = re.findall(r"under one name, `([^`]+)`", problem)
    assert len(names) == 2 and len(set(names)) == 2
    assert not any(set(name) & set("?#&=") for name in names)
    for name in names:
        assert (root / f".hard-eng/browser/{name}-390.png").is_file()
    assert len(opened) == 2


def test_look_prepare_prints_every_drifted_part_at_every_width_and_stops_once(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    root = route_plans(tmp_path / "work", ("/account", "/settings"))
    clear_ci(monkeypatch)
    drifted = (two_parts(12, 4, "/account"), two_parts(16, 12, "/settings"))
    opened = fake_browser(tmp_path, monkeypatch)
    capture = functools.partial(fake_capture, opened=opened, parts=drifted)
    monkeypatch.setattr(browser, "capture", capture)
    command = ["prepare", "--url", "http://127.0.0.1:9", "--host", "claude"]

    assert look.look_main(root, command) == 1
    out = capsys.readouterr().out
    assert len(opened) == 2
    assert out.count("look prepare:") == 1
    lines = re.findall(
        r"draw the same part \((\w+) `li` and \1 `li`\) with (.+?) \(limit 1 px\) at (\d+) px",
        out,
    )
    assert sorted(lines) == sorted(
        (name, lengths, str(width))
        for width in browser.WIDTHS
        for name, lengths in (
            ("Name", "padding 12 against 16"),
            ("Total", "gap 4 against 12"),
        )
    )


def test_look_prepare_takes_a_page_for_a_name_route_with_a_query(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = web_change_repo(tmp_path / "work", ux=surface_ux("/c/[id]?tab=notes"))
    _, opened = prepared(
        tmp_path, monkeypatch, root, 3, ("/c/[id]?tab=notes=/c/abc?tab=notes",)
    )
    assert opened == ["http://127.0.0.1:9/c/abc?tab=notes"]


def test_look_prepare_passes_the_one_plan_that_its_route_groups_name(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = web_change_repo(tmp_path / "work")
    clear_ci(monkeypatch)
    fake_browser(tmp_path, monkeypatch)
    given: list[list[str]] = []

    def looked(_root: Path, argv: list[str]) -> int:
        given.append(argv)
        return 0

    monkeypatch.setattr(look, "look_command", looked)
    assert look.look_main(root, ["prepare", "--url", "http://127.0.0.1:9"]) == 0
    assert given and given[0][:2] == ["--plan", "PLAN.md"]


def test_look_prepare_keeps_the_query_of_the_base_url(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root = web_change_repo(tmp_path / "work")
    clear_ci(monkeypatch)
    opened = fake_browser(tmp_path, monkeypatch)

    def looked(_root: Path, _argv: list[str]) -> int:
        return 0

    monkeypatch.setattr(look, "look_command", looked)
    look.look_main(root, ["prepare", "--url", "http://127.0.0.1:9/?view=main"])
    assert opened == ["http://127.0.0.1:9/account?view=main"]
