"""Tests for HE-ENV-CONFIG dotenv hygiene and .gitignore coverage."""

from __future__ import annotations

from pathlib import Path

import env_config_dotenv as dotenv
from test_env_config import _commit_all, _init_git


def test_example_suffixes_allowed_while_local_dotenv_files_are_refused() -> None:
    assert not dotenv.is_forbidden_local_dotenv(".env.example")
    assert not dotenv.is_forbidden_local_dotenv(".env.local.sample")
    assert not dotenv.is_forbidden_local_dotenv(".env.production.template")
    assert not dotenv.is_forbidden_local_dotenv(".env.dist")
    assert dotenv.is_forbidden_local_dotenv(".env")
    assert dotenv.is_forbidden_local_dotenv(".env.local")
    assert dotenv.is_forbidden_local_dotenv(".env.STAGING.LOCAL")
    assert dotenv.is_dotenv_variant(".env.staging")
    assert dotenv.is_dotenv_variant(".env.qa", ["local", "qa", "production"])
    assert not dotenv.is_dotenv_variant(".env.staging.example")


def test_gitignore_coverage_accepts_repo_rules_and_refuses_root_only_or_local_exclude(
    tmp_path: Path,
) -> None:
    _init_git(tmp_path)
    (tmp_path / ".gitignore").write_text(".env.local\n.env.*.local\n", encoding="utf-8")
    assert dotenv.gitignore_covers_local_env(tmp_path)

    (tmp_path / ".gitignore").write_text(
        "/.env.local\n/.env.*.local\n", encoding="utf-8"
    )
    assert not dotenv.gitignore_covers_local_env(tmp_path)

    (tmp_path / ".gitignore").write_text(
        ".env.local\n.env.*.local\n!.env.staging.local\n", encoding="utf-8"
    )
    assert not dotenv.gitignore_covers_local_env(tmp_path)

    (tmp_path / ".gitignore").write_text("# empty\n", encoding="utf-8")
    (tmp_path / ".git/info/exclude").write_text(
        ".env.local\n.env.*.local\n", encoding="utf-8"
    )
    assert not dotenv.gitignore_covers_local_env(tmp_path)


def test_gitignore_symlink_is_refused(tmp_path: Path) -> None:
    _init_git(tmp_path)
    (tmp_path / "real.ignore").write_text(
        ".env.local\n.env.*.local\n", encoding="utf-8"
    )
    (tmp_path / ".gitignore").symlink_to(tmp_path / "real.ignore")
    assert not dotenv.gitignore_covers_local_env(tmp_path)


def test_tracked_local_dotenv_and_legacy_variants_are_reported(
    tmp_path: Path,
) -> None:
    _init_git(tmp_path)
    (tmp_path / ".gitignore").write_text(".env.local\n.env.*.local\n", encoding="utf-8")
    (tmp_path / ".env").write_text("SECRET=1\n", encoding="utf-8")
    (tmp_path / ".env.staging").write_text(
        "API_URL=https://shared.example.com\n"
        "SUPABASE_URL=https://sameproj.supabase.co\n",
        encoding="utf-8",
    )
    (tmp_path / ".env.production").write_text(
        "API_URL=https://shared.example.com\n"
        "BACKEND_URL=https://sameproj.supabase.co/rest/v1\n",
        encoding="utf-8",
    )
    (tmp_path / ".env.example").write_text(
        "API_URL=https://example.com\n", encoding="utf-8"
    )
    _commit_all(tmp_path, "commit")

    names = [".gitignore", ".env", ".env.staging", ".env.production", ".env.example"]
    findings, _, candidates = dotenv.dotenv_scan_state(
        tmp_path, names, ["local", "staging", "production"]
    )
    assert any(".env:1 must stay untracked" in f for f in findings)
    assert any(
        ".env.staging:1 stores environment config outside environments/" in f
        for f in findings
    )
    assert not any(".env.example" in f for f in findings)
    assert ".env.example" not in candidates
