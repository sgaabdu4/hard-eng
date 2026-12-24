"""The merge guards judge text together with the program that gets it, and let text pass that no program runs."""

import time
from importlib import import_module

import pytest
from command_guard import decision
from gitlab_merge import glab_merge_problem
from hook_skip import hook_skip_problem
from merge_guard import API_WORDS, VALUE_FLAGS_GH, merge_problem, words_of

LAND = "gh pr merge 5 --admin"
RUN = f'import os; os.system("{LAND}")'
GIVEN = {
    "a script text before a pipe": f"python3 - <<'E' | tail -3\n{RUN}\nE\n",
    "a script text before another command": f"python3 - <<'E'; ls\n{RUN}\nE\n",
    "a script text with an argument of the shell": f"bash -s x <<'E' | tail\n{LAND}\nE\n",
    "the second of two texts": f"cat <<'A' > x; python3 - <<'B' | tail\nhi\nA\n{RUN}\nB\n",
    "a pipe into python": f"echo '{RUN}' | python3 -",
    "a pipe into python with an argument": f"echo '{RUN}' | python3 - x",
    "a pipe into python with no word": f"echo '{RUN}' | python3",
    "a pipe into the input file": f"echo '{RUN}' | python3 /dev/stdin",
    "a pipe through a program": f"echo '{RUN}' | tee x | python3 -",
    "a pipe behind a wrapper": f"echo '{RUN}' | env python3 -",
    "a pipe between groups": f"(echo '{RUN}') | (python3 -)",
    "a pipe at a line end": f"echo '{RUN}' |\n python3 -",
    "a pipe of both outputs": f"echo '{RUN}' |& python3 -",
    "a pipe into a shell with an argument": f"echo '{LAND}' | bash -s x",
    "a pipe into the input file of a shell": f"echo '{LAND}' | bash /dev/stdin",
    "a substitution as the script file": f"bash <(echo '{LAND}')",
    "a substitution as the script text": f"bash -c \"$(echo '{LAND}')\"",
    "a substitution after other script text": f"bash -c \"true; $(echo '{LAND}')\"",
    "a substitution as python text": f"python3 -c \"$(echo '{RUN}')\"",
    "a substitution as the input": f"python3 < <(echo '{RUN}')",
    "a substitution that reads the input": f"cat <<'E' | bash -c \"$(cat)\"\n{LAND}\nE\n",
    "a pipe into a group": f"echo '{RUN}' | {{ python3; }}",
    "a pipe into a later part of a group": f"echo '{RUN}' | (cd x && python3 -)",
    "a pipe into a loop": f"cat <<'E' | while read -r l; do eval \"$l\"; done\n{LAND}\nE\n",
    "a pipe into a loop with a list": f"cat <<'E' | while read -r l; do eval \"true; $l\"; done\n{LAND}\nE\n",
    "a text for a group": f"{{ python3 -; }} <<'E'\n{RUN}\nE\n",
    "a text behind options": f"python3 -u -W ignore - <<'E' | tail\n{RUN}\nE\n",
    "a pipe into a shell with grouped options": f"echo '{LAND}' | bash -eo pipefail",
    "a pipe into a shell with grouped options and an argument": f"echo '{LAND}' | bash -euo pipefail -s x",
    "a pipe into a shell with an option after the value": f"echo '{LAND}' | bash -o pipefail -s x",
    "a pipe into python with grouped options": f"echo '{RUN}' | python3 -uW ignore - x",
    "a pipe into python with a value in the option": f"echo '{RUN}' | python3 -Wignore - x",
    "a pipe into a shell with the tool as an argument": f"echo '{LAND}' | bash -s gh",
    "a script text after an empty word": f"'' ; echo '{LAND}' | bash -s x",
    "a script text in a pipe with an empty word": f"echo '{LAND}' | \"\" | bash -s x",
    "a pipe in a group with a text of its own": f"{{ echo '{LAND}' | bash -s x; }} <<'E'\nhi\nE\n",
    "words for the tool": "echo pr merge 5 --admin | xargs gh",
    "words for a part of the tool": "echo merge 5 --admin | xargs gh pr -R o/r",
}
KEPT = {
    "a text for a file that then runs": f"cat <<'E' > x.sh && bash x.sh\n{LAND}\nE\n",
    "a text through tee for a file that then runs": f"tee x.sh <<'E' && bash x.sh\n{LAND}\nE\n",
    "a text as the data of python text": f"cat <<'E' | python3 -c 'exec(input())'\n{RUN}\nE\n",
    "a text as the data of shell text": f"cat <<'E' | bash -c 'cat | sh'\n{LAND}\nE\n",
    "a text for a shell behind xargs": f"cat <<'E' | xargs -I{{}} sh -c '{{}}'\n{LAND}\nE\n",
}
FINE = {
    "a text for a file": f"cat > n.md <<'E'\n{LAND}\nE\n",
    "a text for a file through a pipe": f"cat <<'E' | tee n.md\n{LAND}\nE\n",
    "a text for a file, then a script": f"cat > a.md <<'E'\n{LAND}\nE\npython3 - <<'E' | tail\nprint(1)\nE\n",
    "a commit text": f"git commit -F - <<'E'\n{LAND}\nE\n",
    "an issue text": f"gh issue create --title x --body-file - <<'E'\nrun {LAND}\nE\n",
    "a search before a script": f"grep '{LAND}' log | head; python3 - <<'E'\nprint(1)\nE\n",
    "a search or a script": f"grep '{LAND}' log || python3",
    "a search as the data of a script": f"grep '{LAND}' log | python3 -c 'print(1)'",
    "a search as an argument": f"python3 x.py \"$(grep '{LAND}' log)\"",
    "a view as the data of a script": "gh pr view 5 --json mergeStateStatus | python3 -c 'print(1)'",
    "a list for a view": "gh pr list --search merge | xargs -n1 gh pr view",
    "a list for a page": "gh pr list --search merge | xargs gh browse",
    "a search as the data of a script file": f"grep '{LAND}' log | python3 x.py -",
    "a search as the data of a shell file": f"grep '{LAND}' log | bash x.sh -s",
    "a search in another pipeline": f"grep -rn '{LAND}' docs; cat gen.py | python3 -",
    "a search in a closed group": f"(grep '{LAND}' docs); cat gen.py | (python3 -)",
    "a built script path before a commit": f"python3 \"$(git rev-parse --show-toplevel)/x.py\" && git commit -m 'on {LAND}'",
    "a found script before a search": f"python3 $(ls a.py); git log --grep '{LAND}'",
    "an empty word before a search": f"'' ; echo '{LAND}'",
    "an empty word at the end of a group": f"(grep '{LAND}' log) ; \"\" & ''",
    "a list as a word of shell text": 'bash -c "echo $(gh pr list --search merge)"',
    "a list as a word of shell text with grouped options": 'bash -euo pipefail -c "echo $(gh pr list --search merge)"',
    "a count of a found file": f"grep -rl '{LAND}' docs | while read -r f; do eval \"n=\\$(wc -l < $f)\"; done",
    "a kept setting before a search": f"{{ eval \"$X\"; grep x; }} <<'E'\nuse {LAND}\nE\n",
    "a case list": f"case x in a) grep '{LAND}' log;; b) echo 1 | python3 -;; esac",
}


