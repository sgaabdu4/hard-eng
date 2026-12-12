"""#939: one rule. A command that names production settings is a production run; it passes only when it only inspects files, or from a merged, clean checkout with a Ready plan line whose item appears in it."""

from pathlib import Path

import pytest
from conftest import SOURCE, git
from test_live_change import HELPER, SCRIPT, plan, project, refusal

__all__ = ["project"]

READY = f"Live data: {SCRIPT}; dry run: 3 rows; backup: /tmp/before.json\n"
MERGED_RUN = f"node {SCRIPT} --env-file .env.production"


def test_a_production_run_from_a_checkout_with_unmerged_code_is_refused(
    project: Path,
) -> None:
    plan(project, "Ready", READY)
    git(project, "add", "features/fix/PLAN.md")
    git(project, "commit", "-qm", "Plan the fix")
    assert refusal(project, MERGED_RUN) is None
    (project / "scripts/lib.mjs").write_text("export const rate = 2\n")
    git(project, "add", "scripts/lib.mjs")
    git(project, "commit", "-qm", "Add an unmerged module")
    assert "scripts/lib.mjs" in str(refusal(project, MERGED_RUN))


def test_a_production_run_from_a_checkout_with_a_tracked_edit_is_refused(
    project: Path,
) -> None:
    plan(project, "Ready", READY)
    (project / "environments/local.json").write_text('{"edited": true}\n')
    assert "environments/local.json" in str(refusal(project, MERGED_RUN))


def test_only_plan_files_are_exempt_from_the_clean_checkout(project: Path) -> None:
    plan(project, "Ready", READY)
    git(project, "add", "features/fix/PLAN.md")
    git(project, "commit", "-qm", "Plan the fix")
    plan(project, "Ready", READY + "Notes: dry run done.\n")
    assert refusal(project, MERGED_RUN) is None
    (project / "environments/local.json").write_text('{"edited": true}\n')
    found = str(refusal(project, MERGED_RUN))
    assert "environments/local.json" in found
    assert "PLAN.md" not in found


def test_a_base_ref_comes_from_the_remote_when_one_exists(project: Path) -> None:
    plan(project, "Ready", READY)
    git(project, "remote", "add", "origin", "https://example.invalid/app.git")
    git(project, "update-ref", "-d", "refs/remotes/origin/main")
    assert "no base branch ref" in str(refusal(project, MERGED_RUN))


def test_a_base_on_a_remote_not_named_origin_is_refused(project: Path) -> None:
    plan(project, "Ready", READY)
    git(project, "remote", "add", "upstream", "https://example.invalid/app.git")
    git(project, "update-ref", "refs/remotes/upstream/main", "refs/remotes/origin/main")
    git(project, "update-ref", "-d", "refs/remotes/origin/main")
    assert "no base branch ref" in str(refusal(project, MERGED_RUN))


def test_a_branch_on_another_remote_is_not_the_base_when_origin_exists(
    project: Path,
) -> None:
    plan(project, "Ready", READY)
    git(project, "remote", "add", "origin", "https://example.invalid/app.git")
    git(project, "remote", "add", "fork", "https://example.invalid/fork.git")
    git(project, "update-ref", "refs/remotes/fork/main", "refs/remotes/origin/main")
    git(project, "update-ref", "-d", "refs/remotes/origin/main")
    assert "no base branch ref" in str(refusal(project, MERGED_RUN))


def test_a_clone_with_two_remotes_and_no_origin_has_no_guessed_base(
    project: Path,
) -> None:
    plan(project, "Ready", READY)
    git(project, "remote", "add", "upstream", "https://example.invalid/app.git")
    git(project, "remote", "add", "fork", "https://example.invalid/fork.git")
    git(project, "update-ref", "refs/remotes/fork/main", "refs/remotes/origin/main")
    git(project, "update-ref", "-d", "refs/remotes/origin/main")
    assert "no base branch ref" in str(refusal(project, MERGED_RUN))


def test_an_untracked_component_file_is_unmerged_code(project: Path) -> None:
    plan(project, "Ready", READY)
    (project / "scripts/view.tsx").write_text("export const View = () => null\n")
    assert "scripts/view.tsx" in str(refusal(project, MERGED_RUN))


