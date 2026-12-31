use hard_eng::screen_owed::{Owed, owed};
use hard_eng::work::{TempFolder, tool_command};
use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;

mod support;

type Fine = Result<(), Box<dyn Error>>;

const NEXT: &str = r#"{"name":"web","scripts":{"dev":"next dev"},"dependencies":{"next":"16.0.0","react":"19.0.0","tailwindcss":"4.0.0"}}"#;
const PAGE: &str = "export default function Page() { return <main>one</main>; }\n";

struct Repo {
    folder: TempFolder,
    base: String,
}

impl Repo {
    fn new(files: &[(&str, &str)]) -> Result<Self, Box<dyn Error>> {
        let folder = TempFolder::create("screen-owed")?;
        let mut repo = Self {
            folder,
            base: String::new(),
        };
        repo.git(&["init", "--quiet"])?;
        for (path, text) in files {
            repo.write(path, text)?;
        }
        repo.git(&["add", "--all"])?;
        repo.git(&["commit", "--quiet", "--message", "base"])?;
        repo.base = repo.git(&["rev-parse", "HEAD"])?.trim().to_owned();
        Ok(repo)
    }

    fn git(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = tool_command(Path::new("git"), self.folder.path())
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()?;
        assert!(out.status.success(), "{args:?}");
        Ok(String::from_utf8(out.stdout)?)
    }

    fn write(&self, path: &str, text: &str) -> Fine {
        support::write(self.folder.path(), path, text)
    }

    fn remove(&self, path: &str) -> Fine {
        Ok(fs::remove_file(self.folder.path().join(path))?)
    }

    fn reset(&self) -> Fine {
        self.git(&["reset", "--quiet", "--hard"])?;
        self.git(&["clean", "--quiet", "-fd"])?;
        Ok(())
    }

    fn owed(&self, app: &str) -> Result<Owed, Box<dyn Error>> {
        self.owed_below("", app, &[])
    }

    /// What a run in a folder of the repository says.
    fn owed_below(&self, folder: &str, app: &str, starts: &[&str]) -> Result<Owed, Box<dyn Error>> {
        let root = self.folder.path().join(folder);
        Ok(owed(&root, &self.base, app, starts)?)
    }

    /// The routes that one edit owes, with each page's reason left out.
    fn after(&self, app: &str, path: &str, text: &str) -> Result<Vec<String>, Box<dyn Error>> {
        self.reset()?;
        self.write(path, text)?;
        Ok(routes(&self.owed(app)?))
    }
}

fn routes(owed: &Owed) -> Vec<String> {
    owed.pages.iter().map(|page| page.route.clone()).collect()
}

fn next() -> Result<Repo, Box<dyn Error>> {
    Repo::new(&[
        ("package.json", NEXT),
        (
            "tsconfig.json",
            r#"{"compilerOptions":{"paths":{"@/*":["./src/*"]},"strict":true}}"#,
        ),
        (
            "app/layout.tsx",
            "import './globals.css';\nexport default function L({ children }) { return children; }\n",
        ),
        (
            "app/globals.css",
            "@import \"tailwindcss\";\nbody { background: url(./paper.png); }\n",
        ),
        ("app/paper.png", "paper"),
        ("app/page.tsx", PAGE),
        (
            "app/about/page.tsx",
            "import { Card } from '@/card';\nimport type { Shape } from '@/shape';\nexport default Card;\n",
        ),
        ("app/about/loading.tsx", PAGE),
        (
            "app/(shop)/cart/page.tsx",
            "import { Card } from '../../../src/card';\nexport default Card;\n",
        ),
        (
            "app/posts/[id]/page.tsx",
            "const Chart = () => import('@/chart');\nexport default Chart;\n",
        ),
        ("app/posts/new/page.tsx", PAGE),
        (
            "src/card.tsx",
            "import './test_theme.css';\nexport const Card = () => <div />;\n",
        ),
        ("src/test_theme.css", "div { font-size: 12px; }\n"),
        ("src/chart.tsx", PAGE),
        ("src/shape.ts", "export type Shape = string;\n"),
        ("src/unused.tsx", PAGE),
        ("src/card.test.tsx", "import { Card } from './card';\n"),
    ])
}

const EVERY: [&str; 5] = ["/", "/about", "/cart", "/posts/[id]", "/posts/new"];

#[test]
fn each_changed_page_file_owes_its_own_page() -> Fine {
    let repo = next()?;
    assert_eq!(
        repo.after("", "app/page.tsx", "export default () => <p />;\n")?,
        ["/"]
    );
    let owed = repo.owed("")?;
    assert_eq!(owed.pages[0].because, "app/page.tsx");
    assert!(!owed.pages[0].is_pattern && owed.all.is_none());
    assert_eq!(
        repo.after("", "app/posts/[id]/page.tsx", "export default 1;\n")?,
        ["/posts/[id]"]
    );
    assert!(repo.owed("")?.pages[0].is_pattern);
    assert_eq!(
        repo.after("", "app/about/loading.tsx", "export default 1;\n")?,
        ["/about"]
    );
    assert!(repo.after("", "app/page.tsx", PAGE)?.is_empty());
    Ok(())
}

#[test]
fn a_shared_part_owes_each_page_that_imports_it() -> Fine {
    let repo = next()?;
    assert_eq!(
        repo.after("", "src/card.tsx", "export const Card = () => null;\n")?,
        ["/about", "/cart"]
    );
    assert_eq!(
        repo.after("", "src/chart.tsx", "export default 2;\n")?,
        ["/posts/[id]"]
    );
    assert_eq!(
        repo.after("", "app/layout.tsx", "export default () => null;\n")?,
        EVERY
    );
    assert_eq!(repo.after("", "app/paper.png", "cloth")?, EVERY);
    Ok(())
}

#[test]
fn a_changed_file_that_no_page_uses_owes_no_picture() -> Fine {
    let repo = next()?;
    for (path, text) in [
        ("src/unused.tsx", "export default 2;\n"),
        ("src/new_screen.tsx", PAGE),
        ("src/shape.ts", "export type Shape = number;\n"),
        ("src/card.test.tsx", "import './card';\n"),
        ("README.md", "words\n"),
        ("docs/page.md", "words\n"),
        (".github/workflows/ci.yml", "on: push\n"),
        (
            "package.json",
            &NEXT.replace("next dev", "next dev --turbo"),
        ),
        (
            "tsconfig.json",
            r#"{"compilerOptions":{"paths":{"@/*":["./src/*"]},"strict":false}}"#,
        ),
    ] {
        assert_eq!(repo.after("", path, text)?, Vec::<String>::new(), "{path}");
        assert!(repo.owed("")?.all.is_none(), "{path}");
    }
    for (path, text) in [
        ("package.json", NEXT.replace("19.0.0", "19.1.0")),
        ("bun.lock", "{}".to_owned()),
        ("next.config.ts", "export default {};\n".to_owned()),
        (".env.production", "NAME=1\n".to_owned()),
        (
            "src/middleware.ts",
            "export const config = {};\n".to_owned(),
        ),
        (
            "tsconfig.json",
            r#"{"compilerOptions":{"paths":{"@/*":["./app/*"]}}}"#.to_owned(),
        ),
    ] {
        assert_eq!(repo.after("", path, &text)?, EVERY, "{path}");
        let why = repo.owed("")?.all.unwrap_or_default();
        assert!(why.starts_with(path), "{path}: {why}");
    }
    Ok(())
}

#[test]
fn a_test_named_stylesheet_that_a_page_imports_owes_that_page() -> Fine {
    let repo = next()?;
    assert_eq!(
        repo.after("", "src/test_theme.css", "div { font-size: 20px; }\n")?,
        ["/about", "/cart"]
    );
    assert!(
        repo.after("", "src/test_other.css", "div { font-size: 20px; }\n")?
            .is_empty()
    );
    Ok(())
}

#[test]
fn a_deleted_file_owes_the_pages_that_used_it_at_the_base() -> Fine {
    let repo = next()?;
    repo.remove("src/chart.tsx")?;
    repo.remove("src/unused.tsx")?;
    repo.write("app/posts/[id]/page.tsx", PAGE)?;
    assert_eq!(routes(&repo.owed("")?), ["/posts/[id]"]);
    repo.reset()?;
    repo.remove("app/about/loading.tsx")?;
    let owed = repo.owed("")?;
    assert_eq!(routes(&owed), ["/about"]);
    assert_eq!(owed.pages[0].because, "app/about/loading.tsx");
    repo.reset()?;
    repo.remove("src/unused.tsx")?;
    repo.remove("app/posts/new/page.tsx")?;
    assert!(repo.owed("")?.pages.is_empty());
    Ok(())
}

