"""Rebuild guides.zip, the guides in design/ beside it and SOURCE.json from the pinned upstream commits. The same commits and the same zlib give the same bytes."""

import argparse
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import urllib.parse
import zipfile
from pathlib import Path
from typing import NoReturn

HERE = Path(__file__).resolve().parent
UPSTREAM = {
    "guides": (
        "https://github.com/GoogleChrome/modern-web-guidance",
        "skills/modern-web-guidance/guides",
    ),
    "descriptions": (
        "https://github.com/GoogleChrome/modern-web-guidance-src",
        "guides",
    ),
    "supabase": ("https://github.com/supabase/agent-skills", "skills"),
    "appwrite": ("https://github.com/appwrite/agent-skills", "skills"),
    "unslop": ("https://github.com/heydamir/unslop", "skills/unslop"),
}
# The licence of each source's content and code, the name of its file in the archive, and words
# that its LICENSE holds.
LICENCES = {
    "guides": ("CC-BY-4.0", "Apache-2.0", "web/LICENSE", b"Apache License"),
    "descriptions": ("CC-BY-4.0", "Apache-2.0", "web/LICENSE", b"Apache License"),
    "supabase": ("MIT", "MIT", "supabase/LICENSE", b"MIT License"),
    "appwrite": (
        "BSD-3-Clause",
        "BSD-3-Clause",
        "appwrite/LICENSE",
        b"Neither the name of",
    ),
    "unslop": (
        "CC-BY-4.0",
        "CC-BY-4.0",
        "unslop/LICENSE",
        b"Attribution 4.0 International",
    ),
}
# What the licence section of each web guide source's README says. Other words stop the update.
WEB_TERMS = """Unless otherwise noted:
* Software code in this project is licensed under the [Apache License 2.0](https://github.com/GoogleChrome/modern-web-guidance-src/blob/main/LICENSE).
* Documentation and guide content under `guides/` are licensed under [Creative Commons Attribution 4.0 International (CC-BY 4.0)](https://creativecommons.org/licenses/by/4.0/).

Portions of the documentation in this project are derived from [MDN Web Docs](https://developer.mozilla.org/) by Mozilla Contributors and [W3C](https://www.w3.org/), [WHATWG](https://whatwg.org), and [IETF](https://www.ietf.org) specifications."""
# The paths of each source whose change makes its pinned commit old.
WATCHED = {
    "guides": ["LICENSE", "README.md", "skills/modern-web-guidance/guides"],
    "descriptions": ["LICENSE", "README.md", ":(glob)guides/**/guide.md"],
    "supabase": [
        "LICENSE",
        "skills/supabase/SKILL.md",
        "skills/supabase-postgres-best-practices/SKILL.md",
        ":(glob)skills/supabase-postgres-best-practices/references/[!_]*.md",
    ],
    "appwrite": [
        "LICENSE",
        ":(glob)skills/appwrite-*/SKILL.md",
        ":(exclude,glob)skills/appwrite-review-*/**",
    ],
    "unslop": ["LICENSE", "README.md", "skills/unslop/SKILL.md"],
}
DROPPED = {"built-in-ai/prompt-api": "built-in-ai/language-model"}
LOOKUP = re.compile(
    r'`(?:npx -y|pnpx) modern-web-guidance@latest retrieve "([a-z0-9-]+)"`'
)
# A package address of a host that is known to serve packages by name and version.
PACKAGE = re.compile(
    r"(https://(?:unpkg\.com/|esm\.sh/(?:v\d+/|stable/)?|esm\.run/|cdn\.jsdelivr\.net/npm/))"
    r"(?!(?:gh|jsr|pr)/)((?:@[\w.-]+/)?[\w.-]+)(?:@([\w.-]+))?"
)
EXACT = re.compile(r"\d+\.\d+\.\d+(?:-[\w.-]+)?")
# An address that a script loads or a page shows: by `import`, `importScripts` or `src`.
LOADED = re.compile(
    r"""(?:\bimport\s*\(\s*["'`]|\b(?:import|from)\s*["']|\bimportScripts\s*\(\s*["'`]|\bsrc\s*=\s*["'`]?)"""
    r"""((?:https?:)?//[^"'`\s<>)]+)"""
)
# Names that are kept for examples, and hosts in today's examples that serve no package.
EXAMPLE_HOST = re.compile(
    r"(?:^|\.)(?:example\.(?:com|net|org)|example|test|invalid|localhost)$|^127\.0\.0\.1$"
)
NO_PACKAGE_HOSTS = ("img.youtube.com", "trusted-video.com", "www.youtube-nocookie.com")
UNPINNED = re.compile(
    r"\b(?:npx|pnpx|bunx|uvx)\s|\b(?:yarn|pnpm) dlx\b|\bbun x\b|\bnpm (?:exec|x) (?!--no )"
    r"|\b(?:npm|pnpm|yarn|bun) create |\bnpm init [@a-z]|\bdeno (?:run|install)\b[^\n]*\bnpm:"
    r"|\|\s*(?:sudo\s+)?(?:ba|z|da)?sh\b|(?:<\(|\$\()\s*(?:curl|wget)\b"
    r"|@latest\b|modern-web-guidance"
)
POSTGRES = "skills/supabase-postgres-best-practices"
# The upstream file that each guide of a maker comes from, and its name here. Other files are left out.
MAKERS = {
    "supabase": (
        "Supabase",
        [
            (r"skills/supabase/SKILL\.md", "supabase/supabase"),
            (POSTGRES + r"/SKILL\.md", "supabase/postgres-best-practices"),
            (
                POSTGRES + r"/references/(?!_|CHANGELOG)((?:(?!feedback)[^/])+)\.md",
                "supabase-postgres/{}",
            ),
        ],
    ),
    "appwrite": (
        "Appwrite",
        [(r"skills/appwrite-(?!review-)([^/]+)/SKILL\.md", "appwrite/{}")],
    ),
}
# Orders and pointers of the makers that are changed. A rule that matches no guide stops the update,
# because upstream then says it in words that nobody has looked at.
RULES = [
    (
        "supabase",
        r"run a test query to confirm",
        "run a test query on a local or test database to confirm",
    ),
    (
        "supabase",
        r"\*\*To make schema changes, use `execute_sql` \(MCP\) or `supabase db query` \(CLI\)\.\*\*",
        (
            "**To try schema changes, use `execute_sql` (MCP) or `supabase db query` (CLI) "
            "on a local or test database, never on a live one.**"
        ),
    ),
    (
        "supabase",
        r"for example `supabase db push`",
        "for example a push of the migrations",
    ),
    ("supabase", r"Load this skill BEFORE", "Read this guide BEFORE"),
    ("supabase", r"Also load it", "Also read it"),
    (
        "supabase",
        r"\n## Reference Guides\n\n- \*\*Skill Feedback\*\*.*\n  \*\*MUST read when\*\*.*\n",
        "",
    ),
    (
        "supabase",
        (
            r"Read individual rule files for detailed explanations and SQL examples:\n\n"
            r"```\n(?:references/[\w-]+\.md\n)+```"
        ),
        "Read a rule by its name, such as `hard-eng read supabase-postgres/query-missing-indexes`.",
    ),
    (
        "appwrite",
        r"create an Appwrite Zero project instead of asking the user to sign up[^.\n]*\.",
        (
            "ask the user before you make an Appwrite Zero project or any other one. "
            "The `appwrite` command is the Appwrite CLI at an exact version, `appwrite-cli@EXACT_VERSION`."
        ),
    ),
    (
        "appwrite",
        (
            r"If the CLI is not installed globally, replace `appwrite` with "
            r"`npx appwrite-cli@latest` in later commands too\."
        ),
        "If the CLI is not installed, ask the user before you add it, at an exact version.",
    ),
    (
        "appwrite",
        r" \(or `appwrite zero(?: extend)?`(?: if the CLI is installed)?\)",
        "",
    ),
    ("appwrite", r"npx appwrite-cli@latest ", "appwrite "),
    ("appwrite", r"npx expo install ", "npm exec --no -- expo install "),
    ("appwrite", r':\+"\)', ':EXACT_VERSION")'),
    ("appwrite", r'branch: "main"\)', 'exact: "EXACT_VERSION")'),
]
# What no guide of a maker may hold after the rules.
REFUSED = [
    UNPINNED,
    re.compile(
        r"(?i)\bfeedback\b|\bskills add\b|\b(?:install|load) (?:this|the) skill\b"
    ),
    re.compile(r"(?i)\binstead of asking\b|\bwithout asking\b"),
    re.compile(
        r"\bsupabase (?:db push|db reset --(?:linked|remote)|functions deploy|secrets set)\b"
    ),
    re.compile(r'branch:\s*"(?:main|master)"|:\+["\')]'),
    re.compile(r"\]\((?!https?://|#)|\breferences/"),
]
WINS = (
    "Where this guide of {} conflicts with a guide or rule of Hard Eng, Hard Eng wins."
)
MAKER_NOTICE = (
    "Changed by Hard Eng from the upstream file: commands start no unpinned tool, "
    "some orders ask first or stay on test data, and links to files that are not here are gone. "
    "Put an exact version where the text says EXACT_VERSION."
)
NOTICE = (
    "Changed by Hard Eng from the upstream file: tool lookups name `hard-eng read`, "
    "and package addresses name no moving version. "
    "Put an exact version where an address says EXACT_VERSION."
)
# The paragraph of the design skill of unslop that says who made it.
UNSLOP_CREDIT = "unslop was created by Damir Sokolovsky"
# The sha256 of the text taken from it. Other words stop the update until someone has read them.
UNSLOP_CUT_SHA256 = "af8a462e641c0f150b802a11f9b7399e9b1e1414f37e4399c32521068f44984a"
# The parts of the design skill of unslop that the guide holds, in its order: the paragraphs by
# their first words, then the sections by their headings.
UNSLOP_PARAGRAPHS = (
    "Vibecoded UI fails",
    "Removing slop is only half",
    "The difference between slop and craft",
)
UNSLOP_SECTIONS = ("## What good looks like", "## Direction", "## Do not")
UNSLOP_SECTION = {
    heading: re.compile(rf"^{re.escape(heading)}\n.*?(?=^## |\Z)", re.MULTILINE | re.DOTALL)
    for heading in UNSLOP_SECTIONS
}
UNSLOP_LAST = "- [ ] Template check"
BLANK_LINES = re.compile(r"\n{3,}")
UNSLOP_ABOUT = (
    "Before a project's first page or a redesign: "
    "five lines that give its design its own character (unslop)"
)
UNSLOP_OWN = (
    "- Write the five lines in DESIGN.md right under its opening YAML block, "
    "so each later page follows them without this guide. A new colour goes under `colors` "
    "and a new font under `fontFamily` in that block first.\n"
    "- A moment never pushes what the person came for below the first screen, "
    "and never outweighs the main action."
)
REPOSITORY_VARIABLES = (
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_DIR",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_WORK_TREE",
)


