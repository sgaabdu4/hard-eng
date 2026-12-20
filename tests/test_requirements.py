"""Each rule has one registry definition that code, tests and docs reference by ID."""

import json
from pathlib import Path, PurePosixPath

import pytest
import requirement_registry
from conftest import SOURCE, commit, init
from requirement_registry import (
    copied_requirements,
    registry_entries,
    requirement_references,
    requirement_tests,
    validate_requirements,
)

# Fixture IDs are built so this file names no real registry ID.
HE, REQ = "HE", "REQ"
COVERAGE_ID = f"{HE}-COVERAGE-MIN"
STYLE_ID = f"{HE}-OUTPUT-STYLE"
REGISTRY = ".agents/skills/he/references/requirements.md"
COVERAGE = (
    f"## {COVERAGE_ID} — Line coverage minimum\n\n"
    "Tests must cover at least seventy percent of executable lines in every package.\n\n"
    "Proof: check\n"
)
NO_CHECK = "No check because: a check cannot tell a plain word from a hard one."
EXAMPLE = "Example: a reply uses dense jargon instead of plain words."
STYLE = (
    f"## {STYLE_ID} — Plain output\n\nReplies use plain words.\n\n"
    f"{NO_CHECK}\n\n{EXAMPLE}\n\nProof: guidance\n"
)
ENFORCER = f'raise ValueError("Coverage is too low ({COVERAGE_ID})")\n'
PYTHON_TEST = f'def test_low_coverage_fails() -> None:\n    """{COVERAGE_ID}: low coverage fails."""\n'


def project(tmp_path: Path, files: dict[str, str]) -> Path:
    root = tmp_path / "project"
    init(root)
    for name, content in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(content)
    return root


def proven(tmp_path: Path, registry: str = COVERAGE + STYLE, **extra: str) -> Path:
    return project(
        tmp_path,
        {
            REGISTRY: registry,
            "setup.py": "",
            ".hooks/coverage.py": ENFORCER,
            "tests/test_coverage.py": PYTHON_TEST,
            ".agents/skills/he/SKILL.md": f"Write plainly; see {STYLE_ID}.\n",
            **extra,
        },
    )


def test_proven_registry_passes(tmp_path: Path) -> None:
    validate_requirements(proven(tmp_path))


def test_project_without_registry_is_not_checked(tmp_path: Path) -> None:
    validate_requirements(project(tmp_path, {"README.md": f"See {HE}-UNKNOWN-RULE.\n"}))


def test_repeated_id_fails(tmp_path: Path) -> None:
    root = proven(tmp_path, registry=COVERAGE + STYLE + COVERAGE)
    with pytest.raises(ValueError, match=f"{COVERAGE_ID} is defined more than once"):
        validate_requirements(root)


def test_entry_without_proof_line_fails(tmp_path: Path) -> None:
    root = proven(
        tmp_path, registry=COVERAGE + STYLE + f"## {HE}-NEW-RULE — New\n\nText.\n"
    )
    with pytest.raises(ValueError, match=f"{HE}-NEW-RULE needs a definition and a"):
        validate_requirements(root)


def test_reference_to_unknown_id_fails(tmp_path: Path) -> None:
    """HE-REQUIREMENT-REGISTRY: a reference to an unregistered ID fails."""
    root = proven(tmp_path, **{"README.md": f"Coverage: {COVERAGE_ID}IMUM.\n"})
    with pytest.raises(
        ValueError, match=f"README.md:1 names unknown {COVERAGE_ID}IMUM"
    ):
        validate_requirements(root)


@pytest.mark.parametrize(("prefix", "hint"), [(HE, True), (REQ, False)])
def test_an_unknown_hard_eng_id_names_describing_the_rule_in_words(
    tmp_path: Path, prefix: str, hint: bool
) -> None:
    """HE-REQUIREMENT-REGISTRY: a plan may cite a rule of a newer release that is not installed yet, so the refusal names a way out that works; a project rule ID gets no such hint."""
    plan = f"Fix the findings of {prefix}-NEWER-RULE first.\n"
    root = proven(tmp_path, **{"features/fix/PLAN.md": plan})
    with pytest.raises(ValueError, match=f"names unknown {prefix}-NEWER-RULE") as error:
        validate_requirements(root)
    assert ("describe the rule in words" in str(error.value)) is hint


