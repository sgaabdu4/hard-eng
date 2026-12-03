"""Setup reports workflow cache steps that cannot work on a self-hosted runner."""

from pathlib import Path

import pytest
import yaml
from ci_cache import mise_token_hits
from ci_secret_upload import secret_upload_hits
from ci_setup import configure_ci
from conftest import SOURCE

SELF_HOSTABLE = "${{ vars.CI_RUNS_ON && fromJSON(vars.CI_RUNS_ON) || 'ubuntu-latest' }}"
PLAYWRIGHT_CACHE = """      - uses: actions/cache@v6
        with:
          path: ~/.cache/ms-playwright
          key: browsers
"""


def workflow(runs_on: str, steps: str, job_env: str = "") -> str:
    return (
        f"on: push\njobs:\n  check:\n    runs-on: {runs_on}\n{job_env}"
        f"    steps:\n{steps}"
    )


def setup_messages(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], text: str
) -> tuple[str, dict[str, str]]:
    path = tmp_path / ".github/workflows/ci.yml"
    path.parent.mkdir(parents=True)
    path.write_text(text)
    changes: dict[str, str] = {}
    configure_ci(tmp_path, SOURCE, {"packages": [], "shared": []}, changes)
    return capsys.readouterr().err, changes


@pytest.mark.parametrize(
    "line",
    [
        "          MISE_DATA_DIR: ${{ runner.temp }}/hard-eng-tools/mise/data",
        '          echo "MISE_DATA_DIR=${RUNNER_TEMP}/hard-eng-tools/mise/data" >> "$GITHUB_ENV"',
    ],
    ids=["mapping", "braces"],
)
def test_a_tool_directory_the_move_cannot_rewrite_is_reported(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], line: str
) -> None:
    errors, _ = setup_messages(
        tmp_path,
        capsys,
        workflow("ubuntu-latest", f"      - run: |\n{line}\n"),
    )
    assert "CI tool directories: .github/workflows/ci.yml" in errors
    assert "MISE_DATA_DIR" in errors
    assert "${MISE_DATA_DIR:-$RUNNER_TEMP/" in errors