class Refused(Exception):
    pass


def refuse(reason):
    raise Refused(reason)


def git(work, *arguments, data=None):
    environment = {
        name: value
        for name, value in os.environ.items()
        if name not in REPOSITORY_VARIABLES
    }
    environment["GIT_TERMINAL_PROMPT"] = "0"
    # A source that lacks an object would start one fetch after another.
    environment["GIT_NO_LAZY_FETCH"] = "1"
    ran = subprocess.run(
        ["git", "-C", str(work), *arguments],
        input=data,
        capture_output=True,
        env=environment,
        check=False,
    )
    if ran.returncode:
        refuse(f"git {arguments[0]}: {ran.stderr.decode(errors='replace').strip()}")
    return ran.stdout


def fetch(repository, commit, paths, wanted):
    """The bytes of each wanted plain file of one commit, read as git stores them."""
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        refuse(f"not a full commit hash: {commit!r}")
    with tempfile.TemporaryDirectory() as work:
        git(work, "init", "-q")
        git(work, "fetch", "-q", "--depth=1", repository, commit)
        listed = git(work, "ls-tree", "-r", "-z", commit, "--", *paths)
        chosen = []
        for entry in filter(None, listed.split(b"\0")):
            meta, path = entry.split(b"\t", 1)
            mode, kind, blob = meta.split()
            name = path.decode()
            if not wanted(name):
                continue
            if kind != b"blob" or mode not in (b"100644", b"100755"):
                refuse(f"{name}: not a plain file")
            chosen.append((name, blob))
        stream = io.BytesIO(
            git(
                work,
                "cat-file",
                "--batch",
                data=b"".join(blob + b"\n" for _, blob in chosen),
            )
        )
        found = {}
        for name, _ in chosen:
            size = int(stream.readline().split()[2])
            found[name] = stream.read(size)
            stream.read(1)
        return found


