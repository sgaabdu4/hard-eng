"""Tests for the local stack rule of HE-ENV-CONFIG: a hosted app with a backend starts it locally and CI smoke-tests it."""

from __future__ import annotations

import json
import subprocess
from collections.abc import Callable
from pathlib import Path

import env_config

SUPABASE_SCRIPT = """#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
supabase() { mise exec aqua:supabase/cli@3.5.0 -- supabase "$@"; }
if [ "${1:-}" = stop ]; then supabase stop; exit 0; fi
supabase start
supabase migration up
if [ "${1:-}" = e2e ]; then
  python3 .hooks/hard-eng.py local-stack smoke
  APP_ENVIRONMENT_FILE=environments/local.json exec bun run test:e2e
fi
APP_ENVIRONMENT_FILE=environments/local.json exec bun run dev
"""
APPWRITE_SCRIPT = """#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "${1:-}" = stop ]; then docker compose -f appwrite/docker-compose.yml down; exit 0; fi
docker compose -f appwrite/docker-compose.yml up -d --wait
bun x appwrite-cli@28.19.0 push all --all --force
if [ "${1:-}" = e2e ]; then
  python3 .hooks/hard-eng.py local-stack smoke
  APP_ENVIRONMENT_FILE=environments/local.json exec bun run test:e2e
fi
APP_ENVIRONMENT_FILE=environments/local.json exec bun run dev
"""
COMPOSE = """services:
  appwrite:
    image: appwrite/appwrite:2.7.5
  redis:
    image: redis:7.4.2-alpine
"""
BARE_WORKFLOW = """name: Hard Eng
on:
  pull_request:
jobs:
  local-stack:
    runs-on: ubuntu-latest
    steps:
      - run: sh scripts/local-stack.sh e2e
      - if: always()
        run: sh scripts/local-stack.sh stop
"""
UPLOAD_STEP = (
    "      - if: failure()\n"
    "        uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2\n"
    "        with:\n"
    "          name: e2e-recording\n"
    "          path: {path}\n"
)
WORKFLOW = BARE_WORKFLOW + UPLOAD_STEP.format(path="test-results")
KEPT = "  artifacts:\n    when: on_failure\n    paths: [test-results]\n"
README = (
    "# App\n\n## Run\n\n`sh scripts/local-stack.sh` starts the backend and the app.\n"
)


def _write(root: Path, rel: str, content: str) -> None:
    target = root / rel
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content, encoding="utf-8")


def _hosted_app(root: Path, backend: dict[str, str]) -> Path:
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    _write(root, ".gitignore", ".env.local\n.env.*.local\n")
    _write(
        root,
        "hard-eng.gates.json",
        json.dumps({"shipping": {"base": "main", "environments": ["local"]}}),
    )
    _write(
        root, "environments/local.json", json.dumps({"apiUrl": "http://127.0.0.1:1"})
    )
    for rel, text in backend.items():
        _write(root, rel, text)
    return root


def _findings(root: Path) -> list[str]:
    return [
        hit
        for hit in env_config.env_config_findings(root)
        if "local-stack" in hit
        or "README" in hit
        or "CI job" in hit
        or "E2E suite" in hit
        or "docker-compose" in hit
    ]


PACKAGE = '{"scripts": {"dev": "vite", "test:e2e": "playwright test"}}\n'


def _complete(root: Path, script: str, extra: dict[str, str] | None = None) -> None:
    _write(root, "package.json", PACKAGE)
    _write(root, "scripts/local-stack.sh", script)
    _write(root, "README.md", README)
    _write(root, ".github/workflows/hard-eng.yml", WORKFLOW)
    for rel, text in (extra or {}).items():
        _write(root, rel, text)


def test_a_supabase_app_without_a_start_command_fails_naming_it(tmp_path: Path) -> None:
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    found = _findings(root)
    assert any(
        hit.startswith("scripts/local-stack.sh:1 is missing")
        and "`sh scripts/local-stack.sh`" in hit
        and "Supabase" in hit
        for hit in found
    ), found
    assert any("README.md:1" in hit for hit in found)
    assert any("no CI job runs `sh scripts/local-stack.sh e2e`" in hit for hit in found)
    assert any(hit.startswith("no E2E suite found") for hit in found)


