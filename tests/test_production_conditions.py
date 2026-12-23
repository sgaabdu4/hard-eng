"""Production deploy findings for alternative spellings of the same CI structure."""

import json
import sys
from collections.abc import Callable
from itertools import product
from pathlib import Path

import pytest
from release_deploys import release_hits
from release_fixture import WORKFLOW, on_default, released_root
from test_release_deploys import PIPELINE, deploy, gates

released = pytest.fixture(released_root)
MAIN_REF = "github.ref == 'refs/heads/main'"
DEV_REF = "github.ref == 'refs/heads/develop'"
REQUEST = "github.event_name == 'pull_request'"
DEFAULT = "github.ref_name == github.event.repository.default_branch"
DEV_PUSH = "a push to `develop`"
PULL = "a pull request"
GITLAB = ".gitlab-ci.yml"


@pytest.mark.parametrize(
    ("name", "text", "way"),
    [
        (
            WORKFLOW,
            deploy(
                "  push:\n",
                "github.ref_name\n      == github.event.repository.default_branch",
            ),
            DEV_PUSH,
        ),
        (
            WORKFLOW,
            deploy(
                "  push:\n    branches: [main]\n  pull_request:\n",
                f"{REQUEST}\n      || {MAIN_REF}",
            ),
            PULL,
        ),
        (
            GITLAB,
            (
                "ship:\n  environment: production\n  rules:\n"
                '    - if: "$CI_COMMIT_BRANCH == \\"develop\\"\n'
                '        && $CI_PIPELINE_SOURCE == \\"push\\""\n'
            ),
            DEV_PUSH,
        ),
        (
            GITLAB,
            (
                "ship:\n  environment: production\n  rules:\n"
                '    - if: |\n        $CI_COMMIT_BRANCH\n        == "develop"\n'
            ),
            DEV_PUSH,
        ),
    ],
    ids=["continued-default", "request-first", "quoted-gitlab", "literal-gitlab"],
)
def test_production_deploy_forms(
    released: Path, monkeypatch: pytest.MonkeyPatch, name: str, text: str, way: str
) -> None:
    on_default(monkeypatch, "develop")
    assert_deploy(released, (name, text), way)


def assert_deploy(released: Path, case: tuple[str, str], way: str) -> None:
    name, text = case
    assert release_hits(released, {name: text}) == [
        f"{name}: job `ship` deploys to production on {way}; only a push to `main` may start it"
    ]


def test_keep_job_order_when_environment_lists_branches_in_reverse(
    released: Path,
) -> None:
    topic = "github.ref == 'refs/heads/topic'"
    text = deploy(
        "  push:\n",
        f"{DEV_REF} && {topic}",
        f"${{{{ {topic} && {DEV_REF} && 'production' }}}}",
    )
    assert release_hits(released, {WORKFLOW: text}) == [
        f"{WORKFLOW}: job `ship` deploys to production on a push to `{branch}`; only a push to `main` may start it"
        for branch in ("develop", "topic")
    ]


TRIGGERS = {
    "block": (
        "on:\n  push:\n    branches: [main, develop]\n  pull_request:",
        {"main", "develop", "request"},
    ),
    "inline": (
        "on: {push: {branches: [main, develop]}, pull_request: {}}",
        {"main", "develop", "request"},
    ),
    "list": ("on: [push, pull_request]", {"main", "develop", "request"}),
    "word": ("on: push", {"main", "develop"}),
}
ARMS = {
    "release": (MAIN_REF, {"main"}),
    "develop": (f"{MAIN_REF} || {DEV_REF}", {"main", "develop"}),
    "request": (f"{MAIN_REF} || {REQUEST}", {"main", "request"}),
    "default": (DEFAULT, {"develop"}),
}
STYLES = ("one", "folded", "literal", "plain", "quoted")


def production_case(trigger: str, style: str, arms: str) -> tuple[str, bool]:
    on, events = TRIGGERS[trigger]
    condition, admitted = ARMS[arms]
    split = " || " if " || " in condition else " == "
    lines = condition.replace(split, "\n      " + split.lstrip(), 1)
    value = {
        "one": condition,
        "folded": ">\n      " + lines,
        "literal": "|\n      " + lines,
        "plain": lines,
        "quoted": f'"{condition}"',
    }[style]
    return deploy("", value).replace("on:", on, 1), bool((events & admitted) - {"main"})