def test_reference_to_retired_id_fails(tmp_path: Path) -> None:
    retired = f"## {HE}-OLD-RULE — Old\n\nStatus: Retired — use {COVERAGE_ID}\n"
    root = proven(
        tmp_path,
        registry=COVERAGE + STYLE + retired,
        **{"README.md": f"{HE}-OLD-RULE\n"},
    )
    with pytest.raises(ValueError, match=f"README.md:1 names retired {HE}-OLD-RULE"):
        validate_requirements(root)


def test_check_rule_without_test_fails(tmp_path: Path) -> None:
    root = proven(tmp_path, **{"tests/test_coverage.py": "def test_x() -> None:\n"})
    with pytest.raises(ValueError, match=f"{COVERAGE_ID} has no test"):
        validate_requirements(root)


def test_check_rule_without_enforcer_fails(tmp_path: Path) -> None:
    root = proven(tmp_path, **{".hooks/coverage.py": "x = 1\n"})
    with pytest.raises(ValueError, match=f"{COVERAGE_ID} has no enforcing source"):
        validate_requirements(root)


def test_guidance_rule_without_skill_link_fails(tmp_path: Path) -> None:
    root = proven(tmp_path, **{".agents/skills/he/SKILL.md": "Write.\n"})
    with pytest.raises(ValueError, match=f"{STYLE_ID} has no skill"):
        validate_requirements(root)


def test_copied_rule_sentence_fails(tmp_path: Path) -> None:
    copy = "Rules:\n\n- tests must cover at least seventy percent of executable\n  lines in every package.\n"
    root = proven(tmp_path, **{"README.md": copy})
    with pytest.raises(ValueError, match=f"README.md copies {COVERAGE_ID}"):
        validate_requirements(root)


def test_every_word_of_a_rule_sentence_out_of_order_is_no_copy(tmp_path: Path) -> None:
    mixed = "Every package lines in executable of percent seventy least at cover must tests.\n"
    validate_requirements(proven(tmp_path, **{"README.md": mixed}))


@pytest.mark.parametrize(
    "installed",
    [
        {".hooks/hard-eng-source.json": "{}\n", "setup.py": ""},
        {"pyproject.toml": "{}\n"},
    ],
    ids=["marker-with-setup", "no-setup"],
)
def test_installed_project_does_not_need_hard_eng_tests(
    tmp_path: Path, installed: dict[str, str]
) -> None:
    files = {REGISTRY: COVERAGE + STYLE, "AGENTS.md": f"Coverage: {COVERAGE_ID}.\n"}
    validate_requirements(project(tmp_path, {**files, **installed}))


@pytest.mark.parametrize("with_project_rule", [False, True])
def test_installed_proof_checks_only_classify_project_references(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, with_project_rule: bool
) -> None:
    rule = f"{REQ}-PAY-LIMIT"
    diagnostic = ".agents/skills/he/semgrep/coverage.yaml"
    files = {
        REGISTRY: COVERAGE,
        diagnostic: f"message: {COVERAGE_ID}\n",
    }
    if with_project_rule:
        files.update(
            {
                "docs/requirements.md": f"## {rule}\n\nPayments stop at the limit.\n\nProof: check\n",
                "src/pay.py": f'raise ValueError("{COVERAGE_ID}, {rule}")\n',
                "tests/test_pay.py": f'def test_payment_limit() -> None:\n    """{rule}: reject a payment over the limit."""\n',
            }
        )
    root = project(tmp_path, files)
    classify = requirement_registry._is_test
    classified: list[str] = []

    def record(path: PurePosixPath) -> bool:
        classified.append(path.as_posix())
        return classify(path)

    monkeypatch.setattr(requirement_registry, "_is_test", record)
    validate_requirements(root)
    assert set(classified) == (
        {"src/pay.py", "tests/test_pay.py"} if with_project_rule else set()
    )
    (root / diagnostic).write_text(f"message: {HE}-UNKNOWN-RULE\n")
    with pytest.raises(
        ValueError, match=f"{diagnostic}:1 names unknown {HE}-UNKNOWN-RULE"
    ):
        validate_requirements(root)