def test_the_edit_hook_leaves_the_local_stack_rules_to_the_full_check(
    tmp_path: Path,
) -> None:
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    edited = "environments/local.json"
    env_config.env_config_quick_check(root, {edited: [(1, "{")]}, {edited})
    assert any(hit.startswith("scripts/local-stack.sh:1") for hit in _findings(root))


def test_a_supabase_app_with_its_start_command_readme_and_ci_job_passes(
    tmp_path: Path,
) -> None:
    root = _hosted_app(tmp_path, {"supabase/config.jsonc": "{}\n"})
    _complete(root, SUPABASE_SCRIPT)
    assert env_config.env_config_findings(root) == []


def test_a_supabase_pin_in_mise_passes_and_an_unpinned_cli_fails(
    tmp_path: Path,
) -> None:
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    unpinned = SUPABASE_SCRIPT.replace("aqua:supabase/cli@3.5.0", "aqua:supabase/cli")
    _complete(root, unpinned, {"mise.toml": '[tools]\n"aqua:supabase/cli" = "3.5.0"\n'})
    assert env_config.env_config_findings(root) == []
    _write(root, "mise.toml", '[tools]\n"aqua:supabase/cli" = "latest"\n')
    assert any("without a pinned version" in hit for hit in _findings(root))


def test_a_supabase_script_that_misses_a_step_fails_naming_the_step(
    tmp_path: Path,
) -> None:
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    _complete(
        root,
        SUPABASE_SCRIPT.replace("supabase migration up\n", "# supabase migration up\n"),
    )
    found = _findings(root)
    assert found == [
        "scripts/local-stack.sh:1 does not run `supabase migration up`, which applies new migrations to a database that already exists"
    ]


def test_a_commented_ci_line_or_a_readme_without_the_command_fails(
    tmp_path: Path,
) -> None:
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    _complete(
        root,
        SUPABASE_SCRIPT,
        {
            ".github/workflows/hard-eng.yml": WORKFLOW.replace(
                "- run: sh", "# - run: sh"
            ),
            "README.md": "# App\n\nRun `bun run dev`.\n",
        },
    )
    found = _findings(root)
    assert len(found) == 2, found
    assert found[0].startswith("README.md:1 does not name `sh scripts/local-stack.sh`")
    assert found[1].startswith("no CI job runs `sh scripts/local-stack.sh e2e`")


def test_a_gitlab_job_that_runs_the_e2e_mode_counts(tmp_path: Path) -> None:
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    _write(root, "package.json", PACKAGE)
    _write(root, "scripts/local-stack.sh", SUPABASE_SCRIPT)
    _write(root, "README.md", README)
    _write(
        root,
        ".gitlab-ci.yml",
        "local-stack:\n  script:\n    - sh scripts/local-stack.sh e2e\n" + KEPT,
    )
    assert _findings(root) == [
        "no CI step runs `sh scripts/local-stack.sh stop` after the E2E run; run it in an `if: always()` step so the job removes its stack"
    ]
    _write(
        root,
        ".gitlab-ci.yml",
        "local-stack:\n  script:\n    - sh scripts/local-stack.sh e2e\n"
        "  after_script:\n    - sh scripts/local-stack.sh stop\n" + KEPT,
    )
    assert env_config.env_config_findings(root) == []


def test_an_appwrite_app_without_a_start_command_fails_naming_it(
    tmp_path: Path,
) -> None:
    root = _hosted_app(tmp_path, {"appwrite.config.json": '{"projectId": "app"}\n'})
    found = _findings(root)
    assert any(
        hit.startswith("scripts/local-stack.sh:1 is missing") and "Appwrite" in hit
        for hit in found
    ), found


def test_an_appwrite_app_with_a_pinned_compose_file_and_ci_job_passes(
    tmp_path: Path,
) -> None:
    root = _hosted_app(tmp_path, {"appwrite.config.json": '{"projectId": "app"}\n'})
    _complete(root, APPWRITE_SCRIPT, {"appwrite/docker-compose.yml": COMPOSE})
    assert env_config.env_config_findings(root) == []


