"""HE-UI-SOURCE (#1718): each page of a web app uses a template of its library, itself or through its layout."""

import json
import time
from pathlib import Path

import pytest
from conftest import commit, git, init
from debt_rules import recorded_rules, rule_lines
from test_planned_update import write
from whole_project import whole_kinds

UI = "components/ui/"
PAGE = "app/billing/page.tsx"
FRAME = f"{UI}templates/PageFrame.tsx"
NEXT = '{"dependencies": {"next": "16.0.0", "react": "19.0.0", "swr": "2.0.0"}}'
LIBRARY = [f"{UI}*"]
SAYS = "{}: the page uses no template. Use {}, or add a template that fits this page."
IMPORT_BUTTON = 'import { Button } from "@/components/ui/atoms/Button";\n'
IMPORT_FRAME = 'import { PageFrame } from "@/components/ui/templates/PageFrame";\n'


def part(name: str, body: str = "<i />") -> str:
    return f"export function {name}() {{\n  return {body};\n}}\n"


def page(body: str, head: str = "") -> str:
    return f"{head}export default function Page() {{\n  return {body};\n}}\n"


BARE = page('<><Button label="One" /><p>Two</p></>', IMPORT_BUTTON)
BASE = {
    "package.json": NEXT,
    f"{UI}atoms/Button.tsx": part("Button", "<button />"),
    f"{UI}organisms/PromoSpinner.tsx": part("PromoSpinner"),
    FRAME: "export function PageFrame({ children }) {\n  return <main>{children}</main>;\n}\n",
}


def found(
    root: Path,
    files: dict[str, str],
    library: list[str] | None = None,
    paths: list[str] | None = None,
) -> list[str]:
    """The page findings of the whole UI pass on a small project with these files."""
    from ui_whole import ui_findings_whole

    root.mkdir(exist_ok=True)
    texts = {name: text for name, text in (BASE | files).items() if text}
    write(root, dict(texts))
    return [
        line
        for line in ui_findings_whole(root, texts, paths or ["**"], library or LIBRARY)
        if "uses no template" in line
    ]


NO_TEMPLATE = {
    "the-page-of-the-issue": {
        "package.json": "",
        PAGE: "export default function Page() {\n"
        '    return <><Button label="One" /><PromoSpinner /><Button label="Two" /></>;\n}\n',
    },
    "an-imported-part": {PAGE: BARE},
    "a-local-part-of-the-page": {
        PAGE: page("<Bill />", 'import { Bill } from "./Bill";\n'),
        "app/billing/Bill.tsx": part("Bill", "<section>Bill</section>"),
    },
    "a-default-from-another-file": {
        PAGE: 'export { default } from "@/features/BillingPage";\n',
        "features/BillingPage.tsx": page("<h1>Bill</h1>"),
    },
    "a-wrapped-page": {
        PAGE: 'import { guard } from "@/lib/guard";\nimport Bill from "@/features/Bill";\nexport default guard(Bill);\n',
        "lib/guard.ts": "export const guard = (view) => view;\n",
        "features/Bill.tsx": page("<h1>Bill</h1>"),
    },
    "a-part-that-loads-later": {
        PAGE: 'import dynamic from "next/dynamic";\nconst Bill = dynamic(() => import("./Bill"));\nexport default function Page() {\n  return <Bill />;\n}\n',
        "app/billing/Bill.tsx": page("<h1>Bill</h1>"),
    },
    "a-barrel-that-also-exports-the-template": {
        PAGE: page("<Button />", 'import { Button } from "@/components/ui";\n'),
        f"{UI}index.ts": 'export { Button } from "./atoms/Button";\nexport { PageFrame } from "./templates/PageFrame";\n',
    },
    "a-barrel-of-stars": {
        PAGE: page("<Button />", 'import { Button } from "@/components/ui";\n'),
        f"{UI}index.ts": 'export * from "./atoms";\nexport * from "./templates/PageFrame";\n',
        f"{UI}atoms/index.ts": 'export * from "./Button";\n',
    },
    "a-barrel-with-an-export-list": {
        PAGE: page("<Button />", 'import { Button } from "@/components/ui";\n'),
        f"{UI}index.ts": 'import { Button } from "./atoms/Button";\nimport { PageFrame } from "./templates/PageFrame";\nexport { Button, PageFrame };\n',
    },
    "a-namespace-import": {
        PAGE: page("<ui.Button />", 'import * as ui from "@/components/ui";\n'),
        f"{UI}index.ts": 'export { Button } from "./atoms/Button";\nexport { PageFrame } from "./templates/PageFrame";\n',
    },
    "a-layout-with-no-template": {
        PAGE: BARE,
        "app/layout.tsx": page("<html><body>{children}</body></html>"),
        "app/billing/layout.js": page("<main>{children}</main>"),
    },
    "a-template-in-the-layout-of-another-folder": {
        PAGE: BARE,
        "app/orders/layout.tsx": page("<PageFrame />", IMPORT_FRAME),
    },
    "a-template-that-the-page-only-imports": {PAGE: page("<p>Two</p>", IMPORT_FRAME)},
    "a-template-in-a-comment": {
        PAGE: page("<p>{/* <PageFrame> comes later */}</p>"),
    },
    "a-local-part-with-the-name-of-the-template": {
        PAGE: "const PageFrame = () => <main />;\nexport default PageFrame;\n"
    },
    "outside-packages-assets-and-types": {
        PAGE: page(
            "<Link href={path}><p>Two</p></Link>",
            'import Link from "next/link";\nimport useSWR from "swr";\n'
            'import path from "node:path";\nimport fs from "fs/promises";\n'
            'import logo from "./logo.svg";\nimport "./page.css";\n'
            'import type { Frame } from "./missing";\nimport { type Other } from "swr";\n',
        )
    },
    "types-from-a-file-that-holds-only-types": {
        PAGE: page(
            "<p>Two</p>",
            'import { Bill } from "types";\nimport { Row } from "./types";\n',
        )
        + "export const rows: Bill<Row>[] = [];\n",
        "types/index.d.ts": "export type Bill<T> = T;\n",
        "app/billing/types.d.ts": "export type Row = string;\n",
    },
    "a-type-parameter": {
        PAGE: "const first = <T,>(items: T[]) => items[0];\n" + BARE,
    },
}


