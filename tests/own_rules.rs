mod docs;
mod scratch;
mod style;
mod ui_rule_cases;
mod ws;

use hard_eng::record::Outcome;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

struct Ran {
    passed: bool,
    said: String,
    result: Option<Outcome>,
}

impl Ran {
    /// The place and the rule of each finding, which also has words, and each other line of the job.
    fn own(&self) -> Vec<String> {
        let shown = |line: &str| {
            let Some(finding) = line.strip_suffix(" (own-rules)") else {
                return line.starts_with("own-rules: ").then(|| line.to_owned());
            };
            let (place, _) = finding.split_once(": ")?;
            Some(format!("{place} (own-rules)"))
        };
        self.said.lines().filter_map(shown).collect()
    }
}

fn put(repo: &Repo, path: &str, body: impl AsRef<[u8]>) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, body)?;
    Ok(())
}

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn old_line(count: usize) -> String {
    let findings = if count == 1 { "finding" } else { "findings" };
    format!("own-rules: {count} old {findings} on lines that this change does not touch")
}

fn check(repo: &Repo) -> Result<Ran, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    Ok(Ran {
        passed: out.status.success(),
        said: text(&out.stdout) + &text(&out.stderr),
        result: repo
            .records(&["own-rules"])?
            .remove("own-rules")
            .map(|record| record.result),
    })
}

struct Planted {
    path: &'static str,
    bad: &'static str,
    good: &'static str,
    finding: &'static str,
}

const PLANTED: [Planted; 5] = [
    Planted {
        path: "packages/shared/src/flags.ts",
        bad: "export const size = 8;\nexport const seen = new Array(size).fill(false);\n",
        good: "export const size = 8;\nexport const seen = new Uint8Array(size);\n",
        finding: "packages/shared/src/flags.ts:2 hot-path-bool-array (own-rules)",
    },
    Planted {
        path: "tools/match.py",
        bad: "import re\n\ndef valid(texts):\n    return [re.match(\"a+\", text) for text in texts]\n",
        good: "import re\n\nWORD = re.compile(\"a+\")\n\ndef valid(text):\n    return WORD.match(text)\n",
        finding: "tools/match.py:4 hot-path-regex-in-function (own-rules)",
    },
    Planted {
        path: "app/lib/match.dart",
        bad: "bool valid(List<String> texts) {\n  return texts.any((text) => RegExp('a+').hasMatch(text));\n}\n",
        good: "final word = RegExp('a+');\nbool valid(String text) {\n  return word.hasMatch(text);\n}\n",
        finding: "app/lib/match.dart:2 hot-path-regex-in-function (own-rules)",
    },
    Planted {
        path: "web/card.css",
        bad: ".card {\n  transition: all 1s;\n}\n",
        good: ".card {\n  transition: height 1s;\n}\n",
        finding: "web/card.css:2 ui-transition-all (own-rules)",
    },
    Planted {
        path: ".github/workflows/cache.yml",
        bad: "jobs:\n  suite:\n    runs-on: self-hosted\n    steps:\n      - uses: actions/cache@v4\n        with:\n          path: ~/.cache/ms-playwright\n",
        good: "jobs:\n  suite:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/cache@v4\n        with:\n          path: ~/.cache/ms-playwright\n",
        finding: ".github/workflows/cache.yml:2 workflow-cache-warnings (own-rules)",
    },
];

#[test]
fn a_bad_added_line_of_each_language_fails_with_its_rule_and_line_and_the_good_form_passes() -> Fine
{
    let repo = ready("own-planted")?;
    for case in &PLANTED {
        put(&repo, case.path, case.bad)?;
    }
    let installed = "tools/node_modules/match.py";
    put(&repo, installed, PLANTED[1].bad)?;
    git(&repo.root, &["add", "-f", installed])?;
    let listed = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    assert!(
        text(&listed.stdout).contains("\"job\":\"own-rules\""),
        "{listed:?}"
    );
    let ran = check(&repo)?;
    let mut wanted: Vec<&str> = PLANTED.iter().map(|case| case.finding).collect();
    wanted.sort_unstable();
    let mut found = ran.own();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", ran.said);
    assert!(!ran.passed);
    assert_eq!(ran.result, Some(Outcome::Failure));

    for case in &PLANTED {
        repo.edit(case.path, |_| case.good.to_owned())?;
    }
    let ran = check(&repo)?;
    assert_eq!(ran.own(), Vec::<&str>::new(), "{}", ran.said);
    assert_eq!(ran.result, Some(Outcome::Success));
    Ok(())
}

#[test]
fn the_evidence_is_read_back_and_the_owner_of_keys_gives_the_key_of_the_record() -> Fine {
    let repo = ready("own-evidence")?;
    put(&repo, PLANTED[1].path, "")?;
    repo.append(PLANTED[1].path, PLANTED[1].bad)?;
    let ran = check(&repo)?;
    let record = repo
        .records(&["own-rules"])?
        .remove("own-rules")
        .ok_or(ran.said.clone())?;
    let hard_eng::record::Evidence::ToolReport { path } = &record.evidence else {
        return Err("the evidence is not a report".into());
    };
    let evidence: Value = serde_json::from_slice(&fs::read(path)?)?;
    assert_eq!(evidence["scanned"], 1);
    assert_eq!(evidence["old"], 0);
    assert_eq!(evidence["findings"][0]["file"], "tools/match.py");
    assert_eq!(evidence["findings"][0]["line"], 4);
    assert_eq!(
        evidence["findings"][0]["rule"],
        "hot-path-regex-in-function"
    );
    let absent = std::path::PathBuf::from("/absent/bun").into();
    let keys = hard_eng::check::keys(&repo.root, &repo.base, &absent)?;
    assert_eq!(keys.jobs.get("own-rules"), Some(&Ok(record.inputs)));
    Ok(())
}

