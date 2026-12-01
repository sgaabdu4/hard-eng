"""Word overlap between sample requests and skill descriptions approximates, but does not prove, how a model picks a skill."""

import math
import re
from collections import Counter
from pathlib import Path

import yaml
from conftest import SOURCE, skill_folders

WORD = re.compile(r"[a-z0-9]+")
STOPWORDS = frozenset(
    WORD.findall(
        "a an and are as at be by can do does for from has have how i in into is it its me my of on or our so than that the their them then there these this to up use used using we what when where which while with without you your not no also before after through across skip"
    )
)
MAX_SIMILARITY = 0.4

ROUTES = [
    ("Plan the change before we write any code for the new export feature", "he-plan"),
    (
        "Write a plan for the login rework and settle the open product decisions",
        "he-plan",
    ),
    ("Draft a compact plan for renaming the settings option", "he-plan"),
    ("The plan is approved, implement it and run the integrated checks", "he-build"),
    ("Continue building from the ready plan and fix what the checks find", "he-build"),
    ("Fix this bug and verify it with the checks until the build is ready", "he-build"),
    (
        "Open a pull request for this task branch and merge it once it is green",
        "he-ship",
    ),
    ("Ship this: create the PR, check the remote result and clean up", "he-ship"),
    ("Release and deploy the verified build through a pull request", "he-ship"),
    (
        "The same failure keeps recurring, so record a lasting decision as an ADR",
        "he-learn",
    ),
    (
        "Capture this accepted decision durably so the repeated failures stop",
        "he-learn",
    ),
    ("Review the latest commit for defects", "code-review"),
    (
        "Review this PR and challenge whether the changes match the intended behavior",
        "code-review",
    ),
    (
        "Check the working tree changes for concrete defects before I merge",
        "code-review",
    ),
    ("Review this diff before I merge it", "code-review"),
    ("Prove the checkout journey works end to end in the browser", "e2e"),
    (
        "Run end-to-end verification of the signup flow across the mobile app and API",
        "e2e",
    ),
    ("Give me visual proof of the runtime UI using the existing test tools", "e2e"),
    (
        "Research which library to use and verify the current facts before recommending one",
        "research",
    ),
    (
        "Investigate the codebase and compare the two approaches before we decide",
        "research",
    ),
    (
        "Research why this failure happens and check the external documentation",
        "research",
    ),
    ("Look online and check whether the hosted functions can run R", "research"),
    (
        "Store each team's AI API key on the server; the app holds personal data",
        "security-review",
    ),
    (
        "Do a security review of the new upload endpoint for injection and authorization risks",
        "security-review",
    ),
    (
        "Review this change touching a trust boundary for secret and data exposure",
        "security-review",
    ),
    ("Check the LLM tool configuration for security risks", "security-review"),
    (
        "Design the module ownership and public interface for the billing domain",
        "codebase-design",
    ),
    (
        "Where should the UI tokens and components live, and who owns them?",
        "codebase-design",
    ),
    (
        "Model the bounded contexts and invariants of the ordering domain",
        "codebase-design",
    ),
    (
        "Write a new skill package with a SKILL.md for our release process",
        "writing-great-skills",
    ),
    (
        "Review and revise this agent skill so it triggers properly",
        "writing-great-skills",
    ),
    (
        "Revise the skill description and SKILL.md of an existing agent skill",
        "writing-great-skills",
    ),
    (
        "Our AGENTS.md is bloated; review the project rule file and revise it",
        "writing-great-skills",
    ),
    (
        "Migrate the Appwrite production database and wire the MCP server",
        "appwrite-backend",
    ),
    (
        "Self-host Appwrite and write SDK code for the account erasure flow",
        "appwrite-backend",
    ),
    (
        "Optimize Supabase Postgres RLS policies and indexes with pgTAP tests",
        "supabase-backend",
    ),
    (
        "Write a Deno Edge Function webhook and wire Supabase MCP with SOPS deploy",
        "supabase-backend",
    ),
    (
        "Add a Riverpod provider to the Flutter app architecture",
        "building-flutter-apps",
    ),
    (
        "Build the Windows installer and update pipeline for the Flutter desktop app",
        "building-flutter-apps",
    ),
    (
        "Make a PDF report for the client that shows what we changed, with before and after pictures",
        "client-report",
    ),
    (
        "Send the client a PDF of the changes and the questions they must answer",
        "client-report",
    ),
    (
        "Create a standalone HTML explainer with interactive SVG diagrams for our architecture",
        "visual-artifact",
    ),
    (
        "Make a general printable PDF infographic explaining how the pipeline works",
        "visual-artifact",
    ),
    (
        "Run the Trello coordinator now: answer every card comment and move cards with proof",
        "trello-coordinator",
    ),
    (
        "Check the Trello board and report which card comments still need a person",
        "trello-coordinator",
    ),
    (
        "Configure .gitlab-ci.yml pipeline jobs and glab authentication for our self-hosted subgroup",
        "gitlab",
    ),
    (
        "Fix GitLab merge request shipping checks and gitlab CI job budgets",
        "gitlab",
    ),
]