def test_a_deleted_plan_does_not_make_the_checkout_dirty(project: Path) -> None:
    (project / "features/old").mkdir(parents=True)
    (project / "features/old/PLAN.md").write_text("# Old\n\nStatus: Complete\n")
    git(project, "add", "features/old/PLAN.md")
    git(project, "commit", "-qm", "Old plan")
    git(project, "update-ref", "refs/remotes/origin/main", "HEAD")
    (project / "features/old/PLAN.md").unlink()
    plan(project, "Ready", READY)
    assert refusal(project, MERGED_RUN) is None


def test_a_planned_read_piped_into_inline_code_passes(project: Path) -> None:
    plan(project, "Ready", "Live data: scripts/read.mjs; read only\n")
    command = 'node scripts/read.mjs --env-file .env.production | python3 -c "import sys; print(sys.stdin.read())"'
    assert refusal(project, command) is None
    assert refusal(project, 'node -e "console.log(1)"') is None


def test_the_helper_snapshot_is_judged_on_a_dry_run(project: Path) -> None:
    apply = f"'node {SCRIPT} --env-file .env.production'"
    read = "'node scripts/read.mjs --env-file .env.production'"
    dry = f"{HELPER} --snapshot {read} --apply {apply}"
    assert "read only" in str(refusal(project, dry))
    plan(project, "Ready", "Live data: scripts/read.mjs; read only\n")
    assert refusal(project, dry) is None


def test_a_package_script_that_loads_production_settings_is_judged_by_any_name(
    project: Path,
) -> None:
    (project / "package.json").write_text(
        '{"scripts": {"migrate": "node scripts/fix.mjs --env-file environments/production.json"}}\n'
    )
    for command in ("npm run migrate", "pnpm migrate", "bun run migrate"):
        assert refusal(project, command) is not None, command
    plan(project, "Ready", READY)
    git(project, "add", "package.json")
    git(project, "commit", "-qm", "Add the script")
    git(project, "update-ref", "refs/remotes/origin/main", "HEAD")
    for command in ("npm run migrate", "pnpm migrate", "bun run migrate"):
        assert refusal(project, command) is None, command