def newest(repository):
    with tempfile.TemporaryDirectory() as work:
        listed = git(work, "ls-remote", repository, "HEAD").split()
    if not listed:
        refuse(f"{repository}: no HEAD")
    return listed[0].decode()


def front_value(name, text, key):
    """One value of a guide's front matter, on one line; a form of YAML not read here is refused."""
    front = re.match(r"---\n(.*?)\n---\n", text, re.DOTALL)
    lines = front[1].split("\n") if front else []
    at = [n for n, line in enumerate(lines) if line.startswith(f"{key}:")]
    if len(at) != 1:
        refuse(f"{name}: not one {key} in the front matter")
    value = lines[at[0]].removeprefix(f"{key}:").strip()
    more = []
    after = at[0] + 1
    while after < len(lines) and lines[after].startswith(" "):
        more.append(lines[after].strip())
        after += 1
    if after < len(lines) and not lines[after]:
        refuse(f"{name}: a blank line in or after the {key}")
    if value.startswith('"') and not more:
        try:
            value = json.loads(value)
        except json.JSONDecodeError:
            refuse(f"{name}: a quoted {key} that cannot be read")
    else:
        if value and more:
            refuse(f"{name}: a {key} that starts and goes on")
        value = value or " ".join(more)
        if value[:1] in "\"'>|&*!{[%@`#" or " #" in value or ": " in value:
            refuse(f"{name}: a form of {key} that is not read here")
    value = " ".join(value.split())
    if not value or "{{" in value or UNPINNED.search(value):
        refuse(f"{name}: an empty or unsafe {key}")
    return value


