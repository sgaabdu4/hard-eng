"""A CI job that keeps browser test output after a failure while it reads a secret is refused, on GitHub and GitLab."""

import sys
from pathlib import Path

import gitlab_ci
import pytest
from ci_cache import mise_token_hits
from ci_secret_upload import github_secret_names, secret_upload_hits
from conftest import SOURCE
from test_ci_cache import workflow
from test_gate_hygiene import _wf, _workflow_repo
from test_gitlab_ci import _init_repo, _shipping_gates
from whole_project import validate_whole_project


def upload(path: str, condition: str = "failure()") -> str:
    when = f"        if: {condition}\n" if condition else ""
    return (
        f"      - uses: actions/upload-artifact@v7\n{when}"
        f"        with:\n          name: report\n          path: {path}\n"
    )


SECRET_ENV = "          API_TOKEN: ${{ secrets.API_TOKEN }}\n"
TEST_STEP = "      - run: npx playwright test\n"


@pytest.mark.parametrize(
    ("condition", "where"),
    [
        ("failure()", "step env"),
        ("always()", "step env"),
        ("${{ !cancelled() }}", "step env"),
        ("${{ failure() }}", "step env"),
        ("failure()", "job env"),
        ("failure()", "workflow env"),
        ("failure()", "with"),
    ],
)
def test_a_failure_upload_of_browser_test_output_in_a_job_that_reads_a_secret_is_refused(
    condition: str, where: str
) -> None:
    steps = TEST_STEP + upload("test-results/", condition)
    job_env = wf_env = ""
    if where == "step env":
        steps = (
            f"      - run: npx playwright test\n        env:\n{SECRET_ENV}"
            + upload("test-results/", condition)
        )
    elif where == "job env":
        job_env = f"    env:\n{SECRET_ENV}"
    elif where == "workflow env":
        wf_env = f"env:\n{SECRET_ENV[2:]}"
    else:
        steps = (
            "      - uses: ./.github/actions/login\n"
            "        with:\n          password: ${{ secrets.ADMIN_PASSWORD }}\n"
        ) + steps
    text = f"{wf_env}" + workflow("ubuntu-latest", steps, job_env)
    hits = secret_upload_hits(".github/workflows/e2e.yml", text)
    assert len(hits) == 1, hits
    assert ".github/workflows/e2e.yml:" in hits[0]
    assert "test-results/" in hits[0]


LEAKING_STEPS = f"      - run: npx playwright test\n        env:\n{SECRET_ENV}"


@pytest.mark.parametrize(
    "condition",
    [
        "Failure()",
        "FAILURE()",
        "ALWAYS()",
        "${{ !Cancelled() }}",
        "success() || failure()",
        "${{ always() && github.ref != 'x' }}",
        "${{ (success() || failure()) && github.event_name == 'push' }}",
        "${{ !success() }}",
        "${{ failure() && !contains(github.ref, 'x') }}",
    ],
)
def test_a_status_function_counts_in_any_letter_case(condition: str) -> None:
    text = workflow("ubuntu-latest", LEAKING_STEPS + upload("test-results/", condition))
    assert len(secret_upload_hits(".github/workflows/e2e.yml", text)) == 1


@pytest.mark.parametrize(
    "condition",
    [
        "success()",
        "always() && success()",
        "ALWAYS() && Success()",
        "${{ !failure() }}",
        "${{ ! failure() }}",
        "${{ always() && success() }}",
        "${{ always() && !(failure() || cancelled()) }}",
        "github.ref == 'main'",
    ],
)
def test_an_upload_that_runs_only_after_success_passes(condition: str) -> None:
    text = workflow("ubuntu-latest", LEAKING_STEPS + upload("test-results/", condition))
    assert secret_upload_hits(".github/workflows/e2e.yml", text) == []