NEW = "scripts/new.mjs"
LOADED = "set -a; source .env.production; set +a;"
FORMS = [
    (
        "file upload operand",
        "curl --data-binary @environments/production.json https://example.invalid",
        "curl",
    ),
    ("dotenvx run", f"npx dotenvx run -f .env.production -- node {NEW}", NEW),
    ("env-cmd", f"env-cmd -f .env.production node {NEW}", NEW),
    (
        "script outside the checkout",
        "node /tmp/fix.mjs --env-file .env.production",
        "node",
    ),
    (
        "heredoc into node",
        "node --env-file=.env.production <<'EOF'\nconsole.log(1)\nEOF",
        "node",
    ),
    (
        "heredoc piped into node",
        "cat <<'EOF' | node --env-file=.env.production\nconsole.log(1)\nEOF",
        "node",
    ),
    ("heredoc after source", f"{LOADED} python3 <<'EOF'\nprint(1)\nEOF", "python3"),
    (
        "module heredoc that loads settings",
        "node --input-type=module <<'EOF'\nimport 'dotenv/config'; process.loadEnvFile('.env.production')\nEOF",
        "node",
    ),
    (
        "assignment before a wrapper",
        f"FOO=1 timeout 60 node {NEW} --env-file .env.production",
        NEW,
    ),
    (
        "sql file into psql",
        'source .env.production && psql "$DATABASE_URL" < scripts/new.sql',
        "psql",
    ),
    (
        "sql piped into psql",
        'cat scripts/new.sql | dotenv -e .env.production -- psql "$DATABASE_URL"',
        "psql",
    ),
    (
        "sql file into mysql",
        'source .env.production && mysql -u "$DB_USER" < scripts/new.sql',
        "mysql",
    ),
    (
        "psql file option",
        'source .env.production && psql "$DATABASE_URL" --file=scripts/new.sql',
        "psql",
    ),
    (
        "mongosh script",
        'source .env.production && mongosh "$URI" scripts/new.js',
        "mongosh",
    ),
    (
        "mongosh file option",
        "source .env.production && mongosh --file scripts/new.js",
        "mongosh",
    ),
    (
        "mongosh find and update",
        "source .env.production && mongosh --eval 'db.o.findOneAndUpdate({a: 1}, {$set: {b: 2}})'",
        "mongosh",
    ),
    (
        "psql copy from",
        "source .env.production && psql -c \"\\copy orders from 'rows.csv'\"",
        "psql",
    ),
    ("login shell body", f"bash -lc 'node {NEW} --env-file .env.production'", NEW),
    (
        "prisma execute",
        "dotenv -e .env.production -- npx prisma db execute --stdin",
        "prisma",
    ),
    (
        "drizzle push",
        "dotenv -e .env.production -- npx drizzle-kit push",
        "drizzle-kit",
    ),
    (
        "docker compose exec",
        f"docker compose --env-file .env.production exec app node {NEW}",
        NEW,
    ),
    (
        "docker compose run",
        f"docker compose --env-file .env.production run --rm app node {NEW}",
        NEW,
    ),
    (
        "docker volume",
        f"docker run --rm -v ./.env.production:/app/.env node:22 node {NEW}",
        NEW,
    ),
    (
        "docker volume from the working folder",
        f"docker run --rm -v $PWD/.env.production:/app/.env node:22 node {NEW}",
        NEW,
    ),
    (
        "pushd then run",
        "pushd scripts && node new.mjs --env-file ../.env.production",
        "node",
    ),
    (
        "heredoc into node -",
        "node --env-file=.env.production - <<'EOF'\nconsole.log(1)\nEOF",
        "node",
    ),
    ("command wrapper", f"command node {NEW} --env-file .env.production", NEW),
    (
        "perl time limit",
        f"perl -e 'alarm shift; exec @ARGV or exit 127' 2400 node {NEW} --env-file .env.production",
        NEW,
    ),
    ("timeout", f"timeout 60 node {NEW} --env-file .env.production", NEW),
    ("gtimeout", f"gtimeout -k 5 60 node {NEW} --env-file .env.production", NEW),
    ("caffeinate", f"caffeinate -i node {NEW} --env-file .env.production", NEW),
    ("nohup", f"nohup node {NEW} --env-file .env.production", NEW),
    ("env", f"env -i PATH=/usr/bin node {NEW} --env-file .env.production", NEW),
    ("xargs", f"echo 1 | xargs -n 1 node {NEW} --env-file .env.production", NEW),
    ("time", f"time node {NEW} --env-file .env.production", NEW),
    (
        "docker run",
        f"docker run --rm --env-file .env.production -v .:/app node:22 node {NEW}",
        NEW,
    ),
    ("settings json", f"node {NEW} --config environments/production.json", NEW),
    ("local production dotenv", f"node --env-file=.env.production.local {NEW}", NEW),
    ("node -e", 'node --env-file=.env.production -e "console.log(1)"', "node"),
    ("python3 -c", 'dotenv -e .env.production -- python3 -c "print(1)"', "python3"),
    ("bun -e", 'bun --env-file=.env.production -e "console.log(1)"', "bun"),
    ("deno eval", 'dotenv -e .env.production -- deno eval "console.log(1)"', "deno"),
    (
        "inline after source",
        'set -a && . ./.env.production && node -e "console.log(1)"',
        "node",
    ),
    (
        "psql write",
        'dotenv -e .env.production -- psql -c "update orders set total = 0"',
        "psql",
    ),
    (
        "psql read",
        'dotenv -e .env.production -- psql -c "select id, updated_at from invoices"',
        "psql",
    ),
    ("supabase push", "dotenv -e .env.production -- supabase db push", "supabase"),
    (
        "appwrite write",
        "dotenv -e .env.production -- appwrite databases update-document",
        "appwrite",
    ),
    ("eval", f"eval 'node {NEW} --env-file .env.production'", NEW),
    ("substitution", f"echo $(node {NEW} --env-file .env.production)", NEW),
    (
        "python heredoc that writes a doc",
        "python3 - <<'EOF'\nopen('docs/x.md', 'w').write('see .env.production')\nEOF",
        "python3",
    ),
    ("sed on the settings file", "sed -n 1p .env.production", "sed"),
]
COPIES = [
    "cp .env.production .env",
    "cp .env.production .env.development.local",
    "cp -f .env.production.local ./.env.local",
    "ln -s .env.production .env",
    "mv .env.prod .env",
    "cat .env.production > .env.local",
    "cat .env.production >> .env",
    "cat .env.production | tee .env.local",
    "cp environments/production.json environments/local.json",
    "APP_ENV=production cat .env.production > .env",
    'cat .env.production > ".env"',
    "cat .env.production > '.env.local'",
    "command cp .env.production .env",
    "cp .env.production .env.backup",
]
INSPECT = [
    "cat .env.production",
    "head -5 .env.production",
    "tail .env.production",
    "wc -l .env.production",
    "grep -n DATABASE .env.production",
    "rg DATABASE .env.production",
    "diff .env.production .env.staging",
    "stat .env.production",
    "test -f .env.production && echo yes",
    "[ -f .env.production ]",
    "ls -la .env.production environments/production.json",
    "git diff .env.production",
    "git add environments/production.json",
    "git commit -m \"$(cat <<'EOF'\nRead .env.production in the deploy script\nEOF\n)\"",
    "echo APP_ENV=production",
    "printf '%s\\n' --env=production",
    "cat .env.production | grep -c URL",
    "cd app && cat .env.production",
    "cd ../shared && grep URL .env.production",
    "grep URL .env.production | sort",
    "cat .env.production | sort -u",
    "cd app && grep -c URL .env.production | sort -n",
    "command grep URL .env.production",
    "builtin echo .env.production",
    "cut -d= -f1 .env.production",
    "jq keys environments/production.json",
    "sort .env.production",
    "uniq -c .env.production",
    "grep URL .env.production | tr a-z A-Z",
    "grep URL .env.production | sort -k2",
    "grep URL .env.production | sort | head",
    "grep URL .env.production; sort",
    "grep URL .env.production || sort",
    'git tag -a v1 -m "Uses .env.production now"',
    "grep URL .env.production 2>/dev/null",
    "grep URL .env.production 2>&1 | sort",
    "cat .env.production > /dev/null",
    'git commit -m "keep > .env.production out of the image"',
]
NEAR_INSPECT = [
    ("cd app && cp .env.production x", "cp"),
    ("cd app; cat .env.production", "cat"),
    ("cd app other && cat .env.production", "cat"),
    ("cd -P app && cat .env.production", "cat"),
    ("cat .env.production && cd app", "cat"),
    ("cd app||cat .env.production", "cat"),
    ("grep URL .env.production | sort > file", "grep"),
    ("grep URL .env.production | sort -o out.txt", "grep"),
    ("grep URL .env.production | sort --output=out.txt", "grep"),
    ("grep URL .env.production | sort > out # | sort", "grep"),
    ('grep URL .env.production > "out.txt"', "grep"),
    ("cat .env.production > /tmp/prod.env", "cat"),
    ("uniq .env.production out.txt", "uniq"),
    ("jq . environments/production.json > copy.json", "jq"),
    ("cat $PWD/.env.production > /tmp/x", "cat"),
    ("cat < .env.production > /tmp/x", "cat"),
]
NO_REFERENCE = [
    "ls src/products",
    "grep -rn production docs",
    "cat docs/production-notes.md",
    f"node {NEW} --env staging",
    f"NEXT_PUBLIC_APP_ENV=production node {NEW}",
    "cp .env.production.example .env",
    f"node --env-file=.env.production.example {NEW}",
    "node scripts/products.mjs --env-file .env.products",
    "npm run build:prod",
    "cp .env.example .env",
    f"APP_ENV=production node {NEW}",
    f"NODE_ENV=production node {NEW}",
    f"node {NEW} --env production",
    f"node {NEW} --env=production",
    f"node {NEW} --environment production",
    f"node {NEW} --environment=production",
    f"node {NEW} --env prod",
    "NODE_ENV=production npm run build",
    "gh secret list --env production",
    "wrangler tail --env production",
    "npx knex migrate:latest --env production",
    "vercel env pull .env.local --environment=production",
    "sqlite3 data/prod.db 'delete from orders' --env production",
    "echo NODE_ENV=production >> .env",
]