#[test]
fn an_import_that_cannot_be_read_widens_the_pick() -> Fine {
    for line in [
        "import x from 'not-installed';\n",
        "import x from './gone';\n",
        "const x = (name) => import(`${name}/view`);\n",
        "const x = import.meta.glob('./*.tsx');\n",
    ] {
        let repo = Repo::new(&[
            ("package.json", NEXT),
            ("app/page.tsx", line),
            (
                "app/about/page.tsx",
                "import React from 'react';\nimport path from 'node:path';\n",
            ),
            ("notes.json", "1\n"),
        ])?;
        assert_eq!(repo.after("", "notes.json", "2\n")?, ["/"], "{line}");
        let because = repo.owed("")?.pages[0].because.clone();
        assert!(
            because.starts_with("notes.json: ") && because.contains("app/page.tsx"),
            "{because}"
        );
    }
    Ok(())
}

#[test]
fn a_native_screen_asks_for_no_browser_picture() -> Fine {
    let repo = Repo::new(&[("pubspec.yaml", "name: a\n")])?;
    repo.write(
        "lib/home.dart",
        "import 'package:flutter/material.dart';\nclass Home {}\n",
    )?;
    repo.write("lib/model.dart", "class Model {}\n")?;
    repo.write("ios/HomeView.swift", "import SwiftUI\nstruct HomeView {}\n")?;
    repo.write(
        "mac/RowView.swift",
        "import AppKit\nfinal class RowView: NSStackView {}\n",
    )?;
    repo.write("ios/Model.swift", "import Foundation\n")?;
    repo.write("android/Home.kt", "@Composable\nfun Home() {}\n")?;
    repo.write("android/Model.kt", "class Model\n")?;
    let owed = repo.owed("")?;
    assert!(owed.pages.is_empty() && owed.all.is_none(), "{owed:?}");
    let reason = "a native screen, no browser picture is asked for it";
    let expected = [
        "android/Home.kt",
        "ios/HomeView.swift",
        "lib/home.dart",
        "mac/RowView.swift",
    ];
    assert_eq!(
        owed.not_judged,
        expected.map(|file| format!("{file}: {reason}"))
    );
    Ok(())
}

#[test]
fn a_route_of_the_same_form_covers_a_pattern_page_and_a_plain_page_needs_its_own() -> Fine {
    let repo = next()?;
    repo.write("app/layout.tsx", "export default () => null;\n")?;
    repo.write("app/docs/[...path]/page.tsx", PAGE)?;
    let owed = repo.owed("")?;
    let missing = |given: &[&str]| -> Vec<String> {
        let given: BTreeSet<String> = given.iter().map(|route| (*route).to_owned()).collect();
        let left = owed.missing(&given);
        left.iter().map(|page| page.route.clone()).collect()
    };
    let all = [
        "/",
        "/about/",
        "/cart",
        "/posts/7",
        "/posts/new/",
        "/docs/a/b",
    ];
    assert!(missing(&all).is_empty(), "{:?}", missing(&all));
    assert_eq!(
        missing(&["/about/more", "/posts/new", "/docs", "/posts/7/edit"]),
        ["/", "/about", "/cart", "/docs/[...path]", "/posts/[id]"]
    );
    Ok(())
}

#[test]
fn a_public_asset_owes_the_pages_that_name_it() -> Fine {
    let repo = Repo::new(&[
        ("web/package.json", NEXT),
        (
            "web/app/page.tsx",
            "export default () => <img src=\"/logo.svg\" />;\n",
        ),
        ("web/app/about/page.tsx", PAGE),
        ("web/public/logo.svg", "<svg/>"),
        ("web/public/robots.txt", "a\n"),
    ])?;
    assert_eq!(
        repo.after("web", "web/public/logo.svg", "<svg></svg>")?,
        ["/"]
    );
    assert!(repo.owed("web")?.all.is_none());
    assert_eq!(
        repo.after("web", "web/public/robots.txt", "b\n")?,
        ["/", "/about"]
    );
    let why = repo.owed("web")?.all.unwrap_or_default();
    assert!(why.starts_with("web/public/robots.txt"), "{why}");
    assert!(
        repo.after("web", "server/api.ts", "export default 1;\n")?
            .is_empty()
    );
    Ok(())
}