def test_an_appwrite_compose_file_with_a_floating_image_fails(tmp_path: Path) -> None:
    root = _hosted_app(tmp_path, {"appwrite.config.json": '{"projectId": "app"}\n'})
    floating = COMPOSE.replace("redis:7.4.2-alpine", "redis:latest")
    _complete(root, APPWRITE_SCRIPT, {"appwrite/docker-compose.yml": floating})
    assert _findings(root) == [
        "scripts/local-stack.sh:1 starts appwrite/docker-compose.yml, whose image redis:latest has no pinned version"
    ]
    installer_form = COMPOSE.replace(
        "appwrite/appwrite:2.7.5",
        "${_APP_IMAGE:-appwrite/appwrite}:${_APP_VERSION:-latest}",
    )
    _write(root, "appwrite/docker-compose.yml", installer_form)
    assert _findings(root) == [
        "scripts/local-stack.sh:1 starts appwrite/docker-compose.yml, whose image ${_APP_IMAGE:-appwrite/appwrite}:${_APP_VERSION:-latest} has no pinned version"
    ]
    _write(root, "appwrite/docker-compose.yml", COMPOSE)
    _write(
        root,
        "scripts/local-stack.sh",
        APPWRITE_SCRIPT.replace("-f appwrite/docker-compose.yml ", ""),
    )
    assert any("pinned self-hosted compose file" in hit for hit in _findings(root))


def test_a_project_with_no_backend_or_no_environments_is_not_affected(
    tmp_path: Path,
) -> None:
    root = _hosted_app(
        tmp_path, {"tests/fixtures/supabase/config.toml": "project_id = 'x'\n"}
    )
    assert env_config.env_config_findings(root) == []
    other = tmp_path / "plain"
    other.mkdir()
    subprocess.run(["git", "init", "-q"], cwd=other, check=True)
    _write(other, "supabase/config.toml", "project_id = 'app'\n")
    _write(other, "appwrite.config.json", "{}\n")
    assert env_config.env_config_findings(other) == []


def test_the_e2e_mode_must_run_the_project_suite(tmp_path: Path) -> None:
    root = _hosted_app(tmp_path, {"supabase/config.toml": "project_id = 'app'\n"})
    _complete(
        root, SUPABASE_SCRIPT.replace("exec bun run test:e2e", "exec bun run dev")
    )
    assert _findings(root) == [
        "scripts/local-stack.sh:1 does not run the E2E suite (`bun run test:e2e`) when called as `sh scripts/local-stack.sh e2e`"
    ]
    _write(root, "package.json", '{"scripts": {"dev": "vite"}}\n')
    _write(root, "pubspec.yaml", "name: app\n")
    _write(root, "integration_test/app_test.dart", "void main() {}\n")
    flutter = SUPABASE_SCRIPT.replace(
        "exec bun run test:e2e",
        "exec flutter test integration_test --file-reporter=json:test-results/e2e.json",
    )
    _write(root, "scripts/local-stack.sh", flutter)
    assert _findings(root) == []
    (root / "integration_test/app_test.dart").unlink()
    assert _findings(root) == [
        "no E2E suite found: add a `test:e2e` script to package.json or Flutter tests in integration_test/; the local stack runs it against environments/local.json"
    ]


def _local_values(root: Path, values: object) -> list[str]:
    subprocess.run(["git", "init", "-q"], cwd=root, check=True)
    _write(root, "supabase/config.toml", "project_id = 'app'\n")
    _write(root, "environments/local.json", json.dumps(values))
    return ["supabase/config.toml", "environments/local.json"]


RUNNING = {
    "API_URL": "http://127.0.0.1:56321",
    "PUBLISHABLE_KEY": "sb_publishable_local",
}
GOOD = {
    "supabase": {"url": "http://127.0.0.1:56321", "publishable": "sb_publishable_local"}
}


def _answers(table: dict[str, int]) -> Callable[[str, dict[str, str]], int]:
    def fetch(url: str, headers: dict[str, str]) -> int:
        return table.get(url, 0)

    return fetch