@pytest.mark.parametrize("files", NO_TEMPLATE.values(), ids=NO_TEMPLATE.keys())
def test_a_page_with_no_template_is_named(
    tmp_path: Path, files: dict[str, str]
) -> None:
    assert found(tmp_path / "app", files) == [SAYS.format(PAGE, "PageFrame")]


PAGES = {
    "app-in-src": "src/app/billing/page.jsx",
    "a-group-and-a-value": "app/(shop)/[id]/page.tsx",
    "a-folder-with-the-name-app": "app/(shop)/app/page.js",
    "the-pages-router": "pages/billing/index.tsx",
    "the-pages-router-in-src": "src/pages/billing.jsx",
    "svelte": "src/routes/billing/+page.svelte",
    "astro": "src/pages/billing.astro",
}


@pytest.mark.parametrize("name", PAGES.values(), ids=PAGES.keys())
def test_each_kind_of_page_is_judged(tmp_path: Path, name: str) -> None:
    files = {name: page("<p>Two</p>"), "next.config.ts": "export default {};\n"}
    if name.endswith((".svelte", ".astro")):
        files[name] = "<p>Two</p>\n"
        files |= {"next.config.ts": "", "astro.config.mjs": "export default {};\n"}
    assert found(tmp_path / "app", files) == [SAYS.format(name, "PageFrame")]