@pytest.mark.parametrize("condition", ["${{ failure() && }}", "${{ ! }}", "${{ ( }}"])
def test_a_cut_condition_does_not_raise(condition: str) -> None:
    text = workflow("ubuntu-latest", LEAKING_STEPS + upload("test-results/", condition))
    assert isinstance(secret_upload_hits(".github/workflows/e2e.yml", text), list)


def test_a_job_condition_does_not_change_when_its_upload_step_runs() -> None:
    text = workflow(
        "ubuntu-latest",
        LEAKING_STEPS + upload("test-results/", ""),
        "    if: always()\n",
    )
    assert secret_upload_hits(".github/workflows/e2e.yml", text) == []


@pytest.mark.parametrize(
    "path",
    ["playwright-report/", "blob-report", "traces/", "screenshots/*.png", "videos"],
)
def test_each_browser_output_path_is_refused_when_it_uploads_on_failure_with_a_secret(
    path: str,
) -> None:
    text = workflow(
        "ubuntu-latest",
        f"      - run: npx playwright test\n        env:\n{SECRET_ENV}" + upload(path),
    )
    assert len(secret_upload_hits(".github/workflows/e2e.yml", text)) == 1


@pytest.mark.parametrize(
    "read",
    [
        "${{ secrets[format('PASSWORD_{0}', matrix.env)] }}",
        "${{ secrets[matrix.name] }}",
        "${{ secrets['ADMIN_PASSWORD'] }}",
        "${{ fromJSON(toJSON(secrets)).X }}",
    ],
)
def test_a_secret_read_in_an_expression_counts_also_with_a_computed_index(
    read: str,
) -> None:
    steps = (
        f"      - run: npx playwright test\n        env:\n          PASSWORD: {read}\n"
        + upload("test-results/")
    )
    hits = secret_upload_hits(
        ".github/workflows/e2e.yml", workflow("ubuntu-latest", steps)
    )
    assert len(hits) == 1, hits


@pytest.mark.parametrize(
    "text",
    [
        'echo "configure secrets.TEST_PASSWORD in the repository settings"',
        "echo secrets['TEST_PASSWORD'] is read by CI",
        "echo see secrets[name] in the docs",
    ],
)
def test_secret_names_in_plain_text_are_not_a_read(text: str) -> None:
    steps = f"      - run: {text}\n" + TEST_STEP + upload("test-results/")
    assert (
        secret_upload_hits(
            ".github/workflows/e2e.yml", workflow("ubuntu-latest", steps)
        )
        == []
    )


@pytest.mark.parametrize("path", [".", "./", "${{ github.workspace }}"])
def test_a_whole_workspace_upload_counts_as_browser_output(path: str) -> None:
    text = workflow(
        "ubuntu-latest", LEAKING_STEPS + upload(f"'{path}'" if path == "." else path)
    )
    assert len(secret_upload_hits(".github/workflows/e2e.yml", text)) == 1


def test_a_path_that_only_excludes_browser_output_does_not_count() -> None:
    text = workflow(
        "ubuntu-latest",
        LEAKING_STEPS
        + "      - uses: actions/upload-artifact@v7\n        if: failure()\n"
        "        with:\n          path: |\n            coverage/\n"
        "            !test-results/\n",
    )
    assert secret_upload_hits(".github/workflows/e2e.yml", text) == []


@pytest.mark.parametrize(
    "path", ["${{ env.OUTPUT_DIR }}", "${{ vars.OUTPUT_DIR }}", "${{ inputs.dir }}"]
)
def test_a_path_taken_from_a_computed_value_is_not_read(path: str) -> None:
    text = workflow(
        "ubuntu-latest",
        LEAKING_STEPS + upload(path),
        "    env:\n      OUTPUT_DIR: test-results/\n",
    )
    assert secret_upload_hits(".github/workflows/e2e.yml", text) == []


GITLAB_LEAK = """stages:
  - test
e2e:
  stage: test
  script:
    - npx playwright test
    - ./scripts/sign-in.sh {password}
  artifacts:
    when: {when}
    paths:
      - test-results/
"""


