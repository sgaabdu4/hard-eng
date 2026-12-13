"""The forms that switch a check off, each split so that this file holds none."""

SWITCHES = [
    ("app.py", "x = 1  # no" + "qa: E501\n", "# no" + "qa"),
    ("app.py", "x = 1  # type:" + " ignore\n", "# type:" + " ignore"),
    ("app.py", "x = 1  # pyrefly:" + " ignore\n", "# pyrefly:" + " ignore"),
    ("app.py", "x = 1  # pyright:" + " ignore\n", "# pyright:" + " ignore"),
    ("app.py", "x = 1  # pylint:" + " disable=x\n", "# pylint:" + " disable"),
    ("app.py", "x = 1  # pragma:" + " no cover\n", "# pragma:" + " no cover"),
    ("t.py", "@pytest.mark." + "skip\ndef t(): ...\n", "pytest.mark." + "skip"),
    ("t.py", "@pytest.mark." + "skipif(a)\ndef t(): ...\n", "pytest.mark." + "skipif"),
    ("t.py", "@pytest.mark." + "xfail\ndef t(): ...\n", "pytest.mark." + "xfail"),
    (
        "t.py",
        "pytestmark = pytest.mark." + "skip(reason='x')\n",
        "pytest.mark." + "skip",
    ),
    ("t.py", "pytestmark = mark." + "skip(reason='x')\n", "mark." + "skip"),
    ("t.py", "pytest." + "skip('x')\n", "pytest." + "skip("),
    ("t.py", "pytest." + "xfail('x')\n", "pytest." + "xfail("),
    ("a.ts", "// eslint-" + "disable-next-line\nf();\n", "eslint-" + "disable"),
    ("a.ts", "// @ts-" + "ignore\nf();\n", "@ts-" + "ignore"),
    ("a.tsx", "// @ts-expect-" + "error\nf();\n", "@ts-expect-" + "error"),
    ("a.mjs", "// @ts-no" + "check\n", "@ts-no" + "check"),
    ("a.js", "// biome-" + "ignore lint: x\nf();\n", "biome-" + "ignore"),
    ("a.test.ts", "describe." + "only('s', () => {});\n", "describe." + "only("),
    ("a.test.js", "it." + "skip('s', () => {});\n", "it." + "skip("),
    ("a.test.js", "x" + "it('s', () => {});\n", "x" + "it("),
    ("a.test.js", "f" + "describe('s', () => {});\n", "f" + "describe("),
    ("a.js", "/* istanbul " + "ignore next */\nf();\n", "/* istanbul " + "ignore"),
    ("a.js", "/* c8 " + "ignore next */\nf();\n", "/* c8 " + "ignore"),
    ("a.js", "/* v8 " + "ignore next */\nf();\n", "/* v8 " + "ignore"),
    ("lib/a.dart", "// ig" + "nore: unused_import\n", "// ig" + "nore:"),
    ("lib/a.dart", "// ig" + "nore_for_file: x\n", "// ig" + "nore_for_file:"),
    ("test/a_test.dart", "test('t', () {}, ski" + "p: true);\n", "ski" + "p:"),
    (
        "test/a_test.dart",
        "group('t', () {}, ski" + "p: 'later');\n",
        "ski" + "p:",
    ),
    ("test/a_test.dart", "@Sk" + "ip('why')\nlibrary a;\n", "@Sk" + "ip("),
    ("src/lib.rs", "#[al" + "low(dead_code)]\nfn a() {}\n", "#[al" + "low("),
    ("src/lib.rs", "#![al" + "low(unused)]\n", "#![al" + "low("),
    ("src/lib.rs", "#[ex" + "pect(dead_code)]\nfn a() {}\n", "#[ex" + "pect("),
    ("src/lib.rs", "#![ex" + "pect(unused)]\n", "#![ex" + "pect("),
    (
        "src/lib.rs",
        "#[cfg_attr(test, al" + "low(dead_code))]\nfn a() {}\n",
        "#[cfg_attr(test, al" + "low(",
    ),
    (
        "src/lib.rs",
        "#[cfg_attr(test, ex" + "pect(dead_code))]\nfn a() {}\n",
        "#[cfg_attr(test, ex" + "pect(",
    ),
    ("tests/it.rs", "#[ig" + "nore]\nfn a() {}\n", "#[ig" + "nore"),
    ("tests/it.rs", "#[ig" + 'nore = "slow"]\nfn a() {}\n', "#[ig" + "nore"),
    ("app.py", "x = 1  # no" + "semgrep\n", "no" + "semgrep"),
    ("deploy.sh", "curl x  # no" + "sem\n", "no" + "sem"),
    ("a.ts", "const k = 'x'; // gitleaks" + ":allow\n", "gitleaks" + ":allow"),
    ("config.yml", "key: x  # gitleaks" + ":allow\n", "gitleaks" + ":allow"),
    (
        "app/.gitleaksignore",
        "abc:config.yml:generic-api-key:1\n",
        "abc:config.yml:generic-api-key:1",
    ),
    ("app/.semgrepignore", "src/\n", "src/"),
    ("t.py", "@unittest." + "skip('x')\ndef t(): ...\n", "unittest." + "skip"),
    ("t.py", "@unittest." + "skipIf(a, 'x')\ndef t(): ...\n", "unittest." + "skipIf"),
    (
        "t.py",
        "@unittest." + "expectedFailure\ndef t(): ...\n",
        "unittest." + "expectedFailure",
    ),
    ("t.py", "        self.skip" + "Test('x')\n", "skip" + "Test("),
    ("t.py", "np = pytest.import" + "orskip('numpy')\n", "import" + "orskip("),
    ("t.py", "__test__ " + "= False\n", "__test__ " + "= False"),
    ("t.py", "    raise unittest" + ".SkipTest('x')\n", "unittest" + ".SkipTest"),
    ("t.py", "@sk" + "ip('x')\ndef t(): ...\n", "@sk" + "ip("),
    ("t.py", "    raise Ski" + "pTest('x')\n", "raise Ski" + "pTest"),
    (
        "t.py",
        "from pytest import fixture, ski" + "p\n",
        "from pytest import fixture, ski" + "p",
    ),
    ("t.py", "from pytest import xf" + "ail\n", "from pytest import xf" + "ail"),
    (
        "t.py",
        "from pytest import import" + "orskip\n",
        "from pytest import import" + "orskip",
    ),
    ("a.test.ts", "const slow = ci ? test : test." + "skip;\n", "test." + "skip"),
    ("a.test.ts", "const slow = ci ? it : it." + "skip;\n", "it." + "skip"),
    (
        "a.test.ts",
        "const d = ci ? describe : describe." + "skip;\n",
        "describe." + "skip",
    ),
    ("a.test.ts", "it." + "skip.each([1])('s', () => {});\n", "it." + "skip."),
    ("a.test.ts", "test." + "skipIf(ci)('s', () => {});\n", "test." + "skipIf("),
    ("a.spec.ts", "test." + "fixme('s', () => {});\n", "test." + "fixme("),
    ("a.spec.ts", "test." + "fail();\n", "test." + "fail("),
    ("a.spec.ts", "test." + "fail('s', async () => {});\n", "test." + "fail("),
    ("a.test.js", "x" + "test('s', () => {});\n", "x" + "test("),
    ("a.test.js", "test('s', { ski" + "p: true }, () => {});\n", "ski" + "p: true"),
    ("a.test.js", "test('s', { ski" + "p: 'later' }, () => {});\n", "ski" + "p: '"),
    ("a.test.js", "test('s', { on" + "ly: true }, () => {});\n", "on" + "ly: true"),
    ("test/a_test.dart", "test('t', () {}, so" + "lo: true);\n", "so" + "lo:"),
    ("lib/a.dart", "f(); // coverage:" + "ignore-line\n", "coverage:" + "ignore-"),
    (
        "ios/RunnerTests/ATests.swift",
        "@Test(.enab" + "led(if: false)) func a() {}\n",
        ".enab" + "led(if: false)",
    ),
    ("src/a.ts", "// jscpd:" + "ignore-start\n", "jscpd:" + "ignore"),
    ("src/a.ts", "// fallow-" + "ignore-next-line\n", "fallow-" + "ignore"),
    (
        "src/a.ts",
        "// fallow-" + "override-threshold-next-line maxCognitive=40 -- reason\n",
        "// fallow-" + "override-threshold-next-line maxCognitive=",
    ),
    (
        "src/a.ts",
        "// fallow-" + "override-threshold-next-line ,maxCognitive=40 -- reason\n",
        "// fallow-" + "override-threshold-next-line ,maxCognitive=",
    ),
    (
        "src/a.ts",
        "/** fallow-" + "override-threshold-next-line maxCognitive=40 -- reason */\n",
        "/** fallow-" + "override-threshold-next-line maxCognitive=",
    ),
    ("build.sh", "# shellcheck " + "disable=SC2086\n", "shellcheck " + "disable="),
    (
        "build.sh",
        "# shellcheck " + "source=/dev/null\n",
        "shellcheck " + "source=/dev/null",
    ),
    (
        "build.sh",
        "# shellcheck " + "source=nowhere.sh\n",
        "shellcheck " + "source=nowhere.sh",
    ),
    ("build.sh", "# shellcheck " + "shell=ksh\n", "shellcheck " + "shell="),
    (
        "build.sh",
        "# shellcheck enable=require-variable-braces " + "source=/dev/null\n",
        "shellcheck enable=require-variable-braces " + "source=/dev/null",
    ),
    (
        ".github/workflows/ci.yml",
        "      - uses: a/b@v1 # zizmor: " + "ignore[unpinned-uses]\n",
        "zizmor: " + "ignore",
    ),
    (
        ".gitleaks.toml",
        "paths = ['''tests/fixtures''']\n",
        "paths = ['''tests/fixtures''']",
    ),
]