@pytest.mark.parametrize(
    ("trigger", "style", "arms"), list(product(TRIGGERS, STYLES, ARMS))
)
def test_production_reader_table(
    released: Path,
    monkeypatch: pytest.MonkeyPatch,
    trigger: str,
    style: str,
    arms: str,
) -> None:
    on_default(monkeypatch, "develop")
    text, unsafe = production_case(trigger, style, arms)
    loaded = release_hits(released, {WORKFLOW: text})
    monkeypatch.setitem(sys.modules, "yaml", None)
    indent = release_hits(released, {WORKFLOW: text})
    assert bool(loaded) is unsafe
    assert not indent or loaded
    assert bool(indent) is (unsafe and trigger != "inline" and style != "plain")


@pytest.mark.parametrize(
    "condition",
    [
        f"({MAIN_REF} && (github.event_name == 'push' || {REQUEST})) || {MAIN_REF}",
        f"contains('a || b', 'b') && {MAIN_REF} || {MAIN_REF}",
        f"${{{{ ({MAIN_REF}) || ({MAIN_REF} && success()) }}}}",
    ],
)
def test_production_arm_boundaries(released: Path, condition: str) -> None:
    assert (
        release_hits(
            released, {WORKFLOW: deploy("  push:\n  pull_request:\n", condition)}
        )
        == []
    )


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (
            WORKFLOW,
            deploy("  push:\n  pull_request:\n")
            + "  preview:\n    environment: staging\n",
        ),
        (
            GITLAB,
            "ship:\n  environment: production\npreview:\n  environment: staging\n  only: [merge_requests]\n",
        ),
    ],
)
def test_deploy_rules_share_one_load_per_file(
    released: Path, monkeypatch: pytest.MonkeyPatch, name: str, text: str
) -> None:
    from yaml.composer import Composer

    original = Composer.get_single_node
    loads = 0

    def count(composer: Composer) -> object:
        nonlocal loads
        loads += 1
        return original(composer)

    monkeypatch.setattr(Composer, "get_single_node", count)
    hits = release_hits(released, {name: text}, gates("develop"))
    assert any("job `ship` deploys to production" in hit for hit in hits)
    assert any("job `preview` deploys to staging" in hit for hit in hits)
    assert loads == 1


ANY = "a push to any branch"
GLOB = "a push to `release/**`"
ON_DEV = "push: {branches: [develop]}"
ON_PR = "push: {branches: [main]}, pull_request: {}"
LAB_MAIN = '$CI_COMMIT_BRANCH == "main"'
LAB_DEV = '$CI_COMMIT_BRANCH == "develop"'
LAB_PUSH = '$CI_PIPELINE_SOURCE == "push"'
LAB_EITHER = f"{LAB_MAIN} || {LAB_PUSH}"
SKIPPED = "always() && needs['build'].result == 'skipped'"
DISPATCH = "github.event_name == 'workflow_dispatch'"
FORMS = ("block", "folded", "inline", "parentheses")
type Case = tuple[str, str]


def condition(text: str, form: str, indent: str) -> str:
    if form == "parentheses":
        return f"({text})"
    if form == "folded":
        split = " || " if " || " in text else " && " if " && " in text else " == "
        return (
            ">\n" + indent + text.replace(split, "\n" + indent + split.strip() + " ", 1)
        )
    return text


def workflow(
    form: str,
    guard: str,
    triggers: str = ON_DEV,
    build: str = "",
    key: str = "build",
    environment: str = "production",
    broken: str = "",
) -> Case:
    on = "on: {" + triggers + "}"
    if form != "inline":
        on = (
            "on:\n  "
            + triggers.replace(", pull_request:", "\n  pull_request:")
            .replace(", workflow_dispatch:", "\n  workflow_dispatch:")
            .replace(", types:", "\n    types:")
            .replace(": {", ":\n    ")
            .replace("}", "")
            .rstrip()
        )
    needed = (
        f"  {key}:\n    if: {build}\n  ship:\n    needs: {key}" if build else "  ship:"
    )
    gate = condition(guard, form, "      ")
    return (
        WORKFLOW,
        f"{on}\njobs:\n{needed}\n    if: {gate}\n    environment: {environment}\n{broken}",
    )