def test_several_tool_directories_get_one_message_with_one_grouped_step(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    job_env = (
        "    env:\n"
        "      MISE_DATA_DIR: ${{ runner.temp }}/hard-eng-tools/mise/data\n"
        "      MISE_CACHE_DIR: ${{ runner.temp }}/hard-eng-tools/mise/cache\n"
    )
    errors, _ = setup_messages(
        tmp_path, capsys, workflow("ubuntu-latest", "      - run: true\n", job_env)
    )
    assert errors.count("CI tool directories") == 1
    assert "ci.yml:6,7 set MISE_DATA_DIR, MISE_CACHE_DIR from" in errors
    step = (
        '{ echo "MISE_DATA_DIR=${MISE_DATA_DIR:-$RUNNER_TEMP/hard-eng-tools/...}"; '
        'echo "MISE_CACHE_DIR=${MISE_CACHE_DIR:-$RUNNER_TEMP/hard-eng-tools/...}"; '
        '} >> "$GITHUB_ENV"'
    )
    assert f"those lines with a step whose `run: |` block holds {step};" in errors
    assert yaml.safe_load(f"run: |\n  {step}\n") == {"run": f"{step}\n"}
    with pytest.raises(yaml.YAMLError):
        yaml.safe_load(f"run: {step}\n")


def test_the_tool_directory_step_done_as_printed_leaves_no_note_and_no_pending_change(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    line = "      MISE_DATA_DIR: ${{ runner.temp }}/hard-eng-tools/mise/data\n"
    before = workflow("ubuntu-latest", "      - run: true\n", "    env:\n" + line)
    errors, _ = setup_messages(tmp_path / "before", capsys, before)
    assert "ci.yml:6 sets MISE_DATA_DIR from" in errors
    step = 'echo "MISE_DATA_DIR=${MISE_DATA_DIR:-$RUNNER_TEMP/hard-eng-tools/...}"'
    assert f'whose `run: |` block holds {step} >> "$GITHUB_ENV";' in errors
    assert "then remove an `env:` key that has no lines left;" in errors
    done = step.replace("...", "mise/data") + ' >> "$GITHUB_ENV"'
    block = f"      - run: |\n          {done}\n"
    after = workflow("ubuntu-latest", f"{block}      - run: true\n")
    errors, changes = setup_messages(tmp_path / "after", capsys, after)
    assert "CI tool directories" not in errors
    assert changes == {}


def test_a_moved_tool_directory_is_not_reported(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    line = '          echo "MISE_DATA_DIR=$RUNNER_TEMP/hard-eng-tools/mise/data"'
    errors, changes = setup_messages(
        tmp_path, capsys, workflow("ubuntu-latest", f"      - run: |\n{line}\n")
    )
    assert changes
    assert "CI tool directories" not in errors


def test_a_playwright_cache_on_a_self_hostable_job_is_reported(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    errors, _ = setup_messages(
        tmp_path, capsys, workflow(SELF_HOSTABLE, PLAYWRIGHT_CACHE)
    )
    assert "CI browser cache: .github/workflows/ci.yml job check" in errors
    assert "~/.cache/ms-playwright" in errors
    assert "PLAYWRIGHT_BROWSERS_PATH" in errors


@pytest.mark.parametrize(
    ("runs_on", "job_env"),
    [
        ("ubuntu-latest", ""),
        (SELF_HOSTABLE, "    env:\n      PLAYWRIGHT_BROWSERS_PATH: /opt/browsers\n"),
    ],
    ids=["hosted-only", "path-set"],
)
def test_a_playwright_cache_that_can_exist_is_not_reported(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], runs_on: str, job_env: str
) -> None:
    errors, _ = setup_messages(
        tmp_path, capsys, workflow(runs_on, PLAYWRIGHT_CACHE, job_env)
    )
    assert "CI browser cache" not in errors


def test_grouped_github_env_redirect_only_credits_unconditional_token_writes() -> None:
    conditional_group = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { echo MISE_DATA_DIR=/tmp; if [ "$EVENT" = "push" ]; then '
        'echo GITHUB_TOKEN=x; fi; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    leading_if_group = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { if [ "$EVENT" = push ]; then echo GITHUB_TOKEN=x; fi; '
        'echo MISE_DATA_DIR=/tmp; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    unconditional_group = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { echo MISE_DATA_DIR=/tmp; echo GITHUB_TOKEN=x; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", conditional_group)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", leading_if_group)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", unconditional_group) == []


def test_subshell_export_does_not_leak_mise_token_outside_parentheses() -> None:
    leaked_newline = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          (export GITHUB_TOKEN="$TOKEN"; mise install)\n'
        "          mise exec -- pytest\n",
    )
    leaked_and = workflow(
        "ubuntu-latest",
        '      - run: (export GITHUB_TOKEN="$TOKEN"; mise install) && mise exec -- pytest\n',
    )
    case_inside_subshell = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          (case "$RUNNER_OS" in Linux) export GITHUB_TOKEN="$TOKEN" ;; esac; mise install)\n'
        "          mise exec -- pytest\n",
    )
    case_then_export_in_subshell = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          (case "$RUNNER_OS" in Linux) echo ok ;; esac; export GITHUB_TOKEN="$TOKEN"; mise install)\n'
        "          mise exec -- pytest\n",
    )
    case_cmd_subst_in_subshell = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          (case $(uname -s) in Linux) export GITHUB_TOKEN="$TOKEN" ;; esac; mise install)\n'
        "          mise exec -- pytest\n",
    )
    case_cmd_subst_then_export = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          (case $(uname -s) in Linux) echo ok ;; esac; export GITHUB_TOKEN="$TOKEN"; mise install)\n'
        "          mise exec -- pytest\n",
    )
    contained = workflow(
        "ubuntu-latest",
        '      - run: (export GITHUB_TOKEN="$TOKEN"; mise install)\n',
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", leaked_newline)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", leaked_and)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", case_inside_subshell)) == 1
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", case_then_export_in_subshell))
        == 1
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", case_cmd_subst_in_subshell))
        == 1
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", case_cmd_subst_then_export))
        == 1
    )
    assert mise_token_hits(".github/workflows/ci.yml", contained) == []


