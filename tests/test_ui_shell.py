"""HE-UI-SOURCE early shell: the HTML entry of a client-rendered web app shows its frame before the code runs (#1201 Rule 3)."""

import json
import sys
from pathlib import Path

import pytest
from test_ui_loading import record_debt, ui_project
from ui_shell import BLANK_ENTRY
from ui_whole import shell_entry_findings as shell_findings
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
                "index.html": "<!doctype html><body><style-guide><h1>Design system</h1></style-guide>"
                '<script type="module" src="/src/main.tsx"></script></body>\n'
            },
            id="custom-style-element-shell",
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
                    "MOUNT", '<div id="root"></div><canvas>Sales chart</canvas>'
                )
            },
            id="canvas-fallback-text",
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
        pytest.param(
            {
                "web/index.html": "<!doctype html><body><script src=./flutter_bootstrap.js async></script></body>\n"
            },
            id="unquoted-relative-flutter-loader",
        ),
        pytest.param(
            {
                "index.html": '<!doctype html><head><meta name="description" content="Learn the <template> element"></head>'
                '<body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body>\n'
            },
            id="template-tag-inside-quoted-attribute",
        ),
        pytest.param(
            {
                "index.html": '<!doctype html><head><script type="application/ld+json">{"d":"</script"}</script></head>'
                '<body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body>\n'
            },
            id="json-ld-prefix-before-module-loader",
        ),
        pytest.param(
            {
                "index.html": '<!doctype html><head><style>.a{content:"</style"}</style></head>'
                '<body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body>\n'
            },
            id="style-prefix-before-module-loader",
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


@pytest.mark.parametrize(
    "extra",
    [
        {},
        {"public/404.html": EMPTY_REACT},
        {"docs/index.html": "<!doctype html><body><p>Guide</p></body>\n"},
        {
            "docs/index.html": '<!doctype html><body><h1>Flutter setup</h1><script src="highlight.js"></script></body>\n'
        },
        {
            "index.html": '<!doctype html><body><!-- <script type="module" src="/src/main.tsx"></script> --></body>\n'
        },
        {
            "web/index.html": '<!doctype html><body><script type="text/plain" data-src="flutter_bootstrap.js"></script></body>\n'
        },
        {
            "web/index.html": '<!doctype html><body><script type="text/plain" src="flutter_bootstrap.js"></script></body>\n'
        },
        {
            "docs/index.html": '<!doctype html><body><template><script type="module" src="/demo.js"></script></template></body>\n'
        },
        {
            "docs/index.html": "<!doctype html><body><iframe srcdoc=\"<script type='module' src='/app.js'></script>\"></iframe></body>\n"
        },
    ],
    ids=[
        "no-html-file",
        "only-a-public-page",
        "only-a-static-doc-page",
        "static-doc-with-classic-script",
        "commented-out-module-loader",
        "deferred-data-src-flutter-loader",
        "consent-gated-flutter-loader",
        "module-loader-inside-template",
        "module-loader-inside-srcdoc",
    ],
)
def test_a_project_with_no_html_entry_loads_no_shell_patterns(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, extra: dict[str, str]
) -> None:
    from ui_whole import ui_findings_whole

    texts = {"lib/main.dart": "void main() {}\n", **extra}
    root = ui_project(tmp_path, texts)
    monkeypatch.setitem(sys.modules, "ui_shell", None)
    assert not any(
        BLANK_ENTRY in item for item in ui_findings_whole(root, texts, ["lib/**"], [])
    )


def test_old_shell_findings_are_recorded_and_an_added_one_still_fails(
    tmp_path: Path,
) -> None:
    root = ui_project(
        tmp_path,
        {
            "index.html": EMPTY_REACT,
            "src/main.tsx": "export const App = () => <h1>Orders</h1>;\n",
        },
    )
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    assert f"index.html:4: {BLANK_ENTRY}" in str(error.value)
    record_debt(root)
    assert not any(BLANK_ENTRY in block for block in whole_blocks(root))
    (root / "admin.html").write_text(EMPTY_REACT)
    lines: list[tuple[int, str]] = list(enumerate(EMPTY_REACT.splitlines(), start=1))
    added = {"admin.html": lines}
    blocks = whole_blocks(root, {"admin.html"}, added)
    assert any(f"admin.html:4: {BLANK_ENTRY}" in block for block in blocks), blocks


def test_shell_findings_trusts_the_single_loader_decision() -> None:
    import ui_shell

    plain = "<!doctype html><body><div id=root></div></body>\n"
    assert ui_shell.shell_findings({"index.html": plain}, ["index.html"]) == [
        f"index.html:1: {BLANK_ENTRY}"
    ]
