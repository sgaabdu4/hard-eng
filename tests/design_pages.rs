mod scratch;
mod screens;
mod ws;

use hard_eng::record::Outcome;
use screens::{Fine, based, check, put};
use serde_json::{Value, json};
use std::fs;

const UI: &str = "packages/shared/src/ui";
const APP: &str = "packages/app-one/src/app";
const FRAME: &str = "export function PageFrame() {\n  return <main />;\n}\n";
const DRAWN: &str = "export default function Page() {\n  return <div>bill</div>;\n}\n";
const FRAMED: &str = "import { PageFrame } from \"../../../../shared/src/ui/templates/page-frame\";\nexport default function Page() {\n  return (\n    <PageFrame>\n      <div>bill</div>\n    </PageFrame>\n  );\n}\n";

fn folders() -> Value {
    json!({
        "pages": [APP, "packages/shared/web/src/routes", "packages/shared/docs/src/pages"],
        "library": [UI],
    })
}

fn base_files() -> Vec<(&'static str, &'static str)> {
    vec![
        ("packages/app-one/next.config.mjs", "export default {};\n"),
        ("packages/shared/src/ui/templates/page-frame.tsx", FRAME),
        ("packages/app-one/src/app/old/page.tsx", DRAWN),
        ("packages/app-one/src/app/moving/page.tsx", DRAWN),
    ]
}

fn page(route: &str) -> String {
    format!("{APP}/{route}/page.tsx")
}

#[test]
fn a_new_page_that_uses_no_template_blocks_and_an_old_one_is_counted() -> Fine {
    let repo = based("design-page-new", &folders(), &base_files())?;
    let billing = "export default function Billing() {\n  return (\n    <section>\n      <h1>Invoices</h1>\n      <p>Each invoice of the month.</p>\n    </section>\n  );\n}\n";
    put(&repo, &page("billing"), billing)?;
    repo.append(&page("old"), "export const seen = true;\n")?;
    fs::create_dir_all(repo.root.join(APP).join("moved"))?;
    fs::rename(
        repo.root.join(page("moving")),
        repo.root.join(page("moved")),
    )?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [format!("{} page-template", page("billing"))],
        "{}",
        ran.said
    );
    assert!(matches!(ran.design, Some(Outcome::Failure)), "{}", ran.said);
    let told = ran.told();
    assert!(
        told.contains("Use PageFrame (packages/shared/src/ui/templates/page-frame.tsx)"),
        "{}",
        ran.said
    );
    assert!(told.contains("2 old pages"), "{}", ran.said);

    repo.edit(&page("billing"), |_| FRAMED.to_owned())?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    assert!(matches!(ran.design, Some(Outcome::Success)), "{}", ran.said);
    Ok(())
}

#[test]
fn a_template_counts_through_a_layout_a_local_part_and_the_index_of_a_package() -> Fine {
    let repo = based("design-page-through", &folders(), &base_files())?;
    let index = "export * from \"./ui/templates/page-frame\";\n";
    repo.append("packages/shared/src/index.ts", index)?;
    put(&repo, &page("layout"), DRAWN)?;
    put(
        &repo,
        &format!("{APP}/layout/layout.tsx"),
        "import { PageFrame } from \"../../../../shared/src/ui/templates/page-frame\";\nexport default function Layout({ children }) {\n  return <PageFrame>{children}</PageFrame>;\n}\n",
    )?;
    put(
        &repo,
        &page("local"),
        "import { View } from \"./view\";\nexport default function Page() {\n  return <View />;\n}\n",
    )?;
    put(
        &repo,
        &format!("{APP}/local/view.tsx"),
        "import { PageFrame } from \"@fixture/shared\";\nexport function View() {\n  return (\n    <PageFrame>\n      <div />\n    </PageFrame>\n  );\n}\n",
    )?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    Ok(())
}