def gitlab(command: str) -> str:
    return (
        command.replace(LAND, "glab mr merge 5 --yes")
        .replace("gh pr", "glab mr")
        .replace("gh issue", "glab issue")
        .replace("echo pr merge", "echo mr merge")
        .replace("xargs gh", "xargs glab")
        .replace("xargs glab pr", "xargs glab mr")
    )


@pytest.mark.parametrize("command", GIVEN.values(), ids=GIVEN)
def test_text_that_reaches_a_program_is_judged_with_it(command: str) -> None:
    assert "must be exactly one" in str(merge_problem(command, "."))
    assert "must be exactly one" in str(glab_merge_problem(gitlab(command), "."))


@pytest.mark.parametrize("command", KEPT.values(), ids=KEPT)
def test_text_that_was_judged_before_is_still_judged(command: str) -> None:
    assert merge_problem(command, ".") and glab_merge_problem(gitlab(command), ".")


@pytest.mark.parametrize(
    ("command", "found"),
    [
        ("bash <<'E' | tail\nTEXT\nE\n", True),
        ("bash -s x <<'E'; ls\nTEXT\nE\n", True),
        ("cat <<'E' | bash\nTEXT\nE\n", True),
        ("bash -eo pipefail <<'E' | tail\nTEXT\nE\n", True),
        ("{ bash; } <<'E'\nTEXT\nE\n", True),
        ("bash <<'E' | tail\nout=\"$(TEXT 2>&1)\"\nE\n", True),
        ("bash <<E | tail\necho \\`TEXT\\`\nE\n", True),
        ("echo `TEXT`", True),
        ("`TEXT`", True),
        ("x=`TEXT`", True),
        ('echo "`TEXT`"', True),
        ('echo "$(TEXT)"', True),
        ('out="$(TEXT 2>&1)"', True),
        ('echo "$(cd x && TEXT)"', True),
        ('echo "${x:-$(TEXT)}"', True),
        ("cat <<E\n`TEXT`\nE\n", True),
        ("cat <<E\n$(TEXT)\nE\n", True),
        ("echo '`TEXT`'", False),
        ("echo '$(TEXT)'", False),
        ('echo "\\`TEXT\\`"', False),
        ('echo "$(date) TEXT"', False),
        ("cat <<'E'\n`TEXT`\nE\n", False),
        ("bash <<'E' | tail\necho '$(TEXT)'\nE\n", False),
        ("cat > n.md <<'E' && ls\nTEXT\nE\n", False),
        ("'' ; cat > n.md <<'E' && ls\nTEXT\nE\n", False),
        ("bash x.sh <<'E' | tail\nTEXT\nE\n", False),
    ],
)
@pytest.mark.parametrize("skip", ["git push --no-verify", "git commit -n -m x"])
def test_a_skipped_hook_in_the_script_text_of_a_shell_is_found(
    command: str, found: bool, skip: str
) -> None:
    text = command.replace("TEXT", skip)
    assert bool(hook_skip_problem(text, ".")) is found
    call = {"tool_name": "Bash", "tool_input": {"command": text}, "cwd": "."}
    assert ("Hook skip refused" in str(decision(call))) is found