@pytest.mark.parametrize("when", ["on_failure", "always"])
@pytest.mark.parametrize(
    "password", ["$ADMIN_PASSWORD", "${ADMIN_PASSWORD}", "${#ADMIN_PASSWORD}"]
)
def test_a_gitlab_job_that_uploads_browser_output_on_failure_while_it_reads_a_variable_is_refused(
    when: str, password: str
) -> None:
    text = GITLAB_LEAK.format(when=when, password=password)
    hits = secret_upload_hits(".gitlab-ci.yml", text)
    assert len(hits) == 1, hits
    assert "job e2e" in hits[0]
    assert "ADMIN_PASSWORD" in hits[0]


@pytest.mark.parametrize(
    ("text_before", "text_after"),
    [
        ("variables:\n  PASSWORD: $ADMIN_PASSWORD\nstages:", "$PASSWORD"),
        ("stages:", 'export ADMIN_PASSWORD="$ADMIN_PASSWORD"; echo ok'),
    ],
    ids=["global-variable-value", "self-assignment"],
)
def test_a_gitlab_variable_that_reads_a_secret_by_its_value_or_by_assigning_itself_is_refused(
    text_before: str, text_after: str
) -> None:
    text = GITLAB_LEAK.format(when="on_failure", password=text_after).replace(
        "stages:", text_before, 1
    )
    hits = secret_upload_hits(".gitlab-ci.yml", text)
    assert len(hits) == 1, hits
    assert "$ADMIN_PASSWORD" in hits[0]


@pytest.mark.parametrize(
    "name",
    [
        "CI_E2E_PASSWORD",
        "GITLAB_ADMIN_PASSWORD",
        "RUNNER_PASSWORD",
        "CI_JOB_TOKEN",
        "CI_REGISTRY_PASSWORD",
        "CI_DEPLOY_PASSWORD",
        "CI_DEPENDENCY_PROXY_PASSWORD",
        "CI_REPOSITORY_URL",
    ],
)
def test_a_gitlab_secret_or_a_project_name_with_a_gitlab_prefix_is_a_read(
    name: str,
) -> None:
    text = GITLAB_LEAK.format(when="always", password=f"${name}")
    hits = secret_upload_hits(".gitlab-ci.yml", text)
    assert len(hits) == 1, hits
    assert f"${name}" in hits[0]


@pytest.mark.parametrize(
    "name", ["CI_COMMIT_SHA", "CI_PROJECT_DIR", "GITLAB_USER_EMAIL", "CI", "KUBECONFIG"]
)
def test_a_name_on_the_gitlab_predefined_list_is_not_a_read(name: str) -> None:
    text = GITLAB_LEAK.format(when="always", password=f"${name}")
    assert secret_upload_hits(".gitlab-ci.yml", text) == []


def test_the_predefined_list_holds_the_names_of_the_gitlab_page() -> None:
    from ci_secret_upload import PREDEFINED_VARIABLES

    assert len(PREDEFINED_VARIABLES) == 172


GITLAB_DEFAULTS = """default:
  before_script:
    - echo login $ADMIN_PASSWORD
  after_script:
    - echo logout
  artifacts:
    when: always
    paths:
      - test-results/
e2e:
  script:
    - npx playwright test
"""


def gitlab_defaults(job_extra: str = "", head: str = GITLAB_DEFAULTS) -> list[str]:
    text = head + "".join(f"  {line}\n" for line in job_extra.splitlines())
    return secret_upload_hits(".gitlab-ci.yml", text)


def test_a_job_inherits_the_default_scripts_and_artifacts() -> None:
    hits = gitlab_defaults()
    assert len(hits) == 1, hits
    assert "$ADMIN_PASSWORD" in hits[0]