def pin(address):
    if address[3] and EXACT.fullmatch(address[3]):
        return address[0]
    return f"{address[1]}{address[2]}@EXACT_VERSION"


def refuse_moving_address(name, text):
    """Stop when a script loads an address that is not an example and names no exact version."""
    for loaded in LOADED.finditer(text):
        address = loaded[1]
        host = urllib.parse.urlsplit(address).hostname or ""
        if EXAMPLE_HOST.search(host) or host in NO_PACKAGE_HOSTS:
            continue
        package = PACKAGE.match(address)
        version = package and package[3]
        if not version or not (version == "EXACT_VERSION" or EXACT.fullmatch(version)):
            line = text.count("\n", 0, loaded.start()) + 1
            refuse(
                f"{name}: line {line} loads an address that names no exact version: {address!r}"
            )


def neutralise(name, text, names):
    """Point each tool lookup at the built-in guide and take the moving version off each package address."""

    aliases = {copy.split("/")[1]: kept for copy, kept in DROPPED.items()}

    def local(lookup):
        found = [other for other in names if other.split("/")[1] == lookup[1]]
        if not found and lookup[1] in aliases:
            found = [aliases[lookup[1]]]
        if len(found) != 1:
            refuse(f"{name}: no one guide has the name {lookup[1]!r}")
        return f"`hard-eng read {found[0]}`"

    changed = PACKAGE.sub(pin, LOOKUP.sub(local, text))
    left = UNPINNED.search(changed)
    if left:
        line = changed.count("\n", 0, left.start()) + 1
        refuse(f"{name}: line {line} still names an unpinned tool: {left[0]!r}")
    refuse_moving_address(name, changed)
    if changed == text:
        return text
    return f"{changed.rstrip()}\n\n{NOTICE}\n"


