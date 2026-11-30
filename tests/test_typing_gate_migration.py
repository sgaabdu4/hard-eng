"""Regression tests for typing-gate migration across JS/TS, Python, Deno, and Dart (#795)."""

import json
from pathlib import Path
from types import ModuleType

import pytest
from conftest import SOURCE, commit, init
from gate_config import (
    Gate,
    GateConfig,
    Group,
    load_groups,
    parse_config,
    repository_files,
    validate_group,
    validate_required_checks,
)
from gate_hygiene import reconcile_project_typecheck, validate_gate_hygiene
from shipping import ShippingPolicy
from untrusted_input import strict_typing_rules

DEAD_CODE_FLAGS = ["--allowUnreachableCode", "false", "--allowUnusedLabels", "false"]


def _js_template_types_command() -> list[str]:
    template = json.loads(
        (SOURCE / ".agents/skills/he/templates/hard-eng.javascript.json").read_text()
    )
    return next(
        list(gate["command"])
        for gate in template["packages"][0]["checks"]
        if gate.get("role") == "types"
    )


def _old_js_types_command(tool: str = "tsc") -> list[str]:
    current = _js_template_types_command()
    assert current[-4:] == DEAD_CODE_FLAGS
    return [tool, *current[1:-4]]


def _js_repo_with_gates(
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    *,
    types_gates: list[Gate],
    typecheck_script: str | None = None,
) -> Path:
    root = tmp_path / "js-repo"
    root.parent.mkdir(parents=True, exist_ok=True)
    init(root)
    scripts: dict[str, str] = {
        "test:performance": "bun test perf",
        "test:coverage": "bun test --coverage",
    }
    if typecheck_script is not None:
        scripts["typecheck"] = typecheck_script
    (root / "package.json").write_text(
        json.dumps({"name": "fixture", "private": True, "scripts": scripts})
    )
    (root / "bun.lock").write_text('{"lockfileVersion": 1}\n')
    (root / "tsconfig.json").write_text('{"compilerOptions": {}, "include": ["src"]}\n')
    (root / "src").mkdir()
    (root / "src/index.ts").write_text("export const value: number = 1;\n")
    (root / "README.md").write_text("# Fixture\n")
    (root / "AGENTS.md").write_text("# Rules\n")
    for name in ("PRODUCT.md", "DESIGN.md"):
        (root / name).write_text((SOURCE / name).read_text())
    config = json.loads(
        (SOURCE / ".agents/skills/he/templates/hard-eng.javascript.json").read_text()
    )
    checks = [
        gate for gate in config["packages"][0]["checks"] if gate.get("role") != "types"
    ]
    checks.extend(types_gates)
    config["packages"][0]["checks"] = checks
    config["shipping"] = shipping_policy
    (root / "hard-eng.gates.json").write_text(json.dumps(config, indent=2) + "\n")
    commit(root, "initial installed repo")
    return root


def _load_package_checks(root: Path) -> list[Gate]:
    config = parse_config((root / "hard-eng.gates.json").read_text())
    return config["packages"][0]["checks"]


def _js_group(checks: list[Gate]) -> Group:
    return {
        "path": ".",
        "language": "javascript",
        "sources": ["src"],
        "checks": checks,
    }


def test_js_update_upgrades_strict_types_in_place_and_passes_gate_hygiene(
    installer: ModuleType, tmp_path: Path, shipping_policy: ShippingPolicy
) -> None:
    """Issue #795: an older repo with project-types `types` + managed `strict-types` upgrades in place without duplicate names."""
    custom_cmd = ["tsc", "-p", "tsconfig.app.json", "--noEmit"]
    old_strict_cmd = _old_js_types_command("tsc")
    root = _js_repo_with_gates(
        tmp_path,
        shipping_policy,
        typecheck_script="tsc --noEmit",
        types_gates=[
            {"name": "types", "role": "project-types", "command": list(custom_cmd)},
            {
                "name": "strict-types",
                "role": "types",
                "parallel": True,
                "command": list(old_strict_cmd),
            },
            {
                "name": "project-typecheck",
                "role": "project-typecheck",
                "parallel": True,
                "command": ["bun", "run", "typecheck"],
            },
        ],
    )

    installer.install(root)

    checks = _load_package_checks(root)
    names = [gate["name"] for gate in checks]
    assert len(names) == len(set(names)), f"Duplicate gate names: {names}"
    by_name = {gate["name"]: gate for gate in checks}
    assert by_name["types"]["role"] == "project-types"
    assert by_name["types"]["command"] == custom_cmd
    assert by_name["strict-types"]["role"] == "types"
    assert by_name["strict-types"]["command"] == _js_template_types_command()
    assert "project-typecheck" not in by_name

    config = parse_config((root / "hard-eng.gates.json").read_text())
    validate_group(root, config["packages"][0], set())
    validate_required_checks(root, config, repository_files(root))
    assert load_groups(root)

    before_rerun = (root / "hard-eng.gates.json").read_text()
    installer.install(root)
    assert (root / "hard-eng.gates.json").read_text() == before_rerun


