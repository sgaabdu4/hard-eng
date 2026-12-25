"""No key or token leaves this machine in a comment, title or name."""

from fakes import KEY, TOKEN, make_card, picture
from harness import Case, parametrize

# Built from parts, so that no file holds a string in the form of a real key.
LIVE, PERSONAL = "sk_live_" + "planted0000", "ghp_" + "planted000" * 2
TRACKER = "tracker-token-value"


class Secrets(Case):
    def setUp(self):
        super().setUp()
        self.project.fake.cards = [make_card(1, "#1 Card", "l-doing")]
        env = self.project.main / ".env.trello.local"
        env.write_text(env.read_text() + f"SENTRY_ACCESS_TOKEN={TRACKER}\n")

    def file(self, name, body):
        path = self.tmp / name
        path.write_text(body)
        return str(path)

    def calls(self, secret):
        note = self.file("note.txt", f"**Ready.**\n\n@sam it is {secret} now.")
        plain = self.file("plain.txt", "**Ready.**\n\n@sam please look.")
        shot = str(picture(self.tmp / "shot.png"))
        named = str(picture(self.tmp / f"{secret}.png"))
        return [
            ("comment", "1", note),
            ("comment", "1", plain, "--image", named),
            ("move", "1", "testing", "--comment", note, "--check", "Tap it."),
            ("move", "1", "testing", "--comment", plain, "--check", f"Use {secret}."),
            ("move", "1", "done", "--proof", shot, "--shows", f"Key {secret}"),
            ("new", "todo", f"Use {secret}"),
            ("new", "todo", "Set up payments", "--description-file", self.file("d.txt", f"Use {secret}")),
            ("update", "1", "--name", f"#1 {secret}"),
            ("upload", "1", named),
        ]

    @parametrize("secret", [KEY, TOKEN, TRACKER, LIVE, PERSONAL])
    def test_a_secret_is_refused_before_anything_is_sent(self, secret):
        for call in self.calls(secret):
            for flags in ((), ("--dry-run",)):
                result = self.project.write(*call, *flags)
                self.assertEqual(result.code, 1, (call, result.text))
                self.assertIn("key or token", str(result.payload["error"]), call)
                self.assertNotIn(secret, result.text)
        self.assertEqual(self.project.fake.writes, [])