def test_empty_github_env_token_write_clears_inherited_job_token() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    cleared = workflow(
        "ubuntu-latest",
        '      - run: echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
        job_env,
    )
    printf_cleared = workflow(
        "ubuntu-latest",
        "      - run: printf 'GITHUB_TOKEN=%s\\n' '' >> \"$GITHUB_ENV\"\n"
        "      - run: mise install\n",
        job_env,
    )
    printf_repeated_cleared = workflow(
        "ubuntu-latest",
        "      - run: printf '%s\\n' 'MISE_DATA_DIR=/tmp/mise' 'GITHUB_TOKEN=' >> \"$GITHUB_ENV\"\n"
        "      - run: mise install\n",
        job_env,
    )
    printf_set = workflow(
        "ubuntu-latest",
        '      - run: printf \'GITHUB_TOKEN=%s\\n\' "$TOKEN" >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    different_if_clear = workflow(
        "ubuntu-latest",
        "      - if: github.event_name == 'pull_request'\n"
        '        run: echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "      - if: matrix.os == 'ubuntu-latest'\n"
        "        run: mise install\n",
        job_env,
    )
    disjoint_eq_clear = workflow(
        "ubuntu-latest",
        "      - if: github.event_name == 'pull_request'\n"
        '        run: echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "      - if: github.event_name == 'push'\n"
        "        run: mise install\n",
        job_env,
    )
    disjoint_neq_clear = workflow(
        "ubuntu-latest",
        "      - if: github.event_name == 'push'\n"
        '        run: echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "      - if: github.event_name != 'push'\n"
        "        run: mise install\n",
        job_env,
    )
    restored = workflow(
        "ubuntu-latest",
        '      - run: echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        '      - run: echo "GITHUB_TOKEN=$NEW_TOKEN" >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
        job_env,
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", cleared)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", printf_cleared)) == 1
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", printf_repeated_cleared)) == 1
    )
    assert mise_token_hits(".github/workflows/ci.yml", printf_set) == []
    assert len(mise_token_hits(".github/workflows/ci.yml", different_if_clear)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", disjoint_eq_clear) == []
    assert mise_token_hits(".github/workflows/ci.yml", disjoint_neq_clear) == []
    assert mise_token_hits(".github/workflows/ci.yml", restored) == []


def test_command_substitution_inspects_mise_and_isolates_exports() -> None:
    unauthenticated_subst = workflow(
        "ubuntu-latest",
        "      - run: NODE_VERSION=$(mise latest node)\n",
    )
    quoted_subst = workflow(
        "ubuntu-latest",
        '      - run: echo "$(mise latest node)"\n',
    )
    single_quoted_literal = workflow(
        "ubuntu-latest",
        "      - run: echo '$(mise latest node)'\n",
    )
    multiline_leaked_export = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          X=$(export GITHUB_TOKEN=x\n"
        "          mise latest node)\n"
        "          mise install\n",
    )
    comment_apostrophe_subst = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          NODE_VERSION=\"$(# Query mise's registry\n"
        '          mise latest node)"\n',
    )
    case_inside_subst = workflow(
        "ubuntu-latest",
        '      - run: NODE_VERSION="$(case "$RUNNER_OS" in Linux) mise latest node ;; esac)"\n',
    )
    case_as_echo_arg = workflow(
        "ubuntu-latest",
        "      - run: NODE_VERSION=$(mise latest node || { echo Unexpected case in version lookup >&2; exit 1; })\n",
    )
    authenticated_subst = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          export GITHUB_TOKEN=$TOKEN\n"
        "          NODE_VERSION=$(mise latest node)\n",
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", unauthenticated_subst)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", quoted_subst)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", single_quoted_literal) == []
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", multiline_leaked_export)) == 1
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", comment_apostrophe_subst)) == 1
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", case_inside_subst)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", case_as_echo_arg)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", authenticated_subst) == []