def maker_name(source, file):
    for pattern, name in MAKERS[source][1]:
        match = re.fullmatch(pattern, file)
        if match:
            return name.format(*match.groups())
    return None


def maker_guides(source, commit, repository):
    """The guides of one maker, their entries in the list and the maker's licence."""
    maker = MAKERS[source][0]
    found = fetch(
        repository,
        commit,
        ["LICENSE", UPSTREAM[source][1]],
        lambda file: file == "LICENSE" or maker_name(source, file) is not None,
    )
    licence_text = licence(source, repository, found)
    del found["LICENSE"]
    if not found:
        refuse(f"{repository}: no guide at this commit")
    rules = [(re.compile(old), new) for of, old, new in RULES if of == source]
    unused = {old.pattern for old, _ in rules}

    def changed_by_rules(name, text):
        for old, new in rules:
            text, count = old.subn(lambda _, new=new: new, text)
            if count:
                unused.discard(old.pattern)
        for sign in REFUSED:
            left = sign.search(text)
            if left:
                line = text.count("\n", 0, left.start()) + 1
                refuse(
                    f"{name}: line {line} has an order or pointer that no rule changes: {left[0]!r}"
                )
        refuse_moving_address(name, text)
        return text

    guides, abouts = {}, {}
    for file, content in sorted(found.items()):
        name = maker_name(source, file)
        text = content.decode()
        if name.startswith("supabase-postgres/"):
            tags = front_value(name, text, "tags")
            about = f"{front_value(name, text, 'title')} ({tags})"
        else:
            about = front_value(name, text, "description")
        abouts[name] = changed_by_rules(f"{name} (its line in the list)", about)
        body = re.sub(r"\A---\n.*?\n---\n\n*", "", text, flags=re.DOTALL)
        changed = changed_by_rules(name, body)
        note = f"\n\n{MAKER_NOTICE}" if changed != body else ""
        guides[name] = f"{WINS.format(maker)}\n\n{changed.rstrip()}{note}\n"
    if unused:
        refuse(
            f"{repository}: a rule matches nothing, so look at its new words: {sorted(unused)}"
        )
    return guides, abouts, licence_text