WITH_TEMPLATE = {
    "a-tag": {PAGE: page("<PageFrame><p>Two</p></PageFrame>", IMPORT_FRAME)},
    "a-tag-after-text-with-an-apostrophe": {
        PAGE: page("<><p>Don't</p><PageFrame>it's</PageFrame></>", IMPORT_FRAME)
    },
    "another-name": {
        PAGE: page(
            "<Shell><p>Two</p></Shell>",
            'import { PageFrame as Shell } from "@/components/ui/templates/PageFrame";\n',
        )
    },
    "a-default-import": {
        PAGE: page("<Shell><p>Two</p></Shell>", 'import Shell from "@/kit";\n'),
        "kit.ts": 'export { PageFrame as default } from "./components/ui/templates/PageFrame";\n',
    },
    "a-namespace": {
        PAGE: page(
            "<ui.PageFrame><p>Two</p></ui.PageFrame>",
            'import * as ui from "@/components/ui";\n',
        ),
        f"{UI}index.ts": 'export * from "./templates/PageFrame";\n',
    },
    "a-prop": {
        PAGE: page("<Bill frame={PageFrame} />", IMPORT_FRAME + IMPORT_BUTTON),
    },
    "a-call": {
        PAGE: IMPORT_FRAME
        + 'export default () => createElement(PageFrame, null, "Two");\n'
    },
    "an-import-over-several-lines": {
        PAGE: page(
            "<PageFrame><p>Two</p></PageFrame>",
            'import {\n  PageFrame,\n} from "@/components/ui/templates/PageFrame";\n',
        )
    },
    "a-local-part": {
        PAGE: page("<Bill />", 'import { Bill } from "./Bill";\n'),
        "app/billing/Bill.tsx": IMPORT_FRAME
        + part("Bill", "<PageFrame><p>Two</p></PageFrame>"),
    },
    "an-organism-on-the-template": {
        PAGE: page(
            "<Checkout />",
            'import { Checkout } from "@/components/ui/organisms/Checkout";\n',
        ),
        f"{UI}organisms/Checkout.tsx": 'import { PageFrame } from "../templates/PageFrame";\n'
        + part("Checkout", "<PageFrame />"),
    },
    "a-part-that-loads-later": {
        PAGE: 'const Shell = dynamic(() => import("@/components/ui/templates/PageFrame"));\n'
        + page("<Shell><p>Two</p></Shell>")
    },
    "the-layout-of-the-folder": {
        PAGE: BARE,
        "app/billing/layout.tsx": page(
            "<PageFrame>{children}</PageFrame>", IMPORT_FRAME
        ),
    },
    "the-layout-of-the-app": {
        "app/(shop)/app/page.tsx": BARE,
        "app/layout.jsx": page("<PageFrame>{children}</PageFrame>", IMPORT_FRAME),
    },
    "a-template-file-of-the-router": {
        PAGE: BARE,
        "app/template.tsx": page("<PageFrame>{children}</PageFrame>", IMPORT_FRAME),
    },
    "the-app-file-of-the-pages-router": {
        "next.config.js": "module.exports = {};\n",
        "pages/billing.tsx": BARE,
        "pages/_app.tsx": page("<PageFrame><Component /></PageFrame>", IMPORT_FRAME),
    },
    "a-layout-of-the-page-itself": {
        "next.config.js": "module.exports = {};\n",
        "pages/billing.tsx": BARE
        + IMPORT_FRAME
        + "Page.getLayout = (view) => <PageFrame>{view}</PageFrame>;\n",
    },
    "a-svelte-layout": {
        "src/routes/billing/+page.svelte": "<p>Two</p>\n",
        "src/routes/+layout.svelte": '<script>\n  import { PageFrame } from "$lib/kit";\n</script>\n<PageFrame><slot /></PageFrame>\n',
        "src/lib/kit.ts": 'export { PageFrame } from "../../components/ui/templates/PageFrame";\n',
    },
    "an-astro-layout": {
        "astro.config.mjs": "export default {};\n",
        "src/pages/billing.astro": '---\nimport Main from "../layouts/Main.astro";\n---\n<Main><p>Two</p></Main>\n',
        "src/layouts/Main.astro": '---\nimport { PageFrame } from "../../components/ui/templates/PageFrame";\n---\n<PageFrame><slot /></PageFrame>\n',
    },
}


@pytest.mark.parametrize("files", WITH_TEMPLATE.values(), ids=WITH_TEMPLATE.keys())
def test_a_page_that_uses_a_template_passes(
    tmp_path: Path, files: dict[str, str]
) -> None:
    assert found(tmp_path / "app", files) == []


