"""Regression tests for Deno jscpd ignore rules, negated exclude globs, inline specs, and test switch-offs."""

import json
from datetime import UTC, datetime
from pathlib import Path

import comments
import deno_setup
import pytest
import reports
from conftest import commit, init


def _seed(directory: Path, files: dict[str, str]) -> Path:
    init(directory)
    for rel_path, content in files.items():
        dest = directory / rel_path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(content, encoding="utf-8")
    commit(directory, "seed")
    return directory


def test_deno_negated_glob_exclude_and_jscpd_ancestor_and_root_relative_ignores(
    tmp_path: Path,
) -> None:
    """Negated globs in exclude do not restore dropped files, and jscpd catches ancestor dir ignores and scan-root-relative --ignore."""
    repo = _seed(
        tmp_path / "r9-excludes",
        {
            "deno.json": json.dumps(
                {
                    "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
                    "exclude": ["src/*", "!src/*.ts"],
                }
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "src/original.ts": "export const value = 1;\n",
            "src/copies/copy.ts": "export const value = 1;\n",
        },
    )
    assert deno_setup.deno_settings_switch_offs(
        repo, "deno.json", (repo / "deno.json").read_text(encoding="utf-8")
    )
    exact_restore = json.dumps(
        {
            "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
            "exclude": ["src/original.ts", "!src/original.ts"],
        }
    )
    assert not deno_setup.deno_settings_switch_offs(repo, "deno.json", exact_restore)

    prod = {repo / "src/original.ts", repo / "src/copies/copy.ts"}
    group = {"name": "app", "path": ".", "language": "deno", "checks": []}
    with pytest.raises(ValueError, match="excludes production source"):
        deno_setup.validate_deno_jscpd(
            repo,
            group,
            ["jscpd", "--ignore", "copies/copy.ts", "src"],
            prod,
        )

    (repo / ".ignore").write_text(
        "src/copies/\n!src/copies/copy.ts\n", encoding="utf-8"
    )
    with pytest.raises(ValueError, match=r"ignored by .*\.ignore"):
        deno_setup.validate_deno_jscpd(repo, group, ["jscpd", "src"], prod)


def test_deno_custom_test_path_template_key_switch_off_and_unversioned_inline_spec(
    tmp_path: Path,
) -> None:
    """Catch Deno.test skips in non-standard included paths and template-literal keys, and resolve unversioned inline specs."""
    repo = _seed(
        tmp_path / "r9-skip-inline",
        {
            "deno.json": json.dumps(
                {
                    "compilerOptions": {"types": ["./.hooks/untrusted-input.d.ts"]},
                    "test": {"include": ["checks/scenario.ts"]},
                }
            )
            + "\n",
            "deno.lock": json.dumps(
                {
                    "version": "5",
                    "specifiers": {"npm:is-number@*": "6.0.0"},
                }
            )
            + "\n",
            ".hooks/untrusted-input.d.ts": "interface JSON { parse(t: string): unknown; }\n",
            "checks/scenario.ts": 'Deno.test({ name: "s", [`ignore`]: true, fn() {} });\n',
            "src/app.ts": 'import isNumber from "npm:is-number";\nexport const ok = isNumber(1);\n',
            "src/doc.ts": "export const example = 'import \"npm:is-number@6.0.0\";';\n",
        },
    )
    hits = comments.marks_in_file(
        repo,
        "checks/scenario.ts",
        [(1, 'Deno.test({ name: "s", [`ignore`]: true, fn() {} });')],
        "adds",
    )
    assert any("checks/scenario.ts:1" in hit for hit in hits)

    assert deno_setup.inline_external_files(repo) == ["src/app.ts"]
    assert deno_setup.deno_inline_specs(repo) == [("npm:is-number", "6.0.0")]
    stale = deno_setup.deno_stale(
        "",
        lambda _url: {
            "versions": {"6.0.0": {}, "7.0.0": {}},
            "time": {
                "6.0.0": "2020-01-01T00:00:00.000Z",
                "7.0.0": "2020-02-01T00:00:00.000Z",
            },
        },
        datetime(2026, 1, 1, tzinfo=UTC),
        directory=repo,
    )
    assert stale == [("npm:is-number", "6.0.0", "7.0.0")]


def test_deno_all_inline_entrypoints_in_repair_and_audit_jsr_scope_note(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """Repair hints include every inline entrypoint (4+ files) and deno audit prints an explicit scope note when JSR deps exist."""
    repo = _seed(
        tmp_path / "r9-four-entries",
        {
            "deno.json": "{}\n",
            "a.ts": 'import "npm:is-number@6.0.0";\n',
            "b.ts": 'import "npm:is-number@6.0.0";\n',
            "c.ts": 'import "npm:is-number@6.0.0";\n',
            "d.ts": 'import "npm:is-number@6.0.0";\n',
            "string_only.ts": 'export const text = `import "npm:left-pad@1.0.0";`;\n',
        },
    )
    assert deno_setup.inline_external_files(repo) == ["a.ts", "b.ts", "c.ts", "d.ts"]
    with pytest.raises(ValueError) as exc:
        deno_setup.deno_dependency(repo)
    assert (
        "--entrypoint a.ts --entrypoint b.ts --entrypoint c.ts --entrypoint d.ts"
        in str(exc.value)
    )

    step = deno_setup.deno_freshness_step(
        repo, ["deno", "outdated", "--latest"], [("npm:is-number", "6.0.0", "7.0.0")]
    )
    assert "--entrypoint d.ts" in step

    jsr_repo = _seed(
        tmp_path / "r9-jsr-audit",
        {
            "deno.json": json.dumps(
                {"imports": {"@std/assert": "jsr:@std/assert@1.0.0"}}
            )
            + "\n",
            "deno.lock": json.dumps(
                {
                    "version": "5",
                    "specifiers": {"jsr:@std/assert@1.0.0": "1.0.0"},
                    "jsr": {"@std/assert@1.0.0": {"integrity": "abc"}},
                }
            )
            + "\n",
        },
    )
    audit_report = jsr_repo / "audit.txt"
    audit_report.write_text("No known vulnerabilities found\n", encoding="utf-8")
    reports.validate_deno_audit(audit_report, jsr_repo)
    assert "JSR packages" in capsys.readouterr().out