def pipeline(
    form: str, guard: str, first: str = "", workflow_rule: str = "", only: str = ""
) -> Case:
    def rules(text: str, stop: str) -> str:
        if form == "inline":
            skip = "{if: " + json.dumps(stop) + ", when: never}, " if stop else ""
            return "  rules: [" + skip + "{if: " + json.dumps(text) + "}]\n"
        skip = f"    - if: {stop}\n      when: never\n" if stop else ""
        return (
            "  rules:\n"
            + skip
            + "    - if: "
            + condition(text, form, "        ")
            + "\n"
        )

    before = "workflow:\n" + rules(workflow_rule, "") if workflow_rule else ""
    job = f"  only: [{only}]\n" if only else rules(guard, first)
    return GITLAB, before + "ship:\n  environment: production\n" + job


def review_cases(form: str) -> dict[str, Case]:
    bad = "broken: [\n"
    enabled = "vars.ENABLED == 'true'"
    main_or_request = f"{REQUEST} || {MAIN_REF}"
    return {
        "1.1 request": workflow(form, main_or_request, ON_PR),
        "1.1 pipeline": pipeline(form, LAB_EITHER),
        "1.2 workflow": pipeline(form, LAB_EITHER, workflow_rule=LAB_PUSH),
        "1.2 job": pipeline(form, LAB_PUSH),
        "1.3 conjunction": pipeline(
            form, f"{LAB_MAIN} || ({LAB_PUSH} && $CI_COMMIT_BRANCH)"
        ),
        "1.4 needed": workflow(
            form, f"{DEV_REF} || {DISPATCH}", "push: {}, workflow_dispatch: {}", enabled
        ),
        "1.4 manual": workflow(
            form, f"{MAIN_REF} || {DISPATCH}", "push: {}, workflow_dispatch: {}"
        ),
        "1.4 push": workflow(form, f"github.event_name == 'push' || {MAIN_REF}", ON_PR),
        "1.5 needed request": workflow(
            form, main_or_request, ON_PR, "github.ref != 'refs/heads/main'"
        ),
        "2.1 negative": workflow(
            form, "true", "push: {branches: ['release/**', '!release/*']}"
        ),
        "2.1 ignore": workflow(form, "true", "push: {branches-ignore: ['*']}"),
        "2.2 subscript": workflow(form, SKIPPED, build=MAIN_REF),
        "2.2 hyphen": workflow(
            form,
            SKIPPED.replace("['build']", ".build-job"),
            build=MAIN_REF,
            key="build-job",
        ),
        "2.2 subscript safe": workflow(
            form, f"{MAIN_REF} && needs['build'].result == 'success'", build="true"
        ),
        "2.2 hyphen safe": workflow(
            form,
            f"{MAIN_REF} && needs.build-job.result == 'success'",
            build="true",
            key="build-job",
        ),
        "2.2 schedule": pipeline(
            form,
            '$CI_PIPELINE_SOURCE == "schedule" && $CI_COMMIT_BRANCH =~ /^release-/',
        ),
        "2.3 success": workflow(
            form, "success() || needs.build.result == 'skipped'", build=MAIN_REF
        ),
        "2.3 always": workflow(
            form, "always() && needs.build.result == 'success'", build=MAIN_REF
        ),
        "2.4 closed": workflow(
            form,
            f"github.event.pull_request.merged && {MAIN_REF}",
            "pull_request: {branches: [main], types: [closed]}",
        ),
        "2.4 opened": workflow(
            form,
            "github.event.action == 'closed'",
            "pull_request: {branches: [main], types: [opened]}",
        ),
        "2.5 tag": workflow(form, "github.ref_type == 'tag'", "push: {}"),
        "2.6 case": workflow(
            form, "github.ref_name == 'release'", "push: {branches: [Release]}"
        ),
        "2.7 fallback": workflow(
            form, "github.ref_name == (vars.DEPLOY_BRANCH || 'develop')"
        ),
        "2.8 undefined": pipeline(form, LAB_DEV, '$CI_COMMIT_TAG == ""'),
        "2.8 null": pipeline(form, "$CI_COMMIT_TAG != null"),
        "2.9 anchored": pipeline(
            form, "", workflow_rule=LAB_DEV, only="'/^(main|develop)$/'"
        ),
        "2.10 inline env": workflow(
            form,
            "true",
            "push: {}",
            environment="{url: https://example.com/, name: production}",
            broken=bad,
        ),
        "2.10 block env": workflow(
            form,
            "true",
            "push: {}",
            environment="\n      url: https://example.com/\n      name: production",
            broken=bad,
        ),
        "2.11 staging": workflow(
            form,
            "true",
            "push: {}",
            broken="  preview:\n    environment: staging\n" + bad,
        ),
    }