@pytest.fixture
def merged(project: Path) -> Path:
    (project / "scripts/new.mjs").write_text("console.log(2)\n")
    (project / "scripts/new.sql").write_text("update orders set total = 0;\n")
    git(project, "add", "-A")
    git(project, "commit", "-qm", "Merge the scripts")
    git(project, "update-ref", "refs/remotes/origin/main", "HEAD")
    return project


@pytest.mark.parametrize(
    ("name", "command", "item"), FORMS, ids=[row[0] for row in FORMS]
)
def test_each_production_form_needs_a_plan_line_naming_its_item(
    merged: Path, name: str, command: str, item: str
) -> None:
    assert refusal(merged, command) is not None, name
    plan(merged, "Ready", f"Live data: {item}; dry run: 3 rows; backup: /tmp/b.json\n")
    assert refusal(merged, command) is None, name


@pytest.mark.parametrize("command", COPIES)
def test_copying_production_settings_into_another_settings_file_is_always_refused(
    merged: Path, command: str
) -> None:
    plan(merged, "Ready", "Live data: cp; dry run: 3 rows; backup: /tmp/b.json\n")
    assert refusal(merged, command) is not None


@pytest.mark.parametrize("command", INSPECT + NO_REFERENCE)
def test_an_inspect_only_command_or_one_with_no_production_reference_passes(
    project: Path, command: str
) -> None:
    (project / "package.json").write_text('{"scripts": {"build:prod": "next build"}}\n')
    assert refusal(project, command) is None


