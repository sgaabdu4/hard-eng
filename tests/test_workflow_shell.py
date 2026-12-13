"""Regression tests for shell redirection and subshell edge cases in workflow guards."""

from ci_cache import mise_token_hits
from test_ci_cache import workflow


def test_stderr_truncate_heredoc_overwrite_semicolon_subshell_and_named_fd() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    stderr_truncates_gh_env = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=$CI_TOKEN" >> "$GITHUB_ENV"\n'
        '          : > "$GITHUB_STEP_SUMMARY" 2>"$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    heredoc_overwrite_drops_clear = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "          cat > \"$GITHUB_ENV\" <<'ENV'\n"
        "          MISE_DATA_DIR=/tmp/mise\n"
        "          ENV\n"
        "      - run: mise install\n",
        job_env,
    )
    semicolon_resets_before_subshell = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          test -d "$RUNNER_TEMP/tool-cache" && echo "Cache restored"; '
        '(printf \'GITHUB_TOKEN=%s\\n\' "$CI_TOKEN" >> "$GITHUB_ENV")\n'
        "      - run: mise install\n",
    )
    named_fd_preserves_stdout = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { echo "GITHUB_TOKEN=$CI_TOKEN"; } >> "$GITHUB_ENV" {log_fd}>"$RUNNER_TEMP/setup.log"\n'
        "      - run: mise install\n",
    )
    named_fd_truncates_gh_env = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=$CI_TOKEN" >> "$GITHUB_ENV"\n'
        '          : {log_fd}>"$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", stderr_truncates_gh_env)) == 1
    )
    assert (
        mise_token_hits(".github/workflows/ci.yml", heredoc_overwrite_drops_clear) == []
    )
    assert (
        mise_token_hits(".github/workflows/ci.yml", semicolon_resets_before_subshell)
        == []
    )
    assert mise_token_hits(".github/workflows/ci.yml", named_fd_preserves_stdout) == []
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", named_fd_truncates_gh_env)) == 1
    )


def test_prior_redir_before_truncate_and_herestring_overwrite() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    prior_redir_before_stderr_trunc = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        '          : > "$RUNNER_TEMP/cache/setup.log" 2>"$GITHUB_ENV" || echo "No setup log"\n'
        "      - run: mise install\n",
        job_env,
    )
    herestring_clear_overwrite = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "          cat > \"$GITHUB_ENV\" <<< 'GITHUB_TOKEN='\n"
        "      - run: mise install\n",
        job_env,
    )
    herestring_append_clear = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          cat >> \"$GITHUB_ENV\" <<< 'GITHUB_TOKEN='\n"
        "      - run: mise install\n",
        job_env,
    )
    assert (
        len(
            mise_token_hits(".github/workflows/ci.yml", prior_redir_before_stderr_trunc)
        )
        == 1
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", herestring_clear_overwrite))
        == 1
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", herestring_append_clear)) == 1
    )
    failed_log_redir_under_or = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          cat >> "$GITHUB_ENV" 2>"$RUNNER_TEMP/cache/setup.log" <<< "GITHUB_TOKEN=$CI_TOKEN" || echo "No setup log"\n'
        "      - run: mise install\n",
    )
    herestring_overwrite_drops_clear = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "          cat > \"$GITHUB_ENV\" <<< 'MISE_DATA_DIR=/tmp/mise'\n"
        "      - run: mise install\n",
        job_env,
    )
    herestring_opaque_var_keeps_clear = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        '          cat > "$GITHUB_ENV" <<< "$MAYBE_CLEAR"\n'
        "      - run: mise install\n",
        job_env,
    )
    assert (
        len(mise_token_hits(".github/workflows/ci.yml", failed_log_redir_under_or)) == 1
    )
    assert (
        mise_token_hits(".github/workflows/ci.yml", herestring_overwrite_drops_clear)
        == []
    )
    assert (
        len(
            mise_token_hits(
                ".github/workflows/ci.yml", herestring_opaque_var_keeps_clear
            )
        )
        == 1
    )