@pytest.mark.parametrize(
    "extra",
    [
        "before_script: []",
        "before_script:\n  - echo none",
        "inherit:\n  default: false",
        "inherit:\n  default: [after_script, artifacts]",
        "artifacts:\n  paths:\n    - coverage/",
        "inherit:\n  default: [before_script]",
    ],
    ids=[
        "empty-before",
        "own-before",
        "inherit-none",
        "inherit-after-only",
        "own-artifacts",
        "inherit-before-only-has-no-artifacts",
    ],
)
def test_a_job_that_replaces_or_refuses_a_default_is_not_judged_by_it(
    extra: str,
) -> None:
    assert gitlab_defaults(extra) == []


def test_a_default_that_a_job_still_inherits_counts_when_the_list_names_it() -> None:
    assert len(gitlab_defaults("inherit:\n  default: [before_script, artifacts]")) == 1


def test_a_read_after_a_reset_or_in_the_other_script_still_counts() -> None:
    reset = GITLAB_LEAK.format(when="always", password="$ADMIN_PASSWORD").replace(
        "  artifacts:", "  after_script:\n    - ADMIN_PASSWORD=none\n  artifacts:"
    )
    assert len(secret_upload_hits(".gitlab-ci.yml", reset)) == 1
    local = GITLAB_LEAK.format(when="always", password="$PW").replace(
        "  script:\n", "  script:\n    - PW=fixed\n"
    )
    assert secret_upload_hits(".gitlab-ci.yml", local) == []
    other_shell = local.replace(
        "  artifacts:", "  after_script:\n    - echo $PW\n  artifacts:"
    )
    assert len(secret_upload_hits(".gitlab-ci.yml", other_shell)) == 1


def test_a_default_variables_block_is_not_a_source_of_local_names() -> None:
    text = GITLAB_LEAK.format(when="always", password="$PASSWORD").replace(
        "stages:", "default:\n  variables:\n    PASSWORD: fixed\nstages:", 1
    )
    assert len(secret_upload_hits(".gitlab-ci.yml", text)) == 1


def test_the_refusal_text_states_which_path_forms_are_read() -> None:
    from ci_secret_upload import SECRET_UPLOAD_HEADER

    assert "literal upload paths only" in SECRET_UPLOAD_HEADER
    assert "whole-workspace path counts" in SECRET_UPLOAD_HEADER


def test_a_one_command_assignment_is_read_as_setting_the_name_and_the_text_says_so() -> (
    None
):
    from ci_secret_upload import SECRET_UPLOAD_HEADER

    text = GITLAB_LEAK.format(when="always", password="$PW").replace(
        "  script:\n", "  script:\n    - PW=fixture npx vitest run\n"
    )
    assert secret_upload_hits(".gitlab-ci.yml", text) == []
    assert "`NAME=value cmd` is read as if it set the name" in SECRET_UPLOAD_HEADER


def test_a_gitlab_artifacts_exclude_is_not_read() -> None:
    text = GITLAB_LEAK.format(when="always", password="$ADMIN_PASSWORD").replace(
        "      - test-results/\n",
        "      - test-results/\n    exclude:\n      - test-results/**/*\n",
    )
    assert len(secret_upload_hits(".gitlab-ci.yml", text)) == 1


