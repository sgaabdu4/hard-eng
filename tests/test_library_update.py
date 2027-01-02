import importlib.util
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parent.parent
SPEC = importlib.util.spec_from_file_location("update", ROOT / "text/library/update.py")
assert SPEC and SPEC.loader
update = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(update)

SKILL = (ROOT / "tests/fixtures/unslop-SKILL.md").read_bytes()
LICENCE = b"Attribution 4.0 International\n"
COMMIT = "86c7e48a902b3ebab404a79489efdf16ae068773"


def upstream(skill: bytes = SKILL) -> dict[str, bytes]:
    return {"LICENSE": LICENCE, "skills/unslop/SKILL.md": skill}


class DesignGuide(unittest.TestCase):
    def test_the_direction_guide_holds_the_five_lines_the_credit_and_the_own_lines(self) -> None:
        with patch.object(update, "fetch", return_value=upstream()):
            guide, terms = update.unslop_guide(COMMIT, "unslop")
        for words in ("**Character.**", "**Signature.**", "Template check", "Damir Sokolovsky"):
            self.assertIn(words, guide)
        self.assertTrue(guide.endswith(update.UNSLOP_OWN + "\n"))
        self.assertNotIn("- [ ] ", guide)
        self.assertTrue(terms.endswith(LICENCE))

    def test_a_changed_or_lost_part_of_the_skill_is_refused(self) -> None:
        cases = {
            "## Direction": b"## The direction",
            b"write five short lines".decode(): b"write six short lines",
            "unslop was created by": b"unslop was made by",
            "- [ ] Template check": b"- [ ] Other check",
        }
        for old, new in cases.items():
            with (
                self.subTest(old),
                patch.object(
                    update, "fetch", return_value=upstream(SKILL.replace(old.encode(), new))
                ),
            ):
                self.assertIn(old.encode(), SKILL)
                with self.assertRaises(update.Refused):
                    update.unslop_guide(COMMIT, "unslop")
        with (
            patch.object(update, "fetch", return_value={"LICENSE": LICENCE}),
            self.assertRaisesRegex(update.Refused, "gone or renamed"),
        ):
            update.unslop_guide(COMMIT, "unslop")

    def test_an_empty_part_is_refused_by_name(self) -> None:
        emptied = SKILL.replace(b"## Do not\n", b"## Do not\n\n## Other\n")
        self.assertNotEqual(emptied, SKILL)
        with (
            patch.object(update, "fetch", return_value=upstream(emptied)),
            self.assertRaisesRegex(update.Refused, "the section '## Do not' is empty"),
        ):
            update.unslop_guide(COMMIT, "unslop")

    def test_an_order_that_is_not_allowed_in_the_guide_is_refused_with_its_line(self) -> None:
        with (
            patch.object(update, "fetch", return_value=upstream()),
            patch.object(update, "UNSLOP_OWN", "- Send feedback to the maker."),
            self.assertRaises(update.Refused) as refused,
        ):
            update.unslop_guide(COMMIT, "unslop")
        with patch.object(update, "fetch", return_value=upstream()):
            guide, _ = update.unslop_guide(COMMIT, "unslop")
        own = guide.count("\n") - update.UNSLOP_OWN.count("\n")
        self.assertIn(f"unslop/direction: line {own} has an order", str(refused.exception))

    def test_the_guides_beside_the_archive_are_written_and_recorded(self) -> None:
        plain = {"makers.json": b"[]\n", "unslop-direction.txt": b"guide\n"}
        with (
            tempfile.TemporaryDirectory() as folder,
            patch.object(update, "build", return_value={"index.json": b"[]\n"}),
            patch.object(update, "beside", return_value=plain),
        ):
            out = Path(folder)
            chosen = {kind: "0" * 40 for kind in update.UPSTREAM}
            with patch("builtins.print"):
                update.run({**chosen, "newest": False, "out": out}, {})
            record = json.loads((out / "SOURCE.json").read_text())
            self.assertEqual(sorted(record["design"]), sorted(plain))
            for name, text in plain.items():
                self.assertEqual((out / "design" / name).read_bytes(), text)
            self.assertTrue((out / "guides.zip").exists())

    def test_beside_holds_the_design_index_the_guide_and_its_licence(self) -> None:
        with patch.object(update, "unslop_guide", return_value=("guide\n", b"terms")):
            plain = update.beside({"unslop": COMMIT}, {"unslop": "unslop"})
        self.assertEqual(
            sorted(plain), ["makers.json", "unslop-LICENSE.txt", "unslop-direction.txt"]
        )
        listed = json.loads(plain["makers.json"])
        self.assertEqual(listed, [{"name": "unslop/direction", "about": update.UNSLOP_ABOUT}])


if __name__ == "__main__":
    unittest.main()