#[test]
fn astro_and_svelte_pages_owe_by_their_script_parts() -> Fine {
    let astro = Repo::new(&[
        ("package.json", r#"{"dependencies":{"astro":"5.0.0"}}"#),
        (
            "src/pages/index.astro",
            "---\nimport Nav from '../Nav.astro';\n---\n<Nav />\n",
        ),
        (
            "src/pages/blog/[...slug].astro",
            "---\nimport { getCollection } from 'astro:content';\n---\n<p>a</p>\n",
        ),
        (
            "src/pages/about.md",
            "---\nlayout: ../Plain.astro\n---\nwords\n",
        ),
        ("src/pages/feed.xml.ts", "export const GET = () => 1;\n"),
        (
            "src/Nav.astro",
            "<nav></nav>\n<style>nav { color: red; }</style>\n<script>import './nav';</script>\n",
        ),
        ("src/Plain.astro", "<slot />\n"),
        ("src/nav.ts", "export const a = 1;\n"),
        ("src/content/post.md", "one\n"),
    ])?;
    assert_eq!(
        astro.after("", "src/nav.ts", "export const a = 2;\n")?,
        ["/"]
    );
    assert_eq!(
        astro.after("", "src/Plain.astro", "<div><slot /></div>\n")?,
        ["/about"]
    );
    assert_eq!(
        astro.after("", "src/content/post.md", "two\n")?,
        ["/blog/[[...slug]]"]
    );
    assert!(
        astro
            .after("", "src/other.ts", "export default 1;\n")?
            .is_empty()
    );

    let svelte = Repo::new(&[
        (
            "package.json",
            r#"{"devDependencies":{"@sveltejs/kit":"2.0.0","svelte":"5.0.0"}}"#,
        ),
        (
            "src/routes/+layout.svelte",
            "<script>let { children } = $props();</script>\n{@render children()}\n",
        ),
        (
            "src/routes/+page.svelte",
            "<script lang=\"ts\">\n  import Count from '$lib/Count.svelte';\n</script>\n<Count />\n",
        ),
        ("src/routes/(app)/items/[id]/+page.svelte", "<p>item</p>\n"),
        (
            "src/routes/(app)/items/[id]/+page.server.ts",
            "import { db } from '$lib/db';\n",
        ),
        ("src/lib/Count.svelte", "<p>0</p>\n"),
        ("src/lib/db.ts", "export const db = 1;\n"),
    ])?;
    assert_eq!(
        svelte.after("", "src/lib/Count.svelte", "<p>1</p>\n")?,
        ["/"]
    );
    assert_eq!(
        svelte.after("", "src/lib/db.ts", "export const db = 2;\n")?,
        ["/items/[id]"]
    );
    assert_eq!(
        svelte.after("", "src/routes/+layout.svelte", "<slot />\n")?,
        ["/", "/items/[id]"]
    );
    assert!(
        svelte
            .after("", "src/lib/other.ts", "export default 1;\n")?
            .is_empty()
    );
    Ok(())
}

#[test]
fn a_plain_html_app_and_a_single_page_app_have_their_own_pages() -> Fine {
    let html = Repo::new(&[
        (
            "index.html",
            "<link rel=\"stylesheet\" href=\"main.css\"><a href=\"docs/\">docs</a>\n",
        ),
        ("docs/index.html", "<script src=\"/docs.js\"></script>\n"),
        (
            "about.html",
            "<img src=\"https://example.invalid/a.png\">\n",
        ),
        ("main.css", "body { color: red; }\n"),
        ("docs.js", "console.log(1);\n"),
    ])?;
    assert_eq!(
        html.after("", "main.css", "body { color: blue; }\n")?,
        ["/"]
    );
    assert_eq!(html.after("", "docs.js", "console.log(2);\n")?, ["/docs"]);
    assert_eq!(html.after("", "about.html", "<p></p>\n")?, ["/about.html"]);
    assert!(html.after("", "unused.js", "1;\n")?.is_empty());

    let vite = Repo::new(&[
        (
            "package.json",
            r#"{"dependencies":{"react":"19.0.0"},"devDependencies":{"vite":"7.0.0"}}"#,
        ),
        (
            "index.html",
            "<div id=\"root\"></div><script type=\"module\" src=\"/src/main.tsx\"></script>\n",
        ),
        ("src/main.tsx", "import { App } from './App';\n"),
        ("src/App.tsx", "export const App = 1;\n"),
    ])?;
    assert_eq!(
        vite.after("", "src/App.tsx", "export const App = 2;\n")?,
        ["/"]
    );
    assert!(
        vite.after("", "src/Other.tsx", "export default 1;\n")?
            .is_empty()
    );
    Ok(())
}

#[test]
fn a_file_that_a_page_loads_without_an_import_owes_that_page() -> Fine {
    let repo = Repo::new(&[
        ("package.json", NEXT),
        ("tsconfig.json", r#"{"compilerOptions":{"baseUrl":"src"}}"#),
        (
            "app/page.tsx",
            "import font from 'next/font/local';\nfont({ src: './a.woff2' });\n",
        ),
        ("app/a.woff2", "one"),
        (
            "app/about/page.tsx",
            "import styles from './a.module.css';\nimport 'util/format';\n",
        ),
        (
            "app/about/a.module.css",
            ".a { composes: b from \"./b.module.css\"; }\n",
        ),
        (
            "app/about/b.module.css",
            ".b { background: url('../(x)/p.png'); }\n",
        ),
        ("app/(x)/p.png", "one"),
        ("src/util/format.ts", "export const a = 1;\n"),
    ])?;
    assert_eq!(repo.after("", "app/a.woff2", "two")?, ["/"]);
    assert_eq!(
        repo.after("", "app/about/b.module.css", ".b {}\n")?,
        ["/about"]
    );
    assert_eq!(repo.after("", "app/(x)/p.png", "two")?, ["/about"]);
    assert_eq!(
        repo.after("", "src/util/format.ts", "export const a = 2;\n")?,
        ["/about"]
    );
    assert!(repo.after("", "app/b.woff2", "two")?.is_empty());
    Ok(())
}

#[test]
fn a_page_that_the_program_cannot_place_is_never_passed_over() -> Fine {
    for config in [
        "const basePath = '/docs';\nexport default { basePath };\n",
        "const c = {};\nc.basePath = '/docs';\nexport default c;\n",
    ] {
        let repo = Repo::new(&[
            ("package.json", NEXT),
            ("app/page.tsx", PAGE),
            ("next.config.ts", config),
        ])?;
        repo.after("", "app/page.tsx", "export default 1;\n")?;
        let why = repo.owed("")?.all.unwrap_or_default();
        assert!(why.contains("basePath"), "{why}");
    }
    let none = Repo::new(&[("package.json", NEXT), ("lib/a.ts", "1;\n")])?;
    none.after("", "lib/a.ts", "2;\n")?;
    assert!(
        none.owed("")?
            .all
            .is_some_and(|why| why.contains("no page"))
    );
    let svelte = Repo::new(&[
        (
            "package.json",
            r#"{"devDependencies":{"@sveltejs/kit":"2.0.0"}}"#,
        ),
        ("src/routes/+page.svx", "words\n"),
    ])?;
    assert_eq!(svelte.after("", "src/routes/+page.svx", "more\n")?, ["/"]);
    let docs = Repo::new(&[(
        "package.json",
        r#"{"dependencies":{"astro":"5.0.0","@astrojs/starlight":"1.0.0"}}"#,
    )])?;
    docs.after("", "src/content/docs/a.json", "{}\n")?;
    assert!(
        docs.owed("")?
            .all
            .is_some_and(|why| why.contains("starlight"))
    );
    Ok(())
}

#[test]
fn a_framework_that_is_not_read_asks_for_every_page_by_name() -> Fine {
    for (manifest, named) in [
        (r#"{"dependencies":{"nuxt":"4.0.0"}}"#, "nuxt"),
        (
            r#"{"dependencies":{"react-router-dom":"7.0.0"},"devDependencies":{"vite":"7.0.0"}}"#,
            "react-router-dom",
        ),
        (r#"{"dependencies":{"express":"5.0.0"}}"#, "index.html"),
    ] {
        let repo = Repo::new(&[("package.json", manifest), ("src/a.ts", "1;\n")])?;
        assert!(repo.after("", "README.md", "words\n")?.is_empty());
        assert!(repo.owed("")?.all.is_none(), "{named}");
        repo.after("", "src/a.ts", "2;\n")?;
        let why = repo.owed("")?.all.unwrap_or_default();
        assert!(why.contains(named), "{why}");
    }
    assert!(owed(TempFolder::create("screen-owed")?.path(), "HEAD", "", &[]).is_err());
    Ok(())
}

/// Whether an edit owes a look at an app whose pages have no names.
fn is_asked(repo: &Repo, app: &str, path: &str) -> Result<bool, Box<dyn Error>> {
    repo.after(app, path, "export const other = 2;\n")?;
    let owed = repo.owed(app)?;
    assert!(owed.pages.is_empty() && owed.every.is_empty(), "{path}");
    Ok(owed.all.is_some())
}

#[test]
fn an_app_with_unread_routes_owes_a_look_only_for_what_its_start_loads() -> Fine {
    let manifest = r#"{"name":"web","scripts":{"start":"bun server/main.ts"},"dependencies":{"react-router":"8.0.0","vite":"8.0.0"}}"#;
    let repo = Repo::new(&[
        ("package.json", manifest),
        (
            "index.html",
            "<script type=\"module\" src=\"/src/main.tsx\"></script>\n",
        ),
        ("vite.config.ts", "export default {};\n"),
        ("hard-eng.old.json", "{}\n"),
        (
            "src/main.tsx",
            "import '../public/tokens.css';\nconst late = () => import('./late');\nexport default late;\n",
        ),
        (
            "src/late.tsx",
            "import { shape } from './shape';\nexport default shape;\n",
        ),
        ("src/shape.ts", "export const shape = 1;\n"),
        ("src/late.test.tsx", "import './late';\n"),
        ("public/tokens.css", "a { color: red; }\n"),
        ("functions/lib/jobs.ts", "export const jobs = 1;\n"),
        ("server/main.ts", "import './answer';\n"),
        ("server/answer.ts", "export const answer = 1;\n"),
    ])?;
    for path in [
        "functions/lib/jobs.ts",
        "hard-eng.old.json",
        "src/late.test.tsx",
        "server/answer.ts",
    ] {
        assert!(!is_asked(&repo, "", path)?, "{path}");
    }
    for path in [
        "src/main.tsx",
        "src/late.tsx",
        "src/shape.ts",
        "vite.config.ts",
        "public/tokens.css",
        "index.html",
    ] {
        assert!(is_asked(&repo, "", path)?, "{path}");
    }
    repo.reset()?;
    repo.write("server/answer.ts", "export const answer = 2;\n")?;
    let served = repo.owed_below("", "", &["--start", "bun run start"])?;
    assert!(served.all.is_some(), "the app itself runs it");
    repo.reset()?;
    repo.remove("src/shape.ts")?;
    repo.write("src/late.tsx", "export default 1;\n")?;
    assert!(repo.owed("")?.all.is_some());
    repo.reset()?;
    repo.remove("functions/lib/jobs.ts")?;
    assert!(repo.owed("")?.all.is_none());
    Ok(())
}

/// A shell wider than a phone shows only on the pages inside it, and a router that is not read cannot name them.
#[test]
fn a_changed_layout_of_an_unread_router_is_named() -> Fine {
    let manifest = r#"{"name":"web","scripts":{"start":"vite preview"},"dependencies":{"react-router":"8.0.0","vite":"8.0.0"}}"#;
    let repo = Repo::new(&[
        ("package.json", manifest),
        (
            "index.html",
            "<script type=\"module\" src=\"/src/main.tsx\"></script>\n",
        ),
        ("vite.config.ts", "export default {};\n"),
        (
            "src/main.tsx",
            "import { Shell } from './shell';\nimport { Card } from './card';\nexport default [Shell, Card];\n",
        ),
        (
            "src/shell.tsx",
            "import { Outlet } from 'react-router';\nexport const Shell = () => <div><nav>Menu</nav><Outlet /></div>;\n",
        ),
        ("src/card.tsx", "export const Card = () => <p>card</p>;\n"),
        (
            "src/unused.tsx",
            "import { Outlet } from 'react-router';\nexport const Unused = () => <Outlet />;\n",
        ),
    ])?;
    let shell = "import { Outlet } from 'react-router';\nexport const Shell = () => <div style={{ width: 500 }}><Outlet /></div>;\n";
    repo.after("", "src/shell.tsx", shell)?;
    assert_eq!(repo.owed("")?.layout.as_deref(), Some("src/shell.tsx"));
    for (path, text) in [
        ("src/card.tsx", "export const Card = () => <p>other</p>;\n"),
        (
            "src/unused.tsx",
            "import { Outlet } from 'react-router';\nexport const Unused = () => <main><Outlet /></main>;\n",
        ),
    ] {
        repo.after("", path, text)?;
        assert_eq!(repo.owed("")?.layout, None, "{path}");
    }
    Ok(())
}

#[test]
fn an_index_page_that_does_not_start_the_whole_app_leaves_no_file_out() -> Fine {
    let page = |script: &str| format!("<script src=\"{script}\"></script>\n");
    for (dependencies, script, part) in [
        (
            r#"{"@11ty/eleventy":"3.0.0","vite":"8.0.0"}"#,
            "/js/a.js",
            "about.njk",
        ),
        (
            r#"{"@angular/core":"21.0.0","vite":"8.0.0"}"#,
            "/js/a.js",
            "src/styles.css",
        ),
        (
            r#"{"react-router":"8.0.0","vite":"8.0.0"}"#,
            "/env.js",
            "src/main.tsx",
        ),
        (
            r#"{"react-router":"8.0.0","webpack":"6.0.0"}"#,
            "/js/a.js",
            "src/main.tsx",
        ),
        (
            r#"{"react-router":"8.0.0","@react-router/dev":"8.0.0","vite":"8.0.0"}"#,
            "/js/a.js",
            "src/main.tsx",
        ),
        (
            r#"{"vue-router":"5.0.0","vite":"8.0.0"}"#,
            "/js/routes.js",
            "src/pages/a.vue",
        ),
    ] {
        let manifest = format!(r#"{{"name":"web","dependencies":{dependencies}}}"#);
        let index = page(script);
        let repo = Repo::new(&[
            ("package.json", &manifest),
            ("index.html", &index),
            ("js/a.js", "window.a = 1;\n"),
            (
                "js/routes.js",
                "import { routes } from 'vue-router/auto-routes';\nexport default routes;\n",
            ),
            ("public/env.js", "window.env = {};\n"),
            (part, "export default 1;\n"),
        ])?;
        assert!(is_asked(&repo, "", part)?, "{dependencies} {part}");
    }
    Ok(())
}

#[test]
fn an_app_with_no_known_start_owes_a_look_for_its_folder_and_what_that_imports() -> Fine {
    let repo = Repo::new(&[
        (
            "package.json",
            r#"{"private":true,"workspaces":["apps/*","packages/*"]}"#,
        ),
        (
            "apps/web/package.json",
            r#"{"name":"web","dependencies":{"@tanstack/react-start":"1.0.0","shared":"workspace:*"}}"#,
        ),
        (
            "apps/web/src/routes/index.tsx",
            "import { box } from 'shared';\nimport '../../../../assets/mark.svg';\nexport default box;\n",
        ),
        ("apps/web/src/worker.ts", "export default 1;\n"),
        ("apps/web/e2e/first.spec.ts", "export default 1;\n"),
        ("apps/web/src/words.po", "msgid \"a\"\n"),
        ("apps/web/.eleventy.js", "export default 1;\n"),
        ("apps/web/e2e/data.json", "{}\n"),
        ("apps/web/e2e/help.ts", "export const help = 1;\n"),
        ("apps/web/e2e/more.ts", "import './help';\n"),
        ("assets/mark.svg", "<svg />\n"),
        (
            "packages/shared/package.json",
            r#"{"name":"shared","main":"index.ts"}"#,
        ),
        ("packages/shared/index.ts", "export const box = 1;\n"),
        ("functions/jobs/main.ts", "export default 1;\n"),
        ("functions/jobs/main.dart", "void main() {}\n"),
        ("scripts/move.py", "print(1)\n"),
    ])?;
    for path in [
        "functions/jobs/main.ts",
        "functions/jobs/main.dart",
        "scripts/move.py",
        "apps/web/e2e/first.spec.ts",
        "apps/web/e2e/data.json",
        "apps/web/e2e/help.ts",
        "apps/web/NOTES.md",
    ] {
        assert!(!is_asked(&repo, "apps/web", path)?, "{path}");
    }
    for path in [
        "apps/web/src/routes/index.tsx",
        "apps/web/src/worker.ts",
        "apps/web/src/words.po",
        "apps/web/.eleventy.js",
        "packages/shared/index.ts",
        "assets/mark.svg",
    ] {
        assert!(is_asked(&repo, "apps/web", path)?, "{path}");
    }
    Ok(())
}

#[test]
fn a_part_of_a_workspace_package_owes_the_pages_that_import_it() -> Fine {
    const INDEX: (&str, &str) = ("src/index.ts", "export * from './button';\n");
    const BUTTON: (&str, &str) = ("src/button.tsx", PAGE);
    let conditions = r#""exports":{".":{"types":"./src/index.ts","default":"./src/index.ts"}}"#;
    for (entry, spec, files, owner) in [
        (
            r#""main":"./src/index.ts""#,
            "@a/ui",
            [INDEX, BUTTON],
            "pnpm",
        ),
        (conditions, "@a/ui", [INDEX, BUTTON], "npm"),
        (
            r#""exports":{"./*":"./src/*.tsx"}"#,
            "@a/ui/button",
            [INDEX, BUTTON],
            "npm",
        ),
        (
            r#""private":true"#,
            "@a/ui",
            [("index.ts", "export * from './src/button';\n"), BUTTON],
            "npm",
        ),
        (
            r#""private":true"#,
            "@a/ui/src/button",
            [INDEX, BUTTON],
            "pnpm",
        ),
        (
            r#""module":"src/index.ts""#,
            "@a/ui",
            [INDEX, BUTTON],
            "npm",
        ),
        // Nothing gives the built file, so the import is one that cannot be read.
        (r#""main":"dist/index.js""#, "@a/ui", [INDEX, BUTTON], "npm"),
        (
            r#""exports":{".":"./dist/index.js"}"#,
            "@a/ui/gone",
            [INDEX, BUTTON],
            "pnpm",
        ),
    ] {
        let workspaces = if owner == "npm" {
            r#""workspaces":["apps/*","packages/*"],"#
        } else {
            ""
        };
        let root = format!(r#"{{{workspaces}"name":"root"}}"#);
        let web = r#"{"name":"web","dependencies":{"next":"16.0.0","@a/ui":"workspace:*"}}"#;
        let ui = format!(r#"{{"name":"@a/ui",{entry}}}"#);
        let import = format!("import {{ B }} from '{spec}';\nexport default B;\n");
        let held: Vec<(String, &str)> = files
            .iter()
            .map(|(path, text)| (format!("packages/ui/{path}"), *text))
            .collect();
        let mut all = vec![
            ("package.json", root.as_str()),
            ("apps/web/package.json", web),
            ("apps/web/app/page.tsx", PAGE),
            ("apps/web/app/b/page.tsx", import.as_str()),
            ("packages/ui/package.json", ui.as_str()),
            ("packages/other/package.json", r#"{"name":"@a/other"}"#),
            ("packages/other/a.ts", "1;\n"),
        ];
        all.extend(held.iter().map(|(path, text)| (path.as_str(), *text)));
        let repo = Repo::new(&all)?;
        assert_eq!(
            repo.after(
                "apps/web",
                "packages/ui/src/button.tsx",
                "export default 2;\n"
            )?,
            ["/b"],
            "{entry} {spec}"
        );
        // The unreadable imports are the two without a built file.
        if !entry.contains("dist") {
            assert!(
                repo.after("apps/web", "packages/other/a.ts", "2;\n")?
                    .is_empty(),
                "{entry} {spec}"
            );
        }
    }
    let styled = Repo::new(&[
        (
            "package.json",
            r#"{"workspaces":["packages/*"],"name":"web","dependencies":{"next":"16.0.0","@a/ui":"*"}}"#,
        ),
        ("app/layout.tsx", "import './a.css';\n"),
        ("app/a.css", "@import '@a/ui/styles.css';\n"),
        ("app/page.tsx", PAGE),
        ("packages/ui/package.json", r#"{"name":"@a/ui"}"#),
        ("packages/ui/styles.css", "a {}\n"),
    ])?;
    assert_eq!(
        styled.after("", "packages/ui/styles.css", "a { color: red; }\n")?,
        ["/"]
    );
    Ok(())
}

#[test]
fn an_import_that_cannot_be_read_owes_only_for_a_file_that_a_page_can_load() -> Fine {
    let repo = Repo::new(&[
        (
            "package.json",
            r#"{"name":"root","workspaces":["apps/*","packages/*"]}"#,
        ),
        (
            "apps/web/package.json",
            r#"{"name":"web","dependencies":{"next":"16.0.0","@a/ui":"workspace:*"}}"#,
        ),
        (
            "apps/web/app/page.tsx",
            "import x from 'not-installed';\nimport s from '../../../shared/s';\n\
             import n from '../docs/real.md';\nimport h from '../tests/real';\n",
        ),
        ("apps/web/docs/real.md", "words\n"),
        ("apps/web/tests/real.ts", "1;\n"),
        ("shared/s.ts", "1;\n"),
        ("packages/ui/package.json", r#"{"name":"@a/ui"}"#),
        ("packages/ui/index.ts", "1;\n"),
        ("packages/other/package.json", r#"{"name":"@a/other"}"#),
    ])?;
    for path in [
        "apps/web/README.md",
        "apps/web/README.mdx",
        "apps/web/docs/x.md",
        "apps/web/docs/notes.txt",
        "apps/web/tests/a.ts",
        "apps/web/tests/data.json",
        "apps/web/src/a.test.ts",
        "apps/web/src/__tests__/b.ts",
        "apps/web/e2e/c.ts",
        "apps/web/.gitlab-ci.yml",
        "apps/web/azure-pipelines.yml",
        ".github/workflows/a.yml",
        "packages/ui/README.md",
        "packages/ui/test/x.ts",
        "packages/other/a.ts",
        "scripts/build.js",
    ] {
        let owed = repo.after("apps/web", path, "words\n")?;
        assert!(owed.is_empty(), "{path}");
    }
    for path in [
        "apps/web/src/x.ts",
        "apps/web/src/x.css",
        "apps/web/src/x.html",
        "apps/web/src/x.json",
        "apps/web/src/x.yaml",
        "apps/web/src/x.svg",
        "apps/web/src/x.woff2",
        "apps/web/app/test/x.tsx",
        "packages/ui/extra.ts",
        "shared/s.ts",
        "apps/web/docs/real.md",
        "apps/web/tests/real.ts",
    ] {
        assert_eq!(repo.after("apps/web", path, "2;\n")?, ["/"], "{path}");
    }
    Ok(())
}

/// A page that cannot be read whole, or a server that cannot be followed, may load each other file.
#[test]
fn a_file_of_the_tests_that_no_other_code_loads_owes_no_picture() -> Fine {
    let manifest =
        r#"{"name":"web","scripts":{"warm":"bun tests/warm.ts"},"dependencies":{"next":"16.0.0"}}"#;
    let unread = "import x from 'not-installed';\nimport both from '../tests/both';\n";
    let read = "import both from '../tests/both';\n";
    let value = "export const pace = 1;\n";
    let library = "export { test } from '@playwright/test';\n";
    for (page, starts) in [(unread, &[][..]), (read, &["./serve"][..])] {
        let repo = Repo::new(&[
            ("package.json", manifest),
            ("app/page.tsx", page),
            (
                "playwright.config.ts",
                "import { pace } from './tests/e2e/pace';\nexport default { workers: pace };\n",
            ),
            ("vitest.config.ts", "export default {};\n"),
            ("tests/e2e/pace.ts", "export { pace } from './slow';\n"),
            ("tests/e2e/slow.ts", value),
            ("tests/e2e/open.e2e.ts", "import './pace';\n"),
            ("tests/both.ts", value),
            ("tests/warm.ts", value),
            ("src/fixture.ts", library),
            ("src/borrowed.ts", library),
            ("src/job.ts", "import './borrowed';\n"),
            ("src/part.tsx", value),
            ("src/part.test.tsx", "import './part';\n"),
            ("features/pace/criteria.json", "{}\n"),
            ("hard-eng.old.json", "{}\n"),
        ])?;
        let owed = |path: &str, text: &str| -> Result<Vec<String>, Box<dyn Error>> {
            repo.reset()?;
            repo.write(path, text)?;
            Ok(routes(&repo.owed_below("", "", starts)?))
        };
        let more = format!("{library}export const pace = 2;\n");
        for path in [
            "playwright.config.ts",
            "vitest.config.ts",
            "tests/e2e/pace.ts",
            "tests/e2e/slow.ts",
            "tests/e2e/open.e2e.ts",
            "src/fixture.ts",
            "features/pace/criteria.json",
            "hard-eng.old.json",
        ] {
            assert!(owed(path, &more)?.is_empty(), "{starts:?} {path}");
        }
        // The page, a job, or a user that nobody sees loads these. A test beside a part proves nothing.
        let plain = "export const pace = 2;\n";
        for (path, text) in [
            ("tests/both.ts", plain),
            ("src/borrowed.ts", &more),
            ("src/part.tsx", plain),
        ] {
            assert_eq!(owed(path, text)?, ["/"], "{starts:?} {path}");
        }
        // A script of the package that the server may start names this one.
        let warm = owed("tests/warm.ts", plain)?;
        assert_eq!(warm.is_empty(), starts.is_empty(), "{warm:?}");
        repo.reset()?;
        repo.remove("tests/e2e/slow.ts")?;
        repo.write("tests/e2e/pace.ts", "export const pace = 2;\n")?;
        assert!(routes(&repo.owed_below("", "", starts)?).is_empty());
    }
    Ok(())
}

#[test]
fn a_tested_part_whose_user_cannot_be_seen_owes_its_pages() -> Fine {
    let next = r#"{"name":"web","dependencies":{"next":"16.0.0"}}"#;
    let hero = Repo::new(&[
        ("package.json", next),
        (
            "app/page.tsx",
            "export default async function P({ name }) { return (await import(name)).default; }\n",
        ),
        ("src/parts/hero.tsx", "export default () => <b/>;\n"),
        ("src/parts/hero.test.tsx", "import './hero';\n"),
    ])?;
    let found = hero.after("", "src/parts/hero.tsx", "export default () => <i/>;\n")?;
    assert_eq!(found, ["/"]);
    let server = Repo::new(&[
        (
            "package.json",
            r#"{"name":"web","scripts":{"start":"node dist/server.js"}}"#,
        ),
        ("index.html", "<p>a</p>\n"),
        ("src/server.ts", "import './render';\n"),
        ("src/server.test.ts", "import './server';\n"),
        ("src/render.ts", "export const a = 1;\n"),
    ])?;
    server.write("src/render.ts", "export const a = 2;\n")?;
    let owed = server.owed_below("", "", &["node", "dist/server.js"])?;
    assert_eq!(routes(&owed), ["/"]);
    Ok(())
}

#[test]
fn a_computed_import_reaches_the_files_that_its_fixed_parts_name() -> Fine {
    let manifest = r#"{"name":"web","dependencies":{"next":"16.0.0","next-intl":"4.0.0"}}"#;
    for plugin in ["'./i18n/request.ts'", ""] {
        let config =
            format!("import p from 'next-intl/plugin';\nexport default p({plugin})({{}});\n");
        let repo = Repo::new(&[
            ("package.json", manifest),
            (
                "tsconfig.json",
                r#"{"compilerOptions":{"paths":{"@/*":["./src/*"]}}}"#,
            ),
            ("next.config.ts", &config),
            (
                "i18n/request.ts",
                "export default async (l) => (await import(`../messages/${l}.json`)).default;\n",
            ),
            ("messages/en.json", "{}\n"),
            ("app/page.tsx", PAGE),
            (
                "app/b/page.tsx",
                "export default (n) => import(`../../content/${n}.json`);\n",
            ),
            (
                "app/c/page.tsx",
                "export default (n) => import(`@/widgets/${n}`);\n",
            ),
            (
                "app/d/page.tsx",
                "export default (n) => require(`../../src/themes/${n}/look`);\n",
            ),
            ("content/a.json", "1\n"),
            ("src/widgets/w.tsx", PAGE),
            ("src/themes/dark/look.ts", "1;\n"),
            ("tests/a.test.ts", "1;\n"),
        ])?;
        for (path, pages) in [
            ("messages/en.json", vec!["/", "/b", "/c", "/d"]),
            ("content/a.json", vec!["/b"]),
            ("src/widgets/w.tsx", vec!["/c"]),
            ("src/themes/dark/look.ts", vec!["/d"]),
            ("content/a.txt", vec![]),
            ("src/themes/dark/other.ts", vec![]),
            ("other.json", vec![]),
            ("README.md", vec![]),
            ("tests/a.test.ts", vec![]),
        ] {
            assert_eq!(repo.after("", path, "2\n")?, pages, "{plugin} {path}");
        }
    }
    Ok(())
}

#[test]
fn a_plain_html_page_owes_each_file_that_it_names() -> Fine {
    let page = concat!(
        "<link rel=\"preload\" as=\"image\" imagesrcset=\"img/set.png 1x\">\n",
        "<div style=\"background-image:url(img/style.png)\"></div>\n",
        "<p style=\"background: url(&quot;img/quoted.png&quot;) no-repeat\"></p>\n",
        "<object data=\"img/object.svg\"></object>\n",
        "<svg><use href=\"img/use.svg#a\"></use><image xlink:href=\"img/image.png\"/></svg>\n",
        "<input type=\"image\" src=\"img/input.png\">\n",
        "<img srcset=\"img/one.png 1x, img/two.png 2x\">\n",
        "<video poster=\"img/poster.png\"></video>\n",
        "<div data-src=\"img/lazy.png\"></div>\n",
        "<a href=\"two.html\">two</a>\n",
        "<script>new Image().src = 'img/inline.png';</script>\n",
        "<script src=\"js/a.js\"></script>\n",
    );
    let script = "const a = { src: 'img/js.png' };\nfetch(\"data/a.json?v=1\");\n\
                  load('js/later.js');\n";
    let images = [
        "set", "style", "quoted", "use", "image", "input", "one", "two", "poster", "lazy",
        "inline", "js", "later",
    ];
    let mut paths: Vec<String> = images
        .iter()
        .map(|name| {
            let ending = if *name == "use" { "svg" } else { "png" };
            format!("img/{name}.{ending}")
        })
        .collect();
    paths.extend(["img/object.svg".to_owned(), "data/a.json".to_owned()]);
    let mut files = vec![
        ("index.html", page),
        ("two.html", "<p></p>\n"),
        ("sub/index.html", "<script src=\"../js/sub.js\"></script>\n"),
        ("js/a.js", script),
        ("js/later.js", "new Image().src = 'img/later.png';\n"),
        ("js/sub.js", "new Image().src = 'own.png';\n"),
        ("sub/own.png", "1"),
        ("img/unused.png", "1"),
    ];
    files.extend(paths.iter().map(|path| (path.as_str(), "1")));
    let repo = Repo::new(&files)?;
    for path in &paths {
        assert_eq!(repo.after("", path, "2")?, ["/"], "{path}");
    }
    assert_eq!(repo.after("", "sub/own.png", "2")?, ["/sub"]);
    assert_eq!(repo.after("", "two.html", "<b></b>\n")?, ["/two.html"]);
    assert!(repo.after("", "img/unused.png", "2")?.is_empty());
    Ok(())
}

#[test]
fn content_in_a_folder_that_the_settings_name_owes_the_pages_that_read_content() -> Fine {
    let repo = Repo::new(&[
        ("web/package.json", r#"{"dependencies":{"astro":"5.0.0"}}"#),
        (
            "web/src/content.config.ts",
            "import { glob } from 'astro/loaders';\nexport const collections = \
             { blog: glob({ base: './posts' }), docs: glob({ base: '../notes' }) };\n",
        ),
        (
            "web/src/pages/index.astro",
            "---\nimport { getCollection } from 'astro:content';\n---\n<p></p>\n",
        ),
        ("web/src/pages/plain.astro", "<p></p>\n"),
        ("web/posts/a.md", "one\n"),
        ("notes/b.md", "one\n"),
    ])?;
    assert_eq!(repo.after("web", "web/posts/a.md", "two\n")?, ["/"]);
    assert_eq!(repo.after("web", "notes/b.md", "two\n")?, ["/"]);
    assert!(repo.after("web", "web/drafts/c.md", "two\n")?.is_empty());
    Ok(())
}

#[test]
fn an_unread_import_does_not_ask_about_another_app_or_a_settings_file() -> Fine {
    let repo = Repo::new(&[
        ("package.json", r#"{"name":"root"}"#),
        ("pnpm-workspace.yaml", "packages: ['apps/*']\n"),
        ("apps/web/package.json", NEXT),
        ("apps/web/app/page.tsx", "import x from 'not-installed';\n"),
        ("apps/admin/package.json", r#"{"name":"admin"}"#),
        ("apps/admin/a.ts", "1;\n"),
        ("apps/web/lib/package.json", r#"{"type":"module"}"#),
        ("apps/web/lib/a.ts", "1;\n"),
    ])?;
    assert!(
        repo.after("apps/web", "apps/admin/a.ts", "2;\n")?
            .is_empty()
    );
    assert_eq!(repo.after("apps/web", "apps/web/lib/a.ts", "2;\n")?, ["/"]);
    let plain = Repo::new(&[
        ("index.html", "<script src=\"a.js\"></script>\n"),
        ("a.js", "const about = 'Read package.json first.';\n"),
        ("package.json", r#"{"devDependencies":{},"scripts":{}}"#),
    ])?;
    assert!(
        plain
            .after(
                "",
                "package.json",
                r#"{"devDependencies":{},"scripts":{"a":"b"}}"#
            )?
            .is_empty()
    );
    Ok(())
}

#[test]
fn a_part_that_the_framework_loads_owes_its_pages_though_another_file_takes_from_it() -> Fine {
    let repo = Repo::new(&[
        ("package.json", NEXT),
        (
            "app/layout.tsx",
            "import '../styles/app.scss';\nexport const font = 1;\n",
        ),
        (
            "components/title.tsx",
            "import { font } from '../app/layout';\n",
        ),
        ("app/page.tsx", "import '../components/title';\n"),
        ("app/about/page.tsx", "import './about.scss';\n"),
        ("app/about/about.scss", "@import '../../styles/tokens';\n"),
        ("styles/app.scss", "@use 'tokens';\n"),
        ("styles/_tokens.scss", "$a: 1;\n"),
        ("middleware.ts", "export const config = 1;\n"),
        ("middleware.test.ts", "import './middleware';\n"),
        (
            "next.config.ts",
            "import plugin from './build/plugin';\nexport default {};\n",
        ),
        ("build/plugin.ts", "export default 1;\n"),
        ("lint/no-thing.js", "export default 1;\n"),
        ("eslint.config.js", "import rule from './lint/no-thing';\n"),
    ])?;
    let both = &["/", "/about"][..];
    for (path, owed) in [
        ("app/layout.tsx", both),
        ("components/title.tsx", &["/"]),
        ("styles/_tokens.scss", both),
        ("app/about/about.scss", &["/about"]),
        ("middleware.ts", both),
        ("build/plugin.ts", both),
        ("lint/no-thing.js", &[]),
    ] {
        assert_eq!(repo.after("", path, "// other\n")?, owed, "{path}");
    }
    Ok(())
}

#[test]
fn a_tool_that_imports_by_itself_makes_every_source_file_owe_each_page() -> Fine {
    for tool in ["unplugin-auto-import", "unplugin-vue-components"] {
        let manifest = format!(r#"{{"devDependencies":{{"vite":"7.0.0","{tool}":"1.0.0"}}}}"#);
        let repo = Repo::new(&[
            ("package.json", &manifest),
            (
                "index.html",
                "<script type=module src=/src/main.ts></script>\n",
            ),
            ("src/main.ts", "import App from './App.vue';\n"),
            ("src/App.vue", "<template><Card /></template>\n"),
            ("src/components/Card.vue", "<template><p /></template>\n"),
            (
                "src/components/Card.test.ts",
                "import Card from './Card.vue';\n",
            ),
        ])?;
        assert_eq!(
            repo.after(
                "",
                "src/components/Card.vue",
                "<template><b /></template>\n"
            )?,
            ["/"],
            "{tool}"
        );
        assert!(repo.after("", "README.md", "words\n")?.is_empty(), "{tool}");
    }
    Ok(())
}

/// The project folder can lie below the top of the repository, and its workspaces in any folder between.
#[test]
fn a_change_outside_the_project_folder_owes_the_pages_that_use_it() -> Fine {
    let repo = Repo::new(&[
        (
            "shop/package.json",
            r#"{"workspaces":["apps/*","packages/*"]}"#,
        ),
        (
            "shop/apps/web/package.json",
            r#"{"dependencies":{"next":"16.0.0","@t/ui":"1.0.0"}}"#,
        ),
        ("shop/apps/web/app/page.tsx", "import '@t/ui';\n"),
        (
            "shop/apps/web/app/about/page.tsx",
            "import '../../../../../shared/width';\n",
        ),
        (
            "shop/packages/ui/package.json",
            r#"{"name":"@t/ui","main":"index.ts"}"#,
        ),
        (
            "shop/packages/ui/index.ts",
            "import '../../../shared/deep';\n",
        ),
        ("shared/width.ts", "export default 100;\n"),
        ("shared/deep.ts", "export default 100;\n"),
        ("other/alone.ts", "export default 100;\n"),
    ])?;
    for (path, expected) in [
        ("shop/packages/ui/index.ts", &["/"][..]),
        ("shared/width.ts", &["/about"]),
        ("shared/deep.ts", &["/"]),
        ("other/alone.ts", &[]),
    ] {
        repo.reset()?;
        repo.write(path, "export default 3000;\n")?;
        for (folder, app) in [
            ("", "shop/apps/web"),
            ("shop", "apps/web"),
            ("shop/apps/web", ""),
            ("shop/apps/web", "."),
        ] {
            let found = repo.owed_below(folder, app, &[])?;
            assert_eq!(routes(&found), expected, "{path} from {folder:?}");
        }
    }
    Ok(())
}

#[test]
fn a_change_of_what_builds_or_starts_the_app_owes_each_page() -> Fine {
    let manifest = |dev: &str, lint: &str| {
        format!(
            r#"{{"scripts":{{"dev":"bun run serve","preserve":"bun ./tools/make.ts","serve":"{dev}","lint":"{lint}"}}}}"#
        )
    };
    let first = manifest("PORT=1 bun server.ts 100", "a");
    let repo = Repo::new(&[
        ("package.json", &first),
        ("index.html", "<p>a</p>\n"),
        ("b.html", "<p>b</p>\n"),
        ("server.ts", "import './banner';\n"),
        ("banner.ts", "export default 100;\n"),
        ("tools/make.ts", "export default 1;\n"),
        ("other.ts", "export default 1;\n"),
    ])?;
    let both = &["/", "/b.html"][..];
    let (wider, linted) = (
        manifest("PORT=1 bun server.ts 3000", "a"),
        manifest("PORT=1 bun server.ts 100", "b"),
    );
    for (path, text, starts, expected) in [
        ("server.ts", "// other\n", &["server.ts"][..], both),
        ("server.ts", "// other\n", &["server"], both),
        ("banner.ts", "// other\n", &["server.ts"], both),
        ("server.ts", "// other\n", &["dev"], both),
        ("banner.ts", "// other\n", &["dev"], both),
        ("tools/make.ts", "// other\n", &["dev"], both),
        ("package.json", &wider, &["dev"], both),
        ("package.json", &wider, &["server.ts"], &[]),
        ("package.json", &linted, &["dev"], &[]),
        ("other.ts", "// other\n", &["dev"], &[]),
        ("server.ts", "// other\n", &[], &[]),
    ] {
        repo.reset()?;
        repo.write(path, text)?;
        let found = repo.owed_below("", "", starts)?;
        assert_eq!(routes(&found), expected, "{path} with {starts:?}");
    }
    repo.reset()?;
    repo.remove("banner.ts")?;
    assert_eq!(routes(&repo.owed_below("", "", &["dev"])?), both);
    Ok(())
}

#[test]
fn a_changed_address_that_gives_data_is_told_and_owes_no_page() -> Fine {
    for (path, dependency) in [
        ("app/list/route.ts", "next"),
        ("src/pages/api/list.ts", "next"),
        ("src/routes/list/+server.ts", "@sveltejs/kit"),
    ] {
        let manifest = format!(r#"{{"dependencies":{{"{dependency}":"1.0.0"}}}}"#);
        let page = if dependency == "next" {
            "app/page.tsx"
        } else {
            "src/routes/+page.svelte"
        };
        let repo = Repo::new(&[
            ("package.json", &manifest),
            (page, "<p>a</p>\n"),
            (path, "export const GET = 1;\n"),
        ])?;
        repo.write(path, "export const GET = 2;\n")?;
        let found = repo.owed("")?;
        assert!(found.pages.is_empty(), "{path}: {found:?}");
        assert_eq!(found.not_judged.len(), 1, "{path}");
        assert!(found.not_judged[0].starts_with(path), "{found:?}");
    }
    Ok(())
}

/// Each row holds a way to load a file whose loss would leave a page out with no word.
#[test]
fn each_rare_way_to_load_a_file_owes_its_page() -> Fine {
    let next = r#"{"workspaces":["packages/*"],"dependencies":{"next":"16.0.0","@t/a":"1.0.0","@t/c":"1.0.0"}}"#;
    let repo = Repo::new(&[
        ("package.json", next),
        ("pages/_app.tsx", "export default 1;\n"),
        ("pages/_document.tsx", "export default 1;\n"),
        ("pages/index.tsx", "import '@t/a';\n"),
        ("pages/api/list.ts", "export default 1;\n"),
        (
            "pages/note.mdx",
            "import Card from '../parts/card';\n\n<Card />\n",
        ),
        ("pages/deep.tsx", "import '@t/c/parts/one';\n"),
        ("parts/card.tsx", "export default 1;\n"),
        (
            "packages/a/package.json",
            r#"{"name":"@t/a","dependencies":{"@t/b":"1.0.0"},"exports":{".":{"import":"./in.ts","default":"./out.ts"}}}"#,
        ),
        ("packages/a/in.ts", "import '@t/b';\n"),
        ("packages/a/out.ts", "export default 1;\n"),
        ("packages/a/tsconfig.json", "{}\n"),
        (
            "packages/b/package.json",
            r#"{"name":"@t/b","main":"b.ts"}"#,
        ),
        ("packages/b/b.ts", "export default 1;\n"),
        (
            "packages/c/package.json",
            r#"{"name":"@t/c","exports":{"./*":"./src/*.ts"}}"#,
        ),
        ("packages/c/src/parts/one.ts", "export default 1;\n"),
    ])?;
    let all = &["/", "/deep", "/note"][..];
    for (path, text, expected) in [
        ("pages/_app.tsx", "// other\n", all),
        ("pages/_document.tsx", "// other\n", all),
        ("parts/card.tsx", "// other\n", &["/note"]),
        ("packages/a/in.ts", "// other\n", &["/"]),
        ("packages/a/out.ts", "// other\n", &["/"]),
        ("packages/b/b.ts", "// other\n", &["/"]),
        ("packages/c/src/parts/one.ts", "// other\n", &["/deep"]),
        ("packages/a/tsconfig.json", "{\"extends\":\"x\"}\n", &["/"]),
        ("tsconfig.json", "{ not to be read", all),
    ] {
        let found = repo.after("", path, text)?;
        for route in expected {
            assert!(
                found.iter().any(|one| one == route),
                "{path}: {route} is not in {found:?}"
            );
        }
    }
    let every: Vec<String> = repo.owed("")?.every.into_iter().collect();
    assert_eq!(every, all);
    let repo = Repo::new(&[
        ("package.json", r#"{"dependencies":{"astro":"5.0.0"}}"#),
        ("src/pages/index.astro", "<p>a</p>\n"),
        (
            "src/pages/note.md",
            "---\nlayout: ../layouts/Note.astro\n---\n![a](../pictures/one.png)\n",
        ),
        ("src/layouts/Note.astro", "<slot />\n"),
        ("src/pictures/one.png", "one"),
    ])?;
    for path in ["src/layouts/Note.astro", "src/pictures/one.png"] {
        assert_eq!(repo.after("", path, "other\n")?, ["/note"], "{path}");
    }
    let repo = Repo::new(&[
        ("a.html", "<object data=film.svg></object>\n"),
        (
            "b.html",
            "<script type=importmap>{\"imports\":{\"x\":\"./maps/x.js\"}}</script>\n",
        ),
        (
            "c.html",
            "<div title=\"<script src=late.js></script>\"></div>\n",
        ),
        ("film.svg", "<svg/>\n"),
        ("maps/x.js", "1;\n"),
        ("late.js", "1;\n"),
    ])?;
    for (path, route) in [
        ("film.svg", "/a.html"),
        ("maps/x.js", "/b.html"),
        ("late.js", "/c.html"),
    ] {
        let found = repo.after("", path, "2;\n")?;
        assert!(found.iter().any(|one| one == route), "{path}: {found:?}");
    }
    Ok(())
}

/// #1414: an update branch can give many files the form of a new formatter.
fn owed_since(repo: &Repo, base: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let owed = owed(repo.folder.path(), base, "", &[])?;
    Ok(routes(&owed))
}

#[test]
fn a_script_that_only_gets_another_form_owes_no_picture() -> Fine {
    let before = "import { a } from './a';\n\
        type Kind =\n  | 'one'\n  | 'two';\n\
        const pair = (k: Kind) => [a, k]\n\
        // a note\n\
        export default function Page() {\n  return <main title='x'>\n    some words <b>{pair('one')}</b>\n  </main>;\n}\n";
    let repo = Repo::new(&[
        ("package.json", NEXT),
        ("app/a.ts", "export const a = 1;\n"),
        ("app/page.tsx", before),
    ])?;
    let formed = "import { a } from \"./a\";\n\
        type Kind = 'one' | 'two';\n\
        const pair = (k: Kind) => [\n  a,\n  k,\n];\n\
        export default function Page() {\n  return (\n    <main title=\"x\">\n      some words{\" \"}\n      <b>{pair(\"one\")}</b>\n    </main>\n  );\n}\n"
        .replace("words{\" \"}\n      <b>", "words <b>");
    let now = |text: &str| repo.after("", "app/page.tsx", text);
    assert!(now(&formed)?.is_empty());
    for (old, new) in [
        ("words", "word"),
        ("words <b>", "words<b>"),
        ("words <b>", "words\n<b>"),
        ("title=\"x\"", "title=\"y\""),
        ("[\n  a,", "[\n  , a,"),
        ("return (\n    <main", "return\n    (<main"),
        ("export default", "// b note\nexport default"),
        ("export default", "/* @jsx h */ export default"),
        ("import { a }", "/* webpackIgnore: true */ import { a }"),
        ("  k,\n", "  `k`,\n"),
    ] {
        let text = formed.replace(old, new);
        let owed = if new.starts_with("// b note") {
            &[][..]
        } else {
            &["/"]
        };
        assert_ne!(text, formed, "{new}");
        assert_eq!(now(&text)?, owed, "{new}");
    }
    for (was, old, new, owed) in [
        ("`k  ${k}`", "k  $", "k $", &["/"][..]),
        ("(k?.b).c", "(k?.b)", "k?.b", &["/"]),
        ("(k?.b)()", "(k?.b)", "k?.b", &["/"]),
        ("(k?.b)![0]", "(k?.b)", "k?.b", &["/"]),
        ("(k.b).c", "(k.b)", "k.b", &[]),
        ("(k?.b)", "(k?.b)", "k?.b", &[]),
        ("[/* c */, k]", "/* c */, k", "k", &["/"]),
        ("[k, , a]", "k, , a", "k, a", &["/"]),
        ("[k, /* c */]", "k, /* c */", "k", &[]),
        ("<a>\n\u{a0}b</a>", "\u{a0}", "", &["/"]),
        ("<a>b\u{a0}\n</a>", "\u{a0}", "", &["/"]),
        ("<a>\n\tb \n</a>", "\n\tb \n", "b", &[]),
        (
            "a /* turbopackIgnore: true */",
            " /* turbopackIgnore: true */",
            "",
            &["/"],
        ),
    ] {
        repo.reset()?;
        let text = formed.replace("  k,\n", &format!("  {was},\n"));
        repo.write("app/page.tsx", &text)?;
        repo.git(&["commit", "--quiet", "--all", "--message", "another base"])?;
        let base = repo.git(&["rev-parse", "HEAD"])?.trim().to_owned();
        let changed = text.replace(old, new);
        assert_ne!(changed, text, "{was}");
        repo.write("app/page.tsx", &changed)?;
        let found = owed_since(&repo, &base)?;
        assert_eq!(found, owed, "{was}");
    }
    Ok(())
}

#[test]
fn a_server_that_starts_through_more_steps_owes_each_page_and_a_followed_one_does_not() -> Fine {
    let scripts = r#"{"main":"server.ts","scripts":{"dev":"bun run --parallel \"dev:*\"","dev:web":"bun server.ts","shell":"sh start.sh","one":"concurrently \"bun:dev:web\"","build":"bun build src/api.ts --outdir dist","start":"bun dist/api.js","all":"make web"}}"#;
    let repo = Repo::new(&[
        ("package.json", scripts),
        ("index.html", "<p>a</p>\n"),
        ("about.html", "<p>b</p>\n"),
        ("start.sh", "#!/bin/sh\nexec bun server.ts\n"),
        ("server.ts", "import './hook';\nBun.serve({});\n"),
        ("hook.ts", "export {};\n"),
        ("src/api.ts", "Bun.serve({});\n"),
        ("src/api.test.ts", "1;\n"),
        ("Makefile", "web:\n\tbun src/api.ts\n"),
        ("tools/seed.ts", "1;\n"),
    ])?;
    let owed = |starts: &[&str], path: &str| -> Result<Vec<String>, Box<dyn Error>> {
        repo.reset()?;
        repo.write(path, "export const two = 2;\n")?;
        Ok(routes(&repo.owed_below("", "", starts)?))
    };
    let both = ["/", "/about.html"];
    let none = Vec::<String>::new();
    let followed: [&[&str]; 8] = [
        &["bun", "server.ts"],
        &["sh", "start.sh"],
        &["./start.sh"],
        &["bun", "run", "dev"],
        &["bun", "run", "shell"],
        &["npm", "run", "one"],
        &["bun", "."],
        &["bun", "--preload=./hook.ts", "server.ts"],
    ];
    for starts in followed {
        assert_eq!(owed(starts, "server.ts")?, both, "{starts:?}");
        assert_eq!(owed(starts, "hook.ts")?, both, "{starts:?}");
        assert_eq!(owed(starts, "tools/seed.ts")?, none, "{starts:?}");
    }
    let unfollowed: [&[&str]; 5] = [
        &["bun", "run", "build", "bun", "run", "start"],
        &["bun", "run", "all"],
        &["npm", "--prefix", "src", "run", "dev"],
        &["bun", "run", "gone"],
        &["./serve"],
    ];
    for starts in unfollowed {
        assert_eq!(owed(starts, "src/api.ts")?, both, "{starts:?}");
        assert_eq!(owed(starts, "about.html")?, ["/about.html"], "{starts:?}");
        for path in [
            "src/api.test.ts",
            "README.md",
            ".github/workflows/a.yml",
            ".he/hard-eng.lock",
            ".agents/hooks.json",
            ".claude/settings.json",
            ".codex/hooks.json",
            ".gitlab-ci.yml",
            "hard-eng.old.json",
        ] {
            assert_eq!(owed(starts, path)?, none, "{starts:?} {path}");
        }
        // Deeper in the app such a folder can hold a page.
        assert_eq!(owed(starts, "src/.codex/view.tsx")?, both, "{starts:?}");
    }
    assert_eq!(owed(&["bunx", "serve", "."], "tools/seed.ts")?, none);
    Ok(())
}

/// F36 and F37 of the runs on real projects: recorded pages of the tests and a bare `&` in a text asked for pages that no change touched.
#[test]
fn a_recorded_page_of_the_tests_is_no_page_and_a_bare_and_in_a_text_hides_no_import() -> Fine {
    let vite = Repo::new(&[
        (
            "package.json",
            r#"{"dependencies":{"react":"19.0.0"},"devDependencies":{"vite":"7.0.0"}}"#,
        ),
        (
            "index.html",
            "<script type=\"module\" src=\"/src/main.tsx\"></script>\n",
        ),
        ("src/main.tsx", PAGE),
        ("tests/helper/pages/a.html", "<p>a</p>\n"),
        ("src/__fixtures__/b.html", "<p>b</p>\n"),
        ("latest/tests.html", "<p>c</p>\n"),
    ])?;
    let more = r#"{"dependencies":{"react":"19.0.1"},"devDependencies":{"vite":"7.0.0"}}"#;
    let pages = ["/", "/latest/tests.html"];
    assert_eq!(vite.after("", "package.json", more)?, pages);
    let recorded = vite.after("", "tests/helper/pages/a.html", "<p>b</p>\n")?;
    assert_eq!(recorded, Vec::<String>::new());

    let part = |text: &str| {
        format!(
            "import {{ a }} from './a';\nexport const Part = () => <h1 title=\"b&c=1\">{text}{{a}}</h1>;\n"
        )
    };
    let next = Repo::new(&[
        ("package.json", NEXT),
        ("app/page.tsx", PAGE),
        (
            "app/work/page.tsx",
            "import { Part } from '../../src/part';\nexport default Part;\n",
        ),
        ("src/part.tsx", &part("Targets & Progress")),
        ("src/a.ts", "export const a = 1;\n"),
    ])?;
    let other = "export default function Page() { return <main>two</main>; }\n";
    assert_eq!(next.after("", "app/page.tsx", other)?, ["/"]);
    assert_eq!(
        next.after("", "src/a.ts", "export const a = 2;\n")?,
        ["/work"]
    );
    // What cannot be read counts for each change.
    next.reset()?;
    next.write("src/part.tsx", "export const = <h1>;\n")?;
    next.git(&["commit", "--quiet", "--all", "--message", "part"])?;
    next.write("src/unused.ts", "export const b = 2;\n")?;
    let base = next.git(&["rev-parse", "HEAD"])?;
    let found = owed(next.folder.path(), base.trim(), "", &[])?;
    assert_eq!(routes(&found), ["/work"]);
    Ok(())
}