NO_PAGE = {
    "a-route-handler": {
        "app/billing/route.ts": "export const GET = () => new Response();\n"
    },
    "a-not-found-file": {"app/not-found.tsx": BARE},
    "an-error-file": {"app/billing/error.tsx": BARE},
    "a-loading-file": {"app/billing/loading.tsx": BARE},
    "an-api-folder": {"app/api/page.tsx": BARE},
    "a-private-folder": {"app/_parts/page.tsx": BARE},
    "a-slot": {"app/@panel/page.tsx": BARE},
    "a-pop-up-over-a-page": {"app/(.)photo/page.tsx": BARE},
    "a-file-with-no-default-export": {PAGE: part("Page", "<p>Two</p>")},
    "a-page-file-of-another-tool": {
        "package.json": '{"dependencies": {"vite": "8.0.0"}}',
        "vite.config.ts": "export default {};\n",
        "src/app/billing/page.tsx": BARE,
    },
    "a-folder-app-that-is-no-route": {"features/app/billing/page.tsx": BARE},
    "src-beside-the-real-router": {
        "app/layout.tsx": page("<html>{children}</html>"),
        "src/app/billing/page.tsx": BARE,
        "src/pages/billing/index.tsx": BARE,
    },
    "special-files-of-the-pages-router": {
        "pages/_document.tsx": BARE,
        "pages/_error.tsx": BARE,
        "pages/404.tsx": BARE,
        "pages/500.tsx": BARE,
        "pages/api/bill.tsx": BARE,
    },
    "a-folder-pages-that-is-no-route": {"features/bill/pages/Bill.tsx": BARE},
    "a-project-with-its-own-page-ending": {
        "next.config.js": 'module.exports = { pageExtensions: ["page.tsx"] };\n',
        "pages/billing/Table.tsx": BARE,
    },
    "text-pages": {"app/help/page.mdx": "# Help\n", "pages/help.md": "# Help\n"},
    "a-nuxt-page": {
        "nuxt.config.ts": "export default {};\n",
        "pages/billing.vue": "<template><p>Two</p></template>\n",
    },
    "an-astro-part": {
        "astro.config.mjs": "export default {};\n",
        "src/pages/_parts/Bill.astro": "<p>Two</p>\n",
    },
    "the-error-pages-of-astro": {
        "astro.config.mjs": "export default {};\n",
        "src/pages/404.astro": "<h1>Not found</h1>\n",
        "src/pages/500.astro": "<h1>Failed</h1>\n",
    },
    "a-test": {"app/billing/page.test.tsx": BARE},
}


@pytest.mark.parametrize("files", NO_PAGE.values(), ids=NO_PAGE.keys())
def test_a_file_that_is_no_judged_page_passes(
    tmp_path: Path, files: dict[str, str]
) -> None:
    own = any("config" in name for name in files)
    config = {"next.config.js": "" if own else "module.exports = {};\n"}
    assert found(tmp_path / "app", config | files) == []


def test_a_page_outside_ui_paths_passes(tmp_path: Path) -> None:
    assert found(tmp_path / "app", {PAGE: BARE}, paths=["components/**"]) == []


CANNOT_TELL = {
    "a-file-that-is-not-here": 'import { Bill } from "./generated/Bill";\n',
    "an-alias-that-is-not-here": 'import { Bill } from "@/generated/Bill";\n',
    "an-unknown-package": 'import { Bill } from "bill-kit";\n',
    "a-path-from-a-value": "const Bill = dynamic(() => import(`./${kind}`));\n",
    "a-path-from-a-name": "const Bill = dynamic(() => import(target));\n",
    "a-folder-of-files": 'const Bill = Object.values(import.meta.glob("./*.tsx"))[0];\n',
    "a-tag-from-nowhere": "",
    "two-imports-on-one-line": 'import a from "swr"; import { Bill } from "./missing";\n',
}


@pytest.mark.parametrize("head", CANNOT_TELL.values(), ids=CANNOT_TELL.keys())
def test_a_page_that_the_reader_cannot_follow_passes(tmp_path: Path, head: str) -> None:
    """The page, a file that it uses and its layout: one step that cannot be read in any of them gives no finding."""
    root = tmp_path / "app"
    text = page("<><p>Two</p><Bill /></>", head)
    assert found(root, {PAGE: text}) == []
    deeper = page("<View />", 'import View from "@/features/View";\n')
    assert found(root, {PAGE: deeper, "features/View.tsx": text}) == []
    assert found(root, {PAGE: BARE, "app/layout.tsx": text}) == []


def test_a_local_package_that_does_not_show_the_name_passes(tmp_path: Path) -> None:
    files = {
        PAGE: page("<><p>Two</p><Bill /></>", 'import { Bill } from "@acme/bill";\n'),
        "package.json": '{"dependencies": {"next": "16", "@acme/bill": "workspace:*"}}',
    }
    assert found(tmp_path / "app", files) == []


