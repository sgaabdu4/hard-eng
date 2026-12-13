"""HE-UI-SOURCE early shell: the HTML entry of a client-rendered web app shows its frame before the code runs (#1201 Rule 3)."""

import json
import sys
from pathlib import Path

import pytest
from conftest import commit, init
from debt import DEBT_FILE
from debt_rules import rule_lines
from ui_shell import BLANK_ENTRY, shell_findings
from whole_project import validate_whole_project, whole_blocks

VITE = """<!doctype html>
<html lang="en">
  <head><meta charset="UTF-8" /><title>Orders</title></head>
  <body>
    MOUNT
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
"""
FLUTTER = """<!DOCTYPE html>
<html>
<head><meta charset="UTF-8"><title>orders</title></head>
<body>
  MOUNT
  <script src="flutter_bootstrap.js" async></script>
</body>
</html>
"""
SHELL = "<header data-early-shell><h1>Orders</h1></header>"
KINDS = {
    "react": (
        "index.html",
        VITE,
        '<div id="root"></div>',
        f'<div id="root">{SHELL}</div>',
    ),
    "vue": (
        "index.html",
        VITE,
        "<div id=app>\n    </div>",
        f"<div id=app>{SHELL}</div>",
    ),
    "svelte": (
        "index.html",
        VITE,
        "<div id='app'><!-- the app mounts here --></div>",
        f"<div id='app'>{SHELL}</div>",
    ),
    "flutter": ("web/index.html", FLUTTER, "", SHELL),
}


@pytest.mark.parametrize("kind", KINDS)
def test_an_entry_that_shows_nothing_fails(kind: str) -> None:
    name, page, empty, shell = KINDS[kind]
    assert shell_findings({name: page.replace("MOUNT", empty)}) == [
        f"{name}:4: {BLANK_ENTRY}"
    ]
    assert shell_findings({name: page.replace("MOUNT", shell)}) == []


EMPTY_REACT = VITE.replace("MOUNT", '<div id="root"></div>')


@pytest.mark.parametrize(
    "files",
    [
        pytest.param(
            {
                "index.html": VITE.replace(
                    "MOUNT", '<div id="app"><!--ssr-outlet--></div>'
                )
            },
            id="server-outlet",
        ),
        pytest.param(
            {"index.html": VITE.replace("MOUNT", "<div id=app><!--app-html--></div>")},
            id="server-outlet-app-html",
        ),
        pytest.param(
            {
                "index.html": EMPTY_REACT,
                "package.json": json.dumps(
                    {"devDependencies": {"vite-react-ssg": "1.0.0"}}
                ),
            },
            id="prerender-tool",
        ),
        pytest.param(
            {
                "web/index.html": EMPTY_REACT,
                "web/package.json": json.dumps(
                    {"dependencies": {"vite-ssg": "28.0.0"}}
                ),
            },
            id="prerender-tool-in-the-package-folder",
        ),
        pytest.param(
            {
                "app/page.tsx": "export default function Page() { return <h1>Orders</h1>; }\n"
            },
            id="next-app-with-no-entry",
        ),
        pytest.param(
            {
                "lib/main.dart": "void main() {}\n",
                "ios/Runner/Base.lproj/LaunchScreen.storyboard": "<document/>\n",
            },
            id="native-app-with-a-launch-screen",
        ),
        pytest.param({"public/index.html": EMPTY_REACT}, id="public-folder"),
        pytest.param({"dist/index.html": EMPTY_REACT}, id="build-output"),
        pytest.param(
            {"docs/index.html": "<!doctype html><body><div id=root></div></body>\n"},
            id="no-app-script",
        ),
        pytest.param(
            {
                "index.html": EMPTY_REACT.replace(
                    '<script type="module" src="/src/main.tsx"></script>',
                    '<!-- <script type="module" src="/src/main.tsx"></script> -->',
                )
            },
            id="commented-out-loader",
        ),
        pytest.param(
            {
                "web/index.html": KINDS["flutter"][1]
                .replace(
                    '<script src="flutter_bootstrap.js" async></script>',
                    '<script type="text/plain" data-src="flutter_bootstrap.js"></script>',
                )
                .replace("MOUNT", "")
            },
            id="deferred-loader-with-no-src",
        ),
    ],
)
def test_rendered_and_plain_pages_pass(files: dict[str, str]) -> None:
    assert shell_findings(files) == []