def unslop_guide(commit: str, repository: str) -> tuple[str, bytes]:
    """The direction guide, cut from the design skill of unslop, and its licence with a notice."""
    upstream, path = UPSTREAM["unslop"]
    skill = f"{path}/SKILL.md"
    found = fetch(repository, commit, ["LICENSE", skill], bool)
    licence_text = licence("unslop", repository, found)
    if skill not in found:
        refuse(f"unslop: {skill} is gone or renamed; read the new SKILL.md")
    body = re.sub(r"\A---\n.*?\n---\n", "", found[skill].decode(), flags=re.DOTALL)

    def gone(part: str) -> NoReturn:
        refuse(f"unslop: {part} is gone or renamed; read the new SKILL.md")

    paragraphs = [block.strip("\n") for block in re.split(r"\n{2,}", body)]

    def paragraph(start: str) -> str:
        return next((one for one in paragraphs if one.startswith(start)), None) or gone(
            f"the paragraph {start!r}"
        )

    paragraph(UNSLOP_CREDIT)
    parts = [paragraph(start) for start in UNSLOP_PARAGRAPHS]
    for heading in UNSLOP_SECTIONS:
        section = UNSLOP_SECTION[heading].search(body) or gone(f"the section {heading!r}")
        kept = "\n".join(
            line
            for line in section[0].split("\n")
            if "references/" not in line and "story video" not in line.lower()
        )
        kept = BLANK_LINES.sub("\n\n", kept).strip()
        if not kept.removeprefix(heading).strip():
            refuse(f"unslop: the section {heading!r} is empty; read the new SKILL.md")
        parts.append(kept)
    last = next((line for line in body.split("\n") if line.startswith(UNSLOP_LAST)), None) or gone(
        f"the line {UNSLOP_LAST!r}"
    )
    parts.append(f"## Last\n\n{last.replace('- [ ] ', '- ', 1)}")
    cut = "\n\n".join(parts)
    if hashlib.sha256(cut.encode()).hexdigest() != UNSLOP_CUT_SHA256:
        refuse("unslop: the parts taken changed; read them, then change UNSLOP_CUT_SHA256")
    first = (
        f"From unslop by Damir Sokolovsky (@heydamir), {upstream}, "
        f"CC BY 4.0 (`hard-eng read unslop/LICENSE`), commit {commit}. "
        "Shortened and changed by Hard Eng: only the parts below, and the last two lines are "
        "Hard Eng's. Where it conflicts with a guide or rule of Hard Eng, Hard Eng wins."
    )
    guide = f"{first}\n\n{cut}\n{UNSLOP_OWN}\n"
    for sign in REFUSED:
        left = sign.search(guide)
        if left:
            line = guide.count("\n", 0, left.start()) + 1
            refuse(
                f"unslop/direction: line {line} has an order or pointer that is not allowed: {left[0]!r}"
            )
    refuse_moving_address("unslop/direction", guide)
    notice = f"""Licence and maker of the design direction guide (`hard-eng read unslop/direction`).

unslop by Damir Sokolovsky: {upstream} ({path}), commit {commit}

Changed by Hard Eng: only parts of SKILL.md, shortened, two lines added; the licensor gives no
warranties: see section 5 of CC-BY 4.0.

The licence of the upstream file follows.

"""
    return guide, notice.encode() + licence_text


def index(abouts):
    listed = [{"name": name, "about": abouts[name]} for name in sorted(abouts)]
    return (
        json.dumps(listed, ensure_ascii=False, separators=(",", ":")) + "\n"
    ).encode()


def pack(members):
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as archive:
        for name in sorted(members):
            entry = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            entry.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(entry, members[name], compresslevel=9)
    return buffer.getvalue()


def licence(source, repository, found):
    text = found.get("LICENSE", b"")
    _, kind, _, words = LICENCES[source]
    if words not in text:
        refuse(f"{repository}: its LICENSE is not the {kind} licence")
    return text


def web_terms(repository, found):
    section = re.search(
        r"^## [^\n]*License[ \t]*\n(.*?)(?=^#{1,2} |\Z)",
        found.get("README.md", b"").decode(),
        re.MULTILINE | re.DOTALL,
    )
    if not section or section[1].strip() != WEB_TERMS:
        refuse(
            f"{repository}: its README states other licence terms; read them, then change WEB_TERMS"
        )


