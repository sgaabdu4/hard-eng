"""HE-UI-SOURCE: a route handler is server code, a file that uses ImageResponse is image code, and neither is judged as a screen."""

import json
from pathlib import Path

import pytest
from conftest import init
from ui_exempt import exemption
from whole_project import validate_whole_project

EMAIL_ROUTE = (
    "export const POST = () => new Response('<td style=\"padding:8px\">Hi</td>');\n"
)
IMAGE = (
    'import { ImageResponse } from "next/og";\n'
    "export default function Image() {\n"
    "  return new ImageResponse(<div style={{ display: 'flex' }}>Hi</div>);\n"
    "}\n"
)
SCREEN = "export default function Page() { return <div style={{ color: 'red' }}>Hi</div>; }\n"

SERVER = {
    "app-route-handler": "app/api/notify/route.ts",
    "nested-app-route-handler": "src/app/(group)/api/[id]/route.ts",
    "javascript-route-handler": "app/api/notify/route.js",
    "pages-api-file": "pages/api/notify.ts",
    "src-pages-api-file": "src/pages/api/users/list.js",
}
NOT_SERVER = {
    "a-page": "app/page.tsx",
    "a-route-named-file-outside-app": "lib/route.ts",
    "a-component-named-route": "app/components/route.tsx",
    "a-page-in-pages": "pages/index.ts",
    "a-folder-that-only-looks-like-api": "pages/apis/list.ts",
}


@pytest.mark.parametrize("name", SERVER.values(), ids=SERVER)
def test_a_route_handler_is_server_code(name: str) -> None:
    assert exemption(name, EMAIL_ROUTE) == "server"


@pytest.mark.parametrize("name", NOT_SERVER.values(), ids=NOT_SERVER)
def test_a_file_that_is_not_a_route_handler_is_still_judged(name: str) -> None:
    assert exemption(name, SCREEN) is None


@pytest.mark.parametrize("module", ["next/og", "@vercel/og"])
def test_a_file_that_uses_image_response_is_image_code(module: str) -> None:
    text = IMAGE.replace("next/og", module)
    assert exemption("app/opengraph-image.tsx", text) == "image"
    assert exemption("components/card.tsx", text) == "image"


NOT_IMAGE = {
    "an-import-the-file-never-uses": (
        'import { ImageResponse } from "next/og";\n' + SCREEN
    ),
    "the-name-from-another-module": (
        'import { ImageResponse } from "./local";\n'
        "export const x = () => new ImageResponse(1);\n"
    ),
    "a-screen": SCREEN,
}


@pytest.mark.parametrize("text", NOT_IMAGE.values(), ids=NOT_IMAGE)
def test_a_file_that_does_not_use_image_response_from_next_og_is_still_judged(
    text: str,
) -> None:
    assert exemption("components/card.tsx", text) is None


POLICY: dict[str, object] = {
    "base": "main",
    "checks": ["hard-eng"],
    "ui_paths": ["app/**", "components/**", "lib/**"],
    "ui_library": ["components/ui/*"],
    "ci_seconds": 180,
    "pre_push_seconds": 180,
    "delivery": [],
}
SERVER_AND_IMAGE_FILES: dict[str, str] = {
    "app/api/notify/route.ts": "export const POST = () => new Response('<td style=\"padding:8px\">Hi</td>');\n",
    "app/opengraph-image.tsx": (
        'import { ImageResponse } from "next/og";\n'
        "export default function Image() {\n"
        "  return new ImageResponse(<div style={{ display: 'flex', color: '#123456' }}>Hi</div>);\n"
        "}\n"
    ),
    "components/metadata/shareCard.tsx": (
        'import { ImageResponse } from "next/og";\n'
        "export const card = () => new ImageResponse(<button style={{ color: '#123456' }}>Hi</button>);\n"
    ),
}


def project(tmp_path: Path, files: dict[str, str]) -> Path:
    root = tmp_path / "web"
    init(root)
    base = {
        "README.md": "web\n",
        "hard-eng.gates.json": json.dumps({"shipping": POLICY}),
        "DESIGN.md": "---\ncolors:\n  ink: '#111111'\nspacing:\n  none: 0px\n---\n# Fixture\n",
        "UI-LIBRARY.md": "# Library\n",
    }
    for name, text in base.items() | files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    return root


def screen_findings(root: Path, name: str) -> list[str]:
    try:
        validate_whole_project(root)
    except ValueError as error:
        return [
            line
            for line in str(error).splitlines()
            if line.strip().startswith(f"{name}:")
        ]
    return []


@pytest.mark.parametrize("name", SERVER_AND_IMAGE_FILES, ids=SERVER_AND_IMAGE_FILES)
def test_route_handler_and_image_files_get_no_screen_style_or_box_finding(
    tmp_path: Path, name: str
) -> None:
    root = project(tmp_path, SERVER_AND_IMAGE_FILES)
    kinds = ("sets a style prop", "box", "utility class")
    assert not [
        line
        for line in screen_findings(root, name)
        if any(kind in line for kind in kinds)
    ]


def test_a_screen_file_beside_them_is_still_judged(tmp_path: Path) -> None:
    screen = {
        "app/page.tsx": "export default () => <div style={{ color: 'red' }}>Hi</div>;\n"
    }
    root = project(tmp_path, SERVER_AND_IMAGE_FILES | screen)
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    assert "app/page.tsx:1: a screen sets a style prop" in str(error.value)