RUFF_FORMS = [
    ("# NO" + "QA", "# NO" + "QA"),
    ("# No" + "QA: E501", "# No" + "QA"),
    ("# ruff: no" + "qa", "# ruff: no" + "qa"),
    ("# ruff: no" + "qa: E501", "# ruff: no" + "qa"),
    ("# flake8: no" + "qa", "# flake8: no" + "qa"),
    ("# flake8: NO" + "QA", "# flake8: NO" + "QA"),
    ("# ruff: ig" + "nore[E501]", "# ruff: ig" + "nore["),
    ("# ruff: file-ig" + "nore[E501]", "# ruff: file-ig" + "nore["),
    ("# ruff: dis" + "able[E501]", "# ruff: dis" + "able["),
    ("# isort: sk" + "ip_file", "# isort: sk" + "ip_file"),
    ("# isort: sk" + "ip", "# isort: sk" + "ip"),
    ("# isort: o" + "ff", "# isort: o" + "ff"),
    ("# ruff: isort: sk" + "ip_file", "# ruff: isort: sk" + "ip_file"),
    ("# ruff: isort: o" + "ff", "# ruff: isort: o" + "ff"),
    ("# fmt: o" + "ff", "# fmt: o" + "ff"),
    ("# fmt: sk" + "ip", "# fmt: sk" + "ip"),
    ("# yapf: dis" + "able", "# yapf: dis" + "able"),
]