@pytest.mark.parametrize(
    "files",
    [
        pytest.param(
            {"index.html": VITE.replace("MOUNT", "<orders-app></orders-app>")},
            id="empty-custom-element-mount",
        ),
        pytest.param(
            {
                "index.html": VITE.replace(
                    "MOUNT",
                    '<div id="root"></div><input type="hidden" name="t" value="x">',
                )
            },
            id="hidden-input-beside-the-mount",
        ),
        pytest.param(
            {
                "index.html": VITE.replace(
                    "MOUNT", '<div id="root"></div><canvas id="chart"></canvas>'
                )
            },
            id="bare-canvas-beside-the-mount",
        ),
        pytest.param(
            {
                "index.html": VITE.replace(
                    "MOUNT", '<div id="root"></div><div hidden><p>Fallback</p></div>'
                )
            },
            id="hidden-text-beside-the-mount",
        ),
        pytest.param(
            {
                "index.html": VITE.replace(
                    "MOUNT",
                    '<div id="root"></div><div hidden><div><p>Fallback</p></div></div>',
                )
            },
            id="nested-hidden-text-beside-the-mount",
        ),
        pytest.param(
            {
                "index.html": '<!doctype html><title>Orders</title><div id="root"></div>'
                '<script type="module" src="/src/main.tsx"></script>\n'
            },
            id="entry-with-no-body-tag",
        ),
        pytest.param(
            {
                "package.json": json.dumps({"devDependencies": {"vite-ssg": "28.0.0"}}),
                "apps/admin/package.json": json.dumps(
                    {"dependencies": {"react": "19.2.0"}}
                ),
                "apps/admin/index.html": EMPTY_REACT,
            },
            id="prerender-tool-only-in-the-workspace-root",
        ),
        pytest.param({"static/index.html": EMPTY_REACT}, id="authored-entry-in-static"),
    ],
)
def test_hidden_markup_and_other_packages_do_not_count_as_a_shell(
    files: dict[str, str],
) -> None:
    assert [finding.split(":")[0] for finding in shell_findings(files)] == [
        name for name in files if name.endswith(".html")
    ]


def react_project(tmp_path: Path) -> Path:
    root = tmp_path / "app"
    init(root)
    files = {
        "index.html": EMPTY_REACT,
        "src/main.tsx": "export const App = () => <h1>Orders</h1>;\n",
    }
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    policy: dict[str, object] = {
        "base": "main",
        "checks": ["hard-eng"],
        "ui_paths": ["src/**"],
        "ui_library": [],
        "ci_seconds": 180,
        "pre_push_seconds": 180,
        "delivery": [],
    }
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    return root


def test_a_project_with_no_html_file_loads_no_shell_patterns(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    from ui_whole import ui_findings_whole

    root = tmp_path / "app"
    init(root)
    texts = {"lib/main.dart": "void main() {}\n"}
    (root / "lib").mkdir()
    (root / "lib/main.dart").write_text(texts["lib/main.dart"])
    monkeypatch.setitem(sys.modules, "ui_shell", None)
    assert not any(
        BLANK_ENTRY in item for item in ui_findings_whole(root, texts, ["lib/**"], [])
    )


def test_old_shell_findings_are_recorded_and_an_added_one_still_fails(
    tmp_path: Path,
) -> None:
    root = react_project(tmp_path)
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    assert f"index.html:4: {BLANK_ENTRY}" in str(error.value)
    rules = rule_lines(root, None)
    total = sum(sum(lines.values()) for lines in rules.values())
    (root / DEBT_FILE).write_text(
        json.dumps(
            {
                "version": 1,
                "gates": {},
                "rules": {key: dict(lines) for key, lines in rules.items()},
                "schedules": [{"total": total, "prs": 0}],
            }
        )
    )
    commit(root, "record old findings")
    assert not any(BLANK_ENTRY in block for block in whole_blocks(root))
    (root / "admin.html").write_text(EMPTY_REACT)
    lines: list[tuple[int, str]] = list(enumerate(EMPTY_REACT.splitlines(), start=1))
    added = {"admin.html": lines}
    blocks = whole_blocks(root, {"admin.html"}, added)
    assert any(f"admin.html:4: {BLANK_ENTRY}" in block for block in blocks), blocks