@pytest.mark.parametrize(
    ("tool", "gate_name"),
    [("tsc", "types"), ("tsgo", "types"), ("tsgo", "strict-types")],
    ids=["default-tsc", "default-tsgo", "strict-tsgo"],
)
def test_js_update_upgrades_default_tsc_and_tsgo_gates_without_demotion(
    installer: ModuleType,
    tmp_path: Path,
    shipping_policy: ShippingPolicy,
    tool: str,
    gate_name: str,
) -> None:
    """Default `tsc` and `tsgo` strict gates upgrade in place without demotion or redundant `tsc` additions."""
    old_cmd = _old_js_types_command(tool)
    root = _js_repo_with_gates(
        tmp_path,
        shipping_policy,
        types_gates=[
            {
                "name": gate_name,
                "role": "types",
                "parallel": True,
                "command": list(old_cmd),
            }
        ],
    )

    installer.install(root)

    checks = _load_package_checks(root)
    types_gates = [gate for gate in checks if "types" in gate.get("role", "")]
    expected_cmd = [tool, *_js_template_types_command()[1:]]
    assert len(types_gates) == 1
    assert types_gates[0]["name"] == gate_name
    assert types_gates[0]["role"] == "types"
    assert types_gates[0]["command"] == expected_cmd

    config = parse_config((root / "hard-eng.gates.json").read_text())
    validate_group(root, config["packages"][0], set())
    validate_required_checks(root, config, repository_files(root))

    before_rerun = (root / "hard-eng.gates.json").read_text()
    installer.install(root)
    assert (root / "hard-eng.gates.json").read_text() == before_rerun


def test_strict_typing_rules_preserves_custom_flags_and_avoids_duplicate_tsc_flags() -> (
    None
):
    """strict_typing_rules upgrades strict tsc/tsgo gates safely without duplicating flags or touching non-managed commands."""
    base = _old_js_types_command("tsc")
    full = _js_template_types_command()
    cases: list[tuple[str, list[str], list[str]]] = [
        ("types", list(full), list(full)),
        ("types", [*base, "--allowUnreachableCode", "false"], list(full)),
        ("types", [*base, "--allowUnusedLabels", "false"], list(full)),
        (
            "types",
            [*base, "--allowunreachablecode", "false"],
            [*base, "--allowunreachablecode", "false", "--allowUnusedLabels", "false"],
        ),
        (
            "types",
            [*base, "--allowUnreachableCode", "--skipLibCheck"],
            [
                *base,
                "--allowUnreachableCode",
                "--allowUnusedLabels",
                "false",
                "--skipLibCheck",
            ],
        ),
        (
            "types",
            ["tsc", "-p", "tsconfig.app.json", *base[1:]],
            ["tsc", "-p", "tsconfig.app.json", *full[1:]],
        ),
        (
            "types",
            [*base, "--skipLibCheck"],
            [*full, "--skipLibCheck"],
        ),
        (
            "types",
            ["bun", "x", *base],
            ["bun", "x", *full],
        ),
        (
            "types",
            ["bunx", "tsgo", *base[1:]],
            ["bunx", "tsgo", *full[1:]],
        ),
        ("types", [], []),
        ("types", ["bunx"], ["bunx"]),
        ("types", ["bun", "x"], ["bun", "x"]),
        ("types", ["tsc", "--noEmit"], ["tsc", "--noEmit"]),
        ("types", ["tsc", "--noEmit", "--strict"], ["tsc", "--noEmit", "--strict"]),
        (
            "types",
            ["tsc", "--noEmit", "--strict", "false", "--noCheck", "false"],
            ["tsc", "--noEmit", "--strict", "false", "--noCheck", "false"],
        ),
        (
            "types",
            ["tsc", "--noEmit", "--strict", "--noCheck", "true"],
            ["tsc", "--noEmit", "--strict", "--noCheck", "true"],
        ),
        ("types", ["bun", "run", "typecheck"], ["bun", "run", "typecheck"]),
        ("project-types", list(base), list(base)),
    ]
    for role, before, expected in cases:
        package: Group = {
            "path": ".",
            "language": "javascript",
            "checks": [{"name": "types", "role": role, "command": list(before)}],
        }
        strict_typing_rules(package)
        assert package["checks"][0]["command"] == expected
        strict_typing_rules(package)
        assert package["checks"][0]["command"] == expected


