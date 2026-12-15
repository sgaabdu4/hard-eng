"""Tests for HE-ENV-CONFIG JSON validation, parity, hosted values, secrets, and collisions."""

from __future__ import annotations

import base64
import json
from pathlib import Path

import env_config
import env_config_parity as parity
import env_config_values as values
import secret_text
import pytest
import whole_project
from test_env_config import SENTRY_DSN, _commit_all, _make_clean_hosted_repo, _write


def test_env_config_reads_project_files_beside_installed_files(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _make_clean_hosted_repo(tmp_path)
    installed = ".hooks/bundled.py"
    local = ".hooks/local.py"
    _write(tmp_path, ".hooks/hard-eng-source.json", json.dumps({"files": [installed]}))
    for name in (installed, local):
        _write(tmp_path, name, "value = 1\n")
    _commit_all(tmp_path)
    opened: set[str] = set()
    binary = whole_project.binary

    def record_read(name: str, data: bytes) -> bool:
        opened.add(name)
        return binary(name, data)

    monkeypatch.setattr(whole_project, "binary", record_read)
    env_config.env_config_quick_check(tmp_path, {}, {"environments/production.json"})
    assert opened & {installed, local} == {local}
    opened.clear()
    assert env_config.env_config_command(tmp_path) == 0
    assert opened & {installed, local} == {local}


def _jwt_sample() -> str:
    header = (
        base64.urlsafe_b64encode(b'{"alg":"HS256","typ":"JWT"}').decode().rstrip("=")
    )
    payload = base64.urlsafe_b64encode(b'{"sub":"user-1"}').decode().rstrip("=")
    return f"{header}.{payload}.signaturetoken123"


def test_strict_json_rejects_syntax_duplicates_constants_empty_and_depth() -> None:
    assert values.load_env_json("environments/local.json", "{bad")[0] is None
    _, dup_errs = values.load_env_json("environments/local.json", '{"a": 1, "a": 2}')
    assert any("duplicate key" in e for e in dup_errs)
    _, nan_errs = values.load_env_json("environments/local.json", '{"a": NaN}')
    assert any("unsupported JSON constant" in e for e in nan_errs)
    _, arr_errs = values.load_env_json("environments/local.json", "[1, 2]")
    assert any("must hold a JSON object" in e for e in arr_errs)
    _, empty_errs = values.load_env_json("environments/local.json", "{}")
    assert any("must not be empty" in e for e in empty_errs)
    deep_json = '{"nest":' * 70 + '{"leaf":"x"}' + "}" * 70
    _, depth_errs = values.load_env_json("environments/local.json", deep_json)
    assert any("maximum nesting depth" in e for e in depth_errs)
    _, sur_errs = values.load_env_json("environments/local.json", '{"k": "\\ud800"}')
    assert any("surrogate" in e for e in sur_errs)


def test_parity_checks_missing_keys_types_null_rules_and_array_shapes() -> None:
    local = values.flatten_json(
        {
            "apiUrl": "http://localhost:3000",
            "optional": None,
            "ports": [3000],
            "items": [{"id": "a", "name": "local"}],
        }
    )
    prod_ok = values.flatten_json(
        {
            "apiUrl": "https://api.example.com",
            "optional": "prod-val",
            "ports": [443],
            "items": [{"id": "b", "name": "prod"}],
        }
    )
    assert parity.parity_findings({"local": local, "production": prod_ok}) == []

    prod_bad = values.flatten_json(
        {
            "apiUrl": 123,
            "optional": ["cannot-replace-null-with-list"],
            "ports": ["443"],
            "items": [{"id": "b"}],
        }
    )
    findings = parity.parity_findings({"local": local, "production": prod_bad})
    assert any("apiUrl has mismatched JSON types" in f for f in findings)
    assert any("optional has mismatched JSON types" in f for f in findings)
    assert any("ports.[] has mismatched array element types" in f for f in findings)
    assert any(
        "misses keys present in other environments: items.[].name" in f
        for f in findings
    )


def test_hosted_values_reject_blank_null_placeholders_and_malformed_urls() -> None:
    leaves = values.flatten_json(
        {
            "emptyStr": "   ",
            "missingVal": None,
            "todoVal": "TODO",
            "yourVal": "YOUR_PROJECT_ID",
            "placeholderUrl": "https://<project>.example.com",
            "badUrl": "https://api.example.com:99999/v1",
            "badBareHost": "db.example.com:notaport",
            "badBracketHost": "[::1:5432",
            "arr": ["FIXME", "http:missing-slashes"],
        }
    )
    findings = parity.value_findings(
        "production", "environments/production.json", leaves
    )
    assert any("leaves emptyStr blank" in f for f in findings)
    assert any("sets missingVal to null" in f for f in findings)
    assert any("placeholder value at todoVal" in f for f in findings)
    assert any("placeholder value at yourVal" in f for f in findings)
    assert any("placeholder value at placeholderUrl" in f for f in findings)
    assert any("malformed URL at badUrl" in f for f in findings)
    assert any("malformed host/port at badBareHost" in f for f in findings)
    assert any("malformed host/port at badBracketHost" in f for f in findings)
    assert any("placeholder value at arr[0]" in f for f in findings)
    assert any("malformed URL at arr[1]" in f for f in findings)


def test_loopback_hosts_allowed_in_local_and_refused_in_hosted_envs() -> None:
    data: dict[str, object] = {
        "a": "http://localhost:8080",
        "b": "https://api.localhost/v1",
        "c": "http://127.0.0.1:5432",
        "d": "http://[::1]:8000",
        "e": "http://0.0.0.0:3000",
        "f": "http://[::ffff:127.0.0.1]:8080",
        "g": "http://127.1/api",
        "dbHost": "localhost:5432",
    }
    leaves = values.flatten_json(data)
    assert parity.value_findings("local", "environments/local.json", leaves) == []
    prod_findings = parity.value_findings(
        "production", "environments/production.json", leaves
    )
    assert len(prod_findings) == len(data)
    assert all("loopback host" in f for f in prod_findings)


def test_stripe_key_modes_enforced_across_environments() -> None:
    test_pk = "pk_" + "test_" + "51AbCdEf123456"
    live_pk = "pk_" + "live_" + "51XyZwVu654321"
    prod_errs = parity.value_findings(
        "production",
        "environments/production.json",
        values.flatten_json({"stripePublishableKey": test_pk}),
    )
    assert any("uses a test key" in e for e in prod_errs)
    stg_errs = parity.value_findings(
        "staging",
        "environments/staging.json",
        values.flatten_json({"stripePublishableKey": live_pk}),
    )
    assert any("uses a live publishable key" in e for e in stg_errs)


def test_secret_key_names_and_safe_metadata_or_public_qualifiers() -> None:
    assert secret_text.is_secret_key(("apiKey",))
    assert secret_text.is_secret_key(("privateKey",))
    assert secret_text.is_secret_key(("databaseUrl",))
    assert secret_text.is_secret_key(("authToken",))
    assert secret_text.is_secret_key(("secrets", "anything"))
    assert secret_text.is_secret_key(("serviceRole", "key"))
    assert secret_text.is_secret_key(("jwtSigningKey",))
    assert secret_text.is_secret_key(("supabaseServiceRoleKey",))
    assert not secret_text.is_secret_key(("signingKeyAlgorithm",))
    assert not secret_text.is_secret_key(("password", "minLength"))
    assert not secret_text.is_secret_key(("passwordPolicy", "minLength"))
    assert secret_text.is_secret_key(("credentials", "databaseUrl"))
    assert secret_text.is_secret_key(("jwtSigningKeys", "current"))
    assert secret_text.is_secret_key(("credentials", "webhookUrl"))
    assert secret_text.is_secret_key(("token", "webhookUrl"))
    assert not secret_text.is_secret_key(("token", "ttl"))
    assert not secret_text.is_secret_key(("password", "algorithm"))
    assert not secret_text.is_secret_key(("publicApiKey",))
    assert not secret_text.is_secret_key(("firebase", "apiKey"))
    assert not secret_text.is_secret_key(("tokenTtlSeconds",))
    assert not secret_text.is_secret_key(("passwordMinLength",))
    assert not secret_text.is_secret_key(("maxOutputTokens",))


def test_secret_values_detected_across_prefixes_headers_jwts_and_urls() -> None:
    stripe_sk = "sk_" + "live_" + "abcdefghijklmnop"
    gh_pat = "ghp_" + "a" * 36
    google_key = "AIza" + "SyA1234567890abcdefghijk"
    slack_hook = "https://hooks.slack.com/services/T00000000/B00000000/abcdefghijklmnop"
    assert secret_text.is_secret_value(stripe_sk)
    assert secret_text.is_secret_value(gh_pat)
    assert secret_text.is_secret_value("Bearer " + "x" * 20)
    assert secret_text.is_secret_value(_jwt_sample())
    assert secret_text.is_secret_value(slack_hook)
    assert secret_text.is_secret_value("postgres://user:secretpass@db.example.com/app")
    assert secret_text.is_secret_value(
        "https://cdn.example.com/f?signature=abcdef123456"
    )
    assert secret_text.is_secret_value(google_key, ("mapsKey",))
    assert not secret_text.is_secret_value(google_key, ("firebase", "apiKey"))
    assert not secret_text.is_secret_value(google_key, ("publicMapsKey",))


def test_collisions_detect_urls_ids_and_vendor_hosts_with_api_root_and_sentry_exemptions() -> (
    None
):
    stg = values.flatten_json(
        {
            "apiUrl": "https://api.vendor.com/v1",
            "projectId": "proj-stg",
            "sentryDsn": "https://abc123@o1.ingest.sentry.io/42",
            "webUrl": "https://APP.EXAMPLE.COM:443/",
            "supabaseUrl": "https://sharedref.supabase.co",
            "workerDomain": "shared-worker.workers.dev",
        }
    )
    prod = values.flatten_json(
        {
            "apiUrl": "https://api.vendor.com/v1/",
            "projectId": "proj-prod",
            "sentryDsn": "https://abc123@o1.ingest.sentry.io/42",
            "webUrl": "https://app.example.com",
            "supabaseUrl": "https://otherref.supabase.co",
            "backupSupabase": "https://sharedref.supabase.co/rest/v1",
            "workerDomain": "prod-worker.workers.dev",
        }
    )
    findings = parity.collision_findings({"staging": stg, "production": prod})
    assert any("share the same webUrl value" in f for f in findings)
    assert any(
        "share the same per-project backend host across fields" in f for f in findings
    )
    assert not any("apiUrl" in f for f in findings)
    assert not any("sentryDsn" in f for f in findings)


def test_shared_api_root_fails_when_sibling_project_ids_match() -> None:
    stg = values.flatten_json(
        {"apiUrl": "https://api.vendor.com/v1", "projectId": "same-proj"}
    )
    prod = values.flatten_json(
        {"apiUrl": "https://api.vendor.com/v1", "projectId": "same-proj"}
    )
    findings = parity.collision_findings({"staging": stg, "production": prod})
    assert any("share the same apiUrl value" in f for f in findings)
    assert any("share the same projectId value" in f for f in findings)


def test_only_production_must_be_isolated_and_account_level_ids_may_be_shared() -> None:
    shared_backend: dict[str, object] = {
        "apiUrl": "https://api.vendor.com/v1",
        "projectId": "proj-dev",
        "supabaseUrl": "https://devref.supabase.co",
        "publishableKey": "pk_test_devaaaaaaaaaaaaaaaaaaaaaaaa",
        "cloudflare": {"accountId": "acct-1", "zoneId": "zone-1"},
        "azure": {"tenantId": "tenant-1"},
    }
    prod: dict[str, object] = {
        "apiUrl": "https://api.vendor.com/v1",
        "projectId": "proj-prod",
        "supabaseUrl": "https://prodref.supabase.co",
        "publishableKey": "pk_live_prodaaaaaaaaaaaaaaaaaaaaaaa",
        "cloudflare": {"accountId": "acct-1", "zoneId": "zone-1"},
        "azure": {"tenantId": "tenant-1"},
    }
    parsed = {
        "local": values.flatten_json(shared_backend),
        "staging": values.flatten_json(shared_backend),
        "production": values.flatten_json(prod),
    }
    assert parity.collision_findings(parsed) == []

    parsed["production"] = values.flatten_json({**prod, "projectId": "proj-dev"})
    findings = parity.collision_findings(parsed)
    assert any(
        "share the same projectId value; production needs its own" in f
        for f in findings
    )


def _sentry(dsn: object, environment: object = "unset") -> dict[str, object]:
    sentry: dict[str, object] = {"dsn": dsn}
    if environment != "unset":
        sentry["environment"] = environment
    return {"apiUrl": "https://example.com", "sentry": sentry}


def _env_file_findings(root: Path, files: dict[str, dict[str, object]]) -> list[str]:
    names = []
    for env, data in files.items():
        path = f"environments/{env}.json"
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text(json.dumps(data), encoding="utf-8")
        names.append(path)
    declared = list(files)
    return env_config.validate_env_files(root, names, {}, declared, declared)[1]


def _local() -> dict[str, object]:
    return {
        "apiUrl": "http://localhost:8787",
        "sentry": {"dsn": None, "environment": "local"},
    }


def _hosted(env: str) -> dict[str, object]:
    return {
        "apiUrl": f"https://{env}.example.com",
        "sentry": {"dsn": SENTRY_DSN, "environment": env},
    }


def test_a_hosted_environment_without_a_sentry_dsn_fails(tmp_path: Path) -> None:
    plain: dict[str, object] = {"apiUrl": "https://example.com"}
    findings = _env_file_findings(
        tmp_path,
        {
            "local": {"apiUrl": "http://localhost:8787"},
            "staging": {"apiUrl": "https://staging.example.com"},
            "production": plain,
        },
    )
    assert findings == [
        'environments/production.json:1 holds no Sentry DSN; add sentry.dsn and sentry.environment set to "production"',
        'environments/staging.json:1 holds no Sentry DSN; add sentry.dsn and sentry.environment set to "staging"',
    ]


def test_a_sentry_dsn_tagged_with_another_environment_fails(tmp_path: Path) -> None:
    staging_tag = (
        'environments/staging.json:1 holds a Sentry DSN at sentry.dsn but sentry.environment is not "staging"; '
        'set sentry.environment to "staging"'
    )
    wrong = _env_file_findings(
        tmp_path,
        {
            "local": _local(),
            "staging": _sentry(SENTRY_DSN, "production"),
            "production": _hosted("production"),
        },
    )
    assert staging_tag in wrong
    missing = _env_file_findings(
        tmp_path,
        {
            "local": _local(),
            "staging": _sentry(SENTRY_DSN),
            "production": _hosted("production"),
        },
    )
    assert staging_tag in missing


def test_local_must_hold_the_sentry_dsn_as_null(tmp_path: Path) -> None:
    sending = _env_file_findings(
        tmp_path,
        {
            "local": _sentry(SENTRY_DSN, "local"),
            "production": _hosted("production"),
        },
    )
    assert sending == [
        "environments/local.json:1 must hold sentry.dsn as null so local sends no errors; set it to null"
    ]
    quiet = _env_file_findings(
        tmp_path, {"local": _local(), "production": _hosted("production")}
    )
    assert quiet == []


def test_a_local_only_project_needs_no_sentry_dsn(tmp_path: Path) -> None:
    findings = _env_file_findings(tmp_path, {"local": {"apiUrl": "http://localhost"}})
    assert findings == []


def test_a_self_hosted_sentry_dsn_passes(tmp_path: Path) -> None:
    own_host = "https://0123456789abcdef0123456789abcdef@errors.example.com/12"
    findings = _env_file_findings(
        tmp_path,
        {
            "local": _local(),
            "production": _sentry(own_host, "production"),
        },
    )
    assert findings == []


def _apps(env: str, dsn: object, tag: object) -> dict[str, object]:
    return {
        "apiUrl": f"https://{env}.example.com",
        "apps": [{"name": "web", "sentry": {"dsn": dsn, "environment": tag}}],
    }


def test_a_sentry_dsn_inside_an_array_entry_is_checked_with_its_own_tag(
    tmp_path: Path,
) -> None:
    only_array = _env_file_findings(
        tmp_path,
        {
            "local": _apps("local", None, "local"),
            "production": _apps("production", SENTRY_DSN, "production"),
        },
    )
    assert only_array == []

    wrong_tag = _apps("production", SENTRY_DSN, "staging")
    wrong_tag["sentry"] = {"dsn": SENTRY_DSN, "environment": "production"}
    local = _apps("local", None, "local")
    local["sentry"] = {"dsn": None, "environment": "local"}
    findings = _env_file_findings(tmp_path, {"local": local, "production": wrong_tag})
    assert findings == [
        'environments/production.json:1 holds a Sentry DSN at apps.[].sentry.dsn but apps.[].sentry.environment is not "production"; set apps.[].sentry.environment to "production"'
    ]

    live_local = _apps("local", SENTRY_DSN, "local")
    live_local["sentry"] = {"dsn": None, "environment": "local"}
    prod = _apps("production", SENTRY_DSN, "production")
    prod["sentry"] = {"dsn": SENTRY_DSN, "environment": "production"}
    sending = _env_file_findings(tmp_path, {"local": live_local, "production": prod})
    assert sending == [
        "environments/local.json:1 must hold apps.[].sentry.dsn as null so local sends no errors; set it to null"
    ]


def test_a_sentry_dsn_with_a_trailing_slash_or_no_scheme_fails(tmp_path: Path) -> None:
    for stored in (SENTRY_DSN + "/", SENTRY_DSN.removeprefix("https:")):
        findings = _env_file_findings(
            tmp_path,
            {
                "local": _local(),
                "production": _sentry(stored, "production"),
            },
        )
        assert findings == [
            (
                "environments/production.json:1 holds a Sentry DSN at sentry.dsn that SDKs cannot read; "
                "write it as https://<key>@<host>/<project id> with no trailing slash"
            )
        ]
    plain_http = "http://0123456789abcdef@errors.example.com/12"
    assert (
        _env_file_findings(
            tmp_path,
            {"local": _local(), "production": _sentry(plain_http, "production")},
        )
        == []
    )


def test_the_missing_dsn_advice_names_the_path_other_environments_use(
    tmp_path: Path,
) -> None:
    findings = _env_file_findings(
        tmp_path,
        {
            "local": {"sentryDsn": None, "environment": "local"},
            "staging": {"sentryDsn": SENTRY_DSN, "environment": "staging"},
            "production": {"apiUrl": "https://example.com"},
        },
    )
    assert (
        'environments/production.json:1 holds no Sentry DSN; add one at sentryDsn with environment set to "production"'
        in findings
    )
    assert not any("sentry.dsn" in finding for finding in findings)