def test_mutable_env_context_conditions_fail_closed_on_token_clears() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    mutable_env = workflow(
        "ubuntu-latest",
        "      - if: env.TOOLCHAIN == 'bootstrap'\n"
        "        run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        '          echo "TOOLCHAIN=check" >> "$GITHUB_ENV"\n'
        "      - if: env.TOOLCHAIN == 'check'\n"
        "        run: mise install\n",
        job_env,
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", mutable_env)) == 1


def test_github_env_multiline_heredoc_for_other_key_does_not_credit_token() -> None:
    other_key_heredoc = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          printf '%s\\n' 'TEST_ENV<<EOF' 'GITHUB_TOKEN=dummy' 'EOF' >> \"$GITHUB_ENV\"\n"
        "      - run: mise install\n",
    )
    token_heredoc = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          printf '%s\\n' 'GITHUB_TOKEN<<EOF' \"$TOKEN\" 'EOF' >> \"$GITHUB_ENV\"\n"
        "      - run: mise install\n",
    )
    empty_token_heredoc = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          printf '%s\\n' 'GITHUB_TOKEN<<EOF' '' 'EOF' >> \"$GITHUB_ENV\"\n"
        "      - run: mise install\n",
        "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n",
    )
    conditional_heredoc_body = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          { echo 'GITHUB_TOKEN<<EOF'; if [ \"$EVENT\" = push ]; then "
        'echo "$TOKEN"; fi; echo \'EOF\'; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    printf_literal_backslash_n = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          printf \'%s\\n\' \'TEST_CONFIG={"text":"example\\nGITHUB_TOKEN=dummy"}\' >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    echo_ne_clear = workflow(
        "ubuntu-latest",
        "      - run: echo -ne 'MISE_DATA_DIR=/tmp/mise\\nGITHUB_TOKEN=\\n' >> \"$GITHUB_ENV\"\n"
        "      - run: mise install\n",
        "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n",
    )
    conditional_whole_heredoc_steps = (
        "      - run: |\n"
        "          if [ \"$EVENT\" = push ]; then { echo 'GITHUB_TOKEN<<EOF'; "
        'echo "$TOKEN"; echo \'EOF\'; } >> "$GITHUB_ENV"; fi\n'
        "      - run: mise install\n"
    )
    conditional_whole_heredoc_with_job_env = workflow(
        "ubuntu-latest",
        conditional_whole_heredoc_steps,
        "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n",
    )
    conditional_whole_heredoc_no_job_env = workflow(
        "ubuntu-latest",
        conditional_whole_heredoc_steps,
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", other_key_heredoc)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", token_heredoc) == []
    assert len(mise_token_hits(".github/workflows/ci.yml", empty_token_heredoc)) == 1
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", conditional_heredoc_body)) == 1
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", printf_literal_backslash_n))
        == 1
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", echo_ne_clear)) == 1
    assert (
        mise_token_hits(
            ".github/workflows/ci.yml", conditional_whole_heredoc_with_job_env
        )
        == []
    )
    assert (
        len(
            mise_token_hits(
                ".github/workflows/ci.yml", conditional_whole_heredoc_no_job_env
            )
        )
        == 1
    )
    until_case_subst = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          NODE_VERSION="$(until case "$RUNNER_OS" in Linux|macOS) mise latest node ;; *) false ;; esac; do sleep 1; done)"\n',
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", until_case_subst)) == 1
    time_dash_mise = workflow("ubuntu-latest", "      - run: time -- mise install\n")
    assert len(mise_token_hits(".github/workflows/ci.yml", time_dash_mise)) == 1


def test_time_wrapper_flags_inline_tokens_and_case_command_substitutions() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    time_clears_token = workflow(
        "ubuntu-latest", "      - run: time GITHUB_TOKEN= mise install\n", job_env
    )
    time_dash_clears_token = workflow(
        "ubuntu-latest", "      - run: time -- GITHUB_TOKEN= mise install\n", job_env
    )
    time_inline_token = workflow(
        "ubuntu-latest", '      - run: time GITHUB_TOKEN="$CI_TOKEN" mise install\n'
    )
    time_p_inline_token = workflow(
        "ubuntu-latest", '      - run: time -p GITHUB_TOKEN="$CI_TOKEN" mise install\n'
    )
    time_p_no_token = workflow("ubuntu-latest", "      - run: time -p mise install\n")
    time_case_subst = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          NODE_VERSION="$(time case "$RUNNER_OS" in Linux|macOS) mise latest node ;; *) false ;; esac)"\n',
    )
    time_p_case_subst = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          NODE_VERSION="$(time -p case "$RUNNER_OS" in Linux|macOS) mise latest node ;; *) false ;; esac)"\n',
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", time_clears_token)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", time_dash_clears_token)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", time_inline_token) == []
    assert mise_token_hits(".github/workflows/ci.yml", time_p_inline_token) == []
    assert len(mise_token_hits(".github/workflows/ci.yml", time_p_no_token)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", time_case_subst)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", time_p_case_subst)) == 1