def test_js_update_heals_already_duplicated_strict_types_from_previous_buggy_release(
    installer: ModuleType, tmp_path: Path, shipping_policy: ShippingPolicy
) -> None:
    """Re-running setup heals configs already corrupted by the 270723df duplicate-name or double-tsc bug."""
    custom_cmd = ["tsc", "-p", "tsconfig.app.json", "--noEmit"]
    old_cmd = _old_js_types_command("tsc")
    new_cmd = _js_template_types_command()
    broken_root = _js_repo_with_gates(
        tmp_path / "broken",
        shipping_policy,
        types_gates=[
            {"name": "types", "role": "project-types", "command": list(custom_cmd)},
            {
                "name": "strict-types",
                "role": "project-types",
                "command": list(old_cmd),
            },
            {
                "name": "strict-types",
                "role": "types",
                "parallel": True,
                "command": list(new_cmd),
            },
        ],
    )
    broken_cfg = parse_config((broken_root / "hard-eng.gates.json").read_text())
    with pytest.raises(ValueError, match=r"duplicate gate name `strict-types`"):
        validate_gate_hygiene(broken_root, broken_cfg, {(".", "javascript")})

    installer.install(broken_root)

    healed_checks = _load_package_checks(broken_root)
    healed_types = [
        (gate["name"], gate["role"], gate["command"])
        for gate in healed_checks
        if "types" in gate.get("role", "")
    ]
    assert healed_types == [
        ("types", "project-types", custom_cmd),
        ("strict-types", "types", new_cmd),
    ]
    healed_cfg = parse_config((broken_root / "hard-eng.gates.json").read_text())
    validate_required_checks(broken_root, healed_cfg, repository_files(broken_root))
    assert load_groups(broken_root)

    doubled_root = _js_repo_with_gates(
        tmp_path / "doubled",
        shipping_policy,
        types_gates=[
            {"name": "types", "role": "project-types", "command": list(old_cmd)},
            {
                "name": "strict-types",
                "role": "types",
                "parallel": True,
                "command": list(new_cmd),
            },
        ],
    )
    installer.install(doubled_root)
    doubled_types = [
        (gate["name"], gate["role"], gate["command"])
        for gate in _load_package_checks(doubled_root)
        if "types" in gate.get("role", "")
    ]
    assert doubled_types == [("strict-types", "types", new_cmd)]

    custom_colliding = _js_group(
        [
            {
                "name": "strict-types",
                "role": "project-types",
                "command": list(custom_cmd),
            },
            {"name": "strict-types", "role": "types", "command": list(new_cmd)},
        ]
    )
    installer.configure_typing_checks(custom_colliding)
    healed_custom = [
        (gate["name"], gate["role"], gate["command"])
        for gate in custom_colliding["checks"]
        if "types" in gate.get("role", "")
    ]
    assert healed_custom == [
        ("project-types", "project-types", custom_cmd),
        ("strict-types", "types", new_cmd),
    ]
    validate_gate_hygiene(
        tmp_path, {"packages": [custom_colliding], "shared": []}, set()
    )

    double_custom_strict = _js_group(
        [
            {
                "name": "strict-types",
                "role": "project-types",
                "command": list(custom_cmd),
            },
            {
                "name": "strict-types",
                "role": "types",
                "command": ["tsc", "-p", "tsconfig.other.json", "--noEmit"],
            },
        ]
    )
    installer.configure_typing_checks(double_custom_strict)
    double_names = [gate["name"] for gate in double_custom_strict["checks"]]
    assert len(double_names) == len(set(double_names))
    assert "strict-types-2" in double_names
    validate_gate_hygiene(
        tmp_path, {"packages": [double_custom_strict], "shared": []}, set()
    )

    non_project_role_collision = _js_group(
        [
            {"name": "types", "role": "project-types", "command": list(old_cmd)},
            {
                "name": "strict-types",
                "command": ["tsc", "-p", "tsconfig.test.json", "--noEmit"],
            },
            {"name": "strict-types", "role": "types", "command": list(new_cmd)},
        ]
    )
    installer.configure_typing_checks(non_project_role_collision)
    first_healed = json.loads(json.dumps(non_project_role_collision["checks"]))
    installer.configure_typing_checks(non_project_role_collision)
    assert non_project_role_collision["checks"] == first_healed
    assert [
        (gate["name"], gate.get("role"))
        for gate in non_project_role_collision["checks"]
        if gate.get("role") in {None, "types", "project-types"}
    ] == [
        ("strict-types", None),
        ("strict-types-2", "types"),
    ]
    validate_gate_hygiene(
        tmp_path, {"packages": [non_project_role_collision], "shared": []}, set()
    )

    pinned_local_tsc = ["./node_modules/.bin/tsc", *old_cmd[1:]]
    pinned_collision = _js_group(
        [
            {
                "name": "strict-types",
                "role": "project-types",
                "command": list(pinned_local_tsc),
            },
            {"name": "strict-types", "role": "types", "command": list(new_cmd)},
        ]
    )
    installer.configure_typing_checks(pinned_collision)
    assert [
        (gate["name"], gate.get("role"), gate["command"])
        for gate in pinned_collision["checks"]
        if "types" in gate.get("role", "")
    ] == [
        ("project-types", "project-types", pinned_local_tsc),
        ("strict-types", "types", new_cmd),
    ]
    validate_gate_hygiene(
        tmp_path, {"packages": [pinned_collision], "shared": []}, set()
    )