@pytest.mark.parametrize(("command", "item"), NEAR_INSPECT)
def test_a_near_miss_of_an_inspect_only_form_needs_a_plan_line_and_then_passes(
    project: Path, command: str, item: str
) -> None:
    assert refusal(project, command) is not None
    plan(project, "Ready", f"Live data: {item}; read only\n")
    assert refusal(project, command) is None


EXISTENCE_TESTS = [
    "for name in .env .env.local .env.production .env.production.local; do",
    (
        "for name in .env .env.local .env.production .env.production.local; do "
        '[ ! -e "build/app/$name" ] || { echo "Build tree already has app/$name" >&2; exit 1; }; done'
    ),
    'for name in .env.production .env.production.local; do test -f "$name"; done',
    "test -e .env.production",
    "test -f environments/production.json",
    "test ! -e .env.production.local",
    "test ! -f .env.production",
    "[ -e .env.production ]",
    "[ -f environments/production.json ]",
    "[ ! -e .env.production.local ]",
    "[ ! -f .env.production ]",
]
NEAR_EXISTENCE = [
    'for name in .env .env.production; do cat "$name"; done',
    "test -s .env.production",
    "[ -f .env.production ] && source .env.production",
    '[ -e "$(cat .env.production)" ]',
    'test -f "$(cat .env.production)"',
    "test -f `cat .env.production`",
    'for name in .env .env.production; do [ ! -e "$name" ] || cp "$name" backup/; done',
]


@pytest.mark.parametrize("command", EXISTENCE_TESTS)
def test_an_existence_test_of_production_settings_passes(
    project: Path, command: str
) -> None:
    assert refusal(project, command) is None


@pytest.mark.parametrize("command", NEAR_EXISTENCE)
def test_a_near_miss_of_an_existence_test_stays_refused(
    project: Path, command: str
) -> None:
    assert refusal(project, command) is not None


def test_an_untracked_script_under_a_tool_line_is_refused(merged: Path) -> None:
    (merged / "scripts/extra.mjs").write_text("console.log(3)\n")
    plan(merged, "Ready", "Live data: node; dry run: 3 rows; backup: /tmp/b.json\n")
    command = "node scripts/extra.mjs --env-file .env.production"
    assert "scripts/extra.mjs" in str(refusal(merged, command))
    plan(merged, "Ready", "Live data: scripts/extra.mjs; read only\n")
    assert "scripts/extra.mjs" in str(refusal(merged, command))


def test_a_command_chained_after_the_helper_is_judged(merged: Path) -> None:
    plan(merged, "Ready", "Live data: scripts/read.mjs; read only\n")
    read = "'node scripts/read.mjs --env-file .env.production'"
    dry = f"{HELPER} --snapshot {read} --apply x"
    assert refusal(merged, dry) is None
    chained = f"{dry} && node {NEW} --env-file .env.production"
    assert refusal(merged, chained) is not None