def test_the_smoke_journey_passes_on_the_running_stack_and_names_each_wrong_value(
    tmp_path: Path,
) -> None:
    import local_stack_smoke

    rest = {"http://127.0.0.1:56321/rest/v1/": 200}
    names = _local_values(tmp_path, GOOD)
    status = json.dumps(RUNNING)
    assert (
        local_stack_smoke.smoke_failures(tmp_path, names, status, _answers(rest)) == []
    )
    wrong_port = {"supabase": {**GOOD["supabase"], "url": "http://127.0.0.1:56399"}}
    _local_values(tmp_path, wrong_port)
    assert local_stack_smoke.smoke_failures(
        tmp_path, names, status, _answers(rest)
    ) == [
        "environments/local.json supabase.url is http://127.0.0.1:56399, but the local stack serves http://127.0.0.1:56321",
        "environments/local.json supabase.url: GET http://127.0.0.1:56399/rest/v1/ answered nothing, not 200",
    ]
    wrong_key = {
        "supabase": {**GOOD["supabase"], "publishable": "sb_publishable_other"}
    }
    _local_values(tmp_path, wrong_key)
    assert local_stack_smoke.smoke_failures(
        tmp_path, names, status, _answers(rest)
    ) == [
        "environments/local.json supabase.publishable is not the local stack's publishable key"
    ]
    hosted = {"supabase": {**GOOD["supabase"], "url": "https://ref.supabase.co"}}
    _local_values(tmp_path, hosted)
    assert local_stack_smoke.smoke_failures(
        tmp_path,
        names,
        json.dumps({**RUNNING, "API_URL": "https://ref.supabase.co"}),
        _answers(rest),
    ) == [
        "environments/local.json supabase.url is https://ref.supabase.co, not an http URL on this machine; point it at the local stack"
    ]
    assert local_stack_smoke.smoke_failures(tmp_path, names, None, _answers(rest)) == [
        "pass the output of `supabase status -o json` with --supabase-status"
    ]


def test_the_appwrite_smoke_journey_fails_on_a_wrong_project_id(tmp_path: Path) -> None:
    import local_stack_smoke

    subprocess.run(["git", "init", "-q"], cwd=tmp_path, check=True)
    _write(tmp_path, "appwrite.config.json", "{}\n")
    endpoint = "http://localhost:58080/v1"
    values = {
        "appwrite": {
            "endpoint": endpoint,
            "projectName": "App",
            "projectId": "app-local",
        }
    }
    _write(tmp_path, "environments/local.json", json.dumps(values))
    answers = {f"{endpoint}/health/version": 200}

    def fetch(url: str, headers: dict[str, str]) -> int:
        if url == f"{endpoint}/locale/codes":
            return 200 if headers.get("X-Appwrite-Project") == "app-local" else 404
        return answers.get(url, 0)

    names = ["appwrite.config.json", "environments/local.json"]
    assert local_stack_smoke.smoke_failures(tmp_path, names, None, fetch) == []
    values["appwrite"]["projectId"] = "app-other"
    _write(tmp_path, "environments/local.json", json.dumps(values))
    assert local_stack_smoke.smoke_failures(tmp_path, names, None, fetch) == [
        f"environments/local.json appwrite.projectId: GET {endpoint}/locale/codes answered 404, not 200"
    ]


def _suite(files: dict[str, str]) -> tuple[object, str]:
    import local_stack

    return local_stack.e2e_suite(sorted(files), files)


def test_a_suite_in_a_nested_package_or_flutter_folder_is_found() -> None:
    import local_stack

    nested = {
        "package.json": '{"workspaces": ["web"]}',
        "web/package.json": '{"scripts": {"test:e2e": "playwright test"}}',
    }
    assert _suite(nested) == (local_stack.Suite("bun run test:e2e", "web", "bun"), "")
    flutter = {
        "pubspec.yaml": "",
        "integration_test/app_test.dart": "",
        "test/integration_test/login_test.dart": "",
    }
    assert _suite(flutter) == (
        local_stack.Suite(
            "flutter test integration_test test/integration_test", "", "flutter"
        ),
        "",
    )
    drive = {
        "pubspec.yaml": "",
        "test_driver/app.dart": "",
        "test_driver/app_test.dart": "",
    }
    assert _suite(drive) == (local_stack.Suite("flutter drive", "", "drive"), "")
    app = {"app/pubspec.yaml": "", "app/integration_test/app_test.dart": ""}
    assert _suite(app) == (
        local_stack.Suite("flutter test integration_test", "app", "flutter"),
        "",
    )


def test_a_project_with_e2e_tests_but_no_runnable_suite_names_what_it_has() -> None:
    variants = {
        "package.json": "{}",
        "site/package.json": '{"scripts": {"test:e2e:checkout": "x", "test:e2e:prod-login": "y"}}',
    }
    assert _suite(variants) == (
        None,
        "site/package.json has E2E scripts (test:e2e:checkout, test:e2e:prod-login) but none named `test:e2e`; add `test:e2e` that runs the ones that work against environments/local.json",
    )
    folder = {
        "package.json": '{"scripts": {"test:site": "playwright test"}}',
        "tests/e2e/login.spec.ts": "",
    }
    assert _suite(folder) == (
        None,
        "tests/e2e holds E2E tests, but no package script named `test:e2e` runs them; add one that runs them against environments/local.json",
    )
    several = {
        "a/package.json": '{"scripts": {"test:e2e": "x"}}',
        "b/package.json": '{"scripts": {"e2e": "y"}}',
    }
    assert (
        "several packages have an E2E script (a/package.json, b/package.json)"
        in _suite(several)[1]
    )