@pytest.mark.parametrize("installed", [True, False], ids=["installed", "source"])
def test_registry_scans_scope_installed_files(tmp_path: Path, installed: bool) -> None:
    owned = {
        ".hooks/installed.py",
        ".agents/skills/bundled/notes.md",
        ".claude/rules/model-roles.md",
    }
    project_paths = {
        "notes.md",
        "new.md",
        ".agents/skills/local/notes.md",
        ".claude/rules/local.md",
        ".hooks/new.md",
    }
    paths = owned | project_paths
    text = f"See {COVERAGE_ID}.\n\n{COVERAGE.splitlines()[2]}\n"
    root = proven(tmp_path, **dict.fromkeys(paths - {".hooks/new.md", "new.md"}, text))
    commit(root, "Add registry references")
    if installed:
        (root / ".hooks/hard-eng-source.json").write_text(
            json.dumps({"skills": ["he", "bundled"], "files": sorted(owned)})
        )
    (root / ".hooks/new.md").write_text(text)
    (root / "new.md").write_text(text)

    expected = project_paths if installed else paths
    references = {path for path, _, _ in requirement_references(root)}
    assert references & paths == expected
    assert set(copied_requirements(root, registry_entries(root)[0])) == {
        f"{path} copies {COVERAGE_ID}; link the ID instead"
        for path in expected
        if path.endswith(".md")
    }


def test_project_rule_needs_its_own_test(tmp_path: Path) -> None:
    own = f"## {REQ}-PAY-LIMIT — Payment limit\n\nPayments stop at the daily limit.\n\nProof: check\n"
    root = project(
        tmp_path,
        {
            REGISTRY: COVERAGE + STYLE,
            ".hooks/hard-eng-source.json": "{}\n",
            "docs/requirements.md": own,
            "src/pay.ts": f'throw new Error("{REQ}-PAY-LIMIT")\n',
        },
    )
    with pytest.raises(ValueError, match=f"{REQ}-PAY-LIMIT has no test"):
        validate_requirements(root)


def test_requirement_tests_name_each_covering_test(tmp_path: Path) -> None:
    named = f"it('{COVERAGE_ID}: low coverage fails', () => {{}})\n"
    root = proven(tmp_path, **{"src/coverage.test.ts": named})
    assert requirement_tests(root) == {
        COVERAGE_ID: [
            ("src/coverage.test.ts", 1, f"{COVERAGE_ID}: low coverage fails"),
            ("tests/test_coverage.py", 2, "test_low_coverage_fails"),
        ]
    }


def test_one_part_he_ids_are_checked(tmp_path: Path) -> None:
    solo = f"## {HE}-SOLO — Solo\n\nOne word rule.\n\n{NO_CHECK}\n\n{EXAMPLE}\n\nProof: guidance\n"
    root = proven(
        tmp_path,
        registry=COVERAGE + STYLE + solo,
        **{
            ".agents/skills/he/SKILL.md": f"See {STYLE_ID} and {HE}-SOLO.\n",
            "src/codec.ts": f'const codec = "{HE}-AAC";\n',
        },
    )
    assert f"{HE}-SOLO" in registry_entries(root)[0]
    assert registry_entries(SOURCE)[0][f"{HE}-YAGNI"][0] == "guidance"
    validate_requirements(root)
    (root / ".agents/skills/he/SKILL.md").write_text(f"See {STYLE_ID}.\n")
    with pytest.raises(ValueError, match=f"{HE}-SOLO"):
        validate_requirements(root)


@pytest.mark.parametrize("heading", [f"{REQ}-12", f"{HE}-lower", f"{REQ}-PAY--X"])
def test_a_registry_heading_with_a_malformed_id_is_refused(
    tmp_path: Path, heading: str
) -> None:
    root = proven(
        tmp_path, registry=COVERAGE + STYLE + f"## {heading} — Odd\n\nText.\n"
    )
    with pytest.raises(ValueError, match=f"{heading} is not a valid requirement ID"):
        validate_requirements(root)


NEW_ID = f"{HE}-NEW-CHECK"
NEW_RULE = f"## {NEW_ID} — New\n\nA new rule that a check holds.\n\nProof: check\n"