@pytest.mark.parametrize(
    "prefix",
    [
        "dotenv -e .env.production -- ",
        "DOTENV_CONFIG_PATH=.env.production ",
        "source .env.production && ",
    ],
)
def test_a_helper_run_with_production_settings_judges_its_scripts_as_production_runs(
    merged: Path, prefix: str
) -> None:
    run = (
        f"{prefix}{HELPER} --snapshot 'node scripts/read.mjs' --apply 'node {{}}' --yes"
    )
    assert refusal(merged, run.format(NEW)) is not None
    plan(
        merged,
        "Ready",
        f"Live data: scripts/read.mjs; read only\nLive data: {NEW}; dry run: 3 rows; backup: /tmp/b.json\n",
    )
    assert refusal(merged, run.format(NEW)) is None
    assert refusal(merged, run.format(NEW).removesuffix(" --yes")) is None
    (merged / "scripts/extra.mjs").write_text("console.log(3)\n")
    assert "scripts/extra.mjs" in str(refusal(merged, run.format("scripts/extra.mjs")))


def test_a_helper_run_that_picks_production_with_a_selection_word_is_a_stated_limit(
    merged: Path,
) -> None:
    run = f"APP_ENV=production {HELPER} --snapshot 'node scripts/read.mjs' --apply 'node {NEW}' --yes"
    assert refusal(merged, run) is None


def test_a_plan_item_matches_only_the_same_path_inside_the_checkout(
    project: Path,
) -> None:
    plan(project, "Ready", READY)
    assert refusal(project, MERGED_RUN) is None
    assert refusal(project, f"node ./{SCRIPT} --env-file .env.production") is None
    for command in (
        "node /tmp/fix.mjs --env-file .env.production",
        "node ../other/scripts/fix.mjs --env-file .env.production",
        "node fix.mjs --env-file .env.production",
    ):
        assert refusal(project, command) is not None, command


def test_a_checkout_behind_the_base_tip_must_pull_first(merged: Path) -> None:
    plan(merged, "Ready", f"Live data: {NEW}; dry run: 3 rows; backup: /tmp/b.json\n")
    command = f"node {NEW} --env-file .env.production"
    assert refusal(merged, command) is None
    git(merged, "switch", "-qc", "later", "origin/main")
    (merged / NEW).write_text("console.log(4)\n")
    git(merged, "commit", "-qam", "Change the script on the base")
    git(merged, "update-ref", "refs/remotes/origin/main", "HEAD")
    git(merged, "switch", "-q", "task")
    assert "pull first" in str(refusal(merged, command))


def test_each_segment_that_runs_with_production_settings_needs_its_own_item(
    merged: Path,
) -> None:
    plan(merged, "Ready", "Live data: scripts/read.mjs; read only\n")
    read = "node scripts/read.mjs --env-file .env.production"
    both = f"{read} && node {NEW} --env-file .env.production"
    loaded = f"source .env.production && node scripts/read.mjs && node {NEW}"
    exported = (
        f"export $(cat .env.production | xargs) && node scripts/read.mjs && node {NEW}"
    )
    body = f"dotenv -e .env.production -- bash -c 'node scripts/read.mjs && node {NEW}'"
    after_helper = f"source .env.production && {HELPER} --snapshot 'node scripts/read.mjs' --apply x && node {NEW}"
    echo_after_helper = f"{HELPER} --snapshot '{read}' --apply x ; echo ok ; node {NEW} --env-file .env.production"
    substituted = f"{read} && env $(cat .env.production | xargs) node {NEW}"
    commands = (
        both,
        loaded,
        exported,
        body,
        after_helper,
        echo_after_helper,
        substituted,
    )
    assert refusal(merged, read) is None
    for command in commands:
        assert NEW in str(refusal(merged, command)), command
    plan(
        merged,
        "Ready",
        f"Live data: scripts/read.mjs; read only\nLive data: {NEW}; dry run: 3 rows; backup: /tmp/b.json\n",
    )
    for command in commands:
        assert refusal(merged, command) is None, command