def test_fixed_compose_names_and_a_script_without_stop_fail(tmp_path: Path) -> None:
    root = _hosted_app(tmp_path, {"appwrite.config.json": '{"projectId": "app"}\n'})
    named = COMPOSE + "networks:\n  gateway:\n    name: gateway\n"
    _complete(root, APPWRITE_SCRIPT, {"appwrite/docker-compose.yml": named})
    assert _findings(root) == [
        "appwrite/docker-compose.yml:1 fixes a container, network or volume name; remove `container_name:` and fixed `name:` lines so each checkout's stack gets its own names"
    ]
    _write(root, "appwrite/docker-compose.yml", COMPOSE + "networks:\n  gateway:\n")
    assert _findings(root) == []
    no_stop = APPWRITE_SCRIPT.replace(
        'if [ "${1:-}" = stop ]', 'if [ "${1:-}" = halt ]'
    )
    _write(root, "scripts/local-stack.sh", no_stop)
    assert _findings(root) == [
        "scripts/local-stack.sh:1 does not stop the stack when called as `sh scripts/local-stack.sh stop`"
    ]


def _compose_hits(root: Path, compose: str) -> list[str]:
    _write(root, "appwrite/docker-compose.yml", compose)
    return _findings(root)


def _label_hit(value: str) -> str:
    return (
        f"appwrite/docker-compose.yml:1 sets the label `traefik.docker.network` to the fixed name `{value}`, "
        "but each checkout's stack names its own networks; write `${COMPOSE_PROJECT_NAME}_<network>`, "
        "where `<network>` is the network's key under `networks:`"
    )


def _labelled(labels: str, networks: str = "") -> str:
    return COMPOSE.replace("  redis:\n", f"    labels:\n{labels}  redis:\n") + networks


def test_a_fixed_traefik_network_label_fails_naming_the_working_value(
    tmp_path: Path,
) -> None:
    root = _hosted_app(tmp_path, {"appwrite.config.json": '{"projectId": "app"}\n'})
    fixed = _labelled(
        "      - traefik.docker.network=appwrite\n", "networks:\n  appwrite:\n"
    )
    _complete(root, APPWRITE_SCRIPT, {"appwrite/docker-compose.yml": fixed})
    assert _findings(root) == [_label_hit("appwrite")]
    working = fixed.replace("=appwrite", "=${COMPOSE_PROJECT_NAME}_appwrite")
    assert _compose_hits(root, working) == []


def test_each_form_of_a_fixed_traefik_network_label_is_read(tmp_path: Path) -> None:
    root = _hosted_app(tmp_path, {"appwrite.config.json": '{"projectId": "app"}\n'})
    _complete(root, APPWRITE_SCRIPT)
    for labels in (
        "      - traefik.docker.network=web\n",
        '      - "traefik.docker.network=web"\n',
        "      - 'traefik.docker.network=web'  # the proxy\n",
        "      traefik.docker.network: web\n",
        '      "traefik.docker.network": "web"\n',
        "      traefik.docker.network: 'web' # the proxy\n",
    ):
        assert _compose_hits(root, _labelled(labels)) == [_label_hit("web")], labels
    twice = _labelled(
        "      - traefik.docker.network=web\n      - traefik.docker.network=web\n"
        "      - traefik.docker.network=back\n"
    )
    assert _compose_hits(root, twice) == [_label_hit("web"), _label_hit("back")]
    spread = '      labels: [\n        "traefik.docker.network=web",\n      ]\n'
    assert _compose_hits(root, _labelled(spread)) == [_label_hit("web")]