@pytest.mark.parametrize(
    ("command", "should_match"),
    [
        (
            [*_old_js_types_command("tsc"), "--allowunusedlabels", "false"],
            True,
        ),
        (
            ["bunx", *_old_js_types_command("tsc")],
            True,
        ),
        (
            ["bun", "x", *_old_js_types_command("tsgo")],
            True,
        ),
        (
            ["bun", "x", "--no-install", *_old_js_types_command("tsc")],
            True,
        ),
        (
            ["bunx", "--bun", "--no-install", *_old_js_types_command("tsgo")],
            True,
        ),
        (
            ["./node_modules/.bin/tsc", *_old_js_types_command("tsc")[1:]],
            False,
        ),
        (
            ["bunx", "tsc@5.5.0", *_old_js_types_command("tsc")[1:]],
            False,
        ),
        (
            [
                "bun",
                "x",
                "-p",
                "typescript@5.5.0",
                *_old_js_types_command("tsc"),
            ],
            False,
        ),
        (
            ["npx", *_old_js_types_command("tsc")],
            False,
        ),
        (
            [*_old_js_types_command("tsc"), "--allowUnreachableCode", "true"],
            False,
        ),
        (
            [*_old_js_types_command("tsc"), "--skipLibCheck"],
            False,
        ),
    ],
    ids=[
        "lowercase-allowunusedlabels",
        "bunx-tsc",
        "bun-x-tsgo",
        "bun-x-no-install-tsc",
        "bunx-bun-no-install-tsgo",
        "local-node-modules-tsc",
        "version-pinned-bunx-tsc",
        "package-pinned-bun-x-tsc",
        "npx-not-matched",
        "weakened-unreachable-true",
        "extra-skip-lib-check",
    ],
)
def test_js_equivalent_case_and_bun_launcher_types_gates_are_not_duplicated(
    installer: ModuleType,
    tmp_path: Path,
    command: list[str],
    should_match: bool,
) -> None:
    """Case-insensitive tsc flags and bunx/bun x wrappers upgrade in place without adding a second compiler gate."""
    package: Group = {
        "path": ".",
        "language": "javascript",
        "sources": ["src"],
        "checks": [
            {"name": "types", "role": "types", "command": list(command)},
        ],
    }
    installer.configure_typing_checks(package)
    first = json.loads(json.dumps(package["checks"]))
    installer.configure_typing_checks(package)
    assert package["checks"] == first

    types_gates = [
        gate for gate in package["checks"] if "types" in gate.get("role", "")
    ]
    if should_match:
        assert len(types_gates) == 1
        assert types_gates[0]["name"] == "types"
        assert types_gates[0]["role"] == "types"
    else:
        assert [(g["name"], g["role"]) for g in types_gates] == [
            ("types", "project-types"),
            ("strict-types", "types"),
        ]
    validate_gate_hygiene(tmp_path, {"packages": [package], "shared": []}, set())