def test_a_program_that_reads_production_settings_through_a_substitution_needs_its_line(
    merged: Path,
) -> None:
    read = "node scripts/read.mjs --env-file .env.production"
    commands = (
        f"{read} && psql \"$(grep DATABASE_URL .env.production | cut -d= -f2-)\" -c 'delete from t'",
        f"{read} && psql --dbname=\"$(grep URL .env.production)\" -c 'delete from t'",
    )
    plan(merged, "Ready", "Live data: scripts/read.mjs; read only\n")
    for command in commands:
        assert "`psql" in str(refusal(merged, command)), command
    plan(
        merged,
        "Ready",
        "Live data: scripts/read.mjs; read only\nLive data: psql; dry run: 3 rows; backup: /tmp/b.json\n",
    )
    for command in commands:
        assert refusal(merged, command) is None, command


@pytest.mark.parametrize(
    "given",
    [
        f"DATABASE_URL=$(grep URL .env.production | cut -d= -f2-) node {NEW}",
        f'DATABASE_URL="$(grep URL .env.production)" node {NEW}',
        f'node {NEW} "$(date)" --env-file .env.production',
        f'env DATABASE_URL="$(grep URL .env.production | cut -d= -f2-)" node {NEW}',
        f'node {NEW} "$(date +%F)" "$(grep URL .env.production)"',
        f'node {NEW} $(date +%F) --url "$(grep URL .env.production)"',
        f'node {NEW} $(date +%F) "$(grep URL .env.production)"',
        f'node {NEW} `date` --url "$(grep URL .env.production)"',
        f'node {NEW} "$(echo "$(grep URL .env.production)")"',
        f"node {NEW} <(grep URL .env.production)",
        f'echo "x$" ; node {NEW} --env-file .env.production',
    ],
)
def test_a_program_given_production_settings_by_an_assignment_or_a_quoted_substitution_needs_its_line(
    merged: Path, given: str
) -> None:
    command = f"node scripts/read.mjs --env-file .env.production && {given}"
    plan(merged, "Ready", "Live data: scripts/read.mjs; read only\n")
    assert NEW in str(refusal(merged, command))
    plan(
        merged,
        "Ready",
        f"Live data: scripts/read.mjs; read only\nLive data: {NEW}; read only\n",
    )
    assert refusal(merged, command) is None


@pytest.mark.parametrize(
    "first",
    [
        'cd "$(git rev-parse --show-toplevel)"',
        'make "$(date)"',
        "node scripts/new.mjs 'x$' ; grep URL .env.production",
    ],
)
def test_a_substitution_that_reads_no_settings_needs_no_line(
    merged: Path, first: str
) -> None:
    plan(merged, "Ready", "Live data: scripts/read.mjs; read only\n")
    command = f"{first} && node scripts/read.mjs --env-file .env.production"
    assert refusal(merged, command) is None


@pytest.mark.parametrize(
    "launch",
    ["bun run", "pnpm exec node", "yarn node"],
)
def test_a_package_manager_that_runs_no_package_script_still_needs_each_line(
    merged: Path, launch: str
) -> None:
    plan(merged, "Ready", "Live data: scripts/read.mjs; read only\n")
    run = "{} {} --env-file .env.production"
    both = f"{run.format(launch, 'scripts/read.mjs')} && {run.format(launch, NEW)}"
    body = f"dotenv -e .env.production -- bash -c '{launch} scripts/read.mjs && node {NEW}'"
    for command in (both, body):
        assert NEW in str(refusal(merged, command)), command
    plan(
        merged,
        "Ready",
        f"Live data: scripts/read.mjs; read only\nLive data: {NEW}; read only\n",
    )
    for command in (both, body):
        assert refusal(merged, command) is None, command