#[test]
fn a_page_that_cannot_be_followed_is_named_as_not_judged_and_does_not_block() -> Fine {
    let repo = based("design-page-unread", &folders(), &base_files())?;
    put(
        &repo,
        &page("alias"),
        "import { Card } from \"@nowhere/card\";\nexport default function Page() {\n  return (\n    <div>\n      <Card />\n    </div>\n  );\n}\n",
    )?;
    put(
        &repo,
        &page("computed"),
        "export default async function Page({ name }) {\n  const view = await import(`./${name}`);\n  return <div>{view.text}</div>;\n}\n",
    )?;
    put(
        &repo,
        &page("outside"),
        "import { SignIn } from \"react\";\nexport default function Page() {\n  return <SignIn />;\n}\n",
    )?;
    put(
        &repo,
        &page("away"),
        "import { redirect } from \"next/navigation\";\nexport default function Page() {\n  redirect(\"/\");\n}\n",
    )?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    let told = ran.told();
    for (route, why) in [
        ("alias", "@nowhere/card"),
        ("computed", "computed"),
        ("outside", "outside the project"),
    ] {
        assert!(
            told.lines()
                .any(|line| line.contains(&page(route)) && line.contains(why)),
            "{route}: {}",
            ran.said
        );
    }
    assert!(!told.contains(&page("away")), "{}", ran.said);
    Ok(())
}

#[test]
fn a_svelte_and_an_astro_page_use_a_template_of_their_own_kind() -> Fine {
    let mut files = base_files();
    files.extend([
        (
            "packages/shared/web/svelte.config.js",
            "export default {};\n",
        ),
        (
            "packages/shared/docs/astro.config.mjs",
            "export default {};\n",
        ),
        (
            "packages/shared/src/ui/templates/Shell.svelte",
            "<main><slot /></main>\n",
        ),
        (
            "packages/shared/src/ui/templates/Doc.astro",
            "<main><slot /></main>\n",
        ),
    ]);
    let repo = based("design-page-svelte", &folders(), &files)?;
    let svelte = "packages/shared/web/src/routes/about/+page.svelte";
    let astro = "packages/shared/docs/src/pages/about.astro";
    put(&repo, svelte, "<h1>About</h1>\n")?;
    put(
        &repo,
        astro,
        "---\nconst title: string = \"About\";\n---\n<h1>{title}</h1>\n",
    )?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [
            format!("{astro} page-template"),
            format!("{svelte} page-template")
        ],
        "{}",
        ran.said
    );
    let told = ran.told();
    assert!(
        told.contains("Use Shell (") && told.contains("Use Doc ("),
        "{}",
        ran.said
    );

    put(
        &repo,
        "packages/shared/web/src/routes/+layout.svelte",
        "<script lang=\"ts\">\n  import Shell from \"../../../src/ui/templates/Shell.svelte\";\n  let { children } = $props();\n</script>\n<Shell>{@render children()}</Shell>\n",
    )?;
    put(
        &repo,
        astro,
        "---\nimport Doc from \"../../../src/ui/templates/Doc.astro\";\n---\n<Doc>\n  <h1>About</h1>\n</Doc>\n",
    )?;
    let ran = check(&repo)?;
    assert_eq!(ran.found(), Vec::<String>::new(), "{}", ran.said);
    Ok(())
}