RETRY_FORMS = [
    ("tests/api.test.ts", "}, { re" + "try: 3 });\n", "re" + "try:"),
    (
        "tests/test_api.py",
        "@pytest.mark.fl" + "aky(reruns=5)\ndef t(): ...\n",
        "mark.fl" + "aky",
    ),
    ("test/api_test.dart", "@Re" + "try(3)\nvoid main() {}\n", "@Re" + "try("),
    ("test/api_test.dart", "}, re" + "try: 2);\n", "re" + "try:"),
    ("test/api_test.dart", "test('x', () async {}, re" + "try: 2);\n", "re" + "try:"),
    ("test/api_test.dart", "  re" + "try: 2,\n", "re" + "try:"),
    (
        "test/api_test.dart",
        'test("works", () => expect(value, isTrue), re' + "try: 2);\n",
        "re" + "try:",
    ),
    (
        "src/sum.test.ts",
        "it('x', () => expect(a).toBe(1), { re" + "try: 2 })\n",
        "re" + "try:",
    ),
    (
        "test/api_test.dart",
        "test('x', () => expect(find.text(label(1)), findsOneWidget), re"
        + "try: 2);\n",
        "re" + "try:",
    ),
    (
        "test/api_test.dart",
        "testWidgets('x', (t) async => expect(find.byType(A), findsOneWidget), re"
        + "try: 3);\n",
        "re" + "try:",
    ),
    (
        "src/sum.test.ts",
        "it('x', async () => { expect(await load()).toBe(1) }, { re" + "tries: 2 })\n",
        "re" + "tries:",
    ),
    (
        "test/api_test.dart",
        "test('x', () { foo(re" + "try: 1); }, re" + "try: 2);\n",
        "re" + "try:",
    ),
    (
        "test/api_test.dart",
        "testWidgets('x', (tester) async {}, re" + "try: 3);\n",
        "re" + "try:",
    ),
    (
        "src/sum.test.ts",
        "describe('x', { re" + "tries: 2 }, () => {});\n",
        "re" + "tries:",
    ),
    (
        "src/sum.test.ts",
        "test('x', { re" + "try: 3 }, async () => {});\n",
        "re" + "try:",
    ),
    (
        "src/sum.test.ts",
        "test('adds', { re" + "try: 3 }, () => {});\n",
        "re" + "try:",
    ),
    (
        "e2e/login.spec.ts",
        "test.describe.configure({ re" + "tries: 2 });\n",
        "re" + "tries:",
    ),
    ("src/sum.test.js", "jest.re" + "tryTimes(3);\n", "jest.re" + "tryTimes("),
    (
        "playwright.config.ts",
        "  re" + "tries: process.env.CI ? 2 : 0,\n",
        "re" + "tries:",
    ),
    ("bunfig.toml", "re" + "try = 3\n", "re" + "try"),
    ("pyproject.toml", 'addopts = "--re' + 'runs 3"\n', "--re" + "runs"),
    ("pytest.ini", "re" + "runs = 2\n", "re" + "runs"),
    ("pytest.ini", "re" + "runs: 2\n", "re" + "runs"),
    ("pytest.toml", "re" + "runs = 2\n", "re" + "runs"),
    (".pytest.toml", 'addopts = ["--re' + 'runs", "3"]\n', "--re" + "runs"),
    (".pytest.ini", "re" + "runs = 2\n", "re" + "runs"),
    ("pytest.ini", "addopts = -q --re" + "tries 2\n", "--re" + "tries"),
    ("pyproject.toml", 'addopts = ["--re' + 'tries", "10"]\n', "--re" + "tries"),
    ("packages/web/vitest.config.ts", "  re" + "try: 2,\n", "re" + "try:"),
    ("pkgs/a/dart_test.yaml", "re" + "try: 3\n", "re" + "try"),
    (
        "conftest.py",
        "metafunc.add_marker(pytest.mark.fl" + "aky(reruns=1))\n",
        "mark.fl" + "aky",
    ),
    ("hard-eng.gates.json", '"--re' + 'try",\n', "--re" + "try"),
    ("hard-eng.gates.json", '"--re' + 'runs=3",\n', "--re" + "runs"),
    ("package.json", '"--re' + 'tries=2",\n', "--re" + "tries"),
    (
        "src/sum.test.ts",
        "test.describe.configure({ re" + "tries: process.env.CI ? 2 : 0 });\n",
        "re" + "tries:",
    ),
    ("vitest.e2e.config.ts", "  re" + "try: 2,\n", "re" + "try:"),
    ("vitest.unit.config.mts", "  re" + "try: 2,\n", "re" + "try:"),
    ("playwright.ct.config.ts", "  re" + "tries: 2,\n", "re" + "tries:"),
    ("jest.e2e.config.js", "  re" + "tries: 2,\n", "re" + "tries:"),
    ("package.json", '"test": "vitest run --re' + 'try 3"\n', "--re" + "try"),
    ("ios/App.xctestplan", '"re' + 'tryOnFailure"\n', "re" + "tryOnFailure"),
]