@pytest.mark.parametrize(
    "command",
    [
        "dotenv -e .env.production -- npm run migrate",
        "source .env.production && npm run migrate",
        "npm run migrate -- --env-file .env.production",
    ],
)
def test_a_package_script_run_with_outside_settings_needs_the_line_of_its_program(
    merged: Path, command: str
) -> None:
    (merged / "package.json").write_text(
        f'{{"scripts": {{"migrate": "node {NEW}"}}}}\n'
    )
    git(merged, "add", "package.json")
    git(merged, "commit", "-qm", "Add the script")
    git(merged, "update-ref", "refs/remotes/origin/main", "HEAD")
    plan(merged, "Ready", "Live data: npm; read only\n")
    assert refusal(merged, command) is not None
    plan(merged, "Ready", f"Live data: {NEW}; dry run: 3 rows; backup: /tmp/b.json\n")
    assert refusal(merged, command) is None


@pytest.mark.parametrize("launch", ["pnpm exec", "pnpm dlx", "yarn", "yarn dlx"])
def test_a_tool_run_through_a_package_manager_is_not_read_as_a_script_of_its_words(
    merged: Path, launch: str
) -> None:
    (merged / "package.json").write_text(
        '{"scripts": {"deploy": "vercel --prod --env-file .env.production"}}\n'
    )
    git(merged, "add", "package.json")
    git(merged, "commit", "-qm", "Add the script")
    git(merged, "update-ref", "refs/remotes/origin/main", "HEAD")
    command = f"dotenv -e .env.production -- {launch} prisma migrate deploy"
    plan(merged, "Ready", "Live data: vercel; read only\n")
    assert "prisma" in str(refusal(merged, command))
    plan(merged, "Ready", "Live data: prisma; read only\n")
    assert refusal(merged, command) is None


def test_a_shell_body_that_runs_a_read_script_still_judges_its_other_programs(
    merged: Path,
) -> None:
    (merged / "package.json").write_text(
        f'{{"scripts": {{"migrate": "node {SCRIPT}"}}}}\n'
    )
    git(merged, "add", "package.json")
    git(merged, "commit", "-qm", "Add the script")
    git(merged, "update-ref", "refs/remotes/origin/main", "HEAD")
    commands = (
        f"dotenv -e .env.production -- bash -c 'npm run migrate && node {NEW}'",
        f"eval 'npm run migrate && node {NEW} --env-file .env.production'",
    )
    plan(merged, "Ready", f"Live data: {SCRIPT}; read only\n")
    for command in commands:
        assert NEW in str(refusal(merged, command)), command
    plan(
        merged,
        "Ready",
        f"Live data: {SCRIPT}; read only\nLive data: {NEW}; read only\n",
    )
    for command in commands:
        assert refusal(merged, command) is None, command


@pytest.mark.parametrize(
    "command",
    [
        'node scripts/read.mjs "$(grep URL .env.production)" "$(date)" --apply',
        "psql $(grep URL .env.production) -c 'select 1'",
        'curl -s "$(grep API_URL .env.production | cut -d= -f2)/health"',
        "psql \"$(grep URL .env.production | cut -d= -f2-)?sslmode=require\" -c 'select 1'",
        "psql $(grep URL .env.production) mydb",
    ],
)
def test_the_words_after_a_substitution_stay_with_their_program(
    merged: Path, command: str
) -> None:
    plan(
        merged,
        "Ready",
        "Live data: scripts/read.mjs; read only\nLive data: psql; read only\nLive data: curl; read only\n",
    )
    assert refusal(merged, command) is None


@pytest.mark.parametrize(
    "unread",
    [
        "x=$(case a in a) echo ;; esac)",
        "node scripts/read.mjs '\x1d'",
    ],
)
def test_a_command_the_hook_cannot_read_is_refused(merged: Path, unread: str) -> None:
    plan(merged, "Ready", "Live data: scripts/read.mjs; read only\n")
    command = f"node scripts/read.mjs --env-file .env.production ; {unread}"
    assert "cannot read" in str(refusal(merged, command))


def test_the_production_rule_reads_settings_names_only_from_their_owner() -> None:
    from env_config_names import ENV_DIR

    for name in ("live_change.py", "production_scan.py", "command_guard.py"):
        assert ENV_DIR not in (SOURCE / ".hooks" / name).read_text(), name


def test_a_malformed_plan_line_for_the_item_is_named(merged: Path) -> None:
    plan(merged, "Ready", f"Live data: {NEW}; read only.\n")
    found = str(refusal(merged, f"node {NEW} --env-file .env.production"))
    assert f"`{NEW}`" in found
    assert "do not match" in found
