"""The text of the add-on: small enough to load, and saying what the code does."""

import re
from pathlib import Path

from trello_board import board, commands, config, report

from fakes import ADD_ON
from harness import Case

SKILL = ADD_ON / "SKILL.md"
REFERENCES = ADD_ON / "references"
HEALTH_FIELDS = ["mergedInDoing", "unresolvedErrors", "notChecked", "healthy"]


def reference(name):
    return (REFERENCES / f"{name}.md").read_text()


def sections(text):
    parts = re.split(r"^## ", text, flags=re.MULTILINE)[1:]
    return {part.splitlines()[0]: part for part in parts}


def first_cells(section):
    return re.findall(r"^\| `(.+?)` +\|", section, flags=re.MULTILINE)


def hosts_without_run_state(text):
    return [n for n, part in sections(text).items() if "\n- Workers" in part and "\n- Run state" not in part]


def broken_links(path):
    targets = re.findall(r"\]\((?!https?:)([^)#]+)", path.read_text())
    return [t for t in targets if not (path.parent / t).resolve().is_file()]


def oversize(path, limit):
    return len(path.read_bytes()) > limit


class Text(Case):
    def test_a_text_file_that_is_not_there_is_named(self) -> None:
        with self.assertRaisesRegex(commands.TrelloError, "Cannot read .*none.txt"):
            commands.read_file(str(self.tmp / "none.txt"))

    def test_the_main_text_and_each_reference_stay_within_their_byte_limits(self):
        self.assertFalse(oversize(SKILL, 4000), len(SKILL.read_bytes()))
        files = sorted(REFERENCES.glob("*.md"))
        self.assertTrue(files)
        for path in files:
            self.assertFalse(oversize(path, 6000), (path.name, len(path.read_bytes())))
        planted = self.tmp / "big.md"
        planted.write_text("é" * 2001)
        self.assertTrue(oversize(planted, 4000))

    def test_every_link_leads_to_a_file_and_every_reference_is_linked(self):
        linked = set()
        for path in [SKILL, *REFERENCES.glob("*.md")]:
            self.assertEqual(broken_links(path), [], path.name)
            linked |= {Path(t).name for t in re.findall(r"\]\((?!https?:)([^)#]+)", path.read_text())}
        self.assertEqual(linked - {"SKILL.md"}, {p.name for p in REFERENCES.glob("*.md")})
        planted = self.tmp / "planted.md"
        planted.write_text("See [gone](gone.md#part) and [a page](https://example.invalid/x.md).")
        self.assertEqual(broken_links(planted), ["gone.md"])

    def test_the_own_lines_of_a_project_have_a_file_that_no_update_replaces(self) -> None:
        """#1385: an update copies the whole folder, so a line in it is lost."""
        own = ".agents/trello-coordinator.md"
        self.assertIn(own, sections(SKILL.read_text())["Read"])
        update = (ADD_ON / "README.md").read_text().split("To update, ")[1].split("## ")[0]
        self.assertIn(own, update)
        self.assertFalse(own.startswith(".agents/skills/trello-coordinator/"))

    def test_the_commands_reference_names_every_command_and_flag(self):
        documented = {}
        for cell in first_cells(sections(reference("commands"))["Commands"]):
            name = cell.split()[0]
            documented[name] = set(re.findall(r"--[a-z-]+", cell))
        _, subs = commands.build_parser()
        self.assertEqual(set(documented), set(subs))
        self.assertEqual(set(subs), {*commands.HANDLERS, "finish", "save-secret", "takeover", "fact", "facts"})
        for name, parser in subs.items():
            options = {s for a in parser._actions for s in a.option_strings if s.startswith("--")}
            shared = {"--help", "--dry-run", "--run"} if name in commands.WRITE_COMMANDS else {"--help"}
            self.assertEqual(options - shared, documented[name] - shared, name)

    def test_the_config_reference_names_every_field(self):
        section = sections(reference("commands"))["trello.json"]
        self.assertEqual(set(first_cells(section)), set(config.FIELDS))
        for name in config.TIMING_FIELDS:
            self.assertIn(f"`{name}`", section)

    def test_every_report_list_has_a_run_action(self):
        acted = set()
        for cell in first_cells(sections(reference("lists"))["Report lists"]):
            acted |= set(re.findall(r"\w+", cell))
        self.assertEqual(acted, {*report.CHECKS, "mergedInDoing", "unresolvedErrors"})
        health = sections(reference("lists"))["Health fields"]
        self.assertEqual(first_cells(health), HEALTH_FIELDS)

    def test_every_host_that_starts_workers_says_how_to_read_their_run_state(self):
        hosts = reference("hosts")
        starting = [n for n, part in sections(hosts).items() if "\n- Workers" in part]
        self.assertEqual(len(starting), 3, starting)
        self.assertEqual(hosts_without_run_state(hosts), [])
        silent = "## New host\n\n- Workers: subagents.\n"
        self.assertEqual(hosts_without_run_state(hosts + silent), ["New host"])
        workers = reference("workers")
        self.assertIn("read its run state before you trust its last message", workers)
        self.assertIn("No run going means stalled now", workers)

    def test_no_worker_asks_for_a_secret_and_key_files_are_read_first(self):
        workers = reference("workers").lower()
        for words in ("replacement workers included", "never ask a person for a secret", "key file", "main checkout"):
            self.assertIn(words, workers)

    def test_client_questions_belong_on_the_board_and_chat_links_them(self):
        self.assertIn("never in chat", SKILL.read_text().lower())
        text = sections(reference("posts"))["Report to the owner"].lower()
        for words in ("never in chat", "secrets, sign-ins and owner decisions", "link the board comment"):
            self.assertIn(words, text)

    def test_the_proof_rules_match_the_proof_gate(self):
        text = reference("mockups")
        self.assertEqual(tuple(first_cells(sections(text)["Proof rules"])), commands.UI_RULES)
        self.assertIn(board.CLOSING, text)