RETRY_PASSES = [
    ("src/api.ts", "const c = ky.create({ re" + "try: 3 });\n"),
    ("src/app.py", "re" + "tries = 3\n"),
    ("pyproject.toml", "re" + "tries = 0\n"),
    ("tests/stream.test.ts", "const s = sse({ re" + "try: 1000 });\n"),
    ("tests/api.test.ts", "}, { re" + "try: 0 });\n"),
    ("tests/api.test.ts", "const c = makeClient({ re" + "try: false });\n"),
    ("tests/api.test.ts", "const c = makeClient({ re" + "try: () => null });\n"),
    ("test/state_test.dart", "  re" + "try: (_, _) => null,\n"),
    ("test/handler_test.dart", "  re" + "try: true,\n"),
    ("test/plan_test.dart", "  'allocation, re" + "try: $retry, state: $state',\n"),
    ("test/plan_test.dart", "  re" + "try: 0,\n"),
    (
        "test/drain_test.dart",
        "  expect((await harness.drain()).data, _drained(sent: 1, re" + "try: 1));\n",
    ),
    (
        "test/drain_test.dart",
        "  expect((await harness.drain()).data, _drained(re" + "try: 1));\n",
    ),
    ("test/result_test.dart", "final r = Result(sent: 1, re" + "try: 2);\n"),
    ("test/result_test.dart", "final a = foo(1); bar(re" + "try: 1);\n"),
    ("test/result_test.dart", "expect(policy(re" + "try: 2).count, 2);\n"),
    ("tests/client.test.ts", "const client = makeClient({ re" + "try: 3 });\n"),
    ("tests/send.test.ts", "await send(job, { re" + "tries: 2 });\n"),
    ("tests/api.test.ts", "test('x', { re" + "try: false }, () => {});\n"),
    ("playwright.config.ts", "  re" + "tries: 0,\n"),
    ("vite.config.ts", "  plugins: [],\n  re" + "tries: 0,\n"),
    ("hard-eng.gates.json", '"--re' + 'tries=0",\n'),
    ("pyproject.toml", "[tool.other]\nre" + "tries = 3\n"),
    ("pytest.ini", "[pytest]\naddopts = --re" + "tries 0\n"),
    ("pytest.ini", "[pytest]\naddopts = -q --re" + "tries=0\n"),
    ("pyproject.toml", 'addopts = ["--re' + 'tries", "0"]\n'),
    (
        "pyproject.toml",
        "[tool.pytest.ini_options]\naddopts = [\n    '--re" + "tries', '0',\n]\n",
    ),
    ("pytest.toml", "    --re" + "tries 0\n"),
    (
        "pyproject.toml",
        "[tool.pytest.ini_options]\nminversion = '8'\n[tool.other]\nre" + "tries = 3\n",
    ),
    ("package.json", '"fetch": "curl --re' + 'try 3"\n'),
    ("docs/guide.md", "Set the re" + "try count and mark the fl" + "aky tests.\n"),
    ("tests/test_api.py", "name = 'fl" + "aky'\n"),
]