def test_default_expr_brace_hs_heredoc_or_later_log_fail_and_step_summary() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    hs_default_expr = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        '          cat > "$GITHUB_ENV" <<< "${RESTORED_ENV:-MISE_DATA_DIR=/tmp/mise}"\n'
        "      - run: mise install\n",
        job_env,
    )
    brace_hs_overwrite = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "          { cat; printf '%s\\n' 'MISE_DATA_DIR=/tmp/mise'; } > \"$GITHUB_ENV\" <<< \"$RESTORED_ENV\"\n"
        "      - run: mise install\n",
        job_env,
    )
    heredoc_or_fallback = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          cat >> "$GITHUB_ENV" 2>"$RUNNER_TEMP/cache/setup.log" <<ENV ||\n'
        "          GITHUB_TOKEN=$CI_TOKEN\n"
        "          ENV\n"
        '            echo "No setup log"\n'
        "      - run: mise install\n",
    )
    later_log_fail_drops_clear = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "          printf '%s\\n' 'MISE_DATA_DIR=/tmp/mise' > \"$GITHUB_ENV\" "
        '2>"$RUNNER_TEMP/cache/setup.log" || echo "No setup log"\n'
        "      - run: mise install\n",
        job_env,
    )
    writable_step_summary_under_or = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          cat >> "$GITHUB_ENV" 2>>"$GITHUB_STEP_SUMMARY" '
        '<<< "GITHUB_TOKEN=$CI_TOKEN" || echo "Setup failed"\n'
        "      - run: mise install\n",
    )
    assert len(mise_token_hits(".github/workflows/ci.yml", hs_default_expr)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", brace_hs_overwrite)) == 1
    assert len(mise_token_hits(".github/workflows/ci.yml", heredoc_or_fallback)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", later_log_fail_drops_clear) == []
    assert (
        mise_token_hits(".github/workflows/ci.yml", writable_step_summary_under_or)
        == []
    )


def test_skipped_brace_truncate_and_fail_closed_brace_herestrings() -> None:
    job_env = "    env:\n      GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"
    skipped_brace_body_truncate = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        '          { echo "MISE_DATA_DIR=/tmp/mise" > "$GITHUB_ENV"; } > "$RUNNER_TEMP/cache/setup.log" || echo "No log"\n'
        "      - run: mise install\n",
        job_env,
    )
    brace_hs_skipped_first_cat = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { [ "$GITHUB_EVENT_NAME" = push ] && cat; '
        "printf 'GITHUB_TOKEN=%s\\n' \"$CI_TOKEN\"; cat; } >> \"$GITHUB_ENV\" <<< 'GITHUB_TOKEN='\n"
        "      - run: mise install\n",
    )
    brace_hs_consumed_by_read = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          { IFS= read -r token_line; cat; } >> "$GITHUB_ENV" <<< "GITHUB_TOKEN=$CI_TOKEN\n'
        '          MISE_DATA_DIR=/tmp/mise"\n'
        "      - run: mise install\n",
    )
    brace_hs_inner_dev_null = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          { { cat; printf '%s\\n' MISE_CACHE_DIR=/tmp/mise-cache; } </dev/null; } "
        '>> "$GITHUB_ENV" <<< "GITHUB_TOKEN=$CI_TOKEN"\n'
        "      - run: mise install\n",
    )
    brace_inner_hs_to_step_summary = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          {\n"
        "            printf 'GITHUB_TOKEN=%s\\n' \"$CI_TOKEN\"\n"
        "            {\n"
        '              cat >> "$GITHUB_STEP_SUMMARY"\n'
        "              echo MISE_DATA_DIR=/tmp/mise\n"
        "            } <<< 'GITHUB_TOKEN='\n"
        '          } >> "$GITHUB_ENV"\n'
        "      - run: mise install\n",
    )
    brace_literal_hs_drops_clear = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        '          echo "GITHUB_TOKEN=" >> "$GITHUB_ENV"\n'
        "          { cat; echo MISE_CACHE_DIR=/tmp/mise-cache; } > \"$GITHUB_ENV\" <<< 'MISE_DATA_DIR=/tmp/mise'\n"
        "      - run: mise install\n",
        job_env,
    )
    for bad in (
        skipped_brace_body_truncate,
        brace_hs_skipped_first_cat,
        brace_hs_consumed_by_read,
        brace_hs_inner_dev_null,
    ):
        assert len(mise_token_hits(".github/workflows/ci.yml", bad)) == 1
    assert (
        mise_token_hits(".github/workflows/ci.yml", brace_inner_hs_to_step_summary)
        == []
    )
    assert (
        mise_token_hits(".github/workflows/ci.yml", brace_literal_hs_drops_clear) == []
    )


def test_inline_comments_after_shell_operators_do_not_hide_next_command() -> None:
    from workflow_shell import logical_shell_lines

    heredoc_comment = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          echo ready;# use <<EOF for the config\n"
        "          mise install\n",
    )
    subst_comment = workflow(
        "ubuntu-latest",
        "      - run: |\n          echo ready;# $(open\n          mise install\n",
    )
    cont_comment = workflow(
        "ubuntu-latest",
        "      - run: |\n          echo ready &&# comment\n          mise install\n",
    )
    subst_heredoc_comment = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          out=$(\n"
        "            # comment\n"
        "            cat <<EOF\n"
        "          hello\n"
        "          EOF\n"
        "          )\n"
        "          mise install\n",
    )
    subst_heredoc_paren_safe = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          help_text=$(\n"
        "            # comment\n"
        "            cat <<'EOF'\n"
        "          1) Install tools\n"
        "          mise install\n"
        "          EOF\n"
        "          )\n"
        '          echo "$help_text"\n',
    )
    arith_shift = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          mask=$((1 << 4\n"
        "          ))\n"
        "          mise install\n",
    )
    arith_cmd = workflow(
        "ubuntu-latest",
        "      - run: |\n          (( mask = 1 << 4 ))\n          mise install\n",
    )
    arith_nested = workflow(
        "ubuntu-latest",
        "      - run: |\n"
        "          mask=$(( (1 << 4) +\n"
        "            $(mise exec -- printf 1)\n"
        "          ))\n",
    )
    for bad in (
        heredoc_comment,
        subst_comment,
        cont_comment,
        subst_heredoc_comment,
        arith_shift,
        arith_cmd,
        arith_nested,
    ):
        assert len(mise_token_hits(".github/workflows/ci.yml", bad)) == 1
    assert mise_token_hits(".github/workflows/ci.yml", subst_heredoc_paren_safe) == []
    assert [
        t for _, t, _ in logical_shell_lines("mask=$((1 << 4\n))\ndart analyze")
    ] == ["mask=$((1 << 4\n))", "dart analyze"]
    assert [
        t for _, t, _ in logical_shell_lines("(( mask = 1 << 4 ))\ndart analyze")
    ] == ["(( mask = 1 << 4 ))", "dart analyze"]
    assert [
        t for _, t, _ in logical_shell_lines("echo ready;# we're ready\nmise install")
    ] == ["echo ready;# we're ready", "mise install"]
    assert [
        t for _, t, _ in logical_shell_lines("echo ready &&# comment\nmise install")
    ] == ["echo ready && mise install"]