def test_bun_x_no_install_types_gate_subsumes_plain_project_typecheck(
    installer: ModuleType, tmp_path: Path, shipping_policy: ShippingPolicy
) -> None:
    """Setup neither adds nor retains a redundant `project-typecheck` when `types` uses `bun x --no-install tsc`."""
    old_cmd = ["bun", "x", "--no-install", *_old_js_types_command("tsc")]
    cases: tuple[tuple[str, list[Gate]], ...] = (
        ("without-existing", []),
        (
            "with-existing",
            [
                {
                    "name": "project-typecheck",
                    "role": "project-typecheck",
                    "parallel": True,
                    "command": ["bun", "run", "typecheck"],
                }
            ],
        ),
    )
    for case, extra_gates in cases:
        root = _js_repo_with_gates(
            tmp_path / case,
            shipping_policy,
            typecheck_script="tsc --noEmit",
            types_gates=[
                {
                    "name": "types",
                    "role": "types",
                    "parallel": True,
                    "command": list(old_cmd),
                },
                *extra_gates,
            ],
        )
        installer.install(root)
        checks = _load_package_checks(root)
        assert not any(g.get("role") == "project-typecheck" for g in checks)
        types_gates = [g for g in checks if "types" in g.get("role", "")]
        assert len(types_gates) == 1
        assert types_gates[0]["command"] == [
            "bun",
            "x",
            "--no-install",
            *_js_template_types_command(),
        ]
        config = parse_config((root / "hard-eng.gates.json").read_text())
        validate_group(root, config["packages"][0], set())
        validate_required_checks(root, config, repository_files(root))
        config["packages"][0]["checks"].append(
            {
                "name": "project-typecheck",
                "role": "project-typecheck",
                "command": ["bun", "run", "typecheck"],
            }
        )
        with pytest.raises(ValueError, match="subsumed by strict `types`"):
            validate_gate_hygiene(root, config, {(".", "javascript")})

    for label, script in (
        ("legacy-path", "./node_modules/typescript-legacy/bin/tsc --noEmit"),
        ("pinned-version", "bunx tsc@5.9.3 --noEmit"),
    ):
        pinned_root = _js_repo_with_gates(
            tmp_path / label,
            shipping_policy,
            typecheck_script=script,
            types_gates=[
                {
                    "name": "types",
                    "role": "types",
                    "parallel": True,
                    "command": list(old_cmd),
                }
            ],
        )
        installer.install(pinned_root)
        pinned_checks = _load_package_checks(pinned_root)
        assert any(g.get("role") == "project-typecheck" for g in pinned_checks)
        pinned_cfg = parse_config((pinned_root / "hard-eng.gates.json").read_text())
        validate_group(pinned_root, pinned_cfg["packages"][0], set())
        validate_required_checks(pinned_root, pinned_cfg, repository_files(pinned_root))