DRAWS_NOTHING = {
    "a-redirect": 'import { redirect } from "next/navigation";\nexport default function Page() {\n  redirect("/orders");\n}\n',
    "a-redirect-whose-helper-draws-an-email": 'import { redirect } from "next/navigation";\nimport { home } from "@/lib/home";\nexport default function Page() {\n  redirect(home());\n}\n',
    "a-not-found-call": 'import { notFound } from "next/navigation";\nexport default function Page() {\n  notFound();\n  return null;\n}\n',
    "a-whole-page-of-an-outside-package": page(
        "<Studio config={{}} />", 'import { Studio } from "swr";\n'
    ),
    "markup-in-a-string": 'export default function Page() {\n  return send("<p>Two</p>");\n}\n',
    "a-script-tag": page('<script src="/a.js" />'),
}


@pytest.mark.parametrize("text", DRAWS_NOTHING.values(), ids=DRAWS_NOTHING.keys())
def test_a_page_that_draws_nothing_passes(tmp_path: Path, text: str) -> None:
    helper = "export const mail = () => <p>Hello</p>;\nexport const home = () => '/';\n"
    assert found(tmp_path / "app", {PAGE: text, "lib/home.tsx": helper}) == []


FRAME_PATH = "@/components/ui/templates/PageFrame"
SPLIT = f"{UI}templates/SplitPage.tsx"
USE_SPLIT = page("<Main><p>Two</p></Main>", 'import Main from "@/kit/SplitPage";\n')
KIT = {
    f"{UI}index.ts": f'{IMPORT_FRAME}export {{ Button }} from "./atoms/Button";\nexport const Frame = PageFrame;\n'
}
USE_KIT = 'import * as ui from "@/components/ui";\n'
VIEW = IMPORT_FRAME + part("View", "<PageFrame />")
USE_VIEW = "<><p>Two</p><View /></>"
SVELTE_FRAME = '<script>\n  import { PageFrame } from "$lib/kit";\n</script>\n<PageFrame><slot /></PageFrame>\n'
SVELTE_KIT = f'export {{ PageFrame }} from "{FRAME_PATH}";\n'
HARD_TO_SEE = {
    "a-template-inside-a-call": {
        SPLIT: "const Split = () => <main />;\nexport default memo(Split);\n",
        PAGE: USE_SPLIT.replace("@/kit", "@/components/ui/templates"),
    },
    "a-template-with-let": {
        SPLIT: "export let Split = () => <main />;\n",
        PAGE: page(
            "<Split />",
            'import { Split } from "@/components/ui/templates/SplitPage";\n',
        ),
    },
    "a-template-shown-by-its-file-name": {
        f"{UI}page-shell.tsx": "export default memo(() => <main />);\n",
        PAGE: USE_SPLIT.replace("@/kit/SplitPage", "@/components/ui/page-shell"),
    },
    "a-folder-with-the-name-of-a-node-module": {
        "events/View.tsx": VIEW,
        PAGE: page(USE_VIEW, 'import { View } from "events/View";\n'),
    },
    "a-file-with-the-name-of-a-package": {
        "src/swr.tsx": VIEW,
        PAGE: page(USE_VIEW, 'import { View } from "swr";\n'),
    },
    "a-svelte-layout-that-resets": {
        "src/routes/billing/+page.svelte": "<p>Two</p>\n",
        "src/routes/billing/+layout@.svelte": SVELTE_FRAME,
        "src/lib/kit.ts": SVELTE_KIT,
    },
    "a-svelte-layout-of-a-group": {
        "src/routes/(shop)/billing/+page.svelte": "<p>Two</p>\n",
        "src/routes/(shop)/+layout@(shop).svelte": SVELTE_FRAME,
        "src/lib/kit.ts": SVELTE_KIT,
    },
    "a-name-in-brackets": KIT
    | {
        PAGE: page(
            "<><ui.Button /><Main /></>", USE_KIT + 'const Main = ui["Frame"];\n'
        )
    },
    "a-taken-apart-namespace": KIT
    | {PAGE: page("<><ui.Button /><Frame /></>", USE_KIT + "const { Frame } = ui;\n")},
    "a-spread-namespace": KIT
    | {
        PAGE: page(
            "<><ui.Button /><Text parts={{ ...ui }} /></>",
            USE_KIT + 'import { Text } from "swr";\n',
        )
    },
    "an-optional-member": KIT
    | {PAGE: page("<><p>Two</p><Main /></>", USE_KIT + "const Main = ui?.Frame;\n")},
    "a-folder-that-webpack-reads": {
        PAGE: page(USE_VIEW, 'const View = require.context("./views")("./View");\n')
    },
    "a-file-that-registers-the-frame": {
        "lib/frames.ts": f'{IMPORT_FRAME}customElements.define("page-frame", PageFrame);\n',
        PAGE: page("<page-frame>Two</page-frame>", 'import "@/lib/frames";\n'),
    },
    "a-text-page-with-its-own-frame": {
        "app/billing/text.mdx": "# Two\n",
        PAGE: page("<><p>Two</p><Text /></>", 'import Text from "./text.mdx";\n'),
    },
    "a-tag-from-nowhere-between-two-apostrophes": {
        PAGE: page("<><p>Don't</p><Shell /><p>it's</p></>")
    },
}