INI_LINES = "addopts =\n    -q\n    --re" + "tries 2\n"
LIST_LINES = 'addopts = [\n    "-q",\n    "--re' + 'tries",\n    "2",\n]\n'
OTHER_TABLE = "[tool.pytest.ini_options]\nminversion = '8'\n[tool.other]\n"

RETRY_LINES = [
    ("pytest.ini", "[pytest]\n" + INI_LINES, 5),
    (".pytest.ini", "[pytest]\n" + INI_LINES, 5),
    ("tox.ini", "[pytest]\n" + INI_LINES, 5),
    ("setup.cfg", "[tool:pytest]\n" + INI_LINES, 5),
    ("pyproject.toml", "[tool.pytest.ini_options]\n" + LIST_LINES, 5),
    ("pyproject.toml", "[tool.pytest]\n" + LIST_LINES, 5),
    ("pytest.toml", "[pytest]\n" + LIST_LINES, 5),
    (".pytest.toml", "[pytest]\n" + LIST_LINES, 5),
    ("pytest.toml", LIST_LINES, None),
    ("pyproject.toml", "[tool.other]\n" + LIST_LINES, None),
    ("pyproject.toml", OTHER_TABLE + LIST_LINES, None),
    ("tox.ini", "[testenv]\n" + INI_LINES, None),
]

TEST_FLAGS = [
    ("class TestDouble:\n    __test__ " + "= False\n", None),
    ("class TestA:\n    __test__ " + "= False\n\n    def test_a(self): ...\n", 2),
    ("class TestA:\n    def test_a(self): ...\n\n    __test__ " + "= False\n", 4),
    (
        "class TestDouble:\n    __test__ "
        + "= False\n\n\nclass TestB:\n    def test_b(self): ...\n",
        None,
    ),
    ("def test_a(): ...\n\n\nclass Helper:\n    __test__ " + "= False\n", None),
]