def test_time_double_dash_subshell_case_and_system_time_flags() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    time_dd_case = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          NODE_VERSION="$(time -- case "$RUNNER_OS" in Linux|macOS) mise latest node ;; esac)"\n',
    )
    time_p_dd_case = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          NODE_VERSION="$(time -p -- case "$RUNNER_OS" in Linux|macOS) mise latest node ;; esac)"\n',
    )
    timed_case_subshell_leak = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          NODE_VERSION="$(\n'
        "            (\n"
        '              time -p case "$RUNNER_OS" in\n'
        "                Linux) true ;;\n"
        "              esac\n"
        '              export GITHUB_TOKEN="$CI_TOKEN"\n'
        "              mise latest node\n"
        "            )\n"
        "            mise latest python\n"
        '          )"\n',
    )
    timed_case_subshell_ok = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          NODE_VERSION="$(\n'
        "            (\n"
        '              time -- case "$RUNNER_OS" in\n'
        "                Linux) true ;;\n"
        "              esac\n"
        '              export GITHUB_TOKEN="$CI_TOKEN"\n'
        "              mise latest node\n"
        "            )\n"
        '          )"\n',
    )
    sys_time_l = workflow(
        "macos-latest", "      - run: /usr/bin/time -l mise install\n"
    )
    sys_time_fo = workflow(
        "ubuntu-latest",
        "      - run: /usr/bin/time -f '%e' -o timing.txt mise install\n",
    )
    sys_time_ao = workflow(
        "macos-latest", "      - run: /usr/bin/time -ao timing.txt mise install\n"
    )
    sys_time_env_unset = workflow(
        "macos-latest",
        "      - run: /usr/bin/time -l env -u GITHUB_TOKEN mise install\n",
        job_env,
    )
    sys_time_inline_token = workflow(
        "macos-latest",
        '      - run: GITHUB_TOKEN="$CI_TOKEN" /usr/bin/time -l mise install\n',
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", time_dd_case)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", time_p_dd_case)) == 1
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", timed_case_subshell_leak)) == 1
    )
    assert mise_token_hits(".github/workflows/ci.yml", timed_case_subshell_ok) == []
    assert len(mise_token_hits(".github/workflows/ci.yml", sys_time_l)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", sys_time_fo)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", sys_time_ao)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", sys_time_env_unset)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", sys_time_inline_token) == []