def test_a_traefik_label_that_needs_no_change_passes(tmp_path: Path) -> None:
    root = _hosted_app(tmp_path, {"appwrite.config.json": '{"projectId": "app"}\n'})
    _complete(root, APPWRITE_SCRIPT)
    label = "      - traefik.docker.network=proxy\n"
    for compose in (
        _labelled('      traefik.docker.network: "${PROXY_NETWORK}"\n'),
        _labelled("      # - traefik.docker.network=proxy\n"),
        _labelled(label, "networks:\n  proxy:\n    external: true\n"),
        _labelled(label, "networks:\n  proxy: {external: true}\n"),
        _labelled(label, "networks:\n  proxy:\n    external: True\n"),
        _labelled(label, "networks:\n    proxy:\n        name: proxy\n"),
        _labelled(label, "networks:\n  proxy: {name: proxy}\n"),
        _labelled("      - traefik.docker.network=\n"),
        _labelled('      - "traefik.docker.network="\n'),
        _labelled("      traefik.docker.network: # none\n"),
    ):
        assert _compose_hits(root, compose) == [], compose
    renamed = _labelled(
        label,
        "networks:\n  edge:\n    name: proxy  # shared\n    external: true\n",
    )
    kept = _labelled(label, "networks:\n  proxy:\n    name: proxy\n")
    assert [hit for hit in _compose_hits(root, kept) if "traefik" in hit] == []
    assert not any("traefik" in hit for hit in _compose_hits(root, renamed))
    other = _labelled(label, "networks:\n  proxy:\n  shared:\n    external: true\n")
    assert _compose_hits(root, other) == [_label_hit("proxy")]