@pytest.mark.parametrize("files", HARD_TO_SEE.values(), ids=HARD_TO_SEE.keys())
def test_a_use_that_is_hard_to_see_gives_no_finding(
    tmp_path: Path, files: dict[str, str]
) -> None:
    assert found(tmp_path / "app", files) == []


@pytest.mark.parametrize("name", ["SidePanel", "ErrorPage", "LoginPage", "SplitView"])
def test_a_part_that_is_no_frame_for_each_page_is_not_named(
    tmp_path: Path, name: str
) -> None:
    """The end of its name alone gives such a part the layer `template`; a page is not told to use it."""
    files = {PAGE: BARE, f"{UI}{name}.tsx": part(name)}
    assert found(tmp_path / "a", files | {FRAME: ""}) == []
    assert found(tmp_path / "b", files) == [SAYS.format(PAGE, "PageFrame")]


def test_a_template_of_another_framework_is_not_named(tmp_path: Path) -> None:
    files = {FRAME: "", f"{UI}templates/PageFrame.vue": "<template><main /></template>"}
    assert found(tmp_path / "app", files | {PAGE: BARE}) == []


PLAIN_IMPORTS = {
    "a-file-that-only-marks-the-server": 'import "server-only";\n',
    "a-namespace-with-one-member": USE_KIT + "const Row = ui.Button;\n",
    "a-local-file-with-the-name-of-a-package": 'import useSWR from "swr";\n',
}


@pytest.mark.parametrize("head", PLAIN_IMPORTS.values(), ids=PLAIN_IMPORTS.keys())
def test_a_plain_import_hides_no_missing_template(tmp_path: Path, head: str) -> None:
    files = KIT | {PAGE: page("<p>{useSWR}</p>", head), "lib/swr.ts": VIEW}
    assert found(tmp_path / "app", files) == [SAYS.format(PAGE, "PageFrame")]


AUTH = part("AuthLayout", "<main />")
USE_AUTH = 'import { AuthLayout } from "@/components/ui/AuthLayout";\n'
OTHER_FRAMES = {
    "a-part-that-is-a-layout": {
        PAGE: page("<AuthLayout><p>Two</p></AuthLayout>", USE_AUTH),
        f"{UI}AuthLayout.tsx": AUTH,
    },
    "a-shell-in-the-layout-of-the-app": {
        PAGE: page("<p>Two</p>"),
        "app/layout.tsx": page(
            "<AppShell />", 'import { AppShell } from "@/components/ui/AppShell";\n'
        ),
        f"{UI}AppShell.tsx": part("AppShell", "<main />"),
    },
    "a-part-in-a-layouts-folder": {
        PAGE: page(
            "<Centered />",
            'import { Centered } from "@/components/ui/layouts/Centered";\n',
        ),
        f"{UI}layouts/Centered.tsx": part("Centered", "<main />"),
    },
}


@pytest.mark.parametrize("files", OTHER_FRAMES.values(), ids=OTHER_FRAMES.keys())
def test_a_page_in_another_layout_of_the_library_passes(
    tmp_path: Path, files: dict[str, str]
) -> None:
    """The list of parts gives `AuthLayout` the layer `atom`, so the layer alone would refuse a page that has its frame."""
    assert found(tmp_path / "app", files) == []