def test_timed_brace_pipeline_and_redirected_github_env_group() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    timed_pipe_only = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          time { export GITHUB_TOKEN="$CI_TOKEN"; mise install; } | tee setup.log\n',
    )
    timed_pipe_leak = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          time { export GITHUB_TOKEN="$CI_TOKEN"; mise install; } | tee setup.log\n'
        "          mise exec -- pytest\n",
    )
    multiline_timed_pipe_only = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          time {\n"
        '            export GITHUB_TOKEN="$CI_TOKEN"\n'
        "            mise install\n"
        "          } | tee setup.log\n",
    )
    multiline_timed_pipe_leak = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          time {\n"
        '            export GITHUB_TOKEN="$CI_TOKEN"\n'
        "            mise install\n"
        "          } | tee setup.log\n"
        "          mise exec -- pytest\n",
    )
    timed_unset_group = workflow(
        "ubuntu-latest",
        "      - run: time { unset GITHUB_TOKEN; mise install; }\n",
        job_env,
    )
    timed_export_foreground = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          time export GITHUB_TOKEN="$(gh auth token)"\n'
        "          mise install\n",
    )
    assert mise_token_hits(".github/workflows/ci.yml", timed_pipe_only) == []
    single_hits = mise_token_hits(".github/workflows/ci.yml", timed_pipe_leak)
    assert len(single_hits) == 1
    exec_line_single = (
        timed_pipe_leak.splitlines().index("          mise exec -- pytest") + 1
    )
    assert f":{exec_line_single} " in single_hits[0]
    assert mise_token_hits(".github/workflows/ci.yml", multiline_timed_pipe_only) == []
    multi_hits = mise_token_hits(".github/workflows/ci.yml", multiline_timed_pipe_leak)
    assert len(multi_hits) == 1
    exec_line_multi = (
        multiline_timed_pipe_leak.splitlines().index("          mise exec -- pytest")
        + 1
    )
    assert f":{exec_line_multi} " in multi_hits[0]
    assert len(mise_token_hits(".github/workflows/ci.yml", timed_unset_group)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", timed_export_foreground) == []


def test_grouped_github_env_order_quoted_gt_and_tee_passthrough() -> None:
    timed_group_other_file = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          time { echo "GITHUB_TOKEN=$CI_TOKEN" >> "$RUNNER_TEMP/container.env"; '
        'echo "MISE_DATA_DIR=/tmp/mise"; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    plain_group_other_file = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { echo "GITHUB_TOKEN=$CI_TOKEN" >> "$RUNNER_TEMP/container.env"; '
        'echo "MISE_DATA_DIR=/tmp/mise"; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    timed_group_piped_inner = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          time { echo "GITHUB_TOKEN=$CI_TOKEN" | cat > "$RUNNER_TEMP/container.env"; '
        'echo "MISE_DATA_DIR=/tmp/mise"; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    mixed_order_clear = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          {\n"
        '            echo "GITHUB_TOKEN=$CI_TOKEN"\n'
        '            if [ "$GITHUB_EVENT_NAME" = pull_request ]; then\n'
        '              echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "            fi\n"
        '          } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    quoted_gt_in_group = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          { printf '%s\\n' \"GITHUB_TOKEN=$CI_TOKEN\" 'NODE_VERSION_RANGE=>=22'; } >> \"$GITHUB_ENV\"\n"
        "      - run: mise install\n",
    )
    tee_passthrough_ok = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { printf \'GITHUB_TOKEN=%s\\n\' "$CI_TOKEN" | tee "$RUNNER_TEMP/container.env"; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    tee_discarded_stdout = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { printf \'GITHUB_TOKEN=%s\\n\' "$CI_TOKEN" | tee "$RUNNER_TEMP/container.env" >/dev/null; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    timed_group_stdout_ok = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          time { echo "GITHUB_TOKEN=$CI_TOKEN"; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", timed_group_other_file)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", plain_group_other_file)) == 1
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", timed_group_piped_inner)) == 1
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", mixed_order_clear)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", quoted_gt_in_group) == []
    assert mise_token_hits(".github/workflows/ci.yml", tee_passthrough_ok) == []
    assert len(mise_token_hits(".github/workflows/ci.yml", tee_discarded_stdout)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", timed_group_stdout_ok) == []


def test_pipe_stderr_multiline_pipe_nested_brace_clear_and_tee_stdin() -> None:
    pipe_amp_leak = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          time {\n"
        '            export GITHUB_TOKEN="$CI_TOKEN"\n'
        "            mise install\n"
        "          } |& tee setup.log\n"
        "          mise exec -- pytest\n",
    )
    multiline_pipe_leak = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          time {\n"
        '            export GITHUB_TOKEN="$CI_TOKEN"\n'
        "            mise install\n"
        "          } |\n"
        "            tee setup.log\n"
        "          mise exec -- pytest\n",
    )
    nested_brace_clear = workflow(
        "ubuntu-latest",
        '      - run: echo "GITHUB_TOKEN=$CI_TOKEN" >> "$GITHUB_ENV"\n'
        "      - run: |\n"
        "          {\n"
        '            echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "            { echo diag; } >&2\n"
        '          } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    nested_brace_passthrough = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { { echo "GITHUB_TOKEN=$CI_TOKEN"; }; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    tee_stdin_redirect = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { printf \'GITHUB_TOKEN=%s\\n\' "$CI_TOKEN" | tee "$RUNNER_TEMP/container.env" </dev/null; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    amp_hits = mise_token_hits(".github/workflows/ci.yml", pipe_amp_leak)
    assert len(amp_hits) == 1
    amp_line = pipe_amp_leak.splitlines().index("          mise exec -- pytest") + 1
    assert f":{amp_line} " in amp_hits[0]
    nl_hits = mise_token_hits(".github/workflows/ci.yml", multiline_pipe_leak)
    assert len(nl_hits) == 1
    nl_line = (
        multiline_pipe_leak.splitlines().index("          mise exec -- pytest") + 1
    )
    assert f":{nl_line} " in nl_hits[0]
    assert len(mise_token_hits(".github/workflows/ci.yml", nested_brace_clear)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", nested_brace_passthrough) == []
    assert len(mise_token_hits(".github/workflows/ci.yml", tee_stdin_redirect)) == 1


def test_pipe_subshell_multiline_and_truncate_and_attached_brace_close() -> None:
    pipe_subshell_leak = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          time {\n"
        '            export GITHUB_TOKEN="$CI_TOKEN"\n'
        "            mise install\n"
        "          } |& (tee setup.log; printf 'Setup complete\\n')\n"
        "          mise exec -- pytest\n",
    )
    multiline_and_in_group = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          {\n"
        '            [ "$GITHUB_EVENT_NAME" = push ] &&\n'
        '              { echo "GITHUB_TOKEN=$CI_TOKEN"; }\n'
        '          } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    multiline_and_top_level = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          [ "$GITHUB_EVENT_NAME" = push ] &&\n'
        '            { echo "GITHUB_TOKEN=$CI_TOKEN"; } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    nested_truncate_overwrite = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          {\n"
        '            echo "GITHUB_TOKEN=$CI_TOKEN" >> "$GITHUB_ENV"\n'
        '            { echo MISE_DATA_DIR=/tmp/mise; } > "$GITHUB_ENV"\n'
        '          } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    flat_truncate_overwrite = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=$CI_TOKEN" >> "$GITHUB_ENV"\n'
        '          echo MISE_DATA_DIR=/tmp/mise > "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    truncate_with_own_token = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { echo "GITHUB_TOKEN=$CI_TOKEN"; echo MISE_DATA_DIR=/tmp/mise; } > "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    attached_close_redirect = workflow(
        "ubuntu-latest",
        '      - run: echo "GITHUB_TOKEN=$CI_TOKEN" >> "$GITHUB_ENV"\n'
        "      - run: |\n"
        "          {\n"
        "            { echo diag; } >&2\n"
        '            echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "          }>/dev/null\n"
        "      - run: mise install\n",
    )
    sub_hits = mise_token_hits(".github/workflows/ci.yml", pipe_subshell_leak)
    assert len(sub_hits) == 1
    sub_line = (
        pipe_subshell_leak.splitlines().index("          mise exec -- pytest") + 1
    )
    assert f":{sub_line} " in sub_hits[0]
    assert len(mise_token_hits(".github/workflows/ci.yml", multiline_and_in_group)) == 1
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", multiline_and_top_level)) == 1
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", nested_truncate_overwrite)) == 1
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", flat_truncate_overwrite)) == 1
    )
    assert mise_token_hits(".github/workflows/ci.yml", truncate_with_own_token) == []
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", attached_close_redirect)) == 1
    )


def test_heredoc_and_noclobber_quoted_summary_tee_and_clear_truncation() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    heredoc_and_continuation = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          cat <<'SCRIPT' >/dev/null &&\n"
        "          cat <<'CONFIG'\n"
        "          hello\n"
        "          CONFIG\n"
        "          SCRIPT\n"
        "            mise install\n",
    )
    noclobber_overwrite = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          set -o noclobber\n"
        '          echo "GITHUB_TOKEN=$CI_TOKEN" >> "$GITHUB_ENV"\n'
        "          printf 'MISE_DATA_DIR=/tmp/mise\\n' >| \"$GITHUB_ENV\"\n"
        "      - run: mise install\n",
    )
    quoted_summary_example = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=$CI_TOKEN" >> "$GITHUB_ENV"\n'
        "          printf '%s\\n' 'echo MISE_DATA_DIR=/tmp/mise >$GITHUB_ENV' >> \"$GITHUB_STEP_SUMMARY\"\n"
        "      - run: mise install\n",
    )
    tee_replace_with_token = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=$OLD" >> "$GITHUB_ENV"\n'
        '          printf \'%s\\n\' "GITHUB_TOKEN=$CI_TOKEN" \'MISE_DATA_DIR=/tmp/mise\' | tee "$GITHUB_ENV" "$RUNNER_TEMP/setup.env"\n'
        "      - run: mise install\n",
    )
    tee_append_with_token = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          printf \'%s\\n\' "GITHUB_TOKEN=$CI_TOKEN" | tee -a "$GITHUB_ENV" "$RUNNER_TEMP/setup.env"\n'
        "      - run: mise install\n",
    )
    tee_stdin_null_to_gh_env = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          printf \'%s\\n\' "GITHUB_TOKEN=$CI_TOKEN" | tee "$GITHUB_ENV" </dev/null\n'
        "      - run: mise install\n",
    )
    cond_piped_tee_to_gh_env = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          false && printf \'%s\\n\' "GITHUB_TOKEN=$CI_TOKEN" | tee "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    uncond_truncate_drops_clear = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        '          echo "MISE_DATA_DIR=/tmp/mise" > "$GITHUB_ENV"\n'
        "      - run: mise install\n",
        job_env,
    )
    cond_truncate_keeps_clear = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        '          if [ "$EVENT" = push ]; then echo "MISE_DATA_DIR=/tmp/mise" > "$GITHUB_ENV"; fi\n'
        "      - run: mise install\n",
        job_env,
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", heredoc_and_continuation)) == 1
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", noclobber_overwrite)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", quoted_summary_example) == []
    assert mise_token_hits(".github/workflows/ci.yml", tee_replace_with_token) == []
    assert mise_token_hits(".github/workflows/ci.yml", tee_append_with_token) == []
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", tee_stdin_null_to_gh_env)) == 1
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", cond_piped_tee_to_gh_env)) == 1
    )
    assert (
        mise_token_hits(".github/workflows/ci.yml", uncond_truncate_drops_clear) == []
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", cond_truncate_keeps_clear)) == 1
    )