def descriptions(root: Path) -> dict[str, str]:
    """Descriptions of the skills a model may invoke on its own."""
    found: dict[str, str] = {}
    for skill in skill_folders(root):
        head = (skill / "SKILL.md").read_text().split("---\n")[1]
        fields: dict[str, object] = yaml.safe_load(head)
        if not fields.get("disable-model-invocation"):
            found[skill.name] = str(fields["description"])
    return found


def stem(word: str) -> str:
    return re.sub(r"(ing|ed|es|s)$", "", word) if len(word) > 4 else word


def words(text: str) -> list[str]:
    return [stem(w) for w in WORD.findall(text.lower()) if w not in STOPWORDS]


class Index:
    def __init__(self, texts: dict[str, str]) -> None:
        self.counts = {name: Counter(words(text)) for name, text in texts.items()}
        frequency = Counter(w for count in self.counts.values() for w in count)
        total = len(texts)
        self.idf = {
            w: math.log((1 + total) / (1 + n)) + 1 for w, n in frequency.items()
        }
        self.vectors = {name: self.weigh(count) for name, count in self.counts.items()}

    def weigh(self, count: Counter[str]) -> dict[str, float]:
        return {w: n * self.idf[w] for w, n in count.items() if w in self.idf}

    def scores(self, request: str) -> dict[str, float]:
        query = self.weigh(Counter(words(request)))
        return {name: cosine(query, vector) for name, vector in self.vectors.items()}


def cosine(left: dict[str, float], right: dict[str, float]) -> float:
    dot = sum(v * right.get(w, 0.0) for w, v in left.items())
    norm = math.sqrt(sum(v * v for v in left.values())) * math.sqrt(
        sum(v * v for v in right.values())
    )
    return dot / norm if norm else 0.0


def ranked(index: Index, request: str) -> list[str]:
    scores = index.scores(request)
    return sorted(scores, key=lambda name: (-scores[name], name))


def similar_pairs(index: Index) -> list[tuple[float, str, str]]:
    names = sorted(index.vectors)
    return sorted(
        (cosine(index.vectors[a], index.vectors[b]), a, b)
        for i, a in enumerate(names)
        for b in names[i + 1 :]
    )[::-1]


def routing_failures(index: Index, routes: list[tuple[str, str]] = ROUTES) -> list[str]:
    return [
        f"{request!r}: expected {skill}, ranked {ranked(index, request)[0]} first"
        for request, skill in routes
        if ranked(index, request)[0] != skill
    ]


def similarity_failures(index: Index) -> list[str]:
    return [
        f"{a} and {b} are {score:.2f} alike (limit {MAX_SIMILARITY})"
        for score, a, b in similar_pairs(index)
        if score > MAX_SIMILARITY
    ]


def test_every_request_picks_its_own_skill() -> None:
    assert routing_failures(Index(descriptions(SOURCE))) == []


def test_no_two_descriptions_are_too_alike() -> None:
    assert similarity_failures(Index(descriptions(SOURCE))) == []