def web_licence(commits, code_licence):
    """Who made the web guides, the terms of their parts and where they come from."""
    sources = "".join(
        f"- {part}: {UPSTREAM[kind][0]} ({UPSTREAM[kind][1]}), commit {commits[kind]}\n"
        for kind, part in (
            ("guides", "Guide text"),
            ("descriptions", "One-line descriptions"),
        )
    )
    notice = f"""Licence and makers of the web guides (`hard-eng read web`).

Modern Web Guidance, stewarded by the Google Chrome, Microsoft Edge, Mozilla Firefox and MDN teams
with the web development community: https://developer.chrome.com/docs/modern-web-guidance

{sources}
Their README states at these commits:

{WEB_TERMS}

The licensor gives no warranties: see section 5 of CC-BY 4.0.
Changed by Hard Eng: tool lookups name `hard-eng read` and package addresses name no moving version.
Each changed guide says so at its end.

The Apache License 2.0 of the software code follows.

"""
    return notice.encode() + code_licence


def build(commits, sources):
    path = UPSTREAM["guides"][1]
    built = fetch(
        sources["guides"], commits["guides"], ["LICENSE", "README.md", path], bool
    )
    licence_text = licence("guides", sources["guides"], built)
    web_terms(sources["guides"], built)
    del built["LICENSE"], built["README.md"]
    guides = {}
    for file, content in built.items():
        match = re.fullmatch(re.escape(path) + r"/([a-z0-9-]+/[a-z0-9-]+)\.md", file)
        if not match:
            refuse(f"{file}: not <area>/<guide>.md")
        guides[match[1]] = content.decode()
    if not guides:
        refuse("no guide at this commit")
    for copy, kept in DROPPED.items():
        if copy in guides and guides.pop(copy) != guides.get(kept):
            refuse(f"{copy} is no longer a copy of {kept}; look at both")

    folder = UPSTREAM["descriptions"][1]
    front = {f"{folder}/{name}/guide.md": name for name in guides}
    written = fetch(
        sources["descriptions"],
        commits["descriptions"],
        ["LICENSE", "README.md", folder],
        lambda file: file in ("LICENSE", "README.md") or file in front,
    )
    licence("descriptions", sources["descriptions"], written)
    web_terms(sources["descriptions"], written)
    missing = sorted(name for file, name in front.items() if file not in written)
    if missing:
        refuse(f"no description upstream for: {', '.join(missing)}")

    abouts = {
        name: front_value(name, written[file].decode(), "description")
        for file, name in front.items()
    }
    members = {
        f"{name}.md": neutralise(name, text, sorted(guides)).encode()
        for name, text in sorted(guides.items())
    }
    members[LICENCES["guides"][2]] = web_licence(commits, licence_text)
    members["index.json"] = index(abouts)
    of_makers = {}
    for source in MAKERS:
        guides, listed, text = maker_guides(source, commits[source], sources[source])
        members.update({f"{name}.md": guide.encode() for name, guide in guides.items()})
        members[LICENCES[source][2]] = text
        of_makers.update(listed)
    members["makers.json"] = index(of_makers)
    return members


def beside(commits: dict[str, str], sources: dict[str, str]) -> dict[str, bytes]:
    """The guides kept beside the archive as plain text, so that a new one leaves it as it is."""
    direction, terms = unslop_guide(commits["unslop"], sources["unslop"])
    return {
        "makers.json": index({"unslop/direction": UNSLOP_ABOUT}),
        "unslop-direction.txt": direction.encode(),
        "unslop-LICENSE.txt": terms,
    }


def unseen(source, repository, pinned):
    """The oldest change after the pinned commit that touches the source's paths, with the time it
    reached the upstream branch, or nothing."""
    if not re.fullmatch(r"[0-9a-f]{40}", pinned):
        refuse(f"not a full commit hash: {pinned!r}")
    with tempfile.TemporaryDirectory() as work:
        git(work, "init", "-q", "--bare")
        git(work, "fetch", "-q", "--filter=blob:none", repository, "HEAD")
        said = git(
            work,
            "log",
            "--first-parent",
            "--format=%H %ct",
            f"{pinned}..FETCH_HEAD",
            "--",
            *WATCHED[source],
        ).splitlines()
    changes = [(line.split()[0].decode(), int(line.split()[1])) for line in said]
    return min(changes, key=lambda change: change[1], default=None)