FLAGS = "--trace=retain-on-failure --output=test-results"
RUN = "bun run test:e2e"
XVFB = "xvfb-run --auto-servernum --server-args='-screen 0 1280x720x24'"
DIRECT = "as a direct command or inside `$( )`"
SHELL_FORMS = [
    (f"exec {RUN} {FLAGS}", False),
    (f"APP_ENVIRONMENT_FILE=environments/local.json exec {RUN} {FLAGS}", False),
    (f"exec {RUN} --output=test-results --trace=retain-on-failure", False),
    (f"exec {RUN} --trace retain-on-failure --output test-results", False),
    (f"exec {RUN} \"--trace=retain-on-failure\" '--output=test-results'", False),
    (f"exec {RUN} --trace=retain-on-failure --output=test-results-ci", True),
    (f"exec {RUN} --trace=retain-on-failure-x --output=test-results", True),
    (f"exec {RUN} # {FLAGS}", False),
    (f"# exec {RUN} {FLAGS}\n  exec {RUN}", True),
    (
        f"exec {RUN} \\\n    --trace=retain-on-failure \\\n    --output=test-results",
        False,
    ),
    (f"{RUN} || {{ echo To replay: {RUN} {FLAGS}; exit 1; }}", True),
    (f"{RUN} {FLAGS} || {{ echo To replay: {RUN} {FLAGS}; exit 1; }}", False),
    (f'log=$({RUN} {FLAGS}) || {{ echo "$log"; exit 1; }}', False),
    (f'log="$({RUN} {FLAGS} 2>&1)" || exit 1', False),
    (f"log=$(echo $({RUN} {FLAGS}))", False),
    (f"sh -eu <<'RUN'\n{RUN} {FLAGS}\nRUN", False),
    (f"sh -eu <<-RUN\n\t{RUN} {FLAGS}\n\tRUN", False),
    (f"cat <<'RUN' > replay.txt\n{RUN} {FLAGS}\nRUN\n  exec {RUN}", True),
    (f'sh -c "{RUN} {FLAGS}"', False),
    (f"{RUN} {FLAGS} && echo done", False),
    (f"{RUN} {FLAGS} | tee e2e.log", False),
    (f"if ! {RUN} {FLAGS}; then exit 1; fi", False),
    (f"time {RUN} {FLAGS}", False),
    (f"env CI=1 {RUN} {FLAGS}", False),
    (f"({RUN} {FLAGS})", False),
    (f"e2e() {{ {RUN} {FLAGS}; }}\n  e2e", False),
    (f'case "$1" in e2e) exec {RUN} {FLAGS} ;; esac', False),
    (f"mise exec -- {RUN} {FLAGS}", False),
    (f"{RUN} || {{ echo To replay: mise exec -- {RUN} {FLAGS}; exit 1; }}", True),
    (f"echo '$({RUN} {FLAGS})'\n  exec {RUN}", True),
    (f'bash -euo pipefail -c "{RUN} {FLAGS}"', False),
    (f'bash -o pipefail -c "{RUN} {FLAGS}"', False),
    (
        f"cat <<'RUN' > replay.txt && sh other.sh\n{RUN} {FLAGS}\nRUN\n  exec {RUN}",
        True,
    ),
    (f"for attempt in 1; do {RUN} {FLAGS}; done", False),
    (f"while true; do {RUN} {FLAGS}; break; done", False),
    (f"{RUN} {FLAGS} |& tee e2e.log", False),
    (f"{RUN} {FLAGS} &\n  wait $!", False),
    (f"true &&\n    {RUN} {FLAGS}", False),
    (f"command {RUN} {FLAGS}", False),
    (f"xvfb-run {RUN} {FLAGS}", False),
    (f"xvfb-run -a {RUN} {FLAGS}", False),
    (f'xvfb-run -s "-screen 0 1280x720x24" {RUN} {FLAGS}', False),
    (f"{XVFB} {RUN} {FLAGS}", False),
    (f"timeout 600 {RUN} {FLAGS}", False),
    (f"timeout -k 5 600 {RUN} {FLAGS}", False),
    (f"timeout --signal=KILL 10m {RUN} {FLAGS}", False),
    (f"timeout 600 xvfb-run -a {RUN} {FLAGS}", False),
    (f"xvfb-run -a {RUN}", True),
    (f"{XVFB} {RUN}", True),
    (f"timeout -k 5 600 {RUN}", True),
    (f"timeout --signal=KILL 10m {RUN}", True),
    (f"log=`{RUN} {FLAGS}` || exit 1", False),
    (f"sh -eu <<< '{RUN} {FLAGS}'", False),
    (f"sh -eu << 'RUN'\n{RUN} {FLAGS}\nRUN", False),
    (
        f'if [ -n "${{E2E_DEBUG:-}}" ]; then log=$({RUN} {FLAGS}); else {RUN}; fi',
        True,
    ),
    (f"mise exec -- xvfb-run -a {RUN} {FLAGS}", False),
    (f"mise exec -- bash -c '{RUN} {FLAGS}'", False),
    (f"timeout --signal TERM 600 {RUN} {FLAGS}", False),
    (f"timeout --kill-after 5 600 {RUN} {FLAGS}", False),
    (f"xvfb-run --error-file /tmp/xvfb.log {RUN} {FLAGS}", False),
    (f"exec bun run test:e2e:ui {FLAGS}", True),
    ('bun run test:e2e --trace=retain-on-failure --output="test-results"', False),
    ("bun run test:e2e --trace=retain-on-failure --output=test-results>e2e.log", False),
    (f"exec {RUN} --trace=retain-on-failure --output='test-results'", False),
    (f"exec {RUN} --trace=retain-on-failure --output=test-results-old", True),
    (f"exec {RUN} --trace=retain-on-failure --output=test-results/sub", True),
    (f"exec {RUN} --trace=retain-on-failure --no-output=test-results", True),
    (f"exec {RUN} --trace=retain-on-failure x--output=test-results", True),
    (f"exec {RUN} --trace=retain-on-failure ---output=test-results", True),
    (f"exec {RUN} --trace=retain-on-failure --output=./test-results", True),
    (f"exec {RUN} --trace=retain-on-failure", True),
    (f"exec {RUN} --output=test-results", True),
    (
        'bun run test:e2e --trace=retain-on-failure --output="test-results${CI:+-ci}"',
        True,
    ),
    (f"exec {RUN} --trace=retain-on-failure --output=test-results$X", True),
    (f'exec {RUN} --trace=retain-on-failure --output="test-results"$X', True),
    (f'exec {RUN} --trace=retain-on-failure --output=test-results"-ci"', True),
    (f"exec {RUN} --trace=retain-on-failure --output=test-results\\ x", True),
    (f"exec {RUN} --trace=retain-on-failure --output=test-results}}", True),
    (f"exec {RUN} --trace=retain-on-failure$X --output=test-results", True),
    (f"exec {RUN} --trace=retain-on-failure --output=test-results; echo done", False),
    (f"log=$({RUN} --trace=retain-on-failure --output=test-results)", False),
    (f"{RUN} --trace=retain-on-failure --output=test-results && next", False),
    (f"{RUN} --trace=retain-on-failure --output=test-results | tee log", False),
    (f"{RUN} --trace=retain-on-failure --output=test-results& wait $!", False),
    (f"{RUN} --trace=retain-on-failure --output=test-results|tee log", False),
    (f'exec {RUN} --trace=retain-on-failure "--output=test-results"', False),
    (f"exec {RUN} --trace=retain-on-failure '--output=test-results'", False),
]