def inline_review_cases() -> dict[str, Case]:
    cases: dict[str, Case] = {}
    for style, guard in {
        "single": f"{MAIN_REF} || {DISPATCH}",
        "grouped": f"({MAIN_REF} || {DISPATCH})",
        "continued": f"{MAIN_REF}\n      || {DISPATCH}",
    }.items():
        for route, needs in {
            "list": "  lint: {}\n  ship:\n    needs: [lint,\n      build]\n",
            "chain": "  publish:\n    needs: build\n  ship:\n    needs: publish\n",
        }.items():
            cases[f"needs-{route}-{style}"] = (
                WORKFLOW,
                (
                    "on: {push: {branches: [main, develop]}, workflow_dispatch: {}}\n"
                    f"jobs:\n  build:\n    if: {guard}\n{needs}    environment: production\n"
                ),
            )
    cases["environment"] = (
        WORKFLOW,
        (
            "on: {push: {branches: [main, develop]}}\njobs:\n  ship:\n"
            "    environment: ${{ github.ref != 'refs/heads/main' && 'staging' || 'production' }}\n"
        ),
    )
    for label, rule in {
        "alternative": "{if: '" + LAB_MAIN + " || $CI_COMMIT_TAG'}",
        "typed": "{if: '" + LAB_MAIN + "', allow_failure: false}",
    }.items():
        for form, prefix in {"flow": ".release: {", "block": ".release:\n  "}.items():
            suffix = "}" if form == "flow" else ""
            cases[f"template-{label}-{form}"] = (
                GITLAB,
                "workflow:\n  rules: [{if: '"
                + LAB_MAIN
                + "'}, {if: '"
                + LAB_DEV
                + "'}]\n"
                + f"{prefix}rules: [{rule}]{suffix}\nship:\n  extends: .release\n  environment: production\n",
            )
    return cases


INLINE_CASES = inline_review_cases()


@pytest.mark.parametrize("label", INLINE_CASES)
def test_inline_verdicts(released: Path, label: str) -> None:
    name, text = INLINE_CASES[label]
    assert release_hits(released, {name: text}) == []


ALTERNATIVES = [
    (
        WORKFLOW,
        deploy(
            "  push:\n    branches: [main, develop]\n",
            f"{MAIN_REF}\n      || {DEV_REF}",
        ),
    ),
    (
        GITLAB,
        (
            "ship:\n  environment: production\n  rules:\n"
            '    - if: $CI_COMMIT_BRANCH == "main"\n        || $CI_COMMIT_BRANCH == "develop"\n'
        ),
    ),
    (
        GITLAB,
        PIPELINE + "ship:\n  environment: production\n  rules:\n"
        '    - if: $CI_COMMIT_BRANCH == "main"\n        || $CI_PIPELINE_SOURCE == "push"\n',
    ),
    workflow("block", f"{MAIN_REF} || ({REQUEST} || {MAIN_REF})", ON_PR),
    pipeline("block", f'{LAB_MAIN} || ($CI_PIPELINE_SOURCE=="push")'),
    (
        GITLAB,
        PIPELINE + "ship:\n  environment: production\n  rules:\n"
        f'    - if: {LAB_MAIN} || ({LAB_PUSH} && $CI_COMMIT_BRANCH != "develop")\n',
    ),
    (
        WORKFLOW,
        (
            "on: [push, workflow_dispatch]\njobs:\n  build:\n"
            f"    if: github.event_name == 'push' || {MAIN_REF}\n"
            f"  ship:\n    needs: build\n    if: {DISPATCH}\n    environment: production\n"
        ),
    ),
    (
        WORKFLOW,
        deploy("", f"{MAIN_REF} || github.event_name=='workflow_dispatch'").replace(
            "on:", "on: [push, workflow_dispatch]", 1
        ),
    ),
]