def behind(days, sources, record):
    """Exit 1 when a source has a change on its paths that was not taken for `days` days or more."""
    now = time.time()
    late = []
    for source in UPSTREAM:
        try:
            pinned = json.loads(record.read_text())[source]["commit"]
        except (OSError, ValueError, KeyError) as error:
            refuse(f"{record}: no pinned commit of {source} ({error!r})")
        try:
            found = unseen(source, sources[source], pinned)
        except Refused as reason:
            refuse(f"{source}: {reason}")
        if found and now - found[1] >= days * 86400:
            day = time.strftime("%Y-%m-%d", time.gmtime(found[1]))
            late.append(
                f"{source}: behind, {UPSTREAM[source][0]} has changes since the commit {found[0][:12]} of {day}"
            )
    if not late:
        print(f"update.py: no source is behind by {days} days or more")
        return 0
    print("\n".join(late))
    print(
        "Move and rebuild all of them with: python3 -I text/library/update.py --newest"
    )
    return 1


def whole_days(text):
    days = int(text)
    if days < 0:
        raise ValueError(text)
    return days


def run(chosen, sources):
    commits = {}
    for kind in UPSTREAM:
        commit = chosen[kind]
        if not commit and chosen["newest"]:
            commit = newest(sources[kind])
        if not commit:
            commit = json.loads((HERE / "SOURCE.json").read_text())[kind]["commit"]
        commits[kind] = commit

    members = build(commits, sources)
    plain = beside(commits, sources)
    archive = pack(members)
    record = {
        **{
            kind: {
                "repository": repository,
                "path": path,
                "commit": commits[kind],
                "licence": {
                    "content": LICENCES[kind][0],
                    "code": LICENCES[kind][1],
                },
                "licence_file": LICENCES[kind][2],
            }
            for kind, (repository, path) in UPSTREAM.items()
        },
        "archive": {
            "file": "guides.zip",
            "sha256": hashlib.sha256(archive).hexdigest(),
        },
        "files": {name: hashlib.sha256(members[name]).hexdigest() for name in sorted(members)},
        "design": {name: hashlib.sha256(plain[name]).hexdigest() for name in sorted(plain)},
    }
    (chosen["out"] / "guides.zip").write_bytes(archive)
    (chosen["out"] / "design").mkdir(exist_ok=True)
    for name, text in plain.items():
        (chosen["out"] / "design" / name).write_bytes(text)
    (chosen["out"] / "SOURCE.json").write_text(json.dumps(record, indent=1) + "\n")
    guides = [name for name in members if name.endswith(".md")]
    print(f"{len(guides)} guides, {len(archive)} bytes in guides.zip")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for kind, (repository, _) in UPSTREAM.items():
        parser.add_argument(f"--{kind}", help=f"commit of {repository}")
        parser.add_argument(
            f"--{kind}-repo",
            default=repository,
            help="where to fetch that commit from; the record keeps the upstream address",
        )
    moves = parser.add_mutually_exclusive_group()
    moves.add_argument(
        "--newest",
        action="store_true",
        help="take the newest upstream commit where no commit is given",
    )
    moves.add_argument(
        "--behind",
        type=whole_days,
        metavar="DAYS",
        help="change nothing; exit 1 when a source has a change at least this old, 2 when that is not known",
    )
    parser.add_argument("--out", type=Path, default=HERE)
    chosen = vars(parser.parse_args())

    sources = {kind: chosen[f"{kind}_repo"] for kind in UPSTREAM}
    try:
        if chosen["behind"] is not None:
            sys.exit(behind(chosen["behind"], sources, chosen["out"] / "SOURCE.json"))
        run(chosen, sources)
    except (Refused, OSError, TypeError) as reason:
        print(f"update.py: {reason}", file=sys.stderr)
        sys.exit(1 if chosen["behind"] is None else 2)


if __name__ == "__main__":
    main()