def test_configure_javascript_reuses_equivalent_typecheck_and_avoids_duplicate_names(
    installer: ModuleType, tmp_path: Path, shipping_policy: ShippingPolicy
) -> None:
    """configure_javascript skips adding a duplicate command and picks an unused name when project-typecheck exists."""
    old_cmd = ["bun", "x", "--no-install", *_old_js_types_command("tsc")]

    def _types_gate() -> Gate:
        return {
            "name": "types",
            "role": "types",
            "parallel": True,
            "command": list(old_cmd),
        }

    legacy_script = "./node_modules/typescript-legacy/bin/tsc --noEmit"
    reused_root = _js_repo_with_gates(
        tmp_path / "reused-legacy",
        shipping_policy,
        typecheck_script=legacy_script,
        types_gates=[
            _types_gate(),
            {
                "name": "legacy-types",
                "role": "project-types",
                "command": ["./node_modules/typescript-legacy/bin/tsc", "--noEmit"],
            },
        ],
    )

    def _validate(root: Path) -> list[Gate]:
        cfg = parse_config((root / "hard-eng.gates.json").read_text())
        validate_group(root, cfg["packages"][0], set())
        validate_required_checks(root, cfg, repository_files(root))
        return cfg["packages"][0]["checks"]

    installer.install(reused_root)
    reused_checks = _validate(reused_root)
    assert not any(g.get("role") == "project-typecheck" for g in reused_checks)
    assert any(g["name"] == "legacy-types" for g in reused_checks)

    def _pt(name: str, command: list[str]) -> Gate:
        return {"name": name, "role": "project-typecheck", "command": command}

    colliding_root = _js_repo_with_gates(
        tmp_path / "colliding-project-typecheck",
        shipping_policy,
        typecheck_script=legacy_script,
        types_gates=[
            _types_gate(),
            _pt("project-typecheck", ["tsc", "-p", "tsconfig.test.json", "--noEmit"]),
        ],
    )
    installer.install(colliding_root)
    before_rerun = (colliding_root / "hard-eng.gates.json").read_text()
    installer.install(colliding_root)
    assert (colliding_root / "hard-eng.gates.json").read_text() == before_rerun
    colliding_names = [g["name"] for g in _validate(colliding_root)]
    assert len(colliding_names) == len(set(colliding_names))
    assert {"project-typecheck", "project-typecheck-2"} <= set(colliding_names)

    manifest = json.loads((colliding_root / "package.json").read_text())
    manifest["scripts"]["typecheck"] = "tsc --noEmit"
    (colliding_root / "package.json").write_text(json.dumps(manifest))
    installer.install(colliding_root)
    after_names = [g["name"] for g in _validate(colliding_root)]
    assert "project-typecheck" in after_names
    assert "project-typecheck-2" not in after_names

    mise_root = _js_repo_with_gates(
        tmp_path / "mise-typecheck",
        shipping_policy,
        typecheck_script="tsc --noEmit",
        types_gates=[
            _types_gate(),
            _pt("project-typecheck", ["/usr/local/bin/bun", "run", "typecheck"]),
            _pt("project-typecheck-2", ["mise", "run", "typecheck"]),
        ],
    )
    installer.install(mise_root)
    mise_checks = _validate(mise_root)
    assert not any(g["name"] == "project-typecheck" for g in mise_checks)
    assert any(
        g["name"] == "project-typecheck-2"
        and g["command"] == ["mise", "run", "typecheck"]
        for g in mise_checks
    )

    hook_pkg = json.loads((mise_root / "package.json").read_text())
    hook_pkg["scripts"]["pretypecheck"] = "echo gen"
    (mise_root / "package.json").write_text(json.dumps(hook_pkg))
    hook_cfg = json.loads((mise_root / "hard-eng.gates.json").read_text())
    for gate in hook_cfg["packages"][0]["checks"]:
        if gate["command"] == ["mise", "run", "typecheck"]:
            gate["name"] = "project-typecheck"
    hook_cfg["packages"][0]["checks"].extend(
        [
            {
                **_pt("project-typecheck", ["pnpm", "run", "typecheck"]),
                "parallel": True,
            },
            _pt("project-typecheck", ["bun", "run", "typecheck"]),
        ]
    )
    (mise_root / "hard-eng.gates.json").write_text(json.dumps(hook_cfg))
    installer.install(mise_root)
    pt_pairs = [
        (g["name"], g["command"], g.get("parallel"))
        for g in _validate(mise_root)
        if g.get("role") == "project-typecheck"
    ]
    assert pt_pairs == [
        ("project-typecheck", ["mise", "run", "typecheck"], None),
        ("project-typecheck-2", ["bun", "run", "typecheck"], None),
    ]
    ordered: list[Gate] = [
        _pt("project-typecheck", ["pnpm", "run", "typecheck"]),
        {"name": "tests", "role": "tests", "command": ["bun", "test"]},
        _pt("project-typecheck-2", ["bun", "run", "typecheck"]),
    ]
    reconcile_project_typecheck(ordered, mise_root, "bun")
    assert [g["name"] for g in ordered] == ["project-typecheck", "tests"]
    assert ordered[0]["command"] == ["bun", "run", "typecheck"]