NEAR_LAYOUT = {
    "a-word-at-the-start": page(
        "<LayoutGrid />", 'import { LayoutGrid } from "@/components/ui/LayoutGrid";\n'
    ),
    "an-icon-of-a-shell": page(
        "<ShellIcon />", 'import { ShellIcon } from "@/components/ui/ShellIcon";\n'
    ),
    "a-card-of-a-template": page(
        "<TemplateCard />",
        'import { TemplateCard } from "@/components/ui/TemplateCard";\n',
    ),
    "a-header-in-a-layout-folder": page(
        "<Header />", 'import { Header } from "@/components/ui/layout/Header";\n'
    ),
    "a-layout-that-is-only-imported": page("<p>Two</p>", USE_AUTH),
    "a-layout-in-a-comment": page("<p>{/* <AuthLayout> */}</p>"),
    "a-layout-in-a-line-comment": "// AuthLayout\n" + page("<p>Two</p>"),
    "a-type-of-a-layout": page(
        "<p>Two</p>", 'import type { AuthLayout } from "@/components/ui/AuthLayout";\n'
    ),
    "a-local-part-with-that-name": "const AuthLayout = () => <main />;\n"
    "export default AuthLayout;\n",
    "a-layout-of-the-app": page(
        "<ShopLayout />", 'import { ShopLayout } from "@/lib/ShopLayout";\n'
    ),
}


@pytest.mark.parametrize("text", NEAR_LAYOUT.values(), ids=NEAR_LAYOUT.keys())
def test_a_part_that_is_near_a_layout_hides_no_missing_template(
    tmp_path: Path, text: str
) -> None:
    names = ("LayoutGrid", "ShellIcon", "TemplateCard", "layout/Header")
    files = {f"{UI}{name}.tsx": part(name.rpartition("/")[2]) for name in names}
    files |= {
        f"{UI}AuthLayout.tsx": AUTH,
        "lib/ShopLayout.tsx": part("ShopLayout", "<main />"),
    }
    assert found(tmp_path / "app", files | {PAGE: text}) == [
        SAYS.format(PAGE, "PageFrame")
    ]


SHOP = "apps/shop/app/page.tsx"
PACKAGES = {
    "package.json": '{"name": "all"}',
    FRAME: "",
    "apps/shop/package.json": NEXT.replace('"swr"', '"@acme/kit"'),
    "packages/kit/package.json": '{"name": "@acme/kit"}',
    "packages/kit/src/page-frame.tsx": "export default function PageFrame() {\n  return <main />;\n}\n",
    "packages/kit/src/row/index.ts": 'export { default } from "./Row";\n',
    "packages/kit/src/row/Row.tsx": "export default function Row() {\n  return <p />;\n}\n",
    "packages/kit/src/other.tsx": part("View"),
    "packages/kit/src/bill.tsx": 'import PageFrame from "./page-frame";\n'
    "export const { View } = make(() => <PageFrame />);\n",
}


@pytest.mark.parametrize(
    ("line", "right"),
    [
        ('import View from "@acme/kit/page-frame";', True),
        ('import { View } from "@acme/kit/bill";', True),
        ('import View from "@acme/kit";', True),
        ('import View from "@acme/kit/row";', False),
        ('import { View } from "@acme/kit/other";', False),
    ],
)
def test_the_path_of_an_import_shows_the_file_of_another_package(
    tmp_path: Path, line: str, right: bool
) -> None:
    """One `export { default }` in a package was read as the default export of each of its files."""
    files = PACKAGES | {SHOP: page("<div><View /></div>", f"{line}\n")}
    says: list[str] = [] if right else [SAYS.format(SHOP, "PageFrame")]
    assert found(tmp_path / "app", files, ["packages/kit/*"]) == says


@pytest.mark.parametrize("mark", ["<!-- <PageFrame> comes later -->", "<!-- a -->"])
def test_a_template_in_a_markup_comment_is_no_use(tmp_path: Path, mark: str) -> None:
    name = "src/routes/billing/+page.svelte"
    head = f"<script>\n  {IMPORT_FRAME}</script>\n{mark}\n"
    bare = {name: f"{head}<p>Two</p>\n<!-- PageFrame -->\n"}
    assert found(tmp_path / "a", bare) == [SAYS.format(name, "PageFrame")]
    uses = {name: f"{head}<PageFrame />\n<!-- never closed\n"}
    assert found(tmp_path / "b", uses) == []


def test_a_long_chain_of_files_is_read_to_its_end(tmp_path: Path) -> None:
    """A chain of 1,500 imports is longer than Python's limit for recursion."""
    chain = {
        f"lib/V{n}.tsx": f'import {{ V{n + 1} }} from "./V{n + 1}";\n'
        + part(f"V{n}", f"<V{n + 1} />")
        for n in range(1500)
    }
    files = {PAGE: page("<V0 />", 'import { V0 } from "@/lib/V0";\n'), **chain}
    last = "lib/V1500.tsx"
    bare = files | {last: part("V1500")}
    assert found(tmp_path / "a", bare) == [SAYS.format(PAGE, "PageFrame")]
    frame = files | {last: IMPORT_FRAME + part("V1500", "<PageFrame />")}
    assert found(tmp_path / "b", frame) == []