def test_each_model_invocable_skill_has_several_sample_requests() -> None:
    owners = Counter(skill for _, skill in ROUTES)
    known = set(descriptions(SOURCE))
    assert set(owners) <= known
    assert [skill for skill in sorted(known - {"he"}) if owners[skill] < 2] == []


def test_misrouting_and_overlapping_descriptions_are_caught() -> None:
    texts = {
        "he-plan": "Plan a change before implementation.",
        "he-build": "Implement a ready plan.",
        "he-ship": "Deliver a verified build through a pull request.",
        "he-copy": "Deliver a verified build through a pull request.",
    }
    index = Index(texts)

    routes = [
        ("Plan a change before implementation", "he-plan"),
        ("Implement a ready plan", "he-ship"),
    ]
    assert routing_failures(index, routes) == [
        "'Implement a ready plan': expected he-ship, ranked he-build first"
    ]
    assert similarity_failures(index) == [
        "he-copy and he-ship are 1.00 alike (limit 0.4)"
    ]


def test_visual_artifact_boundary_against_client_report_and_he_plan() -> None:
    index = Index(descriptions(SOURCE))
    assert (
        ranked(
            index,
            "Make a PDF report for the client showing what we changed since last week",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Design a printable PDF showing what's new in the app for our client",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Build a PDF brief on the app updates for our client",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Create a PDF release document with screenshots of the new app features for our client",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Produce a standalone PDF file with screenshots of the new release for our client",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Create a visual PDF status report for our customer with screenshots of the new release",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Create a one-page PDF with screenshots of the new release for the customer",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Make a standalone PDF with screenshots of the new release for the customer",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Build a PDF showing what shipped, with screenshots, for the customer",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Craft a PDF with screenshots of what shipped for the customer",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Create a PDF showing how our checkout flow works",
        )[0]
        == "visual-artifact"
    )
    assert (
        ranked(
            index,
            "Build a PDF showing how the onboarding flow works",
        )[0]
        == "visual-artifact"
    )
    assert (
        ranked(
            index,
            "Give me a PDF explainer of the signup flow with screenshots for our customers",
        )[0]
        == "visual-artifact"
    )
    assert (
        ranked(
            index,
            "Give me visual proof with screenshots of what changed in the browser",
        )[0]
        == "e2e"
    )
    assert (
        ranked(
            index,
            "Verify the signup flow in the browser and take screenshots",
        )[0]
        == "e2e"
    )
    assert (
        ranked(
            index,
            "Create a PDF for our customer with screenshots of what shipped in the checkout flow",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Draw the architecture of our backend",
        )[0]
        == "visual-artifact"
    )
    assert (
        ranked(
            index,
            "Draw a flowchart of our onboarding process",
        )[0]
        == "visual-artifact"
    )
    assert (
        ranked(
            index,
            "Create a printable PDF guide to using our app offline",
        )[0]
        == "visual-artifact"
    )
    assert (
        ranked(
            index,
            "Verify the signup walkthrough in the browser and take screenshots",
        )[0]
        == "e2e"
    )
    assert (
        ranked(
            index,
            "Show the customer what shipped this week in a PDF walkthrough with screenshots",
        )[0]
        == "client-report"
    )
    assert (
        ranked(
            index,
            "Design the architecture and public API for our billing system",
        )[0]
        == "codebase-design"
    )
    assert (
        ranked(
            index,
            "Create a standalone PDF file explaining our deployment pipeline",
        )[0]
        == "visual-artifact"
    )
    assert (
        ranked(
            index,
            "Create a PDF explainer for our deployment pipeline",
        )[0]
        == "visual-artifact"
    )
    assert (
        ranked(
            index,
            "Make a one-page PDF explainer about how database backups work",
        )[0]
        == "visual-artifact"
    )
    assert (
        ranked(
            index,
            "Create an architecture map of our backend services",
        )[0]
        == "visual-artifact"
    )
    assert (
        ranked(index, "Plan the UI screen changes before writing production code")[0]
        == "he-plan"
    )
    assert (
        ranked(
            index,
            "Build an interactive HTML explainer page with custom SVG diagrams",
        )[0]
        == "visual-artifact"
    )