@pytest.mark.parametrize(
    ("language", "path", "role", "strict_name", "project_name", "custom_cmd"),
    [
        (
            "javascript",
            ".",
            "types",
            "strict-types",
            "project-types",
            ["tsc", "-p", "tsconfig.strict.json", "--noEmit"],
        ),
        (
            "javascript",
            ".",
            "typing-style",
            "strict-typing-style",
            "project-typing-style",
            ["biome", "lint", "--config-path", "custom.json", "."],
        ),
        (
            "python",
            ".",
            "types",
            "strict-types",
            "project-types",
            ["pyrefly", "check", "src"],
        ),
        (
            "python",
            ".",
            "annotations",
            "strict-annotations",
            "project-annotations",
            ["ruff", "check", ".", "--select", "ANN,E501"],
        ),
        (
            "deno",
            ".",
            "types",
            "strict-types",
            "project-types",
            ["deno", "check", "src/main.ts"],
        ),
        (
            "deno",
            ".",
            "typing-style",
            "strict-typing-style",
            "project-typing-style",
            ["biome", "lint", "--config-path", "deno-biome.json", "."],
        ),
        (
            "dart",
            "packages/app",
            "types",
            "strict-types-lint",
            "project-types-lint",
            ["dart", "analyze", "lib"],
        ),
    ],
    ids=[
        "js-types",
        "js-typing-style",
        "py-types",
        "py-annotations",
        "deno-types",
        "deno-typing-style",
        "dart-types",
    ],
)
def test_demoting_colliding_strict_gate_never_emits_duplicate_names_across_languages(
    installer: ModuleType,
    tmp_path: Path,
    language: str,
    path: str,
    role: str,
    strict_name: str,
    project_name: str,
    custom_cmd: list[str],
) -> None:
    """No language or typing role can emit duplicate gate names when demoting a non-matching strict-* gate."""
    (tmp_path / path).mkdir(parents=True, exist_ok=True)
    package: Group = {
        "path": path,
        "language": language,
        "sources": ["lib" if language == "dart" else "src"],
        "checks": [
            {"name": strict_name, "role": role, "command": list(custom_cmd)},
        ],
    }

    installer.configure_typing_checks(package)
    first = json.loads(json.dumps(package["checks"]))
    installer.configure_typing_checks(package)
    assert package["checks"] == first

    names = [gate["name"] for gate in package["checks"]]
    assert len(names) == len(set(names)), f"Duplicate gate names: {names}"
    demoted = [
        gate for gate in package["checks"] if gate.get("role") == f"project-{role}"
    ]
    active = [gate for gate in package["checks"] if gate.get("role") == role]
    assert len(demoted) == 1
    assert demoted[0]["name"] == project_name
    assert demoted[0]["command"] == custom_cmd
    assert len(active) == 1
    assert active[0]["name"] == strict_name

    config: GateConfig = {"packages": [package], "shared": []}
    validate_gate_hygiene(tmp_path, config, set())

    occupied: Group = {
        "path": path,
        "language": language,
        "sources": ["lib" if language == "dart" else "src"],
        "checks": [
            {
                "name": project_name,
                "role": f"project-{role}",
                "command": ["echo", "existing-project"],
            },
            {
                "name": f"{project_name}-2",
                "role": f"project-{role}",
                "command": ["echo", "existing-project-2"],
            },
            {"name": strict_name, "role": role, "command": list(custom_cmd)},
        ],
    }
    installer.configure_typing_checks(occupied)
    occupied_names = [gate["name"] for gate in occupied["checks"]]
    assert len(occupied_names) == len(set(occupied_names))
    assert f"{project_name}-3" in occupied_names
    validate_gate_hygiene(tmp_path, {"packages": [occupied], "shared": []}, set())

    pre_existing_custom: Group = {
        "path": path,
        "language": language,
        "sources": ["lib" if language == "dart" else "src"],
        "checks": [
            {
                "name": strict_name,
                "role": "custom",
                "command": ["echo", "custom-owner"],
            },
        ],
    }
    installer.configure_typing_checks(pre_existing_custom)
    after_first = json.loads(json.dumps(pre_existing_custom["checks"]))
    installer.configure_typing_checks(pre_existing_custom)
    assert pre_existing_custom["checks"] == after_first
    custom_names = [gate["name"] for gate in pre_existing_custom["checks"]]
    assert len(custom_names) == len(set(custom_names))
    assert f"{strict_name}-2" in custom_names
    validate_gate_hygiene(
        tmp_path, {"packages": [pre_existing_custom], "shared": []}, set()
    )