COMMENT_BLOCKS = [
    ("app.py", "x = 1\n# first\n# second\n", 2),
    ("app.py", "# one why\nx = 1  # trailing\ny = 2  # trailing\n", None),
    ("app.py", 'DOC = """\n# heading\n# another\n"""\n', None),
    ("app.py", "# no" + "qa: E501\n# pyright: basic\nx = 1\n", None),
    ("app.py", "def f(:\n# broken\n# syntax\n", 2),
    ("lib/app.dart", "/// Adds.\n/// Twice.\nint add() => 1;\n", 1),
    ("src/app.ts", "/* one */\nconst a = 1;\n", None),
    ("src/app.ts", "const a = 1;\n/*\n * why\n */\n", None),
    ("src/app.ts", "/**\n * Explains.\n *\n * Again.\n */\n", 2),
    ("src/app.js", "/**\n * @param {string} p\n * @returns {number}\n */\n", None),
    ("src/lib.rs", "/// # Errors\n///\n/// Fails on I/O.\npub fn f() {}\n", None),
    ("src/lib.rs", "/// Reads.\n///\n/// # Errors\n/// Fails on I/O.\n", 1),
    ("app.py", "# why\n# no" + "qa: E501\n# more why\n", 1),
    (
        "src/app.ts",
        "// eslint-" + "disable-next-line\n// @ts-expect-" + "error\nf();\n",
        None,
    ),
    ("src/app.ts", "const list = `\n* bullet\n* bullet\n`;\n", None),
    ("src/app.tsx", "const v = <p>You're in.</p>;\n// first\n// second\n", 2),
    ("run.sh", "#!/bin/sh\n# one why\necho\n", None),
    ("run.sh", "echo\n# first\n# second\n", 2),
    ("NOTES.md", "# a\n# b\n", None),
    ("src/app.ts", "const t = `\n// data\n// lines\n`;\n", None),
    ("src/app.ts", "const n = 1; /* why\ncontinued\n*/\n", 1),
    ("src/app.ts", "const x = 1; /*\n * One reason.\n */ const y = 2;\n", None),
    ("src/app.ts", "const t = `\\`\n// data\n// lines\n`;\n", None),
    ("run.sh", "x=$((1 << n))\n# first\n# second\n", 2),
    ("run.sh", 'echo "cat <<EOF"\n# first\n# second\n', 2),
    ("src/app.js", 'const p = /[/*]/;\nconst v = 1;\nconst e = "*/";\n', None),
    ("src/app.ts", "const r = a / b;\n// one\n// two\n", 2),
    ("run.sh", "cat <<EOF\n  EOF\n# data one\n# data two\nEOF\n", None),
    ("run.sh", 'value="\\""\n# first\n# second\n', 2),
    ("src/lib.rs", 'let s = r#"say "hi"\n// data\n// lines\n"#;\n', None),
    ("lib/app.dart", "final s = r'\\';\n// one\n// two\n", 2),
    ("src/app.ts", "const q = String.raw`\n// data\n// lines\n`;\n// a\n// b\n", 5),
    ("src/app.ts", "const t = `${\n// first\n// second\n1}`;\n", 2),
    ("src/app.ts", "const t = `a ${ {x: `}`}.x } b`;\n// one\n// two\n", 2),
    ("run.sh", "cat <<'123'\n# data\n# data\n123\n", None),
    ("run.sh", "cat <<EOF-JSON\n# data\nEOF-JSON\n# a\n# b\n", 4),
    (
        "src/app.js",
        'if (true) /[/*]/.test("x");\nconst a = 42;\nconst m = "*/";\n',
        None,
    ),
    ("src/app.js", "const r = f(x) / 2;\n// one\n// two\n", 2),
    ("run.sh", "cat <<A <<B\nx\nA\n# data\n# data\nB\n# a\n# b\n", 7),
    ("run.sh", 'cat <<EO"F"\nhello\nEOF\n# first\n# second\n', 4),
    ("lib/app.dart", "const s = '''\n// a\n// b\n''';\n", None),
    ("src/lib.rs", "fn f<'a>(x: &'a str) {}\n// one\n// two\n", 2),
    ("run.sh", "cat <<'EOF'\n# data\n# more\nEOF\n# after\n", None),
    ("run.sh", 'echo "\n# inside\n# string\n"\n', None),
    (".agents/skills/tool/run.sh", "echo\n# vendored\n# skill script\n", None),
]