def test_a_missing_yaml_reader_refuses_nothing_and_raises_nothing(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setitem(sys.modules, "yaml", None)
    github = workflow(
        "ubuntu-latest",
        f"      - run: mise install\n        env:\n{SECRET_ENV}"
        + upload("test-results/"),
    )
    assert secret_upload_hits(".github/workflows/e2e.yml", github) == []
    assert mise_token_hits(".github/workflows/e2e.yml", github) == []
    gitlab = GITLAB_LEAK.format(when="always", password="$ADMIN_PASSWORD")
    assert secret_upload_hits(".gitlab-ci.yml", gitlab) == []


def test_hard_eng_templates_and_a_signed_build_upload_pass(tmp_path: Path) -> None:
    for name in (".github/hard-eng.yml", ".github/workflows/hard-eng.yml"):
        assert secret_upload_hits(name, (SOURCE / name).read_text()) == []
    repo = _init_repo(tmp_path / "gitlab")
    for shards in (0, 3):
        rendered = gitlab_ci.render_gitlab_ci(
            repo, _shipping_gates(shards), "main", 180
        )
        assert secret_upload_hits(".gitlab-ci.yml", rendered) == []
    signed = workflow(
        "windows-latest",
        "      - run: build.ps1\n        env:\n"
        "          SIGNING_KEY: ${{ secrets.SIGNING_KEY }}\n"
        + upload("dist/app.exe", ""),
    )
    assert secret_upload_hits(".github/workflows/release.yml", signed) == []
    assert (
        secret_upload_hits(
            ".github/workflows/release.yml",
            signed.replace("dist/app.exe", "test-results/").replace(
                "uses: actions/upload-artifact@v7\n",
                "uses: actions/upload-artifact@v7\n        if: success()\n",
            ),
        )
        == []
    )
    no_secret = workflow("ubuntu-latest", TEST_STEP + upload("test-results/"))
    assert secret_upload_hits(".github/workflows/e2e.yml", no_secret) == []
    token_only = workflow(
        "ubuntu-latest",
        "      - run: npx playwright test\n        env:\n"
        "          GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
        "          OTHER: ${{ github.token }}\n" + upload("test-results/"),
    )
    assert secret_upload_hits(".github/workflows/e2e.yml", token_only) == []
    other_files = workflow(
        "ubuntu-latest",
        f"      - run: npx playwright test\n        env:\n{SECRET_ENV}"
        + upload("coverage/"),
    )
    assert secret_upload_hits(".github/workflows/e2e.yml", other_files) == []
    own_variable = GITLAB_LEAK.format(when="on_failure", password="$PASSWORD").replace(
        "stages:", "variables:\n  PASSWORD: fixed\nstages:"
    )
    assert secret_upload_hits(".gitlab-ci.yml", own_variable) == []
    predefined = GITLAB_LEAK.format(when="always", password="$CI_COMMIT_SHA")
    assert secret_upload_hits(".gitlab-ci.yml", predefined) == []
    shell_names = GITLAB_LEAK.format(when="always", password="$HOME/$$LITERAL")
    assert secret_upload_hits(".gitlab-ci.yml", shell_names) == []
    on_success = GITLAB_LEAK.format(when="on_success", password="$ADMIN_PASSWORD")
    assert secret_upload_hits(".gitlab-ci.yml", on_success) == []


@pytest.mark.parametrize("context", ["SECRETS", "Secrets", "secrets"])
def test_a_matrix_selected_secret_read_in_any_letter_case_is_blocked_by_the_full_check(
    tmp_path: Path, context: str
) -> None:
    content = _wf(
        "      - run: npx playwright test\n        env:\n"
        f"          PASSWORD: ${{{{ {context}[matrix.name] }}}}\n"
        "      - uses: actions/upload-artifact@v7\n        if: failure()\n"
        "        with:\n          path: test-results/\n"
    )
    root = _workflow_repo(tmp_path, "e2e.yml", content)
    with pytest.raises(ValueError, match=r"(?s)CI secret upload:.*e2e.yml:\d+ job"):
        validate_whole_project(root)


@pytest.mark.parametrize(
    "condition",
    [
        "failure() == false",
        "FAILURE() == FALSE",
        "success() == true",
        "Success() == True",
        "failure() != true",
        "${{ failure() == false }}",
        "always() && failure() == false",
        "false == failure()",
        "false != success()",
    ],
)
def test_a_status_function_compared_to_a_boolean_that_is_false_after_failure_passes(
    condition: str,
) -> None:
    text = workflow("ubuntu-latest", LEAKING_STEPS + upload("test-results/", condition))
    assert secret_upload_hits(".github/workflows/e2e.yml", text) == []


@pytest.mark.parametrize(
    "condition",
    [
        "failure() == true",
        "FAILURE() == TRUE",
        "success() == false",
        "failure() != false",
        "true != success()",
        "always() == true",
        "${{ !(success() == true) }}",
    ],
)
def test_a_status_function_compared_to_a_boolean_that_is_true_after_failure_counts(
    condition: str,
) -> None:
    text = workflow("ubuntu-latest", LEAKING_STEPS + upload("test-results/", condition))
    assert len(secret_upload_hits(".github/workflows/e2e.yml", text)) == 1


def test_a_failure_upload_that_reads_a_secret_is_blocked_by_the_full_check(
    tmp_path: Path,
) -> None:
    content = _wf(
        "      - run: npx playwright test\n        env:\n"
        "          API_TOKEN: ${{ secrets.API_TOKEN }}\n"
        "      - uses: actions/upload-artifact@v7\n        if: failure()\n"
        "        with:\n          path: test-results/\n"
    )
    root = _workflow_repo(tmp_path, "e2e.yml", content)
    with pytest.raises(
        ValueError, match=r"(?s)CI secret upload:.*e2e.yml:\d+ job build"
    ):
        validate_whole_project(root)
    gitlab = tmp_path / "repo/.gitlab-ci.yml"
    gitlab.write_text(
        "e2e:\n  script:\n    - curl -u admin:$ADMIN_PASSWORD https://example.test\n"
        "  artifacts:\n    when: on_failure\n    paths:\n      - test-results/\n"
    )
    (tmp_path / "repo/.github/workflows/e2e.yml").unlink()
    with pytest.raises(ValueError, match=r"(?s)CI secret upload:.*job e2e"):
        validate_whole_project(root)


SECRET_FORMS = {
    "dotted": "secrets.API_TOKEN",
    "indexed": "secrets['API_TOKEN']",
    "whole": "toJSON(secrets)",
    "lowercase": "secrets.api_token",
}
WRAPPERS = {
    "plain": "{read}",
    "braces in a format string": 'format(\'{{{{"key":"{{0}}"}}}}\', {read})',
    "a string that closes": "contains('a }}}} b', {read})",
    "a string that opens": "format('${{{{ {{0}}', {read})",
    "both in one string": "format('${{{{ x }}}} {{0}}', {read})",
    "a doubled quote": "format('it''s }}}} {{0}}', {read})",
    "the string after the read": "format('{{0}} {{1}}', {read}, '}}}}')",
    "two strings": "format('}}}}{{0}}{{1}}', '}}}}', {read})",
    "lines": 'format(\n  \'{{{{"a": "{{0}}"}}}}\',\n  {read})',
}


@pytest.mark.parametrize("wrapper", WRAPPERS)
@pytest.mark.parametrize("form", SECRET_FORMS)
def test_a_quoted_string_does_not_end_an_expression(form: str, wrapper: str) -> None:
    expected = github_secret_names(f"${{{{ {SECRET_FORMS[form]} }}}}")
    read = WRAPPERS[wrapper].format(read=SECRET_FORMS[form])
    text = f"${{{{ {read} }}}}"
    assert expected
    assert github_secret_names(text) == expected, text
    assert github_secret_names(f"a {text} b ${{{{ secrets.OTHER }}}}") == sorted(
        [*expected, "OTHER"]
    )


@pytest.mark.parametrize(
    ("text", "names"),
    [
        ("${{ 'unclosed }} secrets.A", []),
        ("${{ secrets.A }} it's ${{ secrets.B }}", ["A", "B"]),
        ("${{ 'unclosed secrets.A }}", ["A"]),
        ("${{ x }} secrets.A ${{ y }}", []),
        ("secrets.A }}", []),
        ("${{ secrets.A", []),
    ],
)
def test_an_expression_with_no_quoted_braces_reads_as_before(
    text: str, names: list[str]
) -> None:
    assert github_secret_names(text) == names
