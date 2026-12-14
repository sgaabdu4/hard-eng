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


TOKENS = {"app/tokens.css": ":root {\n  --ink: #111111;\n  --space-none: 0px;\n}\n"}
CARD = "components/metadata/shareCard.tsx"
CARD_TEXT = "export const ShareCard = () => <div style={{ display: 'flex', color: '#111111' }}>Hi</div>;\n"


def image_route(module: str) -> dict[str, str]:
    return {
        "app/opengraph-image.tsx": (
            'import { ImageResponse } from "next/og";\n'
            f'import {{ ShareCard }} from "{module}";\n'
            "export default function Image() { return new ImageResponse(<ShareCard />); }\n"
        )
    }


@pytest.mark.parametrize(
    "module", ["../components/metadata/shareCard", "@/components/metadata/shareCard"]
)
def test_a_card_that_only_image_code_imports_is_image_code(
    tmp_path: Path, module: str
) -> None:
    files = (
        TOKENS
        | image_route(module)
        | {
            CARD: CARD_TEXT,
            "components/metadata/shareCard.test.tsx": (
                'import { ShareCard } from "./shareCard";\n'
                "test('card', () => expect(ShareCard).toBeTruthy());\n"
            ),
            "app/docs.tsx": (
                'const ref = "../components/metadata/shareCard";\n'
                'export default () => <a>{String("../components/metadata/shareCard")}{ref}</a>;\n'
            ),
        }
    )
    assert screen_findings(project(tmp_path, files), CARD) == []


CARD_STAYS_JUDGED = {
    "a-screen-also-imports-it": image_route("../components/metadata/shareCard")
    | {
        "app/page.tsx": (
            'import { ShareCard } from "../components/metadata/shareCard";\n'
            "export default () => <ShareCard />;\n"
        )
    },
    "two-imports-away": image_route("../components/metadata/frame")
    | {"components/metadata/frame.tsx": 'export { ShareCard } from "./shareCard";\n'},
    "a-screen-imports-it-by-alias": image_route("../components/metadata/shareCard")
    | {
        "app/page.tsx": (
            'import { ShareCard } from "@/components/metadata/shareCard";\n'
            "export default () => <ShareCard />;\n"
        )
    },
    "a-screen-imports-it-through-an-index": image_route(
        "../components/metadata/shareCard"
    )
    | {
        "components/metadata/index.ts": 'export { ShareCard } from "./shareCard";\n',
        "app/page.tsx": (
            'import { ShareCard } from "../components/metadata";\n'
            "export default () => <ShareCard />;\n"
        ),
    },
    "a-screen-loads-it-late": image_route("../components/metadata/shareCard")
    | {
        "app/page.tsx": (
            'import dynamic from "next/dynamic";\n'
            'const ShareCard = dynamic(() => import("../components/metadata/shareCard").then((m) => m.ShareCard));\n'
            "export default () => <ShareCard />;\n"
        )
    },
    "a-screen-loads-it-late-after-a-backtick-regex": image_route(
        "../components/metadata/shareCard"
    )
    | {
        "app/page.tsx": (
            "// Markdown inline code regex before a lazy import and template literal\n"
            "const INLINE = /`([^`]+)`/g;\n"
            'import dynamic from "next/dynamic";\n'
            'const ShareCard = dynamic(() => import("../components/metadata/shareCard").then((m) => m.ShareCard));\n'
            "export default () => <><ShareCard />{`preview ${INLINE.source}`}</>;\n"
        )
    },
    "a-screen-loads-it-late-by-a-template-path": image_route(
        "../components/metadata/shareCard"
    )
    | {
        "app/page.tsx": (
            'import dynamic from "next/dynamic";\n'
            "const ShareCard = dynamic(() => import(`../components/metadata/shareCard`).then((m) => m.ShareCard));\n"
            "export default () => <ShareCard />;\n"
        )
    },
    "an-astro-page-imports-it": image_route("../components/metadata/shareCard")
    | {
        "app/index.astro": (
            '---\nimport { ShareCard } from "../components/metadata/shareCard";\n---\n'
            "<ShareCard />\n"
        )
    },
    "a-screen-requires-it": image_route("../components/metadata/shareCard")
    | {
        "app/page.tsx": (
            'const { ShareCard } = require("../components/metadata/shareCard");\n'
            "export default () => <ShareCard />;\n"
        )
    },
    "a-screen-imports-it-for-side-effects": image_route(
        "../components/metadata/shareCard"
    )
    | {
        "app/page.tsx": (
            'import "../components/metadata/shareCard";\n'
            "export default () => <main>Hi</main>;\n"
        )
    },
}


@pytest.mark.parametrize("files", CARD_STAYS_JUDGED.values(), ids=CARD_STAYS_JUDGED)
def test_a_card_that_a_screen_imports_is_still_judged(
    tmp_path: Path, files: dict[str, str]
) -> None:
    root = project(tmp_path, TOKENS | files | {CARD: CARD_TEXT})
    assert any("sets a style prop" in line for line in screen_findings(root, CARD))


def test_server_and_image_code_keep_token_values_only(tmp_path: Path) -> None:
    files = TOKENS | {
        "app/api/notify/route.ts": "export const POST = () => new Response('<td style=\"padding:0px;color:#111111\">Hi</td>');\n",
        "app/api/mail/route.ts": "export const POST = () => new Response('<td style=\"color:#123456\">Hi</td>');\n",
        "app/opengraph-image.tsx": (
            'import { ImageResponse } from "next/og";\n'
            "export default () => new ImageResponse(<div style={{ color: '#111111' }}>Hi</div>);\n"
        ),
        "app/twitter-image.tsx": (
            'import { ImageResponse } from "next/og";\n'
            "export default () => new ImageResponse(<div style={{ color: '#123456' }}>Hi</div>);\n"
        ),
    }
    root = project(tmp_path, files)
    assert screen_findings(root, "app/api/notify/route.ts") == []
    assert screen_findings(root, "app/opengraph-image.tsx") == []
    assert [
        line.strip() for line in screen_findings(root, "app/twitter-image.tsx")
    ] == [
        "app/twitter-image.tsx:2: a colour typed in the file (#123456). Use a token of the design source (a custom property or a theme colour). A colour that no token holds changes DESIGN.md: ask the person and record their yes in a plan row first"
    ]
    assert [
        line.strip() for line in screen_findings(root, "app/api/mail/route.ts")
    ] == [
        "app/api/mail/route.ts:1: a colour typed in the file (#123456). Use a token of the design source (a custom property or a theme colour). A colour that no token holds changes DESIGN.md: ask the person and record their yes in a plan row first"
    ]