RETRY_TABLES = [
    ("pyproject.toml", "[tool.pytest.ini_options]", " = "),
    ("pyproject.toml", "[tool.pytest]", " = "),
    ("pyproject.toml", "[ tool.pytest.ini_options ]", " = "),
    ("pytest.ini", "[pytest]", " = "),
    ("pytest.ini", "[pytest]", ": "),
    ("setup.cfg", "[tool:pytest]", " = "),
    ("pytest.toml", "[pytest]", " = "),
    (".pytest.toml", "[pytest]", " = "),
    (".pytest.ini", "[pytest]", " = "),
]

PYRE_FORMS = [
    ("x = 1  # pyre-ig" + "nore", "# pyre-ig" + "nore"),
    ("x = 1  # pyre-ig" + "nore[16]", "# pyre-ig" + "nore"),
    ("x = 1  # pyre-fix" + "me[16]", "# pyre-fix" + "me"),
]

JS_CONDITIONAL_CALLERS = ("it", "test", "describe")
JS_CONDITIONAL_FORMS = (
    "to" + "do",
    "to" + "doIf",
    "fai" + "ling",
    "fa" + "ils",
    "i" + "f",
    "run" + "If",
)
JS_CHAINED_FORMS = [
    "test.concurrent.sk" + "ip(",
    "it.concurrent.to" + "do(",
    "describe.sequential.sk" + "ip(",
    "describe.shuffle.on" + "ly(",
    "test.concurrent.sequential.fix" + "me(",
]

ASSERTS = [
    ("tests/test_a.py", "def test_a():\n    assert f() == 1\n    assert g()\n"),
    ("src/a.test.ts", "test('a', () => {\n  expect(f()).toBe(1);\n});\n"),
    ("test/a_test.dart", "void main() {\n  expect(f(), 1);\n}\n"),
]

SWIFT_SWITCH_OFFS = [
    ("ios/Runner/Box.swift", "// swift-format-" + "ignore: AlwaysUseLowerCamelCase"),
    ("ios/RunnerTests/RunnerTests.swift", "try XCT" + 'Skip("later")'),
    ("ios/RunnerTests/RunnerTests.swift", "@Test(.dis" + 'abled("later")) func a() {}'),
    (
        "ios/Runner.xcodeproj/xcshareddata/xcschemes/Runner.xcscheme",
        "<Skipped" + "Tests>",
    ),
    (
        "ios/Runner.xcodeproj/xcshareddata/xcschemes/Runner.xcscheme",
        "<Selected" + "Tests>",
    ),
    (
        "ios/Runner.xcodeproj/xcshareddata/xcschemes/Runner.xcscheme",
        "skipped = " + '"YES"',
    ),
    ("ios/Runner.xctestplan", '"skippedTests"' + " : ["),
]

SWIFT_DISABLED_CASES = [
    ("Button(action).disabled(busy)\n", False),
    ("Button(action)\n  .disabled(\n    first && second\n  )\n", False),
    ("@Test(.dis" + "abled())\nfunc a() {}\n", True),
    (
        "@Test(\n  .tags(.slow),\n  .dis"
        + 'abled(\n    "reason"\n  )\n)\nfunc a() {}\n',
        True,
    ),
    ("@Suite(.dis" + "abled(if: ready))\nstruct A {}\n", True),
    ('@Test("closes )", .dis' + 'abled("later"))\nfunc a() {}\n', True),
    ('@Test("opens (")\nfunc a() {}\nButton(a).disabled(busy)\n', False),
    ('@Test(".dis' + 'abled(true) blocks")\nfunc a() {}\n', False),
]

TS_SKIP_REFUSALS = (
    ("src/list.test.ts", "const run = flag ? it.sk" + "ip : it;\n"),
    ("src/list.ts", "it.sk" + "ip('x', () => {});\n"),
)
DART_SKIP_ARG_REFUSAL = (
    "test/page_test.dart",
    "test('t', () {}, ski" + "p: offset);\n",
)