@pytest.mark.parametrize(
    ("case", "way"),
    zip(
        ALTERNATIVES,
        [DEV_PUSH, DEV_PUSH, DEV_PUSH, PULL, "a push to any branch", None, None, None],
        strict=True,
    ),
    ids=[
        "folded",
        "gitlab-folded",
        "gitlab-push",
        "grouped",
        "compact-push",
        "excluded-develop",
        "manual-needs",
        "compact-manual",
    ],
)
def test_alternative_forms(released: Path, case: Case, way: str | None) -> None:
    if way:
        assert_deploy(released, case, way)
    else:
        name, text = case
        assert release_hits(released, {name: text}) == []


EXPECTED = {
    "1.1 request": PULL,
    "1.1 pipeline": "a push to any branch",
    "1.2 workflow": "a push to any branch",
    "1.2 job": "a push to any branch",
    "1.3 conjunction": "a push to any branch",
    "1.4 needed": DEV_PUSH,
    "1.5 needed request": PULL,
    "2.1 negative": GLOB,
    "2.1 ignore": ANY,
    "2.2 subscript": DEV_PUSH,
    "2.4 opened": PULL,
    "2.8 undefined": DEV_PUSH,
}


@pytest.mark.parametrize("form", FORMS)
def test_review_families(released: Path, form: str) -> None:
    for label, (name, text) in review_cases(form).items():
        if "broken: [" in text:
            continue
        way = EXPECTED.get(label)
        expected = (
            [
                f"{name}: job `ship` deploys to production on {way}; only a push to `main` may start it"
            ]
            if way
            else []
        )
        assert release_hits(released, {name: text}) == expected, (label, text)


@pytest.mark.parametrize("form", FORMS)
def test_unreadable_file(released: Path, form: str) -> None:
    for label, (name, text) in review_cases(form).items():
        if "broken: [" not in text:
            continue
        expected = (
            []
            if form == "inline"
            else [
                f"{name}: job `ship` deploys to production on {ANY}; only a push to `main` may start it"
            ]
        )
        if label == "2.11 staging":
            expected.append(
                f"{name}: the reader cannot load this file, so it cannot tell which jobs a request into `main` starts; make the file load as YAML"
            )
        assert release_hits(released, {name: text}, gates("develop")) == expected


@pytest.mark.parametrize("form", FORMS)
def test_inline_rules_and_folded_needs(released: Path, form: str) -> None:
    assert_deploy(released, pipeline(form, f"{LAB_MAIN} || {LAB_DEV}"), DEV_PUSH)
    needed = condition(f"{REQUEST} || {MAIN_REF}", form, "      ")
    assert_deploy(released, workflow(form, "true", ON_PR, needed), PULL)


TOPIC_REF = "github.ref == 'refs/heads/topic'"
GITHUB_ARMS = (
    MAIN_REF,
    DEV_REF,
    TOPIC_REF,
    REQUEST,
    DISPATCH,
    "github.event_name == 'push'",
    "github.ref != 'refs/heads/main'",
    "github.actor == 'release-bot'",
    "vars.ENABLED == 'true'",
    "success()",
    f"({DEV_REF} || {TOPIC_REF}) && success()",
)
GITLAB_ARMS = (
    LAB_MAIN,
    LAB_DEV,
    LAB_PUSH,
    '$CI_PIPELINE_SOURCE == "merge_request_event"',
    "$CI_COMMIT_TAG",
    "$CI_COMMIT_BRANCH != $CI_DEFAULT_BRANCH",
)
JOINED = ("{} || {}", "({}) || ({})", "{} || " + "({})", "{} ||{}")


def github_job(text: str) -> Case:
    triggers = "  push:\n    branches: [main, develop, topic]\n  pull_request:\n"
    return WORKFLOW, deploy(triggers, json.dumps(text))


def gitlab_job(text: str) -> Case:
    job = f"ship:\n  environment: production\n  rules:\n    - if: {json.dumps(text)}\n"
    return GITLAB, PIPELINE + job