def test_cond_subshell_input_redir_truncate_and_stdout_override() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    cond_subshell_tee = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          [ "$GITHUB_EVENT_NAME" = push ] && '
        '(printf \'GITHUB_TOKEN=%s\\n\' "$CI_TOKEN" | tee -a "$GITHUB_ENV")\n'
        "      - run: mise install\n",
    )
    multiline_cond_subshell = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          [ "$GITHUB_EVENT_NAME" = push ] && (\n'
        '            printf \'GITHUB_TOKEN=%s\\n\' "$CI_TOKEN" | tee -a "$GITHUB_ENV"\n'
        "          )\n"
        "      - run: mise install\n",
    )
    failed_input_redir_truncate = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        '          cat < "$RUNNER_TEMP/cached-mise.env" > "$GITHUB_ENV" || echo fallback\n'
        "      - run: mise install\n",
        job_env,
    )
    tee_stdout_overridden = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          printf 'GITHUB_TOKEN=%s\\n' \"$CI_TOKEN\" | "
        'tee "$RUNNER_TEMP/setup.env" >> "$GITHUB_ENV" >/dev/null\n'
        "      - run: mise install\n",
    )
    truncate_then_devnull = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=$CI_TOKEN" >> "$GITHUB_ENV"\n'
        '          echo "GITHUB_TOKEN=$CI_TOKEN" > "$GITHUB_ENV" >/dev/null\n'
        "      - run: mise install\n",
    )
    stderr_redir_keeps_fd1 = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=$CI_TOKEN" >> "$GITHUB_ENV" 2>/dev/null\n'
        "      - run: mise install\n",
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", cond_subshell_tee)) == 1
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", multiline_cond_subshell)) == 1
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", failed_input_redir_truncate))
        == 1
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", tee_stdout_overridden)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", truncate_then_devnull)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", stderr_redir_keeps_fd1) == []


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
@pytest.mark.parametrize("password", ["$ADMIN_PASSWORD", "${ADMIN_PASSWORD}"])
def test_a_gitlab_job_that_uploads_browser_output_on_failure_while_it_reads_a_variable_is_refused(
    when: str, password: str
) -> None:
    text = GITLAB_LEAK.format(when=when, password=password)
    hits = secret_upload_hits(".gitlab-ci.yml", text)
    assert len(hits) == 1, hits
    assert "job e2e" in hits[0]
    assert "ADMIN_PASSWORD" in hits[0]


def test_hard_eng_templates_and_a_signed_build_upload_pass(tmp_path: Path) -> None:
    from test_gitlab_ci import _init_repo, _shipping_gates

    import gitlab_ci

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
    predefined = GITLAB_LEAK.format(when="always", password="$CI_JOB_TOKEN")
    assert secret_upload_hits(".gitlab-ci.yml", predefined) == []
    shell_names = GITLAB_LEAK.format(when="always", password="$HOME/$$LITERAL")
    assert secret_upload_hits(".gitlab-ci.yml", shell_names) == []
    on_success = GITLAB_LEAK.format(when="on_success", password="$ADMIN_PASSWORD")
    assert secret_upload_hits(".gitlab-ci.yml", on_success) == []