@pytest.mark.parametrize("word", ["''", '""', "'' ''"])
def test_an_empty_word_hides_no_skipped_hook(word: str) -> None:
    text = f"cat > n.md <<'E'\nx\nE\n{word} ; git push --no-verify"
    assert "--no-verify" in str(hook_skip_problem(text, "."))


def nested(levels: int, text: str) -> str:
    for level in range(levels):
        text = f"bash <<'E{level}' | tail\n{text}\nE{level}\n"
    return text


def test_nested_script_texts_are_each_read_one_time() -> None:
    start = time.monotonic()
    assert hook_skip_problem(nested(20, "git status; echo no-verify"), ".") is None
    assert hook_skip_problem(nested(20, "git push --no-verify"), ".")
    assert time.monotonic() - start < 2


def test_script_texts_below_the_depth_limit_are_refused_only_with_skip_words() -> None:
    assert "cannot be read" in str(
        hook_skip_problem(nested(40, "git push --no-verify"), ".")
    )
    assert hook_skip_problem(nested(40, "git status"), ".") is None


def test_many_empty_lines_before_an_eval_are_read_in_time() -> None:
    leading = import_module("given_text").LEADING_VARIABLE
    started = time.process_time()
    assert leading.findall("\n" * 40_000 + ":;\n $c") == ["c"]
    assert time.process_time() - started < 1


def test_the_time_of_a_long_pipeline_grows_with_its_length() -> None:
    start = time.monotonic()
    assert not import_module("given_text").given_script(
        f"echo '{LAND}'" + " | cat" * 12000,
        "gh",
        VALUE_FLAGS_GH,
        words_of,
        API_WORDS,
    )
    assert time.monotonic() - start < 5


def test_lists_inside_each_other_around_a_long_text_are_answered_in_time() -> None:
    lists = "$(echo " * 250 + "x" * 60_000 + ")" * 250
    start = time.monotonic()
    assert merge_problem(f"grep '{LAND}' log; echo {lists}", ".")
    assert time.monotonic() - start < 2


@pytest.mark.parametrize("error", [IndexError, KeyError, TypeError, RecursionError])
def test_an_error_of_the_reading_refuses_only_landing_code_or_a_skipped_hook(
    monkeypatch: pytest.MonkeyPatch, error: type[Exception]
) -> None:
    def fail(_text: str) -> None:
        raise error

    monkeypatch.setattr(import_module("given_text"), "_Pipes", fail)
    search = f"grep '{LAND}' log"
    assert "must be exactly one" in str(merge_problem(search, "."))
    assert "must be exactly one" in str(glab_merge_problem(gitlab(search), "."))
    assert merge_problem("gh pr list | head", ".") is None
    text = "cat > n.md <<'E'\nTEXT\nE\n"
    skip = "git push --no-verify"
    assert "cannot be read" in str(hook_skip_problem(text.replace("TEXT", skip), "."))
    assert hook_skip_problem(text.replace("TEXT", "git status"), ".") is None
    assert "skips the pre-push hook" in str(hook_skip_problem(f"{text}{skip}", "."))


@pytest.mark.parametrize("command", FINE.values(), ids=FINE)
def test_text_that_no_program_runs_passes(command: str) -> None:
    assert merge_problem(command, ".") is None
    assert glab_merge_problem(gitlab(command), ".") is None