@pytest.mark.parametrize(
    ("job", "arms"),
    [(github_job, GITHUB_ARMS), (gitlab_job, GITLAB_ARMS)],
    ids=["github", "gitlab"],
)
def test_a_condition_admits_what_each_arm_admits(
    released: Path, job: Callable[[str], Case], arms: tuple[str, ...]
) -> None:
    def found(text: str) -> set[str]:
        name, source = job(text)
        return set(release_hits(released, {name: source}))

    alone = {arm: found(arm) for arm in arms}
    assert set().union(*alone.values())
    for (left, right), joined in product(product(arms, arms), JOINED):
        text = joined.format(left, right)
        assert found(text) == alone[left] | alone[right], text
    first, second, third = arms[0], arms[1], arms[2]
    assert found(f"{first} || {second} || {third}") == alone[second] | alone[third]


def ways(released: Path, case: Case) -> list[str]:
    name, text = case
    return [
        hit.split("deploys to production on ")[1].split(";")[0]
        for hit in release_hits(released, {name: text})
    ]


SIX_FORMS = {
    "folded": (
        deploy(
            "  push:\n    branches: [main, develop]\n",
            f"{MAIN_REF}\n      || {DEV_REF}",
        ),
        DEV_PUSH,
    ),
    "inline": (
        deploy("", "").replace("on:", "on: {push: {branches: [develop]}}", 1),
        DEV_PUSH,
    ),
    "inline-request": (
        deploy("", "").replace("on:", "on: {" + ON_PR + "}", 1),
        PULL,
    ),
    "gitlab-folded": (
        (
            "ship:\n  environment: production\n  rules:\n"
            f"    - if: {LAB_MAIN}\n        || {LAB_DEV}\n"
        ),
        DEV_PUSH,
    ),
    "request-then-main": (
        deploy(
            "  push:\n    branches: [main]\n  pull_request:\n",
            f"{REQUEST}\n      || {MAIN_REF}",
        ),
        PULL,
    ),
    "gitlab-main-then-push": (
        PIPELINE + "ship:\n  environment: production\n  rules:\n"
        f"    - if: {LAB_MAIN}\n        || {LAB_PUSH}\n",
        DEV_PUSH,
    ),
    "default-branch-inline": (
        deploy("", f"'{DEFAULT}'").replace(
            "on:", "on: {push: {branches: [develop]}}", 1
        ),
        DEV_PUSH,
    ),
}


@pytest.mark.parametrize("label", SIX_FORMS)
def test_the_six_reported_forms_are_refused(
    released: Path, monkeypatch: pytest.MonkeyPatch, label: str
) -> None:
    on_default(monkeypatch, "develop")
    text, way = SIX_FORMS[label]
    name = GITLAB if label.startswith("gitlab") else WORKFLOW
    assert ways(released, (name, text)) == [way]


BOTH = "  push:\n    branches: [main, develop]\n"
REQUESTS = BOTH + "  pull_request:\n"


@pytest.mark.parametrize(
    ("triggers", "guard", "found"),
    [
        (BOTH + "  workflow_dispatch:\n", DISPATCH, []),
        (BOTH, f"{MAIN_REF} || 'schedule' == github.event_name", []),
        (BOTH, "github.event_name != 'push'", []),
        (BOTH, f"false || {MAIN_REF}", []),
        (BOTH, f"{DISPATCH} && github.actor == 'x'", []),
        (BOTH, f"({DISPATCH} || {REQUEST}) && success()", []),
        (REQUESTS, "github.event.pull_request.merged", [PULL]),
        (REQUESTS, f"{MAIN_REF} || github.event.pull_request.merged", [PULL]),
        (REQUESTS, f"{MAIN_REF} || github.event.head_commit", [DEV_PUSH]),
        (REQUESTS, "github.event.pull_request.merged == false", [DEV_PUSH, PULL]),
        (REQUESTS, f"{REQUEST} && github.actor == 'x'", [PULL]),
        (BOTH, f"{MAIN_REF} || !({DEV_REF})", []),
        (BOTH, f"{MAIN_REF} || !(success())", []),
        (BOTH, f"{MAIN_REF} || !(github.event_name == 'push')", []),
        (BOTH, f"{MAIN_REF} || !(false)", [DEV_PUSH]),
    ],
)
def test_an_event_test_keeps_a_way_out(
    released: Path, triggers: str, guard: str, found: list[str]
) -> None:
    assert ways(released, (WORKFLOW, deploy(triggers, json.dumps(guard)))) == found