def test_a_checked_rule_without_a_proof_row_fails_the_registry(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    import requirement_registry

    root = proven(
        tmp_path,
        registry=COVERAGE + STYLE + NEW_RULE,
        **{
            ".hooks/new.py": f'raise ValueError("{NEW_ID}")\n',
            "tests/test_new.py": f'def test_new() -> None:\n    """{NEW_ID}: fails."""\n',
        },
    )
    with pytest.raises(ValueError, match=f"{NEW_ID} names no check and no fixture"):
        validate_requirements(root)
    row = (".hooks/new.py::new", "tests/test_rule_proofs.py::new")
    monkeypatch.setitem(requirement_registry.RULE_PROOFS, NEW_ID, row)
    validate_requirements(root)
    monkeypatch.setitem(requirement_registry.RULE_PROOFS, STYLE_ID, row)
    with pytest.raises(ValueError, match=f"{STYLE_ID} is not a checked rule"):
        validate_requirements(root)


def test_a_guidance_rule_without_a_no_check_line_fails_the_registry(
    tmp_path: Path,
) -> None:
    root = proven(tmp_path, registry=COVERAGE + STYLE.replace(f"{NO_CHECK}\n\n", ""))
    with pytest.raises(ValueError, match=f"{STYLE_ID} needs a `No check because:"):
        validate_requirements(root)


def test_a_guidance_rule_with_an_empty_no_check_line_fails_the_registry(
    tmp_path: Path,
) -> None:
    empty = STYLE.replace(NO_CHECK, "No check because:")
    root = proven(tmp_path, registry=COVERAGE + empty)
    with pytest.raises(ValueError, match=f"{STYLE_ID} needs a `No check because:"):
        validate_requirements(root)


def test_a_guidance_rule_without_an_example_line_fails_the_registry(
    tmp_path: Path,
) -> None:
    missing = STYLE.replace(f"{EXAMPLE}\n\n", "")
    root = proven(tmp_path, registry=COVERAGE + missing)
    with pytest.raises(ValueError, match=f"{STYLE_ID} needs an `Example:"):
        validate_requirements(root)
    empty = STYLE.replace(EXAMPLE, "Example:")
    (root / REGISTRY).write_text(COVERAGE + empty)
    with pytest.raises(ValueError, match=f"{STYLE_ID} needs an `Example:"):
        validate_requirements(root)


def test_a_rule_file_line_that_restates_a_checked_rule_fails(tmp_path: Path) -> None:
    from rule_files import rule_file_hits
    from whole_project import listed_names

    bad = (
        "# Rules\n\n"
        f"- {COVERAGE_ID}: tests must cover at least seventy percent.\n"
        f"- {COVERAGE_ID} = seventy percent coverage.\n"
        f"- Never let package line coverage drop below seventy percent per {COVERAGE_ID}.\n"
        f"[{COVERAGE_ID}]: Tests must cover at least seventy percent.\n"
        f'[{COVERAGE_ID}]: .agents/skills/he/references/requirements.md#he-coverage-min "Tests must cover at least seventy percent."\n'
        f"- {COVERAGE_ID}\n"
        f"- Coverage → {COVERAGE_ID}.\n"
        f"- Old findings only per {COVERAGE_ID}. Other text stays.\n"
        f"- {STYLE_ID}: write short plain sentences with common words.\n"
    )
    root = proven(tmp_path, **{"AGENTS.md": bad})
    hits = rule_file_hits(root, listed_names(root))
    assert hits == [
        f"AGENTS.md:3: {COVERAGE_ID} is enforced by a check; cite the ID only",
        f"AGENTS.md:4: {COVERAGE_ID} is enforced by a check; cite the ID only",
        f"AGENTS.md:5: {COVERAGE_ID} is enforced by a check; cite the ID only",
        f"AGENTS.md:6: {COVERAGE_ID} is enforced by a check; cite the ID only",
        f"AGENTS.md:7: {COVERAGE_ID} is enforced by a check; cite the ID only",
    ]
    managed = (
        "<!-- hard-eng:start -->\n"
        f"- {COVERAGE_ID}: restated inside managed block.\n"
        "<!-- hard-eng:end -->\n\n"
        f"- Coverage → {COVERAGE_ID}.\n"
        f"- Coverage → [{COVERAGE_ID}][coverage].\n"
        f"- Coverage → [{COVERAGE_ID}].\n\n"
        "[coverage]: .agents/skills/he/references/requirements.md#he-coverage-min\n"
        f"[{COVERAGE_ID}]: .agents/skills/he/references/requirements.md#he-coverage-min\n"
    )
    (root / "AGENTS.md").write_text(managed)
    assert rule_file_hits(root, listed_names(root)) == []
    assert rule_file_hits(SOURCE, listed_names(SOURCE)) == []