def test_a_call_that_never_closes_is_read_fast(tmp_path: Path) -> None:
    """The old pattern looked at the rest of the file again for each open call: 80 s for this text."""
    start = time.process_time()
    text = page("<p>Two</p>") + "x(import(" * 50000
    assert found(tmp_path / "app", {PAGE: text}) == []
    assert time.process_time() - start < 20


def test_a_library_with_no_template_for_the_page_gives_no_finding(
    tmp_path: Path,
) -> None:
    """No template at all, one in an app beside this one, and one in a package that the page's own package names."""
    assert found(tmp_path / "a", {PAGE: BARE, FRAME: ""}) == []
    site = {
        "package.json": '{"name": "all"}',
        FRAME: "",
        "apps/shop/package.json": NEXT,
        "apps/shop/app/page.tsx": page("<p>Two</p>"),
        "packages/kit/package.json": '{"name": "@acme/kit"}',
        "packages/kit/templates/PageFrame.tsx": BASE[FRAME],
        "packages/kit/words.ts": "export const words = 1;\n",
    }
    library = [*LIBRARY, "packages/kit/*"]
    assert found(tmp_path / "b", site, library) == []
    named = {"apps/shop/package.json": NEXT.replace('"swr"', '"@acme/kit"')}
    says = [SAYS.format("apps/shop/app/page.tsx", "PageFrame")]
    assert found(tmp_path / "c", site | named, library) == says
    uses = page("<p>{words}</p>", 'import { words } from "@acme/kit";\n')
    assert (
        found(tmp_path / "d", site | named | {"apps/shop/app/page.tsx": uses}, library)
        == says
    )
    frame = page("<PageFrame />", 'import { PageFrame } from "@acme/kit";\n')
    assert (
        found(tmp_path / "e", site | named | {"apps/shop/app/page.tsx": frame}, library)
        == []
    )


def test_the_page_frame_is_named_first(tmp_path: Path) -> None:
    """The layer comes from UI-LIBRARY.md first, and a second template changes no recorded words."""
    files = {PAGE: BARE, f"{UI}templates/AuthSplit.tsx": part("AuthSplit")}
    assert found(tmp_path / "a", files) == [SAYS.format(PAGE, "PageFrame")]
    assert found(tmp_path / "b", files | {FRAME: ""}) == [
        SAYS.format(PAGE, "AuthSplit")
    ]
    index = f"## `{UI}*`\n\n### template\n\n- `Button` — the frame\n"
    layered = {PAGE: page("<p>Two</p>"), FRAME: "", "UI-LIBRARY.md": index}
    assert found(tmp_path / "c", layered) == [SAYS.format(PAGE, "Button")]


def test_a_recorded_page_passes_and_a_new_page_fails(tmp_path: Path) -> None:
    """HE-DEBT-SHRINK-ONLY holds the old gaps of an update; the record does not cover a page that a branch adds."""
    root = tmp_path / "app"
    init(root)
    shipping: dict[str, object] = {
        "base": "main",
        "checks": ["hard-eng"],
        "ui_paths": ["app/**", "components/**"],
        "ui_library": LIBRARY,
        "ci_seconds": 180,
        "pre_push_seconds": 180,
        "delivery": [],
    }
    write(
        root,
        {
            **BASE,
            PAGE: BARE,
            "hard-eng.gates.json": json.dumps({"shipping": shipping}),
        },
    )
    old = SAYS.format(PAGE, "PageFrame")
    rules = rule_lines(root, None)
    assert old in rules["HE-UI-SOURCE"]
    record: dict[str, object] = {
        "version": 1,
        "gates": {},
        "rules": {key: dict(lines) for key, lines in rules.items()},
    }
    write(root, {"hard-eng.debt.json": json.dumps(record)})
    commit(root, "base")
    git(root, "branch", "-M", "main")

    def left() -> list[str]:
        kinds = recorded_rules(root, whole_kinds(root), {}, "main", {PAGE})
        return [hit for _, hits in kinds for hit in hits if "no template" in hit]

    assert left() == []
    write(root, {"app/orders/page.tsx": BARE})
    assert left() == [SAYS.format("app/orders/page.tsx", "PageFrame")]