#[test]
fn only_the_file_that_next_takes_as_a_page_is_judged_as_one() -> Fine {
    let mut files = base_files();
    files.push((
        "packages/shared/web/next.config.ts",
        "const pageExtensions = [\"page.tsx\"];\nexport default { pageExtensions };\n",
    ));
    files.push(("packages/shared/docs/next.config.ts", "import { all } from \"./all\";\n// pageExtensions: [\"jsx\"]\nexport default { pageExtensions: [...all, \"mdx\"] };\n"));
    let places = json!({
        "pages": [APP, "packages/shared/web/app", "packages/shared/docs/app"],
        "library": [UI],
    });
    let repo = based("design-page-beside", &places, &files)?;
    let framed = FRAMED.replace("<div>bill</div>", "<Client />");
    let framed = format!("import {{ Client }} from \"./page.client\";\n{framed}");
    put(&repo, &page("bill"), &framed)?;
    let client = "\"use client\";\nexport function Client() {\n  return <div>bill</div>;\n}\n";
    put(&repo, &format!("{APP}/bill/page.client.tsx"), client)?;
    put(&repo, "packages/shared/web/app/one/page.tsx", DRAWN)?;
    put(&repo, "packages/shared/web/app/two/page.page.tsx", DRAWN)?;
    put(&repo, "packages/shared/docs/app/three/page.tsx", DRAWN)?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        ["packages/shared/web/app/two/page.page.tsx page-template"],
        "{}",
        ran.said
    );
    let told = ran.told();
    assert!(told.contains("pageExtensions"), "{}", ran.said);
    Ok(())
}

#[test]
fn a_template_that_is_only_imported_or_has_another_name_in_its_file() -> Fine {
    let mut files = base_files();
    files.push((
        "packages/shared/src/ui/templates/frame-again.tsx",
        "import { PageFrame } from \"./page-frame\";\nexport { PageFrame as Shell };\n",
    ));
    let repo = based("design-page-names", &folders(), &files)?;
    let unused = format!(
        "import {{ PageFrame }} from \"../../../../shared/src/ui/templates/page-frame\";\n{DRAWN}"
    );
    put(&repo, &page("unused"), &unused)?;
    let renamed = FRAMED
        .replace("templates/page-frame", "templates/frame-again")
        .replace("{ PageFrame }", "{ Shell as Outer }")
        .replace("PageFrame>", "Outer>");
    put(&repo, &page("renamed"), &renamed)?;
    let ran = check(&repo)?;
    assert_eq!(
        ran.found(),
        [format!("{} page-template", page("unused"))],
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_file_of_the_pages_folder_that_shows_no_page_of_its_own_needs_no_template() -> Fine {
    let mut files = base_files();
    files.push((
        "packages/shared/web/next.config.mjs",
        "export default {};\n",
    ));
    let places = json!({ "pages": ["packages/shared/web/pages"], "library": [UI] });
    let repo = based("design-page-router", &places, &files)?;
    let at = |name: &str| format!("packages/shared/web/pages/{name}.tsx");
    for name in [
        "_app",
        "_document",
        "_error",
        "404",
        "500",
        "api/one",
        "about",
    ] {
        put(&repo, &at(name), DRAWN)?;
    }
    let ran = check(&repo)?;
    let about = format!("{} page-template", at("about"));
    assert_eq!(ran.found(), [about], "{}", ran.said);
    Ok(())
}

#[test]
fn a_page_drawn_with_its_own_styled_parts_blocks_and_a_markdown_page_is_named() -> Fine {
    let config = "export default { pageExtensions: [\"ts\", \"tsx\", \"mdx\"] };\n";
    let mut files = base_files();
    files[0] = ("packages/app-one/next.config.mjs", config);
    let repo = based("design-page-styled", &folders(), &files)?;
    // The name of an installed package stands for that of the styling package.
    let styled = "import styled from \"@types/bun\";\nconst Wrap = styled.main`padding: 9px;`;\nconst Title = styled(Wrap)`color: red;`;\nexport default function Page() {\n  return (\n    <Wrap>\n      <Title>bill</Title>\n    </Wrap>\n  );\n}\n";
    put(&repo, &page("billing"), styled)?;
    put(&repo, &format!("{APP}/terms/page.mdx"), "# Terms\n")?;
    let ran = check(&repo)?;
    let wanted = [format!("{} page-template", page("billing"))];
    assert_eq!(ran.found(), wanted, "{}", ran.said);
    let named = ran.told();
    let named = named.lines().find(|line| line.contains("not judged"));
    let is_named = named.is_some_and(|line| line.contains("terms/page.mdx"));
    assert!(is_named, "{}", ran.said);
    Ok(())
}