def test_python_strict_annotations_covered_gate_is_retired_without_duplicate_names(
    installer: ModuleType, tmp_path: Path
) -> None:
    """A covered strict-annotations gate retires cleanly; one with extra rules is renamed and kept."""
    covered: Group = {
        "path": ".",
        "language": "python",
        "sources": ["src"],
        "checks": [
            {
                "name": "strict-annotations",
                "role": "annotations",
                "command": ["ruff", "check", "src", "--select", "ANN"],
            }
        ],
    }
    installer.configure_typing_checks(covered)
    ann_gates = [
        gate for gate in covered["checks"] if "annotations" in gate.get("role", "")
    ]
    assert len(ann_gates) == 1
    assert ann_gates[0]["name"] == "strict-annotations"
    assert ann_gates[0]["role"] == "annotations"
    validate_gate_hygiene(tmp_path, {"packages": [covered], "shared": []}, set())

    extended: Group = {
        "path": ".",
        "language": "python",
        "sources": ["src"],
        "checks": [
            {
                "name": "strict-annotations",
                "role": "annotations",
                "command": ["ruff", "check", "src", "--select", "ANN,E501"],
            }
        ],
    }
    installer.configure_typing_checks(extended)
    ext_gates = [
        (gate["name"], gate["role"])
        for gate in extended["checks"]
        if "annotations" in gate.get("role", "")
    ]
    assert ext_gates == [
        ("project-annotations", "project-annotations"),
        ("strict-annotations", "annotations"),
    ]
    validate_gate_hygiene(tmp_path, {"packages": [extended], "shared": []}, set())


def test_strict_gate_hygiene_still_refuses_duplicate_names_and_enforces_dead_code_flags(
    installer: ModuleType, tmp_path: Path
) -> None:
    """Guardrails stay strict: duplicate strict-types names are still refused and upgraded gates require dead-code flags."""
    duplicate_cfg: GateConfig = {
        "packages": [
            {
                "path": ".",
                "language": "javascript",
                "checks": [
                    {
                        "name": "strict-types",
                        "role": "project-types",
                        "command": _old_js_types_command("tsc"),
                    },
                    {
                        "name": "strict-types",
                        "role": "types",
                        "command": _js_template_types_command(),
                    },
                ],
            }
        ],
        "shared": [],
    }
    with pytest.raises(ValueError, match=r"duplicate gate name `strict-types`"):
        validate_gate_hygiene(tmp_path, duplicate_cfg, set())

    package: Group = {
        "path": ".",
        "language": "javascript",
        "sources": ["src"],
        "checks": [
            {
                "name": "strict-types",
                "role": "types",
                "command": _old_js_types_command("tsc"),
            }
        ],
    }
    installer.configure_typing_checks(package)
    cmd = next(
        gate["command"] for gate in package["checks"] if gate.get("role") == "types"
    )
    assert cmd[cmd.index("--allowUnreachableCode") + 1] == "false"
    assert cmd[cmd.index("--allowUnusedLabels") + 1] == "false"