#[test]
fn a_rule_that_is_mostly_wrong_in_a_language_is_off_there_and_its_other_forms_stay() -> Fine {
    let repo = ready("own-off")?;
    put(
        &repo,
        "packages/shared/src/match.ts",
        "export const digits = (text: string) => /[0-9]/.test(text);\nexport const word = (texts: string[]) => texts.some((text) => new RegExp(\"a+\").test(text));\nexport const both = async (one: () => Promise<number>, two: () => Promise<number>) => {\n  const a = await one();\n  const b = await two();\n  return a + b;\n};\n",
    )?;
    put(
        &repo,
        "packages/shared/src/split.mjs",
        "export const split = (texts) => texts.map((text) => new\n  RegExp(\"b+\").test(text));\n",
    )?;
    put(
        &repo,
        "app/lib/wait.dart",
        "Future<void> f() async {\n  final a = await g();\n  final b = await h();\n}\n",
    )?;
    put(
        &repo,
        "app/lib/l10n/app_en.arb",
        "{\"wait\":\"Loading...\"}\n",
    )?;
    let file = "packages/shared/src/match.ts";
    let wanted = [
        regex_at(file, 2),
        regex_at("packages/shared/src/split.mjs", 1),
        at(file, 4, "hot-path-sequential-awaits"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_pattern_is_named_where_a_loop_builds_it_again_and_free_where_one_call_does() -> Fine {
    let repo = ready("own-pattern-loops")?;
    let web = "export const one = (text) => new RegExp(\"a+\").test(text);
export const rows = (texts) => texts.filter((text) => new RegExp(\"a+\").test(text));
export function walk(texts) {
  for (const part of new RegExp(\"a+\").exec(texts[0])) {
    if (new RegExp(\"b+\").test(part)) return part;
  }
  while (new RegExp(\"c+\").test(texts[0])) texts.shift();
  return new RegExp(\"d+\").test(texts[0]);
}
export const all = (texts) => Array.from(texts, (text) => new RegExp(\"e+\").test(text));
export const few = (list) => list.filter((one) => one < 3).map((one) => new RegExp(\"e+\").test(one));
export const once = (list) => new Set(list).forEach((one) => new RegExp(\"f+\").test(one));
";
    let dart = "bool one(String text) => RegExp('a+').hasMatch(text);
void walk(String text) {
  for (final part in RegExp('a+').allMatches(text)) {
    print(part[0]!.replaceAll(RegExp('b+'), ''));
  }
}
final all = List.generate(3, (at) => RegExp('c+').hasMatch('$at'));
final typed = all.map<bool>((one) => RegExp('d+').hasMatch('$one'));
final few = all.where((one) => 1 < 3).map((one) => RegExp('e+').hasMatch('$one'));
final made = <String>['a'].map((one) => RegExp('f+').hasMatch(one));
final pairs = all.map<Map<String, List<int>>>((one) => {RegExp('g+').pattern: []});
";
    let python = "import re


def one(text):
    return re.match(\"a+\", text)


def walk(text):
    for part in re.findall(\"a+\", text):
        print(re.sub(\"b+\", \"\", part))
    names = [part for part in re.findall(\"c+\", text)]
    pairs = [two for one in names for two in re.findall(\"e+\", one)]
    pairs += map(int, re.findall(\"f+\", text))
    pairs += [part.strip() for part in re.findall(\"g+\", text)]
    pairs += names.apply(lambda one: re.sub(\"h+\", \"\", one))
    pairs += sorted(names, key=lambda one: re.sub(\"i+\", \"\", one))
    pairs += names[names.size < 3].apply(lambda one: re.sub(\"k+\", \"\", one))
    pairs += map((lambda one: re.sub(\"j+\", \"\", one)), names)
    return [re.sub(\"d+\", \"\", name) for name in names]
";
    let rust = "use regex::Regex;
pub fn one(text: &str) -> bool {
    Regex::new(\"a+\").is_ok_and(|it| it.is_match(text))
}
";
    for (path, body) in [
        ("packages/shared/src/loops.mjs", web),
        ("app/lib/loops.dart", dart),
        ("tools/loops.py", python),
        ("native/src/loops.rs", rust),
    ] {
        put(&repo, path, body)?;
    }
    let wanted = [
        regex_at("app/lib/loops.dart", 4),
        regex_at("app/lib/loops.dart", 7),
        regex_at("app/lib/loops.dart", 8),
        regex_at("app/lib/loops.dart", 9),
        regex_at("app/lib/loops.dart", 10),
        regex_at("app/lib/loops.dart", 11),
        regex_at("native/src/loops.rs", 3),
        regex_at("packages/shared/src/loops.mjs", 2),
        regex_at("packages/shared/src/loops.mjs", 5),
        regex_at("packages/shared/src/loops.mjs", 7),
        regex_at("packages/shared/src/loops.mjs", 10),
        regex_at("packages/shared/src/loops.mjs", 11),
        regex_at("packages/shared/src/loops.mjs", 12),
        regex_at("tools/loops.py", 10),
        regex_at("tools/loops.py", 12),
        regex_at("tools/loops.py", 15),
        regex_at("tools/loops.py", 16),
        regex_at("tools/loops.py", 17),
        regex_at("tools/loops.py", 18),
        regex_at("tools/loops.py", 19),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_text_for_screen_readers_and_a_page_that_waits_with_its_content_are_free() -> Fine {
    let repo = ready("own-screens")?;
    let body = "export const View = ({ rows, saved }) => (
  <main>
    <p className=\"sr-only\" role=\"status\">{saved}</p>
    <p className=\"sr-only bg-card\">{saved}</p>
    <p className=\"sr-only\" style={{ color: ink }}>{saved}</p>
    <Card className=\"sr-only\" innerClassName=\"bg-card\">{saved}</Card>
    <Suspense fallback={<Rows rows={rows} filters={emptyFilters} />}><Browser rows={rows} /></Suspense>
    <Suspense fallback={null}><Browser rows={rows} /></Suspense>
    <Suspense fallback={<Dot size={rows} />}><Browser rows={rows} /></Suspense>
    <Suspense fallback={<Dot count={2} />}><Browser rows={rows} /></Suspense>
    <Suspense fallback={<PageLoader rows={rows} />}><Browser rows={rows} /></Suspense>
    <Suspense fallback={<Rows rows={rows} />}>{isLoading ? <Dot /> : <Browser />}</Suspense>
    <React.Suspense
      fallback={<Rows rows={rows}>all</Rows>}
    >
      <Browser rows={rows} />
    </React.Suspense>
    <Suspense fallback={<Notice text={t(\"one_moment\")} />}><Browser rows={rows} /></Suspense>
    <Suspense fallback={<ActivityIndicator rows={rows} />}><Browser rows={rows} /></Suspense>
    <Suspense fallback={<Rows rows={rows} />}>
      Loading rows…
      <Browser rows={rows} />
    </Suspense>
    <p className=\"sr-only\">{t(\"saved\")}</p>
    <p className={cn(\"sr-only\", \"p-4\")}>{saved}</p>
  </main>
);
";
    let path = "ui/screens/View.jsx";
    put(&repo, path, body)?;
    let mut wanted: Vec<String> = [8, 9, 10, 11, 12, 18, 19, 20]
        .map(|line| at(path, line, "ui-loading-states"))
        .into();
    wanted.extend([4, 5, 6].map(|line| at(path, line, "ui-screen-styling")));
    wanted.sort();
    let ran = check(&repo)?;
    let mut found: Vec<String> = ran
        .own()
        .into_iter()
        .filter(|one| one.contains("ui-loading-states") || one.contains("ui-screen-styling"))
        .collect();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", ran.said);
    Ok(())
}

#[test]
fn a_loading_finding_names_the_shared_skeleton_part_of_its_package_and_no_other() -> Fine {
    let repo = ready("own-loading-skeleton")?;
    let screen =
        "export const View = ({ rows }) => (isLoading ? <Dot /> : <List rows={rows} />);\n";
    put(&repo, "packages/app-two/src/screens/View.jsx", screen)?;
    let part = |name: &str| format!("const {name} = () => <div className=\"animate-pulse\" />;\n");
    let shown = |name: &str| format!("export {}", part(name));
    let others = [
        (
            "packages/app-two/src/screens/ASkeleton.jsx",
            shown("ASkeleton"),
        ),
        (
            "packages/app-two/src/components/ui/table.jsx",
            part("BSkeleton"),
        ),
        (
            "packages/app-two/src/components/ui/gap.jsx",
            "export const SkeletonGap = 4;\n".to_owned(),
        ),
        (
            "packages/app-two/src/components/ui/c.stories.jsx",
            shown("CSkeleton"),
        ),
        (
            "packages/app-one/src/components/ui/d.jsx",
            shown("DSkeleton"),
        ),
        (
            "packages/app-one/src/screens/Other.jsx",
            "export {};\n".to_owned(),
        ),
    ];
    for (file, text) in &others {
        put(&repo, file, text)?;
    }
    let said = |repo: &Repo| -> Result<String, Box<dyn Error>> {
        let ran = check(repo)?;
        let mut lines = ran
            .said
            .lines()
            .filter(|line| line.contains("ui-loading-states"));
        Ok(lines.next().unwrap_or_default().to_owned())
    };
    let none = said(&repo)?;
    assert!(none.contains("View.jsx:1"), "{none}");
    assert!(!none.contains("This project has"), "{none}");
    let shared = "packages/shared/src/components/ui/skeleton.jsx";
    let listed = format!("{}\nexport {{ TableSkeleton }};\n", part("TableSkeleton"));
    put(&repo, shared, listed)?;
    let far = said(&repo)?;
    assert!(
        far.contains(&format!("This project has TableSkeleton in {shared}")),
        "{far}"
    );
    let own = "packages/app-two/src/components/ui/long.jsx";
    put(&repo, own, shown("LongerTableRowSkeleton"))?;
    let near = said(&repo)?;
    assert!(
        near.contains(&format!("LongerTableRowSkeleton in {own}")),
        "{near}"
    );
    Ok(())
}

#[test]
fn a_clock_in_a_test_of_the_whole_product_and_a_wait_in_a_poll_are_free_and_others_are_not() -> Fine
{
    let repo = ready("own-clock-wait")?;
    let clock = "const until = Date.now() + 5;\n";
    let page = "import { render } from \"@testing-library/react\";\n";
    let sleep = "await new Promise((resolve) => setTimeout(resolve, 20));\n";
    let polls = format!(
        "{page}for (let at = 0; !ready() && at < 9; at += 1) {{\n  await act(async () => {{\n    {sleep}  }});\n}}\n"
    );
    let rounds = format!(
        "{page}for (let at = 0; at < 3; at += 1) {{\n  {sleep}}}\nif (!ready()) {{\n  {sleep}}}\n"
    );
    let after = format!(
        "{page}while (!ready()) {{\n  tick();\n}}\n{sleep}for (const row of rows) {{ if (!seen(row)) {sleep}}}\n"
    );
    for (path, body) in [
        ("e2e/one.spec.ts", clock),
        ("app/e2e-prod/two.spec.ts", clock),
        ("app/tests/three.e2e.ts", clock),
        ("app/tests/four.test.ts", clock),
        ("app/tests/e2eish/five.test.ts", clock),
        ("app/tests/polls.test.ts", &polls),
        ("app/tests/rounds.test.ts", &rounds),
        ("app/tests/after.test.ts", &after),
    ] {
        put(&repo, path, body)?;
    }
    let dart = "import 'dart:core';\nvoid main() {\n  final end = DateTime.now();\n}\n";
    put(&repo, "app/integration_test/flow_test.dart", dart)?;
    put(&repo, "app/test/flow_test.dart", dart)?;
    let wanted = [
        at("app/tests/after.test.ts", 5, "fixed-waits-tests"),
        at("app/tests/after.test.ts", 6, "fixed-waits-tests"),
        at("app/tests/four.test.ts", 1, "real-clock-tests"),
        at("app/tests/e2eish/five.test.ts", 1, "real-clock-tests"),
        at("app/tests/rounds.test.ts", 3, "fixed-waits-tests"),
        at("app/tests/rounds.test.ts", 6, "fixed-waits-tests"),
        at("app/test/flow_test.dart", 3, "real-clock-tests"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_write_that_prepares_data_or_is_the_step_under_proof_is_free_and_one_past_the_page_is_not()
-> Fine {
    let repo = ready("own-writes")?;
    let cases: &[(&str, &[usize])] = &[
        // A test route, or this machine before the first page.
        (
            "  await page.goto(\"/\");\n  await request.post(`${host}/v1/test/seed`, { data: rows });\n",
            &[],
        ),
        (
            "  await page.request.post(`${host}/v1/rows`);\n  await page.goto(\"/\");\n",
            &[],
        ),
        (
            "  await page.goto(\"/\");\n  await request.post(`${host}/v1/rows`);\n",
            &[6],
        ),
        (
            "  await page.goto(\"/\");\n  await request.post(\"/integrations/test\");\n",
            &[6],
        ),
        (
            "  await page.request.post(\"https://shop.example/v1/rows\");\n",
            &[5],
        ),
        // The reply is what the test asserts.
        (
            "  await page.goto(\"/connect\");\n  const token = await test.step(\"token\", async () => {\n    const reply = await request.post(\"/oauth/token\");\n    return reply.text();\n  });\n  expect(token).toBeTruthy();\n",
            &[],
        ),
        (
            "  await page.goto(\"/connect\");\n  await page.click(\"button\");\n  const reply = await request.post(\"/mcp\");\n  const { tools } = await reply.json();\n  expect(tools).toHaveLength(2);\n",
            &[],
        ),
        (
            "  await page.goto(\"/connect\");\n  expect((await request.post(\"/mcp\")).status()).toBe(401);\n",
            &[],
        ),
        // The step under proof goes past the page.
        (
            "  await page.goto(\"/people\");\n  const reply = await request.post(\"/people\");\n  expect(reply.ok()).toBe(true);\n  await expect(page.getByText(\"Ann\")).toBeVisible();\n",
            &[6],
        ),
        (
            "  await page.goto(\"/people\");\n  await page.getByLabel(\"Name\").fill(\"Ann\");\n  const reply = await request.post(\"/people\");\n  expect(reply.status()).toBe(201);\n",
            &[7],
        ),
        (
            "  await page.goto(\"/people\");\n  const reply = await request.post(\"/people\");\n  await reply.json();\n  expect(1).toBe(1);\n",
            &[6],
        ),
        (
            "  await page.goto(\"/people\");\n  const done = await test.step(\"save\", async () => {\n    await request.post(\"/people\");\n    return true;\n  });\n  expect(done).toBe(true);\n",
            &[7],
        ),
    ];
    let mut wanted = Vec::new();
    let head = "import { expect, test } from \"@playwright/test\";\n";
    let post =
        "  await page.request.post(\"http://localhost:3000/orders\");\n  await page.reload();\n";
    let hidden = [
        format!(
            "{head}test.beforeEach(({{ page }}) => page.goto(\"/\"));\ntest(\"a\", async ({{ page }}) => {{\n{post}}});\n"
        ),
        format!("{head}\ntest(\"a\", async ({{ shop, page }}) => {{\n{post}}});\n"),
        format!(
            "{head}test(\"a\", async ({{ shop, page }}) => {{\n  await shop.open();\n  const reply = await page.request.post(\"https://shop.example/orders\");\n  expect(reply.ok()).toBe(true);\n}});\n"
        ),
        format!(
            "{head}\ntest(\"a\", async ({{ page, request }}) => {{\n  await page.goto(\"/\");\n  await request.post(\"http://localhost:3000/test/../orders\");\n}});\n"
        ),
        format!(
            "{head}test(\"a\", async ({{ page, request }}) => {{\n  await page.goto(\"/\");\n  const [, rows] = await Promise.all([request.post(\"/orders\"), db.count()]);\n  expect(rows).toBe(1);\n}});\n"
        ),
        format!(
            "{head}test(\"a\", async ({{ page, request }}) => {{\n  await page.goto(\"/\");\n  await expect(async () => await request.post(\"/orders\")).toPass();\n}});\n"
        ),
        format!(
            "import {{ test as base }} from \"@playwright/test\";\nconst test = base.extend({{ page: async ({{ page }}, use) => {{ await page.click(\"a\"); await use(page); }} }});\ntest(\"a\", async ({{ page }}) => {{\n{post}}});\n"
        ),
        format!(
            "{head}const more = test.extend({{ opened: [async ({{ page }}, use) => use(page.click(\"a\")), {{ auto: true }}] }});\ntest(\"a\", async ({{ page }}) => {{\n{post}}});\n"
        ),
        format!(
            "import {{ expect }} from \"@playwright/test\";\nimport {{ test }} from \"./signed-in\";\ntest(\"a\", async ({{ page }}) => {{\n{post}}});\n"
        ),
        format!(
            "import {{ expect, test as base }} from \"@playwright/test\";\nimport {{ test }} from \"../signed-in\";\ntest(\"a\", async ({{ page }}) => {{\n{post}}});\n"
        ),
        format!(
            "import {{ expect, test as base, mergeTests }} from \"@playwright/test\";\nconst test = mergeTests(base, more);\ntest(\"a\", async ({{ page }}) => {{\n{post}}});\n"
        ),
        format!(
            "import {{ expect, test as base }} from \"@playwright/test\";\nconst test = withLogin(base);\ntest(\"a\", async ({{ page }}) => {{\n{post}}});\n"
        ),
        format!(
            "import {{ expect, test as base }} from \"@playwright/test\";\nconst test = base[\"extend\"]({{}});\ntest(\"a\", async ({{ page }}) => {{\n{post}}});\n"
        ),
        format!(
            "{head}const run = (test) =>\n  test(\"a\", async ({{ page }}) => {{\n{post}}});\n"
        ),
        format!(
            "import {{ expect }} from \"@playwright/test\";\n\ntest(\"a\", async ({{ page }}) => {{\n{post}}});\n"
        ),
    ];
    for (number, (text, line)) in hidden
        .iter()
        .zip([4, 4, 4, 5, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4])
        .enumerate()
    {
        let path = format!("tests/e2e/hidden-{number}.e2e.ts");
        put(&repo, &path, text)?;
        wanted.push(at(&path, line, "e2e-writes-through-ui"));
    }
    let free = format!(
        "{head}test(\"a\", async ({{ page, request }}) => {{\n  await page.goto(\"/\");\n  const [reply] = await Promise.all([request.post(\"/orders\"), db.count()]);\n  expect(reply.status()).toBe(201);\n}});\n"
    );
    put(&repo, "tests/e2e/free.e2e.ts", free)?;
    let options = format!(
        "{head}test(\"a\", async ({{ page, viewport, isMobile }}, testInfo) => {{\n{post}}});\n"
    );
    put(&repo, "tests/e2e/options.e2e.ts", options)?;
    let spellings = [
        (
            "const { test, expect } = require(\"@playwright/test\");",
            "test",
        ),
        ("const test = require(\"@playwright/test\").test;", "test"),
        ("const pw = require(\"@playwright/test\");", "pw.test"),
        ("import test from \"@playwright/test\";", "test"),
        ("import * as pw from \"@playwright/test\";", "pw.test"),
        ("import { test as it } from \"@playwright/test\";", "it"),
        (
            "import { expect, test } from \"@playwright/test\";\nexpect.extend({ toBeSaved });",
            "test",
        ),
    ];
    for (number, (top, name)) in spellings.iter().enumerate() {
        let text = format!("{top}\n{name}(\"a\", async ({{ page }}) => {{\n{post}}});\n");
        put(&repo, &format!("tests/e2e/spelled-{number}.e2e.js"), text)?;
    }
    for (number, (body, lines)) in cases.iter().enumerate() {
        let path = format!("tests/e2e/write-{number}.e2e.ts");
        let text = format!(
            "import {{ expect, test }} from \"@playwright/test\";\n\nconst host = \"http://127.0.0.1:8790\";\ntest(\"saves\", async ({{ page, request }}) => {{\n{body}}});\n"
        );
        put(&repo, &path, text)?;
        wanted.extend(
            lines
                .iter()
                .map(|line| at(&path, *line, "e2e-writes-through-ui")),
        );
    }
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_timer_that_is_the_upper_limit_of_other_work_is_free_and_a_wait_of_a_fixed_length_is_not()
-> Fine {
    let repo = ready("own-limits")?;
    let cases: &[(&str, &[usize])] = &[
        (
            "export const limited = (work) =>\n  Promise.race([work, new Promise((r) => setTimeout(r, 5000))]);\n",
            &[],
        ),
        (
            "const late = new Promise((r) => setTimeout(() => r(null), 5000));\nawait Promise.race([work, late.then(() => null)]);\n",
            &[],
        ),
        (
            "const limit = (ms) => new Promise((r) => setTimeout(r, ms));\nawait Promise.race([work, limit(5000)]);\n",
            &[],
        ),
        (
            "await new Promise((done) => {\n  const timer = setTimeout(done, 5000);\n  child.once(\"exit\", () => {\n    clearTimeout(timer);\n    done();\n  });\n});\n",
            &[],
        ),
        (
            "await new Promise((done) => {\n  setTimeout(done, 5000);\n  image.onerror = done;\n});\n",
            &[],
        ),
        (
            "await new Promise((done, fail) => {\n  setTimeout(() => fail(new Error(\"late\")), 5000);\n  child.once(\"exit\", done);\n});\n",
            &[],
        ),
        ("await new Promise((r) => setTimeout(r, 300));\n", &[2]),
        (
            "const late = new Promise((r) => setTimeout(r, 300));\nawait late;\nawait Promise.race([work, late]);\n",
            &[2],
        ),
        (
            "await Promise.race([new Promise((r) => setTimeout(r, 300))]);\n",
            &[2],
        ),
        (
            "await Promise.all([work, new Promise((r) => setTimeout(r, 300))]);\n",
            &[2],
        ),
        (
            "await new Promise((done, fail) => {\n  setTimeout(done, 300);\n  child.once(\"error\", fail);\n});\n",
            &[3],
        ),
        (
            "const pause = (ms) => new Promise((r) => setTimeout(r, ms));\nawait pause(300);\n",
            &[2],
        ),
        (
            "await new Promise((done) => {\n  socket.once(\"open\", () => {\n    setTimeout(() => done(), 500);\n  });\n});\n",
            &[4],
        ),
        (
            "await new Promise((done) => {\n  image.onload = () => setTimeout(() => done(), 500);\n});\nawait new Promise((done) => {\n  work.then(() => setTimeout(() => done(), 500));\n});\n",
            &[3, 6],
        ),
        (
            "await new Promise((done) => {\n  socket.addEventListener(\"open\", () => {\n    setTimeout(done, 1000);\n  });\n  socket.addEventListener(\"error\", done);\n});\n",
            &[4],
        ),
        (
            "await new Promise((done) => {\n  image.onerror = done;\n  image.onload = () => setTimeout(done, 500);\n});\n",
            &[4],
        ),
        (
            "await new Promise((done) => {\n  work().then(() => { setTimeout(done, 500); });\n  work().then(null, done);\n});\n",
            &[3],
        ),
        (
            "await new Promise((done) => {\n  setTimeout(() => {\n    socket.on(\"x\", done);\n    done();\n  }, 500);\n});\n",
            &[3],
        ),
        (
            "await new Promise((_, fail) => setTimeout(fail, 300)).catch(() => {});\nawait new Promise((_, fail) => setTimeout(fail, 300)).then(null, () => {});\n",
            &[2, 3],
        ),
        (
            "const pause = (ms) => new Promise((r) => setTimeout(r, ms));\nawait Promise.race([pause(300), pause(500)]);\n",
            &[2],
        ),
        (
            "async function nap() {\n  await sleep(9);\n}\nawait Promise.race([nap(), new Promise((r) => setTimeout(r, 300))]);\n",
            &[3, 5],
        ),
        (
            "await Promise.race([new Promise(() => {}), new Promise((r) => setTimeout(r, 300))]);\n",
            &[2],
        ),
        (
            "const load = () => fetch(\"/a\");\nawait Promise.race([load(), new Promise((_, fail) => setTimeout(fail, 300))]);\n",
            &[],
        ),
    ];
    let mut wanted = Vec::new();
    for (number, (body, lines)) in cases.iter().enumerate() {
        let path = format!("scripts/e2e/limit-{number}.mjs");
        put(
            &repo,
            &path,
            format!("import \"@playwright/test\";\n{body}"),
        )?;
        wanted.extend(
            lines
                .iter()
                .map(|line| at(&path, *line, "fixed-waits-tests")),
        );
    }
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_clock_that_measures_a_span_or_fills_an_unread_field_is_free_and_one_that_is_asserted_is_not()
-> Fine {
    let repo = ready("own-clock-use")?;
    let web: &[(&str, &[usize])] = &[
        (
            "const began = Date.now();\nawait work();\nexpect(Date.now() - began).toBeLessThan(5000);\n",
            &[],
        ),
        (
            "const began = new Date();\nawait work();\nconst end = new Date();\nexpect(end.getTime() - began.getTime()).toBeLessThan(5000);\n",
            &[],
        ),
        (
            "const row = { text: \"a\", at: new Date().toISOString() };\nexpect(row.text).toBe(\"a\");\n",
            &[],
        ),
        (
            "const at = Date.now() - 1000;\nconst rows = [{ text: \"a\", meta: { at, size: 1 } }];\nexpect(rows).toHaveLength;\n",
            &[1],
        ),
        (
            "const at = Date.now() - 1000;\nconst rows = [{ text: \"a\", meta: { at, size: 1 } }];\nexpect(rows[0].text).toBe(\"a\");\nexpect(rows[0].meta.size).toBe(1);\nexpect(rows.length).toBe(1);\n",
            &[],
        ),
        (
            "const row = { at: Date.now(), isOld: function () { return this.at < 5; } };\nexpect(row.isOld()).toBe(false);\n",
            &[1],
        ),
        ("expect(new Date().getFullYear() - 1990).toBe(36);\n", &[1]),
        (
            "const now = Date.now();\nexpect(now - row.savedAt).toBeLessThan(5);\n",
            &[1],
        ),
        (
            "const row = { text: \"a\", at: new Date() };\nexpect(row.at).toBeTruthy();\n",
            &[1],
        ),
        (
            "const row = { text: \"a\", at: new Date() };\nexpect(show(row)).toBe(\"a, today\");\n",
            &[1],
        ),
        (
            "const row = { text: \"a\", at: new Date() };\nconst copy = { ...row };\nexpect(row.text).toBe(copy.text);\n",
            &[1],
        ),
        (
            "expect(show({ text: \"a\", at: new Date() })).toBe(\"a, today\");\n",
            &[1],
        ),
        (
            "const row = { text: \"a\", createdAt: new Date().toISOString() };\nexpect(show({ ...row, text: \"b\" })).toEqual({ text: \"b\" });\n",
            &[],
        ),
        (
            "const row = { text: \"a\", createdAt: new Date().toISOString() };\nexpect(show()).toEqual(plain(row));\n",
            &[1],
        ),
        (
            "expect(save).toHaveBeenCalledWith({ id: 1, createdAt: new Date() });\n",
            &[1],
        ),
        (
            "let row;\nrow = { id: 1, createdAt: new Date() };\nexpect(got).toEqual(row);\n",
            &[2],
        ),
        (
            "expect({ text: \"a\", createdAt: new Date().toISOString() }).toEqual(got);\n",
            &[1],
        ),
        (
            "show({ text: \"a\", createdAt: new Date().toISOString(), updatedAt: new Date() });\n",
            &[],
        ),
        (
            "show({ text: \"a\", createdAt: new Date(Date.now() - 5) });\n",
            &[1],
        ),
        (
            "const old = new Date(Date.now() - 5);\nconst note = show({ createdAt: old });\nexpect(note.text).toBe(\"a\");\n",
            &[1],
        ),
        (
            "const wanted = { id: 1, createdAt: new Date() };\nexpect(got).toEqual(wanted);\n",
            &[1],
        ),
        (
            "const row = { id: 1, createdAt: new Date() };\nconst wanted = { ...row, id: 2 };\nexpect(got).toEqual(wanted);\n",
            &[1],
        ),
        (
            "const row = { id: 1, createdAt: new Date() };\nshow({ ...row, id: 2 });\n",
            &[],
        ),
        (
            "t.deepEqual(got, { id: 1, createdAt: new Date() });\n",
            &[1],
        ),
        (
            "const note = show({ createdAt: new Date() });\nexpect(note.createdAt).toBeDefined();\n",
            &[1],
        ),
        (
            "const note = show({ createdAt: new Date() });\nexpect(note).toEqual({ createdAt: saved });\n",
            &[1],
        ),
        (
            "let began = Date.now();\nbegan = saved;\nexpect(Date.now() - began).toBe(0);\n",
            &[1, 3],
        ),
    ];
    let dart: &[(&str, &[usize])] = &[
        (
            "final began = DateTime.now();\nwork();\nexpect(DateTime.now().difference(began).inSeconds, lessThan(5));\n",
            &[],
        ),
        (
            "final note = Note(text: 'a', at: DateTime.now());\nexpect(note.text, 'a');\n",
            &[],
        ),
        (
            "final note = Note.on(DateTime.now(), text: 'a');\nexpect(note.text, 'a');\n",
            &[],
        ),
        (
            "final note = Note(text: 'a', at: DateTime.now());\nexpect(note.at, isNotNull);\n",
            &[1],
        ),
        (
            "final note = Note(text: 'a', at: DateTime.now());\nexpect(note.isOld, isFalse);\n",
            &[1],
        ),
        (
            "final note = Note(text: 'a', at: DateTime.now());\nexpect('$note', 'a');\n",
            &[1],
        ),
        (
            "final note = Note(text: 'a', at: DateTime.now());\nexpect('${note.at}', 'a');\n",
            &[1],
        ),
        (
            "final now = DateTime.now();\nexpect(now.difference(saved).inSeconds, 0);\n",
            &[1],
        ),
        (
            "final trial = Trial(endsAt: DateTime.now(), isOver: () => false);\nexpect(trial.isOver(), false);\n",
            &[1],
        ),
        ("expect(DateTime.now().year, 2026);\n", &[1]),
        (
            "show(Note(text: 'a', createdAt: DateTime.now().toIso8601String()));\n",
            &[],
        ),
        (
            "expect(got, [Note(text: 'a', createdAt: DateTime.now())]);\n",
            &[1],
        ),
        (
            "show(Note(text: 'a', createdAt: DateTime.now().subtract(day)));\n",
            &[1],
        ),
    ];
    let mut wanted = Vec::new();
    let mut add = |path: String, head: &str, body: &str, lines: &[usize]| {
        put(
            &repo,
            &path,
            format!(
                "{head}{body}}});{}\n",
                if head.contains("main") { "}" } else { "" }
            ),
        )?;
        let above = head.lines().count();
        wanted.extend(
            lines
                .iter()
                .map(|line| at(&path, line + above, "real-clock-tests")),
        );
        Fine::Ok(())
    };
    for (number, (body, lines)) in web.iter().enumerate() {
        let head = "import { expect, test } from \"bun:test\";\ntest(\"a\", async () => {\n";
        add(format!("tests/clock-{number}.test.ts"), head, body, lines)?;
    }
    for (number, (body, lines)) in dart.iter().enumerate() {
        let head = "void main() {\ntest('a', () {\n";
        add(
            format!("app/test/clock_{number}_test.dart"),
            head,
            body,
            lines,
        )?;
    }
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_read_of_the_sign_in_claims_in_an_sql_text_is_free_and_one_of_a_column_is_not() -> Fine {
    let repo = ready("own-claims")?;
    let texts = [
        ("auth.jwt() ->> 'sub'", false),
        ("(select auth.jwt()) -> 'app_metadata' ->> 'role'", false),
        ("((auth.jwt())::jsonb -> 'app_metadata') ->> 'role'", false),
        (
            "select 1 from jsonb_array_elements(auth.jwt() -> 'amr') e where e ->> 'method' = 'mfa'",
            false,
        ),
        ("settings ->> 'a'", true),
        ("auth.jwt() ->> 'sub' = settings ->> 'a'", true),
        (
            "select 1 from jsonb_array_elements(settings -> 'amr') e where e ->> 'method' = 'mfa'",
            true,
        ),
        (
            "select 1 from jsonb_array_elements(auth.jwt() -> 'amr') e where settings ->> 'a' = 'b'",
            true,
        ),
        (
            "select 1 from jsonb_array_elements(auth.jwt() -> 'amr') e; select e ->> 'a' from events e",
            true,
        ),
        ("claims(auth.jwt()) ->> 'a'", true),
        (
            "exists (select 1 from jsonb_array_elements(auth.jwt() -> 'a') row where row ->> 'x' = '1') and row ->> 'q' = '1'",
            true,
        ),
        ("jsonb_each(to_jsonb(new))", false),
        ("jsonb_path_exists(settings, path)", true),
        (
            "select jsonb_path_query_first(new.settings, path) from t",
            true,
        ),
        ("jsonb_path_exists(auth.jwt(), path)", false),
    ];
    let mut wanted = Vec::new();
    let lines = |head: &str, mark: &str, end: &str| -> String {
        let each = texts.iter().enumerate();
        each.map(|(at, (sql, _))| format!("{head}a{at} = {mark}{sql}{mark}{end}\n"))
            .collect()
    };
    for (path, body) in [
        (
            "packages/shared/src/policy.ts",
            lines("export const ", "\"", ";"),
        ),
        (
            "packages/shared/src/shape.ts",
            lines("export const ", "`", ";"),
        ),
        ("app/lib/policy.dart", lines("const ", "\"", ";")),
        ("tools/policy.py", lines("", "\"", "")),
    ] {
        put(&repo, path, body)?;
        let bad = texts.iter().enumerate().filter(|(_, (_, is_bad))| *is_bad);
        wanted.extend(bad.map(|(line, _)| at(path, line + 1, "hot-path-json-column")));
    }
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_lazy_queryset_as_a_class_value_of_a_view_is_free_and_a_read_of_the_rows_is_not() -> Fine {
    let repo = ready("own-queryset")?;
    let good = [
        "class OrderViewSet(viewsets.ModelViewSet):",
        "    queryset = Order.objects.all()",
        "",
        "class OpenOrders(generics.ListAPIView):",
        "    queryset = Order.objects.filter(open=True).order_by(\"id\")",
        "",
        "class LinedViewSet(BaseViewSet):",
        "    queryset = (",
        "        Order.objects.all()",
        "        .select_related(\"user\")",
        "    )",
    ];
    put(&repo, "shop/views.py", good.join("\n") + "\n")?;
    assert_own(&repo, &[], true)?;
    let bad = [
        "class OrderViewSet(viewsets.ModelViewSet):",
        "    rows = list(Order.objects.all())",
        "    queryset = list(Order.objects.all())",
        "    queryset = Order.objects.get(pk=1)",
        "    queryset = Order.objects.all().first()",
        "    queryset = Order.objects.filter(user=User.objects.get(pk=1))",
        "",
        "    def list(self, request):",
        "        queryset = Order.objects.all()",
        "",
        "class Report:",
        "    queryset = Order.objects.all()",
        "",
        "queryset = Order.objects.all()",
    ];
    put(&repo, "shop/reads.py", bad.join("\n") + "\n")?;
    let wanted =
        [2, 3, 4, 5, 6, 9, 12, 14].map(|line| at("shop/reads.py", line, "hot-path-whole-rows"));
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_line_with_claims_keeps_its_finding_for_a_column_or_a_column_type_beside_them() -> Fine {
    let repo = ready("own-claims-beside")?;
    let claim = "sql`auth.jwt() ->> 'x'`";
    put(
        &repo,
        "packages/shared/src/beside.ts",
        format!("export const a = [{claim}, sql`settings ->> 'a'`];\n"),
    )?;
    let typed = [
        ("word.ts", "jsonb", "jsonb"),
        ("alias.ts", "jsonb as j", "j"),
    ];
    let mut wanted = vec![at(
        "packages/shared/src/beside.ts",
        1,
        "hot-path-json-column",
    )];
    for (name, import, call) in typed {
        let path = format!("packages/shared/src/{name}");
        let text = format!(
            "import {{ {import} }} from \"drizzle-orm/pg-core\";\nexport const t = {{ a: {call}(\"a\"), b: {claim} }};\n"
        );
        put(&repo, &path, text)?;
        wanted.push(at(&path, 2, "hot-path-json-column"));
    }
    let half = "export const b = sql`auth.jwt() ->> 'x'`;\nexport const c = (;\n";
    put(&repo, "packages/shared/src/half.ts", half)?;
    wanted.push(at("packages/shared/src/half.ts", 1, "hot-path-json-column"));
    wanted.push("own-rules: packages/shared/src/half.ts not fully read (line 2)".to_owned());
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_dart_loop_that_asks_and_then_pauses_has_no_finding() -> Fine {
    let repo = ready("own-dart-poll")?;
    let poll = "Future<void> poll(Future<bool> Function() done, Duration wait) async {\n  while (!await done()) {\n    await Future<void>.delayed(wait);\n  }\n}\n";
    put(&repo, "app/lib/poll.dart", poll)?;
    put(&repo, "app/integration_test/poll.dart", poll)?;
    let fixed = "Future<void> poll(Future<bool> Function() done) async {\n  while (!await done()) {\n    await Future<void>.delayed(const Duration(milliseconds: 50));\n  }\n  await Future<void>.delayed(const Duration(milliseconds: 50));\n}\n";
    put(&repo, "app/integration_test/fixed.dart", fixed)?;
    let wanted = [at(
        "app/integration_test/fixed.dart",
        5,
        "fixed-waits-tests",
    )];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_position_in_a_short_playwright_query_is_reported_and_a_test_id_is_not() -> Fine {
    let repo = ready("own-short-query")?;
    let body = "import { test } from \"@playwright/test\";\ntest(\"a\", async ({ page }) => {\n  await page.$(\"li:nth-child(2)\");\n});\ntest(\"b\", async ({ page }) => {\n  await page.$$(\"li:nth-child(2) a\");\n});\ntest(\"c\", async ({ page }) => {\n  await page.$(\"[data-testid=row]\");\n});\n";
    let files = ["tests/e2e/query.spec.ts", "tests/e2e/query.spec.mjs"];
    let mut wanted = Vec::new();
    for file in files {
        put(&repo, file, body)?;
        wanted.extend([3, 6].map(|line| at(file, line, "positional-selectors")));
    }
    assert_own(&repo, &wanted, false)
}

const VALID: &str =
    "import re\n\ndef valid(texts):\n    return [re.match(\"a+\", text) for text in texts]\n";

fn at(path: &str, line: usize, rule: &str) -> String {
    format!("{path}:{line} {rule} (own-rules)")
}

fn regex_at(path: &str, line: usize) -> String {
    at(path, line, "hot-path-regex-in-function")
}

fn assert_own(repo: &Repo, wanted: &[String], passed: bool) -> Fine {
    let ran = check(repo)?;
    let mut found = ran.own();
    found.sort_unstable();
    let mut wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
    wanted.sort_unstable();
    assert_eq!(found, wanted, "{}", ran.said);
    let result = if passed {
        Outcome::Success
    } else {
        Outcome::Failure
    };
    assert_eq!(ran.result, Some(result), "{}", ran.said);
    Ok(())
}

#[test]
fn an_old_finding_stays_old_after_edits_around_it_and_a_second_copy_blocks() -> Fine {
    let mut repo = ready("own-old")?;
    put(&repo, "tools/match.py", VALID)?;
    commit(&mut repo)?;

    repo.append(
        "tools/match.py",
        "\ndef size(text):\n    return len(text)\n",
    )?;
    assert_own(&repo, &[old_line(1)], true)?;

    repo.edit("tools/match.py", |body| {
        body.replace("import re\n", "import re\n\nLIMIT = 8\nSTEP = 2\n")
    })?;
    assert_own(&repo, &[old_line(1)], true)?;

    repo.append(
        "tools/match.py",
        "\ndef again(text):\n    return [re.match(\"a+\", part) for part in text]\n",
    )?;
    assert_own(&repo, &[old_line(1), regex_at("tools/match.py", 13)], false)
}

#[test]
fn an_edit_inside_a_finding_keeps_it_old_and_an_edit_that_makes_one_blocks() -> Fine {
    let mut repo = ready("own-inside")?;
    let split = |pattern: &str, subject: &str| {
        format!(
            "import re\n\ndef valid(pattern, text):\n    return [re.match(\n        {pattern},\n        {subject},\n    ) for _ in text]\n"
        )
    };
    put(&repo, "tools/old.py", split("\"a+\"", "text"))?;
    put(&repo, "tools/new.py", split("pattern", "text"))?;
    commit(&mut repo)?;

    put(&repo, "tools/old.py", split("\"a+\"", "text.strip()"))?;
    assert_own(&repo, &[old_line(1)], true)?;

    put(&repo, "tools/new.py", split("\"a+\"", "text"))?;
    assert_own(&repo, &[old_line(1), regex_at("tools/new.py", 4)], false)
}

#[test]
fn a_renamed_file_keeps_its_old_findings_and_only_its_new_line_blocks() -> Fine {
    let mut repo = ready("own-rename")?;
    put(&repo, "tools/staged.py", VALID)?;
    let moved = VALID.replace("valid", "accepts").replace("a+", "b+");
    put(&repo, "tools/plain.py", moved)?;
    commit(&mut repo)?;

    git(&repo.root, &["mv", "tools/staged.py", "tools/kept.py"])?;
    fs::rename(
        repo.root.join("tools/plain.py"),
        repo.root.join("tools/loose.py"),
    )?;
    assert_own(&repo, &[old_line(2)], true)?;

    repo.append(
        "tools/loose.py",
        "\ndef other(text):\n    return [re.match(\"c+\", part) for part in text]\n",
    )?;
    assert_own(&repo, &[old_line(2), regex_at("tools/loose.py", 7)], false)
}

#[test]
fn a_file_that_moves_to_another_language_keeps_its_old_finding_with_no_other_file_in_the_change()
-> Fine {
    let mut repo = ready("own-language")?;
    let (from, to) = ("packages/shared/src/flags.js", PLANTED[0].path);
    put(&repo, from, PLANTED[0].bad)?;
    commit(&mut repo)?;
    git(&repo.root, &["mv", from, to])?;
    assert_own(&repo, &[old_line(1)], true)?;

    repo.append(to, "export const more = new Array(size).fill(true);\n")?;
    let added = at(to, 3, "hot-path-bool-array");
    assert_own(&repo, &[old_line(1), added], false)
}

#[test]
fn a_move_to_a_folder_where_the_rule_reads_the_file_makes_its_finding_new() -> Fine {
    let mut repo = ready("own-reached")?;
    put(&repo, "tests/match.py", VALID)?;
    commit(&mut repo)?;
    fs::create_dir_all(repo.root.join("tools"))?;
    git(&repo.root, &["mv", "tests/match.py", "tools/match.py"])?;
    assert_own(&repo, &[regex_at("tools/match.py", 4)], false)
}

#[test]
fn a_broken_part_with_an_added_line_blocks_and_an_older_broken_part_is_only_named() -> Fine {
    let mut repo = ready("own-unread")?;
    let path = ".github/workflows/build.yml";
    let good = "jobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: make\n";
    let broken = "jobs:\n  build:\n    runs-on: ubuntu-latest\n    steps: [\n      - run: make\n";
    put(&repo, path, good)?;
    put(
        &repo,
        "web/old.css",
        ".a {\n  color: ;;}}\n}\n.b {\n  top: 0;\n}\n",
    )?;
    commit(&mut repo)?;

    repo.edit(path, |_| broken.to_owned())?;
    assert_own(&repo, &[at(path, 4, "unread-syntax")], false)?;

    let format = "      - run: docker inspect -f '{{.State}}' app\n";
    repo.edit(path, |_| broken.to_owned() + format)?;
    assert_own(&repo, &[at(path, 4, "unread-syntax")], false)?;

    repo.edit(path, |_| good.to_owned())?;
    put(&repo, "action.yml", "name: ${{ inputs.name }}\nruns: [\n")?;
    assert_own(&repo, &[at("action.yml", 1, "unread-syntax")], false)?;
    fs::remove_file(repo.root.join("action.yml"))?;

    let pipeline = "build:\n  script:\n    - docker inspect -f \"{{.Id}}\" app\n  tags: [\n";
    put(&repo, ".gitlab-ci.yml", pipeline)?;
    assert_own(&repo, &[at(".gitlab-ci.yml", 1, "unread-syntax")], false)?;
    fs::remove_file(repo.root.join(".gitlab-ci.yml"))?;

    repo.append("web/old.css", ".c {\n  left: 0;\n}\n")?;
    let ran = check(&repo)?;
    let own = ran.own();
    assert_eq!(own.len(), 1, "{}", ran.said);
    assert!(
        own[0].starts_with("own-rules: web/old.css not fully read (line"),
        "{}",
        ran.said
    );
    assert_eq!(ran.result, Some(Outcome::Success));
    Ok(())
}

#[test]
fn a_broken_typescript_part_is_named_and_left_to_the_jobs_that_judge_the_file() -> Fine {
    let repo = ready("own-unread-ts")?;
    put(
        &repo,
        "packages/shared/src/broken.ts",
        "export const kept = 1;\nexport const lost = (;\n",
    )?;
    let ran = check(&repo)?;
    let own = ran.own();
    assert_eq!(own.len(), 1, "{}", ran.said);
    assert!(
        own[0].starts_with("own-rules: packages/shared/src/broken.ts not fully read (line 2"),
        "{}",
        ran.said
    );
    assert!(!ran.passed, "{}", ran.said);
    assert_eq!(ran.result, Some(Outcome::Success));
    Ok(())
}

#[test]
fn a_changed_file_that_is_no_utf8_text_blocks_and_a_link_is_named() -> Fine {
    let mut repo = ready("own-unread-file")?;
    put(&repo, "tools/latin.py", b"NAME = '\xe9'\n")?;
    commit(&mut repo)?;
    put(&repo, "tools/latin.py", b"NAME = '\xe9t\xe9'\n")?;
    std::os::unix::fs::symlink("latin.py", repo.root.join("tools/link.py"))?;
    assert_own(
        &repo,
        &[
            at("tools/latin.py", 1, "unread-file"),
            "own-rules: tools/link.py is no regular file and was not read".to_owned(),
        ],
        false,
    )
}

#[test]
fn a_new_switch_off_in_the_shell_settings_blocks_and_an_old_one_is_counted() -> Fine {
    let mut repo = ready("own-settings")?;
    put(&repo, ".shellcheckrc", "disable=SC2086\n")?;
    commit(&mut repo)?;
    repo.append(".shellcheckrc", "# reason\n")?;
    assert_own(&repo, &[old_line(1)], true)?;
    repo.append(".shellcheckrc", "disable=SC2046\n")?;
    assert_own(
        &repo,
        &[old_line(1), at(".shellcheckrc", 3, "shellcheckrc-guard")],
        false,
    )
}

fn listed(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    let out = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    let answer: Value = serde_json::from_slice(&out.stdout)?;
    Ok(answer["jobs"]
        .as_array()
        .ok_or("no job list")?
        .iter()
        .filter_map(|pair| pair["job"].as_str().map(str::to_owned))
        .collect())
}

fn weighed(said: &str) -> Result<usize, Box<dyn Error>> {
    let line = said
        .lines()
        .find(|line| line.contains(" passed here, "))
        .ok_or("no end line")?;
    let count = |word: &str| -> Result<usize, Box<dyn Error>> {
        let before = line.split(word).next().ok_or("no count")?;
        Ok(before.rsplit(' ').next().ok_or("no number")?.parse()?)
    };
    Ok(count(" passed here")? + count(" failed")? + count(" owed")?)
}

#[test]
fn the_job_list_check_and_the_line_of_verify_agree_for_each_pair_of_changed_files() -> Fine {
    let kinds = [
        ("packages/shared/src/more.ts", "export const more = 1;\n"),
        ("tools/more.py", "MORE = 1\n"),
        ("docs/more.txt", "More\n"),
        (".shellcheckrc", "# more\n"),
    ];
    for mix in (1_usize..1 << kinds.len()).filter(|mix| mix.count_ones() < 3) {
        let mut repo = ready(&format!("own-mix-{mix}"))?;
        for (place, (path, body)) in kinds.iter().enumerate() {
            if mix & (1 << place) != 0 {
                put(&repo, path, body)?;
            }
        }
        if mix & 8 != 0 {
            put(&repo, "tools/gone.py", "")?;
            commit(&mut repo)?;
            fs::remove_file(repo.root.join("tools/gone.py"))?;
            for (place, (path, _)) in kinds.iter().enumerate() {
                if mix & (1 << place) != 0 {
                    repo.append(path, "\n")?;
                }
            }
        }
        let jobs = listed(&repo)?;
        let is_ruled = mix & 0b1011 != 0;
        assert_eq!(jobs.iter().any(|job| job == "own-rules"), is_ruled, "{mix}");
        let ran = check(&repo)?;
        assert_eq!(
            ran.result.is_some_and(|it| it != Outcome::Skipped),
            is_ruled,
            "{mix}: {}",
            ran.said
        );
        assert_eq!(weighed(&ran.said)?, jobs.len(), "{mix}: {}", ran.said);
        let verified = repo.run("verify")?;
        let said = text(&verified.stdout) + &text(&verified.stderr);
        assert_eq!(weighed(&said)?, jobs.len(), "{mix} {jobs:?}: {said}");
        assert!(!said.contains("own-rules ("), "{mix}: {said}");
    }
    Ok(())
}

#[test]
fn a_changed_link_gives_the_job_in_the_list_in_check_and_in_verify() -> Fine {
    let repo = ready("own-link-list")?;
    std::os::unix::fs::symlink("absent.yml", repo.root.join("lnk.yml"))?;
    let jobs = listed(&repo)?;
    assert!(jobs.iter().any(|job| job == "own-rules"), "{jobs:?}");
    let ran = check(&repo)?;
    assert_eq!(ran.result, Some(Outcome::Success), "{}", ran.said);
    assert_eq!(weighed(&ran.said)?, jobs.len(), "{}", ran.said);
    fs::remove_dir_all(&repo.records)?;
    let verified = repo.run("verify")?;
    let said = text(&verified.stdout) + &text(&verified.stderr);
    assert_eq!(weighed(&said)?, jobs.len(), "{jobs:?}: {said}");
    assert!(said.contains("own-rules ("), "{said}");
    Ok(())
}

#[test]
fn a_file_with_line_ends_that_git_does_not_count_has_no_old_finding() -> Fine {
    let mut repo = ready("own-line-ends")?;
    let settings = |code: &str| format!("# note\u{2028}disable={code}\nshell=bash\n");
    put(&repo, ".shellcheckrc", settings("SC2086"))?;
    commit(&mut repo)?;
    put(&repo, ".shellcheckrc", settings("SC2046"))?;
    assert_own(
        &repo,
        &[at(".shellcheckrc", 2, "shellcheckrc-guard")],
        false,
    )
}

const SPLIT: &str = "class A {\n  int size(String text) {\n    return text.length;\n  }\n\n  int half(int size) {\n    return size ~/ 2;\n  }\n}\n";

fn split_again(body: &str) -> String {
    body.replace("text.length;\n", "text.length;\n}\n")
}

#[test]
fn an_added_line_that_makes_other_lines_unreadable_blocks_when_the_base_was_read_in_full() -> Fine {
    let mut repo = ready("own-unread-far")?;
    put(&repo, "app/lib/half.dart", SPLIT)?;
    put(
        &repo,
        "ios/half.swift",
        "func half(size: Int) -> Int {\n  return size / 2\n}\n",
    )?;
    put(
        &repo,
        "app/lib/torn.dart",
        format!("{SPLIT}int broken() => (;\n"),
    )?;
    commit(&mut repo)?;

    repo.edit("app/lib/half.dart", |body| split_again(&body))?;
    assert_own(&repo, &[at("app/lib/half.dart", 4, "unread-syntax")], false)?;
    let places = evidence(&repo)?["unread"].clone();
    assert_eq!(
        (places.as_array().map(Vec::len), &places[0]["first"]),
        (Some(1), &Value::from(10)),
        "the part must lie away from the added line"
    );

    put(&repo, "app/lib/half.dart", SPLIT)?;
    repo.edit("app/lib/torn.dart", |body| format!("// kept\n{body}"))?;
    repo.edit("ios/half.swift", |body| format!("}}\n{body}"))?;
    let ran = check(&repo)?;
    assert_eq!(ran.result, Some(Outcome::Success), "{}", ran.said);
    let own = ran.own();
    assert_eq!(own.len(), 2, "{}", ran.said);
    for (line, file) in own.iter().zip(["app/lib/torn.dart", "ios/half.swift"]) {
        let wanted = format!("own-rules: {file} not fully read (line");
        assert!(line.starts_with(&wanted), "{}", ran.said);
    }
    Ok(())
}

#[test]
fn a_valid_file_that_the_grammar_cannot_read_is_named_in_one_line_and_does_not_block() -> Fine {
    let repo = ready("own-unread-valid")?;
    let layout = "@container card (min-width: 400px) {\n  .a {\n    top: 0;\n  }\n}\n";
    put(&repo, "web/layout.css", layout)?;
    put(&repo, "web/less.html", "<p>a < b</p>\n")?;
    put(
        &repo,
        "tools/tsconfig.json",
        "{\n  \"files\": [\n    \"a.ts\",\n  ]\n}\n",
    )?;
    put(
        &repo,
        "tools/title.py",
        "TITLE = \"x\"\nprint(f\"{TITLE:=^80}\")\n",
    )?;
    put(&repo, "tools/base.sh", "x=$(( 10#$1 ))\n")?;
    put(
        &repo,
        "ios/one.swift",
        "VStack { Text(\"a\") .font(.title) if a > 1 { Text(\"x\") } }\n",
    )?;
    put(
        &repo,
        "web/brand.scss",
        "$brand: #336699;\n.a {\n  @include wide(20px);\n}\n",
    )?;
    put(
        &repo,
        "web/wide.less",
        "@w: 20px;\n.a {\n  .wide(@w);\n  width: (@w + 5);\n}\n",
    )?;
    let chart = "a:\n  {{- include \"x\" . | nindent 2 }}\nb: {{ .Values.b }}\n";
    put(&repo, "charts/app/templates/web.yaml", chart)?;
    let wanted = [
        "own-rules: 1 file not judged in full, a template and not plain YAML: charts/app/templates/web.yaml",
        "own-rules: 2 files not judged in full, with SCSS or Less forms that the CSS grammar cannot read: web/brand.scss and others",
        "own-rules: ios/one.swift not fully read (line 1)",
        "own-rules: tools/base.sh not fully read (line 1)",
        "own-rules: tools/title.py not fully read (line 2)",
        "own-rules: tools/tsconfig.json not fully read (lines 2 to 4)",
        "own-rules: web/layout.css not fully read (lines 1 to 5)",
        "own-rules: web/less.html not fully read (line 1)",
    ];
    assert_own(&repo, &wanted.map(str::to_owned), true)?;
    let evidence = evidence(&repo)?;
    let files = |list: &str| -> Vec<String> {
        let places = evidence[list].as_array().into_iter().flatten();
        places
            .filter_map(|place| place["file"].as_str().map(str::to_owned))
            .collect()
    };
    let named: BTreeSet<String> = files("unread").into_iter().collect();
    assert_eq!(named.len(), 9, "{evidence}");
    assert_eq!(
        files("not_judged"),
        [
            "charts/app/templates/web.yaml",
            "web/brand.scss",
            "web/wide.less"
        ]
    );
    Ok(())
}

fn evidence(repo: &Repo) -> Result<Value, Box<dyn Error>> {
    let record = repo
        .records(&["own-rules"])?
        .remove("own-rules")
        .ok_or("no record")?;
    let (hard_eng::record::Evidence::ToolReport { path }
    | hard_eng::record::Evidence::StoreHit { path, .. }) = &record.evidence;
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

#[test]
fn a_yaml_file_that_outgrows_the_grammar_is_named_and_does_not_block_or_stop_the_check() -> Fine {
    let mut repo = ready("own-yaml-size")?;
    let long = "names:\n".to_owned() + &"  - name\n".repeat(33_000);
    let deep: String = (0..300)
        .map(|level| format!("{}- k{level}:\n", "  ".repeat(level)))
        .collect();
    let nested = format!("a: {}{}\n", "[".repeat(20_000), "]".repeat(20_000));
    put(&repo, "data/names.yaml", &long)?;
    commit(&mut repo)?;
    repo.append("data/names.yaml", "  - last\n")?;
    put(&repo, "data/deep.yaml", format!("# @generated\n{deep}"))?;
    let dashes = format!("# @generated\n{}a\n", "- ".repeat(300));
    put(&repo, "data/dashes.yaml", dashes)?;
    let marked = format!("\u{feff}{}a\n", "- ".repeat(300));
    put(&repo, "data/marked.yaml", marked)?;
    put(&repo, "data/returns.yaml", deep.replace('\n', "\r"))?;
    let noted: String = deep
        .split_inclusive('\n')
        .enumerate()
        .map(|(level, line)| match level % 40 {
            39 => format!("{line}# note\n\t# note\n"),
            _ => line.to_owned(),
        })
        .collect();
    put(&repo, "data/noted.yaml", noted)?;
    let windows = "names:\r\n".to_owned() + &"  - name\r\n".repeat(17_000);
    put(&repo, "data/windows.yaml", windows)?;
    let wide = format!("\"{}\": 1\nb: 2\n", "x".repeat(40_000));
    put(&repo, "data/wide.yaml", wide)?;
    put(&repo, "data/nested.yaml", nested)?;
    let quoted = format!("a: {}1{}\n", "[\"]\",\n ".repeat(3_000), "]".repeat(3_000));
    put(&repo, "data/quoted.yaml", quoted)?;
    put(&repo, "data/broken.yaml", "a: [\n")?;
    let rows: String = (0..400)
        .map(|row| format!("- name: n{row}\n  run: |\n    a - b | c\n# note: x\n"))
        .collect();
    put(&repo, "data/flat.yaml", &rows)?;
    put(&repo, "data/flat_returns.yaml", rows.replace('\n', "\r"))?;
    assert_own(
        &repo,
        &[
            "own-rules: 2 files not judged, the engine gave an error: data/nested.yaml and others"
                .to_owned(),
            "own-rules: 8 files not judged, larger or deeper than the YAML grammar can read: data/dashes.yaml and others".to_owned(),
            at("data/broken.yaml", 1, "unread-syntax"),
        ],
        false,
    )
}

#[test]
fn the_output_stays_short_when_many_files_are_not_fully_read() -> Fine {
    let mut repo = ready("own-unread-many")?;
    let sheet =
        |number: usize| format!(".a{number} {{\n  .c & {{\n    top: 0;\n  }}\n}}\n").repeat(40);
    for number in 10..40 {
        put(&repo, &format!("web/s{number}.css"), sheet(number))?;
        put(&repo, &format!("web/s{number}.scss"), sheet(number))?;
    }
    commit(&mut repo)?;
    for number in 10..40 {
        repo.append(&format!("web/s{number}.css"), ".z { top: 0; }\n")?;
        repo.append(&format!("web/s{number}.scss"), ".z { top: 0; }\n")?;
    }
    let ran = check(&repo)?;
    let own = ran.own();
    assert_eq!(own.len(), 12, "{}", ran.said);
    for (line, number) in own.iter().zip(10..20) {
        let wanted = format!("own-rules: web/s{number}.css not fully read (line");
        assert!(line.starts_with(&wanted), "{line}");
        assert!(line.contains(", first of ") && line.len() < 100, "{line}");
    }
    assert_eq!(
        own[10],
        "own-rules: 20 more like these, listed in own-rules.evidence.json"
    );
    assert!(
        own[11].starts_with("own-rules: 30 files not judged in full, "),
        "{}",
        own[11]
    );
    let unread = evidence(&repo)?["unread"].clone();
    let count = |file: &str| {
        let places = unread.as_array().into_iter().flatten();
        places.filter(|place| place["file"] == file).count()
    };
    assert!(
        count("web/s39.css") > 20 && count("web/s39.scss") > 20,
        "{unread}"
    );
    Ok(())
}

#[test]
fn a_file_that_gives_an_error_is_named_as_not_judged_and_the_other_files_are_judged() -> Fine {
    let repo = ready("own-rule-error")?;
    let word = "x --y ".repeat(200_000);
    put(&repo, "data/long.json", format!("{{\"a\": \"{word}\"}}\n"))?;
    put(&repo, "data/long.yaml", format!("a: \"{word}\"\n"))?;
    put(&repo, "odd\\dir/.shellcheckrc", "disable=SC2086\n")?;
    put(&repo, PLANTED[1].path, PLANTED[1].bad)?;
    assert_own(
        &repo,
        &[
            PLANTED[1].finding.to_owned(),
            "own-rules: 3 files not judged, the engine gave an error: data/long.json and others"
                .to_owned(),
        ],
        false,
    )?;
    let evidence = evidence(&repo)?;
    let whys: Vec<(&str, &str)> = evidence["unread"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| Some((one["file"].as_str()?, one["why"].as_str()?)))
        .collect();
    let wanted = [
        ("data/long.json", "backtracking"),
        ("data/long.yaml", "backtracking"),
        ("odd\\dir/.shellcheckrc", "project-relative path"),
    ];
    assert_eq!(whys.len(), wanted.len(), "{evidence}");
    for ((file, why), (path, part)) in whys.into_iter().zip(wanted) {
        assert!(file == path && why.contains(part), "{evidence}");
    }
    Ok(())
}

#[test]
fn a_file_that_is_no_longer_marked_as_written_by_a_tool_keeps_its_old_findings() -> Fine {
    let mut repo = ready("own-generated-before")?;
    put(&repo, "client/api.py", format!("# @generated\n{VALID}"))?;
    commit(&mut repo)?;
    let owned = VALID.replace("import re\n", "import re\n\nLIMIT = 1\n");
    put(&repo, "client/api.py", owned)?;
    assert_own(&repo, &[old_line(1)], true)
}

/// Counts the Git processes of one check with a `git` that writes a line and starts the real one.
/// Those that hash the tree are left out: how often a check does it depends on which job ends first.
fn git_runs(repo: &Repo) -> Result<(usize, Ran), Box<dyn Error>> {
    use std::os::unix::fs::PermissionsExt;
    let top = repo.root.parent().ok_or("no parent")?;
    let (bin, log) = (top.join("counted-git"), top.join("git.log"));
    fs::create_dir_all(&bin)?;
    let old = std::env::var("PATH")?;
    let wrapper = bin.join("git");
    let log_path = hard_eng::git::path_text(&log)?;
    fs::write(
        &wrapper,
        format!("#!/bin/sh\necho \"$*\" >> '{log_path}'\nPATH='{old}' exec git \"$@\"\n"),
    )?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))?;
    fs::write(&log, "")?;
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let path = format!("{}:{old}", hard_eng::git::path_text(&bin)?);
    let out = repo.run_with_env("check", &[("PATH", &path)])?;
    let ran = Ran {
        passed: out.status.success(),
        said: text(&out.stdout) + &text(&out.stderr),
        result: None,
    };
    let log = fs::read_to_string(&log)?;
    let hashes_tree = |line: &&str| {
        [" add -A -- .", " ls-files -v -z", " write-tree"]
            .iter()
            .any(|end| line.ends_with(end))
    };
    Ok((log.lines().filter(|line| !hashes_tree(line)).count(), ran))
}

#[test]
fn base_files_take_one_git_process_and_a_second_check_of_the_same_state_takes_none() -> Fine {
    // Typed and formatted, so that no other job has a finding to compare with the base.
    let clean = "import re\n\n\ndef valid(text: str) -> bool:\n    return any(re.match(\"a+\", it) for it in text)\n\n\nvalid(\"\")\n";
    let mut counts = BTreeMap::new();
    for (files, end) in [(1, "txt"), (1, "py"), (30, "txt"), (30, "py")] {
        let mut repo = ready(&format!("own-git-runs-{files}-{end}"))?;
        let name = |folder: &str, number: usize| format!("{folder}/m{number}.{end}");
        for number in 0..files {
            put(&repo, &name("tools", number), clean)?;
            let moved = clean.replace("valid", &format!("moved_{number}"));
            put(&repo, &name("before", number), moved)?;
        }
        commit(&mut repo)?;
        git(&repo.root, &["mv", "before", "after"])?;
        for number in 0..files {
            repo.append(&name("tools", number), "\n\nprint(1)\n")?;
        }
        let (first, ran) = git_runs(&repo)?;
        let old: &[String] = if end == "py" {
            &[old_line(2 * files)]
        } else {
            &[]
        };
        assert_eq!(ran.own(), old, "{}", ran.said);
        let (again, second) = git_runs(&repo)?;
        assert_eq!(second.own(), old, "{}", second.said);
        assert!(first > 0 && again > 0);
        counts.insert((end, files), (first, again));
    }
    let (few, many) = (counts[&("py", 1)], counts[&("py", 30)]);
    assert_eq!(few, many, "{counts:?}");
    assert_eq!(many.0, counts[&("txt", 30)].0 + 2, "{counts:?}");
    assert_eq!(many.1, counts[&("txt", 30)].1, "{counts:?}");
    Ok(())
}

#[test]
fn a_generated_file_is_named_and_not_judged_and_a_word_below_the_first_code_does_not_help() -> Fine
{
    let repo = ready("own-generated")?;
    let (python, dart) = (PLANTED[1].bad, PLANTED[2].bad);
    let generated = [
        ("app/lib/model.g.dart", dart.to_owned()),
        ("app/lib/model.freezed.dart", dart.to_owned()),
        (
            "app/lib/words.dart",
            format!("// coverage:ignore-file\n// GENERATED CODE - DO NOT MODIFY BY HAND\n\n{dart}"),
        ),
        ("proto/user_pb2.py", python.to_owned()),
        (
            "proto/words.py",
            format!(
                "#!/usr/bin/env python3\n# Generated by the protocol buffer compiler.  DO NOT EDIT!\n{python}"
            ),
        ),
        (
            "client/api.py",
            format!(
                "\"\"\"\n    Users\n\n    Generated by OpenAPI Generator (https://openapi-generator.tech)\n\n    Do not edit the class manually.\n\"\"\"\n{python}"
            ),
        ),
        (
            "web/tokens.css",
            format!("/**\n * @generated\n */\n{}", PLANTED[3].bad),
        ),
        ("app/lib/broken.g.dart", "int broken() => (;\n".to_owned()),
        (
            "client/locked.py",
            format!("# This file is automatically @generated by a tool.\n{python}"),
        ),
    ];
    for (path, body) in &generated {
        put(&repo, path, body)?;
    }
    let judged = [
        ("tools/middle.py", format!("{python}\n# @generated\n"), 4),
        (
            "tools/text.py",
            format!("NAME = \"@generated\"\n{python}"),
            5,
        ),
        (
            "tools/plain.py",
            format!("# Lists the generated reports. Do not edit them.\n{python}"),
            5,
        ),
        (
            "tools/prose.py",
            format!("# Skips each file with @generated in its head.\n{python}"),
            5,
        ),
        (
            "tools/after.py",
            format!(
                "import os\n# Generated by the protocol buffer compiler.  DO NOT EDIT!\n{python}"
            ),
            6,
        ),
        (
            "tools/far.py",
            format!("{}# @generated\n{python}", "# note\n".repeat(100)),
            105,
        ),
        ("tools/user_pb2_test_data.py", python.to_owned(), 4),
    ];
    for (path, body, _) in &judged {
        put(&repo, path, body)?;
    }
    let mut wanted: Vec<String> = judged
        .iter()
        .map(|(path, _, line)| regex_at(path, *line))
        .collect();
    wanted.push(
        "own-rules: 9 files not judged, written by a tool: app/lib/broken.g.dart and others"
            .to_owned(),
    );
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_file_that_no_rule_reads_is_neither_counted_nor_blocked() -> Fine {
    let repo = ready("own-no-rule")?;
    put(&repo, "tests/fixtures/latin.html", b"<p>\xe9</p>\n")?;
    put(&repo, "tests/fixtures/plain.html", "<p>a < b</p>\n")?;
    assert_own(&repo, &[], true)?;
    assert_eq!(evidence(&repo)?["scanned"], 0);
    put(&repo, "web/latin.html", b"<p>\xe9</p>\n")?;
    assert_own(&repo, &[at("web/latin.html", 1, "unread-file")], false)
}

#[test]
fn old_findings_stay_old_in_a_moved_file_and_after_a_change_of_line_ends() -> Fine {
    let mut repo = ready("own-moved")?;
    git(&repo.root, &["config", "diff.renameLimit", "1"])?;
    let other = VALID.replace("valid", "accepts");
    put(&repo, "tools/one.py", VALID)?;
    put(&repo, "tools/two.py", other.replace("a+", "b+"))?;
    put(&repo, "tools/ends.py", VALID)?;
    put(
        &repo,
        "web/torn.css",
        ".a {\n  color: ;;}}\n}\n.b {\n  top: 0;\n}\n",
    )?;
    commit(&mut repo)?;
    for (from, to) in [("one", "first"), ("two", "second")] {
        git(
            &repo.root,
            &["mv", &format!("tools/{from}.py"), &format!("tools/{to}.py")],
        )?;
        repo.append(&format!("tools/{to}.py"), "\nLIMIT = 1\n")?;
    }
    git(&repo.root, &["mv", "web/torn.css", "web/moved.css"])?;
    repo.edit("tools/ends.py", |body| body.replace('\n', "\r\n"))?;
    let ran = check(&repo)?;
    let own = ran.own();
    assert_eq!(ran.result, Some(Outcome::Success), "{}", ran.said);
    assert_eq!(own.len(), 2, "{}", ran.said);
    assert!(
        own[0].starts_with("own-rules: web/moved.css not fully read (line"),
        "{}",
        own[0]
    );
    assert_eq!(own[1], old_line(3));
    Ok(())
}

#[test]
fn a_moved_file_with_a_part_that_its_base_also_could_not_read_does_not_block() -> Fine {
    let mut repo = ready("own-moved-torn")?;
    put(
        &repo,
        "app/lib/torn.dart",
        format!("{SPLIT}int broken() => (;\n"),
    )?;
    commit(&mut repo)?;
    git(
        &repo.root,
        &["mv", "app/lib/torn.dart", "app/lib/moved.dart"],
    )?;
    let ran = check(&repo)?;
    assert_eq!(ran.result, Some(Outcome::Success), "{}", ran.said);
    assert_eq!(ran.own().len(), 1, "{}", ran.said);
    Ok(())
}

#[test]
fn each_equal_line_is_reported_when_one_more_is_in_the_file_than_in_its_base() -> Fine {
    let mut repo = ready("own-copies")?;
    let call = "    return [re.match(\"a+\", part) for part in text]\n";
    let body = |names: &[&str]| {
        let calls = names
            .iter()
            .map(|name| format!("\ndef {name}(text):\n{call}"));
        "import re\n".to_owned() + &calls.collect::<String>()
    };
    put(
        &repo,
        "tools/match.py",
        body(&["one"]).replace("\"a+\"", "PATTERN"),
    )?;
    put(&repo, "tools/twice.py", body(&["one", "two"]))?;
    let other = body(&["one", "two"]).replace("import re\n", "import other as re\n");
    put(&repo, "tools/turned.py", other)?;
    commit(&mut repo)?;
    put(&repo, "tools/turned.py", body(&["one", "two"]))?;
    put(&repo, "tools/match.py", body(&["one", "two", "three"]))?;
    repo.edit("tools/twice.py", |old| {
        old.replace(
            "\ndef two(text):\n",
            "\ndef two(text):\n    text = text.strip()\n",
        )
    })?;
    let mut wanted = [4, 7, 10]
        .map(|line| regex_at("tools/match.py", line))
        .to_vec();
    wanted.extend([4, 7].map(|line| regex_at("tools/turned.py", line)));
    wanted.push(old_line(2));
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_second_check_of_the_same_state_takes_the_stored_answer_and_says_the_same() -> Fine {
    let mut repo = ready("own-stored")?;
    put(&repo, "tools/old.py", VALID)?;
    commit(&mut repo)?;
    repo.append("tools/old.py", "\nLIMIT = 1\n")?;
    put(&repo, "web/less.html", "<p>a < b</p>\n")?;
    for _ in 0..2 {
        let first = check(&repo)?;
        assert!(!first.own().is_empty(), "{}", first.said);
        let stored = |repo: &Repo| -> Result<bool, Box<dyn Error>> {
            let record = repo.records(&["own-rules"])?.remove("own-rules");
            let evidence = record.ok_or("no record")?.evidence;
            Ok(matches!(
                evidence,
                hard_eng::record::Evidence::StoreHit { .. }
            ))
        };
        assert!(!stored(&repo)?);
        let written = evidence(&repo)?;
        let again = check(&repo)?;
        assert!(stored(&repo)?, "{}", again.said);
        assert_eq!(again.own(), first.own());
        assert_eq!((again.passed, again.result), (first.passed, first.result));
        assert_eq!(evidence(&repo)?, written);
        put(&repo, PLANTED[1].path, PLANTED[1].bad)?;
    }
    Ok(())
}

#[test]
fn a_test_that_waits_or_reads_the_real_clock_is_reported_in_the_test_files_of_a_project() -> Fine {
    let repo = ready("own-test-rules")?;
    put(
        &repo,
        "packages/shared/src/clock.test.ts",
        "import { expect, test } from \"bun:test\";\n\ntest(\"ends\", () => {\n  const start = Date.now();\n  expect(Date.now()).toBeGreaterThan(start);\n});\n",
    )?;
    put(
        &repo,
        "packages/app-one/test/page.test.ts",
        "import { test } from \"@playwright/test\";\n\ntest(\"opens\", async ({ page }) => {\n  await page.waitForTimeout(500);\n});\n",
    )?;
    put(
        &repo,
        "app/test/view_test.dart",
        "import 'package:flutter_test/flutter_test.dart';\n\nvoid main() {\n  testWidgets('opens', (tester) async {\n    final start = DateTime.now();\n    expect(start, isNotNull);\n  });\n}\n",
    )?;
    put(
        &repo,
        "app/integration_test/view_test.dart",
        "void main() {\n  testWidgets('opens', (tester) async {\n    await tester.pumpWidget(app);\n    await tester.pump(const Duration(seconds: 1));\n  });\n}\n",
    )?;
    put(
        &repo,
        "tests/test_page.py",
        "import time\nfrom playwright.sync_api import Page\n\ndef test_page(page: Page):\n    time.sleep(2)\n",
    )?;
    assert_own(
        &repo,
        &[
            at("packages/shared/src/clock.test.ts", 4, "real-clock-tests"),
            at("packages/shared/src/clock.test.ts", 5, "real-clock-tests"),
            at("packages/app-one/test/page.test.ts", 4, "fixed-waits-tests"),
            at("app/test/view_test.dart", 5, "real-clock-tests"),
            at(
                "app/integration_test/view_test.dart",
                4,
                "fixed-waits-tests",
            ),
            at("tests/test_page.py", 5, "fixed-waits-tests"),
        ],
        false,
    )
}

#[test]
fn the_rules_of_one_language_find_what_all_rules_find() -> Fine {
    let all = hard_eng::rules::Engine::embedded()?;
    for case in &PLANTED {
        let one = hard_eng::rules::Engine::embedded_for([case.path])?;
        let (found, _) = one.scan([(case.path, case.bad)])?.into_parts();
        let (wanted, _) = all.scan([(case.path, case.bad)])?.into_parts();
        assert!(!wanted.is_empty(), "{}", case.path);
        assert_eq!(found, wanted);
        assert!(one.ids().len() < all.ids().len(), "{}", case.path);
    }
    Ok(())
}

#[derive(Deserialize)]
struct Head {
    id: String,
    language: String,
    scope: Option<String>,
    facts: Option<String>,
}

#[derive(Deserialize)]
struct Bad {
    source: String,
    path: Option<String>,
    lines: Vec<u32>,
}

#[derive(Deserialize)]
struct Examples {
    bad: Vec<Bad>,
}

struct RuleFile {
    name: String,
    head: Head,
    bad: Vec<Bad>,
}

/// Each rule file that the program holds.
const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/rules.rs"));

fn rule_files() -> Result<Vec<RuleFile>, Box<dyn Error>> {
    let mut found = Vec::new();
    for (file, body) in FILES {
        let name = file.strip_suffix(".yml").ok_or("no rule file")?;
        let (head, examples) = body.split_once("\n---\n").ok_or("no examples")?;
        let read = |error| format!("{name}: {error}");
        found.push(RuleFile {
            name: name.to_owned(),
            head: ast_grep_config::from_str(head).map_err(|error| read(error.to_string()))?,
            bad: ast_grep_config::from_str::<Examples>(examples)
                .map_err(|error| read(error.to_string()))?
                .bad,
        });
    }
    found.sort_by(|one, other| one.name.cmp(&other.name));
    Ok(found)
}

/// Without elements the example is plain TypeScript.
fn is_whole(engine: &hard_eng::rules::Engine, source: &str) -> Result<bool, Box<dyn Error>> {
    let (_, partial) = engine.scan([("sample.ts", source)])?.into_parts();
    Ok(partial.is_empty())
}

/// Where the example lies in a project: its own path in a folder of its own, or a usual name for its scope.
fn place(
    engine: &hard_eng::rules::Engine,
    rule: &RuleFile,
    bad: &Bad,
    number: usize,
) -> Result<String, Box<dyn Error>> {
    let scope = rule.head.scope.as_deref();
    if matches!(scope, Some("workflow" | "pipeline")) {
        return Ok(format!(".github/workflows/{}-{number}.yml", rule.name));
    }
    let folder = format!("each/{}-{number}", rule.name.replace('.', "-"));
    if let Some(path) = &bad.path {
        return Ok(format!("{folder}/{path}"));
    }
    let end = match rule.head.language.to_ascii_lowercase().as_str() {
        "typescript" if scope == Some("jsx") => "tsx",
        "typescript" if is_whole(engine, &bad.source)? => "ts",
        "typescript" => "tsx",
        "javascript" if scope == Some("jsx") => "jsx",
        "javascript" => "js",
        "python" => "py",
        "dart" => "dart",
        "swift" => "swift",
        "rust" => "rs",
        other => return Err(format!("{}: no name for {other}", rule.name).into()),
    };
    Ok(match scope {
        Some("test" | "test-or-e2e") if end == "py" => format!("{folder}/tests/test_sample.py"),
        Some("test" | "test-or-e2e" | "journey") => format!("{folder}/tests/sample.test.{end}"),
        _ => format!("{folder}/src/sample.{end}"),
    })
}

type Lines = BTreeMap<(String, String), BTreeSet<u32>>;

fn reported(evidence: &Value) -> Result<Lines, Box<dyn Error>> {
    let mut lines = Lines::new();
    for one in evidence["findings"].as_array().ok_or("no findings")? {
        let word = |name: &str| one[name].as_str().map(str::to_owned).ok_or("no word");
        let line = u32::try_from(one["line"].as_u64().ok_or("no line")?)?;
        let places = lines.entry((word("file")?, word("rule")?)).or_default();
        places.insert(line);
    }
    Ok(lines)
}

fn not_read(evidence: &Value) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let mut names = BTreeSet::new();
    for one in evidence["rules_not_read"].as_array().ok_or("no list")? {
        assert!(one["why"].as_str().is_some_and(|why| !why.is_empty()));
        let rule = one["rule"].as_str().ok_or("no rule")?;
        for language in one["languages"].as_array().ok_or("no languages")? {
            names.insert(format!("{rule}.{}", language.as_str().ok_or("no word")?));
        }
    }
    Ok(names)
}

/// Bad examples of the rule for styling in a screen that give a part a place and no look.
const ONLY_PLACES: [&str; 13] = [
    "(0, x.jsx)(\"div\",{className:`pt-3`})",
    "<div className={clsx(\"flex\", isGrid && \"grid\")} />;",
    "<div className={`p-4 ${classes}`} />;",
    "const EdgeInsets.symmetric();",
    "const Padding();",
    "const a=\"p-4\"",
    "const list = ['block flex','inline flex','block grid','inline grid'];",
    "const value = 'me-4 p-1.5';",
    "Padding();",
    "new Padding();",
    "style = {width: 10};",
    "void f() { Padding(); Padding(); }",
    "void f(){ xs.map(EdgeInsets.all); }",
];

#[test]
fn check_reports_each_bad_example_of_every_rule_file_or_names_the_rule_as_not_read() -> Fine {
    let repo = ready("own-each-rule")?;
    let rules = rule_files()?;
    let engine = hard_eng::rules::Engine::embedded_for(["sample.ts"])?;
    let mut wanted = BTreeMap::new();
    let mut library = Vec::new();
    let mut free = Vec::new();
    for rule in &rules {
        let mut places = Lines::new();
        for (number, bad) in rule.bad.iter().enumerate() {
            if rule.head.facts.is_some() {
                let files: BTreeMap<String, String> = serde_json::from_str(&bad.source)?;
                for (path, body) in &files {
                    put(&repo, &format!("each/{}-{number}/{path}", rule.name), body)?;
                }
            } else {
                put(&repo, &place(&engine, rule, bad, number)?, &bad.source)?;
            }
            let path = match (&rule.head.facts, &bad.path) {
                (Some(_), Some(path)) => format!("each/{}-{number}/{path}", rule.name),
                _ => place(&engine, rule, bad, number)?,
            };
            // The job names a pattern only where a loop builds it again, but in Rust and Swift at each place.
            let is_free = rule.head.id == "hot-path-regex-in-function"
                && [".js", ".ts", ".dart", ".py"]
                    .iter()
                    .any(|end| path.ends_with(end));
            // The job leaves out a line that only places parts.
            let only_places = |line: u32| {
                let at = usize::try_from(line).unwrap_or(1).saturating_sub(1);
                let row = bad.source.lines().nth(at).unwrap_or_default();
                rule.head.id == "ui-screen-styling" && ONLY_PLACES.contains(&row.trim())
            };
            let lines: BTreeSet<u32> = bad.lines.iter().copied().collect();
            let lines: BTreeSet<u32> = lines
                .into_iter()
                .filter(|line| !is_free && !only_places(*line))
                .collect();
            if lines.is_empty() {
                free.push((path, rule.head.id.clone()));
                continue;
            }
            places.insert((path, rule.head.id.clone()), lines);
        }
        let is_loop_rule = rule.head.id == "hot-path-regex-in-function";
        assert!(
            !places.is_empty() || is_loop_rule,
            "{} has no bad example",
            rule.name
        );
        if rule.head.scope.as_deref() == Some("library") {
            let folders = places.keys().filter_map(|(path, _)| path.split('/').nth(1));
            library.extend(folders.map(|folder| format!("each/{folder}")));
        }
        wanted.insert(rule.name.as_str(), places);
    }
    library.sort_unstable();
    library.dedup();
    let screens = serde_json::json!({
        "schema_version": 1,
        "deploy_units": [],
        "screens": {"pages": ["each"], "library": library},
    });
    put(&repo, "hard-eng.json", screens.to_string())?;
    check(&repo)?;
    let evidence = evidence(&repo)?;
    let (found, named) = (reported(&evidence)?, not_read(&evidence)?);
    for place in &free {
        assert_eq!(found.get(place), None, "the job leaves it out: {place:?}");
    }
    let mut silent = Vec::new();
    let mut unread = BTreeSet::new();
    for (name, places) in wanted {
        if places.is_empty() {
            continue;
        }
        let lost = places
            .iter()
            .filter(|(place, lines)| found.get(place) != Some(lines))
            .collect::<Vec<_>>();
        if lost.len() == places.len() && !places.keys().any(|place| found.contains_key(place)) {
            unread.insert(name.to_owned());
        } else {
            silent.extend(lost.into_iter().map(|((path, _), lines)| {
                let got = found.get(&(
                    path.clone(),
                    name.split('.').next().unwrap_or(name).to_owned(),
                ));
                format!("{path}: wanted {lines:?}, got {got:?}")
            }));
        }
    }
    assert_eq!(unread, named, "a rule that check never runs must be named");
    assert_eq!(silent, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_file_by_hand_that_a_change_makes_too_long_blocks_and_an_old_or_written_one_does_not() -> Fine {
    const FILE: &str = "scripts/long.py";
    const SHELL: &str = "scripts/long.sh";
    let rows = |start: &str, count: usize| start.to_owned() + &"x = 1\n".repeat(count);
    let mut repo = ready("own-rules-long")?;
    put(&repo, FILE, rows("", 1_000))?;
    commit(&mut repo)?;
    let over = |path: &str, line: usize| format!("{path}:{line} file-length (own-rules)");

    let long = |repo: &Repo| -> Result<Vec<String>, Box<dyn Error>> {
        let mut found = check(repo)?.own();
        found.retain(|line| line.contains("file-length"));
        Ok(found)
    };

    put(&repo, FILE, rows("", 1_001))?;
    put(&repo, SHELL, rows("", 1_001))?;
    put(&repo, "scripts/just.py", rows("", 1_000))?;
    put(&repo, "scripts/last.py", rows("", 1_000) + "x = 2")?;
    put(&repo, "scripts/data.txt", rows("", 1_001))?;
    put(
        &repo,
        "scripts/made.py",
        rows("# Code generated by a tool. DO NOT EDIT.\n", 1_001),
    )?;
    let last = over("scripts/last.py", 1_001);
    assert_eq!(long(&repo)?, [last, over(FILE, 1_001), over(SHELL, 1_001)]);
    for path in ["app/ios/long.swift", "tool/long.rs"] {
        put(&repo, path, "let x = 1;\n".repeat(1_001))?;
        assert!(long(&repo)?.contains(&over(path, 1_001)), "{path}");
        fs::remove_file(repo.root.join(path))?;
    }

    put(
        &repo,
        ".gitattributes",
        "scripts/l*.* linguist-generated=true\n",
    )?;
    assert_eq!(long(&repo)?, Vec::<String>::new());
    fs::remove_file(repo.root.join(".gitattributes"))?;

    commit(&mut repo)?;
    put(&repo, FILE, rows("", 1_200))?;
    fs::rename(repo.root.join(SHELL), repo.root.join("scripts/moved.sh"))?;
    assert_eq!(long(&repo)?, Vec::<String>::new());
    put(&repo, FILE, rows("", 2_001))?;
    assert_eq!(long(&repo)?, [over(FILE, 2_001)]);

    const WIDE: &str = "packages/shared/src/wide.ts";
    const TYPES: &str = "packages/shared/src/database.types.ts";
    let calls = |count: usize| "f(1);f(2);\n".repeat(count);
    put(&repo, FILE, rows("", 1_001))?;
    put(&repo, WIDE, calls(600))?;
    commit(&mut repo)?;
    put(&repo, WIDE, "f(1);\nf(2);\n".repeat(600) + "f(3);\n")?;
    let types = "export type Json =\n  | string\n\nexport type Database = {\n";
    put(
        &repo,
        TYPES,
        types.to_owned() + &"  a: string;\n".repeat(1_100) + "};\n",
    )?;
    put(&repo, ".pnp.cjs", rows("", 1_100))?;
    assert_eq!(long(&repo)?, Vec::<String>::new());
    put(&repo, WIDE, "f(1);\n".repeat(2_001))?;
    assert_eq!(long(&repo)?, [over(WIDE, 2_001)]);
    Ok(())
}

#[test]
fn a_test_that_waits_real_seconds_is_a_finding_of_check_and_one_with_a_fake_of_that_wait_is_not()
-> Fine {
    let repo = ready("own-real-waits")?;
    let head = "import { test } from \"bun:test\";\n";
    let waits = format!("{head}test(\"a\", async () => {{\n  await Bun.sleep(2000);\n}});\n");
    let faked = format!(
        "{head}test(\"a\", async () => {{\n  jest.useFakeTimers();\n  await new Promise((r) => setTimeout(r, 5000));\n}});\n"
    );
    put(&repo, "packages/shared/src/waits.test.ts", waits)?;
    put(&repo, "packages/shared/src/faked.test.ts", faked)?;
    // freezegun fakes the date, not the wait.
    let frozen =
        "import time\nfrom freezegun import freeze_time\n\n\ndef test_a():\n    time.sleep(3)\n";
    put(&repo, "tests/test_frozen.py", frozen)?;
    let wanted = [
        at("packages/shared/src/waits.test.ts", 3, "real-second-waits"),
        at("tests/test_frozen.py", 6, "real-second-waits"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_patched_sleep_of_one_python_test_leaves_the_wait_of_another_a_finding_of_check() -> Fine {
    let repo = ready("own-patched-waits")?;
    let tests = [
        "import asyncio",
        "import time",
        "from unittest import mock",
        "",
        "",
        "@mock.patch(\"time.sleep\")",
        "def test_retry(sleep):",
        "    time.sleep(3)",
        "",
        "",
        "@mock.patch.object(asyncio, \"sleep\")",
        "async def test_polls(sleep):",
        "    await asyncio.sleep(3)",
        "",
        "",
        "def test_slow():",
        "    time.sleep(3)",
        "",
        "",
        "async def test_idle():",
        "    await asyncio.sleep(3)",
        "",
        "",
        "def test_block():",
        "    with mock.patch(\"time.sleep\"):",
        "        time.sleep(3)",
    ];
    put(&repo, "tests/test_waits.py", tests.join("\n") + "\n")?;
    let wanted = [
        at("tests/test_waits.py", 17, "real-second-waits"),
        at("tests/test_waits.py", 21, "real-second-waits"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_python_wait_of_a_helper_thread_or_a_fake_server_is_no_finding_and_a_test_method_wait_is()
-> Fine {
    let repo = ready("own-helper-waits")?;
    let tests = [
        "import threading",
        "import time",
        "",
        "",
        "def test_timed():",
        "    def later():",
        "        time.sleep(1)",
        "    threading.Thread(target=later).start()",
        "",
        "",
        "class SlowApp:",
        "    def slow(self):",
        "        time.sleep(10)",
        "",
        "",
        "class TestWaits:",
        "    def test_slow(self):",
        "        time.sleep(2)",
        "",
        "",
        "def pause():",
        "    time.sleep(3)",
        "",
        "",
        "class WaitCase(unittest.TestCase):",
        "    def test_slow(self):",
        "        time.sleep(2)",
        "",
        "",
        "def test_direct():",
        "    def later():",
        "        time.sleep(3)",
        "",
        "    later()",
        "",
        "",
        "def test_served():",
        "    def answer():",
        "        time.sleep(3)",
        "",
        "    serve(answer)",
        "",
        "",
        "class ApiBase(unittest.TestCase):",
        "    pass",
        "",
        "",
        "class LoginTests(ApiBase):",
        "    def test_slow(self):",
        "        time.sleep(2)",
        "",
        "    def test_direct(self):",
        "        def later():",
        "            time.sleep(3)",
        "",
        "        later()",
        "",
        "    def slow(self):",
        "        time.sleep(4)",
    ];
    put(&repo, "tests/test_helpers.py", tests.join("\n") + "\n")?;
    let wanted = [
        at("tests/test_helpers.py", 18, "real-second-waits"),
        at("tests/test_helpers.py", 22, "real-second-waits"),
        at("tests/test_helpers.py", 27, "real-second-waits"),
        at("tests/test_helpers.py", 32, "real-second-waits"),
        at("tests/test_helpers.py", 50, "real-second-waits"),
        at("tests/test_helpers.py", 54, "real-second-waits"),
    ];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_fake_clock_of_one_test_leaves_the_wait_of_another_a_finding_of_check() -> Fine {
    let repo = ready("own-faked-waits")?;
    let script = [
        "import { afterEach, describe, test, vi } from \"vitest\";",
        "afterEach(() => vi.useRealTimers());",
        "test(\"faked\", async () => {",
        "  vi.useFakeTimers();",
        "  await new Promise((resolve) => setTimeout(resolve, 3000));",
        "});",
        "test(\"real\", async () => {",
        "  await new Promise((resolve) => setTimeout(resolve, 3000));",
        "});",
        "describe(\"faked block\", () => {",
        "  beforeEach(() => {",
        "    vi.useFakeTimers();",
        "  });",
        "  afterEach(() => {",
        "    vi.useRealTimers();",
        "  });",
        "  test(\"covered\", async () => {",
        "    await new Promise((resolve) => setTimeout(resolve, 3000));",
        "  });",
        "  test(\"back\", async () => {",
        "    vi.useRealTimers();",
        "    await new Promise((resolve) => setTimeout(resolve, 3000));",
        "  });",
        "});",
        "describe(\"one test of a block\", () => {",
        "  it(\"faked\", () => {",
        "    vi.useFakeTimers();",
        "  });",
        "  it(\"real\", async () => {",
        "    await new Promise((resolve) => setTimeout(resolve, 3000));",
        "  });",
        "});",
        "test(\"before and after\", async () => {",
        "  vi.useFakeTimers();",
        "  await new Promise((resolve) => setTimeout(resolve, 3000));",
        "  vi.useRealTimers();",
        "  await new Promise((resolve) => setTimeout(resolve, 3000));",
        "});",
    ];
    let whole = [
        "beforeAll(() => {",
        "  jest.useFakeTimers();",
        "});",
        "test(\"a\", async () => {",
        "  await new Promise((resolve) => setTimeout(resolve, 3000));",
        "});",
    ];
    let dart = [
        "void main() {",
        "  testWidgets('faked', (tester) async {",
        "    await Future.delayed(const Duration(seconds: 2));",
        "  });",
        "  test('zone', () {",
        "    fakeAsync((async) {",
        "      Future.delayed(const Duration(seconds: 2));",
        "    });",
        "  });",
        "  test('real', () async {",
        "    await Future.delayed(const Duration(seconds: 2));",
        "  });",
        "}",
    ];
    for end in ["ts", "js"] {
        let path = format!("packages/shared/src/clock.test.{end}");
        put(&repo, &path, script.join("\n") + "\n")?;
        let path = format!("packages/shared/src/whole.test.{end}");
        put(&repo, &path, whole.join("\n") + "\n")?;
    }
    put(&repo, "test/clock_test.dart", dart.join("\n") + "\n")?;
    let mut wanted = vec![at("test/clock_test.dart", 11, "real-second-waits")];
    for end in ["ts", "js"] {
        let path = format!("packages/shared/src/clock.test.{end}");
        wanted.extend([8, 22, 30, 37].map(|line| at(&path, line, "real-second-waits")));
    }
    assert_own(&repo, &wanted, false)
}

#[test]
fn journeys_that_run_in_order_on_left_data_are_a_finding_of_check() -> Fine {
    let repo = ready("own-serial-journeys")?;
    let journeys = "import { test } from \"@playwright/test\";\n\ntest.describe.serial(\"orders\", () => {\n  test(\"adds\", async ({ page }) => {\n    await page.goto(\"/orders\");\n  });\n});\n";
    put(&repo, "e2e/orders.spec.ts", journeys)?;
    let own = "import { test } from \"@playwright/test\";\n\ntest.describe(\"orders\", () => {\n  test(\"adds\", async ({ page }) => {\n    await page.goto(\"/orders\");\n  });\n});\n";
    put(&repo, "e2e/own.spec.ts", own)?;
    let wanted = [at("e2e/orders.spec.ts", 3, "journeys-share-data")];
    assert_own(&repo, &wanted, false)
}

#[test]
fn a_python_unit_test_that_depends_on_another_is_no_journey() -> Fine {
    let repo = ready("own-python-depends")?;
    let unit = "import pytest\n\n\n@pytest.mark.dependency()\ndef test_add():\n    assert 1 + 1 == 2\n\n\n@pytest.mark.dependency(depends=[\"test_add\"])\ndef test_add_again():\n    assert 2 + 2 == 4\n";
    put(&repo, "tests/test_calc.py", unit)?;
    let journey = "import pytest\nfrom playwright.sync_api import Page\n\n\n@pytest.mark.dependency(depends=[\"test_sign_up\"])\ndef test_buy(page: Page):\n    page.goto(\"/buy\")\n";
    put(&repo, "tests/test_shop.py", journey)?;
    let wanted = [at("tests/test_shop.py", 5, "journeys-share-data")];
    assert_own(&repo, &wanted, false)
}
